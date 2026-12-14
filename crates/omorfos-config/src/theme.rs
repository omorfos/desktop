//! `theme.css`: how the desktop looks.
//!
//! A theme is a stylesheet: rules that give properties to parts of the
//! desktop, perhaps in some state. The user's is laid over a built-in one,
//! so it only has to say what is to be different.
//!
//! Everything is worked out when the theme is loaded. Asking how a part
//! looks afterwards is looking it up.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::css::{self, Declaration, Rule, Sheet};
use crate::matching::{self, Reached};
use crate::scheme;
use crate::style::CLEAR;
use crate::value::{
    backdrop, color, cubic_bezier, fraction, gradient, image, shadows, size, thousandths, time,
    words,
};
use crate::{
    Accent, Bounded, ButtonSide, Color, Easing, Edges, Gradient, Part, Position, Presence, Scheme,
    Shadow, State, States, Style, Transition,
};

/// The stylesheet every theme starts from.
const BUILT_IN: &str = include_str!("default.css");

/// A font: a family and a size.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Font {
    /// A font family name, or a generic one such as `sans-serif`; or a
    /// list of them apart by commas, of which the first that is installed
    /// is used, as `Inter, sans-serif`.
    pub family: String,
    /// Size in points.
    pub size: Bounded<6, 72>,
    /// How heavy it is, from 100 to 900. A regular font is 400 and a bold
    /// one 700.
    pub weight: u16,
    /// Whether it slants.
    pub italic: bool,
}

impl Font {
    /// How tall a line of it is, in units of layout.
    #[must_use]
    pub const fn line(&self) -> u32 {
        line_height(self.size.get())
    }
}

/// How tall a line of text of a size in points is, in units of layout:
/// five thirds of the size, room for what reaches above and below the
/// letters.
const fn line_height(points: u32) -> u32 {
    points.saturating_mul(5) / 3
}

impl Default for Font {
    fn default() -> Self {
        Self {
            family: "sans-serif".to_owned(),
            size: Bounded::clamped(11),
            weight: 400,
            italic: false,
        }
    }
}

/// How the desktop looks: for every part, in every state, its [`Style`]
/// and its [`Font`].
///
/// Copying a theme is cheap, and so is comparing one with a copy of itself.
#[derive(Debug, Clone)]
pub struct Theme {
    table: Arc<Table>,
}

/// What a theme works out to.
#[derive(Debug, PartialEq, Eq)]
struct Table {
    /// A look for each part in each combination of states, part by part.
    looks: Vec<Look>,
    /// The font of a part that is not in the table, which there is none of.
    spare: Font,
    /// How each part arrives, part by part.
    starting: Vec<Presence>,
    /// The families of the monospaced font programs are told, which the
    /// desktop does not write in itself.
    monospace: String,
    /// The colour of what is urgent or wrong (`--danger`).
    danger: Color,
    /// The colour of what to be wary of (`--warning`).
    warning: Color,
}

impl Default for Table {
    fn default() -> Self {
        Self {
            looks: Vec::new(),
            spare: Font::default(),
            starting: Vec::new(),
            monospace: String::new(),
            danger: CLEAR,
            warning: CLEAR,
        }
    }
}

/// The longest a change takes in a theme with nothing moving, in
/// milliseconds: see [`Theme::still`].
pub const STILL: u32 = 120;

/// How one part looks in one combination of states.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Look {
    style: Style,
    font: Font,
}

/// Something wrong with a theme.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThemeError {
    /// Where in the stylesheet it is, when that can be said.
    pub position: Option<Position>,
    /// What is wrong, written for the user.
    pub message: String,
}

impl fmt::Display for ThemeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let place = self.position;
        let place = place.map(|at| format!("{}:{}: ", at.line, at.column));
        write!(f, "{}{}", place.unwrap_or_default(), self.message)
    }
}

impl std::error::Error for ThemeError {}

/// The built-in theme in each scheme, with each accent that comes with
/// omorfos, as it is first made: every part in every state, which takes a
/// millisecond to work out, and eleven as the tests are built, each time a
/// configuration is read (#224).
static MADE: [[OnceLock<Arc<Table>>; 6]; 2] = [const { [const { OnceLock::new() }; 6] }; 2];

/// Where the built-in theme in `scheme` with `accent` is kept once made,
/// if it is: not for an accent of one's own, which could be any colour.
fn kept(scheme: Scheme, accent: Accent) -> Option<&'static OnceLock<Arc<Table>>> {
    let row = match scheme {
        Scheme::Dark => 0,
        Scheme::Light => 1,
    };
    let column = match accent {
        Accent::Cyan => 0,
        Accent::Blue => 1,
        Accent::Teal => 2,
        Accent::Purple => 3,
        Accent::Pink => 4,
        Accent::Orange => 5,
        Accent::Own(_) => return None,
    };
    Some(&MADE[row][column])
}

impl Default for Theme {
    /// The built-in theme.
    fn default() -> Self {
        Self::built_in(Scheme::Dark, Accent::Cyan)
    }
}

impl PartialEq for Theme {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.table, &other.table) || self.table == other.table
    }
}

impl Eq for Theme {}

impl Theme {
    /// This theme with every part's colours, in every state, `share` of
    /// the way from those it has in `from` to its own: as the desktop looks
    /// while one theme turns into the other. Everything else is its own.
    #[must_use]
    pub fn blended(&self, from: &Self, share: f32) -> Self {
        let looks = self.table.looks.iter().zip(&from.table.looks);
        let looks = looks.map(|(to, from)| Look {
            style: to.style.blended(&from.style, share),
            font: to.font.clone(),
        });
        Self {
            table: Arc::new(Table {
                looks: looks.collect(),
                spare: self.table.spare.clone(),
                starting: self.table.starting.clone(),
                monospace: self.table.monospace.clone(),
                danger: from.table.danger.toward(self.table.danger, share),
                warning: from.table.warning.toward(self.table.warning, share),
            }),
        }
    }

    /// This theme with nothing in it moving, as `appearance.reduce_motion`
    /// has it: every part comes and goes as large as it is, only fading,
    /// and no change takes longer than [`STILL`] milliseconds, which is as
    /// long as a colour takes to change with a state in the built-in theme.
    /// Everything else is its own.
    #[must_use]
    pub fn still(&self) -> Self {
        let whole = |presence: Presence| Presence {
            scale: Presence::WHOLE.scale,
            ..presence
        };
        let looks = self.table.looks.iter().map(|look| {
            let mut style = look.style;
            style.presence = whole(style.presence);
            style.transition.duration = style.transition.duration.min(STILL);
            Look {
                style,
                font: look.font.clone(),
            }
        });
        let starting = self.table.starting.iter().copied().map(whole);
        Self {
            table: Arc::new(Table {
                looks: looks.collect(),
                spare: self.table.spare.clone(),
                starting: starting.collect(),
                monospace: self.table.monospace.clone(),
                danger: self.table.danger,
                warning: self.table.warning,
            }),
        }
    }

    /// The theme that `stylesheet` makes when laid over the built-in one.
    /// An empty stylesheet makes the built-in theme.
    ///
    /// # Errors
    ///
    /// Returns what is wrong with the stylesheet, and where. Nothing in a
    /// stylesheet is passed over: a part, state, property or value that is
    /// not understood is an error.
    pub fn parse(stylesheet: &str) -> Result<Self, ThemeError> {
        Self::parse_in(stylesheet, Scheme::Dark, Accent::Cyan)
    }

    /// The built-in theme in `scheme`, picking things out with `accent`.
    #[must_use]
    pub fn built_in(scheme: Scheme, accent: Accent) -> Self {
        let make =
            || Arc::new(build(&built_in(scheme, accent), &Sheet::default()).unwrap_or_default());
        // Made once for each scheme with each accent that comes with
        // omorfos, and each time for an accent of one's own.
        let table =
            kept(scheme, accent).map_or_else(make, |kept| Arc::clone(kept.get_or_init(make)));
        Self { table }
    }

    /// The theme that `stylesheet` makes when laid over the built-in one in
    /// `scheme`, picking things out with `accent`. What the stylesheet
    /// says wins over both.
    ///
    /// # Errors
    ///
    /// As [`Theme::parse`].
    pub fn parse_in(stylesheet: &str, scheme: Scheme, accent: Accent) -> Result<Self, ThemeError> {
        let own = Sheet::parse(stylesheet);
        let own = own.map_err(|fault| (Some(fault.offset), fault.message));
        let table = own.and_then(|own| build(&built_in(scheme, accent), &own));
        let theme = table.map(|table| Self {
            table: Arc::new(table),
        });
        theme.map_err(|(offset, message)| ThemeError {
            position: offset.map(|offset| css::position(stylesheet, offset)),
            message,
        })
    }

    /// Whether the theme is dark: whether it writes its menus in a colour
    /// brighter than the one it writes them on. What follows the desktop's
    /// scheme goes by this: the wallpaper, and what applications are told.
    #[must_use]
    pub fn dark(&self) -> bool {
        // How bright a colour looks, weighing green most and blue least as
        // the eye does. Only for telling which of two is the brighter.
        let brightness = |color: Color| {
            2126 * u32::from(color.red)
                + 7152 * u32::from(color.green)
                + 722 * u32::from(color.blue)
        };
        let menu = self.style(Part::Menu, States::NONE);
        brightness(menu.color) > brightness(menu.background)
    }

    /// How `part` looks while it is in `states`. States a part cannot be
    /// in make no difference to it. A part that is in another, as
    /// [`Part::holder`] says, looks as it does while that one is in no
    /// state: see [`Theme::style_in`].
    #[must_use]
    pub fn style(&self, part: Part, states: States) -> Style {
        let look = self.table.looks.get(index(part, states));
        look.map_or(Style::NONE, |look| look.style)
    }

    /// How `part` looks while it is in `states` and the part it is in,
    /// [`Part::holder`], is in `holder`: as rules for it say, and as those
    /// that name that part before it say for those states, as in
    /// `windowcontrols:hover button-close`. For a part in no other, as
    /// [`Theme::style`] says.
    #[must_use]
    pub fn style_in(&self, part: Part, states: States, holder: States) -> Style {
        let held = index_in(part, states, holder);
        let look = self.table.looks.get(held.unwrap_or(index(part, states)));
        look.map_or(Style::NONE, |look| look.style)
    }

    /// How `part` is drawn as it arrives, from which it changes to how it
    /// is once there over its transition: as `@starting-style` says, and
    /// otherwise as it is once there.
    #[must_use]
    pub fn starting(&self, part: Part) -> Presence {
        let starting = self.table.starting.get(part as usize).copied();
        starting.unwrap_or(Presence::WHOLE)
    }

    /// The font most of what the desktop writes is written in, a row of a
    /// menu's, as programs are told it: its families and its size in
    /// points, as GTK and Pango write a font, `Inter, sans-serif 11`.
    #[must_use]
    pub fn font_name(&self) -> String {
        let font = self.font(Part::MenuItem, States::NONE);
        format!("{} {}", font.family, font.size.get())
    }

    /// The monospaced font programs are to write code and terminals in, as
    /// `--font-monospace` names it, at the size of [`Theme::font_name`]'s:
    /// `JetBrains Mono, monospace 11`.
    #[must_use]
    pub fn monospace_font_name(&self) -> String {
        let size = self.font(Part::MenuItem, States::NONE).size.get();
        format!("{} {size}", self.table.monospace)
    }

    /// The font `part` is written in while in `states`, using the theme's
    /// `--font-monospace` family.
    #[must_use]
    pub fn monospace_font(&self, part: Part, states: States) -> Font {
        let mut font = self.font(part, states).clone();
        font.family.clone_from(&self.table.monospace);
        font
    }

    /// The colour of what is urgent or wrong, as `--danger` names it.
    #[must_use]
    pub fn danger(&self) -> Color {
        self.table.danger
    }

    /// The colour of what to be wary of, as `--warning` names it.
    #[must_use]
    pub fn warning(&self) -> Color {
        self.table.warning
    }

    /// The buttons of a titlebar as GNOME's `button-layout` setting writes
    /// them, which programs that draw their own titlebars read to put
    /// theirs where omorfos puts its own: those the theme gives a width,
    /// on `side`, from the left. At the left, close outermost and none at
    /// the right, `close,minimize,maximize:`; at the right, none at the
    /// left and close outermost, `:minimize,maximize,close`.
    #[must_use]
    pub fn button_layout(&self, side: ButtonSide) -> String {
        let buttons = [
            (Part::ButtonClose, "close"),
            (Part::ButtonMinimize, "minimize"),
            (Part::ButtonMaximize, "maximize"),
        ];
        let mut shown: Vec<&str> = buttons
            .into_iter()
            .filter(|(part, _)| self.style(*part, States::NONE).min_width > 0)
            .map(|(_, name)| name)
            .collect();
        match side {
            ButtonSide::Left => format!("{}:", shown.join(",")),
            ButtonSide::Right => {
                // Minimize, maximize, close, as Windows has them.
                let close = usize::from(shown.first() == Some(&"close"));
                shown.rotate_left(close);
                format!(":{}", shown.join(","))
            }
        }
    }

    /// The font `part` is written in while it is in `states`. A part that
    /// is in another, as [`Part::holder`] says, is written as it is while
    /// that one is in no state: see [`Theme::font_in`].
    #[must_use]
    pub fn font(&self, part: Part, states: States) -> &Font {
        let look = self.table.looks.get(index(part, states));
        look.map_or(&self.table.spare, |look| &look.font)
    }

    /// The font `part` is written in while it is in `states` and the part
    /// it is in, [`Part::holder`], is in `holder`, as [`Theme::style_in`]
    /// has its look. For a part in no other, as [`Theme::font`] says.
    #[must_use]
    pub fn font_in(&self, part: Part, states: States, holder: States) -> &Font {
        let held = index_in(part, states, holder);
        let look = self.table.looks.get(held.unwrap_or(index(part, states)));
        look.map_or(&self.table.spare, |look| &look.font)
    }

    /// How tall `part` is in `states` holding `text`, the height of the
    /// lines written in it: as tall as the theme says, or as the text with
    /// the part's border and padding, if that is taller. So larger text
    /// makes a row taller rather than being cut (ADR 123).
    #[must_use]
    pub fn tall(&self, part: Part, states: States, text: u32) -> u32 {
        let style = self.style(part, states);
        style.height.max(text.saturating_add(style.inset().down()))
    }

    /// How tall `part` is in whichever of its states it is tallest in, as
    /// [`Theme::tall`] says of each, `text` saying how tall its lines are
    /// in each: so that a part laid out once, and drawn in states a theme
    /// writes larger, as lit or under the pointer, cuts none of them.
    #[must_use]
    pub fn tallest(&self, part: Part, text: impl Fn(States) -> u32) -> u32 {
        self.most(|states| self.tall(part, states, text(states)))
    }

    /// The most that `measure` says of any combination of states: how wide
    /// or tall something is at its largest, laid out once for all of them.
    /// Those a part is never drawn in are measured too, and as the plain
    /// one, as a stylesheet can give them no look of their own.
    pub fn most(&self, mut measure: impl FnMut(States) -> u32) -> u32 {
        States::every().map(&mut measure).fold(0, u32::max)
    }
}

/// Where in the table a part in some states is.
const fn index(part: Part, states: States) -> usize {
    part as usize * States::COMBINATIONS + states.index()
}

/// How many combinations of [`Part::HOLDER_STATES`] there are.
const HOLDER_COMBINATIONS: usize = 1 << Part::HOLDER_STATES.len();

/// Where in the table a part that is in another is, in some states, while
/// the part it is in is in `holder`: after every part's looks, a look for
/// each combination of its states with those the other can be in,
/// [`Part::HOLDER_STATES`], of which `holder` is taken to have no more.
/// Nothing, for a part in no other.
fn index_in(part: Part, states: States, holder: States) -> Option<usize> {
    let slot = Part::HELD.iter().position(|held| *held == part)?;
    let every = States::COMBINATIONS;
    let held = Part::ALL.len() * every + slot * HOLDER_COMBINATIONS * every;
    let bits = Part::HOLDER_STATES.iter().enumerate();
    let combination = bits.fold(0, |at, (bit, state)| {
        at | usize::from(holder.has(*state)) << bit
    });
    Some(held + combination * every + states.index())
}

/// The states of `parent`, the part `part` inherits from, that `part` is
/// drawn in while it is in `states` and the part it is in is in `holder`:
/// each that `part` spells on the same element by the same name (ADR 110).
/// What `part` does not spell is not passed, as going, which what is in
/// something is not drawn in.
fn passed(part: Part, parent: Part, (states, holder): (States, States)) -> States {
    let mine = part.spellings();
    parent.spellings().iter().fold(States::NONE, |passed, one| {
        let spelled = mine
            .iter()
            .find(|mine| mine.node == one.node && mine.name == one.name);
        let on = spelled.is_some_and(|mine| mine.slot.is_in(states, holder));
        // What is inherited from is in no other part (`Part::parent`), so
        // each of its states is its own.
        passed.when(one.slot.state(), on)
    })
}

/// Each combination of [`Part::HOLDER_STATES`], in the order `index_in`
/// finds them.
fn holder_combinations() -> impl Iterator<Item = States> {
    (0..HOLDER_COMBINATIONS).map(|combination| {
        let bits = Part::HOLDER_STATES.iter().enumerate();
        bits.fold(States::NONE, |states, (bit, state)| {
            states.when(*state, combination >> bit & 1 == 1)
        })
    })
}

/// The built-in stylesheet in `scheme` with `accent`, taken apart.
fn built_in(scheme: Scheme, accent: Accent) -> Sheet {
    let stylesheet = format!("{BUILT_IN}{}", scheme::sheet(scheme, accent));
    Sheet::parse(&stylesheet).unwrap_or_default()
}

/// What is wrong, and how far into the user's stylesheet, if it is there
/// that it is.
type Problem = (Option<usize>, String);

/// A variable: what stands for what, and where the user said so, if it was
/// the user.
struct Variable<'a> {
    name: &'a str,
    value: &'a str,
    origin: Option<usize>,
}

/// The variable that names the monospaced font programs are told.
const MONOSPACE: &str = "--font-monospace";

/// The variable that names the colour of what is urgent or wrong.
const DANGER: &str = "--danger";

/// The variable that names the colour of what to be wary of.
const WARNING: &str = "--warning";

/// The variable that names the surface, what is solid.
const SURFACE: &str = "--surface";

/// The variable that names the accent's tint, faint and seen through.
const TINT: &str = "--accent-tint";

/// The variable that names the accent's tint laid on the surface, solid,
/// for what is picked out on glass (ADR 138): worked out from the two,
/// unless a theme names it itself.
const TINT_SOLID: &str = "--accent-tint-solid";

/// The variables in effect, by name.
type Variables<'a> = HashMap<&'a str, Variable<'a>>;

/// A side of a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Side {
    Top,
    Right,
    Bottom,
    Left,
}

/// The sides, by the word a property names them with.
const SIDES: [(&str, Side); 4] = [
    ("top", Side::Top),
    ("right", Side::Right),
    ("bottom", Side::Bottom),
    ("left", Side::Left),
];

/// One property of a part, understood. Where there is a side, `None` is
/// every side.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Setting {
    Background(Color),
    Color(Color),
    Opacity(u8),
    BorderColor(Option<Side>, Color),
    BorderWidth(Option<Side>, u32),
    OutlineColor(Color),
    OutlineWidth(u32),
    OutlineOffset(u32),
    Padding(Option<Side>, u32),
    Margin(Option<Side>, u32),
    Radius(u32),
    Height(u32),
    MinWidth(u32),
    MaxWidth(u32),
    FontFamily(String),
    FontSize(u32),
    FontWeight(u16),
    FontItalic(bool),
    Gradient(Option<Gradient>),
    TransitionDuration(u32),
    TransitionDelay(u32),
    TransitionEasing(Easing),
    Shadow(Shadow),
    Inset(Shadow),
    Blur(u32),
    Scale(u16),
    Displayed(bool),
}

/// The properties a stylesheet can give, as it is told when it gives
/// another.
const PROPERTIES: &str = "background, background-color, background-image, color, opacity, border, border-color, border-width, \
                          border-radius, outline, outline-color, outline-width, \
                          outline-offset, padding, margin, height, min-width, max-width, \
                          font-family, font-size, font-weight, font-style, transition, \
                          transition-duration, transition-delay, transition-timing-function, \
                          box-shadow, backdrop-filter, scale and display; \
                          border, padding and margin may name a side, as in \
                          border-bottom-color";

/// The variables a stylesheet declares.
fn declared(sheet: &Sheet, by_user: bool) -> impl Iterator<Item = Variable<'_>> {
    let variables = sheet.variables.iter();
    variables.map(move |one| Variable {
        name: &one.name,
        value: &one.value,
        origin: by_user.then_some(one.offset),
    })
}

/// A part a selector reaches, the settings its rule makes, and how it
/// ranks among the others that reach the same part.
struct Ranked<'a> {
    reached: Reached,
    /// The user's rules outrank the built-in ones, however specific; then,
    /// as CSS has it, the selector naming more classes and states, then
    /// more types (ADR 110).
    rank: (bool, (u32, u32)),
    settings: &'a [Setting],
}

/// The rules of a stylesheet understood: for each, whether it is the
/// user's, the parts each of its selectors reaches with how specific that
/// selector is, and the settings it makes.
type Understood = Vec<(bool, Vec<(Reached, (u32, u32))>, Vec<Setting>)>;

