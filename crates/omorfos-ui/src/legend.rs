//! The line at a card's foot that says how the card is put away, Escape
//! drawn as a key in it where keys are drawn by their signs (ADR 123).
//! "About", the card of the keys and the welcome card each draw theirs with
//! it, in the theme's `dialog.about > legend` and the key in it, so that it
//! is the same on the three.

use omorfos_config::{Part, States, Theme};

use crate::{Area, Canvas, Text, inset};

/// What is pressed to put a card away, as it is printed on the key, drawn
/// as a key; and its name, where keys are named.
pub const ESCAPE: (&str, &str) = ("Esc", "Escape");

/// What the line says, as the caller's words say it: its words before the
/// key and after it, and the key as printed on it, where it is drawn as a
/// key; or all of it before, with the key's name in it, where keys are
/// named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Said {
    /// Its words before the key.
    pub before: String,
    /// The key, drawn as a key, if it is.
    pub key: Option<&'static str>,
    /// Its words after the key.
    pub after: String,
}

/// How tall the line is under `theme`: a line of its words, or the key
/// drawn in it, or `least`, whichever is tallest, in its border and
/// padding, as the hairline over it.
#[must_use]
pub fn tall(theme: &Theme, least: u32) -> u32 {
    let legend = theme.style(Part::AboutLegend, States::NONE);
    let words = theme.font(Part::AboutLegend, States::NONE).line();
    let key = theme.style(Part::AboutLegendKey, States::NONE);
    let keyed = theme.font(Part::AboutLegendKey, States::NONE).line() + key.inset().down();
    least.max(words).max(keyed) + legend.inset().down()
}

/// Draws the line on `canvas` in `area`, which is as wide as the card it is
/// at the foot of, from border to border (ADR 123): its border, as the
/// hairline over it; and inside its padding, from the left, `said`, its key
/// drawn as a key, cut short where it is wider than the room or than
/// `words`, as far as they may go, as where the card's buttons begin.
pub fn paint(
    canvas: &mut Canvas,
    (text, theme): (&mut Text, &Theme),
    said: &Said,
    (area, words): (Area, u32),
) {
    let (legend, font) = (
        theme.style(Part::AboutLegend, States::NONE),
        theme.font(Part::AboutLegend, States::NONE),
    );
    canvas.draw_box(area, &legend);
    let (left, top, room, tall) = inset(area, legend.inset());
    let room = room.min(words);
    let (key, key_font) = (
        theme.style(Part::AboutLegendKey, States::NONE),
        theme.font(Part::AboutLegendKey, States::NONE),
    );
    let boxed = said
        .key
        .map_or(0, |cap| text.measure(cap, key_font) + key.inset().across());
    let first = text.measure(&said.before, font);
    let last = text.measure(&said.after, font);
    let end = left.saturating_add_unsigned(room);
    let mut at = left;
    // Each part of it as far as there is room, and no further.
    let put = |at: i32, wide: u32| (at, wide.min(end.saturating_sub(at).max(0).unsigned_abs()));
    let (x, wide) = put(at, first);
    text.draw(
        canvas,
        &said.before,
        (x, top, wide, tall),
        legend.color,
        font,
    );
    at = at.saturating_add_unsigned(first);
    if let Some(cap) = said.key {
        let (x, wide) = put(at, boxed);
        let high = key_font.line() + key.inset().down();
        let down = top.saturating_add_unsigned(tall.saturating_sub(high) / 2);
        let area = (x, down, wide, high);
        canvas.draw_box(area, &key);
        text.draw(canvas, cap, inset(area, key.inset()), key.color, key_font);
    }
    at = at.saturating_add_unsigned(boxed);
    let (x, wide) = put(at, last);
    text.draw(
        canvas,
        &said.after,
        (x, top, wide, tall),
        legend.color,
        font,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The built-in theme, its key in a colour of its own.
    fn keyed() -> Theme {
        Theme::parse("dialog.about > legend > kbd { background: #ff00ff }").unwrap()
    }

    /// How many pixels of `canvas` are `color`.
    fn count(canvas: &Canvas, color: u32) -> usize {
        let all = (0..canvas.height()).flat_map(|y| (0..canvas.width()).map(move |x| (x, y)));
        all.filter(|&(x, y)| canvas.at(x, y) == color).count()
    }

    #[test]
    fn the_key_is_drawn_as_a_key_where_it_is_and_not_where_it_is_named() {
        let theme = keyed();
        let mut text = Text::new();
        let tall = tall(&theme, 0);
        let mut drawn = |said: &Said| {
            let mut canvas = Canvas::new(400, tall);
            paint(
                &mut canvas,
                (&mut text, &theme),
                said,
                ((0, 0, 400, tall), u32::MAX),
            );
            canvas
        };
        let signs = Said {
            before: String::new(),
            key: Some(ESCAPE.0),
            after: ", or a click outside, puts it away".to_owned(),
        };
        let words = Said {
            before: "Escape, or a click outside, puts it away".to_owned(),
            key: None,
            after: String::new(),
        };
        let legend = theme.style(Part::AboutLegend, States::NONE);
        let keyed = drawn(&signs);
        assert!(count(&keyed, 0xffff_00ff) > 20, "a key");
        // At the left, inside its padding, from its first column.
        let from = legend.inset().left;
        let column = |x: u32| (0..tall).any(|y| keyed.at(x, y) == 0xffff_00ff);
        assert!(column(from + 2), "from the left");
        assert!(!column(from.saturating_sub(2)), "inside its padding");
        // Its hairline over it, from edge to edge.
        let ink = keyed.at(200, 0);
        assert_ne!(ink, 0, "the hairline");
        assert_eq!(
            (keyed.at(0, 0), keyed.at(399, 0)),
            (ink, ink),
            "edge to edge"
        );
        let named = drawn(&words);
        assert_eq!(count(&named, 0xffff_00ff), 0, "no key");
        // Cut short where its words may go no further, its hairline whole.
        let mut short = Canvas::new(400, tall);
        paint(
            &mut short,
            (&mut text, &theme),
            &signs,
            ((0, 0, 400, tall), 60),
        );
        let beyond = |x: u32| (legend.inset().top..tall).any(|y| short.at(x, y) != 0);
        assert!(
            !(from + 60..400).any(beyond),
            "nothing past where it may go"
        );
        assert_eq!(short.at(399, 0), ink, "its hairline whole");
        let under = legend.inset().top..tall;
        let inked = under.flat_map(|y| (0..400).map(move |x| (x, y)));
        assert!(
            inked.into_iter().any(|(x, y)| named.at(x, y) != 0),
            "its words"
        );
    }

    #[test]
    fn the_line_is_as_tall_as_its_key_or_its_words_or_the_least_asked() {
        let theme = Theme::default();
        let key = theme.style(Part::AboutLegendKey, States::NONE);
        let keyed = theme.font(Part::AboutLegendKey, States::NONE).line() + key.inset().down();
        let words = theme.font(Part::AboutLegend, States::NONE).line();
        let hairline = theme.style(Part::AboutLegend, States::NONE).inset().down();
        assert_eq!(tall(&theme, 0), keyed.max(words) + hairline);
        assert_eq!(tall(&theme, 100), 100 + hairline);
    }
}
