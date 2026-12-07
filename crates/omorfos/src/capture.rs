//! Pictures of the screen, for a program that may take them.
//!
//! A program asks with `ext-image-copy-capture-v1` and is given what a
//! screen shows, copied into memory it shares. Only a program with the
//! `capture` role is given anything, and for as long as one is taking
//! pictures, and a moment after, the compositor shows a mark on that
//! screen that no program can remove and that is left out of the pictures.
//! See `docs/adr/0037-who-may-do-what.md`.

use std::any::Any;
use std::time::{Duration, Instant, SystemTime};

use smithay::backend::allocator::dmabuf::Dmabuf;
use smithay::backend::allocator::{Buffer as _, Format as DrmFormat, Fourcc};
use smithay::backend::renderer::Offscreen;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::Element;
use smithay::backend::renderer::element::solid::SolidColorBuffer;
use smithay::output::Output;
use smithay::reexports::wayland_protocols::ext::image_capture_source::v1::server::{
    ext_foreign_toplevel_image_capture_source_manager_v1::{
        ExtForeignToplevelImageCaptureSourceManagerV1, Request as WindowSourceRequest,
    },
    ext_image_capture_source_v1::ExtImageCaptureSourceV1,
    ext_output_image_capture_source_manager_v1::{
        ExtOutputImageCaptureSourceManagerV1, Request as SourceRequest,
    },
};
use smithay::reexports::wayland_protocols::ext::image_copy_capture::v1::server::{
    ext_image_copy_capture_cursor_session_v1::{
        Error as CursorError, ExtImageCopyCaptureCursorSessionV1, Request as CursorRequest,
    },
    ext_image_copy_capture_frame_v1::{
        Error as FrameError, ExtImageCopyCaptureFrameV1, FailureReason, Request as FrameRequest,
    },
    ext_image_copy_capture_manager_v1::{
        ExtImageCopyCaptureManagerV1, Options, Request as ManagerRequest,
    },
    ext_image_copy_capture_session_v1::{
        Error as SessionError, ExtImageCopyCaptureSessionV1, Request as SessionRequest,
    },
};
use smithay::reexports::wayland_server::backend::ClientId;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_output::Transform;
use smithay::reexports::wayland_server::protocol::wl_shm::Format;
use smithay::reexports::wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, Resource,
};
use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Size};
use smithay::wayland::dmabuf::get_dmabuf;
use smithay::wayland::shm::with_buffer_contents;

use crate::Scale;
use omorfos_config::{Part, State, States};
use omorfos_core::geometry::Rect;
use omorfos_core::{Frame, WindowId};
use omorfos_i18n::Value;
use omorfos_ui::Area;
use smithay::wayland::foreign_toplevel_list::ForeignToplevelHandle;

use crate::compositor::{Compositor, Mapped, Painted, color};
use crate::outputs::Head;
use crate::paint;
use crate::paint::Signs;
use crate::recording::{Recorded, Recorder, Recording};
use crate::roles::{Asked, Roles};
use crate::surfaces;

/// How far beyond its frame what a window draws is in a picture of it by
/// itself, in units of layout: more than any shadow a program draws round
/// itself.
const PORTRAIT_REACH: i32 = 512;

/// How long the mark stays after the last picture of a screen was asked
/// for, so that one picture cannot be taken unseen.
pub(crate) const LINGER: Duration = Duration::from_millis(1500);

/// How far the mark is from the top and the right of its screen.
pub(crate) const MARGIN: i32 = 8;

/// What has changed on a screen, in its pixels.
type Damage = Vec<Rectangle<i32, Physical>>;

/// The most rectangles a picture is written in, and a program told have
/// changed in it. Each costs a write of its own, and a program is told of
/// each: as many as a window says, or a program says are stale, and over
/// every program taking pictures, are more than a connection holds, and
/// the program is let go.
const MANY: usize = 16;

/// `parts`, as they are if there are no more than `MANY`; or else joined
/// into `MANY` or fewer, each the rectangle round those it holds. Those
/// that share a row are joined, and then those least far apart, so that
/// as little is added as can be, and nothing beyond the rectangle round
/// them all: writing a pixel more costs far less than another write.
fn joined(mut parts: Damage) -> Damage {
    if parts.len() <= MANY {
        return parts;
    }
    let bottom = |part: &Rectangle<i32, Physical>| part.loc.y + part.size.h;
    parts.sort_unstable_by_key(|part| part.loc.y);
    let mut bands: Damage = Vec::new();
    for part in parts {
        match bands.last_mut() {
            Some(band) if part.loc.y <= bottom(band) => *band = band.merge(part),
            _ => bands.push(part),
        }
    }
    // The rows between each band and the next, and the bands that, joined
    // to the next, add fewest.
    let apart: Vec<i32> = bands
        .windows(2)
        .map(|pair| pair[1].loc.y - bottom(&pair[0]))
        .collect();
    let mut nearest: Vec<usize> = (0..apart.len()).collect();
    nearest.sort_by_key(|&gap| apart[gap]);
    let mut onto = vec![false; bands.len()];
    for &gap in nearest.iter().take(bands.len().saturating_sub(MANY)) {
        onto[gap + 1] = true;
    }
    let mut joined: Damage = Vec::with_capacity(MANY);
    for (band, onto) in bands.into_iter().zip(onto) {
        match joined.last_mut() {
            Some(last) if onto => *last = last.merge(band),
            _ => joined.push(band),
        }
    }
    joined
}

/// What pictures are taken of.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Subject {
    /// All that a screen shows.
    Screen(Output),
    /// One window, by itself.
    Window(WindowId),
}

/// One drawing of something to take pictures from. Programs that want the
/// same are given their pictures from the same drawing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pass {
    /// A screen, with the pointer or without.
    Screen {
        /// Whether the pointer is drawn.
        pointer: bool,
    },
    /// A window by itself, with the pointer over it or without.
    Window {
        /// Which window.
        window: WindowId,
        /// Whether the pointer is drawn.
        pointer: bool,
    },
}

/// The graphics card pictures can be taken in the memory of: its device
/// number, and the layouts of a picture blue first, a row at a time or
/// otherwise, it can draw into.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Gpu {
    pub(crate) device: u64,
    pub(crate) layouts: Vec<u64>,
}

impl Gpu {
    /// The card whose device number is `device`, which can draw `formats`.
    pub(crate) fn of(device: u64, formats: &[DrmFormat]) -> Self {
        let blue_first = formats
            .iter()
            .filter(|format| format.code == Fourcc::Xrgb8888);
        Self {
            device,
            layouts: blue_first
                .map(|format| u64::from(format.modifier))
                .collect(),
        }
    }
}

/// The most pixels across or down a picture of a window has: a window can
/// say it is larger than any memory there is to draw it in.
const LARGEST: i32 = 16384;

/// How large a picture of the pointer is, across and down, in pixels: as
/// large as any pointer is drawn, with the pointer at its top left corner.
pub(crate) const POINTER: u32 = 256;

/// A program following the pointer over a screen: told whether it is over
/// it and where, and given pictures of it once it asks.
#[derive(Debug)]
struct Following {
    cursor: ExtImageCopyCaptureCursorSessionV1,
    /// The screen, or the window, it is followed over.
    over: Subject,
    /// What pictures of the pointer are asked for through, once they are.
    session: Option<ExtImageCopyCaptureSessionV1>,
    /// Where it was last told the pointer is on the screen, in its pixels,
    /// if it is over it.
    at: Option<Point<i32, Physical>>,
    /// Where in the pointer's picture it was last told its position is,
    /// if it is shown. It is told only while the pointer is over what it
    /// follows, as the protocol has it: a change while it is not waits
    /// until it is again.
    tip: Option<(u32, u32)>,
    /// Which picture of the pointer it was last given, by its serial: 0
    /// while it is hidden. Nothing, before the first.
    given: Option<u64>,
}

