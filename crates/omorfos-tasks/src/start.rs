//! Which face the task manager is shown in (ADR 138): the terminal's,
//! where it is started in one; otherwise its window, where a Wayland
//! display is named; and otherwise it says it needs one or the other.

use std::io::Write;
use std::os::fd::BorrowedFd;
use std::path::PathBuf;

use omorfos_i18n::{TASKS, Words};
use rustix::termios;

use crate::{terminal, window};

/// Where the task manager is shown.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Face {
    /// In the terminal it was started in.
    Terminal,
    /// In a window, on the Wayland display whose socket is at this path,
    /// or on the connection handed over where the compositor handed one.
    Window(PathBuf),
}

/// The task manager, shown where it is started: in the terminal that
/// `input` is, and `output` is too, written to through `writer`; or, where
/// either is not a terminal or `window` asks for it, in a window on the
/// Wayland display the environment names, as `variable` looks each of its
/// variables up; its words in the language that says. Where it can be
/// shown in neither, it says so on `errors`, and why it ended where it
/// ended by a failure. The exit status of the program.
pub fn start(
    input: BorrowedFd<'_>,
    output: BorrowedFd<'_>,
    (writer, errors): (&mut dyn Write, &mut dyn Write),
    variable: &dyn Fn(&str) -> Option<String>,
    window: bool,
) -> u8 {
    let words = Words::in_environment(&TASKS, variable);
    let terminal = termios::isatty(input) && termios::isatty(output);
    let ran = match face(terminal, variable, window) {
        Ok(Face::Terminal) => {
            terminal::start(input, writer, variable, &words).map_err(|error| error.to_string())
        }
        Ok(Face::Window(display)) => {
            let ran = window::run(&display, variable, words, errors);
            ran.map_err(|failure| failure.to_string())
        }
        Err(needs) => Err(words.say(needs, &[])),
    };
    match ran {
        Ok(()) => 0,
        Err(why) => failed(errors, &why),
    }
}

/// Where the task manager is shown, started in a terminal or not, as the
/// environment `variable` looks up says, and whether a window is asked
/// for; or the message that says what it needs, where it can be shown
/// nowhere.
fn face(
    terminal: bool,
    variable: &dyn Fn(&str) -> Option<String>,
    window: bool,
) -> Result<Face, &'static str> {
    let set = |name: &str| variable(name).filter(|value| !value.is_empty());
    // A connection handed over comes first, as libwayland has it, where it
    // is one the connector takes.
    let handed = set("WAYLAND_SOCKET")
        .filter(|number| omorfos_shell::handed_over(number.as_ref()))
        .map(|_| PathBuf::new());
    // A display's name is a socket's in the runtime directory, which there
    // has to be, or, where it is a whole path, that socket's.
    let display = set("WAYLAND_DISPLAY").map(PathBuf::from);
    let runtime = set("XDG_RUNTIME_DIR").map(PathBuf::from);
    let named = display.and_then(|display| {
        if display.is_absolute() {
            Some(display)
        } else {
            runtime.map(|runtime| runtime.join(display))
        }
    });
    match (terminal && !window, handed.or(named)) {
        (true, _) => Ok(Face::Terminal),
        (false, Some(display)) => Ok(Face::Window(display)),
        (false, None) if window => Err("needs-display"),
        (false, None) => Err("needs-terminal"),
    }
}

