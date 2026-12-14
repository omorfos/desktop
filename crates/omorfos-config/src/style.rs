//! How each part of the desktop looks, in each state it can be in.
//!
//! Whatever draws something asks the theme for the [`Style`] of a [`Part`]
//! in its [`States`], and draws from that alone. It does not know where the
//! answer comes from: a stylesheet, in which rules written for parts and
//! states give them these properties.

use crate::{Color, Gradient, Transition};

/// A part of the desktop that a theme gives a look to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Part {
    /// What is behind everything, where there is no wallpaper. Only its
    /// background is used.
    Desktop,
    /// A window's frame: the border around it and how far its corners are
    /// rounded; its background, which fills the frame where its program
    /// has not drawn yet while the frame is resized by hand; and how far
    /// what is behind a program that asks for it is blurred, its
    /// `backdrop-filter`. It can be [`State::Focused`] and
    /// [`State::Fullscreen`].
    Window,
    /// The line between windows that share a workspace, drawn a hair wide
    /// in its text colour.
    TileLine,
    /// A window offered in a part of a workspace with nothing in it: its
    /// border is the box round its picture and its title, and its text
    /// colour and font are the title's. It is [`State::Hovered`] while the
    /// pointer is over the box.
    Offer,
    /// The bar across the top of a frame. It can be [`State::Focused`]
    /// and [`State::Fullscreen`], with its window. Its background is the
    /// ground of omorfos's own windows too, under it, one sheet with it,
    /// with focus and without (ADR 138).
    Titlebar,
    /// One window's title in a titlebar. It is [`State::Active`] when it
    /// is the window being shown, and [`State::Focused`] and
    /// [`State::Fullscreen`] with its frame. Its border is the line between
    /// it and the tab before it.
    Tab,
    /// What holds a titlebar's three buttons, as GTK calls the same box.
    /// Nothing of it is drawn: it is there to be named before a button,
    /// as in `controls:hover button.close`, for the button to look as the
    /// three do together. It is [`State::Focused`] and
    /// [`State::Fullscreen`] with its frame, and [`State::Hovered`] while
    /// the pointer is on any of its buttons.
    WindowControls,
    /// The button at the left of a titlebar that closes the window. Like
    /// the two after it, it is a box in its share of the titlebar: its
    /// width is its `min-width` and its margin is the room around it, and
    /// its text colour is that of the sign drawn on it. It is in
    /// [`Part::WindowControls`], is [`State::Focused`] and
    /// [`State::Fullscreen`] with its frame, and is [`State::Hovered`] while
    /// the pointer is on it.
    /// One with no width is not there.
    ButtonClose,
    /// The button that makes the frame fill its screen, or puts it back.
    ButtonMaximize,
    /// The button that takes the frame off the screen until it is asked
    /// for again.
    ButtonMinimize,
    /// A panel of the menu.
    Menu,
    /// A row of the menu. It is [`State::Hovered`] under the pointer,
    /// [`State::Focused`] where the keyboard has put it, and
    /// [`State::Disabled`] while it takes nothing, as the task manager's
    /// Grid where two graphs cannot stand side by side.
    MenuItem,
    /// The line between groups of rows in the menu, drawn in its text
    /// colour.
    MenuSeparator,
    /// What stands before the label of a row of the menu: a sign, drawn in
    /// its text colour, or a program's icon, inside its padding. It is
    /// [`State::Hovered`] or [`State::Focused`] with its row,
    /// [`State::Active`] while what its row turns on and off is on, and
    /// [`State::Disabled`] while its row takes nothing.
    MenuSign,
    /// The keys that do what a row of the menu does, at the row's end, in
    /// its text colour. It is [`State::Hovered`] or [`State::Focused`] with
    /// its row, [`State::Active`] while what its row turns on and off is
    /// on, and [`State::Disabled`] while its row takes nothing.
    MenuKeys,
    /// The shade at an edge of a panel of the menu taller than its screen,
    /// past which there are more rows, which grows with how far it is
    /// scrolled (ADR 123's addendum of 9 December 2026): its colour, and
    /// its `height`, how deep it is and how far the panel is scrolled
    /// before it is whole.
    MenuShade,
    /// The thin bar that says where in a panel of the menu taller than its
    /// screen one is, at its right while it scrolls (ADR 123's addendum of
    /// 9 December 2026): its ground and corners, and its `min-width`, how
    /// wide it is.
    MenuScrollbar,
    /// The notice that says something is wrong.
    Notice,
    /// The first line of the notice.
    NoticeHeading,
    /// The mark shown while a program takes pictures of the screen: a
    /// dot in its text colour on its background. It cannot be hidden.
    Capture,
    /// The line round a screen while it is shared or recorded: its border.
    /// It is in no picture of the screen.
    CaptureBorder,
    /// What the compositor says of something the pointer rests on, such
    /// as the mark: what is being done, and by which program.
    Tooltip,
    /// The panel's bar along the edge of a screen. Its margin is room
    /// left between it and the edges of the screen.
    Panel,
    /// A workspace on the panel. It is [`State::Active`] when it is the
    /// one being shown, and [`State::Focused`] while the keyboard rings it.
    Workspace,
    /// A window on the panel. It is [`State::Active`] when it is the one
    /// with focus, and [`State::Focused`] while the keyboard rings it.
    Task,
    /// The time on the panel, and what says the session is kept awake. It
    /// is [`State::Focused`] while the keyboard rings it.
    Clock,
    /// What hangs from a bar, as the month from the clock: a box drawn as
    /// its program draws it, placed by the compositor, which draws its glass
    /// and shadow under it, and has it come and go over its transition.
    /// It is any pop-up of a component's panel.
    Popover,
    /// A row, a button or a heading in a popover, [`State::Hovered`]
    /// under the pointer.
    PopoverItem,
    /// A day of the month a popover shows: [`State::Hovered`] under the
    /// pointer, [`State::Focused`] in the week or the weekday of the day
    /// that is, and [`State::Active`] today. Its height, its `min-width`,
    /// or how tall a line of what is written in a day, an arrow, the month
    /// or a day of the week is with what is drawn round it, whichever is
    /// most, is how large a day is (ADR 136), and its margin the room
    /// between days.
    PopoverDay,
    /// A day of the month before or after, filling the weeks the month
    /// shown begins and ends in: in the same states as a
    /// [`Part::PopoverDay`], and as large, its own words counted too.
    PopoverDayOutside,
    /// The launcher: the box that programs are picked from.
    Launcher,
    /// Where what is being looked for is typed in the launcher.
    LauncherInput,
    /// What is chosen of what is typed in the launcher, as Ctrl+A chooses
    /// it: its colour, and its background behind it.
    LauncherSelection,
    /// Escape, drawn as a key at the right end of the launcher's field,
    /// which clears what is typed and then closes it (ADR 123): its box,
    /// and its name in its colour and font.
    LauncherInputKey,
    /// A program in the launcher's list: its name, and under it what it
    /// says of itself, if that is shown, each in half of the room inside
    /// its padding, and its icon as tall as both. It is
    /// [`State::Active`] when it is the one that would be started.
    LauncherItem,
    /// What a program in the launcher's list says of itself, under its
    /// name. It is [`State::Active`] with its program.
    LauncherDescription,
    /// The key that Enter is, drawn as a key at the end of the row of the
    /// launcher's list that Enter will take (ADR 123): its box, and its
    /// sign or its name in its colour and font. It is [`State::Active`]
    /// with its row.
    LauncherItemKey,
    /// A program in the launcher's grid of every program: its icon, and
    /// its name under it, in one line. It is as wide as its `min-width`,
    /// the icon half as wide as the room inside its padding, and as tall
    /// as those and its name. It is [`State::Active`] when it is the one
    /// that would be started.
    LauncherTile,
    /// The best of all the launcher found, alone at the top in the mode
    /// that finds everything: a row as `launcher-item` is, its border
    /// saying it is what Enter takes while nothing is lit. It is
    /// [`State::Active`] when it is lit.
    LauncherTop,
    /// The heading over each section of what the launcher found: its
    /// colour, font and padding.
    LauncherHeading,
    /// The glass each of the launcher's modes stands on, over it, shown
    /// while the pointer is over the launcher or them, and while the
    /// keyboard is on them: its ground, curve and shadow; in the built-in
    /// theme it has no border or padding, and is exactly its mode.
    LauncherModes,
    /// A mode on its glass, its sign beside its name and its digit:
    /// [`State::Active`] for the one shown, [`State::Hovered`] under the
    /// pointer, and [`State::Focused`] for the one the keyboard is on.
    LauncherMode,
    /// The key that goes to a mode, after its name on its glass: the sign of
    /// the key held and the digit, in its colour, and its font for the
    /// digit; [`State::Active`], [`State::Hovered`] and [`State::Focused`]
    /// with its mode. `display: none` leaves
    /// it out, and the mode's button is narrower by it.
    LauncherModeKey,
    /// The line at the launcher's foot, under a hairline, that says what
    /// the keys do and how many are found (ADR 123), in its colour and
    /// font.
    LauncherLegend,
    /// A key in the line at the launcher's foot, drawn as a key: its box,
    /// and its sign or its name in its colour and font.
    LauncherLegendKey,
    /// The faint dot between one thing the line at the launcher's foot
    /// says and the next (ADR 123): only its colour is used.
    LauncherLegendSeparator,
    /// How many are found, at the right of the line at the launcher's foot
    /// (ADR 123), in its colour and font.
    LauncherLegendCount,
    /// The whole of the screen behind the launcher while it is open. Only
    /// its background is used.
    LauncherBackdrop,
    /// A notification: what a program has to tell the user. It is
    /// [`State::Urgent`] when the program marked it critical,
    /// [`State::Hovered`] under the pointer, and [`State::Focused`] while
    /// it has the keyboard, and not one of its buttons. Its margin is room
    /// kept between it, the next one and the edges of the screen.
    Notification,
    /// The first line of a notification, which says what it is about. It,
    /// and the rest of what is in a notification, is in the notification's
    /// [`State::Urgent`], [`State::Hovered`] and [`State::Focused`].
    NotificationTitle,
    /// The rest of what a notification says.
    NotificationBody,
    /// How full something is that a notification tells of, such as the
    /// volume: a thin bar under what it says, whose background is the
    /// whole and whose colour is how much of it is full. The number after
    /// it is in [`Part::NotificationBody`]'s font and
    /// [`Part::NotificationTitle`]'s colour.
    NotificationLevel,
    /// A button of a notification, which does what its sender offers:
    /// [`State::Hovered`] under the pointer, [`State::Pressed`] held and
    /// [`State::Focused`] with the keyboard on it; it is in the
    /// notification's [`State::Urgent`] as its own, and in its
    /// notification's pointer and keyboard as those of the part it is in,
    /// [`Part::holder`].
    NotificationButton,
    /// The question the portals put to the user, over everything: whether
    /// an application may have what it asks for. Its border is also the
    /// ring of the loupe a colour is picked with.
    Question,
    /// What giving an application what it asks for would let it see.
    QuestionDetail,
    /// A button of the question. The one that gives is [`State::Active`].
    QuestionButton,
    /// The box that asks for a password, as `omorfos-ask` and the pinentry
    /// draw it, over the dim of the session: drawn as a question is, the
    /// compositor drawing its glass and shadow under it.
    Password,
    /// What the box that asks for a password says of what it is for.
    PasswordDetail,
    /// A button of the box that asks for a password: the one that gives
    /// is [`State::Active`], and they are as a question's are.
    PasswordButton,
    /// Where the password is typed: [`State::Focused`] while it is typed
    /// into, [`State::Disabled`] while it is checked.
    PasswordInput,
    /// What is chosen of the password typed, in its field's states.
    PasswordSelection,
    /// The lock screen, which covers every screen: its background.
    Lock,
    /// What the lock screen asks, in its middle: its text colour and font
    /// are of who is to unlock and what is said, its box the disc of one
    /// with no picture of their own, and its transition how it comes and
    /// goes, as it is [`State::Closing`].
    LockDialog,
    /// A button of the lock screen, as a question's is.
    LockButton,
    /// Where the lock screen's password is typed, as the box that asks for
    /// a password has it.
    LockInput,
    /// What is chosen of what is typed on the lock screen.
    LockSelection,
    /// The time on the lock screen, written large in its colour and font.
    LockClock,
    /// The switcher on `Alt+Tab`: the box the windows are shown in, in the
    /// middle of the screen, or under them where they stand on a diagonal,
    /// with the title of the one picked.
    Switcher,
    /// A window's place in the switcher in rows, its picture over its
    /// title. The one picked is [`State::Active`]. Its `min-width` is how
    /// wide each is.
    SwitcherItem,
    /// The title of a window in the switcher, [`State::Active`] with its
    /// window's place.
    SwitcherTitle,
    /// A window in the switcher on a diagonal: its border round its
    /// picture, its padding away. Only its border, padding and corners are
    /// used. The one picked is [`State::Active`].
    SwitcherWindow,
    /// The screen behind the switcher while it is open: its background dims
    /// it, and its `backdrop-filter` blurs what is behind.
    SwitcherBackdrop,
    /// A window in the overview: its border round its picture, its padding
    /// away. The one picked, by the pointer or the arrows, is
    /// [`State::Active`]. Only its border, padding and corners are used.
    OverviewWindow,
    /// The title of the window picked in the overview, under it.
    OverviewTitle,
    /// A workspace in the overview's strip: its border round it. The one
    /// shown is [`State::Active`], and one under the pointer
    /// [`State::Hovered`]. Only its border and corners are used.
    OverviewWorkspace,
    /// The button after the overview's strip that makes a new workspace:
    /// its border, and the plus in its middle in its colour. It is
    /// [`State::Hovered`] under the pointer.
    OverviewAdd,
    /// The button on a window, or a workspace, in the overview that closes
    /// it: its border the ring round it, its background the disc inside,
    /// and its colour the cross on it, as large as the button is. On the
    /// window picked it is [`State::Active`], with the window.
    OverviewClose,
    /// The screen behind the overview while it is open: its background dims
    /// it, and its `backdrop-filter` blurs what is behind.
    OverviewBackdrop,
    /// The screens shown still to pick what a picture is to be of: its
    /// background dims what is not picked, and its border is round what
    /// is drawn.
    Picker,
    /// What the compositor dims the session with while a prompt asks for a
    /// secret, such as the administrator's password: its background.
    Sealed,
    /// "About omorfos", over everything in the middle of the screen: the
    /// mark, the version, and what omorfos is made with that is someone
    /// else's, in its text colour.
    About,
    /// The name at the top of "About", and the heading of the card of the
    /// keys that matter.
    AboutHeading,
    /// The heading over a section of what "About" and the card of the keys
    /// list: what the computer is, each list of what is someone else's, and
    /// each group of keys; drawn as a section's heading in the launcher is,
    /// with the margin above the first left out (ADR 123).
    AboutSection,
    /// Whose each thing is, under it, and the kind of each thing the
    /// computer has.
    AboutDetail,
    /// The button of "About" that copies what the computer is, `:hover`
    /// under the pointer.
    AboutButton,
    /// The button that closes a card, in its top corner on the side a
    /// titlebar's buttons are (ADR 123): its bead, its cross in its colour,
    /// its margin round it making the box a press takes;
    /// [`State::Focused`] while the keyboard is on it.
    AboutClose,
    /// The line at the foot of a card that says how it is put away (ADR
    /// 123), in its colour and font.
    AboutLegend,
    /// A key in the line at a card's foot, drawn as a key where keys are
    /// drawn by their signs: its box, and its name in its colour and font.
    AboutLegendKey,
    /// What a card lists, under its head, which scrolls where it is longer
    /// than the room for it: only its outline is used, which says that the
    /// keyboard is on it, [`State::Focused`], and scrolls it (ADR 123).
    AboutList,
    /// The shade at an edge of a card's list past which there is more,
    /// which grows with how far it is scrolled (ADR 123): its colour, and
    /// its `height`, how deep it is and how far the list is scrolled before
    /// it is whole. It is [`State::Focused`] with its list.
    AboutShade,
    /// The thin bar that says where in a card's list one is, while the
    /// pointer is over it and for a moment after it is scrolled (ADR 123):
    /// its ground and corners, and its `min-width`, how wide it is; under
    /// the pointer, and held, as it is dragged; [`State::Focused`] with its
    /// list.
    AboutScrollbar,
    /// A row of what a card lists, which has a line over it (ADR 123): its
    /// border, and its `height`, the least it is drawn; and its outline
    /// while the keyboard is on it, as on a row cut short, which shows all
    /// of itself then (ADR 123's addendum).
    AboutItem,
    /// What a thing is on "About", at the right of its row (ADR 123), in its
    /// colour and font.
    AboutValue,
    /// The version on "About", beside its name, in a small pill (ADR 123):
    /// its box, colour and font.
    AboutVersion,
    /// The box set into "About" that lists what is someone else's and
    /// scrolls, where the screen has the room for it (ADR 123): its ground,
    /// border, corners and padding.
    AboutBox,
    /// A key on the card of the keys that matter, drawn as a key (#249):
    /// its box, and its name or sign in its colour and font.
    AboutKey,
    /// What says a window is being moved or resized by the keyboard, in
    /// the middle of it while it is (ADR 116): what is done to which, where
    /// it is or how large, and the keys, in its text colour.
    Moving,
    /// Where the window is on its screen, or how large it is to be.
    MovingDetail,
    /// A key that moves or resizes the window, or keeps or puts it back,
    /// drawn as a key: its box, and its name or sign in its colour.
    MovingKey,
    /// The heading of each step of the welcome card (ADR 123), in its
    /// colour and font: the rest of the card is drawn in "About"'s parts
    /// (ADR 126).
    WelcomeHeading,
    /// A picture the welcome card offers to choose by, a scheme or a
    /// wallpaper (ADR 126): its box, which is rounded no more than its
    /// padding, so that the picture keeps inside it, under the pointer,
    /// with the keyboard on it, in use, and held.
    WelcomeThumbnail,
    /// A button of the welcome card, as a question's is: the one that
    /// goes on is [`State::Active`].
    WelcomeButton,
    /// A table in an application's window, as the task manager's list of
    /// processes (ADR 138): its ground, over the window's, none in the
    /// built-in theme, and the colour and font of what it says where no row
    /// is to be shown, as "Nothing matches". It is in no state itself; its
    /// headings and rows are.
    Table,
    /// The heading of a column of a table: its box, colour and font, its
    /// `height`, and its padding, which is the room either side of every
    /// cell of its column too, so that each stands under its heading. It
    /// is [`State::Active`] for the column the rows are sorted by,
    /// `:state(sorted)`, which a sign of the direction stands beside, in
    /// its colour; [`State::Hovered`] under the pointer; and
    /// [`State::Focused`] where the keyboard is on it.
    TableHeader,
    /// A row of a table: its box, colour and font, the font of its figures
    /// being the theme's `--font-monospace` at its size, and its `height`.
    /// It is [`State::Hovered`] under the pointer, [`State::Active`] for
    /// the row chosen, `:checked`, [`State::Focused`] where the keyboard is
    /// on that row, and [`State::Disabled`] where what it is of has ended,
    /// which it says in words too.
    TableRow,
    /// The thin bar that says where in a table's rows one is, at its right,
    /// while there are more than it shows: its ground and corners, its
    /// `min-width`, how wide it is, and its right margin, the room between
    /// it and the table's edge.
    TableScrollbar,
    /// The shade at an edge of a table's rows past which there are more,
    /// under its headings once it is scrolled and at its foot while more
    /// are below, as a card's list has it (ADR 123, ADR 138); and of the
    /// task manager's list of graphs: its colour, and its `height`, how
    /// deep it is and how far the rows are scrolled before it is whole.
    TableShade,
    /// A chart in an application's window, as the task manager's graphs
    /// (ADR 138): its box, drawn under all of it, and its border and
    /// padding, the room round its axes and what is written along them;
    /// and its `min-width`, how narrow it may be where charts stand side by
    /// side, as in the task manager's grid of graphs. It is
    /// [`State::Focused`] where the keyboard is on it, and so is each of its
    /// parts with it.
    Chart,
    /// The axes of a chart, drawn as the box of the room its readings are
    /// drawn in, whose left border is the axis of the figure and whose
    /// bottom border is the axis of time; and the colour and font of what
    /// is written along them, the figures in the theme's
    /// `--font-monospace` at its size.
    ChartAxis,
    /// The lines of a chart's readings, one for each series, drawn in its
    /// colour and told apart by their dashes; its background is what is
    /// under the first, where the chart's caller asks for it filled.
    ChartLine,
    /// The fine line across a chart at the moment pointed at, from the top
    /// of its readings to the axis of time, a pixel of the screen wide, in
    /// its colour: the same moment on every chart shown (ADR 138).
    ChartCrosshair,
    /// The box beside the reading pointed at in a chart, which said what
    /// its caller says of it, a line at a time: its box, its padding, and
    /// the colour and font of its lines. Drawn by nothing since 8 December
    /// 2026, when what is said of the moment pointed at went to each
    /// graph's head, so that nothing covers a graph (ADR 138); kept, as
    /// a theme may name it.
    ChartReadout,
    /// A chip of a row of them, which choose one of a few, as the task
    /// manager's views (ADR 138, DESIGN.md): its box, a pill, its colour
    /// and font, its `height` and its padding. It is [`State::Active`] for
    /// the one chosen, `:checked`, [`State::Hovered`] under the pointer,
    /// and [`State::Focused`] where the keyboard is on it, the row being
    /// one stop of Tab.
    Chip,
    /// The task manager's window (ADR 138): its ground, over the window's,
    /// which is its titlebar's glass, none in the built-in theme; the
    /// colour and font of what is written straight on it, as what has just
    /// happened; and its padding, the room at every side of what is in it.
    /// It is in no state itself.
    Tasks,
    /// The task manager's search: its box, colour and font, its `height`,
    /// its padding, inside which a sign of a magnifier stands before what
    /// is typed, and its `max-width`. It is [`State::Hovered`] under the
    /// pointer and [`State::Focused`] where it has the keyboard while the
    /// keyboard is used, `:focus`.
    TasksInput,
    /// What the task manager's search says while nothing is typed in it,
    /// and the sign of the magnifier: their colour.
    TasksPlaceholder,
    /// What is chosen of what is typed in the task manager's search: its
    /// ground and colour.
    TasksSelection,
    /// A button of the task manager's window, as Hold, Show as tables and
    /// End task: its box, colour and font, its `height` and its padding,
    /// inside which a sign may stand before its words. It is
    /// [`State::Active`] for Hold while everything is held, `:checked`;
    /// [`State::Hovered`] under the pointer; [`State::Pressed`] held,
    /// `:active`; [`State::Focused`] where the keyboard is on it while the
    /// keyboard is used; and [`State::Disabled`] while it can do nothing,
    /// as End task with no process chosen.
    TasksButton,
    /// A tile of the task manager's window, in which a figure is said, as
    /// over its processes, or a graph is drawn, as in its resources: its
    /// box, its padding, and the colour and font of what it is of and of
    /// what goes with its figure. It is in no state itself.
    TasksTile,
    /// The figure of a tile of the task manager's window, as large as it
    /// is said: its colour and font.
    TasksFigure,
    /// The title of a tile of the task manager's window in which a graph
    /// is drawn, what the graph is of: its colour and font.
    TasksHeading,
    /// The bar along the foot of the task manager's window, where what has
    /// just happened is said and End task stands: its box, its edge along
    /// its top, its `height`, its padding above and below what is in it,
    /// and the colour and font of the hint it gives. It is in no state
    /// itself.
    TasksFooter,
    /// The heading of a menu drawn in a program's own window, as the task
    /// manager's View, which says what its rows choose: its colour and
    /// font, its `height` and its padding, the room before its words being
    /// that before a row's sign. It is in no state itself.
    MenuHeading,
    /// The column of a program's window that holds its views, as the task
    /// manager's Processes and Resources (DESIGN.md): its ground, its edge
    /// along the content, its padding round its entries, and its
    /// `min-width`, which is how wide it is. Where the window is narrower
    /// than it and the content's `min-width` together, it folds away by
    /// itself. Folded away, it is drawn the same over the content while the
    /// keyboard is in it, sliding there over its transition, and away over
    /// the one it has [`State::Closing`], `:state(closing)`, its only
    /// state.
    Sidebar,
    /// An entry of a sidebar, which shows a view: its box, its colour and
    /// font, its `height` and its padding. It is [`State::Active`] for the
    /// view shown, `:checked`, [`State::Hovered`] under the pointer, and
    /// [`State::Focused`] where the keyboard is on it while the keyboard is
    /// used, the entries being one stop of Tab.
    SidebarItem,
}

