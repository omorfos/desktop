//! Picking a program: what has been typed, which programs match, which of
//! them would be started, how all that is drawn and what a key does to it.
//!
//! Nothing here knows of Wayland or of sockets.

use omorfos_config::{
    Color, Edges, KeyNames, Launcher as Show, Mode, Part, State, States, Style, Theme,
};
use omorfos_i18n::{Value, Words};
use omorfos_ipc::Request;
use omorfos_ui::field::{Edit, Field, Reach, Way};
use omorfos_ui::{Area, Canvas, Motion, Pressing, Scale, Text, inset};
use serde_json::json;

use crate::sources::{Does, Found, Programs, Section, Source, Sums};
use crate::{App, Icons, Numbers};
use omorfos_icons::Sign;

/// How many rows are listed at most until the launcher is told how tall
/// its screen is.
const ROWS: usize = 8;

/// The most that can be typed, in characters. No program's name is longer.
const LONGEST: usize = 64;

/// The room between a program's icon and its name.
const GAP: u32 = 10;

/// The name of the key that Enter is, where keys are named rather than
/// drawn by their signs, as it is printed on the key.
const ENTER: &str = "Enter";

/// The room between a mode's sign, its name and its digit.
const BESIDE: u32 = 7;

/// The room between one mode's glass and the next's, as much as there is
/// between them and the launcher (ADR 123).
const APART: u32 = 8;

/// How large the sign of the key held for a mode is drawn after its name,
/// and the room between it and the digit, which stands for the `+`: as a
/// menu of the compositor's shows its keys.
const KEYCAP: u32 = 12;
const KEYS_BETWEEN: u32 = 4;

/// The room between a mode's name and the chip its key is shown in.
const CHIP_APART: u32 = 8;

/// The narrowest the launcher is made, whatever the theme says.
const NARROWEST: u32 = 160;

/// How many programs a line of the grid has at most, and until the
/// launcher is told how wide its screen is.
const COLUMNS: usize = 6;

/// The room between a program's icon in the grid and its name under it.
const UNDER: u32 = 6;

/// A key, as the launcher understands keys.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Key {
    /// Something to type where the cursor is, in place of what is chosen.
    Text(String),
    /// Something else done to what is typed: the cursor moved, by a
    /// character, a word or to an end, choosing as it goes or not; a
    /// character or a word taken out; a change undone or done again.
    Edit(Edit),
    /// Copy what is chosen of what is typed.
    Copy,
    /// Copy what is chosen of what is typed, and take it out.
    Cut,
    /// Choose the program above.
    Up,
    /// Choose the program below.
    Down,
    /// Start the chosen program.
    Enter,
    /// Go away without starting anything.
    Escape,
    /// Choose all that is typed, for what is typed next to take its place.
    All,
    /// Go to the mode of this number, as Super and a digit do: the first
    /// and on in the configuration's order, of those built; 0 the generic
    /// one (ADR 109).
    Mode(u8),
}

/// What a press on the launcher is on, done as it is let go there
/// (ADR 113): a mode in the row of modes, or a program's row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Spot {
    Mode(View),
    Row(usize),
    /// Escape, drawn as a key at the right end of the field.
    Escape,
}

/// What the launcher shows: everything it finds, or one mode's own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    /// Whatever matches, from every source.
    Generic,
    /// One mode's own, alone.
    Mode(Mode),
}

/// The modes built so far; the rest take no number until they are.
const BUILT: [Mode; 1] = [Mode::Programs];

/// What comes of a key or a click.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Outcome {
    /// The launcher stays, perhaps looking different.
    Stay,
    /// The launcher is done with and nothing is started.
    Close,
    /// The compositor is asked for this, which starts the program or copies
    /// the answer, and the launcher is done with.
    Start(Request),
    /// The compositor is asked for this, which copies what is chosen of what
    /// is typed, and the launcher stays.
    Ask(Request),
}

/// The launcher's state: what it finds things in, what has been typed,
/// what was found for it, and which of that is chosen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picker {
    /// The programs there are.
    programs: Programs,
    /// Sums, worked out.
    sums: Sums,
    /// What is shown of each program besides its name, and what else is
    /// done with what is typed.
    show: Show,
    /// What has been typed, where the cursor is in it, and what is chosen.
    field: Field,
    /// What was found for what is typed, best first, each with what it is
    /// shown under: a sum's answer, if there is one, first.
    found: Vec<(Section, Found)>,
    /// Which of the rows would be taken.
    chosen: usize,
    /// How many rows are listed at most.
    room: usize,
    /// How many programs a line of the grid has: as many as its screen
    /// has room for, up to six, and one at least.
    across: usize,
    /// The first row listed: as far down as the wheel has scrolled, or as
    /// the arrows have taken the chosen row.
    top: usize,
    /// Whether the pointer was pressed in the field and is still held,
    /// choosing what it moves over.
    dragging: bool,
    /// What else the pointer's button went down on, done as it is let go
    /// there.
    pressing: Pressing<Spot>,
    /// Everything, or one mode's own; the programs' is a grid.
    view: View,
    /// Whether the keyboard is on the programs, Down having taken it
    /// there, rather than on what is typed: the field has no cursor then,
    /// and every arrow walks the programs.
    listing: bool,
    /// Whether the modes over the launcher may be shown, and the mode the
    /// pointer is over.
    above: Above,
    pointed: Option<View>,
    /// The mode in the row of modes the keyboard is on, if Down has taken
    /// it there: past the last row, or from a field with nothing listed.
    /// The row shows while it is, whatever is typed.
    on_modes: Option<View>,
    /// How large it is drawn while it is on its way to its size: laid out
    /// as wide as that, and cut off as short.
    drawn: Option<(u32, u32)>,
    /// Where the lit row's ground has got to on its way to the row lit,
    /// in the list as a whole, while it slides there.
    slid: Option<(i32, i32)>,
    /// The mode whose sign the field's is turning from, and how far it has
    /// got, in thousandths.
    turned: Option<(View, u16)>,
    /// How far what the mode shows has faded in, in thousandths, while it
    /// comes as the mode changes.
    faded: Option<u16>,
    /// The modes' names in the row of modes: everything's and the
    /// programs', in the user's language once it is told it.
    names: [String; 2],
    /// Whether a key with a sign is drawn by its sign, or by its name.
    key_names: KeyNames,
}

/// Where the launcher's boxes are, under a theme.
struct Layout {
    /// How wide the launcher is.
    width: u32,
    /// How tall it is with no rows: its text field, and its border and
    /// padding.
    bare: u32,
    /// The room between the field and what is under it, if anything is.
    under: u32,
    /// How tall the row of modes is, with the room the theme keeps round
    /// it.
    modes: u32,
    /// How tall the line at the foot that says what the keys do is, with
    /// the room the theme keeps round it.
    legend: u32,
    input: Area,
    /// The room the list has: its left, its top and its width.
    list: (i32, i32, u32),
    /// How far apart lines are, with the room the theme keeps around each.
    pitch: u32,
    /// How many programs a line has: one in the list, more in the grid.
    columns: usize,
    /// How far apart a heading's line is from the next, and the top hit's;
    /// and the first heading's, which leaves out the margin above it.
    heading: u32,
    first_heading: u32,
    top: u32,
}

impl Layout {
    /// How the list is laid out under `theme`.
    #[cfg(test)]
    fn new(theme: &Theme) -> Self {
        Self::of(theme, false)
    }

    /// How the list, or the `grid` of six to a line, is laid out under
    /// `theme`.
    #[cfg(test)]
    fn of(theme: &Theme, grid: bool) -> Self {
        Self::across(theme, grid.then_some(COLUMNS), None)
    }

    /// How the list, or the grid of `grid` programs to a line, is laid out
    /// under `theme`, as wide as `width` if it is given, as the launcher is
    /// on its way from one width to another. The grid's lines are as tall
    /// as a program's tile, and the launcher as wide as a line of them, if
    /// that is wider than it would be.
    fn across(theme: &Theme, grid: Option<usize>, width: Option<u32>) -> Self {
        let launcher = theme.style(Part::Launcher, States::NONE);
        let input = theme.style(Part::LauncherInput, States::NONE);
        let heading = theme.style(Part::LauncherHeading, States::NONE);
        let modes = theme.style(Part::LauncherModes, States::NONE);
        let (columns, pitch, needed) = grid.map_or_else(
            || (1, row_pitch(theme, Part::LauncherItem), 0),
            |columns| {
                let line =
                    tile_wide(theme).saturating_mul(u32::try_from(columns).unwrap_or(u32::MAX));
                (
                    columns,
                    tile_pitch(theme),
                    line.saturating_add(launcher.inset().across()),
                )
            },
        );
        let typed = tall(theme, Part::LauncherInput, line(theme, Part::LauncherInput));
        let field = typed.saturating_add(input.margin.down());
        // The field's margin under it only where something is under it.
        let under = input.margin.bottom;
        let bare = field
            .saturating_sub(under)
            .saturating_add(launcher.inset().down());
        let natural = launcher.min_width.max(NARROWEST).max(needed);
        let width = width.unwrap_or(natural);
        let whole = (0, 0, width, bare);
        let (left, top, width, _) = inset(whole, launcher.inset());
        let (x, y, wide, _) = inset((left, top, width, field), input.margin);
        let row_of_modes = tall(theme, Part::LauncherModes, mode_button(theme));
        let heading_line = tall(
            theme,
            Part::LauncherHeading,
            line(theme, Part::LauncherHeading),
        );
        let top_hit = row_pitch(theme, Part::LauncherTop);
        Self {
            width: whole.2,
            bare,
            under,
            modes: row_of_modes.saturating_add(modes.margin.down()),
            legend: legend_tall(theme),
            input: (x, y, wide, typed),
            list: (left, top.saturating_add_unsigned(field), width),
            pitch,
            columns,
            heading: heading_line.saturating_add(heading.margin.down()),
            first_heading: heading_line.saturating_add(heading.margin.bottom),
            top: top_hit,
        }
    }

    /// How wide each program's place in a line is.
    fn cell(&self) -> u32 {
        let columns = u32::try_from(self.columns).unwrap_or(u32::MAX);
        self.list.2 / columns.max(1)
    }

    /// The room for the program `column` places across the line that is
    /// `place` lines down.
    fn tile(&self, place: usize, column: usize) -> Area {
        let (left, top, _, pitch) = self.row(place);
        let across = u32::try_from(column).unwrap_or(u32::MAX);
        let across = across.saturating_mul(self.cell());
        (
            left.saturating_add_unsigned(across),
            top,
            self.cell(),
            pitch,
        )
    }

    /// The whole launcher, with `rows` rows, which is one at least, under
    /// the field's margin.
    fn whole(&self, rows: usize) -> Area {
        let rows = u32::try_from(rows).unwrap_or(u32::MAX);
        let list = rows.saturating_mul(self.pitch);
        let height = self.bare.saturating_add(self.under).saturating_add(list);
        (0, 0, self.width, height)
    }

    /// The room for the row that is `place` rows down the list.
    fn row(&self, place: usize) -> Area {
        let (left, top, width) = self.list;
        let down = u32::try_from(place)
            .unwrap_or(u32::MAX)
            .saturating_mul(self.pitch);
        (left, top.saturating_add_unsigned(down), width, self.pitch)
    }
}

/// How tall `part` is drawn holding `text`: as the theme says, or taller
/// where its text needs more, as at twice the size (ADR 123).
fn tall(theme: &Theme, part: Part, text: u32) -> u32 {
    theme.tall(part, States::NONE, text)
}

/// How tall a line of `part`'s text is.
fn line(theme: &Theme, part: Part) -> u32 {
    theme.font(part, States::NONE).line()
}

/// How far apart rows drawn as `part` are: two lines, the name and what
/// the program says of itself under it, or what Enter does with an answer,
/// with the row's border, padding and margin, in whichever state that is
/// tallest, as lit, so that every row has the room of the tallest.
fn row_pitch(theme: &Theme, part: Part) -> u32 {
    theme.most(|states| {
        let name = theme.font(part, states).line();
        let said = theme.font(Part::LauncherDescription, states).line();
        let row = theme.tall(part, states, name.saturating_add(said));
        row.saturating_add(theme.style(part, states).margin.down())
    })
}

/// Whether the modes over the launcher may be shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Above {
    /// Whether the pointer is over the launcher or them, having moved
    /// there.
    hovered: bool,
    /// Whether the screen has room above the launcher for them.
    room: bool,
}

/// A mode in the row of modes over the launcher, standing on glass of its
/// own (ADR 123): which mode it is, its number, as Super and a digit reach
/// it, its glass, and its button on that, in the units of the row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModeGlass {
    view: View,
    number: usize,
    glass: Area,
    button: Area,
}

impl ModeGlass {
    /// Which mode it is.
    #[must_use]
    pub const fn view(&self) -> View {
        self.view
    }

    /// Where its glass is in the row of modes, and how large.
    #[must_use]
    pub const fn area(&self) -> Area {
        self.glass
    }
}

/// Where a mode's button is on its glass, inside the glass's border and
/// padding, from the glass's top left, as tall as a button; and how large
/// a mode's sign is drawn in it.
fn modes_row(theme: &Theme) -> (Area, u32) {
    let modes = theme.style(Part::LauncherModes, States::NONE);
    let style = theme.style(Part::LauncherMode, States::NONE);
    let inside = modes.inset();
    let tall = mode_button(theme);
    let row = (inside.left.cast_signed(), inside.top.cast_signed(), 0, tall);
    (row, tall.saturating_sub(style.inset().down()) / 2)
}

/// How tall a mode's button is: its line, or its key's chip where that is
/// taller, with its own border and padding, in whichever of the states it
/// is drawn in, shown, pointed at or with the keyboard, is tallest; so that
/// a theme that writes one of them larger cuts none.
fn mode_button(theme: &Theme) -> u32 {
    theme.tallest(Part::LauncherMode, |states| {
        // Its key is in its states.
        let line = theme.font(Part::LauncherMode, states).line();
        line.max(chip_tall(theme, states))
    })
}

/// How tall the line at the foot that says what the keys do is: a line of
/// its words, or a key drawn as a key where that is taller, in its border
/// and padding, and its margin round it.
fn legend_tall(theme: &Theme) -> u32 {
    let legend = theme.style(Part::LauncherLegend, States::NONE);
    let inside = line(theme, Part::LauncherLegend).max(legend_key_tall(theme));
    tall(theme, Part::LauncherLegend, inside).saturating_add(legend.margin.down())
}

/// How tall a key in the line at the foot is: its sign, or a line of its
/// name where that is taller, in its border and padding.
fn legend_key_tall(theme: &Theme) -> u32 {
    let key = theme.style(Part::LauncherLegendKey, States::NONE);
    KEYCAP
        .max(line(theme, Part::LauncherLegendKey))
        .saturating_add(key.inset().down())
}

/// A key that the line at the foot names: its sign, and its name where
/// keys are named, said in the user's language where it is a message.
#[derive(Debug, Clone, Copy)]
enum Named {
    /// A key with a sign, and the message that names it, or its name as
    /// it is printed on it where it has no message.
    Sign(Sign, Option<&'static str>, &'static str),
    /// A key without a sign: its name as it is printed on it, short, and
    /// whole where keys are named.
    Printed(&'static str, &'static str),
}

/// The keys the line at the foot names.
const ENTER_KEY: Named = Named::Sign(Sign::Enter, None, ENTER);
const UP_KEY: Named = Named::Sign(Sign::Up, Some("key-up"), "Up");
const DOWN_KEY: Named = Named::Sign(Sign::Down, Some("key-down"), "Down");
const LEFT_KEY: Named = Named::Sign(Sign::Left, Some("key-left"), "Left");
const RIGHT_KEY: Named = Named::Sign(Sign::Right, Some("key-right"), "Right");
const ESCAPE_KEY: Named = Named::Printed(ESCAPE.0, ESCAPE.1);

/// Escape as it is printed on the key, short, and its name, whole.
const ESCAPE: (&str, &str) = ("Esc", "Escape");

/// How far apart what the line at the foot says of each key is.
const LEGEND_APART: u32 = 16;

/// How far apart the keys of one thing the line at the foot says are: close
/// together, as one (ADR 123).
const LEGEND_KEYS_BETWEEN: u32 = 2;

/// What sets apart one thing the line at the foot says from the next, in
/// the middle of the room between them.
const LEGEND_DOT: &str = "\u{b7}";

/// A part of the line at the foot, placed: its words before its keys and
/// after them, the keys drawn as keys, and where it begins.
#[derive(Debug)]
struct Placed {
    before: String,
    after: String,
    keys: Vec<Named>,
    at: i32,
}

/// What a key is called where keys are named: the message that names it in
/// the user's language, or its name as it is printed on it.
fn key_name(key: &Named, words: &Words) -> String {
    match *key {
        Named::Sign(_, Some(message), _) => words.say(message, &[]),
        Named::Sign(_, None, name) | Named::Printed(_, name) => name.to_owned(),
    }
}

/// How wide `keys` are drawn as keys in the line at the foot, side by side,
/// with a little room between them and after the last.
fn legend_keys_wide(text: &mut Text, theme: &Theme, keys: &[Named]) -> u32 {
    let key = theme.style(Part::LauncherLegendKey, States::NONE);
    let font = theme.font(Part::LauncherLegendKey, States::NONE);
    let tall = legend_key_tall(theme);
    let mut inside = |named: &Named| match *named {
        Named::Sign(..) => KEYCAP,
        Named::Printed(short, _) => text.measure(short, font),
    };
    // As every key is (`omorfos_ui::key`).
    keys.iter()
        .map(|named| omorfos_ui::key::width(&key, inside(named), tall) + LEGEND_KEYS_BETWEEN)
        .sum()
}

/// Draws `keys` as keys from `at`, in the middle of a line `high` tall from
/// `top`, each by its sign or by its name as printed on it. Says where the
/// last ends, with the room after it.
fn paint_legend_keys(
    canvas: &mut Canvas,
    (text, icons, scale): (&mut Text, &mut Icons, Scale),
    theme: &Theme,
    keys: &[Named],
    (at, top, high): (i32, i32, u32),
) -> i32 {
    let key = theme.style(Part::LauncherLegendKey, States::NONE);
    let font = theme.font(Part::LauncherLegendKey, States::NONE);
    let tall = legend_key_tall(theme);
    let down = top.saturating_add_unsigned(high.saturating_sub(tall) / 2);
    let mut at = at;
    for named in keys {
        let inside = match *named {
            Named::Sign(..) => KEYCAP,
            Named::Printed(short, _) => text.measure(short, font),
        };
        let boxed = (at, down, omorfos_ui::key::width(&key, inside, tall), tall);
        canvas.draw_box(boxed, &key);
        let (x, y, across, room) = omorfos_ui::key::inside(boxed, &key, inside);
        match *named {
            Named::Sign(sign, ..) => {
                let middle = y.saturating_add_unsigned(room.saturating_sub(KEYCAP) / 2);
                let pixels = scale.pixels(KEYCAP.cast_signed()).unsigned_abs();
                let drawn = icons.sign(sign, pixels, key.color).into_iter();
                drawn.for_each(|image| canvas.draw_image((x, middle, KEYCAP, KEYCAP), image));
            }
            Named::Printed(short, _) => {
                text.draw(canvas, short, (x, y, across, room), key.color, font);
            }
        }
        at = at.saturating_add_unsigned(boxed.2 + LEGEND_KEYS_BETWEEN);
    }
    at
}

/// How tall the chip of a mode's key is in `states`: the sign of the key,
/// or a line of the digit where that is taller, in its border and padding.
fn chip_tall(theme: &Theme, states: States) -> u32 {
    let key = theme.style(Part::LauncherModeKey, states);
    let line = theme.font(Part::LauncherModeKey, states).line();
    KEYCAP.max(line).saturating_add(key.inset().down())
}

/// How much of a row's `height` its name has, over what is said under it:
/// as much as their lines, `named` and `told` tall, are of the two.
fn name_room(height: u32, (named, told): (u32, u32)) -> u32 {
    height.saturating_mul(named) / named.saturating_add(told).max(1)
}

/// `share`, from 0 to 1, in thousandths.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share from 0 to 1, made a whole number from 0 to 1000"
)]
fn thousandths(share: f32) -> u16 {
    (share.clamp(0.0, 1.0) * 1000.0).round() as u16
}

/// A length in units, as a number to be scaled.
fn scale_of(length: u32) -> f32 {
    f32::from(u16::try_from(length).unwrap_or(u16::MAX))
}

/// The whole number of units nearest to `length`, which is no more than a
/// length that was one.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "no more than a length in units, and none less than nothing"
)]
fn whole_units(length: f32) -> u32 {
    length.max(0.0).round() as u32
}

/// `style` as a row is drawn in it: with the ground of a row not lit if
/// its ground is drawn `apart`, as it slides from one row to another.
fn grounded(style: &Style, theme: &Theme, part: Part, apart: bool) -> Style {
    if !apart {
        return *style;
    }
    // Its ground, and the ring round the row lit, are drawn apart as they
    // slide: here, the row as it is unlit, with as much room inside its
    // edge, so that its words stay where they are.
    let plain = theme.style(part, States::NONE);
    Style {
        background: plain.background,
        border: plain.border,
        padding: plain.padding,
        ..*style
    }
}

/// The sign of `view`, before the field and in the row of modes.
const fn sign_of(view: View) -> Sign {
    match view {
        View::Mode(Mode::Programs) => Sign::Programs,
        View::Generic | View::Mode(_) => Sign::Search,
    }
}

/// The message that names `view` in the row of modes.
const fn says_of(view: View) -> &'static str {
    match view {
        View::Mode(Mode::Programs) => "launcher-mode-programs",
        View::Generic | View::Mode(_) => "launcher-mode-all",
    }
}

/// How wide a program's tile in the grid is under `theme`, with its margin.
fn tile_wide(theme: &Theme) -> u32 {
    let tile = theme.style(Part::LauncherTile, States::NONE);
    tile.min_width.saturating_add(tile.margin.across())
}

/// How far apart the lines of programs' tiles in the grid are under
/// `theme`: a tile's icon, half as wide as the room inside its padding,
/// the room under that, and a line for its name, with its border, padding
/// and margin, in whichever state that is tallest, as lit, so that none is
/// cut.
fn tile_pitch(theme: &Theme) -> u32 {
    theme.most(|states| {
        let tile = theme.style(Part::LauncherTile, states);
        let font = theme.font(Part::LauncherTile, states);
        let room = tile.min_width.saturating_sub(tile.inset().across());
        let inside = (room / 2).saturating_add(UNDER).saturating_add(font.line());
        let tall = theme.tall(Part::LauncherTile, states, inside);
        tall.saturating_add(tile.margin.down())
    })
}

impl Picker {
    /// A launcher offering `apps`, in the order they are given, showing
    /// of each what `show` says, and reading sums as `numbers`, in the
    /// generic mode.
    #[must_use]
    pub fn new(apps: Vec<App>, show: Show, numbers: Numbers) -> Self {
        let mut picker = Self {
            programs: Programs::new(apps, show.descriptions),
            sums: Sums::new(numbers),
            show,
            field: Field::new(LONGEST),
            found: Vec::new(),
            chosen: 0,
            room: ROWS,
            across: COLUMNS,
            top: 0,
            dragging: false,
            pressing: Pressing::new(),
            view: View::Generic,
            listing: false,
            above: Above {
                hovered: false,
                room: true,
            },
            on_modes: None,
            pointed: None,
            drawn: None,
            slid: None,
            turned: None,
            faded: None,
            names: [String::new(), String::new()],
            key_names: KeyNames::Signs,
        };
        picker.speak(&Words::in_languages(&omorfos_i18n::LAUNCHER, &[]));
        picker.search();
        picker
    }

    /// Shows `view`: everything, or one mode's own, the programs' as a
    /// grid, each program's icon over its name. Typing narrows either; in
    /// the grid the arrows walk it, and Left and Right move the cursor in
    /// what is typed once there is something typed to move in.
    pub fn set_view(&mut self, view: View) {
        self.view = view;
        self.listing = false;
        self.on_modes = None;
        self.search();
    }

    /// What is shown: everything, or one mode's own.
    #[must_use]
    pub const fn view(&self) -> View {
        self.view
    }

    /// What is kept of it once it closes, to be there again if it is
    /// opened soon (ADR 122): the mode, and what was typed in it, while
    /// anything is; with nothing typed, nothing, the mode with it.
    #[must_use]
    pub fn kept(&self) -> Option<(View, &str)> {
        let typed = self.field.text();
        (!typed.is_empty()).then_some((self.view, typed))
    }

    /// Takes up what was kept: the mode `view`, if it is one it has, and
    /// `typed`, all of it chosen, so that what is typed next takes its
    /// place and Enter does again what it did.
    pub fn take_up(&mut self, view: View, typed: &str) {
        if self.views().any(|offered| offered == view) {
            self.set_view(view);
        }
        self.change(Edit::Type(typed.to_owned()));
        self.change(Edit::All);
    }

    /// Whether what is found is shown as a grid, as the programs' mode is.
    const fn grid(&self) -> bool {
        matches!(self.view, View::Mode(Mode::Programs))
    }

    /// How the launcher is laid out under `theme`.
    fn layout(&self, theme: &Theme) -> Layout {
        let width = self.drawn.map(|(width, _)| width);
        Layout::across(theme, self.grid().then_some(self.across), width)
    }

    /// Draws it `size` large, as it is on its way to the size it is going
    /// to, or as large as it is with none.
    pub const fn draw_at(&mut self, size: Option<(u32, u32)>) {
        self.drawn = size;
    }

    /// Where the lit row is in the list as a whole, from the top left of
    /// its first line, however far it is scrolled: what its ground slides
    /// to as another is lit. None while no row is lit.
    #[must_use]
    pub fn lit_place(&self, theme: &Theme) -> Option<(i32, i32)> {
        let layout = self.layout(theme);
        let lit = self.listing && self.chosen < self.count();
        let (line, column) = lit.then(|| self.line_of(self.chosen))?;
        let above = (0..line).map(|line| self.line_height(&layout, line));
        let down = above.fold(0, u32::saturating_add);
        let across = u32::try_from(column).unwrap_or(u32::MAX);
        let across = if self.grid() {
            across.saturating_mul(layout.cell())
        } else {
            0
        };
        Some((across.cast_signed(), down.cast_signed()))
    }

    /// Draws the lit row's ground at `place` in the list as a whole, as it
    /// slides there, rather than under the row lit; or under it, with
    /// none.
    pub const fn slide_lit(&mut self, place: Option<(i32, i32)>) {
        self.slid = place;
    }

    /// Names the modes in the row of modes in the language of `words`.
    pub fn speak(&mut self, words: &Words) {
        let name = |view| words.say(says_of(view), &[]);
        self.names = [name(View::Generic), name(View::Mode(Mode::Programs))];
    }

    /// Draws a key that has a sign by its sign, or by its name, as `names`
    /// says, as `appearance.key_names` does everywhere.
    pub const fn name_keys(&mut self, names: KeyNames) {
        self.key_names = names;
    }

    /// The name of `view` in the row of modes.
    fn name_of(&self, view: View) -> &str {
        let [all, programs] = &self.names;
        match view {
            View::Mode(Mode::Programs) => programs,
            View::Generic | View::Mode(_) => all,
        }
    }

    /// Draws the field's sign turning from the sign of `from`'s view into
    /// the one shown, as far as the share given, from 0 to 1; or the one
    /// shown alone, with none.
    pub fn turn_sign(&mut self, from: Option<(View, f32)>) {
        self.turned = from.map(|(view, share)| (view, thousandths(share)));
    }

    /// Draws what the mode shows as far faded in as the share given, from
    /// 0 to 1, over the launcher and its field; or wholly, with none.
    pub fn fade_in(&mut self, share: Option<f32>) {
        self.faded = share.map(thousandths);
    }

