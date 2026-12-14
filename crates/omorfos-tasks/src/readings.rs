//! The readings of the system, made on a thread of their own and handed
//! over one at a time, with a pipe that says when one has been, which a
//! face waits on beside whatever else it waits for: a terminal's keys, or a
//! Wayland socket.

use std::io::{self, PipeReader, PipeWriter, Write};
use std::path::Path;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use crate::process::Reading;
use crate::read::Reader;
use crate::system::System;
use crate::watch::Elapsed;

/// What one reading of the system says: the processes, or why they could
/// not be read, and the system's figures.
pub type Look = (io::Result<Reading>, System);

/// How soon after the first reading the faces begin the second, at most
/// as long as the pace: what is counted between two readings, as a
/// process's share of the processor, is there only from the second, and
/// the first is not to stand without it for a whole pace. A process's
/// ticks are hundredths of a second, so a share counted over a quarter of
/// one goes in steps of 4%, until the next reading counts it again
/// (ADR 139).
pub(crate) const WARM_UP: Duration = Duration::from_millis(250);

/// What reads the system, each part once each time it is called: the
/// system's figures first, as a reading begins, and then its processes,
/// each timed by itself (ADR 138). A reading of the processes can be held
/// up for as long as a process stuck in the kernel holds it, and the
/// figures of the machine are not to wait for it.
pub struct Reads {
    /// What reads the system's figures.
    pub system: Box<dyn FnMut() -> System + Send>,
    /// What reads its processes, or says why they could not be.
    pub processes: Box<dyn FnMut() -> io::Result<Reading> + Send>,
}

impl Reads {
    /// What reads the system under `root`, `/` but in the tests: a reader
    /// for each part, as each keeps what it reads with.
    #[must_use]
    pub fn under(root: &Path) -> Self {
        let mut system = Reader::new(root);
        let mut processes = Reader::new(root);
        Self {
            system: Box::new(move || system.system()),
            processes: Box::new(move || processes.read()),
        }
    }
}

/// A reading, and the time since the one before of each of its parts.
pub(crate) struct Taken {
    /// What it says.
    pub(crate) look: Look,
    /// How long it is since the one before.
    pub(crate) elapsed: Elapsed,
}

/// When each part of a reading was begun, and how long reading the
/// processes took.
#[derive(Debug, Clone, Copy)]
struct Stamps {
    system: Instant,
    processes: Instant,
    took: Duration,
}

/// The time between the reading stamped `last`, if there was one, and the
/// one stamped `now`, each part from its own start: the processes late
/// where reading them took longer than that, their counters having moved
/// for longer than they are counted over (ADR 138).
fn elapsed(last: Option<&Stamps>, now: &Stamps) -> Elapsed {
    last.map_or_else(Elapsed::default, |last| {
        let processes = now.processes.saturating_duration_since(last.processes);
        Elapsed {
            system: now.system.saturating_duration_since(last.system),
            processes,
            late: now.took > processes,
        }
    })
}

/// The readings of the system, made on a thread of their own, so that a
/// reading held up, as one of a process that holds the lock of its memory
/// is, or of a sensor that is slow to answer, never holds up the keys: on
/// the machine that has stopped answering, the one this is for, `q` still
/// quits. Each is handed over in turn, and the thread waits to read again
/// until the last has been taken, so that they never pile up; how long it
/// waits between them may be changed as it goes.
///
/// The thread is never waited for. Once the face is gone it ends at its
/// next hand-over, or as it waits for the next reading; and where a
/// reading is held up still, the program's exit ends it, as the kernel
/// ends a read that waits for a lock of a process's memory when it is
/// killed.
pub(crate) struct Readings {
    /// The readings handed over.
    pub(crate) taken: mpsc::Receiver<Taken>,
    /// What can be read once a reading has been handed over, for the face
    /// to wait on with what else it waits for.
    pub(crate) woken: PipeReader,
    /// Its other end, kept, so that it never says it is closed, which a
    /// wait on it would be woken by again and again were the thread to
    /// end.
    _awake: PipeWriter,
    /// What tells the thread how long from the start of one reading to
    /// begin the next; let go with the face, which ends its wait for the
    /// next reading.
    paced: mpsc::Sender<Duration>,
}