impl Part {
    /// Every part there is.
    pub const ALL: [Self; 125] = [
        Self::Desktop,
        Self::Window,
        Self::TileLine,
        Self::Offer,
        Self::Titlebar,
        Self::Tab,
        Self::WindowControls,
        Self::ButtonClose,
        Self::ButtonMaximize,
        Self::ButtonMinimize,
        Self::Menu,
        Self::MenuItem,
        Self::MenuSeparator,
        Self::MenuSign,
        Self::MenuKeys,
        Self::MenuShade,
        Self::MenuScrollbar,
        Self::Notice,
        Self::NoticeHeading,
        Self::Capture,
        Self::CaptureBorder,
        Self::Tooltip,
        Self::Panel,
        Self::Workspace,
        Self::Task,
        Self::Clock,
        Self::Popover,
        Self::PopoverItem,
        Self::PopoverDay,
        Self::PopoverDayOutside,
        Self::Launcher,
        Self::LauncherInput,
        Self::LauncherSelection,
        Self::LauncherInputKey,
        Self::LauncherItem,
        Self::LauncherDescription,
        Self::LauncherItemKey,
        Self::LauncherTile,
        Self::LauncherTop,
        Self::LauncherHeading,
        Self::LauncherModes,
        Self::LauncherMode,
        Self::LauncherModeKey,
        Self::LauncherLegend,
        Self::LauncherLegendKey,
        Self::LauncherLegendSeparator,
        Self::LauncherLegendCount,
        Self::LauncherBackdrop,
        Self::Notification,
        Self::NotificationTitle,
        Self::NotificationBody,
        Self::NotificationLevel,
        Self::NotificationButton,
        Self::Question,
        Self::QuestionDetail,
        Self::QuestionButton,
        Self::Password,
        Self::PasswordDetail,
        Self::PasswordButton,
        Self::PasswordInput,
        Self::PasswordSelection,
        Self::Lock,
        Self::LockDialog,
        Self::LockButton,
        Self::LockInput,
        Self::LockSelection,
        Self::LockClock,
        Self::Switcher,
        Self::SwitcherItem,
        Self::SwitcherTitle,
        Self::SwitcherWindow,
        Self::SwitcherBackdrop,
        Self::OverviewWindow,
        Self::OverviewTitle,
        Self::OverviewWorkspace,
        Self::OverviewAdd,
        Self::OverviewClose,
        Self::OverviewBackdrop,
        Self::Picker,
        Self::Sealed,
        Self::About,
        Self::AboutHeading,
        Self::AboutSection,
        Self::AboutDetail,
        Self::AboutButton,
        Self::AboutClose,
        Self::AboutLegend,
        Self::AboutLegendKey,
        Self::AboutList,
        Self::AboutShade,
        Self::AboutScrollbar,
        Self::AboutItem,
        Self::AboutValue,
        Self::AboutVersion,
        Self::AboutBox,
        Self::AboutKey,
        Self::Moving,
        Self::MovingDetail,
        Self::MovingKey,
        Self::WelcomeHeading,
        Self::WelcomeThumbnail,
        Self::WelcomeButton,
        Self::Table,
        Self::TableHeader,
        Self::TableRow,
        Self::TableScrollbar,
        Self::TableShade,
        Self::Chart,
        Self::ChartAxis,
        Self::ChartLine,
        Self::ChartCrosshair,
        Self::ChartReadout,
        Self::Chip,
        Self::Tasks,
        Self::TasksInput,
        Self::TasksPlaceholder,
        Self::TasksSelection,
        Self::TasksButton,
        Self::TasksTile,
        Self::TasksFigure,
        Self::TasksHeading,
        Self::TasksFooter,
        Self::MenuHeading,
        Self::Sidebar,
        Self::SidebarItem,
    ];

