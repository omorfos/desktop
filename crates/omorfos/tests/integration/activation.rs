//! xdg-activation: one application handing focus to another's window.

use omorfos::Input;

use crate::common::{Client, Session};
use crate::windows::{BLUE, RED};

fn focused_app(session: &Session) -> Option<String> {
    let desktop = session.compositor().desktop();
    desktop
        .focused()
        .and_then(|id| desktop.window(id))
        .map(|window| window.app_id.clone())
}

/// Gets a token for `client`, tied to user input or not.
fn token(session: &mut Session, client: &mut Client, from_input: bool) -> String {
    client.state.token = None;
    client.request_token(from_input);
    session.roundtrip(client);
    client.state.token.clone().unwrap_or_default()
}

#[test]
fn a_launcher_the_user_clicked_can_bring_a_window_forward() {
    let mut session = Session::new();
    let mut documents = session.connect();
    let report = session.open(&mut documents, "documents", (200, 100), RED);
    let mut launcher = session.connect();
    session.open(&mut launcher, "launcher", (200, 100), BLUE);
    assert_eq!(focused_app(&session).as_deref(), Some("launcher"));

    // The user presses a key in the launcher, which then asks for the
    // documents window to be shown.
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut launcher);
    let token = token(&mut session, &mut launcher, true);
    documents.activate(&token, &report.surface);
    session.roundtrip(&mut documents);

    assert_eq!(focused_app(&session).as_deref(), Some("documents"));
}

#[test]
fn a_window_cannot_raise_itself_without_the_user_having_done_anything() {
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open(&mut pushy, "pushy", (200, 100), RED);
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);

    let token = token(&mut session, &mut pushy, false);
    pushy.activate(&token, &window.surface);
    session.roundtrip(&mut pushy);

    assert_eq!(focused_app(&session).as_deref(), Some("other"));
}

/// Whether the window of `app_id` wants the user's attention.
fn wants_attention(session: &Session, app_id: &str) -> bool {
    let desktop = session.compositor().desktop();
    let mut windows = desktop.windows().map(|listed| listed.window);
    let found = windows.find(|window| window.app_id == app_id);
    found.is_some_and(|window| desktop.wants_attention(window.id))
}

#[test]
fn a_panel_following_the_state_is_told_which_windows_want_attention() {
    use omorfos_ipc::{Reply, Request};
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open(&mut pushy, "pushy", (200, 100), RED);
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);
    // A third, opened last and so focused, moved to a workspace of its
    // own, the other then focused again.
    let mut away = session.connect();
    session.open(&mut away, "away", (200, 100), BLUE);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::MoveToWorkspace(
            omorfos_config::WorkspaceNumber::clamped(2),
        ));
    session.step();
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    let Reply::State(first) = session.ask(&mut peer, &Request::Subscribe) else {
        unreachable!("the state was asked for");
    };
    // Each window says the id of the workspace it is on, by which a panel
    // knows which workspace's button to put the bell on.
    let id = |number: u32| {
        let found = first
            .workspaces
            .iter()
            .find(|workspace| workspace.number == number);
        found.map(|workspace| workspace.id).unwrap_or_default()
    };
    assert!(id(1) != 0 && id(2) != 0 && id(1) != id(2));
    let on: Vec<u64> = first
        .windows
        .iter()
        .map(|window| window.workspace_id)
        .collect();
    assert_eq!(on, [id(1), id(1), id(2)]);
    // Read without waiting, so that what is not said fails rather than
    // waits for ever.
    peer.set_nonblocking(true).unwrap();
    let mut told = |session: &mut Session| {
        session.step();
        let Ok(Some(Reply::State(state))) = peer.try_receive() else {
            return Vec::new();
        };
        let wanting = state.windows.iter();
        wanting
            .map(|window| (window.app_id.clone(), window.attention))
            .collect::<Vec<_>>()
    };
    let said = |pushy: bool| {
        let other = [("other".to_owned(), false), ("away".to_owned(), false)];
        [vec![("pushy".to_owned(), pushy)], other.to_vec()].concat()
    };

    let refused = token(&mut session, &mut pushy, false);
    pushy.activate(&refused, &window.surface);
    session.roundtrip(&mut pushy);
    assert_eq!(told(&mut session), said(true));
    // Given focus, it no longer wants it.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusNext);
    assert_eq!(told(&mut session), said(false));
}

