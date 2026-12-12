//! Locking the session: while it is locked, nothing of it can be seen or
//! reached.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use omorfos::{Input, Roles, Scale};
use omorfos_config::Action;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_surface_v1::{
    Error as SurfaceError, ExtSessionLockSurfaceV1,
};
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_v1::{
    Error as LockError, ExtSessionLockV1,
};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

use crate::common::{Client, Event, HEIGHT, Session, WIDTH, key};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED};

const BLACK: u32 = 0xff00_0000;
const LEFT_BUTTON: u32 = 0x110;
const RIGHT_BUTTON: u32 = 0x111;

fn press(session: &mut Session, code: smithay::input::keyboard::Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

fn tap(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    press(session, code, true);
    press(session, code, false);
}

fn keys(events: &[Event]) -> usize {
    let key = |event: &&Event| matches!(event, Event::Key { .. });
    events.iter().filter(key).count()
}

/// Shows a frame, which is when a locker is told the session is locked.
fn show_frame(session: &mut Session) {
    session.draw();
    session.send_frames(Duration::from_millis(16));
}

/// Locks the session with a locker that shows a green surface, and waits
/// until it has been told the session is locked.
pub(crate) fn lock(session: &mut Session) -> (Client, ExtSessionLockV1, WlSurface) {
    lock_as(session, Roles::ALL.without(Roles::ASK))
}

/// Locks the session as [`lock`] does, with a locker that has `roles`.
fn lock_as(session: &mut Session, roles: Roles) -> (Client, ExtSessionLockV1, WlSurface) {
    let mut locker = session.connect_as(roles);
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    show_frame(session);
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    (locker, lock, surface)
}

/// Whether the compositor says, to those that ask it, that the session is
/// locked.
#[track_caller]
fn said_locked(session: &mut Session, peer: &mut omorfos_ipc::Client) -> bool {
    match session.ask(peer, &omorfos_ipc::Request::State) {
        omorfos_ipc::Reply::State(state) => state.locked,
        other => unreachable!("expected the state, got {other:?}"),
    }
}

#[test]
fn the_session_is_said_to_be_locked_once_the_locker_is_told_it_is() {
    let (mut session, _app) = busy();
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    assert!(!said_locked(&mut session, &mut peer));

    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    assert!(session.compositor().is_locked());
    assert!(
        !said_locked(&mut session, &mut peer),
        "what was on the screen still is"
    );

    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    show_frame(&mut session);
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    assert!(said_locked(&mut session, &mut peer));

    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert!(!said_locked(&mut session, &mut peer));
}

#[test]
fn with_every_screen_off_the_session_is_locked_without_a_frame_being_drawn() {
    let config = "idle: { screen_off: 60 }\n";
    // Off only once they are to be, and the backend says it has turned
    // them off.
    let mut session = Session::with_config(&[("config.yaml", config)]);
    let mut locker = session.connect();
    session.compositor_mut().screens_turned_off();
    let _lock = locker.lock();
    session.roundtrip(&mut locker);
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [], "on, and not shown");

    let mut session = Session::with_config(&[("config.yaml", config)]);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    let mut locker = session.connect();
    session.advance(Duration::from_secs(61));
    assert!(!session.compositor().screens_on());
    session.compositor_mut().screens_turned_off();
    let lock = locker.lock();
    session.roundtrip(&mut locker);
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [Event::Locked]);
    assert!(said_locked(&mut session, &mut peer));
    // And they stay off while nobody is there.
    session.advance(Duration::from_secs(1));
    assert!(said_locked(&mut session, &mut peer));
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);

    // Back on, a frame has to be shown first.
    session
        .compositor_mut()
        .input(Input::Motion { x: 1.0, y: 1.0 }, 0);
    session.step();
    assert!(session.compositor().screens_on());
    let lock = locker.lock();
    session.roundtrip(&mut locker);
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [], "not until it is shown");
    assert!(!said_locked(&mut session, &mut peer));
    drop(lock);
}

/// A session with a focused application window and the pointer over it.
fn busy() -> (Session, Client) {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.roundtrip(&mut app);
    app.take_events();
    (session, app)
}

#[test]
fn a_locker_is_told_the_session_is_locked_only_once_nothing_of_it_shows() {
    let (mut session, _app) = busy();
    assert_eq!(session.draw().at(50, 50), RED);
    assert!(!session.compositor().is_locked());

    let mut locker = session.connect();
    let lock = locker.lock();
    session.roundtrip(&mut locker);
    assert!(session.compositor().is_locked());
    assert_eq!(locker.take_events(), [], "not told yet");

    // A frame being shown is not enough if it was drawn before locking.
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [], "the window is still on screen");

    let picture = session.draw();
    assert_eq!(picture.at(50, 50), BLACK, "where the window was");
    assert_eq!(picture.at(400, 400), BLACK, "where the desktop was");
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [Event::Locked]);

    // It is told once.
    show_frame(&mut session);
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), []);
    drop(lock);
}

#[test]
fn a_locked_frame_that_failed_to_draw_is_not_taken_as_shown() {
    let (mut session, _app) = busy();
    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);

    // A frame that failed may leave the last of the session on the screen.
    assert!(session.fail_to_draw_on(0));
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(
        !locker.take_events().contains(&Event::Locked),
        "the window may still be on the screen"
    );

    show_frame(&mut session);
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [Event::Locked]);
    drop(lock);
}

#[test]
fn a_locked_frame_the_screen_refused_is_not_taken_as_shown() {
    let (mut session, _app) = busy();
    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);

    // Drawn, and then refused by the card, as when another virtual
    // terminal took the screen a moment before we were told: what the
    // screen shows is still the session.
    assert_eq!(session.draw().at(50, 50), GREEN);
    let output = session.output();
    session.compositor_mut().not_shown(&output);
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(
        !locker.take_events().contains(&Event::Locked),
        "the window may still be on the screen"
    );

    show_frame(&mut session);
    session.roundtrip(&mut locker);
    assert_eq!(locker.take_events(), [Event::Locked]);
    drop(lock);
}

#[test]
fn the_lockers_surface_covers_the_screen_and_is_all_that_is_drawn() {
    let mut session = Session::with_config(&[("theme.css", ":root { --accent: nope; }\n")]);
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    session.compositor_mut().perform(&Action::ShowMenu);
    session.settle();
    assert_ne!(session.draw().at(WIDTH - 20, 20), BACKGROUND, "a notice");

    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    let size = Event::LockSize(WIDTH.unsigned_abs(), HEIGHT.unsigned_abs());
    assert!(
        locker.take_events().contains(&size),
        "told to fill the screen"
    );
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    locker.request_frame(&surface);
    session.roundtrip(&mut locker);

    let picture = session.draw();
    for (x, y) in [(50, 50), (WIDTH - 20, 20), (5, 5), (WIDTH - 1, HEIGHT - 1)] {
        assert_eq!(picture.at(x, y), GREEN, "at {x}, {y}");
    }
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    let events = locker.take_events();
    assert!(events.contains(&Event::Locked), "{events:?}");
    assert!(events.contains(&Event::FrameDone), "it can animate");

    // Unlocked, the session is as it was, less the menu.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert!(!session.compositor().is_locked());
    let picture = session.draw();
    assert_eq!(picture.at(50, 50), RED);
    assert_ne!(picture.at(WIDTH - 20, 20), BACKGROUND, "the notice");
    assert_eq!(picture.at(300, 300), BACKGROUND, "no menu");
}

