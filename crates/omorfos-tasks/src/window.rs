//! The task manager's window (ADR 138): what it holds and what each key,
//! each move of the pointer and each reading does to it, and what it
//! draws of that, as a picture.
//!
//! Its pane knows nothing of Wayland: [`TaskWindow`] hands it the window's
//! events, the readings and the time, and puts what it paints on the
//! window. What it does that is not about the window, it has the core both
//! faces share do, which the terminal's face wraps as well.
//!
//! Along its top, under the titlebar the compositor draws, are the button
//! that folds the sidebar away, the search, Hold and the View menu
//! (ADR 128, ADR 138). Under them, at
//! the left, is the sidebar of its two views, Processes and Resources,
//! which folds away, and beside it the view shown: in the view of the
//! processes, a head of figures, a tile each, then the table of processes,
//! and at its foot what has just happened and End task; in the view of the
//! resources, its graphs, featured first and then those under More, in a
//! list that scrolls, one to a row or as many as the width holds, as the
//! View menu chooses. The keyboard goes round them in that order with Tab.
//! A process
//! is ended only once a question drawn in the window itself has been
//! answered, and only by what was meant for it (ADR 111).

use std::hash::RandomState;
use std::time::Duration;

use omorfos_config::{Edges, Part, State, States, Theme};
use omorfos_i18n::{Value, Words};
use omorfos_shell::tooltip::Resting;
use omorfos_shell::typing::Key;
use omorfos_shell::window::{Ground, Pointer};
use omorfos_ui::field::{self, Edit, Field, Reach, Way};
use omorfos_ui::question::{self, Asked, Line};
use omorfos_ui::scrolling::Shades;
use omorfos_ui::table::{self, Hit, Holds, Keyed, Viewing};
use omorfos_ui::{
    Answering, Area, BUTTON_POINTING, Canvas, Held, Pointing, Scale, Text, button_look, chart,
    inset, menu, sidebar,
};

use crate::end::{Answer, Ending, Question};
use crate::face::format;
use crate::model::{Column, LONGEST, Order};
use crate::process::Id;
use crate::readings::Look;
use crate::watch::{Elapsed, Keys, Watch};
use omorfos_icons::{Icons, Sign};
use signs::SIGN;

mod client;
mod figures;
mod resources;
mod side;
mod signs;
mod tiles;
mod told;
mod view;

pub(crate) use client::run;
pub use client::{Failure, Setup, TaskWindow};
pub use told::{MenuRow, On, Told};

/// The room between two of the window's controls, in units of layout; the
/// room round them all is the theme's, [`Pane::room`].
const GAP: u32 = 8;

/// The room between a sign and its words, as between an icon and its
/// label (DESIGN.md, "tight").
const TIGHT: u32 = 4;

/// How many rows of the table the window has room for at the least, under
/// its head of figures, as its least height is worked out.
const ROWS_AT_LEAST: u32 = 3;

/// How wide the question is at the most, in units of layout.
const QUESTION: u32 = 420;

/// The left button of a mouse, as Linux numbers it.
const LEFT_BUTTON: u32 = 0x110;

/// Page Up and Page Down, as the compositor numbers them, which type
/// nothing and so are told only by their numbers.
const PAGE_UP: u32 = 104;
const PAGE_DOWN: u32 = 109;

/// The question's buttons, by their places: the one that keeps the process
/// running, where the keyboard starts, and the one that ends it.
const KEEP: usize = 0;
const END: usize = 1;

/// The columns of the table, in their order: the name first, as what a
/// process is known by, which is never left out; the user left out first
/// where the window is narrow, and the number second.
const COLUMNS: [(Column, &str, Holds, u32, Option<u8>); 5] = [
    (Column::Name, "column-name", Holds::Words, 160, None),
    (Column::User, "column-user", Holds::Words, 96, Some(0)),
    (
        Column::Processor,
        "column-processor",
        Holds::Figures,
        104,
        None,
    ),
    (Column::Memory, "column-memory", Holds::Figures, 104, None),
    (Column::Number, "column-number", Holds::Figures, 88, Some(1)),
];

/// What the window shows beside its sidebar, as the sidebar chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum View {
    /// The head of figures and the table of processes, where it starts.
    Processes,
    /// The graphs of the machine.
    Resources,
}

impl View {
    /// The views, by their places among the sidebar's entries.
    const ALL: [Self; 2] = [Self::Processes, Self::Resources];
}

/// How the graphs of the resources are laid out, as the View menu chooses;
/// kept while the window is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Layout {
    /// One to a row.
    List,
    /// As many to a row as the width holds, each as wide as the theme's
    /// `chart` at the least, where it starts; the list where only one fits,
    /// the choice kept, which the View menu then says (ADR 138).
    Grid,
}

impl Layout {
    /// The layouts, by their places among the View menu's rows.
    const ALL: [Self; 2] = [Self::List, Self::Grid];
}

/// How often the machine is read, as the View menu chooses: every
/// second, unless another is chosen, kept while the window is open
/// (ADR 139).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum Pace {
    /// Every second.
    #[default]
    One,
    /// Every two seconds.
    Two,
    /// Every five seconds.
    Five,
}

impl Pace {
    /// The paces, by their places among the View menu's rows of them.
    const ALL: [Self; 3] = [Self::One, Self::Two, Self::Five];

    /// How many seconds there are between readings.
    const fn seconds(self) -> u8 {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Five => 5,
        }
    }

    /// How long there is between readings.
    pub(crate) fn every(self) -> Duration {
        Duration::from_secs(u64::from(self.seconds()))
    }
}

/// How the graphs of the resources are shown, as the View menu's Show as
/// tables chooses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Shown {
    /// As graphs, where it starts.
    Graphs,
    /// Each as a table of its readings, in its place.
    Tables,
}

/// Where the keyboard is in the window, as Tab goes round it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    /// The button that folds the sidebar away, or opens it.
    Fold,
    /// The search.
    Search,
    /// The entries of the sidebar, one stop, open or folded to its strip.
    Sidebar,
    /// Hold.
    Hold,
    /// The View button, and its menu while it is open.
    View,
    /// The table of processes, where it starts: what is typed there is
    /// searched for, the keyboard staying on it.
    List,
    /// End task, which Tab passes by while it can end nothing.
    End,
    /// A graph of the resources, by its place among them, or its table.
    Chart(usize),
}

/// Whose the moment pointed at on the graphs is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum By {
    /// The pointer's: the reading it is nearest on the graph it is over.
    Pointer,
    /// The keyboard's, until the pointer moves.
    Keys,
}

/// What a press of the pointer went down on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    Search,
    /// The button that folds the sidebar away, or opens it.
    Fold,
    /// An entry of the sidebar, by its place among them.
    Entry(usize),
    /// The sidebar, off its entries.
    Sidebar,
    Hold,
    /// The View button.
    View,
    /// The View menu, open: the row by its place, or none of them.
    Menu(Option<usize>),
    Table(Option<Hit>),
    End,
    /// A graph, by its place among them, and the reading pointed at in it,
    /// where one is.
    Chart(usize, Option<usize>),
    /// The list of graphs, off any of them.
    Resources,
    /// One of the question's buttons, or none of them.
    Question(Option<usize>),
    Nothing,
}

impl Target {
    /// The question's button it is, if it is one.
    const fn question_button(self) -> Option<usize> {
        match self {
            Self::Question(on) => on,
            _ => None,
        }
    }

    /// The shape the pointer takes over it, as the widget it is says
    /// (DESIGN.md, "The pointer"): every part of the window is here, so
    /// that a part added cannot be left without one.
    const fn pointing(self) -> Pointing {
        match self {
            Self::Search => field::POINTING,
            Self::Entry(_) | Self::Sidebar => sidebar::POINTING,
            Self::Fold | Self::Hold | Self::View | Self::End | Self::Question(_) => BUTTON_POINTING,
            Self::Menu(_) => menu::POINTING,
            Self::Table(_) => table::POINTING,
            Self::Chart(..) => chart::POINTING,
            Self::Resources | Self::Nothing => Pointing::Arrow,
        }
    }
}

/// Where everything of the window is, in units of layout from its top
/// left corner, as it was last painted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The search.
    pub search: Area,
    /// The button that folds the sidebar away, or opens it.
    pub fold: Area,
    /// The sidebar, where it is seen: beside the content, or over it while
    /// the keyboard is in it, folded away; nothing otherwise.
    pub sidebar: Area,
    /// The sidebar's entries, where it is seen: Processes, then Resources.
    pub views: Vec<Area>,
    /// Hold.
    pub hold: Area,
    /// The View button.
    pub view: Area,
    /// The View menu, while it is open.
    pub menu: Option<Area>,
    /// The tiles shown, in their order: of the head of figures, in the view
    /// of the processes; of each graph in sight, as [`Places::charts`]
    /// lists them, in the other.
    pub tiles: Vec<Area>,
    /// The line under the tiles, of what the machine has just done that
    /// matters and of what it does not say; nothing in the other view.
    pub notes: Area,
    /// The list of graphs, in the view of the resources; nothing in the
    /// other.
    pub list: Area,
    /// Each graph in sight, by its place among them, and where it is,
    /// within the list.
    pub charts: Vec<(usize, Area)>,
    /// How far down the list the first in sight is, and how long the list
    /// is, which its bar and shades say; nothing in the other view.
    pub reach: (u32, u32),
    /// The table, its headings along its top; nothing in the view of the
    /// resources.
    pub table: Area,
    /// The top of its first row, and how tall each row is.
    pub rows: (i32, u32),
    /// The bar along the window's foot, in the view of the processes;
    /// nothing in the other.
    pub foot: Area,
    /// What has just happened, or the hint of what to do, in the foot.
    pub said: Area,
    /// End task.
    pub end: Area,
    /// Where what a reading changes is painted: in the view of the
    /// processes, the head of figures, its notes, the table, and the foot,
    /// End task in it, which can be pressed only while what is chosen is
    /// running; in the other, inside each tile in sight, from its head to
    /// its graph's foot, and what the list says between them (ADR 139).
    pub readings: Vec<Area>,
    /// The question, where one is asked: the box, and its two buttons,
    /// the one that keeps the process running first.
    pub question: Option<(Area, [Area; 2])>,
}