    /// The name a stylesheet called the part by before ADR 110, kept only
    /// to say what it is called now.
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "a table, an arm for each part")]
    pub const fn former(self) -> &'static str {
        match self {
            Self::Desktop => "desktop",
            Self::Window => "window",
            Self::TileLine => "tile-line",
            Self::Offer => "offer",
            Self::Titlebar => "titlebar",
            Self::Tab => "tab",
            Self::WindowControls => "windowcontrols",
            Self::ButtonClose => "button-close",
            Self::ButtonMaximize => "button-maximize",
            Self::ButtonMinimize => "button-minimize",
            Self::Menu => "menu",
            Self::MenuItem => "menu-item",
            Self::MenuSeparator => "menu-separator",
            Self::MenuSign => "menu-sign",
            Self::MenuKeys => "menu-keys",
            Self::MenuShade => "menu-shade",
            Self::MenuScrollbar => "menu-scrollbar",
            Self::Notice => "notice",
            Self::NoticeHeading => "notice-heading",
            Self::Capture => "capture",
            Self::CaptureBorder => "capture-border",
            Self::Tooltip => "tooltip",
            Self::Panel => "panel",
            Self::Workspace => "workspace",
            Self::Task => "task",
            Self::Clock => "clock",
            Self::Popover => "popover",
            Self::PopoverItem => "popover-item",
            Self::PopoverDay => "popover-day",
            Self::PopoverDayOutside => "popover-day-outside",
            Self::Launcher => "launcher",
            Self::LauncherInput => "launcher-input",
            Self::LauncherSelection => "launcher-input-selection",
            Self::LauncherInputKey => "launcher-input-key",
            Self::LauncherItem => "launcher-item",
            Self::LauncherDescription => "launcher-description",
            Self::LauncherItemKey => "launcher-item-key",
            Self::LauncherTile => "launcher-tile",
            Self::LauncherTop => "launcher-top",
            Self::LauncherHeading => "launcher-heading",
            Self::LauncherModes => "launcher-modes",
            Self::LauncherMode => "launcher-mode",
            Self::LauncherModeKey => "launcher-mode-key",
            Self::LauncherLegend => "launcher-legend",
            Self::LauncherLegendKey => "launcher-legend-key",
            Self::LauncherLegendSeparator => "launcher-legend-separator",
            Self::LauncherLegendCount => "launcher-legend-count",
            Self::LauncherBackdrop => "launcher-backdrop",
            Self::Notification => "notification",
            Self::NotificationTitle => "notification-title",
            Self::NotificationBody => "notification-body",
            Self::NotificationLevel => "notification-level",
            Self::NotificationButton => "notification-button",
            Self::Question => "question",
            Self::QuestionDetail => "question-detail",
            Self::QuestionButton => "question-button",
            Self::Password => "password",
            Self::PasswordDetail => "password-detail",
            Self::PasswordButton => "password-button",
            Self::PasswordInput => "password-input",
            Self::PasswordSelection => "password-input-selection",
            Self::Lock => "lock",
            Self::LockDialog => "lock-question",
            Self::LockButton => "lock-button",
            Self::LockInput => "lock-input",
            Self::LockSelection => "lock-input-selection",
            Self::LockClock => "lock-clock",
            Self::Switcher => "switcher",
            Self::SwitcherItem => "switcher-item",
            Self::SwitcherTitle => "switcher-title",
            Self::SwitcherWindow => "switcher-window",
            Self::SwitcherBackdrop => "switcher-backdrop",
            Self::OverviewWindow => "overview-window",
            Self::OverviewTitle => "overview-title",
            Self::OverviewWorkspace => "overview-workspace",
            Self::OverviewAdd => "overview-add",
            Self::OverviewClose => "overview-close",
            Self::OverviewBackdrop => "overview-backdrop",
            Self::Picker => "picker",
            Self::Sealed => "sealed",
            Self::About => "about",
            Self::AboutHeading => "about-heading",
            Self::AboutSection => "about-section",
            Self::AboutDetail => "about-detail",
            Self::AboutButton => "about-button",
            Self::AboutClose => "about-close",
            Self::AboutLegend => "about-legend",
            Self::AboutLegendKey => "about-legend-key",
            Self::AboutList => "about-list",
            Self::AboutShade => "about-shade",
            Self::AboutScrollbar => "about-scrollbar",
            Self::AboutItem => "about-item",
            Self::AboutValue => "about-value",
            Self::AboutVersion => "about-version",
            Self::AboutBox => "about-box",
            Self::AboutKey => "about-key",
            Self::Moving => "moving",
            Self::MovingDetail => "moving-detail",
            Self::MovingKey => "moving-key",
            Self::WelcomeHeading => "welcome-heading",
            Self::WelcomeThumbnail => "welcome-thumbnail",
            Self::WelcomeButton => "welcome-button",
            Self::Table => "table",
            Self::TableHeader => "table-heading",
            Self::TableRow => "table-row",
            Self::TableScrollbar => "table-scrollbar",
            Self::TableShade => "table-shade",
            Self::Chart => "chart",
            Self::ChartAxis => "chart-axis",
            Self::ChartLine => "chart-line",
            Self::ChartCrosshair => "chart-crosshair",
            Self::ChartReadout => "chart-readout",
            Self::Chip => "chip",
            Self::Tasks => "tasks",
            Self::TasksInput => "tasks-input",
            Self::TasksPlaceholder => "tasks-input-placeholder",
            Self::TasksSelection => "tasks-input-selection",
            Self::TasksButton => "tasks-button",
            Self::TasksTile => "tasks-tile",
            Self::TasksFigure => "tasks-tile-figure",
            Self::TasksHeading => "tasks-tile-heading",
            Self::TasksFooter => "tasks-footer",
            Self::MenuHeading => "menu-heading",
            Self::Sidebar => "sidebar",
            Self::SidebarItem => "sidebar-item",
        }
    }

    /// The part this one is in whose pointer and keyboard it is drawn in
    /// apart from its own, as in `controls:hover button.close`, to give it
    /// a look for while that part is in some states: the three buttons of
    /// a titlebar are in [`Part::WindowControls`], and a notification's
    /// buttons in [`Part::Notification`]. Nothing, for a part in no other.
    #[must_use]
    pub const fn holder(self) -> Option<Self> {
        match self {
            Self::ButtonClose | Self::ButtonMaximize | Self::ButtonMinimize => {
                Some(Self::WindowControls)
            }
            Self::NotificationButton => Some(Self::Notification),
            _ => None,
        }
    }

    /// The parts that are in another, as [`Part::holder`] says, in order.
    pub const HELD: [Self; 4] = [
        Self::ButtonClose,
        Self::ButtonMaximize,
        Self::ButtonMinimize,
        Self::NotificationButton,
    ];

    /// The states of a part that holds others, as [`Part::holder`] says,
    /// that what it holds is drawn in apart from its own: the titlebar's
    /// controls are focused with their frame, and hovered with the pointer
    /// on any of their buttons; a notification has the keyboard, or the
    /// pointer is on it.
    pub const HOLDER_STATES: [State; 2] = [State::Focused, State::Hovered];

    /// The part whose colour and font this one inherits where no rule
    /// gives it its own (ADR 110): the one at the longest path its own
    /// begins with, what is there to be named and draws nothing, as a
    /// `list`, passed over; for what is behind an element or chosen in
    /// it, `::backdrop` or `::selection`, that element. Nothing, for a
    /// part that inherits from `:root`.
    #[expect(clippy::too_many_lines, reason = "a table, an arm for each part")]
    pub(crate) const fn parent(self) -> Option<Self> {
        match self {
            Self::TileLine | Self::Offer => Some(Self::Desktop),
            Self::Titlebar => Some(Self::Window),
            Self::Tab | Self::WindowControls => Some(Self::Titlebar),
            Self::ButtonClose | Self::ButtonMaximize | Self::ButtonMinimize => {
                Some(Self::WindowControls)
            }
            Self::MenuItem
            | Self::MenuSeparator
            | Self::MenuShade
            | Self::MenuScrollbar
            | Self::MenuHeading => Some(Self::Menu),
            Self::MenuSign | Self::MenuKeys => Some(Self::MenuItem),
            Self::NoticeHeading => Some(Self::Notice),
            Self::Workspace | Self::Task | Self::Clock => Some(Self::Panel),
            Self::PopoverItem | Self::PopoverDay | Self::PopoverDayOutside => Some(Self::Popover),
            Self::LauncherInput
            | Self::LauncherItem
            | Self::LauncherTile
            | Self::LauncherTop
            | Self::LauncherHeading
            | Self::LauncherModes
            | Self::LauncherLegend
            | Self::LauncherBackdrop => Some(Self::Launcher),
            Self::LauncherSelection | Self::LauncherInputKey => Some(Self::LauncherInput),
            Self::LauncherDescription | Self::LauncherItemKey => Some(Self::LauncherItem),
            Self::LauncherMode => Some(Self::LauncherModes),
            Self::LauncherModeKey => Some(Self::LauncherMode),
            Self::LauncherLegendKey | Self::LauncherLegendSeparator | Self::LauncherLegendCount => {
                Some(Self::LauncherLegend)
            }
            Self::NotificationTitle
            | Self::NotificationBody
            | Self::NotificationLevel
            | Self::NotificationButton => Some(Self::Notification),
            Self::QuestionDetail | Self::QuestionButton => Some(Self::Question),
            Self::PasswordDetail | Self::PasswordButton | Self::PasswordInput => {
                Some(Self::Password)
            }
            Self::PasswordSelection => Some(Self::PasswordInput),
            Self::LockDialog | Self::LockClock => Some(Self::Lock),
            Self::LockButton | Self::LockInput => Some(Self::LockDialog),
            Self::LockSelection => Some(Self::LockInput),
            Self::SwitcherItem | Self::SwitcherWindow | Self::SwitcherBackdrop => {
                Some(Self::Switcher)
            }
            Self::SwitcherTitle => Some(Self::SwitcherItem),
            Self::OverviewClose => Some(Self::OverviewWindow),
            Self::AboutHeading
            | Self::AboutSection
            | Self::AboutDetail
            | Self::AboutButton
            | Self::AboutClose
            | Self::AboutLegend
            | Self::AboutList
            | Self::AboutItem
            | Self::AboutValue
            | Self::AboutVersion
            | Self::AboutBox
            | Self::AboutKey => Some(Self::About),
            Self::AboutLegendKey => Some(Self::AboutLegend),
            Self::AboutShade | Self::AboutScrollbar => Some(Self::AboutList),
            Self::MovingDetail | Self::MovingKey => Some(Self::Moving),
            Self::TableHeader | Self::TableRow | Self::TableScrollbar | Self::TableShade => {
                Some(Self::Table)
            }
            Self::ChartAxis | Self::ChartLine | Self::ChartCrosshair | Self::ChartReadout => {
                Some(Self::Chart)
            }
            Self::TasksInput | Self::TasksButton | Self::TasksTile | Self::TasksFooter => {
                Some(Self::Tasks)
            }
            Self::TasksPlaceholder | Self::TasksSelection => Some(Self::TasksInput),
            Self::TasksFigure | Self::TasksHeading => Some(Self::TasksTile),
            Self::SidebarItem => Some(Self::Sidebar),
            // At the root, or in what is there to be named and draws
            // nothing, as the overview and the welcome card are.
            Self::Desktop
            | Self::Window
            | Self::Menu
            | Self::Notice
            | Self::Capture
            | Self::CaptureBorder
            | Self::Tooltip
            | Self::Panel
            | Self::Popover
            | Self::Launcher
            | Self::Notification
            | Self::Question
            | Self::Password
            | Self::Lock
            | Self::Switcher
            | Self::OverviewWindow
            | Self::OverviewTitle
            | Self::OverviewWorkspace
            | Self::OverviewAdd
            | Self::OverviewBackdrop
            | Self::Picker
            | Self::Sealed
            | Self::About
            | Self::Moving
            | Self::WelcomeHeading
            | Self::WelcomeThumbnail
            | Self::WelcomeButton
            | Self::Table
            | Self::Chart
            | Self::Tasks
            | Self::Sidebar
            // In a row of chips, which draws nothing.
            | Self::Chip => None,
        }
    }
}

