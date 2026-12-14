//! A menu drawn in a program's own window, as the task manager's View
//! (ADR 138): a heading that says what its rows choose, and rows, each a
//! sign before its words and, where what it says is chosen or on, a tick
//! at its end, with a line between groups. It is drawn as the theme's
//! `menu` is, the compositor's menus' parts, so that a menu of a program
//! is the menu of a titlebar (DESIGN.md, "The same everywhere"); its
//! signs are its caller's to draw, where [`paint`] says, as the crate of
//! the signs is built on this one.
//!
//! What is chosen or on is told by more than the tick: its sign is in the
//! accent, as a menu's sign is while what its row turns on is on. The row
//! the pointer is on is raised, and the one the keyboard is on is the
//! accent, as in every menu; Up and Down walk the keyboard along the rows,
//! Home and End to the ends, and Enter or Space choose the row it is on; a
//! press chooses as it is let go, which its caller sees to (ADR 113), as
//! it does Escape and a press elsewhere, which close it.
//!
//! A row that takes nothing for now, `:disabled`, as the task manager's
//! Grid where two graphs cannot stand side by side, is drawn dim, its sign
//! too, and never lit: the arrows pass over it, the pointer is on no row
//! over it, so that a press there chooses nothing. It says why after its
//! words, dim too, so that it is not told by its colour alone, and a
//! screen reader is told it takes nothing, and why (DESIGN.md, "Focus").
//!
//! It is drawn in the window's own picture, over the window's glass, which
//! it cannot blur again: so it is solid, as glass is where it cannot be
//! blurred (DESIGN.md, "Glass"). What a screen reader is to be told is a plain
//! value, [`told`], until how it is told is decided (ADR 138).

use omorfos_config::{Color, Part, State, States, Theme};

use crate::{Area, Canvas, Pointing, Text, inset};

/// The shape the pointer takes over a menu: the arrow (DESIGN.md, "The
/// pointer").
pub const POINTING: Pointing = Pointing::Arrow;

/// How large a sign is, and the tick, in units of layout (DESIGN.md,
/// "Icons").
pub const SIGN: u32 = 16;

/// How tall the room of a line between groups of rows is; the line is a
/// hair in its middle.
const LINE: u32 = 9;

/// A row of a menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Entry<'a> {
    /// What it says.
    pub label: &'a str,
    /// Whether what it says is chosen, or on: its sign in the accent, and a
    /// tick at its end.
    pub on: bool,
    /// Whether a line stands before it, between it and the group above.
    pub apart: bool,
    /// Why it takes nothing for now, in words, where it takes nothing:
    /// drawn dim, never lit, and its why after its words.
    pub disabled: Option<&'a str>,
}

/// What a menu shows: its heading and its rows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Model<'a> {
    /// What its rows choose, as "View".
    pub heading: &'a str,
    /// Its rows, from the top.
    pub entries: &'a [Entry<'a>],
}

/// Where everything of a menu is, from its own top left corner, and how
/// large it is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Laid {
    /// How large it is.
    pub size: (u32, u32),
    /// Its heading.
    pub heading: Area,
    /// Each row, in the order of its entries.
    pub rows: Vec<Area>,
    /// Whether each row takes nothing for now, in the same order.
    pub disabled: Vec<bool>,
    /// Each line between groups.
    pub lines: Vec<Area>,
}

/// Lays out the menu `model` says: its heading at its top, then its rows,
/// as tall as the theme's `menu > item`, a line's room before each that is
/// apart; as wide as the widest of its words in the state they are widest
/// in, with room for a sign before each row's words and a tick after, as
/// far from them as the row's start is from its sign.
#[must_use]
pub fn lay_out(text: &mut Text, theme: &Theme, model: &Model<'_>) -> Laid {
    let menu = theme.style(Part::Menu, States::NONE);
    let edges = menu.border.widths();
    let heading = theme.style(Part::MenuHeading, States::NONE);
    let heading_font = theme.font(Part::MenuHeading, States::NONE);
    let heading_wide = text
        .measure(model.heading, heading_font)
        .saturating_add(heading.inset().across());
    let tall = theme.most(|states| theme.style(Part::MenuItem, states).height);
    let widest = model.entries.iter().map(|entry| {
        theme.most(|states| {
            let style = theme.style(Part::MenuItem, states);
            let font = theme.font(Part::MenuItem, states);
            let room = style.inset();
            // The sign as far from the start as from the words, and the
            // tick as far from them as from the end; and why it takes
            // nothing, as far after its words.
            let why = entry
                .disabled
                .map_or(0, |why| room.left.saturating_add(text.measure(why, font)));
            text.measure(entry.label, font)
                .saturating_add(why)
                .saturating_add(room.across() + 2 * (SIGN + room.left))
        })
    });
    let inner = widest.fold(heading_wide, u32::max);
    let width = menu.fit(inner.saturating_add(edges.left + edges.right));
    let across = width.saturating_sub(edges.left + edges.right);
    let left = edges.left.cast_signed();
    let mut down = edges.top.saturating_add(menu.padding.top);
    let headed = (left, down.cast_signed(), across, heading.height);
    down = down.saturating_add(heading.height);
    let (mut rows, mut lines) = (Vec::new(), Vec::new());
    for entry in model.entries {
        if entry.apart {
            lines.push((left, down.cast_signed(), across, LINE));
            down = down.saturating_add(LINE);
        }
        rows.push((left, down.cast_signed(), across, tall));
        down = down.saturating_add(tall);
    }
    let height = down.saturating_add(menu.padding.bottom + edges.bottom);
    Laid {
        size: (width, height),
        heading: headed,
        rows,
        disabled: model
            .entries
            .iter()
            .map(|entry| entry.disabled.is_some())
            .collect(),
        lines,
    }
}