/// Works a theme out from the built-in stylesheet and the user's.
///
/// The work is in proportion to the size of the stylesheets: each variable
/// is found by name, and each rule's settings are understood once however
/// many parts the rule names.
fn build(built_in: &Sheet, own: &Sheet) -> Result<Table, Problem> {
    // The user's variables replace the built-in ones of the same name, and
    // a later one an earlier.
    let declared = declared(built_in, false).chain(declared(own, true));
    let variables: Variables = declared.map(|one| (one.name, one)).collect();
    // Worked out from the surface and the tint in effect, so that a theme
    // that changes either has it follow; and in effect as any other is.
    let solid = laid_tint(&variables)?;
    let mut variables = variables;
    if let Some(solid) = &solid {
        let laid = Variable {
            name: TINT_SOLID,
            value: solid,
            origin: None,
        };
        variables.insert(TINT_SOLID, laid);
    }
    // The built-in stylesheet names it, so it is always there. It is read
    // before the rules, which use it too, so that what is wrong with it is
    // said of it by its name.
    let monospace = variables.get(MONOSPACE).map(|found| {
        let (value, origin) = resolve(found.value, found.origin, &variables)?;
        family(&value).map_err(|message| (origin, format!("`{MONOSPACE}`: {message}")))
    });
    let monospace = monospace.transpose()?.unwrap_or_default();
    let danger = variable_color(&variables, DANGER)?;
    let warning = variable_color(&variables, WARNING)?;
    let rules = [(false, &built_in.rules[..]), (true, &own.rules[..])];
    let resting = understand(rules, &variables, false)?;
    let rules = [(false, &built_in.starting[..]), (true, &own.starting[..])];
    let arriving = understand(rules, &variables, true)?;
    let (resting, arriving) = (ranked(&resting), ranked(&arriving));
    let roots = [(false, &built_in.root[..]), (true, &own.root[..])];
    let root = rooted(roots, &variables)?;

    let every = States::COMBINATIONS;
    let held = Part::HELD.len() * HOLDER_COMBINATIONS;
    let mut looks = Vec::with_capacity((Part::ALL.len() + held) * every);
    // The colour of each look before it is faded, which is what is
    // inherited from it, as opacity is not.
    let mut inks = Vec::with_capacity(looks.capacity());
    let mut starting = Vec::with_capacity(Part::ALL.len());
    let look = |part: Part, (states, holder), (looks, inks): (&[Look], &[Color])| {
        // What it is in, in those of its states that are that one's, has
        // been worked out already (`Part::parent`), or it is in the root.
        let parent = part.parent().map(|parent| {
            let at = index(parent, passed(part, parent, (states, holder)));
            (inks[at], &looks[at].font)
        });
        let (ink, font) = parent.unwrap_or((root.style.color, &root.font));
        let mut look = Look {
            style: Style {
                color: ink,
                ..Style::NONE
            },
            font: font.clone(),
        };
        let mut opacity = u8::MAX;
        look.apply(
            &resting[part as usize],
            (part, states, holder),
            &mut opacity,
        );
        let ink = look.style.color;
        look.fade(opacity);
        (look, ink)
    };
    for part in Part::ALL {
        for states in States::every() {
            let (look, ink) = look(part, (states, States::NONE), (&looks, &inks));
            if states == States::NONE {
                starting.push(look.arriving(&arriving[part as usize], part));
            }
            looks.push(look);
            inks.push(ink);
        }
    }
    // Then each part that is in another, as that one is in each of the
    // states it can be in, in the order `index_in` finds them.
    for part in Part::HELD {
        for holder in holder_combinations() {
            for states in States::every() {
                let (look, ink) = look(part, (states, holder), (&looks, &inks));
                looks.push(look);
                inks.push(ink);
            }
        }
    }
    Ok(Table {
        looks,
        spare: Font::default(),
        starting,
        monospace,
        danger,
        warning,
    })
}

/// The accent's tint in `variables` laid on their surface, solid, written
/// as a colour is: what `--accent-tint-solid` stands for, unless a theme
/// names it itself, when there is nothing to work out. Each is taken as
/// the one colour it comes to as a background, as they are backgrounds:
/// a gradient's halfway along, as glass drawn solid has it.
fn laid_tint(variables: &Variables<'_>) -> Result<Option<String>, Problem> {
    if variables.contains_key(TINT_SOLID) {
        return Ok(None);
    }
    let tint = variable_ground(variables, TINT)?;
    let surface = variable_ground(variables, SURFACE)?;
    let share = u32::from(tint.alpha);
    let laid = |top: u8, under: u8| {
        // A mean of two bytes, weighed by shares that make a whole, is a
        // byte: the last of the four is all of it.
        let mixed = (u32::from(top) * share + u32::from(under) * (255 - share)) / 255;
        let [.., byte] = mixed.to_be_bytes();
        byte
    };
    Ok(Some(format!(
        "#{:02x}{:02x}{:02x}",
        laid(tint.red, surface.red),
        laid(tint.green, surface.green),
        laid(tint.blue, surface.blue)
    )))
}

/// Resolves and parses a built-in variable that is a background, such as
/// `--surface`, from `variables`, as the one colour it comes to where one
/// has to stand for all of it ([`Style::ground`]): what `background`
/// accepts, and nothing else, is accepted.
fn variable_ground(variables: &Variables<'_>, name: &str) -> Result<Color, Problem> {
    let parsed = variables.get(name).map(|found| {
        let (value, origin) = resolve(found.value, found.origin, variables)?;
        let filled = background(&value);
        let filled = filled.map_err(|message| (origin, format!("`{name}`: {message}")));
        filled.map(|(background, gradient)| {
            let style = Style {
                background,
                gradient,
                ..Style::NONE
            };
            style.ground()
        })
    });
    Ok(parsed.transpose()?.unwrap_or(CLEAR))
}

/// Resolves and parses a built-in colour variable such as `--danger` or
/// `--warning` from `variables`.
fn variable_color(variables: &Variables<'_>, name: &str) -> Result<Color, Problem> {
    let parsed = variables.get(name).map(|found| {
        let (value, origin) = resolve(found.value, found.origin, variables)?;
        color(&value).map_err(|message| (origin, format!("`{name}`: {message}")))
    });
    Ok(parsed.transpose()?.unwrap_or(CLEAR))
}

/// The look of `:root`, which every element at the root inherits from
/// (ADR 110): what each stylesheet gives it, the user's last, of which only
/// what is inherited may be given, as it is drawn as nothing.
fn rooted(sheets: [(bool, &[Declaration]); 2], variables: &Variables) -> Result<Look, Problem> {
    let mut root = Look {
        style: Style::NONE,
        font: Font::default(),
    };
    let mut opacity = u8::MAX;
    for (by_user, given) in sheets {
        for declaration in given {
            let settings = settings(declaration, by_user, variables)?;
            if !settings.iter().all(inherited) {
                let message = format!(
                    "`:root` is given only what is inherited, `color`, `font-family`, \
                     `font-size`, `font-weight` and `font-style`, and declares variables; \
                     `{}` is given to an element",
                    declaration.name
                );
                return Err((by_user.then_some(declaration.at), message));
            }
            for setting in &settings {
                root.set(setting, &mut opacity);
            }
        }
    }
    Ok(root)
}

/// Whether what a setting gives is inherited by what is in a part, as CSS
/// has `color` and the font inherited (ADR 110).
const fn inherited(setting: &Setting) -> bool {
    matches!(
        setting,
        Setting::Color(_)
            | Setting::FontFamily(_)
            | Setting::FontSize(_)
            | Setting::FontWeight(_)
            | Setting::FontItalic(_)
    )
}

/// Understands the rules of each stylesheet, the user's or not, those of
/// `@starting-style` if `starting`.
fn understand(
    sheets: [(bool, &[Rule]); 2],
    variables: &Variables,
    starting: bool,
) -> Result<Understood, Problem> {
    let mut understood = Vec::new();
    for (by_user, rules) in sheets {
        for rule in rules {
            let mut reached = Vec::new();
            for selector in &rule.selectors {
                let specificity = matching::specificity(selector);
                let parts = matching::reach(selector)
                    .map_err(|fault| (by_user.then_some(fault.offset), fault.message))?;
                reached.extend(parts.into_iter().map(|one| (one, specificity)));
            }
            // A part is only drawn larger or smaller as it comes and goes.
            let resting = !starting
                && reached
                    .iter()
                    .any(|(one, _)| !one.states.has(State::Closing));
            let mut all = Vec::new();
            for declaration in &rule.declarations {
                let settings = settings(declaration, by_user, variables)?;
                if resting && settings.iter().any(|one| matches!(one, Setting::Scale(_))) {
                    let message = "`scale` is how large a part is drawn as it comes and goes: \
                                   give it in `@starting-style`, or to a part that is \
                                   `:state(closing)`";
                    return Err((by_user.then_some(declaration.at), message.to_owned()));
                }
                all.extend(settings);
            }
            understood.push((by_user, reached, all));
        }
    }
    Ok(understood)
}

/// Each part each selector of each rule reaches, the parts' apart, each
/// part's in the order they are applied: the one that ranks highest last.
/// Kept apart, a look is worked out from what reaches its part alone,
/// rather than from every rule, as a selector such as `*` reaches each.
fn ranked(understood: &Understood) -> Vec<Vec<Ranked<'_>>> {
    let ranked = understood.iter().flat_map(|(by_user, reached, settings)| {
        reached.iter().map(move |(one, specificity)| Ranked {
            reached: *one,
            rank: (*by_user, *specificity),
            settings,
        })
    });
    let mut ranked: Vec<Ranked> = ranked.collect();
    // The sort is stable, so among equals the later rule is applied later.
    ranked.sort_by_key(|rule| rule.rank);
    let mut parts: Vec<Vec<Ranked>> = Part::ALL.iter().map(|_| Vec::new()).collect();
    for rule in ranked {
        parts[rule.reached.part as usize].push(rule);
    }
    parts
}

/// Applies `change` to the side named, or to every side.
fn on<T>(edges: &mut Edges<T>, side: Option<Side>, mut change: impl FnMut(&mut T)) {
    let Edges {
        top,
        right,
        bottom,
        left,
    } = edges;
    let each = [
        (Side::Top, top),
        (Side::Right, right),
        (Side::Bottom, bottom),
        (Side::Left, left),
    ];
    for (which, edge) in each {
        if side.is_none_or(|named| named == which) {
            change(edge);
        }
    }
}

impl Look {
    /// Makes what each of `ranked` that applies to `part` in `states` says.
    fn apply(
        &mut self,
        ranked: &[Ranked],
        (part, states, holder): (Part, States, States),
        opacity: &mut u8,
    ) {
        let applies = |rule: &&Ranked| {
            let reached = rule.reached;
            let within = reached.within.is_none_or(|within| within.within(holder));
            reached.part == part && reached.states.within(states) && within
        };
        for rule in ranked.iter().filter(applies) {
            for setting in rule.settings {
                self.set(setting, opacity);
            }
        }
    }

    /// How the part that looks like this once there arrives: as it is, but
    /// for what `arriving` changes, of which only how see-through and how
    /// large it is are drawn.
    fn arriving(&self, arriving: &[Ranked], part: Part) -> Presence {
        let mut look = self.clone();
        let mut opacity = look.style.presence.opacity;
        look.apply(arriving, (part, States::NONE, States::NONE), &mut opacity);
        Presence {
            opacity,
            ..look.style.presence
        }
    }

    fn set(&mut self, setting: &Setting, opacity: &mut u8) {
        let style = &mut self.style;
        match setting {
            Setting::Background(color) => style.background = *color,
            Setting::Gradient(gradient) => style.gradient = *gradient,
            Setting::Color(color) => style.color = *color,
            Setting::Opacity(share) => *opacity = *share,
            Setting::BorderColor(side, color) => {
                on(&mut style.border, *side, |line| line.color = *color);
            }
            Setting::BorderWidth(side, width) => {
                on(&mut style.border, *side, |line| line.width = *width);
            }
            Setting::OutlineColor(color) => style.outline.color = *color,
            Setting::OutlineWidth(width) => style.outline.width = *width,
            Setting::OutlineOffset(offset) => style.outline_offset = *offset,
            Setting::Padding(side, room) => on(&mut style.padding, *side, |edge| *edge = *room),
            Setting::Margin(side, room) => on(&mut style.margin, *side, |edge| *edge = *room),
            Setting::Radius(radius) => style.radius = *radius,
            Setting::Height(height) => style.height = *height,
            Setting::MinWidth(width) => style.min_width = *width,
            Setting::MaxWidth(width) => style.max_width = *width,
            Setting::FontFamily(family) => self.font.family.clone_from(family),
            Setting::FontSize(size) => self.font.size = Bounded::clamped(*size),
            Setting::FontWeight(weight) => self.font.weight = *weight,
            Setting::FontItalic(italic) => self.font.italic = *italic,
            Setting::TransitionDuration(millis) => style.transition.duration = *millis,
            Setting::TransitionDelay(millis) => style.transition.delay = *millis,
            Setting::TransitionEasing(easing) => style.transition.easing = *easing,
            Setting::Shadow(shadow) => style.shadow = *shadow,
            Setting::Inset(shadow) => style.inset = *shadow,
            Setting::Blur(blur) => style.blur = *blur,
            Setting::Scale(scale) => style.presence.scale = *scale,
            Setting::Displayed(displayed) => style.displayed = *displayed,
        }
    }

    /// Makes everything of the part as see-through as its opacity says.
    fn fade(&mut self, opacity: u8) {
        let faded = |color: &mut Color| {
            let alpha = u16::from(color.alpha) * u16::from(opacity) / u16::from(u8::MAX);
            color.alpha = u8::try_from(alpha).unwrap_or(u8::MAX);
        };
        let style = &mut self.style;
        faded(&mut style.background);
        style.gradient = style.gradient.map(|gradient| {
            gradient.recolored(|mut color| {
                faded(&mut color);
                color
            })
        });
        faded(&mut style.color);
        faded(&mut style.shadow.color);
        faded(&mut style.inset.color);
        on(&mut style.border, None, |line| faded(&mut line.color));
        faded(&mut style.outline.color);
        style.presence.opacity = opacity;
    }
}

/// Understands one property and its value, which may come to several
/// settings.
fn settings(
    declaration: &Declaration,
    by_user: bool,
    variables: &Variables,
) -> Result<Vec<Setting>, Problem> {
    let written = by_user.then_some(declaration.offset);
    let (value, origin) = resolve(&declaration.value, written, variables)?;
    let value = value.as_str();
    let (property, side) = sided(&declaration.name);
    let one = |setting: Result<Setting, String>| setting.map(|setting| vec![setting]);
    let understood = match (property.as_str(), side) {
        ("background", None) => background(value)
            .map(|(filled, over)| vec![Setting::Background(filled), Setting::Gradient(over)]),
        ("background-color", None) => one(color(value).map(Setting::Background)),
        ("background-image", None) => one(image(value).map(Setting::Gradient)),
        ("color", None) => one(color(value).map(Setting::Color)),
        ("opacity", None) => one(opacity(value)),
        ("display", None) => one(display(value)),
        ("border", side) => line(
            value,
            |width| Setting::BorderWidth(side, width),
            |color| Setting::BorderColor(side, color),
        ),
        ("border-color", side) => one(color(value).map(|color| Setting::BorderColor(side, color))),
        ("border-width", side) => {
            one(size(value, "px", 0, 16).map(|width| Setting::BorderWidth(side, width)))
        }
        ("outline", None) => line(value, Setting::OutlineWidth, Setting::OutlineColor),
        ("outline-color", None) => one(color(value).map(Setting::OutlineColor)),
        ("outline-width", None) => one(size(value, "px", 0, 16).map(Setting::OutlineWidth)),
        ("outline-offset", None) => one(size(value, "px", 0, 16).map(Setting::OutlineOffset)),
        // As round as half the tallest a part is, and enough for a box
        // taller, as the launcher is, to be rounded whole.
        ("border-radius", None) => one(size(value, "px", 0, 64).map(Setting::Radius)),
        ("padding", side) => around(value, side, Setting::Padding),
        ("margin", side) => around(value, side, Setting::Margin),
        ("height", None) => one(size(value, "px", 16, 64).map(Setting::Height)),
        ("min-width", None) => one(size(value, "px", 0, 4096).map(Setting::MinWidth)),
        ("max-width", None) => one(size(value, "px", 0, 4096).map(Setting::MaxWidth)),
        ("font-family", None) => one(family(value).map(Setting::FontFamily)),
        ("font-size", None) => one(size(value, "pt", 6, 72).map(Setting::FontSize)),
        ("font-weight", None) => one(weight(value)),
        ("font-style", None) => one(slant(value)),
        ("transition", None) => transition(value),
        ("transition-duration", None) => one(lasting(value).map(Setting::TransitionDuration)),
        ("transition-delay", None) => one(lasting(value).map(Setting::TransitionDelay)),
        ("transition-timing-function", None) => one(easing(value).map(Setting::TransitionEasing)),
        ("box-shadow", None) => {
            shadows(value).map(|(cast, inset)| vec![Setting::Shadow(cast), Setting::Inset(inset)])
        }
        ("backdrop-filter", None) => one(backdrop(value).map(Setting::Blur)),
        ("scale", None) => one(scale(value)),
        _ => {
            let name = &declaration.name;
            let message = format!("`{name}` is not a property; the properties are {PROPERTIES}");
            return Err((by_user.then_some(declaration.at), message));
        }
    };
    understood.map_err(|message| (origin, message))
}

/// Takes the side out of a property's name: `border-bottom-color` is
/// `border-color` of the bottom.
fn sided(name: &str) -> (String, Option<Side>) {
    let found = SIDES.iter().find_map(|(word, side)| {
        let marked = format!("-{word}");
        let named = name.contains(&marked);
        named.then(|| (name.replacen(&marked, "", 1), Some(*side)))
    });
    found.unwrap_or_else(|| (name.to_owned(), None))
}

/// How many variables a value may be made of, one inside another or side
/// by side, before the theme is taken to be going round in a circle.
const SUBSTITUTIONS: usize = 32;

/// The longest a value may grow as its variables are filled in.
const LONGEST: usize = 1024;

/// Fills in the variables of a value, to what is meant and where that was
/// written.
fn resolve(
    value: &str,
    written: Option<usize>,
    variables: &Variables,
) -> Result<(String, Option<usize>), Problem> {
    let mut meant = value.to_owned();
    let mut origin = written;
    for _ in 0..SUBSTITUTIONS {
        let Some(start) = meant.find("var(") else {
            return Ok((meant, origin));
        };
        let inside = meant.get(start + 4..).unwrap_or_default();
        let Some(length) = inside.find(')') else {
            return Err((origin, "this `var(` is never closed with `)`".to_owned()));
        };
        let name = inside.get(..length).unwrap_or_default().trim();
        let Some(found) = variables.get(name) else {
            return Err((origin, format!("there is no variable `{name}`")));
        };
        if meant.len() + found.value.len() > LONGEST {
            let message = "this value grows too long as its variables are filled in";
            return Err((origin, message.to_owned()));
        }
        // What went wrong from here on went wrong where the variable was
        // given its value, if that was in the user's stylesheet.
        origin = found.origin.or(origin);
        meant.replace_range(start..=start + 4 + length, found.value);
    }
    let message = "this variable stands for itself, by way of others or directly";
    Err((origin, message.to_owned()))
}

/// How large a part is drawn as it comes and goes: from `0` to `2`, or a
/// percentage.
fn scale(value: &str) -> Result<Setting, String> {
    let scale = thousandths(value).map(Setting::Scale);
    scale.ok_or_else(|| format!("`{value}` is not a scale from 0 to 2, or from 0% to 200%"))
}

/// Whether a part is drawn at all: `none` for not, `block` or `inline` for
/// as it would be, which is all a part is laid out as.
fn display(value: &str) -> Result<Setting, String> {
    match value {
        "none" => Ok(Setting::Displayed(false)),
        "block" | "inline" => Ok(Setting::Displayed(true)),
        _ => Err(format!("`{value}` is not a display: none, block or inline")),
    }
}

/// How see-through a part is: from `0` to `1`, or a percentage.
fn opacity(value: &str) -> Result<Setting, String> {
    let share = fraction(value).map(Setting::Opacity);
    share.ok_or_else(|| format!("`{value}` is not an opacity from 0 to 1, or from 0% to 100%"))
}

/// A border or an outline all at once: a width, `solid` or `none`, and a
/// colour, any of them and in any order, made the settings `width` and
/// `colored` make of each.
fn line(
    value: &str,
    width: impl Fn(u32) -> Setting,
    colored: impl Fn(Color) -> Setting,
) -> Result<Vec<Setting>, String> {
    let understood = words(value).into_iter().map(|word| match word {
        // The only kind of line there is.
        "solid" => Ok(None),
        "none" | "hidden" => Ok(Some(width(0))),
        sized if sized.starts_with(|first: char| first.is_ascii_digit()) => {
            size(sized, "px", 0, 16).map(|sized| Some(width(sized)))
        }
        other => color(other).map(|color| Some(colored(color))),
    });
    let understood: Result<Vec<Option<Setting>>, String> = understood.collect();
    understood.map(|settings| settings.into_iter().flatten().collect())
}

/// Padding or a margin: for one side, or for all at once as one to four
/// sizes.
fn around(
    value: &str,
    side: Option<Side>,
    setting: fn(Option<Side>, u32) -> Setting,
) -> Result<Vec<Setting>, String> {
    let sizes = words(value).into_iter().map(|word| size(word, "px", 0, 64));
    let sizes: Vec<u32> = sizes.collect::<Result<_, _>>()?;
    let [top, right, bottom, left] = match (sizes.as_slice(), side) {
        ([all], Some(_)) => return Ok(vec![setting(side, *all)]),
        ([all], None) => [*all; 4],
        ([upright, level], None) => [*upright, *level, *upright, *level],
        ([top, level, bottom], None) => [*top, *level, *bottom, *level],
        ([top, right, bottom, left], None) => [*top, *right, *bottom, *left],
        _ => {
            let message = "give one size for a side, or for all of them one to four: all; top \
                           and bottom, then the sides; top, the sides, bottom; or top, right, \
                           bottom, left";
            return Err(message.to_owned());
        }
    };
    let each = [
        (Side::Top, top),
        (Side::Right, right),
        (Side::Bottom, bottom),
        (Side::Left, left),
    ];
    Ok(each.map(|(side, size)| setting(Some(side), size)).into())
}

/// How heavy a font is: `normal`, `bold`, or a number from 100 to 900.
fn weight(value: &str) -> Result<Setting, String> {
    let number = match value {
        "normal" => Some(400),
        "bold" => Some(700),
        other => other.parse::<u16>().ok(),
    };
    let number = number.filter(|number| (100..=900).contains(number));
    let weight = number.map(Setting::FontWeight);
    weight.ok_or_else(|| {
        format!("`{value}` is not a font weight; write `normal`, `bold` or 100 to 900")
    })
}

/// Whether a font slants: `normal` or `italic`.
fn slant(value: &str) -> Result<Setting, String> {
    match value {
        "normal" => Ok(Setting::FontItalic(false)),
        "italic" | "oblique" => Ok(Setting::FontItalic(true)),
        _ => Err(format!(
            "`{value}` is not a font style; write `normal` or `italic`"
        )),
    }
}

/// What a part is filled with all at once: a colour, a gradient over it,
/// or both. What is left out is none, as in CSS, so a gradient alone has
/// no colour under it.
fn background(value: &str) -> Result<(Color, Option<Gradient>), String> {
    let (mut filled, mut over) = (None, None);
    for word in words(value) {
        if word.contains("gradient(") {
            if over.replace(gradient(word)?).is_some() {
                return Err(format!(
                    "`{value}` has a gradient too many; a background has one gradient, over \
                     perhaps one colour"
                ));
            }
        } else if filled.replace(color(word)?).is_some() {
            return Err(format!(
                "`{value}` has a colour too many; a background has one colour, under perhaps \
                 one gradient"
            ));
        }
    }
    Ok((filled.unwrap_or(CLEAR), over))
}

/// How long a change of colours takes, or waits.
fn lasting(value: &str) -> Result<u32, String> {
    time(value, Transition::LONGEST)
}

/// How a change of colours gathers and loses speed, by its name or by a
/// curve of the theme's own.
fn easing(value: &str) -> Result<Easing, String> {
    let named = Easing::ALL
        .into_iter()
        .find(|easing| easing.name() == value);
    let easing = named.or_else(|| cubic_bezier(value));
    easing.ok_or_else(|| {
        format!(
            "`{value}` is not a way for colours to change; write {EASINGS}, each x from 0 to \
             1 and each y from -10 to 10"
        )
    })
}

/// The ways colours may change, as a theme writes them.
const EASINGS: &str = "linear, ease, ease-in, ease-out, ease-in-out or \
                       cubic-bezier(x1, y1, x2, y2)";

