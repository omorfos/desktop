//! How a box that asks is answered (ADR 111): only by what was meant for
//! it. The keyboard starts on the button that refuses; the buttons that
//! give answer nothing until the box has been on the screen for
//! [`ARMED_AFTER`], one pressed too soon starting it again, to
//! [`ARMED_AT_MOST`], and the keyboard moved to one waiting
//! [`ARMED_AFTER`] there, and taken back to the button that refuses by any
//! other key; a key counts as it is let go, and only if it
//! went down while the box was up; a press counts as it is let go on the
//! button it went down on; and either that went down too soon gives
//! nothing, however late it is let go. What refuses answers at once.
//!
//! It is a model and no more: each box that asks feeds it what it is told
//! of keys, the pointer and the time, and draws the button that has the
//! keyboard as `:focus`.

use std::time::Duration;

use crate::Moment;

/// How long after a box is first shown its buttons that give answer
/// nothing: as long as browsers keep a question from being answered by
/// what was meant for something else.
pub const ARMED_AFTER: Duration = Duration::from_millis(500);

/// How long after a box is first shown a press too soon may keep its
/// buttons that give from answering, at most.
pub const ARMED_AT_MOST: Duration = Duration::from_secs(2);

/// How many keys going down are kept count of at once; another held as
/// well counts for nothing as it is let go.
const HELD_AT_ONCE: usize = 8;

/// What a key is to a box that asks.
///
/// The buttons are side by side, so the keyboard moves among them by Tab
/// and the arrows across, and not round from the last to the first: one
/// key meant for something else, an arrow in a list, does not take it from
/// refusing to giving.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    /// Enter or space: presses the button the keyboard is on.
    Enter,
    /// Escape: refuses, from anywhere.
    Escape,
    /// Tab or Right: the keyboard to the next button, if there is one.
    On,
    /// Shift+Tab or Left: the keyboard to the button before, if there is
    /// one.
    Back,
    /// Anything else but a modifier, which its caller leaves out: it
    /// answers nothing, and takes the keyboard back to the button that
    /// refuses as it goes down, as it was meant for something else, and so
    /// may be what follows it.
    Other,
}

/// How soon a key went down.
#[derive(Debug, Clone, Copy)]
struct Soon {
    /// Before the box had been shown long enough: it gives nothing, and a
    /// move moves nothing.
    shown: bool,
    /// Before the keyboard had rested long enough where it was moved to.
    moved: bool,
}

/// A box that asks, of `N` buttons, being answered, by time `T`.
#[derive(Debug, Clone)]
pub struct Answering<T, const N: usize> {
    /// The button that refuses, where the keyboard starts.
    refuses: usize,
    /// The button the keyboard is on.
    focus: usize,
    /// When the box was first shown, and when its buttons that give may
    /// answer from.
    shown: Option<(T, T)>,
    /// From when the button the keyboard was moved to may answer by it.
    rested: Option<T>,
    /// The keys that went down while the box was up, and are down still,
    /// each with what it was as it went down, which it is as it is let go
    /// though a modifier was let go first, and whether it went down too
    /// soon to give, after the box was shown or the keyboard moved.
    down: [(u32, Held, Soon); HELD_AT_ONCE],
    held: usize,
    /// The button the pointer went down on, if it went down on one, and
    /// whether too soon to give.
    pressed: Option<(usize, bool)>,
}

impl<T: Moment + PartialOrd, const N: usize> Answering<T, N> {
    /// A box whose button `refuses` refuses, with the keyboard on it.
    #[must_use]
    pub const fn new(refuses: usize) -> Self {
        Self {
            refuses,
            focus: refuses,
            shown: None,
            rested: None,
            down: [(
                0,
                Held::Other,
                Soon {
                    shown: false,
                    moved: false,
                },
            ); HELD_AT_ONCE],
            held: 0,
            pressed: None,
        }
    }

    /// Takes in that the box is on the screen at `now`; only the first
    /// time counts.
    pub fn shown(&mut self, now: T) {
        if self.shown.is_none() {
            self.shown = Some((now, now.after(ARMED_AFTER)));
        }
    }

    /// Whether the box has been taken to be on the screen.
    #[must_use]
    pub const fn is_shown(&self) -> bool {
        self.shown.is_some()
    }

