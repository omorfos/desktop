//! The IPC socket, used through the client other programs would use.

use std::assert_matches;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::time::{Duration, Instant};

use omorfos::Scale;
use omorfos_ipc::{Client, Drawing, PROTOCOL, Placed, Reply, Request, State};
use serde_json::json;

use crate::common::{HEIGHT, LayerShape, Session, WIDTH};
use crate::windows::{BLUE, RED};

#[track_caller]
fn state(session: &mut Session, peer: &mut Client) -> State {
    match session.ask(peer, &Request::State) {
        Reply::State(state) => state,
        other => unreachable!("expected the state, got {other:?}"),
    }
}

/// Reads the next update on a subscription.
#[track_caller]
fn update(session: &mut Session, peer: &mut Client) -> State {
    session.step();
    let Ok(Reply::State(state)) = peer.receive() else {
        unreachable!("expected an update")
    };
    state
}

#[test]
fn the_socket_is_private_to_its_owner_and_removed_afterwards() {
    let mut session = Session::new();
    let path = session.listen();
    let mode = std::fs::metadata(&path).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);

    let keep = session.config.path().to_owned();
    assert!(keep.join("ipc.sock").exists());
    // The directory outlives the compositor, so the check means something.
    let _directory = session.end();
    assert!(
        !path.exists(),
        "the socket file does not outlive the compositor"
    );
}

#[test]
fn a_socket_left_behind_by_an_earlier_run_is_replaced() {
    let mut session = Session::new();
    std::fs::write(session.config.path().join("ipc.sock"), "stale").unwrap();
    let path = session.listen();
    let mut peer = Client::connect(&path).unwrap();
    assert_matches!(
        session.ask(&mut peer, &Request::Version),
        Reply::Version { .. }
    );
}

#[test]
fn a_socket_that_cannot_be_created_is_an_error() {
    let mut session = Session::new();
    let nowhere = session.config.path().join("missing").join("ipc.sock");
    assert!(session.compositor_mut().listen_ipc(nowhere).is_err());
}

#[test]
fn version_reports_the_protocol_and_the_compositor() {
    let mut session = Session::new();
    let mut peer = Client::connect(&session.listen()).unwrap();
    assert_eq!(
        session.ask(&mut peer, &Request::Version),
        Reply::Version {
            protocol: PROTOCOL,
            compositor: env!("CARGO_PKG_VERSION").to_owned()
        }
    );
}

#[test]
fn state_lists_workspaces_windows_and_problems() {
    let config = "workspaces: [web, code]\n";
    let keys = "bindings:\n  - { keys: Super+Retrun, action: close }\n";
    let mut session = Session::with_config(&[("config.yaml", config), ("keys.yaml", keys)]);
    let mut client = session.connect();
    session.open(&mut client, "editor", (200, 100), RED);
    session.open(&mut client, "terminal", (200, 100), BLUE);
    let mut peer = Client::connect(&session.listen()).unwrap();

    let state = state(&mut session, &mut peer);

    let workspaces: Vec<_> = state
        .workspaces
        .iter()
        .map(|w| (w.number, w.name.as_str(), w.active))
        .collect();
    assert_eq!(workspaces, [(1, "web", true), (2, "code", false)]);
    let windows: Vec<_> = state
        .windows
        .iter()
        .map(|w| (w.app_id.as_str(), w.title.as_str(), w.workspace, w.focused))
        .collect();
    assert_eq!(
        windows,
        [
            ("editor", "editor window", 1, false),
            ("terminal", "terminal window", 1, true)
        ]
    );
    assert!(
        state
            .windows
            .iter()
            .all(|window| window.shown && !window.minimized)
    );
    assert_eq!(state.problems.len(), 1);
}

#[test]
fn an_action_is_performed_exactly_as_a_key_binding_would() {
    let mut session = Session::with_workspaces();
    let mut peer = Client::connect(&session.listen()).unwrap();

    let reply = session.ask(
        &mut peer,
        &Request::Perform {
            action: json!({ "workspace": 3 }),
        },
    );
    assert_eq!(reply, Reply::Done);
    assert_eq!(session.compositor().desktop().active_workspace(), 2);

    let reply = session.ask(
        &mut peer,
        &Request::Perform {
            action: json!("next_workspace"),
        },
    );
    assert_eq!(reply, Reply::Done);
    assert_eq!(session.compositor().desktop().active_workspace(), 3);
}