impl Following {
    /// Tells the program what has changed of the pointer: whether it is
    /// over the screen, where on it, and where in its picture its position
    /// is, if it is shown.
    fn tell(&mut self, at: Option<Point<i32, Physical>>, tip: Option<(u32, u32)>) {
        let (was, tipped) = (self.at, self.tip);
        if was.is_none() && at.is_some() {
            self.cursor.enter();
        }
        if was.is_some() && at.is_none() {
            self.cursor.leave();
        }
        if at.is_some() && tip != tipped {
            let (x, y) = tip.unwrap_or_default();
            self.cursor.hotspot(x.cast_signed(), y.cast_signed());
            self.tip = tip;
        }
        let moved = at.filter(|_| at != was);
        if let Some(at) = moved {
            self.cursor.position(at.x, at.y);
        }
        self.at = at;
    }
}

/// A picture of the pointer as a program is given it: `POINTER` pixels
/// square, the pointer's own at its top left corner, as much of it as
/// fits, and nothing anywhere else. Nothing at all, while it is hidden.
fn boxed(picture: Option<(&[u8], (u32, u32))>) -> Vec<u8> {
    let row = POINTER as usize * 4;
    let mut boxed = vec![0; row * POINTER as usize];
    let (pixels, (width, _)) = picture.unwrap_or_default();
    let across = (width as usize * 4).max(4);
    let rows = pixels.chunks_exact(across).zip(boxed.chunks_exact_mut(row));
    for (from, to) in rows {
        let fits = from.len().min(row);
        to[..fits].copy_from_slice(&from[..fits]);
    }
    boxed
}

/// Adds pixels read red first to `to`, turned to the order a program is
/// given them in: blue first and red third, with nothing in the fourth.
///
/// A whole pixel is turned at a time, which the compiler makes a few
/// instructions for many pixels at once: this runs over every pixel of
/// every picture of a screen being shared.
/// What is see-through is kept so, for a picture taken `see_through`;
/// otherwise every pixel is made solid.
pub(crate) fn turn(from: &[u8], to: &mut Vec<u8>, see_through: bool) {
    let solid = if see_through { 0 } else { 0xff00_0000 };
    let (from, _) = from.as_chunks::<4>();
    let start = to.len();
    to.resize(start + from.len() * 4, 0);
    let (into, _) = to[start..].as_chunks_mut::<4>();
    for (into, from) in into.iter_mut().zip(from) {
        let pixel = u32::from_le_bytes(*from);
        let turned = (pixel & 0x0000_ff00) | ((pixel & 0xff) << 16) | ((pixel >> 16) & 0xff);
        *into = (turned | (pixel & 0xff00_0000) | solid).to_le_bytes();
    }
}

/// What a picture of a window by itself is drawn in, of whatever kind the
/// renderer draws in, kept from one picture to the next.
pub(crate) trait Held: Any + std::fmt::Debug {}

impl<T: Any + std::fmt::Debug> Held for T {}

/// Says a picture has been taken, and when.
fn ready(frame: &ExtImageCopyCaptureFrameV1, clock: Duration) {
    let seconds = clock.as_secs();
    let high = u32::try_from(seconds >> 32).unwrap_or(u32::MAX);
    let low = u32::try_from(seconds & u64::from(u32::MAX)).unwrap_or(u32::MAX);
    frame.presentation_time(high, low, clock.subsec_nanos());
    frame.ready();
}

/// Where what pictures are taken of stands just now: the screen it is on,
/// how many pixels of that screen it takes, and how many of them there
/// are to a unit of layout.
type Standing = (Output, Size<i32, Physical>, f64);

/// A program taking pictures.
#[derive(Debug)]
struct Taking {
    session: ExtImageCopyCaptureSessionV1,
    subject: Subject,
    /// The screen the pictures are drawn on to be taken, which is the one
    /// that shows the mark: the screen itself, or the one a window is on.
    output: Output,
    /// The size of the pictures: that of the screen, or of the window.
    size: Size<i32, Physical>,
    scale: f64,
    /// Whether the pointer is to be in pictures of a screen.
    pointer: bool,
    /// What has changed since the last picture.
    tracker: OutputDamageTracker,
    /// When it began, which the IPC state says (ADR 114).
    since: SystemTime,
    /// Whether a picture has been taken. The first is taken at once, and
    /// those after it when something has changed.
    taken: bool,
    /// How many pictures have been asked for, up to two: one is a
    /// screenshot, and more is the screen being shared or recorded.
    asked: u8,
    /// What a window is in its pictures while a rule says it is private.
    blank: SolidColorBuffer,
}

impl Taking {
    /// A program beginning to take pictures of something that stands
    /// somewhere.
    fn of(
        session: ExtImageCopyCaptureSessionV1,
        (subject, pointer): (Subject, bool),
        (output, size, scale): Standing,
        gpu: Option<&Gpu>,
    ) -> Self {
        let mut taking = Self {
            session,
            tracker: OutputDamageTracker::from_output(&output),
            subject,
            output,
            size: Size::default(),
            scale,
            pointer,
            since: SystemTime::now(),
            taken: false,
            asked: 0,
            blank: SolidColorBuffer::default(),
        };
        taking.stand((taking.output.clone(), size, scale), gpu);
        taking
    }

    /// Notes where what is taken stands now. If its size is not what it
    /// was, the program is told what a buffer has to be to take a picture
    /// in, shared memory or, if there is one, memory of the graphics card,
    /// and the next picture is all new.
    fn stand(&mut self, (output, size, scale): Standing, gpu: Option<&Gpu>) {
        let same = size == self.size && scale.to_bits() == self.scale.to_bits();
        self.output = output;
        if same {
            return;
        }
        (self.size, self.scale) = (size, scale);
        self.taken = false;
        // Pictures are the right way up, however the screen is turned.
        self.tracker = OutputDamageTracker::new(size, scale, Transform::Normal.into());
        self.session
            .buffer_size(size.w.unsigned_abs(), size.h.unsigned_abs());
        // A window may be see-through, as a screen is not.
        if let Subject::Window(_) = self.subject {
            self.session.shm_format(Format::Argb8888);
        }
        self.session.shm_format(Format::Xrgb8888);
        if let Some(gpu) = gpu {
            self.session
                .dmabuf_device(gpu.device.to_ne_bytes().to_vec());
            let layouts = gpu.layouts.iter().flat_map(|layout| layout.to_ne_bytes());
            self.session
                .dmabuf_format(Fourcc::Xrgb8888 as u32, layouts.collect());
        }
        self.session.done();
    }

    /// The drawing its pictures are taken from.
    fn pass(&self) -> Pass {
        match self.subject {
            Subject::Screen(_) => Pass::Screen {
                pointer: self.pointer,
            },
            Subject::Window(window) => Pass::Window {
                window,
                pointer: self.pointer,
            },
        }
    }
}

/// How far a picture has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// The program is still saying what to take it in.
    Open,
    /// Asked for, and not taken yet.
    Asked,
    /// Taken or failed: nothing more happens to it.
    Over,
}

/// One picture a program asked for.
#[derive(Debug)]
struct Shot {
    frame: ExtImageCopyCaptureFrameV1,
    session: ExtImageCopyCaptureSessionV1,
    buffer: Option<WlBuffer>,
    /// What the program says is out of date in its buffer, which is
    /// written with what has changed.
    stale: Damage,
    stage: Stage,
}

