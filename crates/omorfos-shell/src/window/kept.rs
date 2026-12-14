//! The pictures a window keeps with the compositor (ADR 139): a few
//! buffers of shared memory, each written again only where it is behind
//! the picture, and the compositor told only what changed.
//!
//! The compositor gives a buffer back once another is put on the window
//! in its place, and keeps one texture for the window, made again only
//! where it is told the picture changed. So a window that puts two
//! pictures one after the other writes each buffer only with what changed
//! since that buffer was last put on, and the compositor copies only what
//! changed since the picture before: a pointer moving over a graph costs
//! the graph, not the window.
//!
//! Each is written through its file, as the compositor writes what it
//! shares (ADR 115): nothing is mapped, and nothing here is `unsafe`.

use std::fs::File;
use std::io;
use std::os::fd::AsFd;
use std::os::unix::fs::FileExt;

use omorfos_ui::{Area, Canvas};
use rustix::fs::{MemfdFlags, memfd_create};
use wayland_client::protocol::{wl_buffer, wl_shm, wl_shm_pool};
use wayland_client::{Connection, Dispatch, QueueHandle};

use super::Window;

/// The most buffers a window keeps: the one on the window and the one put
/// before it, which the compositor gives back once the next is put on,
/// and one to spare while that is late.
const MOST: usize = 3;

/// The most areas a buffer is kept behind by, one apart from another;
/// beyond, the one round all of them, which is written whole.
const MOST_AREAS: usize = 16;

/// What a buffer a window keeps is known by when the compositor gives it
/// back: the user data of its `wl_buffer`, whose events the program hands
/// on to the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Kept(u64);

/// A rectangle of pixels: left, top, width and height, all on the picture.
pub(crate) type Pixels = (u32, u32, u32, u32);

/// Where a buffer is behind the picture: all of it, as one just made is,
/// or these areas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Behind {
    /// All of it.
    Whole,
    /// These areas, and nothing else.
    Areas(Vec<Pixels>),
}

impl Behind {
    /// Takes in that the picture changed in `areas` as well: all of it
    /// where they are none. Areas too many to be written one apart from
    /// another are taken as the one round them.
    pub(crate) fn add(&mut self, areas: &[Pixels]) {
        let Self::Areas(behind) = self else {
            return;
        };
        if areas.is_empty() {
            *self = Self::Whole;
            return;
        }
        behind.extend_from_slice(areas);
        if behind.len() > MOST_AREAS {
            let round = behind.iter().copied().reduce(round);
            *behind = round.into_iter().collect();
        }
    }
}

/// The rectangle round two.
fn round(one: Pixels, other: Pixels) -> Pixels {
    let (left, top) = (one.0.min(other.0), one.1.min(other.1));
    let right = (one.0 + one.2).max(other.0 + other.2);
    let bottom = (one.1 + one.3).max(other.1 + other.3);
    (left, top, right - left, bottom - top)
}

/// The pixels of a picture `size` pixels large, at `scale`, that `areas`,
/// in units of layout, cover, each cut to the picture, as painting them
/// counts them; those wholly off it are left out. None means the whole
/// picture, and so does a list that leaves nothing on it.
pub(crate) fn in_pixels(canvas: &Canvas, areas: &[Area]) -> Vec<Pixels> {
    let scale = canvas.scale();
    let (width, height) = (canvas.width(), canvas.height());
    let cut = |start: i32, length: u32, limit: u32| {
        let end = i32::try_from(i64::from(start) + i64::from(length)).unwrap_or(i32::MAX);
        let on = |at: i32| u32::try_from(scale.pixels(at)).unwrap_or(0).min(limit);
        let (start, end) = (on(start), on(end));
        (start, end.saturating_sub(start))
    };
    areas
        .iter()
        .map(|&(x, y, wide, tall)| {
            let (left, across) = cut(x, wide, width);
            let (top, down) = cut(y, tall, height);
            (left, top, across, down)
        })
        .filter(|&(_, _, across, down)| across > 0 && down > 0)
        .collect()
}

/// A buffer a window keeps, and the memory behind it.
#[derive(Debug)]
struct Held {
    kept: Kept,
    buffer: wl_buffer::WlBuffer,
    memory: File,
    /// Its size in pixels.
    size: (u32, u32),
    /// Whether the compositor has it, and has not given it back.
    out: bool,
    behind: Behind,
}

/// The buffers a window keeps, and those let go of that the compositor
/// has yet to give back, to be destroyed once it does.
#[derive(Debug, Default)]
pub(crate) struct Buffers {
    held: Vec<Held>,
    going: Vec<Held>,
    /// What the next buffer made is known by.
    next: u64,
}