#[test]
fn the_keyboard_reaches_only_the_locker() {
    let (mut session, mut app) = busy();
    let (mut locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    assert!(app.take_events().contains(&Event::KeyboardLeave));
    locker.take_events();

    tap(&mut session, key::A);
    session.roundtrip(&mut app);
    session.roundtrip(&mut locker);
    assert_eq!(keys(&app.take_events()), 0, "the application hears nothing");
    assert_eq!(keys(&locker.take_events()), 2, "a press and a release");

    // Key bindings are the session's, and are not acted on.
    press(&mut session, key::SUPER, true);
    tap(&mut session, key::TWO);
    press(&mut session, key::SUPER, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    session.roundtrip(&mut locker);
    assert_eq!(
        keys(&locker.take_events()),
        4,
        "they are typed at the locker"
    );

    // Unlocked, the keyboard is handed back half a second after.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.advance(Duration::from_millis(500));
    session.roundtrip(&mut app);
    assert!(app.take_events().contains(&Event::KeyboardEnter));
    press(&mut session, key::SUPER, true);
    tap(&mut session, key::TWO);
    press(&mut session, key::SUPER, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
}

#[test]
fn the_key_for_the_next_layout_changes_it_behind_the_lock_and_is_not_typed() {
    // A password in another layout than the one typed with cannot be
    // typed without it (#180, finding 9). Caps Lock is bound to it too,
    // a modifier, which no binding is acted on by, locked or not.
    let layouts = ("config.yaml", "keyboard: { layout: 'us,de' }\n");
    let bound = "bindings:\n  \
                 - { keys: Super+space, action: next_layout }\n  \
                 - { keys: Caps_Lock, action: next_layout }\n  \
                 - { keys: Super+t, action: show_desktop }\n";
    let mut session = Session::with_config(&[layouts, ("keys.yaml", bound)]);
    assert_eq!(session.compositor().problems(), [] as [&str; 0]);
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let (mut locker, _lock, _surface) = lock(&mut session);
    session.roundtrip(&mut locker);
    locker.take_events();
    assert_eq!(locker.state.layout, 0);
    let chord = |session: &mut Session, code| {
        press(session, key::SUPER, true);
        tap(session, code);
        press(session, key::SUPER, false);
    };
    chord(&mut session, key::SPACE);
    session.roundtrip(&mut locker);
    assert_eq!(locker.state.layout, 1, "the next is typed with");
    assert_eq!(
        keys(&locker.take_events()),
        2,
        "Super went down and up at the locker, and the key did neither"
    );
    chord(&mut session, key::SPACE);
    session.roundtrip(&mut locker);
    assert_eq!(locker.state.layout, 0, "and after the last, the first");
    locker.take_events();
    // The same key alone is the locker's, as a space in a password is;
    // and so is a modifier, whatever is bound to it.
    for code in [key::SPACE, key::CAPS_LOCK] {
        tap(&mut session, code);
        session.roundtrip(&mut locker);
        assert_eq!(keys(&locker.take_events()), 2, "{code:?} is typed");
        assert_eq!(locker.state.layout, 0, "{code:?} changes nothing");
    }
    // No other binding is acted on, and none reaches the session.
    chord(&mut session, key::T);
    session.roundtrip(&mut locker);
    session.roundtrip(&mut app);
    assert!(!session.compositor().desktop().showing_desktop());
    assert_eq!(keys(&locker.take_events()), 4, "typed at the locker");
    assert_eq!(keys(&app.take_events()), 0, "the session hears nothing");
}

#[test]
fn the_pointer_reaches_only_the_locker() {
    let (mut session, mut app) = busy();
    session.open(&mut app, "behind", (200, 100), BLUE);
    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 0);
    session.roundtrip(&mut app);
    let (mut locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    assert!(app.take_events().contains(&Event::PointerLeave));
    locker.take_events();

    let input = |session: &mut Session, input| session.compositor_mut().input(input, 0);
    input(&mut session, Input::Motion { x: 60.0, y: 40.0 });
    input(
        &mut session,
        Input::Button {
            button: LEFT_BUTTON,
            pressed: true,
        },
    );
    input(
        &mut session,
        Input::Button {
            button: LEFT_BUTTON,
            pressed: false,
        },
    );
    input(
        &mut session,
        Input::Scroll {
            horizontal: 0.0,
            vertical: 15.0,
        },
    );
    // Nowhere near a window: this would open the root menu.
    input(
        &mut session,
        Input::MotionBy {
            dx: 400.0,
            dy: 300.0,
            raw_dx: 400.0,
            raw_dy: 300.0,
        },
    );
    input(
        &mut session,
        Input::Button {
            button: RIGHT_BUTTON,
            pressed: true,
        },
    );
    session.roundtrip(&mut app);
    session.roundtrip(&mut locker);

    assert_eq!(app.take_events(), [], "the application hears nothing");
    let events = locker.take_events();
    assert!(
        events.contains(&Event::PointerEnter { x: 60.0, y: 40.0 }),
        "{events:?}"
    );
    assert!(events.contains(&Event::PointerMotion { x: 460.0, y: 340.0 }));
    let button = |pressed| Event::PointerButton {
        button: LEFT_BUTTON,
        pressed,
    };
    assert!(events.contains(&button(true)) && events.contains(&button(false)));
    let scroll = Event::PointerScroll {
        vertical: true,
        value: 15.0,
    };
    assert!(events.contains(&scroll), "{events:?}");
    assert_eq!(
        session.draw().at(500, 400),
        GREEN,
        "no menu over the locker"
    );

    input(
        &mut session,
        Input::Button {
            button: RIGHT_BUTTON,
            pressed: false,
        },
    );
    input(&mut session, Input::Motion { x: 60.0, y: 60.0 });
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.roundtrip(&mut app);
    assert_eq!(session.draw().at(500, 400), BACKGROUND, "nor once unlocked");
    assert!(
        app.take_events()
            .iter()
            .any(|event| matches!(event, Event::PointerEnter { .. })),
        "the window under the pointer has it again"
    );
}

#[test]
fn switching_virtual_terminal_still_works() {
    let (mut session, _app) = busy();
    let (mut locker, _lock, _surface) = lock(&mut session);
    locker.take_events();

    press(&mut session, key::CONTROL, true);
    press(&mut session, key::ALT, true);
    tap(&mut session, key::F2);
    press(&mut session, key::ALT, false);
    press(&mut session, key::CONTROL, false);
    session.roundtrip(&mut locker);

    assert_eq!(session.compositor_mut().take_terminal_switch(), Some(2));
    assert_eq!(session.compositor_mut().take_terminal_switch(), None);
    let f2 = key::F2.raw() - 8;
    let heard = locker.take_events();
    assert!(
        !heard
            .iter()
            .any(|event| matches!(event, Event::Key { code, .. } if *code == f2)),
        "kept from the locker: {heard:?}"
    );
}

#[test]
fn a_second_locker_is_refused_and_cannot_show_anything() {
    let (mut session, _app) = busy();
    let (mut locker, lock, _surface) = lock(&mut session);

    let mut intruder = session.connect();
    let refused = intruder.lock();
    session.roundtrip(&mut intruder);
    assert_eq!(intruder.take_events(), [Event::LockRefused]);

    // It still has an object to ask for a surface with.
    intruder.lock_surface(&refused);
    session.roundtrip(&mut intruder);
    assert_eq!(
        intruder.take_events(),
        [],
        "never told a size, so cannot draw"
    );
    assert_eq!(session.draw().at(50, 50), GREEN, "the locker's own surface");

    // Nor once the session is unlocked.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert!(!session.compositor().is_locked());
    intruder.lock_surface(&refused);
    session.roundtrip(&mut intruder);
    assert_eq!(intruder.take_events(), []);
    assert_eq!(session.draw().at(50, 50), RED);
}

#[test]
fn a_session_stays_locked_when_its_locker_dies_until_another_takes_over() {
    let (mut session, mut app) = busy();
    let (locker, lock, surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    drop((lock, surface, locker));
    session.eventually(|session| session.draw().at(50, 50) == BLACK);
    assert!(session.compositor().is_locked());

    tap(&mut session, key::A);
    session
        .compositor_mut()
        .input(Input::Motion { x: 60.0, y: 60.0 }, 0);
    session.roundtrip(&mut app);
    assert_eq!(app.take_events(), [], "still out of reach");

    // The dead locker's hold is gone, so a new one is accepted.
    let (mut locker, lock, _surface) = lock_again(&mut session);
    assert_eq!(session.draw().at(50, 50), GREEN);
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert!(!session.compositor().is_locked());
    assert_eq!(session.draw().at(50, 50), RED);
}

/// As [`lock`], under a name that reads better the second time.
fn lock_again(session: &mut Session) -> (Client, ExtSessionLockV1, WlSurface) {
    lock(session)
}

#[test]
fn the_lockers_surface_follows_the_size_and_scale_of_the_screen() {
    let (mut session, _app) = busy();
    // Before the locker has a surface there is nothing to tell.
    let mut locker = session.connect();
    let lock = locker.lock();
    session.roundtrip(&mut locker);
    session.resize_output((800, 600));
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::LockSize(800, 600)));

    session.resize_output((WIDTH, HEIGHT));
    session.suggest_scale(Scale::new(2.0));
    session.roundtrip(&mut locker);
    session.roundtrip(&mut locker);
    let half = Event::LockSize(WIDTH.unsigned_abs() / 2, HEIGHT.unsigned_abs() / 2);
    assert_eq!(locker.take_events().last(), Some(&half));
    assert_eq!(locker.state.told.buffer_scale, Some(2), "and at what scale");

    locker.fill(&surface, (WIDTH / 2, HEIGHT / 2), GREEN);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(WIDTH - 10, HEIGHT - 10), GREEN);
}

#[test]
fn a_drag_does_not_survive_being_locked() {
    let mut session = Session::new();
    let mut app = session.connect();
    session.open_decorated(&mut app, "app", (200, 100), RED);
    let origin = |session: &Session| {
        let frame = session.compositor().desktop().frames().next().unwrap();
        frame.geometry.origin
    };
    let before = origin(&session);

    // Take hold of the titlebar, then lock with the button still down.
    session
        .compositor_mut()
        .input(Input::Motion { x: 100.0, y: 14.0 }, 0);
    let hold = Input::Button {
        button: LEFT_BUTTON,
        pressed: true,
    };
    session.compositor_mut().input(hold, 0);
    let (mut locker, lock, _surface) = lock(&mut session);
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 0);
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session
        .compositor_mut()
        .input(Input::Motion { x: 350.0, y: 250.0 }, 0);

    assert_eq!(origin(&session), before, "the frame was not carried along");
}

#[test]
fn the_pointer_is_drawn_over_the_locker_as_the_locker_asks() {
    use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

    const YELLOW: u32 = 0xffff_ff00;
    let (mut session, _app) = busy();
    let themes = session.install_cursors("default", &[("default", 8, BLUE), ("text", 8, YELLOW)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let (mut locker, _lock, _surface) = lock(&mut session);

    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 0);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(303, 203), BLUE, "the ordinary pointer");
    assert_eq!(
        session.draw().at(320, 203),
        GREEN,
        "on the locker's surface"
    );

    locker.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut locker);
    session.step();
    assert_eq!(session.draw().at(303, 203), YELLOW);
}

/// A session as `config` has it, with a stand-in in `directory` for what
/// watches over it, which notes what it is asked to do; and where it notes
/// that.
fn watched(config: &str, directory: &std::path::Path) -> (Session, std::path::PathBuf) {
    let asked = directory.join("asked");
    let program = directory.join("omorfos-session");
    let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\n", asked.display());
    crate::common::runnable(&program, &script);
    let mut session = Session::with_config(&[("config.yaml", config)]);
    session.compositor_mut().set_session(&program);
    session.step();
    (session, asked)
}

#[test]
fn what_the_configuration_names_is_forgotten_as_the_session_locks() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, asked) = watched("lock: { forget: [ssh, gpg] }\n", directory.path());
    let said = || std::fs::read_to_string(&asked).unwrap_or_default();
    assert_eq!(said(), "", "nothing while it is not locked");
    let _locked = lock(&mut session);
    session.eventually(|_| said() == "forget ssh gpg\n");
}

#[test]
fn nothing_is_forgotten_as_the_session_locks_unless_it_is_named() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, asked) = watched("{}\n", directory.path());
    let _locked = lock(&mut session);
    crate::idle::a_moment();
    session.step();
    assert_eq!(std::fs::read_to_string(&asked).unwrap_or_default(), "");
}

/// Whether the compositor says, to those that ask it, that what the
/// locker shows is covered on every screen.
#[track_caller]
fn said_veiled(session: &mut Session, peer: &mut omorfos_ipc::Client) -> bool {
    let veiled = match session.ask(peer, &omorfos_ipc::Request::State) {
        omorfos_ipc::Reply::State(state) => state.veiled,
        other => unreachable!("expected the state, got {other:?}"),
    };
    // Said alike when only the lock is asked, as `omorfos-session` asks.
    let alone = session.ask(peer, &omorfos_ipc::Request::LockState);
    let alone = alone.into_lock().map(|lock| lock.veiled);
    assert_eq!(
        alone,
        Some(veiled),
        "the lock alone says it as the state does"
    );
    veiled
}

/// Tells the compositor that the machine is about to sleep, or has woken,
/// as `omorfos-session` does.
#[track_caller]
fn sleeping(session: &mut Session, peer: &mut omorfos_ipc::Client, sleeping: bool) {
    let told = omorfos_ipc::Request::Sleeping { sleeping };
    assert_eq!(session.ask(peer, &told), omorfos_ipc::Reply::Done);
}

