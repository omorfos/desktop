//! Waking at a time on the clock on the wall.

use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::time::{Duration, SystemTime};

use rustix::io::Errno;
use rustix::time::{
    Itimerspec, TimerfdClockId, TimerfdFlags, TimerfdTimerFlags, Timespec, timerfd_create,
    timerfd_settime,
};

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
