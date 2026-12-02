//! Drawing the cards the compositor shows: "About", the card of the keys
//! that matter, and their head, rows, keys, foot and buttons (ADR 123,
//! ADR 126).

use omorfos_config::{Color, Font, KeyNames, Part, States, Style, Theme};
use omorfos_core::{Keycap, Mark};
use omorfos_i18n::{Value, Words};
use omorfos_ui::{Area, Canvas, Image, Text, inset};

use crate::Scale;
use crate::bridge;
use crate::icons::{WindowIcons, icon_pixels};
use crate::paint::{KEYCAP, KEYS_BETWEEN};

/// The room above and below a key's sign, or its words, in its box on the
/// card of the keys that matter.
const CAP_ROOM: u32 = 4;

/// The room between the keys of a row of the card of the keys that matter
/// and the next row's, so that the keys of one row stand apart from the
/// next's.
const CAPS_APART: u32 = 6;

/// How tall a row of the card of the keys that matter is: a key's box and
/// the room between it and the next; or a line of "About", if that is
/// taller.
pub(crate) fn keys_row(theme: &Theme) -> u32 {
    let key = theme.style(Part::AboutKey, States::NONE);
    let font = theme.font(Part::AboutKey, States::NONE);
    (cap_tall(&key, font) + CAPS_APART).max(about_row(theme))
}

/// How tall a line of "About" is at least, in units of layout.
const ABOUT_ROW: u32 = 20;

/// How tall a line of "About" is under `theme`, in units of layout: the
/// least, or a line of the largest of its fonts where that is taller, so
/// that larger text makes the card taller rather than being cut (ADR 123).
pub(crate) fn about_row(theme: &Theme) -> u32 {
    about_line(theme).max(ABOUT_ROW)
}

/// How tall "About"'s own head is: its mark, the room under it, and its
/// two lines under that (ADR 123).
fn about_head_tall(theme: &Theme) -> u32 {
    ABOUT_MARK + UNDER_MARK + 2 * about_row(theme)
}

/// The room between "About"'s mark and the lines under it, and between
/// its name and its version beside it.
const UNDER_MARK: u32 = 8;

/// How tall a line of the largest of "About"'s fonts is, or its version's
/// pill, as tall as the line of its own font and its padding.
fn about_line(theme: &Theme) -> u32 {
    let pill = theme.font(Part::AboutVersion, States::NONE).line();
    let pill = theme.tall(Part::AboutVersion, States::NONE, pill);
    [Part::About, Part::AboutHeading, Part::AboutDetail]
        .into_iter()
        .map(|part| theme.font(part, States::NONE).line())
        .fold(pill, u32::max)
}
/// How large the mark is at the top of "About", and the room between it
/// and the name beside it.
pub(crate) const ABOUT_MARK: u32 = 56;
/// The room after the mark, and after each list of what is someone else's.
const ABOUT_GAP: u32 = 12;
/// The room between a card's head and what it lists, and between that and
/// the line at its foot, outside the window that scrolls, so that what
/// scrolls never runs up against either (ADR 123).
const LIST_APART: u32 = 16;
/// How much room is between one credit on "About" and the next, so that
/// each reads as one, and they do not run together as a wall of words.
const CREDITS_APART: u32 = 16;

/// What is at the top of "About"'s card, which does not scroll, in the
/// middle across (ADR 123): "About"'s own, the mark, under it the name
/// with `version` beside it, and under them the licence; or a heading
/// alone, as the keys that matter have (ADR 120); or "About"'s without
/// its mark, its two lines alone, where the screen is too short for the
/// mark and what it lists. `mark` is empty if it could not be drawn.
pub(crate) enum Head<'a> {
    About { mark: &'a [Image], version: &'a str },
    Titled(&'a str),
    Named(&'a str),
}

impl Head<'_> {
    /// How tall it is under `theme`, in units of layout: "About"'s as its
    /// mark and its two lines under it, or as those lines alone; the
    /// heading as its line.
    fn tall(&self, theme: &Theme) -> u32 {
        match self {
            Self::About { .. } => about_head_tall(theme),
            Self::Titled(_) => about_row(theme),
            Self::Named(_) => 2 * about_row(theme),
        }
    }

    /// It without "About"'s mark: its two lines alone.
    pub(crate) const fn without_mark(&self) -> Self {
        match *self {
            Self::About { version, .. } | Self::Named(version) => Self::Named(version),
            Self::Titled(heading) => Self::Titled(heading),
        }
    }
}

/// How tall "About"'s card is but for what it lists: its padding and
/// border, `head` with the room below it, and the line at its foot that
/// says how it is put away, `foot` tall as [`about_foot_tall`] says.
pub(crate) fn about_head(theme: &Theme, head: &Head<'_>, foot: u32) -> u32 {
    let style = theme.style(Part::About, States::NONE);
    style.inset().down() + head.tall(theme) + LIST_APART + foot
}

/// A line of what "About" lists: what is first on it, in its part; then
/// what follows it, in its own, from `column` across where the line is
/// one of a table, or straight after where it is not; and how tall it is.
struct Row {
    first: (Part, String),
    then: (Part, String),
    column: Option<u32>,
    tall: u32,
    /// Where on it its words are written: how far down, and how tall.
    inside: (u32, u32),
    /// How much of the room across is kept at its right, for a button.
    kept: u32,
    /// Whether what follows what is first on it stands at its right, and
    /// whether a hairline is over it (ADR 123).
    right: bool,
    lined: bool,
    /// All it says, a line each, to be shown where it is cut short; none
    /// for a row that is not to be (ADR 123's addendum).
    whole: Vec<String>,
    /// Whether its words wrap, in as many lines as they need up to
    /// [`WRAPPED`], rather than being cut: what is first on it and what
    /// follows it each in a half of it, as even columns, or what is alone
    /// on it, across it.
    wrap: bool,
}

/// The most lines a row's words wrap to; past them, they are cut short.
const WRAPPED: usize = 4;

/// A row of what a card lists that was cut short: where it is on the list,
/// and all it says, a line each, to be shown while the pointer is on it
/// (ADR 123's addendum).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cut {
    pub(crate) place: Area,
    pub(crate) says: Vec<String>,
}

/// What a card lists, painted, and its rows cut short.
pub(crate) type Drawn = (Canvas, Vec<Cut>);

impl Row {
    /// A line with `text` alone on it, in `part`.
    const fn alone(part: Part, text: String, tall: u32) -> Self {
        Self::of((part, text), (Part::About, String::new()), (None, tall))
    }

    /// A line with `first` on it, then `then` from `column` across, or
    /// straight after it, `tall` high and written all the way down it.
    const fn of(
        first: (Part, String),
        then: (Part, String),
        (column, tall): (Option<u32>, u32),
    ) -> Self {
        Self {
            first,
            then,
            column,
            tall,
            inside: (0, tall),
            kept: 0,
            right: false,
            lined: false,
            whole: Vec::new(),
            wrap: false,
        }
    }

    /// A row of what a card lists: `first` at its left, `then` at its right,
    /// a hairline over it, as tall as the theme's `dialog.about > item` at
    /// least, or `tall` where that is taller (ADR 123).
    fn item(theme: &Theme, (first, then): ((Part, String), (Part, String)), tall: u32) -> Self {
        let whole = theme.tall(Part::AboutItem, States::NONE, tall);
        // Its words in the middle of it, under its hairline.
        let down = (whole - tall).div_ceil(2);
        Self {
            right: true,
            lined: true,
            inside: (down, tall),
            ..Self::of(first, then, (None, whole))
        }
    }

    /// The heading over a section, `text`, as the theme's
    /// `heading.section` draws it: its line in its border and padding,
    /// with its margin round it, but for the margin above the `first`, so
    /// that it has more room above it than below (ADR 123).
    fn section(theme: &Theme, text: String, first: bool) -> Self {
        let style = theme.style(Part::AboutSection, States::NONE);
        let line = theme.font(Part::AboutSection, States::NONE).line();
        let boxed = theme.tall(Part::AboutSection, States::NONE, line);
        let above = if first { 0 } else { style.margin.top };
        let inset = style.inset();
        Self {
            inside: (above + inset.top, boxed.saturating_sub(inset.down())),
            ..Self::alone(
                Part::AboutSection,
                text,
                above + boxed + style.margin.bottom,
            )
        }
    }

    /// The first heading, `text`, `room` across, with a button `size`
    /// large at its right, on its line and a little apart from it, the
    /// line taller where the button is; and where the button goes.
    fn copied(theme: &Theme, text: String, (room, size): (u32, (u32, u32))) -> (Self, Area) {
        let heading = Self::section(theme, text, true);
        let (down, high) = heading.inside;
        let grown = size.1.saturating_sub(high);
        let (wide, tall) = size;
        let place = (
            room.saturating_sub(wide).cast_signed(),
            (down + (high + grown - tall) / 2).cast_signed(),
            wide,
            tall,
        );
        let row = Self {
            inside: (down, high + grown),
            tall: heading.tall + grown,
            kept: wide + ABOUT_GAP,
            ..heading
        };
        (row, place)
    }
}

/// The heading of a table of `CREDITS.md`, `heading`, as `words` says it:
/// known by its words joined by hyphens, as `built-in`, and as it is where
/// they have nothing for it.
fn credits_heading(words: &Words, heading: &str) -> String {
    let joined = heading.split(|letter: char| !letter.is_alphanumeric());
    let joined: Vec<String> = joined
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    let given = [
        ("heading", Value::Words(&joined.join("-"))),
        ("original", Value::Words(heading)),
    ];
    words.say("credits", &given)
}

