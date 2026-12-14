//! The terminal the face is shown in (ADR 137): its keys read raw, a key
//! at a time; its size, asked each time it is drawn, as a change of it
//! cannot be told without a handler of a signal, which needs `unsafe`;
//! and the wait for a key or the next reading, which is made on a thread of
//! its own. It is given back as it was found on every way out that a
//! program can see. A question that ends a process is answered as a box
//! that asks is (ADR 111): yes only once it has been on the screen half a
//! second with nothing typed.

use std::io::{self, PipeReader, Read, Write};
use std::os::fd::BorrowedFd;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use omorfos_i18n::Words;
use omorfos_ui::Answering;
use omorfos_ui::answering::ARMED_AFTER;
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::OFlags;
use rustix::termios::{self, OptionalActions, QueueSelector, Termios};

use crate::end::Answer;
use crate::face::{self, Did, Face};
use crate::keys::{Decoder, Key};
use crate::read::Units;
use crate::readings::{Readings, Reads, Taken, WARM_UP};
use crate::screen::{self, Glyphs, Screen, Size, Writing};

/// How long it is from one reading to the next.
pub(crate) const EVERY: Duration = Duration::from_secs(1);

/// The most bytes of keys read at once: more than any key is, and than a
/// few typed together.
const KEYS: usize = 64;

/// A question's answers, as the buttons of a box that asks are placed: the
/// one that keeps the process running, and the one that ends it.
const KEEP: usize = 0;
const END: usize = 1;

/// How a run keeps time: how often it reads the system, and how soon
/// after the first reading the second, and what says what time it is now,
/// which the tests hold still.
#[derive(Clone, Copy)]
struct Time<'a> {
    every: Duration,
    warm_up: Duration,
    now: &'a dyn Fn() -> Instant,
}

/// The task manager in the terminal `terminal`, written to through
/// `writer`; in `words`, and written in the characters the environment,
/// which `variable` looks up, says the terminal can show. It runs until it
/// is quit, or the terminal goes away, which ends it quietly. Why it ended
/// where it ended by a failure.
pub(crate) fn start(
    terminal: BorrowedFd<'_>,
    writer: &mut dyn Write,
    variable: &dyn Fn(&str) -> Option<String>,
    words: &Words,
) -> io::Result<()> {
    let root = PathBuf::from("/");
    let read = Reads::under(&root);
    let face = Face::new(Units::of_this_machine(), root);
    run(
        terminal,
        writer,
        face,
        read,
        words,
        writing(variable),
        Time {
            every: EVERY,
            warm_up: WARM_UP,
            now: &Instant::now,
        },
    )
}

/// How the terminal is written to, as `variable` looks the environment
/// up: in UTF-8 only where the locale of its characters says so, the first
/// of `LC_ALL`, `LC_CTYPE` and `LANG` that is set, as the C library reads
/// them, and in ASCII where none is, as in the C locale; on the Linux
/// console, where `TERM` says it is that, the graphs in ASCII, and nothing
/// faint, which it draws too faint to read; and in colour but where
/// `NO_COLOR` is set to anything, as <https://no-color.org> has it.
fn writing(variable: &dyn Fn(&str) -> Option<String>) -> Writing {
    let locale = omorfos_i18n::locale("LC_CTYPE", variable).map(|locale| locale.to_lowercase());
    let utf8 = locale.is_some_and(|locale| locale.contains("utf-8") || locale.contains("utf8"));
    let console = variable("TERM").as_deref() == Some("linux");
    let glyphs = match (utf8, console) {
        (false, _) => Glyphs::Ascii,
        (true, true) => Glyphs::Console,
        (true, false) => Glyphs::Unicode,
    };
    let colour = variable("NO_COLOR").is_none_or(|said| said.is_empty());
    Writing {
        glyphs,
        colour,
        faint: !console,
    }
}

/// The terminal held raw and showing a screen of its own, given back as it
/// was found when this is dropped, however that comes about.
struct Held<'a> {
    terminal: BorrowedFd<'a>,
    found: Termios,
    /// Had wait to be written to, given back after the rest, as it is
    /// dropped after this is.
    _waiting: Waiting<'a>,
    writer: &'a mut dyn Write,
}

impl<'a> Held<'a> {
    /// Holds `terminal` raw: each key given as it is pressed, and Ctrl+C
    /// and Ctrl+Z as keys, not as signals; nothing echoed; and has it
    /// wait to be written to.
    fn hold(terminal: BorrowedFd<'a>, writer: &'a mut dyn Write) -> io::Result<Self> {
        let (found, waiting) = termios::tcgetattr(terminal).and_then(|found| {
            let mut raw = found.clone();
            raw.make_raw();
            // Where the terminal cannot be held raw, `waiting` is dropped
            // here, and gives its flags back.
            Waiting::have(terminal).and_then(|waiting| {
                termios::tcsetattr(terminal, OptionalActions::Now, &raw).map(|()| (found, waiting))
            })
        })?;
        Ok(Self {
            terminal,
            found,
            _waiting: waiting,
            writer,
        })
    }
}

