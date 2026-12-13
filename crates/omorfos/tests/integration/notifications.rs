//! Notifications, as a client of a real compositor and a service on a real
//! bus.
//!
//! Which notifications are showing and how they are drawn is tested with
//! the notifications themselves, and so is what the service answers. Here
//! it is the program: that what a program sends gets onto the screen,
//! leaves it again, and that the program is told.
#![expect(
    clippy::unwrap_used,
    clippy::expect_used,
    reason = "test support code fails the test on any error"
)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::process::{Child, Command, Stdio};
use std::time::Duration;

use omorfos::Input;
use omorfos_config::{Color, Part, State, States, Theme};
use omorfos_ipc::{Client as Ipc, Reply, State as Told, encode};
use omorfos_launcher::Icons;
use omorfos_notifications::{Bus, Notifier};
use smithay::reexports::wayland_server::ListeningSocket;
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::Value;

use crate::common::{HEIGHT, Session, WIDTH, between, half_way};
use crate::windows::{BACKGROUND, shaded};

const LEFT: u32 = 0x110;
const NAME: &str = "org.freedesktop.Notifications";
const PATH: &str = "/org/freedesktop/Notifications";

/// A bus of the test's own, gone when the test is.
struct Daemon {
    child: Child,
    address: String,
    _directory: tempfile::TempDir,
}

impl Daemon {
    fn start() -> Self {
        let directory = tempfile::TempDir::new().unwrap();
        let listen = format!("--address=unix:path={}/bus", directory.path().display());
        // Killed by the kernel once the thread that started it ends, so
        // that a test killed before it could stop it leaves none running.
        let mut child = Command::new("setpriv")
            .args(["--pdeathsig", "KILL", "--", "dbus-daemon", "--session"])
            .args(["--nofork", "--print-address=1", &listen])
            .stdout(Stdio::piped())
            .spawn()
            .expect("setpriv and dbus-daemon are needed to test notifications");
        let mut address = String::new();
        let stdout = child.stdout.take().unwrap();
        BufReader::new(stdout).read_line(&mut address).unwrap();
        Self {
            child,
            address: address.trim().to_owned(),
            _directory: directory,
        }
    }