#[test]
fn as_the_machine_sleeps_the_locker_is_covered_until_it_draws_after_waking() {
    let (mut session, mut app) = busy();
    let (mut locker, _lock, surface) = lock(&mut session);
    // A surface of the locker's own under its lock surface.
    let child = locker.subsurface(&surface, (0, 0), (20, 20), GREEN);
    session.roundtrip(&mut locker);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    assert!(!said_veiled(&mut session, &mut peer));
    locker.request_frame(&surface);
    session.roundtrip(&mut locker);
    locker.take_events();

    sleeping(&mut session, &mut peer, true);
    // A frame shown that was drawn before is not one of black.
    session.send_frames(Duration::from_millis(16));
    assert!(
        !said_veiled(&mut session, &mut peer),
        "what the locker drew is still on the screen"
    );
    let picture = session.draw();
    for (x, y) in [(50, 50), (WIDTH - 20, 20), (WIDTH - 1, HEIGHT - 1)] {
        assert_eq!(picture.at(x, y), BLACK, "at {x}, {y}");
    }
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(said_veiled(&mut session, &mut peer));
    let events = locker.take_events();
    assert!(
        events.contains(&Event::FrameDone),
        "it still draws: {events:?}"
    );
    sleeping(&mut session, &mut peer, true);
    assert!(said_veiled(&mut session, &mut peer), "told twice, still so");

    // Woken, it stays covered until the locker acknowledges the fresh
    // post-wake configure and then commits its lock surface: a frame
    // already in flight before the configure arrived must not lift the
    // cover (#353).
    sleeping(&mut session, &mut peer, false);
    assert!(!said_veiled(&mut session, &mut peer));
    // Another program drawing is not the locker.
    session.open(&mut app, "other", (100, 100), BLUE);
    assert_eq!(session.draw().at(50, 50), BLACK);
    // Committed before the locker has received and acknowledged the
    // post-wake configure: stays covered, while the roundtrip delivers and
    // acknowledges the post-wake configure.
    locker.fill(&surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert_eq!(
        session.draw().at(50, 50),
        BLACK,
        "pre-ack commit must not lift the veil"
    );
    assert!(
        locker.take_events().contains(&Event::LockSize(
            WIDTH.unsigned_abs(),
            HEIGHT.unsigned_abs()
        )),
        "compositor sent a fresh post-wake configure"
    );
    // Acknowledged, and nothing committed: still covered.
    assert_eq!(
        session.draw().at(50, 50),
        BLACK,
        "an ack alone lifts nothing"
    );
    // The surface under the lock surface, committed: not the lock surface
    // drawing, and still covered.
    locker.fill(&child, (20, 20), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(
        session.draw().at(50, 50),
        BLACK,
        "a child's commit lifts nothing"
    );
    // The lock surface committed after the acknowledgement, though with the
    // buffer it had: the locker has answered, and is shown (ADR 127 promises
    // an answer to the configure, not fresh pixels).
    surface.commit();
    session.roundtrip(&mut locker);
    let picture = session.draw();
    assert_eq!(
        picture.at(50, 50),
        RED,
        "the lock surface's own commit lifts it"
    );
    assert_eq!(picture.at(10, 10), BLUE, "with what it holds");
}

/// Has the compositor tell how long the machine has slept by what is
/// returned, in milliseconds, which starts at none.
fn asleep(session: &mut Session) -> Arc<AtomicU64> {
    let slept = Arc::new(AtomicU64::new(0));
    session.compositor_mut().time_asleep_by(Arc::clone(&slept));
    slept
}

#[test]
fn a_locker_that_draws_after_waking_is_shown_before_the_session_says_it_woke() {
    let mut session = Session::new();
    let slept = asleep(&mut session);
    let (mut locker, _lock, surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    // Woken without having slept, nothing is covered.
    sleeping(&mut session, &mut peer, false);
    assert_eq!(session.draw().at(50, 50), GREEN);

    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    assert!(said_veiled(&mut session, &mut peer));
    // Woken, the locker commits before what says it woke has come: the
    // first commit may still be from before the sleep, so the compositor
    // sends a fresh post-wake configure and keeps the cover down until the
    // lock surface is committed after acknowledging it (#353), still before
    // `sleeping(false)`.
    slept.fetch_add(60_000, Ordering::Relaxed);
    locker.fill(&surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert_eq!(
        session.draw().at(50, 50),
        BLACK,
        "first post-sleep commit before configure ack stays covered"
    );
    locker.fill(&surface, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE);
    sleeping(&mut session, &mut peer, false);
    assert_eq!(session.draw().at(50, 50), BLUE);
}

#[test]
fn what_the_locker_draws_before_the_machine_sleeps_stays_covered_on_waking() {
    let mut session = Session::new();
    let slept = asleep(&mut session);
    let (mut locker, _lock, surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    // It slept for an hour before, which counts for nothing now.
    slept.fetch_add(3_600_000, Ordering::Relaxed);
    sleeping(&mut session, &mut peer, true);
    // Drawn before a frame of black has been shown, and after: as its
    // cursor blinks, with the time the machine goes to sleep at.
    locker.fill(&surface, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    show_frame(&mut session);
    // Less than a sleep is the moment between reading two clocks.
    slept.fetch_add(500, Ordering::Relaxed);
    locker.fill(&surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLACK);

    // Woken, a commit queued before the post-wake configure is acknowledged
    // stays covered; once the locker acknowledges it and commits a fresh
    // buffer, the cover lifts (#353).
    slept.fetch_add(60_000, Ordering::Relaxed);
    sleeping(&mut session, &mut peer, false);
    assert_eq!(session.draw().at(50, 50), BLACK);
    locker.fill(&surface, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLACK);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), GREEN);
}

#[test]
fn a_machine_put_to_sleep_again_before_the_locker_drew_is_let_sleep_at_once() {
    let mut session = Session::new();
    let _slept = asleep(&mut session);
    let (_locker, _lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    sleeping(&mut session, &mut peer, false);
    assert!(!said_veiled(&mut session, &mut peer));

    // Black is still on every screen, as the locker has not drawn.
    sleeping(&mut session, &mut peer, true);
    assert!(said_veiled(&mut session, &mut peer));
    assert_eq!(session.draw().at(50, 50), BLACK);
}

#[test]
fn a_sleep_put_off_before_the_locker_was_covered_is_covered_anew() {
    let mut session = Session::new();
    let (_locker, _lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    // Put off by logind before any frame of black was shown.
    sleeping(&mut session, &mut peer, true);
    sleeping(&mut session, &mut peer, false);
    sleeping(&mut session, &mut peer, true);
    assert!(
        !said_veiled(&mut session, &mut peer),
        "what the locker drew is still on the screen"
    );
    show_frame(&mut session);
    assert!(said_veiled(&mut session, &mut peer));
}

#[test]
fn with_every_screen_off_the_locker_is_covered_without_a_frame_being_drawn() {
    let config = "idle: { screen_off: 60 }\n";
    let mut session = Session::with_config(&[("config.yaml", config)]);
    let (_locker, _lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    session.advance(Duration::from_secs(61));
    session.compositor_mut().screens_turned_off();
    sleeping(&mut session, &mut peer, true);
    assert!(said_veiled(&mut session, &mut peer));
    // Back on, the first frame is drawn covered.
    session
        .compositor_mut()
        .input(Input::Motion { x: 1.0, y: 1.0 }, 0);
    session.step();
    assert_eq!(session.draw().at(50, 50), BLACK);
}

#[test]
fn a_session_not_locked_is_not_covered_as_the_machine_sleeps() {
    // With nothing named to lock it again, an unlock as the machine sleeps
    // is let through (ADR 127, addendum of 8 December).
    let mut session = Session::with_config(&[("config.yaml", "locker: null\n")]);
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    assert_eq!(session.draw().at(50, 50), RED);
    assert!(!said_veiled(&mut session, &mut peer));

    // Nor once it is locked after.
    let (mut locker, lock, _surface) = lock(&mut session);
    assert_eq!(session.draw().at(50, 50), GREEN);
    assert!(!said_veiled(&mut session, &mut peer));

    // Covered, it is uncovered with the lock.
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    assert!(said_veiled(&mut session, &mut peer));
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert!(!said_veiled(&mut session, &mut peer));
    assert_eq!(session.draw().at(50, 50), RED);
}

/// A session whose locker, when started, adds a line to the file at what
/// is returned, with a window under the pointer.
fn busy_with_locker(directory: &tempfile::TempDir) -> (Session, Client, std::path::PathBuf) {
    let started = directory.path().join("started");
    let config = format!(
        "locker: [sh, -c, 'echo started >> \"$0\"; exec sleep 5', '{}']\n",
        started.display()
    );
    let mut session = Session::with_config(&[("config.yaml", &config)]);
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.roundtrip(&mut app);
    app.take_events();
    (session, app, started)
}

#[test]
fn a_session_unlocked_as_the_machine_goes_to_sleep_stays_locked_until_it_has_woken() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, mut app, started) = busy_with_locker(&directory);
    let (locker, lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);

    // Unlocked after the sleep was let go: the machine may sleep at any
    // moment, before any locker started now could lock it.
    unlocked(&mut session, (locker, lock));
    assert!(session.compositor().is_locked(), "it would wake unlocked");
    assert_eq!(session.draw().at(50, 50), BLACK);
    tap(&mut session, key::A);
    assert_eq!(keyed(&mut session, &mut app), (false, false));
    session.eventually(|_| started.exists());

    // The locker started takes the lock, still covered as the machine
    // sleeps, and is shown once it draws after waking, in answer to the
    // configure sent it then (#353).
    let (mut locker, lock, surface) = lock_again(&mut session);
    assert_eq!(session.draw().at(50, 50), BLACK, "covered till woken");
    sleeping(&mut session, &mut peer, false);
    assert_eq!(session.draw().at(50, 50), BLACK, "covered till it answers");
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked(), "woken, it unlocks");
    assert_eq!(session.draw().at(50, 50), RED);
}

#[test]
fn a_locker_that_takes_the_lock_once_the_machine_has_woken_is_shown_once_it_has_answered() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let (locker, lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    unlocked(&mut session, (locker, lock));
    session.eventually(|_| started.exists());
    sleeping(&mut session, &mut peer, false);
    assert_eq!(session.draw().at(50, 50), BLACK, "held by none");

    // Taking the lock once woken, though what was before is still covered,
    // its first configure is the one it answers.
    let mut locker = session.connect_as(Roles::ALL.without(Roles::ASK));
    locker.state.unacked_lock_serials = Some(Vec::new());
    let lock = locker.lock();
    let (surface, role) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    let sent = sizes_sent(&mut locker);
    assert_eq!(sent.len(), 1);
    role.ack_configure(sent[0].0);
    session.roundtrip(&mut locker);
    assert_eq!(
        session.draw().at(50, 50),
        BLACK,
        "an ack alone lifts nothing"
    );
    locker.fill(&surface, sent[0].1, BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE, "not left black");
    assert!(!session.compositor().is_veiled());
}

#[test]
fn a_session_unlocked_as_the_machine_goes_to_sleep_with_nothing_to_lock_it_again_unlocks() {
    // Else it would stay black with nothing that could unlock it.
    let mut session = Session::with_config(&[("config.yaml", "locker: null\n")]);
    let (locker, lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
}

#[test]
fn a_session_told_the_machine_slept_and_woke_unlocks_as_ever() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let (mut locker, lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    sleeping(&mut session, &mut peer, false);
    // Once the locker has heard it woke (#375).
    session.roundtrip(&mut locker);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
    assert_eq!(session.draw().at(50, 50), RED);
    // Nor is it told so before it was locked: unlocked, it stays so.
    sleeping(&mut session, &mut peer, true);
    let (locker, lock, _surface) = lock_again(&mut session);
    sleeping(&mut session, &mut peer, false);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
    // The one locker started is the one asked for now.
    lock_by_hand(&mut session, &mut peer);
    assert_eq!(
        starts(&mut session, &started),
        1,
        "a locker was started before"
    );
}

/// Locks the session as [`lock`] does, with a locker that from then on
/// acknowledges no configure until it is told to, and its lock surface.
fn lock_unanswering(
    session: &mut Session,
) -> (Client, ExtSessionLockV1, WlSurface, ExtSessionLockSurfaceV1) {
    let mut locker = session.connect_as(Roles::ALL.without(Roles::ASK));
    let lock = locker.lock();
    let (surface, role) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    show_frame(session);
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    locker.state.unacked_lock_serials = Some(Vec::new());
    (locker, lock, surface, role)
}

/// Puts the machine to sleep with the session covered, and wakes it.
fn slept_and_woke(session: &mut Session, peer: &mut omorfos_ipc::Client) {
    sleeping(session, peer, true);
    show_frame(session);
    sleeping(session, peer, false);
}

#[test]
fn an_unlock_handled_after_waking_before_the_locker_has_heard_of_it_leaves_the_session_locked() {
    // A password whose right answer was being taken in as the machine went
    // to sleep, with its unlock handled once it has woken.
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let (locker, lock, _surface, _role) = lock_unanswering(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    slept_and_woke(&mut session, &mut peer);
    unlocked(&mut session, (locker, lock));
    assert!(session.compositor().is_locked(), "it would wake unlocked");
    assert_eq!(session.draw().at(50, 50), BLACK);

    // The locker started takes the lock, answers the configure it is sent,
    // and unlocks as ever.
    let (mut locker, lock, surface) = lock_again(&mut session);
    locker.fill(&surface, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
    assert_eq!(session.draw().at(50, 50), RED);
    assert_eq!(starts(&mut session, &started), 1, "started once");
}

#[test]
fn an_acknowledgement_from_before_the_sleep_does_not_let_an_unlock_after_it_through() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let (mut locker, lock, _surface, role) = lock_unanswering(&mut session);
    session.resize_output((800, 600));
    session.roundtrip(&mut locker);
    let before = sizes_sent(&mut locker);
    assert_eq!(before.len(), 1);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    slept_and_woke(&mut session, &mut peer);
    role.ack_configure(before[0].0);
    unlocked(&mut session, (locker, lock));
    assert!(session.compositor().is_locked());
    assert_eq!(starts(&mut session, &started), 1);
}

#[test]
fn an_unlock_after_the_locker_acknowledges_the_wake_unlocks_though_it_has_not_drawn() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let (mut locker, lock, _surface, role) = lock_unanswering(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    slept_and_woke(&mut session, &mut peer);
    session.roundtrip(&mut locker);
    let woken = sizes_sent(&mut locker);
    assert_eq!(woken.len(), 1);
    role.ack_configure(woken[0].0);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
    assert_eq!(session.draw().at(50, 50), RED);
    assert!(!started.exists(), "no locker started");
}

/// Whether a locker on two screens, woken, that acknowledges the configure
/// sent on waking on the first only, and has drawn there again if `drawn`,
/// unlocks: what it asks it asks in order, so once it has acknowledged one
/// configure sent on waking, it has heard the machine woke.
#[expect(clippy::unwrap_used, reason = "a setup that fails fails the test")]
fn answered_on_one_screen_of_two(drawn: bool) -> bool {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    session.add_output((WIDTH, HEIGHT));
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (here, role) = locker.lock_surface_pair(&lock, 0);
    let there = locker.lock_surface_on(&lock, 1);
    session.roundtrip(&mut locker);
    locker.fill(&here, (WIDTH, HEIGHT), GREEN);
    locker.fill(&there, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.draw_on(1);
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    locker.state.unacked_lock_serials = Some(Vec::new());
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    session.draw();
    session.draw_on(1);
    session.send_frames(Duration::from_millis(16));
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    let woken = sizes_sent(&mut locker);
    assert_eq!(woken.len(), 2, "one for each screen");
    role.ack_configure(woken[0].0);
    if drawn {
        // Shown again on the one screen, the other still covered.
        locker.fill(&here, woken[0].1, BLUE);
        session.roundtrip(&mut locker);
        assert_eq!(session.draw().at(50, 50), BLUE, "shown again here");
        assert!(session.compositor().is_veiled(), "the other is not");
    }
    unlocked(&mut session, (locker, lock));
    !session.compositor().is_locked() && !started.exists()
}

#[test]
fn an_acknowledgement_of_the_wake_on_one_screen_of_two_lets_the_unlock_after_it_through() {
    assert!(answered_on_one_screen_of_two(false));
}

#[test]
fn a_locker_that_has_drawn_again_on_one_screen_of_two_unlocks() {
    assert!(answered_on_one_screen_of_two(true));
}

#[test]
fn a_locker_that_answered_one_wake_is_refused_an_unlock_before_it_hears_of_the_next() {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, _started) = busy_with_locker(&directory);
    let (mut locker, lock, surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    slept_and_woke(&mut session, &mut peer);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE, "answered");
    slept_and_woke(&mut session, &mut peer);
    unlocked(&mut session, (locker, lock));
    assert!(session.compositor().is_locked());
}

#[test]
fn an_unlock_after_waking_before_the_locker_has_heard_of_it_with_nothing_to_lock_again_unlocks() {
    // Else it would stay black with nothing that could unlock it.
    let mut session = Session::with_config(&[("config.yaml", "locker: null\n")]);
    let (locker, lock, _surface, _role) = lock_unanswering(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    slept_and_woke(&mut session, &mut peer);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
}

#[test]
fn an_unlock_handled_once_the_machine_has_slept_stays_refused_until_it_is_said_to_have_woken() {
    // Made as the lid closed, it is handled once it is open again: the
    // machine went to sleep with it on its way, and is not to wake so.
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let slept = asleep(&mut session);
    let (locker, lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    slept.fetch_add(60_000, Ordering::Relaxed);
    unlocked(&mut session, (locker, lock));
    assert!(session.compositor().is_locked());
    assert_eq!(session.draw().at(50, 50), BLACK);
    let (locker, lock, _surface) = lock_again(&mut session);
    sleeping(&mut session, &mut peer, false);
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked());
    assert_eq!(session.draw().at(50, 50), RED);
    assert_eq!(
        starts(&mut session, &started),
        1,
        "only for the first unlock"
    );
}

/// Unlocks the session as the machine goes to sleep, once what says the
/// machine woke, written as `script`, has stopped for good, and the user
/// been told `told`; and returns what is then shown where the window is.
#[expect(clippy::unwrap_used, reason = "a setup that fails fails the test")]
fn unlocks_once_the_session_is_gone(script: &str, told: &str) -> u32 {
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, _started) = busy_with_locker(&directory);
    let (mut locker, lock, _surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    sleeping(&mut session, &mut peer, true);
    let program = directory.path().join("omorfos-session");
    crate::common::runnable(&program, script);
    session.compositor_mut().set_session(&program);
    session.compositor_mut().autostart();
    // Taken as woken, the locker is told as on any wake: waited for, and
    // not the word that it is gone, which the same program started to do
    // something else may have said first, as it finds the program gone
    // that the session's own has just taken away (#377). No time passes
    // for the compositor meanwhile: how often it starts something again
    // goes by the clock.
    let mut woken = false;
    for _ in 0..20_000 {
        session.roundtrip(&mut locker);
        let told = locker.take_events();
        if told
            .iter()
            .any(|event| matches!(event, Event::LockSize(..)))
        {
            woken = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(woken, "never taken as woken");
    let problems = session.compositor().problems().join("\n");
    assert!(problems.contains(told), "never told {told:?}");
    // Its unlock, once it has heard, is let through (#375).
    unlocked(&mut session, (locker, lock));
    assert!(!session.compositor().is_locked(), "still locked");
    session.draw().at(50, 50)
}

#[test]
fn with_what_says_the_machine_woke_given_up_on_the_session_unlocks_again() {
    // It keeps stopping: nothing is left to say the machine woke, and
    // every unlock would be refused for good.
    let shown = unlocks_once_the_session_is_gone("#!/bin/sh\nexit 1\n", "keeps stopping");
    assert_eq!(shown, RED, "the window is shown");
}

#[test]
fn with_what_says_the_machine_woke_not_found_again_the_session_unlocks_again() {
    // Gone from where it was, as an update may move it.
    let script = "#!/bin/sh\nrm \"$0\"\nexit 1\n";
    let shown = unlocks_once_the_session_is_gone(script, "omorfos-session");
    assert_eq!(shown, RED, "the window is shown");
}

/// Asks the compositor to lock the session, as a key bound to it does.
fn lock_by_hand(session: &mut Session, peer: &mut omorfos_ipc::Client) {
    let asked = omorfos_ipc::Request::Perform {
        action: serde_json::Value::from("lock"),
    };
    assert_eq!(session.ask(peer, &asked), omorfos_ipc::Reply::Done);
}

/// How many times a locker was started, once the last asked for has been:
/// those started before it have written by then.
fn starts(session: &mut Session, started: &std::path::Path) -> usize {
    let count = || {
        let written = std::fs::read_to_string(started).unwrap_or_default();
        written.lines().count()
    };
    session.eventually(|_| count() > 0);
    // One started before the last, but slower, is given time to show.
    std::thread::sleep(Duration::from_millis(100));
    count()
}

#[test]
fn asked_to_lock_a_session_a_locker_holds_starts_no_other() {
    // As a locker that took over from one that died is not yet told the
    // session is locked, `omorfos-session` sees an unlock, and asks.
    let directory = tempfile::TempDir::new().unwrap();
    let (mut session, _app, started) = busy_with_locker(&directory);
    let (locker, lock, surface) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    lock_by_hand(&mut session, &mut peer);
    // Held by nobody once the locker has died, one is started.
    drop((lock, surface, locker));
    session.eventually(|session| session.draw().at(50, 50) == BLACK);
    lock_by_hand(&mut session, &mut peer);
    assert_eq!(
        starts(&mut session, &started),
        1,
        "a second locker was started"
    );
}

#[test]
fn a_locker_that_unlocks_before_it_is_told_the_session_is_locked_unlocks_nothing() {
    // Until the locker is told the session is locked, what was on the
    // screen may still be; an unlock then is not one the protocol allows,
    // and the session stays locked.
    let (mut session, _app) = busy();
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    locker.flush();
    session.step();
    assert!(session.compositor().is_locked());
    lock.unlock_and_destroy();
    locker.flush();
    session.step();
    session.step();
    assert!(locker.receive().is_err(), "told it may not");
    assert!(
        session.compositor().is_locked(),
        "UNLOCKED: before the locker was told the session is locked"
    );
}

/// A program with `roles` asks to lock the session its locker holds, is
/// refused, and then asks to unlock with the object it was left: whether
/// the session is still locked, and what is shown where the window is.
fn unlocked_by_one_refused(roles: Roles) -> (bool, u32) {
    let (mut session, _app) = busy();
    let (_locker, _lock, _surface) = lock(&mut session);
    assert!(session.compositor().is_locked());
    let mut intruder = session.connect_as(roles);
    let refused = intruder.lock();
    session.roundtrip(&mut intruder);
    assert_eq!(intruder.take_events(), [Event::LockRefused], "refused");
    assert!(session.compositor().is_locked(), "still locked, refused");
    // With the object it was left, it asks to unlock.
    refused.unlock_and_destroy();
    intruder.flush();
    session.step();
    session.step();
    let locked = session.compositor().is_locked();
    (locked, session.draw().at(50, 50))
}

#[test]
fn an_ordinary_program_whose_lock_was_refused_cannot_unlock_the_session() {
    let (locked, shown) = unlocked_by_one_refused(Roles::NONE);
    assert!(
        locked,
        "UNLOCKED: a program with no role unlocked the session"
    );
    assert_eq!(shown, GREEN, "UNLOCKED: the session is shown");
}

#[test]
fn a_second_locker_that_was_refused_cannot_unlock_the_session() {
    let (locked, _shown) = unlocked_by_one_refused(Roles::LOCK);
    assert!(
        locked,
        "UNLOCKED: a second locker, refused, unlocked the session"
    );
}

/// Whether `app` was told of any key, or of having the keyboard again.
fn keyed(session: &mut Session, app: &mut Client) -> (bool, bool) {
    session.roundtrip(app);
    let told = app.take_events();
    let key = told.iter().any(|event| matches!(event, Event::Key { .. }));
    let entered = told.contains(&Event::KeyboardEnter);
    (key, entered)
}

/// The session is unlocked by its locker, as by a finger or a security key
/// that says yes, and the compositor takes its turn after.
fn unlocked(session: &mut Session, (mut locker, lock): (Client, ExtSessionLockV1)) {
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
}

/// Types some of a password at the lock screen of a session locked by a
/// locker with `roles`, which a finger then unlocks; the rest of it, and
/// Enter, are typed before whoever types has seen it go. Whether the window
/// under it was told of a key, or of having the keyboard, then, a moment
/// before half a second has gone by with no key, and once it has.
fn typed_as_a_finger_unlocks(roles: Roles) -> [(bool, bool); 3] {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock_as(&mut session, roles);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    // Nor is a binding acted on meanwhile.
    press(&mut session, key::SUPER, true);
    tap(&mut session, key::TWO);
    press(&mut session, key::SUPER, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    let typed = keyed(&mut session, &mut app);
    session.advance(Duration::from_millis(499));
    let before = keyed(&mut session, &mut app);
    session.advance(Duration::from_millis(1));
    [typed, before, keyed(&mut session, &mut app)]
}

#[test]
fn keys_typed_as_a_finger_unlocks_reach_no_window_until_half_a_second_with_none() {
    let roles = Roles::ALL.without(Roles::ASK);
    assert_eq!(
        typed_as_a_finger_unlocks(roles),
        [(false, false), (false, false), (false, true)],
        "the rest of the password was typed into the window, or it was never handed back"
    );
}

#[test]
fn a_locker_that_has_only_the_role_to_lock_is_held_to_the_same() {
    // As `swaylock` is, or any other locker that `locker` names: the
    // compositor knows nothing of how it was unlocked but that it was.
    assert_eq!(
        typed_as_a_finger_unlocks(Roles::LOCK),
        [(false, false), (false, false), (false, true)]
    );
}

#[test]
fn a_key_down_as_a_finger_unlocks_is_not_said_to_be_held_and_its_going_up_reaches_nothing() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    press(&mut session, key::A, true);
    session.step();
    unlocked(&mut session, (locker, lock));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "held back");
    // Down past the half second, and then let go.
    session.advance(Duration::from_secs(1));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "still down");
    press(&mut session, key::A, false);
    session.step();
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "its going up reached the window"
    );
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    assert!(
        app.state.held_on_enter.iter().all(Vec::is_empty),
        "the window is told a key of the password is held: {:?}",
        app.state.held_on_enter
    );
}

/// The evdev code of A, as a client is told it.
const A: u32 = key::A.raw() - 8;

#[test]
fn an_arrow_with_super_let_go_of_as_a_finger_unlocks_leaves_neither_it_nor_home_held() {
    // Super+Left reaches the window as Home, and its going up as Home's.
    let (mut session, mut app) = busy();
    press(&mut session, key::SUPER, true);
    press(&mut session, key::LEFT, true);
    session.step();
    session.roundtrip(&mut app);
    let home = Event::Key {
        code: key::HOME.raw() - 8,
        pressed: true,
    };
    assert!(app.take_events().contains(&home), "Home, pressed");
    let (locker, lock, _surface) = lock(&mut session);
    session.step();
    unlocked(&mut session, (locker, lock));
    // Both are let go of while the keyboard is held back.
    press(&mut session, key::LEFT, false);
    press(&mut session, key::SUPER, false);
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    assert!(
        app.state.held_on_enter.iter().all(Vec::is_empty),
        "the window is told Home is held: {:?}",
        app.state.held_on_enter
    );
    // Left alone is Left, pressed and let go of: not let go of as Home.
    tap(&mut session, key::LEFT);
    session.step();
    session.roundtrip(&mut app);
    let left = key::LEFT.raw() - 8;
    assert_eq!(
        app.take_events()
            .into_iter()
            .filter(|event| matches!(event, Event::Key { .. }))
            .collect::<Vec<_>>(),
        [
            Event::Key {
                code: left,
                pressed: true
            },
            Event::Key {
                code: left,
                pressed: false
            },
        ]
    );
}

#[test]
fn an_arrow_with_super_let_go_of_while_locked_leaves_neither_it_nor_home_held() {
    // Super+Left reaches the window as Home, and its going up as Home's.
    let (mut session, mut app) = busy();
    press(&mut session, key::SUPER, true);
    press(&mut session, key::LEFT, true);
    session.step();
    session.roundtrip(&mut app);
    let home = Event::Key {
        code: key::HOME.raw() - 8,
        pressed: true,
    };
    assert!(app.take_events().contains(&home), "Home, pressed");
    let (locker, lock, _surface) = lock(&mut session);
    session.step();
    // Both are let go of while the session is still locked (#332).
    press(&mut session, key::LEFT, false);
    press(&mut session, key::SUPER, false);
    session.step();
    unlocked(&mut session, (locker, lock));
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    assert!(
        app.state.held_on_enter.iter().all(Vec::is_empty),
        "the window is told Home is held: {:?}",
        app.state.held_on_enter
    );
    // Left alone is Left, pressed and let go of: not let go of as Home.
    tap(&mut session, key::LEFT);
    session.step();
    session.roundtrip(&mut app);
    let left = key::LEFT.raw() - 8;
    assert_eq!(
        app.take_events()
            .into_iter()
            .filter(|event| matches!(event, Event::Key { .. }))
            .collect::<Vec<_>>(),
        [
            Event::Key {
                code: left,
                pressed: true
            },
            Event::Key {
                code: left,
                pressed: false
            },
        ]
    );
}

#[test]
fn an_unlock_by_the_password_and_enter_holds_keys_typed_within_half_a_second() {
    // The compositor cannot see the lock screen's field, and every way of
    // guessing from the keys whether Enter unlocked it let some of a
    // password through: so an unlock by Enter holds the keyboard back as
    // any other does.
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock_as(&mut session, Roles::LOCK);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    assert_eq!(keyed(&mut session, &mut app), (false, false), "held back");
    session.advance(Duration::from_millis(499));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not yet");
    session.advance(Duration::from_millis(1));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, true),
        "half a second on"
    );
    tap(&mut session, key::A);
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn whatever_was_pressed_at_the_lock_screen_an_unlock_holds_the_keyboard_back() {
    let pressed: [&[_]; 6] = [
        &[],
        &[key::ESCAPE],
        &[key::A, key::ESCAPE, key::RETURN],
        &[key::A, key::BACKSPACE, key::RETURN],
        &[key::A, key::A, key::RETURN],
        &[key::SHIFT, key::RETURN],
    ];
    for keys in pressed {
        let (mut session, mut app) = busy();
        let (locker, lock, _surface) = lock(&mut session);
        for code in keys {
            tap(&mut session, *code);
        }
        session.step();
        unlocked(&mut session, (locker, lock));
        tap(&mut session, key::A);
        assert_eq!(
            keyed(&mut session, &mut app),
            (false, false),
            "TYPED: an unlock after {keys:?} handed the keyboard back at once"
        );
    }
}

#[test]
fn an_unlock_by_the_password_with_keys_still_down_holds_until_they_are_up_and_half_a_second_after()
{
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    // The last of the password rolled into Enter.
    press(&mut session, key::A, true);
    press(&mut session, key::RETURN, true);
    session.step();
    unlocked(&mut session, (locker, lock));
    assert_eq!(keyed(&mut session, &mut app), (false, false));
    press(&mut session, key::A, false);
    press(&mut session, key::RETURN, false);
    session.step();
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not at once");
    session.advance(Duration::from_millis(500));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, true),
        "half a second on"
    );
    assert!(
        app.state
            .held_on_enter
            .iter()
            .all(|held| !held.contains(&A)),
        "the window is told the last key of the password is held: {:?}",
        app.state.held_on_enter
    );
}

/// A prompt that asks for a secret, up, of a program with the role.
fn prompt(session: &mut Session) -> Client {
    prompt_up(session).0
}

/// The same, with its surface and the role that makes it a panel's, to be
/// taken down with.
fn prompt_up(session: &mut Session) -> (Client, WlSurface, ZwlrLayerSurfaceV1) {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };
    let mut asker = session.connect_as(Roles::ASK);
    let shape = crate::common::LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::empty(),
        size: (100, 50),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    };
    let (surface, role) = session.open_layer(&mut asker, &shape, (100, 50), BLUE);
    session.roundtrip(&mut asker);
    asker.take_events();
    (asker, surface, role)
}

#[test]
fn the_rest_of_a_password_typed_as_a_finger_unlocks_does_not_land_in_a_prompt_under_the_lock() {
    let (mut session, mut app) = busy();
    // A prompt for a secret is put up, and the session locks over it.
    let mut asker = prompt(&mut session);
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut asker);
    asker.take_events();
    asker.state.held_on_enter.clear();
    // Some of the password is typed at the lock screen; a finger unlocks;
    // the rest, and Enter, are typed before whoever types has seen it go.
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.roundtrip(&mut asker);
    let told = asker.take_events();
    let typed: Vec<&Event> = told
        .iter()
        .filter(|event| matches!(event, Event::Key { .. }))
        .collect();
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "nor the window"
    );
    assert!(
        typed.is_empty(),
        "LANDED: the rest of the password, and Enter, were typed into the prompt under the lock: \
         {typed:?}"
    );
    // Half a second on with no key, the prompt has the keyboard, told of
    // no key held, and what is typed then is its.
    session.advance(Duration::from_millis(500));
    session.roundtrip(&mut asker);
    assert!(asker.take_events().contains(&Event::KeyboardEnter));
    assert!(asker.state.held_on_enter.iter().all(Vec::is_empty));
    tap(&mut session, key::A);
    session.roundtrip(&mut asker);
    let typed = asker.take_events();
    assert!(typed.iter().any(|event| matches!(event, Event::Key { .. })));
}

