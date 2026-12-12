//! The program that answers the portals, run against a compositor as it
//! is in a session: an application asks for a picture of the screen, or a
//! colour on it, the user is asked or picks, and the application is
//! answered.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::collections::HashMap;
use std::ffi::OsString;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use omorfos::{Compositor, Input, Roles};
use omorfos_config::{Part, State, States, Theme};
use smithay::reexports::wayland_server::ListeningSocket;
use xdg_desktop_portal_omorfos::{NAME, PATH, REQUEST, SCREENSHOT};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use crate::common::{HEIGHT, Picture, Session, WIDTH, key};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED, shaded};

const WHITE: u32 = 0xffff_ffff;

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;

/// A bus of the test's own, gone when the test is.
struct Daemon {
    child: Child,
    address: String,
    /// The portal's one connection, made when first asked for.
    portal: std::sync::OnceLock<Connection>,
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
            .unwrap();
        let mut address = String::new();
        let stdout = child.stdout.take().unwrap();
        BufReader::new(stdout).read_line(&mut address).unwrap();
        Self {
            child,
            address: address.trim().to_owned(),
            portal: std::sync::OnceLock::new(),
            _directory: directory,
        }
    }

    /// The portal that passes applications' questions on: a program on the
    /// bus that is not the service, with the portal's name, which the
    /// service answers questions for alone.
    ///
    /// One connection for all a test asks, as a portal is one program: a
    /// second that took the name while a question of the first was yet to
    /// be sent had that question refused, rightly, as no longer the
    /// portal's, which failed a test in CI on 18 November 2026.
    fn peer(&self) -> Connection {
        use zbus::fdo::RequestNameFlags;
        let portal = self.portal.get_or_init(|| {
            let portal = Builder::address(self.address.as_str())
                .unwrap()
                .build()
                .unwrap();
            let flags = RequestNameFlags::ReplaceExisting | RequestNameFlags::AllowReplacement;
            portal
                .request_name_with_flags("org.freedesktop.portal.Desktop", flags)
                .unwrap();
            portal
        });
        portal.clone()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// What a request for a picture was answered with.
type Answered = (u32, HashMap<String, OwnedValue>);

/// Starts the program in the session, its Wayland socket giving `roles`,
/// and waits until it answers on the bus. Its home folder is the
/// session's own.
fn start(session: &mut Session, daemon: &Daemon, roles: Roles) -> JoinHandle<String> {
    let home = session.config.path().to_owned();
    start_at_home(session, daemon, roles, &home)
}

/// The same, with a home folder of its own.
fn start_at_home(
    session: &mut Session,
    daemon: &Daemon,
    roles: Roles,
    home: &Path,
) -> JoinHandle<String> {
    start_with(session, daemon, roles, (home, "", ""))
}

/// The same, with PipeWire where `remote` says, and in the locale
/// `language` names, if it names one.
fn start_with(
    session: &mut Session,
    daemon: &Daemon,
    roles: Roles,
    (home, remote, language): (&Path, &str, &str),
) -> JoinHandle<String> {
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-portal")).unwrap();
    session.inner().serve(socket, roles).unwrap();
    let variables = [
        ("XDG_RUNTIME_DIR", runtime.clone().into_os_string()),
        ("WAYLAND_DISPLAY", OsString::from("wayland-portal")),
        ("HOME", home.as_os_str().to_owned()),
        ("DBUS_SESSION_BUS_ADDRESS", OsString::from(&daemon.address)),
        ("PIPEWIRE_REMOTE", OsString::from(remote)),
        ("LANG", OsString::from(language)),
        // Where a test that wants it says where windows are.
        ("OMORFOS_SOCKET", runtime.join("ipc.sock").into_os_string()),
    ];
    let running = std::thread::spawn(move || {
        let variable = |name: &str| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found
                .map(|(_, value)| value.clone())
                .filter(|value| !value.is_empty())
        };
        crate::keeper::said(xdg_desktop_portal_omorfos::start(&variable))
    });
    let peer = daemon.peer();
    let bus = "org.freedesktop.DBus";
    session.eventually(|session| {
        session.step();
        let asked = peer.call_method(Some(bus), "/", Some(bus), "NameHasOwner", &(NAME,));
        asked.unwrap().body().deserialize::<bool>().unwrap() || running.is_finished()
    });
    running
}

/// Asks for a picture of the screen for an application, as the portal
/// does, by a request of this name, and waits for the answer on a thread
/// of its own.
fn ask(daemon: &Daemon, request: &str) -> JoinHandle<Answered> {
    ask_by(daemon, request, "Screenshot")
}

/// The same, by `method` of the Screenshot portal: `PickColor` for a
/// colour on the screen.
fn ask_by(daemon: &Daemon, request: &str, method: &'static str) -> JoinHandle<Answered> {
    ask_as(daemon, (request, method), "org.example.App")
}

/// The same, for the application whose identifier is `app`.
fn ask_as(
    daemon: &Daemon,
    (request, method): (&str, &'static str),
    app: &str,
) -> JoinHandle<Answered> {
    let peer = daemon.peer();
    let app = app.to_owned();
    let request = format!("/org/freedesktop/portal/desktop/request/1_1/{request}");
    std::thread::spawn(move || {
        let path = ObjectPath::try_from(request.as_str()).unwrap();
        let options: HashMap<&str, Value<'_>> = HashMap::new();
        let body = (path, app.as_str(), "", options);
        let reply = peer.call_method(Some(NAME), PATH, Some(SCREENSHOT), method, &body);
        reply.unwrap().body().deserialize().unwrap()
    })
}

/// Does `act` until the application has been answered, and returns how: a
/// picture to pick from looks just as the screen does, so it is not known
/// to be up but by what comes of acting on it.
fn acted_until_answered(
    session: &mut Session,
    asking: JoinHandle<Answered>,
    act: impl Fn(&mut Session),
) -> Answered {
    session.eventually(|session| {
        act(session);
        shown_frame(session);
        asking.is_finished()
    });
    asking.join().unwrap()
}

/// Moves the pointer to `at`, on the desktop, and draws until the picture
/// a colour is picked from is up: the loupe beside the pointer, below and
/// to the right, with its ring at its edge.
fn picture_up(session: &mut Session, at: (i32, i32)) {
    point_at(session, at);
    loupe_up(session, at, GREEN, |_| ());
}

/// Moves the pointer to `at`, once. A surface that comes up under it is
/// told the pointer is there without its moving again, and a pointer moved
/// over and over sends each move to a window under it: one whose program
/// reads nothing for a while is disconnected once its socket is full.
fn point_at(session: &mut Session, (x, y): (i32, i32)) {
    let at = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at, 0);
    session.step();
}

/// Draws a frame and shows it, as a screen would, which the portal counts
/// what it puts up seen by (ADR 111), and returns what is drawn.
fn shown_frame(session: &mut Session) -> Picture {
    let picture = session.draw();
    session.present(None, None);
    picture
}

/// Draws, after `drawn` is, until the loupe is up beside the pointer at
/// `at` on the first screen: below and to the right of it, where `under`
/// was before.
fn loupe_up(session: &mut Session, (x, y): (i32, i32), under: u32, drawn: impl Fn(&mut Session)) {
    session.eventually(|session| {
        drawn(session);
        shown_frame(session).at(x + 24 + 1, y + 24 + 60) != under
    });
}

/// Presses and lets go of `button` at a place on the screen.
fn button_at(session: &mut Session, (x, y): (i32, i32), button: u32) {
    let at = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at, 0);
    session.step();
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Button { button, pressed }, 0);
    }
}

/// The colour an application was given, as `0xAARRGGBB`.
fn picked(results: &HashMap<String, OwnedValue>) -> u32 {
    let (red, green, blue) = <(f64, f64, f64)>::try_from(results["color"].clone()).unwrap();
    let channel = |part: f64| {
        let byte = (part * 255.0).round();
        assert!((0.0..=255.0).contains(&byte), "{part}");
        format!("{byte}").parse::<u8>().unwrap()
    };
    u32::from_be_bytes([0xff, channel(red), channel(green), channel(blue)])
}

/// Draws until the question is on the screen, and a moment longer, as
/// its button that gives answers nothing until then (ADR 111).
fn asked(session: &mut Session) {
    session.eventually(question_up);
    // Half a second from when the portal is told it was shown, which on a
    // busy machine is a while after.
    std::thread::sleep(Duration::from_secs(1));
}

