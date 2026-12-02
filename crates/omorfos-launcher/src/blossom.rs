//! The modes coming out of the launcher, each on glass of its own, one by
//! one in the order they are read, as a palm opens a finger at a time,
//! each rising to its place as the compositor fades it in and grows it;
//! and folding back as they go, the last out the first in (ADR 123, the
//! addenda on the modes as buttons of their own).
//!
//! Nothing here knows of Wayland: it says, by the launcher's own clock,
//! which modes are out and how far each has still to rise, and which still
//! stand as they fold back.

use std::ops::Range;
use std::time::Duration;

use omorfos_config::Easing;

/// How long after one mode the next comes out.
const APART: Duration = Duration::from_millis(70);

/// The longest after the first that the last comes out, however many
/// modes there are: more come closer together.
const WITHIN: Duration = Duration::from_millis(170);

/// How long each takes to rise to its place, as long as anything coming
/// onto the screen takes to come (DESIGN.md, "Movement").
const RISES: Duration = Duration::from_millis(180);

/// How far under its place each comes out, in units of layout.
const FROM: u8 = 8;

/// How long after one mode the next is let go as they fold back.
const BACK: Duration = Duration::from_millis(40);

/// The modes on their way out, from when they began to come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Blossom {
    /// When they began to come out, by the launcher's clock.
    began: Duration,
    /// Whether they move: with `reduce_motion`, or a theme that moves
    /// nothing, they are all out at once, in their places.
    moves: bool,
    /// Whether they are read from the left, as they are in every language
    /// the desktop speaks so far; from the right, they come from the right.
    from_the_left: bool,
}

impl Blossom {
    /// Modes that began to come out at `began`, moving as they do if
    /// `moves`, in the order they are read, `from_the_left` or not.
    pub(crate) const fn new(began: Duration, moves: bool, from_the_left: bool) -> Self {
        Self {
            began,
            moves,
            from_the_left,
        }
    }

    /// Which of `count` modes, counted from the left, are out at `now`:
    /// those that have had the time to come, which are a run of them from
    /// where they begin to be read.
    pub(crate) fn out(&self, count: usize, now: Duration) -> Range<usize> {
        if !self.moves {
            return 0..count;
        }
        let since = now.saturating_sub(self.began);
        let came = |place: usize| self.delay(place, count) <= since;
        let first = (0..count).position(came).unwrap_or(count);
        let end = (0..count).rposition(came).map_or(first, |last| last + 1);
        first..end
    }

    /// How far under its place the mode `place` of `count`, counted from
    /// the left, is at `now`, once it is out, in units of layout.
    pub(crate) fn at(&self, place: usize, count: usize, now: Duration) -> u32 {
        if !self.moves {
            return 0;
        }
        let since = now.saturating_sub(self.began);
        let gone = since.saturating_sub(self.delay(place, count));
        let share = (gone.as_secs_f32() / RISES.as_secs_f32()).min(1.0);
        let left = 1.0 - Easing::EaseOut.at(share);
        units(left * f32::from(FROM))
    }

    /// Whether any of `count` modes is yet to come out, or still rising,
    /// at `now`.
    pub(crate) fn moving(&self, count: usize, now: Duration) -> bool {
        let last = (0..count).map(|place| self.delay(place, count)).max();
        let last = last.unwrap_or_default().saturating_add(RISES);
        let done = self.began.saturating_add(last);
        self.moves && now < done
    }

    /// How long after the first the mode `place` of `count` comes out:
    /// [`APART`] after the one read before it, or less, so that the last
    /// comes [`WITHIN`] at most.
    fn delay(&self, place: usize, count: usize) -> Duration {
        let gaps = u32::try_from(count.saturating_sub(1)).unwrap_or(u32::MAX);
        let step = APART.min(WITHIN / gaps.max(1));
        let rank = rank(place, count, self.from_the_left);
        step.saturating_mul(u32::try_from(rank).unwrap_or(u32::MAX))
    }

    /// The same modes folding back from `began`, by the launcher's clock.
    pub(crate) const fn fold(&self, began: Duration) -> Fold {
        Fold {
            began,
            moves: self.moves,
            from_the_left: self.from_the_left,
        }
    }
}

/// The modes folding back, from when they began to go: the last out the
/// first let go, [`BACK`] apart, for the compositor to fade each out as it
/// does anything that goes. With nothing moving, all go at once.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fold {
    began: Duration,
    moves: bool,
    from_the_left: bool,
}

impl Fold {
    /// Which of `count` modes, counted from the left, still stand at `now`:
    /// a run of them from where they begin to be read.
    pub(crate) fn standing(&self, count: usize, now: Duration) -> Range<usize> {
        let since = now.saturating_sub(self.began);
        let stays = |place: usize| self.moves && self.delay(place, count) > since;
        let first = (0..count).position(stays).unwrap_or(count);
        let end = (0..count).rposition(stays).map_or(first, |last| last + 1);
        first..end
    }

    /// When the next of `count` modes that still stand at `now` is let go,
    /// if any is.
    pub(crate) fn next(&self, count: usize, now: Duration) -> Option<Duration> {
        let standing = self.standing(count, now);
        let delays = standing.map(|place| self.delay(place, count));
        delays.min().map(|delay| self.began.saturating_add(delay))
    }

    /// How long after they began to go the mode `place` of `count` is let
    /// go: [`BACK`] after the one read after it.
    fn delay(&self, place: usize, count: usize) -> Duration {
        let rank = rank(place, count, self.from_the_left);
        let after = count.saturating_sub(1).saturating_sub(rank);
        BACK.saturating_mul(u32::try_from(after).unwrap_or(u32::MAX))
    }
}

