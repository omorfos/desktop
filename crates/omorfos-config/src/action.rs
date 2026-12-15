//! Things a key binding or menu entry can do.

use std::fmt;

use serde::de::value::{MapAccessDeserializer, SeqAccessDeserializer};
use serde::de::{MapAccess, SeqAccess, Visitor};
use serde::{Deserialize, Deserializer};

use crate::Bounded;

/// The largest number of workspaces a session can have.
pub const MAX_WORKSPACES: u32 = 32;

/// A one-based workspace number, as users count them.
pub type WorkspaceNumber = Bounded<1, MAX_WORKSPACES>;

/// A half of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, serde::Serialize))]
#[serde(rename_all = "snake_case")]
pub enum Half {
    /// The left half.
    Left,
    /// The right half.
    Right,
    /// The top half, or upwards.
    #[serde(alias = "up")]
    Top,
    /// The bottom half, or downwards.
    #[serde(alias = "down")]
    Bottom,
}

/// A way along a screen's row of workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, serde::Serialize))]
#[serde(rename_all = "snake_case")]
pub enum Along {
    /// Towards the first.
    Left,
    /// Towards the last.
    Right,
}

/// A kind of application the `open` action opens: whichever the system
/// has as the default for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, serde::Serialize))]
#[serde(rename_all = "snake_case")]
pub enum Application {
    /// What opens web links (`x-scheme-handler/https`).
    Browser,
    /// What opens folders (`inode/directory`).
    Files,
    /// What opens plain text (`text/plain`).
    Editor,
    /// The terminal: the first that `xdg-terminals.list` names, as
    /// `xdg-terminal-exec` reads it, or `foot` where none is named.
    Terminal,
    /// omorfos's settings, which are not there yet.
    Settings,
}

impl Application {
    /// What it is called in the configuration, as `browser`.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Browser => "browser",
            Self::Files => "files",
            Self::Editor => "editor",
            Self::Terminal => "terminal",
            Self::Settings => "settings",
        }
    }
}