/// Says `why` the program failed on `errors`, and the exit status it fails
/// with.
fn failed(errors: &mut dyn Write, why: &str) -> u8 {
    // If even that cannot be said, there is nobody to say it to.
    let _ = writeln!(errors, "omorfos-tasks: {why}");
    1
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What looks a variable up in `environment`.
    fn environment(environment: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let environment: Vec<(String, String)> = environment
            .iter()
            .map(|&(name, value)| (name.to_owned(), value.to_owned()))
            .collect();
        move |wanted: &str| {
            let found = environment.iter().find(|(name, _)| name == wanted);
            found.map(|(_, value)| value.clone())
        }
    }

    #[test]
    fn in_a_terminal_it_is_shown_there_unless_its_window_is_asked_for() {
        let display = environment(&[("XDG_RUNTIME_DIR", "/run/u"), ("WAYLAND_DISPLAY", "w-1")]);
        assert_eq!(face(true, &display, false), Ok(Face::Terminal));
        assert_eq!(face(true, &environment(&[]), false), Ok(Face::Terminal));
        assert_eq!(
            face(true, &display, true),
            Ok(Face::Window(PathBuf::from("/run/u/w-1")))
        );
    }

    #[test]
    fn outside_a_terminal_it_is_shown_in_a_window_on_the_display_named() {
        let named = environment(&[("XDG_RUNTIME_DIR", "/run/u"), ("WAYLAND_DISPLAY", "w-1")]);
        assert_eq!(
            face(false, &named, false),
            Ok(Face::Window(PathBuf::from("/run/u/w-1")))
        );
        // A whole path is the socket's, wherever the runtime directory is.
        let whole = environment(&[("XDG_RUNTIME_DIR", "/run/u"), ("WAYLAND_DISPLAY", "/tmp/w")]);
        assert_eq!(
            face(false, &whole, false),
            Ok(Face::Window(PathBuf::from("/tmp/w")))
        );
        // A connection handed over is what the window is shown through.
        let handed = environment(&[("WAYLAND_SOCKET", "0")]);
        assert_eq!(
            face(false, &handed, false),
            Ok(Face::Window(PathBuf::new()))
        );
    }

    #[test]
    fn a_display_named_by_a_name_alone_is_one_only_in_a_runtime_directory() {
        // Not a socket of the directory it was started in, as `w-1`
        // joined to nothing would be.
        for unset in [
            environment(&[("WAYLAND_DISPLAY", "w-1")]),
            environment(&[("XDG_RUNTIME_DIR", ""), ("WAYLAND_DISPLAY", "w-1")]),
        ] {
            assert_eq!(face(false, &unset, false), Err("needs-terminal"));
            assert_eq!(face(false, &unset, true), Err("needs-display"));
        }
        // A whole path needs none.
        let whole = environment(&[("WAYLAND_DISPLAY", "/tmp/w")]);
        assert_eq!(
            face(false, &whole, false),
            Ok(Face::Window(PathBuf::from("/tmp/w")))
        );
    }

    #[test]
    fn a_connection_handed_over_is_taken_before_the_display_named_as_libwayland_has_it() {
        let both = environment(&[
            ("XDG_RUNTIME_DIR", "/run/u"),
            ("WAYLAND_DISPLAY", "w-1"),
            ("WAYLAND_SOCKET", "0"),
        ]);
        assert_eq!(face(false, &both, false), Ok(Face::Window(PathBuf::new())));
        // Only what is handed over as the connector takes it is: any other
        // number names nothing it can take, and the display named is used.
        let other = environment(&[
            ("XDG_RUNTIME_DIR", "/run/u"),
            ("WAYLAND_DISPLAY", "w-1"),
            ("WAYLAND_SOCKET", "5"),
        ]);
        assert_eq!(
            face(false, &other, false),
            Ok(Face::Window(PathBuf::from("/run/u/w-1")))
        );
        let alone = environment(&[("WAYLAND_SOCKET", "5")]);
        assert_eq!(face(false, &alone, false), Err("needs-terminal"));
    }

    #[test]
    fn with_neither_a_terminal_nor_a_display_it_says_what_it_needs() {
        let empty = environment(&[("WAYLAND_DISPLAY", ""), ("WAYLAND_SOCKET", "")]);
        assert_eq!(face(false, &empty, false), Err("needs-terminal"));
        assert_eq!(face(false, &empty, true), Err("needs-display"));
        assert_eq!(face(true, &empty, true), Err("needs-display"));
    }
}