/// A key a menu answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The arrow up.
    Up,
    /// The arrow down.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Enter or Space, which choose.
    Choose,
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// The menu took it, whether or not anything moved.
    Taken,
    /// It chose the row at this place among them.
    Chose(usize),
}

/// What a menu is showing, which its caller keeps while it is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewing {
    /// The row lit, by the keyboard or the pointer, by its place.
    pub lit: Option<usize>,
    /// Whether the keyboard lit it, so that it is the accent; the pointer's
    /// is only raised.
    pub keyed: bool,
    /// The row the pointer's button is held on, chosen as it is let go
    /// there (ADR 113).
    pub pressed: Option<usize>,
}

impl Viewing {
    /// A menu opened from the keyboard, the keyboard on the row at `place`,
    /// as the one chosen.
    #[must_use]
    pub const fn keyed_on(place: usize) -> Self {
        Self {
            lit: Some(place),
            keyed: true,
            pressed: None,
        }
    }

    /// Answers `key` in a menu of `entries`: Up and Down move the keyboard
    /// to the row before or after, no further than the ends, Home and End
    /// to the ends, from the first where none is lit; Enter or Space choose
    /// the row it is on, where one is. A row that takes nothing is passed
    /// over, and chosen by nothing; where none takes anything, none is lit.
    pub fn key(&mut self, key: Key, entries: &[Entry<'_>]) -> Keyed {
        let takes = |place: &usize| {
            entries
                .get(*place)
                .is_some_and(|entry| entry.disabled.is_none())
        };
        let count = entries.len();
        let first = (0..count).find(takes);
        let last = (0..count).rev().find(takes);
        let at = self.lit.filter(|lit| *lit < count);
        self.keyed = true;
        // From a row that takes nothing, as one opened on, on to the
        // nearest end that takes a key.
        let stay = |at: usize| Some(at).filter(takes);
        self.lit = match (key, at) {
            (Key::Choose, Some(at)) if takes(&at) => return Keyed::Chose(at),
            (Key::Up, Some(at)) => (0..at).rev().find(takes).or_else(|| stay(at)).or(first),
            (Key::Down, Some(at)) => (at + 1..count).find(takes).or_else(|| stay(at)).or(last),
            (Key::End, _) => last,
            (Key::Choose, Some(at)) => Some(at),
            (Key::Home | Key::Up | Key::Down | Key::Choose, _) => first,
        };
        Keyed::Taken
    }

    /// Takes in that the pointer is on the row at `place`, or none: it is
    /// lit, raised, the keyboard's no longer.
    pub const fn point(&mut self, place: Option<usize>) {
        self.lit = place;
        self.keyed = false;
    }
}

/// The row of a menu laid out as `laid` that the point `(x, y)`, from its
/// top left corner, is on, by its place; none on its heading, a line, a row
/// that takes nothing for now, or off it.
#[must_use]
pub fn hit(laid: &Laid, (x, y): (i32, i32)) -> Option<usize> {
    let within = |at: i32, from: i32, length: u32| {
        i64::from(at) >= i64::from(from) && i64::from(at) < i64::from(from) + i64::from(length)
    };
    laid.rows
        .iter()
        .position(|&(left, top, wide, tall)| within(x, left, wide) && within(y, top, tall))
        .filter(|place| !laid.disabled.get(*place).copied().unwrap_or(false))
}

/// The states the row at `place`, `disabled` or not, is in, as `viewing`
/// says: one that takes nothing is never lit nor pressed.
fn row_states(place: usize, disabled: bool, viewing: &Viewing) -> States {
    let lit = viewing.lit == Some(place) && !disabled;
    States::NONE
        .when(State::Focused, lit && viewing.keyed)
        .when(State::Hovered, lit && !viewing.keyed)
        .when(State::Pressed, viewing.pressed == Some(place) && !disabled)
        .when(State::Disabled, disabled)
}

/// Where a row's sign is to be drawn, and its tick, if it has one, and in
/// what colour: its sign's in its state, the accent while it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Signs {
    /// Where its sign goes.
    pub sign: Area,
    /// Where its tick goes, where what it says is chosen or on.
    pub tick: Option<Area>,
    /// What colour both are.
    pub color: Color,
}