/// A change of colours all at once: how long it takes, and perhaps how
/// long it waits first and how it goes, or `none`. The first time is how
/// long it takes and the second how long it waits, as in CSS, and what is
/// left out is as it would be had nothing been said.
fn transition(value: &str) -> Result<Vec<Setting>, String> {
    let mut change = Transition::NONE;
    let mut given = 0;
    for word in words(value) {
        match word {
            // Every colour of a part changes together.
            "none" | "all" => {}
            timed if timed.starts_with(|first: char| first.is_ascii_digit() || first == '.') => {
                let time = lasting(timed)?;
                match given {
                    0 => change.duration = time,
                    1 => change.delay = time,
                    _ => {
                        return Err(format!(
                            "`{timed}` is one time too many in a transition; write how long the \
                             colours take to change, then perhaps how long they wait first"
                        ));
                    }
                }
                given += 1;
            }
            other => {
                change.easing = easing(other).map_err(|_| {
                    format!(
                        "`{other}` is not part of a transition; write how long the colours of \
                         the part take to change, as in `150ms` or `0.2s`, perhaps how long \
                         they wait first, and perhaps how: {EASINGS}"
                    )
                })?;
            }
        }
    }
    Ok(vec![
        Setting::TransitionDuration(change.duration),
        Setting::TransitionDelay(change.delay),
        Setting::TransitionEasing(change.easing),
    ])
}