/// An action triggered by a key binding or a menu entry.
///
/// In YAML, actions without a parameter are plain strings (`close`) and
/// actions with one are single-key mappings (`workspace: 2`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, serde::Serialize))]
#[serde(rename_all = "snake_case")]
pub enum Action {
    /// Start a program, given as a list: the program followed by its
    /// arguments. No shell is involved, so nothing is expanded or split.
    // The manual pages write it themselves, with `run` before `may`.
    #[cfg_attr(feature = "schema", serde(skip_serializing))]
    Spawn(Started),
    /// Ask the focused window to close.
    Close,
    /// Ask every window of the program the focused window is of to close,
    /// as its close button would, so that the program may ask to save: as
    /// Cmd+Q quits a program on a Mac. Its program is the windows that share
    /// its application's name; one that has none is a program of its own.
    CloseProgram,
    /// Toggle the focused window between maximized and its normal size.
    Maximize,
    /// Move the focused window by the keyboard: the arrows move it 10
    /// units a press, 50 with Shift and 1 with Ctrl, Enter keeps where it
    /// is and Escape puts it back, as a card in its middle says (ADR 116).
    /// Not one that is maximized, full screen, tiled or rolled up.
    Move,
    /// Resize the focused window by the keyboard: Right and Down make it
    /// wider and taller, Left and Up narrower and shorter, 10 units a
    /// press, 50 with Shift and 1 with Ctrl, its top left corner staying;
    /// Enter keeps the size and Escape puts it back (ADR 116).
    Resize,
    /// Open the focused window's menu at its top left corner (ADR 116).
    WindowMenu,
    /// Toggle fullscreen for the focused window.
    Fullscreen,
    /// Hide the focused window.
    Minimize,
    /// Hide every window of the program the focused window is of, on any
    /// workspace, as Cmd+H does on a Mac.
    HideProgram,
    /// Hide every window of every program but the focused window's, as
    /// Cmd+Option+H does on a Mac.
    HideOthers,
    /// Set every window of the workspace shown aside, to show the desktop,
    /// as a Mac does: each slid straight out from the middle of the screen
    /// until a sliver is left at an edge, not minimized, and back where it
    /// was once this is asked again, Escape is pressed, a window or its
    /// sliver is chosen, or one opens, or as its workspace is left.
    ShowDesktop,
    /// Roll the focused window up into its titlebar, or let it down again.
    Shade,
    /// Keep the focused window above the others, or stop keeping it there.
    KeepAbove,
    /// Have the focused window on whichever workspace its screen is
    /// showing, or leave it on the one it is on.
    Stick,
    /// Focus the next window on the workspace.
    FocusNext,
    /// Focus the previous window on the workspace.
    FocusPrevious,
    /// Open the switcher at the window used before the one in use, or,
    /// while it is open, go on to the next. Letting go of the keys held
    /// with it chooses the window it is at.
    SwitchWindows,
    /// The same, going back: the switcher opens at the window used longest
    /// ago.
    SwitchWindowsBack,
    /// Open the switcher at the program used before the one in use, as
    /// Cmd+Tab does: each program once, by its window used last; or, while
    /// it is open, go on to the next. The program chosen comes forward with
    /// all its windows on the workspace.
    SwitchPrograms,
    /// The same, going back: the switcher opens at the program used
    /// longest ago.
    SwitchProgramsBack,
    /// With keys held, open the switcher on the focused window's program's
    /// windows, as Cmd+backquote does: a quick press goes back to the one
    /// used before. With the switcher open, go through the windows of the
    /// program it has picked, in it. With no keys held, focus the next
    /// window of the program on its workspace, going round.
    NextWindow,
    /// The same, going back: with no keys held, the window of the program
    /// before the focused one on its workspace, going round.
    PreviousWindow,
    /// Open the overview, every window of the workspace side by side
    /// under the workspaces of the screen, to pick one from; or close it.
    Overview,
    /// Open the overview with only the windows of the focused window's
    /// program on its workspace, as a Mac's App Exposé shows them, to pick
    /// one from; or close the overview, whichever windows it shows.
    ShowProgramWindows,
    /// Switch to the tab after the active one in the focused window's group.
    NextTab,
    /// Switch to the tab before the active one in the focused window's group.
    PreviousTab,
    /// Have the focused window take a half of where it is: `left`,
    /// `right`, `top` or `bottom`. The next window to open there has the
    /// other half. From a desktop, where it is becomes a workspace made
    /// for it.
    Tile(Half),
    /// Give focus to the window beside the focused one, among windows
    /// that share a workspace: `left`, `right`, `up` or `down`.
    Focus(Half),
    /// Change the focused window over with what is beside it, among
    /// windows that share a workspace: `left`, `right`, `up` or `down`.
    Swap(Half),
    /// Switch to the workspace with this number. One past the last makes
    /// that workspace first.
    Workspace(WorkspaceNumber),
    /// Make a workspace after the last and switch to it. It goes again
    /// once it is empty and another is shown.
    NewWorkspace,
    /// Switch to the following workspace.
    NextWorkspace,
    /// Switch to the preceding workspace.
    PreviousWorkspace,
    /// Have the workspace shown change places with the one beside it in
    /// its screen's row, `left` or `right`, and stay shown; at either end,
    /// nothing. Its windows, and those in full screen or tiled that came
    /// from it, go with it, and a named one keeps its name; the numbers go
    /// by the places, so the second is whichever is second (ADR 121).
    MoveWorkspace(Along),
    /// Send the focused window to the workspace with this number, on the
    /// screen it is on. One past the last makes that workspace first.
    MoveToWorkspace(WorkspaceNumber),
    /// Send the focused window to a workspace made for it, after the last.
    MoveToNewWorkspace,
    /// Put the focused window beside those that share a workspace made
    /// for windows, known by the `id` the state gives it, and show that
    /// workspace.
    JoinWorkspace(u64),
    /// Send the focused window to the next screen.
    MoveToNextOutput,
    /// Open the root menu at the pointer.
    ShowMenu,
    /// Open the launcher, to start a program by typing its name.
    ShowLauncher,
    /// Open the launcher onto every program installed, as a grid of their
    /// icons with their names, to pick one from or narrow by typing, as a
    /// Mac shows its Apps. If the launcher is open already, it is left as
    /// it is.
    ShowPrograms,
    /// Give the notifications the keyboard, the newest first: Tab and the
    /// arrow keys go through it and its buttons, Enter chooses, as a click
    /// does, and Escape dismisses it.
    FocusNotifications,
    /// Give the panel's bar on the screen with the pointer the keyboard:
    /// Tab and the arrow keys ring what is on it, which shows its tooltip,
    /// Enter or space press it, as a click does, and Escape gives the
    /// keyboard back (ADR 117).
    FocusPanel,
    /// Show the welcome card: a step at a time, what the keys that matter
    /// do, light or dark, the wallpapers that come with omorfos, and the
    /// applications that open what. It is shown by itself at the first
    /// login.
    ShowWelcome,
    /// Show "About omorfos": its version, and what it is made with that is
    /// someone else's. Asked again while it is shown, it goes.
    About,
    /// Show the keys that matter, in groups, as they are bound, on the card
    /// "About" is shown on, in its place. Asked again while they are shown,
    /// they go.
    ShowKeys,
    /// Lock the session, with `omorfos-lock` unless `locker` in config.yaml
    /// names another program.
    Lock,
    /// Put the machine to sleep, as `omorfos-session sleep` does.
    Sleep,
    /// Start the machine again, as `omorfos-session restart` does: once
    /// the user has said so, unless `power.ask` in config.yaml is false.
    Restart,
    /// Turn the machine off, as `omorfos-session shut-down` does: once the
    /// user has said so, unless `power.ask` in config.yaml is false.
    ShutDown,
    /// End the session, as `quit` does: once the user has said so, unless
    /// `power.ask` in config.yaml is false.
    LogOut,
    /// Open the application the system has as the default for this, as
    /// `mimeapps.list` says; or, with none, say so.
    Open(Application),
    /// Keep the session from locking, the screens from going off and the
    /// machine from sleeping when the user is away, until asked again; or,
    /// while it is kept so, let it go.
    StayAwake,
    /// The same for at most this many seconds, up to a day.
    StayAwakeFor(Bounded<1, 86_400>),
    /// Show what programs are taking pictures of the screen, each with a
    /// row that stops it, as a menu at the pointer (ADR 114).
    ShowCapturing,
    /// Stop every picture the program of this process is taking of a
    /// screen or a window: it is told they have stopped, and may ask again
    /// (ADR 114).
    StopCapturing(u32),
    /// Make the screens warm now if they are not, as warm as `night_light`
    /// says, or as they are if they are, until night light next turns them
    /// by the time of day.
    NightLight,
    /// Type with the next of the keyboard's layouts, and after the last
    /// with the first again. Bound to one key or chord, not a chain, it is
    /// acted on while the screen is locked as well, the one action that is.
    NextLayout,
    /// Have the screens stand the next way: as the configuration says, all
    /// showing what the first shows, and each alone. Each is kept only if
    /// the user says so in time.
    NextScreens,
    /// Guess anew the scale for every screen plugged in, in place of the
    /// one guessed when each was first seen, and keep that from now on: as
    /// a newer version of omorfos would guess. A scale `config.yaml` gives
    /// is laid over it still.
    GuessScales,
    /// The same for one screen, by its socket's name or one from `screens`.
    GuessScale(String),
    /// Re-read the configuration now.
    ReloadConfig,
    /// Start the compositor again, keeping the login, as `omorfos-hold`
    /// does when it ends: the newest version installed. Programs stay open
    /// through it, their windows where they were. Close programs using
    /// X11 first, as they would lose their connection to the X server.
    RestartCompositor,
    /// End the session.
    Quit,
}

