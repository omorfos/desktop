//! The messages exchanged over the socket.

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};

/// The version of the protocol described by this crate.
///
/// It increases when a change would break existing clients. Additions that
/// old clients can ignore do not change it.
pub const PROTOCOL: u32 = 1;

/// The longest message either side accepts, in bytes, newline included.
pub const MAX_MESSAGE: usize = 64 * 1024;

/// What a client asks of the compositor.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Request {
    /// Ask which protocol and compositor version is running.
    Version,
    /// Ask for the current [`State`].
    State,
    /// Ask to be sent the [`State`] now and again whenever it changes. The
    /// connection is then used for nothing else.
    Subscribe,
    /// As [`Request::Subscribe`], from a program that shows the user what
    /// is in [`State::problems`], as the notifications that come with
    /// omorfos do. For as long as such a program is connected, the
    /// compositor does not show them itself.
    ShowProblems,
    /// Ask for [`Lock`]: whether the session is locked and what its locker
    /// shows covered. However many windows there are, it is a short line,
    /// where the [`State`] that says the same may not be read in one
    /// message.
    LockState,
    /// Ask to be sent [`Lock`] now and again whenever it changes, as
    /// `omorfos-session` follows it to hold sleep back until the session is
    /// locked. The connection is then used for nothing else.
    FollowLock,
    /// Re-read the configuration now.
    Reload,
    /// Perform an action, written exactly as in `keys.yaml`: a string such
    /// as `"close"`, or an object such as `{"workspace": 2}`. Actions on a
    /// window apply to the focused one.
    Perform {
        /// The action.
        action: serde_json::Value,
    },
    /// Bring a window to the user's attention: switch to its workspace,
    /// restore it if minimized, focus and raise it.
    Activate {
        /// The window's [`Window::id`].
        window: u64,
    },
    /// Ask where the windows that can be seen are, as [`Placed`]. It is
    /// answered once and is not part of the [`State`], which would
    /// otherwise be sent again each time a window moved.
    Placed,
    /// Ask how each screen's last frame was drawn, as [`Drawing`]. It is
    /// answered once and is not part of the [`State`], which would
    /// otherwise be sent again with every frame.
    Frames,
    /// Say what the programs this connection speaks for ask the session to
    /// be kept from, in place of what it said before: going `idle`, which
    /// would lock it, turn the screens off and put the machine to sleep
    /// while the user is away; or only `sleep`, which holds even while the
    /// session is locked. It holds for as long as the connection does and
    /// no longer, so that one that ends lets go.
    Hold {
        /// Kept from going idle, as a film being watched is.
        idle: bool,
        /// Kept from sleeping, as music being played is.
        sleep: bool,
    },
    /// Say what radios the machine has and which are off, in place of what
    /// was said before, for the state to tell those that show it. It is
    /// told for as long as the connection lasts, as what speaks for the
    /// radios says it.
    Radios {
        /// Each kind of radio there is.
        radios: Vec<Radio>,
    },
    /// Say that the machine is about to sleep, or has woken, as
    /// `omorfos-session` hears it from logind. About to sleep with the
    /// session locked, the compositor covers what the locker shows with
    /// black, so that what it showed is not what the screen shows on
    /// waking, and says so in [`State::veiled`] once that is on every
    /// screen. Woken, it sends each lock surface a configure, and shows
    /// each again once the locker has acknowledged that configure and
    /// committed the lock surface after it (ADR 127). From `true` until
    /// `false`, and after it until the locker has acknowledged one of
    /// those configures (for a session locked when `true` was said), an unlock
    /// by the locker leaves the session
    /// locked, and the locker named in the configuration is started again
    /// to unlock it; with none named, it unlocks.
    Sleeping {
        /// About to sleep if `true`; woken if `false`.
        sleeping: bool,
    },
    /// Put text on the clipboard, for any program to paste, as the
    /// compositor's own: it stays there after the program that asked has
    /// gone, until something else is copied. It is at most
    /// [`LONGEST_COPY`] bytes long.
    Copy {
        /// What is to be pasted.
        text: String,
    },
}