/// A picture that is to be taken now, and what has changed since the one
/// before it.
#[derive(Debug)]
pub(crate) struct Due {
    shot: usize,
    damage: Damage,
    /// What is written: what has changed, and what the program said was
    /// out of date in its buffer, within the picture.
    write: Damage,
    /// How much of the drawing it is: all of a screen, or as much from
    /// its top left corner as a window takes.
    size: Size<i32, Physical>,
}

impl Due {
    /// How large the picture is.
    pub(crate) const fn size(&self) -> Size<i32, Physical> {
        self.size
    }
}

/// A program taking pictures, by its process, of a screen, and whether of
/// a window on it.
type Taker = (Option<u32>, Output, bool);

/// Everything to do with pictures of the screen being taken.
#[derive(Debug, Default)]
pub(crate) struct Capture {
    /// The graphics card pictures can be taken in the memory of, once the
    /// backend has said which.
    pub(crate) gpu: Option<Gpu>,
    takings: Vec<Taking>,
    following: Vec<Following>,
    shots: Vec<Shot>,
    /// Screens a program has stopped taking pictures of since the mark
    /// was last seen to.
    ended: Vec<Output>,
    /// The processes whose pictures the user has asked to stop, done as
    /// what is taken is next kept in step (ADR 114).
    stopping: Vec<u32>,
    /// The programs said to have begun sharing a screen or a window, while
    /// they go on (ADR 114).
    sharing: Vec<Option<u32>>,
    /// What takes pictures and what records, as last kept in step: when it
    /// differs, the state has changed.
    seen: (Vec<Taker>, Vec<Recorder>),
    /// Screens the mark stays on for a while yet, and until when.
    fading: Vec<(Output, Instant)>,
    /// The mark, painted for each scale it is shown at.
    marks: Vec<((Scale, Signs), Painted)>,
    /// A picture being turned into the order of colours a program is
    /// given it in, kept so as not to be made anew for every picture.
    scratch: Vec<u8>,
    /// The files behind the buffers pictures are written into.
    files: omorfos_shm::Files,
    /// What a picture of a window by itself was last drawn in, and its
    /// size, kept so as not to be made anew for every picture.
    alone: Option<(Size<i32, Buffer>, Box<dyn Held>)>,
    /// What records from a microphone or a camera, which the mark shows
    /// as well.
    pub(crate) recording: Recording,
    /// The line round each screen and each window that is shared: what it
    /// was made for, and its four sides, each where it goes from the
    /// screen's corner, or from that of the window's frame.
    edges: Vec<(Subject, Edge, [Side; 4])>,
}

/// A side of the line round what is shared, and where it goes on it.
type Side = (Point<i32, Logical>, SolidColorBuffer);

/// What the line round what is shared is made for: the size of the screen
/// or of the window's frame, and how wide the line is and its colour.
type Edge = (Size<i32, Logical>, u32, omorfos_config::Color);

/// The four sides of a line `wide` across round a screen `size` large, in
/// `colour`: the top and the bottom the whole way across, and the left and
/// the right between them.
fn sides((size, wide, colour): Edge) -> [Side; 4] {
    let thick = wide.cast_signed().min(size.w / 2).min(size.h / 2);
    let ink = color(colour);
    let made =
        |at: (i32, i32), long: (i32, i32)| (Point::from(at), SolidColorBuffer::new(long, ink));
    let between = size.h - 2 * thick;
    [
        made((0, 0), (size.w, thick)),
        made((0, size.h - thick), (size.w, thick)),
        made((0, thick), (thick, between)),
        made((size.w - thick, thick), (thick, between)),
    ]
}

impl Capture {
    /// Offers pictures of the screen to programs. Whether one is given
    /// any is decided when it asks.
    pub(crate) fn offer(display: &DisplayHandle) -> Self {
        display.create_global::<Compositor, ExtOutputImageCaptureSourceManagerV1, ()>(1, ());
        display.create_global::<Compositor, ExtImageCopyCaptureManagerV1, ()>(1, ());
        display
            .create_global::<Compositor, ExtForeignToplevelImageCaptureSourceManagerV1, ()>(1, ());
        Self::default()
    }

    /// Whether a program is taking pictures of a screen or a window, as
    /// one sharing it does.
    pub(crate) fn sharing(&self) -> bool {
        !self.takings.is_empty()
    }

    /// Whether the mark is shown on a screen: a program is taking
    /// pictures of it, or was a moment ago.
    pub(crate) fn marks(&self, output: &Output) -> bool {
        let taking = self.takings.iter().any(|taking| taking.output == *output);
        let fading = self.fading.iter().any(|(fading, _)| fading == output);
        taking || fading || self.ended.contains(output)
    }

    /// When `client` began taking pictures on a screen, of a window on it
    /// if `window`, or of the screen: the first of its takings there.
    pub(crate) fn since(
        &self,
        (client, window): (&Client, bool),
        output: &Output,
    ) -> Option<SystemTime> {
        let of = self.takings.iter().filter(|taking| {
            taking.output == *output
                && matches!(taking.subject, Subject::Window(_)) == window
                && taking.session.client().as_ref() == Some(client)
        });
        of.map(|taking| taking.since).min()
    }

    /// The programs taking pictures on a screen, each once for what it
    /// takes: whether that is a window on it, or the screen.
    pub(crate) fn takers(&self, output: &Output) -> Vec<(Client, bool)> {
        let mut takers: Vec<(Client, bool)> = Vec::new();
        let here = self
            .takings
            .iter()
            .filter(|taking| taking.output == *output);
        for taking in here {
            let window = matches!(taking.subject, Subject::Window(_));
            let taker = taking.session.client().map(|client| (client, window));
            let new = taker.filter(|taker| !takers.contains(taker));
            takers.extend(new);
        }
        takers
    }

    /// The mark as painted for a scale, if it has been.
    pub(crate) fn mark(&self, scale: Scale, signs: Signs) -> Option<&Painted> {
        let painted = self
            .marks
            .iter()
            .find(|(painted, _)| *painted == (scale, signs));
        painted.map(|(_, mark)| mark)
    }

    /// Whether a screen is being shared or recorded: a program is taking
    /// picture after picture of it, and not of a window on it. One that
    /// asks for a single picture, as a screenshot does, is not sharing it,
    /// and the line round the screen would only flicker.
    pub(crate) fn shared(&self, output: &Output) -> bool {
        let screens = self
            .takings
            .iter()
            .filter(|taking| taking.output == *output && taking.asked > 1);
        screens
            .into_iter()
            .any(|taking| matches!(taking.subject, Subject::Screen(_)))
    }

    /// The windows pictures are being taken of by themselves.
    pub(crate) fn windows(&self) -> impl Iterator<Item = WindowId> {
        self.takings
            .iter()
            .filter_map(|taking| match taking.subject {
                Subject::Window(window) => Some(window),
                Subject::Screen(_) => None,
            })
    }

    /// The windows being shared or recorded, as `shared` says of screens.
    fn shared_windows(&self) -> impl Iterator<Item = WindowId> {
        let windows = self.takings.iter().filter(|taking| taking.asked > 1);
        windows.filter_map(|taking| match taking.subject {
            Subject::Window(window) => Some(window),
            Subject::Screen(_) => None,
        })
    }

    /// The four sides of the line round a screen or a window, while it is
    /// shared, each where it goes from its corner.
    pub(crate) fn edges(&self, of: &Subject) -> impl Iterator<Item = &Side> {
        let edges = self.edges.iter().filter(move |(lined, ..)| lined == of);
        edges.flat_map(|(.., sides)| sides)
    }