/// One element of a part's path in the tree of elements (ADR 110): its
/// type, its classes, and, for what is behind it over the whole screen,
/// the pseudo-element it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Node {
    /// Its type, as a selector names it: `button`.
    pub kind: &'static str,
    /// Its classes: `close` of `button.close`.
    pub classes: &'static [&'static str],
    /// The pseudo-element it is of its type, as `backdrop` of
    /// `launcher::backdrop`.
    pub pseudo: Option<&'static str>,
}

/// Where a state of a part is kept: in its own states, or in those of the
/// part it is in, as [`Part::holder`] says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// One of the part's own states.
    Own(State),
    /// One of the states of the part it is in.
    Holder(State),
}

impl Slot {
    /// The state it is, whoever's.
    pub(crate) const fn state(self) -> State {
        match self {
            Self::Own(state) | Self::Holder(state) => state,
        }
    }

    /// Whether a part is in it, while it is in `states` and the part it
    /// is in is in `holder`.
    pub(crate) const fn is_in(self, states: States, holder: States) -> bool {
        match self {
            Self::Own(state) => states.has(state),
            Self::Holder(state) => holder.has(state),
        }
    }
}

/// How a state of a part is written in a stylesheet, and on which element
/// of its path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spelling {
    /// The state it is.
    pub slot: Slot,
    /// Which element of the part's path it is written on, from the first.
    pub node: usize,
    /// As it is written after that element: `:hover`, `:state(urgent)`,
    /// `::selection`.
    pub name: &'static str,
}

/// An element of a type alone.
const fn node(kind: &'static str) -> Node {
    Node {
        kind,
        classes: &[],
        pseudo: None,
    }
}