/// Says yes, as a user does: the keyboard to the button that gives, from
/// The screen, every fourth pixel across and down: enough to see a ring
/// move.
fn looks(session: &mut Session) -> Vec<u32> {
    let picture = session.draw();
    let at = |y| (0..WIDTH).step_by(4).map(move |x| (x, y));
    let all = (0..HEIGHT).step_by(4).flat_map(at);
    all.map(|(x, y)| picture.at(x, y)).collect()
}

/// Moves the keyboard from Cancel to the button that gives with Tab, and
/// waits until its ring is seen there. A Tab before the question has been
/// seen for half a second moves nothing (ADR 111), and that half second is
/// the portal's own, from when it takes in that the question was shown,
/// which on a busy machine is any while after: so Tab is pressed until the
/// ring moves, the half second waiting for at most two seconds however
/// many come too soon. Tabs still on their way as the ring moves leave the
/// keyboard where it is, on the last button, but start its wait there
/// again, which [`until_taken`] waits out.
fn tabbed(session: &mut Session) {
    let before = looks(session);
    let mut turns = 0;
    session.eventually(|session| {
        let moved = looks(session) != before;
        if !moved && tried(&mut turns) {
            press(session, key::TAB);
        }
        moved
    });
}

/// How many turns of a wait go by from one try to the next: enough that a
/// program slow to read what it is sent does not have its socket filled,
/// and few enough that the next try comes soon after one could give.
const RETRIED: u32 = 20;

/// Whether this turn of a wait is one to try again in, the first being.
fn tried(turns: &mut u32) -> bool {
    let now = turns.is_multiple_of(RETRIED);
    *turns += 1;
    now
}

/// Does `act`, on the question, until it is taken down: what gives counts
/// only once the question has been seen, or the keyboard has rested, for
/// half a second (ADR 111), by the portal's own clock, which on a busy
/// machine runs on well past anything a test could wait. Each is done
/// only while the question is on the screen, so that it reaches the
/// question: one too soon gives nothing, and one after it gave reaches the
/// question taken down, which takes nothing more. Whether it is up is seen
/// with nothing taken in from programs before `act`, which would otherwise
/// reach what came up in its place, as what a picture is to be of. Each
/// frame it is seen in is shown, as a screen would show it: one drawn and
/// not shown is dropped for the next, and the portal told so, which is not
/// the question seen.
fn until_taken(session: &mut Session, act: impl Fn(&mut Session)) {
    let mut turns = 0;
    session.eventually(|session| {
        let up = drawn_up(session);
        session.present(None, None);
        if up && tried(&mut turns) {
            act(session);
        }
        !up
    });
}

/// Cancel where it starts, and Enter.
fn yes(session: &mut Session) {
    tabbed(session);
    until_taken(session, |session| press(session, key::RETURN));
}

/// Whether the question is on the screen, the frame drawn being shown on
/// it, as a screen would show it: the portal counts the question as seen
/// from when the compositor says so (ADR 111).
fn question_up(session: &mut Session) -> bool {
    let up = drawn_up(session);
    session.present(None, None);
    // And the programs told so.
    session.step();
    up
}

/// Whether the question is in a frame drawn now, nothing that programs
/// asked for meanwhile taken in.
fn drawn_up(session: &mut Session) -> bool {
    let looks = Theme::default()
        .style(Part::Question, States::NONE)
        .background;
    let shown = u32::from_be_bytes([looks.alpha, looks.red, looks.green, looks.blue]);
    session.draw().at(WIDTH / 2, HEIGHT / 2) == shown
}

/// Draws until the application has been answered, and returns how.
fn answered(session: &mut Session, asking: JoinHandle<Answered>) -> Answered {
    session.eventually(|session| {
        shown_frame(session);
        asking.is_finished()
    });
    asking.join().unwrap()
}

fn press(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

/// Clicks at a place on the question, which is in the middle of the
/// screen and 440 by 150.
fn click(session: &mut Session, (x, y): (i32, i32)) {
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let at = Input::Motion {
        x: f64::from(left + x),
        y: f64::from(top + y),
    };
    session.compositor_mut().input(at, 0);
    session.step();
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
}

/// The file an address is for.
fn file(results: &HashMap<String, OwnedValue>) -> PathBuf {
    let address = results["uri"].downcast_ref::<&str>().unwrap();
    let path = address.strip_prefix("file://").unwrap().replace("%20", " ");
    PathBuf::from(path)
}

/// The colour at a place in a saved picture, as `0xAARRGGBB`.
fn colour(path: &Path, (x, y): (usize, usize)) -> u32 {
    let reading = BufReader::new(std::fs::File::open(path).unwrap());
    let mut reader = png::Decoder::new(reading).read_info().unwrap();
    let mut pixels = vec![0; reader.output_buffer_size().unwrap()];
    let info = reader.next_frame(&mut pixels).unwrap();
    let at = (y * usize::try_from(info.width).unwrap() + x) * 3;
    u32::from_be_bytes([0xff, pixels[at], pixels[at + 1], pixels[at + 2]])
}

/// May ask the user over everything and take the picture, as the
/// compositor starts it.
const ITS_OWN: Roles = Roles::PANEL.with(Roles::OVERLAY).with(Roles::CAPTURE);

#[test]
fn an_application_is_given_a_picture_once_the_user_says_so() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);

    let asking = ask(&daemon, "a");
    asked(&mut session);
    assert!(!asking.is_finished(), "it waits for the user");
    // A key that is neither yes nor no answers nothing, and keeps the
    // keyboard on Cancel; Tab moves it to Take picture, where Enter at once
    // after, twice, gives nothing, too soon after the move (ADR 111).
    press(&mut session, key::A);
    tabbed(&mut session);
    press(&mut session, key::RETURN);
    press(&mut session, key::RETURN);
    // Enter, once it may, gives, and then picks what the picture is of:
    // every screen.
    let (response, results) =
        acted_until_answered(&mut session, asking, |session: &mut Session| {
            press(session, key::RETURN);
        });
    assert_eq!(response, 0);

    // The picture is among the user's pictures, and the question that
    // led to it is not in it.
    let path = file(&results);
    let folder = session.config.path().join("Pictures/Screenshots");
    assert_eq!(path.parent(), Some(folder.as_path()));
    assert_eq!(colour(&path, (10, 10)), RED);
    let middle = (
        usize::try_from(WIDTH / 2).unwrap(),
        usize::try_from(HEIGHT / 2).unwrap(),
    );
    assert_eq!(colour(&path, middle), BACKGROUND);
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);
}

#[test]
fn an_application_is_refused_when_the_user_says_no() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "b");
    asked(&mut session);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking), (1, HashMap::new()));
    assert!(
        !session.config.path().join("Pictures").exists(),
        "nothing was taken"
    );
}

/// Steps and draws, with no time passing, until what is drawn is as
/// `seen` says, and says whether it came to be.
fn at_once(session: &mut Session, seen: impl Fn(&Picture) -> bool) -> bool {
    (0..5000).any(|_| {
        session.step();
        let picture = shown_frame(session);
        std::thread::sleep(Duration::from_millis(1));
        seen(&picture)
    })
}

#[test]
fn the_question_casts_the_shadow_of_its_part_and_takes_it_with_it_at_once() {
    // Round the box, which is 440 across in the middle of the screen; and
    // however long the theme says the part takes to change.
    let theme = "dialog.question { transition: 1s linear; box-shadow: 0 0 0 8px #00000080; }\n";
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let (left, middle) = ((WIDTH - 440) / 2, HEIGHT / 2);
    // It comes, and goes, with no time passing: it does not fade, so that
    // it is not in a picture of the screen it leads to.
    let looks = Theme::default()
        .style(Part::Question, States::NONE)
        .background;
    let shown = u32::from_be_bytes([looks.alpha, looks.red, looks.green, looks.blue]);
    let asking = ask(&daemon, "s");
    let up = |picture: &Picture| picture.at(WIDTH / 2, middle) == shown;
    assert!(at_once(&mut session, up), "it is up at once");
    let picture = session.draw();
    let beside = picture.at(left - 4, middle);
    assert!(
        beside != BACKGROUND && shaded(beside, BACKGROUND),
        "beside it: {beside:#x}"
    );
    assert_eq!(picture.at(left - 12, middle), BACKGROUND, "and no further");

    press(&mut session, key::ESCAPE);
    let gone = |picture: &Picture| {
        let gone = picture.at(WIDTH / 2, middle) == BACKGROUND;
        assert!(
            !gone || picture.at(left - 4, middle) == BACKGROUND,
            "its shadow with it"
        );
        gone
    };
    assert!(at_once(&mut session, gone), "it is gone at once");
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn the_buttons_say_yes_and_no_and_the_rest_of_the_box_nothing() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);

    let asking = ask(&daemon, "c");
    asked(&mut session);
    click(&mut session, (220, 30));
    session.advance(Duration::from_millis(50));
    assert!(!asking.is_finished(), "a click on what is said is nothing");
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    button_at(&mut session, (left + 360, top + 114), RIGHT);
    session.advance(Duration::from_millis(50));
    assert!(!asking.is_finished(), "nor one of another button");
    click(&mut session, (228, 114));
    assert_eq!(answered(&mut session, asking).0, 1, "cancelled");
    // Gone, before the next is asked, so that it is the next that is seen.
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);

    let asking = ask(&daemon, "d");
    asked(&mut session);
    until_taken(&mut session, pressed_on_give);
    // Then every screen, with Enter, once what is picked from is up.
    let picked = acted_until_answered(&mut session, asking, |session: &mut Session| {
        press(session, key::RETURN);
    });
    assert_eq!(picked.0, 0, "taken");
}

