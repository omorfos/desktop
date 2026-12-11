//! Waking at a time on the clock on the wall.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::time::{Duration, SystemTime};

use rustix::io::Errno;
use rustix::time::{
    ClockId, Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, clock_gettime,
    timerfd_create, timerfd_settime,
};

/// The least sleep [`SleepWatch`] finds for certain where its clock
/// brackets are tight: far longer than such a bracket, and far shorter than
/// a real suspend. A growth of this less the bracket's 5 ms is taken for
/// one, as a tight reading may fall short of the truth by that much.
pub const SLEPT: Duration = Duration::from_secs(1);

/// Maximum gap between the two `CLOCK_MONOTONIC` reads in a three-read
/// bracket for a sample to be accepted without retrying.
const BRACKET: Duration = Duration::from_millis(5);

/// How many times a three-read bracket is tried before giving up, so a
/// starved thread never spins forever.
const TRIES: usize = 8;

/// Reads `clock` as a duration since its epoch.
fn read_clock(clock: ClockId) -> Duration {
    // Neither monotonic nor boottime is ever before the machine started.
    let time = clock_gettime(clock);
    let seconds = Duration::from_secs(time.tv_sec.unsigned_abs());
    seconds.saturating_add(Duration::from_nanos(time.tv_nsec.unsigned_abs()))
}

/// Current `CLOCK_MONOTONIC` time in whole milliseconds.
#[must_use]
pub fn monotonic_ms() -> u64 {
    let time = clock_gettime(ClockId::Monotonic);
    let seconds = time.tv_sec.unsigned_abs().saturating_mul(1000);
    seconds.saturating_add(time.tv_nsec.unsigned_abs() / 1_000_000)
}

/// One reading of how long the machine has slept, by a three-read
/// bracket (`MONOTONIC`, `BOOTTIME`, `MONOTONIC`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Sample {
    /// `BOOTTIME` less the later `MONOTONIC`, the bracket's lower bound:
    /// never more than the truth, so a pause between reads can never
    /// inflate it into a false sleep, and short of it by as much as the
    /// two monotonic reads are apart.
    asleep: Duration,
    /// Whether those two reads were no further apart than [`BRACKET`], so
    /// that it is short of the truth by no more than that.
    tight: bool,
}

/// Reads `BOOTTIME - MONOTONIC` using a three-read bracket, retrying up to
/// [`TRIES`] times while the two monotonic reads are further apart than
/// [`BRACKET`], and keeping the tightest bracket seen: so that a starved
/// thread never spins forever, and still has a reading that is never more
/// than the truth.
fn sample(read: &mut dyn FnMut(ClockId) -> Duration) -> Sample {
    let mut best = (Duration::MAX, Duration::ZERO);
    for _ in 0..TRIES {
        let before = read(ClockId::Monotonic);
        let boot = read(ClockId::Boottime);
        let after = read(ClockId::Monotonic);
        let gap = after.saturating_sub(before);
        let asleep = boot.saturating_sub(after);
        if gap < best.0 {
            best = (gap, asleep);
        }
        if gap <= BRACKET {
            break;
        }
    }
    Sample {
        asleep: best.1,
        tight: best.0 <= BRACKET,
    }
}

/// How long the machine has slept since it started: how far the clock
/// that counts sleep is ahead of the one that does not. One that has grown
/// by [`SLEPT`] is how a program that is told of no sleep knows the
/// machine slept.
#[must_use]
fn time_asleep() -> Duration {
    sample(&mut read_clock).asleep
}

/// Tracks whether the machine has slept since the last check, without
/// letting a scheduler pause fake a sleep or upward skew hide a real one.
#[derive(Debug, Default)]
pub struct SleepWatch {
    /// The baseline sleep time recorded at the first tight sample or after
    /// the last detected sleep. Never advanced upward on sub-[`SLEPT`]
    /// readings, so small skew cannot mask a real sleep.
    baseline: Option<Duration>,
    /// Optional test clock giving total time asleep in milliseconds.
    asleep: Option<std::sync::Arc<std::sync::atomic::AtomicU64>>,
}