/// The most kinds of radio [`Request::Radios`] may say; more is refused.
/// The kernel knows ten.
pub const MOST_RADIOS: usize = 16;

/// The longest a kind of radio [`Request::Radios`] says may be named, in
/// bytes; longer is refused.
pub const LONGEST_RADIO_KIND: usize = 32;

/// The longest text [`Request::Copy`] puts on the clipboard, in bytes: as
/// much as a pipe takes at once, so that a program pasting it can never
/// keep the compositor waiting.
pub const LONGEST_COPY: usize = 4096;

/// A kind of radio the machine has, as the kernel knows them: all of that
/// kind together.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Radio {
    /// What kind it is, as the kernel names it: `wlan`, `bluetooth`,
    /// `wwan`, `gps`, `fm`, `nfc` or `uwb`.
    pub kind: String,
    /// Whether every radio of the kind is off.
    pub off: bool,
    /// Whether one is held off by a switch or the firmware, which no
    /// program can turn on.
    pub switched: bool,
}

impl Radio {
    /// What its kind is called to people, or `A radio` for one not known.
    #[must_use]
    pub fn called(&self) -> &'static str {
        match self.kind.as_str() {
            "wlan" => "Wi-Fi",
            "bluetooth" => "Bluetooth",
            "uwb" => "Ultra-wideband",
            "wimax" => "WiMAX",
            "wwan" => "Mobile broadband",
            "gps" => "GPS",
            "fm" => "FM radio",
            "nfc" => "NFC",
            _ => "A radio",
        }
    }
}

/// What the compositor answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Reply {
    /// The answer to [`Request::Version`].
    Version {
        /// The [`PROTOCOL`] the compositor speaks.
        protocol: u32,
        /// The compositor's own version, such as `0.3.1`.
        compositor: String,
    },
    /// The answer to [`Request::State`], and each update after
    /// [`Request::Subscribe`].
    State(State),
    /// The answer to [`Request::LockState`], and each update after
    /// [`Request::FollowLock`].
    Lock(Lock),
    /// The answer to [`Request::Placed`]: the part of each window that
    /// can be seen on each screen it is on, the window on top first.
    Placed(Vec<Placed>),
    /// The answer to [`Request::Frames`]: how each screen's last frame was
    /// drawn, the screens in the order they stand.
    Frames(Vec<Drawing>),
    /// The request was carried out.
    Done,
    /// The request could not be understood or carried out.
    Error {
        /// Why, for showing to the user.
        message: String,
    },
}

impl Reply {
    /// The state of the session, if that is what was answered.
    #[must_use]
    pub fn into_state(self) -> Option<State> {
        match self {
            Self::State(state) => Some(state),
            Self::Version { .. }
            | Self::Lock(_)
            | Self::Placed(_)
            | Self::Frames(_)
            | Self::Done
            | Self::Error { .. } => None,
        }
    }

    /// Where the windows are, if that is what was answered.
    #[must_use]
    pub fn into_placed(self) -> Option<Vec<Placed>> {
        match self {
            Self::Placed(placed) => Some(placed),
            Self::Version { .. }
            | Self::State(_)
            | Self::Lock(_)
            | Self::Frames(_)
            | Self::Done
            | Self::Error { .. } => None,
        }
    }

    /// Whether the session is locked, and what its locker shows covered,
    /// if that is what was answered: alone, or in the whole state, as a
    /// compositor too old to say it alone answers.
    #[must_use]
    pub fn into_lock(self) -> Option<Lock> {
        match self {
            Self::Lock(lock) => Some(lock),
            Self::State(state) => Some(Lock {
                locked: state.locked,
                veiled: state.veiled,
            }),
            Self::Version { .. }
            | Self::Placed(_)
            | Self::Frames(_)
            | Self::Done
            | Self::Error { .. } => None,
        }
    }
}

/// Whether the session is locked, and what its locker shows covered, as
/// [`State::locked`] and [`State::veiled`] say, as
/// [`Request::LockState`] and [`Request::FollowLock`] ask.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Lock {
    /// As [`State::locked`].
    pub locked: bool,
    /// As [`State::veiled`].
    pub veiled: bool,
}