#[test]
fn a_window_refused_the_keyboard_wants_attention_until_it_has_it() {
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open(&mut pushy, "pushy", (200, 100), RED);
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);
    assert!(!wants_attention(&session, "pushy"), "nothing asked yet");

    let refused = token(&mut session, &mut pushy, false);
    pushy.activate(&refused, &window.surface);
    session.roundtrip(&mut pushy);
    assert_eq!(focused_app(&session).as_deref(), Some("other"));
    assert!(wants_attention(&session, "pushy"), "refused, it wants it");
    assert!(!wants_attention(&session, "other"));

    // Given the keyboard, as the user asked, it has it.
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut other);
    let asked = token(&mut session, &mut other, true);
    pushy.activate(&asked, &window.surface);
    session.roundtrip(&mut pushy);
    assert_eq!(focused_app(&session).as_deref(), Some("pushy"));
    assert!(!wants_attention(&session, "pushy"), "it has it");
}

#[test]
fn the_titlebar_of_a_window_that_wants_attention_has_a_bell_until_it_has_focus() {
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open_decorated(&mut pushy, "pushy", (300, 100), RED);
    let mut other = session.connect();
    let others = session.open(&mut other, "other", (50, 50), BLUE);
    // Its titlebar, without focus all along, where only a bell can change.
    let titlebar = |session: &mut Session| {
        let picture = session.draw();
        let place = (2..46).flat_map(|y| (2..300).map(move |x| (x, y)));
        place.map(|(x, y)| picture.at(x, y)).collect::<Vec<u32>>()
    };
    let plain = titlebar(&mut session);

    let refused = token(&mut session, &mut pushy, false);
    pushy.activate(&refused, &window.surface);
    session.roundtrip(&mut pushy);
    assert_ne!(titlebar(&mut session), plain, "a bell");

    // It has focus, and gives it back: the bell has gone.
    let key = |session: &mut Session, client: &mut Client| {
        let code = crate::common::key::A;
        session.compositor_mut().input(
            Input::Key {
                code,
                pressed: true,
            },
            0,
        );
        session.roundtrip(client);
        session.compositor_mut().input(
            Input::Key {
                code,
                pressed: false,
            },
            0,
        );
        session.roundtrip(client);
    };
    key(&mut session, &mut other);
    let asked = token(&mut session, &mut other, true);
    pushy.activate(&asked, &window.surface);
    session.roundtrip(&mut pushy);
    key(&mut session, &mut pushy);
    let given = token(&mut session, &mut pushy, true);
    other.activate(&given, &others.surface);
    session.roundtrip(&mut other);
    assert_eq!(focused_app(&session).as_deref(), Some("other"));
    assert_eq!(titlebar(&mut session), plain, "no bell");
}

#[test]
fn tokens_a_program_has_no_right_to_do_not_crowd_out_one_that_has() {
    let mut session = Session::new();
    let mut documents = session.connect();
    let report = session.open(&mut documents, "documents", (200, 100), RED);
    let mut launcher = session.connect();
    session.open(&mut launcher, "launcher", (200, 100), BLUE);
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut launcher);
    let asked = token(&mut session, &mut launcher, true);
    // Then, without end, tokens with no right to move focus.
    for _ in 0..40 {
        token(&mut session, &mut documents, false);
    }

    documents.activate(&asked, &report.surface);
    session.roundtrip(&mut documents);
    assert_eq!(focused_app(&session).as_deref(), Some("documents"));
}

#[test]
fn tokens_a_program_has_no_right_to_are_not_kept_without_end_either() {
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open(&mut pushy, "pushy", (200, 100), RED);
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);
    let tokens: Vec<String> = (0..40)
        .map(|_| token(&mut session, &mut pushy, false))
        .collect();

    // The first has been forgotten, and says nothing.
    pushy.activate(&tokens[0], &window.surface);
    session.roundtrip(&mut pushy);
    assert!(!wants_attention(&session, "pushy"), "forgotten");
    // The last is still kept, and says its window wants attention.
    pushy.activate(&tokens[39], &window.surface);
    session.roundtrip(&mut pushy);
    assert!(wants_attention(&session, "pushy"), "kept");
}