    /// A program on the bus that is not the service.
    fn peer(&self) -> Connection {
        Builder::address(self.address.as_str())
            .unwrap()
            .build()
            .unwrap()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn argb(color: Color) -> u32 {
    u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
}

/// A part's ground on the screen: its glass, which is solid in its
/// colour where what is behind is not blurred.
fn solid(glass: Color) -> u32 {
    argb(Color {
        alpha: u8::MAX,
        ..glass
    })
}

/// The colour of a notification where nothing is written on it.
fn surface() -> u32 {
    solid(
        Theme::default()
            .style(Part::Notification, States::NONE)
            .background,
    )
}

/// The notifications in the session, hearing of them on `daemon`.
fn notifier(session: &mut Session, daemon: &Daemon) -> Notifier {
    let config = session.config.path().to_owned();
    notifier_in(session, daemon, &config)
}

/// The same, with its configuration in `config`.
fn notifier_in(session: &mut Session, daemon: &Daemon, config: &Path) -> Notifier {
    let bus = Bus::open(Some(&daemon.address)).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::PANEL)
        .unwrap();
    Notifier::new(theirs, bus, (None, None), (config, None), Icons::default()).unwrap()
}

/// Sends a notification as a program would, and returns its number.
fn notify(peer: &Connection, title: &str, stays: i32, hints: HashMap<&str, Value<'_>>) -> u32 {
    let actions: Vec<&str> = Vec::new();
    let body = (
        "tester",
        0_u32,
        "",
        title,
        "Some words",
        actions,
        hints,
        stays,
    );
    let reply = peer.call_method(Some(NAME), PATH, Some(NAME), "Notify", &body);
    reply.unwrap().body().deserialize().unwrap()
}

/// Lets the notifications and the compositor talk, at the time `now`,
/// until `shown` is true of the screen. What programs send arrives on a
/// thread of its own, so it is waited for.
#[track_caller]
fn until(
    session: &mut Session,
    notifier: &mut Notifier,
    now: Duration,
    shown: impl Fn(&mut Session) -> bool,
) {
    for _ in 0..5000 {
        notifier.turn(now).unwrap();
        session.step();
        if shown(session) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the screen never came to show what was expected");
}

/// A point inside the first notification, towards its lower right-hand
/// corner, clear of what is written on it.
const INSIDE: (i32, i32) = (WIDTH - 20, 50);

#[test]
fn a_notification_gets_to_the_colour_of_being_pointed_at_over_time() {
    let theme = "notification { background: #ff0000; }\n\
                 notification:hover { background: #0000ff; transition: 100ms linear; }\n";
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let at = Duration::from_millis;
    let (red, blue) = (0xffff_0000, 0xff00_00ff);
    // Up and to the left of the pointer, which is drawn from its tip down.
    let seen = |session: &mut Session| session.draw().at(INSIDE.0 - 6, INSIDE.1 - 6);
    notify(&peer, "Point at me", 0, HashMap::new());
    until(&mut session, &mut notifier, at(1000), |session| {
        seen(session) == red
    });
    let mut settle = |session: &mut Session, now: Duration| {
        for _ in 0..20 {
            notifier.turn(now).unwrap();
            session.step();
        }
        notifier.deadline()
    };
    assert_eq!(settle(&mut session, at(1000)), None, "nothing to wait for");

    let (x, y) = (f64::from(INSIDE.0), f64::from(INSIDE.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    assert_eq!(settle(&mut session, at(1000)), Some(at(1016)));
    assert_eq!(seen(&mut session), red, "setting out");

    settle(&mut session, at(1050));
    let between = seen(&mut session);
    assert!(half_way(between), "{between:#x}");

    assert_eq!(settle(&mut session, at(1100)), None, "at rest");
    assert_eq!(seen(&mut session), blue, "arrived");
}

fn showing(session: &mut Session) -> bool {
    session.draw().at(INSIDE.0, INSIDE.1) == surface()
}

fn clear(session: &mut Session) -> bool {
    session.draw().at(INSIDE.0, INSIDE.1) == BACKGROUND
}

#[test]
fn a_notification_is_shown_in_the_corner_of_the_screen_and_goes_when_its_time_is_up() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    until(&mut session, &mut notifier, Duration::ZERO, clear);

    // Asked to stay longer than the user's five seconds, it does.
    assert_eq!(notify(&peer, "Hello", 8000, HashMap::new()), 1);
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    // In the corner, with room around it, in its shadow, and nowhere else.
    let picture = session.draw();
    assert!(shaded(picture.at(WIDTH - 4, 30), BACKGROUND), "the margin");
    assert!(shaded(picture.at(WIDTH - 20, 4), BACKGROUND));
    assert_eq!(picture.at(100, 50), BACKGROUND);
    assert_eq!(picture.at(WIDTH / 2, HEIGHT - 20), BACKGROUND);
    assert_eq!(notifier.deadline(), Some(Duration::from_secs(8)));

    until(&mut session, &mut notifier, Duration::from_secs(7), showing);
    until(&mut session, &mut notifier, Duration::from_secs(8), clear);
    assert_eq!(notifier.deadline(), None);
}

#[test]
fn a_click_dismisses_a_notification_and_its_program_is_told() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(NAME)
        .unwrap()
        .build();
    let mut signals = zbus::blocking::MessageIterator::for_match_rule(rule, &peer, None).unwrap();
    let id = notify(&peer, "Click me", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    // Under the pointer it is marked as such.
    let (x, y) = (f64::from(INSIDE.0), f64::from(INSIDE.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    let hovered = States::NONE.with(State::Hovered);
    let marked = argb(
        Theme::default()
            .style(Part::Notification, hovered)
            .border
            .top
            .color,
    );
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(WIDTH - 100, 8) == marked
    });
    // Moving about on it changes nothing.
    session
        .compositor_mut()
        .input(Input::Motion { x: x - 3.0, y }, 0);
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    assert_eq!(session.draw().at(WIDTH - 100, 8), marked);
    // And off it, no longer.
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 300.0 }, 0);
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(WIDTH - 100, 8) != marked
    });

    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    until(&mut session, &mut notifier, Duration::ZERO, clear);

    let signal = signals.next().unwrap().unwrap();
    assert_eq!(signal.body().deserialize::<(u32, u32)>().unwrap(), (id, 2));
}

#[test]
fn a_program_that_asks_is_told_of_a_click_unless_it_is_the_right_button() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(NAME)
        .unwrap()
        .build();
    let mut signals = zbus::blocking::MessageIterator::for_match_rule(rule, &peer, None).unwrap();
    let mut said = || {
        let signal = signals.next().unwrap().unwrap();
        let name = signal.header().member().unwrap().to_string();
        let body = signal.body();
        // The two signals say different things after the number.
        let id = if name == "ActionInvoked" {
            body.deserialize::<(u32, String)>().unwrap().0
        } else {
            body.deserialize::<(u32, u32)>().unwrap().0
        };
        (name, id)
    };
    let send = || {
        let hints: HashMap<&str, Value<'_>> = HashMap::new();
        let body = (
            "tester",
            0_u32,
            "",
            "Open me",
            "Some words",
            vec!["default", "Open"],
            hints,
            0,
        );
        let reply = peer.call_method(Some(NAME), PATH, Some(NAME), "Notify", &body);
        reply.unwrap().body().deserialize::<u32>().unwrap()
    };
    let (x, y) = (f64::from(INSIDE.0), f64::from(INSIDE.1));
    let click = |session: &mut Session, button: u32| {
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        for pressed in [true, false] {
            session
                .compositor_mut()
                .input(Input::Button { button, pressed }, 0);
        }
    };

    // The left button: its sender hears of the click, and then of its going.
    let first = send();
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    click(&mut session, LEFT);
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    assert_eq!(said(), ("ActionInvoked".to_owned(), first));
    assert_eq!(said(), ("NotificationClosed".to_owned(), first));

    // The right button: only of its going.
    let second = send();
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    click(&mut session, 0x111);
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    assert_eq!(said(), ("NotificationClosed".to_owned(), second));
}