impl Readings {
    /// Reads with `read` every `every` from now, on a thread of its own,
    /// the processes of the second reading `warm_up` after those of the
    /// first, as [`WARM_UP`] is.
    pub(crate) fn start(read: Reads, every: Duration, warm_up: Duration) -> io::Result<Self> {
        // One handed over and not yet taken, and the thread waits.
        let (hand, taken) = mpsc::sync_channel(1);
        let (paced, told) = mpsc::channel();
        io::pipe()
            .and_then(|(woken, wake)| wake.try_clone().map(|awake| (woken, wake, awake)))
            .and_then(|(woken, wake, awake)| {
                let reading = move || reading(read, (warm_up, every), &hand, wake, &told);
                omorfos_ipc::threads::start("reading", reading).map(|_| Self {
                    taken,
                    woken,
                    _awake: awake,
                    paced,
                })
            })
    }

    /// Reads every `every` from now on, counted from the start of the last
    /// reading, as it was: at once, where that is past already.
    pub(crate) fn pace(&self, every: Duration) {
        // The thread ends only where nobody takes its readings, or its
        // byte saying so cannot be written into a pipe whose other end is
        // kept here: so while these are kept, it is there to be told.
        let _ = self.paced.send(every);
    }
}

/// Reads with `read` every `every`, but for the second reading, whose
/// processes are begun `warm_up` after those of the first, or later where
/// they took longer than half that, but no later than `every` after the
/// first reading was begun; each reading handed to
/// `hand` and a byte written to `wake` to say so, until the face is gone:
/// until there is nobody to hand a reading to, or `told` is let go while
/// it waits. What `told` says while it waits is how long to wait from now
/// on.
fn reading(
    mut read: Reads,
    (warm_up, mut every): (Duration, Duration),
    hand: &mpsc::SyncSender<Taken>,
    mut wake: PipeWriter,
    told: &mpsc::Receiver<Duration>,
) {
    let mut last = None;
    loop {
        let at = Instant::now();
        let system = (read.system)();
        let begun = Instant::now();
        let processes = (read.processes)();
        let stamps = Stamps {
            system: at,
            processes: begun,
            took: begun.elapsed(),
        };
        // After the first, the second soon, and given twice as long as the
        // first took, so that one taking as long is not late: counted from
        // when its processes were begun, as their shares are, however long
        // the machine took to read before them.
        let soon = last.is_none().then(|| {
            let machine = stamps.processes.saturating_duration_since(stamps.system);
            warm_up
                .max(stamps.took.saturating_mul(2))
                .saturating_add(machine)
        });
        let elapsed = elapsed(last.as_ref(), &stamps);
        last = Some(stamps);
        let taken = Taken {
            look: (processes, system),
            elapsed,
        };
        let handed = hand.send(taken).is_ok() && wake.write_all(&[0]).is_ok();
        if !handed {
            return;
        }
        loop {
            let wait = soon.map_or(every, |soon| soon.min(every));
            let left = (at + wait).saturating_duration_since(Instant::now());
            match told.recv_timeout(left) {
                Ok(paced) => every = paced,
                Err(mpsc::RecvTimeoutError::Timeout) => break,
                Err(mpsc::RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn seconds(seconds: u64) -> Duration {
        Duration::from_secs(seconds)
    }

    #[test]
    fn each_part_is_timed_from_its_own_start_and_processes_read_for_longer_than_that_are_late() {
        let start = Instant::now();
        let first = Stamps {
            system: start,
            processes: start + Duration::from_millis(5),
            took: Duration::from_millis(10),
        };
        assert_eq!(
            elapsed(None, &first),
            Elapsed::default(),
            "the first is counted from nothing"
        );
        // The machine read two seconds after it was, and the processes three
        // after they were, which took a minute.
        let stuck = Stamps {
            system: start + seconds(2),
            processes: start + Duration::from_millis(5) + seconds(3),
            took: seconds(60),
        };
        let late = Elapsed {
            system: seconds(2),
            processes: seconds(3),
            late: true,
        };
        assert_eq!(elapsed(Some(&first), &stuck), late);
        // The next, begun as that one ended, a minute since, is not late.
        let after = Stamps {
            system: start + seconds(63),
            processes: start + Duration::from_millis(5) + seconds(63),
            took: Duration::from_millis(10),
        };
        let on_time = Elapsed {
            system: seconds(61),
            processes: seconds(60),
            late: false,
        };
        assert_eq!(elapsed(Some(&stuck), &after), on_time);
        // One that took just as long as the time since is not late either:
        // each process is read as far into it as it was into the last.
        let even = Stamps {
            took: seconds(60),
            ..after
        };
        assert!(!elapsed(Some(&stuck), &even).late);
    }

    #[test]
    fn the_machine_is_read_first_and_a_reading_of_the_processes_held_up_is_handed_over_late() {
        let order = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let (system, processes) = (order.clone(), order.clone());
        let mut count = 0;
        let reads = Reads {
            system: Box::new(move || {
                system.lock().unwrap().push("system");
                System::default()
            }),
            processes: Box::new(move || {
                processes.lock().unwrap().push("processes");
                // The second held up far longer than it is since the first.
                count += 1;
                if count == 2 {
                    std::thread::sleep(Duration::from_millis(300));
                }
                Ok(Reading::default())
            }),
        };
        // Begun at once, as no later than the pace, sooner than the warm-up.
        let readings = Readings::start(reads, Duration::ZERO, seconds(3600)).unwrap();
        let first = readings.taken.recv().unwrap();
        assert_eq!(first.elapsed, Elapsed::default());
        let second = readings.taken.recv_timeout(seconds(60)).unwrap();
        assert!(second.elapsed.late, "{:?}", second.elapsed);
        let processes = second.elapsed.processes;
        assert!(processes < Duration::from_millis(300), "{processes:?}");
        let order = order.lock().unwrap();
        assert_eq!(order[..4], ["system", "processes", "system", "processes"]);
    }

    #[test]
    fn the_second_reading_is_begun_soon_after_the_first_and_given_time_not_to_be_late() {
        let mut took = [300, 400].into_iter();
        let mut slow = true;
        let reads = Reads {
            // The machine slow to read the first time too.
            system: Box::new(move || {
                if std::mem::take(&mut slow) {
                    std::thread::sleep(Duration::from_millis(400));
                }
                System::default()
            }),
            processes: Box::new(move || {
                // The first slower than the warm-up, and the second slower
                // still, but not twice as slow.
                let took = took.next().unwrap_or(0);
                std::thread::sleep(Duration::from_millis(took));
                Ok(Reading::default())
            }),
        };
        let readings = Readings::start(reads, seconds(3600), WARM_UP).unwrap();
        readings.taken.recv().unwrap();
        let second = readings.taken.recv_timeout(seconds(60)).unwrap();
        assert!(!second.elapsed.late, "{:?}", second.elapsed);
        let twice = Duration::from_millis(600);
        assert!(second.elapsed.processes >= twice, "{:?}", second.elapsed);
    }

    #[test]
    fn the_second_reading_of_the_processes_is_a_warm_up_after_the_first_however_long_the_machine_took()
     {
        let mut slow = true;
        let reads = Reads {
            // The machine slow to read the first time, as a battery's
            // controller can be, and not after.
            system: Box::new(move || {
                if std::mem::take(&mut slow) {
                    std::thread::sleep(Duration::from_millis(400));
                }
                System::default()
            }),
            processes: Box::new(|| Ok(Reading::default())),
        };
        let readings = Readings::start(reads, seconds(3600), WARM_UP).unwrap();
        readings.taken.recv().unwrap();
        let second = readings.taken.recv_timeout(seconds(60)).unwrap();
        assert!(second.elapsed.processes >= WARM_UP, "{:?}", second.elapsed);
    }

    #[test]
    fn a_pace_told_while_it_waits_is_kept_from_then_on_and_it_ends_once_nothing_can_tell_it() {
        use std::io::Read;
        let reads = Reads {
            system: Box::new(System::default),
            processes: Box::new(|| Ok(Reading::default())),
        };
        let hour = seconds(3600);
        let readings = Readings::start(reads, hour, WARM_UP).unwrap();
        // The first, and the second after the warm-up.
        readings.taken.recv().unwrap();
        readings.taken.recv_timeout(seconds(60)).unwrap();
        // An hour off, the next is read at once once told none.
        readings.pace(Duration::ZERO);
        readings.taken.recv_timeout(seconds(60)).unwrap();
        // And then told an hour again, waits for it: once the one handed
        // over and the one being handed over, if any, are taken.
        readings.pace(hour);
        let after =
            std::iter::from_fn(|| readings.taken.recv_timeout(Duration::from_millis(500)).ok())
                .take(3)
                .count();
        assert!(after <= 2, "read again: {after}");
        // Nothing left to tell it, it ends as it waits, and lets go of its
        // end of the pipe.
        let Readings {
            taken,
            woken,
            _awake: awake,
            paced,
        } = readings;
        drop((paced, awake));
        let mut said = Vec::new();
        (&woken).read_to_end(&mut said).unwrap();
        assert_ne!(said.len(), 0, "a byte for each reading");
        drop(taken);
    }
}