#[test]
fn enter_to_wake_the_lock_screen_then_a_finger_does_not_hand_the_keyboard_back_at_once() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    // Enter, to wake the lock screen, with nothing typed; a finger unlocks
    // within the second; and the password is typed, by whoever has not seen
    // it go.
    tap(&mut session, key::RETURN);
    session.step();
    session.advance(Duration::from_millis(600));
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(100));
    tap(&mut session, key::A);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    let (key, _entered) = keyed(&mut session, &mut app);
    assert!(
        !key,
        "TYPED: the whole password, typed after Enter and a finger, reached the window"
    );
}

#[test]
fn a_locker_that_dies_mid_password_leaves_the_keys_to_nothing_and_the_next_is_held_to_the_same() {
    let (mut session, mut app) = busy();
    let (locker, lock, surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    drop((lock, surface, locker));
    session.eventually(|session| session.draw().at(50, 50) == BLACK);
    assert!(session.compositor().is_locked());
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "locked still"
    );
    // Another takes over, and a finger unlocks it more than a second on.
    let (locker, lock, _surface) = lock_again(&mut session);
    session.advance(Duration::from_secs(2));
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(
        !key && !entered,
        "TYPED: handed back at once after a locker died"
    );
}

#[test]
fn unlocked_and_locked_again_the_keys_are_the_lock_screens_and_a_finger_still_holds_them() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    // Locked again at once, within the half second.
    let (mut locker, lock, _surface) = lock_again(&mut session);
    locker.take_events();
    tap(&mut session, key::A);
    session.roundtrip(&mut locker);
    let at_lock = locker
        .take_events()
        .iter()
        .any(|event| matches!(event, Event::Key { .. }));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "not the window"
    );
    session.advance(Duration::from_secs(2));
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(at_lock, "the lock screen has the keyboard");
    assert!(
        !key && !entered,
        "TYPED: handed back at once after the second lock"
    );
}