    /// Forgets how the mark was painted, for a theme that has changed.
    pub(crate) fn repaint(&mut self) {
        self.marks.clear();
    }

    /// When the mark next goes from a screen.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        self.fading.iter().map(|(_, until)| *until).min()
    }

    /// Whether a program following the pointer takes pictures of it.
    pub(crate) fn pointer_wanted(&self) -> bool {
        self.following
            .iter()
            .any(|following| following.session.is_some())
    }

    /// How many pictures programs have asked for and not yet been given.
    pub(crate) fn asked(&self) -> usize {
        let asked = self.shots.iter().filter(|shot| shot.stage == Stage::Asked);
        asked.count()
    }

    /// The drawings of a screen from which pictures have been asked for.
    pub(crate) fn wanted(&self, output: &Output) -> Vec<Pass> {
        let mut passes = Vec::new();
        let asked = self.shots.iter().filter(|shot| shot.stage == Stage::Asked);
        for shot in asked {
            let taking = self.takings.iter();
            let mut taking = taking.filter(|taking| taking.session == shot.session);
            let pass = taking
                .find(|taking| taking.output == *output)
                .map(Taking::pass);
            passes.extend(pass.filter(|pass| !passes.contains(pass)));
        }
        passes
    }

    /// What a window is in pictures of it while it is private, as large
    /// as it is.
    pub(crate) fn blank(&self, window: WindowId) -> Option<&SolidColorBuffer> {
        let of = Subject::Window(window);
        let taking = self.takings.iter().find(|taking| taking.subject == of);
        taking.map(|taking| &taking.blank)
    }

    /// The pictures to take now from a drawing of a screen, given what is
    /// in it: those that are a program's first, and those for which
    /// something has changed since its last.
    pub(crate) fn due<E: Element>(
        &mut self,
        output: &Output,
        pass: Pass,
        elements: &[E],
    ) -> Vec<Due> {
        let mut due = Vec::new();
        for taking in &mut self.takings {
            let asked = self
                .shots
                .iter()
                .position(|shot| shot.stage == Stage::Asked && shot.session == taking.session);
            let here = taking.output == *output && taking.pass() == pass;
            let Some(shot) = asked.filter(|_| here) else {
                continue;
            };
            let changed = taking.tracker.damage_output(1, elements).ok();
            let changed = changed.and_then(|(damage, _)| damage.cloned());
            // What has changed can hold rectangles with nothing in them, as
            // where a program says an empty part of it is opaque, which
            // Firefox does. Nothing has changed there: told so, a program
            // would say it back as what is stale in its buffer, which the
            // protocol forbids, and nothing is to be read from it.
            let changed = changed.map(|mut damage| {
                damage.retain(|part| !part.is_empty());
                damage
            });
            let changed = changed.filter(|damage| !damage.is_empty()).map(joined);
            let damage = if taking.taken {
                changed
            } else {
                Some(vec![Rectangle::from_size(taking.size)])
            };
            let size = taking.size;
            let whole = Rectangle::from_size(size);
            let stale = self.shots[shot].stale.iter();
            due.extend(damage.map(|damage| {
                let write = damage.iter().chain(stale);
                let write = write.filter_map(|part| part.intersection(whole)).collect();
                let write = joined(write);
                Due {
                    shot,
                    damage,
                    write,
                    size,
                }
            }));
        }
        due
    }

    /// What of the drawing has to be read to give the pictures due: all
    /// that any of them writes, as one rectangle. Nothing, if none writes
    /// anything.
    pub(crate) fn reading(due: &[Due]) -> Option<Rectangle<i32, Physical>> {
        let parts = due.iter().flat_map(|due| due.write.iter().copied());
        parts.reduce(Rectangle::merge)
    }

    /// Gives programs the pictures that were due, writing into each only
    /// what it needs. `pixels` is the part of the drawing `read` says, four
    /// bytes to a pixel as red, green, blue and one to spare; or nothing,
    /// if it could not be read.
    pub(crate) fn hand(
        &mut self,
        due: Vec<Due>,
        pixels: Option<&[u8]>,
        read: Rectangle<i32, Physical>,
        clock: Duration,
    ) {
        let across = |pixels: i32| usize::try_from(pixels).unwrap_or_default();
        // A row of what was read.
        let row = across(read.size.w) * 4;
        let pixels = pixels.unwrap_or_default();
        for Due {
            shot: index,
            damage,
            write,
            size,
        } in due
        {
            let size = (across(size.w), across(size.h));
            let shot = &mut self.shots[index];
            shot.stage = Stage::Over;
            let buffer = shot.buffer.as_ref();
            // Written in the form the program chose of those it was offered.
            let format = buffer
                .and_then(|buffer| with_buffer_contents(buffer, |_, _, data| data.format).ok());
            let format =
                format.filter(|format| [Format::Argb8888, Format::Xrgb8888].contains(format));
            let see_through = format == Some(Format::Argb8888);
            let written = write.iter().all(|part| {
                let (x, y) = (across(part.loc.x), across(part.loc.y));
                let (wide, high) = (across(part.size.w), across(part.size.h));
                // Where the part is in what was read, which holds it.
                let (left, top) = (
                    across(part.loc.x - read.loc.x),
                    across(part.loc.y - read.loc.y),
                );
                self.scratch.clear();
                for line in top..top + high {
                    let start = line * row + left * 4;
                    let from = pixels.get(start..start + wide * 4).unwrap_or_default();
                    turn(from, &mut self.scratch, see_through);
                }
                let part = (x, y, wide, high);
                buffer.zip(format).is_some_and(|(buffer, format)| {
                    self.files
                        .write_part(buffer, format, size, part, &self.scratch)
                })
            });
            self.finish(index, written.then_some(damage), clock);
        }
    }

    /// What a picture of a window by itself `size` pixels large is drawn
    /// in: the one the last was drawn in, if it is as large, or a new one.
    /// Nothing, if none can be made.
    pub(crate) fn alone<R, P>(
        &mut self,
        renderer: &mut R,
        size: Size<i32, Physical>,
    ) -> Option<&mut P>
    where
        R: Offscreen<P>,
        P: Held,
    {
        let size = Size::<i32, Buffer>::from((size.w, size.h));
        let kept = self.alone.as_ref().is_some_and(|(made, _)| *made == size);
        if !kept {
            let made = renderer.create_buffer(Fourcc::Abgr8888, size).ok();
            self.alone = made.map(|made| (size, Box::new(made) as Box<dyn Held>));
        }
        let held = self
            .alone
            .as_mut()
            .map(|(_, held)| &mut **held as &mut dyn Any);
        held.and_then(<dyn Any>::downcast_mut)
    }

    /// The pictures due that are to be drawn into memory of the graphics
    /// card, with what each is drawn into, and those to be written into
    /// shared memory. Memory of the card not of the size the pictures are
    /// now, as memory asked to hold one before they changed size is, goes
    /// with the rest, where it cannot be written and the picture fails: it
    /// could hold a smaller picture, which the program would take for one
    /// of the size it made it to, and which the compositor would take for
    /// the first of the new size, after which it waits for a change.
    pub(crate) fn split(&self, due: Vec<Due>) -> (Vec<(Due, Dmabuf)>, Vec<Due>) {
        let mut on_card = Vec::new();
        let mut in_memory = Vec::new();
        for due in due {
            let buffer = self.shots[due.shot].buffer.as_ref();
            let card = buffer.and_then(|buffer| get_dmabuf(buffer).ok()).cloned();
            let card = card.filter(|card| {
                let made = card.size();
                (made.w, made.h) == (due.size.w, due.size.h)
            });
            match card {
                Some(card) => on_card.push((due, card)),
                None => in_memory.push(due),
            }
        }
        (on_card, in_memory)
    }

    /// Gives a program a picture drawn into the memory of the graphics
    /// card, if it could be.
    pub(crate) fn give(&mut self, due: Due, drawn: bool, clock: Duration) {
        self.shots[due.shot].stage = Stage::Over;
        self.finish(due.shot, drawn.then_some(due.damage), clock);
    }

    /// Tells a program its picture has been taken, and what changed in it:
    /// or, without that, that it could not be put in what it was given.
    fn finish(&mut self, index: usize, damage: Option<Damage>, clock: Duration) {
        let shot = &self.shots[index];
        let Some(damage) = damage else {
            shot.frame.failed(FailureReason::BufferConstraints);
            return;
        };
        let taking = self.takings.iter_mut();
        for taking in taking.filter(|taking| taking.session == shot.session) {
            taking.taken = true;
        }
        shot.frame.transform(Transform::Normal);
        for part in damage {
            shot.frame
                .damage(part.loc.x, part.loc.y, part.size.w, part.size.h);
        }
        ready(&shot.frame, clock);
    }

    /// Has a program take no more pictures through this.
    fn end(&mut self, session: &ExtImageCopyCaptureSessionV1) {
        let following = self.following.iter_mut();
        for following in following.filter(|following| following.session.as_ref() == Some(session)) {
            following.session = None;
        }
        let ended = self
            .takings
            .extract_if(.., |taking| taking.session == *session);
        self.ended.extend(ended.map(|taking| taking.output));
    }
}