/// A program to start, and what it may do that an ordinary program may
/// not.
///
/// Written as the program and its arguments alone, `[waybar]`, it is an
/// ordinary program. Written `{ run: [waybar], may: [panel] }` it is given
/// the roles named, by being started with a connection that has them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// The program and its arguments.
    pub run: Command,
    /// What it may do that an ordinary program may not. Nothing, unless
    /// said.
    pub may: Vec<Role>,
}

/// A program to start, written with what it may do.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Trusted {
    run: Command,
    #[serde(default)]
    may: Vec<Role>,
}

/// Reads a program to start in either of the ways it is written, saying
/// what is wrong with it as it would be said of either alone.
struct Either;

impl<'de> Visitor<'de> for Either {
    type Value = Started;

    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a program to run followed by its arguments, or `run` and `may`")
    }

    fn visit_seq<A: SeqAccess<'de>>(self, words: A) -> Result<Started, A::Error> {
        Command::deserialize(SeqAccessDeserializer::new(words)).map(Started::from)
    }

    fn visit_map<A: MapAccess<'de>>(self, fields: A) -> Result<Started, A::Error> {
        let trusted = Trusted::deserialize(MapAccessDeserializer::new(fields));
        trusted.map(|Trusted { run, may }| Started { run, may })
    }
}