/// An element of a type, of some classes.
const fn classed(kind: &'static str, classes: &'static [&'static str]) -> Node {
    Node {
        kind,
        classes,
        pseudo: None,
    }
}

/// What is behind an element of a type over the whole screen.
const fn backdrop(kind: &'static str) -> Node {
    Node {
        kind,
        classes: &[],
        pseudo: Some("backdrop"),
    }
}

/// What is chosen of what is typed in an element of a type.
const fn selection(kind: &'static str) -> Node {
    Node {
        kind,
        classes: &[],
        pseudo: Some("selection"),
    }
}

/// What an element of a type that is typed in says while nothing is.
const fn placeholder(kind: &'static str) -> Node {
    Node {
        kind,
        classes: &[],
        pseudo: Some("placeholder"),
    }
}

/// A state of the part itself, written on element `node` of its path.
const fn own(state: State, node: usize, name: &'static str) -> Spelling {
    Spelling {
        slot: Slot::Own(state),
        node,
        name,
    }
}

/// A state of the part it is in, as [`Part::holder`] says, written on
/// element `node` of its path.
const fn held(state: State, node: usize, name: &'static str) -> Spelling {
    Spelling {
        slot: Slot::Holder(state),
        node,
        name,
    }
}

const DESKTOP: Node = node("desktop");
const WINDOW: Node = node("window");
const TITLEBAR: Node = node("titlebar");
const CONTROLS: Node = node("controls");
const MENU: Node = node("menu");
const ITEM: Node = node("item");
const PANEL: Node = node("panel");
const POPOVER: Node = node("popover");
const CALENDAR: Node = node("calendar");
const LAUNCHER: Node = node("launcher");
const LIST: Node = node("list");
const MODES: Node = node("modes");
const BUTTON: Node = node("button");
const NOTIFICATION: Node = node("notification");
const QUESTION: Node = classed("dialog", &["question"]);
const PASSWORD: Node = classed("dialog", &["password"]);
const LOCK: Node = node("lock");
const DIALOG: Node = node("dialog");
const SWITCHER: Node = node("switcher");
const OVERVIEW: Node = node("overview");
const ABOUT: Node = classed("dialog", &["about"]);
const MOVING: Node = classed("dialog", &["move"]);
const WELCOME: Node = classed("dialog", &["welcome"]);
const TABLE: Node = node("table");
const CHART: Node = node("chart");
const TASKS: Node = node("tasks");

/// A window's focus, said of what is in it.
const WINDOW_FOCUS: Spelling = own(State::Focused, 0, ":focus-within");
/// A window that fills the screen or a part of it, said of what is in it.
const FULLSCREEN: Spelling = own(State::Fullscreen, 0, ":fullscreen");
/// Coming and going, said of the first element of a path.
const CLOSING: Spelling = own(State::Closing, 0, ":state(closing)");
/// The three buttons of a titlebar's states.
const TITLEBAR_BUTTON: [Spelling; 4] = [
    WINDOW_FOCUS,
    FULLSCREEN,
    own(State::Hovered, 3, ":hover"),
    held(State::Hovered, 2, ":hover"),
];
/// A question's button's states, written on element `at` of its path.
const fn question_button(at: usize) -> [Spelling; 5] {
    [
        own(State::Active, at, ":default"),
        own(State::Hovered, at, ":hover"),
        own(State::Focused, at, ":focus"),
        own(State::Pressed, at, ":active"),
        own(State::Disabled, at, ":disabled"),
    ]
}
/// The states of a field a secret is typed in, and of what is chosen in
/// it, written on element `at` of its path.
const fn field_states(at: usize) -> [Spelling; 2] {
    [
        own(State::Focused, at, ":focus"),
        own(State::Disabled, at, ":disabled"),
    ]
}
/// A day's states in the calendar.
const DAY: [Spelling; 3] = [
    own(State::Hovered, 2, ":hover"),
    own(State::Active, 2, ":state(today)"),
    own(State::Focused, 2, ":state(in-line)"),
];

impl Part {
    /// Where the part is in the tree of elements (ADR 110), from the
    /// element it is in at the root to itself.
    #[must_use]
    #[expect(clippy::too_many_lines, reason = "a table, an arm for each part")]
    pub const fn path(self) -> &'static [Node] {
        match self {
            Self::Desktop => &const { [DESKTOP] },
            Self::Window => &const { [WINDOW] },
            Self::TileLine => &const { [DESKTOP, node("separator")] },
            Self::Offer => &const { [DESKTOP, classed("button", &["offer"])] },
            Self::Titlebar => &const { [WINDOW, TITLEBAR] },
            Self::Tab => &const { [WINDOW, TITLEBAR, node("tab")] },
            Self::WindowControls => &const { [WINDOW, TITLEBAR, CONTROLS] },
            Self::ButtonClose => {
                &const { [WINDOW, TITLEBAR, CONTROLS, classed("button", &["close"])] }
            }
            Self::ButtonMaximize => {
                &const { [WINDOW, TITLEBAR, CONTROLS, classed("button", &["maximize"])] }
            }
            Self::ButtonMinimize => {
                &const { [WINDOW, TITLEBAR, CONTROLS, classed("button", &["minimize"])] }
            }
            Self::Menu => &const { [MENU] },
            Self::MenuItem => &const { [MENU, ITEM] },
            Self::MenuSeparator => &const { [MENU, node("separator")] },
            Self::MenuShade => &const { [MENU, node("shade")] },
            Self::MenuScrollbar => &const { [MENU, node("scrollbar")] },
            Self::MenuSign => &const { [MENU, ITEM, node("icon")] },
            Self::MenuKeys => &const { [MENU, ITEM, node("kbd")] },
            Self::Notice => &const { [node("notice")] },
            Self::NoticeHeading => &const { [node("notice"), node("heading")] },
            Self::Capture => &const { [node("capture")] },
            Self::CaptureBorder => &const { [classed("frame", &["capture"])] },
            Self::Tooltip => &const { [node("tooltip")] },
            Self::Panel => &const { [PANEL] },
            Self::Workspace => &const { [PANEL, node("workspace")] },
            Self::Task => &const { [PANEL, node("task")] },
            Self::Clock => &const { [PANEL, node("clock")] },
            Self::Popover => &const { [POPOVER] },
            Self::PopoverItem => &const { [POPOVER, ITEM] },
            Self::PopoverDay => &const { [POPOVER, CALENDAR, node("day")] },
            Self::PopoverDayOutside => &const { [POPOVER, CALENDAR, classed("day", &["outside"])] },
            Self::Launcher => &const { [LAUNCHER] },
            Self::LauncherInput => &const { [LAUNCHER, node("input")] },
            Self::LauncherSelection => &const { [LAUNCHER, selection("input")] },
            Self::LauncherInputKey => &const { [LAUNCHER, node("input"), node("kbd")] },
            Self::LauncherItem => &const { [LAUNCHER, LIST, ITEM] },
            Self::LauncherDescription => &const { [LAUNCHER, LIST, ITEM, node("description")] },
            Self::LauncherItemKey => &const { [LAUNCHER, LIST, ITEM, node("kbd")] },
            Self::LauncherTile => &const { [LAUNCHER, node("grid"), ITEM] },
            Self::LauncherTop => &const { [LAUNCHER, LIST, classed("item", &["top"])] },
            Self::LauncherHeading => &const { [LAUNCHER, LIST, node("heading")] },
            Self::LauncherModes => &const { [LAUNCHER, MODES] },
            Self::LauncherMode => &const { [LAUNCHER, MODES, BUTTON] },
            Self::LauncherModeKey => &const { [LAUNCHER, MODES, BUTTON, node("kbd")] },
            Self::LauncherLegend => &const { [LAUNCHER, node("legend")] },
            Self::LauncherLegendKey => &const { [LAUNCHER, node("legend"), node("kbd")] },
            Self::LauncherLegendSeparator => {
                &const { [LAUNCHER, node("legend"), node("separator")] }
            }
            Self::LauncherLegendCount => &const { [LAUNCHER, node("legend"), node("status")] },
            Self::LauncherBackdrop => &const { [backdrop("launcher")] },
            Self::Notification => &const { [NOTIFICATION] },
            Self::NotificationTitle => &const { [NOTIFICATION, node("title")] },
            Self::NotificationBody => &const { [NOTIFICATION, node("body")] },
            Self::NotificationLevel => &const { [NOTIFICATION, node("meter")] },
            Self::NotificationButton => &const { [NOTIFICATION, BUTTON] },
            Self::Question => &const { [QUESTION] },
            Self::QuestionDetail => &const { [QUESTION, node("detail")] },
            Self::QuestionButton => &const { [QUESTION, BUTTON] },
            Self::Password => &const { [PASSWORD] },
            Self::PasswordDetail => &const { [PASSWORD, node("detail")] },
            Self::PasswordButton => &const { [PASSWORD, BUTTON] },
            Self::PasswordInput => &const { [PASSWORD, node("input")] },
            Self::PasswordSelection => &const { [PASSWORD, selection("input")] },
            Self::Lock => &const { [LOCK] },
            Self::LockDialog => &const { [LOCK, DIALOG] },
            Self::LockButton => &const { [LOCK, DIALOG, BUTTON] },
            Self::LockInput => &const { [LOCK, DIALOG, node("input")] },
            Self::LockSelection => &const { [LOCK, DIALOG, selection("input")] },
            Self::LockClock => &const { [LOCK, node("clock")] },
            Self::Switcher => &const { [SWITCHER] },
            Self::SwitcherItem => &const { [SWITCHER, ITEM] },
            Self::SwitcherTitle => &const { [SWITCHER, ITEM, node("title")] },
            Self::SwitcherWindow => &const { [SWITCHER, node("thumbnail")] },
            Self::SwitcherBackdrop => &const { [backdrop("switcher")] },
            Self::OverviewWindow => &const { [OVERVIEW, node("thumbnail")] },
            Self::OverviewTitle => &const { [OVERVIEW, node("title")] },
            Self::OverviewWorkspace => &const { [OVERVIEW, node("workspace")] },
            Self::OverviewAdd => &const { [OVERVIEW, classed("button", &["add"])] },
            Self::OverviewClose => {
                &const { [OVERVIEW, node("thumbnail"), classed("button", &["close"])] }
            }
            Self::OverviewBackdrop => &const { [backdrop("overview")] },
            Self::Picker => &const { [node("picker")] },
            Self::Sealed => &const { [node("sealed")] },
            Self::About => &const { [ABOUT] },
            Self::AboutHeading => &const { [ABOUT, node("heading")] },
            Self::AboutSection => &const { [ABOUT, classed("heading", &["section"])] },
            Self::AboutDetail => &const { [ABOUT, node("detail")] },
            Self::AboutButton => &const { [ABOUT, BUTTON] },
            Self::AboutClose => &const { [ABOUT, classed("button", &["close"])] },
            Self::AboutLegend => &const { [ABOUT, node("legend")] },
            Self::AboutLegendKey => &const { [ABOUT, node("legend"), node("kbd")] },
            Self::AboutList => &const { [ABOUT, node("list")] },
            Self::AboutShade => &const { [ABOUT, node("list"), node("shade")] },
            Self::AboutScrollbar => &const { [ABOUT, node("list"), node("scrollbar")] },
            Self::AboutItem => &const { [ABOUT, node("item")] },
            Self::AboutValue => &const { [ABOUT, node("value")] },
            Self::AboutVersion => &const { [ABOUT, node("version")] },
            Self::AboutBox => &const { [ABOUT, node("box")] },
            Self::AboutKey => &const { [ABOUT, node("kbd")] },
            Self::Moving => &const { [MOVING] },
            Self::MovingDetail => &const { [MOVING, node("detail")] },
            Self::MovingKey => &const { [MOVING, node("kbd")] },
            Self::WelcomeHeading => &const { [WELCOME, node("heading")] },
            Self::WelcomeThumbnail => &const { [WELCOME, node("thumbnail")] },
            Self::WelcomeButton => &const { [WELCOME, BUTTON] },
            Self::Table => &const { [TABLE] },
            Self::TableHeader => &const { [TABLE, node("heading")] },
            Self::TableRow => &const { [TABLE, node("row")] },
            Self::TableScrollbar => &const { [TABLE, node("scrollbar")] },
            Self::TableShade => &const { [TABLE, node("shade")] },
            Self::Chart => &const { [CHART] },
            Self::ChartAxis => &const { [CHART, node("axis")] },
            Self::ChartLine => &const { [CHART, node("line")] },
            Self::ChartCrosshair => &const { [CHART, node("crosshair")] },
            Self::ChartReadout => &const { [CHART, node("readout")] },
            Self::Chip => &const { [node("chips"), node("chip")] },
            Self::Tasks => &const { [TASKS] },
            Self::TasksInput => &const { [TASKS, node("input")] },
            Self::TasksPlaceholder => &const { [TASKS, placeholder("input")] },
            Self::TasksSelection => &const { [TASKS, selection("input")] },
            Self::TasksButton => &const { [TASKS, BUTTON] },
            Self::TasksTile => &const { [TASKS, node("tile")] },
            Self::TasksFigure => &const { [TASKS, node("tile"), node("figure")] },
            Self::TasksHeading => &const { [TASKS, node("tile"), node("heading")] },
            Self::TasksFooter => &const { [TASKS, node("footer")] },
            Self::MenuHeading => &const { [MENU, node("heading")] },
            Self::Sidebar => &const { [node("sidebar")] },
            Self::SidebarItem => &const { [node("sidebar"), ITEM] },
        }
    }

    /// How each state the part can be in is written, and on which element
    /// of its path (ADR 110, addendum). A state not here is one a
    /// stylesheet cannot name of it.
    #[must_use]
    #[expect(
        clippy::too_many_lines,
        reason = "a table, an arm for each part that can be in a state"
    )]
    pub const fn spellings(self) -> &'static [Spelling] {
        match self {
            Self::Window => &const { [WINDOW_FOCUS, CLOSING, FULLSCREEN] },
            Self::Titlebar => &const { [WINDOW_FOCUS, FULLSCREEN] },
            Self::Tab => &const { [own(State::Active, 2, ":checked"), WINDOW_FOCUS, FULLSCREEN] },
            Self::WindowControls => {
                &const { [WINDOW_FOCUS, own(State::Hovered, 2, ":hover"), FULLSCREEN] }
            }
            Self::ButtonClose | Self::ButtonMaximize | Self::ButtonMinimize => &TITLEBAR_BUTTON,
            Self::Menu
            | Self::Notice
            | Self::Tooltip
            | Self::Panel
            | Self::Popover
            | Self::Launcher
            | Self::LauncherBackdrop
            | Self::Question
            | Self::Password
            | Self::Switcher
            | Self::About
            | Self::Moving
            | Self::Sidebar => &const { [CLOSING] },
            Self::MenuItem => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Pressed, 1, ":active"),
                        own(State::Disabled, 1, ":disabled"),
                    ]
                }
            }
            Self::AboutClose => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Pressed, 1, ":active"),
                    ]
                }
            }
            Self::MenuSign | Self::MenuKeys => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Active, 1, ":checked"),
                        own(State::Pressed, 1, ":active"),
                        own(State::Disabled, 1, ":disabled"),
                    ]
                }
            }
            Self::WelcomeThumbnail => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Active, 1, ":checked"),
                        own(State::Pressed, 1, ":active"),
                    ]
                }
            }
            Self::Workspace => {
                &const {
                    [
                        own(State::Active, 1, ":checked"),
                        own(State::Focused, 1, ":focus"),
                    ]
                }
            }
            Self::Task => {
                &const {
                    [
                        own(State::Active, 1, ":checked"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Closing, 1, ":state(closing)"),
                    ]
                }
            }
            Self::Clock => {
                &const {
                    [
                        own(State::Focused, 1, ":focus"),
                        own(State::Closing, 1, ":state(closing)"),
                    ]
                }
            }
            // A surface of its own over the launcher, which comes and goes
            // as it is shown (ADR 123); and what the lock screen asks, which
            // comes and goes in the lock, which stays.
            Self::LauncherModes | Self::LockDialog => {
                &const { [own(State::Closing, 1, ":state(closing)")] }
            }
            Self::Offer | Self::PopoverItem | Self::OverviewAdd => {
                &const { [own(State::Hovered, 1, ":hover")] }
            }
            Self::PopoverDay | Self::PopoverDayOutside => &DAY,
            Self::LauncherItem
            | Self::LauncherDescription
            | Self::LauncherItemKey
            | Self::LauncherTile
            | Self::LauncherTop => &const { [own(State::Active, 2, ":checked")] },
            Self::LauncherMode | Self::LauncherModeKey => {
                &const {
                    [
                        own(State::Active, 2, ":checked"),
                        own(State::Hovered, 2, ":hover"),
                        own(State::Focused, 2, ":focus"),
                    ]
                }
            }
            Self::Notification => {
                &const {
                    [
                        own(State::Urgent, 0, ":state(urgent)"),
                        own(State::Hovered, 0, ":hover"),
                        own(State::Focused, 0, ":focus"),
                        CLOSING,
                    ]
                }
            }
            // A notification's states, said of what is in it.
            Self::NotificationTitle | Self::NotificationBody | Self::NotificationLevel => {
                &const {
                    [
                        own(State::Urgent, 0, ":state(urgent)"),
                        own(State::Hovered, 0, ":hover"),
                        own(State::Focused, 0, ":focus"),
                    ]
                }
            }
            // Its own pointer and keyboard, and its notification's, which
            // are kept apart, as a titlebar's buttons keep their controls'.
            Self::NotificationButton => {
                &const {
                    [
                        own(State::Urgent, 0, ":state(urgent)"),
                        held(State::Hovered, 0, ":hover"),
                        held(State::Focused, 0, ":focus"),
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Pressed, 1, ":active"),
                    ]
                }
            }
            Self::QuestionButton | Self::PasswordButton | Self::WelcomeButton => {
                &const { question_button(1) }
            }
            Self::LockButton => &const { question_button(2) },
            // What is chosen in a field is in the field's states, written
            // before it, as `input:focus::selection`.
            Self::PasswordInput | Self::PasswordSelection => &const { field_states(1) },
            Self::LockInput | Self::LockSelection => &const { field_states(2) },
            Self::SwitcherItem
            | Self::SwitcherTitle
            | Self::SwitcherWindow
            | Self::OverviewWindow
            | Self::OverviewClose => &const { [own(State::Active, 1, ":checked")] },
            Self::OverviewWorkspace => {
                &const {
                    [
                        own(State::Active, 1, ":checked"),
                        own(State::Hovered, 1, ":hover"),
                    ]
                }
            }
            Self::AboutButton => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Active, 1, ":state(copied)"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Pressed, 1, ":active"),
                    ]
                }
            }
            Self::AboutList | Self::AboutItem | Self::AboutShade => {
                &const { [own(State::Focused, 1, ":focus")] }
            }
            Self::AboutScrollbar => {
                &const {
                    [
                        own(State::Hovered, 2, ":hover"),
                        own(State::Pressed, 2, ":active"),
                        own(State::Focused, 1, ":focus"),
                    ]
                }
            }
            Self::TableHeader => {
                &const {
                    [
                        own(State::Active, 1, ":state(sorted)"),
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                    ]
                }
            }
            Self::TableRow => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Active, 1, ":checked"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Disabled, 1, ":disabled"),
                    ]
                }
            }
            Self::Desktop
            | Self::TileLine
            | Self::LauncherInput
            | Self::LauncherSelection
            | Self::MenuSeparator
            | Self::MenuShade
            | Self::MenuScrollbar
            | Self::NoticeHeading
            | Self::Capture
            | Self::CaptureBorder
            | Self::LauncherHeading
            | Self::LauncherLegend
            | Self::LauncherLegendKey
            | Self::LauncherLegendSeparator
            | Self::LauncherLegendCount
            | Self::LauncherInputKey
            | Self::QuestionDetail
            | Self::PasswordDetail
            | Self::Lock
            | Self::LockClock
            | Self::SwitcherBackdrop
            | Self::OverviewTitle
            | Self::OverviewBackdrop
            | Self::Picker
            | Self::Sealed
            | Self::AboutHeading
            | Self::AboutSection
            | Self::AboutDetail
            | Self::AboutKey
            | Self::AboutLegend
            | Self::AboutLegendKey
            | Self::MovingDetail
            | Self::MovingKey
            | Self::AboutValue
            | Self::AboutVersion
            | Self::AboutBox
            | Self::WelcomeHeading
            | Self::Table
            | Self::TableScrollbar
            | Self::TableShade
            | Self::Tasks
            | Self::TasksPlaceholder
            | Self::TasksSelection
            | Self::TasksTile
            | Self::TasksFigure
            | Self::TasksHeading
            | Self::TasksFooter
            | Self::MenuHeading => &const { [] },
            Self::TasksInput => {
                &const {
                    [
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                    ]
                }
            }
            Self::TasksButton => {
                &const {
                    [
                        own(State::Active, 1, ":checked"),
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                        own(State::Pressed, 1, ":active"),
                        own(State::Disabled, 1, ":disabled"),
                    ]
                }
            }
            // What is in a chart is drawn as the keyboard is on it, or not.
            Self::Chart
            | Self::ChartAxis
            | Self::ChartLine
            | Self::ChartCrosshair
            | Self::ChartReadout => &const { [own(State::Focused, 0, ":focus")] },
            Self::Chip | Self::SidebarItem => {
                &const {
                    [
                        own(State::Active, 1, ":checked"),
                        own(State::Hovered, 1, ":hover"),
                        own(State::Focused, 1, ":focus"),
                    ]
                }
            }
        }
    }

    /// The part's path written as a selector that names it alone:
    /// `launcher > modes > button`.
    #[must_use]
    pub fn selector(self) -> String {
        written(self.path())
    }

    /// The namespace of the layer surface a program puts the part on the
    /// screen as, for those that are one: what the compositor finds a
    /// part by. These are said between programs, and stay as they are
    /// whatever the theme calls the part.
    #[must_use]
    pub const fn namespace(self) -> Option<&'static str> {
        match self {
            Self::Launcher => Some("launcher"),
            Self::LauncherBackdrop => Some("launcher-backdrop"),
            Self::LauncherModes => Some("launcher-modes"),
            Self::Panel => Some("panel"),
            Self::Notification => Some("notification"),
            Self::Question => Some("question"),
            _ => None,
        }
    }
}

/// A path of elements written as a selector that names it alone:
/// `launcher > modes > button`.
pub(crate) fn written(path: &[Node]) -> String {
    let written: Vec<String> = path
        .iter()
        .map(|node| {
            let mut one = node.kind.to_owned();
            for class in node.classes {
                one.push('.');
                one.push_str(class);
            }
            if let Some(pseudo) = node.pseudo {
                one.push_str("::");
                one.push_str(pseudo);
            }
            one
        })
        .collect();
    written.join(" > ")
}

