//! What the keyboard and the pointer do to a card while it is shown.

use omorfos_config::Modifiers;
use omorfos_core::geometry::Point as DomainPoint;
use smithay::input::keyboard::Keysym;

use crate::card::OnCard;
use crate::compositor::{Card, Compositor};

/// How far a key scrolls "About", in units of layout, a line being `line`
/// of them and a page `page`: a line for an arrow, a page for the keys of a
/// page and for space, and all the way for Home and End. None for any
/// other key.
fn about_scroll(keysym: Keysym, (line, page): (f64, f64)) -> Option<f64> {
    match keysym {
        Keysym::Down | Keysym::KP_Down => Some(line),
        Keysym::Up | Keysym::KP_Up => Some(-line),
        Keysym::Page_Down | Keysym::KP_Page_Down | Keysym::space => Some(page),
        Keysym::Page_Up | Keysym::KP_Page_Up => Some(-page),
        Keysym::End | Keysym::KP_End => Some(f64::INFINITY),
        Keysym::Home | Keysym::KP_Home => Some(f64::NEG_INFINITY),
        _ => None,
    }
}

impl Compositor {
    /// What a key does to "About" while it is shown, and whether it did
    /// anything: Escape puts it away; Tab, or Tab with Shift held,
    /// `back`, walks what can be pressed on it (ADR 123); Enter, and space,
    /// press the button the keyboard is on, and Enter copies what the
    /// computer is where the keyboard is on no button, as on what it
    /// lists, which is not pressed but scrolled; and the keys
    /// `about_scroll` knows scroll it.
    fn about_key(&mut self, keysym: Keysym, back: bool) -> bool {
        let keyed = self.cards.about.keyed;
        let enter = matches!(keysym, Keysym::Return | Keysym::KP_Enter);
        let pressed = enter || keysym == Keysym::space;
        if keysym == Keysym::Escape || pressed && keyed == Some(OnCard::Close) {
            self.cards.about.asked = None;
            return true;
        }
        if matches!(keysym, Keysym::Tab | Keysym::ISO_Left_Tab) {
            self.about_tab(back || keysym == Keysym::ISO_Left_Tab);
            return true;
        }
        if enter || pressed && keyed == Some(OnCard::Copy) {
            self.copy_about();
            return true;
        }
        let shown = self.cards.about.shown.as_mut();
        let far = shown
            .as_deref()
            .map_or((0.0, 0.0), |about| (about.list.line(), about.list.page()));
        let by = about_scroll(keysym, far);
        let _ = shown.zip(by).map(|(about, by)| about.list.scroll(by));
        by.is_some()
    }

    /// Whether "About", shown, takes `keysym`, pressed with `held`: as
    /// [`Self::about_key`] does, with no modifier held, or Tab with Shift
    /// held, which goes back round it.
    pub(crate) fn about_takes(&mut self, keysym: Keysym, held: Modifiers) -> bool {
        let shifted = held == Modifiers::SHIFT;
        let tab = matches!(keysym, Keysym::Tab | Keysym::ISO_Left_Tab);
        (held == Modifiers::NONE || shifted && tab) && self.about_key(keysym, shifted)
    }

    /// Takes the keyboard on to the next of what Tab walks on "About" or
    /// the card of the keys, or `back` to the one before, round; from
    /// nothing, to the first, or back to the last. Onto its button that
    /// copies, what it lists goes back to its top, where that is.
    fn about_tab(&mut self, back: bool) {
        let about = self.cards.about.shown.as_mut();
        let stops = about.as_deref().map_or_default(crate::card::About::stops);
        let count = stops.len();
        let here = self.cards.about.keyed;
        let here = here.and_then(|keyed| stops.iter().position(|stop| *stop == keyed));
        let next = match (here, back) {
            (None, false) => Some(0),
            (None, true) => count.checked_sub(1),
            (Some(at), false) => (at + 1).checked_rem(count),
            (Some(at), true) => (at + count - 1).checked_rem(count),
        };
        let keyed = next.and_then(|next| stops.get(next).copied());
        if let Some(about) = about.filter(|_| keyed == Some(OnCard::Copy)) {
            about.list.scroll(f64::NEG_INFINITY);
        }
        self.cards.about.keyed = keyed;
    }

    /// The pointer's button going down or up while "About" is shown: a
    /// press beside it puts it away at once; its button that closes it
    /// puts it away, and its button that copies copies what the computer
    /// is, each as it is let go on the one it went down on (ADR 113);
    /// anywhere else on it does nothing. None is any window's.
    pub(crate) fn press_about(&mut self, position: DomainPoint, pressed: bool) {
        let about = self.cards.about.shown.as_ref();
        let on = if about.is_some_and(|about| about.closes_at(position)) {
            Some(Card::AboutClose)
        } else if about.is_some_and(|about| about.copies_at(position)) {
            Some(Card::AboutCopy)
        } else {
            None
        };
        if pressed {
            // A press beside it puts it away at once, as one beside a
            // menu does; its buttons act as they are let go (ADR 113). The
            // pointer used, the keyboard's ring goes.
            self.cards.about.keyed = None;
            self.cards.pressing.press(on);
            if on.is_none() && !self.over_about() {
                self.cards.about.asked = None;
            }
            return;
        }
        match self.cards.pressing.release(on) {
            Some(Card::AboutClose) => self.cards.about.asked = None,
            Some(Card::AboutCopy) => self.copy_about(),
            Some(Card::Notice) | None => {}
        }
    }

    /// Whether the pointer is on "About".
    fn over_about(&self) -> bool {
        let position = self.pointer_position();
        let about = self.cards.about.shown.as_ref();
        about.is_some_and(|about| about.area.contains(position))
    }
}