impl SleepWatch {
    /// A watch with no baseline yet.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            baseline: None,
            asleep: None,
        }
    }

    /// Replaces the real clocks with `asleep` (milliseconds asleep) for
    /// tests, resetting any baseline recorded from the real clocks.
    pub fn set_clock(&mut self, asleep: std::sync::Arc<std::sync::atomic::AtomicU64>) {
        self.baseline = None;
        self.asleep = Some(asleep);
    }

    /// Total time the machine has slept since boot, from the test clock if
    /// set or the real clocks otherwise.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        self.asleep.as_ref().map_or_else(time_asleep, |told| {
            Duration::from_millis(told.load(std::sync::atomic::Ordering::Relaxed))
        })
    }

    /// Checks whether the machine has slept by at least [`SLEPT`] since
    /// the baseline.
    pub fn slept(&mut self) -> bool {
        let sample = self.asleep.as_ref().map_or_else(
            || sample(&mut read_clock),
            |told| Sample {
                asleep: Duration::from_millis(told.load(std::sync::atomic::Ordering::Relaxed)),
                tight: true,
            },
        );
        self.update(sample)
    }

    /// Applies one bracketed sample to the baseline, returning whether a
    /// sleep of at least [`SLEPT`] occurred. Each sample may fall short of
    /// the truth by as much as [`BRACKET`], so a growth of [`SLEPT`] less
    /// [`BRACKET`] is taken for one: a sleep of [`SLEPT`] read at its worst
    /// grows by that much, and awake nothing grows by more than [`BRACKET`].
    ///
    /// A sample whose bracket was wide, read by a thread held up between
    /// its reads, is never more than the truth either: grown that much over
    /// a tight baseline, it is a sleep, which is not to be missed because
    /// the machine is busy as it wakes. Being short of the truth by however
    /// long the thread was held, it never sets the first baseline; and once
    /// it has said a sleep and the watch counts from it, each sample after
    /// may say the same sleep again until one is tight, the lesser harm: a
    /// bounded number of times, as each moves the baseline up by at least
    /// [`SLEPT`] less [`BRACKET`] and never past the truth.
    fn update(&mut self, sample: Sample) -> bool {
        let Some(before) = self.baseline else {
            if sample.tight {
                self.baseline = Some(sample.asleep);
            }
            return false;
        };
        if sample.asleep.saturating_sub(before) >= SLEPT.saturating_sub(BRACKET) {
            self.baseline = Some(sample.asleep);
            true
        } else {
            false
        }
    }
}

/// A file descriptor that becomes readable at a time on the clock on the
/// wall, and as soon as that clock is set, as it is after the machine
/// wakes from sleep, when the time is to be asked again.
///
/// A time waited for by how long has passed, as a poll's timeout is, does
/// not move while the machine sleeps, nor when the clock is set: a minute
/// due before a night asleep would come a minute after waking.
#[derive(Debug)]
pub struct Alarm {
    timer: OwnedFd,
}

impl Alarm {
    /// An alarm that is told of no time yet.
    ///
    /// # Errors
    ///
    /// Returns an error if the kernel will not make the timer.
    pub fn new() -> io::Result<Self> {
        Self::made().map_err(io::Error::from)
    }

    /// As [`Alarm::new`], with the kernel's error as it is.
    pub(crate) fn made() -> rustix::io::Result<Self> {
        let flags = TimerfdFlags::NONBLOCK | TimerfdFlags::CLOEXEC;
        timerfd_create(TimerfdClockId::Realtime, flags).map(|timer| Self { timer })
    }

    /// Has it ring at `at`, in place of any time it was told before; or
    /// not by the clock at all, if at none. A time the kernel cannot be
    /// told of is not waited for.
    pub fn wake_at(&self, at: Option<SystemTime>) {
        let since = at.map(|at| {
            let since = at
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default();
            // To the kernel no time at all is never.
            since.max(Duration::from_nanos(1))
        });
        let at = since.map_or(Timespec::default(), |since| Timespec {
            tv_sec: i64::try_from(since.as_secs()).unwrap_or(i64::MAX),
            tv_nsec: i64::from(since.subsec_nanos()),
        });
        let when = Itimerspec {
            it_interval: Timespec::default(),
            it_value: at,
        };
        let flags = TimerfdTimerFlags::ABSTIME | TimerfdTimerFlags::CANCEL_ON_SET;
        let _told = timerfd_settime(&self.timer, flags, &when);
    }

    /// Whether the time it was told to ring at has come, or the clock was
    /// set since, which is reason enough to ask the time again. It is quiet
    /// again once asked.
    #[must_use]
    pub fn rang(&self) -> bool {
        let mut count = [0; 8];
        let read = rustix::io::read(&self.timer, &mut count);
        read.map_or_else(|error| error != Errno::AGAIN, |_| true)
    }
}