#[test]
fn how_a_window_stands_is_told_as_rules_and_actions_set_it() {
    let rules = "rules:\n  - match: { app_id: notes }\n    above: true\n    sticky: true\n";
    let mut session = Session::with_config(&[("rules.yaml", rules)]);
    let mut notes = session.connect();
    session.open_decorated(&mut notes, "notes", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let standing = |state: &State| {
        let window = state.windows.iter().find(|window| window.app_id == "notes");
        let standing = window.map(|window| window.standing);
        standing.map(|standing| (standing.shaded, standing.above, standing.sticky))
    };
    assert_eq!(
        standing(&state(&mut session, &mut peer)),
        Some((false, true, true))
    );

    // Rolled up from the keyboard, it is said to be.
    let reply = session.ask(
        &mut peer,
        &Request::Perform {
            action: json!("shade"),
        },
    );
    assert_eq!(reply, Reply::Done);
    assert_eq!(
        standing(&state(&mut session, &mut peer)),
        Some((true, true, true))
    );
}

#[test]
fn something_that_is_not_an_action_is_refused_with_the_reason() {
    let mut session = Session::new();
    let mut peer = Client::connect(&session.listen()).unwrap();
    let reply = session.ask(
        &mut peer,
        &Request::Perform {
            action: json!("explode"),
        },
    );
    let Reply::Error { message } = reply else {
        unreachable!("expected an error")
    };
    assert!(
        message.starts_with("not an action: unknown variant `explode`"),
        "{message}"
    );
}

#[test]
fn locking_with_nothing_set_to_lock_with_is_refused_and_with_a_locker_starts_it() {
    let lock = Request::Perform {
        action: json!("lock"),
    };
    // None, as `null` says, where omorfos-lock would be.
    let mut session = Session::with_config(&[("config.yaml", "locker: null\n")]);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let Reply::Error { message } = session.ask(&mut peer, &lock) else {
        unreachable!("expected an error")
    };
    assert!(
        message.starts_with("nothing is set to lock the session with"),
        "{message}"
    );

    let directory = tempfile::TempDir::new().unwrap();
    let started = directory.path().join("started");
    let config = format!("locker: [touch, '{}']\n", started.display());
    let mut session = Session::with_config(&[("config.yaml", &config)]);
    let mut peer = Client::connect(&session.listen()).unwrap();
    assert_eq!(session.ask(&mut peer, &lock), Reply::Done);
    session.eventually(|_| started.exists());
}

#[test]
fn a_window_can_be_activated_by_its_identifier() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "first", (200, 100), RED);
    session.open(&mut client, "second", (200, 100), BLUE);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let first = state(&mut session, &mut peer).windows[0].id;

    assert_eq!(
        session.ask(&mut peer, &Request::Activate { window: first }),
        Reply::Done
    );
    assert!(state(&mut session, &mut peer).windows[0].focused);
}

/// What a program pasting gets, once it has asked: nothing, if nothing is
/// on offer.
fn pasted(session: &mut Session, client: &mut crate::common::Client) -> String {
    let pipe = client.paste();
    session.roundtrip(client);
    pipe.map_or_default(crate::common::read_text)
}

#[test]
fn text_can_be_put_on_the_clipboard_for_a_window_to_paste() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let copy = |text: &str| Request::Copy {
        text: text.to_owned(),
    };

    assert_eq!(session.ask(&mut peer, &copy("42")), Reply::Done);
    session.roundtrip(&mut client);
    assert_eq!(pasted(&mut session, &mut client), "42");

    // Only so much: what a pipe takes at once, which a program pasting
    // cannot then keep the compositor waiting on.
    let long = "x".repeat(omorfos_ipc::LONGEST_COPY + 1);
    let Reply::Error { message } = session.ask(&mut peer, &copy(&long)) else {
        unreachable!("too long to copy")
    };
    assert!(message.contains("too long"), "{message}");
    session.roundtrip(&mut client);
    assert_eq!(pasted(&mut session, &mut client), "42", "as it was");
    let longest = "y".repeat(omorfos_ipc::LONGEST_COPY);
    assert_eq!(session.ask(&mut peer, &copy(&longest)), Reply::Done);
    session.roundtrip(&mut client);
    assert_eq!(pasted(&mut session, &mut client), longest);
    drop(window);
}

#[test]
fn activating_a_window_that_does_not_exist_is_refused() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "only", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();

    assert_eq!(
        session.ask(&mut peer, &Request::Activate { window: 99_999 }),
        Reply::Error {
            message: "there is no window 99999".to_owned()
        }
    );
    assert!(state(&mut session, &mut peer).windows[0].focused);
}

#[test]
fn an_action_naming_a_workspace_that_does_not_exist_is_refused() {
    let mut session = Session::with_workspaces();
    let mut client = session.connect();
    session.open(&mut client, "only", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();

    for action in [json!({ "workspace": 6 }), json!({ "move_to_workspace": 6 })] {
        assert_eq!(
            session.ask(&mut peer, &Request::Perform { action }),
            Reply::Error {
                message: "there is no workspace 6".to_owned()
            }
        );
    }
    let state = state(&mut session, &mut peer);
    assert!(state.workspaces[0].active);
    assert_eq!(state.windows[0].workspace, 1);

    // The last workspace does exist.
    let action = json!({ "move_to_workspace": 4 });
    assert_eq!(
        session.ask(&mut peer, &Request::Perform { action }),
        Reply::Done
    );
}

#[test]
fn reload_applies_the_configuration_on_disk() {
    let mut session = Session::new();
    let mut peer = Client::connect(&session.listen()).unwrap();
    session.write_config("config.yaml", "workspaces: [only]\n");

    assert_eq!(session.ask(&mut peer, &Request::Reload), Reply::Done);

    assert_eq!(state(&mut session, &mut peer).workspaces.len(), 1);
}

#[test]
fn a_subscriber_is_sent_the_state_now_and_whenever_it_changes() {
    let mut session = Session::new();
    let mut peer = Client::connect(&session.listen()).unwrap();

    let Reply::State(initial) = session.ask(&mut peer, &Request::Subscribe) else {
        unreachable!("expected the state")
    };
    assert_eq!(initial.windows, []);

    // Nothing changes for a while: nothing is sent.
    session.step();
    session.step();

    let mut client = session.connect();
    session.open(&mut client, "foot", (200, 100), RED);
    let first = update(&mut session, &mut peer);
    assert_eq!(
        first.windows.len(),
        1,
        "the first thing sent after the quiet spell is the change"
    );

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Workspace(
            omorfos_config::WorkspaceNumber::clamped(2),
        ));
    let moved = update(&mut session, &mut peer);
    assert!(moved.workspaces[1].active);
}

/// What a subscriber is told by the turn after, if anything.
fn told(session: &mut Session, peer: &mut Client) -> Option<State> {
    session.step();
    match peer.try_receive() {
        Ok(Some(Reply::State(state))) => Some(state),
        other => {
            assert_matches!(other, Ok(None));
            None
        }
    }
}