#[test]
fn a_token_made_as_a_quiet_desktop_wakes_is_good_at_once() {
    let mut session = Session::new();
    let mut documents = session.connect();
    let report = session.open(&mut documents, "documents", (200, 100), RED);
    let mut launcher = session.connect();
    session.open(&mut launcher, "launcher", (200, 100), BLUE);
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut launcher);

    // Asked for after a minute and more in which nothing happened: the
    // compositor's clock is the last turn's as the token is made.
    launcher.state.token = None;
    launcher.request_token(true);
    launcher.flush();
    session.advance(std::time::Duration::from_secs(61));
    session.roundtrip(&mut launcher);
    let asked = launcher.state.token.clone().unwrap_or_default();
    documents.activate(&asked, &report.surface);
    session.roundtrip(&mut documents);
    assert_eq!(focused_app(&session).as_deref(), Some("documents"));
}

#[test]
fn a_token_from_a_press_is_no_good_a_minute_on_though_no_other_was_made() {
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open(&mut pushy, "pushy", (200, 100), RED);
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut pushy);
    let kept = token(&mut session, &mut pushy, true);
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);

    session.advance(std::time::Duration::from_secs(61));
    pushy.activate(&kept, &window.surface);
    session.roundtrip(&mut pushy);
    assert_eq!(focused_app(&session).as_deref(), Some("other"));
    assert!(wants_attention(&session, "pushy"), "as one with no right");
}

#[test]
fn a_window_cannot_raise_itself_with_a_serial_it_was_given_before_it_lost_the_keyboard() {
    let mut session = Session::new();
    let mut pushy = session.connect();
    let window = session.open(&mut pushy, "pushy", (200, 100), RED);
    // It had the keyboard as it opened, and was given a serial for that.
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);

    let token = token(&mut session, &mut pushy, true);
    pushy.activate(&token, &window.surface);
    session.roundtrip(&mut pushy);

    assert_eq!(focused_app(&session).as_deref(), Some("other"));
}

#[test]
fn a_serial_no_one_was_given_yet_is_no_serial() {
    let mut session = Session::new();
    let mut documents = session.connect();
    let report = session.open(&mut documents, "documents", (200, 100), RED);
    let mut launcher = session.connect();
    session.open(&mut launcher, "launcher", (200, 100), BLUE);
    // The program with the keyboard says it was given a serial the
    // compositor has not given anyone yet.
    launcher.state.serial = launcher.state.serial.wrapping_add(1_000);
    let token = token(&mut session, &mut launcher, true);
    documents.activate(&token, &report.surface);
    session.roundtrip(&mut documents);

    assert_eq!(focused_app(&session).as_deref(), Some("launcher"));
}

#[test]
fn a_panel_the_user_clicked_can_bring_a_window_forward() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };

    let mut session = Session::new();
    let mut documents = session.connect();
    let report = session.open(&mut documents, "documents", (200, 100), RED);
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);
    // A panel along the bottom, which never has the keyboard.
    let mut panel = session.connect();
    let shape = crate::common::LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Bottom | Anchor::Left | Anchor::Right,
        size: (0, 30),
        exclusive_zone: 30,
        keyboard: KeyboardInteractivity::None,
    };
    session.open_layer(&mut panel, &shape, (crate::common::WIDTH, 30), RED);
    let bottom = f64::from(crate::common::HEIGHT - 10);
    let input = session.compositor_mut();
    input.input(
        Input::Motion {
            x: 300.0,
            y: bottom,
        },
        0,
    );
    input.input(
        Input::Button {
            button: 0x110,
            pressed: true,
        },
        1,
    );
    input.input(
        Input::Button {
            button: 0x110,
            pressed: false,
        },
        2,
    );
    session.roundtrip(&mut panel);

    let token = token(&mut session, &mut panel, true);
    documents.activate(&token, &report.surface);
    session.roundtrip(&mut documents);

    assert_eq!(focused_app(&session).as_deref(), Some("documents"));
}

