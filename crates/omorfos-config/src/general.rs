//! `config.yaml`: general behaviour.

use serde::Deserialize;

use std::borrow::Cow;
use std::time::SystemTime;

use jiff::ZonedDateTime;

use crate::daylight::{self, Day, Location};
use crate::{
    Accent, Bounded, Command, MAX_WORKSPACES, NightLight, Scheme, SchemeChoice, Started, Wallpaper,
};

/// The contents of `config.yaml`.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct General {
    /// The workspaces of the session, as a list of names.
    pub workspaces: Workspaces,
    /// How windows gain focus.
    pub focus: Focus,
    /// Where new windows appear.
    pub placement: Placement,
    /// Keyboard layout and key repeat.
    pub keyboard: Keyboard,
    /// Touchpad behaviour.
    pub touchpad: Touchpad,
    /// Mouse behaviour.
    pub mouse: Mouse,
    /// How every screen is driven, unless it is named in `outputs`.
    pub output: Output,
    /// Screens known by what they say they are, by names of the user's,
    /// which `outputs`, `arrangements` and `mirror` take in place of a
    /// socket's.
    pub screens: crate::NamedScreens,
    /// Particular screens, by name: where each stands and how it is
    /// driven.
    pub outputs: Outputs,
    /// Screens as `outputs` lists them, for when just those are plugged
    /// in: the first that names exactly the screens there are is used in
    /// place of `outputs`.
    pub arrangements: Vec<Outputs>,
    /// What happens when the user is away.
    pub idle: Idle,
    /// Programs to start with the session, each as a program and its
    /// arguments, or as that and what it may do. They are started once, in
    /// order, and not again when the configuration is reloaded.
    pub autostart: Vec<Started>,
    /// The panel that comes with omorfos.
    pub panel: Panel,
    /// What is shown behind the windows.
    pub wallpaper: Wallpaper,
    /// The pointer.
    pub cursor: Cursor,
    /// The icons programs are shown by.
    pub icons: Icons,
    /// How what the desktop draws looks, whatever the theme.
    pub appearance: Appearance,
    /// The screens made warmer after dark.
    pub night_light: NightLight,
    /// The launcher that comes with omorfos.
    pub launcher: Launcher,
    /// The switcher on `Alt+Tab`.
    pub switcher: Switcher,
    /// The notifications that come with omorfos.
    pub notifications: Notifications,
    /// Pictures of the screen.
    pub screenshots: Screenshots,
    /// The clipboard.
    pub clipboard: Clipboard,
    /// What applications ask the desktop through the portals.
    pub portals: Portals,
    /// Programs written for X11.
    pub xwayland: Xwayland,
    /// omorfos's own new version, once it is installed.
    pub update: Update,
    /// What the `restart` and `shut_down` actions do before they act.
    pub power: Power,
    /// The program that locks the session, and its arguments, such as
    /// `[swaylock, -f]`: `omorfos-lock` unless another is named. The `lock`
    /// action starts it, and it alone is let lock. `null` names none, and
    /// there is then nothing to lock with.
    pub locker: Locker,
    /// How `omorfos-lock` may be unlocked, besides the password, and what
    /// else it offers.
    pub lock: Lock,
}

/// How the lock screen that comes with omorfos may be unlocked, and what
/// else it offers. The password always may unlock, so that a reader that
/// fails never keeps the user out; each other way is offered beside it
/// where PAM is set up for it, and whichever is shown first unlocks. And
/// what is forgotten as the session locks, whatever locks it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Lock {
    /// A finger on the reader, through the `omorfos-lock-fingerprint` PAM
    /// service.
    pub fingerprint: bool,
    /// A security key touched, such as a `YubiKey`, through the
    /// `omorfos-lock-key` PAM service.
    pub key: bool,
    /// Sleep, Restart, Shut Down and Log Out, without unlocking, each
    /// where it may be done without a password. Whoever is at the screen
    /// can then end the session, and what is not saved in it; a machine
    /// that others use may want them off.
    pub power: bool,
    /// What is forgotten as the session locks, so that a locked machine
    /// left behind has no key to use: nothing unless named, since each is
    /// to be given again after.
    pub forget: Vec<Forgotten>,
}

impl Default for Lock {
    fn default() -> Self {
        Self {
            fingerprint: true,
            key: true,
            power: true,
            forget: Vec::new(),
        }
    }
}

/// What may be forgotten as the session locks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Forgotten {
    /// The keys `ssh-agent` holds, as `ssh-add -D` forgets them.
    Ssh,
    /// The passphrases `gpg-agent` has kept, of GnuPG's keys and of the
    /// SSH keys it holds, as reloading it forgets them; and the PIN a
    /// smartcard was given, as ending its daemon does.
    Gpg,
}

/// Programs written for X11, which run through `Xwayland`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Xwayland {
    /// Whether `Xwayland` is started with the session. Turn it off to do
    /// without programs written for X11: they can read each other's
    /// windows and keys, which programs written for Wayland cannot.
    pub enabled: bool,
    /// How they are drawn on a screen with a scale.
    pub scaling: X11Scaling,
}

impl Default for Xwayland {
    fn default() -> Self {
        Self {
            enabled: true,
            scaling: X11Scaling::default(),
        }
    }
}

/// omorfos's own new version, once it is installed. It is taken up at a
/// moment the session is not in use, its windows staying as they were:
/// nothing fullscreen, nothing recording or playing, and no input for a
/// few seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Update {
    /// How many seconds it waits for such a moment, after which it is
    /// taken up regardless. 0 waits however long, and the most is a week.
    /// It is never taken up while a window of a program written for X11
    /// is open, as that program would close.
    pub wait: Bounded<0, 604_800>,
}

impl Default for Update {
    fn default() -> Self {
        Self {
            wait: Bounded::clamped(3600),
        }
    }
}

/// What the `restart` and `shut_down` actions do before they act, from
/// the root menu, a key or `omorfosctl`. Not what the lock screen offers,
/// which is `lock.power`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Power {
    /// Whether they ask the user first, so that a stray click or key does
    /// not end what is not saved. False: they act at once.
    pub ask: bool,
    /// How long, in seconds, the question waits before it goes ahead,
    /// counted again from any key or the pointer moving, so that only a
    /// machine walked away from goes ahead by itself. `0` waits until it
    /// is answered.
    pub wait: Bounded<0, 3600>,
}

impl Default for Power {
    fn default() -> Self {
        Self {
            ask: true,
            wait: Bounded::clamped(60),
        }
    }
}

/// How programs written for X11 are drawn on a screen with a scale. X11
/// has no notion of one, so something has to give.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum X11Scaling {
    /// They draw at one pixel to a unit of layout and are stretched to
    /// size. All of them are the right size, and blurred.
    #[default]
    Stretched,
    /// They draw with as many pixels as the screen has, and are told how
    /// dense it is. Those that take that in are sharp and the right size;
    /// those that do not are sharp and small.
    Native,
}

/// The clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Clipboard {
    /// Whether what is copied is kept by `omorfos-clipboard` once the
    /// program it was copied from has closed. Turn it off to have another
    /// program keep it, or none. What a password manager copies is never
    /// kept.
    pub enabled: bool,
    /// How many seconds what is copied stays on the clipboard before it is
    /// emptied, if nothing else is copied meanwhile: for passwords copied
    /// from where nothing says they are secret. 0 never empties it, and
    /// the most is a day.
    pub forget: Bounded<0, 86_400>,
}

impl Default for Clipboard {
    fn default() -> Self {
        Self {
            enabled: true,
            forget: Bounded::clamped(0),
        }
    }
}

/// What applications ask the desktop through the portals
/// (`xdg-desktop-portal`), such as whether it is light or dark.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Portals {
    /// Whether omorfos answers them. Turn it off to have another
    /// program answer, or none.
    pub enabled: bool,
}

impl Default for Portals {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// Pictures of the screen, as `omorfos-screenshot` takes them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Screenshots {
    /// Where a picture goes when the program is not told otherwise.
    pub destination: Kept,
}

/// Where a picture of the screen goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Kept {
    /// Saved as a file among the user's pictures.
    #[default]
    File,
    /// Copied, to be pasted, and not saved.
    Clipboard,
    /// Saved and copied.
    Both,
}

impl Kept {
    /// Whether a picture is saved as a file.
    #[must_use]
    pub const fn saves(self) -> bool {
        matches!(self, Self::File | Self::Both)
    }

    /// Whether a picture is copied to the clipboard.
    #[must_use]
    pub const fn copies(self) -> bool {
        matches!(self, Self::Clipboard | Self::Both)
    }

    /// The place of this name, as it is written in the configuration.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        let all = [
            ("file", Self::File),
            ("clipboard", Self::Clipboard),
            ("both", Self::Both),
        ];
        all.into_iter()
            .find(|(known, _)| *known == name)
            .map(|(_, kept)| kept)
    }
}

/// The notifications that come with omorfos: what programs have to tell
/// the user, shown in a corner of the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Notifications {
    /// Whether they are shown by omorfos. Turn it off to go without, or
    /// to use another program for them.
    pub enabled: bool,
    /// How long one stays, in seconds, at the least: a program that sends
    /// one may have it stay longer, not shorter, but for one that shows a
    /// level, as the volume does, which keeps its own time. `0` leaves
    /// every one until it is clicked, whatever its program says. One the
    /// pointer or the keyboard is on stays while it is.
    pub timeout: Bounded<0, 3600>,
}

impl Default for Notifications {
    fn default() -> Self {
        Self {
            enabled: true,
            timeout: Bounded::clamped(5),
        }
    }
}