impl<'de> Deserialize<'de> for Started {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(Either)
    }
}

impl Started {
    /// The program the built-in bindings take a picture of the screen
    /// with, `omorfos-screenshot`, which may, and may put it on the
    /// clipboard if the configuration says that is where it goes.
    #[must_use]
    pub fn screenshot() -> Self {
        Self {
            run: Command {
                program: "omorfos-screenshot".to_owned(),
                arguments: Vec::new(),
            },
            may: vec![Role::Capture, Role::Clipboard],
        }
    }

    /// The same program, told to take the window with focus in place of
    /// the screens. It is told what windows there are, which is how it
    /// says which it wants.
    #[must_use]
    pub fn screenshot_window() -> Self {
        let mut started = Self::screenshot();
        started.run.arguments = vec!["--window".to_owned()];
        started.may.push(Role::Panel);
        started
    }

    /// The same program, told to let the user pick a screen or a region of
    /// one, over everything and with the keyboard, and to put the picture
    /// on the clipboard and nowhere else.
    #[must_use]
    pub fn screenshot_copied() -> Self {
        let mut started = Self::screenshot_picked();
        started
            .run
            .arguments
            .extend(["--to", "clipboard"].map(str::to_owned));
        started
    }

    /// The same, picking first, the picture going where
    /// `screenshots.destination` says, as `Super+Shift+4` takes it.
    #[must_use]
    pub fn screenshot_picked() -> Self {
        let mut started = Self::screenshot();
        started.run.arguments = vec!["--pick".to_owned()];
        started.may.extend([Role::Panel, Role::Overlay]);
        started
    }

    /// A picture of every screen put on the clipboard, as
    /// `Super+Ctrl+Shift+3` takes it.
    #[must_use]
    pub fn screenshot_screens_copied() -> Self {
        let mut started = Self::screenshot();
        started.run.arguments = ["--to", "clipboard"].map(str::to_owned).to_vec();
        started
    }
}

impl From<Command> for Started {
    fn from(run: Command) -> Self {
        Self {
            run,
            may: Vec::new(),
        }
    }
}

/// Something a program may do only if the compositor started it and was
/// told it may.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema, serde::Serialize))]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// Put surfaces on the screen outside windows and keep room for them,
    /// and list the windows.
    Panel,
    /// Cover the screen and take the keyboard while it does.
    Overlay,
    /// Lock the session.
    Lock,
    /// Show the prompt that asks for a secret.
    Ask,
    /// Take pictures of the screen and of windows.
    Capture,
    /// Read and set the clipboard at any time.
    Clipboard,
    /// Type and click as the user, and see what is typed into fields.
    Input,
    /// Arrange the screens and change their colour.
    Screens,
}

/// A program and its arguments, run directly without a shell.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Command {
    program: String,
    arguments: Vec<String>,
}

impl Command {
    /// Creates a command from a program and its arguments.
    ///
    /// Returns `None` if `program` is empty.
    pub fn new<A>(program: impl Into<String>, arguments: A) -> Option<Self>
    where
        A: IntoIterator,
        A::Item: Into<String>,
    {
        let program = program.into();
        let arguments = arguments.into_iter().map(Into::into).collect();
        (!program.is_empty()).then_some(Self { program, arguments })
    }

    /// The terminal emulator started by the built-in bindings and menu.
    #[must_use]
    pub fn terminal() -> Self {
        Self {
            program: "foot".to_owned(),
            arguments: Vec::new(),
        }
    }

    /// `omorfos-session`, asked for what the words of `asked` say, such as
    /// `volume up`.
    #[must_use]
    pub fn session(asked: &str) -> Self {
        Self {
            program: "omorfos-session".to_owned(),
            arguments: asked.split(' ').map(str::to_owned).collect(),
        }
    }

    /// The program to run: a name looked up in `PATH`, or a path.
    #[must_use]
    pub fn program(&self) -> &str {
        &self.program
    }

    /// The arguments passed to the program.
    #[must_use]
    pub fn arguments(&self) -> &[String] {
        &self.arguments
    }
}

