//! What the keyboard and the pointer do to a card while it is shown.

use omorfos_config::Modifiers;
use omorfos_core::geometry::Point as DomainPoint;
use smithay::input::keyboard::Keysym;

use omorfos_ui::scrolling::OnBar;

use crate::card::{About, OnCard};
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
        let keyed = self.cards.about.walk.on();
        let enter = matches!(keysym, Keysym::Return | Keysym::KP_Enter);
        let pressed = enter || keysym == Keysym::space;
        // Escape puts all of a row cut short away first, then the card.
        let tip = self
            .cards
            .about
            .shown
            .as_mut()
            .filter(|about| !about.tooltip().is_empty());
        if let Some(about) = tip.filter(|_| keysym == Keysym::Escape) {
            about.put_tip_away();
            return true;
        }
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

    /// Whether a card has the keyboard while it is shown, as "About", the
    /// card of the keys and the welcome card have, so that no window sees
    /// a key meanwhile.
    pub(crate) fn card_has_keyboard(&self) -> bool {
        self.cards.about.asked.is_some() || self.cards.welcome.open.is_some()
    }

    /// Whether a card shown takes `keysym`, pressed with `held`: "About",
    /// or the card of the keys, or the welcome card (ADR 126).
    pub(crate) fn cards_take(&mut self, keysym: Keysym, held: Modifiers) -> bool {
        // The card on top has the keys: "About", or the card of the keys,
        // over the welcome card where both are shown.
        if self.cards.about.asked.is_some() {
            return self.about_takes(keysym, held);
        }
        self.welcome_takes(keysym, held)
    }

    /// Whether "About", shown, takes `keysym`, pressed with `held`: as
    /// [`Self::about_key`] does, with no modifier held, or Tab with Shift
    /// held, which goes back round it.
    fn about_takes(&mut self, keysym: Keysym, held: Modifiers) -> bool {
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
        let stops = about.as_deref().map_or_default(About::stops);
        let keyed = self.cards.about.walk.tab(&stops, back);
        // Onto Copy, what it lists goes back to its top; onto a row cut
        // short, as far as it must for the row to be in sight.
        match (about, keyed) {
            (Some(about), Some(OnCard::Copy)) => about.list.scroll(f64::NEG_INFINITY),
            (Some(about), Some(OnCard::Row(index))) => about.reveal(index),
            _ => {}
        }
    }

    /// The pointer's button going down or up while "About" is shown: a
    /// press beside it puts it away at once; its button that closes it
    /// puts it away, its button that copies copies what the computer is,
    /// and a press beside the thumb of the bar of what it lists goes back
    /// or on a page, each as it is let go on the one it went down on (ADR
    /// 113); the thumb is taken as it is pressed and let go wherever the
    /// pointer is; anywhere else on it does nothing. None is any window's.
    pub(crate) fn press_about(&mut self, position: DomainPoint, pressed: bool) {
        let about = self.cards.about.shown.as_ref();
        let bar = about.and_then(|about| about.list.bar_at(position));
        let on = if about.is_some_and(|about| about.closes_at(position)) {
            Some(Card::AboutClose)
        } else if about.is_some_and(|about| about.copies_at(position)) {
            Some(Card::AboutCopy)
        } else {
            match bar {
                Some(OnBar::Before) => Some(Card::AboutPage(false)),
                Some(OnBar::After) => Some(Card::AboutPage(true)),
                Some(OnBar::Thumb) | None => None,
            }
        };
        if !pressed && self.cards.about.dragging.take().is_some() {
            return;
        }
        // A button over the bar keeps the press.
        if pressed && on.is_none() && bar == Some(OnBar::Thumb) {
            let scrolled = about.map_or(0.0, |about| about.list.scrolled());
            self.cards.about.walk.forget();
            self.cards.about.dragging = Some((position.y, scrolled));
            return;
        }
        if pressed {
            // A press beside it puts it away at once, as one beside a
            // menu does; its buttons act as they are let go (ADR 113). The
            // pointer used, the keyboard's ring goes.
            self.cards.about.walk.forget();
            self.cards
                .about
                .shown
                .iter_mut()
                .for_each(About::put_tip_away);
            self.cards.pressing.press(on);
            if on.is_none() && !self.over_about() {
                self.cards.about.asked = None;
            }
            return;
        }
        match self.cards.pressing.release(on) {
            Some(Card::AboutClose) => self.cards.about.asked = None,
            Some(Card::AboutCopy) => self.copy_about(),
            Some(Card::AboutPage(on)) => {
                self.cards.about.shown.iter_mut().for_each(|about| {
                    let page = about.list.page();
                    about.list.scroll(if on { page } else { -page });
                });
            }
            Some(Card::Notice) | None => {}
        }
    }

    /// Scrolls what "About" lists as the thumb of its bar, while it is
    /// held, is dragged with the pointer to `position`.
    pub(crate) fn drag_about(&mut self, position: DomainPoint) {
        let Some((from, scrolled)) = self.cards.about.dragging else {
            return;
        };
        let by = f64::from(position.y - from);
        let shown = self.cards.about.shown.iter_mut();
        shown.for_each(|about| about.list.drag(scrolled, by));
    }

    /// Whether the pointer is on "About".
    fn over_about(&self) -> bool {
        let position = self.pointer_position();
        let about = self.cards.about.shown.as_ref();
        about.is_some_and(|about| about.area.contains(position))
    }
}
