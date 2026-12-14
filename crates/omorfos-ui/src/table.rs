//! A table: rows of cells under the headings of their columns, one row
//! chosen, sorted by whichever column the caller sorts by (ADR 138). It is
//! laid out, pointed at and painted here, as a box that asks is, with no
//! Wayland in it: its caller keeps a [`Viewing`], hands it the keys and
//! the wheel, asks [`hit`] what the pointer is on, and paints what that
//! comes to.
//!
//! The theme's `table`, `table > heading`, `table > row` and
//! `table > scrollbar` say how it looks. Its words are its caller's, in
//! the caller's language. A column of figures stands at the right of its
//! cells in the theme's `--font-monospace`, and a figure is drawn whole or
//! not at all, as a number cut from its unit says another number; words
//! are cut short with an ellipsis. Where the table is too narrow for every
//! column, the order its caller gives says which are left out first.
//!
//! Only the rows in sight are painted, however many there are. It scrolls
//! by whole rows, so that no row is cut at its top under the headings, and
//! nothing of it moves by itself: with motion reduced there is nothing to
//! reduce. What a screen reader is to be told is a plain value, [`told`],
//! until how it is told is decided (ADR 138).

use std::cmp::Reverse;
use std::hash::BuildHasher;
use std::ops::Range;

use omorfos_config::{Color, Edges, Part, State, States, Theme};

use crate::scrolling::{self, Shades};
use crate::{Area, Canvas, Scale, Text, inset};

/// The shape the pointer takes over a table, its rows and its headings:
/// the arrow, as over a button (DESIGN.md, "The pointer").
pub const POINTING: crate::Pointing = crate::Pointing::Arrow;

/// How large the sign of which way a column is sorted is, square, in units
/// of layout: as large as a sign is shown (DESIGN.md).
const SIGN: u32 = 16;
/// The room between a heading's words and its sign, and between what a
/// cell says and the word that its row has ended.
const GAP: u32 = 4;
/// How thick the lines of the sign are, as a sign's are at its size.
const STROKE: f64 = 1.5;

/// What a column holds, which says how its cells are written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Holds {
    /// Words, from the left, cut short with an ellipsis where they do not
    /// fit.
    Words,
    /// Figures, at the right, in the theme's monospaced font, so that they
    /// stand in columns; one that does not fit whole is not drawn.
    Figures,
}

/// A column of a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Column<'a> {
    /// What its heading says.
    pub heading: &'a str,
    /// What it holds.
    pub holds: Holds,
    /// The least it is wide, in units of layout, its padding in it: a
    /// column of words is given more where there is more, as its least is
    /// of all theirs.
    pub least: u32,
    /// When it is left out, where the table is too narrow for the least of
    /// every column: the lowest first, and of two alike the later; never,
    /// for none.
    pub dropped: Option<u8>,
}

/// A row of a table.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    /// What it says in each column, in their order.
    pub cells: Vec<String>,
    /// Whether what it is of has ended, as a process that has: it is drawn
    /// dim, and says so in the table's word for it.
    pub ended: bool,
}

/// Which way the rows are sorted by a column.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Order {
    /// The least first, or the first by the alphabet.
    Ascending,
    /// The most first.
    Descending,
}

/// What a table shows: its columns and its rows, which its caller has
/// sorted, and what it says of a row ended and of no rows at all.
#[derive(Debug, Clone, Copy)]
pub struct Model<'a> {
    /// Its columns, in order.
    pub columns: &'a [Column<'a>],
    /// Its rows, in the order they are shown.
    pub rows: &'a [Row],
    /// The column the rows are sorted by, by its place among the columns,
    /// and which way.
    pub sorted: Option<(usize, Order)>,
    /// What a row whose process has ended says of it, as "ended".
    pub ended: &'a str,
    /// What the table says where it has no rows, as "Nothing matches".
    pub nothing: &'a str,
}

/// Where a column shown stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    /// Which column it is, by its place among the model's.
    pub column: usize,
    /// What it holds.
    pub holds: Holds,
    /// Where it begins, from the table's left.
    pub left: i32,
    /// How wide it is, its padding in it: no further than the table goes.
    pub width: u32,
}

/// Where everything of a table is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Laid {
    /// How large it is.
    pub size: (u32, u32),
    /// How tall its headings are, along its top.
    pub heading: u32,
    /// How tall each row is.
    pub row: u32,
    /// The columns shown, left to right.
    pub columns: Vec<Placed>,
}

impl Laid {
    /// How tall the room for the rows is, under the headings.
    const fn room(&self) -> u32 {
        self.size.1.saturating_sub(self.heading)
    }

    /// How many whole rows are in sight: one at least, which may then be
    /// cut at its foot.
    fn fits(&self) -> usize {
        let whole = (self.room() / self.row.max(1)).max(1);
        usize::try_from(whole).unwrap_or(usize::MAX)
    }

    /// How many rows are in sight, the last perhaps in part.
    fn seen(&self) -> usize {
        usize::try_from(self.room().div_ceil(self.row.max(1))).unwrap_or(usize::MAX)
    }
}