/// Paints the menu `model` says, laid out as `laid`, on `canvas` with its
/// top left corner at `at`, as `viewing` says: its box, solid, its heading,
/// each row's ground in its state and its words, and each line; and says
/// where each row's sign and tick go, for its caller to draw.
pub fn paint(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    (viewing, (x, y)): (&Viewing, (i32, i32)),
) -> Vec<Signs> {
    let moved = |(left, top, wide, tall): Area| (left + x, top + y, wide, tall);
    let mut menu = theme.style(Part::Menu, States::NONE);
    // Solid: nothing is see-through that is not blurred.
    menu.background.alpha = u8::MAX;
    let whole = (x, y, laid.size.0, laid.size.1);
    canvas.draw_box(whole, &menu);
    let edges = menu.border.widths();
    let thickest = [edges.right, edges.bottom, edges.left]
        .into_iter()
        .fold(edges.top, u32::max);
    let within = (inset(whole, edges), menu.radius.saturating_sub(thickest));
    let heading = theme.style(Part::MenuHeading, States::NONE);
    let font = theme.font(Part::MenuHeading, States::NONE);
    let area = inset(moved(laid.heading), heading.inset());
    text.draw(canvas, model.heading, area, heading.color, font);
    let line = theme.style(Part::MenuSeparator, States::NONE).color;
    for each in &laid.lines {
        let (left, top, wide, tall) = moved(*each);
        let plain = theme.style(Part::MenuItem, States::NONE).inset();
        let from = left.saturating_add_unsigned(plain.left);
        let middle = top.saturating_add_unsigned(tall / 2);
        canvas.fill((from, middle, wide.saturating_sub(plain.left * 2), 1), line);
    }
    let rows = model.entries.iter().zip(&laid.rows).enumerate();
    rows.map(|(place, (entry, row))| {
        let states = row_states(place, entry.disabled.is_some(), viewing);
        let style = theme.style(Part::MenuItem, states);
        let font = theme.font(Part::MenuItem, states);
        canvas.draw_box_within(moved(*row), &style, within);
        let (left, top, room, tall) = inset(moved(*row), style.inset());
        let down = top.saturating_add_unsigned(tall.saturating_sub(SIGN) / 2);
        let sign = (left, down, SIGN, SIGN);
        let gap = style.inset().left;
        let words = left.saturating_add_unsigned(SIGN + gap);
        let tick_left = left.saturating_add_unsigned(room.saturating_sub(SIGN));
        let room = room.saturating_sub(2 * (SIGN + gap));
        text.draw(
            canvas,
            entry.label,
            (words, top, room, tall),
            style.color,
            font,
        );
        // Why it takes nothing, after its words, in their colour.
        if let Some(why) = entry.disabled {
            let said = text.measure(entry.label, font).saturating_add(gap);
            let from = words.saturating_add_unsigned(said);
            let room = room.saturating_sub(said);
            text.draw(canvas, why, (from, top, room, tall), style.color, font);
        }
        let marked = states.when(State::Active, entry.on);
        Signs {
            sign,
            tick: entry.on.then_some((tick_left, down, SIGN, SIGN)),
            color: theme.style(Part::MenuSign, marked).color,
        }
    })
    .collect()
}

/// What a screen reader is to be told of a menu (ADR 138): that it is a
/// menu, what it is of, each row, by its words, whether it is chosen or on
/// and whether it takes nothing for now, and why, and the row the keyboard
/// is on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<'a> {
    /// What it is, as AT-SPI names it.
    pub role: &'static str,
    /// What it is of.
    pub heading: &'a str,
    /// Each row, by its words, whether it is chosen or on, and whether it
    /// takes nothing for now, and why.
    pub entries: Vec<Entry<'a>>,
    /// The row the keyboard is on, where it lit one.
    pub keyboard: Option<&'a str>,
}

/// What a screen reader is to be told of the menu `model` says, as
/// `viewing` says.
#[must_use]
pub fn told<'a>(model: &Model<'a>, viewing: &Viewing) -> Told<'a> {
    let keyed = viewing.lit.filter(|_| viewing.keyed);
    Told {
        role: "menu",
        heading: model.heading,
        entries: model.entries.to_vec(),
        keyboard: keyed.and_then(|place| model.entries.get(place).map(|entry| entry.label)),
    }
}

#[cfg(test)]
mod tests;