#[test]
fn a_name_is_with_its_workspace_as_the_configuration_changes() {
    let mut session = Session::new();
    session.write_config("config.yaml", "workspaces: ['1', code, chat]\n");
    session.compositor_mut().reload_config();
    let socket = session.listen();
    let mut peer = Client::connect(&socket).unwrap();
    let mut client = session.connect();
    let second = Request::Perform {
        action: json!({ "workspace": 2 }),
    };
    assert_eq!(session.ask(&mut peer, &second), Reply::Done);
    session.open(&mut client, "editor", (200, 100), RED);
    let names = |state: &State| -> Vec<String> {
        let names = state
            .workspaces
            .iter()
            .map(|workspace| workspace.name.clone());
        names.collect()
    };
    // A name that is its own number is called by its place.
    assert_eq!(
        names(&state(&mut session, &mut peer)),
        ["1", "code", "chat"]
    );

    // Taken away, its workspace keeps its window, where it is, and is
    // called by its number; the one after keeps its name.
    session.write_config("config.yaml", "workspaces: ['1', chat]\n");
    session.compositor_mut().reload_config();
    let now = state(&mut session, &mut peer);
    assert_eq!(names(&now), ["1", "2", "chat"]);
    let kept: Vec<bool> = now
        .workspaces
        .iter()
        .map(|workspace| workspace.kept)
        .collect();
    assert_eq!(kept, [true, false, true]);
}

#[test]
fn a_subscriber_is_told_of_a_change_to_anything_the_state_is_made_of() {
    let mut session = Session::new();
    session.write_config("config.yaml", "workspaces: [web, code]\n");
    let socket = session.listen();
    let mut peer = Client::connect(&socket).unwrap();
    assert_eq!(session.ask(&mut peer, &Request::Reload), Reply::Done);
    let Reply::State(_) = session.ask(&mut peer, &Request::Subscribe) else {
        unreachable!("expected the state")
    };
    peer.set_nonblocking(true).unwrap();
    assert_eq!(told(&mut session, &mut peer), None, "nothing changed");

    // What is configured, though the desktop is as it was.
    session.write_config("config.yaml", "workspaces: [mail, chat]\n");
    session.compositor_mut().reload_config();
    let state = told(&mut session, &mut peer).expect("the names");
    assert_eq!(state.workspaces[0].name, "mail");

    // The ways a screen can be driven.
    let mode = omorfos_config::OfferedMode {
        width: 640,
        height: 480,
        refresh: 60,
        preferred: true,
    };
    let output = session.output();
    session.compositor_mut().offer_modes(&output, &[mode], mode);
    let state = told(&mut session, &mut peer).expect("the modes");
    assert_eq!(state.screens[0].modes, ["640x480@60"]);

    // The lock, which a locker covering the one screen confirms.
    let _lock = crate::lock::lock(&mut session);
    let last = std::iter::from_fn(|| told(&mut session, &mut peer)).last();
    assert!(last.expect("the lock").locked, "the last told is locked");

    // Where the screens stand.
    session.add_output((320, 240));
    let state = told(&mut session, &mut peer).expect("the second screen");
    assert_eq!(state.screens.len(), 2);

    // What is wrong.
    let command = omorfos_config::Command::new("/nonexistent/omorfos-test-program", [""; 0]);
    let spawn = omorfos_config::Action::Spawn(command.unwrap().into());
    session.compositor_mut().perform(&spawn);
    let state = told(&mut session, &mut peer).expect("the problem");
    assert_eq!(state.problems.len(), 1);

    // What has happened.
    let said = session.try_frosting(Ok(crate::glass::Wider)).err().unwrap();
    let state = told(&mut session, &mut peer).expect("the event");
    assert_eq!(state.events, [said]);

    // Staying awake.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::StayAwake);
    let state = told(&mut session, &mut peer).expect("staying awake");
    assert!(state.awake.is_some());

    // The radios, as another peer says.
    let mut radios = Client::connect(&socket).unwrap();
    let said = vec![omorfos_ipc::Radio {
        kind: "wifi".to_owned(),
        off: false,
        switched: false,
    }];
    let asked = Request::Radios {
        radios: said.clone(),
    };
    radios.send(&asked).unwrap();
    session.step();
    let state = told(&mut session, &mut peer).expect("the radios");
    assert_eq!(state.radios, said);
}

#[test]
fn whether_the_session_is_locked_is_told_however_long_its_windows_make_the_state() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut client = session.connect();
    // Windows enough, of titles as long as any is kept, that the state
    // is longer than a message may be, as an ordinary program can make it.
    let title = "t".repeat(1024);
    let windows: Vec<_> = (0..70).map(|_| client.toplevel("app", &title)).collect();
    session.roundtrip(&mut client);
    for window in &windows {
        client.fill(&window.surface, (50, 50), RED);
    }
    session.roundtrip(&mut client);
    // The state, cut to fit, is read whole: titles cut short, and every
    // window there.
    let mut whole = Client::connect(&socket).unwrap();
    let read = state(&mut session, &mut whole);
    assert_eq!(read.windows.len(), 70);
    assert_eq!(read.left_out, 0);
    assert!(
        read.windows
            .iter()
            .all(|window| window.title == "t".repeat(128))
    );
    // And as it is followed, by what shows the problems as well.
    let mut problems = Client::connect(&socket).unwrap();
    let first = session.ask(&mut problems, &Request::ShowProblems);
    assert_eq!(first.into_state().map(|read| read.windows.len()), Some(70));
    problems.set_nonblocking(true).unwrap();
    let command = omorfos_config::Command::new("/nonexistent/omorfos-test-program", [""; 0]);
    let spawn = omorfos_config::Action::Spawn(command.unwrap().into());
    session.compositor_mut().perform(&spawn);
    let shown = told(&mut session, &mut problems).expect("the problem");
    assert_eq!(shown.problems.len(), 1);

    // What follows the lock is told it, now and as it changes.
    let mut follower = Client::connect(&socket).unwrap();
    let unlocked = omorfos_ipc::Lock::default();
    let told = session.ask(&mut follower, &Request::FollowLock);
    assert_eq!(told, Reply::Lock(unlocked));
    follower.set_nonblocking(true).unwrap();
    let _lock = crate::lock::lock(&mut session);
    let mut last = None;
    for _ in 0..10 {
        session.step();
        while let Ok(Some(reply)) = follower.try_receive() {
            last = Some(reply);
        }
    }
    let locked = omorfos_ipc::Lock {
        locked: true,
        veiled: false,
    };
    assert_eq!(last, Some(Reply::Lock(locked)));
    // And what asks it once.
    let mut once = Client::connect(&socket).unwrap();
    let asked = session.ask(&mut once, &Request::LockState);
    assert_eq!(asked, Reply::Lock(locked));
}