/// What "About" lists, `room` across and as tall as all of it is, on
/// nothing, to be shown on it through a window that scrolls: what the
/// computer is, `system`, in a table of each kind of thing and what there
/// is of it, under its heading, with room at the heading's right for the
/// button that copies it, `copy` large (ADR 123); then each list of
/// `credits` under its heading, each thing's name and its licence, and
/// under them whose it is. Says where on it that button goes, which is
/// drawn apart, as it changes.
pub(crate) fn about_list(
    (text, words): (&mut Text, &Words),
    theme: &Theme,
    (system, credits): (&omorfos_core::System, &[omorfos_core::Credits]),
    (room, copy, scale): (u32, (u32, u32), Scale),
) -> (Canvas, Area, Vec<Cut>) {
    let (mut lines, copy) = computer_rows(words, theme, system, (room, copy));
    lines.extend(credit_rows(words, theme, credits));
    let (canvas, cuts) = listed(text, theme, lines, (room, scale));
    (canvas, copy, cuts)
}

/// What "About" lists, apart: what the computer is, `system`, `room`
/// across, to be shown still; and `credits`, `inside` across, to be shown
/// in a box of their own that scrolls (ADR 123). Says where on the first
/// the button that copies goes.
pub(crate) fn about_apart(
    (text, words): (&mut Text, &Words),
    theme: &Theme,
    (system, credits): (&omorfos_core::System, &[omorfos_core::Credits]),
    ((room, inside), copy, scale): ((u32, u32), (u32, u32), Scale),
) -> (Drawn, Drawn, Area) {
    let (lines, copy) = computer_rows(words, theme, system, (room, copy));
    let still = listed(text, theme, lines, (room, scale));
    let lines = credit_rows(words, theme, credits);
    (still, listed(text, theme, lines, (inside, scale)), copy)
}

/// The rows of what the computer is, `system`, under its heading, with
/// room at the heading's right for the button that copies it, `copy` large;
/// and where that button goes.
fn computer_rows(
    words: &Words,
    theme: &Theme,
    system: &omorfos_core::System,
    (room, copy): (u32, (u32, u32)),
) -> (Vec<Row>, Area) {
    let mut lines: Vec<Row> = Vec::new();
    let named: Vec<String> = system
        .things
        .iter()
        .map(|thing| words.say("thing", &[("kind", Value::Words(thing.kind))]))
        .collect();
    let row = about_row(theme);
    let heading = words.say("this-computer", &[]);
    let (heading, copy) = Row::copied(theme, heading, (room, copy));
    lines.push(heading);
    // A row for each kind of thing, what there is of it on one line at
    // its right, in a font of fixed width (ADR 123).
    let value = theme.font(Part::AboutValue, States::NONE).line();
    for (thing, name) in system.things.iter().zip(&named) {
        let (kind, things) = (
            (Part::AboutDetail, name.clone()),
            (Part::AboutValue, thing.brief.clone()),
        );
        lines.push(Row {
            whole: thing.lines.clone(),
            ..Row::item(theme, (kind, things), row.max(value))
        });
    }
    (lines, copy)
}

/// The rows of each list of `credits` under its heading, set apart from the
/// one before by its heading's margin: each thing's name and its licence,
/// and under them whose it is.
fn credit_rows(words: &Words, theme: &Theme, credits: &[omorfos_core::Credits]) -> Vec<Row> {
    let row = about_row(theme);
    let mut lines: Vec<Row> = Vec::new();
    for section in credits {
        let heading = credits_heading(words, &section.heading);
        lines.push(Row::section(theme, heading, false));
        for (index, credit) in section.credits.iter().enumerate() {
            // A little room before each but the first under its heading.
            if index > 0 {
                lines.push(Row::alone(Part::AboutDetail, String::new(), CREDITS_APART));
            }
            // Its licence at its right, and whose it is under it (ADR 123).
            let (what, licence) = (
                (Part::About, credit.what.clone()),
                (Part::AboutDetail, credit.licence.clone()),
            );
            // Its name whole, and its licence, and whose it is, wrapped
            // where they are long.
            lines.push(Row {
                right: true,
                wrap: true,
                whole: vec![credit.what.clone(), credit.licence.clone()],
                ..Row::of(what, licence, (None, row))
            });
            let by = credit.by.clone();
            lines.push(Row {
                wrap: true,
                ..Row::alone(Part::AboutDetail, by, row)
            });
        }
    }
    lines
}