/// Everything a panel or script might show about the session.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct State {
    /// The workspaces, in order.
    pub workspaces: Vec<Workspace>,
    /// Every window on every workspace, in a stable order.
    pub windows: Vec<Window>,
    /// What is currently wrong with the configuration or the environment.
    /// Empty when all is well.
    pub problems: Vec<String>,
    /// What the configuration advises of what it used as written, as an
    /// accent that may be hard to see: to be shown where it is looked
    /// for, as a settings page does, and not put in front of the user as
    /// `problems` are (ADR 118). Empty from a compositor too old to say.
    #[serde(default)]
    pub advice: Vec<String>,
    /// What has happened in the last few moments that the user might want
    /// to know of and need do nothing about, such as something having
    /// been started again after it stopped. Each is here for a short
    /// while and then is not.
    #[serde(default)]
    pub events: Vec<String>,
    /// The screens, in the order they stand as the configuration lists
    /// them, and then the rest. Empty from a compositor too old to say.
    #[serde(default)]
    pub screens: Vec<Screen>,
    /// Whether the session is locked: a screen locker holds it and a
    /// frame with nothing of the session in it has been shown on every
    /// screen. Until then a session that is being locked is not.
    #[serde(default)]
    pub locked: bool,
    /// Whether what the locker shows is covered on every screen, as
    /// [`Request::Sleeping`] asks before the machine sleeps: a frame with
    /// only black on it has been shown everywhere, or every screen is off.
    /// False from a compositor too old to say.
    #[serde(default)]
    pub veiled: bool,
    /// Whether the user has asked for the session to stay awake: not to
    /// lock, turn the screens off or sleep when they are away. None from a
    /// compositor too old to say.
    #[serde(default)]
    pub awake: Option<Awake>,
    /// The kinds of radio the machine has, and which are off. Empty where
    /// nothing has said, or from a compositor too old to say.
    #[serde(default)]
    pub radios: Vec<Radio>,
    /// What programs are taking of what the user shows or says: pictures
    /// of a screen or a window, or the microphone, the sound or the camera
    /// (ADR 114). Empty while nothing is, or from a compositor too old to
    /// say.
    #[serde(default)]
    pub capturing: Vec<Capturing>,
    /// How many windows are left out of [`State::windows`]. A state longer
    /// than a message may be ([`MAX_MESSAGE`]), as programs with many
    /// windows can make it, is cut short: names first, then the windows
    /// the user is least likely to be looking for, with any workspace
    /// made only for them. Zero from a compositor too old to say.
    #[serde(default)]
    pub left_out: usize,
}

/// A program taking something of what the user shows or says.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Capturing {
    /// The program, by the name of its file, or of the program it shares
    /// what it takes with, as the portal shares a screen with a browser.
    pub program: String,
    /// Its process, where it is known.
    pub pid: Option<u32>,
    /// What it takes.
    pub what: Captured,
    /// The screen, by its name, for pictures of a screen or of a window
    /// on it.
    pub screen: Option<String>,
    /// Since when, in seconds since the Unix epoch, where it is known: for
    /// pictures, which omorfos takes.
    pub since: Option<u64>,
}

/// What a program takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Captured {
    /// Pictures of a screen.
    Screen,
    /// Pictures of a window.
    Window,
    /// What the microphone hears.
    Microphone,
    /// What is played.
    Sound,
    /// What the camera sees.
    Camera,
}

/// The session being kept awake, as the user asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Awake {
    /// When it ends, in seconds since the Unix epoch; none if it lasts until
    /// it is asked to end.
    pub until: Option<u64>,
}