/// What `peer` is answered to what it asked in one go, the state last.
fn answered(session: &mut Session, peer: &mut Client) -> State {
    session.step();
    session.step();
    loop {
        match peer.receive() {
            Ok(Reply::State(state)) => break state,
            reply => assert_matches!(reply, Ok(Reply::Done)),
        }
    }
}

#[test]
fn a_program_that_cannot_be_started_is_a_problem_once_cut_short_and_never_in_place_of_the_configurations()
 {
    let keys = "bindings:\n  - { keys: Super+Retrun, action: close }\n";
    let mut session = Session::with_config(&[("keys.yaml", keys)]);
    let socket = session.listen();
    let mut peer = Client::connect(&socket).unwrap();
    let configured = state(&mut session, &mut peer).problems;
    assert_eq!(configured.len(), 1, "{configured:?}");
    let spawn = |program: &str| Request::Perform {
        action: json!({ "spawn": [program] }),
    };

    // Asked for again and again, by a name longer than any file's may be,
    // and the state asked for in the same turn.
    let long = format!("/nonexistent/{}", "p".repeat(3000));
    for _ in 0..3 {
        peer.send(&spawn(&long)).unwrap();
    }
    peer.send(&Request::State).unwrap();
    let problems = answered(&mut session, &mut peer).problems;
    assert_eq!(problems.len(), 2, "{problems:?}");
    assert_eq!(problems[0], configured[0]);
    let length = omorfos_ipc::encode(&problems[1]).len() - 1;
    assert!((500..=512).contains(&length), "{length}");

    // More than are kept, each another: the newest are kept, and what the
    // configuration says stays.
    for at in 0..40 {
        peer.send(&spawn(&format!("/nonexistent/{at}"))).unwrap();
    }
    peer.send(&Request::State).unwrap();
    let problems = answered(&mut session, &mut peer).problems;
    assert_eq!(problems.len(), 1 + 32, "{problems:?}");
    assert_eq!(problems[0], configured[0]);
    let said = |at: usize| {
        let program = format!("/nonexistent/{at}`");
        problems.iter().any(|problem| problem.contains(&program))
    };
    assert!(said(8) && said(39), "{problems:?}");
    assert!(!said(7), "{problems:?}");
}

#[test]
fn what_follows_the_lock_is_told_only_as_it_changes() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut follower = Client::connect(&socket).unwrap();
    let told = session.ask(&mut follower, &Request::FollowLock);
    assert_eq!(told, Reply::Lock(omorfos_ipc::Lock::default()));
    follower.set_nonblocking(true).unwrap();
    // A window opened changes the state, and not the lock.
    let mut client = session.connect();
    session.open(&mut client, "foot", (200, 100), RED);
    session.step();
    assert_matches!(follower.try_receive(), Ok(None), "nothing said");
    // Asked to subscribe on the same connection, it is told the lock
    // again, and not the state, which it may not be able to read.
    follower.send(&Request::Subscribe).unwrap();
    session.step();
    session.step();
    let again = follower.try_receive();
    let unlocked = Reply::Lock(omorfos_ipc::Lock::default());
    assert_matches!(again, Ok(Some(reply)) if reply == unlocked, "nor the state");
}

#[test]
fn a_line_that_is_not_a_request_gets_an_error_and_the_connection_survives() {
    let mut session = Session::new();
    let path = session.listen();
    let mut raw = UnixStream::connect(&path).unwrap();
    raw.write_all(b"{\"nonsense\": true}\n\xff\xfe not text\n\"version\"\n")
        .unwrap();
    session.step();
    session.step();

    let mut peer = Client::from_stream(raw);
    assert!(
        matches!(peer.receive().unwrap(), Reply::Error { .. }),
        "unknown request"
    );
    assert!(
        matches!(peer.receive().unwrap(), Reply::Error { .. }),
        "not UTF-8"
    );
    assert!(
        matches!(peer.receive().unwrap(), Reply::Version { .. }),
        "still served"
    );
}

/// Waits until the compositor has closed its end of `stream`.
fn closed(session: &mut Session, stream: &mut UnixStream) -> bool {
    let _ = stream.set_nonblocking(true);
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut sink = [0; 4096];
    while Instant::now() < deadline {
        session.step();
        match stream.read(&mut sink) {
            Ok(0) => return true,
            Ok(_) => {}
            Err(_) => std::thread::sleep(Duration::from_millis(1)),
        }
    }
    false
}

#[test]
fn a_line_as_long_as_a_message_may_be_is_still_read() {
    let mut session = Session::new();
    let path = session.listen();
    let mut raw = UnixStream::connect(&path).unwrap();
    // Blank, so that the error it earns is short enough to read back.
    let mut longest = vec![b' '; omorfos_ipc::MAX_MESSAGE - 1];
    longest.extend_from_slice(b"\n\"version\"\n");
    raw.write_all(&longest).unwrap();
    session.step();
    session.step();

    let mut peer = Client::from_stream(raw);
    assert_matches!(peer.receive().unwrap(), Reply::Error { .. });
    assert_matches!(peer.receive().unwrap(), Reply::Version { .. });
}

