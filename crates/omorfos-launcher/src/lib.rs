//! The launcher of the omorfos desktop: a box in which a program's name is
//! typed, and the programs that match to pick from; or a sum, and its
//! answer to copy.
//!
//! The launcher is a program of its own, started by the compositor when it
//! is asked for and gone once a program is picked or Escape is pressed. It
//! finds the programs there are in the desktop entries installed on the
//! system, and asks the compositor to start the one that is picked, over
//! the compositor's own socket, the same as any script could.
//!
//! [`Picker`] is all of the launcher that decides anything. [`Launcher`]
//! carries: keys in, pictures out, a request back.

mod apps;
mod blossom;
mod client;
mod kept;
mod pasting;
mod picker;
mod sources;

use std::ffi::OsString;
use std::path::Path;

pub use apps::{App, directories, installed};
pub use client::{Failure, Launcher};
pub use omorfos_icons::Icons;
use omorfos_ipc::help::About;
pub use omorfos_sums::Numbers;
pub use picker::{Key, ModeGlass, Outcome, Picker, View};

/// What it says of itself, when asked and in its manual page.
pub const ABOUT: About = About {
    name: "omorfos-launcher",
    what: "The launcher of the omorfos desktop: type a program's name to start it, or a sum \
           to copy its answer.",
    usage: " [--programs]",
    commands: &[],
    options: &[(
        "--programs",
        "Open onto every program installed, as a grid of their icons with their names, rather \
         than onto the field alone.",
    )],
    examples: &[],
    notes: "The omorfos compositor starts it when the launcher is asked for, and with --programs \
            when every program is.",
    version: env!("CARGO_PKG_VERSION"),
};

/// Runs the launcher in the session the environment describes, until a
/// program is picked or it is dismissed; showing every program as a grid,
/// if `grid`, rather than as a list.
///
/// `variable` looks a variable of the environment up. It is passed in so
/// that this can be used and tested without touching the environment. The
/// Wayland socket is `WAYLAND_DISPLAY` in `XDG_RUNTIME_DIR`; the
/// compositor's own socket and the configuration directory are found as
/// `omorfosctl` and the compositor find them, a file of it that does not
/// load as the compositor keeps it in `XDG_RUNTIME_DIR`; programs are looked for
/// where `XDG_DATA_HOME` and `XDG_DATA_DIRS` say, and named in the
/// language `LANGUAGE`, `LC_ALL`, `LC_MESSAGES` or `LANG` asks for.
///
/// # Errors
///
/// Returns why the launcher could not be shown, or could not go on.
pub fn start(variable: &dyn Fn(&str) -> Option<OsString>, grid: bool) -> Result<(), Failure> {
    let get = |name: &str| variable(name);
    let (runtime, display) = (get("XDG_RUNTIME_DIR"), get("WAYLAND_DISPLAY"));
    let (runtime, display) = (runtime.as_deref(), display.as_deref());
    let home = get("HOME");
    let wayland = runtime.zip(display);
    let wayland = wayland.map(|(directory, display)| Path::new(directory).join(display));
    let socket = get("OMORFOS_SOCKET");
    let socket = omorfos_ipc::socket_path(socket.as_deref(), runtime, display);
    let config = get("XDG_CONFIG_HOME");
    let config = omorfos_config::config_dir(config.as_deref(), home.as_deref());
    let kept = omorfos_config::kept_dir(runtime);
    let typed = omorfos_config::typed_path(runtime);
    let data = (get("XDG_DATA_HOME"), get("XDG_DATA_DIRS"));
    let (data_home, data_dirs) = (data.0.as_deref(), data.1.as_deref());
    let places = directories(data_home, home.as_deref(), data_dirs);
    let icons = Icons::directories(data_home, home.as_deref(), data_dirs);
    match wayland.zip(socket).zip(config) {
        Some(((wayland, socket), config)) => {
            let asked = omorfos_i18n::asked(&|name| get(name)?.into_string().ok());
            let locales = omorfos_entries::locales(&asked);
            let numbers = numbers(&|name| get(name)?.into_string().ok());
            let offered = (installed(&places, &locales), Icons::new(icons), numbers);
            let places = (wayland.as_path(), socket.as_path(), typed.as_deref());
            client::run(places, (&config, kept.as_deref()), offered, grid)
        }
        None => Err(
            "this is not an omorfos session: XDG_RUNTIME_DIR, WAYLAND_DISPLAY or HOME \
                     is not set"
                .into(),
        ),
    }
}

/// How numbers are written, as the locale the environment asks for them
/// has it; `get` looks a variable up.
fn numbers(get: &dyn Fn(&str) -> Option<String>) -> Numbers {
    let numeric = omorfos_i18n::locale("LC_NUMERIC", get);
    Numbers::of_locale(&numeric.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looks a variable up among `set`.
    fn among<'a>(set: &'a [(&'a str, &'a str)]) -> impl Fn(&str) -> Option<String> + 'a {
        |name| {
            let found = set.iter().find(|(key, _)| *key == name);
            found.map(|(_, value)| (*value).to_owned())
        }
    }

    #[test]
    fn numbers_are_written_as_the_numeric_locale_has_them() {
        let numeric = [("LANG", "en_GB.UTF-8"), ("LC_NUMERIC", "pl_PL.UTF-8")];
        assert_eq!(numbers(&among(&numeric)), Numbers::Comma);
        let messages = [("LANG", "en_GB.UTF-8"), ("LC_MESSAGES", "pl_PL.UTF-8")];
        assert_eq!(numbers(&among(&messages)), Numbers::Point);
        let messages = [("LC_MESSAGES", "pl_PL.UTF-8")];
        assert_eq!(numbers(&among(&messages)), Numbers::Point);
    }

    #[test]
    fn outside_a_session_the_launcher_says_so() {
        let failure = start(&|_| None, false).unwrap_err();
        let message = failure.to_string();
        assert!(message.contains("not an omorfos session"), "{message}");
    }

    #[test]
    fn a_session_that_is_not_there_cannot_be_joined() {
        let directory = tempfile::TempDir::new().unwrap();
        let path = directory.path().as_os_str().to_owned();
        let variable = move |name: &str| match name {
            "XDG_RUNTIME_DIR" | "HOME" | "XDG_DATA_HOME" => Some(path.clone()),
            "WAYLAND_DISPLAY" => Some(OsString::from("wayland-none")),
            _ => None,
        };
        let failure = start(&variable, true).unwrap_err();
        let message = failure.to_string();
        assert!(!message.contains("not an omorfos session"), "{message}");
    }
}
