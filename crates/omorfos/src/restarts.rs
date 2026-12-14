//! Starting again what has stopped, but not for ever.
//!
//! The X server, the panel and the notifications are each started again
//! if they stop when they should not have. Something that stops as soon as
//! it is started would otherwise be started over and over, so each is
//! allowed only so many restarts in a while before it is given up on.

use std::time::{Duration, Instant};

/// How many times something is started again, within [`LATELY`], before it
/// is given up on.
const MOST: usize = 3;

/// How long a restart counts against the next, and how long what was
/// started again has to go on before it is trusted again.
pub(crate) const LATELY: Duration = Duration::from_secs(60);

/// How many times in a row the X server is cut off for not answering
/// before it is given up on: the third time it is.
const MOST_CUT: u8 = 3;

/// When something was started again after stopping, lately.
#[derive(Debug, Default)]
pub(crate) struct Restarts(Vec<Instant>);

impl Restarts {
    /// Whether what has just stopped, at `now`, may be started again. If
    /// so, this counts as one more time that it was.
    pub(crate) fn allow(&mut self, now: Instant) -> bool {
        self.0
            .retain(|at| now.saturating_duration_since(*at) < LATELY);
        let allowed = self.0.len() < MOST;
        if allowed {
            self.0.push(now);
        }
        allowed
    }
}

/// How many times in a row the X server has been cut off for not
/// answering, with none between that went on for [`LATELY`] (ADR 140).
///
/// A cut comes only after the X server has been waited on for twice as
/// long as it is given to answer, ten seconds each, so cuts are never as
/// close as [`Restarts`] counts: an X server that answers nothing each
/// time it is started would be started again for good, the desktop
/// frozen for most of the time. So they are counted apart, by how many
/// in a row, whatever the time between.
#[derive(Debug, Default)]
pub(crate) struct Cuts(u8);

impl Cuts {
    /// Whether an X server that has just stopped may be started again:
    /// cut off or not, and having gone on for [`LATELY`] or not, which
    /// forgives the cuts before it.
    pub(crate) fn allow(&mut self, cut: bool, lasted: bool) -> bool {
        if lasted {
            self.0 = 0;
        }
        self.0 += u8::from(cut);
        self.0 < MOST_CUT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_stops_is_started_again_three_times_in_a_minute_and_no_more() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut restarts = Restarts::default();
        assert!(restarts.allow(after(0)));
        assert!(restarts.allow(after(1)));
        assert!(restarts.allow(after(2)));
        assert!(!restarts.allow(after(3)), "given up on");
        assert!(!restarts.allow(after(59)), "and that does not count");
    }

    #[test]
    fn what_has_gone_a_while_without_stopping_is_trusted_again() {
        let start = Instant::now();
        let after = |seconds| start + Duration::from_secs(seconds);
        let mut restarts = Restarts::default();
        for second in 0..3 {
            assert!(restarts.allow(after(second)));
        }
        assert!(!restarts.allow(after(30)));
        assert!(restarts.allow(after(60)), "the first is forgotten");
        assert!(!restarts.allow(after(60)), "the others are not yet");
        assert!(restarts.allow(after(200)));
    }

    #[test]
    fn the_x_server_cut_off_three_times_in_a_row_is_given_up_on_however_far_apart() {
        let mut cuts = Cuts::default();
        assert!(cuts.allow(true, false));
        assert!(
            cuts.allow(false, false),
            "a stop that is not a cut counts for nothing"
        );
        assert!(cuts.allow(true, false));
        assert!(!cuts.allow(true, false), "given up on");
    }

    #[test]
    fn an_x_server_that_went_on_a_while_forgives_the_cuts_before_it() {
        let mut cuts = Cuts::default();
        assert!(cuts.allow(true, false));
        assert!(cuts.allow(true, false));
        assert!(cuts.allow(true, true), "the two before are forgiven");
        assert!(cuts.allow(false, true));
        assert!(cuts.allow(true, false));
        assert!(cuts.allow(true, false));
        assert!(!cuts.allow(true, false));
    }
}