/// How the window was last used, which says whether what the keyboard is
/// on is ringed, but for the search, which is ringed whenever it has it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Used {
    /// Not by the keyboard: nothing has been pressed since the window
    /// opened, or the pointer was pressed after the last key.
    Otherwise,
    /// By the keyboard: a key that does something was pressed since the
    /// pointer was last pressed.
    Keyboard,
}

/// A button of the window: its words, the sign before them, if it has
/// one, and whether it ends something, so that its words are in the colour
/// of danger while it can.
struct Button<'a> {
    label: &'a str,
    sign: Option<Sign>,
    danger: bool,
}

/// A question being asked: the process it holds, how it is being
/// answered, and where it is, once it has been laid out.
#[derive(Debug)]
struct Asking {
    question: Question,
    answering: Answering<Duration, 2>,
    /// Where it is, and where its buttons are within it.
    laid: Option<(Area, question::Laid<2>)>,
    /// The button the pointer is over, if it is over one.
    hovered: Option<usize>,
}

/// How the rows of the table in sight were last painted, so that a reading
/// paints again only those whose look it changed (ADR 139).
#[derive(Debug, Default)]
struct Seen {
    /// Where the table is, and the top of its first row and how tall each
    /// row is.
    table: (Area, (i32, u32)),
    /// How many rows it had, and the first of them in sight.
    rows: (usize, usize),
    /// How each row in sight looked, from the first down, as
    /// [`table::looks`] says.
    looks: Vec<u64>,
}

/// Where a window is to be painted again, as it changed since it was last
/// painted (ADR 139).
#[derive(Debug)]
enum Changes {
    /// In `parts`, in units, where nothing changed elsewhere: the moment on
    /// the graphs, the table or the list of graphs scrolled, a reading
    /// taken; `untold` where some of them have not yet been asked of it,
    /// and `read` where a reading was taken, which may lay it out otherwise
    /// than where the readings were.
    In {
        parts: Vec<Area>,
        untold: bool,
        read: bool,
    },
    /// All of it.
    Whole,
}

impl Changes {
    /// Nothing changed.
    const fn none() -> Self {
        Self::In {
            parts: Vec::new(),
            untold: false,
            read: false,
        }
    }
}

/// The window's content: the processes, as [`Watch`] has them, and what
/// the user is doing with them there.
#[derive(Debug)]
pub(crate) struct Pane {
    pub(crate) watch: Watch,
    theme: Theme,
    words: Words,
    text: Text,
    /// The shades at the edges of its lists, made once for each size.
    shades: Shades,
    /// How the rows of the table were last painted.
    seen: Seen,
    /// What the looks of its rows are hashed with, its own, so that no
    /// process can be named to look as another row did.
    keys: RandomState,
    /// The signs it draws beside its words, as they are drawn.
    icons: Icons,
    /// What is searched for, as typed.
    search: Field,
    /// Where the keyboard is.
    pub(crate) focus: Stop,
    /// Whether the window has the keyboard.
    focused: bool,
    /// What the window stands on, as it says: its titlebar's glass, solid
    /// where nothing behind it is blurred (ADR 138).
    ground: Ground,
    /// How the window was last used: what the keyboard is on is ringed
    /// only while that is by the keyboard, but the search, a field that
    /// takes typing (DESIGN.md, Focus).
    used: Used,
    /// What the table is showing.
    viewing: Viewing,
    /// The headings of the columns, in the user's language, and how wide
    /// each column is at the least: as its caller says, or as its heading
    /// needs to be drawn whole, if that is wider.
    headings: [(String, u32); 5],
    /// The table's rows, made again when the processes change.
    rows: Vec<table::Row>,
    /// The process of each row as it was last painted, which a press on
    /// it chooses, wherever a reading since has put its row (ADR 138).
    painted: Vec<Id>,
    /// What the table says where it has no rows.
    nothing: String,
    /// What a row whose process has ended says of it.
    ended: String,
    /// Whether the rows are to be made again.
    stale_rows: bool,
    /// Where the pointer is over the window, if it is, and what of it it
    /// is over.
    pointer: Option<(i32, i32)>,
    hovered: Target,
    /// The moment pointed at on the graphs, by its place among the readings
    /// kept, which every graph lines up with: the reading the pointer is
    /// nearest on whichever graph it is over, or as the keys moved it; the
    /// same on every graph shown (ADR 138).
    moment: Option<usize>,
    /// Whose the moment is: the keyboard's where a key moved it or put it
    /// away since the pointer last moved, came or went, though the pointer
    /// rests on a graph.
    moment_by: By,
    /// What its left button went down on, while it is down.
    pressed: Option<Target>,
    /// The question asked, if one is.
    asking: Option<Asking>,
    /// Where everything was last painted, and the table's own layout.
    laid: Option<(Places, table::Laid)>,
    /// Whether anything shown has changed since it was last painted.
    stale: bool,
    /// Where it is to be painted again, as it changed since it was last
    /// painted.
    changes: Changes,
    /// The window as it was last painted, kept to be painted again only
    /// where it changed.
    picture: Option<Canvas>,
    /// The view shown, and its entries' words and what the sidebar shows.
    view: View,
    views: [String; 2],
    sidebar: sidebar::Viewing,
    /// Where the sidebar and its entries were last painted, nowhere before
    /// the window first is; whether it is
    /// folded, as its button says, and kept while the window is open; how
    /// wide the window was last laid out, which says whether there is room
    /// for it open beside the content; where its button opened it over the
    /// content, there being none, where the keyboard was before, to go back
    /// to as it folds back; and how wide it is as it folds and opens, and
    /// how wide it was last painted.
    sidebar_laid: sidebar::Laid,
    fold: side::Fold,
    width: u32,
    overlay: Option<Stop>,
    slide: sidebar::Slide,
    slid: u32,
    /// Which tooltip the pointer rests on, or the keyboard rings, and is
    /// shown or waited for; and the one last painted, and where.
    resting: Resting<side::Tip>,
    tip_laid: Option<(side::Tip, Area)>,
    /// The time, as last told, which what slides is drawn at.
    now: Duration,
    /// What the head of figures says, and the graphs of the resources,
    /// each made again at a reading shown while its view is, and how many
    /// readings had been shown when it was last made, and of the graphs
    /// how many were kept then; and when each reading kept was taken,
    /// which they line up with.
    head: figures::Head,
    resources: figures::Resources,
    taken: Vec<Duration>,
    /// What is written at the top and foot of each graph's axis of the
    /// figure, by its place among them, written once a reading.
    axes: Vec<(String, String)>,
    head_of: Option<u32>,
    resources_of: Option<(u32, usize)>,
    /// The table of each graph's readings, by its place among them, and
    /// which of the graphs and the tables is shown; and the rows of each
    /// table, made as it is first shown after its readings change.
    chart_tables: Vec<Viewing>,
    chart_rows: Vec<Option<resources::Rows>>,
    shown: Shown,
    /// How the graphs are laid out, and how often the machine is read, as
    /// chosen, and the words of the View menu's rows: List, Grid and Show
    /// as tables, why Grid takes nothing where two graphs cannot stand side
    /// by side, and each pace; and the menu, while it is open, and where it
    /// was last painted.
    layout: Layout,
    pace: Pace,
    menu_labels: [String; 7],
    menu: Option<menu::Viewing>,
    menu_laid: Option<(Area, menu::Laid)>,
    /// The first row of the list of graphs in sight, what the wheel has turned
    /// that is not yet one, and the layout of each graph in sight.
    first: usize,
    wheeled: f64,
    charts_laid: Vec<(usize, chart::Laid)>,
    /// What is written at the oldest and newest ends of a graph's axis of
    /// time.
    times: (String, String),
}

/// The headings of the columns in `words`, and how wide each column is at
/// the least: as [`COLUMNS`] says, or as its heading needs to be drawn
/// whole in `theme`, measured by `text`, if that is wider.
fn headings(text: &mut Text, theme: &Theme, words: &Words) -> [(String, u32); 5] {
    COLUMNS.map(|(_, message, _, least, _)| {
        let heading = words.say(message, &[]);
        let needs = table::heading_needs(text, theme, &heading);
        (heading, least.max(needs))
    })
}