impl Compositor {
    /// What a window is called in the list of windows a taskbar is given,
    /// which is how a program says which window it wants a picture of.
    /// Empty for one that is not in it.
    pub(crate) fn handle_of(&self, window: WindowId) -> String {
        let mapped = self.windows.iter().find(|mapped| mapped.id == window);
        mapped
            .map(|mapped| mapped.listed.identifier())
            .unwrap_or_default()
    }

    /// Whether a program is taking pictures of a screen, or was a moment
    /// ago: whether the mark that says so is on it.
    #[must_use]
    pub fn captured(&self, output: &Output) -> bool {
        self.capture.marks(output)
    }

    /// Where the pointer's position is on a screen, in its pixels from its
    /// top left corner, or in a picture of a window, if it is over it.
    fn pointed(&self, over: &Subject) -> Option<Point<i32, Physical>> {
        let placed = match over {
            Subject::Screen(output) => {
                let head = self.head(output);
                head.map(|head| (head.area(), head.scale.factor()))
            }
            Subject::Window(window) => self.pictured(*window),
        };
        let over = placed.filter(|(area, _)| area.to_f64().contains(self.pointer_location));
        over.map(|(area, scale)| {
            let from = self.pointer_location - area.loc.to_f64();
            from.to_physical(scale).to_i32_round()
        })
    }

    /// Where on the desktop a picture of a window by itself is of, and at
    /// what scale it is drawn, while it is shown. Nothing, if it is not.
    pub(crate) fn pictured(&self, window: WindowId) -> Option<(Rectangle<i32, Logical>, f64)> {
        let shown = self.scene.iter().any(|shown| shown.id == window);
        let portrayed = self.portrayed(window).filter(|_| shown);
        portrayed.map(|(area, head)| (area, head.scale.factor()))
    }

    /// Where on the desktop all of a picture of a window by itself is, as
    /// it would be shown wherever it is: its frame, all it draws, and as
    /// far round as the shadow it casts falls, with focus or without, so
    /// that the picture is one size whichever; and the screen it is drawn
    /// for, the one most of its frame is on, or the first. Nothing, if it
    /// has gone.
    pub(crate) fn portrayed(&self, window: WindowId) -> Option<(Rectangle<i32, Logical>, &Head)> {
        let mapped = self.windows.iter().find(|mapped| mapped.id == window);
        let framed = mapped.zip(self.desktop.frame_of(window));
        framed.and_then(|(mapped, frame)| {
            let head = self.portrait_head(frame.geometry);
            head.map(|head| (self.portrait_area(mapped, &frame), head))
        })
    }

    /// Where on the desktop all of a picture of `mapped` is, in `frame`.
    fn portrait_area(&self, mapped: &Mapped, frame: &Frame<'_>) -> Rectangle<i32, Logical> {
        let rectangle = |(x, y, width, height): Area| {
            let size = (width.cast_signed(), height.cast_signed());
            Rectangle::<i32, Logical>::new((x, y).into(), size.into())
        };
        let outer = frame.geometry;
        let outer = (
            outer.origin.x,
            outer.origin.y,
            outer.size.width,
            outer.size.height,
        );
        let mut area = rectangle(outer);
        if !frame.standing.shaded {
            let client = frame.client().origin;
            // What it draws beyond its frame, as a shadow of its own, is in
            // the picture as far as a shadow reaches and no further: a part
            // of it placed far off would make the picture as large as the
            // distance.
            let reach = Point::from((PORTRAIT_REACH, PORTRAIT_REACH));
            let room = Size::from((2 * PORTRAIT_REACH, 2 * PORTRAIT_REACH));
            let around = Rectangle::new(area.loc - reach, area.size + room);
            let drawn = mapped.window.bbox();
            let at = Point::from((client.x, client.y)) - surfaces::proper(&mapped.window).loc
                + drawn.loc;
            let drawn = Rectangle::new(at, drawn.size).intersection(around);
            area = drawn.map_or(area, |drawn| area.merge(drawn));
        }
        // A window as large as it can be, or larger, casts none.
        let cast = frame.decoration.is_some() && !frame.fullscreen && !frame.maximized;
        let theme = &self.config().theme;
        let focus = [States::NONE, States::NONE.when(State::Focused, true)];
        let shadows = focus.map(|states| theme.style(Part::Window, states).shadow);
        let falls = shadows
            .iter()
            .filter_map(|shadow| omorfos_ui::falls(shadow, outer));
        for falls in falls.filter(|_| cast) {
            area = area.merge(rectangle(falls));
        }
        area
    }

    /// The screen a picture of a window whose frame is at `geometry` is
    /// drawn for: the one most of it is on, or the first.
    pub(crate) fn portrait_head(&self, geometry: Rect) -> Option<&Head> {
        self.head_for(geometry).or(self.primary_head())
    }

    /// Where what pictures are taken of stands: a screen where it is, and
    /// a window on the screen that shows it, or on the one that comes first
    /// if none
    /// does, as large as it is, however large that screen, up to `LARGEST`.
    /// Nothing, if it has gone.
    fn stands(&self, subject: &Subject) -> Option<Standing> {
        match subject {
            Subject::Screen(output) => {
                let head = self.head(output);
                head.map(|head| (head.output.clone(), head.upright(), head.scale.factor()))
            }
            Subject::Window(window) => self.portrayed(*window).map(|(area, head)| {
                let scale = head.scale.factor();
                let size = area.size;
                let size: Size<i32, Physical> = size.to_f64().to_physical(scale).to_i32_round();
                let size = Size::from((size.w.clamp(1, LARGEST), size.h.clamp(1, LARGEST)));
                (head.output.clone(), size, scale)
            }),
        }
    }