    /// Draws the lit row's ground where it has slid to, if it is sliding,
    /// within the lines in sight and no further; and on it, in the list,
    /// the key of Enter, which goes where the ground goes (#277).
    fn paint_slid(
        &self,
        (canvas, text, icons): (&mut Canvas, &mut Text, &mut Icons),
        layout: &Layout,
        (theme, scale): (&Theme, Scale),
    ) {
        let Some((across, down)) = self.slid.filter(|_| self.listing) else {
            return;
        };
        let (line, column) = self.line_of(self.chosen);
        let (part, (_, _, wide, tall)) = if self.grid() {
            (Part::LauncherTile, layout.tile(0, column))
        } else if line == self.head().0 && self.head().1 > 0 {
            (Part::LauncherTop, self.line_area(layout, line))
        } else {
            (Part::LauncherItem, self.line_area(layout, line))
        };
        let style = theme.style(part, States::NONE.with(State::Active));
        let (left, top, width) = layout.list;
        let scrolled = (0..self.first()).map(|line| self.line_height(layout, line));
        let scrolled = scrolled.fold(0, u32::saturating_add).cast_signed();
        let at = (
            left.saturating_add(across),
            top.saturating_add(down - scrolled),
        );
        let area = inset((at.0, at.1, wide, tall), style.margin);
        let sight = self.first()..self.first() + self.shown();
        let shown = sight.map(|line| self.line_height(layout, line));
        let within = (left, top, width, shown.fold(0, u32::saturating_add));
        canvas.draw_box_within(area, &style, (within, 0));
        // The key, while the whole of the ground is in sight and Enter
        // takes the row it slides to.
        let (_, low, _, high) = within;
        let inside =
            at.1 >= low && at.1.saturating_add_unsigned(tall) <= low.saturating_add_unsigned(high);
        if part != Part::LauncherTile && inside && self.on_modes.is_none() {
            let lit = States::NONE.with(State::Active);
            let room = inset(area, style.inset());
            self.paint_enter((canvas, text, icons), (theme, scale), (lit, room), true);
        }
    }

    /// The sources of what is shown: every one that is on, or the mode's.
    fn sources(&self) -> Vec<&dyn Source> {
        let sums = self.show.sums.then_some(&self.sums as &dyn Source);
        let programs = Some(&self.programs as &dyn Source);
        match self.view {
            View::Generic => sums.into_iter().chain(programs).collect(),
            View::Mode(_) => programs.into_iter().collect(),
        }
    }

    /// Goes to the mode numbered `number`, the first and on of those built
    /// in the configuration's order, or with 0 to the generic one; a number
    /// no mode has does nothing.
    fn go_to(&mut self, number: u8) {
        let view = self.views().nth(usize::from(number));
        if let Some(view) = view {
            self.set_view(view);
        }
    }