#[test]
fn a_question_taller_than_the_screen_runs_off_its_foot_whole_and_is_still_refused_by_escape() {
    // A sandboxed application's identifier, as long as one may be, said
    // whole, makes the box taller than a short screen: it is drawn as it is
    // laid out, its buttons below the screen, and never squashed into the
    // screen's height, where a press would be taken as on the buttons where
    // they were laid out, not where they were drawn (#400).
    let daemon = Daemon::start();
    let mut session = Session::new();
    let tall = 300;
    session.resize_screen((WIDTH, tall));
    let _running = start(&mut session, &daemon, ITS_OWN);
    let app = format!("org.example.{}", "W".repeat(243));
    let asking = ask_as(&daemon, ("e", "Screenshot"), &app);
    let looks = |part, states| {
        let looks = Theme::default().style(part, states).background;
        u32::from_be_bytes([looks.alpha, looks.red, looks.green, looks.blue])
    };
    let box_looks = looks(Part::Question, States::NONE);
    let give_looks = looks(Part::QuestionButton, States::NONE.with(State::Active));
    // Its padding on the left, near the top of the screen and near its
    // foot, clear of its rounded corners.
    let left = (WIDTH - 440) / 2 + 6;
    session.eventually(|session| {
        let picture = shown_frame(session);
        picture.at(left, 20) == box_looks && picture.at(left, tall - 21) == box_looks
    });
    let picture = shown_frame(&mut session);
    let all = (0..tall).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let given = all.filter(|&(x, y)| picture.at(x, y) == give_looks).count();
    assert_eq!(given, 0, "the button that gives is below the screen");
    let refused = acted_until_answered(&mut session, asking, |session: &mut Session| {
        press(session, key::ESCAPE);
    });
    assert_eq!(refused.0, 1, "refused");
}

#[test]
fn the_button_under_the_pointer_is_lit_until_the_pointer_leaves() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "lit");
    asked(&mut session);
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    // The box, as drawn: the pointer itself is not drawn in these tests.
    let the_box = |session: &mut Session| {
        let picture = session.draw();
        let places = (top..top + 150).flat_map(|y| (left..left + 440).map(move |x| (x, y)));
        places.map(|(x, y)| picture.at(x, y)).collect::<Vec<_>>()
    };
    // On what is said, nothing is lit.
    point_at(&mut session, (left + 220, top + 30));
    let unlit = the_box(&mut session);
    // On Cancel, it is; and once the pointer has left the box, it is not.
    point_at(&mut session, (left + 228, top + 114));
    session.eventually(|session| the_box(session) != unlit);
    point_at(&mut session, (10, 10));
    session.eventually(|session| the_box(session) == unlit);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn one_question_is_asked_at_a_time_and_one_withdrawn_goes() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let first = ask(&daemon, "e");
    asked(&mut session);
    let second = ask(&daemon, "f");
    assert_eq!(answered(&mut session, second).0, 2, "while another is up");
    let colour = ask_by(&daemon, "f_colour", "PickColor");
    assert_eq!(answered(&mut session, colour).0, 2, "nor a colour");

    // A withdrawal of a request that is not the one asked changes
    // nothing; of the one asked, it goes, and is answered as refused.
    let peer = daemon.peer();
    let other = "/org/freedesktop/portal/desktop/request/1_1/elsewhere";
    peer.call_method(Some(NAME), other, Some(REQUEST), "Close", &())
        .unwrap();
    session.advance(Duration::from_millis(50));
    assert!(!first.is_finished());
    let request = "/org/freedesktop/portal/desktop/request/1_1/e";
    peer.call_method(Some(NAME), request, Some(REQUEST), "Close", &())
        .unwrap();
    assert_eq!(answered(&mut session, first).0, 1);
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);
}

#[test]
fn without_leave_to_take_pictures_the_application_is_told_it_failed() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, Roles::PANEL.with(Roles::OVERLAY));
    let asking = ask(&daemon, "g");
    asked(&mut session);
    yes(&mut session);
    assert_eq!(answered(&mut session, asking), (2, HashMap::new()));
}

#[test]
fn a_colour_is_picked_from_whichever_screen_the_pointer_is_on() {
    let daemon = Daemon::start();
    let theme = "desktop { background: #00ff00; }";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    session.add_output((320, 240));
    let mut app = session.connect();
    session.open(&mut app, "app", (300, 200), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    // The second screen's picture is taken once it has been drawn.
    let drawn = |session: &mut Session| drop(session.draw_on(1));

    // From the second, after the pointer was over the first. The loupe
    // is beside the pointer, below and to the right, and its ring at its
    // edge: then the picture is up.
    let asking = ask_by(&daemon, "second", "PickColor");
    point_at(&mut session, (100, 60));
    loupe_up(&mut session, (100, 60), RED, drawn);
    let act = |session: &mut Session| {
        drawn(session);
        button_at(session, (WIDTH + 100, 100), LEFT);
    };
    let (response, results) = acted_until_answered(&mut session, asking, act);
    assert_eq!((response, picked(&results)), (0, GREEN));

    // And from the first, where the window is: clicked once the picture
    // is up, as a click before would reach the window.
    let asking = ask_by(&daemon, "first", "PickColor");
    point_at(&mut session, (100, 60));
    loupe_up(&mut session, (100, 60), RED, drawn);
    // Picking gives only a moment after it is up (ADR 111), by the
    // portal's clock, so it is clicked until it gives, every so many turns.
    // Each click is only while the loupe is in a frame drawn with nothing
    // taken in from programs since, the pointer already where it clicks:
    // so it reaches the picture, or, once that has given, the picture
    // taken down, which takes nothing more; never the window under it.
    let mut turns = 0;
    session.eventually(|session| {
        drawn(session);
        let up = session.draw().at(100 + 24 + 1, 60 + 24 + 60) != RED;
        if up && tried(&mut turns) {
            click_here(session);
        }
        drop(shown_frame(session));
        asking.is_finished()
    });
    let (response, results) = asking.join().unwrap();
    assert_eq!((response, picked(&results)), (0, RED));
}

#[test]
fn an_application_is_given_the_colour_the_user_picks_from_the_screen() {
    // Picked from the desktop, which a click or a key before the picture
    // is up does nothing to: until it is, there is nothing to tell it by.
    let daemon = Daemon::start();
    let theme = "desktop { background: #00ff00; }";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let (corner, middle) = ((WIDTH - 5, HEIGHT - 5), (WIDTH / 2, HEIGHT / 2));

    // A click of the left button picks the colour where it is.
    for (request, at) in [("pick_a", corner), ("pick_b", middle)] {
        let asking = ask_by(&daemon, request, "PickColor");
        let act = |session: &mut Session| button_at(session, at, LEFT);
        let (response, results) = acted_until_answered(&mut session, asking, act);
        assert_eq!((response, picked(&results)), (0, GREEN));
    }

    // So does Enter, where the pointer is, once that is known.
    let asking = ask_by(&daemon, "pick_c", "PickColor");
    let act = |session: &mut Session| {
        let at = Input::Motion { x: 10.0, y: 10.0 };
        session.compositor_mut().input(at, 0);
        session.step();
        press(session, key::RETURN);
    };
    let (response, results) = acted_until_answered(&mut session, asking, act);
    assert_eq!((response, picked(&results)), (0, GREEN));

    // Escape, or a button other than the left, picks nothing. Each is
    // done once, with the picture up: done until the answer comes, the
    // last Escape could reach the next question and be its answer.
    let asking = ask_by(&daemon, "pick_d", "PickColor");
    picture_up(&mut session, middle);
    press(&mut session, key::ESCAPE);
    assert_eq!(
        acted_until_answered(&mut session, asking, |_| ()),
        (1, HashMap::new())
    );
    let asking = ask_by(&daemon, "pick_e", "PickColor");
    picture_up(&mut session, middle);
    button_at(&mut session, middle, RIGHT);
    assert_eq!(
        acted_until_answered(&mut session, asking, |_| ()),
        (1, HashMap::new())
    );

    // Nor is one picked that the portal no longer wants.
    let asking = ask_by(&daemon, "pick_g", "PickColor");
    let peer = daemon.peer();
    let request = "/org/freedesktop/portal/desktop/request/1_1/pick_g";
    let act = |_: &mut Session| {
        peer.call_method(Some(NAME), request, Some(REQUEST), "Close", &())
            .unwrap();
    };
    assert_eq!(
        acted_until_answered(&mut session, asking, act),
        (1, HashMap::new())
    );
}

#[test]
fn picking_a_colour_the_pointer_is_a_crosshair_beside_a_loupe() {
    let daemon = Daemon::start();
    let theme = "desktop { background: #00ff00; }";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let themes = session.install_cursors("default", &[("default", 8, BLUE), ("crosshair", 8, RED)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let _running = start(&mut session, &daemon, ITS_OWN);

    // The pointer is a crosshair once the picture is up, and the loupe is
    // below and to the right of it.
    let asking = ask_by(&daemon, "loupe", "PickColor");
    point_at(&mut session, (200, 200));
    session.eventually(|session| shown_frame(session).at(203, 203) == RED);
    let looks = Theme::default().style(Part::Question, States::NONE);
    let ring = looks.border.top.color;
    let ring = u32::from_be_bytes([ring.alpha, ring.red, ring.green, ring.blue]);
    let (left, top) = (200 + 24, 200 + 24);
    let picture = session.draw();
    assert_eq!(picture.at(left + 60, top), ring, "its ring");
    assert_eq!(picture.at(left + 60, top + 60), GREEN, "what it shows");
    assert_eq!(
        picture.at(left + 56, top + 60),
        WHITE,
        "round the pixel picked"
    );
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking), (1, HashMap::new()));
}

/// Says yes to the question, and draws until what the picture is to be
/// of is up to be picked: the screen is dimmed.
fn yes_and_picking(session: &mut Session) {
    yes(session);
    session.eventually(|session| session.draw().at(WIDTH - 5, HEIGHT - 5) != BACKGROUND);
}

/// Takes every screen, as one, with Enter, pressed until what is picked
/// from goes: it takes Enter only once it has been up a moment (ADR 111),
/// by a clock of its own, each frame shown as a screen would show it.
fn pick_every_screen(session: &mut Session) {
    let mut turns = 0;
    session.eventually(|session| {
        let picking = shown_frame(session).at(WIDTH - 5, HEIGHT - 5) != BACKGROUND;
        if picking && tried(&mut turns) {
            press(session, key::RETURN);
        }
        !picking
    });
}

/// Presses the left button at `from`, moves to `to`, and lets go.
fn drag(session: &mut Session, from: (i32, i32), to: (i32, i32)) {
    let at = |(x, y): (i32, i32)| Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at(from), 0);
    session.step();
    for (pressed, place) in [(true, from), (false, to)] {
        session.compositor_mut().input(at(place), 0);
        session.step();
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
        session.step();
    }
}