    /// Has every picture the program of process `pid` is taking stop, as
    /// the user asked (ADR 114): it is told so as what is taken is next
    /// kept in step. A program a screen is shared with through PipeWire
    /// is stopped by stopping what shares it, the portal, and with it
    /// every other program it shares with, as which of them a picture is
    /// for is not known here.
    pub(crate) fn stop_capturing(&mut self, pid: u32) {
        let recorders = self.capture.recording.now.iter();
        let sharers =
            recorders.filter(|recorder| recorder.kind == Recorded::Screen && recorder.pid == pid);
        let sharers: Vec<u32> = sharers.filter_map(|recorder| recorder.through).collect();
        self.capture.stopping.push(pid);
        self.capture.stopping.extend(sharers);
    }

    /// Whether the program of `client` has been asked to stop taking
    /// pictures since what is taken was last kept in step.
    fn stopping(&self, client: Option<Client>) -> bool {
        let pid = client.and_then(|client| self.process(&client));
        pid.is_some_and(|pid| self.capture.stopping.contains(&pid))
    }

    /// For each taking, whether its program was asked to stop: those it is,
    /// and the asking is done with.
    fn stopped_takings(&mut self) -> Vec<bool> {
        let takings = self.capture.takings.iter();
        let stopped = takings.map(|taking| self.stopping(taking.session.client()));
        let stopped = stopped.collect();
        self.capture.stopping.clear();
        stopped
    }

    /// What the program of process `pid` shares what it takes with, through
    /// PipeWire, as the portal shares a screen with a browser: those
    /// programs, or, with none, the program itself.
    pub(crate) fn seers(&self, pid: Option<u32>) -> Vec<Option<u32>> {
        let recorders = self.capture.recording.now.iter();
        let through = recorders.filter(|recorder| {
            recorder.kind == Recorded::Screen
                && recorder.through.is_some_and(|through| Some(through) == pid)
        });
        let seers: Vec<Option<u32>> = through.map(|recorder| Some(recorder.pid)).collect();
        if seers.is_empty() { vec![pid] } else { seers }
    }

    /// What programs taking pictures may be stopped, each once: the
    /// process, and what it is called, by the programs it shares with.
    fn stoppable(&self) -> Vec<(u32, String)> {
        let mut stoppable: Vec<(u32, String)> = Vec::new();
        for head in &self.heads {
            for (client, _) in self.capture.takers(&head.output) {
                let pid = self.process(&client);
                let new = pid.filter(|pid| stoppable.iter().all(|(known, _)| known != pid));
                let named = new.map(|pid| {
                    let seers = self.seers(Some(pid)).into_iter();
                    let names: Vec<String> = seers
                        .map(|seer| self.called.program(&self.words, seer))
                        .collect();
                    (pid, names.join(", "))
                });
                stoppable.extend(named);
            }
        }
        stoppable
    }

    /// The rows of the menu of what is taking pictures: a row for each
    /// program, which stops it (ADR 114).
    pub(crate) fn capturing_items(&self) -> Vec<omorfos_core::Item<omorfos_config::Action>> {
        let rows = self.stoppable().into_iter().map(|(pid, program)| {
            let label = self
                .words
                .say("stop-taking", &[("program", Value::Words(&program))]);
            omorfos_core::Item::Entry {
                label,
                action: omorfos_config::Action::StopCapturing(pid),
                mark: omorfos_core::Mark::Blank,
                keys: Vec::new(),
            }
        });
        rows.collect()
    }

    /// Says once that a program has begun sharing a screen or a window,
    /// named as what it shares with is: taking picture after picture of
    /// it, not one as a screenshot does (ADR 114). And has the state told
    /// anew when what takes pictures or what records has changed.
    fn note_takers(&mut self, now: Instant) {
        let takings = self
            .capture
            .takings
            .iter()
            .filter(|taking| taking.asked > 1);
        let pids = takings.map(|taking| {
            taking
                .session
                .client()
                .and_then(|client| self.process(&client))
        });
        let mut sharing: Vec<Option<u32>> = Vec::new();
        for seer in pids.flat_map(|pid| self.seers(pid)) {
            if !sharing.contains(&seer) {
                sharing.push(seer);
            }
        }
        let begun: Vec<Option<u32>> = sharing
            .iter()
            .filter(|seer| !self.capture.sharing.contains(seer))
            .copied()
            .collect();
        for seer in begun {
            let program = self.called.program(&self.words, seer);
            let said = self
                .words
                .say("begun-taking", &[("program", Value::Words(&program))]);
            self.told(&said, now);
        }
        self.capture.sharing = sharing;
        let takings = self.capture.takings.iter();
        let takers = takings.map(|taking| {
            let pid = taking
                .session
                .client()
                .and_then(|client| self.process(&client));
            let window = matches!(taking.subject, Subject::Window(_));
            (pid, taking.output.clone(), window)
        });
        let seen = (takers.collect(), self.capture.recording.now.clone());
        if seen != self.capture.seen {
            self.capture.seen = seen;
            self.changes += 1;
        }
    }

    /// Keeps pictures in step with everything else: a program taking
    /// pictures of what has gone is told it has stopped, one whose screen
    /// or window has changed size is told the new size, and nothing is
    /// given while the session is locked. Sees to the mark.
    pub(crate) fn settle_capture(&mut self, now: Instant) {
        let subjects = self.capture.takings.iter();
        let standing: Vec<_> = subjects
            .map(|taking| self.stands(&taking.subject))
            .collect();
        self.settle_following();
        let veiled = color(
            self.config()
                .theme
                .style(Part::Capture, States::NONE)
                .ground(),
        );
        let locked = self.is_locked();
        // What the user has asked to stop is gone, as what it took would be.
        let stopped = self.stopped_takings();
        let capture = &mut self.capture;
        let mut standing = standing.into_iter().zip(stopped);
        let gone = capture.takings.extract_if(.., |taking| {
            let (stands, stopped) = standing.next().unwrap_or_default();
            let stands = stands.filter(|_| !stopped);
            let gone = stands.is_none();
            // What has gone is left as it stood, to be told it has stopped.
            let stands = stands.unwrap_or((taking.output.clone(), taking.size, taking.scale));
            taking.stand(stands, capture.gpu.as_ref());
            taking.blank.update(taking.size.to_logical(1), veiled);
            gone
        });
        for taking in gone.collect::<Vec<_>>() {
            taking.session.stopped();
            capture.ended.push(taking.output);
        }
        // A picture asked for that will not be taken is said to have failed.
        for shot in &mut capture.shots {
            let following = capture.following.iter();
            let followed = following
                .filter_map(|following| following.session.as_ref())
                .any(|session| *session == shot.session);
            let live = followed
                || capture
                    .takings
                    .iter()
                    .any(|taking| taking.session == shot.session);
            if shot.stage == Stage::Asked && (locked || !live) {
                shot.stage = Stage::Over;
                let stopped = FailureReason::Stopped;
                shot.frame.failed(if live {
                    FailureReason::Unknown
                } else {
                    stopped
                });
            }
        }
        let ended = capture.ended.drain(..);
        capture
            .fading
            .extend(ended.map(|output| (output, now + LINGER)));
        capture.fading.retain(|(_, until)| *until > now);

        let wanted = self
            .heads
            .iter()
            .map(|head| (head.scale, self.signs(&head.output)));
        let wanted = wanted
            .filter(|(scale, signs)| signs.any() && self.capture.mark(*scale, *signs).is_none());
        let wanted: Vec<(Scale, Signs)> = wanted.collect();
        for (scale, signs) in wanted {
            let theme = &self.config().theme;
            let mark = Painted::new(&paint::capture_mark(theme, scale, signs));
            self.capture.marks.push(((scale, signs), mark));
        }
        // A line round each screen and each window that is shared, made
        // again only when its size or the look of the line changes. A
        // window's goes round its frame.
        let line = self.config().theme.style(Part::CaptureBorder, States::NONE);
        let line = line.border.top;
        let screens = self
            .heads
            .iter()
            .filter(|head| self.capture.shared(&head.output));
        let screens = screens.map(|head| (Subject::Screen(head.output.clone()), head.area().size));
        let windows = self.capture.shared_windows().filter_map(|window| {
            let shown = self.scene.iter().find(|shown| shown.id == window);
            shown.map(|shown| {
                let size = (shown.outer.size.width, shown.outer.size.height);
                let size = (size.0.cast_signed(), size.1.cast_signed());
                (Subject::Window(window), Size::from(size))
            })
        });
        let wanted = screens.chain(windows).filter(|_| line.width > 0);
        let wanted: Vec<(Subject, Edge)> = wanted
            .map(|(of, size)| (of, (size, line.width, line.color)))
            .collect();
        let edges = &mut self.capture.edges;
        edges.retain(|(of, edge, _)| wanted.contains(&(of.clone(), *edge)));
        for (of, edge) in wanted {
            if !edges
                .iter()
                .any(|(lined, made, _)| *lined == of && *made == edge)
            {
                edges.push((of, edge, sides(edge)));
            }
        }
        self.note_takers(now);
    }