#[test]
fn a_button_of_a_programs_own_is_chosen_and_the_program_told_which() {
    use omorfos_notifications::{Act, Note, Stack};

    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(NAME)
        .unwrap()
        .member("ActionInvoked")
        .unwrap()
        .build();
    let mut signals = zbus::blocking::MessageIterator::for_match_rule(rule, &peer, None).unwrap();
    let hints: HashMap<&str, Value<'_>> = HashMap::new();
    let actions = vec!["default", "Open", "reply", "Reply"];
    let body = ("tester", 0_u32, "", "Mail", "", actions, hints, 0);
    let reply = peer.call_method(Some(NAME), PATH, Some(NAME), "Notify", &body);
    let id = reply.unwrap().body().deserialize::<u32>().unwrap();
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    // Where its button is, as the service lays it out under the theme.
    let theme = Theme::default();
    let mut stack = Stack::new(5);
    let act = Act {
        key: "reply".to_owned(),
        label: "Reply".to_owned(),
    };
    let note = Note {
        id,
        title: "Mail".to_owned(),
        acts: true,
        actions: vec![act],
        ..Note::default()
    };
    stack.show(note, Duration::ZERO);
    let place = stack.layout(&theme)[0];
    let button = stack.buttons(&theme, place.key)[0];
    let left = WIDTH - i32::try_from(place.right + place.size.0).unwrap();
    let top = i32::try_from(place.top).unwrap();
    let x = f64::from(left + button.0 + 4);
    let y = f64::from(top + button.1 + 4);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    notifier.turn(Duration::ZERO).unwrap();
    session.step();
    for pressed in [true, false] {
        let press = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(press, 0);
    }
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    let signal = signals.next().unwrap().unwrap();
    let said: (u32, String) = signal.body().deserialize().unwrap();
    assert_eq!(said, (id, "reply".to_owned()), "the button, not the click");
}

/// Presses and lets go of the key Linux numbers `code`.
fn tap(session: &mut Session, code: u32) {
    let code = smithay::input::keyboard::Keycode::new(code + 8);
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

/// What the service says of `member` on the bus `peer` is on.
fn hearing(peer: &Connection, member: &'static str) -> zbus::blocking::MessageIterator {
    let rule = zbus::MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .interface(NAME)
        .unwrap()
        .member(member)
        .unwrap()
        .build();
    zbus::blocking::MessageIterator::for_match_rule(rule, peer, None).unwrap()
}

/// Sends a notification of mail from `peer` offering `actions`, and
/// returns its number.
fn mail(peer: &Connection, actions: Vec<&str>) -> u32 {
    let hints: HashMap<&str, Value<'_>> = HashMap::new();
    let body = ("tester", 0_u32, "", "Mail", "", actions, hints, 0);
    let reply = peer.call_method(Some(NAME), PATH, Some(NAME), "Notify", &body);
    reply.unwrap().body().deserialize::<u32>().unwrap()
}

/// Whether `client`, told what has happened since it last was, has been
/// told the keyboard `came` to its window, or went from it.
fn keyboard(session: &mut Session, client: &mut crate::common::Client, came: bool) -> bool {
    session.roundtrip(client);
    let told = client.take_events();
    told.iter().any(|event| match event {
        crate::common::Event::KeyboardEnter => came,
        crate::common::Event::KeyboardLeave => !came,
        _ => false,
    })
}

/// Gives the notifications the keyboard.
fn focus_notifications(session: &mut Session) {
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusNotifications);
}

#[test]
fn from_the_keyboard_a_notifications_button_is_reached_and_chosen() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut client = session.connect();
    let _window = session.open(&mut client, "app", (200, 100), crate::windows::RED);
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let mut invoked = hearing(&peer, "ActionInvoked");
    let id = mail(
        &peer,
        vec!["default", "Open", "reply", "Reply", "read", "Mark read"],
    );
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    // Given the keyboard, the window no longer has it.
    focus_notifications(&mut session);
    assert!(
        keyboard(&mut session, &mut client, false),
        "left the window"
    );
    // Tab to its first button, and Enter.
    notifier.turn(Duration::ZERO).unwrap();
    session.step();
    for key in [15, 28] {
        tap(&mut session, key);
        notifier.turn(Duration::ZERO).unwrap();
        session.step();
    }
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    let signal = invoked.next().unwrap().unwrap();
    let said: (u32, String) = signal.body().deserialize().unwrap();
    assert_eq!(said, (id, "reply".to_owned()));
    // Gone, the window has the keyboard back.
    assert!(
        keyboard(&mut session, &mut client, true),
        "back to the window"
    );
}

