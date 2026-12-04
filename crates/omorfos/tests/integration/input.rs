//! Pointer and keyboard input, and key bindings.

use std::time::{Duration, Instant};

use omorfos::Input;
use smithay::input::keyboard::Keycode;

use crate::common::{Event, HEIGHT, Session, WIDTH, key};
use crate::windows::{BACKGROUND, BLUE, RED};

const LEFT_BUTTON: u32 = 0x110;
/// Inside omorfos's own arrow, in the dark scheme.
const NAVY: u32 = 0xff24_3364;

fn press(session: &mut Session, code: Keycode) {
    session.compositor_mut().input(
        Input::Key {
            code,
            pressed: true,
        },
        0,
    );
}

fn release(session: &mut Session, code: Keycode) {
    session.compositor_mut().input(
        Input::Key {
            code,
            pressed: false,
        },
        0,
    );
}

/// Presses and releases `code` while holding Super.
fn super_tap(session: &mut Session, code: Keycode) {
    press(session, key::SUPER);
    press(session, code);
    release(session, code);
    release(session, key::SUPER);
}

/// What the client's keyboard was sent: evdev codes, `true` for presses.
fn keys(events: &[Event]) -> Vec<(u32, bool)> {
    events
        .iter()
        .filter_map(|event| match event {
            Event::Key { code, pressed } => Some((*code, *pressed)),
            _ => None,
        })
        .collect()
}

fn focused_app(session: &Session) -> Option<String> {
    let desktop = session.compositor().desktop();
    desktop
        .focused()
        .and_then(|id| desktop.window(id))
        .map(|window| window.app_id.clone())
}

#[test]
fn the_pointer_enters_moves_within_and_leaves_a_window() {
    let mut session = Session::new();
    // The pointer starts away from where things open.
    session
        .compositor_mut()
        .input(Input::Motion { x: 630.0, y: 470.0 }, 0);
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 20.0 }, 1);
    session
        .compositor_mut()
        .input(Input::Motion { x: 15.0, y: 25.0 }, 2);
    session
        .compositor_mut()
        .input(Input::Motion { x: 500.0, y: 400.0 }, 3);
    session.roundtrip(&mut client);

    let events = client.take_events();
    assert!(
        events.contains(&Event::PointerEnter { x: 10.0, y: 20.0 }),
        "{events:?}"
    );
    assert!(
        events.contains(&Event::PointerMotion { x: 15.0, y: 25.0 }),
        "{events:?}"
    );
    assert_eq!(events.last(), Some(&Event::PointerLeave));
}

/// Moves the pointer back and forth over a window `times` times, a step
/// of the compositor after each, so that each move is sent by itself.
fn wiggle(session: &mut Session, times: u32) {
    for time in 0..times {
        let x = if time % 2 == 0 { 10.0 } else { 11.0 };
        let at = Input::Motion { x, y: 20.0 };
        session.compositor_mut().input(at, time);
        session.step();
    }
}

#[test]
fn a_program_that_reads_nothing_for_a_while_keeps_its_window_and_hears_it_all() {
    // A program busy for a while, as one loading a large file is, with the
    // pointer moved over its window all the while.
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    wiggle(&mut session, 5000);
    session.roundtrip(&mut client);

    // A window that goes fades out, which takes less than a second.
    session.advance(Duration::from_secs(1));
    assert_eq!(session.draw().at(50, 50), RED, "the window is still there");
    // Every move, in order: the first as the pointer coming in, if it was
    // not over the window already.
    let heard: Vec<f64> = client
        .take_events()
        .iter()
        .filter_map(|event| match event {
            Event::PointerEnter { x, .. } | Event::PointerMotion { x, .. } => Some(*x),
            _ => None,
        })
        .collect();
    let sent: Vec<f64> = (0..5000)
        .map(|time| if time % 2 == 0 { 10.0 } else { 11.0 })
        .collect();
    assert_eq!(heard, sent);
}