impl Pane {
    /// A window over `watch`, drawn as `theme` says and in `words`.
    pub(crate) fn new(watch: Watch, theme: Theme, words: Words) -> Self {
        // It draws nothing secret, and the same words each time it is
        // painted (ADR 139).
        let mut text = Text::keeping();
        let headings = headings(&mut text, &theme, &words);
        let ended = words.say("window-ended", &[]);
        let views = ["window-processes", "window-resources"].map(|view| words.say(view, &[]));
        let [one, two, five] = Pace::ALL.map(|pace| {
            let seconds = Value::Number(i64::from(pace.seconds()));
            words.say("window-every", &[("seconds", seconds)])
        });
        let [list, grid, tables, narrow] = [
            "window-list",
            "window-grid",
            "window-show-tables",
            "window-grid-narrow",
        ]
        .map(|row| words.say(row, &[]));
        let menu_labels = [list, grid, tables, narrow, one, two, five];
        let times = (
            words.say("chart-oldest", &[]),
            words.say("readout-now", &[]),
        );
        let slide = sidebar::Slide::new(&theme);
        Self {
            view: View::Processes,
            views,
            sidebar: sidebar::Viewing::default(),
            sidebar_laid: sidebar::Laid::default(),
            fold: side::Fold::Open,
            width: 0,
            overlay: None,
            slide,
            slid: slide.width(Duration::ZERO),
            resting: Resting::new(),
            tip_laid: None,
            now: Duration::ZERO,
            head: figures::Head::default(),
            resources: figures::Resources::default(),
            taken: Vec::new(),
            axes: Vec::new(),
            head_of: None,
            resources_of: None,
            chart_tables: Vec::new(),
            chart_rows: Vec::new(),
            shown: Shown::Graphs,
            layout: Layout::Grid,
            pace: Pace::default(),
            menu_labels,
            menu: None,
            menu_laid: None,
            first: 0,
            wheeled: 0.0,
            charts_laid: Vec::new(),
            times,
            watch,
            theme,
            words,
            text,
            shades: Shades::default(),
            seen: Seen::default(),
            keys: RandomState::new(),
            icons: Icons::default(),
            search: Field::new(LONGEST),
            focus: Stop::List,
            focused: false,
            ground: Ground::default(),
            used: Used::Otherwise,
            viewing: Viewing::default(),
            headings,
            rows: Vec::new(),
            painted: Vec::new(),
            nothing: String::new(),
            ended,
            stale_rows: true,
            pointer: None,
            hovered: Target::Nothing,
            moment: None,
            moment_by: By::Pointer,
            pressed: None,
            asking: None,
            laid: None,
            stale: true,
            changes: Changes::Whole,
            picture: None,
        }
    }

    /// Takes a reading, each part made `elapsed` after the last.
    pub(crate) fn take(&mut self, (reading, system): Look, elapsed: impl Into<Elapsed>) {
        // While everything is held, nothing shown changes; otherwise only
        // where a reading is shown, as last painted (ADR 139).
        if self.watch.take(reading, system, elapsed) {
            self.stale_rows = true;
            let places = self.laid.as_ref().map(|(places, _)| places);
            match places.map(|places| places.readings.clone()) {
                Some(readings) if !readings.is_empty() => self.changed_by(readings, true),
                _ => self.changed(),
            }
        }
    }

    /// Whether anything shown has changed since this was last asked.
    pub(crate) fn stale(&mut self) -> bool {
        let stale = std::mem::take(&mut self.stale);
        if stale {
            self.changes = Changes::Whole;
        }
        let untold = match &mut self.changes {
            Changes::In { untold, .. } => std::mem::take(untold),
            Changes::Whole => false,
        };
        stale | untold
    }

    /// Takes in that what is shown changed in `areas`, in units, alone, to
    /// be painted again there; or, where it is to be painted whole, that it
    /// changed.
    fn changed_in(&mut self, areas: impl IntoIterator<Item = Area>) {
        self.changed_by(areas, false);
    }

    /// As [`Self::changed_in`], by a reading where `reading`.
    fn changed_by(&mut self, areas: impl IntoIterator<Item = Area>, reading: bool) {
        match &mut self.changes {
            Changes::In {
                parts,
                untold,
                read,
            } => {
                let was = parts.len();
                parts.extend(areas);
                *untold |= parts.len() > was;
                *read |= reading;
            }
            Changes::Whole => self.stale = true,
        }
    }

    /// The rows, and the choice, are to be shown anew.
    fn changed(&mut self) {
        self.stale_rows = true;
        self.stale = true;
    }

    /// Whether the window has the keyboard, at `now`: given back while a
    /// question is asked, what gives in it waits again, as it did when it
    /// was first shown (ADR 111).
    pub(crate) fn focus_window(&mut self, focused: bool, now: Duration) {
        self.now = now;
        if focused && !self.focused {
            self.back(now);
        }
        // The menu goes with the keyboard, as a popup does.
        if !focused {
            self.close_menu();
        }
        self.focused = focused;
        self.stale = true;
    }

    /// Takes in `theme` in place of the one it was drawn in, as the
    /// configuration it follows changed while it is open, edited or as
    /// the scheme turns by the sun: painted anew in it, so that it stays
    /// one sheet with its titlebar, which the compositor draws in it too
    /// (ADR 138); and what was measured in the one before, its headings'
    /// least widths, measured again. The sidebar slides as far, and over as
    /// long, as it did, and the window is kept to the least it asked for as
    /// it opened, until it is opened again.
    pub(crate) fn retheme(&mut self, theme: Theme) {
        self.headings = headings(&mut self.text, &theme, &self.words);
        self.theme = theme;
        self.changed();
    }

    /// Takes in what the window stands on, `ground`, as it says: painted
    /// anew where that changed.
    pub(crate) fn stand_on(&mut self, ground: Ground) {
        self.stale |= ground != self.ground;
        self.ground = ground;
    }

    /// Takes in that the user is back, at `now`: after being away for as
    /// long as the screens take to go off, as the compositor says, or to
    /// the window given the keyboard again. A question asked waits again,
    /// as the click or key that woke the screens, or that was meant for
    /// what had the keyboard, was not meant for it (ADR 138, ADR 111).
    pub(crate) fn back(&mut self, now: Duration) {
        self.asking
            .iter_mut()
            .for_each(|asking| asking.answering.again(now));
    }

    /// Takes in that what was painted is on the screen at `now`: a question
    /// asked is shown from then on.
    pub(crate) fn shown(&mut self, now: Duration) {
        let asked = self.asking.as_mut().filter(|asking| asking.laid.is_some());
        if let Some(asking) = asked {
            asking.answering.shown(now);
        }
    }

    /// Does what the key that went down, `key`, does, the compositor
    /// numbering it `code`, at `now`. Returns whether it closes the window.
    pub(crate) fn key(&mut self, key: &Key, code: u32, now: Duration) -> bool {
        // Whatever is up, as where no titlebar is drawn for the window
        // there is no other way to close it (ADR 138); a question left
        // unanswered ends nothing.
        if *key == Key::Close {
            return true;
        }
        self.key_down(key, code, now);
        false
    }

    /// Does what `key`, numbered `code`, does going down at `now`, but
    /// closing the window; and shows the tooltip of what it leaves the
    /// keyboard on, if that has one, or puts one shown away at Escape,
    /// which then does nothing else (DESIGN.md, Keys).
    fn key_down(&mut self, key: &Key, code: u32, now: Duration) {
        self.now = now;
        if *key == Key::Escape && self.asking.is_none() && self.put_tip_away() {
            return;
        }
        self.key_act(key, code);
        if self.used == Used::Keyboard {
            self.ring_tip();
        }
    }

    /// Does what `key`, numbered `code`, does going down.
    fn key_act(&mut self, key: &Key, code: u32) {
        let now = self.now;
        // A key that does something, a modifier alone not, brings the ring
        // to what the keyboard is on.
        if self.used == Used::Otherwise && *key != Key::Nothing {
            self.used = Used::Keyboard;
            self.stale = true;
        }
        // Drawn again only where what it does changes something shown.
        if let Some(asking) = self.asking.as_mut() {
            let was = asking.answering.focus();
            let held = held(key, code);
            let answered = held.and_then(|held| asking.answering.key(code, held, true, now));
            self.stale |= asking.answering.focus() != was;
            self.answered(answered);
            return;
        }
        self.stale |= self.watch.said.take().is_some();
        // Enter or Space presses the button the keyboard is on.
        let pressing = matches!(key, Key::Enter) || *key == Key::Typed(" ".to_owned());
        if self.menu_key(key, pressing) {
            return;
        }
        match key {
            Key::Next => return self.tab(true),
            Key::Previous => return self.tab(false),
            _ => {}
        }
        // g, as in the terminal, shows the graphs as tables, or as graphs
        // again, wherever in their view the keyboard is but the search.
        let graphs = matches!(key, Key::Typed(typed) if typed.eq_ignore_ascii_case("g"));
        if graphs && self.view == View::Resources && self.focus != Stop::Search {
            return self.show_tables();
        }
        match self.focus {
            Stop::Search => self.search_key(key),
            Stop::Sidebar => self.sidebar_key(key, pressing),
            Stop::View => self.view_key(key, pressing),
            Stop::List => self.list_key(key, code),
            Stop::Chart(place) => self.chart_key(place, key, code),
            Stop::Fold if pressing => self.fold(),
            Stop::Hold if pressing => self.hold(),
            Stop::End if pressing => self.ask(),
            Stop::Fold | Stop::Hold | Stop::End => {}
        }
    }