#[test]
fn a_notification_with_the_keyboard_gives_it_up_to_a_click_and_is_dismissed_with_escape() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut client = session.connect();
    let _window = session.open(&mut client, "app", (200, 100), crate::windows::RED);
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let mut closed = hearing(&peer, "NotificationClosed");
    let id = mail(&peer, vec!["reply", "Reply"]);
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    // A click on the window takes the keyboard back to it.
    focus_notifications(&mut session);
    notifier.turn(Duration::ZERO).unwrap();
    session.step();
    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 0);
    for pressed in [true, false] {
        let press = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(press, 0);
    }
    notifier.turn(Duration::ZERO).unwrap();
    assert!(
        keyboard(&mut session, &mut client, true),
        "back to the window"
    );
    // Given it again, moved through with the arrows and a key that does
    // nothing, it is dismissed with Escape, and nothing is chosen.
    focus_notifications(&mut session);
    for key in [106, 105, 30, 1] {
        notifier.turn(Duration::ZERO).unwrap();
        session.step();
        tap(&mut session, key);
    }
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    let gone = closed.next().unwrap().unwrap();
    assert_eq!(gone.body().deserialize::<(u32, u32)>().unwrap(), (id, 2));
}

#[test]
fn with_no_notification_the_keyboard_stays_where_it_was() {
    let mut session = Session::new();
    let mut client = session.connect();
    let _window = session.open(&mut client, "app", (200, 100), crate::windows::RED);
    client.take_events();
    focus_notifications(&mut session);
    assert!(
        !keyboard(&mut session, &mut client, false),
        "still the window's"
    );
}

#[test]
fn a_program_can_take_its_notification_back() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    let id = notify(&peer, "Never mind", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    let closed = peer.call_method(Some(NAME), PATH, Some(NAME), "CloseNotification", &id);
    closed.unwrap();
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    // One that is not showing is nothing to take back.
    let closed = peer.call_method(Some(NAME), PATH, Some(NAME), "CloseNotification", &99_u32);
    closed.unwrap();
    until(&mut session, &mut notifier, Duration::ZERO, clear);
}

#[test]
fn notifications_stack_and_the_oldest_makes_room_when_there_are_too_many() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "First", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    assert_eq!(session.draw().at(INSIDE.0, 150), BACKGROUND);

    let urgent = HashMap::from([("urgency", Value::U8(2))]);
    notify(&peer, "Second", 0, urgent);
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(INSIDE.0, 130) == surface()
    });

    for _ in 0..8 {
        notify(&peer, "More", 0, HashMap::new());
    }
    // Eight are kept, which is more than fit this screen: they reach as far
    // down as the sixth, which is the last whole one.
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(INSIDE.0, HEIGHT - 70) == surface()
    });
}

/// Whether two notifications are showing, one under the other.
fn both(session: &mut Session) -> bool {
    let picture = session.draw();
    picture.at(INSIDE.0, INSIDE.1) == surface() && picture.at(INSIDE.0, 130) == surface()
}

/// How far down the screen the first notification ends, where its edge
/// below is, looking down from `INSIDE`.
fn bottom(session: &mut Session) -> i32 {
    let picture = session.draw();
    let below = (INSIDE.1..HEIGHT).find(|y| picture.at(INSIDE.0, *y) != surface());
    below.unwrap()
}

#[test]
fn each_notification_casts_a_shadow_of_its_own_and_goes_on_its_own() {
    // A hard ring of a shadow, so that where it falls is plain.
    let theme = "* { transition: none; }\nnotification { box-shadow: 0 0 0 2px #000000; }\n";
    // Darker than the background in each colour. How dark the software
    // renderer draws it differs from edge to edge.
    let dark = |pixel: u32| {
        let channel = |of: u32, shift: u32| (of >> shift) & 0xff;
        [16, 8, 0]
            .iter()
            .all(|shift| channel(pixel, *shift) < channel(BACKGROUND, *shift))
    };
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "First", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    notify(&peer, "Second", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, both);

    // Round each, and not over the room between them or beside them.
    let bottom = bottom(&mut session);
    let picture = session.draw();
    assert!(
        dark(picture.at(INSIDE.0, bottom + 2)),
        "under the one above"
    );
    assert_eq!(
        picture.at(INSIDE.0, bottom + 8),
        BACKGROUND,
        "between the two"
    );
    assert!(dark(picture.at(WIDTH - 7, 30)), "beside it");
    assert_eq!(
        picture.at(WIDTH - 4, 30),
        BACKGROUND,
        "between it and the edge"
    );
    // Under the room between them, the one below.
    let lower = bottom + 16 + 1 + 4;
    assert_eq!(
        picture.at(INSIDE.0 - 300, lower),
        surface(),
        "the one below"
    );

    // The one above dismissed, the other takes its place.
    let (x, y) = (f64::from(INSIDE.0), f64::from(INSIDE.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        let picture = session.draw();
        (picture.at(INSIDE.0, INSIDE.1), picture.at(INSIDE.0, lower)) == (surface(), BACKGROUND)
    });
}

#[test]
fn one_notification_casts_no_shadow_on_another() {
    // They stand at one height, so the shadow of the one above falls under
    // the one below, and not on it.
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("theme.css", "* { transition: none; }\n")]);
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "First", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    notify(&peer, "Second", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, both);

    let bottom = bottom(&mut session);
    let picture = session.draw();
    let between = picture.at(INSIDE.0, bottom + 8);
    assert!(
        shaded(between, BACKGROUND) && between != BACKGROUND,
        "{between:#x}"
    );
    // Inside its hairline, and under the light along its top.
    let lower = bottom + 16 + 1 + 2;
    assert_eq!(picture.at(INSIDE.0, lower), surface(), "the one below");
}