/// A screen, and the ways it can be driven.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Screen {
    /// Its name, such as `eDP-1`, which `config.yaml` lists it by.
    pub name: String,
    /// How far from the left of the space it begins, in units of layout.
    pub x: i32,
    /// How far from the top.
    pub y: i32,
    /// How wide it is, in units of layout.
    pub width: u32,
    /// How tall.
    pub height: u32,
    /// The mode it is driven in, as `config.yaml` writes one, such as
    /// `2560x1440@144`. Empty where the backend does not say, as inside
    /// another desktop.
    #[serde(default)]
    pub mode: String,
    /// The mode it says suits it best, written so. Empty if it says none.
    #[serde(default)]
    pub preferred: String,
    /// Every mode it can be driven in, written so, each once, the largest
    /// and fastest first.
    #[serde(default)]
    pub modes: Vec<String>,
    /// The screen whose picture it shows, if it mirrors one: it stands
    /// nowhere of its own, and where it is said to stand is where that one
    /// does. Empty for a screen that stands on its own.
    #[serde(default)]
    pub mirrors: String,
    /// Whether it is off, as the configuration says: it stands nowhere and
    /// shows nothing, and is said to stand at the corner of the space.
    #[serde(default)]
    pub off: bool,
    /// What it says it is, by which `screens` in `config.yaml` may know
    /// it; none if it says nothing, as inside another desktop.
    #[serde(default)]
    pub says: Option<Says>,
    /// The name `config.yaml` knows it by: that of a screen in `screens`
    /// that it is, or else its own. Empty from a compositor too old to say.
    #[serde(default)]
    pub known: String,
    /// How many of its pixels it draws to a unit of layout, as `config.yaml`
    /// writes a scale, such as `1.75`. Empty from a compositor too old to
    /// say.
    #[serde(default)]
    pub scale: String,
    /// How wide it is in pixels, as it is driven, and not turned: where
    /// `width` is in units of layout. Zero from a compositor too old to say.
    #[serde(default)]
    pub pixel_width: u32,
    /// How tall.
    #[serde(default)]
    pub pixel_height: u32,
}

/// What a screen says it is, as `screens` in `config.yaml` writes it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Says {
    /// Who made it, as three capital letters, such as `DEL`.
    pub maker: String,
    /// The maker's number for it.
    pub product: u16,
    /// Its name, if it says one.
    #[serde(default)]
    pub name: Option<String>,
    /// Its serial, if it says one.
    #[serde(default)]
    pub serial: Option<String>,
}

/// A workspace.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Workspace {
    /// What it is known by for as long as there is one, and never used
    /// again in a session. Its number changes as workspaces before it go;
    /// this does not. Zero from a compositor too old to say.
    #[serde(default)]
    pub id: u64,
    /// The name of the output it belongs to, such as `eDP-1`. Each output
    /// has its own workspaces, numbered alike. Empty while there is no
    /// output.
    #[serde(default)]
    pub output: String,
    /// Its number among that output's desktops, counting from 1 as key
    /// bindings and rules do. Zero for one made for a fullscreen window.
    pub number: u32,
    /// Its configured name, or its number if it was made and has none.
    pub name: String,
    /// Whether it is the one its output is showing.
    pub active: bool,
    /// Whether it is always there, as those the configuration names are.
    /// One that is not goes when it is empty and another is shown.
    #[serde(default = "kept")]
    pub kept: bool,
    /// The windows this workspace was made for, if it was made for
    /// windows: one that is fullscreen, or several that fill the screen
    /// between them, in the order of their parts. Such a workspace is not
    /// one of the desktops: its `number` is 0, no key goes to it by
    /// number, it is called what its windows are, and it goes when the
    /// last of them closes or leaves. Empty for a desktop.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub windows: Vec<u64>,
    /// Whether another window can join those it was made for, with the
    /// `join_workspace` action and its `id`.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub room: bool,
}

/// Every workspace was always there before any could be made.
const fn kept() -> bool {
    true
}

