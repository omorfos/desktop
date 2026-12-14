//! The `omorfos-tasks` executable in a terminal of the test's own, typed
//! into as a user would.
#![expect(
    clippy::unwrap_used,
    clippy::panic,
    reason = "test support code fails the test on any error"
)]

use std::io::Read;
use std::os::fd::OwnedFd;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::fs::{Mode, OFlags};
use rustix::pty::{self, OpenptFlags};
use rustix::termios::{self, Winsize};

/// How long anything is waited for before the test fails.
const PATIENCE: Duration = Duration::from_secs(20);

/// A terminal: the side a terminal emulator holds, and the terminal the
/// program runs in.
struct Pty {
    controller: OwnedFd,
    terminal: OwnedFd,
    /// All that has been written to the terminal so far, as it was written,
    /// and how much of it has been looked through.
    written: Vec<u8>,
    seen: usize,
}

impl Pty {
    /// A terminal of 80 columns by 24 rows.
    fn open() -> Self {
        Self::sized(80, 24)
    }

    /// A terminal of `columns` by `rows`.
    fn sized(columns: u16, rows: u16) -> Self {
        let flags = OpenptFlags::RDWR | OpenptFlags::NOCTTY | OpenptFlags::CLOEXEC;
        let controller = pty::openpt(flags).unwrap();
        pty::grantpt(&controller).unwrap();
        pty::unlockpt(&controller).unwrap();
        let name = pty::ptsname(&controller, Vec::new()).unwrap();
        let flags = OFlags::RDWR | OFlags::NOCTTY | OFlags::CLOEXEC;
        let terminal = rustix::fs::open(name.as_c_str(), flags, Mode::empty()).unwrap();
        let size = Winsize {
            ws_row: rows,
            ws_col: columns,
            ws_xpixel: 0,
            ws_ypixel: 0,
        };
        termios::tcsetwinsize(&controller, size).unwrap();
        Self {
            controller,
            terminal,
            written: Vec::new(),
            seen: 0,
        }
    }

    /// All that has been written to the terminal so far, as text: decoded
    /// whole, as a character can be written in two reads of it.
    fn shown(&self) -> String {
        String::from_utf8_lossy(&self.written).into_owned()
    }

    /// How the terminal is set, in all that a program may change of it.
    fn modes(&self) -> String {
        let set = termios::tcgetattr(&self.terminal).unwrap();
        format!(
            "{:?} {:?} {:?} {:?} {:?}",
            set.input_modes,
            set.output_modes,
            set.control_modes,
            set.local_modes,
            set.special_codes
        )
    }

    /// `omorfos-tasks` started in it, with nothing of the environment it
    /// is tested in but `TERM`, a locale whose characters are UTF-8, and
    /// what tells an instrumented build where to record coverage.
    fn start(&self) -> Child {
        let mut command = Command::new(env!("CARGO_BIN_EXE_omorfos-tasks"));
        command.env_clear();
        command.envs(std::env::vars_os().filter(|(name, _)| name == "LLVM_PROFILE_FILE"));
        command.env("TERM", "xterm");
        command.env("LANG", "C.UTF-8");
        command
            .stdin(Stdio::from(self.terminal.try_clone().unwrap()))
            .stdout(Stdio::from(self.terminal.try_clone().unwrap()))
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Takes some of what has been written to the terminal, waiting up to
    /// `wait` for the first of it; and says whether there was any.
    fn take(&mut self, wait: Duration) -> bool {
        let timeout = Timespec::try_from(wait).unwrap();
        let mut waiting = [PollFd::new(&self.controller, PollFlags::IN)];
        let ready = poll(&mut waiting, Some(&timeout)).unwrap() > 0
            && waiting[0].revents().contains(PollFlags::IN);
        if ready {
            let mut buffer = [0; 4096];
            let read = rustix::io::read(&self.controller, &mut buffer).unwrap();
            self.written.extend_from_slice(&buffer[..read]);
        }
        ready
    }

    /// Waits until what has been written to it since what it was last
    /// waited for holds `wanted`.
    fn shows(&mut self, wanted: &str) {
        let start = Instant::now();
        loop {
            let after = &self.written[self.seen..];
            let found = after
                .windows(wanted.len())
                .position(|window| window == wanted.as_bytes());
            if let Some(at) = found {
                self.seen += at + wanted.len();
                return;
            }
            assert!(start.elapsed() < PATIENCE, "{:?}", self.shown());
            self.take(Duration::from_millis(50));
        }
    }

    /// Waits until what has been written to it since what it was last
    /// waited for, without what sets the style of its text, holds `wanted`:
    /// for what holds a figure, which is faint where it is nothing.
    fn shows_text(&mut self, wanted: &str) {
        let start = Instant::now();
        loop {
            let after = String::from_utf8_lossy(&self.written[self.seen..]).into_owned();
            if unstyled(&after).contains(wanted) {
                self.seen = self.written.len();
                return;
            }
            assert!(start.elapsed() < PATIENCE, "{:?}", self.shown());
            self.take(Duration::from_millis(50));
        }
    }

    fn type_keys(&self, keys: &[u8]) {
        assert_eq!(
            rustix::io::write(&self.controller, keys).unwrap(),
            keys.len()
        );
    }
}

/// `written` without what sets the style of its text, `ESC [`, numbers
/// and `m`; the rest kept as it is.
fn unstyled(written: &str) -> String {
    let mut text = String::new();
    let mut rest = written;
    while let Some(at) = rest.find("\x1b[") {
        text.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let end = after.find(|character: char| !character.is_ascii_digit() && character != ';');
        match end {
            Some(end) if after[end..].starts_with('m') => rest = &after[end + 1..],
            _ => {
                text.push_str("\x1b[");
                rest = after;
            }
        }
    }
    text.push_str(rest);
    text
}

/// Waits for `child` to exit, taking what it writes to `pty` meanwhile so
/// that it is never held up writing, and after, all it wrote that is left;
/// killed, and waited for, if it takes too long.
fn exited(child: &mut Child, pty: &mut Pty) -> Option<i32> {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            while pty.take(Duration::ZERO) {}
            return status.code();
        }
        if start.elapsed() > PATIENCE {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("still running: {:?}", pty.shown());
        }
        pty.take(Duration::from_millis(20));
    }
}

