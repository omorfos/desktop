//! A process as one reading of the system saw it.

use std::cmp::Ordering;
use std::sync::Arc;

use rustix::process::Pid;

/// Which process a row is: its number, and when it started, which tells
/// it from a process the kernel gives the same number once it has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Id {
    pid: Pid,
    start: u64,
}

impl Id {
    /// Process `number`, started `start` ticks after the machine did; or
    /// `None` for a number no process has.
    #[must_use]
    pub fn new(number: i32, start: u64) -> Option<Self> {
        Some(number)
            .filter(|&number| number > 0)
            .and_then(Pid::from_raw)
            .map(|pid| Self::of(pid, start))
    }

    /// Process `pid`, started `start` ticks after the machine did.
    pub(crate) fn of(pid: Pid, start: u64) -> Self {
        Self { pid, start }
    }

    /// Its number.
    #[must_use]
    pub fn number(self) -> i32 {
        self.pid.as_raw_nonzero().get()
    }

    /// When it started, in ticks of the processor's clock after the machine
    /// did.
    #[must_use]
    pub fn start(self) -> u64 {
        self.start
    }

    /// Its number, as the kernel is asked of it.
    pub(crate) fn pid(self) -> Pid {
        self.pid
    }
}

impl Ord for Id {
    fn cmp(&self, other: &Self) -> Ordering {
        (self.number(), self.start).cmp(&(other.number(), other.start))
    }
}

impl PartialOrd for Id {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// A process, as one reading saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Process {
    /// Which process it is.
    pub id: Id,
    /// The number of its parent.
    pub parent: i32,
    /// The name it gave itself, cleaned; or where the kernel cut that to
    /// its first 15 bytes, the program its command line starts with, where
    /// that starts with the name.
    pub name: String,
    /// Its command line, its arguments parted by spaces, cleaned, and cut
    /// where it is very long; empty for the kernel's threads.
    pub command: String,
    /// The name of the user it acts as, or their number where the password
    /// file names no one so.
    pub user: Arc<str>,
    /// The ticks of the processor's clock it has run, since it started.
    pub ticks: u64,
    /// The threads it runs, its first among them.
    pub threads: u32,
    /// The pages of memory it holds.
    pub resident: u64,
    /// Whether it is one of the kernel's own threads, which a face may
    /// leave out, as no user started them and none can end them.
    pub kernel: bool,
}

/// What one reading of the system saw.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reading {
    /// Every process, in the order of their numbers.
    pub processes: Vec<Process>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_process_is_named_by_a_number_above_zero() {
        assert_eq!(Id::new(0, 5), None);
        assert_eq!(Id::new(-3, 5), None);
        let id = Id::new(42, 5).unwrap();
        assert_eq!((id.number(), id.start()), (42, 5));
    }

    #[test]
    fn processes_are_in_the_order_of_their_numbers_and_then_of_their_starts() {
        let mut ids = [
            Id::new(10, 1).unwrap(),
            Id::new(9, 7).unwrap(),
            Id::new(10, 0).unwrap(),
        ];
        ids.sort();
        assert_eq!(
            ids.map(|id| (id.number(), id.start())),
            [(9, 7), (10, 0), (10, 1)]
        );
    }
}