/// How what the desktop draws looks, whatever the theme says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    /// Whether the built-in theme is dark or light, or which the time of
    /// day says.
    pub scheme: SchemeChoice,
    /// Where the user is, for `scheme: auto` to be light from sunrise to
    /// sunset there: a latitude and longitude, a time zone, or `system`, the
    /// time zone the system is set to, which is where they are taken to be
    /// unless hours of the `day` are given. It is not told to any program.
    pub location: Option<Location>,
    /// The hours `scheme: auto` is light between where no location is given.
    pub day: Option<Day>,
    /// The colour the built-in theme picks out what has focus with: one
    /// that comes with omorfos, by its name, or any other, which the user
    /// is told of where it is under 3 to 1 against the scheme.
    pub accent: Accent,
    /// Whether every surface the theme makes glass is solid in its colour,
    /// with nothing behind it blurred or seen through.
    pub reduce_transparency: bool,
    /// Whether nothing moves: what comes and goes only fades, over 120 ms
    /// at most, workspaces change without sliding, and nothing shakes.
    /// Programs are told, to do the same.
    pub reduce_motion: bool,
    /// Which end of a titlebar its buttons stand at, close outermost:
    /// `left`, as macOS has them, or `right`, as Windows has them. Programs
    /// that draw their own titlebars are told, to do the same.
    pub buttons: ButtonSide,
    /// How keys are shown where the desktop says which do what, in the
    /// menus and the card of the keys: `signs`, Super, Ctrl, Alt, Shift,
    /// the arrows, Enter, Tab, Backspace and the space bar drawn as signs,
    /// as a Mac draws them; or `words`, every key by its name, which
    /// anyone can read, the space bar and the arrows in the user's
    /// language. A key with no sign is named either way.
    pub key_names: KeyNames,
}

/// How keys are shown where the desktop says which do what, as
/// `appearance.key_names` chooses (#272).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum KeyNames {
    /// Each key that has a sign by its sign.
    #[default]
    Signs,
    /// Every key by its name.
    Words,
}

/// Which end of a titlebar its buttons stand at, as `appearance.buttons`
/// chooses (ADR 107).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum ButtonSide {
    /// At the left, close outermost.
    #[default]
    Left,
    /// At the right, close outermost.
    Right,
}

impl Appearance {
    /// The scheme the desktop is in at `now`, and, if it goes by the time
    /// of day, when it is next to be asked again.
    #[must_use]
    pub fn scheme_at(&self, now: &ZonedDateTime) -> (Scheme, Option<SystemTime>) {
        let fixed = match self.scheme {
            SchemeChoice::Dark => Scheme::Dark,
            SchemeChoice::Light => Scheme::Light,
            SchemeChoice::Auto => {
                let place = (self.location, self.day);
                let (light, next) = daylight::light_at(now, place, now.time_zone().iana_name());
                let scheme = if light { Scheme::Light } else { Scheme::Dark };
                // A time the system's clock cannot hold, which on Linux none
                // that jiff can is, is no change that can be waited for.
                return (scheme, SystemTime::try_from(next).ok());
            }
        };
        (fixed, None)
    }
}

/// The launcher that comes with omorfos: what it shows of each program
/// besides its name, and what else it does with what is typed. Each is on
/// unless turned off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Launcher {
    /// Whether each program's icon is shown beside its name.
    pub icons: bool,
    /// Whether what each program says of itself is shown under its name,
    /// and looked through for what is typed.
    pub descriptions: bool,
    /// Whether a sum typed is worked out as it is typed, its answer above
    /// the programs to be copied.
    pub sums: bool,
    /// The order of the launcher's modes, as `Super+1` and on reach them
    /// (ADR 109). A mode left out comes after those named, in the built-in
    /// order; this only orders, and turns nothing off.
    pub order: ModeOrder,
    /// How many seconds what was typed, and the mode it was typed in, are
    /// kept once the launcher is closed, to be there again, all of it
    /// chosen, if it is opened meanwhile (ADR 122). Escape forgets them at
    /// once, and so do Enter, or a click on a row, once they have taken
    /// what was found, and locking the session. 0 keeps them until then,
    /// and the most is a day.
    pub forget: Bounded<0, 86_400>,
}

impl Default for Launcher {
    /// All: a name alone says too little of a program not met before, and
    /// what the launcher can do is there to be found.
    fn default() -> Self {
        Self {
            icons: true,
            descriptions: true,
            sums: true,
            order: ModeOrder::default(),
            forget: Bounded::clamped(60),
        }
    }
}

/// One of the launcher's modes, each with what it finds alone (ADR 109).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Every program installed, as a grid.
    Programs,
    /// Files, as the programs that search them find them.
    Files,
    /// Actions: omorfos's own, programs' own and the user's.
    Actions,
    /// What was copied lately.
    Clipboard,
    /// A command, run in a terminal.
    Commands,
}

impl Mode {
    /// Every mode, in the built-in order.
    pub const ALL: [Self; 5] = [
        Self::Programs,
        Self::Files,
        Self::Actions,
        Self::Clipboard,
        Self::Commands,
    ];

    /// Its name, as the configuration writes it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Programs => "programs",
            Self::Files => "files",
            Self::Actions => "actions",
            Self::Clipboard => "clipboard",
            Self::Commands => "commands",
        }
    }
}

/// The launcher's modes in order: those named, then the rest in the
/// built-in order, each once.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<Mode>")]
pub struct ModeOrder([Mode; 5]);

impl ModeOrder {
    /// The built-in order.
    pub const BUILT_IN: Self = Self(Mode::ALL);

    /// Every mode, in this order.
    pub fn modes(&self) -> impl Iterator<Item = Mode> + use<> {
        self.0.into_iter()
    }
}

impl Default for ModeOrder {
    fn default() -> Self {
        Self::BUILT_IN
    }
}

impl TryFrom<Vec<Mode>> for ModeOrder {
    type Error = String;

    fn try_from(named: Vec<Mode>) -> Result<Self, Self::Error> {
        let twice = named
            .iter()
            .enumerate()
            .find(|(at, mode)| named[..*at].contains(mode));
        if let Some((_, mode)) = twice {
            return Err(format!("`{}` is named twice", mode.name()));
        }
        let mut order = Mode::ALL;
        let rest: Vec<Mode> = Mode::ALL
            .into_iter()
            .filter(|mode| !named.contains(mode))
            .collect();
        for (place, mode) in order.iter_mut().zip(named.into_iter().chain(rest)) {
            *place = mode;
        }
        Ok(Self(order))
    }
}

/// The switcher on `Alt+Tab`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Switcher {
    /// How the windows are shown in it.
    pub style: SwitcherStyle,
}

/// How the switcher shows the windows.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SwitcherStyle {
    /// One behind another on a diagonal, the one picked in front, its title
    /// under it; each Tab sends the one in front to the back.
    #[default]
    Diagonal,
    /// Side by side in rows, each over its title, in a box.
    Flat,
}

/// The pictures used for the pointer.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Cursor {
    /// `omorfos`, for omorfos's own pointer, dark or light as the desktop
    /// is; or the name of an installed cursor theme, such as `Adwaita`.
    /// `default` is whichever the system has set up as its default.
    #[serde(deserialize_with = "theme_name")]
    pub theme: String,
    /// The size of the pointer, before scaling.
    pub size: Bounded<8, 128>,
}

/// The icons programs are shown by, where a program names an icon rather
/// than giving its pixels.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Icons {
    /// The name of an installed icon theme, such as `Papirus`: icons are
    /// looked for in it, then in those it inherits from, then in
    /// `hicolor`, where programs install their own.
    #[serde(deserialize_with = "theme_name")]
    pub theme: String,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            theme: "Adwaita".to_owned(),
        }
    }
}

/// A theme's name, of cursors or of icons, which is the name of the
/// directory it is in: something, with no `/` or `\\` and nothing that
/// cannot be seen in it, and no `.` to begin it, so that it names one
/// directory where themes are kept and no other. It is told to programs
/// too, in the X server's resources, which are lines of text.
fn theme_name<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<String, D::Error> {
    let name = String::deserialize(deserializer)?;
    let plain = !name.is_empty()
        && !name.starts_with('.')
        && !name.contains(['/', '\\'])
        && !name.chars().any(char::is_control);
    if plain {
        Ok(name)
    } else {
        let message = format!(
            "`{}` is not the name of a theme, which is a directory's: no `/`, nothing unseen, \
             and no `.` to begin it",
            name.escape_debug()
        );
        Err(serde::de::Error::custom(message))
    }
}

impl Cursor {
    /// Whether the pointer is omorfos's own, which the compositor draws as
    /// shapes at whatever size it needs.
    #[must_use]
    pub fn is_own(&self) -> bool {
        self.theme == OWN_POINTER
    }

    /// The cursor theme programs are told to read in `scheme`: the one
    /// named, or omorfos's own as it is installed, `omorfos-dark` or
    /// `omorfos-light`.
    #[must_use]
    pub fn theme_in(&self, scheme: Scheme) -> Cow<'_, str> {
        if self.is_own() {
            let scheme = match scheme {
                Scheme::Dark => "dark",
                Scheme::Light => "light",
            };
            Cow::Owned(format!("{OWN_POINTER}-{scheme}"))
        } else {
            Cow::Borrowed(&self.theme)
        }
    }
}

/// What `cursor.theme` is for omorfos's own pointer.
const OWN_POINTER: &str = "omorfos";

impl Default for Cursor {
    fn default() -> Self {
        Self {
            theme: OWN_POINTER.to_owned(),
            size: Bounded::clamped(24),
        }
    }
}

/// The panel that comes with omorfos: a bar along the bottom of each
/// screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Panel {
    /// Whether it is started with the session. Turn it off to go without
    /// a panel or to use another one.
    pub enabled: bool,
}

impl Default for Panel {
    fn default() -> Self {
        Self { enabled: true }
    }
}