    /// Lays out the graphs as the View menu's row at `place` says, the
    /// list from its top.
    fn arrange(&mut self, place: usize) {
        let layout = Layout::ALL.get(place).copied().unwrap_or(Layout::List);
        if layout != self.layout {
            self.layout = layout;
            self.first = 0;
            self.stale = true;
        }
    }

    /// Shows `view`, as its entry of the sidebar chosen does: its list of
    /// graphs from the top; and the order of the processes let go, as the
    /// pointer is over them no longer.
    fn show(&mut self, view: View) {
        let place = View::ALL.iter().position(|each| *each == view);
        self.sidebar.choose(place.unwrap_or(0));
        if view == self.view {
            return;
        }
        self.view = view;
        self.first = 0;
        self.stale = true;
        self.close_menu();
        self.put_away_pointed();
        self.hovered = Target::Nothing;
        self.sync_figures();
        // A stop of the other view, as the list after a press on an entry,
        // gives the keyboard to the sidebar.
        if !self.stops().contains(&self.focus) {
            self.focus = Stop::Sidebar;
        }
        if self.watch.tasks.order_held() {
            self.watch.tasks.hold_order(false);
            self.changed();
        }
    }

    /// Reads at the pace at `place` among the View menu's rows of them.
    fn pace_at(&mut self, place: usize) {
        self.pace = Pace::ALL.get(place).copied().unwrap_or_default();
        self.stale = true;
    }

    /// How often the machine is to be read, as chosen.
    pub(crate) const fn pace(&self) -> Pace {
        self.pace
    }

    /// Shows the graphs' readings as tables, each in its graph's place, or
    /// the graphs again.
    fn show_tables(&mut self) {
        self.shown = match self.shown {
            Shown::Graphs => Shown::Tables,
            Shown::Tables => Shown::Graphs,
        };
        self.stale = true;
    }

    /// Takes the key the compositor numbers `code` going up, at `now`: what
    /// answers a question does as it is let go.
    pub(crate) fn released(&mut self, code: u32, now: Duration) {
        let Some(asking) = self.asking.as_mut() else {
            return;
        };
        let was = asking.answering.focus();
        let answered = asking.answering.key(code, Held::Other, false, now);
        self.stale |= asking.answering.focus() != was;
        self.answered(answered);
    }

    /// Does what the pointer did, at `now`.
    pub(crate) fn pointer(&mut self, pointer: Pointer, now: Duration) {
        self.now = now;
        match pointer {
            // The pointer moving takes the moment back from the keyboard.
            Pointer::Entered(x, y) | Pointer::Moved(x, y) => {
                self.pointer = Some((omorfos_shell::whole(x), omorfos_shell::whole(y)));
                self.moment_by = By::Pointer;
                self.hover();
            }
            Pointer::Left => {
                self.pointer = None;
                self.moment_by = By::Pointer;
                self.hover();
            }
            Pointer::Button {
                button: LEFT_BUTTON,
                pressed,
            } => self.click(pressed, now),
            Pointer::Scrolled { down, .. } => self.scroll(down),
            Pointer::Button { .. } => {}
        }
    }

    /// Takes in where the pointer is now: what it is over is lit, and while
    /// it is over the table's rows the order of the rows is held, so that nothing
    /// moves between aiming at a row and pressing (ADR 138).
    fn hover(&mut self) {
        let target = self.target();
        // Drawn again only where what it is over is another part, or row;
        // over the list of graphs, only where the moment changes, and
        // there only where it is marked.
        let graphs = matches!(
            (target, self.hovered),
            (
                Target::Chart(..) | Target::Resources,
                Target::Chart(..) | Target::Resources
            )
        );
        self.stale |= !graphs && target != self.hovered;
        // The moment is the reading the pointer is nearest on the graph it
        // is over, and none off them, but where the keyboard has it.
        if self.moment_by == By::Pointer {
            let moment = match target {
                Target::Chart(_, pointed) => pointed,
                _ => None,
            };
            if moment != self.moment {
                let marked = [self.marks(self.moment), self.marks(moment)];
                self.changed_in(marked.into_iter().flatten());
                self.stale |= !graphs;
            }
            self.moment = moment;
        }
        self.sidebar.pointer = match target {
            Target::Entry(place) => Some(place),
            _ => None,
        };
        self.menu_hover(target);
        self.rest_on(target);
        self.hovered = target;
        let hovered = target.question_button();
        if let Some(asking) = self.asking.as_mut() {
            asking.hovered = hovered;
        }
        // A heading is aimed at to sort by, not at a row: the order it
        // asks for is kept as readings come.
        let over = matches!(target, Target::Table(None | Some(Hit::Row(_))));
        self.viewing.pointer = if let Target::Table(hit) = target {
            hit
        } else {
            None
        };
        if over != self.watch.tasks.order_held() {
            self.watch.tasks.hold_order(over);
            self.changed();
        }
    }

    /// Puts the moment away where it is the pointer's, not the keyboard's,
    /// as what the pointer was over goes from under it: painted again by
    /// whoever does it, as what else changed with it says.
    fn put_away_pointed(&mut self) {
        if self.moment_by == By::Pointer {
            self.moment = None;
        }
    }

    /// Takes the left button going down or up, at `now`: a row is chosen
    /// and a heading sorts by as it goes down; a button acts as it is let
    /// go over it (ADR 113); and in a question, only what was meant for it
    /// answers it (ADR 111).
    fn click(&mut self, pressed: bool, now: Duration) {
        self.stale = true;
        let target = self.target();
        let on = target.question_button();
        if let Some(asking) = self.asking.as_mut() {
            let answered = asking.answering.press(on, pressed, now);
            return self.answered(answered);
        }
        if self.menu_click(target, pressed) {
            self.used = Used::Otherwise;
            return;
        }
        if !pressed {
            // A press on a graph is the same graph let go, at whichever
            // reading.
            let same = match (self.pressed.take(), target) {
                (Some(Target::Chart(one, _)), Target::Chart(other, _)) => one == other,
                (pressed, target) => pressed == Some(target),
            };
            if same {
                match target {
                    Target::Hold => self.hold(),
                    Target::End => self.ask(),
                    Target::Entry(place) => self.entry_pressed(place),
                    Target::Fold => self.fold(),
                    Target::View => self.open_menu(false),
                    _ => {}
                }
            }
            return;
        }
        self.watch.said = None;
        self.used = Used::Otherwise;
        self.pressed = Some(target);
        self.tip_pressed();
        self.pressed_off_sidebar(target);
        match target {
            Target::Search => self.focus = Stop::Search,
            Target::View => self.focus = Stop::View,
            Target::Chart(place, _) => self.focus = Stop::Chart(place),
            // The process painted there, though a reading has moved the
            // rows since, as one handed over with the press may have.
            Target::Table(Some(Hit::Row(row))) => {
                self.focus = Stop::List;
                if let Some(&id) = self.painted.get(row) {
                    self.watch.tasks.choose_process(id);
                }
                self.changed();
            }
            Target::Table(Some(Hit::Heading(column))) => self.sort(column),
            _ => {}
        }
    }

    /// Scrolls the table by `down` units, where the pointer is over it.
    fn scroll(&mut self, down: f64) {
        let Some((places, laid)) = &self.laid else {
            return;
        };
        if matches!(self.target(), Target::Chart(..) | Target::Resources) {
            let list = (resources::chart_width(places), places.list);
            return self.wheel_resources(down, list);
        }
        if matches!(self.target(), Target::Table(_)) {
            let columns = columns(&self.headings);
            let model = model(
                &columns,
                &self.rows,
                &self.watch,
                (&self.ended, &self.nothing),
            );
            self.viewing.wheel(down, &model, laid);
            let table = places.table;
            self.changed_in([table]);
        }
    }

    /// What of the window the pointer is over, as it was last painted.
    fn target(&self) -> Target {
        let (Some((x, y)), Some((places, laid))) = (self.pointer, &self.laid) else {
            return Target::Nothing;
        };
        if let Some(asking) = &self.asking {
            let on = asking
                .laid
                .as_ref()
                .and_then(|((left, top, ..), laid)| question::button_at(laid, (x - left, y - top)));
            return Target::Question(on);
        }
        // The menu stands over everything else, and the sidebar over the
        // content, where it slides over it.
        if let Some(target) = self.menu_target((x, y)) {
            return target;
        }
        if let Some(target) = self.sidebar_target((x, y)) {
            return target;
        }
        let within = |(left, top, width, height): Area| {
            (left..left.saturating_add_unsigned(width)).contains(&x)
                && (top..top.saturating_add_unsigned(height)).contains(&y)
        };
        if within(places.search) {
            Target::Search
        } else if within(places.fold) {
            Target::Fold
        } else if within(places.hold) {
            Target::Hold
        } else if within(places.view) {
            Target::View
        } else if self.view == View::Resources {
            self.resources_target((x, y), places)
        } else if within(places.end) {
            Target::End
        } else if within(places.table) {
            let columns = columns(&self.headings);
            let model = model(
                &columns,
                &self.rows,
                &self.watch,
                (&self.ended, &self.nothing),
            );
            let (left, top, ..) = places.table;
            Target::Table(table::hit(
                (&model, laid),
                &self.viewing,
                (x - left, y - top),
            ))
        } else {
            Target::Nothing
        }
    }