#[test]
fn a_program_that_never_reads_is_let_go_of_in_the_end() {
    // What the compositor keeps for a program that reads nothing has a
    // limit, so that one cannot make it keep ever more.
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    // A program dropped is let go of once the compositor next hears from
    // any, as it does all the time in a session.
    let mut other = session.connect();

    // A window that goes fades out, which takes less than a second.
    let mut moved = 0;
    while session.draw().at(50, 50) == RED {
        wiggle(&mut session, 1000);
        session.roundtrip(&mut other);
        session.advance(Duration::from_secs(1));
        moved += 1000;
        assert!(moved < 200_000, "still connected after {moved} moves");
    }
    assert_eq!(session.draw().at(50, 50), BACKGROUND, "its window is gone");
}

#[test]
fn a_mouse_moves_the_pointer_by_a_distance_and_stops_at_the_edges() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 20.0 }, 1);
    session.roundtrip(&mut client);
    client.take_events();

    session.compositor_mut().input(
        Input::MotionBy {
            dx: 5.0,
            dy: -3.0,
            raw_dx: 5.0,
            raw_dy: -3.0,
        },
        2,
    );
    session.compositor_mut().input(
        Input::MotionBy {
            dx: -9000.0,
            dy: -9000.0,
            raw_dx: -9000.0,
            raw_dy: -9000.0,
        },
        3,
    );
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::PointerMotion { x: 15.0, y: 17.0 }),
        "{events:?}"
    );
    assert_eq!(
        events.last(),
        Some(&Event::PointerMotion { x: 0.0, y: 0.0 }),
        "stopped at the top-left corner"
    );

    // The far corner is the last pixel, not one past it.
    session.compositor_mut().show_pointer();
    session.compositor_mut().input(
        Input::MotionBy {
            dx: 9000.0,
            dy: 9000.0,
            raw_dx: 9000.0,
            raw_dy: 9000.0,
        },
        4,
    );
    session.roundtrip(&mut client);
    assert_eq!(client.take_events().last(), Some(&Event::PointerLeave));
    session.compositor_mut().input(
        Input::MotionBy {
            dx: -5.0,
            dy: -20.0,
            raw_dx: -5.0,
            raw_dy: -20.0,
        },
        5,
    );
    // omorfos's own arrow is navy 4 right of where it points and 4 down.
    assert_eq!(
        session.draw().at(WIDTH - 2, HEIGHT - 17),
        NAVY,
        "the pointer is five to the left of the last column and twenty above the last row"
    );
}

#[test]
fn the_pointer_is_drawn_only_for_a_backend_that_asks() {
    let mut session = Session::new();
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 1);
    let background = session.draw().at(301, 203);

    session.compositor_mut().show_pointer();
    session.step();
    let picture = session.draw();
    assert_eq!(picture.at(304, 204), NAVY, "inside the arrow");
    assert_eq!(picture.at(297, 203), background, "left of its tip");
    assert_eq!(picture.at(330, 203), background, "right of it");

    // It follows the pointer.
    session.compositor_mut().input(
        Input::MotionBy {
            dx: 50.0,
            dy: 0.0,
            raw_dx: 50.0,
            raw_dy: 0.0,
        },
        2,
    );
    let picture = session.draw();
    assert_eq!(picture.at(304, 204), background);
    assert_eq!(picture.at(354, 204), NAVY);
}

#[test]
fn the_keys_that_switch_virtual_terminal_are_kept_for_the_backend() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    session.roundtrip(&mut client);
    client.take_events();
    assert_eq!(session.compositor_mut().take_terminal_switch(), None);

    press(&mut session, key::CONTROL);
    press(&mut session, key::ALT);
    press(&mut session, key::F2);
    release(&mut session, key::F2);
    release(&mut session, key::ALT);
    release(&mut session, key::CONTROL);
    session.roundtrip(&mut client);

    assert_eq!(session.compositor_mut().take_terminal_switch(), Some(2));
    assert_eq!(
        session.compositor_mut().take_terminal_switch(),
        None,
        "asked for once"
    );
    let f2 = key::F2.raw() - 8;
    assert!(
        keys(&client.take_events())
            .iter()
            .all(|(code, _)| *code != f2),
        "the application does not see the key"
    );
}