impl AsFd for Alarm {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.timer.as_fd()
    }
}

#[cfg(test)]
mod tests {
    use rustix::event::{PollFd, PollFlags, poll};

    use super::*;

    /// A sample of a tight bracket, `millis` asleep.
    fn tight(millis: u64) -> Sample {
        Sample {
            asleep: Duration::from_millis(millis),
            tight: true,
        }
    }

    /// A sample of a bracket wider than [`BRACKET`], `millis` asleep at
    /// least.
    fn wide(millis: u64) -> Sample {
        Sample {
            asleep: Duration::from_millis(millis),
            tight: false,
        }
    }

    /// Whether `alarm` becomes readable within `millis`.
    fn readable(alarm: &Alarm, millis: i64) -> bool {
        let mut fds = [PollFd::new(alarm, PollFlags::IN)];
        let timeout = Timespec {
            tv_sec: millis / 1000,
            tv_nsec: (millis % 1000) * 1_000_000,
        };
        poll(&mut fds, Some(&timeout)).unwrap() > 0
    }

    #[test]
    fn the_time_asleep_does_not_grow_awake_and_monotonic_ms_advances() {
        let before_ms = monotonic_ms();
        let before = time_asleep();
        let direct = read_clock(ClockId::Boottime).saturating_sub(read_clock(ClockId::Monotonic));
        assert!(
            before.abs_diff(direct) < Duration::from_millis(100),
            "{before:?} vs direct {direct:?}"
        );
        // Awake for longer than a sleep is taken to be, it grows by no
        // more than clock jitter, never by SLEPT.
        std::thread::sleep(SLEPT + Duration::from_millis(100));
        let grown = time_asleep().saturating_sub(before);
        assert!(grown < SLEPT, "grew by {grown:?}");
        assert!(
            monotonic_ms().saturating_sub(before_ms) >= 1000,
            "monotonic_ms did not advance"
        );
    }

    #[test]
    fn a_three_read_bracket_retries_past_a_stall_and_never_fakes_or_hides_a_sleep() {
        let ms = Duration::from_millis;
        // Try 1 stalls 1.5 s between MONOTONIC and BOOTTIME; try 2 is tight.
        let seq = [
            ms(10_000),
            ms(16_500),
            ms(11_500), // gap 1.5 s -> retry
            ms(11_501),
            ms(16_501),
            ms(11_502), // gap 1 ms -> boot - after = 4999 ms
        ];
        let mut i = 0;
        let read = sample(&mut |_| {
            let v = seq[i];
            i += 1;
            v
        });
        assert_eq!(read, tight(4999));
        assert_eq!(i, 6);

        // Every try stalled: the tightest bracket is taken, the fourth, and
        // said to be wide; and its lower bound never inflates into a false
        // sleep.
        let mut m = 0;
        let tightest = sample(&mut |clock| {
            m += 1;
            let try_no = (m - 1) / 3;
            let gap = if try_no == 3 { 20 } else { 2000 };
            // Each try reads a sleep of its own, so the one taken shows.
            let own = 10 * u64::try_from(try_no).unwrap();
            match clock {
                ClockId::Monotonic if m % 3 == 1 => ms(10_000),
                ClockId::Boottime => ms(15_000 + gap + own),
                _ => ms(10_000 + gap),
            }
        });
        assert_eq!(tightest, wide(5030), "the tightest bracket, the fourth");
        assert_eq!(m, TRIES * 3);

        // A bracket as wide as BRACKET is tight, and one a millisecond
        // wider is not.
        for (gap, tight) in [(BRACKET, true), (BRACKET + ms(1), false)] {
            let mut reads = [ms(10_000), ms(15_000), ms(10_000) + gap]
                .into_iter()
                .cycle();
            let read = sample(&mut |_| reads.next().unwrap());
            assert_eq!(read.tight, tight, "{gap:?}");
        }

        // SleepWatch: a wide first sample sets no baseline; sub-SLEPT drift
        // does not advance it, so a subsequent 1.2 s sleep is not masked.
        let mut watch = SleepWatch::default();
        assert!(!watch.update(wide(4000)));
        assert!(!watch.update(tight(5000)), "where it counts from");
        assert!(!watch.update(wide(4000)));
        assert!(!watch.update(tight(5400)));
        assert!(!watch.update(tight(5994)));
        assert!(watch.update(tight(6200)));
        assert!(!watch.update(tight(7194)));
        assert!(watch.update(tight(7200)));

        // On the real clocks, awake: what is read is what the clocks say,
        // and a second reading is no sleep after a first.
        let mut live = SleepWatch::new();
        let direct = read_clock(ClockId::Boottime).saturating_sub(read_clock(ClockId::Monotonic));
        assert!(live.elapsed().abs_diff(direct) < Duration::from_millis(100));
        assert!(!live.slept(), "a first reading sets where it counts from");
        assert!(!live.slept(), "awake");
        // A test's clock in place of them counts from itself, whatever the
        // real clocks had read.
        let fake = std::sync::Arc::new(std::sync::atomic::AtomicU64::new(3000));
        live.set_clock(std::sync::Arc::clone(&fake));
        assert_eq!(live.elapsed(), ms(3000));
        assert!(!live.slept(), "counts afresh from the test's clock");
        fake.store(4000, std::sync::atomic::Ordering::Relaxed);
        assert!(live.slept());
    }