impl Buffers {
    /// A buffer with `canvas` in it, written only where it was behind it
    /// and where `changed`, in pixels, says it changed since the picture
    /// before: one kept, if one the compositor has given back is the
    /// size, or else one made. Every other kept is taken to be behind it
    /// there too. What changed is everything where `changed` is empty.
    ///
    /// # Errors
    ///
    /// Returns an error if the memory cannot be had or written to; the
    /// buffer it was being written to is then behind the whole picture.
    pub(crate) fn put<S>(
        &mut self,
        shm: &wl_shm::WlShm,
        canvas: &Canvas,
        changed: &[Pixels],
        handle: &QueueHandle<S>,
    ) -> io::Result<wl_buffer::WlBuffer>
    where
        S: Dispatch<wl_shm_pool::WlShmPool, ()> + Dispatch<wl_buffer::WlBuffer, Kept> + 'static,
    {
        let size = (canvas.width(), canvas.height());
        // Of another size, they are no use: each goes once it is given
        // back.
        let (same, other): (Vec<Held>, Vec<Held>) =
            self.held.drain(..).partition(|held| held.size == size);
        self.held = same;
        for held in other {
            self.let_go(held);
        }
        for held in &mut self.held {
            held.behind.add(changed);
        }
        let free = self.held.iter().position(|held| !held.out);
        let held = match free {
            Some(at) => Ok(self.held.swap_remove(at)),
            None => self.make(shm, size, handle),
        };
        held.and_then(|mut held| {
            let written = write(&held.memory, canvas, &held.behind);
            held.behind = written
                .as_ref()
                .map_or(Behind::Whole, |()| Behind::Areas(Vec::new()));
            held.out = written.is_ok();
            let buffer = held.buffer.clone();
            // One more than are kept, made while the compositor has them
            // all, goes once it is given back.
            if self.held.len() < MOST {
                self.held.push(held);
            } else {
                self.let_go(held);
            }
            written.map(|()| buffer)
        })
    }

    /// A buffer `size` pixels large, made now, behind all of the picture.
    fn make<S>(
        &mut self,
        shm: &wl_shm::WlShm,
        size: (u32, u32),
        handle: &QueueHandle<S>,
    ) -> io::Result<Held>
    where
        S: Dispatch<wl_shm_pool::WlShmPool, ()> + Dispatch<wl_buffer::WlBuffer, Kept> + 'static,
    {
        let layout = crate::Layout::of(size);
        let memory = layout.and_then(|layout| {
            let memory = memfd_create("omorfos-window", MemfdFlags::CLOEXEC);
            memory
                .map(|memory| (layout, File::from(memory)))
                .map_err(io::Error::from)
        });
        let sized = memory.and_then(|(layout, memory)| {
            let length = u64::from(layout.length.unsigned_abs());
            memory.set_len(length).map(|()| (layout, memory))
        });
        sized.map(|(layout, memory)| {
            let kept = Kept(self.next);
            self.next += 1;
            let pool = shm.create_pool(memory.as_fd(), layout.length, handle, ());
            let format = wl_shm::Format::Argb8888;
            let (width, height, stride) = (layout.width, layout.height, layout.stride);
            let buffer = pool.create_buffer(0, width, height, stride, format, handle, kept);
            pool.destroy();
            Held {
                kept,
                buffer,
                memory,
                size,
                out: false,
                behind: Behind::Whole,
            }
        })
    }

    /// Lets go of `held`: at once, unless the compositor has it, and once
    /// it gives it back if it does.
    fn let_go(&mut self, held: Held) {
        if held.out {
            self.going.push(held);
        } else {
            held.buffer.destroy();
        }
    }

    /// Takes in that the compositor gave back the buffer known by `kept`:
    /// kept, it may be written again; let go of, it is destroyed.
    fn given_back(&mut self, kept: Kept) {
        for held in self.held.iter_mut().filter(|held| held.kept == kept) {
            held.out = false;
        }
        let (gone, going): (Vec<Held>, Vec<Held>) =
            self.going.drain(..).partition(|held| held.kept == kept);
        self.going = going;
        for held in gone {
            held.buffer.destroy();
        }
    }

    /// Lets go of every buffer, as the window is closed: each the
    /// compositor has goes once it gives it back.
    pub(crate) fn clear(&mut self) {
        let held = std::mem::take(&mut self.held);
        for held in held {
            self.let_go(held);
        }
    }
}