    /// What the mark on a screen shows a sign of: pictures taken of it, and
    /// a microphone or a camera recorded from, which shows on every screen.
    pub(crate) fn signs(&self, output: &Output) -> Signs {
        let recording = &self.capture.recording;
        Signs {
            screen: self.capture.marks(output),
            sound: recording.any(&[Recorded::Microphone, Recorded::Sound]),
            camera: recording.any(&[Recorded::Camera]),
        }
    }

    /// Keeps programs following the pointer in step: one over a screen that
    /// has gone is told there will be no more pictures; the rest are told
    /// where the pointer is, and given a picture of it that is new, unless
    /// the session is locked: then they are told it has left, and nothing
    /// more until it is unlocked.
    pub(crate) fn settle_following(&mut self) {
        let following = self.capture.following.iter();
        let there: Vec<_> = following
            .map(|following| {
                // As does one whose program the user has asked to stop.
                let stopped = self.stopping(following.cursor.client());
                self.stands(&following.over).is_some() && !stopped
            })
            .collect();
        // One following the pointer over a screen or a window that has
        // gone is told there will be no more pictures of it.
        let mut there = there.into_iter();
        let gone = self
            .capture
            .following
            .extract_if(.., |_| !there.next().unwrap_or(false));
        for following in gone.collect::<Vec<_>>() {
            if following.at.is_some() {
                following.cursor.leave();
            }
            following
                .session
                .iter()
                .for_each(ExtImageCopyCaptureSessionV1::stopped);
        }
        let locked = self.is_locked();
        // While locked, the pointer is over the lock screen, of which
        // nothing is given: it is as if it were over nothing captured.
        let following = self.capture.following.iter();
        let pointed: Vec<_> = following
            .map(|following| self.pointed(&following.over).filter(|_| !locked))
            .collect();
        // A program following the pointer is told where it is, and given
        // a picture of it that is new.
        let clock = self.clock();
        let (picture, settled, capture) = self.pointer_picture();
        let ours = picture.map(|picture| (&picture.bytes[..], picture.pixels));
        for (following, at) in capture.following.iter_mut().zip(pointed) {
            following.tell(at, picture.map(|picture| picture.tip));
        }
        let serial = picture.map_or(0, |picture| picture.serial);
        for shot in &mut capture.shots {
            let mut following = capture.following.iter_mut();
            let of = following.find(|following| following.session.as_ref() == Some(&shot.session));
            let new = of.filter(|following| following.given != Some(serial));
            let asked = shot.stage == Stage::Asked && !locked && settled;
            let Some(following) = new.filter(|_| asked) else {
                continue;
            };
            shot.stage = Stage::Over;
            let boxed = boxed(ours);
            let size = (POINTER as usize, POINTER as usize);
            let buffer = shot.buffer.as_ref();
            let files = &mut capture.files;
            let written =
                buffer.is_some_and(|buffer| files.write(buffer, Format::Argb8888, size, &boxed));
            if !written {
                shot.frame.failed(FailureReason::BufferConstraints);
                continue;
            }
            following.given = Some(serial);
            let whole = POINTER.cast_signed();
            shot.frame.transform(Transform::Normal);
            shot.frame.damage(0, 0, whole, whole);
            ready(&shot.frame, clock);
        }
    }

    /// Starts a program taking pictures of what `source` stands for, if
    /// it may and the screen is still there.
    fn take(
        &mut self,
        client: &Client,
        session: ExtImageCopyCaptureSessionV1,
        source: &ExtImageCaptureSourceV1,
        pointer: bool,
    ) {
        let may = Self::roles(Some(client)).has(Roles::CAPTURE);
        if !may {
            self.refuse(Some(client), Asked::Capture);
        }
        let subject = source.data::<Option<Subject>>().cloned().flatten();
        let subject = subject.filter(|_| may);
        let stands = subject.as_ref().and_then(|subject| self.stands(subject));
        let Some((subject, stands)) = subject.zip(stands) else {
            session.stopped();
            return;
        };
        let taking = Taking::of(
            session,
            (subject, pointer),
            stands,
            self.capture.gpu.as_ref(),
        );
        self.capture.takings.push(taking);
    }

    /// Starts a program following the pointer over the screen or the
    /// window `source` stands for, if it may. Over what has gone, it is not
    /// followed.
    fn follow(
        &mut self,
        client: &Client,
        cursor: ExtImageCopyCaptureCursorSessionV1,
        source: &ExtImageCaptureSourceV1,
    ) {
        let may = Self::roles(Some(client)).has(Roles::CAPTURE);
        if !may {
            self.refuse(Some(client), Asked::Pointer);
        }
        let subject = source.data::<Option<Subject>>().cloned().flatten();
        let subject = subject.filter(|_| may);
        let over = subject.filter(|subject| self.stands(subject).is_some());
        self.capture.following.extend(over.map(|over| Following {
            cursor,
            over,
            session: None,
            at: None,
            tip: None,
            given: None,
        }));
    }
}

impl GlobalDispatch<ExtForeignToplevelImageCaptureSourceManagerV1, ()> for Compositor {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        manager: New<ExtForeignToplevelImageCaptureSourceManagerV1>,
        (): &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(manager, ());
    }

    fn can_view(client: Client, (): &()) -> bool {
        Self::outside(&client)
    }
}

impl Dispatch<ExtForeignToplevelImageCaptureSourceManagerV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ExtForeignToplevelImageCaptureSourceManagerV1,
        request: WindowSourceRequest,
        (): &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let WindowSourceRequest::CreateSource {
            source,
            toplevel_handle,
        } = request
        {
            // A window is named by its entry in the list of windows, which
            // only a program that is told what windows there are has.
            let listed = ForeignToplevelHandle::from_resource(&toplevel_handle);
            let listed = listed.map(|listed| listed.identifier());
            let mut windows = state.windows.iter();
            let window = windows.find(|mapped| Some(mapped.listed.identifier()) == listed);
            data_init.init(source, window.map(|mapped| Subject::Window(mapped.id)));
        }
    }
}

impl GlobalDispatch<ExtOutputImageCaptureSourceManagerV1, ()> for Compositor {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        manager: New<ExtOutputImageCaptureSourceManagerV1>,
        (): &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(manager, ());
    }

    fn can_view(client: Client, (): &()) -> bool {
        Self::outside(&client)
    }
}

