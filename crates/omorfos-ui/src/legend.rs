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

/// A piece of the line: some of its words, or its key, drawn as a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Piece<'a> {
    Words(&'a str),
    Key(&'a str),
}

/// How tall a line of it is under `theme`: a line of its words, or the key
/// drawn in it, or `least`, whichever is tallest.
fn row(theme: &Theme, least: u32) -> u32 {
    let words = theme.font(Part::AboutLegend, States::NONE).line();
    let key = theme.style(Part::AboutLegendKey, States::NONE);
    let keyed = theme.font(Part::AboutLegendKey, States::NONE).line() + key.inset().down();
    least.max(words).max(keyed)
}

/// How tall it is under `theme`, `lines` lines of it as [`lines`] counts
/// them, each a line of its words, or the key drawn in it, or `least`,
/// whichever is tallest, in its border and padding, as the hairline over
/// it.
#[must_use]
pub fn tall(theme: &Theme, least: u32, lines: u32) -> u32 {
    let legend = theme.style(Part::AboutLegend, States::NONE);
    row(theme, least) * lines.max(1) + legend.inset().down()
}

/// How many lines `said` takes under `theme`, `room` across inside its
/// padding: as many as it needs, broken only at a space (finding 2 of the
/// review of the three cards).
#[must_use]
pub fn lines(text: &mut Text, theme: &Theme, said: &Said, room: u32) -> u32 {
    let lines = flow(text, theme, said, room).len();
    u32::try_from(lines).unwrap_or(u32::MAX)
}

/// How wide `said` is under `theme` on one line, its key drawn as a key:
/// the room it needs not to be broken or cut, as beside a box's buttons.
#[must_use]
pub fn wide(text: &mut Text, theme: &Theme, said: &Said) -> u32 {
    let pieces = units(said).into_iter().flatten();
    pieces.map(|piece| width(text, theme, piece)).sum()
}

/// `said` in pieces that are not broken: each runs to the end of a space,
/// so that the key keeps what follows it up to one, as a comma.
fn units(said: &Said) -> Vec<Vec<Piece<'_>>> {
    let parts = [
        Some(Piece::Words(&said.before)),
        said.key.map(Piece::Key),
        Some(Piece::Words(&said.after)),
    ];
    let (mut units, mut unit) = (Vec::new(), Vec::new());
    for piece in parts.into_iter().flatten() {
        match piece {
            Piece::Key(_) => unit.push(piece),
            Piece::Words(all) => {
                for words in all.split_inclusive(' ') {
                    unit.push(Piece::Words(words));
                    if words.ends_with(' ') {
                        units.push(std::mem::take(&mut unit));
                    }
                }
            }
        }
    }
    units.push(unit);
    units
}

/// How wide `piece` is drawn under `theme`.
fn width(text: &mut Text, theme: &Theme, piece: Piece<'_>) -> u32 {
    match piece {
        Piece::Words(words) => text.measure(words, theme.font(Part::AboutLegend, States::NONE)),
        Piece::Key(cap) => {
            // As every key is (`crate::key`).
            let key = theme.style(Part::AboutLegendKey, States::NONE);
            let font = theme.font(Part::AboutLegendKey, States::NONE);
            let tall = font.line() + key.inset().down();
            crate::key::width(&key, text.measure(cap, font), tall)
        }
    }
}

/// `said` laid in lines `room` across: each piece on the line before
/// where there is room, or else beginning a line; one wider than the room
/// alone on its line, to be cut.
fn flow<'a>(text: &mut Text, theme: &Theme, said: &'a Said, room: u32) -> Vec<Vec<Piece<'a>>> {
    let (mut lines, mut line, mut used) = (Vec::new(), Vec::new(), 0_u32);
    for unit in units(said) {
        let wide: u32 = unit.iter().map(|piece| width(text, theme, *piece)).sum();
        if used > 0 && used.saturating_add(wide) > room {
            lines.push(std::mem::take(&mut line));
            used = 0;
        }
        used = used.saturating_add(wide);
        line.extend(unit);
    }
    lines.push(line);
    lines
}