#[test]
fn an_application_is_given_what_the_user_picks_of_the_screen() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "region");
    asked(&mut session);
    yes_and_picking(&mut session);
    drag(&mut session, (5, 5), (105, 55));
    let (response, results) = answered(&mut session, asking);
    assert_eq!(response, 0);
    let path = file(&results);
    let decoded = png::Decoder::new(BufReader::new(std::fs::File::open(&path).unwrap()));
    let info = decoded.read_info().unwrap().info().clone();
    assert_eq!(
        (info.width, info.height),
        (100, 50),
        "the region and no more"
    );
    assert_eq!(colour(&path, (5, 5)), RED);
}

/// Where the first window that can be seen is: its middle, and its size.
fn first_window(session: &mut Session, ipc: &Path) -> ((i32, i32), (u32, u32)) {
    let mut peer = omorfos_ipc::Client::connect(ipc).unwrap();
    let reply = session.ask(&mut peer, &omorfos_ipc::Request::Placed);
    let place = reply.into_placed().unwrap().remove(0);
    let along = |at: u32, size: u32| i32::try_from(at + size / 2).unwrap();
    let middle = (along(place.x, place.width), along(place.y, place.height));
    (middle, (place.width, place.height))
}

#[test]
fn an_application_is_given_the_window_the_user_clicks_on_whole() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let ipc = session.listen();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let (middle, size) = first_window(&mut session, &ipc);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "window");
    asked(&mut session);
    yes_and_picking(&mut session);
    drag(&mut session, middle, middle);
    let (response, results) = answered(&mut session, asking);
    assert_eq!(response, 0);
    let path = file(&results);
    let decoded = png::Decoder::new(BufReader::new(std::fs::File::open(&path).unwrap()));
    let info = decoded.read_info().unwrap().info().clone();
    assert_eq!((info.width, info.height), size, "the window and no more");
    assert_eq!(colour(&path, (0, 0)), RED);
}

#[test]
fn a_window_picked_that_has_gone_is_a_failure() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let ipc = session.listen();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let (middle, _) = first_window(&mut session, &ipc);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "gone");
    asked(&mut session);
    yes_and_picking(&mut session);
    let at = Input::Motion {
        x: f64::from(middle.0),
        y: f64::from(middle.1),
    };
    session.compositor_mut().input(at, 0);
    session.step();
    let button = |pressed| Input::Button {
        button: LEFT,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    session.step();
    // It closes while the button is down, after it was shown to be picked.
    window.role.destroy();
    window.xdg_surface.destroy();
    window.surface.destroy();
    session.roundtrip(&mut app);
    session.compositor_mut().input(button(false), 0);
    assert_eq!(answered(&mut session, asking), (2, HashMap::new()));
}

#[test]
fn once_a_picture_is_given_the_screen_is_no_longer_taken() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "done");
    asked(&mut session);
    yes_and_picking(&mut session);
    pick_every_screen(&mut session);
    assert_eq!(answered(&mut session, asking).0, 0);
    // The portal stays, and so would what it took pictures with, and the
    // mark that says the screen is being taken, were it not let go.
    session.eventually(|session| {
        session.draw();
        !session.compositor().captured(&session.output())
    });
}

#[test]
fn picking_nothing_is_saying_no() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "nothing");
    asked(&mut session);
    yes_and_picking(&mut session);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking), (1, HashMap::new()));
}

#[test]
fn a_picture_withdrawn_while_it_is_picked_is_refused_at_once() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "withdrawn");
    asked(&mut session);
    yes_and_picking(&mut session);
    let peer = daemon.peer();
    let request = "/org/freedesktop/portal/desktop/request/1_1/withdrawn";
    peer.call_method(Some(NAME), request, Some(REQUEST), "Close", &())
        .unwrap();
    assert_eq!(answered(&mut session, asking), (1, HashMap::new()));
    // What it would have been picked from is up until the user is done
    // with it, and nothing more comes of it; then the next is asked.
    press(&mut session, key::RETURN);
    session.eventually(|session| session.draw().at(WIDTH - 5, HEIGHT - 5) == BACKGROUND);
    // The portal hears what was picked a moment after the picker has gone,
    // on its own time: until then, what is asked is taken for asked while
    // it is still picked, as a person could not ask so soon, and fails at
    // once. So it is asked until it goes up, however long that takes, as
    // long as the machine is not so slow that something else is wrong.
    let until = Instant::now() + Duration::from_secs(10);
    let mut tried = 0;
    let next = loop {
        tried += 1;
        let asking = ask(&daemon, &format!("after_{tried}"));
        session.eventually(|session| asking.is_finished() || question_up(session));
        if !asking.is_finished() {
            break asking;
        }
        assert_eq!(asking.join().unwrap().0, 2, "failed, as still picked");
        assert!(Instant::now() < until, "still picked after {tried} asks");
        std::thread::sleep(Duration::from_millis(50));
    };
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, next).0, 1);
    let folder = session.config.path().join("Pictures/Screenshots");
    assert!(!folder.exists(), "no picture saved that nobody wanted");
}