#[test]
fn the_pointer_is_where_it_looks_on_a_window_that_draws_its_own_shadow() {
    let mut session = Session::new();
    // The pointer starts away from where things open.
    session
        .compositor_mut()
        .input(Input::Motion { x: 630.0, y: 470.0 }, 0);
    let mut client = session.connect();
    // The window proper is the middle of a larger surface, as it is for an
    // application that draws a shadow around itself.
    let window = client.toplevel("app", "app");
    session.roundtrip(&mut client);
    window.xdg_surface.set_window_geometry(30, 20, 200, 100);
    client.fill(&window.surface, (260, 160), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    client.take_events();
    // The window is placed at the corner, so its shadow is off the screen
    // above and to the left.
    assert_eq!(
        session.draw().at(229, 139),
        RED,
        "the far corner of the shadow"
    );
    assert_eq!(session.draw().at(231, 141), BACKGROUND);

    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 5.0 }, 1);
    session.roundtrip(&mut client);
    assert_eq!(
        client.take_events(),
        [Event::PointerEnter { x: 40.0, y: 25.0 }],
        "counted from the corner of the surface, shadow included"
    );

    // The shadow below and to the right belongs to the window as well.
    session
        .compositor_mut()
        .input(Input::Motion { x: 225.0, y: 135.0 }, 2);
    session.roundtrip(&mut client);
    assert_eq!(
        client.take_events(),
        [Event::PointerMotion { x: 255.0, y: 155.0 }]
    );
    session
        .compositor_mut()
        .input(Input::Motion { x: 235.0, y: 145.0 }, 3);
    session.roundtrip(&mut client);
    assert_eq!(client.take_events(), [Event::PointerLeave]);
}

#[test]
fn clicking_a_window_focuses_and_raises_it_and_the_click_is_delivered() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "below", (200, 100), RED);
    session.open(&mut client, "above", (200, 100), BLUE);
    assert_eq!(session.draw().at(40, 40), BLUE);
    client.take_events();

    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 1);
    session.compositor_mut().input(
        Input::Button {
            button: LEFT_BUTTON,
            pressed: true,
        },
        2,
    );
    session.compositor_mut().input(
        Input::Button {
            button: LEFT_BUTTON,
            pressed: false,
        },
        3,
    );
    session.roundtrip(&mut client);

    assert_eq!(focused_app(&session).as_deref(), Some("below"));
    assert_eq!(
        session.draw().at(40, 40),
        RED,
        "the clicked window is now on top"
    );
    let events = client.take_events();
    assert!(events.contains(&Event::PointerButton {
        button: LEFT_BUTTON,
        pressed: true
    }));
    assert!(events.contains(&Event::PointerButton {
        button: LEFT_BUTTON,
        pressed: false
    }));
}

#[test]
fn clicking_the_desktop_changes_nothing() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);

    session
        .compositor_mut()
        .input(Input::Motion { x: 500.0, y: 400.0 }, 1);
    session.compositor_mut().input(
        Input::Button {
            button: LEFT_BUTTON,
            pressed: true,
        },
        2,
    );
    session.roundtrip(&mut client);

    assert_eq!(focused_app(&session).as_deref(), Some("app"));
}

#[test]
fn hovering_does_not_focus_under_click_to_focus() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "below", (200, 100), RED);
    session.open(&mut client, "above", (200, 100), BLUE);

    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 1);
    session.roundtrip(&mut client);

    assert_eq!(focused_app(&session).as_deref(), Some("above"));
}

#[test]
fn hovering_focuses_when_focus_follows_the_pointer() {
    let mut session = Session::with_config(&[("config.yaml", "focus: { model: sloppy }\n")]);
    let mut client = session.connect();
    session.open(&mut client, "below", (200, 100), RED);
    session.open(&mut client, "above", (200, 100), BLUE);

    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 1);
    session
        .compositor_mut()
        .input(Input::Motion { x: 11.0, y: 10.0 }, 2);
    session.roundtrip(&mut client);

    assert_eq!(focused_app(&session).as_deref(), Some("below"));
}

#[test]
fn scrolling_is_delivered_to_the_window_under_the_pointer() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 1);
    client.take_events();

    session.compositor_mut().input(
        Input::Scroll {
            horizontal: 0.0,
            vertical: 15.0,
        },
        2,
    );
    session.roundtrip(&mut client);

    let events = client.take_events();
    assert!(
        events.contains(&Event::PointerScroll {
            vertical: true,
            value: 15.0
        }),
        "{events:?}"
    );
}