/// Lays out a table `size` large of `columns`: its headings along its top
/// and its rows under them, each as tall as the theme says or as their
/// words, if those are taller; and the columns of their least, those the
/// caller says first left out while all of them are wider together than
/// the table, figures as wide as their least, and the words sharing what
/// is left as their least is of all theirs.
#[must_use]
pub fn lay_out(theme: &Theme, size: (u32, u32), columns: &[Column<'_>]) -> Laid {
    let tall = |part| theme.tallest(part, |states| theme.font(part, states).line());
    Laid {
        size,
        heading: tall(Part::TableHeader),
        row: tall(Part::TableRow),
        columns: placed(&kept(columns, size.0), size.0),
    }
}

/// How wide a column has to be for its heading, `heading`, to be drawn
/// whole, the sign of the order its rows are sorted in beside it, in
/// whichever state the heading is widest: as wide as its words, its padding
/// and the sign with the room before it. A caller that makes each column at
/// least as wide never has a heading cut, in any language (ADR 138).
#[must_use]
pub fn heading_needs(text: &mut Text, theme: &Theme, heading: &str) -> u32 {
    theme.most(|states| {
        let font = theme.font(Part::TableHeader, states);
        let padded = theme.style(Part::TableHeader, states).inset().across();
        text.measure(heading, font)
            .saturating_add(padded)
            .saturating_add(SIGN + GAP)
    })
}

/// How wide `columns` are together, at their least.
fn least(columns: &[(usize, Column<'_>)]) -> u32 {
    columns
        .iter()
        .fold(0, |sum, (_, column)| sum.saturating_add(column.least))
}

/// Which of `columns` are kept in a table `width` wide, each by its place
/// among them: all of them, or those left once the ones the caller says
/// first are left out until the rest fit, but never the last.
fn kept<'a>(columns: &[Column<'a>], width: u32) -> Vec<(usize, Column<'a>)> {
    let mut kept: Vec<(usize, Column<'a>)> = columns.iter().copied().enumerate().collect();
    while kept.len() > 1 && least(&kept) > width {
        // The lowest the caller says, and of those alike the later.
        let next = kept
            .iter()
            .enumerate()
            .filter_map(|(place, (_, column))| column.dropped.map(|order| (Reverse(order), place)));
        let Some((_, place)) = next.max() else {
            break;
        };
        kept.remove(place);
    }
    kept
}

/// Where each of the columns `kept` stands in a table `width` wide.
fn placed(kept: &[(usize, Column<'_>)], width: u32) -> Vec<Placed> {
    let of = |holds| {
        let these: Vec<(usize, Column<'_>)> = kept
            .iter()
            .copied()
            .filter(|(_, column)| column.holds == holds)
            .collect();
        least(&these)
    };
    let (figures, words) = (of(Holds::Figures), of(Holds::Words));
    let room = u64::from(width.saturating_sub(figures));
    let mut widths: Vec<u32> = kept
        .iter()
        .map(|(_, column)| match column.holds {
            Holds::Figures => column.least,
            Holds::Words => {
                let share = room * u64::from(column.least) / u64::from(words.max(1));
                u32::try_from(share).unwrap_or(u32::MAX)
            }
        })
        .collect();
    // What the shares leave over, to the first column of words, or to the
    // first column where none holds words.
    let given = widths
        .iter()
        .fold(0_u32, |sum, wide| sum.saturating_add(*wide));
    let over = width.saturating_sub(given);
    let first = kept
        .iter()
        .position(|(_, column)| column.holds == Holds::Words);
    if let Some(wide) = widths.get_mut(first.unwrap_or(0)) {
        *wide = wide.saturating_add(over);
    }
    let mut left = 0_u32;
    kept.iter()
        .zip(widths)
        .map(|((column, kind), wide)| {
            let at = left;
            left = left.saturating_add(wide);
            Placed {
                column: *column,
                holds: kind.holds,
                left: i32::try_from(at).unwrap_or(i32::MAX),
                width: wide.min(width.saturating_sub(at)),
            }
        })
        .collect()
}

/// Where the keyboard is in a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Keyboard {
    /// On the rows, the one chosen.
    #[default]
    Rows,
    /// On a column's heading, by its place among the columns.
    Heading(usize),
}

/// What of a table a point is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hit {
    /// A column's heading, by its place among the columns: a press on it
    /// asks for the rows to be sorted by it.
    Heading(usize),
    /// A row, by its place among the rows: a press on it chooses it.
    Row(usize),
}

/// A key a table answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The arrow up.
    Up,
    /// The arrow down.
    Down,
    /// Page Up.
    PageUp,
    /// Page Down.
    PageDown,
    /// Home.
    Home,
    /// End.
    End,
    /// The arrow left.
    Left,
    /// The arrow right.
    Right,
    /// Enter.
    Enter,
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// The table took it, whether or not anything moved.
    Taken,
    /// It asks for the rows to be sorted by a column, by its place among
    /// them, as Enter on its heading does: the caller sorts them.
    SortBy(usize),
    /// It is nothing to the table where the keyboard is: the caller's.
    Passed,
}

/// What a table is showing, which its caller keeps from one frame to the
/// next: the row chosen, how far down the rows are scrolled, where the
/// keyboard is, and what the pointer is on.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Viewing {
    /// The row chosen, by its place among the rows: none where that is
    /// past the last. The caller moves it as the rows it shows move.
    pub chosen: usize,
    /// The first row in sight, by its place among the rows.
    pub first: usize,
    /// Where the keyboard is in the table; on its headings, whatever this
    /// says, where it has no rows.
    pub keyboard: Keyboard,
    /// Whether the table has the keyboard, so that what it is on is
    /// ringed.
    pub focused: bool,
    /// What of the table the pointer is on, as [`hit`] says.
    pub pointer: Option<Hit>,
    /// What the wheel has turned that is not yet a whole row.
    wheeled: f64,
}

impl Viewing {
    /// Answers `key` in a table showing `model` laid out as `laid`: on the
    /// rows, the arrows, the pages, Home and End move the row chosen, kept
    /// in sight, and Up from the first goes to the headings; on the
    /// headings, Left, Right, Home and End move among them, Enter asks for
    /// the rows to be sorted by the one the keyboard is on, and Down goes
    /// back to the rows.
    pub fn key(&mut self, key: Key, model: &Model<'_>, laid: &Laid) -> Keyed {
        if matches!(self.keyboard, Keyboard::Heading(_)) || model.rows.is_empty() {
            let heading = heading_of(model, laid, self.wanted());
            return heading.map_or(Keyed::Passed, |heading| {
                self.key_on_heading(key, heading, model, laid)
            });
        }
        let last = model.rows.len().saturating_sub(1);
        let at = self.chosen.min(last);
        let page = laid.fits();
        self.chosen = match key {
            Key::Up if at == 0 => {
                let heading = heading_of(model, laid, None);
                self.keyboard = heading.map_or(self.keyboard, Keyboard::Heading);
                return Keyed::Taken;
            }
            Key::Up => at.saturating_sub(1),
            Key::Down => at.saturating_add(1).min(last),
            Key::PageUp => at.saturating_sub(page),
            Key::PageDown => at.saturating_add(page).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Left | Key::Right | Key::Enter => return Keyed::Passed,
        };
        self.keep_in_sight(laid);
        Keyed::Taken
    }

    /// Answers `key` with the keyboard on the heading of the column
    /// `heading`, which is shown.
    fn key_on_heading(
        &mut self,
        key: Key,
        heading: usize,
        model: &Model<'_>,
        laid: &Laid,
    ) -> Keyed {
        let columns = &laid.columns;
        let place = columns.iter().position(|placed| placed.column == heading);
        let (place, last) = (place.unwrap_or(0), columns.len().saturating_sub(1));
        let to = match key {
            Key::Enter => return Keyed::SortBy(heading),
            Key::Left => place.saturating_sub(1),
            Key::Right => place.saturating_add(1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Up | Key::PageUp => place,
            Key::Down | Key::PageDown => {
                if !model.rows.is_empty() {
                    self.keyboard = Keyboard::Rows;
                    self.keep_in_sight(laid);
                }
                return Keyed::Taken;
            }
        };
        let to = columns
            .get(to)
            .map(|placed| Keyboard::Heading(placed.column));
        self.keyboard = to.unwrap_or(self.keyboard);
        Keyed::Taken
    }

    /// Chooses the row `row`, or the last where there are fewer, as a
    /// press on it does, and puts the keyboard on the rows, with it in
    /// sight.
    pub fn choose(&mut self, row: usize, model: &Model<'_>, laid: &Laid) {
        self.chosen = row.min(model.rows.len().saturating_sub(1));
        self.keyboard = Keyboard::Rows;
        self.keep_in_sight(laid);
    }

    /// Scrolls the rows by as far as the wheel turned, `units` down, or up
    /// where less than nothing, in whole rows, what is left over kept for
    /// the next turn; no further than the first row at the top, nor the
    /// last whole at the foot. The row chosen stays chosen, out of sight.
    pub fn wheel(&mut self, units: f64, model: &Model<'_>, laid: &Laid) {
        let row = f64::from(laid.row.max(1));
        self.wheeled += units;
        let rows = (self.wheeled / row).floor();
        self.wheeled -= rows * row;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a number of rows, which saturates at the ends"
        )]
        let rows = rows as i64;
        let last = i64::try_from(last_first(model.rows.len(), laid)).unwrap_or(i64::MAX);
        let first = i64::try_from(self.first).unwrap_or(i64::MAX).min(last);
        let wanted = first.saturating_add(rows);
        let kept = wanted.clamp(0, last);
        // Turned past an end, nothing is kept over to turn back first.
        if kept != wanted {
            self.wheeled = 0.0;
        }
        self.first = usize::try_from(kept).unwrap_or(0);
    }

    /// Scrolls the rows as little as keeps the row chosen in sight, whole.
    fn keep_in_sight(&mut self, laid: &Laid) {
        let earliest = self.chosen.saturating_add(1).saturating_sub(laid.fits());
        self.first = self.first.max(earliest).min(self.chosen);
    }

    /// The column whose heading the keyboard was put on, if it was.
    const fn wanted(&self) -> Option<usize> {
        match self.keyboard {
            Keyboard::Heading(at) => Some(at),
            Keyboard::Rows => None,
        }
    }

    /// The column whose heading the keyboard is on, of those shown, where
    /// it is on the headings: as [`heading_of`] says.
    fn keyed_heading(&self, model: &Model<'_>, laid: &Laid) -> Option<usize> {
        let on = matches!(self.keyboard, Keyboard::Heading(_)) || model.rows.is_empty();
        on.then(|| heading_of(model, laid, self.wanted())).flatten()
    }
}

/// The column whose heading the keyboard is on, `wanted` being where it
/// was put: that, where it is shown; else the one sorted by, where that
/// is; else the first shown; none where none is.
fn heading_of(model: &Model<'_>, laid: &Laid, wanted: Option<usize>) -> Option<usize> {
    let shown = |at: &usize| laid.columns.iter().any(|placed| placed.column == *at);
    wanted
        .filter(shown)
        .or_else(|| model.sorted.map(|(at, _)| at).filter(shown))
        .or_else(|| laid.columns.first().map(|placed| placed.column))
}

/// The first row in sight at the most, with the last whole at the foot.
fn last_first(rows: usize, laid: &Laid) -> usize {
    rows.saturating_sub(laid.fits())
}

/// The rows of `model` in sight in `laid`, scrolled as `viewing` says: as
/// many as the room under the headings shows, the last perhaps in part,
/// and with the last row whole at the foot where it is scrolled as far as
/// it goes.
#[must_use]
pub fn shown(model: &Model<'_>, laid: &Laid, viewing: &Viewing) -> Range<usize> {
    let rows = model.rows.len();
    let first = viewing.first.min(last_first(rows, laid));
    first..first.saturating_add(laid.seen()).min(rows)
}