/// Whether two names are the same, as the tables are checked while the
/// program is built.
const fn same(one: &str, other: &str) -> bool {
    let (one, other) = (one.as_bytes(), other.as_bytes());
    if one.len() != other.len() {
        return false;
    }
    let mut at = 0;
    while at < one.len() {
        if one[at] != other[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// Whether `path` has a type twice.
const fn repeats(path: &[Node]) -> bool {
    let mut one = 0;
    while one < path.len() {
        let mut other = one + 1;
        while other < path.len() {
            if same(path[one].kind, path[other].kind) {
                return true;
            }
            other += 1;
        }
        one += 1;
    }
    false
}

/// Whether some path has a type twice, which would make `button button`
/// mean one button or two, and the suggestions said of a selector that
/// reaches nothing, by the types they share with it, unclear.
const fn a_kind_twice() -> bool {
    let mut any = false;
    let mut part = 0;
    while part < Part::ALL.len() {
        any |= repeats(Part::ALL[part].path());
        part += 1;
    }
    any
}

const _: () = assert!(!a_kind_twice(), "a path in the tree has a type twice");

/// The most looks a part can have: one for each combination of the states
/// it can be in, its own and those of the elements it is in (ADR 110).
/// Only the states the tree gives it are counted, so no theme can ask for
/// more than the tree holds, and a tree that held more fails to build.
const MOST_LOOKS: usize = 4096;

/// Whether two slots are the same state of the same part.
const fn same_slot(one: Slot, other: Slot) -> bool {
    match (one, other) {
        (Slot::Own(one), Slot::Own(other)) | (Slot::Holder(one), Slot::Holder(other)) => {
            one as u8 == other as u8
        }
        _ => false,
    }
}

/// Whether two of `spellings` are the same slot, which would make one
/// state drawn stand for two written.
const fn slot_twice(spellings: &[Spelling]) -> bool {
    let mut one = 0;
    while one < spellings.len() {
        let mut other = one + 1;
        while other < spellings.len() {
            if same_slot(spellings[one].slot, spellings[other].slot) {
                return true;
            }
            other += 1;
        }
        one += 1;
    }
    false
}

/// Whether a part spelled `spellings` would have more than [`MOST_LOOKS`].
const fn looks_over(spellings: &[Spelling]) -> bool {
    // One look for each combination: two to the power of how many.
    spellings.len() > MOST_LOOKS.ilog2() as usize
}

/// Whether some part spells one state as two, as a button's pointer and
/// its controls' would be were both its own.
const fn a_state_twice() -> bool {
    let mut any = false;
    let mut part = 0;
    while part < Part::ALL.len() {
        any |= slot_twice(Part::ALL[part].spellings());
        part += 1;
    }
    any
}

/// Whether some part can be in so many states that its looks would be
/// more than [`MOST_LOOKS`].
const fn too_many_looks() -> bool {
    let mut any = false;
    let mut part = 0;
    while part < Part::ALL.len() {
        any |= looks_over(Part::ALL[part].spellings());
        part += 1;
    }
    any
}

const _: () = assert!(!a_state_twice(), "a part spells one state as two");
const _: () = assert!(
    !too_many_looks(),
    "a part can be in so many states that its looks are more than 4,096"
);

/// A state a part can be in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum State {
    /// It has keyboard focus, or belongs to the window that has.
    Focused,
    /// It is the one of its kind that is in use: the tab or the workspace
    /// being shown.
    Active,
    /// The pointer is over it.
    Hovered,
    /// It wants attention now, as a notification marked critical does.
    Urgent,
    /// It is going from the screen. A part comes onto the screen over its
    /// own transition and leaves over the one it has in this state, so
    /// that what leaves can go quicker than it came.
    Closing,
    /// The pointer's button went down on it and is held, the pointer on
    /// it still: it acts as the button is let go (ADR 113). `:active`.
    Pressed,
    /// It takes no key and no press for now, as the box that asks for a
    /// password does while what was typed is checked. `:disabled`.
    Disabled,
    /// Its window fills the screen, or a part of it beside others on a
    /// workspace they share, which the model has as the same (ADR 39):
    /// nothing is under it, and it floats over nothing. `:fullscreen`.
    Fullscreen,
}

impl State {
    /// Every state there is.
    pub const ALL: [Self; 8] = [
        Self::Focused,
        Self::Active,
        Self::Hovered,
        Self::Urgent,
        Self::Closing,
        Self::Pressed,
        Self::Disabled,
        Self::Fullscreen,
    ];

    /// What the state is called in a stylesheet, after a `:`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Focused => "focus",
            Self::Active => "active",
            Self::Hovered => "hover",
            Self::Urgent => "urgent",
            Self::Closing => "closing",
            Self::Pressed => "pressed",
            Self::Disabled => "disabled",
            Self::Fullscreen => "fullscreen",
        }
    }

    const fn bit(self) -> u8 {
        1 << self as u8
    }
}

/// The states a part is in at once. A part may be in none.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Hash)]
pub struct States(u8);

impl States {
    /// No state at all.
    pub const NONE: Self = Self(0);

    /// These states and `state` as well.
    #[must_use]
    pub const fn with(self, state: State) -> Self {
        Self(self.0 | state.bit())
    }

    /// These states, and `state` as well if it `holds`.
    #[must_use]
    pub const fn when(self, state: State, holds: bool) -> Self {
        if holds { self.with(state) } else { self }
    }

    /// Every combination of states there is.
    pub(crate) const COMBINATIONS: usize = 1 << State::ALL.len();

    /// Every combination of states, in the order of [`States::index`].
    pub(crate) fn every() -> impl Iterator<Item = Self> {
        (0..=u8::MAX).take(Self::COMBINATIONS).map(Self)
    }

    /// Which of the [`States::COMBINATIONS`] this is.
    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }

    /// Whether every one of these states is among `others`.
    pub(crate) const fn within(self, others: Self) -> bool {
        self.0 & others.0 == self.0
    }

    /// Whether `state` is among them.
    #[must_use]
    pub const fn has(self, state: State) -> bool {
        self.0 & state.bit() != 0
    }
}

/// A line of some thickness. One of no thickness is not drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Line {
    /// Its colour.
    pub color: Color,
    /// Its thickness, in units of layout.
    pub width: u32,
}

impl Line {
    /// No line.
    pub const NONE: Self = Self {
        color: CLEAR,
        width: 0,
    };
}

/// Nothing: fully transparent.
pub(crate) const CLEAR: Color = Color::rgba(0, 0, 0, 0);

/// The shadow a part casts on what is under it (`box-shadow`), in units of
/// layout: its box, made larger by `spread` on each side, moved `x` across
/// and `y` down, its edge softened over `blur`, in `color`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shadow {
    /// How far it falls to the right, or to the left if less than none.
    pub x: i32,
    /// How far it falls down, or up if less than none.
    pub y: i32,
    /// How wide its soft edge is.
    pub blur: u32,
    /// How much larger than the part it is on each side, or smaller.
    pub spread: i32,
    /// Its colour.
    pub color: Color,
}

impl Shadow {
    /// No shadow.
    pub const NONE: Self = Self {
        x: 0,
        y: 0,
        blur: 0,
        spread: 0,
        color: CLEAR,
    };

    /// Whether nothing of it is to be seen.
    #[must_use]
    pub const fn is_none(&self) -> bool {
        self.color.alpha == 0
    }
}

/// Something a part has on each of its four sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Edges<T> {
    /// Along the top.
    pub top: T,
    /// Down the right-hand side.
    pub right: T,
    /// Along the bottom.
    pub bottom: T,
    /// Down the left-hand side.
    pub left: T,
}

impl<T: Copy> Edges<T> {
    /// The same on every side.
    #[must_use]
    pub const fn all(each: T) -> Self {
        Self {
            top: each,
            right: each,
            bottom: each,
            left: each,
        }
    }
}

impl Edges<u32> {
    /// Nothing on any side.
    pub const NONE: Self = Self::all(0);

    /// What the left and right sides come to together.
    #[must_use]
    pub const fn across(&self) -> u32 {
        self.left.saturating_add(self.right)
    }

    /// What the top and bottom come to together.
    #[must_use]
    pub const fn down(&self) -> u32 {
        self.top.saturating_add(self.bottom)
    }
}

impl Edges<Line> {
    /// How thick the line on each side is.
    #[must_use]
    pub const fn widths(&self) -> Edges<u32> {
        Edges {
            top: self.top.width,
            right: self.right.width,
            bottom: self.bottom.width,
            left: self.left.width,
        }
    }
}

/// How a part looks. What does not apply to a part is left as nothing: a
/// transparent colour, no line, no size.
///
/// A part is a box. From the outside in it has a margin, which is room
/// kept clear around it; a border; padding, which is room between the
/// border and what the part holds; and its content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// What it is filled with, inside its border.
    pub background: Color,
    /// What is drawn over that, if anything (`background-image`).
    pub gradient: Option<Gradient>,
    /// What its text is written in.
    pub color: Color,
    /// The line along each side.
    pub border: Edges<Line>,
    /// The line round the outside, as far out as `outline_offset`, its
    /// corners as round as the part's are and more by as far as it is
    /// out. A ring round what the keyboard is on.
    pub outline: Line,
    /// How far out from the part its outline is, in units of layout.
    pub outline_offset: u32,
    /// The room between its border and what it holds.
    pub padding: Edges<u32>,
    /// The room kept clear around it.
    pub margin: Edges<u32>,
    /// How far its corners are rounded, in units of layout.
    pub radius: u32,
    /// How tall it is, in units of layout, if that is fixed.
    pub height: u32,
    /// The narrowest it is made, in units of layout.
    pub min_width: u32,
    /// The widest it is made, in units of layout, or 0 for no limit.
    pub max_width: u32,
    /// How its colours get here from those of the state it was in before.
    pub transition: Transition,
    /// The shadow it casts.
    pub shadow: Shadow,
    /// The shadow inside it (`inset`): a sharp line inside its border
    /// along the edges it falls from, as wide as it falls, following the
    /// curve of its corners. Light along the top, as on the rim of a sheet
    /// of glass, is one that falls a pixel down.
    pub inset: Shadow,
    /// How far what is behind it is blurred, in units of layout, where its
    /// background lets it be seen (`backdrop-filter`); 0 for not at all.
    pub blur: u32,
    /// How see-through and how large it is drawn as a whole: what it goes
    /// to as it leaves, while it is `:state(closing)`.
    pub presence: Presence,
    /// Whether it is drawn at all, and given room: false where the theme
    /// says `display: none`. Only the parts whose description says so read
    /// it.
    pub displayed: bool,
}

/// How see-through and how large a part is drawn as a whole: once it is
/// there, as it arrives (`@starting-style`), and as it leaves (`:state(closing)`),
/// from one to the other over its transition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Presence {
    /// How much of it is seen, from 0 for nothing to 255 for all of it.
    /// Where it is there, this is already in its colours.
    pub opacity: u8,
    /// How large it is, in thousandths of its size once there.
    pub scale: u16,
}

impl Presence {
    /// All of it, as large as it is.
    pub const WHOLE: Self = Self {
        opacity: u8::MAX,
        scale: 1000,
    };
}

impl Style {
    /// A part of which nothing is drawn.
    pub const NONE: Self = Self {
        background: CLEAR,
        gradient: None,
        color: CLEAR,
        border: Edges::all(Line::NONE),
        outline: Line::NONE,
        outline_offset: 0,
        padding: Edges::NONE,
        margin: Edges::NONE,
        radius: 0,
        height: 0,
        min_width: 0,
        max_width: 0,
        transition: Transition::NONE,
        shadow: Shadow::NONE,
        inset: Shadow::NONE,
        blur: 0,
        presence: Presence::WHOLE,
        displayed: true,
    };

    /// Whether what is behind it can be seen through its background: its
    /// colour and its gradient, if it has one.
    #[must_use]
    pub fn see_through(&self) -> bool {
        let gradient = self.gradient.is_none_or(|gradient| gradient.see_through());
        self.background.alpha < u8::MAX && gradient
    }

    /// The one colour its background comes to, where one has to stand for
    /// all of it, as for glass drawn solid: its colour, or, where it has
    /// none, its gradient's halfway along.
    #[must_use]
    pub fn ground(&self) -> Color {
        match self.gradient {
            Some(gradient) if self.background.alpha == 0 => gradient.at(0.5),
            _ => self.background,
        }
    }

    /// The room its border and padding take on each side: how far in from
    /// its edges what it holds begins.
    #[must_use]
    pub const fn inset(&self) -> Edges<u32> {
        let (border, padding) = (self.border.widths(), self.padding);
        Edges {
            top: border.top.saturating_add(padding.top),
            right: border.right.saturating_add(padding.right),
            bottom: border.bottom.saturating_add(padding.bottom),
            left: border.left.saturating_add(padding.left),
        }
    }

    /// `width` kept within the narrowest and widest the part is made.
    #[must_use]
    pub fn fit(&self, width: u32) -> u32 {
        let widest = if self.max_width == 0 {
            u32::MAX
        } else {
            self.max_width
        };
        // Where the two disagree, the narrowest has the last word, as in
        // CSS.
        width.min(widest).max(self.min_width)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Direction, Stop};

    #[test]
    fn a_background_can_be_seen_through_where_both_its_colour_and_gradient_can() {
        let red = Color::rgb(255, 0, 0);
        let half = Color::rgba(0, 0, 255, 128);
        let gradient = |from, to| {
            let stops = [
                Stop { color: from, at: 0 },
                Stop {
                    color: to,
                    at: 1000,
                },
            ];
            Gradient::new(Direction::Angle(90), &stops)
        };
        let style = |background, gradient| Style {
            background,
            gradient,
            ..Style::NONE
        };
        assert!(style(half, None).see_through());
        assert!(!style(red, None).see_through());
        assert!(style(CLEAR, gradient(red, half)).see_through());
        assert!(!style(CLEAR, gradient(red, red)).see_through(), "covered");
        assert!(
            !style(red, gradient(half, half)).see_through(),
            "over a colour"
        );
        // One colour standing for it all.
        assert_eq!(style(red, gradient(half, half)).ground(), red);
        assert_eq!(
            style(CLEAR, gradient(red, half)).ground(),
            red.toward(half, 0.5)
        );
        assert_eq!(style(half, None).ground(), half);
    }

    #[test]
    fn a_part_is_in_the_states_it_was_given_and_no_others() {
        assert_eq!(States::NONE, States::default());
        for state in State::ALL {
            assert!(!States::NONE.has(state));
            let alone = States::NONE.with(state);
            assert!(alone.has(state));
            assert_eq!(alone.with(state), alone);
            assert_eq!(alone.0.count_ones(), 1);
        }
        let both = States::NONE.with(State::Focused).with(State::Active);
        assert!(both.has(State::Focused) && both.has(State::Active));
        assert!(!both.has(State::Hovered));
        assert_eq!(both.0.count_ones(), 2);
        let hovered = States::NONE.with(State::Hovered);
        assert_eq!(States::NONE.when(State::Hovered, true), hovered);
        assert_eq!(both.when(State::Hovered, false), both);
    }