#[test]
fn a_finished_line_longer_than_any_message_ends_the_connection_unanswered() {
    let mut session = Session::new();
    let path = session.listen();
    let mut raw = UnixStream::connect(&path).unwrap();
    // One byte too many, sent whole, with a request behind it.
    let mut oversized = vec![b' '; omorfos_ipc::MAX_MESSAGE];
    oversized.extend_from_slice(b"\n\"version\"\n");
    raw.write_all(&oversized).unwrap();

    raw.set_nonblocking(true).unwrap();
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut answer = [0; 64];
    let ended = loop {
        session.step();
        match raw.read(&mut answer) {
            Ok(length) => break length,
            Err(_) => assert!(Instant::now() < deadline, "still connected"),
        }
    };
    assert_eq!(ended, 0, "nothing is sent before the connection closes");
}

#[test]
fn a_line_longer_than_any_message_ends_the_connection() {
    let mut session = Session::new();
    let path = session.listen();
    let mut raw = UnixStream::connect(&path).unwrap();
    raw.set_nonblocking(true).unwrap();
    // No newline, ever. Writing stops when the socket's buffer is full.
    let _ = raw.write(&vec![b'x'; omorfos_ipc::MAX_MESSAGE + 4096]);
    assert!(closed(&mut session, &mut raw));
}

#[test]
fn a_peer_that_never_reads_is_dropped_instead_of_being_buffered_forever() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (200, 100), RED);
    window.role.set_title("t".repeat(3000));
    session.roundtrip(&mut client);
    let path = session.listen();
    let mut raw = UnixStream::connect(&path).unwrap();
    raw.set_nonblocking(true).unwrap();

    // Ask for the state, about 3 KiB each time, thousands of times, and
    // read none of the answers.
    let deadline = Instant::now() + Duration::from_secs(20);
    let mut refused = false;
    while !refused && Instant::now() < deadline {
        for _ in 0..200 {
            refused |= matches!(raw.write(b"\"state\"\n"), Err(error) if error.kind() != std::io::ErrorKind::WouldBlock);
        }
        session.step();
    }
    assert!(refused, "the compositor closed the connection");
}

#[test]
fn a_peer_that_stops_listening_is_dropped() {
    let mut session = Session::new();
    let path = session.listen();
    let mut raw = UnixStream::connect(&path).unwrap();
    raw.shutdown(std::net::Shutdown::Read).unwrap();
    raw.write_all(b"\"version\"\n").unwrap();
    session.step();
    session.step();

    // The answer could not be written, so the compositor hung up; writing
    // to it now fails.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut failed = false;
    while !failed && Instant::now() < deadline {
        session.step();
        failed = raw.write_all(b"\"version\"\n").is_err();
    }
    assert!(failed);
}

#[test]
fn a_peer_that_disconnects_is_forgotten_and_others_carry_on() {
    let mut session = Session::new();
    let path = session.listen();
    let mut leaving = Client::connect(&path).unwrap();
    let mut staying = Client::connect(&path).unwrap();
    assert_matches!(
        session.ask(&mut leaving, &Request::Subscribe),
        Reply::State(_)
    );
    drop(leaving);
    session.step();
    assert_eq!(
        session.ask(&mut staying, &Request::Version),
        session.ask(&mut staying, &Request::Version)
    );
}

#[test]
fn connections_beyond_the_limit_are_turned_away() {
    let mut session = Session::new();
    let path = session.listen();
    let mut peers: Vec<UnixStream> = (0..33)
        .map(|_| UnixStream::connect(&path).unwrap())
        .collect();
    session.step();

    let mut last = peers.pop().unwrap();
    assert!(
        closed(&mut session, &mut last),
        "the thirty-third is refused"
    );
    let mut first = Client::from_stream(peers.remove(0));
    assert_matches!(
        session.ask(&mut first, &Request::Version),
        Reply::Version { .. }
    );
}

#[test]
fn what_every_peer_asks_in_a_turn_is_not_all_held_at_once() {
    let mut session = Session::new();
    let path = session.listen();
    let mut peers: Vec<UnixStream> = (0..32)
        .map(|_| UnixStream::connect(&path).unwrap())
        .collect();
    session.step();
    // An action as long as a message may be, of the smallest values, which
    // read take up far more than they were written in.
    // Each zero is written in two bytes, with the comma after it.
    let zeros = (omorfos_ipc::MAX_MESSAGE - 64) / 2;
    let action = serde_json::Value::Array(vec![json!(0); zeros]);
    let line = omorfos_ipc::encode(&Request::Perform { action });
    assert!(line.len() <= omorfos_ipc::MAX_MESSAGE, "a message still");
    for peer in &mut peers {
        peer.write_all(line.as_bytes()).unwrap();
    }

    let made = allocation_counter::measure(|| session.step());
    let most = 8 * 1024 * 1024;
    assert!(
        made.bytes_max < most,
        "the turn held {} bytes at once, more than {most}",
        made.bytes_max
    );
    // And every peer was answered all the same.
    for peer in peers {
        let mut peer = Client::from_stream(peer);
        assert_matches!(peer.receive().unwrap(), Reply::Error { .. });
    }
}

#[test]
fn programs_started_by_the_compositor_are_told_where_the_socket_is() {
    let mut session = Session::new();
    let path = session.listen();
    let marker = session.config.path().join("spawned");
    let script = format!("printf %s \"$OMORFOS_SOCKET\" > '{}'", marker.display());
    let command = omorfos_config::Command::new("sh", ["-c", script.as_str()]).unwrap();

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Spawn(command.into()));

    let deadline = Instant::now() + Duration::from_secs(10);
    while std::fs::read_to_string(&marker)
        .unwrap_or_default()
        .is_empty()
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        path.display().to_string()
    );
}