#[test]
fn keys_go_to_the_focused_window() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    press(&mut session, key::A);
    release(&mut session, key::A);
    session.roundtrip(&mut client);

    assert_eq!(keys(&client.take_events()), [(30, true), (30, false)]);
}

#[test]
fn a_bound_key_triggers_its_action_and_is_kept_from_the_window() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    // Super+q is bound to `close` by default.
    super_tap(&mut session, key::Q);
    session.roundtrip(&mut client);

    let events = client.take_events();
    assert!(events.contains(&Event::Close), "{events:?}");
    assert_eq!(
        keys(&events),
        [(125, true), (125, false)],
        "the window sees Super, but neither the press nor the release of q"
    );
}

#[test]
fn shift_selects_a_different_binding_on_the_same_key() {
    // Super+Shift with a digit is the Mac's for pictures of the screen; bound
    // here to send the window, to be told from Super with the digit alone.
    let keys = "bindings:\n  - { keys: Super+Shift+2, action: { move_to_workspace: 2 } }\n";
    let mut session = Session::with_config(&[("keys.yaml", keys)]);
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);

    // Super+2 switches workspace; Super+Shift+2 would move the window.
    super_tap(&mut session, key::TWO);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);

    super_tap(&mut session, key::ONE);
    press(&mut session, key::SHIFT);
    super_tap(&mut session, key::TWO);
    release(&mut session, key::SHIFT);
    session.roundtrip(&mut client);

    let desktop = session.compositor().desktop();
    assert_eq!(desktop.active_workspace(), 0);
    assert_eq!(
        desktop.frames().count(),
        0,
        "the window was sent to workspace 2"
    );
}

#[test]
fn a_chain_triggers_after_its_last_key_and_swallows_every_step() {
    let bindings = "bindings:\n  - { keys: Super+x t, action: { workspace: 2 } }\n";
    let mut session = Session::with_config(&[("keys.yaml", bindings)]);
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    super_tap(&mut session, key::X);
    assert_eq!(
        session.compositor().desktop().active_workspace(),
        0,
        "the chain is not complete"
    );
    press(&mut session, key::T);
    release(&mut session, key::T);
    session.roundtrip(&mut client);

    assert_eq!(session.compositor().desktop().active_workspace(), 1);
    assert_eq!(keys(&client.take_events()), [(125, true), (125, false)]);
}

#[test]
fn a_wrong_key_abandons_a_chain_without_reaching_the_window() {
    let bindings = "bindings:\n  - { keys: Super+x t, action: { workspace: 2 } }\n";
    let mut session = Session::with_config(&[("keys.yaml", bindings)]);
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    super_tap(&mut session, key::X);
    press(&mut session, key::A);
    release(&mut session, key::A);
    press(&mut session, key::T);
    release(&mut session, key::T);
    session.roundtrip(&mut client);

    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    assert_eq!(
        keys(&client.take_events()),
        [(125, true), (125, false), (20, true), (20, false)],
        "the stray `a` is swallowed; the later `t` is an ordinary key again"
    );
}

#[test]
fn a_binding_can_start_a_program_that_can_find_the_compositor() {
    let mut session = Session::new();
    let marker = session.config.path().join("spawned");
    let script = format!("printf %s \"$WAYLAND_DISPLAY\" > '{}'", marker.display());
    session.write_config(
        "keys.yaml",
        &format!(
            "bindings:\n  - keys: Super+Return\n    action: {{ spawn: [sh, -c, \"{}\"] }}\n",
            script.replace('"', "\\\"")
        ),
    );
    session.compositor_mut().reload_config();
    assert_eq!(session.compositor().problems(), [""; 0]);
    session.compositor_mut().set_socket_name("wayland-test");

    super_tap(&mut session, key::RETURN);

    let deadline = Instant::now() + Duration::from_secs(10);
    while !marker.exists() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(5));
    }
    std::thread::sleep(Duration::from_millis(50));
    session.step();
    assert_eq!(std::fs::read_to_string(&marker).unwrap(), "wayland-test");
}