    /// Every view there is to go to, in the order of their numbers: the
    /// generic one, and those built in the configuration's order.
    fn views(&self) -> impl Iterator<Item = View> + '_ {
        let built = self.show.order.modes().filter(|mode| BUILT.contains(mode));
        std::iter::once(View::Generic).chain(built.map(View::Mode))
    }

    /// Whether the row of modes is shown: while the pointer is over the
    /// launcher and nothing is typed, and while the keyboard is on it.
    /// Whether the line at the foot that says what the keys do is shown:
    /// while something is listed, or nothing matches what is typed.
    fn legend_shown(&self) -> bool {
        self.count() > 0 || self.nothing()
    }

    /// What the line at the foot says, in order: each key with the message
    /// that says what it does, the keys of the first drawn together. While
    /// the keyboard is on the modes, what the keys do there.
    fn legend(&self) -> Vec<(Vec<Named>, &'static str)> {
        if self.on_modes.is_some() {
            return vec![
                (vec![ENTER_KEY], "launcher-legend-go"),
                (vec![LEFT_KEY, RIGHT_KEY], "launcher-legend-move"),
                (vec![ESCAPE_KEY], "launcher-legend-back"),
            ];
        }
        let mut said = Vec::new();
        // Enter, on what it takes, while something is found.
        let taken = self.found.get(if self.listing { self.chosen } else { 0 });
        if let Some((_, found)) = taken {
            let does = match found.does {
                Does::Copy(_) => "launcher-legend-copy",
                Does::Spawn(_) => "launcher-legend-open",
            };
            said.push((vec![ENTER_KEY], does));
        }
        // The arrows, while there is something to move among, as they move:
        // all four where they walk the grid, up and down where the list has
        // the keyboard, and Down alone, which takes it there, while what is
        // typed has it and Left and Right move in that.
        if self.count() > 0 {
            let arrows = if self.walks() && self.grid() {
                vec![UP_KEY, DOWN_KEY, LEFT_KEY, RIGHT_KEY]
            } else if self.walks() {
                vec![UP_KEY, DOWN_KEY]
            } else {
                vec![DOWN_KEY]
            };
            said.push((arrows, "launcher-legend-move"));
        }
        // Escape: takes away what is typed, or with nothing typed in a mode
        // goes back to everything.
        let escape = if self.field.text().is_empty() {
            "launcher-legend-all"
        } else {
            "launcher-legend-clear"
        };
        said.push((vec![ESCAPE_KEY], escape));
        said
    }

    /// Whether the modes are shown, over the launcher: while the pointer
    /// is over the launcher or them, whatever is typed, and while the
    /// keyboard is on them, where the screen has room for them (ADR 123).
    fn modes_shown(&self) -> bool {
        self.above.room && (self.on_modes.is_some() || self.above.hovered)
    }

    /// Takes in that the pointer has moved over the launcher or its modes,
    /// or has left both, which shows or hides the modes. Returns whether
    /// that changed anything.
    pub const fn hover(&mut self, over: bool) -> bool {
        let was = self.above.hovered;
        self.above.hovered = over;
        if !over {
            self.pointed = None;
        }
        was != over
    }

    /// Takes in where the pointer is over the modes, in their own units
    /// from their top left, or that it is not over them, which marks the
    /// mode it is over. `text` measures the modes' names. Returns whether
    /// that changed anything.
    pub fn point_modes(&mut self, at: Option<(i32, i32)>, theme: &Theme, text: &mut Text) -> bool {
        let was = self.pointed;
        self.pointed = at.and_then(|(x, y)| self.mode_at(x, y, theme, text));
        was != self.pointed
    }

    /// The mode whose button a point of the row of modes is on, if the
    /// modes are shown and the point is on one.
    fn mode_at(&self, x: i32, y: i32, theme: &Theme, text: &mut Text) -> Option<View> {
        let on = |(left, top, wide, tall): Area| {
            let across = x.checked_sub(left).and_then(|x| u32::try_from(x).ok());
            let down = y.checked_sub(top).and_then(|y| u32::try_from(y).ok());
            across.is_some_and(|x| x < wide) && down.is_some_and(|y| y < tall)
        };
        let mut places = self.mode_glasses(theme, text).into_iter();
        places
            .find(|place| on(place.button))
            .map(|place| place.view)
    }

    /// Where the button for `view` is in the row of modes, while they are
    /// shown. `text` measures the modes' names.
    pub fn mode_area(&self, view: View, theme: &Theme, text: &mut Text) -> Option<Area> {
        let mut places = self.mode_glasses(theme, text).into_iter();
        places
            .find(|place| place.view == view)
            .map(|place| place.button)
    }

    /// Each mode in the row of modes, left to right, on glass of its own 8
    /// from the next's, each on a surface of its own (ADR 123),
    /// its button as wide as its sign, its name and its digit side by side;
    /// none while they are not shown. `text` measures the modes' names.
    #[must_use]
    pub fn mode_glasses(&self, theme: &Theme, text: &mut Text) -> Vec<ModeGlass> {
        if !self.modes_shown() {
            return Vec::new();
        }
        let ((left, top, _, tall), side) = modes_row(theme);
        let around = theme.style(Part::LauncherModes, States::NONE).inset();
        let style = theme.style(Part::LauncherMode, States::NONE);
        let font = theme.font(Part::LauncherMode, States::NONE);
        let mut across = 0_i32;
        let mut places = Vec::new();
        for (number, view) in self.views().enumerate() {
            let name = text.measure(self.name_of(view), font);
            let wide = style.inset().across().saturating_add(side);
            let wide = wide.saturating_add(BESIDE).saturating_add(name);
            // And its key, unless the theme leaves it out.
            let key = theme.style(Part::LauncherModeKey, States::NONE);
            let key_font = theme.font(Part::LauncherModeKey, States::NONE);
            let digit = text.measure(&number.to_string(), key_font);
            let chip = key.inset().across().saturating_add(KEYCAP + KEYS_BETWEEN);
            let keys = CHIP_APART.saturating_add(chip).saturating_add(digit);
            let wide = wide.saturating_add(if key.displayed { keys } else { 0 });
            let glass = (
                across,
                0,
                wide.saturating_add(around.across()),
                tall.saturating_add(around.down()),
            );
            let button = (across.saturating_add(left), top, wide, tall);
            places.push(ModeGlass {
                view,
                number,
                glass,
                button,
            });
            across = across.saturating_add_unsigned(glass.2.saturating_add(APART));
        }
        places
    }

    /// How large the row of modes is over the launcher, in units of
    /// layout, if they are shown: as wide as their glasses with the room
    /// between them, and as tall as one.
    #[must_use]
    pub fn modes_size(&self, theme: &Theme, text: &mut Text) -> Option<(u32, u32)> {
        let places = self.mode_glasses(theme, text);
        let last = places.last()?.glass;
        let wide = last.0.saturating_add_unsigned(last.2).unsigned_abs();
        Some((wide, last.3))
    }

    /// Lists as many rows as fit in half of a screen `across` units wide
    /// and `height` tall, under `theme`, and one at least; and has the grid
    /// as many programs to a line as fit across it, up to six, and one at
    /// least, so that it is never wider than its screen for want of fewer.
    pub fn fit(&mut self, theme: &Theme, (across, height): (u32, u32)) {
        let launcher = theme.style(Part::Launcher, States::NONE);
        let room = across.saturating_sub(launcher.inset().across());
        let fit = room / tile_wide(theme).max(1);
        let fit = usize::try_from(fit).unwrap_or(usize::MAX).clamp(1, COLUMNS);
        let had = std::mem::replace(&mut self.across, fit);
        let layout = self.layout(theme);
        // The field over the rows, and the line at the foot under them.
        let above = layout.bare.saturating_add(layout.under);
        let above = above.saturating_add(layout.legend);
        let room = (height / 2).saturating_sub(above) / layout.pitch.max(1);
        self.room = usize::try_from(room).unwrap_or(usize::MAX).max(1);
        self.top = self.top.min(self.last_top());
        // The program lit is on another line of a grid with more or fewer
        // to a line: it is kept in sight. Not otherwise, as this is asked
        // each time the launcher is drawn, nor while the field has the
        // keyboard, as the wheel may have scrolled the first out of sight.
        if had != self.across && self.listing {
            self.follow();
        }
        // The modes, and the room the theme keeps under them, over the
        // launcher's top.
        self.above.room = self.top(theme, height) >= layout.modes;
    }

    /// How large the launcher is under `theme`, in units of layout: as
    /// tall as the rows it lists, up to as many as it has room for.
    #[must_use]
    pub fn size(&self, theme: &Theme) -> (u32, u32) {
        let layout = Layout::across(theme, self.grid().then_some(self.across), None);
        let modes = if self.legend_shown() {
            layout.legend
        } else {
            0
        };
        let tall = self.tall(&layout).saturating_add(modes);
        (layout.width, layout.bare.saturating_add(tall))
    }

    /// How tall what is shown under the field is: each line in sight, as
    /// tall as it is, or one to say that nothing matches.
    fn tall(&self, layout: &Layout) -> u32 {
        let shown = self.first()..self.first() + self.shown();
        let lines = shown.map(|line| self.line_height(layout, line));
        let tall = lines.fold(0, u32::saturating_add);
        let tall = if self.nothing() { layout.pitch } else { tall };
        // Parted from the field by its margin, if there is anything.
        if tall == 0 {
            0
        } else {
            tall.saturating_add(layout.under)
        }
    }

    /// How tall line `line` is: a heading's, the top hit's, or a row's.
    fn line_height(&self, layout: &Layout, line: usize) -> u32 {
        let (lead, top, _) = self.head();
        // The heading at the top of what is in sight leaves out the margin
        // above it, wherever the list is scrolled to, so that a heading and
        // the row under it are as tall together at the top as they were.
        if self.is_heading(line) && line == self.first() {
            layout.first_heading
        } else if self.is_heading(line) {
            layout.heading
        } else if top > 0 && line == lead {
            layout.top
        } else {
            layout.pitch
        }
    }

    /// The room for line `line`, of those in sight.
    fn line_area(&self, layout: &Layout, line: usize) -> Area {
        let (left, top, width) = layout.list;
        let above = (self.first()..line).map(|line| self.line_height(layout, line));
        let down = above.fold(0, u32::saturating_add);
        let tall = self.line_height(layout, line);
        (left, top.saturating_add_unsigned(down), width, tall)
    }

    /// How far from the top of a screen `height` units tall the launcher
    /// is put: where the list would be in the middle with every row it
    /// has room for, so that the text field stays where it is however
    /// many rows are listed, and in whichever mode.
    #[must_use]
    pub fn top(&self, theme: &Theme, height: u32) -> u32 {
        let list = Layout::across(theme, None, None);
        let above = list.bare.saturating_add(list.under);
        let rows = (height / 2).saturating_sub(above) / list.pitch.max(1);
        let rows = usize::try_from(rows).unwrap_or(usize::MAX).max(1);
        let (_, _, _, tallest) = list.whole(rows);
        height.saturating_sub(tallest) / 2
    }

    /// How many lines are shown: one, to say so, when nothing matches
    /// what is typed.
    fn shown(&self) -> usize {
        self.lines().min(self.room).max(usize::from(self.nothing()))
    }

    /// Whether something is typed, and nothing matches it.
    fn nothing(&self) -> bool {
        self.count() == 0 && !self.field.text().is_empty()
    }

    /// The furthest down the list can be scrolled: its last line at the
    /// bottom.
    fn last_top(&self) -> usize {
        self.lines().saturating_sub(self.room)
    }

    /// Scrolls the list `rows` lines down, or up if it is less than none,
    /// as far as it goes, the chosen program kept in sight: the same while
    /// it is in sight, and else the nearest that is. Says whether it moved.
    pub fn scroll(&mut self, rows: isize) -> bool {
        let top = self.top.saturating_add_signed(rows).min(self.last_top());
        let moved = top != self.top;
        self.top = top;
        // The program lit, if the programs have the keyboard, stays in
        // sight; with the field's, Enter still starts the first.
        if self.listing {
            let last = (self.top + self.room).min(self.lines()).saturating_sub(1);
            let (line, column) = self.line_of(self.chosen);
            let line = line.max(self.top).min(last);
            // Kept to a heading, it is the program beside it in sight.
            let line = match self.is_heading(line) {
                true if line == self.top => line + 1,
                true => line.saturating_sub(1),
                false => line,
            };
            self.chosen = self.nearest(line, column);
        }
        moved
    }

    /// How many programs a line has: one in the list, more in the grid.
    const fn columns(&self) -> usize {
        if self.grid() { self.across } else { 1 }
    }

    /// How many lines there are: in the generic mode the heading over
    /// the top hit, the top hit's alone, and a heading over the rest if
    /// there are more; then the rest, as many to a line as there are
    /// columns.
    fn lines(&self) -> usize {
        let (lead, top, heading) = self.head();
        lead + top + heading + (self.found.len() - top).div_ceil(self.columns())
    }

    /// Which line the row `row` is on, and how far across it.
    fn line_of(&self, row: usize) -> (usize, usize) {
        let (lead, top, heading) = self.head();
        row.checked_sub(top).map_or((lead + row, 0), |rest| {
            let columns = self.columns();
            (lead + top + heading + rest / columns, rest % columns)
        })
    }

    /// The row `column` places across line `line`, if one is there: none
    /// on a heading. The top hit has a line to itself, all the way across.
    fn row_on(&self, line: usize, column: usize) -> Option<usize> {
        let (lead, top, heading) = self.head();
        let rest = line.checked_sub(lead + top + heading);
        let row = rest.map_or(0, |line| top + line * self.columns() + column);
        Some(row).filter(|row| !self.is_heading(line) && *row < self.count())
    }

    /// Whether line `line` is a heading's: over the top hit, or over what
    /// follows it.
    fn is_heading(&self, line: usize) -> bool {
        let (lead, top, heading) = self.head();
        (lead > 0 && line == 0) || (heading > 0 && line == lead + top)
    }

    /// The row on line `line` nearest `column` places across it: the
    /// last of a line that does not reach so far.
    fn nearest(&self, line: usize, column: usize) -> usize {
        let mut columns = (0..=column).rev();
        let found = columns.find_map(|column| self.row_on(line, column));
        found.unwrap_or(self.chosen)
    }

    /// Chooses the program `by` lines down, or up if less than none, as
    /// near the same place across as the line has one.
    fn move_lines(&mut self, by: isize) {
        // Past the last line there is nothing near, and the same stays
        // chosen.
        let (line, column) = self.line_of(self.chosen);
        let mut line = line.saturating_add_signed(by);
        // A heading is gone past, to what is beyond it.
        if self.is_heading(line) {
            line = line.saturating_add_signed(by);
        }
        self.chosen = self.nearest(line, column);
        self.follow();
    }

    /// Whether Left and Right walk the programs: when they have the
    /// keyboard, and in the grid while nothing is typed for them to move
    /// the cursor in.
    fn walks(&self) -> bool {
        self.listing || (self.grid() && self.field.text().is_empty())
    }

    /// What has been typed.
    #[must_use]
    pub fn query(&self) -> &str {
        self.field.text()
    }

    /// The names of the programs that match what has been typed, best
    /// first.
    pub fn matches(&self) -> impl Iterator<Item = &str> {
        let programs = self
            .found
            .iter()
            .filter(|(section, _)| *section == Section::Programs);
        programs.map(|(_, found)| found.name.as_str())
    }

    /// How many lines come before the rest: in the generic mode, the
    /// heading's over the top hit and the top hit's, the first found, a
    /// sum's answer if there is one; and the heading's over what is found
    /// after it, if anything is.
    fn head(&self) -> (usize, usize, usize) {
        let generic = matches!(self.view, View::Generic);
        let top = usize::from(generic && !self.found.is_empty());
        (top, top, usize::from(generic && self.found.len() > 1))
    }

    /// How many rows the list has.
    fn count(&self) -> usize {
        self.found.len()
    }

    /// The name of the program that would be started, or the answer that
    /// would be copied, if there is either.
    #[must_use]
    pub fn chosen(&self) -> Option<&str> {
        self.found
            .get(self.chosen)
            .map(|(_, found)| match &found.does {
                Does::Copy(answer) => answer.as_str(),
                Does::Spawn(_) => found.name.as_str(),
            })
    }

    /// Takes a key.
    pub fn key(&mut self, key: Key) -> Outcome {
        if let Some(on) = self.on_modes
            && let Some(outcome) = self.key_on_modes(on, &key)
        {
            return outcome;
        }
        match key {
            Key::Edit(Edit::Move {
                way,
                reach: Reach::Character,
                choosing: false,
            }) if self.walks() => {
                // The first arrow from the field lights the first program.
                if self.listing {
                    let last = self.count().saturating_sub(1);
                    self.chosen = match way {
                        Way::Back => self.chosen.saturating_sub(1),
                        Way::On => (self.chosen + 1).min(last),
                    };
                    self.follow();
                } else {
                    self.listing = self.count() > 0;
                }
            }
            // Whatever is done to what is typed gives it the keyboard.
            Key::Text(text) => self.change(Edit::Type(text)),
            Key::Edit(edit) => self.change(edit),
            Key::All => self.change(Edit::All),
            Key::Copy => return self.copy(false),
            Key::Cut => return self.copy(true),
            // Up from what is typed takes the keyboard to the modes over
            // the launcher, where there is room for them (ADR 123).
            Key::Up if !self.listing => {
                if self.above.room {
                    self.on_modes = Some(self.view);
                }
            }
            // Up from the first line gives what is typed the keyboard
            // back.
            Key::Up if self.line_of(self.chosen).0 <= self.head().0 => {
                self.give_field_the_keyboard();
            }
            Key::Up => self.move_lines(-1),
            // Down from the field lights the first program, if there is
            // one, and goes on from there, stopping at the last line.
            Key::Down if self.listing => self.move_lines(1),
            Key::Down => self.listing = self.count() > 0,
            Key::Enter => return self.start(),
            // Escape takes away what is typed first (ADR 122); then, in a
            // mode, it goes back to everything, and only there closes the
            // launcher, with nothing in it to keep.
            Key::Escape if !self.field.text().is_empty() => {
                self.change(Edit::All);
                self.change(Edit::Remove {
                    way: Way::Back,
                    reach: Reach::Character,
                });
            }
            Key::Escape if self.view != View::Generic => self.set_view(View::Generic),
            Key::Escape => return Outcome::Close,
            Key::Mode(number) => self.go_to(number),
        }
        Outcome::Stay
    }

    /// Takes a key while the keyboard is on the mode `on` among the modes:
    /// Left and Right walk the modes, Enter goes to the one it is on, and
    /// Down and Escape go back to the field. Anything else, as typing, is
    /// for the field, which takes the keyboard back: None for those.
    fn key_on_modes(&mut self, on: View, key: &Key) -> Option<Outcome> {
        match key {
            Key::Edit(Edit::Move {
                way,
                reach: Reach::Character,
                choosing: false,
            }) => {
                let views: Vec<View> = self.views().collect();
                let at = views.iter().position(|view| *view == on).unwrap_or(0);
                let next = match way {
                    Way::Back => at.saturating_sub(1),
                    Way::On => at.saturating_add(1),
                };
                self.on_modes = views.get(next).copied().or(Some(on));
            }
            Key::Enter => self.set_view(on),
            Key::Down | Key::Escape => self.give_field_the_keyboard(),
            Key::Up => {}
            _ => return None,
        }
        Some(Outcome::Stay)
    }

    /// Takes a key that is held, again: as [`Picker::key`], but Up does
    /// not go on from what is typed to the modes, which only a key pressed
    /// anew reaches, so that Up held stops at the field, as Down held stops
    /// at the last row.
    pub fn key_again(&mut self, key: Key) -> Outcome {
        if matches!(key, Key::Up) && !self.listing && self.on_modes.is_none() {
            return Outcome::Stay;
        }
        self.key(key)
    }

    /// Chooses the program whose row a point of the launcher is on, if it
    /// is on one, as when the pointer moves over it. Returns whether that
    /// changed anything.
    pub fn point(&mut self, x: i32, y: i32, theme: &Theme) -> bool {
        let over = self.row_at(x, y, theme);
        let changed = over.is_some_and(|row| !self.listing || row != self.chosen);
        self.chosen = over.unwrap_or(self.chosen);
        // Over a program, the programs have the keyboard, as after Down.
        self.listing |= over.is_some();
        changed
    }

    /// Gives what is typed the keyboard back: no program is lit, and the
    /// first that matches is the one Enter starts.
    const fn give_field_the_keyboard(&mut self) {
        self.listing = false;
        self.on_modes = None;
        self.chosen = 0;
    }

    /// What a press at a point of the launcher is on, but for the field:
    /// a program's row, or with `modes` a mode, at a point of the modes.
    fn spot_at(
        &self,
        (x, y): (i32, i32),
        modes: bool,
        (theme, text): (&Theme, &mut Text),
    ) -> Option<Spot> {
        if modes {
            self.mode_at(x, y, theme, text).map(Spot::Mode)
        } else if self.on_escape((x, y), theme, text) {
            Some(Spot::Escape)
        } else {
            self.row_at(x, y, theme).map(Spot::Row)
        }
    }

    /// Takes the pointer moving to a point of the launcher while its
    /// button may be held: what it went down on is pressed while the
    /// pointer is on it.
    pub fn pressed_over(&mut self, x: i32, y: i32, theme: &Theme, text: &mut Text) {
        let spot = self.spot_at((x, y), false, (theme, text));
        self.pressing.moved(spot);
    }

    /// The same, at a point of the modes, or off them where `at` is none.
    pub fn pressed_over_modes(&mut self, at: Option<(i32, i32)>, theme: &Theme, text: &mut Text) {
        let spot = at.and_then(|at| self.spot_at(at, true, (theme, text)));
        self.pressing.moved(spot);
    }

    /// Takes the pointer's button going down at a point of the modes: on a
    /// mode, it holds that until the button is let go (ADR 113).
    pub fn click_modes(&mut self, x: i32, y: i32, theme: &Theme, text: &mut Text) {
        let spot = self.spot_at((x, y), true, (theme, text));
        self.pressing.press(spot);
    }

    /// Takes the pointer's button being let go at a point of the modes, or
    /// off them where `at` is none: on the mode it went down on, it goes
    /// to that mode, keeping what is typed.
    pub fn let_go_modes(&mut self, at: Option<(i32, i32)>, theme: &Theme, text: &mut Text) {
        self.release();
        let spot = at.and_then(|at| self.spot_at(at, true, (theme, text)));
        if let Some(Spot::Mode(view)) = self.pressing.release(spot) {
            self.set_view(view);
        }
    }

    /// Takes the pointer's button going down at a point of the launcher:
    /// in the field it puts the cursor there, and chooses what the pointer
    /// is then dragged over until it is let go; on a mode or a program's
    /// row it holds that until the button is let go (ADR 113).
    /// `text` measures what is typed.
    pub fn click(&mut self, x: i32, y: i32, theme: &Theme, text: &mut Text) -> Outcome {
        // Escape at the end of the field is pressed as it is let go.
        if self.on_escape((x, y), theme, text) {
            self.dragging = false;
            self.pressing.press(Some(Spot::Escape));
            return Outcome::Stay;
        }
        let (left, top, width, height) = self.layout(theme).input;
        let across = x.checked_sub(left).and_then(|x| u32::try_from(x).ok());
        let down = y.checked_sub(top).and_then(|y| u32::try_from(y).ok());
        self.dragging = across.is_some_and(|x| x < width) && down.is_some_and(|y| y < height);
        if self.dragging {
            self.give_field_the_keyboard();
            let at = self.place_at(x, text, theme);
            self.field.place(at, false);
            return Outcome::Stay;
        }
        let spot = self.spot_at((x, y), false, (theme, text));
        self.pressing.press(spot);
        Outcome::Stay
    }

    /// Takes the pointer's button being let go at a point of the launcher:
    /// on the mode it went down on it goes to that mode, on the program's
    /// row it went down on it starts that program, and anywhere else it
    /// does nothing.
    pub fn let_go(&mut self, x: i32, y: i32, theme: &Theme, text: &mut Text) -> Outcome {
        self.release();
        let spot = self.spot_at((x, y), false, (theme, text));
        match self.pressing.release(spot) {
            Some(Spot::Row(row)) => {
                self.chosen = row;
                self.start()
            }
            // As Escape: what is typed goes, and then the launcher closes.
            Some(Spot::Escape) => self.key(Key::Escape),
            Some(Spot::Mode(_)) | None => Outcome::Stay,
        }
    }

    /// Takes the pointer moving to a point of the launcher while it is
    /// held: pressed in the field, it chooses from where it was pressed to
    /// there. Returns whether that changed anything.
    pub fn drag(&mut self, x: i32, _: i32, theme: &Theme, text: &mut Text) -> bool {
        let at = self.dragging.then(|| self.place_at(x, text, theme));
        at.is_some_and(|at| self.field.place(at, true))
    }

    /// Takes the pointer being let go.
    pub const fn release(&mut self) {
        self.dragging = false;
    }

    /// Where what is typed is written: the field less its padding and its
    /// border.
    fn typed_area(&self, theme: &Theme, text: &mut Text) -> Area {
        let input = theme.style(Part::LauncherInput, States::NONE);
        let inside = inset(self.layout(theme).input, input.inset());
        // After the mode's sign, half as tall as the field, and the room
        // beside it; and short of Escape at its end, and the room before it.
        let (left, top, room, tall) = inset(inside, on_the_left(inside.3 / 2 + GAP));
        let (_, _, key, _) = self.escape_place(theme, text);
        (left, top, room.saturating_sub(key + GAP), tall)
    }

    /// Where Escape is drawn as a key at the right end of the field, in the
    /// middle of it down: by the name printed on it, or by its name where
    /// keys are named (ADR 123).
    fn escape_place(&self, theme: &Theme, text: &mut Text) -> Area {
        let input = theme.style(Part::LauncherInput, States::NONE);
        let (left, top, room, tall) = inset(self.layout(theme).input, input.inset());
        let key = theme.style(Part::LauncherInputKey, States::NONE);
        let font = theme.font(Part::LauncherInputKey, States::NONE);
        let name = self.escape_name();
        let high = font.line().saturating_add(key.inset().down());
        let wide = omorfos_ui::key::width(&key, text.measure(name, font), high);
        (
            left.saturating_add_unsigned(room.saturating_sub(wide)),
            top.saturating_add_unsigned(tall.saturating_sub(high) / 2),
            wide,
            high,
        )
    }

    /// What Escape is called in the field: as printed on it, or its name
    /// where keys are named.
    fn escape_name(&self) -> &'static str {
        if self.key_names == KeyNames::Words {
            ESCAPE.1
        } else {
            ESCAPE.0
        }
    }

    /// Whether `x`, `y` is on Escape at the end of the field: as far down
    /// as the field goes, from a little before the key to the field's end,
    /// so that a press need not find the key itself.
    fn on_escape(&self, (x, y): (i32, i32), theme: &Theme, text: &mut Text) -> bool {
        let (_, field_top, field_wide, field_tall) = self.layout(theme).input;
        let (field_left, ..) = self.layout(theme).input;
        let (left, ..) = self.escape_place(theme, text);
        let across =
            left.saturating_sub_unsigned(GAP / 2)..field_left.saturating_add_unsigned(field_wide);
        let down = field_top..field_top.saturating_add_unsigned(field_tall);
        across.contains(&x) && down.contains(&y)
    }

    /// The first place in what is typed that is shown: where what comes
    /// before the cursor fits in the field from, as far back as it goes,
    /// so that the cursor is always in sight.
    fn first_shown(&self, text: &mut Text, theme: &Theme) -> usize {
        let (_, _, room, _) = self.typed_area(theme, text);
        let font = theme.font(Part::LauncherInput, States::NONE);
        let (typed, cursor) = (self.field.text(), self.field.cursor());
        let mut places = self.field.boundaries().take_while(|at| *at <= cursor);
        let fits = places.find(|at| text.measure(&typed[*at..cursor], font) < room);
        fits.unwrap_or(cursor)
    }

    /// The place in what is typed nearest a point `x` across the launcher,
    /// as it is shown.
    fn place_at(&self, x: i32, text: &mut Text, theme: &Theme) -> usize {
        let (left, ..) = self.typed_area(theme, text);
        let font = theme.font(Part::LauncherInput, States::NONE);
        let first = self.first_shown(text, theme);
        let typed = self.field.text();
        let across = i64::from(x) - i64::from(left);
        let places = self.field.boundaries().filter(|at| *at >= first);
        let far = |at: &usize| {
            let to = i64::from(text.measure(&typed[first..*at], font));
            (to - across).abs()
        };
        places.min_by_key(far).unwrap_or(first)
    }

    /// Does `edit` to what is typed, and lists what matches it if that
    /// changed.
    fn change(&mut self, edit: Edit) {
        self.give_field_the_keyboard();
        let before = self.field.text().to_owned();
        self.field.edit(edit);
        if self.field.text() != before {
            self.search();
        }
    }

    /// Asks for what is chosen of what is typed to be copied, if anything
    /// is, and takes it out if `cut`.
    fn copy(&mut self, cut: bool) -> Outcome {
        let chosen = self.field.chosen_text().map(str::to_owned);
        if cut && chosen.is_some() {
            self.change(Edit::Remove {
                way: Way::Back,
                reach: Reach::Character,
            });
        }
        chosen.map_or(Outcome::Stay, |text| Outcome::Ask(Request::Copy { text }))
    }

    /// Draws the launcher, with `scale` pixels to a unit of layout, and the
    /// field's cursor if it is in the `cursor` half of its blink. The
    /// icons of the programs in sight are looked up in `icons`, if icons
    /// are shown. A row that has just been chosen, or has just stopped
    /// being, is as far on its way to its new colours as `motion` has it.
    /// When nothing matches what is typed, it says so, in `words`.
    #[must_use]
    pub fn paint(
        &self,
        (text, words): (&mut Text, &Words),
        (theme, scale, cursor): (&Theme, Scale, bool),
        icons: &mut Icons,
        motion: &mut Motion,
    ) -> Canvas {
        let layout = self.layout(theme);
        let (width, height) = self.drawn.unwrap_or_else(|| self.size(theme));
        let whole = (0, 0, width, height);
        let mut canvas = Canvas::scaled(width, height, scale);
        canvas.draw_box(whole, &theme.style(Part::Launcher, States::NONE));

        let drawing = (&mut *text, words, &mut *icons, scale);
        self.paint_field(&mut canvas, drawing, theme, (layout.input, cursor));

        // What the mode shows, fading in as the mode changes, and drawn
        // as it is once it has.
        let look = (theme, scale);
        if let Some(share) = self.faded.filter(|share| *share < 1000) {
            let mut contents = Canvas::scaled(width, height, scale);
            self.paint_contents(&mut contents, (text, words), look, icons, motion);
            canvas.draw_over(&contents, f32::from(share) / 1000.0);
        } else {
            self.paint_contents(&mut canvas, (text, words), look, icons, motion);
        }
        canvas
    }

    /// Draws what the mode shows under the field: what is found, under its
    /// headings, or that nothing is, and the row of modes.
    fn paint_contents(
        &self,
        canvas: &mut Canvas,
        (text, words): (&mut Text, &Words),
        (theme, scale): (&Theme, Scale),
        icons: &mut Icons,
        motion: &mut Motion,
    ) {
        let layout = self.layout(theme);
        // Under an answer, what Enter does with it, whatever is shown of
        // the programs.
        let copies = words.say("enter-copies", &[]);
        let described = self.show.descriptions;
        let sight = self.first()..self.first() + self.room;
        self.paint_slid(
            (&mut *canvas, &mut *text, &mut *icons),
            &layout,
            (theme, scale),
        );
        let mut drawing = (&mut *canvas, &mut *text, &mut *icons, motion);
        for (row, (_, item)) in self.found.iter().enumerate() {
            let (line, column) = self.line_of(row);
            if !sight.contains(&line) {
                continue;
            }
            let place = line - self.first();
            // Lit only while the programs have the keyboard; its ground
            // drawn apart while it slides there.
            let lit = self.listing && row == self.chosen;
            let states = States::NONE.when(State::Active, lit);
            let states = (states, self.slid.is_some());
            // A row is the same row whichever program is in it.
            let key = u64::try_from(row).unwrap_or(u64::MAX);
            // The top hit is outlined as what Enter takes.
            let part = if line == self.head().0 && self.head().1 > 0 {
                Part::LauncherTop
            } else {
                Part::LauncherItem
            };
            let area = self.line_area(&layout, line);
            let theme = (theme, scale);
            let icon = item.icon.as_deref();
            // The key of Enter on what it takes: the row lit, or with what
            // is typed having the keyboard, the first (ADR 123); on none
            // while the modes have it, as Enter goes to a mode.
            let taken = if self.listing { self.chosen } else { 0 };
            let enter = self.on_modes.is_none() && row == taken;
            let area = (area, enter);
            match &item.does {
                Does::Copy(_) => {
                    let said = (item.name.as_str(), Some(copies.as_str()), None);
                    self.paint_row(&mut drawing, theme, (part, key, states), area, said);
                }
                Does::Spawn(_) if self.grid() => {
                    let area = layout.tile(place, column);
                    self.paint_tile(&mut drawing, theme, (key, states), area, item);
                }
                Does::Spawn(_) => {
                    let says = described.then_some(item.says.as_str());
                    let said = (item.name.as_str(), says, icon);
                    self.paint_row(&mut drawing, theme, (part, key, states), area, said);
                }
            }
        }
        // The headings in sight: over the top hit, and over what follows.
        let style = theme.style(Part::LauncherHeading, States::NONE);
        let font = theme.font(Part::LauncherHeading, States::NONE);
        for line in sight.filter(|line| self.is_heading(*line)) {
            // Inside its margin, but for the margin above the first in
            // sight.
            let margin = Edges {
                top: if line == self.first() {
                    0
                } else {
                    style.margin.top
                },
                ..style.margin
            };
            let area = inset(inset(self.line_area(&layout, line), margin), style.inset());
            let says = if line == 0 {
                "launcher-top-hit"
            } else {
                "launcher-programs"
            };
            text.draw(&mut *canvas, &words.say(says, &[]), area, style.color, font);
        }
        if self.nothing() {
            // Where the first program would be, as what a program says of
            // itself is written.
            let style = theme.style(Part::LauncherItem, States::NONE);
            let area = inset(inset(layout.row(0), style.margin), style.inset());
            let said = theme.style(Part::LauncherDescription, States::NONE);
            let font = theme.font(Part::LauncherDescription, States::NONE);
            let typed = [("typed", Value::Words(self.field.text()))];
            let nothing = words.say("nothing-matches", &typed);
            text.draw(&mut *canvas, &nothing, area, said.color, font);
        }
        if self.legend_shown() {
            self.paint_legend(&mut *canvas, (text, words), (icons, scale), theme);
        }
    }

    /// Draws the line at the foot that says what the keys do, under a
    /// hairline, and at its right how many are found, or with nothing
    /// typed in the mode of every program how many there are. A key in it
    /// is drawn as a key, or, where keys are named, written as its name in
    /// the words (ADR 123). What does not fit across it is left out.
    fn paint_legend(
        &self,
        canvas: &mut Canvas,
        (text, words): (&mut Text, &Words),
        (icons, scale): (&mut Icons, Scale),
        theme: &Theme,
    ) {
        let layout = self.layout(theme);
        let launcher = theme.style(Part::Launcher, States::NONE);
        let legend = theme.style(Part::LauncherLegend, States::NONE);
        let font = theme.font(Part::LauncherLegend, States::NONE);
        // From the launcher's border to its border, its padding the line's
        // own, so that its hairline runs from edge to edge (ADR 123).
        let (left, _, width) = layout.list;
        let edge = launcher.border.left.width;
        let across = width.saturating_add(launcher.padding.left + launcher.padding.right);
        let left = left
            .saturating_sub_unsigned(launcher.padding.left)
            .max(edge.cast_signed());
        let above = layout.bare.saturating_sub(launcher.inset().bottom);
        let top = above.saturating_add(self.tall(&layout)).cast_signed();
        let row = inset((left, top, across, layout.legend), legend.margin);
        canvas.draw_box(row, &legend);
        let (x, y, room, high) = inset(row, legend.inset());
        let end = x.saturating_add_unsigned(room);
        // How many, at the right, in the same words.
        let count = i64::try_from(self.count()).unwrap_or(i64::MAX);
        let how_many = if self.grid() && self.field.text().is_empty() {
            "launcher-legend-programs"
        } else {
            "launcher-legend-found"
        };
        let how_many = words.say(how_many, &[("count", Value::Number(count))]);
        // In a part of its own, its figures in a font of fixed width.
        let (status, status_font) = (
            theme.style(Part::LauncherLegendCount, States::NONE),
            theme.font(Part::LauncherLegendCount, States::NONE),
        );
        let counted = text.measure(&how_many, status_font);
        let counted_at = end.saturating_sub_unsigned(counted);
        let place = (counted_at, y, counted, high);
        text.draw(canvas, &how_many, place, status.color, status_font);
        // Each key and what it does, from the left, as far as there is room
        // before the count, a faint dot between one and the next.
        let dot = theme
            .style(Part::LauncherLegendSeparator, States::NONE)
            .color;
        let dot_wide = text.measure(LEGEND_DOT, font);
        for (index, placed) in self
            .legend_places((text, words), theme, (x, counted_at))
            .into_iter()
            .enumerate()
        {
            let mut at = placed.at;
            if index > 0 {
                let middle = LEGEND_APART.midpoint(dot_wide);
                let dotted = (at.saturating_sub_unsigned(middle), y, dot_wide, high);
                text.draw(canvas, LEGEND_DOT, dotted, dot, font);
            }
            let before_wide = text.measure(&placed.before, font);
            let before = (at, y, before_wide, high);
            text.draw(canvas, &placed.before, before, legend.color, font);
            at = at.saturating_add_unsigned(before_wide);
            let keys = (at, y, high);
            at = paint_legend_keys(canvas, (text, icons, scale), theme, &placed.keys, keys);
            let after_wide = text.measure(&placed.after, font);
            text.draw(
                canvas,
                &placed.after,
                (at, y, after_wide, high),
                legend.color,
                font,
            );
        }
    }

    /// Where each part of the line at the foot goes, from `x` across, as
    /// far as there is room before the count at `counted_at`: its words
    /// before its keys and after them, the keys drawn as keys if they are
    /// not named in the words, and where it begins. What does not fit is
    /// left out.
    fn legend_places(
        &self,
        (text, words): (&mut Text, &Words),
        theme: &Theme,
        (x, counted_at): (i32, i32),
    ) -> Vec<Placed> {
        let font = theme.font(Part::LauncherLegend, States::NONE);
        let named = self.key_names == KeyNames::Words;
        let mut places = Vec::new();
        let mut at = x;
        for (keys, does) in self.legend() {
            // Named in the words, the keys are in what is said; else it is
            // parted where they are drawn.
            let (before, after) = if named {
                let spoken: Vec<String> = keys.iter().map(|key| key_name(key, words)).collect();
                let key = spoken.join(" ");
                (
                    words.say(does, &[("key", Value::Words(&key))]),
                    String::new(),
                )
            } else {
                words.say_around_key(does)
            };
            let drawn = if named { Vec::new() } else { keys };
            let wide = text.measure(&before, font)
                + legend_keys_wide(text, theme, &drawn)
                + text.measure(&after, font);
            if at.saturating_add_unsigned(wide) > counted_at {
                break;
            }
            places.push(Placed {
                before,
                after,
                keys: drawn,
                at,
            });
            at = at.saturating_add_unsigned(wide.saturating_add(LEGEND_APART));
        }
        places
    }

    /// Draws the mode on `place`, one of [`Picker::mode_glasses`], for the
    /// surface of its own over the launcher: its glass, and on it its sign,
    /// its name and its digit, lit if it is the one shown, marked if the
    /// pointer is on it and ringed if the keyboard is (ADR 123).
    #[must_use]
    pub fn paint_mode(
        &self,
        place: &ModeGlass,
        text: &mut Text,
        (theme, scale): (&Theme, Scale),
        icons: &mut Icons,
    ) -> Canvas {
        let view = place.view;
        let (left, top, width, height) = place.glass;
        let mut canvas = Canvas::scaled(width, height, scale);
        let modes = theme.style(Part::LauncherModes, States::NONE);
        canvas.draw_box((0, 0, width, height), &modes);
        let (x, y, wide, tall) = place.button;
        let area = (x.saturating_sub(left), y.saturating_sub(top), wide, tall);
        let shown = view == self.view;
        let states = States::NONE
            .when(State::Active, shown)
            .when(State::Hovered, self.pointed == Some(view))
            .when(State::Focused, self.on_modes == Some(view));
        let style = theme.style(Part::LauncherMode, states);
        let font = theme.font(Part::LauncherMode, states);
        canvas.draw_box(area, &style);
        let (x, y, wide, tall) = inset(area, style.inset());
        let (_, side) = modes_row(theme);
        let down = y.saturating_add_unsigned(tall.saturating_sub(side) / 2);
        let pixels = scale.pixels(side.cast_signed()).unsigned_abs();
        let drawn = icons.sign(sign_of(view), pixels, style.color).into_iter();
        drawn.for_each(|image| canvas.draw_image((x, down, side, side), image));
        let after = side.saturating_add(BESIDE);
        let name = self.name_of(view);
        let at = (
            x.saturating_add_unsigned(after),
            y,
            wide.saturating_sub(after),
            tall,
        );
        text.draw(&mut canvas, name, at, style.color, font);
        // The key that goes to it in a chip, in its states, dim but on the
        // mode shown: the sign of the key held, and the digit; unless the
        // theme leaves it out.
        let key_states = states;
        let key = theme.style(Part::LauncherModeKey, key_states);
        if !key.displayed {
            return canvas;
        }
        let key_font = theme.font(Part::LauncherModeKey, key_states);
        let digit = place.number.to_string();
        let beyond = after.saturating_add(text.measure(name, font));
        let inner = KEYCAP + KEYS_BETWEEN + text.measure(&digit, key_font);
        let chip_wide = inner.saturating_add(key.inset().across());
        let chip_tall = chip_tall(theme, key_states);
        let chip = (
            x.saturating_add_unsigned(beyond.saturating_add(CHIP_APART)),
            y.saturating_add_unsigned(tall.saturating_sub(chip_tall) / 2),
            chip_wide,
            chip_tall,
        );
        canvas.draw_box(chip, &key);
        let (left, top, _, high) = inset(chip, key.inset());
        // The sign in the middle of the chip, which is as tall as a line of
        // the digit where that is taller than the sign.
        let sign_top = top.saturating_add_unsigned(high.saturating_sub(KEYCAP) / 2);
        let pixels = scale.pixels(KEYCAP.cast_signed()).unsigned_abs();
        // Super, held with a digit to go to a mode (ADR 125).
        let drawn = icons.sign(Sign::Super, pixels, key.color).into_iter();
        drawn.for_each(|image| canvas.draw_image((left, sign_top, KEYCAP, KEYCAP), image));
        let after_sign = left.saturating_add_unsigned(KEYCAP + KEYS_BETWEEN);
        let at = (after_sign, top, inner, high);
        text.draw(&mut canvas, &digit, at, key.color, key_font);
        canvas
    }

    /// Draws a row of the list at `place`: `name`, what it `says` under
    /// it if anything, and its icon beside them if icons are shown, with
    /// the colours of `states`, as far on their way as the row `key`'s are.
    fn paint_row(
        &self,
        (canvas, text, icons, motion): &mut Drawing<'_>,
        (theme, scale): (&Theme, Scale),
        (part, key, (states, apart)): (Part, u64, (States, bool)),
        (place, enter): (Area, bool),
        (name, says, icon): (&str, Option<&str>, Option<&str>),
    ) {
        let style = motion.style(theme, part, key, states);
        let mut drawn = grounded(&style, theme, part, apart);
        // The top hit is outlined as what Enter takes while nothing is lit,
        // and not while another row is, nor while the ground, which rings
        // it once there, slides to it or from it. Its line keeps its width,
        // so that nothing in it moves.
        if part == Part::LauncherTop && self.listing && (!states.has(State::Active) || apart) {
            let clear = |line: omorfos_config::Line| omorfos_config::Line {
                color: Color::rgba(0, 0, 0, 0),
                ..line
            };
            let border = drawn.border;
            drawn.border = Edges {
                top: clear(border.top),
                right: clear(border.right),
                bottom: clear(border.bottom),
                left: clear(border.left),
            };
        }
        let area = inset(place, style.margin);
        canvas.draw_box(area, &drawn);
        let mut room = inset(area, style.inset());
        if enter {
            // Drawn on the ground while that slides, which carries it; its
            // room kept here meanwhile, so that the words do not move.
            let drawn = !(apart && states.has(State::Active));
            let looks = (theme, scale);
            let wide = self.paint_enter((canvas, text, icons), looks, (states, room), drawn);
            room.2 = room.2.saturating_sub(wide.saturating_add(GAP));
        }
        if self.show.icons {
            // A square as tall as the row's two lines.
            let side = room.3;
            let square = (room.0, room.1, side, side);
            draw_icon(canvas, icons, (icon, square, scale), style.color);
            room = inset(room, on_the_left(side.saturating_add(GAP)));
        }
        let font = theme.font(part, states);
        if let Some(says) = says {
            // The name over what it says, each given room as its line is
            // tall: halves where the two are written alike.
            let (left, top, width, height) = room;
            let said_font = theme.font(Part::LauncherDescription, states);
            let over = name_room(height, (font.line(), said_font.line()));
            let under = (
                left,
                top.saturating_add_unsigned(over),
                width,
                height - over,
            );
            text.draw(canvas, name, (left, top, width, over), style.color, font);
            let said = motion.style(theme, Part::LauncherDescription, key, states);
            text.draw(canvas, says, under, said.color, said_font);
        } else {
            text.draw(canvas, name, room, style.color, font);
        }
    }

    /// Draws the key that Enter is at the right of `room`, in the middle
    /// of it from top to bottom, lit with its row if `states` say so: by
    /// its sign, or by its name where keys are named; or, unless `drawn`,
    /// only measures it. Says how wide it is.
    fn paint_enter(
        &self,
        (canvas, text, icons): (&mut Canvas, &mut Text, &mut Icons),
        (theme, scale): (&Theme, Scale),
        (states, room): (States, Area),
        drawn: bool,
    ) -> u32 {
        let lit = States::NONE.when(State::Active, states.has(State::Active));
        let key = theme.style(Part::LauncherItemKey, lit);
        let font = theme.font(Part::LauncherItemKey, lit);
        let named = self.key_names == KeyNames::Words;
        let inside = if named {
            text.measure(ENTER, font)
        } else {
            KEYCAP
        };
        let high = KEYCAP.max(font.line()).saturating_add(key.inset().down());
        let wide = omorfos_ui::key::width(&key, inside, high);
        if !drawn {
            return wide;
        }
        let (left, top, width, tall) = room;
        let boxed = (
            left.saturating_add_unsigned(width.saturating_sub(wide)),
            top.saturating_add_unsigned(tall.saturating_sub(high) / 2),
            wide,
            high,
        );
        canvas.draw_box(boxed, &key);
        let (x, y, across, down) = omorfos_ui::key::inside(boxed, &key, inside);
        if named {
            text.draw(canvas, ENTER, (x, y, across, down), key.color, font);
        } else {
            let middle = y.saturating_add_unsigned(down.saturating_sub(KEYCAP) / 2);
            let pixels = scale.pixels(KEYCAP.cast_signed()).unsigned_abs();
            let drawn = icons.sign(Sign::Enter, pixels, key.color).into_iter();
            drawn.for_each(|image| canvas.draw_image((x, middle, KEYCAP, KEYCAP), image));
        }
        wide
    }

    /// Draws a program's tile in the grid at `place`: its icon, if icons
    /// are shown, over its name in the middle, with the colours of
    /// `states`, as far on their way as the tile `key`'s are.
    fn paint_tile(
        &self,
        (canvas, text, icons, motion): &mut Drawing<'_>,
        (theme, scale): (&Theme, Scale),
        (key, (states, apart)): (u64, (States, bool)),
        place: Area,
        found: &Found,
    ) {
        let style = motion.style(theme, Part::LauncherTile, key, states);
        let area = inset(place, style.margin);
        canvas.draw_box(area, &grounded(&style, theme, Part::LauncherTile, apart));
        let (left, top, width, height) = inset(area, style.inset());
        // Half as wide as the room the theme makes a tile with, which the
        // line is as tall as, though a launcher wider than a line of them
        // gives each more: in the middle of that.
        let made = style.min_width.saturating_sub(style.inset().across());
        let side = width.min(made) / 2;
        if self.show.icons {
            let square = (
                left.saturating_add_unsigned((width - side) / 2),
                top,
                side,
                side,
            );
            let icon = found.icon.as_deref();
            draw_icon(canvas, icons, (icon, square, scale), style.color);
        }
        let below = side.saturating_add(UNDER);
        let line = (
            left,
            top.saturating_add_unsigned(below),
            width,
            height.saturating_sub(below),
        );
        let font = theme.font(Part::LauncherTile, states);
        text.draw_centered(canvas, &found.name, line, style.color, font);
    }

    /// Draws the field, at `field`, with what is typed in it as far as it
    /// is in sight, and what is chosen of it, or the cursor while it is in
    /// the `cursor` half of its blink.
    fn paint_field(
        &self,
        canvas: &mut Canvas,
        (text, words, icons, scale): (&mut Text, &Words, &mut Icons, Scale),
        theme: &Theme,
        (field, cursor): (Area, bool),
    ) {
        let input = theme.style(Part::LauncherInput, States::NONE);
        let font = theme.font(Part::LauncherInput, States::NONE);
        canvas.draw_box(field, &input);
        // The mode's sign before what is typed, in the middle of the field
        // down, and its words in the field while it is empty.
        let inside = inset(field, input.inset());
        let side = inside.3 / 2;
        let down = inside.1.saturating_add_unsigned((inside.3 - side) / 2);
        let square = (inside.0, down, side, side);
        let sign = sign_of(self.view);
        let says = match self.view {
            View::Mode(Mode::Programs) => "launcher-search-programs",
            View::Generic | View::Mode(_) => "launcher-search",
        };
        // Turning from the last mode's, that shrinks and fades as this one
        // grows from three fifths of its size and comes.
        let (from, share) = self.turned.map_or((None, 1.0), |(view, share)| {
            (Some(sign_of(view)), f32::from(share) / 1000.0)
        });
        let signs = from.map(|from| (from, 1.0 - share)).into_iter();
        for (sign, share) in signs.chain(std::iter::once((sign, share))) {
            let large = (0.6 + 0.4 * share) * scale_of(side);
            let large = whole_units(large);
            let room = side.saturating_sub(large) / 2;
            let square = inset(square, Edges::all(room));
            let pixels = scale.pixels(large.cast_signed()).unsigned_abs();
            let drawn = icons.sign(sign, pixels, input.color).into_iter();
            drawn.for_each(|image| canvas.draw_image(square, &image.faded(share)));
        }
        // Escape at its right end, drawn as a key.
        let key = theme.style(Part::LauncherInputKey, States::NONE);
        let key_font = theme.font(Part::LauncherInputKey, States::NONE);
        let escape = self.escape_place(theme, text);
        canvas.draw_box(escape, &key);
        let name = self.escape_name();
        let inside = omorfos_ui::key::inside(escape, &key, text.measure(name, key_font));
        text.draw(canvas, name, inside, key.color, key_font);
        let typed = self.typed_area(theme, text);
        if self.field.text().is_empty() {
            let said = theme.style(Part::LauncherDescription, States::NONE);
            let words = words.say(says, &[]);
            text.draw(canvas, &words, typed, said.color, font);
        }
        let (left, top, room, tall) = typed;
        // From where the cursor is in sight, what comes before it cut off.
        let first = self.first_shown(text, theme);
        let typed_in = self.field.text();
        let across = |text: &mut Text, at: usize| {
            text.measure(&typed_in[first..at.max(first)], font)
                .min(room.saturating_sub(1))
        };
        // Cut at the field's edge, never short: it is what scrolls.
        text.draw_cut(
            canvas,
            &typed_in[first..],
            typed,
            0..room,
            input.color,
            font,
        );
        let chosen = self.field.chosen();
        if !chosen.is_empty() {
            // What is chosen on what the theme marks it with, and no line
            // where the next character goes, as it goes in its place.
            let marked = theme.style(Part::LauncherSelection, States::NONE);
            let (start, end) = (across(text, chosen.start), across(text, chosen.end));
            let mark = (
                left.saturating_add_unsigned(start),
                top,
                end.saturating_sub(start),
                tall,
            );
            canvas.fill(mark, marked.ground());
            // The same line again, as far across as the mark, so that
            // every letter stands where it stood.
            let shown = &typed_in[first..];
            text.draw_cut(canvas, shown, typed, start..end, marked.color, font);
        } else if cursor && !self.listing && self.on_modes.is_none() {
            // A line where the next character will go, which stays in the
            // box however much has been typed; none while the programs
            // have the keyboard, nor while it blinks off.
            let margin = tall / 5;
            let caret = (
                left.saturating_add_unsigned(across(text, self.field.cursor())),
                top.saturating_add_unsigned(margin),
                1,
                tall.saturating_sub(margin * 2),
            );
            canvas.fill(caret, input.color);
        }
    }

    /// The first row listed.
    const fn first(&self) -> usize {
        self.top
    }

    /// Scrolls the list only as far as it takes to keep the chosen
    /// program's line in sight, as the arrows move it.
    fn follow(&mut self) {
        let (line, _) = self.line_of(self.chosen);
        let lowest = (line + 1).saturating_sub(self.room);
        // The top hit with its heading over it.
        let highest = if line == self.head().0 { 0 } else { line };
        self.top = self.top.min(highest).max(lowest);
    }

    /// Which of the programs that match is shown at a point, if any is.
    fn row_at(&self, x: i32, y: i32, theme: &Theme) -> Option<usize> {
        let layout = self.layout(theme);
        let (left, top, width) = layout.list;
        let across = u32::try_from(x.saturating_sub(left)).ok();
        let down = u32::try_from(y.saturating_sub(top)).ok();
        let inside = across.zip(down).filter(|(across, _)| *across < width);
        // The line whose room reaches down past the point, of those in
        // sight, each as tall as it is.
        let sight = self.first()..self.first() + self.room;
        let line = inside.and_then(|(_, down)| {
            let mut reach = 0;
            sight.clone().find(|line| {
                reach += self.line_height(&layout, *line);
                down < reach
            })
        });
        // What is left over past the last column is the last column's.
        let last = self.columns() - 1;
        let column =
            inside.and_then(|(across, _)| usize::try_from(across / layout.cell().max(1)).ok());
        let place = line.zip(column.map(|column| column.min(last)));
        place.and_then(|(line, column)| self.row_on(line, column))
    }

    /// Finds what matches what has been typed in each source shown, a
    /// sum's answer first and then the programs, as each ranks them. The
    /// first of all is the one Enter takes.
    fn search(&mut self) {
        let query = self.field.text();
        // With nothing typed, the mode that finds everything shows nothing.
        let empty = matches!(self.view, View::Generic) && query.is_empty();
        let found = self.sources().into_iter().flat_map(|source| {
            let section = source.section();
            source
                .find(query)
                .into_iter()
                .map(move |found| (section, found))
        });
        self.found = if empty { Vec::new() } else { found.collect() };
        self.chosen = 0;
        self.top = 0;
    }

    /// Asks for the chosen program to be started, or the chosen answer to
    /// be copied, if there is either.
    fn start(&self) -> Outcome {
        match self.found.get(self.chosen).map(|(_, found)| &found.does) {
            Some(Does::Copy(answer)) => Outcome::Start(Request::Copy {
                text: answer.clone(),
            }),
            Some(Does::Spawn(command)) => Outcome::Start(Request::Perform {
                action: json!({ "spawn": command }),
            }),
            None => Outcome::Stay,
        }
    }
}