#[test]
fn programs_started_by_a_request_on_the_socket_are_told_where_it_is_too() {
    let mut session = Session::new();
    let path = session.listen();
    let mut peer = Client::connect(&path).unwrap();
    let marker = session.config.path().join("spawned");
    let script = format!("printf %s \"$OMORFOS_SOCKET\" > '{}'", marker.display());

    // As the launcher starts what is picked, and omorfosctl what it is told.
    let action = json!({ "spawn": ["sh", "-c", script] });
    let reply = session.ask(&mut peer, &Request::Perform { action });
    assert_eq!(reply, Reply::Done);

    let deadline = Instant::now() + Duration::from_secs(10);
    while std::fs::read_to_string(&marker)
        .unwrap_or_default()
        .is_empty()
        && Instant::now() < deadline
    {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(
        std::fs::read_to_string(&marker).unwrap(),
        path.display().to_string()
    );
}

#[test]
fn the_state_says_which_workspaces_were_made_and_knows_each_by_what_does_not_change() {
    let mut session = Session::with_config(&[("config.yaml", "workspaces: [web]\n")]);
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();

    // One past the last is made for whoever asks, a peer as much as a key.
    let action = json!({ "workspace": 2 });
    assert_eq!(
        session.ask(&mut peer, &Request::Perform { action }),
        Reply::Done
    );
    let action = json!({ "workspace": 4 });
    assert_eq!(
        session.ask(&mut peer, &Request::Perform { action }),
        Reply::Error {
            message: "there is no workspace 4".to_owned()
        }
    );

    let state = state(&mut session, &mut peer);
    let told: Vec<(&str, u32, bool, bool)> = state
        .workspaces
        .iter()
        .map(|workspace| {
            (
                workspace.name.as_str(),
                workspace.number,
                workspace.kept,
                workspace.active,
            )
        })
        .collect();
    assert_eq!(told, [("web", 1, true, false), ("2", 2, false, true)]);
    assert_ne!(state.workspaces[0].id, state.workspaces[1].id);
    assert_ne!(state.workspaces[1].id, 0);
}

#[test]
fn the_state_says_which_workspace_was_made_for_a_fullscreen_window() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "player", (200, 100), RED);
    session.open(&mut client, "chat", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let action = json!("fullscreen");
    assert_eq!(
        session.ask(&mut peer, &Request::Perform { action }),
        Reply::Done
    );

    let state = state(&mut session, &mut peer);
    let chat = state.windows.iter().find(|window| window.app_id == "chat");
    let chat = chat.unwrap();
    let told: Vec<(u32, &str, bool, &[u64])> = state
        .workspaces
        .iter()
        .map(|workspace| {
            (
                workspace.number,
                workspace.name.as_str(),
                workspace.active,
                workspace.windows.as_slice(),
            )
        })
        .collect();
    // It has no number, is called what its window is, and is being shown.
    assert_eq!(
        told,
        [
            (1, "1", false, [].as_slice()),
            (0, "chat window", true, [chat.id].as_slice())
        ]
    );
    assert_eq!(chat.workspace, 0);
    let player = state
        .windows
        .iter()
        .find(|window| window.app_id == "player");
    assert_eq!(player.unwrap().workspace, 1);
}

#[test]
fn a_workspace_two_windows_share_is_called_what_they_both_are() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "editor", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let action = json!({ "tile": "right" });
    assert_eq!(
        session.ask(&mut peer, &Request::Perform { action }),
        Reply::Done
    );
    session.open(&mut client, "browser", (200, 100), RED);

    let state = state(&mut session, &mut peer);
    let shared = &state.workspaces[1];
    assert_eq!(shared.name, "browser window | editor window");
    assert_eq!(shared.windows.len(), 2);
    assert_eq!(shared.number, 0);
}

#[test]
fn a_window_joins_a_workspace_that_has_room_for_it_by_what_it_is_known_by() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "editor", (200, 100), RED);
    session.open(&mut client, "player", (200, 100), RED);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let perform = |session: &mut Session, peer: &mut Client, action: serde_json::Value| {
        session.ask(peer, &Request::Perform { action })
    };
    assert_eq!(
        perform(&mut session, &mut peer, json!("fullscreen")),
        Reply::Done
    );
    let made = state(&mut session, &mut peer).workspaces[1].clone();
    assert!(made.room, "one window can give up half");
    assert!(!state(&mut session, &mut peer).workspaces[0].room);

    // The editor, which has focus once its desktop is shown, goes beside
    // the player.
    assert_eq!(
        perform(&mut session, &mut peer, json!({ "workspace": 1 })),
        Reply::Done
    );
    let join = json!({ "join_workspace": made.id });
    assert_eq!(perform(&mut session, &mut peer, join.clone()), Reply::Done);
    let now = state(&mut session, &mut peer).workspaces[1].clone();
    assert_eq!(now.windows.len(), 2);
    assert!(now.active && !now.room);

    // A workspace that is full, or is not one, is not joined.
    for action in [join, json!({ "join_workspace": 999_999 })] {
        let reply = perform(&mut session, &mut peer, action);
        assert!(
            matches!(&reply, Reply::Error { message } if message.contains("has room")),
            "{reply:?}"
        );
    }
}

/// Where the windows that can be seen are, as the compositor answers.
#[track_caller]
fn placed(session: &mut Session, peer: &mut Client) -> Vec<Placed> {
    match session.ask(peer, &Request::Placed) {
        Reply::Placed(placed) => placed,
        other => unreachable!("expected where windows are, got {other:?}"),
    }
}