/// XKB's masks of the modifiers a program is told are held.
const SHIFT: u32 = 1;
const CTRL: u32 = 4;
const LOGO: u32 = 64;
/// The evdev codes of Super and of C, as a program is sent them.
const SUPER_CODE: u32 = 125;
const C_CODE: u32 = 46;

/// What `app`'s window is sent of Super, then Shift if `shifted`, then C,
/// each let go again in turn.
fn chord_with_super(app: &str, shifted: bool) -> Vec<(u32, bool, u32)> {
    let mut session = Session::new();
    let mut client = session.connect_plain();
    session.open(&mut client, app, (200, 100), RED);
    session.roundtrip(&mut client);
    client.state.chords.clear();
    press(&mut session, key::SUPER);
    if shifted {
        press(&mut session, key::SHIFT);
    }
    press(&mut session, key::C);
    release(&mut session, key::C);
    if shifted {
        release(&mut session, key::SHIFT);
    }
    release(&mut session, key::SUPER);
    session.roundtrip(&mut client);
    let chords = std::mem::take(&mut client.state.chords);
    // Super itself reaches it, and it is told Super is held again before
    // Super is let go of.
    assert_eq!(chords.first().map(|chord| chord.0), Some(SUPER_CODE));
    assert_eq!(chords.last(), Some(&(SUPER_CODE, false, LOGO)));
    chords
        .into_iter()
        .filter(|(code, ..)| *code == C_CODE)
        .collect()
}

#[test]
fn a_chord_with_super_that_nothing_binds_reaches_no_program_in_any_way() {
    // ADR 125: Super is the desktop's alone, in a terminal as anywhere.
    for app in ["app", "com.mitchellh.ghostty"] {
        for shifted in [false, true] {
            assert_eq!(chord_with_super(app, shifted), [], "{app} {shifted}");
        }
    }
}

/// The numbers of Home and End, as programs are sent them.
const HOME_CODE: u32 = 102;
const END_CODE: u32 = 107;

/// What `app`'s window is sent of `arrow` pressed with Super, and Shift if
/// `shifted`, under `config`, leaving out Super and Shift themselves; Super
/// let go of before the arrow if `super_first`.
fn arrow_with_super(
    app: &str,
    arrow: Keycode,
    shifted: bool,
    super_first: bool,
    config: &[(&str, &str)],
) -> Vec<(u32, bool, u32)> {
    let mut session = Session::with_config(config);
    let mut client = session.connect_plain();
    session.open(&mut client, app, (200, 100), RED);
    session.roundtrip(&mut client);
    client.state.chords.clear();
    press(&mut session, key::SUPER);
    if shifted {
        press(&mut session, key::SHIFT);
    }
    press(&mut session, arrow);
    if super_first {
        release(&mut session, key::SUPER);
    }
    release(&mut session, arrow);
    if shifted {
        release(&mut session, key::SHIFT);
    }
    if !super_first {
        release(&mut session, key::SUPER);
    }
    session.roundtrip(&mut client);
    std::mem::take(&mut client.state.chords)
        .into_iter()
        .filter(|(code, ..)| ![SUPER_CODE, 42].contains(code))
        .collect()
}

#[test]
fn super_with_the_arrows_reaches_the_program_as_home_and_end_as_a_macs_cmd_does() {
    // Left and Right to the ends of the line, Up and Down to those of the
    // text, as Home and End, and with Ctrl.
    for (arrow, code, ctrl) in [
        (key::LEFT, HOME_CODE, 0),
        (key::RIGHT, END_CODE, 0),
        (key::UP, HOME_CODE, CTRL),
        (key::DOWN, END_CODE, CTRL),
    ] {
        let chords = arrow_with_super("app", arrow, false, false, &[]);
        assert_eq!(
            chords,
            [(code, true, ctrl), (code, false, ctrl)],
            "{arrow:?}"
        );
    }
    // With Shift, choosing as it goes, in a terminal too, as the same keys
    // do in every program.
    for app in ["app", "com.mitchellh.ghostty"] {
        let chords = arrow_with_super(app, key::RIGHT, true, false, &[]);
        assert_eq!(chords[0], (END_CODE, true, SHIFT), "{app}");
    }
    // Let go of after Super, it is let go of as it was pressed, so that
    // nothing is left held down.
    let chords = arrow_with_super("app", key::UP, false, true, &[]);
    assert_eq!(chords.len(), 2, "{chords:?}");
    assert_eq!(chords[1].0, HOME_CODE);
    assert!(!chords[1].1);
    // A binding of the user's on them is the binding's.
    let config = [(
        "keys.yaml",
        "bindings:\n  - { keys: Super+Left, action: overview }\n",
    )];
    assert_eq!(
        arrow_with_super("app", key::LEFT, false, false, &config),
        []
    );
}

