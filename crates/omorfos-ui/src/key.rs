//! A key drawn as a key, sized and filled the same wherever one is: on the
//! cards, at their foot, and in the launcher (ADR 123). A key of one letter,
//! digit or sign is a square, as wide as it is tall, so that all of them
//! are alike, their letters in a font of fixed width; a key of a word, as
//! `Esc` or `Return`, is as wide as the word in the same padding.
//! What is on a key is no narrower than a sign, so that a key of a letter
//! is as wide as one of a sign.

use omorfos_config::Style;

use crate::{Area, inset};

/// How large the sign of a key is, square, in units of layout.
pub const SIGN: u32 = 14;

/// How wide a key is drawn in a box of `key` `tall` high, what is on it,
/// its sign or its words, `inside` wide: that, or a sign where it is
/// narrower, in its padding; and no narrower than it is tall.
#[must_use]
pub fn width(key: &Style, inside: u32, tall: u32) -> u32 {
    inside
        .max(SIGN)
        .saturating_add(key.inset().across())
        .max(tall)
}

/// Where what is on a key `inside` wide is drawn in its box `boxed` of
/// `key`: inside its padding, in the middle across.
#[must_use]
pub fn inside(boxed: Area, key: &Style, inside: u32) -> Area {
    let (left, top, across, down) = inset(boxed, key.inset());
    let shown = inside.min(across);
    let left = left.saturating_add_unsigned((across - shown) / 2);
    (left, top, shown, down)
}

#[cfg(test)]
mod tests {
    use omorfos_config::{Part, States, Theme};

    use super::*;

    #[test]
    fn a_key_is_as_wide_as_what_is_on_it_in_its_padding_and_no_narrower_than_tall() {
        let theme = Theme::default();
        let key = theme.style(Part::AboutKey, States::NONE);
        let padding = key.inset().across();
        assert_eq!(width(&key, 7, 0), SIGN + padding, "a letter, as a sign");
        assert_eq!(width(&key, SIGN, 0), SIGN + padding, "a sign");
        assert_eq!(width(&key, 7, 60), 60, "no narrower than tall");
        assert_eq!(width(&key, 40, 20), 40 + padding, "a word");
    }

    #[test]
    fn what_is_on_a_key_is_drawn_in_the_middle_of_its_box() {
        let theme = Theme::default();
        let key = theme.style(Part::AboutKey, States::NONE);
        let (left, top, across, down) = inset((0, 0, 30, 20), key.inset());
        let (x, y, shown, high) = inside((0, 0, 30, 20), &key, 10);
        assert_eq!((y, shown, high), (top, 10, down));
        let after = (left + across.cast_signed()) - (x + shown.cast_signed());
        assert_eq!(x - left, after, "as much room either side");
        // What is wider than its room is drawn from its padding, cut.
        assert_eq!(inside((0, 0, 30, 20), &key, 100), (left, top, across, down));
    }
}