#[test]
fn typing_begun_within_the_half_second_after_a_finger_unlock_is_dropped_while_it_goes_on() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    // Nobody types at the lock screen; a finger unlocks; a tenth of a second
    // on, ten keys, one every fifth of a second.
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(100));
    let mut reached = 0;
    for _ in 0..10 {
        tap(&mut session, key::A);
        session.step();
        if keyed(&mut session, &mut app).0 {
            reached += 1;
        }
        session.advance(Duration::from_millis(200));
    }
    assert_eq!(
        reached, 0,
        "by the rule, none do until half a second with none"
    );
}

/// Some of a password is typed at the lock screen, if `some`; a finger
/// unlocks; the next key is typed; a prompt that asks for a secret is put
/// up a tenth of a second on, while the keyboard is still held back; and
/// the rest of the password, and Enter, are typed. What the prompt was
/// told of keys.
fn typed_into_a_prompt_put_up_after_a_finger_unlocks(some: bool) -> Vec<Event> {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    if some {
        tap(&mut session, key::A);
        session.step();
    }
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "held from the window"
    );
    session.advance(Duration::from_millis(100));
    let mut asker = prompt(&mut session);
    asker.state.held_on_enter.clear();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.roundtrip(&mut asker);
    let told = asker.take_events();
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "nor the window"
    );
    told.into_iter()
        .filter(|event| matches!(event, Event::Key { .. }))
        .collect()
}