/// A window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[expect(
    clippy::struct_excessive_bools,
    reason = "the four say what the window is now, none depending on another; grouped, the \
              type every peer builds and reads would change shape"
)]
pub struct Window {
    /// An identifier that is unique for the life of the session.
    pub id: u64,
    /// The application the window belongs to.
    pub app_id: String,
    /// The window's title.
    pub title: String,
    /// The name of the output whose workspaces it is on. Empty while there
    /// is no output.
    #[serde(default)]
    pub output: String,
    /// The number of the desktop it is on, among that output's, counting
    /// from 1. Zero for a window on a workspace made for a fullscreen
    /// window.
    pub workspace: u32,
    /// The [`Workspace::id`] of the workspace it is on, which tells apart
    /// those made for windows, each numbered 0. Zero from a compositor too
    /// old to say.
    #[serde(default)]
    pub workspace_id: u64,
    /// Whether it has keyboard focus.
    pub focused: bool,
    /// Whether it is the tab its frame is showing.
    pub shown: bool,
    /// Whether its frame is minimized.
    pub minimized: bool,
    /// Whether it wants the user's attention, as its program said, and has
    /// not had focus since (ADR 37). False from a compositor that does not
    /// say.
    #[serde(default)]
    pub attention: bool,
    /// How its frame stands apart from the others. Written as fields of
    /// the window itself.
    #[serde(flatten)]
    pub standing: Standing,
    /// What it is called in the list of windows a taskbar is given
    /// (`ext-foreign-toplevel-list-v1`), for a program that speaks that
    /// as well and wants to know which of those windows this is. Empty
    /// from a compositor that does not say.
    #[serde(default)]
    pub handle: String,
}

/// How a window's frame stands apart from the others, as the user or a
/// rule asked. Each is false from a compositor that does not say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Standing {
    /// Whether it is rolled up into its titlebar.
    #[serde(default)]
    pub shaded: bool,
    /// Whether it is kept above the frames that are not.
    #[serde(default)]
    pub above: bool,
    /// Whether it is on every workspace of its output, whichever is shown.
    #[serde(default)]
    pub sticky: bool,
}

/// Where a window is on a screen: the part of its frame there, titlebar and
/// border included, in the pixels of that screen from its top left corner,
/// as a picture of the screen has them; and how much further a picture of
/// the window by itself reaches, with the shadow it casts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Placed {
    /// The window's [`Window::id`].
    pub id: u64,
    /// The window's [`Window::handle`], by which a picture of it alone
    /// can be asked for.
    pub handle: String,
    /// The name of the screen.
    pub output: String,
    /// How far from the left of the screen it begins.
    pub x: u32,
    /// How far from the top of the screen it begins.
    pub y: u32,
    /// How wide it is there.
    pub width: u32,
    /// How tall it is there.
    pub height: u32,
    /// How far beyond that part a picture of the window by itself reaches,
    /// on the left, at the top, on the right and at the bottom, in the
    /// same pixels: as far as the shadow it casts falls, and the shadow it
    /// draws round itself, and as much of it as is on no screen. Nothing,
    /// from a compositor too old to say.
    #[serde(default)]
    pub reach: [u32; 4],
}

/// How a screen's frames are drawn: how many have been, and how the last
/// one was. A frame is counted when something on the screen changed and
/// it was drawn again; one in which nothing did is not.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Drawing {
    /// The name of the screen.
    pub output: String,
    /// How many frames have been drawn on it since the compositor started.
    pub frames: u64,
    /// How long the last one took, in microseconds: the compositor's own
    /// work, until it was handed to the graphics card, which may still be
    /// drawing it after. Nothing while none has been drawn.
    pub took: u64,
    /// How many blurs the last one made, of what is behind glass.
    pub blurs: u64,
    /// How many of the last frames `middle` and `slowest` are of: at most
    /// 256. Nothing from a compositor too old to say.
    #[serde(default)]
    pub kept: u64,
    /// How long the middle of those took, in microseconds, as `took` is
    /// counted: half took no longer.
    #[serde(default)]
    pub middle: u64,
    /// How long the slowest of those took, in microseconds.
    #[serde(default)]
    pub slowest: u64,
}

/// Writes a message as one line, newline included.
#[must_use]
pub fn encode<T: Serialize>(message: &T) -> String {
    // The message types here cannot fail to serialise: they hold no maps
    // with non-string keys and no values JSON lacks.
    let mut line = serde_json::to_string(message).unwrap_or_default();
    line.push('\n');
    line
}