    /// Holds every reading still, or lets them go on, as Hold does: let go,
    /// the newest reading taken meanwhile is shown.
    fn hold(&mut self) {
        self.watch.hold();
        self.changed();
    }

    /// Asks whether the chosen process is to be ended, as [`Watch::ask`]
    /// does, in a question drawn over the window.
    fn ask(&mut self) {
        // The question, or why there is none, is shown.
        self.stale = true;
        self.asking = self.watch.ask().map(|question| Asking {
            question,
            answering: Answering::new(KEEP),
            laid: None,
            hovered: None,
        });
        self.pressed = None;
    }

    /// Does as the question was answered, by its button `button`, if it
    /// was answered.
    fn answered(&mut self, button: Option<usize>) {
        // A button answers only a question asked, which is let go then.
        let asked = button.and_then(|button| self.asking.take().map(|asking| (button, asking)));
        let Some((button, Asking { question, .. })) = asked else {
            return;
        };
        // The question goes, wherever the pointer is.
        self.stale = true;
        let answer = if button == END {
            Answer::Yes
        } else {
            Answer::No
        };
        self.watch.answer(question, answer);
        self.pressed = None;
        self.hover();
    }

    /// The stops of Tab in the view shown, in the order they are read: the
    /// button that folds the sidebar, the search, Hold and the View button,
    /// then the sidebar, and the list and End task, but while it can end
    /// nothing; or each graph, in reading order.
    fn stops(&self) -> Vec<Stop> {
        match self.view {
            View::Processes => {
                let mut stops = vec![
                    Stop::Fold,
                    Stop::Search,
                    Stop::Hold,
                    Stop::View,
                    Stop::Sidebar,
                    Stop::List,
                ];
                if self.can_end() {
                    stops.push(Stop::End);
                }
                stops
            }
            View::Resources => {
                let mut stops = vec![
                    Stop::Fold,
                    Stop::Search,
                    Stop::Hold,
                    Stop::View,
                    Stop::Sidebar,
                ];
                stops.extend((0..self.resources.charts.len()).map(Stop::Chart));
                stops
            }
        }
    }

    /// Moves the keyboard on to the next stop, or back to the one before.
    fn tab(&mut self, on: bool) {
        let stops = self.stops();
        let last = stops.len() - 1;
        // From a stop no longer there, as End task once it can end
        // nothing, on to the first, or back to the last.
        let to = match stops.iter().position(|stop| *stop == self.focus) {
            Some(at) if on => (at + 1) % stops.len(),
            Some(at) => at.checked_sub(1).unwrap_or(last),
            None if on => 0,
            None => last,
        };
        self.focus = stops[to];
        self.left_sidebar();
        self.stale = true;
        match self.focus {
            Stop::List => self.keep_chosen(),
            Stop::Chart(place) => self.keep_in_sight(place),
            _ => {}
        }
    }

    /// Chooses the first row, where none is chosen, as the keyboard comes
    /// to the table.
    fn keep_chosen(&mut self) {
        if self.watch.tasks.chosen().is_none() {
            self.watch.tasks.choose(0);
            self.changed();
        }
    }

    /// Whether End task can end anything: a process is chosen, which has
    /// not ended.
    fn can_end(&self) -> bool {
        self.watch.tasks.chosen().is_some_and(|row| !row.ended)
    }

    /// Does what `key` does to the search: edits it, the rows found by it
    /// as it is typed; Enter and Down take the keyboard to the table, and
    /// Escape empties it.
    fn search_key(&mut self, key: &Key) {
        let edit = match key {
            Key::Enter | Key::Down => {
                self.focus = Stop::List;
                self.stale = true;
                return self.keep_chosen();
            }
            Key::Escape => return self.clear_search(),
            Key::Typed(typed) => Edit::Type(typed.clone()),
            Key::Back(reach) => Edit::Remove {
                way: Way::Back,
                reach: *reach,
            },
            Key::Delete(reach) => Edit::Remove {
                way: Way::On,
                reach: *reach,
            },
            Key::Move {
                way,
                reach,
                choosing,
            } => Edit::Move {
                way: *way,
                reach: *reach,
                choosing: *choosing,
            },
            Key::All => Edit::All,
            Key::Undo => Edit::Undo,
            Key::Redo => Edit::Redo,
            _ => return,
        };
        self.edit(edit);
    }

    /// Edits the search, and finds the rows by what it says then.
    fn edit(&mut self, edit: Edit) {
        if self.search.edit(edit) {
            self.watch.tasks.search(self.search.text());
            self.changed();
        }
    }

    /// Empties the search, every process found again.
    fn clear_search(&mut self) {
        self.edit(Edit::All);
        self.edit(Edit::Remove {
            way: Way::Back,
            reach: Reach::Character,
        });
    }