/// Draws the line on `canvas` in `area`, which is as wide as the card it is
/// at the foot of, from border to border (ADR 123), and as tall as
/// [`tall`] says for its lines: its border, as the hairline over it; and
/// inside its padding, from the left, `said`, its key drawn as a key, in as
/// many lines as it needs no wider than the room or than `words`, as far as
/// they may go, as where the card's buttons begin; a piece wider than that
/// cut short.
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
    let lines = flow(text, theme, said, room);
    let count = u32::try_from(lines.len()).unwrap_or(1).max(1);
    let high = tall / count;
    let end = left.saturating_add_unsigned(room);
    // Each piece as far as there is room, and no further.
    let put = |at: i32, wide: u32| (at, wide.min(end.saturating_sub(at).max(0).unsigned_abs()));
    for (place, line) in (0_u32..).zip(lines) {
        let down = top.saturating_add_unsigned(place * high);
        let mut at = left;
        for piece in line {
            let wide = width(text, theme, piece);
            let (x, shown) = put(at, wide);
            match piece {
                Piece::Words(words) => {
                    text.draw(canvas, words, (x, down, shown, high), legend.color, font);
                }
                Piece::Key(cap) => {
                    let boxed = key_font.line() + key.inset().down();
                    let y = down.saturating_add_unsigned(high.saturating_sub(boxed) / 2);
                    let area = (x, y, shown, boxed);
                    canvas.draw_box(area, &key);
                    let inside = crate::key::inside(area, &key, text.measure(cap, key_font));
                    text.draw(canvas, cap, inside, key.color, key_font);
                }
            }
            at = at.saturating_add_unsigned(wide);
        }
    }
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
        let tall = tall(&theme, 0, 1);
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
    fn wider_than_its_room_it_wraps_at_a_space_its_key_kept_with_what_follows() {
        // Under the line's words in magenta at twice the size, too wide
        // for 300: two lines, each with ink, none past the room (finding 2
        // of the review of the three cards).
        let theme = Theme::parse(
            "dialog.about > legend { color: #ff00ff; font-size: 22pt }\n\
             dialog.about > legend > kbd { background: #00ff00; font-size: 22pt }",
        )
        .unwrap();
        let mut text = Text::new();
        let said = Said {
            before: String::new(),
            key: Some(ESCAPE.0),
            after: ", or a click outside, puts it away".to_owned(),
        };
        let room = 300;
        let lines = lines(&mut text, &theme, &said, room);
        assert!(lines >= 2, "{lines}");
        let one = tall(&theme, 0, 1);
        let tall = tall(&theme, 0, lines);
        let line = one - theme.style(Part::AboutLegend, States::NONE).inset().down();
        assert_eq!(tall, line * lines + (one - line));
        let mut canvas = Canvas::new(room + 100, tall);
        paint(
            &mut canvas,
            (&mut text, &theme),
            &said,
            ((0, 0, room + 100, tall), room),
        );
        let legend = theme.style(Part::AboutLegend, States::NONE);
        let top = legend.inset().top;
        let inked = |from: u32, to: u32| {
            (from..to).any(|y| (0..canvas.width()).any(|x| canvas.at(x, y) == 0xffff_00ff))
        };
        assert!(inked(top, top + line), "the first line");
        assert!(inked(top + line, top + 2 * line), "the second line");
        // The key on the first line, with the comma after it.
        let green = (top..top + line).any(|y| (0..room).any(|x| canvas.at(x, y) == 0xff00_ff00));
        assert!(green, "the key first");
        let past = (0..tall).any(|y| {
            (legend.inset().left + room..canvas.width()).any(|x| canvas.at(x, y) == 0xffff_00ff)
        });
        assert!(!past, "nothing past the room");
        // Room enough, one line.
        assert_eq!(super::lines(&mut text, &theme, &said, 5000), 1);
        // As wide as it says it is, it is on one line; a unit narrower, two.
        let wide = wide(&mut text, &theme, &said);
        assert!(wide > room, "{wide}");
        assert_eq!(super::lines(&mut text, &theme, &said, wide), 1);
        assert_eq!(super::lines(&mut text, &theme, &said, wide - 1), 2);
        let key = text.measure(ESCAPE.0, theme.font(Part::AboutLegend, States::NONE));
        let named = Said {
            before: ESCAPE.0.to_owned(),
            key: None,
            after: String::new(),
        };
        assert_eq!(super::wide(&mut text, &theme, &named), key);
    }

    #[test]
    fn the_line_is_as_tall_as_its_key_or_its_words_or_the_least_asked() {
        let theme = Theme::default();
        let key = theme.style(Part::AboutLegendKey, States::NONE);
        let keyed = theme.font(Part::AboutLegendKey, States::NONE).line() + key.inset().down();
        let words = theme.font(Part::AboutLegend, States::NONE).line();
        let hairline = theme.style(Part::AboutLegend, States::NONE).inset().down();
        assert_eq!(tall(&theme, 0, 1), keyed.max(words) + hairline);
        assert_eq!(tall(&theme, 100, 1), 100 + hairline);
        assert_eq!(tall(&theme, 100, 0), 100 + hairline, "a line at least");
        assert_eq!(tall(&theme, 100, 3), 300 + hairline);
    }
}