/// What the launcher is drawn on and with: the canvas, what draws text,
/// the icons there are, and how far each row is on its way to its colours.
type Drawing<'a> = (&'a mut Canvas, &'a mut Text, &'a mut Icons, &'a mut Motion);

/// Draws the icon called `icon` in `square`, at `scale`, in `ink` where it
/// is drawn in one colour, if it is there to draw.
fn draw_icon(
    canvas: &mut Canvas,
    icons: &mut Icons,
    (icon, square, scale): (Option<&str>, Area, Scale),
    ink: Color,
) {
    let pixels = scale.pixels(square.2.cast_signed()).unsigned_abs();
    let icon = icon.and_then(|icon| icons.get(icon, pixels, ink));
    if let Some(icon) = icon {
        canvas.draw_image(square, icon);
    }
}

/// Room taken from the left of a box and from nowhere else.
const fn on_the_left(room: u32) -> Edges<u32> {
    Edges {
        left: room,
        ..Edges::NONE
    }
}

#[cfg(test)]
mod tests {

    use omorfos_config::Command;

    use super::*;

    /// A click as people make one: the button pressed and let go at one
    /// place, which acts as it is let go (ADR 113).
    fn clicked(picker: &mut Picker, x: i32, y: i32, theme: &Theme, text: &mut Text) -> Outcome {
        let _ = picker.click(x, y, theme, text);
        picker.let_go(x, y, theme, text)
    }

    /// Backspace, taking out the character before the cursor.
    const BACKSPACE: Key = Key::Edit(Edit::Remove {
        way: Way::Back,
        reach: Reach::Character,
    });

    /// Names alone, which most of what is tested here is easiest seen in,
    /// with sums worked out.
    const NAMES: Show = Show {
        icons: false,
        descriptions: false,
        sums: true,
        order: omorfos_config::ModeOrder::BUILT_IN,
        forget: omorfos_config::Bounded::clamped(60),
    };

    fn app(name: &str) -> App {
        App {
            name: name.to_owned(),
            command: vec![name.to_lowercase(), "--go".to_owned()],
            terminal: false,
            description: format!("A {} of sorts", name.to_lowercase()),
            icon: name.to_lowercase(),
        }
    }

    fn picker(names: &[&str]) -> Picker {
        let apps = names.iter().map(|name| app(name)).collect();
        Picker::new(apps, NAMES, Numbers::Point)
    }

    /// The launcher's picture under the built-in theme.
    fn painted(picker: &Picker) -> Canvas {
        let (theme, mut icons) = (Theme::default(), Icons::default());
        still(picker, &theme, Scale::ONE, &mut icons)
    }

    /// The launcher's picture with nothing on its way anywhere.
    fn still(picker: &Picker, theme: &Theme, scale: Scale, icons: &mut Icons) -> Canvas {
        let words = Words::in_languages(&omorfos_i18n::LAUNCHER, &[]);
        let text = (&mut Text::new(), &words);
        picker.paint(text, (theme, scale, true), icons, &mut Motion::new())
    }

    /// Where what is typed begins, across, and the middle of its line,
    /// down, under the built-in theme.
    fn field_at(theme: &Theme) -> (i32, i32) {
        let (left, top, _, tall) = several().typed_area(theme, &mut Text::new());
        (left, top + tall.cast_signed() / 2)
    }

    /// Where the line where the next character goes is drawn, across the
    /// middle of the field: what is drawn with it and not without.
    fn cursor(picker: &Picker) -> Vec<u32> {
        let theme = Theme::default();
        let words = Words::in_languages(&omorfos_i18n::LAUNCHER, &[]);
        let paint = |on: bool| {
            let text = (&mut Text::new(), &words);
            let look = (&theme, Scale::ONE, on);
            picker.paint(text, look, &mut Icons::default(), &mut Motion::new())
        };
        let (on, off) = (paint(true), paint(false));
        let (left, top, wide, tall) = picker.layout(&theme).input;
        let middle = top.unsigned_abs() + tall / 2;
        let columns = left.unsigned_abs()..left.unsigned_abs() + wide;
        columns
            .filter(|x| on.at(*x, middle) != off.at(*x, middle))
            .collect()
    }

    fn several() -> Picker {
        picker(&["Calculator", "Files", "Firefox", "Terminal", "Text Editor"])
    }

    /// The five of [`several`], every one found: what each says of itself,
    /// that it is one of sorts, looked through for what is typed. The
    /// first is the top hit, the rest under their heading.
    fn every() -> Picker {
        let names = ["Calculator", "Files", "Firefox", "Terminal", "Text Editor"];
        let show = Show {
            descriptions: true,
            ..NAMES
        };
        let mut picker = Picker::new(
            names.iter().map(|name| app(name)).collect(),
            show,
            Numbers::Point,
        );
        typed(&mut picker, "sorts");
        picker
    }

    fn typed(picker: &mut Picker, text: &str) {
        assert_eq!(picker.key(Key::Text(text.to_owned())), Outcome::Stay);
    }

    fn names_of(picker: &Picker) -> Vec<&str> {
        picker.matches().collect()
    }

    fn spawn(command: &[&str]) -> Outcome {
        Outcome::Start(Request::Perform {
            action: json!({ "spawn": command }),
        })
    }

    /// A colour as a canvas holds it: each of red, green and blue as much
    /// of itself as the colour is there at all.
    fn argb(color: Color) -> u32 {
        let share = |channel: u8| {
            let shared = (u16::from(channel) * u16::from(color.alpha) + 127) / 255;
            u8::try_from(shared).unwrap()
        };
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        u32::from_be_bytes([color.alpha, red, green, blue])
    }

    /// The colour a row is filled with when it is the chosen one: its
    /// tint over the launcher's glass, as it is drawn there.
    fn lit(theme: &Theme) -> u32 {
        lit_ground(theme, Part::LauncherItem)
    }

    /// The colour `part` is filled with when it is the chosen one, a row
    /// or a tile: its tint over the launcher's glass, as it is drawn there.
    fn lit_ground(theme: &Theme, part: Part) -> u32 {
        let chosen = States::NONE.with(State::Active);
        let mut canvas = Canvas::scaled(1, 1, Scale::ONE);
        canvas.fill(
            (0, 0, 1, 1),
            theme.style(Part::Launcher, States::NONE).background,
        );
        canvas.fill((0, 0, 1, 1), theme.style(part, chosen).background);
        canvas.at(0, 0)
    }

    /// The middle of the row `place` rows down the list, under the
    /// built-in theme.
    /// The middle of the line `place` lines down what is found in the
    /// mode that finds everything, with several found: the heading over
    /// the top hit, the top hit, the heading over the rest, and the rest.
    fn row(place: i32) -> (i32, i32) {
        let layout = Layout::new(&Theme::default());
        let (left, top, width) = layout.list;
        let height = |line: i32| match line {
            0 => layout.first_heading,
            2 => layout.heading,
            1 => layout.top,
            _ => layout.pitch,
        };
        let above: u32 = (0..place).map(height).sum();
        let middle = above + height(place) / 2;
        (left + (width / 2).cast_signed(), top + middle.cast_signed())
    }

    #[test]
    fn a_key_of_one_letter_in_the_foot_is_as_wide_as_one_of_a_sign() {
        let theme = Theme::default();
        let mut text = Text::new();
        let mut wide = |named: Named| legend_keys_wide(&mut text, &theme, &[named]);
        let sign = wide(ENTER_KEY);
        assert_eq!(wide(Named::Printed("A", "A")), sign, "a letter");
        assert_eq!(wide(Named::Printed("1", "1")), sign, "a digit");
        assert!(wide(Named::Printed("Esc", "Escape")) > sign, "a word");
    }

    #[test]
    fn nothing_is_offered_until_something_is_typed_but_in_the_grid_everything() {
        let picker = several();
        assert_eq!(picker.query(), "");
        assert_eq!(names_of(&picker).len(), 0);
        assert_eq!(picker.chosen(), None);
        let mut picker = several();
        picker.set_view(View::Mode(Mode::Programs));
        assert_eq!(names_of(&picker).len(), 5);
        assert_eq!(picker.chosen(), Some("Calculator"));
    }

    #[test]
    fn typing_leaves_the_programs_whose_names_have_what_was_typed() {
        let mut picker = several();
        typed(&mut picker, "t");
        // Those that begin with it, then those that have it.
        assert_eq!(names_of(&picker), ["Terminal", "Text Editor", "Calculator"]);
        typed(&mut picker, "E");
        assert_eq!(picker.query(), "tE");
        assert_eq!(
            names_of(&picker),
            ["Terminal", "Text Editor"],
            "whatever the case"
        );
        typed(&mut picker, "x");
        assert_eq!(names_of(&picker), ["Text Editor"]);
        typed(&mut picker, "q");
        assert_eq!(names_of(&picker), [""; 0]);
        assert_eq!(picker.chosen(), None);
    }

    #[test]
    fn backspace_takes_back_what_was_typed() {
        let mut picker = several();
        typed(&mut picker, "fi");
        assert_eq!(names_of(&picker), ["Files", "Firefox"]);
        typed(&mut picker, "r");
        assert_eq!(names_of(&picker), ["Firefox"]);
        assert_eq!(picker.key(BACKSPACE), Outcome::Stay);
        assert_eq!(names_of(&picker), ["Files", "Firefox"]);
        for _ in 0..5 {
            picker.key(BACKSPACE);
        }
        assert_eq!(picker.query(), "");
        assert_eq!(names_of(&picker).len(), 0, "nothing typed, nothing");
    }

    #[test]
    fn what_is_typed_is_edited_where_the_cursor_is_and_what_is_chosen_copied_or_cut() {
        let mut picker = several();
        typed(&mut picker, "fiefox");
        assert_eq!(names_of(&picker), Vec::<&str>::new());
        let left = Key::Edit(Edit::Move {
            way: Way::Back,
            reach: Reach::Character,
            choosing: false,
        });
        for _ in 0..4 {
            assert_eq!(picker.key(left.clone()), Outcome::Stay);
        }
        typed(&mut picker, "r");
        assert_eq!(picker.query(), "firefox");
        assert_eq!(names_of(&picker), ["Firefox"]);
        // Nothing chosen is nothing to copy or cut.
        assert_eq!(picker.key(Key::Copy), Outcome::Stay);
        assert_eq!(picker.key(Key::Cut), Outcome::Stay);
        assert_eq!(picker.query(), "firefox");
        let copy = Outcome::Ask(Request::Copy {
            text: "firefox".to_owned(),
        });
        picker.key(Key::All);
        assert_eq!(picker.key(Key::Copy), copy, "the launcher staying");
        assert_eq!(picker.query(), "firefox");
        assert_eq!(picker.key(Key::Cut), copy);
        assert_eq!(picker.query(), "");
        assert_eq!(names_of(&picker).len(), 0, "nothing again");
        picker.key(Key::Edit(Edit::Undo));
        assert_eq!(names_of(&picker), ["Firefox"]);
        // Moving the cursor alone lists nothing anew: the first is chosen
        // still, wherever the list was.
        picker.key(Key::Down);
        picker.key(left);
        assert_eq!(picker.chosen(), Some("Firefox"));
    }

    #[test]
    fn only_so_much_can_be_typed_and_nothing_that_is_not_a_character() {
        let mut picker = several();
        typed(&mut picker, "a\u{8}b\n\u{1b}c");
        assert_eq!(picker.query(), "abc");
        typed(&mut picker, &"x".repeat(500));
        assert_eq!(picker.query().chars().count(), LONGEST);
        typed(&mut picker, "y");
        assert_eq!(picker.query().chars().count(), LONGEST);
    }

    #[test]
    fn all_that_is_typed_can_be_chosen_for_the_next_key_to_take_its_place() {
        let mut picker = several();
        typed(&mut picker, "fire");
        assert_eq!(picker.key(Key::All), Outcome::Stay);
        typed(&mut picker, "t");
        assert_eq!(picker.query(), "t", "typed in place of all of it");
        typed(&mut picker, "er");
        assert_eq!(picker.query(), "ter", "and then after it, as usual");
        picker.key(Key::All);
        picker.key(BACKSPACE);
        assert_eq!(picker.query(), "", "all of it taken out");
        assert_eq!(names_of(&picker).len(), 0);
        // With nothing typed there is nothing to choose.
        picker.key(Key::All);
        typed(&mut picker, "f");
        picker.key(BACKSPACE);
        assert_eq!(picker.query(), "");
        // The arrows leave it chosen.
        typed(&mut picker, "fi");
        picker.key(Key::All);
        picker.key(Key::Down);
        typed(&mut picker, "t");
        assert_eq!(picker.query(), "t");
    }

    /// Which columns of what is typed, in the upper half of its line, hold
    /// anything but `ground`, under the built-in theme.
    fn inked_columns(picker: &Picker, ground: impl Fn(u32) -> u32) -> Vec<bool> {
        let (left, top, room, tall) = several().typed_area(&Theme::default(), &mut Text::new());
        let canvas = painted(picker);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let inked = |x: u32| (top..top + tall / 2).any(|y| canvas.at(x, y) != ground(x));
        (left..left + room).map(inked).collect()
    }

    #[test]
    fn text_wider_than_the_field_is_cut_at_its_edge_and_never_short_with_an_ellipsis() {
        let theme = Theme::default();
        let mut picker = picker(&["Files"]);
        // Each is tall, where the dots of an ellipsis are low.
        typed(&mut picker, &"W".repeat(60));
        let home = Edit::Move {
            way: Way::Back,
            reach: Reach::Line,
            choosing: false,
        };
        picker.key(Key::Edit(home));
        // Worked out once, not for every pixel looked at.
        let glass = argb(theme.style(Part::Launcher, States::NONE).background);
        let inked = inked_columns(&picker, |_| glass);
        let font = theme.font(Part::LauncherInput, States::NONE);
        let letter = usize::try_from(Text::new().measure("W", font)).unwrap();
        let last = &inked[inked.len() - letter..];
        assert!(last.contains(&true), "letters up to the edge");
    }

    #[test]
    fn choosing_a_part_of_what_is_typed_leaves_every_letter_where_it_was() {
        let theme = Theme::default();
        let marked = theme.style(Part::LauncherSelection, States::NONE);
        let (left, top, _, _) = several().typed_area(&theme, &mut Text::new());
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        // On the mark where it is chosen, and on the field elsewhere.
        let inked = |picker: &Picker| {
            let canvas = painted(picker);
            let on_mark = |x: u32| canvas.at(left + x, top) == argb(marked.background);
            // The field has no ground of its own: off the mark, the
            // launcher's glass.
            let glass = theme.style(Part::Launcher, States::NONE).background;
            let ground = |x: u32| {
                let ground = if on_mark(x - left) {
                    marked.background
                } else {
                    glass
                };
                argb(ground)
            };
            let marks = (0..200).filter(|x| on_mark(*x)).count();
            (inked_columns(picker, ground), marks)
        };
        // Letters that sit closer together than each is wide, in a font
        // that has them so.
        let mut picker = picker(&["Files"]);
        typed(&mut picker, "WAVE To AVA");
        picker.key(Key::All);
        let (all, whole) = inked(&picker);
        let step = |way, choosing| {
            Key::Edit(Edit::Move {
                way,
                reach: Reach::Character,
                choosing,
            })
        };
        picker.key(step(Way::Back, false));
        for _ in 0..2 {
            picker.key(step(Way::On, false));
        }
        for _ in 0..5 {
            picker.key(step(Way::On, true));
        }
        let (part, some) = inked(&picker);
        assert!(some > 5 && some < whole, "{some} of {whole} chosen");
        assert_eq!(part, all);
    }

    #[test]
    fn what_is_typed_when_all_of_it_is_chosen_is_drawn_on_the_themes_mark() {
        let theme = Theme::default();
        let layout = Layout::new(&theme);
        let input = theme.style(Part::LauncherInput, States::NONE);
        let marked = theme.style(Part::LauncherSelection, States::NONE);
        assert_ne!(input.background, marked.background);
        let (_, top, _, height) = layout.input;
        // Just inside where the text starts, past the mode's sign, half-way
        // down.
        let at = (
            several()
                .typed_area(&theme, &mut Text::new())
                .0
                .unsigned_abs()
                + 1,
            top.unsigned_abs() + height / 2,
        );
        let mut picker = several();
        typed(&mut picker, "fire");
        let ground = |picker: &Picker| {
            let canvas = painted(picker);
            let row = (at.0..at.0 + 30).map(|x| canvas.at(x, at.1));
            row.filter(|pixel| *pixel == argb(marked.background))
                .count()
        };
        assert_eq!(ground(&picker), 0);
        picker.key(Key::All);
        // Between the letters, as far across as they go.
        assert!(ground(&picker) > 5, "the mark behind the text");
        typed(&mut picker, "f");
        assert_eq!(ground(&picker), 0);
    }