/// The names of the workspaces, in order. There is always at least one.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(try_from = "Vec<String>")]
pub struct Workspaces(Vec<String>);

impl Workspaces {
    /// The workspace names, in order. Never empty.
    #[must_use]
    pub fn names(&self) -> &[String] {
        &self.0
    }
}

impl Default for Workspaces {
    fn default() -> Self {
        // More are made as they are wanted, and go when they are not.
        Self(vec!["1".to_owned()])
    }
}

impl TryFrom<Vec<String>> for Workspaces {
    type Error = String;

    fn try_from(names: Vec<String>) -> Result<Self, Self::Error> {
        let max = MAX_WORKSPACES as usize;
        if names.is_empty() || names.len() > max {
            Err(format!(
                "expected between 1 and {max} workspace names, got {}",
                names.len()
            ))
        } else if names.iter().any(String::is_empty) {
            Err("workspace names must not be empty".to_owned())
        } else {
            Ok(Self(names))
        }
    }
}

/// How windows gain focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Focus {
    /// What gives a window focus.
    pub model: FocusModel,
    /// Whether focusing a window also raises it above the others.
    pub raise_on_focus: bool,
}

impl Default for Focus {
    fn default() -> Self {
        Self {
            model: FocusModel::default(),
            raise_on_focus: true,
        }
    }
}

/// What gives a window focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum FocusModel {
    /// A window is focused when it is clicked.
    #[default]
    Click,
    /// A window is focused when the pointer enters it, and keeps focus while
    /// the pointer is over the desktop.
    Sloppy,
}

/// Where a new window appears when no rule positions it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Placement {
    /// Each window is offset from the previous one, so titlebars stay visible.
    #[default]
    Cascade,
    /// In the middle of the screen.
    Center,
    /// Under the pointer.
    Pointer,
}

/// Keyboard layout and key repeat.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Keyboard {
    /// XKB layout, such as `us` or `gb,pl` for several.
    pub layout: String,
    /// XKB variant, such as `dvorak`. Empty for the default.
    pub variant: String,
    /// XKB options, such as `caps:escape,grp:alt_shift_toggle`.
    pub options: String,
    /// Milliseconds a key is held before it starts repeating.
    pub repeat_delay: u16,
    /// Repeats per second once repeating starts. `0` disables key repeat.
    pub repeat_rate: u16,
}

/// The program that locks the session, if there is one: `omorfos-lock`
/// unless another is named, and none where `null` is (ADR 125).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(transparent)]
pub struct Locker(Option<Command>);

impl Locker {
    /// The program, and its arguments; none, where none is to lock with.
    #[must_use]
    pub const fn command(&self) -> Option<&Command> {
        self.0.as_ref()
    }
}

impl Default for Locker {
    fn default() -> Self {
        Self(Command::new("omorfos-lock", Vec::<String>::new()))
    }
}

impl Default for Keyboard {
    fn default() -> Self {
        Self {
            layout: "us".to_owned(),
            variant: String::new(),
            options: String::new(),
            repeat_delay: 400,
            repeat_rate: 30,
        }
    }
}

/// What happens when the user is away.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Idle {
    /// Seconds without input after which the screens are turned off. `0`
    /// never turns them off.
    pub screen_off: u32,
    /// Seconds without input after which the session is locked, with the
    /// locker the configuration names. `0` never locks it.
    pub lock: u32,
    /// Seconds without input after which the machine is put to sleep,
    /// locked first. `0` never puts it to sleep.
    pub sleep: u32,
}

/// Touchpad behaviour.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Touchpad {
    /// Whether tapping the touchpad clicks.
    pub tap_to_click: bool,
    /// Whether content follows the fingers when scrolling.
    pub natural_scroll: bool,
    /// How fast the pointer moves under a finger.
    pub speed: Speed,
    /// Whether a quick movement takes the pointer further than a slow one
    /// of the same length.
    pub acceleration: Acceleration,
}

impl Default for Touchpad {
    fn default() -> Self {
        Self {
            tap_to_click: true,
            // Fingers on a touchpad move what is under them, as they do on
            // a telephone.
            natural_scroll: true,
            speed: Speed::default(),
            acceleration: Acceleration::default(),
        }
    }
}

/// How fast a device moves the pointer: from -1, the slowest, to 1, the
/// fastest, with 0 what the device is made for. Kept in hundredths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(try_from = "f64")]
pub struct Speed(i8);

impl Speed {
    /// The speed as a number from -1 to 1.
    #[must_use]
    pub fn value(self) -> f64 {
        f64::from(self.0) / 100.0
    }
}

impl TryFrom<f64> for Speed {
    type Error = String;

    fn try_from(speed: f64) -> Result<Self, Self::Error> {
        Some(speed * 100.0)
            .filter(|hundredths| (-100.0..=100.0).contains(hundredths))
            .and_then(|hundredths| format!("{hundredths:.0}").parse().ok())
            .map(Self)
            .ok_or_else(|| format!("invalid speed `{speed}`: expected a number from -1 to 1"))
    }
}

/// How the speed of a movement changes how far the pointer goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Acceleration {
    /// A quick movement takes the pointer further than a slow one of the
    /// same length: slow for precision, quick to cross the screen.
    #[default]
    Adaptive,
    /// The pointer goes as far as the device moved, however quickly.
    Flat,
}

/// Mouse behaviour. A mouse and a touchpad are set apart because people
/// expect opposite things of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Mouse {
    /// Whether content follows the wheel when scrolling. A wheel turned
    /// towards the user moves down the page unless this is on.
    pub natural_scroll: bool,
    /// How fast the pointer moves with the mouse.
    pub speed: Speed,
    /// Whether a quick movement takes the pointer further than a slow one
    /// of the same length.
    pub acceleration: Acceleration,
    /// How long, in milliseconds, there may be between two presses for
    /// them to count as one double click, as on a titlebar, from 200 to
    /// 2000: longer for a hand that is slower.
    pub double_click: Bounded<200, 2000>,
}

impl Default for Mouse {
    fn default() -> Self {
        Self {
            natural_scroll: false,
            speed: Speed::default(),
            acceleration: Acceleration::default(),
            double_click: Bounded::clamped(400),
        }
    }
}

/// How the screen is driven.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(default, deny_unknown_fields)]
pub struct Output {
    /// How large everything is drawn: `auto` to suit the screen, or a
    /// number from 1 to 4 in steps of 0.25.
    pub scale: OutputScale,
}

/// Particular screens, by name.
///
/// The screens listed stand side by side in this order, from the left,
/// ahead of any that are connected but not listed. No name is listed twice.
#[derive(Debug, Clone, PartialEq, Eq, Default, Deserialize)]
#[serde(try_from = "Vec<NamedOutput>")]
pub struct Outputs(Vec<NamedOutput>);

impl Outputs {
    /// The screens listed, from the left.
    #[must_use]
    pub fn listed(&self) -> &[NamedOutput] {
        &self.0
    }

    /// Whether these are the screens called `names`, and no others, in
    /// whatever order.
    pub fn are<'a>(&self, names: impl Iterator<Item = &'a str> + Clone) -> bool {
        let mut listed = self.0.iter();
        listed.all(|listed| names.clone().any(|name| name == listed.name))
            && self.0.len() == names.count()
    }

    /// What is said about the screen called `name`, if it is listed.
    #[must_use]
    pub fn named(&self, name: &str) -> Option<&NamedOutput> {
        self.0.iter().find(|output| output.name == name)
    }
}

impl TryFrom<Vec<NamedOutput>> for Outputs {
    type Error = String;

    fn try_from(outputs: Vec<NamedOutput>) -> Result<Self, Self::Error> {
        let repeated = outputs.iter().enumerate().find(|(index, output)| {
            let earlier = &outputs[..*index];
            earlier.iter().any(|other| other.name == output.name)
        });
        let primaries = outputs.iter().filter(|output| output.primary).count();
        let off = outputs.iter().find_map(NamedOutput::off_wrongly);
        let mirroring = outputs
            .iter()
            .find_map(|output| output.mirrors_wrongly(&outputs));
        if let Some(wrong) = off.or(mirroring) {
            Err(wrong)
        } else if outputs.iter().any(|output| output.name.is_empty()) {
            Err("an output's name must not be empty".to_owned())
        } else if primaries > 1 {
            Err("only one output may be `primary`".to_owned())
        } else if let Some((_, output)) = repeated {
            Err(format!("output `{}` is listed more than once", output.name))
        } else {
            Ok(Self(outputs))
        }
    }
}

/// One screen, by the name of the socket it is plugged into.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(deny_unknown_fields)]
pub struct NamedOutput {
    /// The screen's name, such as `eDP-1` or `HDMI-A-1`, as `omorfosctl
    /// state` shows it.
    pub name: String,
    /// How large everything is drawn on it. Without this, the scale given
    /// for every screen applies.
    #[serde(default)]
    pub scale: Option<OutputScale>,
    /// The size it is driven at, and how often it is drawn. Without this,
    /// what the screen says suits it best.
    #[serde(default)]
    pub mode: Option<ScreenMode>,
    /// Where it stands next to the screen listed before it: to its right,
    /// unless this says otherwise.
    #[serde(default)]
    pub place: Option<Place>,
    /// Where along the edge it shares with the one before it it is lined
    /// up: at the start, the top or the left; the middle; or the end.
    /// Without this, the start beside it, and the middle above or below.
    #[serde(default)]
    pub align: Option<Align>,
    /// How far along that edge it is moved from there: right or down, or
    /// left or up if less than nothing.
    #[serde(default)]
    pub offset: Option<Offset>,
    /// Which way the screen is turned, as `xrandr --rotate` says it: what
    /// is drawn is turned to match, so that it stands the right way up.
    #[serde(default)]
    pub rotate: Rotation,
    /// Whether it is the one that comes first: the one the notice of what
    /// is wrong is shown on, and that windows go to from a screen that is
    /// unplugged. Without one, the first screen plugged in. One screen at
    /// most.
    #[serde(default)]
    pub primary: bool,
    /// Another screen, by name, whose picture this one shows, as large as
    /// fits on it: it stands nowhere of its own, and has nothing of its
    /// own on it. Without that one plugged in, it is a screen like any.
    #[serde(default)]
    pub mirror: Option<String>,
    /// Whether it is on. One that is not shows nothing and stands nowhere,
    /// unless every screen plugged in would be off, when it is left on.
    #[serde(default = "on")]
    pub enabled: bool,
}