    #[test]
    fn states_are_within_any_that_include_them_all() {
        let focused = States::NONE.with(State::Focused);
        let both = focused.with(State::Active);
        assert!(States::NONE.within(focused) && States::NONE.within(States::NONE));
        assert!(focused.within(both) && both.within(both));
        assert!(!both.within(focused));
        assert!(!focused.within(States::NONE.with(State::Hovered)));
    }

    #[test]
    fn every_combination_of_states_is_a_different_one() {
        let all: Vec<States> = States::every().collect();
        assert_eq!(all.len(), States::COMBINATIONS);
        assert_eq!(all[0], States::NONE);
        for (index, states) in all.iter().enumerate() {
            assert_eq!(states.index(), index);
        }
    }

    #[test]
    fn a_box_is_inset_by_its_border_and_its_padding() {
        let line = |width| Line {
            color: CLEAR,
            width,
        };
        let style = Style {
            border: Edges {
                top: line(1),
                right: line(2),
                bottom: line(3),
                left: line(4),
            },
            padding: Edges {
                top: 10,
                right: 20,
                bottom: 30,
                left: 40,
            },
            ..Style::NONE
        };
        let inset = style.inset();
        assert_eq!(
            (inset.top, inset.right, inset.bottom, inset.left),
            (11, 22, 33, 44)
        );
        assert_eq!((inset.across(), inset.down()), (66, 44));
        assert_eq!(Style::NONE.inset(), Edges::NONE);
        assert_eq!(Edges::all(7).across(), 14);
    }

    #[test]
    fn a_width_is_kept_within_the_narrowest_and_widest_a_part_is_made() {
        assert_eq!(Style::NONE.fit(500), 500, "no limits");
        let style = Style {
            min_width: 28,
            max_width: 240,
            ..Style::NONE
        };
        assert_eq!(
            (style.fit(10), style.fit(100), style.fit(500)),
            (28, 100, 240)
        );
        let contrary = Style {
            min_width: 300,
            max_width: 240,
            ..Style::NONE
        };
        assert_eq!(contrary.fit(100), 300);
    }

    /// What each part was called before ADR 110, in the order of the parts.
    const FORMER: [&str; 125] = [
        "desktop",
        "window",
        "tile-line",
        "offer",
        "titlebar",
        "tab",
        "windowcontrols",
        "button-close",
        "button-maximize",
        "button-minimize",
        "menu",
        "menu-item",
        "menu-separator",
        "menu-sign",
        "menu-keys",
        "menu-shade",
        "menu-scrollbar",
        "notice",
        "notice-heading",
        "capture",
        "capture-border",
        "tooltip",
        "panel",
        "workspace",
        "task",
        "clock",
        "popover",
        "popover-item",
        "popover-day",
        "popover-day-outside",
        "launcher",
        "launcher-input",
        "launcher-input-selection",
        "launcher-input-key",
        "launcher-item",
        "launcher-description",
        "launcher-item-key",
        "launcher-tile",
        "launcher-top",
        "launcher-heading",
        "launcher-modes",
        "launcher-mode",
        "launcher-mode-key",
        "launcher-legend",
        "launcher-legend-key",
        "launcher-legend-separator",
        "launcher-legend-count",
        "launcher-backdrop",
        "notification",
        "notification-title",
        "notification-body",
        "notification-level",
        "notification-button",
        "question",
        "question-detail",
        "question-button",
        "password",
        "password-detail",
        "password-button",
        "password-input",
        "password-input-selection",
        "lock",
        "lock-question",
        "lock-button",
        "lock-input",
        "lock-input-selection",
        "lock-clock",
        "switcher",
        "switcher-item",
        "switcher-title",
        "switcher-window",
        "switcher-backdrop",
        "overview-window",
        "overview-title",
        "overview-workspace",
        "overview-add",
        "overview-close",
        "overview-backdrop",
        "picker",
        "sealed",
        "about",
        "about-heading",
        "about-section",
        "about-detail",
        "about-button",
        "about-close",
        "about-legend",
        "about-legend-key",
        "about-list",
        "about-shade",
        "about-scrollbar",
        "about-item",
        "about-value",
        "about-version",
        "about-box",
        "about-key",
        "moving",
        "moving-detail",
        "moving-key",
        "welcome-heading",
        "welcome-thumbnail",
        "welcome-button",
        "table",
        "table-heading",
        "table-row",
        "table-scrollbar",
        "table-shade",
        "chart",
        "chart-axis",
        "chart-line",
        "chart-crosshair",
        "chart-readout",
        "chip",
        "tasks",
        "tasks-input",
        "tasks-input-placeholder",
        "tasks-input-selection",
        "tasks-button",
        "tasks-tile",
        "tasks-tile-figure",
        "tasks-tile-heading",
        "tasks-footer",
        "menu-heading",
        "sidebar",
        "sidebar-item",
    ];

    #[test]
    fn parts_had_the_names_a_stylesheet_called_them_by_before_the_tree() {
        let parts: Vec<&str> = Part::ALL.iter().map(|part| part.former()).collect();
        assert_eq!(parts, FORMER);
    }

    #[test]
    fn states_have_their_names_and_parts_their_places_in_the_table() {
        let states: Vec<&str> = State::ALL.iter().map(|state| state.name()).collect();
        assert_eq!(
            states,
            [
                "focus",
                "active",
                "hover",
                "urgent",
                "closing",
                "pressed",
                "disabled",
                "fullscreen"
            ]
        );
        // The table of looks is laid out by a part's place in the list.
        for (index, part) in Part::ALL.into_iter().enumerate() {
            assert_eq!(part as usize, index);
        }
    }

    /// Where each part is in the tree of elements, as ADR 110's addendum
    /// gives it.
    const PATHS: [(Part, &str); 125] = [
        (Part::Desktop, "desktop"),
        (Part::Window, "window"),
        (Part::TileLine, "desktop > separator"),
        (Part::Offer, "desktop > button.offer"),
        (Part::Titlebar, "window > titlebar"),
        (Part::Tab, "window > titlebar > tab"),
        (Part::WindowControls, "window > titlebar > controls"),
        (
            Part::ButtonClose,
            "window > titlebar > controls > button.close",
        ),
        (
            Part::ButtonMaximize,
            "window > titlebar > controls > button.maximize",
        ),
        (
            Part::ButtonMinimize,
            "window > titlebar > controls > button.minimize",
        ),
        (Part::Menu, "menu"),
        (Part::MenuItem, "menu > item"),
        (Part::MenuSeparator, "menu > separator"),
        (Part::MenuSign, "menu > item > icon"),
        (Part::MenuKeys, "menu > item > kbd"),
        (Part::MenuShade, "menu > shade"),
        (Part::MenuScrollbar, "menu > scrollbar"),
        (Part::Notice, "notice"),
        (Part::NoticeHeading, "notice > heading"),
        (Part::Capture, "capture"),
        (Part::CaptureBorder, "frame.capture"),
        (Part::Tooltip, "tooltip"),
        (Part::Panel, "panel"),
        (Part::Workspace, "panel > workspace"),
        (Part::Task, "panel > task"),
        (Part::Clock, "panel > clock"),
        (Part::Popover, "popover"),
        (Part::PopoverItem, "popover > item"),
        (Part::PopoverDay, "popover > calendar > day"),
        (Part::PopoverDayOutside, "popover > calendar > day.outside"),
        (Part::Launcher, "launcher"),
        (Part::LauncherInput, "launcher > input"),
        (Part::LauncherSelection, "launcher > input::selection"),
        (Part::LauncherInputKey, "launcher > input > kbd"),
        (Part::LauncherItem, "launcher > list > item"),
        (
            Part::LauncherDescription,
            "launcher > list > item > description",
        ),
        (Part::LauncherItemKey, "launcher > list > item > kbd"),
        (Part::LauncherTile, "launcher > grid > item"),
        (Part::LauncherTop, "launcher > list > item.top"),
        (Part::LauncherHeading, "launcher > list > heading"),
        (Part::LauncherModes, "launcher > modes"),
        (Part::LauncherMode, "launcher > modes > button"),
        (Part::LauncherModeKey, "launcher > modes > button > kbd"),
        (Part::LauncherLegend, "launcher > legend"),
        (Part::LauncherLegendKey, "launcher > legend > kbd"),
        (
            Part::LauncherLegendSeparator,
            "launcher > legend > separator",
        ),
        (Part::LauncherLegendCount, "launcher > legend > status"),
        (Part::LauncherBackdrop, "launcher::backdrop"),
        (Part::Notification, "notification"),
        (Part::NotificationTitle, "notification > title"),
        (Part::NotificationBody, "notification > body"),
        (Part::NotificationLevel, "notification > meter"),
        (Part::NotificationButton, "notification > button"),
        (Part::Question, "dialog.question"),
        (Part::QuestionDetail, "dialog.question > detail"),
        (Part::QuestionButton, "dialog.question > button"),
        (Part::Password, "dialog.password"),
        (Part::PasswordDetail, "dialog.password > detail"),
        (Part::PasswordButton, "dialog.password > button"),
        (Part::PasswordInput, "dialog.password > input"),
        (
            Part::PasswordSelection,
            "dialog.password > input::selection",
        ),
        (Part::Lock, "lock"),
        (Part::LockDialog, "lock > dialog"),
        (Part::LockButton, "lock > dialog > button"),
        (Part::LockInput, "lock > dialog > input"),
        (Part::LockSelection, "lock > dialog > input::selection"),
        (Part::LockClock, "lock > clock"),
        (Part::Switcher, "switcher"),
        (Part::SwitcherItem, "switcher > item"),
        (Part::SwitcherTitle, "switcher > item > title"),
        (Part::SwitcherWindow, "switcher > thumbnail"),
        (Part::SwitcherBackdrop, "switcher::backdrop"),
        (Part::OverviewWindow, "overview > thumbnail"),
        (Part::OverviewTitle, "overview > title"),
        (Part::OverviewWorkspace, "overview > workspace"),
        (Part::OverviewAdd, "overview > button.add"),
        (Part::OverviewClose, "overview > thumbnail > button.close"),
        (Part::OverviewBackdrop, "overview::backdrop"),
        (Part::Picker, "picker"),
        (Part::Sealed, "sealed"),
        (Part::About, "dialog.about"),
        (Part::AboutHeading, "dialog.about > heading"),
        (Part::AboutSection, "dialog.about > heading.section"),
        (Part::AboutDetail, "dialog.about > detail"),
        (Part::AboutButton, "dialog.about > button"),
        (Part::AboutClose, "dialog.about > button.close"),
        (Part::AboutLegend, "dialog.about > legend"),
        (Part::AboutLegendKey, "dialog.about > legend > kbd"),
        (Part::AboutList, "dialog.about > list"),
        (Part::AboutShade, "dialog.about > list > shade"),
        (Part::AboutScrollbar, "dialog.about > list > scrollbar"),
        (Part::AboutItem, "dialog.about > item"),
        (Part::AboutValue, "dialog.about > value"),
        (Part::AboutVersion, "dialog.about > version"),
        (Part::AboutBox, "dialog.about > box"),
        (Part::AboutKey, "dialog.about > kbd"),
        (Part::Moving, "dialog.move"),
        (Part::MovingDetail, "dialog.move > detail"),
        (Part::MovingKey, "dialog.move > kbd"),
        (Part::WelcomeHeading, "dialog.welcome > heading"),
        (Part::WelcomeThumbnail, "dialog.welcome > thumbnail"),
        (Part::WelcomeButton, "dialog.welcome > button"),
        (Part::Table, "table"),
        (Part::TableHeader, "table > heading"),
        (Part::TableRow, "table > row"),
        (Part::TableScrollbar, "table > scrollbar"),
        (Part::TableShade, "table > shade"),
        (Part::Chart, "chart"),
        (Part::ChartAxis, "chart > axis"),
        (Part::ChartLine, "chart > line"),
        (Part::ChartCrosshair, "chart > crosshair"),
        (Part::ChartReadout, "chart > readout"),
        (Part::Chip, "chips > chip"),
        (Part::Tasks, "tasks"),
        (Part::TasksInput, "tasks > input"),
        (Part::TasksPlaceholder, "tasks > input::placeholder"),
        (Part::TasksSelection, "tasks > input::selection"),
        (Part::TasksButton, "tasks > button"),
        (Part::TasksTile, "tasks > tile"),
        (Part::TasksFigure, "tasks > tile > figure"),
        (Part::TasksHeading, "tasks > tile > heading"),
        (Part::TasksFooter, "tasks > footer"),
        (Part::MenuHeading, "menu > heading"),
        (Part::Sidebar, "sidebar"),
        (Part::SidebarItem, "sidebar > item"),
    ];

    #[test]
    fn every_part_is_at_the_path_the_adr_gives() {
        for (part, path) in PATHS {
            assert_eq!(part.selector(), path, "{part:?}");
        }
        let named: Vec<Part> = PATHS.iter().map(|(part, _)| *part).collect();
        assert_eq!(named, Part::ALL, "every part, in order");
    }

