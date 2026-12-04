//! What is pasted into a shell component's field, as it arrives from the
//! program that copied it.
//!
//! A component that has the keyboard is offered the clipboard as any
//! program with the keyboard is, through Wayland's own (ADR 82 and 119).
//! What it asks for is written into a pipe by the program that copied it,
//! whenever that program gets round to it; the component reads it as it
//! comes, never waiting on it, and takes only its first line.

use std::io::{self, PipeReader, Read};
use std::os::fd::{AsFd, BorrowedFd};
use std::sync::Mutex;

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::Proxy;
use wayland_client::protocol::wl_data_offer;

/// The forms of text a shell component asks for, the one it likes best
/// first.
pub const TEXTS: [&str; 3] = ["text/plain;charset=utf-8", "UTF8_STRING", "text/plain"];

/// The most of what is pasted that is read, in bytes: far more than a
/// field holds, and a program that gave more would keep it reading.
const LONGEST: usize = 4096;

/// The forms what is on the clipboard can be had in, as they are offered.
#[derive(Debug, Default)]
pub struct Forms(Mutex<Vec<String>>);

impl Forms {
    /// Notes a form offered by `event`, passing over what is only for
    /// dragging onto a surface.
    pub fn offered(&self, event: wl_data_offer::Event) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            // Only the Wayland client's thread ever holds it.
            let _ = self.0.lock().map(|mut forms| forms.push(mime_type));
        }
    }

    /// The forms offered so far.
    #[must_use]
    pub fn taken(&self) -> Vec<String> {
        self.0.lock().map_or_default(|forms| forms.clone())
    }
}

/// What is pasted, as far as it has arrived.
#[derive(Debug)]
pub struct Pasting {
    from: PipeReader,
    got: Vec<u8>,
}

impl Pasting {
    /// What arrives through `from`.
    #[must_use]
    pub const fn new(from: PipeReader) -> Self {
        Self {
            from,
            got: Vec::new(),
        }
    }

    /// Asks `copied` for what is on the clipboard, as text, if it can be
    /// had so; it is returned from [`Self::take`] once it has arrived.
    #[must_use]
    pub fn ask(copied: &wl_data_offer::WlDataOffer) -> Option<Self> {
        let forms = copied.data::<Forms>().map_or_default(Forms::taken);
        let text = TEXTS
            .into_iter()
            .find(|text| forms.iter().any(|form| form == text));
        // A pipe that cannot be made is nothing pasted.
        let piped = text.and_then(|text| io::pipe().ok().map(|pipe| (text, pipe)));
        piped.map(|(text, (from, to))| {
            copied.receive(text.to_owned(), to.as_fd());
            Self::new(from)
        })
    }

    /// What is waited on for more of it.
    #[must_use]
    pub fn source(&self) -> BorrowedFd<'_> {
        self.from.as_fd()
    }

    /// Takes in what has arrived, if anything has, without waiting.
    /// Returns what was pasted once all of it has arrived, or as much as
    /// is read of it: its first line, without what is not to be typed.
    pub fn take(&mut self) -> Option<String> {
        let mut ready = [PollFd::new(&self.from, PollFlags::IN)];
        let now = Timespec::default();
        // Something to read, or the end of it.
        if !poll(&mut ready, Some(&now)).is_ok_and(|ready| ready > 0) {
            return None;
        }
        let mut chunk = [0; 1024];
        // One that fails ends it as one that has ended does.
        let read = self.from.read(&mut chunk).unwrap_or(0);
        self.got.extend_from_slice(&chunk[..read]);
        chunk.fill(0);
        (read == 0 || self.got.len() >= LONGEST).then(|| typed(&self.got))
    }
}

impl Drop for Pasting {
    fn drop(&mut self) {
        // What was pasted may be a secret, and is not left in memory.
        self.got.fill(0);
    }
}

/// What is typed of `pasted`: its first line, without control characters.
fn typed(pasted: &[u8]) -> String {
    let pasted = String::from_utf8_lossy(pasted);
    let line = pasted.lines().next().unwrap_or_default();
    line.chars().filter(|c| !c.is_control()).collect()
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    #[test]
    fn what_is_pasted_arrives_as_it_is_written_and_is_typed_once_it_ends() {
        let (from, mut to) = io::pipe().unwrap();
        let mut pasting = Pasting::new(from);
        assert_eq!(pasting.take(), None, "nothing yet");
        to.write_all(b"fire").unwrap();
        assert_eq!(pasting.take(), None, "more may come");
        to.write_all(b"fox\tlater\nnot this").unwrap();
        drop(to);
        let typed = std::iter::from_fn(|| Some(pasting.take())).flatten().next();
        assert_eq!(typed.as_deref(), Some("firefoxlater"));
    }

    #[test]
    fn what_is_waited_on_wakes_once_something_arrives() {
        let (from, mut to) = io::pipe().unwrap();
        let pasting = Pasting::new(from);
        let waited = |pasting: &Pasting| {
            let source = pasting.source();
            let mut ready = [PollFd::new(&source, PollFlags::IN)];
            poll(&mut ready, Some(&Timespec::default())).unwrap()
        };
        assert_eq!(waited(&pasting), 0, "asleep");
        to.write_all(b"files").unwrap();
        assert_eq!(waited(&pasting), 1, "woken");
    }

    #[test]
    fn of_what_never_ends_only_so_much_is_read() {
        let (from, mut to) = io::pipe().unwrap();
        let mut pasting = Pasting::new(from);
        // More than is read of it, and the writer still there: it has not
        // ended.
        to.write_all(&[b'a'; 5000]).unwrap();
        let typed = (0..8).find_map(|_| pasting.take()).unwrap();
        assert_eq!(typed.len(), LONGEST);
    }

    #[test]
    fn what_is_not_text_is_typed_as_far_as_it_can_be() {
        assert_eq!(typed(b"na\xc3\xafve \xff!"), "naïve \u{fffd}!");
        assert_eq!(typed(b""), "");
        assert_eq!(typed(b"\r\nsecond"), "");
    }

    #[test]
    fn offered_forms_keep_mime_types_and_pass_over_drag_events() {
        use wayland_client::WEnum;
        use wayland_client::protocol::wl_data_device_manager::DndAction;

        let forms = Forms::default();
        forms.offered(wl_data_offer::Event::Offer {
            mime_type: "text/plain".to_owned(),
        });
        forms.offered(wl_data_offer::Event::Action {
            dnd_action: WEnum::Value(DndAction::Copy),
        });
        assert_eq!(forms.taken(), ["text/plain"]);
    }
}