#[test]
fn where_the_windows_that_can_be_seen_are_is_told_the_one_on_top_first() {
    let mut session = Session::new();
    // A screen with nothing on it has nothing told of it.
    session.add_output((WIDTH, HEIGHT));
    let mut client = session.connect();
    session.open(&mut client, "editor", (200, 100), RED);
    session.open(&mut client, "terminal", (120, 80), BLUE);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let state = state(&mut session, &mut peer);
    let placed = placed(&mut session, &mut peer);

    let id = |app: &str| {
        let window = state.windows.iter().find(|window| window.app_id == app);
        window
            .map(|window| (window.id, window.handle.clone()))
            .unwrap()
    };
    let told: Vec<_> = placed
        .iter()
        .map(|place| ((place.id, place.handle.clone()), place.output.as_str()))
        .collect();
    assert_eq!(told, [(id("terminal"), "test-0"), (id("editor"), "test-0")]);
    let sizes: Vec<_> = placed
        .iter()
        .map(|place| (place.width, place.height))
        .collect();
    assert_eq!(sizes, [(120, 80), (200, 100)]);
    // Where it is said to be is where it is drawn.
    let picture = session.draw();
    let top = &placed[0];
    let corner = |along: u32| i32::try_from(along).unwrap();
    let (x, y) = (corner(top.x), corner(top.y));
    let (right, bottom) = (
        corner(top.x + top.width) - 1,
        corner(top.y + top.height) - 1,
    );
    for (x, y) in [(x, y), (right, bottom)] {
        assert_eq!(picture.at(x, y), BLUE, "inside, at {x}, {y}");
    }
    assert_ne!(picture.at(right + 1, bottom + 1), BLUE, "and no further");
}

#[test]
fn where_windows_are_is_told_in_the_pixels_of_the_screen_and_not_of_one_rolled_up() {
    let mut session = Session::new();
    session.suggest_scale(Scale::new(2.0));
    let mut client = session.connect();
    session.open(&mut client, "editor", (100, 50), RED);
    let mut notes = session.connect();
    session.open_decorated(&mut notes, "notes", (60, 40), BLUE);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let sizes = |placed: Vec<Placed>| {
        let sizes = placed.iter().map(|place| (place.width, place.height));
        sizes.collect::<Vec<_>>()
    };
    // One in its frame, 62 by 89 with its titlebar and border, whose
    // picture by itself reaches as far beyond as the shadow the built-in
    // theme gives it with focus: 24 out, and 8 down. The other has none.
    let told = placed(&mut session, &mut peer);
    let reach: Vec<_> = told.iter().map(|place| place.reach).collect();
    assert_eq!(reach, [[48, 32, 48, 64], [0; 4]]);
    assert_eq!(sizes(told), [(124, 178), (200, 100)]);
    let shade = Request::Perform {
        action: json!("shade"),
    };
    assert_eq!(session.ask(&mut peer, &shade), Reply::Done);
    session.draw();
    assert_eq!(sizes(placed(&mut session, &mut peer)), [(200, 100)]);
}

#[test]
fn the_state_says_where_each_screen_stands_and_the_modes_it_can_be_driven_in() {
    let mut session = Session::new();
    let mut peer = Client::connect(&session.listen()).unwrap();
    let mode =
        |width: u16, height: u16, refresh: u32, preferred: bool| omorfos_config::OfferedMode {
            width,
            height,
            refresh,
            preferred,
        };
    // As a screen lists them, the same size and rate more than once.
    let offered = [
        mode(1920, 1080, 60, false),
        mode(2560, 1440, 60, true),
        mode(2560, 1440, 144, false),
        mode(1920, 1080, 60, false),
    ];
    let output = session.output();
    session
        .compositor_mut()
        .offer_modes(&output, &offered, offered[2]);
    let second = session.add_output((320, 240));
    let screens = state(&mut session, &mut peer).screens;
    let first = &screens[0];
    assert_eq!(
        (
            first.name.as_str(),
            first.x,
            first.y,
            first.width,
            first.height
        ),
        ("test-0", 0, 0, WIDTH.unsigned_abs(), HEIGHT.unsigned_abs())
    );
    assert_eq!(first.mode, "2560x1440@144");
    assert_eq!(first.preferred, "2560x1440@60");
    assert_eq!(
        first.modes,
        ["2560x1440@144", "2560x1440@60", "1920x1080@60"]
    );
    // One the backend says nothing of is where it stands, and no more.
    let other = &screens[1];
    assert_eq!((other.name.as_str(), other.x), ("test-1", WIDTH));
    assert_eq!((other.mode.as_str(), other.modes.len()), ("", 0));

    // Modes said of a screen that has gone are nothing.
    session.compositor_mut().remove_output(&second);
    session
        .compositor_mut()
        .offer_modes(&second, &offered, offered[0]);
    assert_eq!(state(&mut session, &mut peer).screens.len(), 1);
}