#[test]
fn a_chord_with_super_reaches_nothing_when_no_program_has_the_keyboard() {
    let mut session = Session::new();
    press(&mut session, key::SUPER);
    press(&mut session, key::C);
    release(&mut session, key::C);
    // Nor does an arrow, which goes to a program as Home.
    press(&mut session, key::LEFT);
    release(&mut session, key::LEFT);
    release(&mut session, key::SUPER);
    // Nothing to tell, and nothing held over for whatever comes next.
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    session.roundtrip(&mut client);
    client.state.chords.clear();
    press(&mut session, key::C);
    release(&mut session, key::C);
    press(&mut session, key::LEFT);
    release(&mut session, key::LEFT);
    session.roundtrip(&mut client);
    let left = 105;
    assert_eq!(
        client.state.chords,
        [
            (C_CODE, true, 0),
            (C_CODE, false, 0),
            (left, true, 0),
            (left, false, 0)
        ]
    );
}

const ESCAPE_CODE: u32 = 1;
const Q_CODE: u32 = 16;

/// A window of `app` that has asked for every key, and been given them.
fn every_key(session: &mut Session, client: &mut crate::common::Client, app: &str) {
    let window = session.open(client, app, (200, 100), RED);
    let _asked = client.ask_every_key(&window.surface);
    session.roundtrip(client);
    assert!(
        client.take_events().contains(&Event::EveryKey(true)),
        "granted"
    );
    session.step();
    let said: Vec<&str> = session.compositor().events().collect();
    assert!(
        said.iter()
            .any(|said| said.contains(&program()) && said.contains("Super+Escape")),
        "and the user told how to have the keys back: {said:?}"
    );
    client.state.chords.clear();
}

/// What the tests' process is called: what it calls itself, which is the
/// name of its file cut to fifteen characters.
#[expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]
fn program() -> String {
    let path = std::env::current_exe().unwrap();
    let name = path.file_name().unwrap().to_string_lossy();
    name.chars().take(15).collect()
}

#[test]
fn a_program_that_asks_for_every_key_under_many_names_is_told_of_once_by_its_process() {
    let mut session = Session::new();
    let mut client = session.connect();
    for app in ["vm", "another", "said\nby the desktop"] {
        let window = session.open(&mut client, app, (200, 100), RED);
        let _asked = client.ask_every_key(&window.surface);
        session.roundtrip(&mut client);
    }
    session.step();
    let said: Vec<&str> = session.compositor().events().collect();
    let told: Vec<&&str> = said
        .iter()
        .filter(|said| said.contains("Super+Escape"))
        .collect();
    assert_eq!(told.len(), 1, "{said:?}");
    assert!(told[0].starts_with(&program()), "{told:?}");
    for words in ["vm", "another", "said", "\n"] {
        assert!(!told[0].contains(words), "{told:?}");
    }
}