/// Another program takes the portal's name, as `xdg-desktop-portal` started
/// again does, and is returned: the one before is no longer the portal.
fn another_portal(daemon: &Daemon) -> Connection {
    use zbus::fdo::RequestNameFlags;
    let portal = Builder::address(daemon.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let flags = RequestNameFlags::ReplaceExisting | RequestNameFlags::AllowReplacement;
    portal
        .request_name_with_flags("org.freedesktop.portal.Desktop", flags)
        .unwrap();
    portal
}

#[test]
fn a_portal_started_again_takes_down_the_question_the_one_before_put_up() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "before");
    asked(&mut session);
    let _portal = another_portal(&daemon);
    assert_eq!(answered(&mut session, asking), (1, HashMap::new()));
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);
}

#[test]
fn a_portal_started_again_while_a_picture_is_picked_wants_it_no_more() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "picked_before");
    asked(&mut session);
    yes_and_picking(&mut session);
    let _portal = another_portal(&daemon);
    assert_eq!(answered(&mut session, asking), (1, HashMap::new()));
    // As when it is withdrawn, what it would have been picked from is up
    // until the user is done with it.
    press(&mut session, key::RETURN);
    session.eventually(|session| session.draw().at(WIDTH - 5, HEIGHT - 5) == BACKGROUND);
}

#[test]
fn a_picture_picked_that_cannot_be_saved_is_a_failure() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    // Where pictures go is a file, which nothing can be saved in.
    std::fs::write(session.config.path().join("Pictures"), "").unwrap();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "unsaved");
    asked(&mut session);
    yes_and_picking(&mut session);
    pick_every_screen(&mut session);
    assert_eq!(answered(&mut session, asking), (2, HashMap::new()));
}

#[test]
fn a_colour_cannot_be_picked_without_leave_to_take_pictures() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, Roles::PANEL.with(Roles::OVERLAY));
    let asking = ask_by(&daemon, "pick_f", "PickColor");
    assert_eq!(answered(&mut session, asking), (2, HashMap::new()));
}

#[test]
fn not_let_put_a_question_on_the_screen_the_application_is_refused() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, Roles::CAPTURE);
    let asking = ask(&daemon, "h");
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn where_nothing_can_be_asked_the_application_is_told_at_once() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    // In a sandbox, it is not even shown how a question is put up.
    let mut flatpak = session.connect_plain();
    let path = session.config.path().join("sandbox");
    let _open = flatpak.sandbox(&path);
    session.roundtrip(&mut flatpak);
    let runtime = session.config.path().to_owned();
    let variables = [
        ("XDG_RUNTIME_DIR", runtime.clone().into_os_string()),
        ("WAYLAND_DISPLAY", path.into_os_string()),
        ("HOME", runtime.into_os_string()),
        ("DBUS_SESSION_BUS_ADDRESS", OsString::from(&daemon.address)),
    ];
    let _running = std::thread::spawn(move || {
        let variable = |name: &str| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| value.clone())
        };
        xdg_desktop_portal_omorfos::start(&variable).to_string()
    });
    let peer = daemon.peer();
    let bus = "org.freedesktop.DBus";
    session.eventually(|session| {
        session.step();
        let asked = peer.call_method(Some(bus), "/", Some(bus), "NameHasOwner", &(NAME,));
        asked.unwrap().body().deserialize::<bool>().unwrap()
    });
    let asking = ask(&daemon, "k");
    assert_eq!(answered(&mut session, asking).0, 2);
}

#[test]
fn it_ends_when_the_bus_does_and_needs_no_configuration_it_can_watch() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    // A home that is a file has no folder in it to watch.
    let home = session.config.path().join("file");
    std::fs::write(&home, "").unwrap();
    let running = start_at_home(&mut session, &daemon, ITS_OWN, &home);
    drop(daemon);
    session.eventually(|session| {
        session.step();
        running.is_finished()
    });
    let said = running.join().unwrap();
    assert!(said.starts_with("the bus has gone"), "{said}");
}

#[test]
fn a_question_whose_screen_goes_is_taken_for_a_no() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "i");
    asked(&mut session);
    let only = session.output();
    session.compositor_mut().remove_output(&only);
    session.eventually(|session| {
        session.step();
        asking.is_finished()
    });
    assert_eq!(asking.join().unwrap().0, 1);
}

#[test]
fn the_question_takes_the_look_of_the_theme_and_ends_with_the_session() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let running = start(&mut session, &daemon, ITS_OWN);
    // How the desktop looks is told as well as asked about.
    let peer = daemon.peer();
    let settings = Some("org.freedesktop.impl.portal.Settings");
    let looks = ("org.freedesktop.appearance", "color-scheme");
    let reply = peer
        .call_method(Some(NAME), PATH, settings, "Read", &looks)
        .unwrap();
    let scheme: OwnedValue = reply.body().deserialize().unwrap();
    assert_eq!(scheme.downcast_ref::<u32>().unwrap(), 1, "dark");
    let asking = ask(&daemon, "j");
    asked(&mut session);
    // Its configuration is where a session's is, under its home.
    let config = session.config.path().join(".config/omorfos");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(
        config.join("theme.css"),
        "dialog.question { background: #ff0000; }",
    )
    .unwrap();
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == RED);
    drop(session);
    assert_eq!(running.join().unwrap(), "the session ended");
    drop(asking);
}

#[test]
fn a_question_whose_theme_changes_while_it_is_up_is_laid_out_and_answered_anew() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "relaid");
    asked(&mut session);
    // What is asked and its line, at 30pt, are taller than they were: the
    // box grows, in the middle of the screen, its buttons as far from its
    // foot as before, 36.
    let config = session.config.path().join(".config/omorfos");
    std::fs::create_dir_all(&config).unwrap();
    let theme = "dialog.question { background: #ff0000; font-size: 30pt; }\n\
                 dialog.question > detail { font-size: 30pt; }\n";
    std::fs::write(config.join("theme.css"), theme).unwrap();
    let was = (HEIGHT - 150) / 2;
    let top = |session: &mut Session| {
        let picture = session.draw();
        (0..HEIGHT).find(|&y| picture.at(WIDTH / 2 + 100, y) == RED)
    };
    // Drawn anew, down to its foot.
    let grown = |session: &mut Session| {
        let top = top(session).filter(|top| *top < was - 10)?;
        let foot = HEIGHT - top;
        (session.draw().at(WIDTH / 2 + 100, foot - 4) == RED).then_some(foot)
    };
    session.eventually(|session| grown(session).is_some());
    let foot = grown(&mut session).unwrap();
    // The button that gives is in the accent, its words larger and so it
    // wider; where the one that says no is drawn now, left of it, it is
    // pressed.
    let accent = Theme::parse(theme).unwrap();
    let accent = accent.style(Part::QuestionButton, States::NONE.with(State::Active));
    let accent = accent.background;
    let accent = u32::from_be_bytes([0xff, accent.red, accent.green, accent.blue]);
    let picture = session.draw();
    let gives = (0..WIDTH)
        .find(|&x| picture.at(x, foot - 36) == accent)
        .unwrap();
    let at = Input::Motion {
        x: f64::from(gives - 16),
        y: f64::from(foot - 36),
    };
    session.compositor_mut().input(at, 0);
    session.step();
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    assert_eq!(answered(&mut session, asking).0, 1, "cancelled");
}

#[test]
fn a_question_laid_out_anew_waits_half_a_second_again_before_it_gives() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "rearmed");
    asked(&mut session);
    // Larger, the button that gives reaches further left, over what was
    // drawn before: a click aimed at that picture is not taken for it.
    let config = session.config.path().join(".config/omorfos");
    std::fs::create_dir_all(&config).unwrap();
    let theme = "dialog.question { background: #ff0000; }\n\
                 dialog.question > button { font-size: 30pt; }\n";
    std::fs::write(config.join("theme.css"), theme).unwrap();
    let accent = Theme::parse(theme).unwrap();
    let accent = accent
        .style(Part::QuestionButton, States::NONE.with(State::Active))
        .background;
    let accent = u32::from_be_bytes([0xff, accent.red, accent.green, accent.blue]);
    let laid = |session: &mut Session| {
        let picture = session.draw();
        let top = (0..HEIGHT).find(|&y| picture.at(WIDTH / 2 + 200, y) == RED)?;
        let row = HEIGHT - top - 36;
        let gives = (0..WIDTH).find(|&x| picture.at(x, row) == accent)?;
        (gives < (WIDTH - 440) / 2 + 300).then_some((gives, row))
    };
    session.eventually(|session| laid(session).is_some());
    let (gives, row) = laid(&mut session).unwrap();
    let on_give = Input::Motion {
        x: f64::from(gives + 8),
        y: f64::from(row),
    };
    session.compositor_mut().input(on_give, 0);
    session.step();
    click_here(&mut session);
    for_real(&mut session, Duration::from_millis(200));
    assert!(
        laid(&mut session).is_some(),
        "a click as it changed gave nothing, and the question is still up"
    );
    // Half a second after, it gives.
    std::thread::sleep(Duration::from_secs(1));
    assert!(laid(&mut session).is_some(), "still asked, a second on");
    session.compositor_mut().input(on_give, 0);
    session.step();
    click_here(&mut session);
    assert!(given(&mut session, asking), "given, once it was seen");
}