    #[test]
    fn the_arrows_choose_among_the_programs_that_match() {
        let mut picker = every();
        // Up from what is typed goes to the modes over the launcher, and
        // Down back from them (ADR 123), lighting none.
        assert_eq!(picker.key(Key::Up), Outcome::Stay);
        assert!(picker.on_modes.is_some());
        picker.key(Key::Down);
        assert!(picker.on_modes.is_none());
        assert_eq!(picker.chosen(), Some("Calculator"), "none lit");
        // The first Down lights the first, and the next go on from it.
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), Some("Calculator"));
        picker.key(Key::Down);
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), Some("Firefox"));
        picker.key(Key::Up);
        assert_eq!(picker.chosen(), Some("Files"));
        for _ in 0..10 {
            picker.key(Key::Down);
        }
        assert_eq!(picker.chosen(), Some("Text Editor"), "nor any below");
        // Typing starts again from the best match.
        picker.key(Key::All);
        typed(&mut picker, "f");
        assert_eq!(picker.chosen(), Some("Files"));
        // With nothing matching there is nothing to move among.
        typed(&mut picker, "zzz");
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), None);
    }

    #[test]
    fn the_wheel_scrolls_the_list_and_the_pointer_chooses_in_it_without_moving_it() {
        let theme = Theme::default();
        // The heading, Calculator the top hit, the heading, Files, Firefox,
        // Terminal and Text Editor: seven lines, two in sight.
        let mut picker = every();
        picker.room = 2;
        // With the field's keyboard, what Enter starts is still the first.
        assert!(picker.scroll(1));
        assert_eq!(picker.chosen(), Some("Calculator"));
        assert!(picker.scroll(-1));
        picker.key(Key::Down);
        assert!(picker.scroll(1));
        assert_eq!(picker.first(), 1);
        assert_eq!(picker.chosen(), Some("Calculator"), "still in sight");
        // Out of sight, the chosen row is the nearest in sight, past the
        // heading over all but the first.
        assert!(picker.scroll(1));
        assert_eq!(picker.chosen(), Some("Files"));
        for _ in 0..3 {
            assert!(picker.scroll(1));
        }
        assert!(!picker.scroll(1), "no further than the last");
        assert_eq!(picker.first(), 5);
        assert_eq!(picker.chosen(), Some("Terminal"));
        // The pointer on the second row in sight chooses it, and the list
        // stays where it was scrolled to.
        let (x, y, _, tall) = Layout::new(&theme).row(1);
        assert!(picker.point(x + 1, y + tall.cast_signed() / 2, &theme));
        assert_eq!(picker.chosen(), Some("Text Editor"));
        assert_eq!(picker.first(), 5);
        // While it is in sight, the chosen row stays as the list scrolls.
        assert!(picker.scroll(-1));
        assert_eq!(picker.chosen(), Some("Terminal"), "the nearest in sight");
        picker.key(Key::Up);
        assert!(picker.scroll(-1));
        assert_eq!((picker.first(), picker.chosen()), (3, Some("Firefox")));
        // Scrolled to the top, the nearest in sight is the top hit, past
        // the heading.
        assert!(picker.scroll(-10));
        assert!(!picker.scroll(-1), "no further than the first");
        assert_eq!(picker.chosen(), Some("Calculator"));
        // The arrows bring the chosen row back into sight, and no further.
        for _ in 0..2 {
            picker.key(Key::Down);
        }
        assert_eq!((picker.first(), picker.chosen()), (3, Some("Firefox")));
        // With three in sight, scrolled back to the top, the last in sight
        // is the heading: the nearest program is the one over it.
        picker.room = 3;
        assert!(picker.scroll(-10));
        assert_eq!((picker.first(), picker.chosen()), (0, Some("Calculator")));
        // Typing lists from the top again.
        typed(&mut picker, "t");
        assert_eq!(picker.first(), 0);
    }

    #[test]
    fn when_nothing_matches_it_says_so_under_what_is_typed() {
        let theme = Theme::default();
        let layout = Layout::new(&theme);
        let mut launcher = several();
        typed(&mut launcher, "zzz");
        let (_, tall) = launcher.size(&theme);
        let under = layout.bare + layout.under + layout.legend;
        assert_eq!(
            tall,
            under + layout.pitch,
            "a row to say so, and the line at the foot"
        );
        let canvas = painted(&launcher);
        let (left, top, width, height) = layout.row(0);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let mut colours: Vec<u32> = (top..top + height)
            .flat_map(|y| (left..left + width).map(move |x| (x, y)))
            .map(|(x, y)| canvas.at(x, y))
            .collect();
        colours.sort_unstable();
        colours.dedup();
        assert!(colours.len() > 2, "written");
        // With nothing typed there is nothing to say, even with nothing to
        // offer.
        let none = picker(&[]);
        assert_eq!(none.size(&theme).1, layout.bare);
        // And it is said in the user's language.
        let words = Words::in_languages(&omorfos_i18n::LAUNCHER, &["pl".to_owned()]);
        let said = words.say("nothing-matches", &[("typed", Value::Words("zzz"))]);
        assert!(
            said.contains("zzz") && !said.starts_with("Nothing"),
            "{said}"
        );
    }

    #[test]
    fn enter_asks_for_the_chosen_program_to_be_started() {
        let mut picker = several();
        typed(&mut picker, "fire");
        assert_eq!(picker.key(Key::Enter), spawn(&["firefox", "--go"]));
        let mut picker = every();
        picker.key(Key::Down);
        picker.key(Key::Down);
        assert_eq!(picker.key(Key::Enter), spawn(&["files", "--go"]));
        // With nothing matching, Enter does nothing.
        typed(&mut picker, "zzz");
        assert_eq!(picker.key(Key::Enter), Outcome::Stay);
    }

    #[test]
    fn a_program_that_needs_a_terminal_is_started_in_one() {
        let top = App {
            terminal: true,
            ..app("top")
        };
        let mut picker = Picker::new(vec![top], NAMES, Numbers::Point);
        typed(&mut picker, "top");
        let terminal = Command::terminal();
        assert_eq!(
            picker.key(Key::Enter),
            spawn(&[terminal.program(), "top", "--go"])
        );
    }

    #[test]
    fn escape_takes_away_what_was_typed_and_then_goes_away_without_starting_anything() {
        let mut picker = several();
        typed(&mut picker, "fire");
        assert_eq!(picker.key(Key::Escape), Outcome::Stay);
        assert_eq!(picker.query(), "", "what was typed is gone");
        assert_eq!(picker.kept(), None, "and nothing is kept");
        assert_eq!(picker.key(Key::Escape), Outcome::Close);
    }

    #[test]
    fn what_was_typed_is_kept_with_its_mode_and_taken_up_again_all_of_it_chosen() {
        let mut picker = several();
        assert_eq!(picker.kept(), None, "nothing typed, nothing kept");
        picker.set_view(View::Mode(Mode::Programs));
        assert_eq!(picker.kept(), None, "not even the mode");
        typed(&mut picker, "fire");
        assert_eq!(picker.kept(), Some((View::Mode(Mode::Programs), "fire")));

        let mut again = several();
        again.take_up(View::Mode(Mode::Programs), "fire");
        assert_eq!(again.view(), View::Mode(Mode::Programs));
        assert_eq!(again.query(), "fire");
        assert_eq!(again.chosen(), picker.chosen(), "the same found");
        // All of it chosen: what is typed next takes its place.
        typed(&mut again, "l");
        assert_eq!(again.query(), "l");
    }

    #[test]
    fn a_mode_kept_that_is_not_offered_is_not_taken_up() {
        let mut picker = several();
        picker.take_up(View::Mode(Mode::Files), "notes");
        assert_eq!(picker.view(), View::Generic);
        assert_eq!(picker.query(), "notes");
    }

    #[test]
    fn the_pointer_chooses_the_program_it_is_over() {
        let theme = Theme::default();
        let mut picker = every();
        // Under the heading over all but the first, Files, then Firefox.
        let (x, y) = row(4);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Firefox"));
        assert!(!picker.point(x, y + 1, &theme), "it was already");
        // Not where there is no program, nor off the list.
        let (x, below) = row(7);
        assert!(!picker.point(x, below, &theme));
        assert!(!picker.point(x, 2, &theme), "on the text field");
        assert!(!picker.point(-5, y, &theme));
        assert!(!picker.point(5000, y, &theme));
        assert!(!picker.point(x, 5000, &theme));
        assert_eq!(picker.chosen(), Some("Firefox"));
    }

    #[test]
    fn a_click_on_a_program_starts_it() {
        let theme = Theme::default();
        let mut picker = every();
        // Under the heading over all but the first.
        let (x, y) = row(5);
        assert_eq!(
            clicked(&mut picker, x, y, &theme, &mut Text::new()),
            spawn(&["terminal", "--go"])
        );
        assert_eq!(
            clicked(&mut picker, x, 2, &theme, &mut Text::new()),
            Outcome::Stay,
            "on the text field"
        );
        let (x, below) = row(8);
        assert_eq!(
            clicked(&mut picker, x, below, &theme, &mut Text::new()),
            Outcome::Stay
        );
    }

    #[test]
    fn the_launcher_is_as_tall_as_what_it_lists_up_to_half_the_screen() {
        let theme = Theme::default();
        // A border and padding each side, and the text field; and under
        // it, if anything is, the field's margin.
        let (bare, under, wide) = (2 * 13 + 56, 8, 480);
        // And at the foot, when anything is listed, the line that says what
        // the keys do: 8 of room above a hairline and 9 above a key 17 tall
        // (ADR 123).
        let foot = 8 + 1 + 9 + 17;
        // Nothing typed, the field alone.
        let mut picker = several();
        picker.fit(&theme, (1920, 1080));
        assert_eq!(picker.size(&theme), (wide, bare));
        // Five rows, each of two lines, the top hit 64 for its larger icon
        // and the rest 56, and a heading over the top hit, a line of 9pt,
        // 15, with 4 over and under it, and one over the rest with 12 more
        // above it (ADR 123), with room for eight.
        let headings = 23 + 35;
        let mut picker = every();
        picker.fit(&theme, (1920, 1080));
        assert_eq!(
            picker.size(&theme),
            (wide, bare + under + headings + 64 + 4 * 56 + foot)
        );
        let mut picker = several();
        typed(&mut picker, "fi");
        assert_eq!(
            picker.size(&theme),
            (wide, bare + under + headings + 64 + 56 + foot)
        );
        typed(&mut picker, "zzz");
        assert_eq!(
            picker.size(&theme),
            (wide, bare + under + 56 + foot),
            "a row to say so"
        );
        // A smaller screen has room for fewer: two lines, the top hit and
        // its heading.
        let mut picker = every();
        picker.fit(&theme, (1920, 480));
        assert_eq!(picker.size(&theme), (wide, bare + under + 23 + 64 + foot));
        // Scrolled to the heading over the rest, that heading at the top
        // of what is in sight leaves out the margin above it, as the first
        // does, so that a heading and the row under it are as tall at the
        // top wherever it is scrolled to. Scrolled to the top hit, the
        // heading under it keeps its margin, and the launcher is taller by
        // it: its height follows what is in sight (ADR 109).
        assert!(picker.scroll(2));
        assert_eq!(picker.size(&theme), (wide, bare + under + 23 + 56 + foot));
        assert!(picker.scroll(-1));
        assert_eq!(picker.size(&theme), (wide, bare + under + 64 + 35 + foot));
        assert!(picker.scroll(-1));
        picker.fit(&theme, (1920, 100));
        assert_eq!(
            picker.size(&theme),
            (wide, bare + under + 23 + foot),
            "one at least"
        );
        // Shorter rows, more of them, with text small enough to fit: two
        // lines of 6pt are 20 high, and a row is no shorter than its text
        // (ADR 123).
        let wide = Theme::parse(
            "launcher { min-width: 600px; padding: 0; border: none; }\n\
             launcher > input { margin: 0; height: 40px; }\n\
             launcher > list > item { height: 20px; margin: 1px 0; padding: 0; border: none; }\n\
             launcher > list > item, launcher > list > item > description { font-size: 6pt; }",
        )
        .unwrap();
        let many: Vec<String> = (0..20).map(|n| format!("Program {n:02}")).collect();
        let mut long = self::picker(&many.iter().map(String::as_str).collect::<Vec<_>>());
        typed(&mut long, "program");
        long.fit(&wide, (1920, 480));
        // Its two headings as the built-in theme has them, and its top hit
        // as the rest: the top hit is an item, which `item` reaches, as
        // `.top` names apart (ADR 110). Seven lines fit in half the screen
        // over the line at the foot: a heading, the top hit, the other
        // heading and four rows.
        assert_eq!(long.size(&wide), (600, 40 + 23 + 22 + 35 + 4 * 22 + foot));
        let narrow = Theme::parse("launcher { min-width: 10px; }").unwrap();
        assert_eq!(long.size(&narrow).0, NARROWEST);

        let mut picker = every();
        let canvas = painted(&picker);
        assert_eq!((canvas.width(), canvas.height()), picker.size(&theme));
        typed(&mut picker, "zzz");
        let canvas = still(&picker, &theme, Scale::new(2.0), &mut Icons::default());
        let (width, height) = picker.size(&theme);
        assert_eq!((canvas.width(), canvas.height()), (width * 2, height * 2));
    }

    #[test]
    fn the_launcher_stands_where_it_would_in_the_middle_were_it_full() {
        let theme = Theme::default();
        let mut picker = several();
        picker.fit(&theme, (1920, 1080));
        // Eight rows at most: 538 tall in all.
        assert_eq!(picker.top(&theme, 1080), (1080 - 538) / 2);
        typed(&mut picker, "zzz");
        assert_eq!(picker.top(&theme, 1080), (1080 - 538) / 2, "however few");
        picker.fit(&theme, (1920, 100));
        assert_eq!(picker.top(&theme, 100), 0, "however small the screen");
    }

    #[test]
    fn the_chosen_program_is_lit_and_no_other() {
        let theme = Theme::default();
        let surface = argb(theme.style(Part::Launcher, States::NONE).background);
        let mut picker = every();
        // While what is typed has the keyboard, no program is lit.
        let canvas = painted(&picker);
        let (x, y) = row(3);
        assert_eq!(canvas.at(x.unsigned_abs() + 150, y.unsigned_abs()), surface);
        picker.key(Key::Down);
        picker.key(Key::Down);
        let canvas = painted(&picker);
        let at = |place: i32| {
            let (x, y) = row(place);
            // Towards the right-hand end, clear of the name and of the key
            // of Enter at the end of the row it takes.
            canvas.at(x.unsigned_abs() + 150, y.unsigned_abs())
        };
        // The second, under the heading over all but the first.
        assert_eq!(at(3), lit(&theme));
        assert_eq!(at(1), surface);
        assert_eq!(at(4), surface);
        // Nor is there anything where there is no program: the launcher
        // ends under the last, with the line at the foot and its padding.
        let layout = Layout::new(&theme);
        let (_, last) = row(6);
        let under_last = last.unsigned_abs() + layout.pitch / 2;
        let padding = theme.style(Part::Launcher, States::NONE).inset().bottom;
        assert_eq!(canvas.height(), under_last + layout.legend + padding);
    }

    #[test]
    fn what_is_typed_is_shown_with_a_mark_where_the_next_character_goes() {
        let theme = Theme::default();
        let layout = Layout::new(&theme);
        let input = theme.style(Part::LauncherInput, States::NONE);
        let (left, _, width, _) = layout.input;
        let mut picker = several();
        // At the start of where the text goes, past the mode's sign.
        let start = picker.typed_area(&theme, &mut Text::new()).0.unsigned_abs();
        assert_eq!(cursor(&picker), [start]);
        typed(&mut picker, "fire");
        let some = cursor(&picker);
        assert!(some.len() == 1 && some[0] > start, "{some:?}");
        // However much is typed, the mark stays in the field.
        typed(&mut picker, &"w".repeat(60));
        let full = cursor(&picker);
        let end = left.unsigned_abs() + width - input.padding.right;
        assert!(full.last().unwrap() < &end, "{full:?} within {end}");
    }

    #[test]
    fn what_programs_say_of_themselves_is_shown_and_searched_only_if_asked_for() {
        let names = ["Calculator", "Files", "Sorter"];
        // Calculator and Files found, Files under the heading.
        let mut plain = picker(&names);
        typed(&mut plain, "l");
        let show = Show {
            descriptions: true,
            ..NAMES
        };
        let mut described = Picker::new(
            names.iter().map(|name| app(name)).collect(),
            show,
            Numbers::Point,
        );
        typed(&mut described, "l");

        // Under each name there is something written, and nothing
        // without; the name is in the top half of its row with it, and in
        // the middle without: the second, under the heading.
        let (_, middle) = row(3);
        let layout = Layout::new(&Theme::default());
        let (left, _, width) = layout.list;
        let half = layout.pitch.cast_signed() / 2;
        let inked = |picker: &Picker, lines: std::ops::Range<i32>| {
            let canvas = painted(picker);
            let surface = canvas.at(canvas.width() - 20, middle.unsigned_abs());
            let columns = left.unsigned_abs()..left.unsigned_abs() + width;
            let points = columns.flat_map(|x| lines.clone().map(move |y| (x, y)));
            let inked = points.filter(|(x, y)| canvas.at(*x, y.unsigned_abs()) != surface);
            inked.count()
        };
        let (top, bottom) = (middle - half + 8..middle - 2, middle + 6..middle + half - 6);
        assert!(inked(&described, bottom.clone()) > 20);
        assert_eq!(inked(&plain, bottom), 0);
        assert!(inked(&described, top.clone()) > 20);
        assert!(inked(&plain, middle - 3..middle + 3) > 20);

        // "sort" is in what every one of them says, and in one's name,
        // which comes first.
        described.key(Key::All);
        typed(&mut described, "sort");
        assert_eq!(names_of(&described), ["Sorter", "Calculator", "Files"]);
        plain.key(Key::All);
        typed(&mut plain, "sort");
        assert_eq!(names_of(&plain), ["Sorter"]);
    }

    #[test]
    fn icons_are_shown_beside_the_names_only_if_asked_for() {
        let root = tempfile::TempDir::new().unwrap();
        let green = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'>\
                     <rect width='8' height='8' fill='#00ff00'/></svg>";
        std::fs::write(root.path().join("files.svg"), green).unwrap();
        let mut icons = Icons::new(vec![root.path().to_owned()]);
        let theme = Theme::default();
        let names = ["Calculator", "Files"];
        let show = Show {
            icons: true,
            ..NAMES
        };
        let mut with = Picker::new(
            names.iter().map(|name| app(name)).collect(),
            show,
            Numbers::Point,
        );
        // Both found, the first lit, to see where the icon's room is
        // against it.
        typed(&mut with, "l");
        with.key(Key::Down);
        let canvas = still(&with, &theme, Scale::ONE, &mut icons);
        let green = |canvas: &Canvas, place: i32| {
            let y = row(place).1.unsigned_abs();
            let columns = 0..canvas.width();
            columns.filter(|x| canvas.at(*x, y) == 0xff00_ff00).count()
        };
        // Files, under the heading, has an icon as tall as the row's two
        // lines; Calculator has none, and room is left where it would be.
        let item = theme.style(Part::LauncherItem, States::NONE);
        let side = item.height - item.inset().down();
        assert_eq!(green(&canvas, 3), usize::try_from(side).unwrap_or_default());
        assert_eq!(green(&canvas, 1), 0);
        // Calculator is the top hit, outlined: its room for an icon is
        // inside its border too.
        let layout = Layout::new(&theme);
        let best = theme.style(Part::LauncherTop, States::NONE);
        let start = layout.list.0.unsigned_abs() + best.inset().left;
        let side = best.height - best.inset().down();
        let y = row(1).1.unsigned_abs();
        let chosen = lit(&theme);
        let beside = start..start + side + GAP;
        assert!(beside.clone().all(|x| canvas.at(x, y) == chosen));

        // Without icons asked for, none is drawn and the name starts there.
        let mut without = picker(&names);
        typed(&mut without, "l");
        without.key(Key::Down);
        let canvas = still(&without, &theme, Scale::ONE, &mut icons);
        assert_eq!(green(&canvas, 3), 0);
        assert!(beside.into_iter().any(|x| canvas.at(x, y) != chosen));
    }

    fn copy(text: &str) -> Outcome {
        Outcome::Start(Request::Copy {
            text: text.to_owned(),
        })
    }

    #[test]
    fn a_click_in_the_field_puts_the_cursor_there_and_a_drag_chooses() {
        let theme = Theme::default();
        let font = theme.font(Part::LauncherInput, States::NONE).clone();
        let mut text = Text::new();
        let mut picker = picker(&["Files", "Lens"]);
        typed(&mut picker, "files");
        let (left, y) = field_at(&theme);
        // Before the first letter, and between the second and the third.
        assert_eq!(picker.click(left, y, &theme, &mut text), Outcome::Stay);
        picker.release();
        typed(&mut picker, "x");
        assert_eq!(picker.query(), "xfiles");
        let between = left + text.measure("xfi", &font).cast_signed();
        picker.click(between, y, &theme, &mut text);
        picker.release();
        typed(&mut picker, "y");
        assert_eq!(picker.query(), "xfiyles");
        // Pressed at the start and dragged past the end: all of it chosen,
        // for what is typed next to take its place.
        picker.click(left, y, &theme, &mut text);
        assert!(picker.drag(left + 400, y, &theme, &mut text));
        assert!(!picker.drag(left + 400, y, &theme, &mut text), "no further");
        picker.release();
        typed(&mut picker, "l");
        assert_eq!(picker.query(), "l");
        // Once let go, moving chooses nothing; nor does a press elsewhere.
        assert!(!picker.drag(left, y, &theme, &mut text));
        picker.click(left, y + 200, &theme, &mut text);
        assert!(!picker.drag(left, y, &theme, &mut text));
    }

    #[test]
    fn text_wider_than_the_field_is_shown_from_where_the_cursor_can_be_seen() {
        let theme = Theme::default();
        let mut text = Text::new();
        let mut picker = picker(&["Files"]);
        assert_eq!(picker.first_shown(&mut text, &theme), 0, "nothing typed");
        typed(&mut picker, &"w".repeat(60));
        let first = picker.first_shown(&mut text, &theme);
        assert!(first > 0, "{first}");
        // The cursor is at the end, in sight: what comes before it, from
        // there, fits, and from a character sooner it would not.
        let (_, _, room, _) = several().typed_area(&theme, &mut Text::new());
        let font = theme.font(Part::LauncherInput, States::NONE).clone();
        assert!(text.measure(&picker.query()[first..], &font) < room);
        assert!(text.measure(&picker.query()[first - 1..], &font) >= room);
        // A click at the start of the field puts the cursor where it is
        // shown from.
        let (left, y) = field_at(&theme);
        picker.click(left, y, &theme, &mut text);
        picker.release();
        typed(&mut picker, "x");
        assert_eq!(picker.query().find('x'), Some(first));
        // With the cursor at the start, it is shown from the start.
        let home = Edit::Move {
            way: Way::Back,
            reach: Reach::Line,
            choosing: false,
        };
        picker.key(Key::Edit(home));
        assert_eq!(picker.first_shown(&mut text, &theme), 0);
        let canvas = painted(&picker);
        assert!(canvas.width() > 0);
    }

    #[test]
    fn a_sum_is_answered_above_the_programs_and_enter_copies_the_answer() {
        let mut picker = picker(&["Calculator", "Counter 2"]);
        typed(&mut picker, "2");
        assert_eq!(picker.chosen(), Some("Counter 2"), "a number alone");
        typed(&mut picker, "+2");
        assert_eq!(picker.chosen(), Some("4"));
        assert_eq!(names_of(&picker), [""; 0], "no program is named so");
        assert_eq!(picker.key(Key::Enter), copy("4"));
        // The answer changes as the sum is typed.
        typed(&mut picker, "*3");
        assert_eq!(picker.chosen(), Some("8"));
        // Another sign keeps the answer so far, to go on from.
        typed(&mut picker, "+");
        assert_eq!(picker.chosen(), Some("8"));
        typed(&mut picker, "2");
        assert_eq!(picker.chosen(), Some("10"));
        // Taken back to a number alone, it is no sum.
        for _ in 0..5 {
            picker.key(BACKSPACE);
        }
        assert_eq!(picker.query(), "2+");
        assert_eq!(picker.chosen(), None);
        assert_eq!(picker.key(Key::Enter), Outcome::Stay);
    }

    #[test]
    fn a_sum_is_read_and_answered_as_numbers_are_written_where_the_user_is() {
        let apps = ["Calculator"].map(app).to_vec();
        let mut picker = Picker::new(apps, NAMES, Numbers::Comma);
        typed(&mut picker, "1 000,5+1");
        assert_eq!(picker.chosen(), Some("1001,5"));
        assert_eq!(picker.key(Key::Enter), copy("1001,5"));
    }

    #[test]
    fn sums_turned_off_are_looked_for_among_the_programs_as_anything_typed() {
        let show = Show {
            sums: false,
            ..NAMES
        };
        let apps = ["Calculator", "Counter 1+1"].map(app).to_vec();
        let mut picker = Picker::new(apps, show, Numbers::Point);
        typed(&mut picker, "1+1");
        assert_eq!(picker.chosen(), Some("Counter 1+1"));
        assert_eq!(names_of(&picker), ["Counter 1+1"]);
        typed(&mut picker, "0");
        assert_eq!(picker.chosen(), None);
    }

    #[test]
    fn the_programs_that_match_a_sum_are_listed_under_its_answer() {
        let mut picker = picker(&["Calculator", "Counter 1+1"]);
        typed(&mut picker, "1+1");
        assert_eq!(picker.chosen(), Some("2"));
        assert_eq!(picker.key(Key::Down), Outcome::Stay);
        assert_eq!(picker.chosen(), Some("2"), "lit");
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), Some("Counter 1+1"));
        assert_eq!(picker.key(Key::Enter), spawn(&["counter 1+1", "--go"]));
        picker.key(Key::Up);
        assert_eq!(picker.key(Key::Enter), copy("2"));

        // The pointer and clicks find the answer's row as a program's; the
        // program is under the heading.
        let theme = Theme::default();
        let (x, y) = row(3);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Counter 1+1"));
        let (x, y) = row(1);
        assert_eq!(
            clicked(&mut picker, x, y, &theme, &mut Text::new()),
            copy("2")
        );
        let (x, below) = row(4);
        assert_eq!(
            clicked(&mut picker, x, below, &theme, &mut Text::new()),
            Outcome::Stay
        );
    }

    #[test]
    fn an_answer_is_written_on_its_row_with_how_to_copy_it_under_it() {
        let theme = Theme::default();
        let layout = Layout::new(&theme);
        let (left, _, width) = layout.list;
        let (_, middle) = row(1);
        let half = layout.pitch.cast_signed() / 2;
        let inked = |picker: &Picker, lines: std::ops::Range<i32>| {
            let canvas = painted(picker);
            let columns = left.unsigned_abs()..left.unsigned_abs() + width;
            let points = columns.flat_map(|x| lines.clone().map(move |y| (x, y)));
            let inked = points.filter(|(x, y)| canvas.at(*x, y.unsigned_abs()) != lit(&theme));
            inked.count()
        };
        let (top, bottom) = (middle - half + 8..middle - 2, middle + 6..middle + half - 6);
        let sum = |show: Show| {
            let mut picker = Picker::new(Vec::new(), show, Numbers::Point);
            typed(&mut picker, "6*7");
            // Lit, to see where its room is against it.
            picker.key(Key::Down);
            picker
        };
        let described = sum(Show {
            descriptions: true,
            ..NAMES
        });
        assert!(inked(&described, top.clone()) > 20, "the answer");
        assert!(inked(&described, bottom.clone()) > 20, "how to copy it");
        // Whether or not what programs say of themselves is shown.
        let plain = sum(NAMES);
        assert!(inked(&plain, top.clone()) > 20, "the answer");
        assert!(inked(&plain, bottom) > 20, "how to copy it");
        // With icons, it is written where the programs' names are.
        let iconed = sum(Show {
            icons: true,
            ..NAMES
        });
        let canvas = painted(&iconed);
        let best = theme.style(Part::LauncherTop, States::NONE);
        let start = left.unsigned_abs() + best.inset().left;
        let lines = (middle - half + 4..middle + half - 4).map(i32::unsigned_abs);
        let lit_at = |x: u32| lines.clone().all(|y| canvas.at(x, y) == lit(&theme));
        // Clear of its round end, to past where its icon would be.
        let round = left.unsigned_abs() + best.radius;
        let beside = round..start + best.height - best.inset().down() + GAP;
        assert!(beside.clone().all(lit_at));
        let past = beside.end..beside.end + 40;
        assert!(!past.into_iter().all(lit_at));
    }

    #[test]
    fn a_long_list_moves_to_keep_the_chosen_program_in_sight() {
        let theme = Theme::default();
        let many: Vec<String> = (0..20).map(|n| format!("Program {n:02}")).collect();
        let many: Vec<&str> = many.iter().map(String::as_str).collect();
        let mut picker = picker(&many);
        typed(&mut picker, "program");
        // The first Down lights the first, the top hit, and the next goes
        // past the heading.
        for _ in 0..12 {
            picker.key(Key::Down);
        }
        assert_eq!(picker.chosen(), Some("Program 11"));
        // It is the last of the eight in sight.
        // Scrolled past the headings, every line in sight is a row's.
        let canvas = painted(&picker);
        let row = |place: usize| {
            let (x, y, _, tall) = Layout::new(&theme).row(place);
            (x + 200, y + tall.cast_signed() / 2)
        };
        let (x, y) = row(7);
        assert_eq!(
            canvas.at(x.unsigned_abs() + 150, y.unsigned_abs()),
            lit(&theme)
        );
        // The pointer on the first row is on the program four above.
        let (x, y) = row(0);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Program 04"));
    }

    /// Eight programs, more than a line of the grid has.
    const EIGHT: [&str; 8] = [
        "Archive", "Books", "Calendar", "Clock", "Files", "Maps", "Music", "Photos",
    ];

    /// The arrows Left and Right, as the shell's typing gives them.
    const fn across(way: Way) -> Key {
        Key::Edit(Edit::Move {
            way,
            reach: Reach::Character,
            choosing: false,
        })
    }

    fn grid(names: &[&str]) -> Picker {
        let mut picker = picker(names);
        picker.set_view(View::Mode(Mode::Programs));
        picker
    }

    /// The middle of the tile `column` places across the line `line`
    /// lines down the grid, under the built-in theme.
    fn tile(line: usize, column: usize) -> (i32, i32) {
        let (left, top, width, height) = Layout::of(&Theme::default(), true).tile(line, column);
        (
            left + (width / 2).cast_signed(),
            top + (height / 2).cast_signed(),
        )
    }

    #[test]
    fn the_grid_has_six_programs_to_a_line_and_the_arrows_walk_it() {
        let mut picker = grid(&EIGHT);
        let mut press = |key: Key| {
            assert_eq!(picker.key(key), Outcome::Stay);
            picker.chosen().map(str::to_owned)
        };
        // The first arrow lights the first; the next go on from it.
        assert_eq!(press(across(Way::On)).as_deref(), Some("Archive"));
        assert_eq!(press(across(Way::On)).as_deref(), Some("Books"));
        assert_eq!(press(Key::Down).as_deref(), Some("Photos"), "a line down");
        assert_eq!(press(Key::Up).as_deref(), Some("Books"));
        assert_eq!(press(across(Way::Back)).as_deref(), Some("Archive"));
        assert_eq!(press(across(Way::Back)).as_deref(), Some("Archive"));
        assert_eq!(press(Key::Up).as_deref(), Some("Archive"));
        // From the fifth across, down is the last of a shorter line.
        for _ in 0..4 {
            press(across(Way::On));
        }
        assert_eq!(press(Key::Down).as_deref(), Some("Photos"));
        assert_eq!(press(Key::Down).as_deref(), Some("Photos"));
        assert_eq!(press(across(Way::On)).as_deref(), Some("Photos"));
        // The list has a program to a line, and its Left and Right are
        // the field's.
        let mut list = Picker::new(
            EIGHT.iter().map(|name| app(name)).collect(),
            NAMES,
            Numbers::Point,
        );
        // All but Archive, Calendar and Clock have an s, Books first.
        typed(&mut list, "s");
        list.key(across(Way::On));
        assert_eq!(list.chosen(), Some("Books"));
        list.key(Key::Down);
        list.key(Key::Down);
        assert_eq!(list.chosen(), Some("Files"));
        // Without icons, a tile keeps their room, and nothing is in it.
        let canvas = painted(&grid(&EIGHT));
        let layout = Layout::of(&Theme::default(), true);
        let style = Theme::default().style(Part::LauncherTile, States::NONE);
        let (left, top, width, _) = inset(layout.tile(0, 1), style.margin);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let ground = canvas.at(left + 2, top + 2);
        let room = (left + width / 4..left + width * 3 / 4).map(|x| canvas.at(x, top + 20));
        assert!(room.into_iter().all(|pixel| pixel == ground));
    }

    #[test]
    fn once_something_is_typed_the_grid_narrows_and_left_and_right_move_the_cursor() {
        let mut picker = grid(&EIGHT);
        typed(&mut picker, "m");
        assert_eq!(names_of(&picker), ["Maps", "Music"]);
        picker.key(across(Way::Back));
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Maps"), "not walked");
        // The cursor went back and on again, to the end.
        typed(&mut picker, "u");
        assert_eq!(names_of(&picker), ["Music"]);
        // Emptied, the arrows walk it again, the first lighting the first.
        picker.key(BACKSPACE);
        picker.key(BACKSPACE);
        picker.key(across(Way::On));
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Books"));
    }

    #[test]
    fn the_grid_is_as_wide_as_a_line_of_tiles_and_scrolls_by_lines() {
        let theme = Theme::default();
        let names: Vec<String> = (0..20).map(|n| format!("Program {n:02}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut picker = grid(&names);
        let layout = Layout::of(&theme, true);
        let tile = theme.style(Part::LauncherTile, States::NONE);
        let launcher = theme.style(Part::Launcher, States::NONE);
        let wide = 6 * tile.min_width + launcher.inset().across();
        assert_eq!(picker.size(&theme).0, wide);
        assert!(wide > Layout::new(&theme).width);
        // Room for two lines of the four, and the line at the foot.
        let two = layout.bare + layout.under + 2 * layout.pitch + layout.legend;
        picker.fit(&theme, (1920, 2 * two));
        assert_eq!(picker.size(&theme).1, two);
        picker.key(Key::Down);
        assert!(picker.scroll(1));
        assert_eq!(picker.chosen(), Some("Program 06"), "kept in sight");
        assert!(picker.scroll(5));
        assert!(!picker.scroll(1), "the last line at the bottom");
        assert_eq!(picker.chosen(), Some("Program 12"));
        // The arrows take the view with them.
        picker.key(Key::Up);
        picker.key(Key::Up);
        assert_eq!(picker.chosen(), Some("Program 00"));
        assert!(picker.scroll(1));
    }

    #[test]
    fn the_grid_has_as_many_columns_as_its_screen_has_room_for_and_one_at_least() {
        let theme = Theme::default();
        let names: Vec<String> = (0..20).map(|n| format!("Program {n:02}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut picker = grid(&names);
        let launcher = theme.style(Part::Launcher, States::NONE);
        let wide = |columns| columns * tile_wide(&theme) + launcher.inset().across();
        // At a scale of 2 on a screen of 1366 by 768, 683 units across, a
        // line of six would run off it: five fit.
        picker.fit(&theme, (683, 384));
        assert!(wide(6) > 683 && wide(5) <= 683);
        assert_eq!(picker.size(&theme).0, wide(5));
        picker.key(Key::Down);
        picker.key(Key::Down);
        assert_eq!(
            picker.chosen(),
            Some("Program 05"),
            "first on the second line"
        );
        // Half of 384 has room for that line alone, scrolled to.
        let (x, y) = cell_of(&picker, &theme, 0, 4);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Program 09"), "last on it");
        // Narrower than a tile, one to a line, and as wide as the list;
        // the program lit kept in sight, ten lines down now.
        picker.fit(&theme, (100, 384));
        let (line, _) = picker.line_of(picker.chosen);
        assert_eq!((line, picker.top), (9, 9), "in sight");
        picker.key(Key::Up);
        assert_eq!(picker.chosen(), Some("Program 08"));
        assert_eq!(picker.size(&theme).0, Layout::new(&theme).width);
        // On a screen with room, six again, the program lit two lines down.
        picker.fit(&theme, (1920, 1080));
        assert_eq!(picker.size(&theme).0, wide(6));
        let (line, _) = picker.line_of(picker.chosen);
        assert!((picker.top..picker.top + picker.room).contains(&line));
        assert_eq!(line, 1, "Program 08, the third of the second line");
    }

    #[test]
    fn a_grid_scrolled_with_the_fields_keyboard_stays_where_it_was_as_it_narrows() {
        let theme = Theme::default();
        let names: Vec<String> = (0..40).map(|n| format!("Program {n:02}")).collect();
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let mut picker = grid(&names);
        picker.fit(&theme, (1920, 384));
        assert!(picker.scroll(2));
        // The first program would be started, and is out of sight: the
        // grid is not scrolled back to it.
        picker.fit(&theme, (683, 384));
        assert_eq!(picker.top, 2);
    }

    #[test]
    fn a_tile_wider_than_the_theme_makes_it_has_its_icon_as_large_as_it_makes_it() {
        let root = tempfile::TempDir::new().unwrap();
        let green = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'>\
                     <rect width='8' height='8' fill='#00ff00'/></svg>";
        std::fs::write(root.path().join("books.svg"), green).unwrap();
        let mut icons = Icons::new(vec![root.path().to_owned()]);
        let theme = Theme::default();
        let show = Show {
            icons: true,
            ..NAMES
        };
        let apps = EIGHT.iter().map(|name| app(name)).collect();
        let mut picker = Picker::new(apps, show, Numbers::Point);
        picker.set_view(View::Mode(Mode::Programs));
        // One to a line, in a launcher as wide as the list.
        picker.fit(&theme, (100, 1080));
        let canvas = still(&picker, &theme, Scale::ONE, &mut icons);
        let style = theme.style(Part::LauncherTile, States::NONE);
        let side = style.min_width.saturating_sub(style.inset().across()) / 2;
        let green = (0..canvas.width())
            .flat_map(|x| (0..canvas.height()).map(move |y| (x, y)))
            .filter(|&(x, y)| canvas.at(x, y) == 0xff00_ff00)
            .count();
        assert_eq!(green, (side * side) as usize);
        // In the middle across.
        let (left, _, width, _) = inset(
            inset(picker.layout(&theme).tile(1, 0), style.margin),
            style.inset(),
        );
        let inked = (0..canvas.width())
            .filter(|&x| (0..canvas.height()).any(|y| canvas.at(x, y) == 0xff00_ff00));
        let (first, last) = inked.fold((u32::MAX, 0), |(a, b), x| (a.min(x), b.max(x)));
        let left = left.unsigned_abs();
        assert_eq!(
            (first, last + 1),
            (left + (width - side) / 2, left + u32::midpoint(width, side))
        );
    }

    /// The middle of the tile `column` places across the line `line` lines
    /// down those in sight of the grid, as `picker` lays it out.
    fn cell_of(picker: &Picker, theme: &Theme, line: usize, column: usize) -> (i32, i32) {
        let (left, top, width, height) = picker.layout(theme).tile(line, column);
        (
            left + (width / 2).cast_signed(),
            top + (height / 2).cast_signed(),
        )
    }

    #[test]
    fn the_pointer_chooses_the_tile_it_is_over_and_a_click_starts_it() {
        let theme = Theme::default();
        let mut picker = grid(&EIGHT);
        let (x, y) = tile(0, 2);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Calendar"));
        let (x, y) = tile(1, 1);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Photos"));
        // Where no program is, nothing is chosen.
        let (x, y) = tile(1, 3);
        assert!(!picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Photos"));
        let (x, y) = tile(0, 1);
        let mut text = Text::new();
        let started = clicked(&mut picker, x, y, &theme, &mut text);
        assert_eq!(started, spawn(&["books", "--go"]));
        // A launcher wider than a line of tiles leaves what is over past
        // the last column to the last column, not to the next line.
        let wide = Theme::parse("launcher { min-width: 1000px; }").unwrap();
        let layout = Layout::of(&wide, true);
        let (left, top, width) = layout.list;
        assert!(width > 6 * layout.cell(), "something left over");
        let y = top + (layout.pitch / 2).cast_signed();
        assert!(picker.point(left + width.cast_signed() - 1, y, &wide));
        assert_eq!(picker.chosen(), Some("Maps"));
    }

    #[test]
    fn each_tile_has_its_icon_over_its_name_and_the_chosen_one_is_lit() {
        let root = tempfile::TempDir::new().unwrap();
        let green = "<svg xmlns='http://www.w3.org/2000/svg' width='8' height='8'>\
                     <rect width='8' height='8' fill='#00ff00'/></svg>";
        std::fs::write(root.path().join("books.svg"), green).unwrap();
        let mut icons = Icons::new(vec![root.path().to_owned()]);
        let theme = Theme::default();
        let show = Show {
            icons: true,
            ..NAMES
        };
        let apps = EIGHT.iter().map(|name| app(name)).collect();
        let mut picker = Picker::new(apps, show, Numbers::Point);
        picker.set_view(View::Mode(Mode::Programs));
        // The first lit, as Down from the field lights it.
        picker.key(Key::Down);
        let canvas = still(&picker, &theme, Scale::ONE, &mut icons);
        let layout = Layout::of(&theme, true);
        let style = theme.style(Part::LauncherTile, States::NONE);
        let inside = |line, column| {
            inset(
                inset(layout.tile(line, column), style.margin),
                style.inset(),
            )
        };
        // Books has its icon, half as wide as the tile's room, in the
        // middle at its top; Archive has none.
        let green_in = |(left, top, width, height): Area| {
            let xs = left.unsigned_abs()..(left.unsigned_abs() + width);
            let ys = top.unsigned_abs()..(top.unsigned_abs() + height);
            let all = xs.flat_map(|x| ys.clone().map(move |y| (x, y)));
            all.filter(|(x, y)| canvas.at(*x, *y) == 0xff00_ff00)
                .count()
        };
        let books = inside(0, 1);
        let side = books.2 / 2;
        assert_eq!(green_in(books), (side * side) as usize);
        let square = (books.0 + (side / 2).cast_signed(), books.1, side, side);
        assert_eq!(green_in(square), (side * side) as usize);
        assert_eq!(green_in(inside(0, 0)), 0);
        // Under the icon, the name: ink in its line, of the tile's colour.
        let ink = |(left, top, width, height): Area, color: u32| {
            let below = top + (side + UNDER).cast_signed();
            let xs = left.unsigned_abs()..(left.unsigned_abs() + width);
            let ys = below.unsigned_abs()..(top.unsigned_abs() + height);
            let mut all = xs.flat_map(|x| ys.clone().map(move |y| (x, y)));
            all.any(|(x, y)| canvas.at(x, y) == color)
        };
        let on_accent = theme
            .style(Part::LauncherTile, States::NONE.with(State::Active))
            .color;
        assert!(ink(inside(0, 0), argb(on_accent)), "the chosen one's name");
        assert!(ink(inside(0, 1), argb(style.color)), "another's");
        // The chosen one is lit, and no other.
        let lit_tile = lit_ground(&theme, Part::LauncherTile);
        let corner = |(left, top, _, _): Area| canvas.at(left.unsigned_abs(), top.unsigned_abs());
        assert_eq!(corner(inside(0, 0)), lit_tile);
        assert_ne!(corner(inside(0, 1)), lit_tile);
    }

    #[test]
    fn down_gives_the_programs_the_keyboard_and_every_arrow_walks_them() {
        let mut picker = several();
        typed(&mut picker, "f");
        assert_eq!(names_of(&picker), ["Files", "Firefox"]);
        // Down lights the first, rather than going past it.
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), Some("Files"));
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Firefox"), "walked, not the cursor");
        picker.key(across(Way::Back));
        assert_eq!(picker.chosen(), Some("Files"));
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Firefox"));
        assert_eq!(picker.query(), "f");
        // Up from the first gives the field the keyboard back, and Left
        // moves its cursor again.
        picker.key(Key::Up);
        picker.key(Key::Up);
        assert_eq!(picker.chosen(), Some("Files"));
        picker.key(across(Way::Back));
        typed(&mut picker, "x");
        assert_eq!(picker.query(), "xf");
        // Typing gives it back too.
        let mut picker = several();
        typed(&mut picker, "f");
        picker.key(Key::Down);
        typed(&mut picker, "i");
        picker.key(across(Way::Back));
        typed(&mut picker, "x");
        assert_eq!(picker.query(), "fxi");
        // With nothing to walk, Down leaves the keyboard with what is
        // typed, its cursor where it was, and Left goes on moving it.
        let mut none = several();
        typed(&mut none, "zz");
        none.key(across(Way::Back));
        none.key(Key::Down);
        none.key(across(Way::Back));
        typed(&mut none, "y");
        assert_eq!(none.query(), "yzz");
    }

    #[test]
    fn in_the_grid_down_gives_its_programs_the_keyboard_once_something_is_typed() {
        let mut picker = grid(&EIGHT);
        typed(&mut picker, "m");
        picker.key(Key::Down);
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Music"));
        // A click in the field gives the field the keyboard back.
        let theme = Theme::default();
        let (x, top, _, tall) = picker.typed_area(&theme, &mut Text::new());
        let mut text = Text::new();
        picker.click(x, top + tall.cast_signed() / 2, &theme, &mut text);
        picker.release();
        // With the field's keyboard, Enter's is the first again, and Right
        // moves the cursor rather than to the next program.
        assert_eq!(picker.chosen(), Some("Maps"));
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Maps"), "the cursor moved");
    }

    #[test]
    fn the_field_has_no_cursor_while_the_programs_have_the_keyboard() {
        let theme = Theme::default();
        // How many columns the cursor takes: drawn while it blinks on, and
        // never while it blinks off, as `cursor` compares.
        let inked = |picker: &Picker| cursor(picker).len();
        // In the grid, where every program is found with nothing typed.
        let mut picker = several();
        picker.set_view(View::Mode(Mode::Programs));
        assert_eq!(inked(&picker), 1, "the cursor alone");
        picker.key(Key::Down);
        assert_eq!(inked(&picker), 0);
        picker.key(Key::Up);
        assert_eq!(inked(&picker), 1);
        // The pointer over a program, even the first, lights it and takes
        // the keyboard to the programs as Down does.
        let (x, y) = tile(0, 0);
        assert!(picker.point(x, y, &theme));
        assert_eq!(inked(&picker), 0);
        assert!(!picker.point(x, y, &theme), "nothing new");
        let canvas = painted(&picker);
        assert_eq!(
            canvas.at(x.unsigned_abs(), (y - 30).unsigned_abs()),
            lit_ground(&theme, Part::LauncherTile)
        );
    }

    #[test]
    fn super_and_a_digit_go_to_the_modes_shown_and_super_and_0_back() {
        let mut picker = several();
        assert_eq!(picker.view(), View::Generic);
        assert_eq!(picker.key(Key::Mode(1)), Outcome::Stay);
        assert_eq!(picker.view(), View::Mode(Mode::Programs));
        // No other mode is built yet: the second is nothing.
        picker.key(Key::Mode(2));
        assert_eq!(picker.view(), View::Mode(Mode::Programs));
        picker.key(Key::Mode(0));
        assert_eq!(picker.view(), View::Generic);
        // Escape in a mode goes back, and only then closes.
        picker.key(Key::Mode(1));
        assert_eq!(picker.key(Key::Escape), Outcome::Stay);
        assert_eq!(picker.view(), View::Generic);
        assert_eq!(picker.key(Key::Escape), Outcome::Close);
        // Going to a mode gives what is typed the keyboard, nothing lit:
        // the first arrow lights the first again.
        picker.key(Key::Down);
        picker.key(Key::Mode(1));
        picker.key(across(Way::On));
        assert_eq!(picker.chosen(), Some("Calculator"));
        // Ordered otherwise, the programs are on their own digit.
        let order = omorfos_config::ModeOrder::try_from(vec![Mode::Actions, Mode::Programs]);
        let show = Show {
            order: order.unwrap(),
            ..NAMES
        };
        let apps = ["Files", "Firefox"].iter().map(|name| app(name)).collect();
        let mut ordered = Picker::new(apps, show, Numbers::Point);
        // Actions are not built yet, and take no number: the programs are
        // still the first.
        ordered.key(Key::Mode(1));
        assert_eq!(ordered.view(), View::Mode(Mode::Programs));
    }

    #[test]
    fn the_programs_mode_is_the_grid_and_finds_no_sums() {
        let mut picker = picker(&["1+1 Trainer", "Files"]);
        picker.key(Key::Mode(1));
        let wide = picker.size(&Theme::default()).0;
        assert_eq!(wide, Layout::of(&Theme::default(), true).width);
        typed(&mut picker, "1+1");
        assert_eq!(
            picker.chosen(),
            Some("1+1 Trainer"),
            "no answer in the grid"
        );
        picker.key(Key::Mode(0));
        assert_eq!(
            picker.size(&Theme::default()).0,
            Layout::new(&Theme::default()).width
        );
        assert_eq!(picker.chosen(), Some("2"), "the answer in the generic mode");
    }

    #[test]
    fn the_generic_mode_shows_a_top_hit_and_the_rest_under_their_heading() {
        let mut picker = several();
        typed(&mut picker, "fi");
        assert_eq!(names_of(&picker), ["Files", "Firefox"]);
        // The top hit under its heading, the other heading, and the rest
        // under it.
        assert!(picker.is_heading(0) && picker.is_heading(2));
        assert_eq!(picker.line_of(0), (1, 0));
        assert_eq!(picker.line_of(1), (3, 0));
        assert_eq!(picker.lines(), 4);
        assert_eq!(picker.key(Key::Enter), spawn(&["files", "--go"]));
        // One found, a top hit and no heading over nothing.
        typed(&mut picker, "r");
        assert!(picker.is_heading(0) && !picker.is_heading(2));
        assert_eq!(picker.lines(), 2);
        // A mode has no top hit and no heading.
        let tiles = grid(&["Files", "Firefox"]);
        assert!(!tiles.is_heading(0));
        assert_eq!(tiles.line_of(1), (0, 1));
    }

    #[test]
    fn a_sum_is_the_top_hit_and_the_programs_follow() {
        let mut picker = picker(&["Calculator", "Counter 1+1"]);
        typed(&mut picker, "1+1");
        assert_eq!(picker.chosen(), Some("2"));
        assert!(picker.is_heading(2));
        assert_eq!(picker.line_of(1), (3, 0));
        assert_eq!(picker.key(Key::Enter), copy("2"));
    }

    #[test]
    fn the_arrows_and_the_pointer_never_stop_on_a_heading() {
        let theme = Theme::default();
        let mut picker = several();
        typed(&mut picker, "fi");
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), Some("Files"), "the top hit lit");
        picker.key(Key::Down);
        assert_eq!(picker.chosen(), Some("Firefox"), "past the heading");
        picker.key(Key::Up);
        assert_eq!(picker.chosen(), Some("Files"));
        // The pointer over the heading lights nothing.
        let (x, y) = row(2);
        assert!(!picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Files"));
        let (x, y) = row(3);
        assert!(picker.point(x, y, &theme));
        assert_eq!(picker.chosen(), Some("Firefox"));
    }

    /// Where on line `line` of `picker` the key of Enter would be, from
    /// the right end of the room inside the row's padding, `back` units
    /// in; and the middle of the line, from top to bottom.
    fn enter_at(picker: &Picker, theme: &Theme, line: usize, back: u32) -> (u32, u32) {
        let layout = picker.layout(theme);
        let (left, top, width, tall) = picker.line_area(&layout, line);
        let item = theme.style(Part::LauncherItem, States::NONE);
        let right = left.unsigned_abs() + width - item.inset().right;
        (right - back, top.unsigned_abs() + tall / 2)
    }

    #[test]
    fn the_key_of_enter_is_drawn_on_what_enter_takes_and_on_no_other_row() {
        let theme = Theme::default();
        let mut picker = every();
        let surface = argb(theme.style(Part::Launcher, States::NONE).background);
        // While what is typed has the keyboard, on the top hit, line 1, and
        // not on the rows under the heading, lines 3 and 4.
        let at = |picker: &Picker, line: usize| {
            let (x, y) = enter_at(picker, &theme, line, 8);
            painted(picker).at(x, y)
        };
        assert_ne!(at(&picker, 1), surface, "on the top hit");
        assert_eq!(at(&picker, 3), surface);
        assert_eq!(at(&picker, 4), surface);
        // Down to the second: on it, lit, and no longer on the top hit.
        picker.key(Key::Down);
        picker.key(Key::Down);
        assert_ne!(at(&picker, 3), lit(&theme), "on the row lit");
        assert_eq!(at(&picker, 1), surface, "not on the top hit");
        // Drawn by its name where keys are named: wider than by its sign.
        let key = theme.style(Part::LauncherItemKey, States::NONE);
        let sign = KEYCAP + key.inset().across();
        let beyond = sign + 6;
        let (x, y) = enter_at(&picker, &theme, 3, beyond);
        assert_eq!(painted(&picker).at(x, y), lit(&theme), "a sign is narrower");
        picker.name_keys(KeyNames::Words);
        assert_ne!(painted(&picker).at(x, y), lit(&theme), "its name is wider");
        // While the modes have the keyboard, Enter goes to a mode: no row
        // has the key, the first among them.
        let mut modes = every();
        modes.key(Key::Up);
        assert!(modes.on_modes.is_some(), "the modes have the keyboard");
        assert_eq!(at(&modes, 1), surface, "not on the top hit");
    }

    #[test]
    fn the_row_lit_is_ringed_in_the_accent_and_the_top_hit_outlined_only_while_none_is() {
        let theme = Theme::default();
        let accent = argb(
            theme
                .style(Part::LauncherItem, States::NONE.with(State::Active))
                .border
                .left
                .color,
        );
        let mut picker = every();
        // The left end of line `line`, in the middle from top to bottom: the
        // ring of a lit row, or the outline of the top hit.
        let edge = |picker: &Picker, line: usize| {
            let layout = picker.layout(&theme);
            let (left, top, _, tall) = picker.line_area(&layout, line);
            painted(picker).at(left.unsigned_abs(), top.unsigned_abs() + tall / 2)
        };
        assert_eq!(edge(&picker, 1), accent, "the top hit, outlined");
        assert_ne!(edge(&picker, 3), accent);
        picker.key(Key::Down);
        picker.key(Key::Down);
        assert_eq!(edge(&picker, 3), accent, "the row lit, ringed");
        assert_ne!(edge(&picker, 1), accent, "the top hit not outlined");
        // While its ground slides to it, the row lit draws no ring of its
        // own: the ring is the ground's, where it has got to; and the top
        // hit stays without its outline.
        let layout = picker.layout(&theme);
        let below = picker.line_area(&layout, 5).1;
        picker.slide_lit(Some((0, below)));
        assert_ne!(edge(&picker, 3), accent, "not yet there");
        assert_ne!(edge(&picker, 1), accent, "the top hit, while it slides");
        // Nor while the ground slides back to it, before it gets there.
        picker.key(Key::Up);
        picker.slide_lit(Some((0, below)));
        assert_ne!(
            edge(&picker, 1),
            accent,
            "the top hit, the ground on its way"
        );
    }

    /// What the line at the foot of `picker` says: how many keys each part
    /// of it draws, and its message.
    fn said(picker: &Picker) -> Vec<(usize, &'static str)> {
        let legend = picker.legend().into_iter();
        legend.map(|(keys, says)| (keys.len(), says)).collect()
    }

    #[test]
    fn the_things_the_line_at_the_foot_says_are_set_apart_by_faint_dots() {
        let theme = Theme::parse("launcher > legend > separator { color: #ff00ff }").unwrap();
        let mut picker = several();
        typed(&mut picker, "f");
        let canvas = still(&picker, &theme, Scale::ONE, &mut Icons::default());
        // The runs of columns with the dot's colour in them, in the line.
        let layout = picker.layout(&theme);
        let launcher = theme.style(Part::Launcher, States::NONE);
        let above = layout.bare.saturating_sub(launcher.inset().bottom);
        let rows = above + picker.tall(&layout)..canvas.height();
        // Drawn small and smooth, the dot is magenta mixed with the glass:
        // much red and blue in it, and little green.
        let dotted = |pixel: u32| {
            let [_, red, green, blue] = pixel.to_be_bytes();
            red > 0x70 && blue > 0x70 && green < 0x50
        };
        let columns = (0..canvas.width()).map(|x| rows.clone().any(|y| dotted(canvas.at(x, y))));
        let columns: Vec<bool> = columns.collect();
        let runs = columns
            .windows(2)
            .filter(|pair| pair[1] && !pair[0])
            .count();
        // Open, Move and Clear: two dots between the three, none after the
        // last, and none before the count (ADR 123).
        let things = said(&picker).len();
        assert_eq!(things, 3);
        assert_eq!(runs, things - 1);
    }

    #[test]
    fn how_many_are_found_is_written_in_a_part_of_its_own_at_the_right() {
        let theme = Theme::parse("launcher > legend > status { color: #ff00ff }").unwrap();
        let mut picker = several();
        typed(&mut picker, "f");
        let canvas = still(&picker, &theme, Scale::ONE, &mut Icons::default());
        let layout = picker.layout(&theme);
        let launcher = theme.style(Part::Launcher, States::NONE);
        let above = layout.bare.saturating_sub(launcher.inset().bottom);
        let rows = above + picker.tall(&layout)..canvas.height();
        let magenta = |pixel: u32| {
            let [_, red, green, blue] = pixel.to_be_bytes();
            red > 0x70 && blue > 0x70 && green < 0x50
        };
        let inked = |columns: std::ops::Range<u32>| {
            columns
                .filter(|x| rows.clone().any(|y| magenta(canvas.at(*x, y))))
                .count()
        };
        // In its own colour, in the last fifth of the line, and nowhere else
        // (ADR 123); its font is the theme's monospaced one, so that its
        // figures stand in columns.
        let fifth = canvas.width() * 4 / 5;
        assert!(inked(fifth..canvas.width()) > 10, "how many, at the right");
        assert_eq!(inked(0..fifth), 0, "and nothing else in its colour");
        let font = theme.font(Part::LauncherLegendCount, States::NONE);
        assert_eq!(font.family, "JetBrains Mono, monospace");
    }

    #[test]
    fn escape_is_drawn_as_a_key_at_the_end_of_the_field_and_pressed_there_as_escape_is() {
        let theme = Theme::parse("launcher > input > kbd { background: #ff00ff }").unwrap();
        let magenta = 0xffff_00ff;
        let text = &mut Text::new();
        let mut picker = several();
        // At the right end of the field, with nothing typed and with
        // something (ADR 123).
        let (x, y, wide, high) = picker.escape_place(&theme, text);
        let (field_left, _, field_wide, _) = picker.layout(&theme).input;
        assert!(x + wide.cast_signed() <= field_left + field_wide.cast_signed());
        assert!(
            x > field_left + field_wide.cast_signed() / 2,
            "at its right end"
        );
        let ground = |picker: &Picker| {
            let canvas = still(picker, &theme, Scale::ONE, &mut Icons::default());
            // In its padding, half way down, clear of its corners.
            let middle = y.unsigned_abs() + high / 2;
            canvas.at((x + 3).unsigned_abs(), middle)
        };
        assert_eq!(ground(&picker), magenta, "with nothing typed");
        typed(&mut picker, "f");
        assert_eq!(ground(&picker), magenta, "with something typed");
        // What is typed never runs under it.
        let (left, _, room, _) = picker.typed_area(&theme, text);
        assert!(left + room.cast_signed() < x, "typed short of it");
        // Pressed and let go on it, anywhere down the field's end: what is
        // typed goes, and then the launcher closes.
        let end = (x + wide.cast_signed() / 2, y - 6);
        assert_eq!(
            clicked(&mut picker, end.0, end.1, &theme, text),
            Outcome::Stay
        );
        assert_eq!(picker.query(), "");
        assert_eq!(clicked(&mut picker, end.0, y, &theme, text), Outcome::Close);
        // Let go off it, nothing.
        let mut kept = several();
        typed(&mut kept, "f");
        let _ = kept.click(end.0, y, &theme, text);
        let _ = kept.let_go(field_left + 4, y + high.cast_signed() * 4, &theme, text);
        assert_eq!(kept.query(), "f");
        // Where keys are named, its name, wider.
        kept.name_keys(KeyNames::Words);
        assert!(kept.escape_place(&theme, text).2 > wide);
    }

    #[test]
    fn the_hairline_over_the_line_at_the_foot_runs_from_edge_to_edge() {
        let theme = Theme::default();
        let mut picker = several();
        typed(&mut picker, "f");
        let canvas = painted(&picker);
        let launcher = theme.style(Part::Launcher, States::NONE);
        let legend = theme.style(Part::LauncherLegend, States::NONE);
        let layout = picker.layout(&theme);
        let above = layout.bare.saturating_sub(launcher.inset().bottom);
        let line = above + picker.tall(&layout) + legend.margin.top;
        // On its row, just inside the launcher's border, the hairline, as in
        // the middle; and under it, the glass (ADR 123).
        let (edge, middle) = (launcher.border.left.width, canvas.width() / 2);
        let hairline = canvas.at(middle, line);
        assert_eq!(canvas.at(edge, line), hairline, "from the left edge");
        assert_eq!(
            canvas.at(canvas.width() - 1 - edge, line),
            hairline,
            "to the right"
        );
        assert_ne!(canvas.at(edge, line + 3), hairline, "a hairline");
    }

    #[test]
    fn the_line_at_the_foot_says_what_the_keys_do_to_what_is_lit_or_typed() {
        // Nothing typed, nothing listed: no line.
        let mut picker = several();
        assert!(!picker.legend_shown());
        // Programs found: Enter opens the first, Down takes the keyboard to
        // them, Escape takes away what is typed; once they have it, Up and
        // Down move among them.
        typed(&mut picker, "fi");
        assert!(picker.legend_shown());
        let found = [
            (1, "launcher-legend-open"),
            (1, "launcher-legend-move"),
            (1, "launcher-legend-clear"),
        ];
        assert_eq!(said(&picker), found);
        picker.key(Key::Down);
        assert_eq!(said(&picker)[1], (2, "launcher-legend-move"));
        picker.key(Key::Up);
        // A sum's answer, the top hit: Enter copies it.
        let mut sum = several();
        typed(&mut sum, "6*7");
        assert_eq!(said(&sum)[0], (1, "launcher-legend-copy"));
        // Nothing found: Escape alone.
        let mut nothing = several();
        typed(&mut nothing, "zzz");
        assert!(nothing.legend_shown());
        assert_eq!(said(&nothing), [(1, "launcher-legend-clear")]);
        // The grid, with nothing typed: the four arrows walk it, and Escape
        // goes back to everything.
        let tiles = grid(&["Calculator", "Files"]);
        let walked = [
            (1, "launcher-legend-open"),
            (4, "launcher-legend-move"),
            (1, "launcher-legend-all"),
        ];
        assert_eq!(said(&tiles), walked);
        // Something typed in the grid, which Left and Right move in: Down
        // alone, until the grid has the keyboard.
        let mut typed_in = grid(&["Calculator", "Files"]);
        typed(&mut typed_in, "c");
        assert_eq!(said(&typed_in)[1], (1, "launcher-legend-move"));
        typed_in.key(Key::Down);
        assert_eq!(said(&typed_in)[1], (4, "launcher-legend-move"));
        // While the keyboard is on the modes, Up from what is typed, what
        // the keys do there (ADR 123).
        picker.key(Key::Up);
        assert!(picker.on_modes.is_some());
        assert!(picker.legend_shown());
        let on_modes = [
            (1, "launcher-legend-go"),
            (2, "launcher-legend-move"),
            (1, "launcher-legend-back"),
        ];
        assert_eq!(said(&picker), on_modes);
    }

    #[test]
    fn the_line_at_the_foot_draws_its_keys_as_keys_or_by_their_names_and_the_count_at_its_right() {
        let theme = Theme::default();
        let mut picker = several();
        typed(&mut picker, "fi");
        let (_, height) = picker.size(&theme);
        let layout = Layout::new(&theme);
        let legend = theme.style(Part::LauncherLegend, States::NONE);
        let padding = theme.style(Part::Launcher, States::NONE).inset();
        // The strip of the line, inside its padding and the launcher's.
        let top = height - padding.bottom - layout.legend + legend.inset().top;
        let rows = top..height - padding.bottom;
        // Its padding from the launcher's border, whose hairline runs from
        // edge to edge, the words where they were (ADR 123).
        let (left, _, room) = layout.list;
        let edge = theme.style(Part::Launcher, States::NONE).border.left.width;
        let whole = 2 * left.unsigned_abs() + room;
        let across = edge + legend.inset().left..whole - edge - legend.inset().right;
        assert_eq!(
            across.start,
            left.unsigned_abs() + 12,
            "where the words were"
        );
        let key = argb(
            theme
                .style(Part::LauncherLegendKey, States::NONE)
                .background,
        );
        let has = |canvas: &Canvas, color: u32, columns: std::ops::Range<u32>| {
            rows.clone()
                .any(|y| columns.clone().any(|x| canvas.at(x, y) == color))
        };
        // By their signs: keys in boxes of their own.
        let signs = painted(&picker);
        assert!(has(&signs, key, across.clone()), "keys drawn as keys");
        // By their names: no boxes, the names in the words.
        picker.name_keys(KeyNames::Words);
        let named = painted(&picker);
        assert!(!has(&named, key, across.clone()), "keys named");
        // The count at the right: ink in the last tenth of the line, where
        // no key is.
        let right = across.end - room / 10..across.end;
        let near = |canvas: &Canvas| {
            let ground = canvas.at(across.end - 1, rows.start);
            rows.clone()
                .any(|y| right.clone().any(|x| canvas.at(x, y) != ground))
        };
        assert!(near(&signs) && near(&named), "how many are found");
        // Three keys, each in its box, Enter, Down and Escape; Enter's with
        // its sign drawn in it, in the key's colour.
        assert_eq!(boxes(&signs, key, (rows.clone(), across.clone())), 3);
        let sign = argb(theme.style(Part::LauncherLegendKey, States::NONE).color);
        let first = across.start..across.start + KEYCAP + 12;
        assert!(has(&signs, sign, first), "the sign of Enter in its box");
        // Named, the first part is the words with the key's name in them,
        // all of them drawn: ink at their start and towards their end.
        let words = Words::in_languages(&omorfos_i18n::LAUNCHER, &[]);
        let phrase = words.say("launcher-legend-open", &[("key", Value::Words("Enter"))]);
        let font = theme.font(Part::LauncherLegend, States::NONE);
        let wide = Text::new().measure(&phrase, font);
        let ground = named.at(across.end - 1, rows.start);
        let inked = |columns: std::ops::Range<u32>| {
            rows.clone()
                .any(|y| columns.clone().any(|x| named.at(x, y) != ground))
        };
        assert!(inked(across.start..across.start + 4), "{phrase}, its start");
        let end = across.start + wide;
        assert!(inked(end - 6..end), "{phrase}, its end");
    }

    /// How many boxes of `color` stand side by side in `rows`, across
    /// `columns`: how many runs of the columns that have it.
    fn boxes(
        canvas: &Canvas,
        color: u32,
        (rows, columns): (std::ops::Range<u32>, std::ops::Range<u32>),
    ) -> usize {
        let has = |x: u32| rows.clone().any(|y| canvas.at(x, y) == color);
        let marked: Vec<bool> = columns.map(has).collect();
        let starts = marked.windows(2).filter(|pair| !pair[0] && pair[1]).count();
        starts + usize::from(marked.first() == Some(&true))
    }

    #[test]
    fn what_does_not_fit_in_the_line_at_the_foot_is_left_out_before_the_count() {
        let words = Words::in_languages(&omorfos_i18n::LAUNCHER, &[]);
        // Where each part is placed, and each as wide as its words and its
        // keys, measured here: before the count, one after the other with
        // room between them; and how many fit.
        let placed = |theme: &Theme, picker: &Picker| {
            let mut text = Text::new();
            let font = theme.font(Part::LauncherLegend, States::NONE);
            let counted_at = 400;
            let places = picker.legend_places((&mut text, &words), theme, (0, counted_at));
            let mut next = 0;
            for place in &places {
                assert_eq!(place.at, next, "one after the other");
                let wide = text.measure(&place.before, font)
                    + legend_keys_wide(&mut text, theme, &place.keys)
                    + text.measure(&place.after, font);
                let ends = place.at + wide.cast_signed();
                assert!(ends <= counted_at, "{ends} is past the count");
                next = ends + LEGEND_APART.cast_signed();
            }
            places.len()
        };
        let mut picker = several();
        typed(&mut picker, "fi");
        assert_eq!(placed(&Theme::default(), &picker), 3, "all fit");
        picker.name_keys(KeyNames::Words);
        assert_eq!(placed(&Theme::default(), &picker), 3, "all fit, named");
        let large = "launcher > legend, launcher > legend > kbd { font-size: 30pt }";
        let large = Theme::parse(large).unwrap();
        let fit = placed(&large, &picker);
        assert!((1..3).contains(&fit), "{fit} of 3 fit, named");
        picker.name_keys(KeyNames::Signs);
        let fit = placed(&large, &picker);
        assert!((1..3).contains(&fit), "{fit} of 3 fit");
    }

    #[test]
    fn a_heading_at_the_top_of_what_is_in_sight_is_drawn_without_the_margin_above_it() {
        let theme = Theme::default();
        let mut picker = every();
        picker.fit(&theme, (1920, 480));
        // Scrolled to the heading over all but the top hit.
        assert!(picker.scroll(2));
        let canvas = painted(&picker);
        let layout = Layout::new(&theme);
        let (left, top, width) = layout.list;
        let ground = argb(theme.style(Part::Launcher, States::NONE).background);
        let across = left.unsigned_abs()..left.unsigned_abs() + width;
        let top = top.unsigned_abs();
        let line = top..top + layout.first_heading;
        let with_ink: Vec<u32> = line
            .filter(|y| across.clone().any(|x| canvas.at(x, *y) != ground))
            .collect();
        let (highest, lowest) = (with_ink[0], with_ink[with_ink.len() - 1]);
        let middle = top + layout.first_heading / 2;
        assert!(
            highest.midpoint(lowest).abs_diff(middle) <= 3,
            "{highest}..{lowest} round {middle}"
        );
    }

    #[test]
    fn a_heading_is_drawn_in_the_launchers_words_and_never_lit() {
        let theme = Theme::default();
        let mut picker = several();
        typed(&mut picker, "fi");
        picker.key(Key::Down);
        let canvas = painted(&picker);
        let (left, _, width) = Layout::new(&theme).list;
        // The middle of the heading's words: of its line, below the margin
        // above it.
        let (_, y) = row(2);
        let margin = theme.style(Part::LauncherHeading, States::NONE).margin.top;
        let y = y + (margin / 2).cast_signed();
        let ground = argb(theme.style(Part::Launcher, States::NONE).background);
        let across = left.unsigned_abs()..left.unsigned_abs() + width;
        let inked = across
            .clone()
            .filter(|x| canvas.at(*x, y.unsigned_abs()) != ground);
        assert!(inked.count() > 5, "its words");
        // Its words in the middle of what is under its margin, so that it
        // has more room above it than below; not in the middle of all of it.
        let layout = Layout::new(&theme);
        let line = y - (layout.heading / 2).cast_signed() + (margin / 2).cast_signed();
        let line = line.unsigned_abs()..line.unsigned_abs() + layout.heading;
        let with_ink: Vec<u32> = line
            .filter(|y| across.clone().any(|x| canvas.at(x, *y) != ground))
            .collect();
        let (highest, lowest) = (with_ink[0], with_ink[with_ink.len() - 1]);
        let below = y.unsigned_abs();
        assert!(
            highest.midpoint(lowest).abs_diff(below) <= 3,
            "{highest}..{lowest} round {below}"
        );
        assert!(
            across
                .into_iter()
                .all(|x| canvas.at(x, y.unsigned_abs()) != lit(&theme))
        );
    }

    #[test]
    fn nothing_typed_shows_nothing_and_nothing_found_one_line_with_no_gap() {
        let theme = Theme::default();
        let layout = Layout::new(&theme);
        let mut picker = several();
        assert_eq!(picker.lines(), 0);
        assert_eq!(picker.size(&theme).1, layout.bare, "the field alone");
        assert_eq!(picker.key(Key::Enter), Outcome::Stay);
        typed(&mut picker, "zzz");
        // Under the field, its margin, and at the foot the line that says
        // what the keys do.
        let under = layout.bare + layout.under + layout.legend;
        assert_eq!(picker.size(&theme).1, under + layout.pitch);
        // Headings are as tall as theirs, not a row's.
        let mut picker = several();
        typed(&mut picker, "fi");
        let tall = layout.first_heading + layout.heading + layout.top + layout.pitch;
        assert_eq!(picker.size(&theme).1, under + tall);
    }

    #[test]
    fn the_top_hit_is_outlined_and_the_headings_written_dim() {
        let theme = Theme::default();
        let mut picker = several();
        typed(&mut picker, "fi");
        let canvas = painted(&picker);
        let layout = Layout::new(&theme);
        // The top hit's outline, along its top, in its border's colour.
        let (left, top, width, _) = picker.line_area(&layout, 1);
        let style = theme.style(Part::LauncherTop, States::NONE);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let glass = canvas.at(left + 1, top.saturating_sub(4));
        // Along its top, between its round ends.
        let round = style.radius;
        let edge = (left + round..left + width - round).map(|x| canvas.at(x, top));
        assert!(
            edge.into_iter().all(|pixel| pixel != glass),
            "{:?}",
            style.border.top
        );
        // A heading's words have ink, in its colour, not lit.
        let (left, top, width, tall) = picker.line_area(&layout, 0);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let points = (left..left + width).flat_map(|x| (top..top + tall).map(move |y| (x, y)));
        let ground = canvas.at(left + width - 2, top + 1);
        let inked = points.filter(|(x, y)| canvas.at(*x, *y) != ground).count();
        assert!(inked > 10, "the heading's words");
    }

    #[test]
    fn the_field_has_the_modes_sign_before_it_and_its_words_while_empty() {
        let theme = Theme::default();
        let layout = Layout::new(&theme);
        let (left, top, _, tall) = layout.input;
        let glass = argb(theme.style(Part::Launcher, States::NONE).background);
        let inked = |canvas: &Canvas, xs: std::ops::Range<u32>| {
            let ys = top.unsigned_abs()..top.unsigned_abs() + tall;
            xs.flat_map(|x| ys.clone().map(move |y| (x, y)))
                .filter(|(x, y)| canvas.at(*x, *y) != glass)
                .count()
        };
        // The sign in the field's start, before where the text begins.
        let mut picker = several();
        let text_left = picker.typed_area(&theme, &mut Text::new()).0.unsigned_abs();
        let sign = left.unsigned_abs()..text_left;
        let generic = painted(&picker);
        assert!(
            inked(&generic, sign.clone()) > 20,
            "the generic mode's sign"
        );
        // The mode's words, while nothing is typed: well along the field.
        let words = text_left + 60..text_left + 120;
        assert!(inked(&generic, words.clone()) > 20, "its words");
        typed(&mut picker, "f");
        assert_eq!(
            inked(&painted(&picker), words.clone()),
            0,
            "gone as one types"
        );
        // Another mode, another sign and other words.
        let mut grid = several();
        grid.set_view(View::Mode(Mode::Programs));
        let tiles = painted(&grid);
        let (tile_left, _, _, _) = grid.typed_area(&theme, &mut Text::new());
        let tile_sign = Layout::of(&theme, true).input.0.unsigned_abs()..tile_left.unsigned_abs();
        let picture = |canvas: &Canvas, xs: std::ops::Range<u32>, y: u32| {
            xs.map(|x| canvas.at(x, y)).collect::<Vec<_>>()
        };
        let middle = top.unsigned_abs() + tall / 2;
        assert_ne!(
            picture(&generic, sign.clone(), middle),
            picture(&tiles, tile_sign, middle),
            "another sign"
        );
    }

    #[test]
    fn the_empty_launcher_has_as_much_room_under_the_field_as_over_it() {
        let theme = Theme::default();
        let launcher = theme.style(Part::Launcher, States::NONE);
        let input = theme.style(Part::LauncherInput, States::NONE);
        let edge = launcher.inset().top;
        assert_eq!(edge, launcher.inset().bottom);
        let empty = several();
        assert_eq!(empty.size(&theme).1, 2 * edge + input.height);
        let (_, top, _, tall) = Layout::new(&theme).input;
        assert_eq!(top.unsigned_abs(), edge);
        assert_eq!(empty.size(&theme).1 - (top.unsigned_abs() + tall), edge);
        // With something under it, the field's margin parts the two, and
        // the line at the foot says what the keys do.
        let mut found = several();
        typed(&mut found, "zzz");
        let layout = Layout::new(&theme);
        let under = input.margin.bottom + layout.pitch + layout.legend;
        assert_eq!(found.size(&theme).1, 2 * edge + input.height + under);
    }

    #[test]
    fn twice_the_text_makes_the_field_the_headings_and_the_rows_taller_rather_than_cut() {
        // At the built-in theme's sizes the text fits what the theme gives.
        let theme = Theme::default();
        let normal = Layout::new(&theme);
        assert_eq!(
            (normal.input.3, normal.heading, normal.first_heading),
            (56, 35, 23)
        );
        // The modes each on glass that is its button: a button of 30, its
        // key a line of 9pt and a hairline over and under it, with 6 over
        // and under that, in its own hairline, and the room of 8 under them
        // (ADR 123).
        assert_eq!(
            (normal.pitch, normal.top, normal.modes),
            (56, 64, 30 + 2 + 8)
        );
        let large = Theme::parse(
            "launcher > input { font-size: 40pt }\n\
             launcher > list > item, launcher > list > item.top,\n\
             launcher > list > item > description, launcher > list > heading,\n\
             launcher > modes > button { font-size: 22pt }",
        )
        .unwrap();
        let layout = Layout::new(&large);
        // 40pt is a line of 66, and the field has no padding over or under.
        assert_eq!(layout.input.3, 66);
        // 22pt is a line of 36: a heading's alone with its padding of 4
        // over and under and its margin of 12 above, a row's two with its
        // padding of 8 over and under, the top hit's with its padding of 7
        // and its border, and a mode's button with its padding and its
        // hairline, and the room under it.
        assert_eq!(layout.heading, 36 + 8 + 12);
        assert_eq!(layout.pitch, 36 + 36 + 16);
        assert_eq!(layout.top, 36 + 36 + 14 + 2);
        assert_eq!(layout.modes, 36 + 12 + 2 + 8);
        // The top hit by its own font, and a mode's button with its own
        // padding.
        let top = Theme::parse("launcher > list > item.top { font-size: 22pt }").unwrap();
        assert_eq!(Layout::new(&top).top, 36 + 18 + 14 + 2);
        let modes = "launcher > modes > button { font-size: 22pt; padding: 8px 0 }";
        let modes = Theme::parse(modes).unwrap();
        // Its padding the theme's in every state, the ring of 2 inside the
        // edge of the one the keyboard is on makes that one the tallest.
        assert_eq!(Layout::new(&modes).modes, 36 + 16 + 4 + 8);
        // The row lit written larger than the rest: every row as tall as
        // it, so that neither of its lines is cut; what the program says of
        // itself, given no size of its own, takes its row's (ADR 110).
        let lit = "launcher > list > item:checked { font-size: 22pt }";
        assert_eq!(Layout::new(&Theme::parse(lit).unwrap()).pitch, 36 + 36 + 16);
        // A mode's key written larger: its chip, and the row, as tall as a
        // line of it.
        let key = "launcher > modes > button > kbd { font-size: 18pt }";
        let key = Theme::parse(key).unwrap();
        let chip = key
            .style(Part::LauncherModeKey, States::NONE)
            .inset()
            .down();
        assert_eq!(chip_tall(&key, States::NONE), 30 + chip);
        let mode = key.style(Part::LauncherMode, States::NONE).inset().down();
        assert_eq!(Layout::new(&key).modes, 30 + chip + mode + 8);
        // A mode's button written larger only under the pointer, or only
        // while it is shown, and its key only on the mode shown: the row
        // as tall as the largest, a line of 40pt being 66.
        for rule in [
            "launcher > modes > button:hover { font-size: 40pt }",
            "launcher > modes > button:checked { font-size: 40pt }",
            "launcher > modes > button:focus { font-size: 40pt }",
        ] {
            let theme = Theme::parse(rule).unwrap();
            let mode = theme.style(Part::LauncherMode, States::NONE).inset().down();
            assert_eq!(Layout::new(&theme).modes, 66 + mode + 8, "{rule}");
        }
        // The row lit, or a tile lit, given more room round it: every row,
        // or line of tiles, has as much, so that its text keeps all its own.
        let margin = "launcher > list > item { font-size: 22pt }\n\
                      launcher > list > item:checked { margin: 8px 0 }";
        assert_eq!(
            Layout::new(&Theme::parse(margin).unwrap()).pitch,
            36 + 36 + 16 + 16
        );
        let tiles = Theme::parse("launcher > grid > item:checked { margin: 8px }").unwrap();
        let wider = Layout::of(&tiles, true).pitch - Layout::of(&theme, true).pitch;
        assert_eq!(wider, 16);
        // A tile written larger lit: every tile as tall as that one.
        let tile = "launcher > grid > item:checked { font-size: 40pt }";
        let grid = Layout::of(&Theme::parse(tile).unwrap(), true).pitch;
        assert_eq!(grid - Layout::of(&theme, true).pitch, 66 - 18);
        let key = "launcher > modes > button:checked > kbd { font-size: 40pt }";
        let key = Theme::parse(key).unwrap();
        let chip = key
            .style(Part::LauncherModeKey, States::NONE)
            .inset()
            .down();
        let mode = key.style(Part::LauncherMode, States::NONE).inset().down();
        assert_eq!(Layout::new(&key).modes, 66 + chip + mode + 8);
        // A name larger than what is said under it has the more room: all
        // a line of it needs, where halves would cut it.
        assert_eq!(name_room(54, (36, 18)), 36);
        assert_eq!(name_room(36, (18, 18)), 18);
        // And the launcher is as much taller as what it shows.
        let mut found = every();
        typed(&mut found, "e");
        let (before, after) = (found.size(&theme).1, found.size(&large).1);
        assert!(after > before, "{before} to {after}");
    }

    /// How many of `rows` of `canvas` have anything but `ground` on them,
    /// across `columns`.
    fn inked_rows(
        canvas: &impl Pixels,
        ground: u32,
        (rows, columns): (std::ops::Range<u32>, std::ops::Range<u32>),
    ) -> usize {
        rows.filter(|&y| columns.clone().any(|x| canvas.at(x, y) != ground))
            .count()
    }

    /// How many rows `words` ink in `font`, drawn with room to spare.
    fn rows_alone(words: &str, font: &omorfos_config::Font) -> usize {
        let mut canvas = Canvas::scaled(1200, 300, Scale::ONE);
        let ink = Theme::default()
            .style(Part::LauncherItem, States::NONE)
            .color;
        Text::new().draw(&mut canvas, words, (0, 0, 1200, 300), ink, font);
        let ground = canvas.at(1199, 299);
        inked_rows(&canvas, ground, (0..300, 0..1200))
    }

    #[test]
    fn a_row_draws_its_name_whole_when_it_is_written_larger_than_what_is_said_under_it() {
        let theme = Theme::parse("launcher > list > item { font-size: 40pt }").unwrap();
        let show = Show {
            descriptions: true,
            ..NAMES
        };
        let names = ["Hjgy", "Hjgyq"];
        let mut picker = Picker::new(
            names.iter().map(|name| app(name)).collect(),
            show,
            Numbers::Point,
        );
        typed(&mut picker, "hj");
        let canvas = still(&picker, &theme, Scale::ONE, &mut Icons::default());
        // The row under the second heading, Hjgyq, and what it says.
        let layout = picker.layout(&theme);
        let (left, top, width, tall) = picker.line_area(&layout, 3);
        let item = theme.style(Part::LauncherItem, States::NONE);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let across = left + item.inset().left..left + width - item.inset().right;
        let ground = canvas.at(across.end - 1, top + tall / 2);
        let inked = inked_rows(&canvas, ground, (top..top + tall, across));
        let name = theme.font(Part::LauncherItem, States::NONE);
        let said = theme.font(Part::LauncherDescription, States::NONE);
        let whole = rows_alone("Hjgyq", name) + rows_alone("A hjgyq of sorts", said);
        assert!(inked + 3 >= whole, "{inked} of {whole}");
    }

    #[test]
    fn a_modes_key_is_drawn_whole_with_its_sign_in_the_middle_when_written_larger() {
        let theme = Theme::parse("launcher > modes > button > kbd { font-size: 40pt }").unwrap();
        let text = &mut Text::new();
        let mut picker = several();
        picker.hover(true);
        let canvas = modes_painted(&picker, &theme);
        // The chip after the name of every program's mode.
        let style = theme.style(Part::LauncherMode, States::NONE);
        let font = theme.font(Part::LauncherMode, States::NONE);
        let area = picker.mode_area(View::Mode(Mode::Programs), &theme, text);
        let (left, top, _, tall) = inset(area.unwrap_or_default(), style.inset());
        let side = modes_row(&theme).1;
        let chip = theme.style(Part::LauncherModeKey, States::NONE);
        let key_font = theme.font(Part::LauncherModeKey, States::NONE);
        let high = chip_tall(&theme, States::NONE);
        let at = left.unsigned_abs() + side + BESIDE + text.measure("Programs", font) + CHIP_APART;
        let down = top.unsigned_abs() + (tall - high) / 2;
        let inner = down + chip.inset().top..down + high - chip.inset().bottom;
        let start = at + chip.inset().left;
        // The chip's own ground, between the sign and the digit.
        let ground = canvas.at(start + KEYCAP + 1, inner.start);
        let sign = start..start + KEYCAP;
        let inked: Vec<u32> = inner
            .clone()
            .filter(|&y| sign.clone().any(|x| canvas.at(x, y) != ground))
            .collect();
        let (first, last) = (inked[0], inked[inked.len() - 1]);
        let middle = inner.start + inner.end;
        assert!(
            (first + last).abs_diff(middle) <= 4,
            "{first}..{last} in {inner:?}"
        );
        let digit = start + KEYCAP + KEYS_BETWEEN;
        let digit = (inner, digit..digit + text.measure("1", key_font));
        assert!(inked_rows(&canvas, ground, digit) + 2 >= rows_alone("1", key_font));
    }

    #[test]
    fn a_mode_s_key_is_drawn_in_its_mode_s_states() {
        let theme = Theme::parse(
            "launcher > modes > button:hover > kbd { background: #ff0000; }\n\
             launcher > modes > button:focus > kbd { font-size: 30pt; }",
        )
        .unwrap();
        let text = &mut Text::new();
        let mut picker = several();
        picker.hover(true);
        let programs = View::Mode(Mode::Programs);
        let (x, y) = mode_middle(&picker, programs).unwrap_or_default();
        picker.point_modes(Some((x, y)), &theme, text);
        let canvas = modes_painted(&picker, &theme);
        let red = |view| {
            let area = picker.mode_area(view, &theme, &mut Text::new());
            let (left, top, wide, tall) = area.unwrap_or_default();
            let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
            let place = (left..left + wide).flat_map(|x| (top..top + tall).map(move |y| (x, y)));
            let red = |pixel: u32| pixel >> 16 & 0xff > 150 && pixel >> 8 & 0xff < 80;
            place.filter(|(x, y)| red(canvas.at(*x, *y))).count()
        };
        assert!(red(programs) > 20, "under the pointer");
        assert_eq!(red(View::Generic), 0, "not");
        // Every button as tall as its key with the keyboard on it.
        let focused = States::NONE.with(State::Focused);
        assert!(mode_button(&theme) >= chip_tall(&theme, focused));
        assert!(chip_tall(&theme, focused) > chip_tall(&theme, States::NONE));
    }

    #[test]
    fn every_mode_puts_the_field_at_the_same_height_on_the_screen() {
        let theme = Theme::default();
        for screen in [1080, 720, 480, 100] {
            let mut picker = several();
            picker.fit(&theme, (1920, screen));
            let generic = picker.top(&theme, screen);
            picker.set_view(View::Mode(Mode::Programs));
            picker.fit(&theme, (1920, screen));
            assert_eq!(picker.top(&theme, screen), generic, "on {screen}");
            // And the grid, as tall as it can be, still on the screen.
            let (_, _, _, tallest) = picker.layout(&theme).whole(picker.room);
            assert!(generic + tallest <= screen.max(tallest), "on {screen}");
        }
    }

    /// What has a colour at each point: a picture, or the modes' row.
    trait Pixels {
        /// The colour at a point.
        fn at(&self, x: u32, y: u32) -> u32;
    }

    impl Pixels for Canvas {
        fn at(&self, x: u32, y: u32) -> u32 {
            Self::at(self, x, y)
        }
    }

    /// The modes as they are drawn over the launcher, each on its own
    /// glass, where that stands in their row.
    struct Row(Vec<(Area, Canvas)>);

    impl Pixels for Row {
        /// The colour at a point of the row: the glass's it is on, or
        /// nothing at all between them.
        fn at(&self, x: u32, y: u32) -> u32 {
            let (x, y) = (x.cast_signed(), y.cast_signed());
            let on = self.0.iter().find(|((left, top, wide, tall), _)| {
                (*left..left.saturating_add_unsigned(*wide)).contains(&x)
                    && (*top..top.saturating_add_unsigned(*tall)).contains(&y)
            });
            on.map_or(0, |((left, top, ..), canvas)| {
                canvas.at((x - left).unsigned_abs(), (y - top).unsigned_abs())
            })
        }
    }

    impl Row {
        /// How wide the row is, from the first glass's left to the last's
        /// right.
        fn width(&self) -> u32 {
            let last = self.0.last().map(|(area, _)| *area).unwrap_or_default();
            last.0.saturating_add_unsigned(last.2).unsigned_abs()
        }
    }

    /// The modes as they are drawn over the launcher, under `theme`.
    fn modes_painted(picker: &Picker, theme: &Theme) -> Row {
        let text = &mut Text::new();
        let glasses = picker.mode_glasses(theme, text);
        assert!(!glasses.is_empty(), "the modes are shown");
        let look = (theme, Scale::ONE);
        let painted = glasses.into_iter().map(|place| {
            let drawn = picker.paint_mode(&place, text, look, &mut Icons::default());
            (place.area(), drawn)
        });
        Row(painted.collect())
    }

    #[test]
    fn each_mode_stands_on_glass_of_its_own_beside_the_next() {
        let theme = Theme::default();
        let text = &mut Text::new();
        let mut picker = several();
        picker.hover(true);
        let glasses = picker.mode_glasses(&theme, text);
        let views: Vec<View> = glasses.iter().map(ModeGlass::view).collect();
        assert_eq!(views, [View::Generic, View::Mode(Mode::Programs)]);
        // Side by side, 8 apart, the row from the first's left to the
        // last's right, as tall as one.
        let (first, second) = (glasses[0].area(), glasses[1].area());
        assert_eq!(first.0, 0);
        assert_eq!(second.0, first.0 + first.2.cast_signed() + 8);
        assert_eq!((first.1, second.1, first.3), (0, 0, second.3));
        let row = picker.modes_size(&theme, text);
        assert_eq!(row, Some((second.0.unsigned_abs() + second.2, first.3)));
        // Each button on its glass, in its border and padding.
        let around = theme.style(Part::LauncherModes, States::NONE).inset();
        for place in glasses {
            let (view, (left, top, wide, tall)) = (place.view(), place.area());
            let button = picker.mode_area(view, &theme, text).unwrap_or_default();
            let inside = (
                left + around.left.cast_signed(),
                top + around.top.cast_signed(),
                wide - around.across(),
                tall - around.down(),
            );
            assert_eq!(button, inside, "{view:?}");
            // Drawn as large as its glass; the mode shown, everything's,
            // filled to just inside its hairline, nothing of the glass round
            // it (ADR 123).
            let look = (&theme, Scale::ONE);
            let drawn = picker.paint_mode(&place, text, look, &mut Icons::default());
            assert_eq!((drawn.width(), drawn.height()), (wide, tall));
            let filled = theme.style(Part::LauncherMode, States::NONE.with(State::Active));
            let fill = drawn.at(wide / 2, 1) == argb(filled.background);
            assert_eq!(fill, view == View::Generic, "{view:?}");
        }
        // None while they are not shown.
        picker.hover(false);
        assert_eq!(picker.mode_glasses(&theme, text), Vec::new());
    }

    /// A click at a point of the modes, in their own units: pressed and
    /// let go there.
    fn clicked_modes(picker: &mut Picker, (x, y): (i32, i32), theme: &Theme) {
        let text = &mut Text::new();
        picker.click_modes(x, y, theme, text);
        picker.let_go_modes(Some((x, y)), theme, text);
    }

    /// The middle of the button for `view` in the row of modes, while it
    /// is shown.
    fn mode_middle(picker: &Picker, view: View) -> Option<(i32, i32)> {
        let theme = Theme::default();
        let area = picker.mode_area(view, &theme, &mut Text::new());
        area.map(|(left, top, wide, tall)| {
            let middle = |at: i32, across: u32| at.saturating_add_unsigned(across / 2);
            (middle(left, wide), middle(top, tall))
        })
    }

    #[test]
    fn the_modes_are_offered_over_the_launcher_while_the_pointer_is_over_it_whatever_is_typed() {
        let theme = Theme::default();
        let text = &mut Text::new();
        let mut picker = several();
        picker.fit(&theme, (1920, 1080));
        let (_, alone) = picker.size(&theme);
        assert_eq!(picker.modes_size(&theme, text), None, "not until hovered");
        assert_eq!(picker.mode_glasses(&theme, text), Vec::new(), "nor drawn");
        // The pointer over the launcher: the modes on their own, as tall as
        // a mode's button in their border and padding, and the launcher no
        // taller for them (ADR 123).
        assert!(picker.hover(true));
        let modes = theme.style(Part::LauncherModes, States::NONE);
        let (_, tall) = picker.modes_size(&theme, text).expect("shown");
        assert_eq!(tall, mode_button(&theme) + modes.inset().down());
        assert_eq!(picker.size(&theme).1, alone);
        assert!(!picker.hover(true), "nothing new");
        // Whatever is typed.
        typed(&mut picker, "f");
        assert!(picker.modes_size(&theme, text).is_some());
        // And gone as the pointer leaves.
        assert!(picker.hover(false));
        assert_eq!(picker.modes_size(&theme, text), None);
        // While the keyboard is on them, Up from what is typed, shown with
        // no pointer.
        picker.key(Key::Up);
        assert!(picker.on_modes.is_some());
        assert!(picker.modes_size(&theme, text).is_some());
        // On a screen with no room above the launcher for them, never: and
        // Up does nothing.
        let mut short = several();
        short.fit(&theme, (1920, 200));
        assert!(short.top(&theme, 200) < Layout::new(&theme).modes);
        short.hover(true);
        assert_eq!(short.modes_size(&theme, text), None);
        short.key(Key::Up);
        assert!(short.on_modes.is_none());
    }

    #[test]
    fn a_click_on_a_mode_goes_to_it_and_the_one_shown_is_lit() {
        let theme = Theme::default();
        let text = &mut Text::new();
        let mut picker = several();
        picker.hover(true);
        let lit = argb(
            theme
                .style(Part::LauncherMode, States::NONE.with(State::Active))
                .background,
        );
        // Near the button's left, half-way down, clear of its sign and its
        // words, on the modes' own surface.
        let at = |picker: &Picker, view| {
            let (_, y) = mode_middle(picker, view).unwrap_or_default();
            let area = picker.mode_area(view, &theme, &mut Text::new());
            let (left, ..) = area.unwrap_or_default();
            modes_painted(picker, &theme).at(left.unsigned_abs() + 3, y.unsigned_abs())
        };
        assert_eq!(at(&picker, View::Generic), lit, "everything, shown");
        let programs = View::Mode(Mode::Programs);
        let unmarked = at(&picker, programs);
        assert_ne!(unmarked, lit);
        // The pointer over a mode marks it, in the theme's see-through
        // tint over the modes' glass.
        let (x, y) = mode_middle(&picker, programs).unwrap_or_default();
        assert!(picker.point_modes(Some((x, y)), &theme, text));
        assert!(
            !picker.point_modes(Some((x + 1, y)), &theme, text),
            "nothing new"
        );
        let marked = at(&picker, programs);
        assert!(![unmarked, lit].contains(&marked), "{marked:#x}");
        // A click goes to it, keeping what is typed.
        typed(&mut picker, "f");
        clicked_modes(&mut picker, (x, y), &theme);
        assert_eq!(picker.view(), programs);
        assert_eq!(picker.query(), "f");
        assert_eq!(at(&picker, programs), lit);
        assert_ne!(at(&picker, View::Generic), lit);
        let all = mode_middle(&picker, View::Generic).unwrap_or_default();
        clicked_modes(&mut picker, all, &theme);
        assert_eq!(picker.view(), View::Generic);
        // Pressed on one and let go off the modes, or on another, it goes
        // nowhere.
        picker.click_modes(x, y, &theme, text);
        picker.let_go_modes(None, &theme, text);
        assert_eq!(picker.view(), View::Generic);
        picker.click_modes(x, y, &theme, text);
        picker.pressed_over_modes(Some(all), &theme, text);
        picker.let_go_modes(Some(all), &theme, text);
        assert_eq!(picker.view(), View::Generic);
        // Off the modes the pointer marks none.
        assert!(picker.point_modes(None, &theme, text));
        assert!(!picker.point_modes(None, &theme, text), "none already");
        // Each mode has its name, and its digit after it but everything.
        let words = Words::in_languages(&omorfos_i18n::LAUNCHER, &[]);
        assert_eq!(words.say("launcher-mode-all", &[]), "All");
        assert_eq!(words.say("launcher-mode-programs", &[]), "Programs");
        let everything = picker
            .mode_area(View::Generic, &theme, text)
            .unwrap_or_default();
        let grid = picker.mode_area(programs, &theme, text).unwrap_or_default();
        assert!(
            grid.0 > everything.0 + everything.2.cast_signed(),
            "side by side"
        );
    }

    #[test]
    fn drawn_on_its_way_to_another_size_the_field_keeps_to_its_edge() {
        let theme = Theme::default();
        let mut picker = several();
        let natural = picker.size(&theme);
        let start = picker.typed_area(&theme, &mut Text::new()).0;
        let (_, _, field, _) = picker.layout(&theme).input;
        // Wider and taller on its way: drawn as large as it is so far, the
        // field as much wider, and the sign and the text as far from the
        // left edge.
        let on_its_way = (natural.0 + 200, natural.1 + 40);
        picker.draw_at(Some(on_its_way));
        assert_eq!(picker.size(&theme), natural, "where it is going");
        let canvas = painted(&picker);
        assert_eq!((canvas.width(), canvas.height()), on_its_way);
        assert_eq!(picker.typed_area(&theme, &mut Text::new()).0, start);
        assert_eq!(picker.layout(&theme).input.2, field + 200);
        picker.draw_at(None);
        assert_eq!(painted(&picker).width(), natural.0);
    }

    #[test]
    fn while_the_lit_row_slides_the_key_of_enter_goes_with_its_ground() {
        let theme = Theme::parse("launcher > list > item > kbd { background: #ff00ff }").unwrap();
        let magenta = 0xffff_00ff;
        let keyed = |picker: &Picker| {
            let canvas = still(picker, &theme, Scale::ONE, &mut Icons::default());
            let all = (0..canvas.height()).flat_map(|y| (0..canvas.width()).map(move |x| (x, y)));
            let ys: Vec<i32> = all
                .filter(|(x, y)| canvas.at(*x, *y) == magenta)
                .map(|(_, y)| y.cast_signed())
                .collect();
            ys
        };
        // From the top hit, line 1, to Files, line 3, past the heading.
        let mut picker = every();
        picker.key(Key::Down);
        let first = picker.lit_place(&theme).unwrap_or_default();
        picker.key(Key::Down);
        let second = picker.lit_place(&theme).unwrap_or_default();
        let (from, to) = (row(1).1, row(3).1);
        // Half way, the key is between the two, on the ground as it goes,
        // and on neither row.
        picker.slide_lit(Some((0, first.1.midpoint(second.1))));
        let ys = keyed(&picker);
        assert!(!ys.is_empty(), "drawn");
        assert!(
            ys.iter().all(|y| (from + 10..to - 10).contains(y)),
            "{ys:?} between {from} and {to}"
        );
        // Arrived, on Files' row.
        picker.slide_lit(None);
        let ys = keyed(&picker);
        assert!(ys.iter().all(|y| y.abs_diff(to) <= 12), "{ys:?} on {to}");
    }

    #[test]
    fn while_the_lit_row_slides_its_ground_is_drawn_where_it_has_got_to_in_the_list() {
        let theme = Theme::default();
        let lit = lit(&theme);
        let layout = Layout::new(&theme);
        // Towards the right-hand end of line `line`, clear of any words
        // and of the key of Enter.
        let at = |canvas: &Canvas, line: i32| {
            let (_, y) = row(line);
            let (left, _, width) = layout.list;
            canvas.at(left.unsigned_abs() + width - 80, y.unsigned_abs())
        };
        let mut picker = every();
        assert_eq!(picker.lit_place(&theme), None, "nothing lit");
        // The top hit, under its heading, and Files, under the next.
        picker.key(Key::Down);
        let first = picker.lit_place(&theme).unwrap_or_default();
        assert_eq!(first, (0, layout.first_heading.cast_signed()));
        picker.key(Key::Down);
        let second = picker.lit_place(&theme).unwrap_or_default();
        let apart = (layout.top + layout.heading).cast_signed();
        assert_eq!(second, (0, first.1 + apart));
        // Half way there: over the heading between them, and not yet over
        // the middle of Files' row.
        picker.slide_lit(Some((0, first.1 + apart / 2)));
        let canvas = painted(&picker);
        assert_eq!(at(&canvas, 2), lit, "between");
        assert_ne!(at(&canvas, 3), lit, "not there yet");
        assert_ne!(at(&canvas, 1), lit, "nor still where it was");
        // Never past the list, into the field above it.
        picker.slide_lit(Some((0, -200)));
        let canvas = painted(&picker);
        let (left, top, width) = layout.list;
        let above = (0..top.unsigned_abs())
            .flat_map(|y| (left.unsigned_abs()..left.unsigned_abs() + width).map(move |x| (x, y)));
        assert!(above.into_iter().all(|(x, y)| canvas.at(x, y) != lit));
        // Arrived, it is the row's own.
        picker.slide_lit(None);
        assert_eq!(at(&painted(&picker), 3), lit);
        // Back up to the top hit, half way: its ground is the top hit's,
        // over the heading between them.
        let mut back = every();
        back.key(Key::Down);
        back.key(Key::Down);
        back.key(Key::Up);
        assert_eq!(back.lit_place(&theme), Some(first));
        back.slide_lit(Some((0, first.1 + apart / 2)));
        let top = lit_ground(&theme, Part::LauncherTop);
        assert_eq!(at(&painted(&back), 2), top, "the top hit's ground, between");
        // Across the grid, half way from the first tile to the second.
        let mut grid = several();
        grid.set_view(View::Mode(Mode::Programs));
        grid.key(Key::Down);
        let (_, down) = grid.lit_place(&theme).unwrap_or_default();
        grid.key(Key::Edit(Edit::Move {
            way: Way::On,
            reach: Reach::Character,
            choosing: false,
        }));
        let cell = Layout::of(&theme, true).cell().cast_signed();
        assert_eq!(grid.lit_place(&theme), Some((cell, down)));
        grid.slide_lit(Some((cell / 2, down)));
        let tile = lit_ground(&theme, Part::LauncherTile);
        let (left, top_, wide, _) = Layout::of(&theme, true).tile(0, 0);
        let canvas = painted(&grid);
        let y = top_.unsigned_abs() + 10;
        // Where the first tile and the second meet, lit; the first's own
        // left end, not.
        let meet = left.unsigned_abs() + wide;
        assert_eq!(canvas.at(meet, y), tile, "between them");
        assert_ne!(
            canvas.at(left.unsigned_abs() + 4, y),
            tile,
            "the first's end"
        );
        // Scrolled, it is where it is in the list as a whole.
        picker.room = 2;
        picker.scroll(2);
        assert_eq!(picker.lit_place(&theme), Some(second));
    }

    #[test]
    fn the_field_s_sign_turns_from_the_last_mode_s_into_the_next() {
        let theme = Theme::default();
        let input = theme.style(Part::LauncherInput, States::NONE);
        let inside = inset(Layout::new(&theme).input, input.inset());
        let side = inside.3 / 2;
        let down = inside.1.unsigned_abs() + (inside.3 - side) / 2;
        // The square the sign is drawn in, as it is drawn.
        let sign = |picker: &Picker| {
            let canvas = painted(picker);
            let xs = inside.0.unsigned_abs()..inside.0.unsigned_abs() + side;
            xs.flat_map(|x| (down..down + side).map(move |y| (x, y)))
                .map(|(x, y)| canvas.at(x, y))
                .collect::<Vec<u32>>()
        };
        let everything = sign(&several());
        let mut picker = several();
        picker.set_view(View::Mode(Mode::Programs));
        let programs = sign(&picker);
        assert_ne!(everything, programs);
        // Setting out, it is the last mode's; arrived, the next's; and on
        // its way, neither.
        picker.turn_sign(Some((View::Generic, 0.0)));
        assert_eq!(sign(&picker), everything, "setting out");
        picker.turn_sign(Some((View::Generic, 0.5)));
        let half = sign(&picker);
        assert!(half != everything && half != programs, "on its way");
        picker.turn_sign(Some((View::Generic, 1.0)));
        assert_eq!(sign(&picker), programs, "arrived");
        picker.turn_sign(None);
        assert_eq!(sign(&picker), programs);
    }

    #[test]
    fn what_the_next_mode_shows_fades_in_over_the_launcher_and_its_field() {
        let theme = Theme::default();
        let glass = argb(theme.style(Part::Launcher, States::NONE).background);
        let mut picker = several();
        picker.set_view(View::Mode(Mode::Programs));
        let shown = painted(&picker);
        // Down the middle of the first program's tile, under the field.
        let (left, top, wide, tall) = picker.layout(&theme).tile(0, 0);
        let x = left.unsigned_abs() + wide / 2;
        let ys = top.unsigned_abs()..top.unsigned_abs() + tall;
        let column = |canvas: &Canvas| ys.clone().map(|y| canvas.at(x, y)).collect::<Vec<_>>();
        assert!(
            column(&shown).iter().any(|pixel| *pixel != glass),
            "something there"
        );
        // Not yet there: the glass alone; on its way, some of it; there,
        // as it is.
        picker.fade_in(Some(0.0));
        assert!(
            column(&painted(&picker))
                .iter()
                .all(|pixel| *pixel == glass)
        );
        picker.fade_in(Some(0.5));
        let half = column(&painted(&picker));
        assert!(half != column(&shown) && half.iter().any(|pixel| *pixel != glass));
        picker.fade_in(Some(1.0));
        assert_eq!(painted(&picker), shown);
        picker.fade_in(None);
        assert_eq!(painted(&picker), shown);
        // The field is there throughout.
        picker.fade_in(Some(0.0));
        assert_eq!(
            cursor(&picker),
            cursor(&{
                let mut still = picker.clone();
                still.fade_in(None);
                still
            })
        );
    }

    #[test]
    fn each_mode_s_button_is_as_wide_as_its_name_and_its_keys() {
        let theme = Theme::default();
        let text = &mut Text::new();
        let mut picker = several();
        picker.hover(true);
        let style = theme.style(Part::LauncherMode, States::NONE);
        let font = theme.font(Part::LauncherMode, States::NONE);
        let side = modes_row(&theme).1;
        let around = style.inset().across() + side + BESIDE;
        // Its name, and after it the key that goes to it in a chip: the
        // sign of the key held, and the digit, as a menu shows its keys.
        let chip = theme.style(Part::LauncherModeKey, States::NONE);
        let chip_font = theme.font(Part::LauncherModeKey, States::NONE);
        let keys = |digit: &str, text: &mut Text| {
            CHIP_APART
                + chip.inset().across()
                + KEYCAP
                + KEYS_BETWEEN
                + text.measure(digit, chip_font)
        };
        let all = picker
            .mode_area(View::Generic, &theme, text)
            .unwrap_or_default();
        assert_eq!(all.2, around + text.measure("All", font) + keys("0", text));
        let programs = View::Mode(Mode::Programs);
        let grid = picker.mode_area(programs, &theme, text).unwrap_or_default();
        assert_eq!(
            grid.2,
            around + text.measure("Programs", font) + keys("1", text)
        );
        // In Polish, as wide as the Polish.
        let polish = Words::in_languages(&omorfos_i18n::LAUNCHER, &["pl".to_owned()]);
        picker.speak(&polish);
        let said = polish.say("launcher-mode-all", &[]);
        let all = picker
            .mode_area(View::Generic, &theme, text)
            .unwrap_or_default();
        assert_eq!(all.2, around + text.measure(&said, font) + keys("0", text));
    }

    #[test]
    fn a_mode_s_key_is_shown_by_the_sign_of_the_key_held_for_it() {
        let theme = Theme::default();
        let text = &mut Text::new();
        let font = theme.font(Part::LauncherMode, States::NONE);
        let style = theme.style(Part::LauncherMode, States::NONE);
        // Where the key's sign is, after the name of every program's mode.
        let sign = |picker: &Picker| {
            let text = &mut Text::new();
            let (left, top, _, tall) = picker
                .mode_area(View::Mode(Mode::Programs), &theme, text)
                .unwrap_or_default();
            let side = modes_row(&theme).1;
            let name = text.measure("Programs", font);
            let chip = theme.style(Part::LauncherModeKey, States::NONE);
            let at = left.unsigned_abs() + style.inset().left + side + BESIDE + name;
            let at = at + CHIP_APART + chip.inset().left;
            let down = top.unsigned_abs() + (tall - KEYCAP) / 2;
            let canvas = modes_painted(picker, &theme);
            (at..at + KEYCAP)
                .flat_map(|x| (down..down + KEYCAP).map(move |y| (x, y)))
                .map(|(x, y)| canvas.at(x, y))
                .collect::<Vec<u32>>()
        };
        let mut picker = several();
        picker.hover(true);
        let glass = argb(theme.style(Part::Launcher, States::NONE).background);
        let held = sign(&picker);
        assert!(held.iter().any(|pixel| *pixel != glass), "a sign there");
        // In a chip of its own: its edge, just past the name, half-way
        // down, is drawn, where a theme with no chip has the glass.
        let (left, top, _, tall) = picker
            .mode_area(View::Mode(Mode::Programs), &theme, text)
            .unwrap_or_default();
        let side = modes_row(&theme).1;
        let name = text.measure("Programs", font);
        let edge = left.unsigned_abs() + style.inset().left + side + BESIDE + name + CHIP_APART;
        let middle = top.unsigned_abs() + tall / 2;
        let bare = Theme::parse(
            "launcher > modes > button > kbd { border: none; background: transparent; }",
        )
        .unwrap();
        let chipped = modes_painted(&picker, &theme).at(edge, middle);
        let plain = modes_painted(&picker, &bare).at(edge, middle);
        assert_ne!(chipped, plain, "its edge");
    }

    #[test]
    fn a_theme_can_leave_the_modes_keys_out() {
        let shown = Theme::default();
        let hidden = Theme::parse("launcher > modes > button > kbd { display: none; }").unwrap();
        let text = &mut Text::new();
        let mut picker = several();
        picker.hover(true);
        let programs = View::Mode(Mode::Programs);
        let style = shown.style(Part::LauncherMode, States::NONE);
        let font = shown.font(Part::LauncherMode, States::NONE);
        let side = modes_row(&shown).1;
        let name = style.inset().across() + side + BESIDE + text.measure("Programs", font);
        // The button as wide as its sign and its name alone.
        let without = picker
            .mode_area(programs, &hidden, text)
            .unwrap_or_default();
        assert_eq!(without.2, name);
        let with = picker.mode_area(programs, &shown, text).unwrap_or_default();
        assert!(with.2 > name);
        // And nothing drawn where the key was.
        let (left, top, _, tall) = with;
        let words = text.measure("Programs", font);
        let key = left.unsigned_abs() + style.inset().left + side + BESIDE + words + CHIP_APART;
        let glass = argb(shown.style(Part::Launcher, States::NONE).background);
        // The modes narrower by it, and nothing drawn where it was, as
        // far as they reach.
        let narrow = picker.modes_size(&hidden, text).unwrap_or_default().0;
        let wide = picker.modes_size(&shown, text).unwrap_or_default().0;
        assert_eq!(wide - narrow, 2 * (with.2 - without.2), "each mode's key");
        // The chip's own ground, between the key's sign and its digit, with
        // the keys shown; and nowhere with them left out.
        let chip = shown
            .style(Part::LauncherModeKey, States::NONE)
            .inset()
            .left;
        let between = (key + chip + KEYCAP + 1, top.unsigned_abs() + tall / 2);
        let ground = modes_painted(&picker, &shown).at(between.0, between.1);
        assert_ne!(ground, glass, "a chip there");
        // In the buttons' rows, under the light along the modes' top rim,
        // which is the same see-through white.
        let canvas = modes_painted(&picker, &hidden);
        let rows = top.unsigned_abs()..top.unsigned_abs() + tall;
        let buttons = rows.flat_map(|y| (0..canvas.width()).map(move |x| (x, y)));
        let chipped = buttons.filter(|(x, y)| canvas.at(*x, *y) == ground).count();
        assert_eq!(chipped, 0, "no key");
    }

    #[test]
    fn up_from_the_field_takes_the_keyboard_to_the_modes_and_enter_goes_to_one() {
        let theme = Theme::default();
        let mut picker = several();
        let (_, alone) = picker.size(&theme);
        let programs = View::Mode(Mode::Programs);
        // Up from what is typed goes to the modes, which show over the
        // launcher, no taller for them, and the field has no cursor while
        // they have the keyboard (ADR 123).
        assert_eq!(picker.key(Key::Up), Outcome::Stay);
        assert!(mode_middle(&picker, View::Generic).is_some(), "shown");
        assert_eq!(picker.size(&theme).1, alone);
        assert!(cursor(&picker).is_empty(), "no cursor");
        // Left and Right walk the modes, and stop at either end; Up does
        // nothing more.
        picker.key(across(Way::Back));
        picker.key(across(Way::On));
        picker.key(across(Way::On));
        picker.key(Key::Up);
        assert!(picker.on_modes.is_some());
        assert_eq!(picker.view(), View::Generic, "not gone to yet");
        // Enter goes to the one the keyboard is on, and gives what is
        // typed the keyboard back, the modes gone.
        assert_eq!(picker.key(Key::Enter), Outcome::Stay);
        assert_eq!(picker.view(), programs);
        assert_eq!(mode_middle(&picker, programs), None);
        assert_ne!(cursor(&picker), Vec::<u32>::new(), "the cursor back");
        // Escape there goes back to the field, and does not close.
        picker.set_view(View::Generic);
        picker.key(Key::Up);
        picker.key(across(Way::On));
        assert_eq!(picker.key(Key::Escape), Outcome::Stay);
        assert_eq!(picker.view(), View::Generic);
        assert_eq!(mode_middle(&picker, View::Generic), None);
        // And so does Down, and typing.
        picker.key(Key::Up);
        picker.key(Key::Down);
        assert_eq!(mode_middle(&picker, View::Generic), None);
        picker.key(Key::Up);
        typed(&mut picker, "f");
        assert!(picker.on_modes.is_none());
        assert_eq!(picker.query(), "f");
        picker.key(Key::Escape);
        assert_eq!(picker.key(Key::Escape), Outcome::Close);
    }

    #[test]
    fn down_past_the_last_row_stays_on_it_and_a_mode_gone_to_keeps_what_is_typed() {
        let theme = Theme::default();
        let mut picker = several();
        typed(&mut picker, "fi");
        let found = names_of(&picker).len();
        assert!(found > 1, "{found}");
        // Down lights each row, and past the last stays on it (ADR 123).
        for _ in 0..found {
            picker.key(Key::Down);
        }
        let last = picker.chosen().map(str::to_owned);
        let lit = picker.lit_place(&theme);
        assert!(lit.is_some());
        picker.key(Key::Down);
        assert_eq!(mode_middle(&picker, View::Generic), None);
        assert_eq!(picker.lit_place(&theme), lit);
        assert_eq!(picker.chosen().map(str::to_owned), last);
        // A mode gone to from what is typed keeps it, and finds it there.
        picker.key(Key::Escape);
        typed(&mut picker, "fi");
        picker.key(Key::Up);
        assert_eq!(picker.lit_place(&theme), None, "no row lit meanwhile");
        picker.key(across(Way::On));
        picker.key(Key::Enter);
        assert_eq!(picker.view(), View::Mode(Mode::Programs));
        assert_eq!(picker.query(), "fi");
        // Typing on the modes types, and gives the field the keyboard back.
        picker.set_view(View::Generic);
        picker.key(Key::Up);
        assert!(mode_middle(&picker, View::Generic).is_some());
        typed(&mut picker, "r");
        assert_eq!(picker.query(), "fir");
        assert_eq!(mode_middle(&picker, View::Generic), None);
        assert_ne!(cursor(&picker), Vec::<u32>::new(), "the cursor back");
    }

    #[test]
    fn the_mode_the_keyboard_is_on_has_a_ring_inside_its_edge() {
        let theme = Theme::default();
        let mut picker = several();
        let programs = View::Mode(Mode::Programs);
        picker.key(Key::Up);
        // Just inside each glass's edge, half-way down its left: there is
        // nothing outside a surface to draw on (ADR 123).
        let inside = |picker: &Picker, view| {
            let area = picker.mode_area(view, &theme, &mut Text::new());
            let (left, top, _, tall) = area.unwrap_or_default();
            let y = top.saturating_add_unsigned(tall / 2);
            modes_painted(picker, &theme).at(left.unsigned_abs() + 1, y.unsigned_abs())
        };
        let focused = States::NONE.with(State::Focused);
        let ring = |states| argb(theme.style(Part::LauncherMode, states).border.left.color);
        let (on_glass, on_shown) = (ring(focused), ring(focused.with(State::Active)));
        assert_ne!(on_glass, on_shown, "seen on the fill of the mode shown");
        // On everything's, the mode shown, as Up lands on it.
        assert_eq!(inside(&picker, View::Generic), on_shown, "on the one shown");
        assert_ne!(inside(&picker, programs), on_glass);
        picker.key(across(Way::On));
        assert_ne!(inside(&picker, View::Generic), on_shown);
        assert_eq!(inside(&picker, programs), on_glass);
    }

    #[test]
    fn a_down_held_stops_at_the_last_row_and_an_up_held_at_the_field() {
        let mut picker = several();
        typed(&mut picker, "fi");
        let found = names_of(&picker).len();
        // Down held walks the rows, as pressed, and stays on the last.
        for _ in 0..found + 3 {
            assert_eq!(picker.key_again(Key::Down), Outcome::Stay);
        }
        let last = picker.chosen().map(str::to_owned);
        assert_eq!(names_of(&picker).last().copied(), last.as_deref());
        // Up held walks back up to what is typed, and stops there, short of
        // the modes (ADR 123); pressed anew, it goes on to them.
        for _ in 0..found + 3 {
            assert_eq!(picker.key_again(Key::Up), Outcome::Stay);
        }
        assert!(picker.on_modes.is_none());
        assert_eq!(mode_middle(&picker, View::Generic), None);
        picker.key(Key::Up);
        assert!(mode_middle(&picker, View::Generic).is_some());
        // Held there, it goes nowhere; other keys are as pressed.
        picker.key_again(Key::Up);
        assert!(picker.on_modes.is_some());
        let mut empty = several();
        empty.key_again(Key::Up);
        assert!(empty.on_modes.is_none());
        empty.key_again(Key::Text("f".to_owned()));
        assert_eq!(empty.query(), "f");
    }
}