    /// Does what `key` does with the keyboard on the table, the compositor
    /// numbering it `code`: the arrows, the pages, Home, End and Enter as
    /// the table takes them; Delete asks whether the chosen process is to
    /// be ended, and Space holds everything still, as in the terminal; and
    /// what is typed is typed into the search, the keyboard kept here.
    fn list_key(&mut self, key: &Key, code: u32) {
        let table_key = match key {
            Key::Up => Some(table::Key::Up),
            Key::Down => Some(table::Key::Down),
            Key::Enter => Some(table::Key::Enter),
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                ..
            } => Some(table::Key::Home),
            Key::Move {
                way: Way::On,
                reach: Reach::Line,
                ..
            } => Some(table::Key::End),
            Key::Move { way: Way::Back, .. } => Some(table::Key::Left),
            Key::Move { way: Way::On, .. } => Some(table::Key::Right),
            Key::Nothing if code == PAGE_UP => Some(table::Key::PageUp),
            Key::Nothing if code == PAGE_DOWN => Some(table::Key::PageDown),
            _ => None,
        };
        if let Some(table_key) = table_key {
            return self.table_key(table_key);
        }
        match key {
            Key::Delete(_) => self.ask(),
            Key::Typed(typed) if typed == " " => self.hold(),
            Key::Typed(typed) => self.edit(Edit::Type(typed.clone())),
            Key::Back(reach) => self.edit(Edit::Remove {
                way: Way::Back,
                reach: *reach,
            }),
            Key::Escape => self.clear_search(),
            _ => {}
        }
    }

    /// Hands `key` to the table: what it chooses is chosen, and the column
    /// it asks to sort by sorts the rows.
    fn table_key(&mut self, key: table::Key) {
        self.sync();
        let Some((_, laid)) = &self.laid else {
            return;
        };
        // With none chosen, a key that moves the choice chooses the first
        // row, as in the terminal, and not one counted from past the last.
        let rows = self.viewing.keyboard == table::Keyboard::Rows && !self.rows.is_empty();
        let moves = !matches!(
            key,
            table::Key::Left | table::Key::Right | table::Key::Enter
        );
        if rows && moves && self.watch.tasks.chosen().is_none() {
            return self.keep_chosen();
        }
        let columns = columns(&self.headings);
        let model = model(
            &columns,
            &self.rows,
            &self.watch,
            (&self.ended, &self.nothing),
        );
        let was = self.viewing;
        let keyed = self.viewing.key(key, &model, laid);
        self.stale |= self.viewing != was;
        match keyed {
            Keyed::SortBy(column) => self.sort(column),
            Keyed::Taken if self.viewing.keyboard == table::Keyboard::Rows => {
                self.watch.tasks.choose(self.viewing.chosen);
                self.changed();
            }
            Keyed::Taken | Keyed::Passed => {}
        }
    }

    /// Sorts the rows by the column at `place` among them, as the table
    /// says it: one of the columns it was given, which are [`COLUMNS`], and
    /// a place past them, which it never says, by the name.
    fn sort(&mut self, place: usize) {
        let column = COLUMNS
            .get(place)
            .map_or(Column::Name, |(column, ..)| *column);
        self.watch.sort_by(column);
        self.changed();
    }

    /// Makes again what the view shown says of the machine, where a reading
    /// has been shown since it last was, and has the table's choice be the
    /// process chosen, wherever its row is now; none where none is.
    fn sync(&mut self) {
        self.sync_figures();
        let place = self.watch.tasks.chosen_place();
        self.viewing.chosen = place.unwrap_or(usize::MAX);
        if self.stale_rows {
            self.stale_rows = false;
            let words = &self.words;
            self.rows.clear();
            self.rows.extend(self.watch.tasks.rows().map(|row| {
                table::Row {
                    cells: COLUMNS
                        .map(|(column, ..)| cell(words, column, &row))
                        .to_vec(),
                    ended: row.ended,
                }
            }));
            self.nothing = if self.watch.readings == 0 {
                words.say("reading", &[])
            } else {
                let typed = Value::Words(self.search.text());
                words.say("nothing-matches", &[("typed", typed)])
            };
        }
    }

    /// Makes again what the view shown says of the machine once a reading
    /// has been shown since it last was: the head of figures over the
    /// processes, or the graphs of the resources; what the other view says
    /// is not made until it is shown.
    fn sync_figures(&mut self) {
        let readings = self.watch.readings;
        match self.view {
            View::Processes if self.head_of != Some(readings) => {
                self.head_of = Some(readings);
                self.head = figures::head(&self.watch, &self.words);
                self.taken = figures::taken(self.watch.gauges.history());
            }
            View::Resources if self.resources_of.map(|(of, _)| of) != Some(readings) => {
                self.sync_resources();
            }
            View::Processes | View::Resources => {}
        }
    }

    /// Paints the window `size` large at `scale`, and keeps where each
    /// part of it was painted, for the pointer.
    ///
    /// It is painted into the picture kept of it, and only where it changed
    /// where nothing else did, as each pixel of the whole would be painted
    /// (ADR 139); and that picture is lent, with where it changed, in
    /// units, nowhere for everywhere.
    pub(crate) fn draw(&mut self, size: (u32, u32), scale: Scale) -> (&Canvas, Vec<Area>) {
        let changes = std::mem::replace(&mut self.changes, Changes::none());
        // Anything changed but what the parts say, though not yet asked of
        // it, as by a test painting it straight away, makes it whole.
        let (mut parts, whole, read) = match changes {
            Changes::In { parts, read, .. } => (parts, self.stale, read),
            Changes::Whole => (Vec::new(), true, false),
        };
        // A reading in the view of the processes changes only the rows
        // whose look it changed, of the table, where it has as many rows,
        // as far down: worked out only where it is not painted whole.
        if read && !whole && self.view == View::Processes {
            parts = self.narrowed(parts);
        }
        // Each once, as the heads are where the moment was and is.
        parts.sort_unstable();
        parts.dedup();
        // Over what is laid over it, or what moves of itself, it is painted
        // whole, as what the parts say are only the graphs, the table and
        // the list.
        let still = self.menu.is_none()
            && self.asking.is_none()
            && self.resting.shown().is_none()
            && !self.over()
            && self.slide.width(self.now) == self.slid;
        let kept = self.picture.take();
        let kept = kept.filter(|picture| picture.units() == size && picture.scale() == scale);
        let (mut canvas, parts) = match kept {
            Some(mut picture) if !whole && still && !parts.is_empty() => {
                picture.clip_to(&parts);
                (picture, parts)
            }
            Some(picture) => (picture, Vec::new()),
            None => (Canvas::scaled(size.0, size.1, scale), Vec::new()),
        };
        let before = self.laid.as_ref().map(|(places, _)| places.clone());
        self.paint_on(&mut canvas, size, scale);
        canvas.unclip();
        // Laid out otherwise than the parts were worked out from, as by a
        // reading that brings a graph or takes one away, what was painted
        // in part is painted again whole.
        let now = self.laid.as_ref().map(|(places, _)| places);
        let parts = if read && !parts.is_empty() && before.as_ref() != now {
            self.paint_on(&mut canvas, size, scale);
            Vec::new()
        } else {
            parts
        };
        (self.picture.insert(canvas), parts)
    }

    /// `parts`, but for the table, where it has as many rows as when it was
    /// last painted, as far down, and no more than half of them changed
    /// their look: there only each run of rows that did, as far round as a
    /// row reaches. What a table with no rows says instead changes only
    /// with the first reading, which lays the window out anew, and so is
    /// painted whole.
    fn narrowed(&mut self, parts: Vec<Area>) -> Vec<Area> {
        self.sync();
        let columns = columns(&self.headings);
        let model = model(
            &columns,
            &self.rows,
            &self.watch,
            (&self.ended, &self.nothing),
        );
        let (table, (top, tall)) = self.seen.table;
        let laid = table::lay_out(&self.theme, (table.2, table.3), &columns);
        let first = table::shown(&model, &laid, &self.viewing).start;
        if (model.rows.len(), first) != self.seen.rows {
            return parts;
        }
        let looks = table::looks((&model, &laid), &self.viewing, &self.keys);
        let differ: Vec<bool> = looks
            .zip(&self.seen.looks)
            .map(|(now, was)| now != *was)
            .collect();
        // Where most changed, the table as one part, which costs less to
        // keep to than many.
        if differ.iter().filter(|differs| **differs).count() * 2 > differ.len() {
            return parts;
        }
        // Each run of rows that changed as one part.
        let reach = table::row_reach(&self.theme);
        let band = |from: usize, to: usize| {
            let rows = |count: usize| {
                u32::try_from(count)
                    .unwrap_or(u32::MAX)
                    .saturating_mul(tall)
            };
            let top = top
                .saturating_add_unsigned(rows(from))
                .saturating_sub_unsigned(reach);
            (
                table.0,
                top,
                table.2,
                rows(to - from).saturating_add(reach * 2),
            )
        };
        let (mut changed, mut run) = (Vec::new(), None);
        for (at, differs) in differ.iter().chain([&false]).enumerate() {
            match (run, *differs) {
                (None, true) => run = Some(at),
                (Some(from), false) => {
                    changed.push(band(from, at));
                    run = None;
                }
                _ => {}
            }
        }
        parts
            .into_iter()
            .filter(|part| *part != table)
            .chain(changed)
            .collect()
    }

    /// Paints it on `canvas`, `size` large at `scale`, wherever it may be
    /// painted, whatever was there before.
    fn paint_on(&mut self, canvas: &mut Canvas, size: (u32, u32), scale: Scale) {
        self.sync();
        self.painted.clear();
        let ids = self.watch.tasks.rows().map(|row| row.process.id);
        self.painted.extend(ids);
        let (width, height) = size;
        // How wide the sidebar is as it folds or opens, for the content to
        // stand beside it.
        self.width = width;
        self.glide_sidebar(self.laid.is_none());
        // Its titlebar's glass under everything, one sheet with it, and the
        // window's own ground over that, if a theme gives it one. The glass
        // is all there is under it, so it is set rather than drawn over
        // what was there, which would first have to be cleared.
        let whole = (0, 0, width, height);
        canvas.clear_to(self.ground.color(&self.theme));
        let ground = self.theme.style(Part::Tasks, States::NONE);
        canvas.draw_box(whole, &ground);
        let mut places = self.lay_out(size);
        self.paint_search(canvas, places.search, scale);
        self.paint_fold(canvas, places.fold, scale);
        // Beside the content, under it; open over it, after it.
        let over = self.over();
        if !over {
            places.views = self.paint_sidebar(canvas, places.sidebar, scale);
        }
        let holding = self.watch.held.is_some();
        let label = self.words.say("window-hold", &[]);
        let states = self.button_states(Stop::Hold, Target::Hold);
        let states = states.when(State::Active, holding);
        let hold = Button {
            label: &label,
            sign: Some(Sign::Pause),
            danger: false,
        };
        self.paint_button(canvas, (&hold, places.hold), states, scale);
        self.paint_view(canvas, places.view, scale);
        let (mut places, laid) = match self.view {
            View::Processes => self.paint_processes(canvas, places, scale),
            View::Resources => self.paint_resources(canvas, places, scale),
        };
        if over {
            places.views = self.paint_sidebar(canvas, places.sidebar, scale);
        }
        places.sidebar = self.sidebar_laid.area;
        let menu = self.paint_menu(canvas, (places.view, size), scale);
        self.paint_tip(canvas, places.fold, scale);
        let question = self.paint_question(canvas, size, scale);
        self.laid = Some((
            Places {
                menu,
                question,
                ..places
            },
            laid,
        ));
        // The readings, or the graphs, may have moved under a pointer
        // resting on the list of graphs: what it is over is found again as
        // painted, and drawn again where that is another reading (ADR 138).
        if self.view == View::Resources && self.pointer.is_some() {
            self.hover();
        }
    }

    /// Paints the view of the processes on `canvas` at `scale`: the head of
    /// figures, the table, what was said and End task, where `places`
    /// says; and says where the rows are, and the table's layout.
    fn paint_processes(
        &mut self,
        canvas: &mut Canvas,
        places: Places,
        scale: Scale,
    ) -> (Places, table::Laid) {
        self.paint_head(canvas, &places, scale);
        let columns = columns(&self.headings);
        let model = model(
            &columns,
            &self.rows,
            &self.watch,
            (&self.ended, &self.nothing),
        );
        let (left, top, table_width, table_height) = places.table;
        let laid = table::lay_out(&self.theme, (table_width, table_height), &columns);
        self.viewing.focused = self.ringed(Stop::List);
        let drawn = (&model, &laid);
        let onto = (&mut *canvas, (left, top));
        let viewing = (&self.viewing, &mut self.shades);
        table::paint(&mut self.text, &self.theme, drawn, viewing, onto);
        let places = Places {
            rows: (top.saturating_add_unsigned(laid.heading), laid.row),
            ..places
        };
        let first = table::shown(&model, &laid, &self.viewing).start;
        let looks = table::looks((&model, &laid), &self.viewing, &self.keys);
        self.seen.looks.clear();
        self.seen.looks.extend(looks);
        self.seen.rows = (model.rows.len(), first);
        self.seen.table = (places.table, places.rows);
        let bar = self.theme.style(Part::TasksFooter, States::NONE);
        canvas.draw_box(places.foot, &bar);
        // What has just happened, in the window's ink; or, while nothing can
        // be ended, what to do, dim.
        let font = self.theme.font(Part::TasksFooter, States::NONE);
        if let Some((words, happened)) = self.foot() {
            let ink = if happened {
                self.theme.style(Part::Tasks, States::NONE).color
            } else {
                bar.color
            };
            self.text.draw(canvas, &words, places.said, ink, font);
        }
        let end = self.words.say("window-end", &[]);
        let states = self.button_states(Stop::End, Target::End);
        let states = states.when(State::Disabled, !self.can_end());
        let button = Button {
            label: &end,
            sign: None,
            danger: true,
        };
        self.paint_button(canvas, (&button, places.end), states, scale);
        // End task stands in the foot, or past the window's foot where
        // the foot is less tall than it.
        let shown = [places.notes, places.table, places.foot];
        let readings = places.tiles.iter().copied().chain(shown).collect();
        (Places { readings, ..places }, laid)
    }

    /// Where the button that folds the sidebar, the search, Hold, the View
    /// button, the sidebar, and the parts of the view shown are in a window
    /// `size` large: in the view of the processes, the head of figures, the
    /// table, what was said and End task; in the view of the resources, the
    /// list of graphs. The sidebar stands beside the content where it is
    /// not folded away and there is room for both; otherwise the content
    /// has the window's width, and the sidebar is where it slides over it.
    fn lay_out(&mut self, (width, height): (u32, u32)) -> Places {
        let room = self.room();
        let hold = self.words.say("window-hold", &[]);
        let end = self.words.say("window-end", &[]);
        let (hold_width, tall) = self.button_size(&hold, true);
        let (end_width, _) = self.button_size(&end, false);
        let (fold_width, _) = self.button_size("", true);
        let at = |units: u32| i32::try_from(units).unwrap_or(i32::MAX);
        let right = |wide: u32| at(width.saturating_sub(room.right + wide));
        let top = at(room.top);
        self.width = width;
        let side = self.beside();
        let content = self.content_width();
        // The View button at the end of the row, Hold before it.
        let view = self.words.say("window-view", &[]);
        let (view_width, _) = self.button_size(&view, true);
        let view = (right(view_width), top, view_width, tall);
        let hold = (right(hold_width + GAP + view_width), top, hold_width, tall);
        // The button that folds the sidebar at the row's start, over the
        // sidebar; the search after it, across to Hold, where it stays as
        // the sidebar folds and opens.
        let fold = (at(room.left), top, fold_width, tall);
        let search_left = room.left + fold_width + GAP;
        let input = self.theme.style(Part::TasksInput, States::NONE);
        let left = hold.0.unsigned_abs().saturating_sub(search_left + GAP);
        let search = (
            at(search_left),
            top,
            input.fit(left).min(left),
            input.height,
        );
        let under = room.top * 2 + tall;
        // The sidebar from just under the row to the window's foot, its
        // entries level with the top of the content.
        let pad = self.theme.style(Part::Sidebar, States::NONE).padding.top;
        let side_top = under.saturating_sub(pad);
        let sidebar = (0, at(side_top), self.slid, height.saturating_sub(side_top));
        let mut places = Places {
            fold,
            search,
            sidebar,
            views: Vec::new(),
            hold,
            view,
            menu: None,
            tiles: Vec::new(),
            notes: (0, 0, 0, 0),
            list: (0, 0, 0, 0),
            charts: Vec::new(),
            reach: (0, 0),
            table: (0, 0, 0, 0),
            rows: (0, 0),
            foot: (0, 0, 0, 0),
            said: (0, 0, 0, 0),
            end: (0, 0, 0, 0),
            readings: Vec::new(),
            question: None,
        };
        if self.view == View::Resources {
            let list_top = under;
            let list_height = height.saturating_sub(list_top + room.bottom);
            places.list = (
                at(side + room.left),
                at(list_top),
                content.saturating_sub(room.left + room.right),
                list_height,
            );
            return places;
        }
        let (tiles, notes, head_height) = self.lay_out_head(content, under);
        let beside = |(left, top, wide, tall): Area| (left + at(side), top, wide, tall);
        places.tiles = tiles.into_iter().map(beside).collect();
        places.notes = beside(notes);
        let table_top = under + head_height;
        // The foot from the sidebar to the window's edge along its foot,
        // what is in it on the gutter and in its middle; the table on the
        // gutter, down to it.
        let bar = self.theme.style(Part::TasksFooter, States::NONE);
        let foot_top = height.saturating_sub(bar.height);
        places.foot = (at(side), at(foot_top), content, bar.height);
        let middle = at(foot_top + bar.height.saturating_sub(tall) / 2);
        places.end = (right(end_width), middle, end_width, tall);
        let said_width = content.saturating_sub(room.left + room.right + GAP + end_width);
        places.said = (at(side + room.left), middle, said_width, tall);
        let table_height = foot_top.saturating_sub(table_top);
        let table_width = content.saturating_sub(room.left + room.right);
        let table_left = at(side + room.left);
        places.table = (table_left, at(table_top), table_width, table_height);
        places
    }

    /// The least the window can be, in units of layout, as the theme's
    /// sizes say: as narrow as the content's least, the theme's `tasks`
    /// `min-width`, beside the sidebar folded to its strip; and as tall as
    /// the taller of its views needs there, the processes' row of controls,
    /// head of figures, the table's headings and [`ROWS_AT_LEAST`] rows and
    /// the foot, or the resources' row of controls and a featured graph
    /// (ADR 138).
    pub(crate) fn least(&mut self) -> (u32, u32) {
        let tasks = self.theme.style(Part::Tasks, States::NONE);
        let room = tasks.padding;
        let (_, tall) = self.button_size("", true);
        let under = room.top * 2 + tall;
        let table = table::lay_out(&self.theme, (0, 0), &columns(&self.headings));
        let foot = self.theme.style(Part::TasksFooter, States::NONE).height;
        let processes =
            under + self.head_height() + table.heading + ROWS_AT_LEAST * table.row + foot;
        let resources = under + self.featured_tile() + room.bottom;
        let strip = sidebar::strip(&self.theme);
        (
            tasks.min_width.saturating_add(strip),
            processes.max(resources),
        )
    }

    /// How wide the content beside the sidebar is, in the window as wide as
    /// it was last laid out.
    fn content_width(&self) -> u32 {
        self.width.saturating_sub(self.beside())
    }

    /// How large a button of the window saying `label` is, with room for a
    /// sign before its words where it is `signed`: as wide and as tall as
    /// it is in whichever state it is largest, so that its words are whole
    /// in each, as Hold's heavier while it is on, and nothing moves.
    fn button_size(&mut self, label: &str, signed: bool) -> (u32, u32) {
        let (theme, text) = (&self.theme, &mut self.text);
        let part = Part::TasksButton;
        let wide = theme.most(|states| {
            let style = theme.style(part, states);
            let words = text.measure(label, theme.font(part, states));
            style.fit(words.saturating_add(style.inset().across()))
        });
        let tall = theme.most(|states| theme.style(part, states).height);
        (wide.saturating_add(lead(label, signed)), tall)
    }

    /// What the foot says, and whether it is what has just happened: that,
    /// where anything has; otherwise, while nothing that can be ended is
    /// chosen, what to do; otherwise nothing.
    fn foot(&self) -> Option<(String, bool)> {
        if let Some(said) = &self.watch.said {
            let keys = Keys {
                nothing_chosen: ("window-nothing-chosen", ""),
                still_running: ("window-still-running", ""),
            };
            return Some((said.words(&self.words, &keys), true));
        }
        (!self.can_end()).then(|| (self.words.say("window-hint", &[]), false))
    }

    /// The room at every side of what is in the window, as the theme says.
    fn room(&self) -> Edges<u32> {
        self.theme.style(Part::Tasks, States::NONE).padding
    }

    /// Whether the keyboard is on `stop`, the window having it and no
    /// question asked.
    fn keyed(&self, stop: Stop) -> bool {
        self.focused && self.focus == stop && self.asking.is_none()
    }

    /// Whether `stop` is ringed: the keyboard is on it, and has been used
    /// since the pointer was last pressed (DESIGN.md, Focus).
    fn ringed(&self, stop: Stop) -> bool {
        self.used == Used::Keyboard && self.keyed(stop)
    }

    /// The states of a button that is the stop `stop` and the target
    /// `target` of the pointer.
    fn button_states(&self, stop: Stop, target: Target) -> States {
        let keyed = self.ringed(stop);
        let pointed = self.asking.is_none() && self.target() == target;
        States::NONE
            .when(State::Focused, keyed)
            .when(State::Hovered, pointed)
            .when(State::Pressed, pointed && self.pressed == Some(target))
    }

    /// Paints `button` over `area`, in `states`, at `scale`: its sign and
    /// its words together in its middle, in the colour of danger where it is to end
    /// something, and can.
    fn paint_button(
        &mut self,
        canvas: &mut Canvas,
        (button, area): (&Button<'_>, Area),
        states: States,
        scale: Scale,
    ) {
        let (mut style, font) = button_look(&self.theme, Part::TasksButton, states);
        if button.danger && !states.has(State::Disabled) {
            style.color = self.theme.danger();
        }
        canvas.draw_box(area, &style);
        let (left, top, room, tall) = inset(area, style.inset());
        let signed = lead(button.label, button.sign.is_some());
        let words = self.text.measure(button.label, font);
        let from = left.saturating_add_unsigned(room.saturating_sub(words + signed) / 2);
        if let Some(sign) = button.sign {
            let down = top.saturating_add_unsigned(tall.saturating_sub(SIGN) / 2);
            let sign_in = (&mut self.icons, &mut *canvas);
            signs::draw(sign_in, sign, (from, down), (style.color, scale));
        }
        let area = (
            from.saturating_add_unsigned(signed),
            top,
            words.min(room.saturating_sub(signed)),
            tall,
        );
        self.text
            .draw(canvas, button.label, area, style.color, font);
    }

    /// Paints the search in `area`, at `scale`: what is typed, or what to type where
    /// nothing is, and while it has the keyboard, where the next character
    /// goes and what of it is chosen.
    fn paint_search(&mut self, canvas: &mut Canvas, area: Area, scale: Scale) {
        let keyed = self.keyed(Stop::Search);
        let pointed = self.asking.is_none() && self.hovered == Target::Search;
        // A field that takes typing is ringed whenever it has the keyboard,
        // however it got it, as a browser's :focus-visible rings a text
        // field (DESIGN.md, Focus).
        let states = States::NONE
            .when(State::Focused, keyed)
            .when(State::Hovered, pointed);
        let style = self.theme.style(Part::TasksInput, states);
        canvas.draw_box(area, &style);
        let font = self.theme.font(Part::TasksInput, states);
        let (left, top, room, tall) = inset(area, style.inset());
        let dim = self.theme.style(Part::TasksPlaceholder, states).color;
        let down = top.saturating_add_unsigned(tall.saturating_sub(SIGN) / 2);
        let sign_in = (&mut self.icons, &mut *canvas);
        signs::draw(sign_in, Sign::Search, (left, down), (dim, scale));
        let signed = SIGN + TIGHT;
        let within = (
            left.saturating_add_unsigned(signed),
            top,
            room.saturating_sub(signed),
            tall,
        );
        let typed = self.search.text();
        if typed.is_empty() {
            let caption = self.words.say("window-search", &[]);
            self.text.draw(canvas, &caption, within, dim, font);
        }
        let (left, top, room, tall) = within;
        let chosen = self.search.chosen();
        let measure = |text: &mut Text, end: usize| {
            text.measure(&typed[..end], font)
                .min(room.saturating_sub(1))
        };
        let (from, to) = (
            measure(&mut self.text, chosen.start),
            measure(&mut self.text, chosen.end),
        );
        if from != to {
            let mark = self.theme.style(Part::TasksSelection, states);
            canvas.fill(
                (
                    left.saturating_add_unsigned(from.min(to)),
                    top,
                    from.abs_diff(to),
                    tall,
                ),
                mark.ground(),
            );
        }
        self.text.draw(canvas, typed, within, style.color, font);
        if keyed {
            let margin = tall / 5;
            let caret = (
                left.saturating_add_unsigned(measure(&mut self.text, self.search.cursor())),
                top.saturating_add_unsigned(margin),
                1,
                tall.saturating_sub(margin * 2),
            );
            canvas.fill(caret, style.color);
        }
    }

    /// Paints the question asked, if one is, in the middle of a window
    /// `size` large, at `scale`; and where it is, and its buttons.
    fn paint_question(
        &mut self,
        canvas: &mut Canvas,
        (width, height): (u32, u32),
        scale: Scale,
    ) -> Option<(Area, [Area; 2])> {
        let room = self.room();
        let asking = self.asking.as_mut()?;
        let question = &asking.question;
        let number = question.id().number().to_string();
        let named = [
            ("name", Value::Words(question.name())),
            ("number", Value::Words(&number)),
        ];
        let (asks, detail, gives) = match question.ending() {
            Ending::Term => ("window-ask-end", "window-ask-end-detail", "window-end-now"),
            Ending::Kill => ("window-ask-kill", "window-ask-kill-detail", "window-force"),
        };
        let words = &self.words;
        let said = words.say(asks, &named);
        let wide = QUESTION.min(width.saturating_sub(room.left + room.right));
        let detail = words.say(detail, &named);
        let buttons = [words.say("window-keep", &[]), words.say(gives, &[])];
        let asked = Asked {
            question: &said,
            lines: &[Line::Whole(&detail)],
            room: 0,
            buttons: buttons.each_ref().map(String::as_str),
        };
        let laid = question::lay_out(&mut self.text, &self.theme, wide, &asked);
        let (box_width, box_height) = laid.size;
        let at = |outer: u32, inner: u32| i32::try_from(outer.saturating_sub(inner) / 2);
        let left = at(width, box_width).unwrap_or(0);
        let top = at(height, box_height).unwrap_or(0);
        let focused = self.focused;
        let states: [States; 2] = std::array::from_fn(|place| {
            States::NONE
                .when(State::Focused, focused && asking.answering.focus() == place)
                .when(State::Active, place == END)
                .when(State::Hovered, asking.hovered == Some(place))
        });
        let painted =
            question::paint_question(&mut self.text, &self.theme, (&asked, &laid), states, scale);
        canvas.draw_over_at((left, top), &painted, 1.0);
        let buttons = laid.buttons.map(|(x, y, button_width, button_height)| {
            (x + left, y + top, button_width, button_height)
        });
        asking.laid = Some(((left, top, box_width, box_height), laid));
        Some(((left, top, box_width, box_height), buttons))
    }

    /// The shape the pointer is to take where it is over the window, as
    /// what it is over says.
    pub(crate) const fn pointing(&self) -> Pointing {
        self.hovered.pointing()
    }

    /// Where everything was last painted.
    pub(crate) fn places(&self) -> Option<&Places> {
        self.laid.as_ref().map(|(places, _)| places)
    }
}