/// What of a table showing `model` laid out as `laid`, scrolled as
/// `viewing` says, the point `(x, y)` from its top left is on: a column's
/// heading or a row; nothing past the last row, or off the table.
#[must_use]
pub fn hit(
    (model, laid): (&Model<'_>, &Laid),
    viewing: &Viewing,
    (x, y): (i32, i32),
) -> Option<Hit> {
    let (width, height) = laid.size;
    let across = u32::try_from(x).ok().filter(|across| *across < width)?;
    let down = u32::try_from(y).ok().filter(|down| *down < height)?;
    if down < laid.heading {
        let on = laid.columns.iter().find(|placed| {
            let left = placed.left.unsigned_abs();
            (left..left.saturating_add(placed.width)).contains(&across)
        });
        return on.map(|placed| Hit::Heading(placed.column));
    }
    let place = (down - laid.heading) / laid.row.max(1);
    let place = usize::try_from(place).unwrap_or(usize::MAX);
    let row = shown(model, laid, viewing).start.saturating_add(place);
    (row < model.rows.len()).then_some(Hit::Row(row))
}

/// Paints a table showing `model` laid out as `laid`, as `viewing` says,
/// over `onto` at `at`, at its scale: its ground, the rows in sight, or
/// what it says where it has none, the headings over them, and the bar
/// that says where in the rows one is, where they are not all in sight,
/// with the shades `shades` keeps. Kept to what `onto` is kept to, if it
/// is (ADR 139). Says how many rows were painted: those in sight, as
/// [`shown`] says, and no others, however many there are.
pub fn paint(
    text: &mut Text,
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    (viewing, shades): (&Viewing, &mut Shades),
    (onto, at): (&mut Canvas, (i32, i32)),
) -> usize {
    let (width, height) = laid.size;
    let scale = onto.scale();
    onto.painting_at(at, (width, height), |canvas| {
        let table = theme.style(Part::Table, States::NONE);
        canvas.draw_box((0, 0, width, height), &table);
        let under = i32::try_from(laid.heading).unwrap_or(i32::MAX);
        if model.rows.is_empty() {
            let room = (0, under, width, laid.room());
            let font = theme.font(Part::Table, States::NONE);
            text.draw_centered(canvas, model.nothing, room, table.color, font);
        }
        let shown = shown(model, laid, viewing);
        let (mut top, mut rows) = (under, 0);
        let seen = model.rows.iter().enumerate().take(shown.end);
        for (at, row) in seen.skip(shown.start) {
            let drawn = (model, laid);
            paint_row(canvas, text, theme, drawn, viewing, (at, row, top));
            top = top.saturating_add_unsigned(laid.row);
            rows += 1;
        }
        paint_shades((canvas, shades), theme, (model, laid), shown.start, scale);

        paint_headings(canvas, text, theme, (model, laid), viewing);
        paint_bar(canvas, theme, (model, laid), shown.start);
        rows
    })
}

/// How each row in sight of a table showing `model`, laid out as `laid`,
/// scrolled as `viewing` says, is painted, from the first in sight down:
/// what it says, whether what it is of has ended, and its states, hashed
/// by `keys`; so that a row whose look did not change need not be painted
/// again (ADR 139).
pub fn looks<'a>(
    (model, laid): (&'a Model<'_>, &Laid),
    viewing: &'a Viewing,
    keys: &'a impl BuildHasher,
) -> impl Iterator<Item = u64> + 'a {
    let shown = shown(model, laid, viewing);
    let seen = model.rows.iter().enumerate().take(shown.end);
    seen.skip(shown.start).map(move |(at, row)| {
        keys.hash_one((&row.cells, row.ended, row_states(viewing, (at, row))))
    })
}

/// How far past its own band a row of a table may be painted, in units,
/// in whichever of its states it reaches furthest in: as far as its
/// outline is drawn out.
#[must_use]
pub fn row_reach(theme: &Theme) -> u32 {
    let each = [
        State::Hovered,
        State::Active,
        State::Focused,
        State::Disabled,
    ];
    (0..1_u8 << each.len())
        .map(|held| {
            let states = each
                .iter()
                .enumerate()
                .fold(States::NONE, |states, (at, state)| {
                    states.when(*state, held & (1 << at) != 0)
                });
            let style = theme.style(Part::TableRow, states);
            style.outline_offset.saturating_add(style.outline.width)
        })
        .max()
        .unwrap_or(0)
}

/// The states the `at`th row, `row`, is painted in, as `viewing` says.
fn row_states(viewing: &Viewing, (at, row): (usize, &Row)) -> States {
    let chosen = at == viewing.chosen;
    let keyed = chosen && viewing.focused && viewing.keyboard == Keyboard::Rows;
    States::NONE
        .when(State::Hovered, viewing.pointer == Some(Hit::Row(at)))
        .when(State::Active, chosen)
        .when(State::Focused, keyed)
        .when(State::Disabled, row.ended)
}

/// Paints `row`, the `at`th, from `top` down.
fn paint_row(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    viewing: &Viewing,
    (at, row, top): (usize, &Row, i32),
) {
    let states = row_states(viewing, (at, row));
    let style = theme.style(Part::TableRow, states);
    canvas.draw_box((0, top, laid.size.0, laid.row), &style);
    let words = theme.font(Part::TableRow, states);
    let figures = theme.monospace_font(Part::TableRow, states);
    let pad = theme.style(Part::TableHeader, States::NONE).inset();
    let sides = Edges {
        top: 0,
        bottom: 0,
        ..pad
    };
    // Its words, inside it, are not even measured where none of it can be
    // seen.
    let seen = canvas.shows_rows(top, laid.row);
    for (place, placed) in laid.columns.iter().enumerate().filter(|_| seen) {
        let (left, top, mut room, tall) = inset((placed.left, top, placed.width, laid.row), sides);
        // The word that it has ended at the right of its first column, and
        // what that says in what is left.
        if row.ended && place == 0 {
            let wide = text.measure(model.ended, words).min(room);
            let from = left.saturating_add_unsigned(room - wide);
            let area = (from, top, wide, tall);
            text.draw(canvas, model.ended, area, style.color, words);
            room = room.saturating_sub(wide + GAP);
        }
        let said = row.cells.get(placed.column).map_or("", String::as_str);
        match placed.holds {
            Holds::Words => text.draw(canvas, said, (left, top, room, tall), style.color, words),
            Holds::Figures => {
                let wide = text.measure(said, &figures);
                if wide <= room {
                    let from = left.saturating_add_unsigned(room.saturating_sub(wide));
                    text.draw(canvas, said, (from, top, wide, tall), style.color, &figures);
                }
            }
        }
    }
}

/// Paints the headings of the columns shown along the top of a table.
fn paint_headings(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    viewing: &Viewing,
) {
    let keyed = viewing
        .focused
        .then(|| viewing.keyed_heading(model, laid))
        .flatten();
    for placed in &laid.columns {
        let column = placed.column;
        let sorted = model.sorted.filter(|(at, _)| *at == column);
        let pointed = viewing.pointer == Some(Hit::Heading(column));
        let states = States::NONE
            .when(State::Active, sorted.is_some())
            .when(State::Hovered, pointed)
            .when(State::Focused, keyed == Some(column));
        let style = theme.style(Part::TableHeader, states);
        let area = (placed.left, 0, placed.width, laid.heading);
        canvas.draw_box(area, &style);
        let (left, top, room, tall) = inset(area, style.inset());
        let font = theme.font(Part::TableHeader, states);
        let said = model.columns.get(column).map_or("", |one| one.heading);
        let signed = sorted.map_or(0, |_| SIGN + GAP);
        let wide = text.measure(said, font).min(room.saturating_sub(signed));
        // Over words, the words at the left and the sign after them; over
        // figures, the words at the right and the sign before them.
        let (words, sign) = match placed.holds {
            Holds::Words => (left, left.saturating_add_unsigned(wide + GAP)),
            Holds::Figures => {
                let words = left.saturating_add_unsigned(room.saturating_sub(wide));
                (words, words.saturating_sub_unsigned(GAP + SIGN))
            }
        };
        text.draw(canvas, said, (words, top, wide, tall), style.color, font);
        if let Some((_, order)) = sorted {
            let down = top.saturating_add_unsigned(tall.saturating_sub(SIGN) / 2);
            arrow(canvas, (sign, down), order, style.color);
        }
    }
}

