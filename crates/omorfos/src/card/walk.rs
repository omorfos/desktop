//! What the keyboard is on of a card, as Tab walks what can be pressed on
//! it, which is ringed (ADR 123, ADR 126). Each card walks its own stops
//! with one, so that Tab goes alike on all of them.

/// What the keyboard is on of a card, `On` being what can be pressed on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Walk<On> {
    on: Option<On>,
}

impl<On> Default for Walk<On> {
    /// On nothing.
    fn default() -> Self {
        Self { on: None }
    }
}

impl<On: Copy + PartialEq> Walk<On> {
    /// What the keyboard is on.
    pub(crate) const fn on(&self) -> Option<On> {
        self.on
    }

    /// Takes the keyboard on to the next of `stops`, or `back` to the one
    /// before, round; from nothing, or from what is no longer
    /// among them, to the first, or back to the last; with no stops, to
    /// nothing. Says where it went.
    pub(crate) fn tab(&mut self, stops: &[On], back: bool) -> Option<On> {
        let count = stops.len();
        let here = self
            .on
            .and_then(|on| stops.iter().position(|stop| *stop == on));
        let next = match (here, back) {
            (None, false) => Some(0),
            (None, true) => count.checked_sub(1),
            (Some(at), false) => (at + 1).checked_rem(count),
            (Some(at), true) => (at + count - 1).checked_rem(count),
        };
        self.on = next.and_then(|next| stops.get(next).copied());
        self.on
    }

    /// Puts the keyboard on `on`, as a key other than Tab moves it.
    pub(crate) const fn set(&mut self, on: On) {
        self.on = Some(on);
    }

    /// Moves the keyboard to `on` where it is on something, as a card
    /// moves what Enter presses; on nothing, it stays on nothing.
    pub(crate) fn follow(&mut self, on: On) {
        self.on = self.on.map(|_| on);
    }

    /// Takes the keyboard off everything, as a press of the pointer does.
    pub(crate) fn forget(&mut self) {
        self.on = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_nothing_tab_goes_to_the_first_and_back_to_the_last() {
        let stops = [1, 2, 3];
        let mut walk = Walk::default();
        assert_eq!(walk.tab(&stops, false), Some(1));
        let mut walk = Walk::default();
        assert_eq!(walk.tab(&stops, true), Some(3));
    }

    #[test]
    fn tab_goes_round_either_way() {
        let stops = [1, 2, 3];
        let mut walk = Walk::default();
        let forth: Vec<_> = (0..4).map(|_| walk.tab(&stops, false)).collect();
        assert_eq!(forth, [Some(1), Some(2), Some(3), Some(1)]);
        let back: Vec<_> = (0..3).map(|_| walk.tab(&stops, true)).collect();
        assert_eq!(back, [Some(3), Some(2), Some(1)]);
        assert_eq!(walk.on(), Some(1));
    }

    #[test]
    fn a_stop_that_has_gone_counts_as_nothing_and_with_none_tab_goes_nowhere() {
        let mut walk = Walk::default();
        walk.tab(&[9], false);
        assert_eq!(walk.tab(&[1, 2], false), Some(1));
        walk.tab(&[9], false);
        assert_eq!(walk.tab(&[1, 2], true), Some(2));
        assert_eq!(walk.tab(&[], false), None);
        assert_eq!(walk.tab(&[], true), None);
    }

    #[test]
    fn it_is_on_nothing_as_it_opens_and_after_a_press() {
        let mut walk = Walk::default();
        assert_eq!(walk.on(), None, "as it opens");
        walk.tab(&[1, 2, 3], false);
        walk.forget();
        assert_eq!(walk.on(), None, "pressed");
    }
}