#[test]
fn tokens_made_without_end_are_not_kept_without_end() {
    let mut session = Session::new();
    let mut documents = session.connect();
    let report = session.open(&mut documents, "documents", (200, 100), RED);
    let mut launcher = session.connect();
    session.open(&mut launcher, "launcher", (200, 100), BLUE);
    let key = Input::Key {
        code: crate::common::key::A,
        pressed: true,
    };
    session.compositor_mut().input(key, 0);
    session.roundtrip(&mut launcher);
    // Forty, as a program would that makes one for everything it opens.
    let tokens: Vec<String> = (0..40)
        .map(|_| token(&mut session, &mut launcher, true))
        .collect();

    // The first has been forgotten, and is no more good than a made-up one.
    documents.activate(&tokens[0], &report.surface);
    session.roundtrip(&mut documents);
    assert_eq!(focused_app(&session).as_deref(), Some("launcher"));
    // The last is still good.
    documents.activate(&tokens[39], &report.surface);
    session.roundtrip(&mut documents);
    assert_eq!(focused_app(&session).as_deref(), Some("documents"));
}

#[test]
fn activating_something_that_is_not_a_window_does_nothing() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut client);
    let token = token(&mut session, &mut client, true);

    let stray = client.surface();
    client.activate(&token, &stray);
    session.roundtrip(&mut client);

    assert_eq!(focused_app(&session).as_deref(), Some("app"));
}

/// A session showing a red window fullscreen, on a workspace of its own.
fn fullscreen() -> (Session, Client) {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "player", (200, 100), RED);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Fullscreen);
    session.step();
    (session, client)
}

fn active(session: &Session) -> usize {
    session.compositor().desktop().active_workspace()
}

#[test]
fn a_window_nobody_asked_for_waits_unseen_and_one_asked_for_is_shown() {
    let (mut session, _player) = fullscreen();
    let token = session.started_saying("$XDG_ACTIVATION_TOKEN");
    assert_eq!(token.len(), 32, "{token:?}");

    // It opens on the desktop, and the user stays where they were.
    let mut program = session.connect();
    let window = session.open(&mut program, "started", (200, 100), BLUE);
    assert_eq!(active(&session), 1);
    assert_eq!(focused_app(&session).as_deref(), Some("player"));

    // The program says the user asked for it, with the token it was
    // started with: it is shown.
    program.activate(&token, &window.surface);
    session.roundtrip(&mut program);
    assert_eq!(active(&session), 0);
    assert_eq!(focused_app(&session).as_deref(), Some("started"));

    // A token says so once.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::NextWorkspace);
    session.step();
    assert_eq!(active(&session), 1);
    program.activate(&token, &window.surface);
    session.roundtrip(&mut program);
    assert_eq!(active(&session), 1);
}

#[test]
fn a_window_activated_before_it_opens_with_no_right_to_waits_unseen() {
    let (mut session, _player) = fullscreen();
    let mut program = session.connect();
    let window = program.toplevel("pushy", "pushy");
    session.roundtrip(&mut program);
    let refused = token(&mut session, &mut program, false);
    program.activate(&refused, &window.surface);
    session.roundtrip(&mut program);

    program.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut program);
    session.roundtrip(&mut program);
    assert_eq!(active(&session), 1, "left where the user was");
    assert_eq!(focused_app(&session).as_deref(), Some("player"));
}

#[test]
fn the_token_a_started_program_was_given_is_no_good_a_minute_on() {
    let (mut session, _player) = fullscreen();
    let token = session.started_saying("$XDG_ACTIVATION_TOKEN");
    let mut program = session.connect();
    let window = session.open(&mut program, "started", (200, 100), BLUE);
    assert_eq!(active(&session), 1);

    session.advance(std::time::Duration::from_secs(61));
    program.activate(&token, &window.surface);
    session.roundtrip(&mut program);
    assert_eq!(active(&session), 1, "left where the user was");
    assert_eq!(focused_app(&session).as_deref(), Some("player"));
}