    #[test]
    fn a_part_inherits_from_the_element_its_path_is_in_that_is_drawn() {
        // The element without its `::backdrop` or `::selection`, or the
        // longest path its own begins with that is a part's.
        let at = |path: &[Node]| Part::ALL.into_iter().find(|part| part.path() == path);
        for part in Part::ALL {
            let path = part.path();
            let last = path[path.len() - 1];
            let originating = Node {
                pseudo: None,
                ..last
            };
            let mut element = path.to_vec();
            element.pop();
            element.push(originating);
            let expected = if last.pseudo.is_some() {
                at(&element)
            } else {
                (1..path.len()).rev().find_map(|length| at(&path[..length]))
            };
            assert_eq!(part.parent(), expected, "{part:?}");
        }
        assert_eq!(Part::LauncherBackdrop.parent(), Some(Part::Launcher));
        assert_eq!(
            Part::LauncherItem.parent(),
            Some(Part::Launcher),
            "past `list`"
        );
        assert_eq!(
            Part::OverviewBackdrop.parent(),
            None,
            "`overview` is not drawn"
        );
        assert_eq!(Part::Desktop.parent(), None);
    }

    #[test]
    fn a_part_comes_after_what_it_inherits_from_which_is_in_no_other() {
        // So that looks worked out in the order of the parts find what they
        // inherit worked out already, and in no state of what holds it.
        for (index, part) in Part::ALL.into_iter().enumerate() {
            if let Some(parent) = part.parent() {
                assert!((parent as usize) < index, "{part:?} before {parent:?}");
                assert_eq!(parent.holder(), None, "{part:?} in {parent:?}");
            }
        }
    }

    #[test]
    fn no_two_parts_are_at_one_path() {
        let mut paths: Vec<String> = Part::ALL.iter().map(|part| part.selector()).collect();
        paths.sort();
        let before = paths.len();
        paths.dedup();
        assert_eq!(paths.len(), before);
    }

    #[test]
    fn the_tree_is_written_from_elements_and_states_spelled_on_them() {
        let close = classed("button", &["close"]);
        assert_eq!(
            (close.kind, close.classes, close.pseudo),
            ("button", &["close"][..], None)
        );
        assert_eq!(node("menu").classes, [] as [&str; 0]);
        assert_eq!(backdrop("launcher").pseudo, Some("backdrop"));
        assert_eq!(selection("input").pseudo, Some("selection"));
        assert_eq!(placeholder("input").pseudo, Some("placeholder"));
        // A question's button's states and a secret field's, on whichever
        // element of a path the button or the field is.
        let names = |spellings: &[Spelling]| -> Vec<(usize, &str)> {
            spellings.iter().map(|one| (one.node, one.name)).collect()
        };
        assert_eq!(
            names(&question_button(2)),
            [
                (2, ":default"),
                (2, ":hover"),
                (2, ":focus"),
                (2, ":active"),
                (2, ":disabled")
            ]
        );
        assert_eq!(names(&field_states(1)), [(1, ":focus"), (1, ":disabled")]);
        let spelled = own(State::Hovered, 2, ":hover");
        assert_eq!(
            (spelled.slot, spelled.node, spelled.name),
            (Slot::Own(State::Hovered), 2, ":hover")
        );
        let theirs = held(State::Focused, 0, ":focus");
        assert_eq!(
            (theirs.slot, theirs.node, theirs.name),
            (Slot::Holder(State::Focused), 0, ":focus")
        );
    }

    #[test]
    fn a_slot_is_its_state_whoever_it_is_of_and_is_in_it_as_its_owner_is() {
        assert_eq!(Slot::Own(State::Active).state(), State::Active);
        assert_eq!(Slot::Holder(State::Hovered).state(), State::Hovered);
        let hovered = States::NONE.with(State::Hovered);
        assert!(Slot::Own(State::Hovered).is_in(hovered, States::NONE));
        assert!(!Slot::Own(State::Hovered).is_in(States::NONE, hovered));
        assert!(Slot::Holder(State::Hovered).is_in(States::NONE, hovered));
        assert!(!Slot::Holder(State::Hovered).is_in(hovered, States::NONE));
    }

    #[test]
    fn a_path_with_a_type_twice_is_told_from_one_without() {
        assert!(same("kbd", "kbd"));
        assert!(!same("kbd", "kbds"));
        assert!(!same("kbd", "kbe"));
        assert!(repeats(&[node("a"), node("b"), node("a")]));
        assert!(!repeats(&[node("a"), node("b")]));
        assert!(!a_kind_twice());
    }

    #[test]
    fn no_path_has_a_kind_twice() {
        for part in Part::ALL {
            let kinds: Vec<&str> = part.path().iter().map(|node| node.kind).collect();
            for (at, kind) in kinds.iter().enumerate() {
                assert!(!kinds[at + 1..].contains(kind), "{part:?}: {kind}");
            }
        }
    }

    #[test]
    fn every_spelling_is_on_a_node_of_its_path_and_a_state_its_part_is_in() {
        for part in Part::ALL {
            for spelling in part.spellings() {
                assert!(spelling.node < part.path().len(), "{part:?}");
                let held = matches!(spelling.slot, Slot::Holder(_));
                assert!(!held || part.holder().is_some(), "{part:?}");
                assert!(
                    spelling.name.starts_with(':'),
                    "{part:?}: {}",
                    spelling.name
                );
            }
        }
        // As the addendum has them, for a few.
        let spelled = |part: Part| -> Vec<(Slot, usize, &str)> {
            let spellings = part.spellings().iter();
            spellings
                .map(|one| (one.slot, one.node, one.name))
                .collect()
        };
        assert_eq!(
            spelled(Part::Tab),
            [
                (Slot::Own(State::Active), 2, ":checked"),
                (Slot::Own(State::Focused), 0, ":focus-within"),
                (Slot::Own(State::Fullscreen), 0, ":fullscreen"),
            ]
        );
        assert_eq!(spelled(Part::LauncherInput), []);
        assert_eq!(
            spelled(Part::PasswordSelection),
            [
                (Slot::Own(State::Focused), 1, ":focus"),
                (Slot::Own(State::Disabled), 1, ":disabled"),
            ],
            "its field's"
        );
        assert!(spelled(Part::ButtonClose).contains(&(Slot::Holder(State::Hovered), 2, ":hover")));
        let button = spelled(Part::NotificationButton);
        assert!(button.contains(&(Slot::Holder(State::Focused), 0, ":focus")));
        assert!(button.contains(&(Slot::Own(State::Focused), 1, ":focus")));
        assert!(button.contains(&(Slot::Own(State::Urgent), 0, ":state(urgent)")));
        assert_eq!(
            spelled(Part::LauncherBackdrop),
            [(Slot::Own(State::Closing), 0, ":state(closing)")]
        );
        assert_eq!(
            spelled(Part::LauncherModes),
            [(Slot::Own(State::Closing), 1, ":state(closing)")]
        );
        assert_eq!(spelled(Part::Desktop), []);
        let fullscreen = (Slot::Own(State::Fullscreen), 0, ":fullscreen");
        assert!(spelled(Part::Window).contains(&fullscreen));
        assert!(spelled(Part::Titlebar).contains(&fullscreen));
        // A table's heading is sorted by, under the pointer, or what the
        // keyboard is on; a row is under the pointer, chosen, what the
        // keyboard is on, or ended; the table itself is in no state, so
        // that nothing in it need be (ADR 138).
        assert_eq!(
            spelled(Part::TableHeader),
            [
                (Slot::Own(State::Active), 1, ":state(sorted)"),
                (Slot::Own(State::Hovered), 1, ":hover"),
                (Slot::Own(State::Focused), 1, ":focus"),
            ]
        );
        assert_eq!(
            spelled(Part::TableRow),
            [
                (Slot::Own(State::Hovered), 1, ":hover"),
                (Slot::Own(State::Active), 1, ":checked"),
                (Slot::Own(State::Focused), 1, ":focus"),
                (Slot::Own(State::Disabled), 1, ":disabled"),
            ]
        );
        assert_eq!(spelled(Part::Table), []);
        assert_eq!(spelled(Part::TableScrollbar), []);
        assert_eq!(spelled(Part::TableShade), []);
        // A chart is what the keyboard is on, or not, and so is everything
        // in it; nothing in it is in a state of its own (ADR 138).
        for part in [
            Part::Chart,
            Part::ChartAxis,
            Part::ChartLine,
            Part::ChartCrosshair,
            Part::ChartReadout,
        ] {
            assert_eq!(
                spelled(part),
                [(Slot::Own(State::Focused), 0, ":focus")],
                "{part:?}"
            );
        }
    }

    #[test]
    fn a_chip_and_a_sidebars_entry_say_their_states_and_the_sidebar_goes() {
        let spelled = |part: Part| -> Vec<(Slot, usize, &str)> {
            let spellings = part.spellings().iter();
            spellings
                .map(|one| (one.slot, one.node, one.name))
                .collect()
        };
        // A chip, and an entry of a sidebar, is chosen, pointed at or
        // keyed, each said of itself; the sidebar goes, as it slides away,
        // and a menu's heading is in no state.
        for part in [Part::Chip, Part::SidebarItem] {
            assert_eq!(
                spelled(part),
                [
                    (Slot::Own(State::Active), 1, ":checked"),
                    (Slot::Own(State::Hovered), 1, ":hover"),
                    (Slot::Own(State::Focused), 1, ":focus"),
                ],
                "{part:?}"
            );
        }
        assert_eq!(
            spelled(Part::Sidebar),
            [(Slot::Own(State::Closing), 0, ":state(closing)")]
        );
        assert_eq!(spelled(Part::MenuHeading), []);
    }

    #[test]
    fn every_state_of_an_element_is_one_what_is_in_it_is_drawn_in_but_going() {
        // ADR 110: a state may be named of any element of a selector. What
        // is in something is drawn in each of its states but one: as it
        // goes, it is faded as it was drawn.
        let drawn_within = |name: &str| name != ":state(closing)";
        for part in Part::ALL {
            let path = part.path();
            for other in Part::ALL {
                for one in other.spellings() {
                    let further_out = one.node + 1 < path.len();
                    let same = path.get(..=one.node) == other.path().get(..=one.node);
                    if !(further_out && same && drawn_within(one.name)) {
                        continue;
                    }
                    let spelled = part.spellings().iter();
                    let mut spelled = spelled.filter(|mine| mine.node == one.node);
                    let state = (path[one.node].kind, one.name);
                    assert!(
                        spelled.any(|mine| mine.name == one.name),
                        "{part:?} is never drawn in {state:?} of {other:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn the_task_managers_search_and_buttons_say_their_states_and_the_rest_none() {
        let spelled = |part: Part| -> Vec<(Slot, usize, &str)> {
            let spellings = part.spellings().iter();
            spellings
                .map(|one| (one.slot, one.node, one.name))
                .collect()
        };
        // The task manager's search is pointed at or keyed; its button is
        // on, as Hold is, pointed at, keyed, held, or of no use for now;
        // and nothing else of its window is in a state of its own.
        assert_eq!(
            spelled(Part::TasksInput),
            [
                (Slot::Own(State::Hovered), 1, ":hover"),
                (Slot::Own(State::Focused), 1, ":focus"),
            ]
        );
        assert_eq!(
            spelled(Part::TasksButton),
            [
                (Slot::Own(State::Active), 1, ":checked"),
                (Slot::Own(State::Hovered), 1, ":hover"),
                (Slot::Own(State::Focused), 1, ":focus"),
                (Slot::Own(State::Pressed), 1, ":active"),
                (Slot::Own(State::Disabled), 1, ":disabled"),
            ]
        );
        for part in [
            Part::Tasks,
            Part::TasksPlaceholder,
            Part::TasksSelection,
            Part::TasksTile,
            Part::TasksFigure,
            Part::TasksHeading,
            Part::TasksFooter,
        ] {
            assert_eq!(spelled(part), [], "{part:?}");
        }
    }

    #[test]
    fn no_part_is_in_more_states_than_its_looks_can_hold() {
        assert!(!a_state_twice());
        assert!(!too_many_looks());
        // Told apart: the same state of the part's own, or of what it is in.
        assert!(same_slot(
            Slot::Own(State::Hovered),
            Slot::Own(State::Hovered)
        ));
        assert!(!same_slot(
            Slot::Own(State::Hovered),
            Slot::Holder(State::Hovered)
        ));
        assert!(!same_slot(
            Slot::Holder(State::Hovered),
            Slot::Holder(State::Focused)
        ));
        let twice = [
            own(State::Hovered, 1, ":hover"),
            own(State::Hovered, 0, ":hover"),
        ];
        assert!(slot_twice(&twice));
        assert!(!slot_twice(&twice[..1]));
        let most = [own(State::Hovered, 0, ":hover"); 12];
        assert!(!looks_over(&most));
        let more = [own(State::Hovered, 0, ":hover"); 13];
        assert!(looks_over(&more));
    }

    #[test]
    fn the_parts_surfaces_send_as_namespaces_are_found_by_them() {
        let found = |namespace: &str| {
            Part::ALL
                .into_iter()
                .find(|part| part.namespace() == Some(namespace))
        };
        assert_eq!(found("launcher"), Some(Part::Launcher));
        assert_eq!(found("launcher-backdrop"), Some(Part::LauncherBackdrop));
        assert_eq!(found("launcher-modes"), Some(Part::LauncherModes));
        assert_eq!(found("panel"), Some(Part::Panel));
        assert_eq!(found("notification"), Some(Part::Notification));
        assert_eq!(found("question"), Some(Part::Question));
        assert_eq!(found("wallpaper"), None);
        assert_eq!(found("menu"), None, "drawn by the compositor, sent by none");
    }
}