impl Drop for Held<'_> {
    fn drop(&mut self) {
        // A terminal that cannot be given back has gone, and with it
        // whoever would be told.
        let _ = self
            .writer
            .write_all(screen::LEAVE.as_bytes())
            .and_then(|()| self.writer.flush());
        let _ = termios::tcsetattr(self.terminal, OptionalActions::Now, &self.found);
    }
}

/// A terminal had wait to be written to, as one found otherwise would fail
/// a screen written while it is held up, as by Ctrl+S on a virtual
/// terminal; its flags given back as they were found when this is dropped.
struct Waiting<'a> {
    terminal: BorrowedFd<'a>,
    flags: OFlags,
}

impl<'a> Waiting<'a> {
    /// Has `terminal` wait to be written to.
    fn have(terminal: BorrowedFd<'a>) -> rustix::io::Result<Self> {
        rustix::fs::fcntl_getfl(terminal).and_then(|flags| {
            let waiting = flags.difference(OFlags::NONBLOCK);
            rustix::fs::fcntl_setfl(terminal, waiting).map(|()| Self { terminal, flags })
        })
    }
}

impl Drop for Waiting<'_> {
    fn drop(&mut self) {
        // As for the rest of the terminal's settings.
        let _ = rustix::fs::fcntl_setfl(self.terminal, self.flags);
    }
}

/// What a wait ended with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waited {
    /// A reading has been handed over.
    Reading,
    /// This many bytes of keys were read.
    Keys(usize),
    /// The terminal has been closed.
    Closed,
    /// The time waited for has come, and nothing else.
    Quiet,
}

/// `face` in `terminal`, written through `writer` as `writing` says,
/// reading the system with `read` as `time` says, until it is quit or the
/// terminal goes away, as it does when whoever showed it closes it, or the
/// shell it was started from is ended: an end, not a failure, whether it
/// is seen as it is waited on or as it is written to or read. The face is
/// shown at once, before the system has been read.
fn run(
    terminal: BorrowedFd<'_>,
    writer: &mut dyn Write,
    face: Face,
    read: Reads,
    words: &Words,
    writing: Writing,
    time: Time<'_>,
) -> io::Result<()> {
    match until_ended(terminal, writer, face, read, words, writing, time) {
        Err(error) if gone(&error) => Ok(()),
        ran => ran,
    }
}

/// Whether `error` says that the terminal has gone: hung up, as it is once
/// whoever showed it closes it, or gone with what it was reached through.
fn gone(error: &io::Error) -> bool {
    let errno = error
        .raw_os_error()
        .map(rustix::io::Errno::from_raw_os_error);
    matches!(
        errno,
        Some(rustix::io::Errno::IO | rustix::io::Errno::PIPE | rustix::io::Errno::NXIO)
    )
}

/// What `run` does, but that a terminal gone is said to be an error, as
/// any other: the terminal given back, as far as it can be, either way.
fn until_ended(
    terminal: BorrowedFd<'_>,
    writer: &mut dyn Write,
    mut face: Face,
    read: Reads,
    words: &Words,
    writing: Writing,
    time: Time<'_>,
) -> io::Result<()> {
    // Started first, so that a reading that cannot be leaves the terminal
    // alone.
    let readings = Readings::start(read, time.every, time.warm_up)?;
    let held = Held::hold(terminal, writer)?;
    let mut decoder = Decoder::default();
    let mut keys = Vec::new();
    let mut buffer = [0; KEYS];
    let mut frame = screen::ENTER.to_owned();
    let mut shown = Screen::default();
    // Whether what was typed ahead of a question could be let go of.
    let mut flushed = Ok(());
    // The question asked last, as a box that asks; and whether it has been
    // seen to be answerable, its wait seen out with nothing typed.
    let mut answering = Answering::new(KEEP);
    let mut seen = false;
    loop {
        // Read before the screen is written, so that a question is on it
        // from no later than this.
        let drawn = (time.now)();
        let (waited, until) = std::mem::replace(&mut flushed, Ok(()))
            .and_then(|()| {
                show(
                    &mut face,
                    terminal,
                    &mut *held.writer,
                    (&mut shown, &mut frame),
                    words,
                    writing,
                )
            })
            .and_then(|()| {
                // Only the first time a question is drawn counts, and a
                // new one is asked with a box that has not been.
                answering.shown(drawn);
                // While a question has not been seen to be answerable yes,
                // until it is, to see that nothing has been typed by then.
                let until = (face.asking() && !seen)
                    .then(|| answering.armed())
                    .flatten();
                let left = until.map(|until| until.saturating_duration_since(drawn));
                let waited = wait(terminal, &readings.woken, &mut buffer, left);
                waited.map(|waited| (waited, until))
            })?;
        match waited {
            Waited::Reading => {
                for Taken { look, elapsed } in readings.taken.try_iter() {
                    let (processes, system) = look;
                    face.take(processes, system, elapsed);
                }
            }
            Waited::Keys(count) => {
                let now = (time.now)();
                keys.clear();
                decoder.decode(&buffer[..count], &mut keys);
                for &key in &keys {
                    if face.asking() {
                        // Any key before the question has been seen to be
                        // answerable, however long keys have kept it
                        // waiting, and a paste at any time, start the half
                        // second again: keys a program writes, as a paste
                        // does, can come for as long as it likes.
                        if !seen || matches!(key, Key::Paste | Key::Pasted(_)) {
                            seen = false;
                            answering.again(now);
                        }
                        if !reaches(&mut answering, face::said(key), now) {
                            continue;
                        }
                    }
                    match face.press(key) {
                        Did::Go => {}
                        Did::Quit => return Ok(()),
                        // What was typed with the key that asked, or after
                        // it and not yet read, as keys piled up while the
                        // machine was slow, or a paste of `ey`, does not
                        // answer the question before it is seen.
                        Did::Asked => {
                            answering = Answering::new(KEEP);
                            seen = false;
                            flushed = let_go(terminal, &mut decoder);
                            break;
                        }
                    }
                }
            }
            // The wait seen out with nothing typed: what comes from now on
            // may answer. What came as it ended, and is not yet read, does
            // not.
            Waited::Quiet => {
                let now = (time.now)();
                if until.is_some_and(|until| now >= until) {
                    seen = true;
                    flushed = let_go(terminal, &mut decoder);
                }
            }
            Waited::Closed => return Ok(()),
        }
    }
}