impl TryFrom<Vec<String>> for Command {
    type Error = &'static str;

    fn try_from(words: Vec<String>) -> Result<Self, Self::Error> {
        let mut words = words.into_iter();
        words
            .next()
            .and_then(|program| Self::new(program, words))
            .ok_or(
                "expected a program to run followed by its arguments, such as `[foot, --server]`",
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(yaml: &str) -> Result<Action, String> {
        serde_saphyr::from_str(yaml).map_err(|error| error.without_snippet().to_string())
    }

    #[test]
    fn each_application_is_named_as_the_configuration_writes_it() {
        let all = [
            Application::Browser,
            Application::Files,
            Application::Editor,
            Application::Terminal,
            Application::Settings,
        ];
        for application in all {
            let written = format!("open: {}", application.name());
            assert_eq!(parse(&written), Ok(Action::Open(application)));
        }
    }

    #[test]
    fn actions_without_a_parameter_are_plain_strings() {
        assert_eq!(parse("close"), Ok(Action::Close));
        assert_eq!(parse("move"), Ok(Action::Move));
        assert_eq!(parse("resize"), Ok(Action::Resize));
        assert_eq!(parse("window_menu"), Ok(Action::WindowMenu));
        assert_eq!(parse("close_program"), Ok(Action::CloseProgram));
        assert_eq!(parse("hide_program"), Ok(Action::HideProgram));
        assert_eq!(parse("hide_others"), Ok(Action::HideOthers));
        assert_eq!(parse("show_desktop"), Ok(Action::ShowDesktop));
        assert_eq!(parse("focus_next"), Ok(Action::FocusNext));
        assert_eq!(parse("switch_windows"), Ok(Action::SwitchWindows));
        assert_eq!(parse("overview"), Ok(Action::Overview));
        assert_eq!(
            parse("show_program_windows"),
            Ok(Action::ShowProgramWindows)
        );
        assert_eq!(parse("switch_windows_back"), Ok(Action::SwitchWindowsBack));
        assert_eq!(parse("switch_programs"), Ok(Action::SwitchPrograms));
        assert_eq!(
            parse("switch_programs_back"),
            Ok(Action::SwitchProgramsBack)
        );
        assert_eq!(parse("next_window"), Ok(Action::NextWindow));
        assert_eq!(parse("previous_window"), Ok(Action::PreviousWindow));
        assert_eq!(parse("reload_config"), Ok(Action::ReloadConfig));
        assert_eq!(parse("restart_compositor"), Ok(Action::RestartCompositor));
        assert_eq!(parse("shade"), Ok(Action::Shade));
        assert_eq!(parse("keep_above"), Ok(Action::KeepAbove));
        assert_eq!(parse("stick"), Ok(Action::Stick));
        assert_eq!(parse("new_workspace"), Ok(Action::NewWorkspace));
        assert_eq!(parse("lock"), Ok(Action::Lock));
        assert_eq!(parse("stay_awake"), Ok(Action::StayAwake));
        assert_eq!(parse("show_capturing"), Ok(Action::ShowCapturing));
        assert_eq!(
            parse("stop_capturing: 4242"),
            Ok(Action::StopCapturing(4242))
        );
        assert!(parse("stop_capturing: -1").is_err());
        assert_eq!(parse("night_light"), Ok(Action::NightLight));
        let hour = Bounded::clamped(3600);
        assert_eq!(
            parse("stay_awake_for: 3600"),
            Ok(Action::StayAwakeFor(hour))
        );
        assert!(parse("stay_awake_for: 0").is_err(), "not for no time");
        assert!(
            parse("stay_awake_for: 86401").is_err(),
            "nor for more than a day"
        );
        assert_eq!(parse("next_layout"), Ok(Action::NextLayout));
        assert_eq!(parse("next_screens"), Ok(Action::NextScreens));
        assert_eq!(parse("guess_scales"), Ok(Action::GuessScales));
        assert_eq!(
            parse("guess_scale: office"),
            Ok(Action::GuessScale("office".to_owned()))
        );
        assert_eq!(
            parse("move_to_new_workspace"),
            Ok(Action::MoveToNewWorkspace)
        );
    }

    #[test]
    fn actions_with_a_parameter_are_single_key_mappings() {
        let two = WorkspaceNumber::clamped(2);
        assert_eq!(parse("workspace: 2"), Ok(Action::Workspace(two)));
        assert_eq!(
            parse("move_to_workspace: 2"),
            Ok(Action::MoveToWorkspace(two))
        );
        assert_eq!(parse("move_to_next_output"), Ok(Action::MoveToNextOutput));
        assert_eq!(parse("show_launcher"), Ok(Action::ShowLauncher));
        assert_eq!(parse("show_programs"), Ok(Action::ShowPrograms));
        assert_eq!(parse("focus_notifications"), Ok(Action::FocusNotifications));
        assert_eq!(parse("focus_panel"), Ok(Action::FocusPanel));
        assert_eq!(parse("show_welcome"), Ok(Action::ShowWelcome));
        assert_eq!(parse("about"), Ok(Action::About));
        assert_eq!(parse("show_keys"), Ok(Action::ShowKeys));
        assert_eq!(parse("tile: left"), Ok(Action::Tile(Half::Left)));
        assert_eq!(parse("tile: bottom"), Ok(Action::Tile(Half::Bottom)));
        assert!(parse("tile: middle").is_err());
        assert_eq!(parse("join_workspace: 7"), Ok(Action::JoinWorkspace(7)));
        assert_eq!(parse("focus: up"), Ok(Action::Focus(Half::Top)));
        assert_eq!(parse("focus: left"), Ok(Action::Focus(Half::Left)));
        assert_eq!(parse("swap: down"), Ok(Action::Swap(Half::Bottom)));
        assert_eq!(parse("swap: right"), Ok(Action::Swap(Half::Right)));
        assert_eq!(
            parse("move_workspace: left"),
            Ok(Action::MoveWorkspace(Along::Left))
        );
        assert_eq!(
            parse("move_workspace: right"),
            Ok(Action::MoveWorkspace(Along::Right))
        );
        assert!(parse("move_workspace: up").is_err(), "the row goes across");
    }

    #[test]
    fn spawn_takes_a_program_and_its_arguments() {
        let command = Command::new("foot", ["-e", "man 1 ls"]).unwrap();
        assert_eq!(command.program(), "foot");
        assert_eq!(command.arguments(), ["-e", "man 1 ls"]);
        assert_eq!(
            parse("spawn: [foot, -e, 'man 1 ls']"),
            Ok(Action::Spawn(command.into()))
        );
        // Told what it may do, as a screen locker bound to a key is.
        let locker = Command::new("swaylock", ["-f"]).unwrap();
        assert_eq!(
            parse("spawn: { run: [swaylock, -f], may: [lock] }"),
            Ok(Action::Spawn(Started {
                run: locker,
                may: vec![Role::Lock]
            }))
        );
    }

    #[test]
    fn a_program_to_start_is_a_list_or_says_what_it_may_do() {
        let wrong = parse("spawn: 5").unwrap_err();
        assert!(wrong.contains("or `run` and `may`"), "{wrong}");
        let wrong = parse("spawn: { run: [], may: [lock] }").unwrap_err();
        assert!(wrong.contains("expected a program to run"), "{wrong}");
        assert!(parse("spawn: { run: [foot], might: [lock] }").is_err());
    }

    #[test]
    fn spawn_rejects_a_missing_or_empty_program() {
        let message = "expected a program to run followed by its arguments";
        assert!(parse("spawn: []").unwrap_err().contains(message));
        assert!(parse("spawn: ['', -e]").unwrap_err().contains(message));
        assert_eq!(Command::new("", ["-e"]), None);
    }

    #[test]
    fn the_built_in_terminal_is_foot() {
        assert_eq!(Some(Command::terminal()), Command::new("foot", [""; 0]));
    }

    #[test]
    fn workspace_numbers_start_at_one_and_stop_at_the_maximum() {
        assert!(
            parse("workspace: 0")
                .unwrap_err()
                .contains("between 1 and 32, got 0")
        );
        assert!(
            parse("workspace: 33")
                .unwrap_err()
                .contains("between 1 and 32, got 33")
        );
        assert!(parse("workspace: 32").is_ok());
    }

    #[test]
    fn unknown_actions_are_rejected() {
        assert!(
            parse("explode")
                .unwrap_err()
                .contains("unknown variant `explode`")
        );
    }
}