    /// From when the buttons that give may answer, once the box has been
    /// taken to be on the screen: for what waits for keys to know how long
    /// it waits for the box to be answerable.
    #[must_use]
    pub fn armed(&self) -> Option<T> {
        self.shown.map(|(_, armed)| armed)
    }

    /// The button the keyboard is on.
    #[must_use]
    pub const fn focus(&self) -> usize {
        self.focus
    }

    /// Takes a key, by its `code`, going down or up, at `now`, `held` being
    /// what it is: the button it answers, if it answers one. Let go, it is
    /// what it was as it went down.
    pub fn key(&mut self, code: u32, held: Held, pressed: bool, now: T) -> Option<usize> {
        let shown = self.shown?;
        if pressed {
            if held == Held::Other {
                self.focus = self.refuses;
                self.rested = None;
            }
            let soon = Soon {
                shown: self.early(shown, now),
                moved: self.resting(now),
            };
            if self.held < HELD_AT_ONCE {
                self.down[self.held] = (code, held, soon);
                self.held += 1;
            }
            return None;
        }
        let at = self.down[..self.held]
            .iter()
            .position(|one| one.0 == code)?;
        let (_, held, soon) = self.down[at];
        self.held -= 1;
        self.down[at] = self.down[self.held];
        match held {
            Held::Enter => {
                // Gone down too soon after the keyboard moved, or let go
                // too soon after a move made while it was held, it is not
                // meant for what the keyboard is on.
                let moved = soon.moved || self.resting(now);
                let gives = self.focus != self.refuses;
                (!(gives && (soon.shown || moved))).then_some(self.focus)
            }
            Held::Escape => Some(self.refuses),
            // A move gone down before the box could be seen was meant for
            // something else, and moves nothing.
            Held::On | Held::Back if soon.shown => None,
            Held::On => self.moved((self.focus + 1).min(N.saturating_sub(1)), now),
            Held::Back => self.moved(self.focus.saturating_sub(1), now),
            Held::Other => None,
        }
    }

    /// Whether the keyboard has not rested long enough by `now` where it
    /// was last moved to.
    fn resting(&self, now: T) -> bool {
        self.rested.is_some_and(|rested| now < rested)
    }

    /// The keyboard moved to `focus` at `now`, or was moved where it could
    /// go no further: a button that gives answers by it only a moment after
    /// the last move key, so that a run of Tabs through a form, each in
    /// less than that, and Enter do not say yes.
    fn moved(&mut self, focus: usize, now: T) -> Option<usize> {
        self.focus = focus;
        self.rested = Some(now.after(ARMED_AFTER));
        None
    }

    /// Takes in that the box is shown again at `now`, as it is once it has
    /// the keyboard after not having it, as when the session it was put up
    /// behind is unlocked, or is laid out anew with its buttons moved, as
    /// when the theme changes while it is up: what gives waits again as
    /// it did when the box was first shown, and where the keyboard was
    /// moved to, as when it came there.
    ///
    /// What was held down before is forgotten: a press or a key from before
    /// answers nothing as it is let go, and keys whose going up the box
    /// never heard of, as it had lost the keyboard, are no longer counted.
    pub fn again(&mut self, now: T) {
        self.shown = self.shown.map(|_| (now, now.after(ARMED_AFTER)));
        self.rested = self.rested.map(|_| now.after(ARMED_AFTER));
        self.pressed = None;
        self.held = 0;
    }

    /// Whether what goes down at `now`, the box `shown` as it was, is too
    /// soon to give, which starts the wait again.
    fn early(&mut self, (first, armed): (T, T), now: T) -> bool {
        let early = now < armed;
        if early {
            self.wait(first, now);
        }
        early
    }

    /// Takes the pointer's button going down or up, on button `on` if it
    /// is on one, at `now`: the button it answers, if it answers one.
    pub fn press(&mut self, on: Option<usize>, pressed: bool, now: T) -> Option<usize> {
        let shown = self.shown?;
        if pressed {
            let early = on.is_some_and(|on| on != self.refuses) && self.early(shown, now);
            self.pressed = on.map(|on| (on, early));
            return None;
        }
        let (went, early) = self.pressed.take()?;
        let button = on.filter(|button| went == *button)?;
        // Gone down after the wait, it is let go after it too.
        (!(early && button != self.refuses)).then_some(button)
    }