#[test]
fn what_speaks_for_the_radios_says_what_they_are_for_as_long_as_it_is_connected() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut radios = Client::connect(&socket).unwrap();
    let mut reader = Client::connect(&socket).unwrap();
    assert!(
        state(&mut session, &mut reader).radios.is_empty(),
        "nothing said yet"
    );

    let said = vec![omorfos_ipc::Radio {
        kind: "bluetooth".to_owned(),
        off: true,
        switched: false,
    }];
    let asked = Request::Radios {
        radios: said.clone(),
    };
    assert_eq!(session.ask(&mut radios, &asked), Reply::Done);
    assert_eq!(state(&mut session, &mut reader).radios, said);

    // Too many, or one named too long, is refused, and what was said
    // stands: at most as many as the protocol says, each in so many bytes.
    let radio = |kind: String| omorfos_ipc::Radio {
        kind,
        off: false,
        switched: false,
    };
    let most = omorfos_ipc::MOST_RADIOS;
    let longest = omorfos_ipc::LONGEST_RADIO_KIND;
    let refused = [
        vec![radio("wlan".to_owned()); most + 1],
        vec![radio("w".repeat(longest + 1))],
    ];
    for radios_said in refused {
        let asked = Request::Radios {
            radios: radios_said,
        };
        assert_matches!(session.ask(&mut radios, &asked), Reply::Error { .. });
    }
    assert_eq!(state(&mut session, &mut reader).radios, said);
    let most_said = vec![radio("w".repeat(longest)); most];
    let asked = Request::Radios {
        radios: most_said.clone(),
    };
    assert_eq!(session.ask(&mut radios, &asked), Reply::Done);
    assert_eq!(state(&mut session, &mut reader).radios, most_said);

    drop(radios);
    session.eventually(|session| state(session, &mut reader).radios.is_empty());
}

/// How each screen drew its last frame, as the compositor answers.
#[track_caller]
fn frames(session: &mut Session, peer: &mut Client) -> Vec<Drawing> {
    match session.ask(peer, &Request::Frames) {
        Reply::Frames(frames) => frames,
        other => unreachable!("expected how frames were drawn, got {other:?}"),
    }
}

#[test]
fn how_long_each_screens_frames_took_and_how_many_blurs_the_last_made_is_told() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };

    // A panel of glass across the bottom, and a window clear of it.
    let theme = "panel { background: rgba(255, 255, 255, 0.5); \
                 backdrop-filter: blur(8px); box-shadow: none; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    session.blurring();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (200, 100), RED);
    let mut panel = session.connect();
    panel.layer_name = "panel";
    let bottom = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
        size: (0, 30),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    session.open_layer(&mut panel, &bottom, (WIDTH, 30), 0x8080_8080);
    let mut peer = Client::connect(&session.listen()).unwrap();
    let before = frames(&mut session, &mut peer);
    let names: Vec<_> = before
        .iter()
        .map(|drawing| drawing.output.as_str())
        .collect();
    assert_eq!(names, ["test-0"], "each screen");

    // The first frame with the panel in it blurs what is behind it.
    drop(session.draw());
    let first = frames(&mut session, &mut peer).remove(0);
    assert_eq!(first.frames, before[0].frames + 1, "{first:?}");
    assert!(first.took > 0, "{first:?}");
    assert_eq!(first.blurs, 1, "the desktop, blurred once");

    // One in which nothing changed is not a frame drawn.
    drop(session.draw());
    assert_eq!(frames(&mut session, &mut peer)[0], first, "nothing drawn");

    // The window drawn anew, clear of the glass, blurs nothing.
    client.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut client);
    drop(session.draw());
    let next = frames(&mut session, &mut peer).remove(0);
    assert_eq!((next.frames, next.blurs), (first.frames + 1, 0), "{next:?}");
    // Of every frame so far, the middle and the slowest, which is no
    // faster than either of the two just drawn.
    assert_eq!(next.kept, next.frames, "{next:?}");
    assert!(next.middle > 0 && next.middle <= next.slowest, "{next:?}");
    assert!(next.slowest >= first.took.max(next.took), "{next:?}");
}

#[test]
fn a_peer_that_connects_when_no_descriptor_is_left_is_served_once_one_is() {
    let name = "ipc::a_peer_that_connects_when_no_descriptor_is_left_is_served_once_one_is";
    if !crate::common::starved(name) {
        return;
    }
    let mut session = Session::new();
    let socket = session.listen();
    let taken = crate::common::take_descriptors(1);
    let waiting = UnixStream::connect(&socket).unwrap();

    // The session goes on, and does not spin on what it cannot take: a
    // turn with nothing it can do waits as long as it was told to.
    for _ in 0..3 {
        session.step();
    }
    let turns = crate::common::turns_within(&mut session, Duration::from_millis(300));
    assert!(turns < 20, "it spun, {turns} turns");

    // Once there are descriptors again, the peer is served.
    drop(taken);
    let mut peer = Client::from_stream(waiting);
    let reply = session.ask(&mut peer, &Request::State);
    assert_matches!(reply, Reply::State(_));
}

#[test]
fn a_peer_that_says_much_at_once_is_answered_over_the_turns_after_and_whole() {
    let mut session = Session::new();
    let socket = session.listen();
    let mut peer = UnixStream::connect(&socket).unwrap();
    session.step();
    // A thousand requests at once, as a peer that never stops would send.
    let asked = omorfos_ipc::encode(&Request::Version);
    let all: String = std::iter::repeat_n(asked.as_str(), 1000).collect();
    peer.write_all(all.as_bytes()).unwrap();
    // Not all of it in one turn, which a peer that never stops would hold
    // up for as long as it wrote.
    session.step();
    peer.set_nonblocking(true).unwrap();
    let mut said = Vec::new();
    let mut chunk = vec![0; 65536];
    let mut read = |said: &mut Vec<u8>| {
        while let Ok(length) = peer.read(&mut chunk) {
            said.extend_from_slice(&chunk[..length]);
        }
        // Each answer is a line.
        said.split(|byte| *byte == b'\n').count() - 1
    };
    let answered = read(&mut said);
    assert!(
        answered > 0 && answered < 1000,
        "{answered} answered in a turn"
    );
    // And all of it in the turns after, without anything else to wake for.
    let deadline = Instant::now() + Duration::from_secs(10);
    let mut answered = answered;
    while answered < 1000 && Instant::now() < deadline {
        session.advance(Duration::from_millis(30));
        std::thread::sleep(Duration::from_millis(1));
        answered = read(&mut said);
    }
    assert_eq!(answered, 1000);
}