/// That a listed screen is on unless it is said not to be.
const fn on() -> bool {
    true
}

impl NamedOutput {
    /// Whether anything is said of where it stands, or how large things
    /// are on it, or that it comes first.
    fn standing(&self) -> bool {
        self.place.is_some()
            || self.align.is_some()
            || self.offset.is_some()
            || self.scale.is_some()
            || self.primary
    }

    /// What is wrong with it being off, if it is and anything is.
    fn off_wrongly(&self) -> Option<String> {
        let name = &self.name;
        let off = !self.enabled;
        let mirrors = self.mirror.is_some();
        (off && (self.standing() || mirrors)).then(|| {
            format!(
                "output `{name}` is off, so it stands nowhere and shows nothing: it takes no \
                 `place`, `align`, `offset`, `scale`, `primary` or `mirror`"
            )
        })
    }

    /// What is wrong with it mirroring another, among `all` those listed
    /// with it, if anything is.
    fn mirrors_wrongly(&self, all: &[Self]) -> Option<String> {
        let source = self.mirror.as_deref()?;
        let name = &self.name;
        let theirs = all.iter().find(|other| other.name == source);
        let chained = theirs.and_then(|theirs| theirs.mirror.as_deref());
        let dark = theirs.is_some_and(|theirs| !theirs.enabled);
        let own = self.standing();
        if dark {
            Some(format!("output `{name}` mirrors `{source}`, which is off"))
        } else if source == name {
            Some(format!("output `{name}` cannot mirror itself"))
        } else if let Some(chained) = chained {
            Some(format!(
                "output `{name}` mirrors `{source}`, which mirrors `{chained}`: say `mirror: \
                 {chained}`"
            ))
        } else {
            own.then(|| {
                format!(
                    "output `{name}` mirrors `{source}`, so it stands nowhere of its own and is \
                     drawn as large as fits: it takes no `place`, `align`, `offset`, `scale` or \
                     `primary`"
                )
            })
        }
    }
}

/// Which way a screen is turned, with the top of what it shows: where it
/// is as made, on the left, on the right, or at the bottom.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Rotation {
    /// As it was made.
    #[default]
    Normal,
    /// A quarter turn to the left: the top of the picture on the left.
    Left,
    /// A quarter turn to the right: the top of the picture on the right.
    Right,
    /// Upside down.
    Inverted,
}

/// Where along the edge two screens share one is lined up with the other.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Align {
    /// Their tops, or their left sides, in line.
    Start,
    /// Their middles in line.
    Middle,
    /// Their bottoms, or their right sides, in line.
    End,
}

/// How far a screen is moved along the edge it shares with another: in
/// units of layout, such as `-300`, or as a share of its own length along
/// that edge, such as `-30%`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "OffsetWritten")]
pub enum Offset {
    /// So many units of layout.
    Units(i32),
    /// So many hundredths of the screen's own length.
    Share(i32),
}

/// An offset as written: a number, or text such as `30%`.
#[derive(Deserialize)]
#[serde(untagged)]
enum OffsetWritten {
    Number(i32),
    Text(String),
}

impl TryFrom<OffsetWritten> for Offset {
    type Error = String;

    fn try_from(written: OffsetWritten) -> Result<Self, Self::Error> {
        match written {
            OffsetWritten::Number(units) => Ok(Self::Units(units)),
            OffsetWritten::Text(text) => {
                let share = text.strip_suffix('%').and_then(|share| share.parse().ok());
                share.filter(|share: &i32| share.abs() <= 100).map(Self::Share).ok_or_else(|| {
                    format!(
                        "invalid offset `{text}`: expected units of layout, such as `-300`, or a \
                         share of the screen from -100% to 100%, such as `-30%`"
                    )
                })
            }
        }
    }
}

impl Offset {
    /// How many units it moves a screen `length` units long along the edge.
    #[must_use]
    pub fn along(self, length: i32) -> i32 {
        match self {
            Self::Units(units) => units,
            Self::Share(share) => length * share / 100,
        }
    }
}

/// Where a screen stands next to the one listed before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "lowercase")]
pub enum Place {
    /// To its right, the tops in line.
    #[default]
    Right,
    /// To its left, the tops in line.
    Left,
    /// Above it, the middles in line.
    Above,
    /// Below it, the middles in line.
    Below,
}

/// The size a screen is driven at, in pixels, and how many times a second
/// it is drawn if that is said: `2560x1440`, or `2560x1440@144`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(try_from = "String")]
pub struct ScreenMode {
    /// How many pixels across.
    pub width: u16,
    /// How many pixels down.
    pub height: u16,
    /// How many times a second, if that is said.
    pub refresh: Option<u32>,
}

impl TryFrom<String> for ScreenMode {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let (size, refresh) = text
            .split_once('@')
            .map_or((text.as_str(), None), |(size, refresh)| {
                (size, Some(refresh))
            });
        let size = size.split_once('x');
        let size = size.and_then(|(width, height)| width.parse().ok().zip(height.parse().ok()));
        let size = size.filter(|&(width, height): &(u16, u16)| width > 0 && height > 0);
        let refresh = refresh.map(|refresh| refresh.parse().ok().filter(|refresh| *refresh > 0));
        let mode = size
            .zip(refresh.unwrap_or(Some(0)))
            .map(|((width, height), refresh)| Self {
                width,
                height,
                refresh: (refresh > 0).then_some(refresh),
            });
        mode.ok_or_else(|| {
            format!(
                "invalid mode `{text}`: expected the size in pixels, such as `2560x1440`, and \
                 how many times a second it is drawn if that matters, such as `2560x1440@144`"
            )
        })
    }
}

impl std::fmt::Display for ScreenMode {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let (width, height) = (self.width, self.height);
        match self.refresh {
            Some(refresh) => write!(f, "{width}x{height}@{refresh}"),
            None => write!(f, "{width}x{height}"),
        }
    }
}

/// One way a screen can be driven, as it says: its size in pixels, how
/// many times a second it is drawn, and whether it says it suits it best.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OfferedMode {
    /// How many pixels across.
    pub width: u16,
    /// How many pixels down.
    pub height: u16,
    /// How many times a second.
    pub refresh: u32,
    /// Whether the screen says this suits it best.
    pub preferred: bool,
}

impl std::fmt::Display for OfferedMode {
    /// As the configuration writes a mode: `2560x1440@144`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}@{}", self.width, self.height, self.refresh)
    }
}

impl ScreenMode {
    /// Which of the ways a screen offers it is driven in, if it offers any,
    /// by its place among them, for the mode `wanted` if one is: that size
    /// at that rate, or at the fastest if no rate is said. Otherwise the
    /// one the screen says suits it best, or the first; and then also what
    /// the user is to be told of why it is not what they asked.
    #[must_use]
    pub fn choose(
        wanted: Option<&Self>,
        offered: &[OfferedMode],
    ) -> Option<(usize, Option<String>)> {
        let best = offered.iter().position(|mode| mode.preferred);
        let usual = best.or_else(|| (!offered.is_empty()).then_some(0));
        let Some(wanted) = wanted else {
            return usual.map(|at| (at, None));
        };
        let sized =
            |mode: &&OfferedMode| (mode.width, mode.height) == (wanted.width, wanted.height);
        let fastest = offered
            .iter()
            .enumerate()
            .filter(|(_, mode)| sized(mode))
            .max_by_key(|(_, mode)| mode.refresh);
        let exact = wanted.refresh.and_then(|refresh| {
            let mut modes = offered.iter().enumerate();
            modes.find(|(_, mode)| sized(mode) && mode.refresh == refresh)
        });
        let said = OfferedMode::to_string;
        match (exact, fastest) {
            (Some((at, _)), _) => Some((at, None)),
            // At that size, the fastest; which is what was asked unless a
            // rate was said that it is not offered at.
            (None, Some((at, mode))) => {
                let told = wanted.refresh.map(|refresh| {
                    let size = (wanted.width, wanted.height);
                    format!(
                        "cannot be drawn {refresh} times a second at {}x{}, and is at {}",
                        size.0,
                        size.1,
                        said(mode)
                    )
                });
                Some((at, told))
            }
            (None, None) => usual.map(|at| {
                let instead = said(&offered[at]);
                (
                    at,
                    Some(format!("cannot be driven at {wanted}, and is at {instead}")),
                )
            }),
        }
    }
}

/// How large everything is drawn on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(try_from = "String")]
pub enum OutputScale {
    /// Whatever suits the screen, going by how dense it is and how near it
    /// is read, or by its resolution where it says no true size (ADR 100).
    #[default]
    Auto,
    /// A fixed scale, counted in quarters: 4 draws one pixel to a unit of
    /// layout, 6 one and a half, 8 two. Between 4 and 16.
    Quarters(u8),
}