#[test]
fn started_in_a_terminal_it_is_shown_there_and_q_quits_leaving_the_terminal_as_it_was() {
    let mut pty = Pty::open();
    let found = pty.modes();
    let mut tasks = pty.start();
    pty.shows("\x1b[1;36mq\x1b[m quit");
    let shown = pty.shown();
    // A screen of its own, no cursor until it is put where it stands,
    // what is pasted told apart, and no line wrapped: a row the terminal
    // draws wider than it was counted, as an emoji a process names itself
    // with, is cut at the edge and not spilled over the next.
    let enter = "\x1b[?1049h\x1b[?25l\x1b[?2004h\x1b[?7l";
    assert!(shown.starts_with(enter), "{shown:?}");
    assert!(shown.contains("   Number  User"), "{shown:?}");
    pty.type_keys(b"q");
    assert_eq!(exited(&mut tasks, &mut pty), Some(0));
    let shown = pty.shown();
    assert!(
        shown.ends_with("\x1b[?7h\x1b[?2004l\x1b[?25h\x1b[?1049l"),
        "{shown:?}"
    );
    assert_eq!(pty.modes(), found);
}

#[test]
fn a_terminal_that_goes_away_while_it_is_drawn_ends_it_quietly() {
    // So tall that its first screen, a row erased for each row, is more
    // than a terminal holds unread: the program is still writing it when
    // the terminal goes, as when the shell it was started from is ended.
    let pty = Pty::sized(80, u16::MAX);
    let mut tasks = pty.start();
    let Pty { controller, .. } = pty;
    let mut waiting = [PollFd::new(&controller, PollFlags::IN)];
    let timeout = Timespec::try_from(PATIENCE).unwrap();
    assert_eq!(poll(&mut waiting, Some(&timeout)).unwrap(), 1);
    assert!(tasks.try_wait().unwrap().is_none(), "ended before it went");
    drop(controller);
    let start = Instant::now();
    let status = loop {
        if let Some(status) = tasks.try_wait().unwrap() {
            break status;
        }
        if start.elapsed() > PATIENCE {
            tasks.kill().unwrap();
            tasks.wait().unwrap();
            panic!("still running after its terminal went");
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let mut said = String::new();
    tasks
        .stderr
        .take()
        .unwrap()
        .read_to_string(&mut said)
        .unwrap();
    assert_eq!((status.code(), said.as_str()), (Some(0), ""));
}

#[test]
fn a_search_typed_finds_the_rows_and_escape_lets_it_go() {
    let mut pty = Pty::open();
    let mut tasks = pty.start();
    pty.shows("\x1b[1;36mq\x1b[m quit");
    pty.type_keys(b"/omorfos-tasks");
    pty.shows("Search: omorfos-tasks  \x1b[1;36mEnter\x1b[m keeps it");
    // Found: the program itself, by its name.
    pty.shows(" omorfos-tasks ");
    pty.type_keys(b"\x1b");
    // What the keys do again, each key in bold and cyan, at the foot, on whichever
    // row the machine's processes leave it.
    pty.shows("\x1b[2K\x1b[1;36m\u{2191} \u{2193}\x1b[m choose");
    pty.type_keys(b"\x03");
    assert_eq!(exited(&mut tasks, &mut pty), Some(0));
}

#[test]
fn tab_shows_the_head_whole_and_g_leaves_out_its_graphs() {
    // Rows too few for a row of the load's own, which is beside the
    // processor's figure and its graph on its line.
    let mut pty = Pty::sized(80, 10);
    let mut tasks = pty.start();
    // The quiet head names what Tab shows, once the system is read.
    pty.shows("\x1b[1;36mTab\x1b[m shows cores");
    pty.type_keys(b"\t");
    pty.shows("\x1b[1mCores\x1b[m");
    pty.type_keys(b"g");
    // The processor's figure and then the load, with no graph between,
    // which the whole head draws there while graphs are.
    pty.shows_text("%   load ");
    pty.type_keys(b"q");
    assert_eq!(exited(&mut tasks, &mut pty), Some(0));
}