/// Draws the sign of which way a column is sorted, with its top left at
/// `(left, top)`, in `color`: Lucide's arrow up for ascending, and down for
/// descending, drawn from its lines on its grid of 24.
fn arrow(canvas: &mut Canvas, (left, top): (i32, i32), order: Order, color: Color) {
    let at = |(x, y): (f64, f64)| {
        let share = f64::from(SIGN) / 24.0;
        (f64::from(left) + x * share, f64::from(top) + y * share)
    };
    let (stem, head) = match order {
        Order::Ascending => (
            [(12.0, 19.0), (12.0, 5.0)],
            [(5.0, 12.0), (12.0, 5.0), (19.0, 12.0)],
        ),
        Order::Descending => (
            [(12.0, 5.0), (12.0, 19.0)],
            [(19.0, 12.0), (12.0, 19.0), (5.0, 12.0)],
        ),
    };
    canvas.draw_stroke(&stem.map(at), STROKE, color, 1.0);
    canvas.draw_stroke(&head.map(at), STROKE, color, 1.0);
}

/// Paints the shades at the top and the foot of the room for the rows, the
/// first in sight being `first`, at `scale`: under the headings as far as
/// the rows are scrolled, and at the foot as far as there are more below,
/// as the theme's `table > shade` has them (ADR 123).
fn paint_shades(
    (canvas, shades): (&mut Canvas, &mut Shades),
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    first: usize,
    scale: Scale,
) {
    let many = |count: usize| {
        let units = u32::try_from(count)
            .unwrap_or(u32::MAX)
            .saturating_mul(laid.row);
        f64::from(units)
    };
    let room = laid.room();
    let hidden = (many(model.rows.len()) - f64::from(room)).max(0.0);
    let shade = theme.style(Part::TableShade, States::NONE);
    let under = i32::try_from(laid.heading).unwrap_or(i32::MAX);
    let window = (0, under, laid.size.0, room);
    let looks = (shade.color, shade.height);
    scrolling::paint_shades(canvas, shades, window, (many(first), hidden), looks, scale);
}

/// Paints the bar that says where in the rows one is, the first in sight
/// being `first`, at the right of the room for them: none where they are
/// all in sight.
fn paint_bar(canvas: &mut Canvas, theme: &Theme, (model, laid): (&Model<'_>, &Laid), first: usize) {
    let many = |count: usize| {
        u32::try_from(count)
            .unwrap_or(u32::MAX)
            .saturating_mul(laid.row)
    };
    // As far down as the first row in sight is; scrolled as far as it
    // goes, that is all there is to scroll or more, and the bar is at the
    // foot.
    let (long, down) = (many(model.rows.len()), many(first));
    let Some((top, tall)) = scrolling::scrollbar(f64::from(down), long, laid.room()) else {
        return;
    };
    let bar = theme.style(Part::TableScrollbar, States::NONE);
    let left = laid.size.0.saturating_sub(bar.margin.right + bar.min_width);
    let area: Area = (
        i32::try_from(left).unwrap_or(i32::MAX),
        i32::try_from(laid.heading + top).unwrap_or(i32::MAX),
        bar.min_width,
        tall,
    );
    canvas.draw_box(area, &bar);
}

/// What a screen reader is to be told of a table (ADR 138): that it is a
/// grid, its columns, how many rows it has and which it is sorted by, the
/// row chosen, cell by cell under their headings, and the heading the
/// keyboard is on, or what it says where it has no rows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<'a> {
    /// What it is, as AT-SPI and ARIA name it: a grid, a table whose cells
    /// the keyboard moves among.
    pub role: &'static str,
    /// The headings of all its columns, those left out for want of room
    /// among them.
    pub columns: Vec<&'a str>,
    /// How many rows it has.
    pub rows: usize,
    /// The heading of the column it is sorted by, and which way.
    pub sorted: Option<(&'a str, Order)>,
    /// The row chosen, where there is one.
    pub chosen: Option<Chosen<'a>>,
    /// The heading the keyboard is on, where it is on one.
    pub heading: Option<&'a str>,
    /// What it says where it has no rows.
    pub nothing: Option<&'a str>,
}

/// The row chosen, as a screen reader is to be told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Chosen<'a> {
    /// Its place among the rows.
    pub row: usize,
    /// What it says in each column, under that column's heading.
    pub cells: Vec<(&'a str, &'a str)>,
    /// The table's word for its having ended, where it has.
    pub ended: Option<&'a str>,
}

/// What a screen reader is to be told of a table showing `model` laid out
/// as `laid`, as `viewing` says.
#[must_use]
pub fn told<'a>((model, laid): (&Model<'a>, &Laid), viewing: &Viewing) -> Told<'a> {
    let columns: &'a [Column<'a>] = model.columns;
    let heading = |at: usize| columns.get(at).map_or("", |column| column.heading);
    let rows: &'a [Row] = model.rows;
    let chosen = rows.get(viewing.chosen).map(|row| Chosen {
        row: viewing.chosen,
        cells: columns
            .iter()
            .zip(&row.cells)
            .map(|(column, cell)| (column.heading, cell.as_str()))
            .collect(),
        ended: row.ended.then_some(model.ended),
    });
    Told {
        role: "grid",
        columns: columns.iter().map(|column| column.heading).collect(),
        rows: rows.len(),
        sorted: model.sorted.map(|(at, order)| (heading(at), order)),
        chosen,
        heading: viewing.keyed_heading(model, laid).map(heading),
        nothing: rows.is_empty().then_some(model.nothing),
    }
}

#[cfg(test)]
mod tests {
    use omorfos_config::{Color, Part, State, States, Theme};

    use super::*;
    use crate::{Canvas, Scale, Text};

    /// A table painted, and how many of its rows were.
    struct Painted {
        canvas: Canvas,
        rows: usize,
    }