#[test]
fn a_theme_written_where_the_portal_could_not_watch_is_taken_all_the_same() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    // Where its configuration is is under a file, so that it cannot be
    // watched, as when the user may have no more watchers (#308).
    let above = session.config.path().join(".config");
    std::fs::write(&above, "").unwrap();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "unwatched");
    asked(&mut session);
    std::fs::remove_file(&above).unwrap();
    let config = above.join("omorfos");
    std::fs::create_dir_all(&config).unwrap();
    let theme = "dialog.question { background: #ff0000; }";
    std::fs::write(config.join("theme.css"), theme).unwrap();
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == RED);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

/// The first line of the question, as drawn, from asking it for
/// `org.example.App` with what `prepare` puts in the program's home first.
fn first_line(prepare: impl Fn(&Path)) -> Vec<u32> {
    first_line_in("", prepare)
}

/// The same, by a portal in the locale `language` names.
fn first_line_in(language: &str, prepare: impl Fn(&Path)) -> Vec<u32> {
    let daemon = Daemon::start();
    let mut session = Session::new();
    prepare(session.config.path());
    let home = session.config.path().to_owned();
    let _running = start_with(&mut session, &daemon, ITS_OWN, (&home, "", language));
    let asking = ask(&daemon, "named");
    asked(&mut session);
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let picture = session.draw();
    let line = (top + 20..top + 44).flat_map(|y| (left + 20..left + 420).map(move |x| (x, y)));
    let pixels = line.map(|(x, y)| picture.at(x, y)).collect();
    press(&mut session, key::ESCAPE);
    answered(&mut session, asking);
    pixels
}

#[test]
fn the_question_names_an_application_as_its_desktop_entry_does() {
    let entry = |home: &Path| {
        let applications = home.join(".local/share/applications");
        std::fs::create_dir_all(&applications).unwrap();
        let said = "[Desktop Entry]\nType=Application\nName=Example\n";
        std::fs::write(applications.join("org.example.App.desktop"), said).unwrap();
    };
    // What it says differs from what it says of the same application by
    // its identifier alone: written in any font, other words are other ink.
    assert_ne!(first_line(entry), first_line(|_| ()));
}

#[test]
fn the_question_is_asked_in_the_language_of_the_session() {
    // Written in any font, other words are other ink; and a language it
    // has no words in is English.
    let english = first_line(|_| ());
    assert_ne!(first_line_in("pl_PL.UTF-8", |_| ()), english);
    assert_eq!(first_line_in("xx_XX.UTF-8", |_| ()), english);
}

#[test]
fn the_question_is_drawn_at_the_scale_of_its_screen() {
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("config.yaml", "output: { scale: 2 }\n")]);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "l");
    // At twice the size, the middle of the screen is well inside it.
    asked(&mut session);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn where_there_is_no_compositor_it_says_so() {
    let variable = |name: &str| match name {
        "HOME" | "XDG_RUNTIME_DIR" => Some(OsString::from("/nowhere")),
        "WAYLAND_DISPLAY" => Some(OsString::from("wayland-none")),
        _ => None,
    };
    let said = xdg_desktop_portal_omorfos::start(&variable).to_string();
    assert!(said.starts_with("/nowhere/wayland-none: "), "{said}");
}

#[test]
fn after_a_picture_is_taken_the_next_is_asked_about_too() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    for request in ["m", "n", "o"] {
        let asking = ask(&daemon, request);
        asked(&mut session);
        yes_and_picking(&mut session);
        let picked = acted_until_answered(&mut session, asking, |session: &mut Session| {
            press(session, key::RETURN);
        });
        assert_eq!(picked.0, 0, "{request}");
        session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);
    }
}

#[test]
fn a_key_pressed_before_a_question_is_up_does_not_answer_it() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let first = ask(&daemon, "p");
    asked(&mut session);
    // The first is answered, and from here the compositor does nothing
    // until the key is pressed: so the box answered is still where the
    // keyboard is, though the portal has taken it down.
    press(&mut session, key::ESCAPE);
    session.step();
    assert_eq!(waited(first).0, 1);
    // Of two asked at once, one is asked about and the other refused at
    // once, which says that the one is.
    let (one, other) = (ask(&daemon, "q"), ask(&daemon, "r"));
    let until = Instant::now() + Duration::from_secs(10);
    while !one.is_finished() && !other.is_finished() {
        assert!(Instant::now() < until, "neither was answered");
        std::thread::sleep(Duration::from_millis(1));
    }
    let (refused, asking) = if one.is_finished() {
        (one, other)
    } else {
        (other, one)
    };
    // Failed at once for the reason the test is about: one is up.
    assert_eq!(refused.join().unwrap(), (2, HashMap::new()));
    // A key meant for the box that went is no answer to the one that
    // comes: that one goes up, and waits for the user. The two look alike,
    // and nothing is up between them, as the one that comes is drawn only
    // once the compositor has made room for it.
    press(&mut session, key::RETURN);
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);
    asked(&mut session);
    assert!(!asking.is_finished(), "it waits for the user");
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

/// What an application asking was answered with, waited for without the
/// compositor doing anything meanwhile.
fn waited(asking: JoinHandle<Answered>) -> Answered {
    let until = Instant::now() + Duration::from_secs(10);
    while !asking.is_finished() {
        assert!(Instant::now() < until, "it was not answered");
        std::thread::sleep(Duration::from_millis(1));
    }
    asking.join().unwrap()
}

#[test]
fn asked_first_as_the_portal_asks_the_question_still_goes_up() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    // The portal reads the settings and the version before anything else.
    let peer = daemon.peer();
    let settings = Some("org.freedesktop.impl.portal.Settings");
    let groups: Vec<&str> = Vec::new();
    peer.call_method(Some(NAME), PATH, settings, "ReadAll", &(groups,))
        .unwrap();
    let properties = Some("org.freedesktop.DBus.Properties");
    peer.call_method(
        Some(NAME),
        PATH,
        properties,
        "Get",
        &(SCREENSHOT, "version"),
    )
    .unwrap();
    let asking = std::thread::spawn(move || {
        let path = ObjectPath::try_from("/org/freedesktop/portal/desktop/request/1_9/x").unwrap();
        let options: HashMap<&str, Value<'_>> = HashMap::from([
            ("modal", Value::from(true)),
            ("interactive", Value::from(false)),
            ("permission_store_checked", Value::from(true)),
        ]);
        let body = (path, "", "", options);
        let reply = peer.call_method(Some(NAME), PATH, Some(SCREENSHOT), "Screenshot", &body);
        reply.unwrap().body().deserialize::<Answered>().unwrap()
    });
    asked(&mut session);
    yes_and_picking(&mut session);
    let picked = acted_until_answered(&mut session, asking, |session: &mut Session| {
        press(session, key::RETURN);
    });
    assert_eq!(picked.0, 0);
}

#[test]
fn a_player_that_asks_the_desktop_over_d_bus_keeps_the_session_awake_until_it_lets_go() {
    use xdg_desktop_portal_omorfos::SCREENSAVER;

    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("config.yaml", "idle: { screen_off: 60 }\n")]);
    session.listen();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let off_at = |session: &Session| session.compositor().deadline();
    let a_minute_on = |session: &Session| Some(session.now + Duration::from_secs(60));

    let player = daemon.peer();
    let path = "/org/freedesktop/ScreenSaver";
    let asked = ("vlc", "Playing a film");
    let reply = player.call_method(
        Some(SCREENSAVER),
        path,
        Some(SCREENSAVER),
        "Inhibit",
        &asked,
    );
    let cookie: u32 = reply.unwrap().body().deserialize().unwrap();
    // Held, the user is taken to be there: the screens go off a minute
    // from now, whenever now is.
    session.eventually(|session| {
        session.advance(Duration::from_secs(10));
        off_at(session) == a_minute_on(session)
    });
    session.advance(Duration::from_secs(600));
    assert!(session.compositor().screens_on());

    player
        .call_method(
            Some(SCREENSAVER),
            path,
            Some(SCREENSAVER),
            "UnInhibit",
            &(cookie,),
        )
        .unwrap();
    session.eventually(|session| {
        session.advance(Duration::from_secs(61));
        !session.compositor().screens_on()
    });
}