impl TryFrom<String> for OutputScale {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        if text == "auto" {
            return Ok(Self::Auto);
        }
        let quarters = text.parse::<f64>().ok().map(|scale| scale * 4.0);
        let whole = quarters.filter(|quarters| (4.0..=16.0).contains(quarters));
        whole
            .filter(|quarters| quarters.fract() == 0.0)
            .and_then(|quarters| format!("{quarters}").parse().ok())
            .map(Self::Quarters)
            .ok_or_else(|| {
                format!(
                    "invalid scale `{text}`: expected `auto` or a number from 1 to 4 in \
                     steps of 0.25"
                )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Color;

    #[test]
    fn the_pointer_is_omorfoss_own_dark_or_light_as_the_scheme_is_unless_another_is_named() {
        let own = General::default().cursor;
        assert!(own.is_own());
        assert_eq!(own.theme_in(Scheme::Dark), "omorfos-dark");
        assert_eq!(own.theme_in(Scheme::Light), "omorfos-light");
        let named = parse("cursor: { theme: Adwaita }").unwrap().cursor;
        assert!(!named.is_own());
        assert_eq!(named.theme_in(Scheme::Light), "Adwaita");
        // The theme it is installed as, named, is that theme, whatever the
        // scheme.
        let dark = parse("cursor: { theme: omorfos-dark }").unwrap().cursor;
        assert!(!dark.is_own());
        assert_eq!(dark.theme_in(Scheme::Light), "omorfos-dark");
    }

    #[test]
    fn the_pointer_is_24_large_unless_a_theme_and_size_are_named() {
        assert_eq!(General::default().cursor.size.get(), 24);
        let cursor = parse("cursor: { theme: Adwaita, size: 32 }")
            .unwrap()
            .cursor;
        assert_eq!((cursor.theme.as_str(), cursor.size.get()), ("Adwaita", 32));
        assert!(parse("cursor: { size: 4 }").is_err());
        let named = parse("cursor: { theme: Bibata-Modern Classic_2.0 }").unwrap();
        assert_eq!(named.cursor.theme, "Bibata-Modern Classic_2.0");
    }

    #[test]
    fn icons_are_adwaitas_unless_another_theme_is_named_as_one_directory() {
        assert_eq!(General::default().icons.theme, "Adwaita");
        let papirus = parse("icons: { theme: Papirus-Dark }").unwrap();
        assert_eq!(papirus.icons.theme, "Papirus-Dark");
        let error = parse("icons:\n  theme: ../up\n").unwrap_err();
        assert!(error.contains("is not the name of a theme"), "{error}");
        assert!(error.contains("line 2"), "{error}");
        assert!(parse("icons: { size: 4 }").is_err());
    }

    #[test]
    fn a_cursor_theme_is_named_as_one_directory_and_no_other() {
        for wrong in [
            "''",
            "../../etc",
            ".hidden",
            "a/b",
            "a\\\\b",
            "\"a\\nb\"",
            "\"a\\tb\"",
        ] {
            let error = parse(&format!("cursor:\n  theme: {wrong}\n")).unwrap_err();
            assert!(
                error.contains("is not the name of a theme"),
                "{wrong}: {error}"
            );
            assert!(error.contains("line 2"), "{wrong}: {error}");
        }
        assert!(parse("cursor: { theme: [Adwaita] }").is_err());
    }

    #[test]
    fn glass_is_glass_unless_transparency_is_to_be_reduced() {
        assert!(!General::default().appearance.reduce_transparency);
        let reduced = parse("appearance: { reduce_transparency: true }").unwrap();
        assert!(reduced.appearance.reduce_transparency);
        assert!(
            !reduced.appearance.reduce_motion,
            "each is a setting of its own"
        );
    }

    #[test]
    fn things_move_unless_motion_is_to_be_reduced() {
        assert!(!General::default().appearance.reduce_motion);
        let reduced = parse("appearance: { reduce_motion: true }").unwrap();
        assert!(reduced.appearance.reduce_motion);
        assert!(!reduced.appearance.reduce_transparency);
        assert!(parse("appearance: { reduce_motion: sometimes }").is_err());
    }

    #[test]
    fn the_buttons_stand_at_the_left_unless_the_right_is_asked_for() {
        assert_eq!(General::default().appearance.buttons, ButtonSide::Left);
        let left = parse("appearance: { buttons: left }").unwrap();
        assert_eq!(left.appearance.buttons, ButtonSide::Left);
        let right = parse("appearance: { buttons: right }").unwrap();
        assert_eq!(right.appearance.buttons, ButtonSide::Right);
        assert!(parse("appearance: { buttons: middle }").is_err());
    }

    #[test]
    fn keys_are_shown_by_their_signs_unless_words_are_asked_for() {
        assert_eq!(General::default().appearance.key_names, KeyNames::Signs);
        let signs = parse("appearance: { key_names: signs }").unwrap();
        assert_eq!(signs.appearance.key_names, KeyNames::Signs);
        let words = parse("appearance: { key_names: words }").unwrap();
        assert_eq!(words.appearance.key_names, KeyNames::Words);
        assert!(parse("appearance: { key_names: pictures }").is_err());
    }

    #[test]
    fn the_desktop_is_dark_with_a_cyan_accent_unless_it_is_told_otherwise() {
        let appearance = General::default().appearance;
        assert_eq!(
            (appearance.scheme, appearance.accent),
            (SchemeChoice::Dark, Accent::Cyan)
        );
        let chosen = parse("appearance: { scheme: light, accent: purple }").unwrap();
        let appearance = chosen.appearance;
        assert_eq!(
            (appearance.scheme, appearance.accent),
            (SchemeChoice::Light, Accent::Purple)
        );
        let own = parse("appearance: { accent: '#3584e4' }").unwrap();
        assert_eq!(
            own.appearance.accent,
            Accent::Own(Color::rgb(0x35, 0x84, 0xe4))
        );
        let error = parse("appearance:\n  accent: green\n").unwrap_err();
        assert!(error.contains("invalid accent `green`"), "{error}");
    }

    #[test]
    fn the_scheme_may_follow_the_sun_where_the_user_is_or_the_hours_of_the_day() {
        let auto = parse("appearance: { scheme: auto }").unwrap().appearance;
        assert_eq!(auto.scheme, SchemeChoice::Auto);
        assert_eq!((auto.location, auto.day), (None, None));
        let placed = "appearance:\n  scheme: auto\n  location: { latitude: 52.23, longitude: 21.01 }\n\
                      \x20 day: { from: '06:30', to: '21:00' }\n";
        let placed = parse(placed).unwrap().appearance;
        assert!(placed.location.is_some());
        assert!(placed.day.is_some_and(|day| day != Day::default()));
        let zoned = parse("appearance: { location: Europe/Warsaw }")
            .unwrap()
            .appearance;
        // A place, not the system's.
        assert!(zoned.location.is_some());
        assert_ne!(zoned.location, Some(Location::System));
        let system = parse("appearance: { location: system }")
            .unwrap()
            .appearance;
        assert_eq!(system.location, Some(Location::System));
        let error = parse("appearance:\n  location: Mars/Olympus\n").unwrap_err();
        assert!(
            error.contains("`Mars/Olympus` is not a time zone"),
            "{error}"
        );
        let error = parse("appearance:\n  location: { latitude: 91, longitude: 0 }\n").unwrap_err();
        assert!(error.contains("from -90 to 90"), "{error}");
        assert!(error.contains("line 2"), "{error}");
        let error = parse("appearance: { day: { from: '19:00', to: '19:00' } }").unwrap_err();
        assert!(error.contains("is not a day"), "{error}");
        assert!(parse("appearance: { location: { latitude: 1 } }").is_err());
        assert!(parse("appearance: { scheme: sometimes }").is_err());
    }

    #[test]
    fn the_launchers_modes_are_in_the_built_in_order_unless_ordered() {
        let order = General::default().launcher.order;
        assert_eq!(order.modes().collect::<Vec<_>>(), Mode::ALL);
        let launcher = parse("launcher: { order: [actions, programs] }")
            .unwrap()
            .launcher;
        assert_eq!(
            launcher.order.modes().collect::<Vec<_>>(),
            [
                Mode::Actions,
                Mode::Programs,
                Mode::Files,
                Mode::Clipboard,
                Mode::Commands
            ]
        );
    }

    #[test]
    fn each_mode_is_named_as_the_configuration_writes_it() {
        for mode in Mode::ALL {
            let yaml = format!("launcher: {{ order: [{}] }}", mode.name());
            let first = parse(&yaml).unwrap().launcher.order.modes().next();
            assert_eq!(first, Some(mode));
        }
    }

    #[test]
    fn a_mode_named_twice_or_unknown_in_the_order_is_an_error_where_it_is() {
        let twice = parse("launcher:\n  order: [programs, files, programs]\n").unwrap_err();
        assert!(twice.contains("`programs` is named twice"), "{twice}");
        assert!(twice.contains("line 2"), "{twice}");
        let unknown = parse("launcher:\n  order: [files, windows]\n").unwrap_err();
        assert!(unknown.contains("windows"), "{unknown}");
        assert!(unknown.contains("line 2"), "{unknown}");
    }

    #[test]
    fn the_launcher_shows_icons_and_descriptions_unless_told_not_to() {
        let launcher = General::default().launcher;
        assert!(launcher.icons && launcher.descriptions && launcher.sums);
        let launcher = parse("launcher: { sums: false }").unwrap().launcher;
        assert!(launcher.icons && launcher.descriptions && !launcher.sums);
        let launcher = parse("launcher: { icons: false }").unwrap().launcher;
        assert!(!launcher.icons && launcher.descriptions);
        let launcher = parse("launcher: { descriptions: false }").unwrap().launcher;
        assert!(launcher.icons && !launcher.descriptions);
        assert!(parse("launcher: { fuzzy: true }").is_err());
    }

    #[test]
    fn what_was_typed_in_the_launcher_is_forgotten_after_a_minute_unless_told_otherwise() {
        assert_eq!(General::default().launcher.forget.get(), 60);
        let launcher = parse("launcher: { forget: 0 }").unwrap().launcher;
        assert_eq!(launcher.forget.get(), 0, "kept until Escape or a lock");
        let launcher = parse("launcher: { forget: 86400 }").unwrap().launcher;
        assert_eq!(launcher.forget.get(), 86_400);
        assert!(
            parse("launcher: { forget: 86401 }").is_err(),
            "a day at most"
        );
        assert!(parse("launcher: { forget: -1 }").is_err());
    }

    #[test]
    fn the_switcher_stands_the_windows_on_a_diagonal_unless_asked_for_rows() {
        let style = |text| parse(text).unwrap().switcher.style;
        assert_eq!(General::default().switcher.style, SwitcherStyle::Diagonal);
        assert_eq!(style("switcher: { style: flat }"), SwitcherStyle::Flat);
        assert_eq!(
            style("switcher: { style: diagonal }"),
            SwitcherStyle::Diagonal
        );
        assert!(parse("switcher: { style: round }").is_err());
        assert!(parse("switcher: { size: 3 }").is_err());
    }

    #[test]
    fn what_is_copied_is_kept_unless_turned_off() {
        assert!(General::default().clipboard.enabled);
        let general = parse("clipboard: { enabled: false }").unwrap();
        assert!(!general.clipboard.enabled);
        assert!(parse("clipboard: { history: 10 }").is_err());
        assert_eq!(General::default().clipboard.forget.get(), 0, "never");
        let general = parse("clipboard: { forget: 45 }").unwrap();
        assert_eq!(general.clipboard.forget.get(), 45);
        assert!(
            parse("clipboard: { forget: 86401 }").is_err(),
            "more than a day"
        );
    }

    #[test]
    fn the_compositors_new_version_waits_an_hour_for_a_quiet_moment_unless_told_otherwise() {
        assert_eq!(General::default().update.wait.get(), 3600);
        let general = parse("update: { wait: 0 }").unwrap();
        assert_eq!(general.update.wait.get(), 0, "for ever");
        assert!(
            parse("update: { wait: 604801 }").is_err(),
            "more than a week"
        );
        assert!(parse("update: { now: true }").is_err());
    }

    #[test]
    fn the_portals_are_answered_unless_turned_off() {
        assert!(General::default().portals.enabled);
        assert!(
            !parse("portals: { enabled: false }")
                .unwrap()
                .portals
                .enabled
        );
        assert!(parse("portals: { on: false }").is_err());
    }

    #[test]
    fn a_picture_of_the_screen_is_saved_unless_told_otherwise() {
        assert_eq!(General::default().screenshots.destination, Kept::File);
        let to = |yaml: &str| parse(yaml).map(|general| general.screenshots.destination);
        assert_eq!(
            to("screenshots: { destination: clipboard }").unwrap(),
            Kept::Clipboard
        );
        assert_eq!(
            to("screenshots: { destination: both }").unwrap(),
            Kept::Both
        );
        assert!(to("screenshots: { destination: printer }").is_err());
        assert!(parse("screenshots: { into: file }").is_err());

        assert!(Kept::File.saves() && !Kept::File.copies());
        assert!(!Kept::Clipboard.saves() && Kept::Clipboard.copies());
        assert!(Kept::Both.saves() && Kept::Both.copies());
        assert_eq!(Kept::named("file"), Some(Kept::File));
        assert_eq!(Kept::named("clipboard"), Some(Kept::Clipboard));
        assert_eq!(Kept::named("both"), Some(Kept::Both));
        assert_eq!(Kept::named("File"), None);
    }

    #[test]
    fn notifications_are_shown_for_five_seconds_unless_told_otherwise() {
        let notifications = General::default().notifications;
        assert!(notifications.enabled);
        assert_eq!(notifications.timeout.get(), 5);
        let yaml = "notifications: { enabled: false, timeout: 0 }";
        let notifications = parse(yaml).unwrap().notifications;
        assert!(!notifications.enabled);
        assert_eq!(notifications.timeout.get(), 0);
        assert!(parse("notifications: { timeout: 99999 }").is_err());
    }

    #[test]
    fn programs_written_for_x11_can_run_unless_that_is_turned_off() {
        assert!(General::default().xwayland.enabled);
        assert!(parse("xwayland: {}").unwrap().xwayland.enabled);
        assert!(
            !parse("xwayland: { enabled: false }")
                .unwrap()
                .xwayland
                .enabled
        );
        assert!(parse("xwayland: { display: 3 }").is_err());
        assert_eq!(
            General::default().xwayland.scaling,
            X11Scaling::Stretched,
            "the right size unless told otherwise"
        );
        let native = parse("xwayland: { scaling: native }").unwrap().xwayland;
        assert_eq!(native.scaling, X11Scaling::Native);
        assert!(native.enabled);
        assert!(parse("xwayland: { scaling: blurry }").is_err());
    }

    #[test]
    fn a_program_started_with_the_session_can_be_told_what_it_may_do() {
        use crate::Role;

        let yaml = "
autostart:
  - [swayidle]
  - { run: [waybar, -c, mine], may: [panel] }
  - { run: [swaylock] , may: [lock, overlay] }
  - { run: [foot] }
";
        let started = parse(yaml).unwrap().autostart;
        assert_eq!(started[0].may, []);
        assert_eq!(started[1].run.arguments(), ["-c", "mine"]);
        assert_eq!(started[1].may, [Role::Panel]);
        assert_eq!(started[2].may, [Role::Lock, Role::Overlay]);
        assert_eq!(started[3].may, [], "nothing unless it is said");
        for wrong in [
            "autostart: [{ run: [waybar], may: [everything] }]",
            "autostart: [{ run: [waybar], might: [panel] }]",
            "autostart: [{ may: [panel] }]",
            "autostart: [{ run: [], may: [panel] }]",
        ] {
            assert!(parse(wrong).is_err(), "{wrong}");
        }
        let all = "autostart: [{ run: [x], may: [ask, capture, clipboard, input, screens] }]";
        assert_eq!(parse(all).unwrap().autostart[0].may.len(), 5);
    }

    #[test]
    fn the_session_is_locked_with_omorfos_lock_unless_another_or_none_is_named() {
        let locker = General::default().locker.command().cloned().unwrap();
        assert_eq!(
            (locker.program(), locker.arguments()),
            ("omorfos-lock", [].as_slice())
        );
        assert_eq!(parse("locker: null").unwrap().locker.command(), None);
        assert_eq!(parse("{}").unwrap().locker, General::default().locker);
        let locker = parse("locker: [swaylock, -f]").unwrap().locker;
        let locker = locker.command().cloned().unwrap();
        assert_eq!(
            (locker.program(), locker.arguments()),
            ("swaylock", ["-f".to_owned()].as_slice())
        );
        assert!(parse("locker: []").is_err());
    }

    #[test]
    fn the_panel_is_started_unless_it_is_turned_off() {
        assert!(General::default().panel.enabled);
        assert!(parse("panel: {}").unwrap().panel.enabled);
        assert!(!parse("panel: { enabled: false }").unwrap().panel.enabled);
        assert!(parse("panel: { position: top }").is_err());
    }

    #[test]
    fn the_question_before_leaving_waits_a_minute_unless_told_otherwise() {
        assert_eq!(General::default().power.wait.get(), 60);
        assert_eq!(parse("power: { wait: 0 }").unwrap().power.wait.get(), 0);
        assert_eq!(
            parse("power: { wait: 3600 }").unwrap().power.wait.get(),
            3600
        );
        assert!(parse("power: { wait: 3601 }").is_err());
        assert!(parse("power: { wait: -1 }").is_err());
    }

    #[test]
    fn restarting_and_shutting_down_ask_first_unless_told_not_to() {
        assert!(General::default().power.ask);
        assert!(parse("power: {}").unwrap().power.ask);
        assert!(!parse("power: { ask: false }").unwrap().power.ask);
        assert!(parse("power: { confirm: false }").is_err());
    }

    #[test]
    fn programs_to_start_with_the_session_are_listed_with_their_arguments() {
        assert_eq!(General::default().autostart, []);
        let yaml = "autostart:\n  - [swayidle, -w]\n  - [waybar]\n";
        let started = parse(yaml).unwrap().autostart;
        assert_eq!(started.len(), 2);
        assert_eq!(started[0].run.program(), "swayidle");
        assert_eq!(started[0].run.arguments(), ["-w"]);
        assert_eq!(started[1].run.program(), "waybar");
        assert_eq!(started[1].may, [], "an ordinary program");
        assert!(
            parse("autostart: [[]]").is_err(),
            "a program has to be named"
        );
    }

    #[test]
    fn the_screens_stay_on_unless_a_time_is_given() {
        assert_eq!(General::default().idle, Idle::default());
        let idle = parse("idle: { screen_off: 600, lock: 300, sleep: 1800 }")
            .unwrap()
            .idle;
        assert_eq!((idle.screen_off, idle.lock, idle.sleep), (600, 300, 1800));
        assert!(parse("idle: { lock: -1 }").is_err());
        assert!(parse("idle: { screen_off: -5 }").is_err());
        assert!(parse("idle: { screen_of: 5 }").is_err());
    }

    #[test]
    fn screens_are_listed_by_name_in_the_order_they_stand() {
        assert_eq!(General::default().outputs.listed(), []);
        let yaml = "outputs:\n  - { name: DP-3, scale: 1.25 }\n  - { name: eDP-1 }\n";
        let outputs = parse(yaml).unwrap().outputs;
        let names: Vec<&str> = outputs.listed().iter().map(|o| o.name.as_str()).collect();
        assert_eq!(names, ["DP-3", "eDP-1"]);
        assert_eq!(
            outputs.named("DP-3").unwrap().scale,
            Some(OutputScale::Quarters(5))
        );
        assert_eq!(outputs.named("eDP-1").unwrap().scale, None);
        assert_eq!(outputs.named("HDMI-A-1"), None);
    }

    #[test]
    fn a_screen_cannot_be_listed_twice_or_without_a_name() {
        let twice = "outputs:\n  - { name: DP-3 }\n  - { name: eDP-1 }\n  - { name: DP-3 }\n";
        let error = parse(twice).unwrap_err();
        assert!(
            error.contains("output `DP-3` is listed more than once"),
            "{error}"
        );
        let error = parse("outputs: [{ name: '' }]").unwrap_err();
        assert!(
            error.contains("an output's name must not be empty"),
            "{error}"
        );
        assert!(
            parse("outputs: [{ scale: 2 }]").is_err(),
            "a name is needed"
        );
        assert!(parse("outputs: [{ name: DP-3, size: 2 }]").is_err());
    }

    #[test]
    fn the_scale_is_automatic_unless_a_number_is_given() {
        assert_eq!(General::default().output.scale, OutputScale::Auto);
        let scale = |yaml: &str| parse(yaml).map(|general| general.output.scale);
        assert_eq!(scale("output: { scale: auto }"), Ok(OutputScale::Auto));
        assert_eq!(scale("output: { scale: 1 }"), Ok(OutputScale::Quarters(4)));
        assert_eq!(
            scale("output: { scale: 1.5 }"),
            Ok(OutputScale::Quarters(6))
        );
        assert_eq!(
            scale("output: { scale: 2.75 }"),
            Ok(OutputScale::Quarters(11))
        );
        assert_eq!(scale("output: { scale: 4 }"), Ok(OutputScale::Quarters(16)));
    }

    #[test]
    fn a_scale_that_cannot_be_used_is_rejected_with_what_can() {
        for wrong in ["big", "0.5", "4.25", "1.1", "-2", "nan", "inf", "Auto"] {
            let error = parse(&format!("output: {{ scale: {wrong} }}")).unwrap_err();
            assert!(
                error.contains(&format!(
                    "invalid scale `{wrong}`: expected `auto` or a number from 1 to 4 in steps \
                     of 0.25"
                )),
                "{wrong}: {error}"
            );
        }
    }

    fn mode(text: &str) -> Result<ScreenMode, String> {
        ScreenMode::try_from(text.to_owned())
    }

    #[test]
    fn a_mode_is_a_size_and_perhaps_how_often_it_is_drawn() {
        let sized = mode("2560x1440").unwrap();
        assert_eq!(
            (sized.width, sized.height, sized.refresh),
            (2560, 1440, None)
        );
        let fast = mode("2560x1440@144").unwrap();
        assert_eq!(fast.refresh, Some(144));
        assert_eq!(
            (sized.to_string(), fast.to_string()),
            ("2560x1440".to_owned(), "2560x1440@144".to_owned())
        );
        for wrong in [
            "",
            "2560",
            "2560x",
            "x1440",
            "0x1440",
            "2560x0",
            "2560x1440@",
            "2560x1440@0",
            "2560x1440@fast",
            "99999x1",
        ] {
            let said = mode(wrong).unwrap_err();
            assert!(said.contains("invalid mode"), "{wrong}: {said}");
        }
        let listed = parse("{}").unwrap();
        assert_eq!(listed.outputs, Outputs::default());
    }

    fn offered(width: u16, height: u16, refresh: u32, preferred: bool) -> OfferedMode {
        OfferedMode {
            width,
            height,
            refresh,
            preferred,
        }
    }

    #[test]
    fn a_screen_is_driven_as_asked_if_it_can_be_and_as_suits_it_best_otherwise() {
        let modes = [
            offered(1920, 1080, 60, false),
            offered(2560, 1440, 60, true),
            offered(2560, 1440, 144, false),
            offered(2560, 1440, 120, false),
        ];
        // Asked nothing, as it says suits it best, or the first.
        assert_eq!(ScreenMode::choose(None, &modes), Some((1, None)));
        let plain = [offered(800, 600, 60, false), offered(640, 480, 60, false)];
        assert_eq!(ScreenMode::choose(None, &plain), Some((0, None)));
        assert_eq!(ScreenMode::choose(None, &[]), None);
        // A size, at its fastest; a size and a rate, at that.
        let sized = mode("2560x1440").unwrap();
        assert_eq!(ScreenMode::choose(Some(&sized), &modes), Some((2, None)));
        let rated = mode("2560x1440@120").unwrap();
        assert_eq!(ScreenMode::choose(Some(&rated), &modes), Some((3, None)));
        // A rate it is not offered at: the fastest at that size, and why.
        let unrated = mode("2560x1440@75").unwrap();
        let (at, told) = ScreenMode::choose(Some(&unrated), &modes).unwrap();
        assert_eq!(at, 2);
        let told = told.unwrap();
        assert!(
            told.contains("75 times a second") && told.contains("2560x1440@144"),
            "{told}"
        );
        // A size it is not offered at: as it suits it best, and why.
        let elsewhere = mode("3840x2160").unwrap();
        let (at, told) = ScreenMode::choose(Some(&elsewhere), &modes).unwrap();
        assert_eq!(at, 1);
        let told = told.unwrap();
        assert!(
            told.contains("3840x2160") && told.contains("2560x1440@60"),
            "{told}"
        );
        assert_eq!(ScreenMode::choose(Some(&elsewhere), &[]), None);
    }

    #[test]
    fn a_listed_screen_may_be_lined_up_and_moved_along_the_edge_it_shares() {
        let general = parse(
            "outputs:\n  - { name: DP-1 }\n  - { name: eDP-1, place: below, align: start, offset: -30% }\n  - { name: HDMI-A-1, align: end, offset: 120 }\n",
        )
        .unwrap();
        let listed = general.outputs.listed();
        assert_eq!(
            (listed[0].place, listed[0].align, listed[0].offset),
            (None, None, None)
        );
        assert_eq!(listed[1].place, Some(Place::Below));
        assert_eq!(listed[1].align, Some(Align::Start));
        assert_eq!(listed[1].offset, Some(Offset::Share(-30)));
        assert_eq!(listed[2].offset, Some(Offset::Units(120)));
        // A share is of the screen's own length; units are units.
        assert_eq!(Offset::Share(-30).along(1000), -300);
        assert_eq!(Offset::Units(120).along(1000), 120);
        for wrong in ["30", "101%", "-101%", "far%", "left"] {
            let yaml = format!("outputs: [{{ name: DP-1, offset: \"{wrong}\" }}]\n");
            let said = parse(&yaml).unwrap_err();
            assert!(said.contains("invalid offset"), "{wrong}: {said}");
        }
        assert!(parse("outputs: [{ name: DP-1, align: centre }]\n").is_err());
    }

    #[test]
    fn an_arrangement_is_for_just_the_screens_it_names() {
        let general = parse(
            "arrangements:\n  - [{ name: eDP-1 }]\n  - [{ name: HDMI-A-1 }, { name: eDP-1, place: below }]\n",
        )
        .unwrap();
        assert_eq!(general.arrangements.len(), 2);
        let (alone, docked) = (&general.arrangements[0], &general.arrangements[1]);
        let names = |names: &'static [&'static str]| names.iter().copied();
        assert!(alone.are(names(&["eDP-1"])));
        assert!(
            !alone.are(names(&["eDP-1", "HDMI-A-1"])),
            "not with another"
        );
        assert!(
            docked.are(names(&["eDP-1", "HDMI-A-1"])),
            "in whatever order"
        );
        assert!(!docked.are(names(&["eDP-1", "DP-1"])));
        assert!(
            !docked.are(names(&["HDMI-A-1"])),
            "nor with one of them gone"
        );
        assert_eq!(parse("{}").unwrap().arrangements, []);
    }

    #[test]
    fn the_lock_screen_offers_every_way_and_the_power_unless_told_otherwise() {
        let lock = parse("{}").unwrap().lock;
        assert!(lock.fingerprint && lock.key && lock.power);
        assert!(!parse("lock: { power: false }").unwrap().lock.power);
        let lock = parse("lock: { fingerprint: false }").unwrap().lock;
        assert!(!lock.fingerprint && lock.key);
        assert!(
            parse("lock: { password: false }").is_err(),
            "always offered"
        );
    }

    #[test]
    fn nothing_is_forgotten_as_the_session_locks_unless_it_is_named() {
        assert_eq!(parse("{}").unwrap().lock.forget, []);
        let both = parse("lock: { forget: [ssh, gpg] }").unwrap().lock.forget;
        assert_eq!(both, [Forgotten::Ssh, Forgotten::Gpg]);
        let error = parse("lock: { forget: [pgp] }").unwrap_err();
        assert!(error.contains("pgp"), "{error}");
    }

    #[test]
    fn one_listed_screen_may_come_first() {
        let one = parse("outputs:\n  - { name: DP-1 }\n  - { name: eDP-1, primary: true }\n");
        let listed = one.unwrap().outputs;
        let primary = listed.listed().iter().map(|listed| listed.primary);
        assert_eq!(primary.collect::<Vec<_>>(), [false, true]);
        let two = parse(
            "outputs:\n  - { name: DP-1, primary: true }\n  - { name: eDP-1, primary: true }\n",
        );
        let said = two.unwrap_err();
        assert!(said.contains("only one output may be `primary`"), "{said}");
    }

    #[test]
    fn a_listed_screen_may_mirror_another_and_then_stands_nowhere_of_its_own() {
        let general = parse(
            "outputs:\n  - { name: eDP-1 }\n  - { name: HDMI-A-1, mirror: eDP-1, rotate: left }\n",
        )
        .unwrap();
        let mirror = general.outputs.named("HDMI-A-1").unwrap();
        assert_eq!(mirror.mirror.as_deref(), Some("eDP-1"));
        assert_eq!(general.outputs.named("eDP-1").unwrap().mirror, None);
        // One not listed may be mirrored too.
        assert!(parse("outputs: [{ name: HDMI-A-1, mirror: eDP-1 }]").is_ok());
        let wrong = [
            ("[{ name: DP-1, mirror: DP-1 }]", "cannot mirror itself"),
            (
                "[{ name: DP-1, mirror: DP-2 }, { name: DP-2, mirror: eDP-1 }]",
                "say `mirror: eDP-1`",
            ),
            (
                "[{ name: DP-1, mirror: eDP-1, place: left }]",
                "stands nowhere",
            ),
            (
                "[{ name: DP-1, mirror: eDP-1, align: end }]",
                "stands nowhere",
            ),
            (
                "[{ name: DP-1, mirror: eDP-1, offset: 10 }]",
                "stands nowhere",
            ),
            (
                "[{ name: DP-1, mirror: eDP-1, scale: 2 }]",
                "stands nowhere",
            ),
            (
                "[{ name: DP-1, mirror: eDP-1, primary: true }]",
                "stands nowhere",
            ),
        ];
        for (outputs, said) in wrong {
            let error = parse(&format!("outputs: {outputs}")).unwrap_err();
            assert!(error.contains(said), "{outputs}: {error}");
        }
    }

    #[test]
    fn a_listed_screen_may_be_off_and_then_is_nothing_else() {
        let general =
            parse("outputs:\n  - { name: eDP-1, enabled: false, mode: 1920x1080 }\n").unwrap();
        assert!(!general.outputs.named("eDP-1").unwrap().enabled);
        let on = parse("outputs: [{ name: eDP-1 }]").unwrap();
        assert!(on.outputs.named("eDP-1").unwrap().enabled, "unless said");
        let wrong = [
            (
                "[{ name: DP-1, enabled: false, place: left }]",
                "is off, so",
            ),
            (
                "[{ name: DP-1, enabled: false, primary: true }]",
                "is off, so",
            ),
            (
                "[{ name: DP-1, enabled: false, mirror: eDP-1 }]",
                "is off, so",
            ),
            (
                "[{ name: DP-1, enabled: false }, { name: DP-2, mirror: DP-1 }]",
                "mirrors `DP-1`, which is off",
            ),
        ];
        for (outputs, said) in wrong {
            let error = parse(&format!("outputs: {outputs}")).unwrap_err();
            assert!(error.contains(said), "{outputs}: {error}");
        }
    }

    #[test]
    fn a_listed_screen_may_say_what_it_is_driven_at() {
        let general =
            parse("outputs:\n  - { name: DP-1, mode: 2560x1440@144 }\n  - { name: eDP-1 }\n")
                .unwrap();
        let listed = general.outputs.listed();
        assert_eq!(listed[0].mode, Some(mode("2560x1440@144").unwrap()));
        assert_eq!(listed[1].mode, None);
        let wrong = parse("outputs:\n  - { name: DP-1, mode: big }\n").unwrap_err();
        assert!(wrong.contains("invalid mode `big`"), "{wrong}");
    }

    fn parse(yaml: &str) -> Result<General, String> {
        serde_saphyr::from_str(yaml).map_err(|error| error.without_snippet().to_string())
    }

    #[test]
    fn defaults_are_usable_without_any_configuration() {
        let general = General::default();
        assert_eq!(general.workspaces.names(), ["1"]);
        assert_eq!(
            general.focus,
            Focus {
                model: FocusModel::Click,
                raise_on_focus: true
            }
        );
        assert_eq!(general.placement, Placement::Cascade);
        assert_eq!(general.keyboard.layout, "us");
        assert_eq!(
            general.touchpad,
            Touchpad {
                tap_to_click: true,
                natural_scroll: true,
                speed: Speed(0),
                acceleration: Acceleration::Adaptive,
            }
        );
    }

    #[test]
    fn a_mouse_and_a_touchpad_scroll_each_in_the_way_people_expect_of_it() {
        let general = General::default();
        assert!(general.touchpad.natural_scroll, "as fingers do");
        assert!(!general.mouse.natural_scroll, "as a wheel does");
        let swapped = "touchpad: { natural_scroll: false }\nmouse: { natural_scroll: true }";
        let general = parse(swapped).unwrap();
        assert!(!general.touchpad.natural_scroll);
        assert!(general.mouse.natural_scroll);
        assert!(
            general.touchpad.tap_to_click,
            "what is not said is as before"
        );
        assert!(parse("mouse: { tap_to_click: true }").is_err());
    }

    #[test]
    fn two_presses_count_as_one_within_the_time_that_is_set() {
        assert_eq!(General::default().mouse.double_click.get(), 400);
        let set = |yaml: &str| parse(yaml).map(|general| general.mouse.double_click.get());
        assert_eq!(set("mouse: { double_click: 200 }").unwrap(), 200);
        assert_eq!(set("mouse: { double_click: 2000 }").unwrap(), 2000);
        assert!(set("mouse: { double_click: 199 }").is_err());
        assert!(set("mouse: { double_click: 2001 }").is_err());
    }

    #[test]
    fn a_mouse_and_a_touchpad_each_have_a_speed_and_an_acceleration() {
        let general = General::default();
        for (speed, acceleration) in [
            (general.touchpad.speed, general.touchpad.acceleration),
            (general.mouse.speed, general.mouse.acceleration),
        ] {
            assert!(
                speed.value().abs() < f64::EPSILON,
                "what the device is made for"
            );
            assert_eq!(acceleration, Acceleration::Adaptive);
        }
        let yaml = "touchpad: { speed: 0.3 }\nmouse: { speed: -1, acceleration: flat }";
        let general = parse(yaml).unwrap();
        assert!((general.touchpad.speed.value() - 0.3).abs() < f64::EPSILON);
        assert_eq!(general.touchpad.acceleration, Acceleration::Adaptive);
        assert!((general.mouse.speed.value() + 1.0).abs() < f64::EPSILON);
        assert_eq!(general.mouse.acceleration, Acceleration::Flat);
        assert_eq!(
            parse("mouse: { speed: 1 }").unwrap().mouse.speed,
            Speed(100)
        );
    }

    #[test]
    fn a_speed_outside_what_a_device_takes_is_refused() {
        for speed in ["1.01", "-2", ".nan"] {
            let error = parse(&format!("mouse: {{ speed: {speed} }}")).unwrap_err();
            assert!(error.contains("speed"), "{error}");
        }
        let error = parse("touchpad: { speed: 3 }").unwrap_err();
        assert!(
            error.contains("invalid speed `3`: expected a number from -1 to 1"),
            "{error}"
        );
        assert!(parse("mouse: { speed: fast }").is_err());
        assert!(parse("mouse: { acceleration: quick }").is_err());
    }

    #[test]
    fn unspecified_settings_keep_their_defaults() {
        let general = parse("focus:\n  model: sloppy\n").unwrap();
        assert_eq!(
            general.focus,
            Focus {
                model: FocusModel::Sloppy,
                raise_on_focus: true
            }
        );
        assert_eq!(general.keyboard, Keyboard::default());
    }

    #[test]
    fn every_setting_can_be_overridden() {
        let yaml = "
workspaces: [web, code]
focus: { model: sloppy, raise_on_focus: false }
placement: pointer
keyboard: { layout: 'gb,pl', variant: dvorak, options: 'caps:escape', repeat_delay: 250, repeat_rate: 0 }
touchpad: { tap_to_click: false, natural_scroll: true, speed: -0.5, acceleration: flat }
";
        let general = parse(yaml).unwrap();
        assert_eq!(general.workspaces.names(), ["web", "code"]);
        assert_eq!(
            general.focus,
            Focus {
                model: FocusModel::Sloppy,
                raise_on_focus: false
            }
        );
        assert_eq!(general.placement, Placement::Pointer);
        assert_eq!(
            general.keyboard,
            Keyboard {
                layout: "gb,pl".to_owned(),
                variant: "dvorak".to_owned(),
                options: "caps:escape".to_owned(),
                repeat_delay: 250,
                repeat_rate: 0,
            }
        );
        assert_eq!(
            general.touchpad,
            Touchpad {
                tap_to_click: false,
                natural_scroll: true,
                speed: Speed(-50),
                acceleration: Acceleration::Flat,
            }
        );
    }

    #[test]
    fn super_as_ctrl_and_terminals_are_gone_with_super_handed_on() {
        for written in ["super_as_ctrl: true", "terminals: [st]"] {
            let error = parse(&format!("keyboard: {{ {written} }}")).unwrap_err();
            assert!(error.contains("unknown field"), "{written}: {error}");
        }
    }

    #[test]
    fn there_must_be_at_least_one_workspace() {
        let error = parse("workspaces: []").unwrap_err();
        assert!(
            error.contains("expected between 1 and 32 workspace names, got 0"),
            "{error}"
        );
    }

    #[test]
    fn there_cannot_be_more_workspaces_than_the_maximum() {
        let names = vec!["w"; 33].join(", ");
        let error = parse(&format!("workspaces: [{names}]")).unwrap_err();
        assert!(
            error.contains("expected between 1 and 32 workspace names, got 33"),
            "{error}"
        );
    }

    #[test]
    fn workspace_names_must_not_be_empty() {
        let error = parse("workspaces: [web, '']").unwrap_err();
        assert!(
            error.contains("workspace names must not be empty"),
            "{error}"
        );
    }

    #[test]
    fn unknown_settings_are_rejected_rather_than_ignored() {
        let error = parse("screensaver: {}").unwrap_err();
        assert!(error.contains("unknown field `screensaver`"), "{error}");
    }
}