#[test]
fn those_showing_make_room_for_a_new_notification_once_it_is_drawn() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "First", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    // Never is the first moved down with nothing yet where it was.
    notify(&peer, "Second", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        let picture = session.draw();
        let (top, below) = (picture.at(INSIDE.0, INSIDE.1), picture.at(INSIDE.0, 130));
        assert!(
            top == surface() || below != surface(),
            "the room was left bare"
        );
        top == surface() && below == surface()
    });
}

#[test]
fn notifications_stay_together_on_the_screen_the_first_was_put_on() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    session.add_output((800, 600));
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "Here", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    // With the pointer on the other screen, the next goes with the first.
    let (x, y) = (f64::from(WIDTH + 400), 300.0);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    notify(&peer, "And here", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, both);
    assert_eq!(session.draw().at(INSIDE.0, INSIDE.1), surface());
    assert_eq!(session.draw_on(1).at(800 - 20, 50), BACKGROUND);
}

#[test]
fn notifications_follow_the_theme_and_the_scale_of_their_screen() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "Themed", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    session.write_config("theme.css", "notification { background: #0000ff; }\n");
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(INSIDE.0, INSIDE.1) == 0xff00_00ff
    });
    session.write_config("config.yaml", "notifications: { timeout: 60 }\n");
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);

    session.suggest_scale(omorfos::Scale::new(2.0));
    // Told of the new scale, they are drawn again for it. Twice as large,
    // they reach twice as far down the screen.
    for _ in 0..40 {
        notifier.turn(Duration::ZERO).unwrap();
        session.step();
    }
    assert_eq!(session.draw().at(INSIDE.0, 110), 0xff00_00ff);
}

#[test]
fn a_theme_saved_where_the_notifications_could_not_watch_is_taken_all_the_same() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    // Where their configuration is is under a file, so that it cannot be
    // watched, as when the user may have no more watchers (#309).
    let above = session.config.path().join("above");
    std::fs::write(&above, "").unwrap();
    let config = above.join("omorfos");
    let mut notifier = notifier_in(&mut session, &daemon, &config);
    notify(&daemon.peer(), "Unwatched", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);

    std::fs::remove_file(&above).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let theme = "notification { background: #0000ff; }\n";
    std::fs::write(config.join("theme.css"), theme).unwrap();
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(INSIDE.0, INSIDE.1) == 0xff00_00ff
    });
}

#[test]
fn a_notification_turns_from_day_to_night_over_a_minute() {
    use crate::decorations::by_the_sun;
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("config.yaml", &by_the_sun(true))]);
    let mut notifier = notifier(&mut session, &daemon);
    notify(&daemon.peer(), "Turning", 0, HashMap::new());
    let inside = |session: &mut Session| session.draw().at(INSIDE.0, INSIDE.1);
    let light = Theme::built_in(omorfos_config::Scheme::Light, omorfos_config::Accent::Cyan);
    let day = solid(light.style(Part::Notification, States::NONE).background);
    let night = surface();
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        inside(session) == day
    });

    session.write_config("config.yaml", &by_the_sun(false));
    // The compositor hears of it too: the glass under the notification is
    // its to draw, and turns with its theme, by its own clock.
    session.compositor_mut().reload_config();
    // Heard of, as the file changes, and begun as they are next drawn.
    let step = omorfos_config::STEP;
    let heard = (0..5000).any(|_| {
        notifier.turn(Duration::ZERO).unwrap();
        session.step();
        std::thread::sleep(Duration::from_millis(1));
        notifier.deadline() == Some(step)
    });
    assert!(heard, "a step on");
    assert_eq!(inside(&mut session), day, "from the day");
    until(
        &mut session,
        &mut notifier,
        Duration::from_secs(30),
        |session| between(inside(session), day, night),
    );
    session.advance(Duration::from_secs(61));
    until(
        &mut session,
        &mut notifier,
        Duration::from_secs(61),
        |session| inside(session) == night,
    );
    assert_eq!(notifier.deadline(), None, "and at rest");
}

#[test]
fn notifications_move_to_another_screen_when_theirs_goes() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let other = session.add_output((800, 600));
    let (x, y) = (f64::from(WIDTH + 400), 300.0);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "Over here", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw_on(1).at(800 - 20, 50) == surface()
    });

    session.compositor_mut().remove_output(&other);

    until(&mut session, &mut notifier, Duration::ZERO, showing);
}

#[test]
fn the_notifications_give_up_when_the_bus_or_the_compositor_goes() {
    let mut daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    daemon.child.kill().unwrap();
    daemon.child.wait().unwrap();
    let gone = (0..5000).any(|_| {
        std::thread::sleep(Duration::from_millis(1));
        notifier.turn(Duration::ZERO).is_err()
    });
    assert!(gone, "without the bus");

    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = self::notifier(&mut session, &daemon);
    until(&mut session, &mut notifier, Duration::ZERO, clear);
    drop(session);
    let gone = (0..5000).any(|_| {
        std::thread::sleep(Duration::from_millis(1));
        notifier.turn(Duration::ZERO).is_err()
    });
    assert!(gone, "without the compositor");
}

