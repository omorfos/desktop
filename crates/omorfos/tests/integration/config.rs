//! Configuration: what is applied at startup and when files change.

use tempfile::TempDir;

use crate::common::Session;
use crate::windows::{BACKGROUND, RED};

#[test]
fn the_defaults_have_no_problems() {
    let session = Session::new();
    assert_eq!(session.compositor().problems(), [""; 0]);
    assert_eq!(session.compositor().desktop().workspace_count(), 1);
}

#[test]
fn advice_is_kept_apart_from_problems_and_logged_once_as_it_changes() {
    // An accent that may be hard to see is used, and advised of: not a
    // problem, so put in front of nobody, but said in the state and the
    // log (ADR 118).
    let hard = "appearance: { accent: '#141c38' }\n";
    let mut session = Session::with_config(&[("config.yaml", hard)]);
    assert_eq!(session.compositor().problems(), [""; 0]);
    let advice = session.compositor().advice().to_vec();
    assert_eq!(advice.len(), 1, "{advice:?}");
    assert!(advice[0].contains("may be hard to see"), "{advice:?}");
    assert_eq!(session.compositor_mut().take_logged(), advice);
    // Read again unchanged, it is not logged again; put right, it goes.
    session.compositor_mut().reload_config();
    assert_eq!(session.compositor_mut().take_logged(), Vec::<String>::new());
    session.write_config("config.yaml", "appearance: { accent: blue }\n");
    session.compositor_mut().reload_config();
    assert_eq!(session.compositor().advice(), [""; 0]);
}

#[test]
fn the_configuration_directory_is_created_on_first_run() {
    let home = TempDir::new().unwrap();
    let directory = home.path().join("config").join("omorfos");
    let session = Session::in_directory(home, &directory);
    assert!(directory.is_dir());
    assert_eq!(session.compositor().problems(), [""; 0]);
}

#[test]
fn a_directory_that_cannot_be_used_is_reported_and_defaults_apply() {
    let home = TempDir::new().unwrap();
    std::fs::write(home.path().join("file"), "").unwrap();
    let directory = home.path().join("file").join("omorfos");
    let session = Session::in_directory(home, &directory);

    let problems = session.compositor().problems();
    assert!(
        problems
            .iter()
            .any(|p| p.contains("changes will not be picked up automatically")),
        "{problems:?}"
    );
    assert_eq!(session.compositor().desktop().workspace_count(), 1);
}

#[test]
fn settings_are_applied_at_startup() {
    let session = Session::with_config(&[("config.yaml", "workspaces: [web, code]\n")]);
    assert_eq!(session.compositor().desktop().workspace_count(), 2);
    assert_eq!(
        session.compositor().config().general.workspaces.names(),
        ["web", "code"]
    );
}

#[test]
fn rules_from_the_configuration_apply_to_new_windows() {
    let rules = "rules:\n  - match: { app_id: chat }\n    workspace: 2\n";
    let mut session = Session::with_config(&[("rules.yaml", rules)]);
    let mut client = session.connect();

    session.open(&mut client, "chat", (200, 100), RED);

    assert_eq!(session.compositor().desktop().frames().count(), 0);
    assert_eq!(session.draw().at(5, 5), BACKGROUND);
}

#[test]
fn a_mistake_in_a_file_is_reported_with_its_location() {
    let session = Session::with_config(&[("theme.css", ":root {\n  --accent: nope;\n}\n")]);
    let problems = session.compositor().problems();
    assert_eq!(problems.len(), 1);
    assert!(
        problems[0].contains("theme.css:2:13: `nope` is not a color"),
        "{problems:?}"
    );
}

#[test]
fn a_binding_for_a_key_that_does_not_exist_is_reported() {
    let bindings = "bindings:\n  - { keys: Super+Retrun, action: close }\n";
    let session = Session::with_config(&[("keys.yaml", bindings)]);
    let problems = session.compositor().problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(
        problems[0].ends_with(
            "/keys.yaml:2:13: `Super+Retrun` names a key that does not exist; \
             the binding is ignored"
        ),
        "{problems:?}"
    );
}

#[test]
fn an_invalid_keyboard_layout_is_reported() {
    let layout = "keyboard: { layout: no-such-layout }\n";
    let session = Session::with_config(&[("config.yaml", layout)]);
    let problems = session.compositor().problems();
    assert_eq!(problems.len(), 1, "{problems:?}");
    assert!(problems[0].starts_with("config.yaml: keyboard layout `no-such-layout`"));
}

#[test]
fn a_saved_change_is_applied_once_the_directory_goes_quiet() {
    let mut session = Session::new();
    assert_eq!(session.draw().at(5, 5), BACKGROUND);

    session.write_config("theme.css", "desktop { background: #ff0000; }\n");
    session.step();
    assert_eq!(
        session.draw().at(5, 5),
        BACKGROUND,
        "not reloaded while changes may still arrive"
    );

    session.eventually(|session| session.draw().at(5, 5) == RED);
}

#[test]
fn a_broken_save_keeps_the_previous_configuration_and_reports_the_problem() {
    let mut session = Session::with_config(&[("theme.css", "desktop { background: #ff0000; }\n")]);

    session.write_config("theme.css", "desktop { background: oops; }\n");
    session.eventually(|session| session.compositor().problems().len() == 1);
    assert_eq!(
        session.draw().at(5, 5),
        RED,
        "the previous colour is still in effect"
    );

    session.write_config("theme.css", "desktop { background: #ff0000; }\n");
    session.eventually(|session| session.compositor().problems().is_empty());
}

#[test]
fn a_file_gone_wrong_while_the_compositor_starts_again_is_as_it_last_loaded() {
    let runtime = TempDir::new().unwrap();
    let kept = runtime.path().join("last-good");
    let red = ("theme.css", "desktop { background: #ff0000; }\n");
    let mut first = Session::with_config(&[red]);
    first.compositor_mut().keep_config_in(Some(kept.clone()));
    drop(first);

    let mut next = Session::with_config(&[("theme.css", "desktop { background: oops; }\n")]);
    next.compositor_mut().keep_config_in(Some(kept));
    assert_eq!(next.draw().at(5, 5), RED, "the colour that last loaded");
    let problems = next.compositor().problems();
    assert!(problems[0].contains("theme.css:1:23"), "{problems:?}");

    // Nowhere to keep anything, it is as it was.
    next.compositor_mut().keep_config_in(None);
    assert_eq!(next.draw().at(5, 5), RED);
}

#[test]
fn a_window_a_rule_opens_fullscreen_is_told_so_before_it_draws() {
    use wayland_protocols::xdg::shell::client::xdg_toplevel::State;

    use crate::common::{Event, HEIGHT, WIDTH};

    let rules = "rules:\n  - match: { app_id: player }\n    fullscreen: true\n  - match: { app_id: editor }\n    maximized: true\n";
    let mut session = Session::with_config(&[("rules.yaml", rules)]);
    let mut client = session.connect();

    let player = client.toplevel("player", "");
    session.roundtrip(&mut client);
    assert_eq!(
        client.take_events(),
        [Event::Configure {
            size: (WIDTH, HEIGHT),
            states: vec![State::Fullscreen]
        }],
        "the very first configure already carries the final size"
    );
    client.fill(&player.surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    assert_eq!(session.draw().at(WIDTH - 1, HEIGHT - 1), RED);

    client.toplevel("editor", "");
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Configure {
            size: (WIDTH, HEIGHT),
            states: vec![State::Maximized]
        }),
        "{events:?}"
    );
}