/// Steps the session a while, as the question would have been answered
/// by then if it were to be.
fn a_while(session: &mut Session) {
    for _ in 0..20 {
        session.advance(Duration::from_millis(10));
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_key_typed_as_the_question_comes_up_says_nothing() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);

    // Typed for the window as the question comes up: a letter and Enter.
    // The keyboard is on Cancel, which Enter presses: nothing is given.
    let asking = ask(&daemon, "k");
    session.eventually(question_up);
    press(&mut session, key::A);
    press(&mut session, key::RETURN);
    assert_eq!(answered(&mut session, asking).0, 1, "refused");
}

#[test]
fn a_press_counts_only_let_go_on_the_button_it_went_down_on() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);

    let asking = ask(&daemon, "p");
    asked(&mut session);
    // Down on Take picture, let go on what is said above it: nothing.
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let at = |(x, y): (i32, i32)| Input::Motion {
        x: f64::from(left + x),
        y: f64::from(top + y),
    };
    let button = |pressed| Input::Button {
        button: 0x110,
        pressed,
    };
    session.compositor_mut().input(at((360, 114)), 0);
    session.compositor_mut().input(button(true), 0);
    session.compositor_mut().input(at((220, 30)), 0);
    session.compositor_mut().input(button(false), 0);
    a_while(&mut session);
    assert!(!asking.is_finished(), "let go off it");
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn a_question_put_up_after_another_starts_afresh() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);

    // The keyboard moved to Take picture, and the question refused.
    let first = ask(&daemon, "f");
    asked(&mut session);
    tabbed(&mut session);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, first).0, 1);
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == BACKGROUND);
    // The next starts with the keyboard on Cancel again: Enter refuses.
    let next = ask(&daemon, "n");
    asked(&mut session);
    press(&mut session, key::RETURN);
    assert_eq!(answered(&mut session, next).0, 1);
}

#[test]
fn left_takes_the_keyboard_back_to_cancel_where_enter_refuses() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "back");
    asked(&mut session);
    let on_cancel = looks(&mut session);
    tabbed(&mut session);
    press(&mut session, key::LEFT);
    session.eventually(|session| looks(session) == on_cancel);
    press(&mut session, key::RETURN);
    assert_eq!(answered(&mut session, asking).0, 1);
}

/// Presses Tab with Shift held.
fn back_tab(session: &mut Session) {
    let shift = |session: &mut Session, pressed| {
        let code = key::SHIFT;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    };
    shift(session, true);
    press(session, key::TAB);
    shift(session, false);
}

#[test]
fn shift_and_tab_take_the_keyboard_back_to_cancel_where_enter_refuses() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "shifted");
    asked(&mut session);
    let on_cancel = looks(&mut session);
    tabbed(&mut session);
    back_tab(&mut session);
    session.eventually(|session| looks(session) == on_cancel);
    press(&mut session, key::RETURN);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn another_key_takes_the_keyboard_back_to_cancel_where_enter_refuses() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "other");
    asked(&mut session);
    let on_cancel = looks(&mut session);
    tabbed(&mut session);
    // A letter, meant for the program under the question.
    press(&mut session, key::A);
    session.eventually(|session| looks(session) == on_cancel);
    press(&mut session, key::RETURN);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn a_modifier_leaves_the_keyboard_where_it_is() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "modified");
    asked(&mut session);
    tabbed(&mut session);
    press(&mut session, key::SHIFT);
    press(&mut session, key::CONTROL);
    // Enter on Take picture, once it may, and then on every screen.
    let (response, _) = acted_until_answered(&mut session, asking, |session: &mut Session| {
        press(session, key::RETURN);
    });
    assert_eq!(response, 0);
}

/// Steps and draws for `long` of real time, which the portal counts by.
fn for_real(session: &mut Session, long: Duration) {
    let until = Instant::now() + long;
    while Instant::now() < until {
        session.step();
        drop(session.draw());
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Whether the application was given what it asked: the question's yes
/// leads on to picking what the picture is of, which Enter then takes.
fn given(session: &mut Session, asking: JoinHandle<Answered>) -> bool {
    let (response, _) = acted_until_answered(session, asking, |session: &mut Session| {
        press(session, key::RETURN);
    });
    response == 0
}

#[test]
fn a_question_asked_behind_a_lock_waits_half_a_second_once_it_is_seen() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    // The pointer is left where the button that gives will be.
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let at = Input::Motion {
        x: f64::from(left + 360),
        y: f64::from(top + 114),
    };
    session.compositor_mut().input(at, 0);
    session.step();
    // The session is locked, and only then is the question asked.
    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    let asking = ask(&daemon, "behind");
    for_real(&mut session, Duration::from_millis(1500));
    assert!(
        !question_up(&mut session),
        "nothing of it is seen behind the lock"
    );
    assert!(!asking.is_finished());
    // Unlocked, the first thing the user does is press where the pointer is.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.step();
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    assert!(
        !given(&mut session, asking),
        "a press in the instant the question was first seen said yes"
    );
}

/// Presses and lets go of the left button where the pointer is.
fn click_here(session: &mut Session) {
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
}

/// Presses and lets go of the left button where the pointer is, as a
/// backend gives it to the compositor, within a turn.
fn clicked(compositor: &mut Compositor) {
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        compositor.input(button, 0);
    }
}

/// Puts the pointer where the button that gives will be.
fn over_take_picture(session: &mut Session) {
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let at = Input::Motion {
        x: f64::from(left + 360),
        y: f64::from(top + 114),
    };
    session.compositor_mut().input(at, 0);
    session.step();
}

#[test]
fn a_question_is_seen_from_the_first_frame_it_is_drawn_in_not_from_when_it_is_put_up() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    over_take_picture(&mut session);
    let asking = ask(&daemon, "undrawn");
    // Put up, and nothing drawn for a second and a half, as with nothing
    // drawn while the screens are off.
    let until = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < until {
        session.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    // Then drawn and shown, and clicked in the same instant: in the turn
    // that tells the portal it was shown, so that the click reaches it
    // with that, however long the test takes to come to it.
    session.eventually(|session| {
        let up = drawn_up(session);
        if !up {
            session.present(None, None);
            session.step();
        }
        up
    });
    session.present(None, None);
    session.step_then(clicked);
    assert!(
        !given(&mut session, asking),
        "a press as the question was first drawn said yes"
    );
}

#[test]
fn a_question_that_has_the_keyboard_again_waits_half_a_second_again() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    over_take_picture(&mut session);
    let asking = ask(&daemon, "relocked");
    asked(&mut session);
    // Seen and waited for, and then the session is locked over it.
    let (locker, lock, _surface) = crate::lock::lock(&mut session);
    for_real(&mut session, Duration::from_millis(1000));
    // Unlocked, and clicked in the turn the question has the keyboard
    // back in, so that the click reaches the portal with its having it,
    // however long the test takes to come to it.
    lock.unlock_and_destroy();
    locker.flush();
    session.step_then(clicked);
    assert!(
        !given(&mut session, asking),
        "a press as the question came back from under the lock said yes"
    );
}

#[test]
fn the_click_that_wakes_the_screens_does_not_answer_a_question_left_up() {
    let daemon = Daemon::start();
    let mut session = Session::with_config(&[("config.yaml", "idle: { screen_off: 5 }\n")]);
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "dozed");
    asked(&mut session);
    // Seen and waited for, the pointer left on Take picture, and then the
    // user walks away and the screens go off.
    over_take_picture(&mut session);
    crate::idle::screens_off(&mut session);
    // Back, they click to wake the screens.
    click_here(&mut session);
    session.step();
    assert!(session.compositor().screens_on(), "awake");
    for_real(&mut session, Duration::from_secs(1));
    assert!(
        question_up(&mut session),
        "the click that woke the screens answered the question"
    );
    // Seen half a second, a click gives.
    until_taken(&mut session, click_here);
    assert!(given(&mut session, asking), "a click once it was seen");
}