/// Lets go of what has been typed on `terminal` and not yet read, and of
/// what `decoder` holds of a key not yet whole.
fn let_go(terminal: BorrowedFd<'_>, decoder: &mut Decoder) -> io::Result<()> {
    *decoder = Decoder::default();
    let flush = termios::tcflush(terminal, QueueSelector::IFlush);
    flush.map_err(io::Error::from)
}

/// Whether a key that answers a question asked `said`, typed at `now`,
/// reaches it, as `answering` says (ADR 111): one that ends a process only
/// once the question has been on the screen half a second since it was
/// last kept waiting, and any other at once, one that keeps the process
/// among them.
fn reaches(answering: &mut Answering<Instant, 2>, said: Option<Answer>, now: Instant) -> bool {
    match said {
        Some(Answer::Yes) => {
            answering.press(Some(END), true, now);
            answering.press(Some(END), false, now) == Some(END)
        }
        _ => true,
    }
}

/// Draws `face` over `terminal`, at the size it is now, through `writer`
/// as `writing` says, after what `frame` holds already: what changed of
/// what `shown` says the terminal shows, or all of it where what the keys
/// do has changed.
fn show(
    face: &mut Face,
    terminal: BorrowedFd<'_>,
    writer: &mut dyn Write,
    (shown, frame): (&mut Screen, &mut String),
    words: &Words,
    writing: Writing,
) -> io::Result<()> {
    let said = termios::tcgetwinsize(terminal).map_err(io::Error::from);
    said.and_then(|said| {
        let size = Size::of(said);
        if face.switched() {
            shown.forget();
        }
        let lines = face.draw(size, words, writing.glyphs.plain());
        shown.frame(lines, size, writing, frame);
        let written = writer
            .write_all(frame.as_bytes())
            .and_then(|()| writer.flush());
        frame.clear();
        written
    })
}

/// Waits for a key on `terminal`, reading what keys there are into
/// `buffer`, or for a reading to be handed over, which `woken` says, and
/// reads what it says; or, where it is given, for `left` to pass.
fn wait(
    terminal: BorrowedFd<'_>,
    mut woken: &PipeReader,
    buffer: &mut [u8],
    left: Option<Duration>,
) -> io::Result<Waited> {
    let mut waiting = [
        PollFd::new(&terminal, PollFlags::IN),
        PollFd::new(woken, PollFlags::IN),
    ];
    // Never longer than the half second a question waits.
    let timeout = left.map(|left| Timespec {
        tv_sec: 0,
        tv_nsec: i64::from(left.min(ARMED_AFTER).subsec_nanos()),
    });
    let polled = rustix::io::retry_on_intr(|| poll(&mut waiting, timeout.as_ref()));
    polled.map_err(io::Error::from).and_then(|ready| {
        let happened = waiting[0].revents();
        if ready == 0 {
            Ok(Waited::Quiet)
        } else if happened.intersects(PollFlags::HUP | PollFlags::ERR) {
            Ok(Waited::Closed)
        } else if happened.contains(PollFlags::IN) {
            let read = rustix::io::read(terminal, buffer).map(Waited::Keys);
            read.map_err(io::Error::from)
        } else {
            // A byte for each reading handed over, and no more than two
            // of them, as the thread waits while one has not been taken.
            let mut said = [0; 8];
            woken.read(&mut said).map(|_| Waited::Reading)
        }
    })
}

#[cfg(test)]
mod tests;