#[test]
fn the_rest_of_a_password_does_not_land_in_a_prompt_put_up_just_after_a_finger_unlocks() {
    let typed = typed_into_a_prompt_put_up_after_a_finger_unlocks(true);
    assert!(
        typed.is_empty(),
        "LANDED: the rest of the password, and Enter, in a prompt put up while the keyboard was \
         held back: {typed:?}"
    );
}

#[test]
fn a_password_begun_after_a_finger_unlocks_does_not_land_in_a_prompt_put_up_meanwhile() {
    let typed = typed_into_a_prompt_put_up_after_a_finger_unlocks(false);
    assert!(
        typed.is_empty(),
        "LANDED: a password, and Enter, in a prompt put up while the keyboard was held back: \
         {typed:?}"
    );
}

#[test]
fn a_prompt_put_up_after_a_finger_unlocks_and_half_a_second_with_no_key_has_the_keyboard() {
    // With nobody typing, a prompt put up after the hold is over has the
    // keyboard as ever.
    let (mut session, _app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(600));
    let mut asker = prompt(&mut session);
    tap(&mut session, key::A);
    session.roundtrip(&mut asker);
    let told = asker.take_events();
    assert!(
        told.iter().any(|event| matches!(event, Event::Key { .. })),
        "a prompt put up once the hold is over is typed into: {told:?}"
    );
}

#[test]
fn a_prompt_under_the_lock_withdrawn_during_the_hold_and_another_put_up_waits_too() {
    let (mut session, mut app) = busy();
    let (mut asker, surface, role) = prompt_up(&mut session);
    let (locker, lock, _surface) = lock(&mut session);
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    // The prompt under the lock goes, and another is put up, while the
    // keyboard is held back.
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut asker);
    let mut again = prompt(&mut session);
    again.state.held_on_enter.clear();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.roundtrip(&mut again);
    let told = again.take_events();
    assert!(
        !told.iter().any(|event| matches!(event, Event::Key { .. })),
        "LANDED: the rest of the password in a prompt put up in place of one under the lock: \
         {told:?}"
    );
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "nor the window"
    );
}

/// Presses and lets go of the pointer's first button.
fn click(session: &mut Session) {
    for pressed in [true, false] {
        session.compositor_mut().input(
            Input::Button {
                button: LEFT_BUTTON,
                pressed,
            },
            0,
        );
    }
}

/// Whether `client` is told of a key as T is typed.
fn types_into(session: &mut Session, client: &mut Client) -> bool {
    session.roundtrip(client);
    client.take_events();
    tap(session, key::T);
    session.step();
    session.roundtrip(client);
    let told = client.take_events();
    told.iter().any(|event| matches!(event, Event::Key { .. }))
}

/// A finger unlocks with nobody typing, or with something lying on a key
/// if `down`; and from a tenth of a second on a program has a prompt put
/// up and taken down, over and over, each up a quarter of a second and the
/// next a tenth after, for seven seconds, in which no key goes down or up.
/// Whether the prompt then up has the keyboard, and whether the window
/// has, the last prompt taken down and 600 ms gone by. That a click ends
/// the hold is `a_click_during_the_hold_after_an_unlock_ends_it`.
fn prompts_coming_and_going(down: bool) -> (bool, bool) {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    if down {
        press(&mut session, key::A, true);
        session.step();
    }
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(100));
    for _ in 0..20 {
        let (mut asker, surface, role) = prompt_up(&mut session);
        session.advance(Duration::from_millis(250));
        role.destroy();
        surface.destroy();
        session.roundtrip(&mut asker);
        session.advance(Duration::from_millis(100));
    }
    // Seven seconds on, another is up, and has been a quarter of a second.
    let (mut asker, surface, role) = prompt_up(&mut session);
    session.advance(Duration::from_millis(250));
    if down {
        press(&mut session, key::A, false);
        session.step();
        session.advance(Duration::from_millis(100));
    }
    let has = types_into(&mut session, &mut asker);
    assert!(
        !keyed(&mut session, &mut app).0,
        "TYPED: a key reached the window, a prompt being up"
    );
    // The program stopping.
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut asker);
    session.advance(Duration::from_millis(600));
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::T);
    let after = keyed(&mut session, &mut app).0;
    (has, after)
}

#[test]
fn prompts_put_up_and_taken_down_do_not_keep_the_keyboard_from_everything() {
    let (has, after) = prompts_coming_and_going(false);
    assert!(after, "the program stopping ends it");
    assert!(
        has,
        "KEPT: the keyboard was kept from everything, the prompts among them, for as long as prompts came and went"
    );
}

#[test]
fn a_key_lying_down_is_let_go_of_in_five_seconds_though_prompts_come_and_go() {
    let (has, after) = prompts_coming_and_going(true);
    assert!(after, "the program stopping ends it");
    assert!(
        has,
        "KEPT: a key down seven seconds was not let go of, prompts coming and going"
    );
}

#[test]
fn a_key_down_five_seconds_is_let_go_of_with_a_prompt_waiting_which_then_has_the_keyboard() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    // Something lies on a key as a finger unlocks, and a prompt is put up
    // a tenth of a second on.
    press(&mut session, key::A, true);
    session.step();
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(100));
    let mut asker = prompt(&mut session);
    asker.state.held_on_enter.clear();
    session.advance(Duration::from_millis(4899));
    session.roundtrip(&mut asker);
    let before = asker.take_events();
    let due = session.compositor().deadline();
    let wakes = due == Some(session.now + Duration::from_millis(1));
    session.advance(Duration::from_millis(1));
    session.roundtrip(&mut asker);
    let at = asker.take_events();
    let held = asker.state.held_on_enter.clone();
    assert!(
        !before.contains(&Event::KeyboardEnter),
        "not before five seconds"
    );
    assert!(
        wakes,
        "NOT DUE: nothing wakes the compositor to let the key go: {due:?}"
    );
    assert!(
        at.contains(&Event::KeyboardEnter),
        "NOT LET GO: the prompt does not have the keyboard after five seconds: {at:?}"
    );
    assert!(
        held.iter().all(Vec::is_empty),
        "TOLD: the prompt is told the key is held: {held:?}"
    );
    // Its going up is nobody's; typed again, it is the prompt's.
    press(&mut session, key::A, false);
    session.step();
    session.roundtrip(&mut asker);
    let up = asker.take_events();
    assert!(
        !up.iter().any(|event| matches!(event, Event::Key { .. })),
        "TOLD: of its going up: {up:?}"
    );
    assert!(types_into(&mut session, &mut asker), "typed into after");
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "never the window"
    );
}

#[test]
fn a_prompt_put_up_during_the_hold_has_the_keyboard_half_a_second_after_the_last_key_and_no_sooner()
{
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(100));
    let mut asker = prompt(&mut session);
    // Typing goes on a second and a half, a key every fifth of a second.
    let mut landed = 0;
    for _ in 0..8 {
        tap(&mut session, key::A);
        session.step();
        session.advance(Duration::from_millis(200));
        session.roundtrip(&mut asker);
        landed += keys(&asker.take_events());
    }
    session.advance(Duration::from_millis(250));
    session.roundtrip(&mut asker);
    let soon = asker.take_events();
    session.advance(Duration::from_millis(100));
    session.roundtrip(&mut asker);
    let then = asker.take_events();
    assert_eq!(
        landed, 0,
        "LANDED: keys typed while the keyboard was held back"
    );
    assert!(
        !soon.contains(&Event::KeyboardEnter),
        "not before half a second"
    );
    assert!(
        then.contains(&Event::KeyboardEnter),
        "NEVER: the prompt is not given the keyboard: {then:?}"
    );
    assert!(types_into(&mut session, &mut asker));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "never the window"
    );
}

#[test]
fn the_lock_come_again_over_a_prompt_that_waits_has_the_keyboard_and_a_finger_after_holds_it_again()
{
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(100));
    let mut asker = prompt(&mut session);
    // Locked again at once, over the prompt that waits.
    let (mut locker, lock, _surface) = lock_again(&mut session);
    locker.take_events();
    tap(&mut session, key::A);
    session.roundtrip(&mut locker);
    let at_lock = keys(&locker.take_events());
    session.roundtrip(&mut asker);
    let at_prompt = keys(&asker.take_events());
    // A finger unlocks again, mid-password, two seconds on.
    session.advance(Duration::from_secs(2));
    tap(&mut session, key::A);
    session.step();
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.roundtrip(&mut asker);
    let landed = keys(&asker.take_events());
    assert!(
        at_lock > 0 && at_prompt == 0,
        "the lock screen has the keyboard, not the prompt"
    );
    assert_eq!(
        landed, 0,
        "LANDED: the rest of the password, after the lock came again and went"
    );
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "nor the window"
    );
}

#[test]
fn a_prompt_put_up_as_the_last_key_of_the_password_is_still_down_is_not_told_it_is_held() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    // The last of the password rolled into Enter: both are down as the
    // password unlocks the session, and a prompt is put up before they
    // are up.
    press(&mut session, key::A, true);
    press(&mut session, key::RETURN, true);
    session.step();
    unlocked(&mut session, (locker, lock));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "the window waits for them to be up"
    );
    let (mut asker, _surface, _role) = prompt_up(&mut session);
    let held = asker.state.held_on_enter.clone();
    press(&mut session, key::A, false);
    press(&mut session, key::RETURN, false);
    session.step();
    session.roundtrip(&mut asker);
    let up = keys(&asker.take_events());
    assert!(
        held.iter().all(Vec::is_empty),
        "TOLD: the prompt is told the last key of the password is held: {held:?}"
    );
    assert_eq!(up, 0, "TOLD: of their going up");
}

#[test]
fn a_prompt_put_up_a_turn_after_another_was_answered_is_not_told_its_last_key_is_held() {
    let (mut session, _app) = busy();
    let (mut first, surface, role) = prompt_up(&mut session);
    // The last of a secret rolled into Enter, in the first; it is taken
    // down, answered; and another is put up before the keys are up.
    press(&mut session, key::A, true);
    press(&mut session, key::RETURN, true);
    session.step();
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut first);
    session.step();
    let (mut second, _surface, _role) = prompt_up(&mut session);
    let held = second.state.held_on_enter.clone();
    press(&mut session, key::A, false);
    press(&mut session, key::RETURN, false);
    session.step();
    session.roundtrip(&mut second);
    let up = keys(&second.take_events());
    assert!(
        held.iter().all(Vec::is_empty),
        "TOLD: the second prompt is told the last key of the first's secret is held: {held:?}"
    );
    assert_eq!(up, 0, "TOLD: of their going up");
}

#[test]
fn the_lock_come_again_during_the_hold_ends_it_and_its_own_unlock_holds_anew() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    tap(&mut session, key::A);
    session.step();
    // A finger unlocks, and the session is locked again at once, while the
    // keyboard is held back: that hold ends with it.
    unlocked(&mut session, (locker, lock));
    let (locker, lock, _surface) = lock_again(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    session.advance(Duration::from_millis(400));
    // Its own unlock holds the keyboard back half a second from then, not
    // from the first.
    unlocked(&mut session, (locker, lock));
    session.advance(Duration::from_millis(200));
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "TYPED: held back only as long as from the first unlock"
    );
    session.advance(Duration::from_millis(500));
    assert!(keyed(&mut session, &mut app).1, "half a second after");
}