#[test]
fn the_notifications_run_by_themselves_in_the_session_they_are_started_in() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-test")).unwrap();
    session
        .inner()
        .serve(socket, omorfos::Roles::PANEL)
        .unwrap();
    // The compositor's own socket is where a session has it.
    let own = runtime.join("omorfos-wayland-test.sock");
    session.compositor_mut().listen_ipc(own).unwrap();
    std::fs::create_dir(runtime.join("omorfos")).unwrap();
    let variables = [
        ("XDG_RUNTIME_DIR", runtime.clone().into_os_string()),
        ("WAYLAND_DISPLAY", OsString::from("wayland-test")),
        ("XDG_CONFIG_HOME", runtime.clone().into_os_string()),
        ("XDG_DATA_HOME", runtime.join("data").into_os_string()),
        ("DBUS_SESSION_BUS_ADDRESS", OsString::from(&daemon.address)),
    ];
    let running = std::thread::spawn(move || {
        let variable = |name: &str| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| value.clone())
        };
        omorfos_notifications::start(&variable).to_string()
    });

    // Sent once the service has the name, it is shown without anything
    // prodding the program, and taken away when its sender says so.
    let peer = daemon.peer();
    let sent = (0..5000).find_map(|_| {
        std::thread::sleep(Duration::from_millis(1));
        session.step();
        let actions: Vec<&str> = Vec::new();
        let hints: HashMap<&str, Value<'_>> = HashMap::new();
        let body = (
            "tester",
            0_u32,
            "",
            "Standing",
            "Some words",
            actions,
            hints,
            0,
        );
        let reply = peer.call_method(Some(NAME), PATH, Some(NAME), "Notify", &body);
        reply
            .ok()
            .map(|reply| reply.body().deserialize::<u32>().unwrap())
    });
    session.eventually(showing);
    let closed = peer.call_method(
        Some(NAME),
        PATH,
        Some(NAME),
        "CloseNotification",
        &sent.unwrap(),
    );
    closed.unwrap();
    session.eventually(clear);
    // And one with a time goes when the time is up, by itself. The time is
    // that of the clock on the wall, in the program's own process: long
    // enough for the notice to be seen while it is there, however loaded
    // the machine, which 300 ms under the coverage gate was not.
    let actions: Vec<&str> = Vec::new();
    let hints: HashMap<&str, Value<'_>> = HashMap::new();
    let body = (
        "tester",
        0_u32,
        "",
        "Brief",
        "Some words",
        actions,
        hints,
        3000,
    );
    let brief = peer.call_method(Some(NAME), PATH, Some(NAME), "Notify", &body);
    brief.unwrap();
    session.eventually(showing);
    session.eventually(clear);

    // It ends with the session, saying why.
    drop(session);
    assert_ne!(running.join().unwrap(), "");
}

/// The colour of the line around something that wants attention now.
fn alarming() -> u32 {
    let urgent = States::NONE.with(State::Urgent);
    argb(
        Theme::default()
            .style(Part::Notification, urgent)
            .border
            .left
            .color,
    )
}

/// A point on the left-hand edge of the topmost notification, and one in
/// the compositor's own notice where no notification reaches.
const EDGE: (i32, i32) = (WIDTH - 8 - 340, 30);
const NOTICE: (i32, i32) = (150, 30);

/// Something wrong with the session that is not its theme.
const BROKEN: (&str, &str) = ("keys.yaml", "nonsense: [");

/// Notifications in the session that are told what is wrong with it.
fn informed(session: &mut Session, daemon: &Daemon) -> Notifier {
    let socket = session.listen();
    let bus = Bus::open(Some(&daemon.address)).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::PANEL)
        .unwrap();
    let config = session.config.path().to_owned();
    let news = Ipc::connect(&socket).unwrap();
    Notifier::new(
        theirs,
        bus,
        (Some(news), None),
        (&config, None),
        Icons::default(),
    )
    .unwrap()
}

#[test]
fn what_is_wrong_with_the_session_is_shown_among_the_notifications() {
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[BROKEN]);
    session.step();
    let seen = |session: &mut Session| {
        let picture = session.draw();
        (picture.at(EDGE.0, EDGE.1), picture.at(NOTICE.0, NOTICE.1))
    };
    assert_ne!(seen(&mut session).1, BACKGROUND, "the compositor says so");

    // With the notifications there, they say it, and the compositor does
    // not as well.
    let mut notifier = informed(&mut session, &daemon);
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        seen(session) == (alarming(), BACKGROUND)
    });

    // It stays until it is clicked away.
    let (x, y) = (f64::from(EDGE.0 + 40), f64::from(EDGE.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        seen(session) == (BACKGROUND, BACKGROUND)
    });

    // Put right and broken again, it is said again.
    session.write_config(BROKEN.0, "");
    session.compositor_mut().reload_config();
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    session.write_config(BROKEN.0, BROKEN.1);
    session.compositor_mut().reload_config();
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        seen(session) == (alarming(), BACKGROUND)
    });

    // And when the notifications are gone, the compositor says it again.
    drop(notifier);
    session.eventually(|session| seen(session).1 != BACKGROUND);
}

