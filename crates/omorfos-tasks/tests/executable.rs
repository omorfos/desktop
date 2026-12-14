//! The `omorfos-tasks` executable itself, started without a terminal.

use std::process::{Command, Stdio};

/// The program, with nothing of the environment it is tested in but what
/// tells an instrumented build where to record coverage.
fn tasks() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_omorfos-tasks"));
    command.env_clear();
    command.envs(std::env::vars_os().filter(|(name, _)| name == "LLVM_PROFILE_FILE"));
    command
}

/// What `command` says on its errors, run without a terminal, having said
/// nothing else and failed.
#[expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]
fn failed(command: &mut Command) -> String {
    let output = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(output.stdout, b"");
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn started_with_neither_a_terminal_nor_a_display_it_says_it_needs_one_and_fails() {
    assert_eq!(
        failed(&mut tasks()),
        "omorfos-tasks: it needs a terminal, or a Wayland display to open its window on, as \
         WAYLAND_DISPLAY names one\n"
    );
    assert_eq!(
        failed(tasks().arg("--window").env("WAYLAND_DISPLAY", "")),
        "omorfos-tasks: its window needs a Wayland display, as WAYLAND_DISPLAY names one\n"
    );
}

#[test]
fn a_display_that_cannot_be_reached_is_said_to_be_so() {
    let directory = tempfile::tempdir().unwrap();
    let said = failed(
        tasks()
            .env("XDG_RUNTIME_DIR", directory.path())
            .env("WAYLAND_DISPLAY", "wayland-none"),
    );
    let socket = directory.path().join("wayland-none");
    let socket = socket.display();
    assert!(
        said.starts_with(&format!("omorfos-tasks: {socket}: ")),
        "{said}"
    );
}

#[test]
fn asked_what_it_is_omorfos_tasks_says_so_and_starts_nothing() {
    // Without a terminal, so that starting instead would fail.
    for (asked, said) in [
        ("--help", "Usage: omorfos-tasks"),
        ("-h", "Usage: omorfos-tasks"),
        ("--version", "omorfos-tasks "),
        ("-V", "omorfos-tasks "),
    ] {
        let output = tasks().arg(asked).stdin(Stdio::null()).output().unwrap();
        assert!(output.status.success(), "{asked}: {output:?}");
        let out = String::from_utf8_lossy(&output.stdout);
        assert!(out.contains(said), "{asked}: {out}");
    }
}