/// Reads a message from one line.
///
/// # Errors
///
/// Returns a description of the problem if the line is not valid JSON for
/// the expected message.
pub fn decode<T: DeserializeOwned>(line: &str) -> Result<T, String> {
    serde_json::from_str(line.trim()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn round_trip<T: Serialize + DeserializeOwned + PartialEq + std::fmt::Debug>(message: &T) {
        let line = encode(message);
        assert!(
            line.ends_with('\n') && !line.trim_end().contains('\n'),
            "one line: {line:?}"
        );
        assert_eq!(decode::<T>(&line).as_ref(), Ok(message));
    }

    #[test]
    fn requests_without_arguments_are_plain_strings() {
        assert_eq!(encode(&Request::Version), "\"version\"\n");
        assert_eq!(encode(&Request::Subscribe), "\"subscribe\"\n");
        assert_eq!(encode(&Request::ShowProblems), "\"show_problems\"\n");
        assert_eq!(encode(&Request::FollowLock), "\"follow_lock\"\n");
        assert_eq!(encode(&Request::LockState), "\"lock_state\"\n");
        assert_eq!(decode("\"state\""), Ok(Request::State));
        assert_eq!(decode("  \"reload\"\n"), Ok(Request::Reload));
    }

    #[test]
    fn requests_with_arguments_are_single_key_objects() {
        let perform = Request::Perform {
            action: json!({ "workspace": 2 }),
        };
        assert_eq!(
            encode(&perform),
            "{\"perform\":{\"action\":{\"workspace\":2}}}\n"
        );
        assert_eq!(
            decode("{\"activate\":{\"window\":7}}"),
            Ok(Request::Activate { window: 7 })
        );
    }

    #[test]
    fn each_kind_of_radio_is_called_by_its_name_to_people() {
        let called = |kind: &str| {
            let radio = Radio {
                kind: kind.to_owned(),
                off: false,
                switched: false,
            };
            radio.called()
        };
        let kinds = [
            "wlan",
            "bluetooth",
            "uwb",
            "wimax",
            "wwan",
            "gps",
            "fm",
            "nfc",
            "odd",
        ];
        let names = kinds.map(called);
        assert_eq!(names[0], "Wi-Fi");
        assert_eq!(names[8], "A radio");
        assert!(names.iter().all(|name| !name.is_empty()));
    }

    #[test]
    fn every_request_survives_a_round_trip() {
        for request in [
            Request::Version,
            Request::State,
            Request::Subscribe,
            Request::ShowProblems,
            Request::LockState,
            Request::FollowLock,
            Request::Reload,
            Request::Perform {
                action: json!("close"),
            },
            Request::Activate { window: u64::MAX },
            Request::Placed,
            Request::Frames,
            Request::Hold {
                idle: true,
                sleep: false,
            },
            Request::Radios {
                radios: vec![Radio {
                    kind: "bluetooth".to_owned(),
                    off: true,
                    switched: false,
                }],
            },
            Request::Copy {
                text: "42".to_owned(),
            },
            Request::Sleeping { sleeping: true },
        ] {
            round_trip(&request);
        }
    }

    /// What a state says is captured: a window, and the microphone.
    fn capturing() -> Vec<Capturing> {
        vec![
            Capturing {
                program: "firefox".to_owned(),
                pid: Some(4242),
                what: Captured::Window,
                screen: Some("eDP-1".to_owned()),
                since: Some(1_761_397_200),
            },
            Capturing {
                program: "zoom".to_owned(),
                pid: None,
                what: Captured::Microphone,
                screen: None,
                since: None,
            },
        ]
    }

    #[test]
    fn every_reply_survives_a_round_trip() {
        let state = State {
            workspaces: vec![Workspace {
                output: "eDP-1".to_owned(),
                number: 1,
                name: "web".to_owned(),
                active: true,
                id: 0,
                kept: true,
                windows: Vec::new(),
                room: false,
            }],
            windows: vec![Window {
                id: 3,
                app_id: "foot".to_owned(),
                title: "a \"quoted\"\ntitle".to_owned(),
                output: "eDP-1".to_owned(),
                workspace: 1,
                workspace_id: 0,
                focused: true,
                shown: true,
                minimized: false,
                attention: false,
                standing: Standing::default(),
                handle: "3f2a".to_owned(),
            }],
            problems: vec!["keys.yaml:2:3: nope".to_owned()],
            advice: vec!["config.yaml: the accent may be hard to see".to_owned()],
            events: vec!["something was started again".to_owned()],
            screens: vec![Screen {
                name: "eDP-1".to_owned(),
                x: 0,
                y: -864,
                width: 1536,
                height: 864,
                mode: "3840x2160@60".to_owned(),
                preferred: "3840x2160@60".to_owned(),
                modes: vec!["3840x2160@60".to_owned(), "3840x2160@48".to_owned()],
                mirrors: "DP-1".to_owned(),
                off: false,
                says: Some(Says {
                    maker: "BOE".to_owned(),
                    product: 0x07c8,
                    name: None,
                    serial: Some("7".to_owned()),
                }),
                known: "laptop".to_owned(),
                scale: "2.5".to_owned(),
                pixel_width: 3840,
                pixel_height: 2160,
            }],
            locked: true,
            veiled: true,
            awake: Some(Awake {
                until: Some(1_761_400_800),
            }),
            radios: vec![Radio {
                kind: "wlan".to_owned(),
                off: false,
                switched: true,
            }],
            capturing: capturing(),
            left_out: 7,
        };
        for reply in [
            Reply::Version {
                protocol: PROTOCOL,
                compositor: "0.1.0".to_owned(),
            },
            Reply::State(state),
            Reply::State(State::default()),
            Reply::Lock(Lock {
                locked: true,
                veiled: false,
            }),
            Reply::Placed(vec![Placed {
                id: 3,
                handle: "3f2a".to_owned(),
                output: "eDP-1".to_owned(),
                x: 10,
                y: 20,
                width: 640,
                height: 480,
                reach: [24, 16, 24, 32],
            }]),
            Reply::Frames(vec![Drawing {
                output: "eDP-1".to_owned(),
                frames: 1200,
                took: 850,
                blurs: 1,
                kept: 256,
                middle: 800,
                slowest: 4_200,
            }]),
            Reply::Done,
            Reply::Error {
                message: "unknown action".to_owned(),
            },
        ] {
            round_trip(&reply);
        }
    }

    #[test]
    fn a_line_that_is_not_a_message_is_reported() {
        assert!(
            decode::<Request>("not json")
                .unwrap_err()
                .contains("expected")
        );
        assert!(
            decode::<Request>("\"explode\"")
                .unwrap_err()
                .contains("unknown variant")
        );
        assert!(decode::<Request>("").is_err());
    }

    #[test]
    fn a_workspace_from_before_they_could_be_made_is_one_that_is_kept() {
        let old = r#"{"output":"eDP-1","number":2,"name":"code","active":false}"#;
        let workspace: Workspace = serde_json::from_str(old).unwrap();
        assert!(workspace.kept);
        assert_eq!(workspace.id, 0);
    }

    #[test]
    fn a_state_from_before_it_said_whether_the_session_is_locked_says_it_is_not() {
        let old = r#"{"workspaces":[],"windows":[],"problems":[]}"#;
        let state: State = serde_json::from_str(old).unwrap();
        assert!(!state.locked);
        assert!(!state.veiled, "nor covered");
    }

    #[test]
    fn how_a_window_stands_is_written_with_the_window_and_is_nothing_if_not_said() {
        let said = json!({
            "id": 7, "app_id": "notes", "title": "", "workspace": 1,
            "focused": false, "shown": true, "minimized": false, "above": true,
        });
        let window: Window = serde_json::from_value(said).unwrap();
        let above = Standing {
            above: true,
            ..Standing::default()
        };
        assert_eq!(window.standing, above);
        let written = serde_json::to_value(&window).unwrap();
        assert_eq!(written["above"], json!(true));
        assert_eq!(written["shaded"], json!(false));
        assert_eq!(written["sticky"], json!(false));
    }

    #[test]
    fn a_window_wants_attention_only_where_the_compositor_says_so() {
        let mut said = json!({
            "id": 7, "app_id": "notes", "title": "", "workspace": 1,
            "focused": false, "shown": true, "minimized": false,
        });
        let window: Window = serde_json::from_value(said.clone()).unwrap();
        assert!(!window.attention, "not said");
        said["attention"] = json!(true);
        let window: Window = serde_json::from_value(said).unwrap();
        assert!(window.attention, "said");
    }

    #[test]
    fn a_window_is_on_no_workspace_known_by_id_where_the_compositor_does_not_say() {
        let said = json!({
            "id": 7, "app_id": "notes", "title": "", "workspace": 1,
            "focused": false, "shown": true, "minimized": false,
        });
        let window: Window = serde_json::from_value(said).unwrap();
        assert_eq!(window.workspace_id, 0);
    }

    #[test]
    fn a_state_from_a_compositor_too_old_to_leave_windows_out_left_none_out() {
        let mut said = serde_json::to_value(State::default()).unwrap();
        said.as_object_mut().unwrap().remove("left_out");
        let state: State = serde_json::from_value(said).unwrap();
        assert_eq!(state.left_out, 0);
    }

    #[test]
    fn a_state_from_a_compositor_too_old_to_advise_has_no_advice() {
        let mut said = serde_json::to_value(State::default()).unwrap();
        said.as_object_mut().unwrap().remove("advice");
        let state: State = serde_json::from_value(said).unwrap();
        assert_eq!(state.advice, Vec::<String>::new());
    }

    #[test]
    fn the_state_can_be_taken_from_an_answer_that_is_one() {
        let state = State {
            problems: vec!["something".to_owned()],
            ..State::default()
        };
        assert_eq!(Reply::State(state.clone()).into_state(), Some(state));
        assert_eq!(Reply::Done.into_state(), None);
        assert_eq!(Reply::Placed(Vec::new()).into_state(), None);
    }

    #[test]
    fn a_window_placed_by_a_compositor_from_before_its_pictures_had_frames_reaches_no_further() {
        let old = r#"{"id":3,"handle":"3f2a","output":"eDP-1","x":1,"y":2,"width":3,"height":4}"#;
        let placed: Placed = serde_json::from_str(old).unwrap();
        assert_eq!(placed.reach, [0; 4]);
    }

    #[test]
    fn where_windows_are_can_be_taken_from_an_answer_that_says() {
        assert_eq!(Reply::Placed(Vec::new()).into_placed(), Some(Vec::new()));
        assert_eq!(encode(&Reply::Placed(Vec::new())), "{\"placed\":[]}\n");
        assert_eq!(encode(&Request::Placed), "\"placed\"\n");
        assert_eq!(Reply::State(State::default()).into_placed(), None);
        assert_eq!(Reply::Done.into_placed(), None);
        let version = Reply::Version {
            protocol: PROTOCOL,
            compositor: String::new(),
        };
        let error = Reply::Error {
            message: String::new(),
        };
        assert_eq!(version.into_placed(), None);
        assert_eq!(error.into_placed(), None);
        assert_eq!(Reply::Lock(Lock::default()).into_placed(), None);
    }

    #[test]
    fn whether_the_session_is_locked_is_a_short_line_taken_from_an_answer_that_says() {
        let lock = Lock {
            locked: true,
            veiled: true,
        };
        assert_eq!(
            encode(&Reply::Lock(lock)),
            "{\"lock\":{\"locked\":true,\"veiled\":true}}\n"
        );
        assert_eq!(Reply::Lock(lock).into_lock(), Some(lock));
        assert_eq!(Reply::Lock(lock).into_state(), None);
        let state = State {
            locked: true,
            veiled: true,
            ..State::default()
        };
        assert_eq!(
            Reply::State(state).into_lock(),
            Some(lock),
            "or the whole state"
        );
        assert_eq!(Reply::Done.into_lock(), None);
    }
}