    /// The table `paint` paints, on nothing, at `scale`.
    fn painted(
        text: &mut Text,
        theme: &Theme,
        drawn: (&Model<'_>, &Laid),
        viewing: &Viewing,
        scale: Scale,
    ) -> Painted {
        let (width, height) = drawn.1.size;
        let mut canvas = Canvas::scaled(width, height, scale);
        let viewing = (viewing, &mut Shades::default());
        let rows = paint(text, theme, drawn, viewing, (&mut canvas, (0, 0)));
        Painted { canvas, rows }
    }

    const NAME: Column<'static> = Column {
        heading: "Name",
        holds: Holds::Words,
        least: 120,
        dropped: None,
    };
    const USER: Column<'static> = Column {
        heading: "User",
        holds: Holds::Words,
        least: 80,
        dropped: Some(1),
    };
    const PID: Column<'static> = Column {
        heading: "PID",
        holds: Holds::Figures,
        least: 56,
        dropped: Some(2),
    };
    const CPU: Column<'static> = Column {
        heading: "CPU",
        holds: Holds::Figures,
        least: 64,
        dropped: None,
    };
    const COLUMNS: [Column<'static>; 4] = [NAME, USER, PID, CPU];

    fn row(name: &str, cpu: &str) -> Row {
        Row {
            cells: vec![
                name.to_owned(),
                "rafal".to_owned(),
                "1234".to_owned(),
                cpu.to_owned(),
            ],
            ended: false,
        }
    }

    fn many(count: usize) -> Vec<Row> {
        (0..count)
            .map(|at| row(&format!("process {at}"), "1.0%"))
            .collect()
    }

    fn table<'a>(columns: &'a [Column<'a>], rows: &'a [Row]) -> Model<'a> {
        Model {
            columns,
            rows,
            sorted: Some((3, Order::Descending)),
            ended: "ended",
            nothing: "Nothing matches",
        }
    }

    /// A colour as the canvas gives a pixel of it back, where it is solid.
    fn argb(color: Color) -> u32 {
        u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
    }

    /// What `top` comes to drawn over `under`, which is solid, as the
    /// canvas blends it.
    fn over(top: Color, under: Color) -> u32 {
        let alpha = u32::from(top.alpha);
        let mix = |top: u8, under: u8| {
            let mixed = (u32::from(top) * alpha + u32::from(under) * (255 - alpha) + 127) / 255;
            u8::try_from(mixed).unwrap_or(u8::MAX)
        };
        argb(Color::rgb(
            mix(top.red, under.red),
            mix(top.green, under.green),
            mix(top.blue, under.blue),
        ))
    }

    /// How many pixels of `canvas` in the rectangle of pixels `area` are
    /// not `ground`: what is drawn there over it.
    fn inked(
        canvas: &Canvas,
        (left, top, width, height): (u32, u32, u32, u32),
        ground: u32,
    ) -> usize {
        let pixels = (top..top + height).flat_map(|y| (left..left + width).map(move |x| (x, y)));
        pixels.filter(|&(x, y)| canvas.at(x, y) != ground).count()
    }

    /// The brightest of the pixels in the rectangle `area`, by the sum of
    /// their channels.
    fn brightest(canvas: &Canvas, (left, top, width, height): (u32, u32, u32, u32)) -> u32 {
        let pixels = (top..top + height).flat_map(|y| (left..left + width).map(move |x| (x, y)));
        let sum = |pixel: u32| (pixel >> 16 & 0xff) + (pixel >> 8 & 0xff) + (pixel & 0xff);
        pixels.map(|(x, y)| sum(canvas.at(x, y))).max().unwrap_or(0)
    }

    fn placed(laid: &Laid) -> Vec<(usize, i32, u32)> {
        laid.columns
            .iter()
            .map(|placed| (placed.column, placed.left, placed.width))
            .collect()
    }

    #[test]
    fn columns_share_the_width_their_words_taking_what_is_over_as_their_least_is() {
        let theme = Theme::default();
        let laid = lay_out(&theme, (400, 300), &COLUMNS);
        // The figures as wide as their least; the 280 left to the words,
        // 120 to 80.
        assert_eq!(
            placed(&laid),
            [(0, 0, 168), (1, 168, 112), (2, 280, 56), (3, 336, 64)]
        );
        assert_eq!(laid.size, (400, 300));
        // As tall as the theme has a heading and a row.
        assert_eq!(laid.heading, 28);
        assert_eq!(laid.row, 32);
        // What is over after the shares are taken goes to the first words.
        let odd = lay_out(&theme, (401, 300), &COLUMNS);
        assert_eq!(placed(&odd)[0], (0, 0, 169));
        let kept = Column {
            dropped: None,
            ..USER
        };
        let figures_first = lay_out(&theme, (201, 300), &[CPU, NAME, kept]);
        assert_eq!(
            placed(&figures_first),
            [(0, 0, 64), (1, 64, 83), (2, 147, 54)]
        );
        // With no words among them, what is over goes to the first.
        let figures = [PID, CPU];
        assert_eq!(
            placed(&lay_out(&theme, (200, 300), &figures)),
            [(0, 0, 136), (1, 136, 64)]
        );
    }

    #[test]
    fn larger_text_makes_its_rows_and_headings_taller_rather_than_cut() {
        let theme = Theme::parse("table > row, table > heading { font-size: 30pt; }").unwrap();
        let laid = lay_out(&theme, (400, 300), &COLUMNS);
        let line = theme.font(Part::TableRow, States::NONE).line();
        assert!(line > 28, "{line}");
        // As tall as its words with its border, in the state where that
        // is most, the row chosen, edged.
        let edged = theme.style(Part::TableRow, States::NONE.with(State::Active));
        assert_eq!(laid.row, line + edged.inset().down());
        assert_eq!(laid.heading, line + 2 + 2, "ringed");
    }

    #[test]
    fn columns_are_dropped_as_the_table_narrows_in_the_order_the_caller_gives() {
        let theme = Theme::default();
        let shown = |width| {
            let laid = lay_out(&theme, (width, 300), &COLUMNS);
            laid.columns
                .iter()
                .map(|placed| placed.column)
                .collect::<Vec<_>>()
        };
        assert_eq!(shown(320), [0, 1, 2, 3], "all of their least fits");
        // The user first, and then the number.
        assert_eq!(shown(319), [0, 2, 3]);
        assert_eq!(shown(240), [0, 2, 3]);
        assert_eq!(shown(239), [0, 3]);
        // Those never dropped stay, the words squeezed first.
        let laid = lay_out(&theme, (100, 300), &COLUMNS);
        assert_eq!(placed(&laid), [(0, 0, 36), (3, 36, 64)]);
        // Of two the caller puts alike, the later goes first; and the last
        // of all is kept, however narrow.
        let alike = [
            Column {
                dropped: Some(1),
                ..NAME
            },
            Column {
                dropped: Some(1),
                ..PID
            },
        ];
        assert_eq!(
            lay_out(&theme, (150, 300), &alike).columns[0].column,
            0,
            "the later dropped"
        );
        let laid = lay_out(&theme, (10, 300), &alike);
        assert_eq!(placed(&laid), [(0, 0, 10)]);
    }

    #[test]
    fn a_column_past_the_tables_edge_is_given_only_the_room_there_is() {
        // Figures never dropped wider together than the table.
        let theme = Theme::default();
        let laid = lay_out(&theme, (100, 300), &[CPU, CPU]);
        assert_eq!(placed(&laid), [(0, 0, 64), (1, 64, 36)]);
        let laid = lay_out(&theme, (50, 300), &[CPU, CPU]);
        assert_eq!(placed(&laid), [(0, 0, 50), (1, 64, 0)]);
    }

    #[test]
    fn a_column_as_wide_as_its_heading_needs_draws_it_whole_beside_its_sign() {
        let theme = Theme::default();
        let mut text = Text::new();
        let heading = "Processor";
        let needs = heading_needs(&mut text, &theme, heading);
        let font = theme.font(Part::TableHeader, States::NONE);
        let pad = theme
            .style(Part::TableHeader, States::NONE)
            .inset()
            .across();
        assert!(needs >= text.measure(heading, font) + pad + SIGN + GAP);
        // Its heading, sorted by, inked as much at that width as with room
        // to spare, and otherwise where it is narrower.
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let mut ink = |width: u32| {
            let columns = [Column {
                heading,
                holds: Holds::Figures,
                least: width,
                dropped: None,
            }];
            let model = Model {
                columns: &columns,
                rows: &[],
                sorted: Some((0, Order::Descending)),
                ended: "",
                nothing: "",
            };
            let laid = lay_out(&theme, (width, 100), &columns);
            let viewing = Viewing::default();
            let painted = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE);
            // Above the hairline under the headings.
            inked(&painted.canvas, (0, 0, width, laid.heading - 1), ground)
        };
        let whole = ink(needs);
        assert!(whole > 0);
        assert_eq!(whole, ink(needs + 80), "whole");
        assert_ne!(whole, ink(needs - 12), "cut where narrower");
    }

    #[test]
    fn a_figure_that_does_not_fit_whole_is_not_drawn_and_words_are_cut_short() {
        let theme = Theme::default();
        let mut text = Text::new();
        let long = "a name far longer than its column can ever hold";
        let rows = [row(long, "1.0%"), row("short", "123456789012345 MiB")];
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 200), model.columns);
        // No row chosen, so that none is tinted.
        let viewing = Viewing {
            chosen: 5,
            ..Viewing::default()
        };
        let painted = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE);
        let canvas = &painted.canvas;
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let pad = theme.style(Part::TableHeader, States::NONE).inset();
        let [_, _, _, cpu] = [0, 1, 2, 3].map(|at| laid.columns[at]);
        let first = laid.heading;
        let second = laid.heading + laid.row;
        // The figure that fits is drawn, at the right of its cell.
        let end = cpu.left.unsigned_abs() + cpu.width - pad.right;
        let right = (end - 16, first, 16, laid.row);
        assert!(inked(canvas, right, ground) > 0);
        // The one that does not is not drawn at all.
        let cell = (cpu.left.unsigned_abs(), second, cpu.width, laid.row);
        assert_eq!(inked(canvas, cell, ground), 0);
        // Words too long are drawn to the end of their room, and no further.
        let name = laid.columns[0];
        let end = name.width - pad.right;
        assert!(inked(canvas, (end - 12, first, 12, laid.row), ground) > 0);
        let past = (end, first, pad.right, laid.row);
        assert_eq!(inked(canvas, past, ground), 0);
    }

    #[test]
    fn a_point_is_on_a_heading_or_a_row_and_nothing_past_the_last() {
        let theme = Theme::default();
        let rows = many(3);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 300), model.columns);
        let viewing = Viewing::default();
        let at = |point| hit((&model, &laid), &viewing, point);
        assert_eq!(at((0, 0)), Some(Hit::Heading(0)));
        assert_eq!(at((167, 27)), Some(Hit::Heading(0)));
        assert_eq!(at((168, 27)), Some(Hit::Heading(1)));
        assert_eq!(at((399, 10)), Some(Hit::Heading(3)));
        assert_eq!(at((0, 28)), Some(Hit::Row(0)));
        assert_eq!(at((399, 59)), Some(Hit::Row(0)));
        assert_eq!(at((10, 60)), Some(Hit::Row(1)));
        assert_eq!(at((10, 28 + 32 * 3 - 1)), Some(Hit::Row(2)));
        // Under the last row, and off the table, nothing.
        assert_eq!(at((10, 28 + 32 * 3)), None);
        assert_eq!(at((400, 30)), None);
        assert_eq!(at((-1, 30)), None);
        assert_eq!(at((10, -1)), None);
        assert_eq!(at((10, 300)), None);
        // A table with no columns has no headings to be on.
        let bare = lay_out(&theme, (400, 300), &[]);
        assert_eq!(hit((&model, &bare), &viewing, (10, 3)), None);
        // Scrolled, the rows under it are those further down.
        let rows = many(100);
        let model = table(&COLUMNS, &rows);
        let viewing = Viewing {
            first: 40,
            ..Viewing::default()
        };
        assert_eq!(hit((&model, &laid), &viewing, (10, 28)), Some(Hit::Row(40)));
        // A table with no rows has its headings alone.
        let none = table(&COLUMNS, &[]);
        assert_eq!(hit((&none, &laid), &viewing, (10, 30)), None);
        assert_eq!(
            hit((&none, &laid), &viewing, (10, 3)),
            Some(Hit::Heading(0))
        );
    }

    #[test]
    fn the_arrows_move_the_choice_and_keep_it_in_sight() {
        let theme = Theme::default();
        let rows = many(100);
        let model = table(&COLUMNS, &rows);
        // Ten rows in sight, and a little of an eleventh.
        let laid = lay_out(&theme, (400, 28 + 32 * 10 + 10), model.columns);
        let mut viewing = Viewing::default();
        let mut press = |key| viewing.key(key, &model, &laid);
        assert_eq!(press(Key::Down), Keyed::Taken);
        assert_eq!(press(Key::PageDown), Keyed::Taken);
        assert_eq!(press(Key::Down), Keyed::Taken);
        let last_whole = (viewing.chosen, viewing.first);
        assert_eq!(last_whole, (12, 3));
        let mut press = |key| viewing.key(key, &model, &laid);
        press(Key::PageUp);
        assert_eq!((viewing.chosen, viewing.first), (2, 2), "the first");
        let mut press = |key| viewing.key(key, &model, &laid);
        press(Key::End);
        assert_eq!((viewing.chosen, viewing.first), (99, 90));
        let mut press = |key| viewing.key(key, &model, &laid);
        press(Key::Down);
        press(Key::PageDown);
        assert_eq!(viewing.chosen, 99, "no further than the last");
        let mut press = |key| viewing.key(key, &model, &laid);
        press(Key::Home);
        assert_eq!((viewing.chosen, viewing.first), (0, 0));
        let mut press = |key| viewing.key(key, &model, &laid);
        press(Key::PageUp);
        assert_eq!(viewing.chosen, 0, "no further than the first");
        // Left, Right and Enter on a row are not the table's.
        for key in [Key::Left, Key::Right, Key::Enter] {
            assert_eq!(viewing.key(key, &model, &laid), Keyed::Passed, "{key:?}");
        }
        assert_eq!(viewing.keyboard, Keyboard::Rows);
    }

    #[test]
    fn up_from_the_first_row_reaches_the_headings_where_enter_asks_to_sort() {
        let theme = Theme::default();
        let rows = many(30);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let mut viewing = Viewing {
            chosen: 1,
            ..Viewing::default()
        };
        assert_eq!(viewing.key(Key::Up, &model, &laid), Keyed::Taken);
        assert_eq!(viewing.keyboard, Keyboard::Rows);
        viewing.key(Key::Up, &model, &laid);
        // The heading sorted by first.
        assert_eq!(viewing.keyboard, Keyboard::Heading(3));
        assert_eq!(viewing.key(Key::Enter, &model, &laid), Keyed::SortBy(3));
        viewing.key(Key::Left, &model, &laid);
        assert_eq!(viewing.keyboard, Keyboard::Heading(2));
        viewing.key(Key::Home, &model, &laid);
        viewing.key(Key::Left, &model, &laid);
        assert_eq!(viewing.keyboard, Keyboard::Heading(0), "no further");
        viewing.key(Key::Right, &model, &laid);
        assert_eq!(viewing.key(Key::Enter, &model, &laid), Keyed::SortBy(1));
        viewing.key(Key::End, &model, &laid);
        viewing.key(Key::Right, &model, &laid);
        assert_eq!(viewing.keyboard, Keyboard::Heading(3), "no further");
        // Up and Page Up go nowhere from the headings; down goes back to
        // the row chosen, kept in sight.
        for key in [Key::Up, Key::PageUp] {
            assert_eq!(viewing.key(key, &model, &laid), Keyed::Taken);
            assert_eq!(viewing.keyboard, Keyboard::Heading(3));
        }
        viewing.chosen = 20;
        viewing.first = 0;
        assert_eq!(viewing.key(Key::Down, &model, &laid), Keyed::Taken);
        assert_eq!(viewing.keyboard, Keyboard::Rows);
        assert_eq!(viewing.chosen, 20, "the same row");
        assert!(shown(&model, &laid, &viewing).contains(&20));
        viewing.keyboard = Keyboard::Heading(0);
        viewing.key(Key::PageDown, &model, &laid);
        assert_eq!(viewing.keyboard, Keyboard::Rows);
        // Not sorted by any, the first heading; nor where it is not shown.
        let unsorted = Model {
            sorted: None,
            ..model
        };
        let mut viewing = Viewing::default();
        viewing.key(Key::Up, &unsorted, &laid);
        assert_eq!(viewing.keyboard, Keyboard::Heading(0));
        let narrow = lay_out(&theme, (200, 200), model.columns);
        let mut viewing = Viewing::default();
        let hidden = Model {
            sorted: Some((2, Order::Ascending)),
            ..model
        };
        viewing.key(Key::Up, &hidden, &narrow);
        assert_eq!(viewing.keyboard, Keyboard::Heading(0));
        // A heading the keyboard was on, gone as the table narrowed, is
        // taken as the first shown.
        viewing.keyboard = Keyboard::Heading(1);
        viewing.key(Key::Right, &hidden, &narrow);
        assert_eq!(viewing.keyboard, Keyboard::Heading(3));
    }

    #[test]
    fn a_table_with_no_rows_has_the_keyboard_on_its_headings() {
        let theme = Theme::default();
        let model = table(&COLUMNS, &[]);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let mut viewing = Viewing::default();
        assert_eq!(viewing.key(Key::Down, &model, &laid), Keyed::Taken);
        assert_eq!(viewing.key(Key::Enter, &model, &laid), Keyed::SortBy(3));
        viewing.key(Key::Left, &model, &laid);
        assert_eq!(viewing.key(Key::Enter, &model, &laid), Keyed::SortBy(2));
        // A table with no columns either takes no key at all.
        let empty = Model {
            columns: &[],
            ..model
        };
        let laid = lay_out(&theme, (400, 200), &[]);
        assert_eq!(laid.columns, []);
        assert_eq!(viewing.key(Key::Enter, &empty, &laid), Keyed::Passed);
    }

    #[test]
    fn the_wheel_scrolls_by_whole_rows_and_no_further_than_the_ends() {
        let theme = Theme::default();
        let rows = many(100);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 28 + 32 * 10), model.columns);
        let mut viewing = Viewing::default();
        viewing.wheel(20.0, &model, &laid);
        assert_eq!(viewing.first, 0, "less than a row");
        viewing.wheel(20.0, &model, &laid);
        assert_eq!(viewing.first, 1, "what was left over counts");
        viewing.wheel(32.0 * 5.0, &model, &laid);
        assert_eq!(viewing.first, 6);
        viewing.wheel(-32.0 * 2.0, &model, &laid);
        assert_eq!(viewing.first, 4);
        viewing.wheel(32.0 * 1000.0, &model, &laid);
        assert_eq!(viewing.first, 90, "the last ten in sight");
        viewing.wheel(-32.0 * 1000.0, &model, &laid);
        assert_eq!(viewing.first, 0);
        // Turned on past the top, and back as far, it is where it was:
        // nothing of the turn past the end is kept.
        let mut fresh = Viewing::default();
        fresh.wheel(-20.0, &model, &laid);
        fresh.wheel(20.0, &model, &laid);
        assert_eq!(fresh.first, 0);
        // The choice stays where it was, scrolled out of sight.
        assert_eq!(viewing.chosen, 0);
        // A table whose rows all fit does not scroll.
        let few = many(3);
        let few = table(&COLUMNS, &few);
        viewing.wheel(32.0 * 10.0, &few, &laid);
        assert_eq!(viewing.first, 0);
    }

    #[test]
    fn a_row_pressed_on_is_chosen_and_brought_into_sight() {
        let theme = Theme::default();
        let rows = many(100);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 28 + 32 * 10), model.columns);
        let mut viewing = Viewing {
            keyboard: Keyboard::Heading(1),
            ..Viewing::default()
        };
        viewing.choose(55, &model, &laid);
        assert_eq!((viewing.chosen, viewing.first), (55, 46));
        assert_eq!(viewing.keyboard, Keyboard::Rows);
        // One past the last is the last.
        viewing.choose(500, &model, &laid);
        assert_eq!(viewing.chosen, 99);
    }

    #[test]
    fn only_the_rows_in_sight_are_painted() {
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = many(10_000);
        let model = table(&COLUMNS, &rows);
        // Ten rows in sight and a part of an eleventh.
        let laid = lay_out(&theme, (400, 28 + 32 * 10 + 10), model.columns);
        let mut viewing = Viewing {
            first: 5_000,
            ..Viewing::default()
        };
        let painted = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE);
        assert_eq!(shown(&model, &laid, &viewing), 5_000..5_011);
        assert_eq!(painted.rows, 11);
        // At the end, the last whole, and nothing past it.
        viewing.first = 20_000;
        assert_eq!(shown(&model, &laid, &viewing), 9_990..10_000);
        // A table shorter than a row still shows the row it can.
        let short = lay_out(&theme, (400, 40), model.columns);
        viewing.first = 0;
        assert_eq!(shown(&model, &short, &viewing), 0..1);
    }

    #[test]
    fn the_heading_sorted_by_is_marked_with_a_sign_of_which_way() {
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = many(2);
        let ascending = Model {
            sorted: Some((0, Order::Ascending)),
            ..table(&COLUMNS, &rows)
        };
        let descending = Model {
            sorted: Some((0, Order::Descending)),
            ..ascending
        };
        let unsorted = Model {
            sorted: None,
            ..ascending
        };
        let laid = lay_out(&theme, (400, 200), &COLUMNS);
        let viewing = Viewing::default();
        let paint_as = |text: &mut Text, model: &Model<'_>| {
            painted(text, &theme, (model, &laid), &viewing, Scale::new(2.0)).canvas
        };
        let (up, down, none) = (
            paint_as(&mut text, &ascending),
            paint_as(&mut text, &descending),
            paint_as(&mut text, &unsorted),
        );
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        // The sign stands after the heading's words, in pixels at twice.
        let pad = theme.style(Part::TableHeader, States::NONE).inset();
        let words = text.measure("Name", theme.font(Part::TableHeader, States::NONE));
        let (after, below) = ((pad.left + words + GAP) * 2, (28 - SIGN) / 2 * 2);
        let sign = (after, below, SIGN * 2, SIGN * 2);
        assert_eq!(inked(&none, sign, ground), 0, "no sign, unsorted");
        assert!(inked(&up, sign, ground) > 0);
        // Ascending, an arrow up, its head at the top; descending, down.
        let third = SIGN * 2 / 3;
        let (left, top, wide, _) = sign;
        let thirds = |canvas: &Canvas| {
            (
                inked(canvas, (left, top, wide, third), ground),
                inked(canvas, (left, top + 2 * third, wide, third), ground),
            )
        };
        let (head, tail) = thirds(&up);
        assert!(head > tail, "{head} {tail}");
        let (tail, head) = thirds(&down);
        assert!(head > tail, "{head} {tail}");
        // The heading sorted by in the text's colour, the others dim.
        let heading = (0, 0, 160 * 2, 28 * 2);
        let sorted = brightest(&up, heading);
        let plain = brightest(&none, heading);
        assert!(sorted > plain, "{sorted} {plain}");
        // Over figures, the sign stands before the heading's words, which
        // stay at the right.
        let wide = [NAME, Column { least: 96, ..CPU }];
        let by_cpu = Model {
            columns: &wide,
            sorted: Some((1, Order::Ascending)),
            ..ascending
        };
        let laid = lay_out(&theme, (400, 200), &wide);
        let twice = Scale::new(2.0);
        let canvas = painted(&mut text, &theme, (&by_cpu, &laid), &viewing, twice).canvas;
        let cpu = laid.columns[1];
        let words = text.measure("CPU", theme.font(Part::TableHeader, States::NONE));
        let right = cpu.left.unsigned_abs() + cpu.width - pad.right;
        let sign = ((right - words - GAP - SIGN) * 2, sign.1, SIGN * 2, SIGN * 2);
        assert!(inked(&canvas, sign, ground) > 0);
        let before = ((right - words - GAP - SIGN - 4) * 2, sign.1, 8, SIGN * 2);
        assert_eq!(inked(&canvas, before, ground), 0);
    }

    #[test]
    fn a_row_under_the_pointer_is_raised_and_a_heading_too() {
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = many(3);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let mut viewing = Viewing {
            chosen: 2,
            pointer: Some(Hit::Row(1)),
            ..Viewing::default()
        };
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
        let hovered = States::NONE.with(State::Hovered);
        let raised = argb(theme.style(Part::TableRow, hovered).background);
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let middle = |row: u32| 28 + row * 28 + 14;
        assert_eq!(canvas.at(2, middle(1)), raised);
        assert_eq!(canvas.at(2, middle(0)), ground);
        viewing.pointer = Some(Hit::Heading(1));
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
        assert_eq!(canvas.at(170, 2), raised);
        assert_eq!(canvas.at(2, 2), ground);
        assert_eq!(canvas.at(2, middle(1)), ground);
    }

    #[test]
    fn the_row_chosen_is_tinted_and_edged_and_ringed_in_the_accent_with_the_keyboard() {
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = many(3);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let mut viewing = Viewing {
            chosen: 1,
            ..Viewing::default()
        };
        let ground = theme.style(Part::Table, States::NONE).background;
        let chosen = States::NONE.with(State::Active);
        let keyed = chosen.with(State::Focused);
        let row = |states| theme.style(Part::TableRow, states);
        let middle = 28 + 32 + 16;
        for (focused, states) in [(false, chosen), (true, keyed)] {
            viewing.focused = focused;
            let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
            let style = row(states);
            // Its edge inside it, all round.
            let edge = over(style.border.top.color, ground);
            assert_eq!(canvas.at(0, middle), edge, "{focused}");
            assert_eq!(canvas.at(399, middle), edge, "{focused}");
            assert_eq!(canvas.at(200, 28 + 32), edge, "{focused}");
            assert_eq!(canvas.at(200, 28 + 32 + 31), edge, "{focused}");
            // Within it, the tint; the rows beside it untouched.
            let tint = over(style.background, ground);
            assert_eq!(canvas.at(3, middle), tint, "{focused}");
            assert_eq!(canvas.at(3, middle - 32), argb(ground), "{focused}");
            assert_eq!(canvas.at(3, middle + 32), argb(ground), "{focused}");
        }
        // The keyboard on a heading, the row chosen is not ringed, and
        // the heading is.
        viewing.keyboard = Keyboard::Heading(0);
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
        let plain = over(row(chosen).border.top.color, ground);
        assert_eq!(canvas.at(0, middle), plain);
        let ring = theme.style(Part::TableHeader, States::NONE.with(State::Focused));
        assert_eq!(canvas.at(0, 14), over(ring.border.left.color, ground));
    }

    #[test]
    fn a_row_ended_is_dim_and_says_so_in_words() {
        let theme = Theme::default();
        let mut text = Text::new();
        let mut gone = row("gone, with a name too long for its column", "1.0%");
        gone.ended = true;
        let rows = [row("here", "1.0%"), gone];
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let viewing = Viewing {
            chosen: 5,
            ..Viewing::default()
        };
        let scale = Scale::new(2.0);
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, scale).canvas;
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let pad = theme.style(Part::TableHeader, States::NONE).inset();
        let font = theme.font(Part::TableRow, States::NONE);
        let word = text.measure("ended", font);
        let name = laid.columns[0];
        let end = name.left.unsigned_abs() + name.width - pad.right;
        // The word at the right of the first column, in pixels at twice.
        let row = |at: u32, left: u32, width: u32| (left * 2, (28 + at * 28) * 2, width * 2, 56);
        assert!(inked(&canvas, row(1, end - word, word), ground) > 0);
        assert_eq!(inked(&canvas, row(0, end - word, word), ground), 0);
        // Its name cut short before it, the room between them clear.
        let between = row(1, end - word - GAP + 1, GAP - 2);
        assert!(inked(&canvas, row(1, end - word - 24, 20), ground) > 0);
        assert_eq!(inked(&canvas, between, ground), 0);
        // In its first column only.
        let user = laid.columns[1];
        let user_end = user.left.unsigned_abs() + user.width - pad.right;
        assert_eq!(inked(&canvas, row(1, user_end - word, word), ground), 0);
        // Its words dim: none of its ink brighter than the dim text.
        let ended = States::NONE.with(State::Disabled);
        let dim = theme.style(Part::TableRow, ended).color;
        let dim = u32::from(dim.red) + u32::from(dim.green) + u32::from(dim.blue);
        let ended = brightest(&canvas, row(1, 0, 400));
        let here = brightest(&canvas, row(0, 0, 400));
        assert!(ended <= dim && here > dim, "{ended} {here} {dim}");
    }

    #[test]
    fn a_table_with_nothing_in_it_says_so_and_rings_a_heading_for_the_keyboard() {
        let theme = Theme::default();
        let mut text = Text::new();
        let model = table(&COLUMNS, &[]);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let mut viewing = Viewing {
            focused: true,
            ..Viewing::default()
        };
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let said = text.measure("Nothing matches", theme.font(Part::Table, States::NONE));
        // In the middle of where the rows would be.
        let middle = (200 - said / 2, 28 + 70, said, 32);
        assert!(inked(&canvas, middle, ground) > 0);
        assert_eq!(inked(&canvas, (0, 28, 100, 172), ground), 0);
        // The keyboard on the heading sorted by.
        let ring = theme.style(Part::TableHeader, States::NONE.with(State::Focused));
        let cpu = laid.columns[3].left.unsigned_abs();
        assert_eq!(canvas.at(cpu, 14), argb(ring.border.left.color));
        assert_ne!(canvas.at(0, 14), argb(ring.border.left.color));
        // Without the keyboard, no ring.
        viewing.focused = false;
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
        assert_ne!(canvas.at(cpu, 14), argb(ring.border.left.color));
    }

    #[test]
    fn a_bar_at_the_right_says_where_in_the_rows_one_is() {
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = many(40);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 28 + 32 * 10), model.columns);
        let bar = theme.style(Part::TableScrollbar, States::NONE);
        let x = 400 - bar.margin.right - bar.min_width / 2;
        // As it is stored over the table's ground, which is nothing of its
        // own in the built-in theme, the window's glass being under it.
        let ground = theme.style(Part::Table, States::NONE).background;
        let mut stored = Canvas::new(1, 1);
        stored.fill((0, 0, 1, 1), ground);
        stored.fill((0, 0, 1, 1), bar.background);
        let color = stored.at(0, 0);
        let mut viewing = Viewing::default();
        let at = |viewing: &Viewing, y: u32| {
            let mut text = Text::new();
            let painted = painted(&mut text, &theme, (&model, &laid), viewing, Scale::ONE);
            painted.canvas.at(x, y)
        };
        // A quarter of the rows in sight: a bar a quarter of the room,
        // at the top, and at the foot at the end.
        assert_eq!(at(&viewing, 28 + 40), color);
        assert_ne!(at(&viewing, 28 + 100), color);
        viewing.first = 30;
        assert_eq!(at(&viewing, 28 + 320 - 30), color);
        assert_ne!(at(&viewing, 28 + 200), color);
        // At the end of rows that do not end where the room does, at its
        // foot all the same.
        let taller = lay_out(&theme, (400, 28 + 32 * 10 + 10), model.columns);
        let tall = painted(&mut text, &theme, (&model, &taller), &viewing, Scale::ONE);
        assert_eq!(tall.canvas.at(x, 28 + 330 - 4), color);
        // None where all the rows are in sight.
        let few = many(3);
        let few = table(&COLUMNS, &few);
        let still = Viewing::default();
        let canvas = painted(&mut text, &theme, (&few, &laid), &still, Scale::ONE).canvas;
        assert_eq!(canvas.at(x, 28 + 40), argb(ground));
    }

    #[test]
    fn a_shade_lies_under_the_headings_once_scrolled_and_at_the_foot_while_more_rows_are_below() {
        // Of a list that scrolls, as a card's (ADR 123): a glow at each
        // edge past which there is more, whole about the middle.
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = many(40);
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 28 + 32 * 10), model.columns);
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let shade = theme.style(Part::TableShade, States::NONE);
        assert!(shade.height >= 16 && shade.color.alpha > 0, "{shade:?}");
        // Bands 2 tall along the top and the foot of the rows' room, about
        // its middle, clear of the words of the rows.
        let (top, foot) = ((100, 28, 200, 2), (100, 28 + 320 - 2, 200, 2));
        let mut shaded = |first: usize, rows: &[Row]| {
            let model = table(&COLUMNS, rows);
            let viewing = Viewing {
                first,
                chosen: usize::MAX,
                ..Viewing::default()
            };
            let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
            (inked(&canvas, top, ground), inked(&canvas, foot, ground))
        };
        // At the top, none under the headings; more below, a shade there.
        let (under, over) = shaded(0, &rows);
        assert_eq!(under, 0, "nothing above");
        assert!(over > 300, "more below: {over}");
        // Scrolled a row, a shade under the headings, whole.
        let (under, over) = shaded(1, &rows);
        assert!(under > 300 && over > 300, "{under} {over}");
        // At the end, none at the foot.
        let (under, over) = shaded(30, &rows);
        assert!(under > 300, "{under}");
        assert_eq!(over, 0, "nothing below");
        // All in sight, none at all.
        assert_eq!(shaded(0, &many(10)), (0, 0));
        // At twice the scale, the same.
        let viewing = Viewing {
            first: 1,
            chosen: usize::MAX,
            ..Viewing::default()
        };
        let twice = painted(
            &mut text,
            &theme,
            (&model, &laid),
            &viewing,
            Scale::new(2.0),
        );
        let band = (200, 56, 400, 4);
        assert!(inked(&twice.canvas, band, ground) > 1200);
    }

    #[test]
    fn a_screen_reader_is_told_the_grid_its_columns_and_the_row_chosen() {
        let theme = Theme::default();
        let mut gone = row("gone", "2.5%");
        gone.ended = true;
        let rows = [row("here", "1.0%"), gone];
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (200, 200), model.columns);
        let mut viewing = Viewing {
            chosen: 1,
            ..Viewing::default()
        };
        assert_eq!(
            told((&model, &laid), &viewing),
            Told {
                role: "grid",
                columns: vec!["Name", "User", "PID", "CPU"],
                rows: 2,
                sorted: Some(("CPU", Order::Descending)),
                chosen: Some(Chosen {
                    row: 1,
                    cells: vec![
                        ("Name", "gone"),
                        ("User", "rafal"),
                        ("PID", "1234"),
                        ("CPU", "2.5%"),
                    ],
                    ended: Some("ended"),
                }),
                heading: None,
                nothing: None,
            }
        );
        // The heading the keyboard is on; and a row not ended says nothing
        // of it.
        viewing.keyboard = Keyboard::Heading(0);
        viewing.chosen = 0;
        let said = told((&model, &laid), &viewing);
        assert_eq!(said.heading, Some("Name"));
        assert_eq!(said.chosen.map(|chosen| chosen.ended), Some(None));
        // Nothing in it: what it says instead, and no row; not sorted, no
        // sort said.
        let empty = Model {
            sorted: None,
            ..table(&COLUMNS, &[])
        };
        let said = told((&empty, &laid), &Viewing::default());
        assert_eq!((said.rows, said.chosen, said.sorted), (0, None, None));
        assert_eq!(
            (said.nothing, said.heading),
            (Some("Nothing matches"), Some("Name"))
        );
    }

    #[test]
    fn a_row_with_fewer_cells_than_columns_leaves_the_rest_blank() {
        let theme = Theme::default();
        let mut text = Text::new();
        let rows = [Row {
            cells: vec!["alone".to_owned()],
            ended: false,
        }];
        let model = table(&COLUMNS, &rows);
        let laid = lay_out(&theme, (400, 200), model.columns);
        let viewing = Viewing {
            chosen: 5,
            ..Viewing::default()
        };
        let canvas = painted(&mut text, &theme, (&model, &laid), &viewing, Scale::ONE).canvas;
        let ground = argb(theme.style(Part::Table, States::NONE).background);
        let user = laid.columns[1];
        let cell = (user.left.unsigned_abs(), 28, 232, 28);
        assert_eq!(inked(&canvas, cell, ground), 0);
        assert!(inked(&canvas, (0, 28, 160, 28), ground) > 0);
        let said = told((&model, &laid), &Viewing::default());
        assert_eq!(said.chosen.map(|chosen| chosen.cells.len()), Some(1));
    }
}