/// A group of the keys that matter, as [`omorfos_config::matter::bound`]
/// lists them: its heading, and each key with what it does.
pub(crate) type Listed = (omorfos_config::matter::Group, Vec<(String, &'static str)>);

/// Paints the keys that matter, `groups` of them as
/// [`omorfos_config::matter::bound`] lists them, `room` across: each group
/// under its heading, and each key drawn as a key, in a box of the theme's
/// `dialog.about > kbd`, by its sign or its name as `naming` has it
/// (#249, #272), before what it does. A row cut short is given back with
/// all it says, what it does and its keys as `keys.yaml` writes them, to be
/// shown as "About"'s are (finding 1 of the review of the three cards).
pub(crate) fn keys_list(
    (text, words, icons): (&mut Text, &Words, &mut WindowIcons),
    theme: &Theme,
    (groups, naming): (&[Listed], &bridge::KeyWords),
    (room, scale): (u32, Scale),
) -> Drawn {
    let key = theme.style(Part::AboutKey, States::NONE);
    let font = theme.font(Part::AboutKey, States::NONE);
    let caps = |keys: &str| bridge::written_caps(keys, naming);
    let keys_tall = keys_row(theme);
    let mut lines = Vec::new();
    let mut keyed = Vec::new();
    let mut at = 0;
    for (index, (group, rows)) in groups.iter().enumerate() {
        // Each group set apart from the one before by its heading's margin.
        let heading = Row::section(theme, words.say(group.message(), &[]), index == 0);
        at += heading.tall.cast_signed();
        lines.push(heading);
        // What each key does at the left, its keys at the right, a line
        // over each (ADR 123).
        for (keys, does) in rows {
            let caps = caps(keys);
            let wide = caps_width(text, &caps, (&key, font));
            let does = words.say(does, &[]);
            let whole = vec![does.clone(), keys.clone()];
            let row = Row::item(
                theme,
                ((Part::About, does), (Part::About, String::new())),
                keys_tall,
            );
            let tall = row.tall;
            keyed.push((at, tall, caps));
            lines.push(Row {
                kept: wide + ABOUT_GAP,
                whole,
                ..row
            });
            at += tall.cast_signed();
        }
    }
    let (mut canvas, cuts) = listed(text, theme, lines, (room, scale));
    for (top, tall, caps) in keyed {
        let wide = caps_width(text, &caps, (&key, font));
        let place = (room.saturating_sub(wide).cast_signed(), top, tall);
        draw_caps(
            &mut canvas,
            (text, icons),
            &caps,
            place,
            (&key, font, scale),
        );
    }
    (canvas, cuts)
}

/// How tall a key drawn as a key is: its sign with room over and under
/// it, or a line of its words in `font` if that is taller, in its box.
fn cap_tall(key: &Style, font: &Font) -> u32 {
    (KEYCAP + CAP_ROOM).max(font.line()) + key.inset().down()
}

/// Draws `keys`, written as `keys.yaml` writes them, as keys at the right of
/// a row of a card `room` across from `left`, `tall` from `top`, by their signs or
/// their names as `naming` has them, in the theme's `dialog.about > kbd`;
/// says how wide they are, for what is at the row's left to stop short of.
pub(crate) fn keys_at_right(
    canvas: &mut Canvas,
    (text, icons): (&mut Text, &mut WindowIcons),
    (keys, naming): (&str, &bridge::KeyWords),
    ((left, top), (room, tall)): ((i32, i32), (u32, u32)),
    (theme, scale): (&Theme, Scale),
) -> u32 {
    let key = theme.style(Part::AboutKey, States::NONE);
    let font = theme.font(Part::AboutKey, States::NONE);
    let caps = bridge::written_caps(keys, naming);
    let wide = caps_width(text, &caps, (&key, font));
    let place = (
        left.saturating_add_unsigned(room.saturating_sub(wide)),
        top,
        tall,
    );
    draw_caps(canvas, (text, icons), &caps, place, (&key, font, scale));
    wide
}

/// How wide `caps` are drawn as keys, each in a box of `key` but for the
/// room between chords, in `font`.
fn caps_width(text: &mut Text, caps: &[Keycap], (key, font): (&Style, &Font)) -> u32 {
    let widths = caps.iter().map(|cap| cap_width(text, cap, (key, font)));
    let count = u32::try_from(caps.len()).unwrap_or(u32::MAX);
    widths.sum::<u32>() + KEYS_BETWEEN * count.saturating_sub(1)
}

/// How wide `cap` is drawn as a key: its sign or its words in its box, as
/// every key is (`omorfos_ui::key`); the room between chords, which is
/// blank, as wide as it is written.
fn cap_width(text: &mut Text, cap: &Keycap, (key, font): (&Style, &Font)) -> u32 {
    let tall = cap_tall(key, font);
    match cap {
        Keycap::Sign(_) => omorfos_ui::key::width(key, KEYCAP, tall),
        Keycap::Text(said) if said.trim().is_empty() => text.measure(said, font),
        Keycap::Text(said) => omorfos_ui::key::width(key, text.measure(said, font), tall),
    }
}

/// Draws `caps` as keys on `canvas` from `left`, in the middle of a row
/// `tall` from `top`: each in a box of `key`, its sign or its words inside
/// in its colour and `font`.
fn draw_caps(
    canvas: &mut Canvas,
    (text, icons): (&mut Text, &mut WindowIcons),
    caps: &[Keycap],
    (left, top, tall): (i32, i32, u32),
    (key, font, scale): (&Style, &Font, Scale),
) {
    let high = cap_tall(key, font);
    let down = top.saturating_add_unsigned(tall.saturating_sub(high) / 2);
    let mut at = left;
    for cap in caps {
        let wide = cap_width(text, cap, (key, font));
        let boxed = (at, down, wide, high);
        match cap {
            Keycap::Text(said) if said.trim().is_empty() => {}
            Keycap::Sign(sign) => {
                canvas.draw_box(boxed, key);
                let pixels = icon_pixels(KEYCAP, scale);
                let drawn = icons.mark(&Mark::Sign(*sign), pixels, key.color);
                let (left, inner, _, room) = omorfos_ui::key::inside(boxed, key, KEYCAP);
                let middle = inner.saturating_add_unsigned(room.saturating_sub(KEYCAP) / 2);
                let place = (left, middle, KEYCAP, KEYCAP);
                let _ = drawn.inspect(|image| canvas.draw_image(place, image));
            }
            Keycap::Text(said) => {
                canvas.draw_box(boxed, key);
                let line = omorfos_ui::key::inside(boxed, key, text.measure(said, font));
                text.draw(canvas, said, line, key.color, font);
            }
        }
        at = at.saturating_add_unsigned(wide + KEYS_BETWEEN);
    }
}

/// Draws `lines`, one under the other, `room` across.
fn listed(
    text: &mut Text,
    theme: &Theme,
    lines: Vec<Row>,
    (room, scale): (u32, Scale),
) -> (Canvas, Vec<Cut>) {
    let looks = |part| {
        (
            theme.style(part, States::NONE).color,
            theme.font(part, States::NONE),
        )
    };
    // The rows that wrap, as tall as their lines.
    let laid: Vec<(Row, Option<Lines>)> = lines
        .into_iter()
        .map(|line| {
            let wrapped = line.wrap.then(|| wrapped(text, &line, (room, theme)));
            let count = wrapped
                .as_ref()
                .map_or(1, |(first, then)| first.len().max(then.len()).max(1));
            let tall = line.tall * u32::try_from(count).unwrap_or(1);
            (Row { tall, ..line }, wrapped)
        })
        .collect();
    let height: u32 = laid.iter().map(|(line, _)| line.tall).sum();
    let mut canvas = Canvas::scaled(room, height, scale);
    let hairline = theme.style(Part::AboutItem, States::NONE);
    let mut cuts = Vec::new();
    let mut at = 0;
    for (line, wrapped) in laid {
        let ((part, first), (then_part, then)) = (line.first, line.then);
        let (down, high) = line.inside;
        let top = at + down.cast_signed();
        if line.lined {
            let edge = Style {
                background: Color::rgba(0, 0, 0, 0),
                ..hairline
            };
            canvas.draw_box((0, at, room, line.tall), &edge);
        }
        let (ink, font) = looks(part);
        let (then_ink, then_font) = looks(then_part);
        let open = room.saturating_sub(line.kept);
        let natural = text.measure(&first, font);
        let cut = match wrapped {
            // Each in lines in its half, as even columns.
            Some((names, wrapped)) if line.right => {
                let column = half(open);
                let after = column + ABOUT_GAP;
                let mut over = false;
                let halves = [
                    (names, 0, (ink, font)),
                    (wrapped, after, (then_ink, then_font)),
                ];
                for (lines, from, (ink, font)) in halves {
                    for (place, words) in (0_u32..).zip(&lines) {
                        let down = top.saturating_add_unsigned(place * high);
                        let area = (from.cast_signed(), down, column, high);
                        text.draw(&mut canvas, words, area, ink, font);
                        over |= text.measure(words, font) > column;
                    }
                }
                over
            }
            Some((wrapped, _)) => {
                for (place, words) in (0_u32..).zip(&wrapped) {
                    let down = top.saturating_add_unsigned(place * high);
                    text.draw(&mut canvas, words, (0, down, open, high), ink, font);
                }
                let widest = wrapped.iter().map(|words| text.measure(words, font)).max();
                widest > Some(open)
            }
            None => {
                let (wide, after) = if line.right {
                    // Each whole where both fit; else what is at the right
                    // in three fifths of the room at most, cut short, and
                    // what is first in what that leaves (ADR 123's
                    // addendum).
                    let then_wide = text.measure(&then, then_font).min(open * 3 / 5);
                    let wide = natural.min(open.saturating_sub(then_wide + ABOUT_GAP));
                    (wide, room.saturating_sub(then_wide))
                } else {
                    let wide = natural.min(open);
                    (wide, line.column.unwrap_or(wide).min(room))
                };
                text.draw(&mut canvas, &first, (0, top, wide, high), ink, font);
                let rest = (after.cast_signed(), top, room - after, high);
                text.draw(&mut canvas, &then, rest, then_ink, then_font);
                natural > wide || text.measure(&then, then_font) > room - after
            }
        };
        // Cut short, it is noted with all it says.
        if cut && !line.whole.is_empty() {
            let place = (0, at, room, line.tall);
            cuts.push(Cut {
                place,
                says: line.whole,
            });
        }
        at += line.tall.cast_signed();
    }
    (canvas, cuts)
}

/// The lines `line`'s words wrap to, `room` across, under `theme`: what is
/// first on it and what follows it, each in a half of it; or what is alone
/// on it, across it, and nothing to follow.
fn wrapped(
    text: &mut Text,
    line: &Row,
    (room, theme): (u32, &Theme),
) -> (Vec<String>, Vec<String>) {
    let open = room.saturating_sub(line.kept);
    let font = |part: Part| theme.font(part, States::NONE);
    let ((part, first), (then_part, then)) = (&line.first, &line.then);
    if line.right {
        let column = half(open);
        let first = text.wrap(first, column, font(*part), WRAPPED);
        return (first, text.wrap(then, column, font(*then_part), WRAPPED));
    }
    (text.wrap(first, open, font(*part), WRAPPED), Vec::new())
}

/// A row's words in lines, where they wrap: what is first, and what follows
/// it.
type Lines = (Vec<String>, Vec<String>);

/// How wide each of two even columns is across `open`, with room between.
const fn half(open: u32) -> u32 {
    open.saturating_sub(ABOUT_GAP) / 2
}

/// How much taller "About" is with a box that scrolls than the room `still`
/// and the box's window `list` take: the room between the two, and under
/// the box over the line at its foot, and the box's own padding and border
/// (ADR 123). Without a box, what it lists runs down to that line.
pub(crate) fn about_box_extra(theme: &Theme) -> u32 {
    2 * LIST_APART + theme.style(Part::AboutBox, States::NONE).inset().down()
}

/// Whether "About" has the room for what is someone else's in a box of its
/// own, `credits` long, under what the computer is, `still` tall, with
/// `fits` under its head: where the box has the room for four lines of it,
/// or all of them where they are fewer (ADR 123).
pub(crate) fn about_boxes(theme: &Theme, fits: u32, (still, credits): (u32, u32)) -> bool {
    let window = fits.saturating_sub(still + about_box_extra(theme));
    window >= (4 * about_row(theme)).min(credits)
}

/// Paints "About"'s card, `width` across, with `head` at its top and room
/// `list` tall below it for what it lists, which is drawn on it apart, set
/// apart from the two; and at its foot, faint, at its left under a
/// hairline, how it is put away. Says where on it what it lists goes. The
/// button that closes it is drawn over it apart, in its top corner, its
/// head kept clear of it; Escape puts it away too, and a press beside it,
/// as its foot says.
/// Where `still` is more than nothing, it has room that tall under its head
/// for what is shown still, and under that a box of the theme's
/// `dialog.about > box` set into it, room `list` tall inside it for what
/// scrolls (ADR 123). Says where on it what is shown still goes too.
pub(crate) fn about(
    (text, words): (&mut Text, &Words),
    (theme, named): (&Theme, KeyNames),
    head: &Head<'_>,
    (width, (still, list), scale): (u32, (u32, u32), Scale),
) -> (Canvas, Area, Area) {
    let style = theme.style(Part::About, States::NONE);
    let boxed = still > 0;
    let extra = if boxed {
        still + about_box_extra(theme)
    } else {
        0
    };
    let foot_tall = about_foot_tall((text, words), (theme, named), width);
    let height = about_head(theme, head, foot_tall) + extra + list;
    let whole = (0, 0, width, height);
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box(whole, &style);
    let (left, top, room, _) = inset(whole, style.inset());
    // The head clear of the button that closes, at either end, so that it
    // stays in the middle whichever side that is on (ADR 123).
    let bead = theme.style(Part::AboutClose, States::NONE);
    let (pressed, _) = omorfos_ui::closing::place(&bead, width, omorfos_config::ButtonSide::Left);
    let kept = pressed.2.saturating_sub(style.inset().left);
    let clear = (
        left + kept.cast_signed(),
        top,
        room.saturating_sub(2 * kept),
    );
    match *head {
        Head::About { mark, version } => {
            about_titles(
                (&mut canvas, text, words),
                theme,
                (Some(mark), version),
                clear,
            );
        }
        Head::Named(version) => {
            about_titles((&mut canvas, text, words), theme, (None, version), clear);
        }
        Head::Titled(heading) => {
            let line = [(Part::AboutHeading, heading)];
            centred(&mut canvas, (text, theme), &line, clear);
        }
    }
    let size = head.tall(theme).cast_signed();
    let from = top + size + LIST_APART.cast_signed();
    let still_at = (left, from, room, still);
    let below = if boxed {
        let set = theme.style(Part::AboutBox, States::NONE);
        let inset = set.inset();
        let down = from + (still + LIST_APART).cast_signed();
        canvas.draw_box((left, down, room, list + inset.down()), &set);
        let across = left.saturating_add_unsigned(inset.left);
        let window = room.saturating_sub(inset.across());
        (
            across,
            down.saturating_add_unsigned(inset.top),
            window,
            list,
        )
    } else {
        (left, from, room, list)
    };
    // Under what scrolls, the line at its foot: right under it, as a list
    // with nothing between it and the line, or under the box, set apart.
    let foot = top + size + (extra + list + LIST_APART).cast_signed();
    about_foot(
        (&mut canvas, text, words),
        theme,
        named,
        (foot, width, foot_tall),
    );
    (canvas, still_at, below)
}

/// How tall the line at the foot of a card `width` wide is, its words in
/// `words` with Escape as `named` has it: each of its lines a line of
/// "About", or of the line's own words, or the key drawn in it, whichever
/// is tallest, in as many lines as it needs (finding 2 of the review of
/// the three cards).
pub(crate) fn about_foot_tall(
    (text, words): (&mut Text, &Words),
    (theme, named): (&Theme, KeyNames),
    width: u32,
) -> u32 {
    let said = put_away(words, named);
    let room = foot_across(theme, width).saturating_sub(
        theme
            .style(Part::AboutLegend, States::NONE)
            .inset()
            .across(),
    );
    let lines = omorfos_ui::legend::lines(text, theme, &said, room);
    omorfos_ui::legend::tall(theme, about_row(theme), lines)
}

/// How wide the line at the foot of a card `width` wide is, from its border
/// to its border.
fn foot_across(theme: &Theme, width: u32) -> u32 {
    let edge = theme.style(Part::About, States::NONE).border;
    width.saturating_sub(edge.left.width + edge.right.width)
}

/// Draws the line at a card's foot on `canvas`, from `top`, across the card
/// `width` wide from its border to its border, its hairline over it: how it
/// is put away, at its left, faint, Escape drawn as a key in it where keys
/// are drawn by their signs, `named` as `appearance.key_names` has it, or
/// written as its name where they are named (ADR 123); cut short where it
/// is wider than the room.
fn about_foot(
    (canvas, text, words): (&mut Canvas, &mut Text, &Words),
    theme: &Theme,
    named: KeyNames,
    (top, width, tall): (i32, u32, u32),
) {
    let said = put_away(words, named);
    let edge = theme.style(Part::About, States::NONE).border;
    let place = (
        edge.left.width.cast_signed(),
        top,
        foot_across(theme, width),
        tall,
    );
    omorfos_ui::legend::paint(canvas, (text, theme), &said, (place, u32::MAX));
}

/// What the line at a card's foot says, in `words`: Escape drawn as a key
/// where keys are drawn by their signs, as `named` has it, or its name in
/// the words where they are named.
fn put_away(words: &Words, named: KeyNames) -> omorfos_ui::legend::Said {
    let escape = omorfos_ui::legend::ESCAPE;
    match named {
        KeyNames::Words => omorfos_ui::legend::Said {
            before: words.say("put-away", &[("key", Value::Words(escape.1))]),
            key: None,
            after: String::new(),
        },
        KeyNames::Signs => {
            let (before, after) = words.say_around_key("put-away");
            omorfos_ui::legend::Said {
                before,
                key: Some(escape.0),
                after,
            }
        }
    }
}

/// Draws "About"'s own head on `canvas`, inside its padding from `left`
/// and `top`, `room` across, each in the middle: `mark`, where it has the
/// room for it; under it the name with `version` beside it; and under them
/// the licence.
fn about_titles(
    (canvas, text, words): (&mut Canvas, &mut Text, &Words),
    theme: &Theme,
    (mark, version): (Option<&[Image]>, &str),
    (left, top, room): (i32, i32, u32),
) {
    let row = about_row(theme).cast_signed();
    let across = left + (room.saturating_sub(ABOUT_MARK) / 2).cast_signed();
    for mark in mark.into_iter().flatten() {
        canvas.draw_image((across, top, ABOUT_MARK, ABOUT_MARK), mark);
    }
    // The version alone in its pill, or the build where it is not a
    // release.
    let named = [
        (Part::AboutHeading, "omorfos"),
        (Part::AboutVersion, version),
    ];
    let marked = mark.map_or(0, |_| ABOUT_MARK + UNDER_MARK);
    let under = top + marked.cast_signed();
    centred(canvas, (text, theme), &named, (left, under, room));
    let licence = words.say("licence", &[]);
    let licence = [(Part::AboutDetail, licence.as_str())];
    centred(canvas, (text, theme), &licence, (left, under + row, room));
}

/// Draws `words`, each in its part and the box the part has, as the
/// version's pill, side by side and a little apart, on a line of "About"
/// from `top`, in the middle of `room` across from `left`; cut short where
/// they are wider than it.
fn centred(
    canvas: &mut Canvas,
    (text, theme): (&mut Text, &Theme),
    words: &[(Part, &str)],
    (left, top, room): (i32, i32, u32),
) {
    let row = about_row(theme);
    let wide = |text: &mut Text, (part, said): &(Part, &str)| {
        let padded = theme.style(*part, States::NONE).inset().across();
        text.measure(said, theme.font(*part, States::NONE)) + padded
    };
    let widths: Vec<u32> = words.iter().map(|word| wide(text, word)).collect();
    let count = u32::try_from(widths.len()).unwrap_or(u32::MAX);
    let whole = widths.iter().sum::<u32>() + UNDER_MARK * count.saturating_sub(1);
    let mut at = left + (room.saturating_sub(whole) / 2).cast_signed();
    let end = left.saturating_add_unsigned(room);
    for ((part, said), wide) in words.iter().zip(widths) {
        let style = theme.style(*part, States::NONE);
        let font = theme.font(*part, States::NONE);
        let shown = wide.min(end.saturating_sub(at).max(0).unsigned_abs());
        canvas.draw_box((at, top, shown, row), &style);
        let inset = style.inset();
        let words = (
            at.saturating_add_unsigned(inset.left),
            top,
            shown.saturating_sub(inset.across()),
            row,
        );
        text.draw(canvas, said, words, style.color, font);
        at = at.saturating_add_unsigned(wide + UNDER_MARK);
    }
}

/// How large the tick it shows once it has copied is, and the room after
/// it.
const TICK: u32 = 14;

/// How large the button of "About" that copies is: as wide as the wider
/// of what it says before and once it has, so that it stays the size it
/// is.
pub(crate) fn about_copy_size(
    text: &mut Text,
    theme: &Theme,
    (copy, copied): (&str, &str),
) -> (u32, u32) {
    // As large as it is in whichever state it is largest, as under the
    // pointer or once it has copied, as it is laid out once for all.
    let wide = theme.most(|states| {
        let (style, font) = (
            theme.style(Part::AboutButton, states),
            theme.font(Part::AboutButton, states),
        );
        let before = text.measure(copy, font);
        let after = TICK + TICK / 2 + text.measure(copied, font);
        before.max(after) + style.inset().across()
    });
    // As tall as its words need: small, on the line of the heading of what
    // it copies (ADR 123).
    let tall = theme.tallest(Part::AboutButton, |states| {
        theme.font(Part::AboutButton, states).line()
    });
    (wide, tall)
}

/// Paints the button of "About" that copies, `size` large, looking as
/// `style` and `font` say: what it does; or, once it has copied, a tick as
/// much of it drawn as `tick` says, from 0 to 1, and that it has. Its
/// outline, where the keyboard is on it, is drawn round it, in room as far
/// as it reaches, `out`, on every side.
pub(crate) fn about_copy(
    text: &mut Text,
    (style, font): (&Style, &Font),
    (size, out, scale): ((u32, u32), u32, Scale),
    (tick, (copy, copied)): (Option<f64>, (&str, &str)),
) -> Canvas {
    let (wide, high) = size;
    let mut canvas = Canvas::scaled(wide + 2 * out, high + 2 * out, scale);
    let whole = (out.cast_signed(), out.cast_signed(), wide, high);
    canvas.draw_box(whole, style);
    let (left, top, room, tall) = inset(whole, style.inset());
    let said = if tick.is_some() { copied } else { copy };
    // What it says, and the tick before it once there is one, in the
    // middle of it.
    let ticked = tick.map_or(0, |_| TICK + TICK / 2);
    let words = text.measure(said, font);
    let start = left + (room.saturating_sub(ticked + words) / 2).cast_signed();
    if let Some(share) = tick {
        let (x, y) = (
            f64::from(start),
            f64::from(top) + f64::from(tall.saturating_sub(TICK)) / 2.0,
        );
        let at =
            |(across, down): (f64, f64)| (x + across * f64::from(TICK), y + down * f64::from(TICK));
        let points = [at((0.1, 0.55)), at((0.38, 0.82)), at((0.9, 0.2))];
        canvas.draw_stroke(&points, 2.0, style.color, share);
    }
    let after = start + ticked.cast_signed();
    text.draw(
        &mut canvas,
        said,
        (after, top, words, tall),
        style.color,
        font,
    );
    canvas
}

#[cfg(test)]
mod tests {
    use super::*;

    fn english() -> Words {
        Words::in_languages(&omorfos_i18n::COMPOSITOR, &[])
    }

    #[test]
    fn every_key_that_matters_has_words_of_the_compositors_to_be_said_by() {
        use omorfos_config::matter;
        let said = matter::matter();
        let every = said
            .iter()
            .flat_map(|(_, rows)| rows.iter().map(|(_, said)| *said));
        let words = english();
        for message in every.chain([matter::COPYING, matter::EVERY]) {
            assert_ne!(words.say(message, &[]), message, "{message}");
        }
    }

    #[test]
    fn every_heading_of_the_credits_and_every_kind_of_thing_is_translated() {
        let polish = Words::in_languages(&omorfos_i18n::COMPOSITOR, &["pl".to_owned()]);
        let credits = omorfos_core::credits(include_str!("../../../../docs/CREDITS.md"));
        assert!(credits.len() >= 3, "{credits:?}");
        for section in &credits {
            let said = credits_heading(&polish, &section.heading);
            assert_ne!(said, section.heading, "a heading has no Polish");
            assert_eq!(
                credits_heading(&english(), &section.heading),
                section.heading
            );
        }
        assert_eq!(credits_heading(&polish, "Something new"), "Something new");
        for kind in [
            "Processor",
            "Memory",
            "Graphics",
            "Storage",
            "System",
            "Screens",
        ] {
            let said = polish.say("thing", &[("kind", Value::Words(kind))]);
            assert!(said != kind || kind == "System", "{kind} has no Polish");
        }
    }

    /// How many of `rows` of `canvas` have anything but `ground` on them,
    /// across `columns`.
    fn inked_rows(
        canvas: &Canvas,
        ground: u32,
        (rows, columns): (std::ops::Range<u32>, std::ops::Range<u32>),
    ) -> usize {
        rows.filter(|&y| columns.clone().any(|x| canvas.at(x, y) != ground))
            .count()
    }

    /// How many rows `words` ink in `font`, drawn with room to spare.
    fn rows_alone(words: &str, font: &Font) -> usize {
        let mut canvas = Canvas::scaled(1200, 300, Scale::ONE);
        let ink = Theme::default().style(Part::About, States::NONE).color;
        Text::new().draw(&mut canvas, words, (0, 0, 1200, 300), ink, font);
        let ground = canvas.at(1199, 299);
        inked_rows(&canvas, ground, (0..300, 0..1200))
    }

    /// Words with letters that reach up and down as far as a font's do.
    const TALL: &str = "Hjgy";

    /// "About" and the keys card in a theme that writes them at 40pt, a
    /// line of 66, three times the least line of 20.
    fn large_cards() -> Theme {
        Theme::parse(
            "dialog.about, dialog.about > heading, dialog.about > detail,\n\
             dialog.about > kbd, dialog.about > legend,\n\
             dialog.about > legend > kbd, dialog.about > value { font-size: 40pt }",
        )
        .unwrap()
    }

    #[test]
    fn abouts_head_and_foot_are_drawn_whole_at_a_size_that_needs_more_room() {
        let large = large_cards();
        let words = english();
        let mut text = Text::new();
        let style = large.style(Part::About, States::NONE);
        let (left, top, right) = (style.inset().left, style.inset().top, style.inset().right);
        let (width, row) = (900, about_row(&large));
        let across = left..width - right;
        let heading = large.font(Part::AboutHeading, States::NONE);
        // The keys card's heading, and the line at the foot under it, its
        // key named.
        let titled = Head::Titled(TALL);
        let (canvas, ..) = about(
            (&mut text, &words),
            (&large, KeyNames::Words),
            &titled,
            (width, (0, 0), Scale::ONE),
        );
        let ground = canvas.at(width - right - 1, top);
        let band = |from: u32| (from..from + row, across.clone());
        assert!(inked_rows(&canvas, ground, band(top)) + 2 >= rows_alone(TALL, heading));
        // Its words under the hairline and padding over them.
        let hairline = large.style(Part::AboutLegend, States::NONE).inset().down();
        let foot_tall = about_foot_tall((&mut text, &words), (&large, KeyNames::Words), width);
        let foot = canvas.height() - style.inset().bottom - (foot_tall - hairline);
        let help = words.say(
            "put-away",
            &[("key", Value::Words(omorfos_ui::legend::ESCAPE.1))],
        );
        let legend = large.font(Part::AboutLegend, States::NONE);
        assert!(inked_rows(&canvas, ground, band(foot)) + 2 >= rows_alone(&help, legend));
        // "About"'s name, on the first of its two lines under the mark.
        let head = Head::About {
            mark: &[],
            version: "0.1.0",
        };
        let (canvas, ..) = about(
            (&mut text, &words),
            (&large, KeyNames::Signs),
            &head,
            (width, (0, 0), Scale::ONE),
        );
        let under = top + ABOUT_MARK + UNDER_MARK;
        let name = (under..under + row, across);
        let named = inked_rows(&canvas, ground, name);
        assert!(named + 2 >= rows_alone("omorfos", heading), "{named}");
    }

    #[test]
    fn a_section_of_about_is_headed_small_with_more_room_above_than_below() {
        let theme = Theme::default();
        // A line of 9pt, 15, with 4 over and under it; and 12 more above
        // but for the first, its words always below the room above them.
        let first = Row::section(&theme, String::new(), true);
        let later = Row::section(&theme, String::new(), false);
        assert_eq!((first.tall, first.inside), (23, (4, 15)));
        assert_eq!((later.tall, later.inside), (35, (16, 15)));
        // Drawn so: what the computer is, under its heading, then the
        // credits' heading, its words in the middle of what is under its
        // margin and padding.
        let words = english();
        let system = omorfos_core::System {
            things: vec![omorfos_core::Thing::of("Processor", vec![TALL.to_owned()])],
        };
        let credits = [omorfos_core::Credits {
            heading: "Built in".to_owned(),
            credits: Vec::new(),
        }];
        let (list, _, _) = about_list(
            (&mut Text::new(), &words),
            &theme,
            (&system, &credits),
            (600, (0, 0), Scale::ONE),
        );
        let ground = canvas_ground(&list);
        let value = theme.font(Part::AboutValue, States::NONE).line();
        let thing = theme.tall(Part::AboutItem, States::NONE, about_row(&theme).max(value));
        let top = first.tall + thing;
        let inked: Vec<u32> = (top..top + later.tall)
            .filter(|&y| (0..600).any(|x| list.at(x, y) != ground))
            .collect();
        let (highest, lowest) = (inked[0], inked[inked.len() - 1]);
        let middle = top + later.inside.0 + later.inside.1 / 2;
        assert!(
            highest.midpoint(lowest).abs_diff(middle) <= 3,
            "{highest}..{lowest} round {middle}"
        );
        // And the list ends with its last line: the room under it is the
        // card's, outside the window that scrolls (ADR 123).
        assert_eq!(list.height(), top + later.tall);
    }

    /// The columns of `canvas`'s rows `rows` with a pixel of `color` in them.
    fn columns_of(canvas: &Canvas, rows: std::ops::Range<u32>, color: u32) -> Vec<u32> {
        (0..canvas.width())
            .filter(|&x| rows.clone().any(|y| canvas.at(x, y) == color))
            .collect()
    }

    #[test]
    fn this_computer_has_a_row_for_each_kind_what_it_is_at_the_right_a_line_over_it() {
        // Its kinds in blue, what they are in red, its hairlines magenta.
        let theme = Theme::parse(
            "dialog.about > detail { color: #0000ff }\n\
             dialog.about > value { color: #ff0000 }\n\
             dialog.about > item { border-top: 1px solid #ff00ff }",
        )
        .unwrap();
        let system = omorfos_core::System {
            things: vec![
                omorfos_core::Thing::of("Processor", vec!["Hjgy".to_owned()]),
                omorfos_core::Thing::of("Graphics", vec!["Hjgy".to_owned(), "Hjgy".to_owned()]),
            ],
        };
        let room = 600;
        let (list, _, _) = about_list(
            (&mut Text::new(), &english()),
            &theme,
            (&system, &[]),
            (room, (0, 0), Scale::ONE),
        );
        let first = Row::section(&theme, String::new(), true).tall;
        let value = theme.font(Part::AboutValue, States::NONE).line();
        let row = theme.tall(Part::AboutItem, States::NONE, about_row(&theme).max(value));
        // Two rows, the two graphics on one of them (ADR 123).
        assert_eq!(list.height(), first + 2 * row);
        let rows = [first..first + row, first + row..first + 2 * row];
        let mut wide = Vec::new();
        for rows in rows {
            // A line over it, from edge to edge.
            assert_eq!(
                columns_of(&list, rows.start..rows.start + 1, 0xffff_00ff).len(),
                600
            );
            // Its kind at the left, what it is at the right.
            let kind = columns_of(&list, rows.clone(), 0xff00_00ff);
            let thing = columns_of(&list, rows, 0xffff_0000);
            assert!(kind.last() < Some(&(room / 2)), "{kind:?}");
            assert!(thing.first() > Some(&(room / 2)), "{thing:?}");
            assert!(thing.last() >= Some(&(room - 12)), "{thing:?}");
            wide.push(
                thing
                    .last()
                    .zip(thing.first())
                    .map(|(last, first)| last - first),
            );
        }
        // The second says both graphics, with something between them.
        let wide: Vec<u32> = wide.into_iter().flatten().collect();
        assert!(wide[1] > 2 * wide[0], "{wide:?}");
    }

    #[test]
    fn what_a_thing_is_too_long_for_its_row_is_cut_short_and_its_kind_kept_whole() {
        let theme = Theme::parse(
            "dialog.about > detail { color: #0000ff }\n\
             dialog.about > value { color: #ff0000 }",
        )
        .unwrap();
        let long = "Hjgy ".repeat(80);
        let system = omorfos_core::System {
            things: vec![omorfos_core::Thing::of("Storage", vec![long.clone()])],
        };
        let room = 600;
        let mut text = Text::new();
        let (list, _, _) = about_list(
            (&mut text, &english()),
            &theme,
            (&system, &[]),
            (room, (0, 0), Scale::ONE),
        );
        let first = Row::section(&theme, String::new(), true).tall;
        let rows = first..list.height();
        let kind = columns_of(&list, rows.clone(), 0xff00_00ff);
        let thing = columns_of(&list, rows, 0xffff_0000);
        // Its kind as wide as it is written, at the left.
        let detail = theme.font(Part::AboutDetail, States::NONE);
        let named = english().say("thing", &[("kind", Value::Words("Storage"))]);
        let wide = text.measure(&named, detail);
        assert!(kind.last() >= Some(&(wide - 4)), "{kind:?} of {wide}");
        // What it is after it, to the right, cut short, in three fifths of
        // the row at most, so that its kind has the rest (ADR 123's
        // addendum).
        assert!(thing.first() > kind.last(), "{thing:?}");
        assert!(thing.first() >= Some(&(room * 2 / 5)), "{thing:?}");
        assert!(thing.last() >= Some(&(room - 12)), "{thing:?}");
        // A credit's long name, wrapped in its half, leaves its licence the
        // other half.
        let credits = [omorfos_core::Credits {
            heading: String::new(),
            credits: vec![omorfos_core::Credit {
                what: long,
                by: String::new(),
                licence: "MIT".to_owned(),
            }],
        }];
        let theme = Theme::parse(
            "dialog.about { color: #0000ff }\n\
             dialog.about > detail { color: #ff0000 }",
        )
        .unwrap();
        let empty = omorfos_core::System { things: Vec::new() };
        let (list, _, _) = about_list(
            (&mut text, &english()),
            &theme,
            (&empty, &credits),
            (room, (0, 0), Scale::ONE),
        );
        let all = 0..list.height();
        let what = columns_of(&list, all.clone(), 0xff00_00ff);
        let licence = columns_of(&list, all, 0xffff_0000);
        assert!(what.last() < Some(&(room / 2)), "{what:?}");
        assert!(licence.first() >= Some(&(room / 2)), "{licence:?}");
    }

    #[test]
    fn a_key_of_one_letter_digit_or_sign_is_as_wide_as_any_other_and_a_word_wider() {
        let theme = Theme::default();
        let key = theme.style(Part::AboutKey, States::NONE);
        let font = theme.font(Part::AboutKey, States::NONE);
        let mut text = Text::new();
        let mut wide = |cap: Keycap| cap_width(&mut text, &cap, (&key, font));
        let letter = wide(Keycap::Text("I".to_owned()));
        assert_eq!(wide(Keycap::Text("W".to_owned())), letter, "I and W");
        assert_eq!(wide(Keycap::Text("1".to_owned())), letter, "a digit");
        assert_eq!(
            wide(Keycap::Sign(omorfos_core::Sign::Close)),
            letter,
            "a sign"
        );
        assert!(wide(Keycap::Text("Return".to_owned())) > letter, "a word");
    }

    #[test]
    fn the_credits_are_set_a_little_apart_from_each_other() {
        // Two credits are their four rows and the room between them, so
        // that they do not run together as a wall of words.
        let theme = Theme::default();
        let credit = |what: &str| omorfos_core::Credit {
            what: what.to_owned(),
            by: "Someone".to_owned(),
            licence: "MIT".to_owned(),
        };
        let tall = |credits: Vec<omorfos_core::Credit>| {
            let credits = [omorfos_core::Credits {
                heading: String::new(),
                credits,
            }];
            let empty = omorfos_core::System { things: Vec::new() };
            let (list, _, _) = about_list(
                (&mut Text::new(), &english()),
                &theme,
                (&empty, &credits),
                (600, (0, 0), Scale::ONE),
            );
            list.height()
        };
        let one = tall(vec![credit("Inter")]);
        let two = tall(vec![credit("Inter"), credit("Lucide")]);
        assert_eq!(two - one, 2 * about_row(&theme) + CREDITS_APART);
    }

    #[test]
    fn a_credits_licence_and_whose_it_is_wrap_and_its_name_stays_whole() {
        // Its name in blue, what is quiet in red: the licence in lines at
        // the right of the whole name, and whose it is in lines under them.
        let theme = Theme::parse(
            "dialog.about { color: #0000ff }\n\
             dialog.about > detail { color: #ff0000 }",
        )
        .unwrap();
        let credits = [omorfos_core::Credits {
            heading: String::new(),
            credits: vec![omorfos_core::Credit {
                what: "Lucide icons".to_owned(),
                by: "Hjgy ".repeat(30),
                licence: "Hjgy ".repeat(20),
            }],
        }];
        let empty = omorfos_core::System { things: Vec::new() };
        let mut text = Text::new();
        let room = 400;
        let (list, _, cuts) = about_list(
            (&mut text, &english()),
            &theme,
            (&empty, &credits),
            (room, (0, 0), Scale::ONE),
        );
        assert_eq!(cuts, [], "nothing cut");
        let row = about_row(&theme);
        let rows_with = |color: u32| -> Vec<u32> {
            let all = 0..list.height();
            all.filter(|&y| (0..room).any(|x| list.at(x, y) == color))
                .collect()
        };
        // The name whole, on one line.
        let blue = rows_with(0xff00_00ff);
        let top = blue.first().copied().unwrap_or_default();
        assert!(blue.last() < Some(&(top + row)), "{blue:?}");
        let named = columns_of(&list, top..top + row, 0xff00_00ff);
        // The licence beside it, in the right half of the row, from its
        // middle, on its line and the next, both lines from one edge: the
        // credits in even columns (as the maintainer asked).
        let red = |from: u32| columns_of(&list, from..from + row, 0xffff_0000);
        let beside = red(top);
        assert!(beside.first() > named.last(), "{beside:?}");
        let half = room / 2;
        assert!(
            beside
                .first()
                .is_some_and(|x| (half..half + 16).contains(x)),
            "{beside:?} from {half}"
        );
        let next = red(top + row);
        assert!(!next.is_empty(), "a second line of it");
        assert!(
            next.first().is_some_and(|x| (half..half + 16).contains(x)),
            "{next:?}"
        );
        // And whose it is, under it, from the left, in lines too.
        let quiet = rows_with(0xffff_0000);
        let foot = quiet.last().copied().unwrap_or_default();
        assert!(red(foot + 1 - row).first() <= Some(&2), "from the left");
        assert!(!red(foot + 1 - 2 * row).is_empty(), "in lines");
    }

    #[test]
    fn a_row_cut_short_is_noted_with_all_it_says_and_one_that_fits_is_not() {
        let theme = Theme::default();
        let long = "Hjgy ".repeat(40);
        let system = omorfos_core::System {
            things: vec![
                omorfos_core::Thing::of("Memory", vec!["8 GiB".to_owned()]),
                omorfos_core::Thing::of("Storage", vec![long.clone(), "Second".to_owned()]),
            ],
        };
        // A credit's long licence wraps, and is not cut; its name, too long
        // to be kept whole, is.
        let credits = [omorfos_core::Credits {
            heading: String::new(),
            credits: vec![
                omorfos_core::Credit {
                    what: "Icons".to_owned(),
                    by: String::new(),
                    licence: "Hjgy ".repeat(20),
                },
                omorfos_core::Credit {
                    what: long.clone(),
                    by: String::new(),
                    licence: "MIT".to_owned(),
                },
            ],
        }];
        let (list, _, cuts) = about_list(
            (&mut Text::new(), &english()),
            &theme,
            (&system, &credits),
            (600, (0, 0), Scale::ONE),
        );
        let says: Vec<&[String]> = cuts.iter().map(|cut| cut.says.as_slice()).collect();
        assert_eq!(
            says,
            [
                &[long.clone(), "Second".to_owned()][..],
                &[long, "MIT".to_owned()][..]
            ],
            "the storage and the long name, not the memory or the licence"
        );
        // Each where its row is, across the list, inside it.
        let first = Row::section(&theme, String::new(), true).tall;
        let value = theme.font(Part::AboutValue, States::NONE).line();
        let row = theme.tall(Part::AboutItem, States::NONE, about_row(&theme).max(value));
        assert_eq!(cuts[0].place, (0, (first + row).cast_signed(), 600, row));
        assert!(cuts[1].place.1.unsigned_abs() + cuts[1].place.3 <= list.height());
    }

    #[test]
    fn what_the_computer_is_is_said_in_short() {
        // All of it long, in short a word: the word is drawn.
        let theme = Theme::parse("dialog.about > value { color: #ff0000 }").unwrap();
        let thing = omorfos_core::Thing {
            brief: "Hjgy".to_owned(),
            ..omorfos_core::Thing::of("Storage", vec!["Hjgy ".repeat(40)])
        };
        let system = omorfos_core::System {
            things: vec![thing],
        };
        let (list, _, _) = about_list(
            (&mut Text::new(), &english()),
            &theme,
            (&system, &[]),
            (600, (0, 0), Scale::ONE),
        );
        let first = Row::section(&theme, String::new(), true).tall;
        let thing = columns_of(&list, first..list.height(), 0xffff_0000);
        let wide = thing
            .last()
            .zip(thing.first())
            .map(|(last, first)| last - first);
        assert!(wide < Some(60), "{wide:?}");
    }

    #[test]
    fn a_credits_licence_is_at_the_right_of_what_it_is_for() {
        let theme = Theme::parse(
            "dialog.about { color: #0000ff }\n\
             dialog.about > detail { color: #ff0000 }",
        )
        .unwrap();
        let credits = [omorfos_core::Credits {
            heading: String::new(),
            credits: vec![omorfos_core::Credit {
                what: "Hjgy".to_owned(),
                by: String::new(),
                licence: "MIT".to_owned(),
            }],
        }];
        let system = omorfos_core::System { things: Vec::new() };
        let room = 600;
        let (list, _, _) = about_list(
            (&mut Text::new(), &english()),
            &theme,
            (&system, &credits),
            (room, (0, 0), Scale::ONE),
        );
        let row = about_row(&theme);
        let top = list.height() - 2 * row;
        let what = columns_of(&list, top..top + row, 0xff00_00ff);
        let licence = columns_of(&list, top..top + row, 0xffff_0000);
        assert!(what.last() < Some(&(room / 2)), "{what:?}");
        // From the middle, the right of even columns.
        let half = room / 2;
        assert!(
            licence
                .first()
                .is_some_and(|x| (half..half + 16).contains(x)),
            "{licence:?}"
        );
    }

    #[test]
    fn about_has_its_credits_in_a_box_where_the_box_has_room_for_four_lines() {
        // Lines of 20, the room between what is still and the box 16, and
        // as much under the box, and the box with no padding above or
        // below: this computer 200 tall leaves the box four lines in 312,
        // and three and a bit in 311.
        let theme = Theme::default();
        assert_eq!(about_row(&theme), 20);
        assert_eq!(about_box_extra(&theme), 32);
        assert!(about_boxes(&theme, 312, (200, 1000)));
        assert!(!about_boxes(&theme, 311, (200, 1000)));
        // Credits shorter than four lines need only their own room.
        assert!(about_boxes(&theme, 282, (200, 50)));
        assert!(!about_boxes(&theme, 281, (200, 50)));
        // With text twice the size, four lines need twice the room.
        let twice = Theme::parse("dialog.about { font-size: 22pt }").unwrap();
        let row = about_row(&twice);
        assert!(row >= 36, "{row}");
        assert!(!about_boxes(&twice, 312, (200, 1000)));
        assert!(about_boxes(&twice, 232 + 4 * row, (200, 1000)));
        assert!(!about_boxes(&twice, 231 + 4 * row, (200, 1000)));
    }

    #[test]
    fn copy_is_small_at_the_right_of_the_heading_of_what_it_copies() {
        let theme = Theme::default();
        let words = english();
        let mut text = Text::new();
        // Small: a line of 9pt, 15, in its padding of 2 over and under.
        let copy = about_copy_size(&mut text, &theme, ("Copy", "Copied"));
        assert_eq!(copy.1, 15 + 4);
        let system = omorfos_core::System {
            things: vec![omorfos_core::Thing::of("Processor", vec!["x".to_owned()])],
        };
        let room = 400;
        let looks = (room, copy, Scale::ONE);
        let (list, place, _) = about_list((&mut text, &words), &theme, (&system, &[]), looks);
        // At the right, on the heading's line, in the middle of it, the line
        // grown to it: 19 where the words are 15.
        let first = Row::section(&theme, String::new(), true);
        let (x, y, wide, high) = place;
        assert_eq!(
            (x + wide.cast_signed(), wide, high),
            (room.cast_signed(), copy.0, copy.1)
        );
        assert_eq!(y, first.inside.0.cast_signed());
        // Nothing of the list drawn where it goes: it is drawn apart.
        let ground = canvas_ground(&list);
        let under = (
            y.unsigned_abs()..y.unsigned_abs() + high,
            x.unsigned_abs()..room,
        );
        assert_eq!(inked_rows(&list, ground, under), 0);
        // Made taller, the heading's line grows to it, and the list under
        // it moves down by as much.
        let (tall, _, _) = about_list(
            (&mut text, &words),
            &theme,
            (&system, &[]),
            (room, (copy.0, 60), Scale::ONE),
        );
        let (short, _, _) = about_list(
            (&mut text, &words),
            &theme,
            (&system, &[]),
            (room, (copy.0, 0), Scale::ONE),
        );
        assert_eq!(tall.height() - short.height(), 60 - first.inside.1);
    }

    #[test]
    fn a_long_heading_stops_short_of_copy_at_its_right() {
        let theme = Theme::parse("dialog.about > heading.section { font-size: 22pt }").unwrap();
        let words = Words::in_languages(&omorfos_i18n::COMPOSITOR, &[]);
        let mut text = Text::new();
        let system = omorfos_core::System { things: Vec::new() };
        let room = 120;
        let copy = (50, 19);
        let looks = (room, copy, Scale::ONE);
        let (list, (x, ..), _) = about_list((&mut text, &words), &theme, (&system, &[]), looks);
        // "This computer", at 22pt wider than all the room, is cut before
        // Copy's place and the room beside it.
        let ground = canvas_ground(&list);
        let row = Row::section(&theme, String::new(), true);
        let band = (0..row.tall, 0..room);
        assert!(inked_rows(&list, ground, band) > 0, "the heading is drawn");
        let kept = x.unsigned_abs() - ABOUT_GAP..room;
        assert_eq!(inked_rows(&list, ground, (0..row.tall, kept)), 0);
    }

    #[test]
    fn abouts_list_and_the_keys_are_drawn_whole_at_a_size_that_needs_more_room() {
        let large = large_cards();
        let words = english();
        let mut text = Text::new();
        let row = about_row(&large);
        let detail = large.font(Part::AboutDetail, States::NONE);
        // What the computer is, and a credit with whose it is under it.
        let system = omorfos_core::System {
            things: vec![omorfos_core::Thing::of("Processor", vec![TALL.to_owned()])],
        };
        let credits = [omorfos_core::Credits {
            heading: "Built in".to_owned(),
            credits: vec![omorfos_core::Credit {
                what: TALL.to_owned(),
                by: TALL.to_owned(),
                licence: "MIT".to_owned(),
            }],
        }];
        let room = 1200;
        let (list, _, _) = about_list(
            (&mut text, &words),
            &large,
            (&system, &credits),
            (room, (0, 0), Scale::ONE),
        );
        let ground = canvas_ground(&list);
        let band = |from: u32, tall: u32| (from..from + tall, 0..room);
        // Its heading, the processor, in a row of its own with a line over
        // it, then the heading of the credits with its margin above it, the
        // credit, and whose it is.
        let first = Row::section(&large, String::new(), true).tall;
        let later = Row::section(&large, String::new(), false).tall;
        let value = large.font(Part::AboutValue, States::NONE);
        let thing = large.tall(Part::AboutItem, States::NONE, row.max(value.line()));
        let processor = inked_rows(&list, ground, band(first + 1, thing - 1));
        assert!(processor + 2 >= rows_alone(TALL, value), "{processor}");
        let whose = first + thing + later + row;
        assert!(inked_rows(&list, ground, band(whose, row)) + 2 >= rows_alone(TALL, detail));

        // A key drawn as a key: its words whole in its box, and its sign
        // in the middle of its box, however tall the box is.
        let naming = bridge::KeyWords::new(KeyNames::Signs, &words);
        let groups = [(
            omorfos_config::matter::Group::Programs,
            vec![("Super+J".to_owned(), "keys-terminal")],
        )];
        let mut icons = WindowIcons::default();
        let (keys, _) = keys_list(
            (&mut text, &words, &mut icons),
            &large,
            (&groups, &naming),
            (room, Scale::ONE),
        );
        let key = large.style(Part::AboutKey, States::NONE);
        let key_font = large.font(Part::AboutKey, States::NONE);
        let high = cap_tall(&key, key_font);
        // At the right of a row with a line over it (ADR 123).
        let tall = large.tall(Part::AboutItem, States::NONE, keys_row(&large));
        let down = first + (tall - high) / 2;
        let inner = down + key.inset().top..down + high - key.inset().bottom;
        let ground = argb_of(key.background);
        let caps = bridge::written_caps("Super+J", &naming);
        let left = room - caps_width(&mut text, &caps, (&key, key_font));
        // Each key no narrower than it is tall, what is on it in its middle.
        let square = omorfos_ui::key::width(&key, KEYCAP, high);
        let boxed = |from: u32, inside: u32| {
            let area = (from.cast_signed(), 0, square, high);
            let (x, ..) = omorfos_ui::key::inside(area, &key, inside);
            x.unsigned_abs()
        };
        let at = boxed(left, KEYCAP);
        let sign = at..at + KEYCAP;
        // Its box is there, in its padding left of its sign.
        let middle = inner.start.midpoint(inner.end);
        assert_eq!(
            keys.at(sign.start - 1, middle),
            ground,
            "a key at the right"
        );
        let inked: Vec<u32> = inner
            .clone()
            .filter(|&y| sign.clone().any(|x| keys.at(x, y) != ground))
            .collect();
        let (highest, lowest) = (inked[0], inked[inked.len() - 1]);
        let middle = inner.start.midpoint(inner.end);
        assert!(
            highest.midpoint(lowest).abs_diff(middle) <= 2,
            "{highest}..{lowest} round {middle}"
        );
        // Inside the box of J alone, as wide as its words.
        let j = text.measure("J", key_font);
        let from = boxed(left + square + KEYS_BETWEEN, j);
        let letter = (inner, from..from + j);
        assert!(inked_rows(&keys, ground, letter) + 2 >= rows_alone("J", key_font));
    }

    /// The colour of what nothing is drawn on in `canvas`: its last pixel.
    fn canvas_ground(canvas: &Canvas) -> u32 {
        canvas.at(canvas.width() - 1, canvas.height() - 1)
    }

    /// `color` as a canvas holds it: alpha first, each channel shared by it.
    fn argb_of(color: Color) -> u32 {
        let share = |channel: u8| {
            let shared = (u16::from(channel) * u16::from(color.alpha) + 127) / 255;
            u8::try_from(shared).unwrap()
        };
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        u32::from_be_bytes([color.alpha, red, green, blue])
    }

    #[test]
    fn about_and_the_keys_that_matter_grow_with_their_text_rather_than_cut_it() {
        // At the built-in theme's sizes, what they were.
        let theme = Theme::default();
        assert_eq!((about_row(&theme), keys_row(&theme)), (20, 26));
        let about = Head::About {
            mark: &[],
            version: "0.1.0",
        };
        // "About"'s head its mark of 56, the room of 8 under it, and its two
        // lines of 20 (ADR 123).
        assert_eq!(
            (about.tall(&theme), Head::Titled("Keys").tall(&theme)),
            (56 + 8 + 40, 20)
        );
        // At twice the size: a line of 36; a key a line of its words in a
        // box of a hairline over and under, and the room to the next row's;
        // "About"'s two lines under its mark taller with them.
        let large = Theme::parse(
            "dialog.about, dialog.about > heading, dialog.about > detail,\n\
             dialog.about > kbd { font-size: 22pt }",
        )
        .unwrap();
        // The version's pill takes the card's size too, as it is in the
        // card and given none of its own (ADR 110), and is a line with its
        // hairline over and under, the tallest of "About"'s lines, and so
        // of a titled card's head.
        assert_eq!(about_row(&large), 36 + 2);
        assert_eq!(keys_row(&large), 36 + 2 + CAPS_APART);
        assert_eq!(
            (about.tall(&large), Head::Titled("Keys").tall(&large)),
            (56 + 8 + 2 * 38, 38)
        );
        // The keys alone larger: their rows grow, the rest stay.
        let keys = Theme::parse("dialog.about > kbd { font-size: 22pt }").unwrap();
        assert_eq!((about_row(&keys), keys_row(&keys)), (20, 44));
    }

    #[test]
    fn without_its_mark_abouts_head_is_its_two_lines_at_the_top() {
        let theme = Theme::default();
        let head = Head::About {
            mark: &[],
            version: "0.1.0",
        };
        let named = head.without_mark();
        assert!(matches!(named, Head::Named("0.1.0")));
        assert!(matches!(named.without_mark(), Head::Named("0.1.0")));
        assert!(matches!(
            Head::Titled("Keys").without_mark(),
            Head::Titled("Keys")
        ));
        assert_eq!(named.tall(&theme), 2 * about_row(&theme));
        // Its name on its first line, at the top, where the mark would be.
        let (canvas, ..) = about(
            (&mut Text::new(), &english()),
            (&theme, KeyNames::Signs),
            &named,
            (480, (0, 0), Scale::ONE),
        );
        let style = theme.style(Part::About, States::NONE);
        let (left, top) = (style.inset().left, style.inset().top);
        let ground = canvas.at(left, top);
        let row = about_row(&theme);
        let first = (top..top + row, left..480 - style.inset().right);
        assert!(
            inked_rows(&canvas, ground, first) > 5,
            "the name at the top"
        );
    }

    #[test]
    fn the_version_on_about_is_in_a_pill_of_its_own_beside_the_name() {
        // The name red, the version green on a pill of blue padded by 8.
        let theme = Theme::parse(
            "dialog.about > heading { color: #ff0000 }\n\
             dialog.about > version { color: #00ff00; background: #0000ff;\n\
             padding: 0 8px; border: none; border-radius: 0 }",
        )
        .unwrap();
        let style = theme.style(Part::About, States::NONE);
        let (left, top) = (style.inset().left, style.inset().top);
        let row = about_row(&theme);
        let head = Head::Named("0.1.0");
        let (canvas, ..) = about(
            (&mut Text::new(), &english()),
            (&theme, KeyNames::Signs),
            &head,
            (480, (0, 0), Scale::ONE),
        );
        let spread = |color: u32| {
            let column = |x| (top..top + row).any(|y| canvas.at(x, y) == color);
            let xs: Vec<u32> = (left..480).filter(|&x| column(x)).collect();
            (xs[0], xs[xs.len() - 1])
        };
        let (name, pill, version) = (
            spread(0xffff_0000),
            spread(0xff00_00ff),
            spread(0xff00_ff00),
        );
        // After the name, and round the version, wider by its padding.
        assert!(name.1 < pill.0, "{name:?} before {pill:?}");
        assert!(
            pill.0 + 8 <= version.0 && version.1 + 8 <= pill.1,
            "{version:?} in {pill:?}"
        );
        // As tall as the line, blue from its top to its foot.
        let x = pill.0 + 2;
        assert!((top..top + row).all(|y| canvas.at(x, y) == 0xff00_00ff));
    }

    #[test]
    fn the_version_written_larger_makes_its_pill_and_its_line_taller_rather_than_cut() {
        let theme = Theme::parse("dialog.about > version { font-size: 40pt; background: #0000ff }")
            .unwrap();
        let line = theme.font(Part::AboutVersion, States::NONE).line();
        let row = about_row(&theme);
        assert!(row >= line, "{row} for {line}");
        let style = theme.style(Part::About, States::NONE);
        let top = style.inset().top;
        let (canvas, ..) = about(
            (&mut Text::new(), &english()),
            (&theme, KeyNames::Signs),
            &Head::Named("0.1.0"),
            (640, (0, 0), Scale::ONE),
        );
        let blue = |y: u32| (0..640).any(|x| canvas.at(x, y) == 0xff00_00ff);
        let tall = (top..canvas.height()).filter(|&y| blue(y)).count();
        assert!(tall >= usize::try_from(line).unwrap(), "{tall} for {line}");
    }

    #[test]
    fn the_heads_of_about_and_of_the_keys_are_in_the_middle_across() {
        // The heading and what is said under it each in a colour of its own.
        let theme = Theme::parse(
            "dialog.about > heading { color: #ff0000 }\n\
             dialog.about > detail, dialog.about > version { color: #00ff00 }",
        )
        .unwrap();
        let (red, green) = (0xffff_0000, 0xff00_ff00);
        let style = theme.style(Part::About, States::NONE);
        let (left, top) = (style.inset().left, style.inset().top);
        let width = 480;
        let middle = left + (width - style.inset().across()) / 2;
        let row = about_row(&theme);
        let mut text = Text::new();
        let words = english();
        // Where on the rows from `from` what `inked` takes is, as far as it
        // goes, inside the card's border and padding.
        let inside = left..width - style.inset().right;
        let spread = |canvas: &Canvas, from: u32, inked: &dyn Fn(u32) -> bool| {
            let column = |x| (from..from + row).any(|y| inked(canvas.at(x, y)));
            let xs: Vec<u32> = inside.clone().filter(|&x| column(x)).collect();
            (xs[0], xs[xs.len() - 1])
        };
        // A mark of solid blue.
        let blue = [0, 0, 0xff, 0xff].repeat((ABOUT_MARK * ABOUT_MARK).try_into().unwrap());
        let mark = Image::new(ABOUT_MARK, ABOUT_MARK, blue).unwrap();
        let head = Head::About {
            mark: std::slice::from_ref(&mark),
            version: "0.1.0",
        };
        let (canvas, ..) = about(
            (&mut text, &words),
            (&theme, KeyNames::Signs),
            &head,
            (width, (0, 0), Scale::ONE),
        );
        let ground = canvas.at(left, top);
        let any = |pixel| pixel != ground;
        // The mark at the top, in the middle, as wide as it is.
        let drawn = spread(&canvas, top, &any);
        assert_eq!(drawn.1 + 1 - drawn.0, ABOUT_MARK);
        let drawn = drawn.0.midpoint(drawn.1);
        assert!(drawn.abs_diff(middle) <= 1, "{drawn} round {middle}");
        // Under the mark the name, and the version beside it after it; the
        // two together in the middle.
        let under = top + ABOUT_MARK + UNDER_MARK;
        let name = spread(&canvas, under, &|pixel| pixel == red);
        let version = spread(&canvas, under, &|pixel| pixel == green);
        assert!(name.1 < version.0, "{name:?} before {version:?}");
        let pair = spread(&canvas, under, &any);
        let pair = pair.0.midpoint(pair.1);
        assert!(pair.abs_diff(middle) <= 4, "{pair} round {middle}");
        // Under them the licence, in the middle too.
        let licence = spread(&canvas, under + row, &any);
        let licence = licence.0.midpoint(licence.1);
        assert!(licence.abs_diff(middle) <= 4, "{licence} round {middle}");
        // The heading of the keys that matter, alone, in the middle.
        let titled = Head::Titled("The keys that matter");
        let (canvas, ..) = about(
            (&mut text, &words),
            (&theme, KeyNames::Signs),
            &titled,
            (width, (0, 0), Scale::ONE),
        );
        let heading = spread(&canvas, top, &any);
        let heading = heading.0.midpoint(heading.1);
        assert!(heading.abs_diff(middle) <= 4, "{heading} round {middle}");
    }

    #[test]
    fn copy_is_as_tall_as_its_words_in_whichever_state_they_are_largest() {
        let mut text = Text::new();
        // And Copy is as tall as its own words, made large alone.
        let copy = Theme::parse("dialog.about > button { font-size: 22pt }").unwrap();
        let padding = copy.style(Part::AboutButton, States::NONE).inset().down();
        let (_, high) = about_copy_size(&mut text, &copy, ("Copy", "Copied"));
        assert_eq!(high, 36 + padding);
        // Written larger only under the pointer, or once it has copied: as
        // large as it is then, laid out once for all its states.
        let (normal_wide, _) = about_copy_size(&mut text, &Theme::default(), ("Copy", "Copied"));
        for rule in [
            "dialog.about > button:hover { font-size: 22pt }",
            "dialog.about > button:state(copied) { font-size: 22pt }",
        ] {
            let theme = Theme::parse(rule).unwrap();
            let (wide, high) = about_copy_size(&mut text, &theme, ("Copy", "Copied"));
            assert_eq!(high, 36 + padding, "{rule}");
            assert!(wide > normal_wide, "{rule}");
        }
    }
}
