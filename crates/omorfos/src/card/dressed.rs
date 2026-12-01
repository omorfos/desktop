//! What is drawn over a card apart from it, as its buttons are: painted
//! again only as how it looks changes, with room round it for its outline.
//! Each of the cards' buttons is one, so that each is painted, and kept,
//! alike.

use omorfos_config::Style;
use omorfos_ui::Canvas;

use crate::compositor::Painted;

/// Something drawn over a card, `Look` being all that decides how it is
/// painted.
#[derive(Debug)]
pub(crate) struct Dressed<Look> {
    /// How it looked, how far round it its outline reached, and it, when
    /// it was last painted.
    worn: Option<(Look, u32, Painted)>,
}

impl<Look> Default for Dressed<Look> {
    /// Not painted yet.
    fn default() -> Self {
        Self { worn: None }
    }
}

impl<Look: PartialEq> Dressed<Look> {
    /// Paints it again, as `paint` does, with room `out` round it, if it is
    /// to look otherwise than it did, as `look` says.
    pub(crate) fn dress(&mut self, look: Look, out: u32, paint: impl FnOnce() -> Canvas) {
        if self.worn.as_ref().is_some_and(|(was, ..)| *was == look) {
            return;
        }
        self.worn = Some((look, out, Painted::new(&paint())));
    }

    /// Takes it away, as what it is drawn over goes.
    pub(crate) fn undress(&mut self) {
        self.worn = None;
    }

    /// How it looks, once it is painted.
    pub(crate) fn look(&self) -> Option<&Look> {
        self.worn.as_ref().map(|(look, ..)| look)
    }

    /// How far round it its outline reaches, and it, once it is painted.
    pub(crate) fn worn(&self) -> Option<(u32, &Painted)> {
        self.worn.as_ref().map(|(_, out, painted)| (*out, painted))
    }
}

/// How far round something drawn as `style` says its outline reaches.
pub(crate) const fn reach(style: &Style) -> u32 {
    style.outline_offset.saturating_add(style.outline.width)
}
