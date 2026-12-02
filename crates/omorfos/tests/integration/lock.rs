//! Locking the session: while it is locked, nothing of it can be seen or
//! reached.

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use omorfos::{Input, Scale};
use omorfos_config::Action;
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_protocols::ext::session_lock::v1::client::ext_session_lock_v1::ExtSessionLockV1;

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
    let mut locker = session.connect();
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

    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.roundtrip(&mut app);
    assert!(app.take_events().contains(&Event::KeyboardEnter));
    press(&mut session, key::SUPER, true);
    tap(&mut session, key::TWO);
    press(&mut session, key::SUPER, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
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
    match session.ask(peer, &omorfos_ipc::Request::State) {
        omorfos_ipc::Reply::State(state) => state.veiled,
        other => unreachable!("expected the state, got {other:?}"),
    }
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

    // Woken, it stays covered until the locker draws again: what it drew
    // before has the time the machine went to sleep.
    sleeping(&mut session, &mut peer, false);
    assert!(!said_veiled(&mut session, &mut peer));
    // Another program drawing is not the locker.
    session.open(&mut app, "other", (100, 100), BLUE);
    assert_eq!(session.draw().at(50, 50), BLACK);
    locker.fill(&surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), RED);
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
    // Woken, the locker draws before what says it woke has come.
    slept.fetch_add(60_000, Ordering::Relaxed);
    locker.fill(&surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut locker);
    assert_eq!(session.draw().at(50, 50), RED);
    sleeping(&mut session, &mut peer, false);
    assert_eq!(session.draw().at(50, 50), RED);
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

    // Woken, it is shown once it draws again.
    slept.fetch_add(60_000, Ordering::Relaxed);
    sleeping(&mut session, &mut peer, false);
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
    let (mut session, _app) = busy();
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

#[test]
fn a_locker_that_unlocks_before_it_is_told_the_session_is_locked_unlocks_nothing() {
    // Until the locker is told the session is locked, what was on the
    // screen may still be; an unlock then is not one the protocol allows,
    // and the session stays locked.
    let (mut session, _app) = busy();
    let mut locker = session.connect_as(omorfos::Roles::LOCK);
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
fn unlocked_by_one_refused(roles: omorfos::Roles) -> (bool, u32) {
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
    let (locked, shown) = unlocked_by_one_refused(omorfos::Roles::NONE);
    assert!(
        locked,
        "UNLOCKED: a program with no role unlocked the session"
    );
    assert_eq!(shown, GREEN, "UNLOCKED: the session is shown");
}

#[test]
fn a_second_locker_that_was_refused_cannot_unlock_the_session() {
    let (locked, _shown) = unlocked_by_one_refused(omorfos::Roles::LOCK);
    assert!(
        locked,
        "UNLOCKED: a second locker, refused, unlocked the session"
    );
}