/// A key of a secret is down in a prompt as the session locks over it; at
/// the lock screen other keys are held, Shift and then T, the first let go;
/// and more than five seconds on, a finger unlocks with Shift and T still
/// down. The session, the window, and the prompt waiting under the lock.
fn locked_over_a_prompt_with_keys_down() -> (Session, Client, Client) {
    let (mut session, mut app) = busy();
    let mut asker = prompt(&mut session);
    press(&mut session, key::A, true);
    session.step();
    let (locker, lock, _surface) = lock(&mut session);
    press(&mut session, key::SHIFT, true);
    press(&mut session, key::A, false);
    session.step();
    session.advance(Duration::from_secs(6));
    press(&mut session, key::T, true);
    session.step();
    session.roundtrip(&mut asker);
    asker.take_events();
    asker.state.held_on_enter.clear();
    session.roundtrip(&mut app);
    app.take_events();
    unlocked(&mut session, (locker, lock));
    (session, app, asker)
}

#[test]
fn keys_down_as_a_lock_over_a_prompt_goes_are_held_back_until_up_and_half_a_second_after() {
    let (mut session, mut app, mut asker) = locked_over_a_prompt_with_keys_down();
    session.advance(Duration::from_millis(300));
    press(&mut session, key::T, false);
    press(&mut session, key::SHIFT, false);
    session.step();
    session.advance(Duration::from_millis(499));
    session.roundtrip(&mut asker);
    let early = asker.take_events();
    assert!(
        !early.contains(&Event::KeyboardEnter),
        "GIVEN: the prompt had the keyboard before half a second with no key: {early:?}"
    );
    session.advance(Duration::from_millis(1));
    session.roundtrip(&mut asker);
    assert!(asker.take_events().contains(&Event::KeyboardEnter));
    assert!(
        asker.state.held_on_enter.iter().all(Vec::is_empty),
        "TOLD: of keys held: {:?}",
        asker.state.held_on_enter
    );
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "never the window"
    );
}

#[test]
fn keys_lying_down_as_a_lock_over_a_prompt_goes_are_let_go_five_seconds_from_the_unlock() {
    // Not five seconds from when the lock came over the prompt, with a key
    // down there, which was long before.
    let (mut session, mut app, mut asker) = locked_over_a_prompt_with_keys_down();
    session.advance(Duration::from_millis(4900));
    session.roundtrip(&mut asker);
    let early = asker.take_events();
    assert!(
        !early.contains(&Event::KeyboardEnter),
        "LET GO: keys down were let go of before five seconds from the unlock: {early:?}"
    );
    session.advance(Duration::from_millis(100));
    session.roundtrip(&mut asker);
    assert!(asker.take_events().contains(&Event::KeyboardEnter));
    assert!(asker.state.held_on_enter.iter().all(Vec::is_empty));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "never the window"
    );
}

#[test]
fn a_prompt_that_only_waited_withdrawn_in_the_turn_the_hold_ends_starts_no_other() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    unlocked(&mut session, (locker, lock));
    // A prompt is put up during the hold, and waits.
    session.advance(Duration::from_millis(100));
    let (asker, surface, role) = prompt_up(&mut session);
    session.roundtrip(&mut app);
    app.take_events();
    // It is withdrawn in the very turn the half second runs out.
    session.now += Duration::from_millis(400);
    role.destroy();
    surface.destroy();
    asker.flush();
    session.step();
    // The window has the keyboard, and the next key is its.
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "SWALLOWED: the prompt that only waited started another hold as it went"
    );
}

#[test]
fn a_click_during_the_hold_after_an_unlock_ends_it() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    unlocked(&mut session, (locker, lock));
    tap(&mut session, key::A);
    assert_eq!(keyed(&mut session, &mut app), (false, false), "held back");
    // Where the user means to type: a click, well within the half second.
    session.advance(Duration::from_millis(100));
    click(&mut session);
    session.step();
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "a click ends the hold after an unlock"
    );
}

#[test]
fn a_click_then_a_key_with_no_turn_between_reaches_the_window_clicked() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    unlocked(&mut session, (locker, lock));
    session.roundtrip(&mut app);
    app.take_events();
    // The window, clicked where the user means to type, and a key at once,
    // before the compositor takes another turn.
    click(&mut session);
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "the key went nowhere, the keyboard given to the window only at the next turn"
    );
}

#[test]
fn a_waiting_prompt_whose_screen_is_turned_off_in_the_turn_the_hold_ends_starts_no_other() {
    let (mut session, mut app) = busy();
    let (locker, lock, _surface) = lock(&mut session);
    let unlocking = session.now;
    unlocked(&mut session, (locker, lock));
    // A prompt is put up on a second screen while the keyboard is held
    // back, and waits.
    session.add_output((WIDTH, HEIGHT));
    let there = f64::from(WIDTH + 50);
    session
        .compositor_mut()
        .input(Input::Motion { x: there, y: 50.0 }, 0);
    let (mut asker, _surface, _role) = prompt_up(&mut session);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    // A key 1 ms after the unlock puts the end of the hold at 501 ms.
    session.now = unlocking + Duration::from_millis(1);
    tap(&mut session, key::A);
    session.step();
    // The configuration turns that screen off, read 350 ms after the
    // unlock, to be taken up 150 ms later, at 500 ms.
    session.now = unlocking + Duration::from_millis(350);
    session.write_config(
        "config.yaml",
        "outputs: [{ name: test-1, enabled: false }]\n",
    );
    let reload = unlocking + Duration::from_millis(500);
    for _ in 0..5000 {
        if session.compositor().deadline() == Some(reload) {
            break;
        }
        session.step();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        session.compositor().deadline(),
        Some(reload),
        "the change is read"
    );
    session.roundtrip(&mut app);
    app.take_events();
    // One turn, at 501 ms: the configuration is taken up, the prompt goes
    // with its screen, and the hold ends.
    session.now = unlocking + Duration::from_millis(501);
    session.step();
    session.roundtrip(&mut asker);
    assert!(
        asker.take_events().contains(&Event::LayerClosed),
        "the prompt went"
    );
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "SWALLOWED: the prompt that only waited started a hold as its screen went"
    );
}

/// Tries the next way the screens can stand, as the display key does.
fn next_screens(session: &mut Session) {
    session.compositor_mut().perform(&Action::NextScreens);
    session.step();
}

#[test]
fn a_waiting_prompt_whose_screen_goes_as_a_way_tried_runs_out_in_the_turn_the_hold_ends_starts_no_other()
 {
    // A window that has the keyboard, and a second screen plugged in
    // after: its program reads of the screen as it comes and binds it, a
    // turn for each, as one running does. One that read nothing while this
    // session's clock went on two minutes would bind a screen long
    // forgotten, and be ended for it (#323, ADR 15).
    let (mut session, mut app) = busy();
    let second = session.add_output((WIDTH, HEIGHT));
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    // The first screen alone is kept: the way to go back to.
    next_screens(&mut session);
    next_screens(&mut session);
    session.advance(Duration::from_millis(500));
    for code in [key::TAB, key::RETURN] {
        tap(&mut session, code);
        session.step();
        session.advance(Duration::from_millis(500));
    }
    assert!(
        session.compositor().area_of(&second).is_empty(),
        "kept alone"
    );
    // Both side by side are tried: kept by nobody, they go back as they
    // were two minutes after they were first tried, however much the user
    // types meanwhile.
    let tried = session.now;
    next_screens(&mut session);
    next_screens(&mut session);
    assert!(!session.compositor().area_of(&second).is_empty(), "tried");
    // Locked on both, and unlocked by a finger.
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let here = locker.lock_surface_on(&lock, 0);
    let there = locker.lock_surface_on(&lock, 1);
    session.roundtrip(&mut locker);
    locker.fill(&here, (WIDTH, HEIGHT), GREEN);
    locker.fill(&there, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw_all();
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    unlocked(&mut session, (locker, lock));
    // A prompt is put up on the second screen while the keyboard is held
    // back, and waits.
    let area = session.compositor().area_of(&second);
    let there = Input::Motion {
        x: f64::from(area.loc.x + 50),
        y: f64::from(area.loc.y + 50),
    };
    session.compositor_mut().input(there, 0);
    let (_asker, _surface, _role) = prompt_up(&mut session);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    // Typing goes on, holding the keyboard back, until the last key puts
    // the end of the hold at the very turn the two minutes run out.
    let last = tried + Duration::from_millis(119_500);
    while session.now + Duration::from_millis(400) < last {
        session.now += Duration::from_millis(400);
        tap(&mut session, key::A);
        session.step();
    }
    session.now = last;
    tap(&mut session, key::A);
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    // That turn: the hold ends, and the screens go back as they were,
    // the prompt with the second.
    session.now = tried + Duration::from_secs(120);
    session.step();
    assert!(
        session.compositor().area_of(&second).is_empty(),
        "gone back"
    );
    // The prompt went with it, its screen dark: the session is no longer
    // dimmed for it.
    assert_eq!(session.draw().at(50, 50), RED, "the prompt went");
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "SWALLOWED: the prompt given the keyboard in the turn its screen went started a hold"
    );
}

#[test]
fn the_veil_over_two_screens_lifts_per_screen_only_once_each_acknowledges_its_wake_configure() {
    let mut session = Session::new();
    let second = session.add_output((WIDTH, HEIGHT));
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    let (s1, _r1) = locker.lock_surface_pair(&lock, 1);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), GREEN);
    locker.fill(&s1, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.draw_on(1);
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();

    // Sleep and cover both screens.
    sleeping(&mut session, &mut peer, true);
    session.draw();
    session.draw_on(1);
    session.send_frames(Duration::from_millis(32));
    assert!(said_veiled(&mut session, &mut peer));

    // Wake: both surfaces get a fresh configure. Committing only screen 0
    // uncovers screen 0 while keeping screen 1 covered black so screen 1
    // never flashes a pre-sleep frame.
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), RED, "screen 0 uncovered");
    assert_eq!(
        session.draw_on(1).at(50, 50),
        BLACK,
        "screen 1 still veiled"
    );
    assert!(
        session.compositor().is_veiled(),
        "still Lifting until screen 1 finishes"
    );
    // Re-sleeping after screen 0 uncovered requires covering screen 0 anew.
    sleeping(&mut session, &mut peer, true);
    assert!(
        !said_veiled(&mut session, &mut peer),
        "screen 0 drew since wake, so black must be shown anew"
    );
    session.draw();
    session.draw_on(1);
    session.send_frames(Duration::from_millis(48));
    assert!(said_veiled(&mut session, &mut peer));
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), RED);
    locker.fill(&s1, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), RED);
    assert_eq!(session.draw_on(1).at(50, 50), BLUE);
    assert!(!session.compositor().is_veiled());

    // Double sleep: acknowledging wake 1 does not satisfy wake 2.
    sleeping(&mut session, &mut peer, true);
    session.draw();
    session.draw_on(1);
    session.send_frames(Duration::from_millis(64));
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    sleeping(&mut session, &mut peer, true);
    assert!(said_veiled(&mut session, &mut peer));
    sleeping(&mut session, &mut peer, false);
    // Committing before receiving wake 2's configure must stay black.
    locker.fill(&s0, (WIDTH, HEIGHT), GREEN);
    locker.fill(&s1, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLACK, "wake 1 ack cleared");

    // Screen 0 commits for wake 2, then screen 1 is unplugged before it
    // commits: the veil finishes lifting cleanly.
    locker.fill(&s0, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert!(session.compositor().is_veiled());
    session.compositor_mut().remove_output(&second);
    assert!(!session.compositor().is_veiled());
    assert_eq!(session.draw().at(50, 50), RED);
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
}