#[test]
fn a_program_given_every_key_has_non_super_bindings_while_super_stays_the_desktops() {
    const ALT: u32 = 8;
    const T_CODE: u32 = 20;
    let keys = "bindings:\n  - { keys: Alt+q, action: close }\n  - { keys: \"Super+x t\", action: close }\n";
    let mut session = Session::with_config(&[("keys.yaml", keys)]);
    let mut client = session.connect();
    every_key(&mut session, &mut client, "vm");

    // A non-Super desktop binding (Alt+Q) reaches the inhibited program as typed.
    press(&mut session, key::ALT);
    press(&mut session, key::Q);
    release(&mut session, key::Q);
    release(&mut session, key::ALT);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(!events.contains(&Event::Close), "not asked to close");
    assert!(client.state.chords.contains(&(Q_CODE, true, ALT)));

    // Super stays the desktop's even while a shortcuts inhibitor is active
    // (ADR 119): an unbound Super chord never reaches the program, and a Super
    // binding (Super+Q) or a Super-started key chain (Super+X then T) still
    // acts on the desktop.
    client.state.chords.clear();
    press(&mut session, key::SUPER);
    press(&mut session, key::C);
    release(&mut session, key::C);
    release(&mut session, key::SUPER);
    session.roundtrip(&mut client);
    assert!(client.state.chords.iter().all(|chord| chord.0 != C_CODE));

    press(&mut session, key::SUPER);
    press(&mut session, key::X);
    release(&mut session, key::X);
    release(&mut session, key::SUPER);
    press(&mut session, key::T);
    release(&mut session, key::T);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Close),
        "Super+X then T still acts on the desktop: {events:?}"
    );
    assert!(client.state.chords.iter().all(|chord| chord.0 != T_CODE));

    press(&mut session, key::SUPER);
    press(&mut session, key::Q);
    release(&mut session, key::Q);
    release(&mut session, key::SUPER);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Close),
        "Super+Q still acts on the desktop: {events:?}"
    );
    assert!(client.state.chords.iter().all(|chord| chord.0 != Q_CODE));

    // Another window that has not asked has the desktop's keys as ever,
    // and a chord with Super that nothing binds reaches it not at all.
    let mut other = session.connect_plain();
    session.open(&mut other, "app", (200, 100), BLUE);
    session.roundtrip(&mut other);
    other.state.chords.clear();
    press(&mut session, key::SUPER);
    press(&mut session, key::C);
    release(&mut session, key::C);
    release(&mut session, key::SUPER);
    session.roundtrip(&mut other);
    assert!(other.state.chords.iter().all(|chord| chord.0 != C_CODE));
    assert!(other.state.chords.contains(&(SUPER_CODE, true, 0)));
}

#[test]
fn super_escape_takes_every_key_back_from_the_program_that_has_them() {
    let keys = "bindings:\n  - { keys: Alt+q, action: close }\n";
    let mut session = Session::with_config(&[("keys.yaml", keys)]);
    let mut client = session.connect();
    every_key(&mut session, &mut client, "vm");

    press(&mut session, key::SUPER);
    press(&mut session, key::ESCAPE);
    release(&mut session, key::ESCAPE);
    release(&mut session, key::SUPER);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(events.contains(&Event::EveryKey(false)));
    assert!(
        !client
            .state
            .chords
            .iter()
            .any(|chord| chord.0 == ESCAPE_CODE),
        "Escape is not the program's"
    );
    // Nor is it the menu's, which would have taken the keyboard.
    assert!(!events.contains(&Event::KeyboardLeave), "{events:?}");

    // Non-Super desktop bindings are the desktop's again: Alt+Q asks it to close.
    press(&mut session, key::ALT);
    press(&mut session, key::Q);
    release(&mut session, key::Q);
    release(&mut session, key::ALT);
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Close));
}

#[test]
fn a_program_given_every_key_has_escape_though_a_tooltip_is_shown() {
    use wayland_protocols_wlr::layer_shell::v1::client::{
        zwlr_layer_shell_v1::Layer,
        zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity},
    };
    let mut session = Session::new();
    let mut panel = session.connect_as(omorfos::Roles::PANEL);
    let bar = crate::common::LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 30),
        exclusive_zone: 30,
        keyboard: KeyboardInteractivity::None,
    };
    let (_surface, role) = session.open_layer(&mut panel, &bar, (WIDTH, 30), BLUE);
    let (tip, _popup) = panel.layer_popup(&role, (100, 30), (80, 20));
    session.roundtrip(&mut panel);
    panel.fill(&tip, (80, 20), RED);
    session.roundtrip(&mut panel);
    let mut client = session.connect();
    every_key(&mut session, &mut client, "vm");
    press(&mut session, key::ESCAPE);
    release(&mut session, key::ESCAPE);
    session.roundtrip(&mut client);
    assert!(
        client.state.chords.contains(&(ESCAPE_CODE, true, 0)),
        "{:?}",
        client.state.chords
    );
    session.roundtrip(&mut panel);
    assert!(
        !panel.take_events().contains(&Event::PopupDone),
        "the tooltip stays"
    );
}