    #[test]
    fn a_sleep_of_a_second_is_found_however_far_each_bracket_erred() {
        let ms = Duration::from_millis;
        // Each sample is as much as BRACKET short of the truth. A sleep of
        // 1,001 ms after a sample 1 ms short, read 4 ms short: 998 ms.
        let mut watch = SleepWatch::new();
        assert!(!watch.update(tight(4999)));
        assert!(watch.update(tight(5997)), "a sleep of 1,001 ms");
        // A sleep of exactly SLEPT after a true sample, read BRACKET short.
        let mut watch = SleepWatch::new();
        assert!(!watch.update(tight(5000)));
        let worst = (ms(5000) + SLEPT).saturating_sub(BRACKET);
        assert!(
            watch.update(Sample {
                asleep: worst,
                tight: true
            }),
            "a sleep of SLEPT"
        );
        // Awake, a sample grows by no more than BRACKET: never a sleep.
        let mut watch = SleepWatch::new();
        assert!(!watch.update(tight(5000)));
        let awake = Sample {
            asleep: ms(5000) + BRACKET,
            tight: true,
        };
        assert!(!watch.update(awake));
    }

    #[test]
    fn a_sleep_read_only_by_a_thread_held_up_between_its_reads_is_found_and_none_made_up() {
        // As a busy machine wakes, every bracket may be wide: the lower
        // bound of the tightest says a sleep it has grown by.
        let mut watch = SleepWatch::new();
        assert!(!watch.update(tight(5000)));
        assert!(watch.update(wide(6200)), "a sleep of at least 1.2 s");
        // Counted from that, short of the truth by as much as 2.8 s, each
        // sample after may say it again, wide ones each a second further,
        // until a tight one, which the watch then counts from.
        assert!(watch.update(wide(7300)), "the same sleep, said again");
        assert!(watch.update(tight(9000)), "and again");
        assert!(!watch.update(tight(9000)));
        assert!(!watch.update(wide(8000)));
        // Awake, a wide bracket's lower bound is no more than the truth: it
        // never grows over a tight baseline, however wide.
        let mut watch = SleepWatch::new();
        assert!(!watch.update(tight(5000)));
        assert!(!watch.update(wide(5004)));
        assert!(!watch.update(wide(3000)));
        assert!(watch.update(tight(5995)), "and a sleep after is found");
    }

    #[test]
    fn an_alarm_rings_once_at_the_time_it_is_told_and_not_before() {
        let alarm = Alarm::new().unwrap();
        assert!(!alarm.rang(), "told of no time");
        let soon = SystemTime::now() + Duration::from_millis(30);
        alarm.wake_at(Some(soon));
        assert!(!alarm.rang(), "not yet");
        assert!(readable(&alarm, 1000));
        assert!(SystemTime::now() >= soon);
        assert!(alarm.rang());
        assert!(!alarm.rang(), "once");
    }

    #[test]
    fn an_alarm_for_a_time_gone_by_rings_at_once_and_one_for_none_never() {
        let alarm = Alarm::new().unwrap();
        alarm.wake_at(Some(SystemTime::UNIX_EPOCH));
        assert!(readable(&alarm, 100));
        assert!(alarm.rang());
        alarm.wake_at(Some(SystemTime::now() + Duration::from_millis(20)));
        alarm.wake_at(None);
        assert!(!readable(&alarm, 60), "told of no time after all");
        assert!(!alarm.rang());
    }
}