/// Writes the pixels of `canvas` that `behind` says are wanted into
/// `memory`, which holds a picture as large: all of them, at once, or
/// each area a row at a time.
fn write(memory: &File, canvas: &Canvas, behind: &Behind) -> io::Result<()> {
    let Behind::Areas(areas) = behind else {
        return memory.write_all_at(canvas.bytes(), 0);
    };
    let stride = u64::from(canvas.width()) * 4;
    let rows = usize::try_from(stride).unwrap_or(usize::MAX).max(1);
    let rows = canvas.bytes().chunks_exact(rows);
    for &(left, top, wide, tall) in areas {
        let skip = usize::try_from(top).unwrap_or(usize::MAX);
        let take = usize::try_from(tall).unwrap_or(0);
        let (from, across) = (u64::from(left) * 4, u64::from(wide) * 4);
        for (row, y) in rows.clone().skip(skip).take(take).zip(u64::from(top)..) {
            let (_, row) = row.split_at(usize::try_from(from).unwrap_or(usize::MAX).min(row.len()));
            let (part, _) = row.split_at(usize::try_from(across).unwrap_or(0).min(row.len()));
            memory.write_all_at(part, y * stride + from)?;
        }
    }
    Ok(())
}

impl<S> Dispatch<wl_buffer::WlBuffer, Kept, S> for Window
where
    S: Dispatch<wl_buffer::WlBuffer, Kept> + AsMut<Self>,
{
    /// A buffer has one event, `release`, and so whatever it says is that
    /// the compositor has given it back.
    fn event(
        state: &mut S,
        _: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        kept: &Kept,
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        state.as_mut().buffers.given_back(*kept);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omorfos_ui::Scale;

    #[test]
    fn a_buffer_is_behind_where_the_picture_changed_until_too_many_areas_make_one_round_them() {
        let mut behind = Behind::Areas(Vec::new());
        behind.add(&[(0, 0, 2, 2), (10, 4, 3, 3)]);
        assert_eq!(behind, Behind::Areas(vec![(0, 0, 2, 2), (10, 4, 3, 3)]));
        let many: Vec<Pixels> = (0..u32::try_from(MOST_AREAS).unwrap())
            .map(|at| (at, at, 1, 1))
            .collect();
        behind.add(&many);
        assert_eq!(
            behind,
            Behind::Areas(vec![(0, 0, 16, 16)]),
            "the one round them"
        );
        behind.add(&[]);
        assert_eq!(behind, Behind::Whole, "nothing said is everything");
        behind.add(&[(1, 1, 1, 1)]);
        assert_eq!(behind, Behind::Whole, "and stays so until written");
    }

    #[test]
    fn areas_in_units_are_the_pixels_painting_them_covers_cut_to_the_picture() {
        let canvas = Canvas::scaled(100, 50, Scale::new(1.5));
        assert_eq!(canvas.width(), 150);
        let areas = [
            (10, 10, 20, 4),
            (-10, 40, 30, 100),
            (200, 0, 5, 5),
            (0, 0, 0, 9),
        ];
        assert_eq!(
            in_pixels(&canvas, &areas),
            vec![(15, 15, 30, 6), (0, 60, 30, 15)],
            "off it, or of no size, it is left out"
        );
    }

    #[test]
    fn what_is_written_is_the_whole_picture_or_each_area_where_it_lies() {
        let mut canvas = Canvas::new(6, 4);
        canvas.fill((0, 0, 6, 4), omorfos_config::Color::rgb(1, 2, 3));
        canvas.fill((2, 1, 3, 2), omorfos_config::Color::rgb(200, 100, 50));
        let file = tempfile::tempfile().unwrap();
        file.set_len(6 * 4 * 4).unwrap();
        let read = |file: &File| {
            let mut bytes = vec![0; 6 * 4 * 4];
            file.read_exact_at(&mut bytes, 0).unwrap();
            bytes
        };
        write(&file, &canvas, &Behind::Areas(vec![(2, 1, 3, 2)])).unwrap();
        let written = read(&file);
        let painted = canvas.bytes();
        for (at, (written, painted)) in written.chunks(4).zip(painted.chunks(4)).enumerate() {
            let (x, y) = (at % 6, at / 6);
            let inside = (2..5).contains(&x) && (1..3).contains(&y);
            let expected: &[u8] = if inside { painted } else { &[0; 4] };
            assert_eq!(written, expected, "at {x}, {y}");
        }
        write(&file, &canvas, &Behind::Whole).unwrap();
        assert_eq!(read(&file), painted);
        // Memory that cannot be written to says so, whole or in part.
        let path = tempfile::NamedTempFile::new().unwrap();
        let only_read = File::open(path.path()).unwrap();
        assert!(write(&only_read, &canvas, &Behind::Whole).is_err());
        assert!(write(&only_read, &canvas, &Behind::Areas(vec![(0, 0, 1, 1)])).is_err());
    }
}