#[test]
fn the_notifications_take_only_the_state_of_the_session_from_what_they_are_told() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let bus = Bus::open(Some(&daemon.address)).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::PANEL)
        .unwrap();
    let config = session.config.path().to_owned();
    let (news, mut compositor) = UnixStream::pair().unwrap();
    let news = Some(Ipc::from_stream(news));
    let mut notifier =
        Notifier::new(theirs, bus, (news, None), (&config, None), Icons::default()).unwrap();

    // It asks to be told what is wrong, as one that will show it.
    let mut asked = String::new();
    BufReader::new(&compositor).read_line(&mut asked).unwrap();
    assert_eq!(asked, "\"show_problems\"\n");

    // An answer to nothing it asked is passed over.
    let wrong = Told {
        problems: vec!["something is wrong".to_owned()],
        ..Told::default()
    };
    let said = [encode(&Reply::Done), encode(&Reply::State(wrong))].concat();
    std::io::Write::write_all(&mut compositor, said.as_bytes()).unwrap();
    until(&mut session, &mut notifier, Duration::ZERO, |session| {
        session.draw().at(EDGE.0, EDGE.1) == alarming()
    });

    // Once the compositor has gone, so are the notifications: once the last
    // copy of its end has closed, which a test starting a program meanwhile
    // holds for a while.
    drop(compositor);
    let failed = (0..5000).any(|_| {
        std::thread::sleep(Duration::from_millis(1));
        notifier.turn(Duration::ZERO).is_err()
    });
    assert!(failed);
}

#[test]
fn the_notifications_ask_what_is_wrong_again_once_the_compositors_socket_is_back() {
    use std::os::unix::net::UnixListener;

    let daemon = Daemon::start();
    let mut session = Session::new();
    let bus = Bus::open(Some(&daemon.address)).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::PANEL)
        .unwrap();
    let config = session.config.path().to_owned();
    let directory = tempfile::TempDir::new().unwrap();
    let path = directory.path().join("omorfos.sock");
    let listening = UnixListener::bind(&path).unwrap();
    let news = (Some(Ipc::connect(&path).unwrap()), Some(path.as_path()));
    let mut notifier = Notifier::new(theirs, bus, news, (&config, None), Icons::default()).unwrap();
    let (compositor, _) = listening.accept().unwrap();

    // The compositor's socket goes, as the compositor is started anew: the
    // notifications go on. Hold a copy past the first retry, as another
    // test starting a program might.
    let held = compositor.try_clone().unwrap();
    drop((compositor, listening));
    std::fs::remove_file(&path).unwrap();
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);

    // Once it is back they ask again, to show what is wrong.
    let listening = UnixListener::bind(&path).unwrap();
    let mut now = omorfos_ipc::AGAIN;
    until(&mut session, &mut notifier, now, |_| true);
    drop(held);
    let compositor = session.reconnected(&listening, &mut now, |at| notifier.turn(at).unwrap());
    let mut asked = String::new();
    BufReader::new(&compositor).read_line(&mut asked).unwrap();
    assert_eq!(asked, "\"show_problems\"\n");
}

#[test]
fn notifications_that_cannot_ask_what_is_wrong_leave_it_to_the_compositor() {
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[BROKEN]);
    session.step();
    let bus = Bus::open(Some(&daemon.address)).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::PANEL)
        .unwrap();
    let config = session.config.path().to_owned();
    // The other end of what it was to ask on has gone.
    let (news, gone) = UnixStream::pair().unwrap();
    drop(gone);
    let news = Some(Ipc::from_stream(news));
    let mut notifier =
        Notifier::new(theirs, bus, (news, None), (&config, None), Icons::default()).unwrap();

    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    assert_ne!(session.draw().at(NOTICE.0, NOTICE.1), BACKGROUND);
}

/// The colour of the line around a notification that is nothing special.
/// Whether a pixel is the edge of a notification with nothing wrong: the
/// hairline, light seen through, so a little lighter than the desktop
/// under it, and nowhere near the red of what is wrong.
fn plain(pixel: u32) -> bool {
    let channels = pixel.to_be_bytes().into_iter().skip(1);
    let ground = BACKGROUND.to_be_bytes().into_iter().skip(1);
    let mut lifted = channels.zip(ground);
    lifted.all(|(pixel, ground)| (ground + 1..ground + 0x30).contains(&pixel))
}