impl Dispatch<ExtOutputImageCaptureSourceManagerV1, ()> for Compositor {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtOutputImageCaptureSourceManagerV1,
        request: SourceRequest,
        (): &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let SourceRequest::CreateSource { source, output } = request {
            let screen = Output::from_resource(&output).map(Subject::Screen);
            data_init.init(source, screen);
        }
    }
}

impl Dispatch<ExtImageCaptureSourceV1, Option<Subject>> for Compositor {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtImageCaptureSourceV1,
        _: <ExtImageCaptureSourceV1 as Resource>::Request,
        _: &Option<Subject>,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        // All that can be done with one is to let go of it.
    }
}

impl GlobalDispatch<ExtImageCopyCaptureManagerV1, ()> for Compositor {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        manager: New<ExtImageCopyCaptureManagerV1>,
        (): &(),
        data_init: &mut DataInit<'_, Self>,
    ) {
        data_init.init(manager, ());
    }

    fn can_view(client: Client, (): &()) -> bool {
        Self::outside(&client)
    }
}

impl Dispatch<ExtImageCopyCaptureManagerV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        client: &Client,
        _: &ExtImageCopyCaptureManagerV1,
        request: ManagerRequest,
        (): &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        match request {
            ManagerRequest::CreateSession {
                session,
                source,
                options,
            } => {
                let session = data_init.init(session, ());
                let options = options.into_result().unwrap_or(Options::empty());
                let pointer = options.contains(Options::PaintCursors);
                state.take(client, session, &source, pointer);
            }
            ManagerRequest::CreatePointerCursorSession {
                session, source, ..
            } => {
                let cursor = data_init.init(session, ());
                state.follow(client, cursor, &source);
            }
            _ => {}
        }
    }
}

impl Dispatch<ExtImageCopyCaptureCursorSessionV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        cursor: &ExtImageCopyCaptureCursorSessionV1,
        request: CursorRequest,
        (): &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let CursorRequest::GetCaptureSession { session } = request {
            let session = data_init.init(session, ());
            let following = state.capture.following.iter_mut();
            let mut following = following.filter(|following| following.cursor == *cursor);
            match following.next() {
                Some(following) if following.session.is_some() => {
                    let said = "pictures of the pointer are asked for already";
                    cursor.post_error(CursorError::DuplicateSession, said);
                }
                // Pictures of the pointer are as large as any pointer, and
                // see through where it is not.
                Some(following) => {
                    session.buffer_size(POINTER, POINTER);
                    session.shm_format(Format::Argb8888);
                    session.done();
                    following.session = Some(session);
                }
                // A program that may not follow the pointer, or not over
                // what it named, is told there will be no pictures.
                None => session.stopped(),
            }
        }
    }

    fn destroyed(
        state: &mut Self,
        _: ClientId,
        cursor: &ExtImageCopyCaptureCursorSessionV1,
        (): &(),
    ) {
        let following = &mut state.capture.following;
        following.retain(|following| following.cursor != *cursor);
    }
}

impl Dispatch<ExtImageCopyCaptureSessionV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        session: &ExtImageCopyCaptureSessionV1,
        request: SessionRequest,
        (): &(),
        _: &DisplayHandle,
        data_init: &mut DataInit<'_, Self>,
    ) {
        if let SessionRequest::CreateFrame { frame } = request {
            let frame = data_init.init(frame, ());
            let shots = &mut state.capture.shots;
            if shots.iter().any(|shot| shot.session == *session) {
                let said = "the picture before this one has not been let go of";
                session.post_error(SessionError::DuplicateFrame, said);
            }
            shots.push(Shot {
                frame,
                session: session.clone(),
                buffer: None,
                stale: Vec::new(),
                stage: Stage::Open,
            });
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, session: &ExtImageCopyCaptureSessionV1, (): &()) {
        state.capture.end(session);
    }
}

impl Dispatch<ExtImageCopyCaptureFrameV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        frame: &ExtImageCopyCaptureFrameV1,
        request: FrameRequest,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let shots = &mut state.capture.shots;
        let open = shots.iter_mut().find(|shot| shot.frame == *frame);
        let Some(shot) = open.filter(|shot| shot.stage == Stage::Open) else {
            if !matches!(request, FrameRequest::Destroy) {
                let said = "the picture has been asked for already";
                frame.post_error(FrameError::AlreadyCaptured, said);
            }
            return;
        };
        match request {
            FrameRequest::AttachBuffer { buffer } => shot.buffer = Some(buffer),
            FrameRequest::DamageBuffer {
                x,
                y,
                width,
                height,
            } => {
                // What the program says is out of date in its buffer is
                // written with the picture, as well as what has changed.
                if x < 0 || y < 0 || width <= 0 || height <= 0 {
                    let said = "what is stale in a buffer cannot lie outside it or be nothing";
                    frame.post_error(FrameError::InvalidBufferDamage, said);
                }
                let part = Rectangle::new((x, y).into(), (width, height).into());
                shot.stale.push(part);
            }
            FrameRequest::Capture if shot.buffer.is_none() => {
                frame.post_error(FrameError::NoBuffer, "there is nothing to take it in");
            }
            FrameRequest::Capture => {
                shot.stage = Stage::Asked;
                let takings = state.capture.takings.iter_mut();
                for taking in takings.filter(|taking| taking.session == shot.session) {
                    taking.asked = taking.asked.saturating_add(1).min(2);
                }
            }
            _ => {}
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, frame: &ExtImageCopyCaptureFrameV1, (): &()) {
        state.capture.shots.retain(|shot| shot.frame != *frame);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pixels_read_red_first_are_given_blue_first_and_solid_unless_see_through() {
        let mut turned = vec![9];
        turn(&[1, 2, 3, 4, 10, 20, 30, 40, 99], &mut turned, false);
        assert_eq!(turned, [9, 3, 2, 1, 255, 30, 20, 10, 255]);
        let mut turned = Vec::new();
        turn(&[1, 2, 3, 4, 10, 20, 30, 40], &mut turned, true);
        assert_eq!(turned, [3, 2, 1, 4, 30, 20, 10, 40]);
    }

    fn part(x: i32, y: i32, width: i32, height: i32) -> Rectangle<i32, Physical> {
        Rectangle::new((x, y).into(), (width, height).into())
    }

    #[test]
    fn a_few_parts_are_kept_as_they_are() {
        let few: Damage = (0..16).map(|each| part(each * 10, 0, 1, 1)).collect();
        assert_eq!(joined(few.clone()), few);
    }

    #[test]
    fn many_parts_in_a_few_rows_are_joined_row_by_row() {
        // Twenty dots along each of two rows, the second overlapping a tall
        // part in the middle of the first.
        let mut many: Damage = (0..20).map(|each| part(each * 10, 5, 1, 1)).collect();
        many.extend((0..20).map(|each| part(each * 10 + 3, 100, 2, 1)));
        many.push(part(50, 0, 1, 10));
        assert_eq!(joined(many), [part(0, 0, 191, 10), part(3, 100, 192, 1)]);
    }

    #[test]
    fn many_rows_are_joined_where_least_far_apart_into_a_few() {
        // Thirty-two rows, every other one further from the next.
        let rows = (0..32).map(|row| row * 10 - (row % 2) * 3);
        let many: Damage = rows.map(|y| part(0, y, 4, 1)).collect();
        let joined = joined(many.clone());
        assert_eq!(joined.len(), MANY);
        // Each pair of rows nearer each other is joined, and none further.
        let pairs: Damage = (0..16).map(|pair| part(0, pair * 20, 4, 8)).collect();
        assert_eq!(joined, pairs);
        assert!(
            many.iter()
                .all(|part| joined.iter().any(|joined| joined.contains_rect(*part)))
        );
    }
}