#[test]
fn hotplugged_and_destroyed_lock_surfaces_keep_the_veil_consistent() {
    let (mut session, _app) = busy();
    let (mut locker, lock, s0) = lock(&mut session);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();

    // Hotplugging a screen while Lifting (with black still on screen 0) and
    // sleeping again requires drawing black on the hotplugged screen first.
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    sleeping(&mut session, &mut peer, false);
    let _second = session.add_output((WIDTH, HEIGHT));
    sleeping(&mut session, &mut peer, true);
    assert!(
        !said_veiled(&mut session, &mut peer),
        "new screen has not yet shown black"
    );
    session.draw_all();
    session.send_frames(Duration::from_millis(80));
    assert!(said_veiled(&mut session, &mut peer));

    // A lock surface created while Lifting receives a post-wake configure;
    // destroying its role object (and committing the leftover wl_surface)
    // lifts the veil, as does destroying a second screen's wl_surface alone.
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    let (s2, r2) = locker.lock_surface_pair(&lock, 1);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert!(
        session.compositor().is_veiled(),
        "waiting for hotplugged screen"
    );
    r2.destroy();
    session.roundtrip(&mut locker);
    s2.commit();
    session.roundtrip(&mut locker);
    assert!(!session.compositor().is_veiled());

    let (s3, _r3) = locker.lock_surface_pair(&lock, 1);
    session.roundtrip(&mut locker);
    locker.fill(&s3, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    sleeping(&mut session, &mut peer, true);
    session.draw_all();
    session.send_frames(Duration::from_millis(96));
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert!(session.compositor().is_veiled());
    s3.destroy();
    session.roundtrip(&mut locker);
    assert!(
        !session.compositor().is_veiled(),
        "destroying wl_surface alone prunes the surface and lifts the veil"
    );

    // If the locker disconnects mid-Lifting after one screen uncovered, the
    // veil stays Lifting rather than flipping Off during teardown.
    let (s4, r4) = locker.lock_surface_pair(&lock, 1);
    session.roundtrip(&mut locker);
    locker.fill(&s4, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    sleeping(&mut session, &mut peer, true);
    session.draw_all();
    session.send_frames(Duration::from_millis(112));
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    locker.fill(&s4, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw_on(1).at(50, 50), BLUE);
    drop((s4, r4, s0, lock, locker));
    session.eventually(|session| session.draw_on(1).at(50, 50) == BLACK);
    assert!(session.compositor().is_locked() && session.compositor().is_veiled());
}

#[test]
fn lock_surface_configure_queue_bounds_and_withdrawn_outputs_are_handled() {
    // 1. Calling get_lock_surface on a withdrawn output yields an inert
    //    surface (no 0x0 configure) that never wedges the veil.
    let mut session = Session::new();
    let second = session.add_output((WIDTH, HEIGHT));
    let mut locker = session.connect_as(Roles::LOCK);
    session.compositor_mut().remove_output(&second);
    let lock = locker.lock();
    let (s0, r0) = locker.lock_surface_pair(&lock, 0);
    let (_s1, _r1) = locker.lock_surface_pair(&lock, 1);
    session.roundtrip(&mut locker);
    let events = locker.take_events();
    assert!(
        !events.contains(&Event::LockSize(0, 0)),
        "no 0x0 configure sent for withdrawn output: {events:?}"
    );
    // Cropping a larger buffer via wp_viewport.set_source without destination
    // satisfies the configured dimensions.
    let viewport = locker.fill_cropped(&s0, (WIDTH + 200, HEIGHT + 100), (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    show_frame(&mut session);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), GREEN);
    viewport.destroy();

    // 2. Acknowledging a pre-sleep configure serial after wake does not
    //    satisfy the post-wake configure.
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    locker.state.unacked_lock_serials = Some(Vec::new());
    let half = (WIDTH / 2, HEIGHT / 2);
    session.suggest_scale(Scale::new(2.0));
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    let serials = locker.state.unacked_lock_serials.as_ref().unwrap();
    let (pre_sleep, post_wake) = (serials[0], serials[1]);
    r0.ack_configure(pre_sleep);
    locker.fill(&s0, half, RED);
    session.roundtrip(&mut locker);
    assert_eq!(
        session.draw().at(50, 50),
        BLACK,
        "acking pre-sleep serial must not uncover"
    );
    r0.ack_configure(post_wake);
    locker.fill(&s0, half, BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE);
    assert!(!session.compositor().is_veiled());

    // 3. A locker that acknowledges nothing is sent 64 configures at most,
    //    none of them forgotten: the oldest may still be acknowledged, and
    //    what was asked for meanwhile is then sent, once, as last asked.
    locker.state.unacked_lock_serials = Some(Vec::new());
    locker.take_events();
    for step in 0..70 {
        let scale = if step % 2 == 0 { 1.0 } else { 2.0 };
        session.suggest_scale(Scale::new(scale));
    }
    session.roundtrip(&mut locker);
    let sent = sizes_sent(&mut locker);
    assert_eq!(sent.len(), 64, "no more than 64 unacknowledged");
    r0.ack_configure(sent[0].0);
    session.roundtrip(&mut locker);
    assert_eq!(locker.error(), None, "the oldest is still known");
    let more = sizes_sent(&mut locker);
    assert_eq!(
        more.iter().map(|&(_, size)| size).collect::<Vec<_>>(),
        [half]
    );

    // 4. Woken with 64 unacknowledged, the configure owed for waking is
    //    sent once there is room, and it covers until it is acknowledged
    //    and the lock surface committed.
    sleeping(&mut session, &mut peer, true);
    show_frame(&mut session);
    sleeping(&mut session, &mut peer, false);
    session.roundtrip(&mut locker);
    assert!(sizes_sent(&mut locker).is_empty(), "no room yet");
    r0.ack_configure(sent[1].0);
    locker.fill(&s0, sent[1].1, RED);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLACK, "owed is not answered");
    let owed = sizes_sent(&mut locker);
    assert_eq!(owed.len(), 1, "sent once there was room");
    r0.ack_configure(owed[0].0);
    locker.fill(&s0, owed[0].1, BLUE);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), BLUE);
    assert!(!session.compositor().is_veiled());
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
}

/// The configures sent to `locker`'s lock surfaces since this was last
/// asked, unacknowledged, each with the size it gave.
fn sizes_sent(locker: &mut Client) -> Vec<(u32, (i32, i32))> {
    let serials = locker.state.unacked_lock_serials.replace(Vec::new());
    let sizes = locker
        .take_events()
        .into_iter()
        .filter_map(|event| match event {
            Event::LockSize(width, height) => Some((width.cast_signed(), height.cast_signed())),
            _ => None,
        });
    serials.unwrap_or_default().into_iter().zip(sizes).collect()
}

/// The protocol error a lock or lock surface is expected to post, as
/// `Client::error` reads it.
fn posted(interface: &str, code: u32) -> (String, u32) {
    (interface.to_owned(), code)
}

#[test]
fn session_lock_protocol_errors_and_cleanup_are_enforced() {
    // 1. Destroying the manager and a refused lock + inert lock surface.
    let mut session = Session::new();
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    show_frame(&mut session);
    session.roundtrip(&mut locker);
    locker.let_go_of_session_lock_manager();
    session.roundtrip(&mut locker);

    // A second locker is refused; its lock surface is inert (ack/destroy ignored).
    let mut second = session.connect_as(Roles::LOCK);
    let refused = second.lock();
    let (_rs, rr) = second.lock_surface_pair(&refused, 0);
    rr.ack_configure(1);
    rr.destroy();
    refused.destroy();
    session.roundtrip(&mut second);

    // 2. DuplicateOutput on the same output.
    let _ = locker.lock_surface_pair(&lock, 0);
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_v1",
            LockError::DuplicateOutput as u32
        )),
        "DuplicateOutput ends client"
    );
    drop((r0, s0, lock, locker));

    // 3. InvalidDestroy on an active confirmed lock.
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    show_frame(&mut session);
    session.roundtrip(&mut locker);
    lock.destroy();
    locker.flush();
    session.step();
    // A destructor: the client has let the object go before the error
    // naming it comes back, and knows its interface no longer.
    assert_eq!(
        locker.error(),
        Some(posted("", LockError::InvalidDestroy as u32)),
        "InvalidDestroy ends client"
    );
    drop((s0, locker));

    // 4a. Role error (surface already has xdg_surface role).
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let roled = locker.toplevel("already-roled", "already-roled");
    let _ = locker.lock_surface_from(&lock, &roled.surface, 0);
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted("ext_session_lock_v1", LockError::Role as u32)),
        "Role error ends client"
    );
    drop((roled, lock, locker));

    // 4b. Role error (reusing a wl_surface that already had lock-surface role).
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, r0) = locker.lock_surface_pair(&lock, 0);
    r0.destroy();
    session.roundtrip(&mut locker);
    let _ = locker.lock_surface_from(&lock, &s0, 0);
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted("ext_session_lock_v1", LockError::Role as u32)),
        "reused lock surface Role error"
    );
    drop((s0, lock, locker));

    // 5. AlreadyConstructed (surface already has a buffer attached).
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let buffered = locker.surface();
    locker.fill(&buffered, (WIDTH, HEIGHT), GREEN);
    let _ = locker.lock_surface_from(&lock, &buffered, 0);
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_v1",
            LockError::AlreadyConstructed as u32
        )),
        "AlreadyConstructed ends client"
    );
}

#[test]
fn lock_surface_commit_and_serial_errors_are_enforced() {
    let mut session = Session::new();

    // 6. CommitBeforeFirstAck.
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    s0.commit();
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_surface_v1",
            SurfaceError::CommitBeforeFirstAck as u32
        )),
        "CommitBeforeFirstAck ends client"
    );
    drop((s0, lock, locker));

    // 7a. NullBuffer (attaching None buffer after ack).
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    s0.attach(None, 0, 0);
    s0.commit();
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_surface_v1",
            SurfaceError::NullBuffer as u32
        )),
        "NullBuffer ends client"
    );
    drop((s0, lock, locker));

    // 7b. NullBuffer (bufferless commit when no buffer was ever attached).
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    s0.commit();
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_surface_v1",
            SurfaceError::NullBuffer as u32
        )),
        "bufferless first commit NullBuffer"
    );
    drop((s0, lock, locker));

    // 8a. DimensionsMismatch on new buffer.
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH - 10, HEIGHT), GREEN);
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_surface_v1",
            SurfaceError::DimensionsMismatch as u32
        )),
        "DimensionsMismatch ends client"
    );
    drop((s0, lock, locker));

    // 8b. DimensionsMismatch on bufferless commit changing scale.
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (s0, _r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    locker.fill(&s0, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    s0.set_buffer_scale(2);
    s0.commit();
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_surface_v1",
            SurfaceError::DimensionsMismatch as u32
        )),
        "bufferless scale change DimensionsMismatch"
    );
    drop((s0, lock, locker));

    // 9. InvalidSerial.
    let mut locker = session.connect_as(Roles::LOCK);
    let lock = locker.lock();
    let (_s0, r0) = locker.lock_surface_pair(&lock, 0);
    session.roundtrip(&mut locker);
    r0.ack_configure(999_999);
    locker.flush();
    session.step();
    assert_eq!(
        locker.error(),
        Some(posted(
            "ext_session_lock_surface_v1",
            SurfaceError::InvalidSerial as u32
        )),
        "InvalidSerial ends client"
    );
}