#[test]
fn what_has_happened_in_the_session_is_shown_for_a_while_among_the_notifications() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let bus = Bus::open(Some(&daemon.address)).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::PANEL)
        .unwrap();
    let config = session.config.path().to_owned();
    let (news, mut compositor) = UnixStream::pair().unwrap();
    let news = Some(Ipc::from_stream(news));
    let mut notifier =
        Notifier::new(theirs, bus, (news, None), (&config, None), Icons::default()).unwrap();

    let happened = Told {
        events: vec!["something was started again".to_owned()],
        ..Told::default()
    };
    let said = encode(&Reply::State(happened));
    std::io::Write::write_all(&mut compositor, said.as_bytes()).unwrap();

    // It looks as any notification does, since nothing is wrong.
    let edge = |session: &mut Session| session.draw().at(EDGE.0, EDGE.1);
    let at = Duration::from_secs;
    until(&mut session, &mut notifier, at(100), |session| {
        plain(edge(session))
    });
    // And goes by itself after as long as notifications stay.
    until(&mut session, &mut notifier, at(104), |_| true);
    assert!(plain(edge(&mut session)));
    until(&mut session, &mut notifier, at(105), |session| {
        edge(session) == BACKGROUND
    });
}

/// How far down the screen the lowest notification ends, looking up from
/// the bottom of the screen at `INSIDE`'s column.
fn lowest(session: &mut Session) -> i32 {
    let picture = session.draw();
    let last = (0..HEIGHT)
        .rev()
        .find(|y| picture.at(INSIDE.0, *y) == surface());
    last.unwrap() + 1
}

/// Lets the notifications and the compositor talk from the time `from`
/// on, both a millisecond further each turn, until `shown` is true of the
/// screen a second or more after it, when anything on its way has got
/// where it was going, and whatever was coming has come. Returns the time
/// it came to.
#[track_caller]
fn settled(
    session: &mut Session,
    notifier: &mut Notifier,
    from: Duration,
    shown: impl Fn(&mut Session) -> bool,
) -> Duration {
    let mut now = from;
    for _ in 0..5000 {
        notifier.turn(now).unwrap();
        session.advance(Duration::from_millis(1));
        if now >= from + Duration::from_secs(1) && shown(session) {
            return now;
        }
        now += Duration::from_millis(1);
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the screen never came to show what was expected");
}

#[test]
fn those_below_slide_up_into_the_room_one_leaves_unless_nothing_is_to_move() {
    // The tests' sessions keep still unless a part says otherwise, as the
    // notifications do here.
    let moving = ("theme.css", "notification { transition: 120ms; }\n");
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let cases: [(&[(&str, &str)], bool); 3] =
        [(&[moving], true), (&[moving, reduced], false), (&[], false)];
    for (files, slides) in cases {
        let daemon = Daemon::start();
        let mut session = Session::with_config(files);
        let mut notifier = notifier(&mut session, &daemon);
        let peer = daemon.peer();
        notify(&peer, "First", 0, HashMap::new());
        let now = settled(&mut session, &mut notifier, Duration::ZERO, showing);
        let alone = lowest(&mut session);
        let second = notify(&peer, "Second", 0, HashMap::new());
        let now = settled(&mut session, &mut notifier, now, |session| {
            lowest(session) > alone
        });
        let below = lowest(&mut session);
        assert!(
            notifier.deadline().is_none(),
            "nothing more to do: {files:?}"
        );

        // The second taken back, the first goes up to where it was: on its
        // way, it has the notifications woken to move it on.
        let closed = peer.call_method(Some(NAME), PATH, Some(NAME), "CloseNotification", &second);
        closed.unwrap();
        if slides {
            until(&mut session, &mut notifier, now, |_| true);
            for _ in 0..5000 {
                if notifier.deadline().is_some() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(1));
                notifier.turn(now).unwrap();
                session.step();
            }
            // The compositor's clock goes on beside the notifications', so
            // that the one taken back has gone from the screen by the end.
            let at = |session: &mut Session, notifier: &mut Notifier, after: u64| {
                notifier.turn(now + Duration::from_millis(after)).unwrap();
                session.advance(Duration::from_millis(120));
                lowest(session)
            };
            assert_eq!(at(&mut session, &mut notifier, 0), below, "setting out");
            let half = at(&mut session, &mut notifier, 120);
            assert!(alone < half && half < below, "{alone} < {half} < {below}");
            assert_eq!(at(&mut session, &mut notifier, 240), alone, "there");
            assert!(notifier.deadline().is_none(), "and still");
        } else {
            settled(&mut session, &mut notifier, now, |session| {
                lowest(session) == alone
            });
        }
    }
}

#[test]
fn a_notification_pressed_goes_as_the_button_is_let_go_and_not_if_let_go_off_it() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut notifier = notifier(&mut session, &daemon);
    let peer = daemon.peer();
    notify(&peer, "Press me", 0, HashMap::new());
    until(&mut session, &mut notifier, Duration::ZERO, showing);
    let (x, y) = (f64::from(INSIDE.0), f64::from(INSIDE.1));
    let button = |session: &mut Session, pressed| {
        let input = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(input, 0);
    };
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    button(&mut session, true);
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    assert!(showing(&mut session), "not as it goes down");
    // Slid off it and let go: it stays.
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 300.0 }, 0);
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    button(&mut session, false);
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    assert!(showing(&mut session), "let go off it");
    // Pressed and let go on it, it goes.
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    until(&mut session, &mut notifier, Duration::ZERO, |_| true);
    button(&mut session, true);
    button(&mut session, false);
    until(&mut session, &mut notifier, Duration::ZERO, clear);
}