#[test]
fn a_window_activated_before_it_opens_with_a_token_a_minute_old_waits_unseen() {
    let (mut session, _player) = fullscreen();
    let token = session.started_saying("$XDG_ACTIVATION_TOKEN");
    let mut program = session.connect();
    let window = program.toplevel("started", "started");
    session.roundtrip(&mut program);

    session.advance(std::time::Duration::from_secs(61));
    program.activate(&token, &window.surface);
    session.roundtrip(&mut program);
    program.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut program);
    session.roundtrip(&mut program);
    let opened = session.compositor().desktop().windows();
    assert_eq!(
        opened
            .filter(|listed| listed.window.app_id == "started")
            .count(),
        1,
        "opened"
    );
    assert_eq!(active(&session), 1, "left where the user was");
    assert_eq!(focused_app(&session).as_deref(), Some("player"));
}

#[test]
fn a_window_activated_before_it_opens_and_opened_a_minute_on_waits_unseen() {
    let (mut session, _player) = fullscreen();
    let token = session.started_saying("$XDG_ACTIVATION_TOKEN");
    let mut program = session.connect();
    let window = program.toplevel("started", "started");
    session.roundtrip(&mut program);
    program.activate(&token, &window.surface);
    session.roundtrip(&mut program);

    session.advance(std::time::Duration::from_secs(61));
    program.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut program);
    session.roundtrip(&mut program);
    let opened = session.compositor().desktop().windows();
    assert_eq!(
        opened
            .filter(|listed| listed.window.app_id == "started")
            .count(),
        1,
        "opened"
    );
    assert_eq!(active(&session), 1, "left where the user was");
    assert_eq!(focused_app(&session).as_deref(), Some("player"));
}

#[test]
fn a_window_activated_before_it_opens_again_with_a_good_token_is_shown_though_the_first_aged() {
    let (mut session, mut player) = fullscreen();
    let ticket = session.started_saying("$XDG_ACTIVATION_TOKEN");
    let mut program = session.connect();
    let window = program.toplevel("started", "started");
    session.roundtrip(&mut program);
    program.activate(&ticket, &window.surface);
    session.roundtrip(&mut program);
    session.advance(std::time::Duration::from_secs(61));

    // Then the program the user presses a key in hands it a good one.
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut player);
    let good = token(&mut session, &mut player, true);
    program.activate(&good, &window.surface);
    session.roundtrip(&mut program);
    program.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut program);
    session.roundtrip(&mut program);
    assert_eq!(focused_app(&session).as_deref(), Some("started"));
}

#[test]
fn two_windows_activated_before_they_open_are_each_asked_for() {
    let (mut session, mut player) = fullscreen();
    let ticket = session.started_saying("$XDG_ACTIVATION_TOKEN");
    let mut program = session.connect();
    let first = program.toplevel("first", "first");
    let second = program.toplevel("second", "second");
    session.roundtrip(&mut program);
    program.activate(&ticket, &first.surface);
    session.roundtrip(&mut program);
    session.compositor_mut().input(
        Input::Key {
            code: crate::common::key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut player);
    let good = token(&mut session, &mut player, true);
    program.activate(&good, &second.surface);
    session.roundtrip(&mut program);

    // The second asked for, the first still is.
    program.fill(&first.surface, (200, 100), BLUE);
    session.roundtrip(&mut program);
    session.roundtrip(&mut program);
    assert_eq!(focused_app(&session).as_deref(), Some("first"));
}

#[test]
fn a_window_asked_for_before_it_opens_is_shown_when_it_does() {
    let (mut session, _player) = fullscreen();
    let token = session.started_saying("$DESKTOP_STARTUP_ID");
    let mut program = session.connect();
    let window = program.toplevel("started", "started");
    session.roundtrip(&mut program);
    program.activate(&token, &window.surface);
    session.roundtrip(&mut program);
    assert_eq!(active(&session), 1, "not before it opens");

    program.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut program);
    session.roundtrip(&mut program);
    assert_eq!(active(&session), 0);
    assert_eq!(focused_app(&session).as_deref(), Some("started"));
}