#[test]
fn a_question_is_seen_over_a_programs_own_picture_of_the_pointer_however_large() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    // The pointer is drawn, as on hardware, over the program's window,
    // which draws the pointer itself: a picture as large as the screen.
    session.compositor_mut().show_pointer();
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.step();
    session.roundtrip(&mut app);
    let picture = app.surface();
    app.set_cursor(Some(&picture), (50, 50));
    app.fill(&picture, (WIDTH, HEIGHT), BLUE);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    // It asks, and the question is seen in the middle of the screen, not
    // hidden under that picture until a press would answer it.
    let asking = ask(&daemon, "covered");
    session.eventually(question_up);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn a_programs_picture_of_the_pointer_put_over_a_question_from_afar_is_under_it() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    session.compositor_mut().show_pointer();
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.step();
    session.roundtrip(&mut app);
    // The program's own picture of the pointer, 256 by 256, its hot spot
    // far outside it: the picture's corner is at the question's.
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let picture = app.surface();
    app.set_cursor(Some(&picture), (50 - left, 50 - top));
    app.fill(&picture, (256, 256), BLUE);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    let asking = ask(&daemon, "doctored");
    session.eventually(question_up);
    let screen = session.draw();
    // Its words and its Cancel are seen, not the program's picture over
    // them: what the question says is what is answered.
    assert_ne!(screen.at(left + 40, top + 30), BLUE, "its words are seen");
    assert_ne!(screen.at(left + 228, top + 114), BLUE, "and its Cancel");
    assert_ne!(
        screen.at(left + 360, top + 114),
        BLUE,
        "and its button that gives"
    );
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn what_a_program_drags_is_under_a_question() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect_plain();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.step();
    let button = |session: &mut Session, pressed| {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
        session.step();
    };
    // The program has something dragged from its window, shown by a picture
    // twice as large as the screen, hung about the pointer.
    button(&mut session, true);
    session.roundtrip(&mut app);
    let icon = app.surface();
    app.drag(&window.surface, Some(&icon), "dragged");
    app.fill_moved(&icon, (2 * WIDTH, 2 * HEIGHT), BLUE, (-WIDTH, -HEIGHT));
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    assert_eq!(
        session.draw().at(WIDTH / 2, HEIGHT / 2),
        BLUE,
        "what is dragged is over the middle of the screen"
    );
    // A question comes up while it is dragged: it is over what is dragged.
    let asking = ask(&daemon, "dragged");
    session.eventually(question_up);
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let screen = session.draw();
    assert_ne!(screen.at(left + 40, top + 30), BLUE, "its words are seen");
    assert_ne!(screen.at(left + 360, top + 114), BLUE, "and its buttons");
    button(&mut session, false);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, asking).0, 1);
}

#[test]
fn a_press_while_the_keyboard_is_held_back_does_not_answer_the_question_a_prompt_was_over() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    let _running = start(&mut session, &daemon, ITS_OWN);
    let asking = ask(&daemon, "under");
    // The question is up, seen, and has waited its half second.
    asked(&mut session);
    // A prompt for a secret comes up over it, and dims it.
    let mut asker = session.connect_as(Roles::ASK);
    let shape = crate::common::LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::empty(),
        size: (100, 50),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    };
    let (surface, role) = session.open_layer(&mut asker, &shape, (100, 50), GREEN);
    for_real(&mut session, Duration::from_millis(300));
    // Some of the secret is typed, and the pointer goes to where the user
    // means to press in the prompt, which is where the question's button
    // that gives is under it.
    press(&mut session, key::A);
    over_take_picture(&mut session);
    // What asked gives up, and the prompt is taken down as the press lands.
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut asker);
    session.step();
    click_here(&mut session);
    assert!(
        !given(&mut session, asking),
        "a press meant for the prompt, landing as it was withdrawn, said yes to the question \
         under it"
    );
}

#[test]
fn a_question_is_seen_only_once_a_frame_it_is_in_is_shown_and_drawn_again_till_one_is() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN);
    over_take_picture(&mut session);
    let asking = ask(&daemon, "dropped");
    // Drawn, and each frame it is in dropped for the next, as a card that
    // cannot show them would: it is not seen.
    let looks = Theme::default()
        .style(Part::Question, States::NONE)
        .background;
    let shown = u32::from_be_bytes([looks.alpha, looks.red, looks.green, looks.blue]);
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == shown);
    drop(session.draw());
    let until = Instant::now() + Duration::from_millis(1000);
    while Instant::now() < until {
        session.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    click_here(&mut session);
    let until = Instant::now() + Duration::from_millis(300);
    while Instant::now() < until {
        session.step();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        shown_frame(&mut session).at(WIDTH / 2, HEIGHT / 2),
        shown,
        "a frame dropped is not the question seen: the click gave"
    );
    // It was drawn again meanwhile, and once a frame it is in is shown, it
    // is seen, and a click half a second on gives. When the portal draws it
    // again depends on how busy the machine is, so frames are shown and it
    // is clicked until it gives: a click too soon starts the half second
    // again, for two seconds at most.
    until_taken(&mut session, click_here);
    assert!(given(&mut session, asking), "seen once a frame is shown");
}

/// Moves the pointer to where the question's button that gives is and
/// presses and lets go there, in the same instant.
fn pressed_on_give(session: &mut Session) {
    let (left, top) = ((WIDTH - 440) / 2, (HEIGHT - 150) / 2);
    let at = Input::Motion {
        x: f64::from(left + 360),
        y: f64::from(top + 114),
    };
    session.compositor_mut().input(at, 0);
    click_here(session);
}

/// A prompt for a secret, put up over whatever is there.
fn secret_prompt(
    session: &mut Session,
) -> (
    crate::common::Client,
    wayland_client::protocol::wl_surface::WlSurface,
    wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
) {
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
    let (surface, role) = session.open_layer(&mut asker, &shape, (100, 50), GREEN);
    (asker, surface, role)
}

/// Steps, draws and shows what is drawn, as a screen does, for `long` of
/// real time, which the portal counts by.
fn shown_for(session: &mut Session, long: Duration) {
    let until = Instant::now() + long;
    while Instant::now() < until {
        session.step();
        drop(shown_frame(session));
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// A session with a window, whose portal asked a question before and was
/// refused it, and then asks another under a prompt for a secret, which is
/// up a moment later; the question, the prompt and its program, and its
/// surface.
#[expect(
    clippy::type_complexity,
    reason = "what a test is given back to act on"
)]
fn asked_after_another_under_a_prompt() -> (
    Session,
    (Daemon, crate::common::Client),
    JoinHandle<String>,
    JoinHandle<Answered>,
    (
        crate::common::Client,
        wayland_client::protocol::wl_surface::WlSurface,
        wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    ),
) {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    let running = start(&mut session, &daemon, ITS_OWN);
    let first = ask(&daemon, "first");
    asked(&mut session);
    press(&mut session, key::ESCAPE);
    assert_eq!(answered(&mut session, first).0, 1, "refused");
    shown_for(&mut session, Duration::from_millis(300));
    // The prompt comes up first, and the question is asked under it.
    let prompt = secret_prompt(&mut session);
    shown_for(&mut session, Duration::from_millis(200));
    let asking = ask(&daemon, "under");
    shown_for(&mut session, Duration::from_millis(1500));
    assert!(!asking.is_finished());
    (session, (daemon, app), running, asking, prompt)
}

#[test]
fn after_an_earlier_question_one_asked_under_a_prompt_takes_no_press_as_it_is_withdrawn() {
    let (mut session, _kept, _running, asking, (mut asker, surface, role)) =
        asked_after_another_under_a_prompt();
    press(&mut session, key::A);
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut asker);
    session.step();
    pressed_on_give(&mut session);
    assert!(
        !given(&mut session, asking),
        "after an earlier question, the press meant for the prompt said yes to the one under it"
    );
}

#[test]
fn after_an_earlier_question_one_asked_under_a_prompt_waits_again_once_it_has_the_keyboard() {
    let (mut session, _kept, _running, asking, (asker, surface, role)) =
        asked_after_another_under_a_prompt();
    // The prompt is answered, with Enter, and goes: the question under it
    // has the keyboard for the first time, and the pointer, already on the
    // button that gives, is pressed at once: in the turn the question has
    // the keyboard in, so that the press reaches the portal with its having
    // it, however long the test takes to come to it (#361).
    press(&mut session, key::A);
    press(&mut session, key::RETURN);
    session.step();
    over_take_picture(&mut session);
    role.destroy();
    surface.destroy();
    asker.flush();
    session.step_then(clicked);
    assert!(
        !given(&mut session, asking),
        "a press in the instant the question first had the keyboard, the prompt over it \
         answered, said yes"
    );
}