/// The name of a font family, with or without quotation marks.
fn family(value: &str) -> Result<String, String> {
    // A list, as CSS has it, of which the first that is installed is used.
    let names = value
        .split(',')
        .map(|name| name.trim().trim_matches(['"', '\'']).trim());
    let names: Vec<&str> = names.collect();
    let all_named = names.iter().all(|name| !name.is_empty());
    all_named
        .then(|| names.join(", "))
        .ok_or_else(|| "a font family needs a name".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scheme::ACCENTS;
    use crate::{Direction, Gradient, Line, Shadow, State, Stop};

    const FOCUSED: States = States::NONE.with(State::Focused);
    const ACTIVE: States = States::NONE.with(State::Active);
    const URGENT: States = States::NONE.with(State::Urgent);
    const HOVERED: States = States::NONE.with(State::Hovered);

    const BACKGROUND: Color = Color::rgb(0x0c, 0x12, 0x26);
    const ACCENT: Color = Color::rgb(0x22, 0xd3, 0xee);
    const SURFACE: Color = Color::rgb(0x14, 0x1c, 0x38);
    const SURFACE_DIM: Color = Color::rgb(0x10, 0x17, 0x2f);
    const TEXT: Color = Color::rgb(0xe6, 0xea, 0xf5);
    const TEXT_DIM: Color = Color::rgb(0xa2, 0xab, 0xcc);
    const BORDER: Color = Color::rgb(0x2b, 0x3a, 0x6b);
    /// The hairline round a window and everything that floats: light, seen
    /// through.
    const EDGE: Color = Color::rgba(255, 255, 255, 20);
    const BORDER_STRONG: Color = Color::rgb(0x74, 0x82, 0xb3);

    /// What is behind glass most of the time, which is neither light nor
    /// dark: a grey half way between.
    const ORDINARY: Color = Color::rgb(0x80, 0x80, 0x80);

    /// A colour as thick glass is tinted with it in the dark scheme: 84% of
    /// itself.
    const fn thick(color: Color) -> Color {
        // 84%, as `--glass-thick` has it in the dark scheme.
        Color::rgba(color.red, color.green, color.blue, 0xd6)
    }

    /// A colour as a window's glass is tinted with it in the dark scheme,
    /// the least of itself on which what an application's window writes
    /// is read over the worst behind it (ADR 138): 93% with the keyboard,
    /// as `--glass-window` has it, and `alpha` without.
    const fn window_glass(color: Color, alpha: u8) -> Color {
        Color::rgba(color.red, color.green, color.blue, alpha)
    }
    const SURFACE_RAISED: Color = Color::rgb(0x24, 0x33, 0x64);
    const ON_ACCENT: Color = BACKGROUND;
    const DANGER: Color = Color::rgb(0xf8, 0x61, 0x6d);
    const RED: Color = Color::rgb(255, 0, 0);

    fn line(color: Color, width: u32) -> Line {
        Line { color, width }
    }

    fn problem(stylesheet: &str) -> String {
        Theme::parse(stylesheet).unwrap_err().to_string()
    }

    /// How a part looks under a theme of one rule, in no state.
    fn styled(part: Part, stylesheet: &str) -> Style {
        Theme::parse(stylesheet).unwrap().style(part, States::NONE)
    }

    #[test]
    fn a_part_is_filled_with_a_gradient_a_theme_gives_it_over_its_colour() {
        let looks = |stylesheet: &str| {
            let style = styled(Part::Panel, stylesheet);
            (style.background, style.gradient)
        };
        let red = Color::rgb(255, 0, 0);
        let blue = Color::rgb(0, 0, 255);
        let stop = |color, at| Stop { color, at };
        let across = |direction, stops: &[Stop]| Gradient::new(direction, stops);
        let even = [stop(red, 0), stop(blue, 1000)];
        assert_eq!(
            looks("panel { background: linear-gradient(red, blue); }"),
            (CLEAR, across(Direction::Angle(180), &even)),
            "down, as CSS has it unless told, and with no colour under it"
        );
        assert_eq!(
            looks("panel { background: #0f0 linear-gradient(to right, red, blue); }"),
            (Color::rgb(0, 255, 0), across(Direction::Angle(90), &even))
        );
        assert_eq!(
            looks("panel { background: linear-gradient(-45deg, red 20%, rgba(0, 0, 255, .5)); }").1,
            across(
                Direction::Angle(315),
                &[stop(red, 200), stop(Color::rgba(0, 0, 255, 128), 1000)]
            )
        );
        let corner = Direction::Corner {
            right: true,
            down: false,
        };
        assert_eq!(
            looks("panel { background-image: linear-gradient(to top right, red, blue); }"),
            (styled(Part::Panel, "").background, across(corner, &even)),
            "the colour as it was"
        );
        assert_eq!(
            looks("panel { background: linear-gradient(0.25turn, red, #0f0, blue 90%); }").1,
            across(
                Direction::Angle(90),
                &[
                    stop(red, 0),
                    stop(Color::rgb(0, 255, 0), 450),
                    stop(blue, 900)
                ]
            ),
            "a stop not placed halfway between those either side"
        );
        for (side, degrees) in [("top", 0), ("right", 90), ("bottom", 180), ("left", 270)] {
            let sheet = format!("panel {{ background: linear-gradient(to {side}, red, blue); }}");
            assert_eq!(looks(&sheet).1, across(Direction::Angle(degrees), &even));
        }
        let corner = |right, down| across(Direction::Corner { right, down }, &even);
        let sheet = "panel { background: linear-gradient(to left bottom, red, blue); }";
        assert_eq!(looks(sheet).1, corner(false, true), "named in either order");
        let gone = "panel { background: linear-gradient(red, blue); } panel { background: red; }";
        assert_eq!(looks(gone), (red, None), "said all at once, there is none");
        let kept = "panel { background: linear-gradient(red, blue); background-color: red; }";
        assert_eq!(looks(kept), (red, across(Direction::Angle(180), &even)));
        let none = "panel { background: linear-gradient(red, blue); background-image: none; }";
        assert_eq!(looks(none).1, None);
        // As see-through as the part is.
        let faded = looks("panel { background: linear-gradient(red, blue); opacity: 0.5; }");
        let alphas: Vec<u8> = faded
            .1
            .unwrap()
            .stops()
            .iter()
            .map(|stop| stop.color.alpha)
            .collect();
        assert_eq!(alphas, [128, 128]);
    }

    #[test]
    fn a_gradient_that_is_not_understood_is_an_error() {
        for gradient in [
            "linear-gradient(red)",
            "linear-gradient(90deg)",
            "linear-gradient(to middle, red, blue)",
            "linear-gradient(to top bottom, red, blue)",
            "linear-gradient(sideways, red, blue)",
            "linear-gradient(red 50, blue)",
            "linear-gradient(red 120%, blue)",
            "linear-gradient(red 10% 20%, blue)",
            "linear-gradient(red, blue",
            "radial-gradient(red, blue)",
            "linear-gradient(red, red, red, red, red, red, red, red, red)",
            "linear-gradient(xdeg, red, blue)",
            "linear-gradient(xturn, red, blue)",
            "linear-gradient(redd 10%, blue)",
        ] {
            let message = problem(&format!("panel {{ background-image: {gradient}; }}"));
            assert!(
                message.contains("is not a gradient"),
                "{gradient}: {message}"
            );
        }
        let message = problem("panel { background: #000 linear-gradient(red); }");
        assert!(message.contains("is not a gradient"), "{message}");
        let message = problem("panel { background: red blue; }");
        assert!(message.contains("one colour"), "{message}");
        let message =
            problem("panel { background: linear-gradient(red, blue) linear-gradient(red, blue); }");
        assert!(message.contains("one gradient"), "{message}");
        let message = problem("panel { background: sparkly; }");
        assert!(message.contains("`sparkly` is not"), "{message}");
    }

    #[test]
    fn a_part_casts_the_shadow_a_theme_gives_it_or_none() {
        let shadow = |stylesheet: &str| styled(Part::Window, stylesheet).shadow;
        let black = Color::rgb(0, 0, 0);
        let soft = Shadow {
            x: 0,
            y: 8,
            blur: 24,
            spread: 0,
            color: Color::rgba(0, 0, 0, 0x47),
        };
        assert_eq!(shadow("window { box-shadow: 0 8px 24px #00000047; }"), soft);
        assert_eq!(
            shadow("window { box-shadow: 0px 8px 24px 0px rgba(0, 0, 0, 0.28); }"),
            soft
        );
        let sharp = Shadow {
            x: -2,
            y: 3,
            color: black,
            ..Shadow::NONE
        };
        assert_eq!(shadow("window { box-shadow: -2px 3px black; }"), sharp);
        assert_eq!(
            shadow("window { box-shadow: 0 0 4px -2px #000; }").spread,
            -2
        );
        assert_eq!(
            shadow("window { box-shadow: 0 8px 24px black; box-shadow: none; }"),
            Shadow::NONE
        );
        let titlebar = styled(Part::Titlebar, "").shadow;
        assert_eq!(titlebar, Shadow::NONE, "none unless the theme gives one");
        assert!(Shadow::NONE.is_none() && !soft.is_none());
        assert_eq!(
            shadow("window { box-shadow: 0 1px black; opacity: 0.5; }")
                .color
                .alpha,
            0x80,
            "as see-through as the part"
        );
    }

    #[test]
    fn a_part_has_a_line_inside_it_where_a_shadow_inside_falls_from() {
        let both = styled(
            Part::Menu,
            "menu { box-shadow: 0 12px 32px black, inset 0 1px 0 rgba(255, 255, 255, 0.06); }",
        );
        assert_eq!((both.shadow.y, both.shadow.blur), (12, 32));
        let rim = Shadow {
            y: 1,
            color: Color::rgba(255, 255, 255, 15),
            ..Shadow::NONE
        };
        assert_eq!(both.inset, rim);
        // `inset` may be last, and on its own leaves nothing cast.
        let alone = styled(Part::Menu, "menu { box-shadow: 0 1px #ffffff0f inset; }");
        assert_eq!((alone.inset, alone.shadow), (rim, Shadow::NONE));
        // Another `box-shadow` takes the place of both, as in CSS.
        let after = styled(
            Part::Menu,
            "menu { box-shadow: inset 0 1px white; box-shadow: 0 2px black; }",
        );
        assert_eq!(after.inset, Shadow::NONE);
        let faded = styled(
            Part::Menu,
            "menu { box-shadow: inset 0 1px white; opacity: 0.5; }",
        );
        assert_eq!(faded.inset.color.alpha, 0x80);
        assert_eq!(
            styled(Part::Panel, "").inset,
            Shadow::NONE,
            "none on the bar"
        );
    }

    #[test]
    fn a_shadow_the_theme_cannot_cast_is_said_not_to_be_one() {
        for value in [
            "8px",
            "0 8px 24px",
            "0 100px black",
            "0 8px -1px black",
            "0 8px 24px 1px 2px black",
            "0 8px 24px 40px black",
            "0 8px 24px black, 0 1px red",
            "0 8px 24px nothing",
            "inset 0 1px 2px white",
            "inset 0 1px 0 1px white",
            "inset 0 1px white, inset 0 2px white",
            "inset",
        ] {
            let said = problem(&format!("window {{ box-shadow: {value}; }}"));
            assert!(said.contains("shadow"), "{value}: {said}");
        }
    }

    #[test]
    fn a_part_arrives_as_its_starting_style_says_and_goes_as_it_is_closing() {
        let closing = States::NONE.with(State::Closing);
        let theme = Theme::parse(
            "@starting-style { panel > clock { scale: 96%; opacity: 0 } }\n\
             panel > clock:state(closing) { scale: 0.98; opacity: 50% }",
        )
        .unwrap();
        let whole = Presence::WHOLE;
        assert_eq!(
            whole,
            Presence {
                opacity: 255,
                scale: 1000
            }
        );
        let arriving = theme.starting(Part::Clock);
        assert_eq!(
            arriving,
            Presence {
                opacity: 0,
                scale: 960
            }
        );
        let gone = theme.style(Part::Clock, closing).presence;
        assert_eq!(
            gone,
            Presence {
                opacity: 128,
                scale: 980
            }
        );
        assert_eq!(theme.style(Part::Clock, States::NONE).presence, whole);
        // Without one, a part arrives as it is, however see-through that is.
        assert_eq!(theme.starting(Part::Workspace), whole);
        let faint = Theme::parse("panel > workspace { opacity: 0.5 }").unwrap();
        let faint = faint.starting(Part::Workspace);
        assert_eq!(
            faint,
            Presence {
                opacity: 128,
                scale: 1000
            }
        );
        // It is ranked as any rule is, and its variables are the theme's.
        let ranked = Theme::parse(
            ":root { --from: 90% }\n\
             @starting-style { * { scale: 50% } panel > clock { scale: var(--from) } }",
        )
        .unwrap();
        assert_eq!(ranked.starting(Part::Clock).scale, 900);
        assert_eq!(ranked.starting(Part::Workspace).scale, 500);
    }

    #[test]
    fn a_button_looks_as_a_rule_for_it_within_its_controls_says_while_they_are_in_its_states() {
        let theme = Theme::parse(
            "window > titlebar > controls > button.close { background: #000 }\n\
             window > titlebar > controls:hover > button.close { background: #f00 }\n\
             window > titlebar > controls > button.close:hover { color: #00f }",
        )
        .unwrap();
        let hovered = States::NONE.with(State::Hovered);
        let close = |states, holder| theme.style_in(Part::ButtonClose, states, holder);
        let black = Color::rgb(0, 0, 0);
        let blue = Color::rgb(0, 0, 255);
        // The pointer on another of the three: as the controls are.
        assert_eq!(close(States::NONE, hovered).background, RED);
        assert_ne!(close(States::NONE, hovered).color, blue);
        // On it: as the controls are, and as it is itself.
        assert_eq!(close(hovered, hovered).background, RED);
        assert_eq!(close(hovered, hovered).color, blue);
        // Nowhere near: neither.
        assert_eq!(close(States::NONE, States::NONE).background, black);
        // Asked without the controls, they are in no state.
        assert_eq!(theme.style(Part::ButtonClose, hovered).background, black);
        assert_eq!(theme.style(Part::ButtonClose, hovered).color, blue);
        // The others are not the close button.
        let minimize = theme.style_in(Part::ButtonMinimize, States::NONE, hovered);
        assert_ne!(minimize.background, RED);
        // A part in no other is as it is, whatever is asked of the other.
        let tab = Theme::parse("window > titlebar > tab { background: #f00 }").unwrap();
        assert_eq!(
            tab.style_in(Part::Tab, States::NONE, hovered).background,
            RED
        );
    }

    #[test]
    fn what_is_in_an_element_looks_as_a_rule_naming_its_state_says_while_it_is_in_it() {
        let theme = Theme::parse(
            "notification:state(urgent) > title { color: #f00 }\n\
             window:fullscreen:focus-within button.close:hover { background: #f00 }\n\
             dialog.about > list:focus > shade { height: 20px }",
        )
        .unwrap();
        let urgent = States::NONE.with(State::Urgent);
        let title = |states| theme.style(Part::NotificationTitle, states);
        assert_eq!(title(urgent).color, RED);
        assert_eq!(title(urgent.with(State::Hovered)).color, RED);
        assert_ne!(title(States::NONE).color, RED);
        assert_ne!(theme.style(Part::NotificationBody, urgent).color, RED);
        // All three states, of two elements, or none of it.
        let fullscreen = States::NONE.with(State::Fullscreen);
        let all = fullscreen.with(State::Focused).with(State::Hovered);
        let close = |states| theme.style(Part::ButtonClose, states).background;
        assert_eq!(close(all), RED);
        assert_ne!(close(fullscreen.with(State::Hovered)), RED);
        assert_ne!(
            close(States::NONE.with(State::Focused).with(State::Hovered)),
            RED
        );
        let shade = |states| theme.style(Part::AboutShade, states).height;
        assert_eq!(shade(States::NONE.with(State::Focused)), 20);
        assert_ne!(shade(States::NONE), 20);
    }

    #[test]
    fn what_no_rule_gives_a_colour_or_a_font_takes_them_from_what_it_is_in() {
        let theme = Theme::parse(
            "launcher { color: #f00 }\n\
             notification { font-weight: 700; font-style: italic }",
        )
        .unwrap();
        // The glass of the modes and what is behind the launcher have no
        // colour of their own, and take the launcher's.
        assert_eq!(theme.style(Part::LauncherModes, States::NONE).color, RED);
        assert_eq!(theme.style(Part::LauncherBackdrop, States::NONE).color, RED);
        // A colour given, by either stylesheet, wins over one inherited: a
        // description stays dim (ADR 110).
        let description = theme.style(Part::LauncherDescription, States::NONE);
        assert_eq!(description.color, TEXT_DIM);
        // What a notification says takes its weight and slant, but for its
        // title, which the built-in theme makes heavier.
        let body = theme.font(Part::NotificationBody, States::NONE);
        assert_eq!((body.weight, body.italic), (700, true));
        let title = theme.font(Part::NotificationTitle, States::NONE);
        assert_eq!((title.weight, title.italic), (600, true));
        // Nothing is inherited by what is not in it.
        assert_eq!(theme.font(Part::Panel, States::NONE).weight, 400);
        assert_ne!(theme.style(Part::Menu, States::NONE).color, RED);
    }

    #[test]
    fn what_is_inherited_is_what_is_in_it_is_in_the_states_of_it_it_is_drawn_in() {
        // The titlebar's controls are in the window's focus with it.
        let theme = Theme::default();
        let controls = |states| theme.style(Part::WindowControls, states).color;
        assert_eq!(controls(FOCUSED), TEXT);
        assert_eq!(controls(States::NONE), TEXT_DIM);
        // A button's pointer is its own, and its controls' are theirs.
        let close = (Part::ButtonClose, Part::WindowControls);
        assert_eq!(passed(close.0, close.1, (States::NONE, HOVERED)), HOVERED);
        assert_eq!(
            passed(close.0, close.1, (HOVERED, States::NONE)),
            States::NONE
        );
        assert_eq!(passed(close.0, close.1, (FOCUSED, States::NONE)), FOCUSED);
        // Going is not passed to what is in something, which is not drawn
        // again as it goes; but what is behind it goes with it.
        let closing = States::NONE.with(State::Closing);
        let row = (Part::MenuItem, Part::Menu);
        assert_eq!(passed(row.0, row.1, (closing, States::NONE)), States::NONE);
        let behind = (Part::LauncherBackdrop, Part::Launcher);
        assert_eq!(passed(behind.0, behind.1, (closing, States::NONE)), closing);
        // A state of an element further out comes with what is in it.
        let urgent = (Part::NotificationTitle, Part::Notification);
        assert_eq!(passed(urgent.0, urgent.1, (URGENT, States::NONE)), URGENT);
    }

    #[test]
    fn what_root_is_given_is_inherited_by_everything_that_has_none_of_its_own() {
        let theme = Theme::parse(
            ":root { --ink: #f00; color: var(--ink); font-weight: 700 }\n\
             :root { font-style: italic }",
        )
        .unwrap();
        // The desktop, at the root, has no colour of its own, nor a menu;
        // the line between its rows has.
        assert_eq!(theme.style(Part::Desktop, States::NONE).color, RED);
        assert_eq!(theme.style(Part::MenuItem, States::NONE).color, RED);
        assert_eq!(theme.style(Part::MenuSeparator, States::NONE).color, BORDER);
        // Down to what is in what is in it.
        let keys = theme.font(Part::MenuKeys, States::NONE);
        assert_eq!((keys.weight, keys.italic), (700, true));
        assert_eq!(
            theme.font(Part::NotificationTitle, States::NONE).weight,
            600
        );
        // The user's root is laid over the built-in one, a later rule over
        // an earlier.
        let later = Theme::parse(":root { color: #00f } :root { color: #f00 }").unwrap();
        assert_eq!(later.style(Part::Sealed, States::NONE).color, RED);
        // The built-in theme says its colour once, there.
        assert_eq!(
            Theme::default().style(Part::Sealed, States::NONE).color,
            TEXT
        );
    }

    #[test]
    fn root_is_given_only_what_is_inherited() {
        let said = problem(":root {\n  --a: 4px;\n  padding: var(--a);\n}");
        assert!(said.starts_with("3:3: "), "{said}");
        assert!(
            said.contains("`:root` is given only what is inherited"),
            "{said}"
        );
        assert!(said.contains("`padding` is given to an element"), "{said}");
        // What is wrong with a value is said where it is, as anywhere.
        let said = problem(":root { color: nothing }");
        assert!(said.starts_with("1:16: "), "{said}");
        assert!(problem(":root { colour: red }").contains("is not a property"));
    }

    #[test]
    fn a_box_that_asks_looks_the_same_whichever_program_draws_it_until_a_theme_says_otherwise() {
        // The portals' and omorfos's questions, the box that asks for a
        // password, the lock screen and the welcome card (ADR 110).
        let alike = [
            vec![Part::Question, Part::Password, Part::LockDialog],
            vec![Part::QuestionDetail, Part::PasswordDetail],
            vec![
                Part::QuestionButton,
                Part::PasswordButton,
                Part::LockButton,
                Part::WelcomeButton,
            ],
            vec![Part::PasswordInput, Part::LockInput],
            vec![Part::PasswordSelection, Part::LockSelection],
        ];
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::built_in(scheme, Accent::default());
            let look = |part, states| (theme.style(part, states), theme.font(part, states));
            for parts in &alike {
                for states in States::every() {
                    for part in parts {
                        let (one, first) = (look(*part, states), look(parts[0], states));
                        assert_eq!(one, first, "{scheme:?} {part:?} {states:?}");
                    }
                }
            }
            // The lock's time is written as the bar's is.
            let time = |part| {
                (
                    theme.style(part, States::NONE).color,
                    theme.font(part, States::NONE),
                )
            };
            assert_eq!(time(Part::LockClock), time(Part::Clock), "{scheme:?}");
        }
        // A rule for one reaches it alone.
        let theme = Theme::parse("dialog.password > button { background: #f00 }").unwrap();
        assert_eq!(
            theme.style(Part::PasswordButton, States::NONE).background,
            RED
        );
        for part in [Part::QuestionButton, Part::LockButton, Part::WelcomeButton] {
            assert_ne!(theme.style(part, States::NONE).background, RED, "{part:?}");
        }
        let theme = Theme::parse("lock > dialog { color: #f00 }").unwrap();
        assert_eq!(
            theme.style(Part::LockInput, States::NONE).color,
            RED,
            "inherited"
        );
        assert_ne!(theme.style(Part::Question, States::NONE).color, RED);
        // The lock's ground is the desktop's.
        let theme = Theme::default();
        assert_eq!(
            theme.style(Part::Lock, States::NONE).background,
            theme.style(Part::Desktop, States::NONE).background
        );
    }

    #[test]
    fn a_notifications_button_is_a_questions_in_any_state_of_the_notification_it_is_in() {
        let theme = Theme::default();
        let own = [State::Hovered, State::Focused, State::Pressed];
        let mut buttons = Vec::new();
        for n in 0..1 << own.len() {
            let states = own
                .iter()
                .enumerate()
                .fold(States::NONE, |states, (bit, state)| {
                    states.when(*state, n >> bit & 1 == 1)
                });
            buttons.push(states);
        }
        let notified = [States::NONE, HOVERED, FOCUSED, HOVERED.with(State::Focused)];
        for states in buttons {
            for urgent in [false, true] {
                let mine = states.when(State::Urgent, urgent);
                for holder in notified {
                    assert_eq!(
                        theme.style_in(Part::NotificationButton, mine, holder),
                        theme.style(Part::QuestionButton, states),
                        "{mine:?} {holder:?}"
                    );
                    assert_eq!(
                        theme.font_in(Part::NotificationButton, mine, holder),
                        theme.font(Part::QuestionButton, states)
                    );
                }
            }
        }
    }

    #[test]
    fn a_button_in_another_part_is_written_as_rules_naming_that_parts_states_say() {
        let theme = Theme::parse(
            "notification:hover > button { color: #f00; font-weight: 700 }\n\
             notification:focus { font-style: italic }\n\
             window > titlebar > controls:hover { font-weight: 800 }",
        )
        .unwrap();
        let button = Part::NotificationButton;
        assert_eq!(theme.style_in(button, States::NONE, HOVERED).color, RED);
        assert_eq!(theme.font_in(button, States::NONE, HOVERED).weight, 700);
        // Its own pointer is not its notification's.
        assert_ne!(theme.style_in(button, HOVERED, States::NONE).color, RED);
        assert_eq!(theme.font_in(button, HOVERED, States::NONE).weight, 400);
        assert_eq!(theme.font(button, HOVERED).weight, 400);
        // What it inherits, in its notification's states.
        assert!(theme.font_in(button, States::NONE, FOCUSED).italic);
        assert!(!theme.font_in(button, FOCUSED, States::NONE).italic);
        let close = Part::ButtonClose;
        assert_eq!(theme.font_in(close, States::NONE, HOVERED).weight, 800);
        assert_eq!(theme.font_in(close, HOVERED, States::NONE).weight, 400);
        // A part in no other is as `font` says.
        let tab = theme.font_in(Part::Tab, States::NONE, HOVERED);
        assert_eq!(tab, theme.font(Part::Tab, States::NONE));
    }

    #[test]
    fn a_colour_is_inherited_as_it_was_given_not_as_faded_with_what_it_is_in() {
        // Opacity is not inherited, as in CSS: what is in a faint part is
        // faded by its own.
        let theme = Theme::parse("launcher { color: #f00; opacity: 0.5 }").unwrap();
        assert_eq!(theme.style(Part::Launcher, States::NONE).color.alpha, 128);
        assert_eq!(theme.style(Part::LauncherModes, States::NONE).color, RED);
    }

    #[test]
    fn of_two_rules_for_a_button_the_more_specific_wins_and_then_the_later() {
        // As CSS counts them (ADR 110): a state of the controls it is in
        // counts as one of its own, and of two as specific, the later wins.
        let hovered = States::NONE.with(State::Hovered);
        for (stylesheet, wins) in [
            (
                "window > titlebar > controls:hover > button.close { background: #f00 }\n\
                 window > titlebar > controls > button.close:hover { background: #000 }",
                Color::rgb(0, 0, 0),
            ),
            (
                "window > titlebar > controls > button.close:hover { background: #000 }\n\
                 window > titlebar > controls:hover > button.close { background: #f00 }",
                RED,
            ),
        ] {
            let theme = Theme::parse(stylesheet).unwrap();
            let close = theme.style_in(Part::ButtonClose, hovered, hovered);
            assert_eq!(close.background, wins, "{stylesheet}");
        }
        // One naming more states wins wherever it is.
        let theme = Theme::parse(
            "window:focus-within > titlebar > controls > button.close:hover { background: #f00 }\n\
             window > titlebar > controls:hover > button.close { background: #000 }",
        )
        .unwrap();
        let both = hovered.with(State::Focused);
        assert_eq!(
            theme.style_in(Part::ButtonClose, both, hovered).background,
            RED
        );
    }

    #[test]
    fn the_built_in_popover_floats_as_a_menu_does_and_casts_its_shadow() {
        let theme = Theme::default();
        let (popover, menu) = (
            theme.style(Part::Popover, States::NONE),
            theme.style(Part::Menu, States::NONE),
        );
        assert_eq!(popover.shadow, menu.shadow);
        assert_eq!(popover.inset, menu.inset);
        assert!(popover.shadow.blur > 0, "it casts one");
    }

    #[test]
    fn the_built_in_titlebar_of_a_fullscreen_window_is_without_the_rim_of_glass_that_floats() {
        let theme = Theme::default();
        for focus in [States::NONE, States::NONE.with(State::Focused)] {
            let floating = theme.style(Part::Titlebar, focus);
            assert!(floating.inset.color.alpha > 0, "a floating one has the rim");
            let tiled = theme.style(Part::Titlebar, focus.with(State::Fullscreen));
            assert_eq!(tiled.inset, Shadow::NONE);
            assert_eq!(tiled.background, floating.background, "only the rim goes");
        }
    }

    #[test]
    fn the_built_in_buttons_all_show_their_signs_once_the_pointer_is_on_any_of_them() {
        let theme = Theme::default();
        let hovered = States::NONE.with(State::Hovered);
        let buttons = Part::HELD.into_iter();
        // A titlebar's: a notification's are in it too.
        let buttons = buttons.filter(|part| part.holder() == Some(Part::WindowControls));
        for part in buttons {
            let among = theme.style_in(part, States::NONE, hovered);
            let on = theme.style_in(part, hovered, hovered);
            let away = theme.style_in(part, States::NONE, States::NONE);
            assert_eq!(among, on, "{part:?} is as it is under the pointer");
            assert_ne!(among.color, away.color, "{part:?} shows its sign");
            assert_eq!(away.color.alpha, 0, "{part:?} shows none away from them");
        }
    }

    #[test]
    fn the_selector_of_a_list_that_reaches_nothing_is_the_one_reported() {
        let message =
            problem("window > titlebar > tab,\n  launcher > button,\n  menu { color: red }");
        assert!(
            message.starts_with("2:3: this reaches no element of the desktop"),
            "{message}"
        );
        assert!(message.contains("`launcher > modes > button`"), "{message}");
    }

    #[test]
    fn the_overview_s_close_button_is_a_button_close_as_the_titlebar_s_is() {
        let theme = Theme::parse("button.close { border-radius: 3px; }").unwrap();
        for part in [Part::ButtonClose, Part::OverviewClose] {
            assert_eq!(theme.style(part, States::NONE).radius, 3, "{part:?}");
        }
    }

    #[test]
    fn a_rule_of_the_user_beats_a_built_in_one_however_specific() {
        // The built-in theme colours the close button with the pointer on
        // the controls, naming three types, a class and a state.
        let hovered = States::NONE.with(State::Hovered);
        let theme = Theme::parse("button { background: #f00; }").unwrap();
        for part in [Part::ButtonClose, Part::LauncherMode, Part::QuestionButton] {
            assert_eq!(
                theme.style_in(part, hovered, hovered).background,
                RED,
                "{part:?}"
            );
        }
        let built_in = Theme::default().style_in(Part::ButtonClose, hovered, hovered);
        assert_ne!(built_in.background, RED);
    }

    #[test]
    fn a_scale_is_from_none_to_twice_the_size_and_only_as_a_part_comes_and_goes() {
        let scaled = |value: &str| {
            let theme = format!("@starting-style {{ panel > clock {{ scale: {value} }} }}");
            Theme::parse(&theme).map(|theme| theme.starting(Part::Clock).scale)
        };
        assert_eq!(scaled("0"), Ok(0));
        assert_eq!(scaled("200%"), Ok(2000));
        assert_eq!(scaled("1.5"), Ok(1500));
        for wrong in ["-1", "201%", "2.1", "1 1", "big", "%"] {
            let message = scaled(wrong).unwrap_err().message;
            assert!(
                message.contains("not a scale from 0 to 2"),
                "{wrong}: {message}"
            );
        }
        let message = problem("panel > clock {\n  scale: 96%;\n}");
        assert!(message.starts_with("2:3: "), "{message}");
        assert!(message.contains("as it comes and goes"), "{message}");
        assert!(
            problem("panel > clock, menu:state(closing) { scale: 1 }").contains("comes and goes")
        );
        assert!(
            Theme::parse(
                "panel > clock:state(closing), notification:hover:state(closing) { scale: 1 }"
            )
            .is_ok()
        );
    }

    #[test]
    fn programs_are_told_the_font_most_text_is_written_in_as_gtk_writes_one() {
        assert_eq!(Theme::default().font_name(), "Inter, sans-serif 11");
        let theme =
            Theme::parse("menu > item { font-family: Cantarell; font-size: 10pt }").unwrap();
        assert_eq!(theme.font_name(), "Cantarell 10");
    }

    #[test]
    fn programs_are_told_a_monospaced_font_as_the_theme_names_it_at_the_size_of_the_rest() {
        let built_in = Theme::default();
        assert_eq!(
            built_in.monospace_font_name(),
            "JetBrains Mono, monospace 11"
        );
        let own = ":root { --font-monospace: 'Fira Code', var(--plain) ; --plain: monospace }\n\
                   menu > item { font-size: 10pt }";
        let theme = Theme::parse(own).unwrap();
        assert_eq!(theme.monospace_font_name(), "Fira Code, monospace 10");
        let message = problem("\n:root { --font-monospace: , ; }");
        assert!(message.starts_with("2:"), "{message}");
        assert!(message.contains("--font-monospace"), "{message}");
        assert!(message.contains("needs a name"), "{message}");
        assert!(problem(":root { --font-monospace: var(--gone) }").contains("no variable"));
        // Built-in semantic colours (`--danger`, `--warning`) follow theme overrides
        // and reject invalid values with line numbers.
        assert_eq!(
            theme.monospace_font(Part::MenuItem, States::NONE).family,
            "Fira Code, monospace"
        );
        let custom = Theme::parse(":root { --danger: #ff0000; --warning: #00ff00 }").unwrap();
        assert_eq!(custom.danger(), RED);
        assert_eq!(custom.warning(), Color::rgb(0, 255, 0));
        assert_eq!(custom.still().danger(), RED);
        assert_eq!(custom.still().warning(), Color::rgb(0, 255, 0));
        assert_eq!(custom.blended(&built_in, 1.0).danger(), RED);
        assert_eq!(custom.blended(&built_in, 0.0).warning(), built_in.warning());
        let bad_danger = problem("\n:root { --danger: nothing }");
        assert!(
            bad_danger.starts_with("2:") && bad_danger.contains("--danger"),
            "{bad_danger}"
        );
        let bad_warning = problem(":root { --warning: var(--gone) }");
        assert!(bad_warning.contains("no variable"), "{bad_warning}");
    }

    #[test]
    fn programs_are_told_the_buttons_of_a_titlebar_stand_at_the_left_as_the_theme_has_them() {
        let left = ButtonSide::Left;
        assert_eq!(
            Theme::default().button_layout(left),
            "close,minimize,maximize:"
        );
        let without =
            Theme::parse("window > titlebar > controls > button.maximize { min-width: 0 }")
                .unwrap();
        assert_eq!(without.button_layout(left), "close,minimize:", "not there");
        let none = "window > titlebar > controls > button.close, window > titlebar > controls > button.maximize, window > titlebar > controls > button.minimize { min-width: 0 }";
        let none = Theme::parse(none).unwrap();
        assert_eq!(none.button_layout(left), ":", "none at all");
    }

    #[test]
    fn programs_are_told_the_buttons_stand_at_the_right_as_windows_has_them_if_asked() {
        let right = ButtonSide::Right;
        assert_eq!(
            Theme::default().button_layout(right),
            ":minimize,maximize,close"
        );
        let without =
            Theme::parse("window > titlebar > controls > button.minimize { min-width: 0 }")
                .unwrap();
        assert_eq!(without.button_layout(right), ":maximize,close", "not there");
    }

    #[test]
    fn a_font_family_may_be_a_list_of_them_in_the_order_they_are_wanted() {
        let family = |stylesheet: &str| {
            let theme = Theme::parse(stylesheet).unwrap();
            theme.font(Part::Clock, States::NONE).family.clone()
        };
        assert_eq!(
            family(
                "panel > clock { font-family: \"Inter Display\",Inter ,  'DejaVu Sans', sans-serif }"
            ),
            "Inter Display, Inter, DejaVu Sans, sans-serif"
        );
        assert_eq!(
            family("panel > clock { font-family: monospace }"),
            "monospace"
        );
    }

    #[test]
    fn a_part_has_what_is_behind_it_blurred_as_far_as_the_theme_says_or_not_at_all() {
        let blur = |stylesheet: &str| styled(Part::Menu, stylesheet).blur;
        assert_eq!(blur("menu { backdrop-filter: blur(24px); }"), 24);
        assert_eq!(blur("menu { backdrop-filter: blur( 64px ); }"), 64);
        assert_eq!(blur("menu { backdrop-filter: blur(0); }"), 0);
        let none = "menu { backdrop-filter: blur(24px); backdrop-filter: none; }";
        assert_eq!(blur(none), 0);
        assert_eq!(styled(Part::MenuItem, "").blur, 0, "nor unless it is said");
        // Opacity makes the part fainter, not its blur less.
        assert_eq!(
            blur("menu { backdrop-filter: blur(8px); opacity: 0.5; }"),
            8
        );
        for value in [
            "blur(65px)",
            "blur(-1px)",
            "blur(8px",
            "8px",
            "brightness(2)",
        ] {
            let said = problem(&format!("menu {{ backdrop-filter: {value}; }}"));
            assert!(said.contains("backdrop filter"), "{value}: {said}");
        }
    }

    #[test]
    fn colours_change_over_the_time_and_in_the_way_a_theme_says() {
        let change = |stylesheet: &str| styled(Part::Tab, stylesheet).transition;
        let gentle = Transition {
            duration: 150,
            delay: 0,
            easing: Easing::EaseOut,
        };
        assert_eq!(
            change("window > titlebar > tab { transition: 150ms ease-out; }"),
            gentle
        );
        assert_eq!(
            change("window > titlebar > tab { transition: all ease-out 0.15s; }"),
            gentle
        );
        assert_eq!(change("* { transition: .15s ease-out; }"), gentle);
        assert_eq!(
            change("window > titlebar > tab { transition: 150ms; }").easing,
            Easing::Ease,
            "as CSS does when it is not told"
        );
        assert_eq!(
            change(
                "window > titlebar > tab { transition-duration: 150ms; transition-timing-function: ease-out; }"
            ),
            gentle
        );
        assert_eq!(
            change("* { transition: 1s linear; } window > titlebar > tab { transition: none; }"),
            Transition::NONE,
            "said all at once, what is left out is as if never said"
        );
        assert_eq!(
            change(
                "* { transition: 1s linear; } window > titlebar > tab { transition-duration: 0s; }"
            )
            .easing,
            Easing::Linear
        );
    }

    #[test]
    fn colours_wait_before_they_change_as_long_as_a_theme_says() {
        let change = |stylesheet: &str| styled(Part::Tab, stylesheet).transition;
        let waiting = Transition {
            duration: 150,
            delay: 50,
            easing: Easing::EaseOut,
        };
        assert_eq!(
            change("window > titlebar > tab { transition: 150ms ease-out 50ms; }"),
            waiting
        );
        assert_eq!(
            change("window > titlebar > tab { transition: all 0.15s .05s ease-out; }"),
            waiting
        );
        assert_eq!(
            change(
                "window > titlebar > tab { transition: 150ms ease-out; transition-delay: 50ms; }"
            ),
            waiting
        );
        assert_eq!(
            change(
                "* { transition: 1s 1s; } window > titlebar > tab { transition: 150ms ease-out; }"
            ),
            Transition {
                delay: 0,
                ..waiting
            },
            "said all at once, a wait left out is none"
        );
    }

    #[test]
    fn colours_change_along_a_curve_a_theme_gives() {
        let easing = |stylesheet: &str| styled(Part::Tab, stylesheet).transition.easing;
        assert_eq!(
            easing("window > titlebar > tab { transition: 200ms cubic-bezier(0.2, 0, 0, 1); }"),
            Easing::CubicBezier {
                x1: 200,
                y1: 0,
                x2: 0,
                y2: 1000
            }
        );
        assert_eq!(
            easing(
                "window > titlebar > tab { transition-timing-function: cubic-bezier(.4,-0.5,.6,1.5); }"
            ),
            Easing::CubicBezier {
                x1: 400,
                y1: -500,
                x2: 600,
                y2: 1500
            },
            "beyond its start and end, but not before or after its time"
        );
    }

    #[test]
    fn a_state_can_have_a_change_of_its_own() {
        let theme = Theme::parse(
            "window > titlebar > tab { transition: 300ms; } window > titlebar > tab:checked { transition: 50ms; }",
        );
        let theme = theme.unwrap();
        assert_eq!(
            theme.style(Part::Tab, States::NONE).transition.duration,
            300
        );
        assert_eq!(theme.style(Part::Tab, ACTIVE).transition.duration, 50);
    }

    #[test]
    fn what_comes_onto_the_screen_takes_longer_than_a_colour_and_leaves_quicker() {
        let at = |duration, easing| Transition {
            duration,
            delay: 0,
            easing,
        };
        let (gentle, coming, going) = (
            at(120, Easing::EaseOut),
            at(180, Easing::EaseOut),
            at(120, Easing::EaseIn),
        );
        let comes_and_goes = [
            Part::Window,
            Part::Menu,
            Part::Notice,
            Part::Tooltip,
            Part::Panel,
            Part::Notification,
            Part::Switcher,
            Part::Question,
            Part::Password,
            Part::LockDialog,
            Part::About,
            Part::Moving,
            // A surface of its own over the launcher (ADR 123).
            Part::LauncherModes,
            // What slides over a window's content, folded (DESIGN.md).
            Part::Sidebar,
        ];
        let closing = States::NONE.with(State::Closing);
        let theme = Theme::default();
        // The launcher a little slower in and out, from and to a little
        // smaller, as ADR 109's look has it.
        let launcher = |states| theme.style(Part::Launcher, states);
        assert_eq!(launcher(States::NONE).transition, at(220, Easing::EaseOut));
        assert_eq!(launcher(closing).transition, at(140, Easing::EaseIn));
        let small = Presence {
            opacity: 0,
            scale: 960,
        };
        assert_eq!(launcher(closing).presence, small);
        assert_eq!(theme.starting(Part::Launcher), small);
        for part in Part::ALL.into_iter().filter(|part| *part != Part::Launcher) {
            let style = |states| theme.style(part, states).transition;
            // What is chosen of what is typed is drawn as it is chosen, and
            // what a field says while nothing is typed as it is emptied, as
            // CSS draws them, and `*` does not reach either.
            let pseudo = part.path().last().and_then(|node| node.pseudo);
            let chosen = matches!(pseudo, Some("selection" | "placeholder"));
            if chosen {
                assert_eq!(style(States::NONE), Transition::NONE, "{part:?}");
            } else if comes_and_goes.contains(&part) {
                assert_eq!(style(States::NONE), coming, "{part:?}");
                assert_eq!(style(closing), going, "{part:?}");
            } else {
                assert_eq!(style(States::NONE), gentle, "{part:?}");
                assert_eq!(style(HOVERED), gentle, "{part:?}");
                assert_eq!(style(closing), gentle, "{part:?}");
            }
        }
        let still = Theme::parse("*, *::backdrop { transition: none; }").unwrap();
        for part in Part::ALL {
            assert_eq!(still.style(part, FOCUSED).transition, Transition::NONE);
            assert_eq!(still.style(part, closing).transition, Transition::NONE);
        }
    }

    #[test]
    fn the_empty_launcher_is_a_bar_rounded_whole_about_its_field() {
        // Its ends half circles, the field's within them too, the two
        // curves as far apart as the launcher's border and padding.
        let theme = Theme::default();
        let launcher = theme.style(Part::Launcher, States::NONE);
        let field = theme.style(Part::LauncherInput, States::NONE);
        let edge = launcher.inset().top;
        assert_eq!(edge, launcher.inset().bottom);
        assert_eq!(2 * launcher.radius, field.height + 2 * edge);
        assert_eq!(field.radius, field.height / 2);
        assert_eq!(launcher.radius, field.radius + edge);
        // Its rows as tall as its field and as round, so that every curve
        // in it runs evenly about the next; its top hit larger, for an icon
        // of 48 (ADR 123), and as round for its height.
        let row = theme.style(Part::LauncherItem, States::NONE);
        assert_eq!((row.height, row.radius), (field.height, field.radius));
        let top = theme.style(Part::LauncherTop, States::NONE);
        assert_eq!((top.height, top.radius), (64, 32));
        assert_eq!(top.height - top.inset().down(), 48, "room for its icon");
        // Each mode's glass over it is exactly its button (ADR 123, the
        // addendum of 2 December 2026): nothing round the button, the same
        // curve, so that its fill under the pointer or as the mode shown
        // fills the whole glass.
        let modes = theme.style(Part::LauncherModes, States::NONE);
        let mode = theme.style(Part::LauncherMode, States::NONE);
        assert_eq!(modes.inset(), Edges::default(), "nothing round it");
        assert_eq!(modes.radius, mode.radius);
        // The ring round the one the keyboard is on is inside its edge, 2
        // wide, as the lit row's is, there being nothing outside a surface
        // to draw on; and what is in it does not move for it.
        for states in [FOCUSED, FOCUSED.with(State::Active)] {
            let ring = theme.style(Part::LauncherMode, states);
            assert_eq!(ring.outline.width, 0, "{states:?}");
            assert_eq!(ring.border.top.width, 2, "{states:?}");
            assert_eq!(ring.inset(), mode.inset(), "{states:?}");
        }
    }

    #[test]
    fn a_change_that_is_not_understood_is_an_error() {
        let message = problem("window > titlebar > tab { transition: background 150ms; }");
        assert!(
            message.contains("`background` is not part of a transition"),
            "{message}"
        );
        let message = problem("window > titlebar > tab { transition: 11s; }");
        assert!(message.contains("`11s` is not a time"), "{message}");
        let message = problem("window > titlebar > tab { transition-duration: soon; }");
        assert!(message.contains("`soon` is not a time"), "{message}");
        let message = problem("window > titlebar > tab { transition-timing-function: bouncy; }");
        assert!(
            message.contains("`bouncy` is not a way for colours to change"),
            "{message}"
        );
        let message = problem("window > titlebar > tab { transition: 1s 2s 3s; }");
        assert!(message.contains("`3s` is one time too many"), "{message}");
        let message = problem("window > titlebar > tab { transition-delay: 11s; }");
        assert!(message.contains("`11s` is not a time"), "{message}");
        for curve in [
            "cubic-bezier(1.5, 0, 0, 1)",
            "cubic-bezier(0, 0, -0.5, 1)",
            "cubic-bezier(0, 0, 1)",
            "cubic-bezier(0, a, 1, 1)",
            "cubic-bezier(0, 0, 1, 11)",
            "cubic-bezier(0, 0, 1, 1",
        ] {
            let message = problem(&format!(
                "window > titlebar > tab {{ transition-timing-function: {curve}; }}"
            ));
            assert!(
                message.contains("not a way for colours to change")
                    && message.contains("cubic-bezier("),
                "{curve}: {message}"
            );
        }
    }

    #[test]
    fn the_built_in_stylesheet_is_sound() {
        let sheet = Sheet::parse(BUILT_IN).unwrap();
        assert!(build(&sheet, &Sheet::default()).is_ok());
        // In either scheme, with any accent.
        for scheme in [Scheme::Dark, Scheme::Light] {
            for (_, accent) in ACCENTS {
                let laid = format!("{BUILT_IN}{}", scheme::sheet(scheme, accent));
                let sheet = Sheet::parse(&laid).unwrap();
                assert!(build(&sheet, &Sheet::default()).is_ok());
            }
        }
        assert_eq!(Theme::parse("").unwrap(), Theme::default());
        assert_eq!(
            Theme::parse("/* nothing of my own */").unwrap(),
            Theme::default()
        );
    }

    #[test]
    fn the_button_that_goes_on_answers_the_pointer_in_every_accent() {
        // Filled with the accent, it is filled otherwise under the pointer
        // (finding 1 of the review of 1 December 2026), in both schemes and
        // every accent; what is written on it read all the same, as the
        // test of contrast holds every state to.
        let going_on = States::NONE.with(State::Active);
        let pointed = going_on.with(State::Hovered);
        for scheme in [Scheme::Dark, Scheme::Light] {
            for (name, accent) in ACCENTS {
                let theme = Theme::parse_in("", scheme, accent).unwrap();
                let button = |states| theme.style(Part::QuestionButton, states).background;
                assert_ne!(button(pointed), button(going_on), "{scheme:?} {name}");
            }
        }
    }

    #[test]
    fn a_cards_buttons_are_drawn_pressed_while_held() {
        let held = States::NONE.with(State::Pressed);
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::parse_in("", scheme, Accent::default()).unwrap();
            for part in [Part::AboutButton, Part::AboutClose] {
                let ground = |states| theme.style(part, states).background;
                assert_ne!(ground(held), ground(States::NONE), "{scheme:?} {part:?}");
            }
        }
    }

    #[test]
    fn a_tables_rows_and_headings_say_each_state_and_the_keyboards_by_a_ring() {
        let theme = Theme::default();
        let row = |states| theme.style(Part::TableRow, states);
        let heading = |states| theme.style(Part::TableHeader, states);
        let ground = theme.style(Part::Table, States::NONE).background;
        assert_eq!(ground, CLEAR, "on its window's glass (ADR 138)");
        // A row as tall as a control is (DESIGN.md), raised under the
        // pointer.
        assert_eq!(row(States::NONE).height, 32);
        assert_eq!(row(HOVERED).background, SURFACE_RAISED);
        // Chosen: the accent's tint, laid on the surface and solid, as its
        // edge is seen at 3 to 1 on nothing seen through (ADR 138), and an
        // edge that is no colour alone, which turns the accent where the
        // keyboard is on it (ADR 123).
        let chosen = row(ACTIVE);
        let tint = Color::rgba(0x22, 0xd3, 0xee, 31);
        assert_eq!(chosen.background, over(tint, SURFACE), "12% of the accent");
        assert_eq!(chosen.border.top, line(BORDER_STRONG, 2));
        let keyed = row(ACTIVE.with(State::Focused));
        assert_eq!(keyed.border.top, line(ACCENT, 2));
        assert_eq!(keyed.background, chosen.background);
        // Its edge is inside it, so that the row beside it is not covered.
        assert_eq!(keyed.outline.width, 0);
        // Ended: its words dim.
        let ended = States::NONE.with(State::Disabled);
        assert_eq!(row(ended).color, TEXT_DIM);
        assert_eq!(row(States::NONE).color, TEXT);
        // A heading is dim, but the one sorted by; raised under the pointer;
        // and ringed inside its edge where the keyboard is on it.
        assert_eq!(heading(States::NONE).color, TEXT_DIM);
        assert_eq!(heading(ACTIVE).color, TEXT);
        assert_eq!(heading(HOVERED).background, SURFACE_RAISED);
        assert_eq!(heading(FOCUSED).border.top, line(ACCENT, 2));
        assert_eq!(heading(States::NONE).height, 28);
        // Its padding is the room either side of every cell in its column,
        // kept the same where the ring takes the place of the hairline.
        let (plain, ringed) = (heading(States::NONE).inset(), heading(FOCUSED).inset());
        assert_eq!((plain.left, plain.right), (ringed.left, ringed.right));
        // The bar that says where in the rows one is, as a card's is.
        let bar = theme.style(Part::TableScrollbar, States::NONE);
        let cards = theme.style(Part::AboutScrollbar, States::NONE);
        assert_eq!(
            (bar.min_width, bar.background, bar.radius),
            (cards.min_width, cards.background, cards.radius)
        );
    }

    #[test]
    fn a_chart_is_on_its_tiles_ground_with_light_axes_and_rings_for_the_keyboard() {
        let theme = Theme::default();
        let style = |part, states| theme.style(part, states);
        let chart = style(Part::Chart, States::NONE);
        let tile = style(Part::TasksTile, States::NONE).background;
        assert_eq!(chart.background, tile, "solid, as the tile it is in");
        // Ringed inside its edge in the accent where the keyboard is on it
        // (ADR 123), its padding giving way to the ring so that nothing in
        // it moves.
        let ringed = style(Part::Chart, FOCUSED);
        assert_eq!(ringed.border.top, line(ACCENT, 2));
        assert_eq!(chart.border.top.width, 0);
        assert_eq!(chart.inset(), ringed.inset());
        // Its axes light hairlines at the left and the foot, and what is
        // written along them dim and small, as a caption is (DESIGN.md).
        let axis = style(Part::ChartAxis, States::NONE);
        assert_eq!(axis.border.left, line(BORDER, 1));
        assert_eq!(axis.border.bottom, line(BORDER, 1));
        assert_eq!((axis.border.top.width, axis.border.right.width), (0, 0));
        assert_eq!(axis.color, TEXT_DIM);
        assert_eq!(theme.font(Part::ChartAxis, States::NONE).size.get(), 9);
        // Its lines in the accent, as the mocks have them, over its tint.
        let lines = style(Part::ChartLine, States::NONE);
        assert_eq!(lines.color, ACCENT);
        assert_eq!(lines.background.alpha, 31, "12% of the accent");
        assert_eq!(style(Part::ChartCrosshair, States::NONE).color, TEXT_DIM);
        // What is said of the reading pointed at, in a box raised from the
        // ground and edged, as a row under the pointer is.
        let readout = style(Part::ChartReadout, States::NONE);
        assert_eq!(readout.background, SURFACE_RAISED);
        assert_eq!(readout.color, TEXT);
        assert_eq!(readout.border.top, line(BORDER, 1));
    }

    #[test]
    fn a_chip_is_a_pill_the_one_chosen_filled_and_heavier_and_the_keyboards_ringed() {
        let theme = Theme::default();
        let chip = |states| theme.style(Part::Chip, states);
        // A pill as tall as a control, round at its ends, edged as what
        // takes input is, on nothing of its own.
        let plain = chip(States::NONE);
        assert_eq!(plain.height, 32);
        assert_eq!(plain.radius, 16);
        assert_eq!(plain.border.top, line(BORDER_STRONG, 1));
        assert_eq!(plain.background.alpha, 0);
        assert_eq!(plain.color, TEXT);
        // A step darker under the pointer, as the task manager's buttons
        // beside it are.
        assert_eq!(chip(HOVERED).background, SURFACE_DIM);
        // Chosen: filled with the accent, written on it, and heavier, so
        // that it is told by more than its colour; under the pointer too.
        for states in [ACTIVE, ACTIVE.with(State::Hovered)] {
            let chosen = chip(states);
            assert_eq!(chosen.background, ACCENT, "{states:?}");
            assert_eq!(chosen.color, ON_ACCENT, "{states:?}");
        }
        let weight = |states| theme.font(Part::Chip, states).weight;
        assert!(weight(ACTIVE) > weight(States::NONE));
        // The keyboard's ring, 2 out from it, as anything's (DESIGN.md),
        // which moves nothing in it.
        let keyed = chip(FOCUSED);
        assert_eq!(keyed.outline, line(ACCENT, 2));
        assert_eq!(keyed.outline_offset, 2);
        assert_eq!(keyed.inset(), plain.inset());
    }

    #[test]
    fn the_task_managers_window_has_a_quiet_search_buttons_as_chips_tiles_and_a_foot() {
        let theme = Theme::default();
        let style = |part, states| theme.style(part, states);
        // The same room at every side of what is in it, on no ground of its
        // own: its titlebar's glass is under it (ADR 138).
        let window = style(Part::Tasks, States::NONE);
        assert_eq!(window.background, CLEAR);
        assert_eq!(window.padding, Edges::all(16));
        // The search: as tall as a control, across the content's width
        // (ADR 138, 8 December 2026), edged as what takes input is, on
        // nothing of its own and ringed only with the keyboard, what it
        // says while empty dim.
        let input = style(Part::TasksInput, States::NONE);
        assert_eq!(input.height, 32);
        assert_eq!(input.max_width, 0, "no limit");
        assert_eq!(input.border.top, line(BORDER_STRONG, 1));
        assert_eq!(input.background.alpha, 0);
        assert_eq!(input.outline.width, 0, "no ring at rest");
        // Raised under the pointer, as a field is (DESIGN.md).
        let pointed = style(Part::TasksInput, HOVERED);
        assert_eq!(pointed.background, SURFACE_RAISED);
        let keyed = style(Part::TasksInput, FOCUSED);
        assert_eq!(keyed.outline, line(ACCENT, 2));
        assert_eq!(keyed.outline_offset, 2);
        assert_eq!(keyed.inset(), input.inset(), "nothing in it moves");
        let placeholder = style(Part::TasksPlaceholder, States::NONE);
        assert_eq!(placeholder.color, TEXT_DIM);
        // Its buttons: pills as the chips beside them are, Hold on filled
        // and heavier as the chip chosen is, and dim while of no use.
        let button = |states| style(Part::TasksButton, states);
        let chip = style(Part::Chip, States::NONE);
        let plain = button(States::NONE);
        assert_eq!(
            (plain.height, plain.radius, plain.border.top, plain.padding),
            (chip.height, chip.radius, chip.border.top, chip.padding)
        );
        assert_eq!(button(HOVERED).background, SURFACE_DIM);
        let on = button(ACTIVE);
        assert_eq!((on.background, on.color), (ACCENT, ON_ACCENT));
        let weight = |states| theme.font(Part::TasksButton, states).weight;
        assert!(weight(ACTIVE) > weight(States::NONE));
        assert_eq!(button(FOCUSED).outline, line(ACCENT, 2));
        let idle = States::NONE.with(State::Disabled);
        assert_eq!(button(idle).color, TEXT_DIM);
        let idle = button(idle.with(State::Hovered));
        assert_eq!(idle.background.alpha, 0, "nothing picked out");
        // A tile: a step darker than the window, rounded as a menu is,
        // with a hairline; what it is of small and dim, its figure large,
        // heavy and monospaced.
        let tile = style(Part::TasksTile, States::NONE);
        assert_eq!(tile.background, SURFACE_DIM);
        assert_eq!(tile.radius, 10);
        assert!(tile.border.top.width > 0);
        assert_eq!(tile.color, TEXT_DIM);
        let figure = theme.font(Part::TasksFigure, States::NONE);
        assert!(figure.size.get() > theme.font(Part::TasksTile, States::NONE).size.get());
        assert_eq!(style(Part::TasksFigure, States::NONE).color, TEXT);
        // A graph's tile titled at the size of the rest, heavier, in the
        // text's colour, so that it is read with its figure.
        let heading = theme.font(Part::TasksHeading, States::NONE);
        assert_eq!(heading.size.get(), Font::default().size.get());
        assert!(heading.weight > 400);
        assert_eq!(style(Part::TasksHeading, States::NONE).color, TEXT);
        assert_eq!(tile.border.top, line(BORDER, 1), "the design's hairline");
        // The foot: a hairline over it, as tall as a control and its room,
        // its hint dim.
        let foot = style(Part::TasksFooter, States::NONE);
        assert_eq!(foot.border.top, line(BORDER, 1));
        assert_eq!(foot.border.bottom.width, 0);
        assert_eq!(foot.height, 32 + foot.padding.top + foot.padding.bottom);
        assert_eq!(foot.color, TEXT_DIM);
    }

    #[test]
    fn a_picture_the_welcome_card_offers_answers_each_state_and_fits_its_picture() {
        let theme = Theme::default();
        let picture = |states| theme.style(Part::WelcomeThumbnail, states);
        let rest = picture(States::NONE);
        for state in [State::Hovered, State::Pressed] {
            let other = picture(States::NONE.with(state)).background;
            assert_ne!(other, rest.background, "{state:?}");
        }
        // The one in use on the accent's tint, the one the keyboard is on
        // with a ring of the accent alone, as the cards' are (finding 6 of
        // the review of the three cards).
        let accent = theme.style(Part::AboutList, FOCUSED).outline.color;
        let in_use = picture(States::NONE.with(State::Active));
        assert_ne!(in_use.border.top.color, accent);
        assert_ne!(in_use.background, rest.background);
        assert_eq!(picture(FOCUSED).outline.color, accent);
        // Rounded no more than its padding, so that the square picture in it
        // keeps inside its corners and its ring (finding 4 of the review of
        // 1 December 2026).
        let (radius, padding) = (rest.radius, rest.inset().top);
        assert!(radius <= padding, "{radius} {padding}");
    }

    #[test]
    fn a_row_of_a_card_the_keyboard_is_on_is_ringed_in_the_accent() {
        let theme = Theme::default();
        let row = |states| theme.style(Part::AboutItem, states);
        assert_eq!(row(States::NONE).outline.width, 0);
        let ringed = row(FOCUSED).outline;
        assert_eq!(ringed.width, 2);
        assert_eq!(
            ringed.color,
            theme.style(Part::AboutList, FOCUSED).outline.color
        );
        assert_eq!(
            row(FOCUSED).border,
            row(States::NONE).border,
            "its hairline kept"
        );
    }

    #[test]
    fn the_bar_of_a_list_answers_the_pointer_and_is_seen_as_a_control_is() {
        let pointed = States::NONE.with(State::Hovered);
        let held = States::NONE.with(State::Pressed);
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::parse_in("", scheme, Accent::default()).unwrap();
            let bar = |states| theme.style(Part::AboutScrollbar, states).background;
            // Lighter under the pointer, and again while held.
            assert_ne!(bar(pointed), bar(States::NONE), "{scheme:?}");
            assert_ne!(bar(held), bar(pointed), "{scheme:?}");
            // In every state seen at 3 to 1 on the card and on the box set
            // into it, over an ordinary ground and the worst (WCAG 1.4.11).
            let worst = if theme.dark() {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgb(0, 0, 0)
            };
            let boxed = theme.style(Part::AboutBox, States::NONE).background;
            for behind in [ORDINARY, worst] {
                let card = ground_of(&theme, Part::About, States::NONE, behind);
                for under in [card, over(boxed, card)] {
                    for states in [States::NONE, pointed, held] {
                        let ratio = over(bar(states), under).contrast(under);
                        assert!(ratio >= 3.0, "{scheme:?} {states:?}: {ratio:.2} to 1");
                    }
                }
            }
        }
        // A theme may say how it looks held.
        let held_red = "dialog.about > list > scrollbar:active { background: #ff0000; }";
        let theme = Theme::parse(held_red).unwrap();
        let red = theme.style(Part::AboutScrollbar, held).background;
        assert_eq!(red, Color::rgb(255, 0, 0));
    }

    #[test]
    fn the_built_in_theme_meets_the_contrast_the_design_language_asks() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            for (name, accent) in ACCENTS {
                let theme = Theme::parse_in("", scheme, accent).unwrap();
                meets_contrast(&theme, &format!("{scheme:?} with {name}"));
            }
            // And with accents of one's own that are seen: a middling grey,
            // on which neither of the scheme's two is read at 4.5, and the
            // brand's yellow, the one where it is seen (finding 2 of the
            // review of 26 November 2026).
            let grey = Accent::Own(Color::rgb(0x77, 0x77, 0x77));
            let yellow = Accent::Own(Color::rgb(0xfd, 0xe0, 0x47));
            for accent in [grey, yellow] {
                let Ok(accent) = accent.seen_in(scheme) else {
                    continue;
                };
                let theme = Theme::parse_in("", scheme, accent).unwrap();
                meets_contrast(&theme, &format!("{scheme:?} with {accent:?}"));
            }
        }
    }

    #[test]
    fn what_an_accent_must_be_seen_against_is_what_the_theme_draws_it_on() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::built_in(scheme, Accent::default());
            let worst = if theme.dark() {
                Color::rgb(255, 255, 255)
            } else {
                Color::rgb(0, 0, 0)
            };
            let style = |part| theme.style(part, States::NONE).background;
            let drawn_on = [
                style(Part::Desktop),
                style(Part::Question),
                over(style(Part::Menu), worst),
            ];
            assert_eq!(scheme::grounds(scheme), drawn_on, "{scheme:?}");
        }
    }

    /// Whether a part writes something to be read, and what it is drawn
    /// in: said of every part, so that one cannot be added without saying
    /// (finding 15 of the review of 26 November 2026).
    #[derive(Debug, Clone, Copy)]
    enum Written {
        /// It writes nothing to be read, and is drawn in what it says, if
        /// anything: others may be in it.
        Nothing(Option<Part>),
        /// Its text, on its own background over that of what it is in, if
        /// anything, and that over whatever is behind.
        In(Option<Part>),
        /// A mark rather than words, as a sign is, which is seen at 3 to 1
        /// (WCAG 1.4.11), in what it says, as text is.
        Mark(Option<Part>),
        /// A bar that says how full something is, in what it says: its
        /// whole marked by its edge, seen at 3 to 1 on that, and how full
        /// in its colour, seen at 3 to 1 on its own background (finding
        /// 11 of the review of 26 November 2026).
        Bar(Option<Part>),
    }

    /// What each part writes, and what it is in.
    #[expect(clippy::too_many_lines, reason = "a table, an arm for each part")]
    const fn written_in(part: Part) -> Written {
        match part {
            Part::Desktop
            | Part::Window
            | Part::TileLine
            | Part::WindowControls
            | Part::ButtonClose
            | Part::ButtonMaximize
            | Part::ButtonMinimize
            | Part::MenuSeparator
            | Part::MenuShade
            | Part::MenuScrollbar
            | Part::Capture
            | Part::CaptureBorder
            | Part::Popover
            | Part::LauncherBackdrop
            | Part::SwitcherItem
            | Part::SwitcherWindow
            | Part::SwitcherBackdrop
            | Part::OverviewWindow
            | Part::OverviewWorkspace
            | Part::OverviewAdd
            | Part::OverviewClose
            | Part::OverviewBackdrop
            | Part::Picker
            | Part::Sealed
            | Part::Lock
            | Part::Switcher
            // A chart writes nothing itself; its ring is seen at 3 to 1, as
            // `meets_contrast` asks of it.
            | Part::Chart => Written::Nothing(None),
            Part::AboutList
            | Part::WelcomeThumbnail
            | Part::AboutShade
            | Part::AboutScrollbar
            | Part::AboutItem
            | Part::AboutBox => {
                Written::Nothing(Some(Part::About))
            }
            Part::LauncherModes => Written::Nothing(Some(Part::Launcher)),
            // A faint dot, which sets apart and says nothing.
            Part::LauncherLegendSeparator => Written::Nothing(Some(Part::LauncherLegend)),
            Part::Titlebar
            | Part::Menu
            | Part::Notice
            | Part::Tooltip
            | Part::Panel
            | Part::Launcher
            | Part::Notification
            | Part::Question
            | Part::Password
            | Part::About
            | Part::Moving
            | Part::Offer
            | Part::OverviewTitle => Written::In(None),
            // A tab on its titlebar; and an application's window of
            // omorfos's own stands on its titlebar's glass, the two one
            // sheet, with the keyboard or without (ADR 138): what has just
            // happened on the task manager's ground, over that glass.
            Part::Tab | Part::Tasks => Written::In(Some(Part::Titlebar)),
            // A menu's rows on it, and its heading, as a program's own menu
            // has one.
            Part::MenuItem | Part::MenuHeading => Written::In(Some(Part::Menu)),
            Part::MenuSign => Written::Mark(Some(Part::MenuItem)),
            Part::MenuKeys => Written::In(Some(Part::MenuItem)),
            Part::NoticeHeading => Written::In(Some(Part::Notice)),
            Part::Workspace | Part::Task | Part::Clock => Written::In(Some(Part::Panel)),
            Part::PopoverItem | Part::PopoverDay | Part::PopoverDayOutside => {
                Written::In(Some(Part::Popover))
            }
            Part::LauncherInput
            | Part::LauncherItem
            | Part::LauncherTop
            | Part::LauncherTile
            | Part::LauncherHeading
            | Part::LauncherLegend
            // On the welcome card, which is drawn as the launcher is.
            | Part::WelcomeHeading => Written::In(Some(Part::Launcher)),
            Part::LauncherDescription | Part::LauncherItemKey => {
                Written::In(Some(Part::LauncherItem))
            }
            Part::LauncherMode => Written::In(Some(Part::LauncherModes)),
            Part::LauncherModeKey => Written::In(Some(Part::LauncherMode)),
            Part::LauncherLegendKey | Part::LauncherLegendCount => {
                Written::In(Some(Part::LauncherLegend))
            }
            // What is chosen of what is typed, on its own ground.
            Part::LauncherInputKey | Part::LauncherSelection => {
                Written::In(Some(Part::LauncherInput))
            }
            Part::PasswordDetail | Part::PasswordButton | Part::PasswordInput => {
                Written::In(Some(Part::Password))
            }
            Part::PasswordSelection => Written::In(Some(Part::PasswordInput)),
            // What the lock screen asks is written on the lock's ground, its
            // box only round one with no picture of their own.
            Part::LockDialog | Part::LockButton | Part::LockInput | Part::LockClock => {
                Written::In(Some(Part::Lock))
            }
            Part::LockSelection => Written::In(Some(Part::LockInput)),
            Part::NotificationTitle | Part::NotificationBody | Part::NotificationButton => {
                Written::In(Some(Part::Notification))
            }
            Part::NotificationLevel => Written::Bar(Some(Part::Notification)),
            Part::QuestionDetail | Part::QuestionButton => Written::In(Some(Part::Question)),
            Part::SwitcherTitle => Written::In(Some(Part::Switcher)),
            Part::AboutHeading
            | Part::AboutSection
            | Part::AboutDetail
            | Part::AboutButton
            | Part::AboutKey
            | Part::AboutValue
            | Part::AboutVersion
            | Part::AboutLegend
            // The welcome card is drawn as "About" is (ADR 126).
            | Part::WelcomeButton => Written::In(Some(Part::About)),
            Part::AboutLegendKey => Written::In(Some(Part::AboutLegend)),
            // Its cross, seen on its bead.
            Part::AboutClose => Written::Mark(Some(Part::About)),
            Part::MovingDetail | Part::MovingKey => Written::In(Some(Part::Moving)),
            // The headings and the rows of a table on theirs over its; and a
            // chip on a table's, which is the window's.
            Part::TableHeader | Part::TableRow | Part::Chip => Written::In(Some(Part::Table)),
            // Its bar, seen at 3 to 1, as `meets_contrast` asks of it; and
            // its shade, a glow of a faint colour that says there is more,
            // as a card's does.
            Part::TableScrollbar | Part::TableShade => Written::Nothing(Some(Part::Table)),
            // What is written along its axes, and what is said of a
            // reading, on their grounds over its.
            Part::ChartAxis | Part::ChartReadout => Written::In(Some(Part::Chart)),
            // Its lines, over what is under the first, and the line at the
            // moment pointed at; each over its ground alone too, as
            // `meets_contrast` asks of them.
            Part::ChartLine | Part::ChartCrosshair => Written::Mark(Some(Part::Chart)),
            // The task manager's search, its buttons, its tiles and its foot
            // on its ground; what the search says and what is chosen in it
            // on the search's; and a tile's figure on the tile.
            // A sidebar too, on the window's ground, which is the task
            // manager's for now; and "Nothing matches" on a table's, over
            // the window's.
            Part::Table
            | Part::TasksInput
            | Part::TasksButton
            | Part::TasksTile
            | Part::TasksFooter
            | Part::Sidebar => Written::In(Some(Part::Tasks)),
            Part::TasksPlaceholder | Part::TasksSelection => Written::In(Some(Part::TasksInput)),
            Part::TasksFigure | Part::TasksHeading => Written::In(Some(Part::TasksTile)),
            // A sidebar's entries on it.
            Part::SidebarItem => Written::In(Some(Part::Sidebar)),
        }
    }

    /// What `part` in `states` is drawn on, over `behind`: its background
    /// over that of what it is in, and so on down.
    fn ground_of(theme: &Theme, part: Part, states: States, behind: Color) -> Color {
        let own = theme.style(part, states).background;
        let under = match written_in(part) {
            Written::In(Some(within))
            | Written::Mark(Some(within))
            | Written::Bar(Some(within))
            | Written::Nothing(Some(within)) => ground_of(theme, within, states, behind),
            Written::In(None)
            | Written::Mark(None)
            | Written::Bar(None)
            | Written::Nothing(None) => behind,
        };
        over(own, under)
    }

    /// Every combination of the states a part can be drawn in, but
    /// `:closing`, which is on its way out: from `State::ALL`, so that a
    /// state added is walked too.
    fn every_states() -> impl Iterator<Item = States> {
        let plain: Vec<State> = State::ALL
            .into_iter()
            .filter(|state| *state != State::Closing)
            .collect();
        let count = 1_u32 << plain.len();
        (0..count).map(move |bits| {
            let on = plain
                .iter()
                .enumerate()
                .filter(move |(bit, _)| bits & (1 << bit) != 0);
            on.fold(States::NONE, |all, (_, state)| all.with(*state))
        })
    }

    /// Asserts that what every part writes, in every state, is read at 4.5
    /// to 1 over an ordinary ground behind it and over the worst, and
    /// what it marks seen at 3 to 1 over either: walking `Part::ALL`, so
    /// that no part is left out (finding 15).
    fn every_part_is_read(theme: &Theme, which: &str, worst: Color) {
        for part in Part::ALL {
            let (read, seen) = match written_in(part) {
                Written::Nothing(_) => continue,
                Written::In(_) => (4.5, 4.5),
                Written::Mark(_) => (3.0, 3.0),
                Written::Bar(within) => {
                    bar_is_seen(theme, which, part, within, worst);
                    (3.0, 3.0)
                }
            };
            for states in every_states() {
                let text = theme.style(part, states).color;
                let ordinary = text.contrast(ground_of(theme, part, states, ORDINARY));
                let at_worst = text.contrast(ground_of(theme, part, states, worst));
                let name = part.selector();
                assert!(
                    ordinary >= read,
                    "{which}: {name} in {states:?}: {ordinary:.2} to 1"
                );
                assert!(
                    at_worst >= seen,
                    "{which}: {name} in {states:?} at worst: {at_worst:.2} to 1"
                );
            }
        }
        // What "About" lists in its box, on the box's ground over the card
        // (ADR 123).
        let boxed = theme.style(Part::AboutBox, States::NONE).background;
        for part in [Part::About, Part::AboutDetail, Part::AboutSection] {
            let text = theme.style(part, States::NONE).color;
            for behind in [ORDINARY, worst] {
                let card = ground_of(theme, Part::About, States::NONE, behind);
                let ratio = text.contrast(over(boxed, card));
                let name = part.selector();
                assert!(ratio >= 4.5, "{which}: {name} in the box: {ratio:.2} to 1");
            }
        }
        // Errors (`--danger`) and Caps Lock (`--warning`) under the field of
        // the password prompt, on the prompt's ground (ADR 119, #180).
        let box_ground = ground_of(theme, Part::Password, States::NONE, worst);
        for (name, ink) in [("--danger", theme.danger()), ("--warning", theme.warning())] {
            let ratio = ink.contrast(box_ground);
            assert!(
                ratio >= 4.5,
                "{which}: {name} on dialog.password: {ratio:.2} to 1"
            );
        }
    }

    /// Asserts that the whole of a bar that says how full something is,
    /// its edge, is seen at 3 to 1 on what the bar is in, over an ordinary
    /// ground and over the worst, in every state: where it ends, and so
    /// how full it is, is not to be guessed. That how full it is is seen on
    /// the bar's own background is asserted as a mark's colour is.
    fn bar_is_seen(theme: &Theme, which: &str, part: Part, within: Option<Part>, worst: Color) {
        for states in every_states() {
            let edge = theme.style(part, states).border.top;
            let name = part.selector();
            assert!(edge.width > 0, "{which}: {name} in {states:?} has no edge");
            for behind in [ORDINARY, worst] {
                let under =
                    within.map_or(behind, |within| ground_of(theme, within, states, behind));
                let ratio = over(edge.color, under).contrast(under);
                assert!(
                    ratio >= 3.0,
                    "{which}: the edge of {name} in {states:?}: {ratio:.2} to 1"
                );
            }
        }
    }

    /// What `top` comes to over `under`, which is solid.
    fn over(top: Color, under: Color) -> Color {
        let share = u32::from(top.alpha);
        let mix = |top: u8, under: u8| {
            let mixed = (u32::from(top) * share + u32::from(under) * (255 - share)) / 255;
            u8::try_from(mixed).unwrap()
        };
        Color::rgb(
            mix(top.red, under.red),
            mix(top.green, under.green),
            mix(top.blue, under.blue),
        )
    }

    /// What says a state without words, on glass over `worst`, the worst
    /// that can be behind it: what it is, its colour, and what it is seen
    /// on.
    fn marks_on_glass(theme: &Theme, worst: Color) -> [(&'static str, Color, Color); 10] {
        let style = |part, states| theme.style(part, states);
        let on_glass = |part, states| over(style(part, states).background, worst);
        [
            (
                "the tab shown, without focus",
                style(Part::Tab, ACTIVE).border.bottom.color,
                on_glass(Part::Titlebar, States::NONE),
            ),
            (
                "the launcher's top hit",
                style(Part::LauncherTop, States::NONE).border.top.color,
                on_glass(Part::Launcher, States::NONE),
            ),
            // The ring of the row lit, against the glass beside it and its
            // own tint inside it (ADR 123), in the list and the grid.
            (
                "the launcher's lit row, on the glass",
                style(Part::LauncherItem, ACTIVE).border.top.color,
                on_glass(Part::Launcher, States::NONE),
            ),
            (
                "the launcher's lit row, on its tint",
                style(Part::LauncherItem, ACTIVE).border.top.color,
                over(
                    style(Part::LauncherItem, ACTIVE).background,
                    on_glass(Part::Launcher, States::NONE),
                ),
            ),
            (
                "the launcher's lit tile, on its tint",
                style(Part::LauncherTile, ACTIVE).border.top.color,
                over(
                    style(Part::LauncherTile, ACTIVE).background,
                    on_glass(Part::Launcher, States::NONE),
                ),
            ),
            (
                "a notification the keyboard is on",
                style(Part::Notification, FOCUSED).border.top.color,
                on_glass(Part::Notification, FOCUSED),
            ),
            (
                "a critical notification",
                style(Part::Notification, URGENT).border.top.color,
                on_glass(Part::Notification, URGENT),
            ),
            // The ring round the mode the keyboard is on, inside its glass,
            // and on the fill of the mode shown (ADR 123).
            (
                "the ring of the mode the keyboard is on",
                style(Part::LauncherMode, FOCUSED).border.top.color,
                over(
                    style(Part::LauncherMode, FOCUSED).background,
                    on_glass(Part::LauncherModes, States::NONE),
                ),
            ),
            (
                "the ring of the mode shown, the keyboard on it",
                style(Part::LauncherMode, FOCUSED.with(State::Active))
                    .border
                    .top
                    .color,
                over(
                    style(Part::LauncherMode, FOCUSED.with(State::Active)).background,
                    on_glass(Part::LauncherModes, States::NONE),
                ),
            ),
            // The bead that closes a card, on the card's glass (ADR 123).
            (
                "the button that closes a card",
                style(Part::AboutClose, States::NONE).background,
                on_glass(Part::About, States::NONE),
            ),
        ]
    }

    /// Asserts that each text of `theme` is at least 4.5 to 1 against what
    /// it is written on, each sign 3 to 1, and each edge that says a state
    /// 3 to 1.
    fn meets_contrast(theme: &Theme, which: &str) {
        let style = |part, states| theme.style(part, states);
        let hovered = States::NONE.with(State::Hovered);
        // What is written on glass is read at 4.5 to 1 over an ordinary
        // ground behind it, and over the worst that can be there, a white
        // window in the dark scheme and a black one in the light: since
        // 28 November 2026, by the glass a step thicker and dim text a
        // step brighter, where ADR 97 had 3 to 1 there, as rare (finding 1
        // of the review of 26 November).
        let worst = if theme.dark() {
            Color::rgb(255, 255, 255)
        } else {
            Color::rgb(0, 0, 0)
        };
        every_part_is_read(theme, which, worst);
        let surface = style(Part::Menu, States::NONE).background;
        let raised = style(Part::MenuItem, hovered).background;
        let background = style(Part::Desktop, States::NONE).background;
        // The edge of what takes input, and what says a state without
        // words, against what it is drawn on.
        let edges = [
            (
                style(Part::PasswordInput, States::NONE).border.top.color,
                surface,
            ),
            (
                style(Part::Tab, FOCUSED.with(State::Active))
                    .border
                    .bottom
                    .color,
                surface,
            ),
            (style(Part::Task, ACTIVE).border.bottom.color, raised),
            (
                style(Part::Picker, States::NONE).border.top.color,
                background,
            ),
            (
                style(Part::QuestionButton, FOCUSED).outline.color,
                style(Part::Question, States::NONE).background,
            ),
            // A sign that is on, in the accent, on what is behind it.
            (
                style(Part::MenuSign, ACTIVE).color,
                over(style(Part::MenuSign, ACTIVE).background, surface),
            ),
        ];
        for (index, (edge, under)) in edges.into_iter().enumerate() {
            let ratio = over(edge, under).contrast(under);
            assert!(ratio >= 3.0, "{which}: edge {index}: {ratio:.2} to 1");
        }
        a_tables_marks_are_seen(theme, which, worst);
        a_charts_marks_are_seen(theme, which);
        chips_are_seen(theme, which, worst);
        the_task_managers_marks_are_seen(theme, which, worst);
        // What says a state without words, on glass over the worst that
        // can be behind it (finding 11 of the review of 26 November 2026):
        // the tab shown in a window without focus, what Enter takes in the
        // launcher, and a notification the keyboard is on or that is
        // critical.
        for (what, mark, under) in marks_on_glass(theme, worst) {
            // A mark seen through, as a tint is, as it is seen.
            let ratio = over(mark, under).contrast(under);
            assert!(ratio >= 3.0, "{which}: {what}: {ratio:.2} to 1");
        }
        // The row of a menu the keyboard is on is seen among the others,
        // and what is written on it read.
        let keyed = over(style(Part::MenuItem, FOCUSED).background, surface);
        let ratio = keyed.contrast(surface);
        assert!(ratio >= 3.0, "{which}: the keyboard's row: {ratio:.2} to 1");
        for part in [Part::MenuItem, Part::MenuSign, Part::MenuKeys] {
            let ratio = style(part, FOCUSED).color.contrast(keyed);
            let name = part.selector();
            assert!(
                ratio >= 4.5,
                "{which}: {name} on the keyboard's row: {ratio:.2} to 1"
            );
        }
    }

    /// Asserts that what says a state of a table without words is seen at
    /// 3 to 1 (ADR 138): the edge of the row chosen, and the ring of the
    /// row or the heading the keyboard is on, each against its own ground
    /// inside it and the table's beside it, in every state it can be in
    /// with it; and the bar that says where in the rows one is, on the
    /// table: the table on its window's glass, over each ground
    /// [`grounds_of_a_window`] has.
    fn a_tables_marks_are_seen(theme: &Theme, which: &str, worst: Color) {
        for (behind, window) in grounds_of_a_window(worst) {
            let table = ground_of(theme, Part::Table, window, behind);
            for (part, marked) in [
                (Part::TableRow, State::Active),
                (Part::TableHeader, State::Focused),
            ] {
                for states in every_states().filter(|states| states.has(marked)) {
                    let style = theme.style(part, states);
                    let edge = style.border.top;
                    let name = part.selector();
                    assert!(edge.width >= 2, "{which}: {name} in {states:?} has no edge");
                    for under in [table, over(style.background, table)] {
                        let ratio = over(edge.color, under).contrast(under);
                        assert!(
                            ratio >= 3.0,
                            "{which}: the edge of {name} in {states:?} over {behind:?}: \
                             {ratio:.2} to 1"
                        );
                    }
                }
            }
            let bar = theme.style(Part::TableScrollbar, States::NONE).background;
            let ratio = over(bar, table).contrast(table);
            assert!(ratio >= 3.0, "{which}: a table's bar: {ratio:.2} to 1");
        }
    }

    /// What an application's window of omorfos's own can stand over, its
    /// ground being its titlebar's glass (ADR 138): an ordinary ground
    /// behind it and `worst`, each with the keyboard in the window and
    /// without, as the states its ground is found in.
    fn grounds_of_a_window(worst: Color) -> [(Color, States); 4] {
        [
            (ORDINARY, States::NONE),
            (ORDINARY, FOCUSED),
            (worst, States::NONE),
            (worst, FOCUSED),
        ]
    }

    /// Asserts that what a chart draws without words is seen at 3 to 1
    /// (ADR 138): its lines and the line at the moment pointed at, each on
    /// the chart's ground and on what fills the room
    /// under the first line; and its ring where the keyboard is on it, on
    /// its ground.
    fn a_charts_marks_are_seen(theme: &Theme, which: &str) {
        let style = |part| theme.style(part, States::NONE);
        let ground = style(Part::Chart).background;
        let filled = over(style(Part::ChartLine).background, ground);
        for part in [Part::ChartLine, Part::ChartCrosshair] {
            let ink = style(part).color;
            let name = part.selector();
            for under in [ground, filled] {
                let ratio = over(ink, under).contrast(under);
                assert!(ratio >= 3.0, "{which}: {name}: {ratio:.2} to 1");
            }
        }
        let ring = theme.style(Part::Chart, FOCUSED).border.top;
        assert!(
            ring.width >= 2,
            "{which}: a chart the keyboard is on has no ring"
        );
        let ratio = over(ring.color, ground).contrast(ground);
        assert!(ratio >= 3.0, "{which}: a chart's ring: {ratio:.2} to 1");
    }

    /// Asserts that a chip is seen at 3 to 1 on a table's ground, its
    /// window's glass over each ground [`grounds_of_a_window`] has
    /// (DESIGN.md): the edge of one not chosen, as the
    /// edge of what takes input; the one chosen, filled; and the ring of the
    /// one the keyboard is on, in every state it can be in with it.
    fn chips_are_seen(theme: &Theme, which: &str, worst: Color) {
        for (behind, window) in grounds_of_a_window(worst) {
            let ground = ground_of(theme, Part::Table, window, behind);
            let seen = |what: &str, mark: Color| {
                let ratio = over(mark, ground).contrast(ground);
                assert!(
                    ratio >= 3.0,
                    "{which}: {what} over {behind:?}: {ratio:.2} to 1"
                );
            };
            let style = |states| theme.style(Part::Chip, states);
            seen("a chip's edge", style(States::NONE).border.top.color);
            seen("the chip chosen", style(ACTIVE).background);
            for states in [FOCUSED, FOCUSED.with(State::Active)] {
                let ring = style(states).outline;
                assert!(ring.width >= 2, "{which}: a chip keyed in {states:?}");
                seen("a chip's ring", ring.color);
            }
        }
    }

    /// Asserts that what the task manager's window says without words is
    /// seen at 3 to 1 on its ground (ADR 138, DESIGN.md): the edge of its
    /// search, which takes input, and of a button that can be pressed; Hold
    /// on, filled; and the ring of what the keyboard is on, in every state
    /// it can be in with it. And that End task, written in the colour of
    /// danger while it can end something, is read at 4.5 to 1, at rest and
    /// under the pointer: that colour is not the part's own, which the walk
    /// of every part reads. Each on the window's ground as it is seen, its
    /// titlebar's glass with the keyboard in the window and without, over
    /// an ordinary ground behind it and over `worst`, the worst there can
    /// be (ADR 138).
    fn the_task_managers_marks_are_seen(theme: &Theme, which: &str, worst: Color) {
        for (behind, window) in grounds_of_a_window(worst) {
            let ground = ground_of(theme, Part::Tasks, window, behind);
            the_task_managers_marks_are_seen_on(theme, which, ground);
        }
    }

    /// The marks of the task manager's window, as
    /// [`the_task_managers_marks_are_seen`] asks, on `ground`.
    fn the_task_managers_marks_are_seen_on(theme: &Theme, which: &str, ground: Color) {
        let seen = |what: &str, mark: Color| {
            let ratio = over(mark, ground).contrast(ground);
            assert!(ratio >= 3.0, "{which}: {what}: {ratio:.2} to 1");
        };
        let input = |states| theme.style(Part::TasksInput, states);
        let button = |states| theme.style(Part::TasksButton, states);
        seen("the search's edge", input(States::NONE).border.top.color);
        seen("a button's edge", button(States::NONE).border.top.color);
        seen("Hold on", button(ACTIVE).background);
        let keyed = [FOCUSED, FOCUSED.with(State::Hovered)];
        for states in keyed {
            let ring = input(states).outline;
            assert!(ring.width >= 2, "{which}: the search keyed in {states:?}");
            seen("the search's ring", ring.color);
        }
        for states in keyed.into_iter().chain([FOCUSED.with(State::Active)]) {
            let ring = button(states).outline;
            assert!(ring.width >= 2, "{which}: a button keyed in {states:?}");
            seen("a button's ring", ring.color);
        }
        for states in [
            States::NONE,
            HOVERED,
            FOCUSED,
            States::NONE.with(State::Pressed),
        ] {
            let under = over(button(states).background, ground);
            let ratio = theme.danger().contrast(under);
            assert!(
                ratio >= 4.5,
                "{which}: End task in {states:?}: {ratio:.2} to 1"
            );
        }
    }

    /// What the built-in theme draws a hairline round: a window, and
    /// everything that floats.
    const EDGED: [Part; 9] = [
        Part::Window,
        Part::Menu,
        Part::Tooltip,
        Part::Popover,
        Part::Launcher,
        Part::Notification,
        Part::Switcher,
        Part::About,
        Part::Moving,
    ];

    /// What the built-in theme makes glass: a titlebar, the bar, and
    /// everything that floats.
    const GLASS: [Part; 11] = [
        Part::Titlebar,
        Part::Menu,
        Part::Notice,
        Part::Tooltip,
        Part::Panel,
        Part::Popover,
        Part::Launcher,
        Part::Notification,
        Part::Switcher,
        Part::About,
        Part::Moving,
    ];

    #[test]
    fn a_frame_has_a_hairline_seen_through_with_focus_or_without() {
        let theme = Theme::default();
        let focused = theme.style(Part::Window, FOCUSED);
        assert_eq!(focused.border, Edges::all(line(EDGE, 1)));
        assert_eq!(focused.radius, 12);
        assert_eq!(
            focused.background, SURFACE,
            "what fills the frame where the window has not drawn yet"
        );
        let other = theme.style(Part::Window, States::NONE);
        assert_eq!(other.border, Edges::all(line(EDGE, 1)));
        assert_eq!(other.radius, 12);
    }

    #[test]
    fn one_hairline_is_round_a_window_and_everything_that_floats_and_is_changed_in_one_place() {
        let border = |theme: &Theme, part| theme.style(part, States::NONE).border;
        let built_in = Theme::default();
        for part in EDGED {
            let hairline = Edges::all(line(EDGE, 1));
            assert_eq!(border(&built_in, part), hairline, "{part:?}");
        }
        // In the light scheme it is that scheme's.
        let light = Theme::parse_in("", Scheme::Light, Accent::Cyan).unwrap();
        let navy = Color::rgba(12, 18, 38, 26);
        assert_eq!(border(&light, Part::Window), Edges::all(line(navy, 1)));

        let thick = Theme::parse(":root { --edge: 2px solid #f00; }").unwrap();
        let none = Theme::parse(":root { --edge: none; }").unwrap();
        for part in EDGED {
            assert_eq!(border(&thick, part), Edges::all(line(RED, 2)), "{part:?}");
            assert_eq!(border(&none, part).widths(), Edges::NONE, "{part:?}");
        }
        // A part's own is that part's alone.
        let bare = Theme::parse("window { border: none; }").unwrap();
        assert_eq!(border(&bare, Part::Window).widths(), Edges::NONE);
        assert_eq!(border(&bare, Part::Menu), border(&built_in, Part::Menu));
    }

    #[test]
    fn what_is_glass_is_blurred_as_far_as_one_variable_says() {
        let blur = |theme: &Theme, part| theme.style(part, States::NONE).blur;
        let built_in = Theme::default();
        let wider = Theme::parse(":root { --blur: 40px; }").unwrap();
        for part in GLASS {
            assert_eq!(blur(&built_in, part), 32, "{part:?}");
            assert_eq!(blur(&wider, part), 40, "{part:?}");
            let ground = built_in.style(part, States::NONE).background;
            assert!(ground.alpha < u8::MAX, "{part:?} is seen through");
        }
        // What asks for a password is its own, for safety and not for
        // looks, and a row within a sheet of glass is not glass again.
        assert_eq!(blur(&built_in, Part::MenuItem), 0);
        let own = Theme::parse("window > titlebar { backdrop-filter: blur(20px); }").unwrap();
        assert_eq!(blur(&own, Part::Titlebar), 20);
        assert_eq!(blur(&own, Part::About), 32, "and no other");
    }

    #[test]
    fn what_floats_casts_a_shadow_as_deep_as_it_is_high() {
        let theme = Theme::default();
        let shadow = |part, states| theme.style(part, states).shadow;
        let cast = |y, blur, alpha| Shadow {
            y,
            blur,
            color: Color::rgba(0, 0, 0, alpha),
            ..Shadow::NONE
        };
        // DESIGN.md's levels: a window is on the first, half as deep
        // without focus; what floats over windows is on the second.
        assert_eq!(shadow(Part::Window, FOCUSED), cast(8, 24, 0x47));
        assert_eq!(shadow(Part::Window, States::NONE), cast(4, 12, 0x24));
        assert_eq!(shadow(Part::Menu, States::NONE), cast(12, 32, 0x3d));
        for floating in [
            Part::Launcher,
            Part::Notice,
            Part::Notification,
            Part::Switcher,
            Part::Tooltip,
        ] {
            assert_eq!(
                shadow(floating, States::NONE),
                cast(12, 32, 0x3d),
                "{floating:?}"
            );
        }
        for level in [Part::Desktop, Part::Panel, Part::Titlebar, Part::MenuItem] {
            assert_eq!(shadow(level, States::NONE), Shadow::NONE, "{level:?}");
        }
    }

    #[test]
    fn a_titlebar_takes_its_colours_from_its_focus() {
        let theme = Theme::default();
        let focused = theme.style(Part::Titlebar, FOCUSED);
        // A window's glass, thicker than what floats: 93% of the surface
        // with the keyboard, 91% of the dimmer one without, the least on
        // which what omorfos's own windows write on the same glass is read
        // over the worst behind it (ADR 138).
        let glass = window_glass(SURFACE, 237);
        assert_eq!((focused.background, focused.color), (glass, TEXT));
        assert_eq!(focused.height, 48);
        let other = theme.style(Part::Titlebar, States::NONE);
        let dim = window_glass(SURFACE_DIM, 232);
        assert_eq!((other.background, other.color), (dim, TEXT_DIM));
        assert_eq!(focused.border.widths(), Edges::NONE, "the frame has it");
        // Blurred as glass is, with focus or without.
        assert_eq!((focused.blur, other.blur), (32, 32));
        // In the light scheme, 92% of the cream with the keyboard and 98%
        // of the dimmer cream without.
        let light = Theme::parse_in("", Scheme::Light, Accent::Cyan).unwrap();
        let cream = |states| light.style(Part::Titlebar, states).background;
        assert_eq!(cream(FOCUSED), Color::rgba(0xff, 0xfd, 0xf4, 235));
        assert_eq!(cream(States::NONE), Color::rgba(0xf6, 0xf0, 0xda, 250));
    }

    #[test]
    fn a_programs_glass_is_blurred_as_far_as_its_titlebar_is_so_the_two_are_one_sheet() {
        let blur = |theme: &Theme, part| theme.style(part, States::NONE).blur;
        let built_in = Theme::default();
        assert_eq!(blur(&built_in, Part::Window), 32);
        assert_eq!(
            blur(&built_in, Part::Window),
            blur(&built_in, Part::Titlebar)
        );
        let wider = Theme::parse(":root { --blur: 40px; }").unwrap();
        assert_eq!(blur(&wider, Part::Window), 40, "one variable for both");
        // A theme may still give programs none.
        let none = Theme::parse("window { backdrop-filter: none; }").unwrap();
        assert_eq!(blur(&none, Part::Window), 0);
    }

    /// The ground of the row chosen in a table, which is the accent's tint
    /// laid on the surface, solid, in `theme`.
    fn chosen_row(theme: &Theme) -> Color {
        let chosen = States::NONE.with(State::Active);
        theme.style(Part::TableRow, chosen).background
    }

    #[test]
    fn the_accents_tint_is_laid_on_the_surface_solid_for_what_is_picked_out_on_glass() {
        // An eighth of the accent, a little less, over the scheme's surface,
        // and nothing seen through: for the row chosen in a table on a
        // window's glass, whose edge is seen at 3 to 1 on no other (ADR 138).
        let dark = Theme::parse_in("", Scheme::Dark, Accent::Cyan).unwrap();
        assert_eq!(chosen_row(&dark), Color::rgb(0x15, 0x32, 0x4e));
        let own = Accent::Own(Color::rgb(0xab, 0xcd, 0xef));
        let light = Theme::parse_in("", Scheme::Light, own).unwrap();
        assert_eq!(chosen_row(&light), Color::rgb(0xf4, 0xf7, 0xf3));
    }

    #[test]
    fn a_theme_that_changes_the_surface_has_the_accents_solid_tint_laid_on_its_own() {
        let black = Theme::parse(":root { --surface: #000000; }").unwrap();
        // Cyan, #22d3ee, at 31 of 255 over black.
        assert_eq!(chosen_row(&black), Color::rgb(0x04, 0x19, 0x1c));
        let named = ":root { --surface: var(--background); --background: #ffffff; }";
        let white = Theme::parse(named).unwrap();
        assert_eq!(chosen_row(&white), Color::rgb(0xe4, 0xf9, 0xfc));
        // A tint of the theme's own is laid on it as it is.
        let tint = ":root { --surface: #000000; --accent-tint: rgba(255, 0, 0, 0.5); }";
        let red = Theme::parse(tint).unwrap();
        assert_eq!(chosen_row(&red), Color::rgb(0x80, 0, 0));
        // One the theme names itself is its own.
        let own = ":root { --surface: #000000; --accent-tint-solid: #123456; }";
        let named = Theme::parse(own).unwrap();
        assert_eq!(chosen_row(&named), Color::rgb(0x12, 0x34, 0x56));
    }

    #[test]
    fn a_surface_that_is_a_gradient_has_the_accents_solid_tint_laid_on_its_halfway_colour() {
        let running = "linear-gradient(to bottom, #222222, #111111)";
        let sheet = format!(":root {{ --surface: {running}; }}");
        let theme = Theme::parse(&sheet).unwrap();
        let halfway = gradient(running).unwrap().at(0.5);
        let (red, green, blue) = (halfway.red, halfway.green, halfway.blue);
        let flat = format!(":root {{ --surface: #{red:02x}{green:02x}{blue:02x}; }}");
        assert_eq!(
            chosen_row(&theme),
            chosen_row(&Theme::parse(&flat).unwrap())
        );
    }

    #[test]
    fn a_tint_that_is_a_gradient_is_laid_on_the_surface_as_its_halfway_colour() {
        let half = "rgba(255, 0, 0, 0.5)";
        let sheet = format!(
            ":root {{ --surface: #000000; --accent-tint: linear-gradient({half}, {half}); }}"
        );
        let theme = Theme::parse(&sheet).unwrap();
        assert_eq!(chosen_row(&theme), Color::rgb(0x80, 0, 0));
    }

    #[test]
    fn a_surface_or_a_tint_that_is_no_colour_is_said_where_it_is_with_the_name_at_fault() {
        for (sheet, name) in [
            (":root { --surface: wide; }", "--surface"),
            (":root { --accent-tint: var(--nowhere); }", "--nowhere"),
        ] {
            let error = Theme::parse(sheet).unwrap_err();
            assert!(error.message.contains(name), "{sheet}: {error}");
            assert!(error.position.is_some(), "{sheet}: where it is");
        }
    }

    #[test]
    fn the_task_managers_window_and_its_table_stand_on_the_windows_glass_with_no_ground_of_their_own()
     {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::parse_in("", scheme, Accent::Cyan).unwrap();
            for part in [Part::Tasks, Part::Table] {
                let ground = theme.style(part, States::NONE).background;
                assert_eq!(ground.alpha, 0, "{scheme:?} {part:?}");
            }
        }
    }

    #[test]
    fn the_tab_being_shown_is_underlined_and_the_others_are_dimmed() {
        let theme = Theme::default();
        let shown = theme.style(Part::Tab, FOCUSED.with(State::Active));
        // A tab has no ground of its own: its titlebar's glass is behind it.
        assert_eq!((shown.background, shown.color), (CLEAR, TEXT));
        assert_eq!(shown.border.bottom, line(ACCENT, 2));
        assert_eq!(shown.border.left, line(BORDER, 1));
        assert_eq!((shown.border.top.width, shown.border.right.width), (0, 0));
        assert_eq!(shown.padding.across(), 24);

        // In a frame without focus the line is in dim text's colour: it
        // does not stand out as the accent does, but it is seen, as a
        // hairline's would not be (finding 11 of the review of 26 November
        // 2026).
        let shown = theme.style(Part::Tab, ACTIVE);
        assert_eq!((shown.background, shown.color), (CLEAR, TEXT_DIM));
        assert_eq!(shown.border.bottom, line(TEXT_DIM, 2));

        let behind = theme.style(Part::Tab, FOCUSED);
        assert_eq!((behind.background, behind.color), (CLEAR, TEXT_DIM));
        assert_eq!(behind.border.bottom.width, 0);
        assert_eq!(behind.border.left, line(BORDER, 1));
    }

    #[test]
    fn the_menu_row_under_the_pointer_is_raised() {
        let theme = Theme::default();
        let menu = theme.style(Part::Menu, States::NONE);
        assert_eq!((menu.background, menu.color), (thick(SURFACE), TEXT));
        assert_eq!(menu.border, Edges::all(line(EDGE, 1)));
        assert_eq!(menu.radius, 10);
        let row = theme.style(Part::MenuItem, States::NONE);
        assert_eq!((row.background, row.color), (CLEAR, TEXT));
        // A sign at its start is as far from it as from its top and
        // bottom: 8, in a row 32 tall.
        assert_eq!((row.padding.left, row.padding.right), (8, 12));
        let under = theme.style(Part::MenuItem, HOVERED);
        assert_eq!((under.background, under.color), (SURFACE_RAISED, TEXT));
        assert_eq!((row.height, under.height), (32, 32));
        let separator = theme.style(Part::MenuSeparator, States::NONE);
        assert_eq!(separator.color, BORDER);
    }

    #[test]
    fn the_picker_dims_what_is_not_picked_and_borders_what_is_in_the_accent() {
        let theme = Theme::default();
        let picker = theme.style(Part::Picker, States::NONE);
        assert_eq!(picker.background, Color::rgba(0, 0, 0, 0x66));
        assert_eq!(picker.border, Edges::all(line(ACCENT, 2)));
    }

    #[test]
    fn the_question_of_the_portals_is_a_box_whose_button_that_gives_is_the_accent() {
        let theme = Theme::default();
        let question = theme.style(Part::Question, States::NONE);
        assert_eq!((question.background, question.color), (SURFACE, TEXT));
        assert_eq!(question.border, Edges::all(line(BORDER_STRONG, 1)));
        assert_eq!(question.radius, 12);
        assert_eq!(
            theme.style(Part::QuestionDetail, States::NONE).color,
            TEXT_DIM
        );
        let button = theme.style(Part::QuestionButton, States::NONE);
        let gives = theme.style(Part::QuestionButton, States::NONE.with(State::Active));
        assert_eq!((button.background, button.color), (SURFACE_DIM, TEXT));
        assert_eq!((gives.background, gives.color), (ACCENT, ON_ACCENT));
    }

    #[test]
    fn a_window_offered_is_boxed_with_its_title_brighter_under_the_pointer() {
        let theme = Theme::default();
        let offer = theme.style(Part::Offer, States::NONE);
        let hovered = theme.style(Part::Offer, States::NONE.with(State::Hovered));
        assert_eq!((offer.color, hovered.color), (TEXT_DIM, TEXT));
        assert_eq!(offer.border, Edges::all(line(BORDER, 1)));
    }

    #[test]
    fn the_line_between_windows_is_drawn_as_their_borders_are() {
        let theme = Theme::default();
        let line = theme.style(Part::TileLine, States::NONE);
        assert_eq!(line.color, BORDER);
    }

    #[test]
    fn a_tooltip_is_a_rounded_box_of_text_on_the_surface() {
        let theme = Theme::default();
        let tooltip = theme.style(Part::Tooltip, States::NONE);
        assert_eq!((tooltip.background, tooltip.color), (thick(SURFACE), TEXT));
        assert_eq!(tooltip.border, Edges::all(line(EDGE, 1)));
        assert_eq!(tooltip.radius, 10);
    }

    #[test]
    fn the_notice_of_what_is_wrong_is_outlined_and_headed_in_the_colour_of_danger() {
        let theme = Theme::default();
        let notice = theme.style(Part::Notice, States::NONE);
        // Glass as thick as the prompt's, for its red to be read on.
        let sealed = Color::rgba(SURFACE.red, SURFACE.green, SURFACE.blue, 242);
        assert_eq!((notice.background, notice.color), (sealed, TEXT));
        assert_eq!(notice.border, Edges::all(line(DANGER, 1)));
        assert_eq!(notice.padding, Edges::all(12));
        let heading = theme.style(Part::NoticeHeading, States::NONE);
        assert_eq!(heading.color, DANGER);
    }

    #[test]
    fn a_still_theme_only_fades_and_no_quicker_change_is_slowed() {
        let theme = Theme::parse(
            "menu { transition: 400ms 50ms ease-out; }\n\
             menu:state(closing) { scale: 90%; opacity: 0; }\n\
             menu > item { transition: 80ms linear; }\n\
             @starting-style { menu { scale: 50%; opacity: 0; } }\n",
        )
        .unwrap();
        let still = theme.still();
        let menu = still.style(Part::Menu, States::NONE);
        assert_eq!(menu.transition.duration, 120, "no longer than 120 ms");
        assert_eq!(menu.transition.delay, 50, "after the same wait");
        assert_eq!(menu.transition.easing, Easing::EaseOut);
        let closing = still.style(Part::Menu, States::NONE.with(State::Closing));
        assert_eq!(
            closing.presence,
            Presence {
                opacity: 0,
                scale: 1000
            },
            "fading alone"
        );
        let arriving = still.starting(Part::Menu);
        assert_eq!(
            arriving,
            Presence {
                opacity: 0,
                scale: 1000
            }
        );
        let row = still.style(Part::MenuItem, States::NONE);
        assert_eq!(row.transition.duration, 80, "what was quicker is as it was");
        // All else is as it was.
        assert_eq!(
            menu.background,
            theme.style(Part::Menu, States::NONE).background
        );
        assert_eq!(still.font_name(), theme.font_name());
        assert_eq!(still.monospace_font_name(), theme.monospace_font_name());
        assert_eq!(still.still(), still, "and stiller it is not");
    }

    #[test]
    fn a_theme_turning_into_another_has_its_colours_on_their_way_and_all_else_its_own() {
        let dark = Theme::built_in(Scheme::Dark, Accent::Cyan);
        let light = Theme::built_in(Scheme::Light, Accent::Cyan);
        let look = |theme: &Theme| theme.style(Part::Titlebar, FOCUSED);
        let colours = |theme: &Theme| (look(theme).background, look(theme).color);
        assert_eq!(
            colours(&light.blended(&dark, 0.0)),
            colours(&dark),
            "none of the way"
        );
        assert_eq!(
            colours(&light.blended(&dark, 1.0)),
            colours(&light),
            "all of it"
        );
        let half = light.blended(&dark, 0.5);
        let between = look(&half).background;
        let (from, to) = (look(&dark).background, look(&light).background);
        let channels = [
            (between.red, from.red, to.red),
            (between.green, from.green, to.green),
            (between.blue, from.blue, to.blue),
        ];
        for (between, from, to) in channels {
            assert!((from.min(to)..=from.max(to)).contains(&between));
        }
        assert!(between != from && between != to, "{between:?}");
        assert_eq!(
            half.font(Part::Titlebar, FOCUSED),
            light.font(Part::Titlebar, FOCUSED)
        );
        assert_eq!(look(&half).height, look(&light).height, "sizes are its own");
    }

    #[test]
    fn the_mark_of_capture_is_a_red_dot_on_the_background() {
        let theme = Theme::default();
        let mark = theme.style(Part::Capture, States::NONE);
        assert_eq!(mark.background, BACKGROUND);
        assert_eq!(mark.color, DANGER);
    }

    #[test]
    fn what_is_active_on_the_panel_is_lit_and_underlined() {
        let theme = Theme::default();
        let panel = theme.style(Part::Panel, States::NONE);
        assert_eq!((panel.background, panel.height), (thick(SURFACE), 28));
        assert_eq!(panel.margin, Edges::NONE);
        for part in [Part::Workspace, Part::Task] {
            let button = theme.style(part, States::NONE);
            // Written in the full colour of text, as on thin glass.
            assert_eq!((button.background, button.color), (CLEAR, TEXT));
            assert_eq!(button.border.bottom.width, 0);
            assert_eq!(button.padding.across(), 24);
            let lit = theme.style(part, ACTIVE);
            assert_eq!((lit.background, lit.color), (SURFACE_RAISED, TEXT));
            assert_eq!(lit.border.bottom, line(ACCENT, 2));
        }
        let workspace = theme.style(Part::Workspace, States::NONE);
        assert_eq!((workspace.min_width, workspace.max_width), (28, 0));
        let task = theme.style(Part::Task, States::NONE);
        assert_eq!((task.min_width, task.max_width), (0, 240));
        assert_eq!(theme.style(Part::Clock, States::NONE).color, TEXT);
        let desktop = theme.style(Part::Desktop, FOCUSED);
        assert_eq!(desktop.background, BACKGROUND);
    }

    #[test]
    fn a_key_drawn_as_a_key_looks_the_same_wherever_it_is() {
        // On the launcher, its line at the foot, the cards and the card of a
        // window moved by the keyboard (ADR 123), in either scheme.
        let keys = [
            Part::LauncherInputKey,
            Part::LauncherItemKey,
            Part::LauncherModeKey,
            Part::LauncherLegendKey,
            Part::AboutKey,
            Part::AboutLegendKey,
            Part::MovingKey,
        ];
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::built_in(scheme, Accent::default());
            let look = |part| {
                let style = theme.style(part, States::NONE);
                let font = theme.font(part, States::NONE);
                (style.background, style.border, style.radius, font.clone())
            };
            let first = look(keys[0]);
            for part in keys {
                assert_eq!(look(part), first, "{scheme:?}: {part:?}");
            }
        }
    }

    #[test]
    fn every_part_is_written_in_the_same_font_unless_told_otherwise() {
        let theme = Theme::default();
        for part in Part::ALL {
            let font = theme.font(part, States::NONE);
            // Inter where it is installed, and otherwise what the system has;
            // a key drawn as a key in the monospaced font (ADR 123).
            // So is how many the launcher's foot says are found, so that
            // its figures stand in columns.
            let keys = [
                Part::LauncherInputKey,
                Part::LauncherItemKey,
                Part::LauncherModeKey,
                Part::LauncherLegendKey,
                Part::LauncherLegendCount,
                Part::AboutValue,
                Part::AboutKey,
                Part::AboutLegendKey,
                Part::MovingKey,
                // And a tile's figure, so that it changes in place.
                Part::TasksFigure,
            ];
            let family = if keys.contains(&part) {
                "JetBrains Mono, monospace"
            } else {
                "Inter, sans-serif"
            };
            assert_eq!(font.family, family, "{part:?}");
            // But for what is typed in the launcher, large, as Spotlight's
            // is (ADR 109), and a mode's key a size smaller, as a key is,
            // and so the heading of a section, "About"'s Copy on it, and
            // every key drawn as a key (ADR 123).
            let size = match part {
                // What is chosen in it is written as it is.
                Part::LauncherInput | Part::LauncherSelection | Part::WelcomeHeading => 20,
                Part::LauncherModeKey
                | Part::LauncherItemKey
                | Part::LauncherLegend
                | Part::LauncherLegendSeparator
                | Part::LauncherLegendKey
                | Part::LauncherLegendCount
                | Part::LauncherInputKey
                | Part::LauncherHeading
                | Part::AboutSection
                | Part::AboutButton
                | Part::AboutKey
                | Part::AboutLegendKey
                | Part::MovingKey
                // What is written along a chart's axes, the headings of a
                // table's columns and what a tile is of, as captions.
                | Part::ChartAxis
                | Part::TableHeader
                | Part::TasksTile
                // A menu's heading, as a heading over a part of a list.
                | Part::MenuHeading => 9,
                // A tile's figure, at the size of a title.
                Part::TasksFigure => 14,
                _ => Font::default().size.get(),
            };
            assert_eq!(font.size.get(), size, "{part:?}");
        }
        // Only the launcher's top hit, a notification's title, the headings
        // of "About", of the launcher's sections, of the welcome card's
        // steps and of a table's columns, and a tile's figure and title,
        // are heavier than the rest.
        let heavy = Part::ALL.into_iter();
        let heavy: Vec<Part> = heavy
            .filter(|part| theme.font(*part, States::NONE).weight != 400)
            .collect();
        assert_eq!(
            heavy,
            [
                Part::LauncherTop,
                Part::LauncherHeading,
                Part::NotificationTitle,
                Part::AboutHeading,
                Part::AboutSection,
                Part::WelcomeHeading,
                Part::TableHeader,
                Part::TasksFigure,
                Part::TasksHeading,
                Part::MenuHeading
            ]
        );
        let theme = Theme::parse(
            "* { font-family: \"DejaVu Sans\"; }\n\
             panel { font-size: 9pt; }\n\
             panel > clock { font-family: 'monospace'; font-weight: bold; }\n\
             notice > heading { font-weight: 600; font-style: italic; }\n\
             panel > task:checked { font-style: oblique; }\n\
             panel > task { font-style: normal; font-weight: normal; }\n\
             window > titlebar > tab:checked { font-size: 14 }",
        );
        let theme = theme.unwrap();
        let font = |part, states| {
            let font = theme.font(part, states);
            (
                font.family.as_str(),
                font.size.get(),
                font.weight,
                font.italic,
            )
        };
        let plain = States::NONE;
        assert_eq!(font(Part::Menu, plain), ("DejaVu Sans", 11, 400, false));
        assert_eq!(font(Part::Panel, plain), ("DejaVu Sans", 9, 400, false));
        // What is on the panel is written at its size, which it inherits,
        // unless it is given its own.
        assert_eq!(font(Part::Clock, plain), ("monospace", 9, 700, false));
        assert_eq!(
            font(Part::NoticeHeading, plain),
            ("DejaVu Sans", 11, 600, true)
        );
        assert_eq!(font(Part::Task, plain), ("DejaVu Sans", 9, 400, false));
        assert_eq!(font(Part::Task, ACTIVE), ("DejaVu Sans", 9, 400, true));
        assert_eq!(font(Part::Tab, plain), ("DejaVu Sans", 11, 400, false));
        assert_eq!(font(Part::Tab, ACTIVE).1, 14);
    }

    #[test]
    fn a_part_is_as_tall_as_the_theme_says_or_as_its_text_needs_if_that_is_more() {
        let row = Part::LauncherItem;
        let theme = Theme::default();
        let line = theme.font(row, States::NONE).line();
        // 11pt is 18 high, and two lines with the padding are 52: the row
        // is the 56 the theme gives it.
        assert_eq!(line, 18);
        assert_eq!(theme.style(row, States::NONE).height, 56);
        assert_eq!(theme.tall(row, States::NONE, 2 * line), 56);
        // Twice the text is 36 a line, and two of them with the padding
        // 88, which the row grows to; and a border counts as padding does.
        let large = "launcher > list > item { font-size: 22pt; border: 2px solid red }";
        let large = Theme::parse(large).unwrap();
        let line = large.font(row, States::NONE).line();
        assert_eq!(line, 36);
        assert_eq!(large.tall(row, States::NONE, 2 * line), 92);
        // Each state as it is drawn in it.
        let lit = Theme::parse("launcher > list > item:checked { height: 64px }").unwrap();
        assert_eq!(lit.tall(row, ACTIVE, 36), 64);
        assert_eq!(lit.tall(row, States::NONE, 36), 56);
        // At its tallest: the lit row's height, or its font's line where
        // a state writes it larger, whichever state that is.
        assert_eq!(lit.tallest(row, |_| 36), 64);
        let larger = "launcher > list > item:checked { font-size: 40pt }";
        let larger = Theme::parse(larger).unwrap();
        let line = |states| larger.font(row, states).line();
        assert_eq!(larger.tallest(row, line), 66 + 16);
        assert_eq!(Theme::default().tallest(row, |_| 18), 56);
    }

    #[test]
    fn a_rule_of_ones_own_changes_only_what_it_names() {
        let theme = Theme::parse("window { border-radius: 0; border-width: 3px }").unwrap();
        let frame = theme.style(Part::Window, States::NONE);
        assert_eq!(
            frame.border,
            Edges::all(line(EDGE, 3)),
            "its colour is left"
        );
        assert_eq!(frame.radius, 0);
        assert_eq!(
            theme.style(Part::Titlebar, FOCUSED),
            Theme::default().style(Part::Titlebar, FOCUSED)
        );
        assert_ne!(theme, Theme::default());
    }

    #[test]
    fn a_theme_is_dark_if_its_menus_are_written_light_on_dark() {
        assert!(Theme::default().dark(), "the built-in one");
        let light = Theme::parse("menu { color: #000; background: #fff; }").unwrap();
        assert!(!light.dark());
        // Green counts for more than blue, as it looks brighter.
        let green_on_blue = Theme::parse("menu { color: #00c800; background: #0000ff; }");
        assert!(green_on_blue.unwrap().dark());
        let nearly = Theme::parse("menu { color: #feffff; background: #ffffff; }");
        assert!(!nearly.unwrap().dark(), "only what is brighter is dark");
    }

    #[test]
    fn giving_a_variable_another_value_changes_everything_that_uses_it() {
        let theme = Theme::parse(":root { --accent: #f00; }").unwrap();
        assert_eq!(
            theme
                .style(Part::Tab, FOCUSED.with(State::Active))
                .border
                .bottom
                .color,
            RED
        );
        // The row lit is ringed in the accent (ADR 123).
        assert_eq!(
            theme.style(Part::LauncherItem, ACTIVE).border.top.color,
            RED
        );
        assert_eq!(
            theme.style(Part::Picker, States::NONE).border.top.color,
            RED
        );
        assert_eq!(theme.style(Part::Task, ACTIVE).border.bottom.color, RED);
        let plain = theme.style(Part::Window, States::NONE);
        assert_eq!(plain.border.top.color, EDGE);
    }

    #[test]
    fn a_variable_may_stand_for_others_and_be_part_of_a_value() {
        let theme = Theme::parse(
            ":root { --loud: var( --accent ); --mine: var(--loud); --thick: 3px; }\n\
             panel > clock { color: var(--mine); background-color: transparent; }\n\
             panel > task { border: var(--thick) solid var(--mine); padding: 0 var(--thick); }",
        );
        let theme = theme.unwrap();
        let clock = theme.style(Part::Clock, States::NONE);
        assert_eq!((clock.color, clock.background), (ACCENT, CLEAR));
        let task = theme.style(Part::Task, States::NONE);
        assert_eq!(task.border, Edges::all(line(ACCENT, 3)));
        assert_eq!((task.padding.left, task.padding.top), (3, 0));
        // The last word on a variable is the one that counts.
        let clock = styled(
            Part::Clock,
            ":root { --mine: #f00; --mine: #00f; } panel > clock { color: var(--mine) }",
        );
        assert_eq!(clock.color, Color::rgb(0, 0, 255));
    }

    #[test]
    fn ones_own_rule_wins_over_a_built_in_one_however_particular() {
        // The built-in theme has a rule for a tab that is active and
        // focused. A plain rule of the user's still has the last word.
        let theme = Theme::parse("window > titlebar > tab { color: #f00; }").unwrap();
        assert_eq!(theme.style(Part::Tab, States::NONE).color, RED);
        assert_eq!(
            theme.style(Part::Tab, FOCUSED.with(State::Active)).color,
            RED
        );
    }

    #[test]
    fn among_ones_own_rules_the_more_particular_wins_and_then_the_later() {
        let theme = Theme::parse(
            "window:focus-within > titlebar > tab:checked { color: #00f; }\n\
             window > titlebar > tab:checked { color: #0f0; }\n\
             window > titlebar > tab { color: #f00; }\n\
             * { color: #fff; background: #000; }\n\
             panel > clock { color: #f00; }\n\
             panel > clock { color: #0f0; }",
        );
        let theme = theme.unwrap();
        let color = |part, states| theme.style(part, states).color;
        let blue = Color::rgb(0, 0, 255);
        assert_eq!(color(Part::Tab, FOCUSED.with(State::Active)), blue);
        assert_eq!(color(Part::Tab, ACTIVE), Color::rgb(0, 255, 0));
        assert_eq!(color(Part::Tab, FOCUSED), RED);
        assert_eq!(color(Part::Menu, States::NONE), Color::rgb(255, 255, 255));
        assert_eq!(color(Part::Clock, States::NONE), Color::rgb(0, 255, 0));
        // A rule for every part still loses to one for the part.
        assert_eq!(theme.style(Part::Tab, States::NONE).color, RED);
        let menu = theme.style(Part::Menu, States::NONE);
        assert_eq!(menu.background, Color::rgb(0, 0, 0));
    }

    #[test]
    fn a_rule_for_several_parts_applies_to_each() {
        let theme = Theme::parse(
            "panel > clock, notice > heading, window > titlebar > tab:checked { color: #f00 }",
        )
        .unwrap();
        assert_eq!(theme.style(Part::Clock, States::NONE).color, RED);
        assert_eq!(theme.style(Part::NoticeHeading, States::NONE).color, RED);
        assert_eq!(theme.style(Part::Tab, ACTIVE).color, RED);
        assert_eq!(theme.style(Part::Tab, States::NONE).color, TEXT_DIM);
    }

    #[test]
    fn a_colour_may_be_written_any_way_css_writes_one() {
        for red in [
            "#f00",
            "#ff0000",
            "red",
            "rgb(255, 0, 0)",
            "hsl(0, 100%, 50%)",
        ] {
            let panel = styled(Part::Panel, &format!("panel {{ background: {red}; }}"));
            assert_eq!(panel.background, RED, "{red}");
        }
        let panel = styled(Part::Panel, "panel { background: rgba(20, 22, 27, 0.5); }");
        assert_eq!(panel.background, Color::rgba(20, 22, 27, 128));
        let message = problem("panel { background: banana; }");
        assert!(message.contains("`banana` is not a color"), "{message}");
    }

    #[test]
    fn every_property_can_be_set() {
        let theme = Theme::parse(
            "panel > task {\n\
               background: #010101;\n\
               color: #020202;\n\
               border-color: #030303;\n\
               border-width: 4px;\n\
               border-radius: 5px;\n\
               border-bottom-color: #060606;\n\
               border-bottom-width: 7px;\n\
               height: 18px;\n\
               padding: 1px 2px 3px 4px;\n\
               margin: 5px 6px;\n\
               margin-left: 9px;\n\
               min-width: 40px;\n\
               max-width: 400px;\n\
               transition: 80ms linear;\n\
               box-shadow: 1px 2px 3px 4px #050505, inset 0 1px #090909;\n\
               backdrop-filter: blur(24px);\n\
               outline: 3px solid #080808;\n\
               outline-offset: 2px;\n\
             }",
        );
        let style = theme.unwrap().style(Part::Task, States::NONE);
        let side = line(Color::rgb(3, 3, 3), 4);
        let expected = Style {
            background: Color::rgb(1, 1, 1),
            gradient: None,
            color: Color::rgb(2, 2, 2),
            border: Edges {
                bottom: line(Color::rgb(6, 6, 6), 7),
                ..Edges::all(side)
            },
            outline: line(Color::rgb(8, 8, 8), 3),
            outline_offset: 2,
            padding: Edges {
                top: 1,
                right: 2,
                bottom: 3,
                left: 4,
            },
            margin: Edges {
                top: 5,
                right: 6,
                bottom: 5,
                left: 9,
            },
            radius: 5,
            height: 18,
            min_width: 40,
            max_width: 400,
            transition: Transition {
                duration: 80,
                delay: 0,
                easing: Easing::Linear,
            },
            shadow: Shadow {
                x: 1,
                y: 2,
                blur: 3,
                spread: 4,
                color: Color::rgb(5, 5, 5),
            },
            inset: Shadow {
                y: 1,
                color: Color::rgb(9, 9, 9),
                ..Shadow::NONE
            },
            blur: 24,
            presence: Presence::WHOLE,
            displayed: true,
        };
        assert_eq!(style, expected);
    }

    #[test]
    fn padding_and_margins_take_one_to_four_sizes_or_one_for_a_side() {
        let padding = |value: &str| {
            let edges = styled(
                Part::Clock,
                &format!("panel > clock {{ padding: {value}; }}"),
            )
            .padding;
            (edges.top, edges.right, edges.bottom, edges.left)
        };
        assert_eq!(padding("4px"), (4, 4, 4, 4));
        assert_eq!(padding("1px 2px"), (1, 2, 1, 2));
        assert_eq!(padding("1px 2px 3px"), (1, 2, 3, 2));
        assert_eq!(padding("1px 2px 3px 4px"), (1, 2, 3, 4));
        let clock = styled(
            Part::Clock,
            "panel > clock { padding: 0; padding-top: 7px; }",
        );
        assert_eq!((clock.padding.top, clock.padding.left), (7, 0));
        let clock = styled(
            Part::Clock,
            "panel > clock { margin: 2px; margin-right: 8px }",
        );
        assert_eq!((clock.margin.top, clock.margin.right), (2, 8));

        let message = problem("panel > clock { padding: 1px 2px 3px 4px 5px; }");
        assert!(message.contains("one to four"), "{message}");
        let message = problem("panel > clock { margin-top: 1px 2px; }");
        assert!(message.contains("one size for a side"), "{message}");
        let message = problem("panel > clock { padding: 1px wide; }");
        assert!(message.contains("`wide` is not a size"), "{message}");
        let message = problem("panel > clock { margin: 65px; }");
        assert!(message.contains("from 0px to 64px"), "{message}");
    }

    #[test]
    fn a_border_may_be_given_all_at_once_for_every_side_or_for_one() {
        let task = styled(Part::Task, "panel > task { border: 2px solid red; }");
        assert_eq!(task.border, Edges::all(line(RED, 2)));
        let task = styled(Part::Task, "panel > task { border: rgb(255, 0, 0) 3px; }");
        assert_eq!(task.border, Edges::all(line(RED, 3)));
        let task = styled(
            Part::Task,
            "panel > task { border: 2px solid red; border-top: none; }",
        );
        assert_eq!((task.border.top.width, task.border.left.width), (0, 2));
        let task = styled(Part::Task, "panel > task { border-left: 5px solid #f00; }");
        assert_eq!(task.border.left, line(RED, 5));
        assert_eq!(task.border.right.width, 0);
        let task = styled(
            Part::Task,
            "panel > task { border: 1px solid red; border-right-width: 6px; border-top: hidden; }",
        );
        assert_eq!(task.border.right, line(RED, 6));
        assert_eq!(task.border.top, line(RED, 0));
        // Naming only the kind of line changes nothing.
        assert_eq!(
            styled(Part::Task, "panel > task { border: solid; }"),
            Theme::default().style(Part::Task, States::NONE)
        );

        let message = problem("panel > task { border: 99px solid red; }");
        assert!(message.contains("from 0px to 16px"), "{message}");
        let message = problem("panel > task { border: 1px dotted red; }");
        assert!(message.contains("`dotted` is not a color"), "{message}");
    }

    #[test]
    fn an_outline_is_given_all_at_once_or_a_property_at_a_time() {
        let task = styled(Part::Task, "panel > task { outline: 2px solid red; }");
        assert_eq!((task.outline, task.outline_offset), (line(RED, 2), 0));
        let task = styled(
            Part::Task,
            "panel > task { outline: red 3px; outline-offset: 4px; outline-width: 1px; }",
        );
        assert_eq!((task.outline, task.outline_offset), (line(RED, 1), 4));
        let task = styled(
            Part::Task,
            "panel > task { outline-color: red; outline-width: 2px; outline: none; }",
        );
        assert_eq!(task.outline, line(RED, 0));
        assert_eq!(task.border, Edges::all(Line::NONE), "it is no border");

        let message = problem("panel > task { outline-offset: 17px; }");
        assert!(message.contains("from 0px to 16px"), "{message}");
        let message = problem("panel > task { outline-top: 1px solid red; }");
        assert!(message.contains("is not a property"), "{message}");
        let message = problem("panel > task { outline: 1px dashed red; }");
        assert!(message.contains("`dashed` is not a color"), "{message}");
    }

    #[test]
    fn what_the_keyboard_is_on_has_a_ring_of_the_accent_a_little_way_out() {
        let theme = Theme::default();
        let on = States::NONE.with(State::Focused);
        for states in [on, on.with(State::Active)] {
            let button = theme.style(Part::QuestionButton, states);
            assert_eq!(button.outline, line(ACCENT, 2));
            assert_eq!(button.outline_offset, 2);
            assert_eq!(button.border, Edges::all(Line::NONE), "within it, nothing");
        }
        let off = theme.style(Part::QuestionButton, States::NONE);
        assert_eq!(off.outline.width, 0);
    }

    #[test]
    fn opacity_makes_everything_of_a_part_see_through() {
        let theme = Theme::parse(
            "panel { opacity: 0.5; border: 1px solid #fff; outline: 1px solid #fff; }",
        )
        .unwrap();
        let panel = theme.style(Part::Panel, States::NONE);
        // Of glass, half of the 84% it is.
        assert_eq!(panel.background.alpha, 107);
        assert_eq!(panel.color.alpha, 128);
        assert_eq!(panel.border.top.color, Color::rgba(255, 255, 255, 128));
        assert_eq!(panel.outline.color, Color::rgba(255, 255, 255, 128));
        // It is the part's alone.
        assert_eq!(theme.style(Part::Clock, States::NONE).color.alpha, 255);

        let panel = styled(
            Part::Panel,
            "panel { opacity: 50%; background: #ffffff80; }",
        );
        assert_eq!(panel.background.alpha, 64, "on top of the colour's own");
        let panel = styled(Part::Panel, "panel { opacity: 0; }");
        assert_eq!((panel.background.alpha, panel.color.alpha), (0, 0));
        let message = problem("panel { opacity: 2; }");
        assert!(message.contains("`2` is not an opacity"), "{message}");
    }

    #[test]
    fn sizes_outside_what_can_be_drawn_are_refused() {
        let cases = [
            ("window { border-width: 17px }", "from 0px to 16px"),
            ("window { border-radius: 65px }", "from 0px to 64px"),
            (
                "window > titlebar > tab { border-bottom-width: 99 }",
                "from 0px to 16px",
            ),
            ("window > titlebar { height: 8px }", "from 16px to 64px"),
            ("window > titlebar { height: 1.5px }", "in whole px"),
            ("window > titlebar { height: 2em }", "`2em` is not a size"),
            (
                "window > titlebar { height: -20px }",
                "`-20px` is not a size",
            ),
            ("panel > task { min-width: 5000px }", "from 0px to 4096px"),
            ("panel > task { max-width: wide }", "`wide` is not a size"),
            ("* { font-size: 200pt }", "from 6pt to 72pt"),
            ("* { font-size: 12px }", "in whole pt"),
            ("* { font-weight: 50 }", "`50` is not a font weight"),
            ("* { font-weight: heavy }", "`heavy` is not a font weight"),
            ("* { font-style: wobbly }", "`wobbly` is not a font style"),
            ("* { font-family: \"\" }", "needs a name"),
            ("* { font-family: Inter, , sans-serif }", "needs a name"),
            ("* { font-family: Inter, }", "needs a name"),
        ];
        for (stylesheet, expected) in cases {
            let message = problem(stylesheet);
            assert!(message.contains(expected), "{stylesheet}: {message}");
        }
        // As round as half the tallest a part is, and a launcher taller
        // than that rounded whole.
        let round = Theme::parse("launcher { border-radius: 64px }").unwrap();
        assert_eq!(round.style(Part::Launcher, States::NONE).radius, 64);
    }

    #[test]
    fn display_none_leaves_a_part_out_and_block_or_inline_put_it_back() {
        let key = |theme: &Theme| theme.style(Part::LauncherModeKey, States::NONE).displayed;
        assert!(key(&Theme::default()), "shown unless a theme says");
        let hidden = Theme::parse("launcher > modes > button > kbd { display: none; }").unwrap();
        assert!(!key(&hidden));
        for shown in ["block", "inline"] {
            let theme = format!(
                "launcher > modes > button > kbd {{ display: none }}\nlauncher > modes > button > kbd {{ display: {shown} }}"
            );
            assert!(key(&Theme::parse(&theme).unwrap()), "{shown}");
        }
        // Only on the part it is said of.
        assert!(hidden.style(Part::LauncherMode, States::NONE).displayed);
        let message = problem("launcher > modes > button > kbd { display: flex; }");
        assert!(message.contains("`flex` is not a display"), "{message}");
    }

    #[test]
    fn a_property_that_takes_no_side_is_not_one_with_a_side() {
        for stylesheet in [
            "window > titlebar > tab { color-left: #fff; }",
            "window > titlebar > tab { height-top: 20px; }",
            "window > titlebar > tab { border-top-left-radius: 4px; }",
            "window > titlebar > tab { font-size-bottom: 12pt; }",
        ] {
            let message = problem(stylesheet);
            assert!(
                message.contains("is not a property"),
                "{stylesheet}: {message}"
            );
        }
    }

    #[test]
    fn a_mistake_is_reported_where_it_was_written() {
        assert_eq!(
            problem("window > titlebar > tab {\n  colour: #fff;\n}"),
            format!("2:3: `colour` is not a property; the properties are {PROPERTIES}")
        );
        assert!(
            problem("window > titlebar > tab {\n  color: banana;\n}")
                .starts_with("2:10: `banana` is not a color")
        );
        assert_eq!(
            problem("panel > clock { color: var(--nope); }"),
            "1:24: there is no variable `--nope`"
        );
        assert_eq!(
            problem("panel > clock { color: var(--accent; }"),
            "1:24: this `var(` is never closed with `)`"
        );
        assert!(problem("gadget { }").starts_with("1:1: `gadget` is no element of the desktop"));
        // What is written wrongly is said where it is, as what reaches
        // nothing is.
        assert!(problem("tab {\n  color").starts_with("2:8: expected `:` after `color`"));
    }

    #[test]
    fn a_bad_value_given_to_a_variable_is_reported_at_the_variable() {
        // The rule that uses it is a built-in one, which is not where the
        // mistake is.
        let message = problem("\n:root { --accent: banana; }");
        assert!(
            message.starts_with("2:19: `banana` is not a color"),
            "{message}"
        );
        let message =
            problem(":root { --mine: var(--gone); }\npanel > clock { color: var(--mine); }");
        assert_eq!(message, "1:17: there is no variable `--gone`");
        // A built-in variable put to a use it does not fit is the fault of
        // the rule that did so.
        let message = problem("\npanel > clock { height: var(--accent); }");
        assert!(
            message.starts_with("2:25: `#22d3ee` is not a size"),
            "{message}"
        );
    }

    #[test]
    fn variables_that_go_round_in_a_circle_are_refused() {
        let message =
            problem(":root { --a: var(--b); --b: var(--a); }\npanel > clock { color: var(--a) }");
        assert!(message.contains("stands for itself"), "{message}");
        assert!(message.starts_with("1:"), "{message}");
        // A long way round that does end is no circle.
        let chain = ":root { --a: #f00; --b: var(--a); --c: var(--b); --d: var(--c); }\n\
                     panel > clock { color: var(--d) }";
        assert_eq!(styled(Part::Clock, chain).color, RED);
    }

    #[test]
    fn a_value_that_grows_without_end_is_refused() {
        let long = "x".repeat(600);
        let stylesheet = format!(
            ":root {{ --long: {long}; --twice: var(--long) var(--long); }}\n\
             panel > clock {{ font-family: var(--twice); }}"
        );
        let message = problem(&stylesheet);
        assert!(message.contains("grows too long"), "{message}");
    }

    #[test]
    fn a_very_long_stylesheet_is_worked_out_all_the_same() {
        use std::fmt::Write;

        let mut stylesheet = String::from(":root {");
        for index in 0..5000 {
            write!(stylesheet, " --v{index}: #000;").unwrap();
        }
        stylesheet.push_str(" }\n");
        let everything = Part::ALL.map(Part::selector).join(", ");
        // As many rules naming every element as come to the most selectors
        // a stylesheet may have, 4,096, each using a variable of the 5000.
        let rules = 4096 / Part::ALL.len();
        for index in (0..5000).step_by(5000_usize.div_ceil(rules)) {
            writeln!(stylesheet, "{everything} {{ color: var(--v{index}); }}").unwrap();
        }
        stylesheet.push_str("panel > clock { color: #f00; }");
        let theme = Theme::parse(&stylesheet).unwrap();
        assert_eq!(theme.style(Part::Clock, States::NONE).color, RED);
        let menu = theme.style(Part::Menu, States::NONE);
        assert_eq!(menu.color, Color::rgb(0, 0, 0));
    }

    #[test]
    fn a_theme_equals_its_copies_and_others_that_work_out_the_same() {
        let theme = Theme::parse("panel > clock { color: #f00 }").unwrap();
        let copy = theme.clone();
        assert_eq!(theme, copy);
        assert_eq!(theme, Theme::parse("panel > clock{color:red;}").unwrap());
        assert_ne!(
            theme,
            Theme::parse("panel > clock { color: #f01 }").unwrap()
        );
    }

    #[test]
    fn a_problem_without_a_place_is_just_what_is_wrong() {
        let error = ThemeError {
            position: None,
            message: "something".to_owned(),
        };
        assert_eq!(error.to_string(), "something");
        let source: &dyn std::error::Error = &error;
        assert!(source.source().is_none());
    }

    #[test]
    fn a_theme_that_could_not_be_worked_out_draws_nothing_rather_than_fail() {
        let empty = Theme {
            table: Arc::new(Table::default()),
        };
        assert_eq!(empty.style(Part::Clock, States::NONE), Style::NONE);
        assert_eq!(empty.font(Part::Clock, States::NONE), &Font::default());
    }
}