    /// Something that would give came too soon, at `now`, the box first
    /// shown at `first`: the buttons that give wait again, to
    /// [`ARMED_AT_MOST`] after then.
    fn wait(&mut self, first: T, now: T) {
        let again = now.after(ARMED_AFTER);
        let most = first.after(ARMED_AT_MOST);
        self.shown = Some((first, if again < most { again } else { most }));
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// A box of two buttons, the first refusing, shown at the start.
    fn shown() -> Answering<Duration, 2> {
        let mut answering = Answering::new(0);
        answering.shown(ms(0));
        answering
    }

    /// A key, by `code`, pressed and let go at `at`.
    fn tap(
        answering: &mut Answering<Duration, 2>,
        code: u32,
        held: Held,
        at: Duration,
    ) -> Option<usize> {
        let down = answering.key(code, held, true, at);
        assert_eq!(down, None, "nothing answers as a key goes down");
        answering.key(code, held, false, at)
    }

    /// The pointer pressed on `down` and let go on `up` at `at`.
    fn click(
        answering: &mut Answering<Duration, 2>,
        (down, up): (Option<usize>, Option<usize>),
        at: Duration,
    ) -> Option<usize> {
        assert_eq!(answering.press(down, true, at), None);
        answering.press(up, false, at)
    }

    #[test]
    fn the_keyboard_starts_on_refusing_and_moves_without_going_round() {
        let mut answering = shown();
        assert_eq!(answering.focus(), 0);
        tap(&mut answering, 23, Held::Back, ms(1001));
        assert_eq!(answering.focus(), 0, "not round, back to the last");
        assert_eq!(tap(&mut answering, 23, Held::On, ms(1001)), None);
        assert_eq!(answering.focus(), 1);
        tap(&mut answering, 23, Held::On, ms(1002));
        assert_eq!(answering.focus(), 1, "not round to the first");
        tap(&mut answering, 23, Held::Back, ms(1003));
        assert_eq!(answering.focus(), 0);
    }

    #[test]
    fn any_other_key_takes_the_keyboard_back_to_refusing() {
        // Tab and a letter, as a form is filled in the program under the
        // box: Enter then is meant for the form, and refuses.
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1001));
        assert_eq!(answering.focus(), 1);
        assert_eq!(answering.key(30, Held::Other, true, ms(1300)), None);
        assert_eq!(answering.focus(), 0, "as the key goes down");
        assert_eq!(answering.key(30, Held::Other, false, ms(1300)), None);
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(1900)), Some(0));
        // Moved there again, the half second starts again.
        tap(&mut answering, 15, Held::On, ms(2000));
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(2400)), None);
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(2500)), Some(1));
    }

    #[test]
    fn it_says_from_when_what_gives_answers_and_that_a_press_too_soon_moves_it() {
        let mut answering = Answering::<Duration, 2>::new(0);
        assert_eq!(answering.armed(), None, "not before it is shown");
        answering.shown(ms(100));
        assert_eq!(answering.armed(), Some(ms(600)));
        assert_eq!(answering.key(30, Held::Other, true, ms(400)), None);
        assert_eq!(answering.armed(), Some(ms(900)));
        // At most two seconds after it was shown.
        for at in [800, 1200, 1600, 2000] {
            answering.key(30, Held::Other, true, ms(at));
        }
        assert_eq!(answering.armed(), Some(ms(2100)));
    }

    #[test]
    fn enter_presses_the_button_the_keyboard_is_on() {
        let mut answering = shown();
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(10_000)), Some(0));
    }

    #[test]
    fn the_button_that_gives_answers_only_half_a_second_after_the_keyboard_comes_to_it() {
        // The keyboard moved to it at 1001 ms: from 1501 ms.
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1001));
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(1500)), None);
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1001));
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(1501)), Some(1));
        // Moved there long after the box was up, Tab and Enter at once, as
        // a form is gone through, is nothing.
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(5000));
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(5100)), None);
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(5600)), Some(1));
    }

    #[test]
    fn a_press_that_went_down_too_soon_answers_nothing_let_go_late() {
        let mut answering = shown();
        assert_eq!(answering.press(Some(1), true, ms(100)), None);
        assert_eq!(
            answering.press(Some(1), false, ms(900)),
            None,
            "held across"
        );
        // And Enter on what gives, gone down too soon after the box was
        // shown again, as after a lock.
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(600));
        answering.again(ms(2000));
        assert_eq!(answering.key(28, Held::Enter, true, ms(2100)), None);
        assert_eq!(
            answering.key(28, Held::Enter, false, ms(2700)),
            None,
            "held across"
        );
        // Refusing is answered however soon it went down.
        let mut answering = shown();
        assert_eq!(answering.press(Some(0), true, ms(1)), None);
        assert_eq!(answering.press(Some(0), false, ms(2)), Some(0));
    }

    #[test]
    fn refusing_answers_at_once() {
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1));
        assert_eq!(tap(&mut answering, 1, Held::Escape, ms(1)), Some(0));
        let mut answering = shown();
        assert_eq!(click(&mut answering, (Some(0), Some(0)), ms(1)), Some(0));
    }

    #[test]
    fn a_key_down_before_the_box_was_up_answers_nothing() {
        let mut answering = Answering::<Duration, 2>::new(0);
        assert_eq!(answering.key(28, Held::Enter, true, ms(0)), None);
        answering.shown(ms(0));
        assert_eq!(answering.key(28, Held::Enter, false, ms(3000)), None);
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(3001)), Some(0));
        // A key let go that is not held, as one taken in twice, is nothing.
        assert_eq!(answering.key(28, Held::Enter, false, ms(3002)), None);
        // Eight keys held at once are kept count of; a ninth is not, and
        // counts for nothing as it is let go.
        for code in 100..107 {
            assert_eq!(answering.key(code, Held::Other, true, ms(3003)), None);
        }
        for code in 107..109 {
            assert_eq!(answering.key(code, Held::Escape, true, ms(3003)), None);
        }
        assert_eq!(answering.key(108, Held::Escape, false, ms(3004)), None);
        assert_eq!(answering.key(107, Held::Escape, false, ms(3004)), Some(0));
    }

    #[test]
    fn a_press_counts_only_let_go_where_it_went_down() {
        let mut answering = shown();
        assert_eq!(click(&mut answering, (Some(1), None), ms(1000)), None);
        assert_eq!(click(&mut answering, (Some(1), Some(0)), ms(1000)), None);
        assert_eq!(click(&mut answering, (None, Some(1)), ms(1000)), None);
        assert_eq!(
            answering.press(Some(1), false, ms(1000)),
            None,
            "never down"
        );
        assert_eq!(click(&mut answering, (Some(1), Some(1)), ms(1000)), Some(1));
    }

    #[test]
    fn presses_too_soon_keep_the_button_that_gives_from_answering() {
        let mut answering = shown();
        for at in [100, 400, 700] {
            assert_eq!(
                click(&mut answering, (Some(1), Some(1)), ms(at)),
                None,
                "{at}"
            );
        }
        assert_eq!(click(&mut answering, (Some(1), Some(1)), ms(1200)), Some(1));
        // Pressed every 300 ms from the first: not before two seconds.
        let mut answering = shown();
        for at in (0..2000).step_by(300) {
            assert_eq!(
                click(&mut answering, (Some(1), Some(1)), ms(at)),
                None,
                "{at}"
            );
        }
        assert_eq!(click(&mut answering, (Some(1), Some(1)), ms(2100)), Some(1));
    }

    #[test]
    fn nothing_answers_before_the_box_is_shown() {
        let mut answering = Answering::<Duration, 2>::new(0);
        assert_eq!(click(&mut answering, (Some(0), Some(0)), ms(5000)), None);
        assert_eq!(answering.key(1, Held::Escape, true, ms(5000)), None);
        assert_eq!(answering.key(1, Held::Escape, false, ms(5000)), None);
        // Shown twice, the first counts.
        answering.shown(ms(6000));
        answering.shown(ms(9000));
        tap(&mut answering, 15, Held::On, ms(6500));
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(7000)), Some(1));
    }

    /// A key, by `code`, pressed at `down` and let go at `up`.
    fn held_for(
        answering: &mut Answering<Duration, 2>,
        code: u32,
        held: Held,
        (down, up): (u64, u64),
    ) -> Option<usize> {
        assert_eq!(answering.key(code, held, true, ms(down)), None);
        answering.key(code, held, false, ms(up))
    }

    #[test]
    fn tabs_through_a_form_and_enter_do_not_say_yes() {
        // Long after the box is up, a form is tabbed through: four Tabs,
        // 150 ms apart, then Enter 150 ms after the last.
        let mut answering = shown();
        for at in [5000, 5150, 5300, 5450] {
            held_for(&mut answering, 15, Held::On, (at, at + 60));
        }
        let given = held_for(&mut answering, 28, Held::Enter, (5600, 5660));
        assert_ne!(given, Some(1), "Enter 150 ms after the last Tab said yes");
    }

    #[test]
    fn enter_gone_down_too_soon_after_the_move_gives_nothing_let_go_late() {
        let mut answering = shown();
        held_for(&mut answering, 15, Held::On, (5000, 5060));
        // Enter goes down 150 ms after Tab is let go, and is held 400 ms.
        let given = held_for(&mut answering, 28, Held::Enter, (5210, 5610));
        assert_ne!(given, Some(1), "Enter gone down too soon, let go late");
    }

    #[test]
    fn a_tab_before_the_box_could_be_seen_moves_nothing() {
        // Tab goes down 50 ms after the box is first drawn; Enter 700 ms on.
        let mut answering = shown();
        held_for(&mut answering, 15, Held::On, (50, 110));
        assert_eq!(answering.focus(), 0);
        let given = held_for(&mut answering, 28, Held::Enter, (800, 860));
        assert_ne!(given, Some(1), "a Tab from before the box could be seen");
    }

    #[test]
    fn shown_again_what_gives_waits_again() {
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1000));
        answering.again(ms(5000));
        assert_eq!(click(&mut answering, (Some(1), Some(1)), ms(5100)), None);
        assert_eq!(tap(&mut answering, 28, Held::Enter, ms(5200)), None);
        assert_eq!(click(&mut answering, (Some(1), Some(1)), ms(5700)), Some(1));
        // Not yet shown, nothing is shown again.
        let mut answering = Answering::<Duration, 2>::new(0);
        answering.again(ms(5000));
        assert!(!answering.is_shown());
        assert_eq!(click(&mut answering, (Some(0), Some(0)), ms(6000)), None);
    }

    #[test]
    fn a_key_let_go_is_what_it_was_as_it_went_down() {
        // Shift+Tab, Shift let go first: Tab, let go, still goes back.
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1000));
        assert_eq!(answering.key(15, Held::Back, true, ms(1100)), None);
        assert_eq!(answering.key(15, Held::On, false, ms(1150)), None);
        assert_eq!(answering.focus(), 0);
    }

    #[test]
    fn shown_again_a_press_held_from_before_answers_nothing_let_go() {
        // Down on what gives, waited for, and held as the screens went off;
        // let go to wake them.
        let mut answering = shown();
        assert_eq!(answering.press(Some(1), true, ms(1000)), None);
        answering.again(ms(9000));
        assert_eq!(answering.press(Some(1), false, ms(9000)), None);
        // And a key held from before is let go as nothing.
        let mut answering = shown();
        tap(&mut answering, 15, Held::On, ms(1000));
        assert_eq!(answering.key(28, Held::Enter, true, ms(2000)), None);
        answering.again(ms(9000));
        assert_eq!(answering.key(28, Held::Enter, false, ms(9600)), None);
    }

    #[test]
    fn shown_again_keys_held_as_it_lost_the_keyboard_are_forgotten() {
        // Eight keys go down, and the box loses the keyboard before they
        // come up, which it is never told of.
        let mut answering = shown();
        for code in 100..108 {
            assert_eq!(answering.key(code, Held::Other, true, ms(1000)), None);
        }
        answering.again(ms(5000));
        assert_eq!(
            tap(&mut answering, 1, Held::Escape, ms(6000)),
            Some(0),
            "a key counts again"
        );
    }
}
