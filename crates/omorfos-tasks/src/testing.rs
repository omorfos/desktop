//! What the tests of more than one module start and look at.

use std::fs;
use std::io::{BufRead, BufReader};
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::Arc;

use rustix::fs::{Mode, OFlags};
use rustix::pty::{self, OpenptFlags};
use rustix::termios::{self, Winsize};

use crate::parse;
use crate::process::{Id, Process};

/// A child process sleeping, killed and waited for when the test ends,
/// whichever way it does.
pub(crate) struct Sleeping(pub(crate) Child);

impl Sleeping {
    /// Sleeping for 30 seconds: long enough to outlast any test of it,
    /// and short enough that waiting for it is waiting no longer than
    /// that where a signal did not reach it.
    pub(crate) fn start() -> Self {
        Self(Command::new("sleep").arg("30").spawn().unwrap())
    }

    /// The child as a reading sees it. Its name is the program's: read
    /// straight after it is started, it may not yet have become the
    /// program, and still have the name of the test's thread; its start
    /// is the same either way.
    pub(crate) fn process(&self) -> Process {
        let stat = parse::stat(&fs::read(format!("/proc/{}/stat", self.0.id())).unwrap()).unwrap();
        Process {
            id: Id::new(i32::try_from(self.0.id()).unwrap(), stat.start).unwrap(),
            parent: stat.parent,
            name: "sleep".to_owned(),
            command: "sleep 30".to_owned(),
            user: Arc::from("me"),
            ticks: stat.ticks,
            threads: stat.threads,
            resident: 0,
            kernel: false,
        }
    }

    pub(crate) fn running(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }

    /// How it ended: by a signal, or, where none reached it, by
    /// waking after its 30 seconds, with no signal.
    pub(crate) fn ended(&mut self) -> ExitStatus {
        self.0.wait().unwrap()
    }
}

impl Drop for Sleeping {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A child that ignores `SIGTERM`, as a program that will not end when
/// asked: started, and waited for until it says it ignores it, so that a
/// `SIGTERM` sent before it got so far does not end it. It says so once
/// the shell ignores it, which the sleep the shell becomes goes on doing.
pub(crate) fn stubborn() -> Sleeping {
    let mut child = Command::new("sh")
        .args(["-c", "trap '' TERM; echo; exec sleep 30"])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let told = child.stdout.take().unwrap();
    let sleeping = Sleeping(child);
    let mut line = String::new();
    BufReader::new(told).read_line(&mut line).unwrap();
    assert_eq!(line, "\n", "SIGTERM was never ignored");
    sleeping
}

/// A terminal of a test's own: the side a terminal emulator holds, which
/// types the keys and is shown what is written, and the terminal itself,
/// which a program runs in.
pub(crate) struct Pty {
    pub(crate) controller: OwnedFd,
    pub(crate) terminal: OwnedFd,
}

impl Pty {
    /// A terminal of `columns` by `rows`.
    pub(crate) fn open(columns: u16, rows: u16) -> Self {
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
        }
    }

    /// Types `keys`, which wait in the terminal until they are read.
    pub(crate) fn type_keys(&self, keys: &[u8]) {
        assert_eq!(
            rustix::io::write(&self.controller, keys).unwrap(),
            keys.len()
        );
    }

    /// The terminal itself.
    pub(crate) fn terminal(&self) -> BorrowedFd<'_> {
        self.terminal.as_fd()
    }

    /// How the terminal is set, in all that a program may change of it.
    pub(crate) fn modes(&self) -> String {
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
}

/// The numbers of the signals, as the C library has them on Linux.
pub(crate) mod signal {
    pub(crate) const TERM: i32 = 15;
    pub(crate) const KILL: i32 = 9;
}