/// The table's columns, under `headings`, each as wide at the least as it
/// says.
fn columns(headings: &[(String, u32); 5]) -> [table::Column<'_>; 5] {
    std::array::from_fn(|place| {
        let (_, _, holds, _, dropped) = COLUMNS[place];
        let (heading, least) = &headings[place];
        table::Column {
            heading,
            holds,
            least: *least,
            dropped,
        }
    })
}

/// What the table shows: `columns` and `rows`, sorted as `watch` has them,
/// what a row whose process has ended says of it, and what it says where
/// it has none.
fn model<'a>(
    columns: &'a [table::Column<'a>],
    rows: &'a [table::Row],
    watch: &Watch,
    (ended, nothing): (&'a str, &'a str),
) -> table::Model<'a> {
    let Order { by, descending } = watch.tasks.order();
    let place = COLUMNS.iter().position(|(column, ..)| *column == by);
    let order = if descending {
        table::Order::Descending
    } else {
        table::Order::Ascending
    };
    table::Model {
        columns,
        rows,
        sorted: place.map(|place| (place, order)),
        ended,
        nothing,
    }
}

/// What `row` says in `column`, in `words`.
fn cell(words: &Words, column: Column, row: &crate::model::Row<'_>) -> String {
    let process = row.process;
    match column {
        Column::Name => process.name.clone(),
        Column::User => process.user.to_string(),
        Column::Processor => format::percent(words, row.processor),
        #[expect(
            clippy::cast_precision_loss,
            reason = "a process's bytes of memory are far fewer than a float holds exactly"
        )]
        Column::Memory => format::bytes(words, row.memory as f64),
        Column::Number => process.id.number().to_string(),
    }
}

/// How much room a sign takes before the words `label` of a button, where
/// it is `signed`: the sign and the room between an icon and its label, or
/// the sign alone where there are no words, so that it stands in the
/// button's middle.
const fn lead(label: &str, signed: bool) -> u32 {
    match (signed, label.is_empty()) {
        (false, _) => 0,
        (true, true) => SIGN,
        (true, false) => SIGN + TIGHT,
    }
}

/// What `key`, numbered `code`, is to a question (ADR 111); nothing for a
/// modifier, which is held with another.
fn held(key: &Key, code: u32) -> Option<Held> {
    match key {
        Key::Enter => Some(Held::Enter),
        Key::Typed(typed) if typed == " " => Some(Held::Enter),
        Key::Escape => Some(Held::Escape),
        Key::Next
        | Key::Move {
            way: Way::On,
            reach: Reach::Character,
            ..
        } => Some(Held::On),
        Key::Previous
        | Key::Move {
            way: Way::Back,
            reach: Reach::Character,
            ..
        } => Some(Held::Back),
        Key::Nothing if code != PAGE_UP && code != PAGE_DOWN => None,
        _ => Some(Held::Other),
    }
}

#[cfg(test)]
mod tests;