/// Where the mode `place` of `count`, counted from the left, comes in the
/// order they are read: from the left, or from the right.
const fn rank(place: usize, count: usize, from_the_left: bool) -> usize {
    if from_the_left {
        place
    } else {
        count.saturating_sub(1).saturating_sub(place)
    }
}

/// The whole number of units, from none to [`FROM`], nearest `length`:
/// chosen among them, so that nothing is cast and nothing lost.
fn units(length: f32) -> u32 {
    let off = |whole: &u8| (f32::from(*whole) - length).abs();
    let nearest = (0..=FROM).min_by(|one, other| off(one).total_cmp(&off(other)));
    u32::from(nearest.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// When each of `count` modes comes out, after the first, read from
    /// the left or not.
    fn delays(count: usize, from_the_left: bool) -> Vec<u64> {
        let blossom = Blossom::new(ms(0), true, from_the_left);
        let each = (0..count).map(|place| blossom.delay(place, count).as_millis());
        each.map(|millis| u64::try_from(millis).unwrap_or(u64::MAX))
            .collect()
    }

    #[test]
    fn the_modes_come_out_one_by_one_from_the_left_seventy_ms_apart() {
        assert_eq!(delays(1, true), [0]);
        // Two, as there are today: the whole about 250 ms.
        assert_eq!(delays(2, true), [0, 70]);
        assert_eq!(delays(3, true), [0, 70, 140]);
    }

    #[test]
    fn read_from_the_right_they_come_out_from_the_right() {
        assert_eq!(delays(2, false), [70, 0]);
        assert_eq!(delays(3, false), [140, 70, 0]);
        let blossom = Blossom::new(ms(1000), true, false);
        assert_eq!(blossom.out(3, ms(1000)), 2..3);
        assert_eq!(blossom.out(3, ms(1070)), 1..3);
    }

    #[test]
    fn however_many_there_are_the_last_comes_within_170_ms_of_the_first() {
        assert_eq!(delays(4, true), [0, 56, 113, 169]);
        for count in 1..40 {
            let last = delays(count, true).into_iter().max().unwrap_or_default();
            assert!(last <= 170, "{count}: {last}");
        }
    }

    #[test]
    fn they_come_out_a_finger_at_a_time() {
        let blossom = Blossom::new(ms(1000), true, true);
        assert_eq!(blossom.out(3, ms(1000)), 0..1);
        assert_eq!(blossom.out(3, ms(1069)), 0..1);
        assert_eq!(blossom.out(3, ms(1070)), 0..2);
        assert_eq!(blossom.out(3, ms(1140)), 0..3);
        // Of none, none; and before they began, as by a clock that went
        // back, the first.
        assert_eq!(blossom.out(0, ms(1000)), 0..0);
        assert_eq!(blossom.out(3, ms(500)), 0..1);
    }

    #[test]
    fn each_rises_eight_to_its_place_over_180_ms_once_it_is_out() {
        let blossom = Blossom::new(ms(1000), true, true);
        let down = |place, count, at| blossom.at(place, count, ms(at));
        assert_eq!(down(0, 2, 1000), 8);
        assert_eq!(down(1, 2, 1070), 8);
        // Easing out: more than half way up in the first half of the time.
        let half = down(0, 2, 1090);
        assert!(half < 4, "{half}");
        // In its place once its time is up, and staying there.
        assert_eq!(down(0, 2, 1180), 0);
        assert_eq!(down(1, 2, 1250), 0);
        assert_eq!(down(1, 2, 5000), 0);
    }

    #[test]
    fn they_move_until_the_last_is_in_its_place() {
        let blossom = Blossom::new(ms(1000), true, true);
        // Two: the second out at 70, up at 250.
        assert!(blossom.moving(2, ms(1000)));
        assert!(blossom.moving(2, ms(1249)));
        assert!(!blossom.moving(2, ms(1250)));
        // However many, up by 350.
        assert!(!blossom.moving(9, ms(1350)));
    }

    #[test]
    fn with_nothing_moving_every_mode_is_out_at_once_in_its_place() {
        let still = Blossom::new(ms(1000), false, true);
        assert_eq!(still.out(5, ms(1000)), 0..5);
        for place in 0..5 {
            assert_eq!(still.at(place, 5, ms(1000)), 0);
        }
        assert!(!still.moving(5, ms(1000)));
    }

    #[test]
    fn they_fold_back_the_last_out_first_forty_ms_apart() {
        let fold = Blossom::new(ms(0), true, true).fold(ms(2000));
        // Of three from the left: the right one let go at once, the next
        // 40 ms on, the first last.
        assert_eq!(fold.standing(3, ms(2000)), 0..2);
        assert_eq!(fold.next(3, ms(2000)), Some(ms(2040)));
        assert_eq!(fold.standing(3, ms(2039)), 0..2);
        assert_eq!(fold.standing(3, ms(2040)), 0..1);
        assert_eq!(fold.next(3, ms(2040)), Some(ms(2080)));
        assert_eq!(fold.standing(3, ms(2080)).len(), 0);
        assert_eq!(fold.next(3, ms(2080)), None);
        // Read from the right, the left one goes first.
        let fold = Blossom::new(ms(0), true, false).fold(ms(2000));
        assert_eq!(fold.standing(3, ms(2000)), 1..3);
        assert_eq!(fold.standing(3, ms(2040)), 2..3);
    }

    #[test]
    fn with_nothing_moving_they_all_go_at_once() {
        let fold = Blossom::new(ms(0), false, true).fold(ms(2000));
        assert_eq!(fold.standing(3, ms(2000)).len(), 0);
        assert_eq!(fold.next(3, ms(2000)), None);
    }
}
