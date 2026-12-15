//! Programs written for X11, which run through a real `Xwayland`.
//!
//! The program in these tests talks to the X server on a thread of its
//! own while the compositor carries on, since the X server answers some of
//! what it is asked only after asking the compositor.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::fs::File;
use std::io::Read;
use std::os::fd::AsFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use omorfos::Input;
use omorfos_config::{Action, Half};
use omorfos_core::geometry::Rect;
use omorfos_ipc::relay::{self, Hand};
use x11rb::connection::Connection;
use x11rb::protocol::Event as Told;
use x11rb::protocol::xproto::{
    AtomEnum, ClientMessageEvent, ConfigureWindowAux, ConnectionExt, CreateWindowAux, EventMask,
    KeyButMask, PropMode, SELECTION_NOTIFY_EVENT, SelectionNotifyEvent, WindowClass,
};
use x11rb::rust_connection::RustConnection;
use x11rb::wrapper::ConnectionExt as _;

use crate::common::{Client, HEIGHT, Session, WIDTH, key, runnable, wait};
use crate::relayed::relayed;
use crate::versions::updated;
use crate::windows::{BACKGROUND, BLUE, GREEN, RED, shaded};

const LEFT: u32 = 0x110;
/// A titlebar with focus, which is glass: solid in its colour where
/// what is behind is not blurred.
const FOCUSED_TITLEBAR: u32 = 0xff14_1c38;

/// Runs `work`, which talks to the X server, while the compositor carries
/// on, for half a minute at most.
#[track_caller]
pub(crate) fn meanwhile<T: Send>(session: &mut Session, work: impl FnOnce() -> T + Send) -> T {
    let at = std::panic::Location::caller();
    std::thread::scope(|scope| {
        let working = scope.spawn(work);
        for _ in 0..30_000 {
            if working.is_finished() {
                return working.join().unwrap();
            }
            session.step();
            std::thread::sleep(Duration::from_millis(1));
        }
        // The scope still waits for the work before the test fails, which
        // may be for good, until the run's time is up: where it is waited
        // on is said first, straight to the terminal, as what a test prints
        // is shown only once it ends.
        let said = format!("{at}: what talks to the X server never ended\n");
        let _ = std::io::Write::write_all(&mut std::io::stderr(), said.as_bytes());
        unreachable!("what talks to the X server never ended")
    })
}

/// What programs written for X11 are told to connect to.
pub(crate) fn display(session: &Session) -> Option<String> {
    let environment = session.compositor().session_environment();
    let mut environment = environment.into_iter();
    let display = environment.find(|(name, _)| *name == "DISPLAY");
    display.map(|(_, value)| value.into_string().unwrap())
}

/// A program connected to the session's X server.
///
/// Through its sockets alone, which are where the X server is. Told `:1`,
/// the library goes on to TCP, to port 6001 of this machine, if they turn
/// it away; no X server of the session's is there, but nothing, or
/// another's. Where a port with nothing on it does not refuse, as on WSL
/// sharing the network of Windows, that connect never returned (#296),
/// and the test waited until the run was stopped instead of failing.
pub(crate) fn connect(session: &mut Session) -> RustConnection {
    let Some(display) = display(session) else {
        let problems = session.compositor().problems().join("\n");
        unreachable!("the session has no X server: {problems}");
    };
    let display = format!("unix/{display}");
    meanwhile(session, || {
        RustConnection::connect(Some(&display)).unwrap().0
    })
}

/// The file locked, shared while a test starts an X server, and alone for
/// the whole of a test in which one is started again; let go of as it is
/// closed.
///
/// An X server takes the first number that no other has. One that is
/// started again takes the number it had, which is free for an instant
/// first. The tests run side by side and start X servers all the time, so
/// one of them would now and then take that number in that instant. The
/// numbers are the machine's, and two runs of the tests at once, as a tier
/// run beside another, start X servers side by side as the tests of one
/// do: a lock in a file is seen by both, where one in memory was not
/// (#294, #295). It is in `/tmp`, as the X servers' locks are, so that
/// runs told of other temporary directories see it too. On a machine in
/// use nothing else is starting X servers.
fn starting() -> File {
    let path = "/tmp/omorfos-tests-starting-x-servers.lock";
    let mut options = File::options();
    options.create(true).truncate(false).write(true);
    options.open(path).unwrap()
}

/// Keeps others from starting an X server again until it is let go of.
fn shared() -> File {
    let starting = starting();
    starting.lock_shared().unwrap();
    starting
}

/// Starts the session's X server, with a number of its own for as long
/// as the session lasts.
fn start(session: &mut Session) {
    let (number, claim) = number_of_its_own();
    session.held.push(Box::new(Claim(number, claim)));
    session.compositor_mut().start_xwayland(Some(number));
}

/// A number among [`NUMBERS`] that no other test has, here or in another
/// run, with the lock that keeps it this test's until it is let go of.
///
/// The lock is on a file in `/tmp`, as the X servers' are, so that runs
/// told of other temporary directories see each other's; it is taken as
/// the file is opened, which is never handed to a program, and so goes
/// with this process however it ends. A number whose socket is there
/// ([`heard`]), as an X server's from elsewhere or one gone a moment ago,
/// is passed over; one whose X server left only its lock, as one stopped
/// does, Smithay takes over. Nothing but a test that has the number binds
/// it, so a number found free here stays so for this test.
pub(crate) fn number_of_its_own() -> (u32, File) {
    number_among(NUMBERS)
}

/// A number among `numbers` that no other test has, as
/// [`number_of_its_own`] comes by one.
fn number_among(numbers: std::ops::Range<u32>) -> (u32, File) {
    for number in numbers.clone() {
        let path = format!("/tmp/omorfos-tests-x-server-{number}.lock");
        let mut options = File::options();
        options.create(true).truncate(false).write(true);
        let claim = options.open(&path).unwrap();
        match claim.try_lock() {
            Ok(()) if heard(number) => {}
            Ok(()) => return (number, claim),
            Err(std::fs::TryLockError::WouldBlock) => {}
            Err(std::fs::TryLockError::Error(error)) => unreachable!("{path}: {error}"),
        }
    }
    unreachable!(
        "every number from {} to {} is taken",
        numbers.start, numbers.end
    );
}

/// A number that is a test's own, let go of once its X server's socket
/// has gone: as it is dropped after the compositor, whose X server then
/// ends. The socket can outlast it a moment, held by a copy of this
/// process another test is starting a program from ([`heard`]), and an X
/// server started on the number meanwhile could not have it.
pub(crate) struct Claim(
    pub(crate) u32,
    #[expect(
        dead_code,
        reason = "held for its lock alone, let go of as it is dropped"
    )]
    pub(crate) File,
);

impl Drop for Claim {
    fn drop(&mut self) {
        // Some seconds at most: one held longer is no moment's copy, and the
        // test fails, saying so.
        // Nor waited on by a test that has failed already, which is to end.
        if std::thread::panicking() {
            return;
        }
        for _ in 0..1000 {
            if !heard(self.0) {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        unreachable!("the socket of X server {} outlived its compositor", self.0);
    }
}

/// Whether the socket of the X server numbered `number` is there, as the
/// kernel lists it.
///
/// Read, and never found out by binding it: a program another test starts
/// is a copy of this process until it runs, with every descriptor of it,
/// for a moment that is long in a process this large; a socket bound only
/// to see whether it can be is held by such a copy past its closing, and
/// in the way of the X server about to be started there.
fn heard(number: u32) -> bool {
    let name = format!(" @/tmp/.X11-unix/X{number}");
    let sockets = std::fs::read_to_string("/proc/net/unix").unwrap();
    sockets.lines().any(|line| line.ends_with(&name))
}

/// Keeps others from starting X servers until it is let go of.
fn alone() -> File {
    let starting = starting();
    starting.lock().unwrap();
    starting
}

/// A session with an X server, and a program connected to it.
fn session() -> (Session, RustConnection) {
    let mut session = Session::new();
    start(&mut session);
    let program = connect(&mut session);
    (session, program)
}

/// The numbers the tests give their X servers, each a test's own, far
/// from the 33 from 0 that an X server told no number takes one of (#321).
const NUMBERS: std::ops::Range<u32> = 1000..1500;

/// The number of the session's X server.
fn numbered(session: &Session) -> u32 {
    let display = display(session).unwrap();
    display.trim_start_matches(':').parse().unwrap()
}

#[test]
fn each_test_gives_its_x_server_a_number_of_its_own_past_those_taken_first() {
    let (first, _program) = session();
    let (second, _other) = session();
    let numbers = [numbered(&first), numbered(&second)];
    assert!(
        numbers.iter().all(|number| NUMBERS.contains(number)),
        "{numbers:?}"
    );
    assert_ne!(numbers[0], numbers[1]);
}

#[test]
fn a_number_whose_x_server_is_still_going_is_passed_over() {
    // Its lock gone, as Smithay takes it away before the X server has gone,
    // and its socket still listened on. The numbers are none other test's,
    // but this one's in another run, which may hold the socket already.
    let spare = 2000..2100;
    let name = format!("/tmp/.X11-unix/X{}", spare.start);
    let name = SocketAddr::from_abstract_name(name).unwrap();
    let _going = match UnixListener::bind_addr(&name) {
        Ok(listener) => Some(listener),
        Err(error) if error.kind() == std::io::ErrorKind::AddrInUse => None,
        Err(error) => unreachable!("{error}"),
    };
    let (number, _claim) = number_among(spare.clone());
    assert!(spare.contains(&number) && number != spare.start, "{number}");
}

#[test]
fn a_test_has_an_x_server_while_every_number_taken_first_is_held() {
    // As many runs of the tests at once held them (#321). No other test
    // starts an X server on the first free meanwhile, here or in another
    // run, as it would find none.
    let alone = alone();
    let held: Vec<UnixListener> = (0..33)
        .filter_map(|number| {
            let name = format!("/tmp/.X11-unix/X{number}");
            let name = SocketAddr::from_abstract_name(name).unwrap();
            UnixListener::bind_addr(&name).ok()
        })
        .collect();
    let (mut session, program) = session();
    drop(held);
    // Let go of only once the sockets have gone, which a program another
    // test is starting can hold a moment past their closing ([`heard`]): a
    // test that starts an X server on the first free comes next.
    for _ in 0..1000 {
        if !(0..33).any(heard) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    drop(alone);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
}

/// Has the program make a window of `size` filled with `color`, called
/// `name`, without showing it, and returns its number. One that is
/// `unmanaged` places itself, as a menu does.
fn create(
    session: &mut Session,
    program: &RustConnection,
    name: &str,
    (x, y, width, height): (i16, i16, u16, u16),
    (color, unmanaged): (u32, bool),
) -> u32 {
    meanwhile(session, || {
        let screen = &program.setup().roots[0];
        let window = program.generate_id().unwrap();
        let events = EventMask::STRUCTURE_NOTIFY
            | EventMask::KEY_PRESS
            | EventMask::BUTTON_PRESS
            | EventMask::FOCUS_CHANGE;
        let look = CreateWindowAux::new()
            .background_pixel(color)
            .override_redirect(u32::from(unmanaged))
            .event_mask(events);
        let (depth, class) = (screen.root_depth, WindowClass::INPUT_OUTPUT);
        let visual = screen.root_visual;
        program
            .create_window(
                depth,
                window,
                screen.root,
                x,
                y,
                width,
                height,
                0,
                class,
                visual,
                &look,
            )
            .unwrap();
        let (class, text) = (AtomEnum::WM_CLASS, AtomEnum::STRING);
        let named = format!("{name}\0{name}\0");
        program
            .change_property8(PropMode::REPLACE, window, class, text, named.as_bytes())
            .unwrap();
        program.flush().unwrap();
        window
    })
}

/// Gives a window its title.
fn entitle(session: &mut Session, program: &RustConnection, window: u32, title: &str) {
    meanwhile(session, || {
        let (name, text) = (AtomEnum::WM_NAME, AtomEnum::STRING);
        program
            .change_property8(PropMode::REPLACE, window, name, text, title.as_bytes())
            .unwrap();
        program.flush().unwrap();
    });
}

/// Has the program show a window, or take it from the screen.
fn show(session: &mut Session, program: &RustConnection, window: u32, shown: bool) {
    meanwhile(session, || {
        if shown {
            program.map_window(window).unwrap();
        } else {
            program.unmap_window(window).unwrap();
        }
        program.flush().unwrap();
    });
}

/// Has the program open a window of `size` filled with `color`, called
/// `name`, and waits for it to be part of the desktop.
fn open(
    session: &mut Session,
    program: &RustConnection,
    name: &str,
    size: (u16, u16),
    color: u32,
) -> u32 {
    let already = windows(session).len();
    let area = (0, 0, size.0, size.1);
    let window = create(session, program, name, area, (color, false));
    entitle(session, program, window, &format!("{name} window"));
    show(session, program, window, true);
    session.eventually(|session| windows(session).len() > already);
    window
}

/// The applications and titles of the windows on the desktop.
fn windows(session: &Session) -> Vec<(String, String)> {
    let frames = session.compositor().desktop().frames();
    frames
        .map(|frame| {
            let window = frame.window();
            (window.app_id.clone(), window.title.clone())
        })
        .collect()
}

/// Where the frame of the first window is, and whether it is maximized
/// and whether it is fullscreen.
fn frame(session: &Session) -> (Rect, bool, bool) {
    let frame = session.compositor().desktop().frames().next().unwrap();
    (frame.geometry, frame.maximized, frame.fullscreen)
}

/// How large the program finds its window to be.
fn size_of(session: &mut Session, program: &RustConnection, window: u32) -> (u16, u16) {
    meanwhile(session, || {
        let geometry = program.get_geometry(window).unwrap().reply().unwrap();
        (geometry.width, geometry.height)
    })
}

/// The number the X server knows a name by.
fn atom(session: &mut Session, program: &RustConnection, name: &str) -> u32 {
    meanwhile(session, || {
        let atom = program.intern_atom(false, name.as_bytes()).unwrap();
        atom.reply().unwrap().atom
    })
}

/// Has the program ask the window manager for something about a window,
/// the way programs written for X11 do.
fn ask(session: &mut Session, program: &RustConnection, window: u32, what: &str, how: [u32; 5]) {
    let kind = atom(session, program, what);
    meanwhile(session, || {
        let root = program.setup().roots[0].root;
        let message = ClientMessageEvent::new(32, window, kind, how);
        let whom = EventMask::SUBSTRUCTURE_REDIRECT | EventMask::SUBSTRUCTURE_NOTIFY;
        program.send_event(false, root, whom, message).unwrap();
        program.flush().unwrap();
    });
}

/// Waits for the program to be told something that `wanted` picks out.
#[track_caller]
fn told<T: Send>(
    session: &mut Session,
    program: &RustConnection,
    wanted: impl Fn(&Told) -> Option<T> + Send + Sync,
) -> T {
    meanwhile(session, || {
        for _ in 0..5000 {
            while let Some(event) = program.poll_for_event().unwrap() {
                if let Some(found) = wanted(&event) {
                    return found;
                }
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        unreachable!("the program was never told what was expected");
    })
}

fn press(session: &mut Session, code: smithay::input::keyboard::Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

fn click(session: &mut Session, x: i32, y: i32) {
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
}

#[test]
fn an_x_server_ends_with_its_session() {
    let (session, program) = session();
    drop(session);
    // Its programs' connections end with it: it has gone, and its number
    // is free for the next. One that ran on until the tests did took one
    // of the 33 numbers there are each, and the tests ran out of them.
    let mut ended = false;
    for _ in 0..5000 {
        ended = program.poll_for_event().is_err();
        if ended {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(ended, "the X server is still there");
}

#[test]
fn a_window_of_a_program_written_for_x11_is_a_window_like_any_other() {
    let (mut session, program) = session();
    assert_eq!(session.draw().at(100, 80), BACKGROUND);

    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    assert_eq!(
        windows(&session),
        [("xapp".to_owned(), "xapp window".to_owned())]
    );
    session.eventually(|session| session.draw().at(100, 80) == RED);
    let picture = session.draw();
    assert_eq!(picture.at(190, 14), FOCUSED_TITLEBAR, "in a frame of ours");
}

#[test]
fn a_program_written_for_x11_with_nothing_changing_costs_a_turn_nothing_more() {
    // No more than a window of any other program in a frame of ours: what
    // it is told is not worked out again, nor is the X server heard from.
    let (mut session, program) = session();
    session.blurring();
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    // What the X server and the window had to say has been heard and drawn,
    // and the turn after that taken. The X server answers the window
    // manager in its own time, after the window is shown: a turn that
    // draws nothing may come before its answer, which would then be heard
    // in a turn that is measured. So the program asks the X server
    // something, which it answers once all asked before is done, and a few
    // turns in a row, apart in time, have to draw nothing.
    meanwhile(&mut session, || {
        program.get_input_focus().unwrap().reply().unwrap();
    });
    let mut quiet = 0;
    session.eventually(|session| {
        std::thread::sleep(Duration::from_millis(5));
        quiet = if session.render() { 0 } else { quiet + 1 };
        quiet >= 5
    });
    session.advance(Duration::from_millis(16));
    for turn in 0..10 {
        assert_eq!(session.compositor().deadline(), None, "turn {turn}");
        let made = allocation_counter::measure(|| {
            session.advance(Duration::from_millis(16));
            session.render();
        });
        assert!(
            made.count_total <= crate::quiet::GLAZED,
            "turn {turn} allocated {} times, more than {}",
            made.count_total,
            crate::quiet::GLAZED
        );
    }
}

#[test]
fn a_chord_with_super_reaches_a_program_written_for_x11_only_as_home_or_end() {
    let (mut session, program) = session();
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let gained = |event: &Told| matches!(event, Told::FocusIn(_)).then_some(());
    told(&mut session, &program, gained);
    let pressed = |event: &Told| match event {
        Told::KeyPress(key) => Some((key.detail, key.state)),
        _ => None,
    };
    press(&mut session, key::SUPER, true);
    told(&mut session, &program, pressed);
    // Super with C reaches it not at all (ADR 125): the next key it is
    // told of is the arrow's, as Home, Super not held for it.
    press(&mut session, key::C, true);
    press(&mut session, key::C, false);
    press(&mut session, key::LEFT, true);
    let (which, held) = told(&mut session, &program, pressed);
    assert_eq!(
        (u32::from(which), held),
        (HOME.raw(), KeyButMask::default())
    );
    press(&mut session, key::LEFT, false);
    press(&mut session, key::SUPER, false);
}

/// Home, as the keyboard numbers it.
const HOME: smithay::input::keyboard::Keycode = smithay::input::keyboard::Keycode::new(110);

#[test]
fn what_is_typed_goes_to_the_window_of_a_program_written_for_x11_that_has_focus() {
    let (mut session, program) = session();
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    // The X server says when the window has the keyboard, which is a
    // moment after the compositor gave it.
    let gained = |event: &Told| matches!(event, Told::FocusIn(_)).then_some(());
    told(&mut session, &program, gained);
    let pressed = |event: &Told| match event {
        Told::KeyPress(key) => Some((key.detail, key.state)),
        _ => None,
    };

    press(&mut session, key::A, true);
    press(&mut session, key::A, false);
    let (which, held) = told(&mut session, &program, pressed);
    assert_eq!(
        (u32::from(which), held),
        (key::A.raw(), KeyButMask::default())
    );

    // What is held down with it is told too.
    press(&mut session, key::SHIFT, true);
    told(&mut session, &program, pressed);
    press(&mut session, key::A, true);
    let (which, held) = told(&mut session, &program, pressed);
    assert_eq!((u32::from(which), held), (key::A.raw(), KeyButMask::SHIFT));
    press(&mut session, key::A, false);
    press(&mut session, key::SHIFT, false);

    // A window of another program takes the keyboard from it.
    let mut other = session.connect();
    session.open(&mut other, "app", (50, 50), GREEN);
    let lost = |event: &Told| matches!(event, Told::FocusOut(_)).then_some(());
    told(&mut session, &program, lost);
    press(&mut session, key::A, true);
    session.roundtrip(&mut other);
    assert!(!other.take_events().is_empty(), "typed into the other");
}

#[test]
fn a_program_written_for_x11_is_asked_to_close_its_window_like_any_other() {
    let (mut session, program) = session();
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    session.compositor_mut().perform(&Action::Close);

    // It has not said it would like to be asked, so the window is taken.
    session.eventually(|session| windows(session).is_empty());

    // By the time the window manager hears of the program's next window,
    // it has heard that the first is gone for good.
    open(&mut session, &program, "next", (200, 100), 0x0000_ff00);
    assert_eq!(windows(&session)[0].0, "next");
}

#[test]
fn a_window_a_program_takes_from_the_screen_leaves_the_desktop_and_may_return() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    show(&mut session, &program, window, false);
    session.eventually(|session| windows(session).is_empty());

    show(&mut session, &program, window, true);
    session.eventually(|session| windows(session).len() == 1);
    session.eventually(|session| session.draw().at(100, 80) == RED);
}

#[test]
fn a_window_is_the_size_its_program_asked_for_before_it_was_shown_and_stays_so() {
    let (mut session, program) = session();
    let area = (0, 0, 200, 100);
    let window = create(&mut session, &program, "xapp", area, (0x00ff_0000, false));
    let resize = |session: &mut Session, wide: u32, tall: Option<u32>| {
        meanwhile(session, || {
            let size = ConfigureWindowAux::new().width(wide).height(tall);
            program.configure_window(window, &size).unwrap();
            program.flush().unwrap();
        });
    };
    resize(&mut session, 300, Some(150));
    resize(&mut session, 320, None);

    show(&mut session, &program, window, true);
    session.eventually(|session| windows(session).len() == 1);
    session.eventually(|session| session.draw().at(310, 160) == RED);
    assert_eq!(size_of(&mut session, &program, window), (320, 150));

    // Once it is on the desktop, the desktop says how large it is.
    resize(&mut session, 50, Some(50));
    for _ in 0..50 {
        session.step();
    }
    assert_eq!(size_of(&mut session, &program, window), (320, 150));
}

#[test]
fn a_window_of_a_program_written_for_x11_is_kept_in_a_frame_no_larger_than_one_may_be() {
    let (mut session, program) = session();
    // Nearly as wide as an X server draws a window, which is less than a
    // program may say one is.
    let window = open(&mut session, &program, "xapp", (30_000, 100), 0x00ff_0000);
    let most = omorfos_core::Desktop::MOST_SIDE;
    let (geometry, ..) = frame(&session);
    assert_eq!(geometry.size.width, most);
    // The desktop says how large it is, as of any other window, so its
    // program finds it as wide as its frame has room for.
    for _ in 0..50 {
        session.step();
    }
    let room = u16::try_from(most).unwrap() - 2;
    assert_eq!(size_of(&mut session, &program, window), (room, 100));
    // Once a frame has been shown, the X server hands over the window at
    // that size, and it is drawn in its frame: as wide as it first was,
    // it is not drawn at all.
    session.send_frames(Duration::from_millis(16));
    session.eventually(|session| session.draw().at(100, 60) == RED);
}

#[test]
fn a_window_of_a_program_written_for_x11_is_maximized_and_made_fullscreen_like_any_other() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let (wide, tall) = (
        u16::try_from(WIDTH).unwrap(),
        u16::try_from(HEIGHT).unwrap(),
    );

    // What the X server has of a window's size reaches it from the
    // compositor's connection, and the question from the program's: the
    // two are not ordered, and under load the question can come first.
    let sized = |session: &mut Session, size: (u16, u16)| {
        session.eventually(|session| size_of(session, &program, window) == size);
    };
    session.compositor_mut().perform(&Action::Maximize);
    session.step();
    assert!(frame(&session).1);
    // All of the screen, less the frame around it.
    let filling = (wide - 2, tall - 49);
    sized(&mut session, filling);
    // And the program draws it that large, once it is told that what it
    // drew before has been shown.
    session.eventually(|session| {
        session.send_frames(Duration::from_millis(16));
        session.draw().at(WIDTH - 20, HEIGHT - 20) == RED
    });

    session.compositor_mut().perform(&Action::Fullscreen);
    session.step();
    sized(&mut session, (wide, tall));

    session.compositor_mut().perform(&Action::Fullscreen);
    session.compositor_mut().perform(&Action::Maximize);
    session.step();
    sized(&mut session, (200, 100));
}

#[test]
fn a_line_stops_where_a_window_of_a_program_written_for_x11_can_be_no_smaller() {
    use x11rb::properties::WmSizeHints;

    let (mut session, program) = session();
    open(&mut session, &program, "first", (200, 100), 0x00ff_0000);
    session.compositor_mut().perform(&Action::Tile(Half::Left));
    let second = create(
        &mut session,
        &program,
        "second",
        (0, 0, 200, 100),
        (0x0000_00ff, false),
    );
    meanwhile(&mut session, || {
        let mut hints = WmSizeHints::new();
        hints.min_size = Some((300, 50));
        hints.set_normal_hints(&program, second).unwrap();
        program.flush().unwrap();
    });
    show(&mut session, &program, second, true);
    session.eventually(|session| windows(session).len() == 2);

    let (x, y) = (f64::from(WIDTH / 2), 300.0);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    let button = |pressed| Input::Button {
        button: LEFT,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    let x = f64::from(WIDTH - 10);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.compositor_mut().input(button(false), 0);
    session.step();
    let first = frame(&session).0;
    assert_eq!(first.size.width, WIDTH.unsigned_abs() - 300);

    // Said later, without anything new drawn, room is made at once.
    meanwhile(&mut session, || {
        let mut hints = WmSizeHints::new();
        hints.min_size = Some((400, 50));
        hints.set_normal_hints(&program, second).unwrap();
        program.flush().unwrap();
    });
    session.eventually(|session| frame(session).0.size.width == WIDTH.unsigned_abs() - 400);
}

#[test]
fn a_program_written_for_x11_can_ask_for_its_window_to_be_maximized_or_fullscreen() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let upright = atom(&mut session, &program, "_NET_WM_STATE_MAXIMIZED_VERT");
    let level = atom(&mut session, &program, "_NET_WM_STATE_MAXIMIZED_HORZ");
    let whole = atom(&mut session, &program, "_NET_WM_STATE_FULLSCREEN");
    let (add, remove) = (1, 0);
    let state = |session: &mut Session, how: u32, first: u32, second: u32| {
        let how = [how, first, second, 1, 0];
        ask(session, &program, window, "_NET_WM_STATE", how);
    };

    state(&mut session, add, upright, level);
    session.eventually(|session| frame(session).1);
    state(&mut session, remove, upright, level);
    session.eventually(|session| !frame(session).1);

    state(&mut session, add, whole, 0);
    session.eventually(|session| frame(session).2);
    state(&mut session, remove, whole, 0);
    session.eventually(|session| !frame(session).2);
}

/// Moves the pointer on, a little at a time, until the first window's
/// frame is no longer `before`: until a drag that a program asked for has
/// begun and taken hold.
#[track_caller]
fn drag_until_changed(session: &mut Session, from: (i32, i32), before: Rect) {
    for step in 0..5000 {
        let (x, y) = (f64::from(from.0 + step), f64::from(from.1 + step));
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        session.step();
        if frame(session).0 != before {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the frame was never dragged");
}

#[test]
fn a_program_written_for_x11_can_ask_for_its_window_to_be_moved_or_resized() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let (before, ..) = frame(&session);
    let release = Input::Button {
        button: LEFT,
        pressed: false,
    };

    // Held by the middle of the window and carried off.
    let moving = [100, 60, 8, 1, 1];
    ask(&mut session, &program, window, "_NET_WM_MOVERESIZE", moving);
    drag_until_changed(&mut session, (100, 60), before);
    let (moved, ..) = frame(&session);
    assert_ne!(moved.origin, before.origin);
    assert_eq!(moved.size, before.size);
    session.compositor_mut().input(release, 0);

    // Held near its bottom right-hand corner, which is the one dragged.
    let corner = (
        moved.origin.x + moved.size.width.cast_signed() - 5,
        moved.origin.y + moved.size.height.cast_signed() - 5,
    );
    let (x, y) = (f64::from(corner.0), f64::from(corner.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    let sizing = [0, 0, 4, 1, 1];
    ask(&mut session, &program, window, "_NET_WM_MOVERESIZE", sizing);
    drag_until_changed(&mut session, corner, moved);
    let (sized, ..) = frame(&session);
    assert_eq!(sized.origin, moved.origin);
    assert!(sized.size.width > moved.size.width, "{sized:?}");
    assert!(sized.size.height > moved.size.height, "{sized:?}");
    session.compositor_mut().input(release, 0);

    // A program that asks about a window that is not on the desktop is
    // not listened to.
    show(&mut session, &program, window, false);
    session.eventually(|session| windows(session).is_empty());
    ask(&mut session, &program, window, "_NET_WM_MOVERESIZE", moving);
    let upright = atom(&mut session, &program, "_NET_WM_STATE_MAXIMIZED_VERT");
    let level = atom(&mut session, &program, "_NET_WM_STATE_MAXIMIZED_HORZ");
    let maximize = [1, upright, level, 1, 0];
    ask(&mut session, &program, window, "_NET_WM_STATE", maximize);
    assert_eq!(windows(&session), []);
    // What a program asks reaches the compositor in the order it was
    // asked: once the window is back, what was asked before has been
    // heard, and it was not done.
    show(&mut session, &program, window, true);
    session.eventually(|session| windows(session).len() == 1);
    assert!(!frame(&session).1, "not maximized");
}

#[test]
fn the_title_and_name_of_a_program_written_for_x11_are_kept_no_longer_than_any_is_shown() {
    let (mut session, program) = session();
    // Longer than any is kept, and the title as long as the X server
    // tells a property: eight thousand characters.
    let name = "x".repeat(300);
    let window = open(&mut session, &program, &name, (200, 100), 0x00ff_0000);
    let title = "t".repeat(8000);
    entitle(&mut session, &program, window, &title);
    session.eventually(|session| windows(session)[0].1.starts_with('t'));
    let (id, title) = windows(&session).remove(0);
    assert_eq!((id.chars().count(), title.chars().count()), (255, 1024));
}

#[test]
fn a_window_goes_by_the_title_its_program_gives_it_as_that_changes() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    entitle(&mut session, &program, window, "another title");

    let renamed = [("xapp".to_owned(), "another title".to_owned())];
    session.eventually(|session| windows(session) == renamed);

    // Something else about it changing is no change of title.
    meanwhile(&mut session, || {
        let (class, text) = (AtomEnum::WM_CLASS, AtomEnum::STRING);
        program
            .change_property8(PropMode::REPLACE, window, class, text, b"other\0other\0")
            .unwrap();
        program.flush().unwrap();
    });
    for _ in 0..50 {
        session.step();
    }
    assert_eq!(windows(&session), renamed);
}

/// Writes in `window`'s hints whether it is `urgent`, as ICCCM has a
/// program ask for the user's attention: of the flags, first, the ninth
/// bit says so; the rest say nothing.
fn hint(program: &RustConnection, window: u32, urgent: bool) {
    let flags = if urgent { 1 << 8 } else { 0 };
    let hints = AtomEnum::WM_HINTS;
    program
        .change_property32(
            PropMode::REPLACE,
            window,
            hints,
            hints,
            &[flags, 0, 0, 0, 0, 0, 0, 0, 0],
        )
        .unwrap();
}

/// Says in `window`'s hints, as the window is shown, whether it is
/// `urgent`.
fn urgent(session: &mut Session, program: &RustConnection, window: u32, urgent: bool) {
    meanwhile(session, || {
        hint(program, window, urgent);
        program.flush().unwrap();
    });
}

/// A token a program written for Wayland made with no right to move focus.
fn refused_token(session: &mut Session) -> String {
    let mut wayland = session.connect();
    wayland.request_token(false);
    session.roundtrip(&mut wayland);
    let refused = wayland.state.token.clone().unwrap_or_default();
    assert_eq!(refused.len(), 32, "{refused:?}");
    refused
}

/// Whether the window of `app_id` wants the user's attention.
fn wants_attention(session: &Session, app_id: &str) -> bool {
    let desktop = session.compositor().desktop();
    let mut windows = desktop.windows().map(|listed| listed.window);
    let found = windows.find(|window| window.app_id == app_id);
    found.is_some_and(|window| desktop.wants_attention(window.id))
}

#[test]
fn a_window_of_a_program_written_for_x11_that_says_it_is_urgent_wants_attention_until_focused() {
    let (mut session, program) = session();
    let first = open(&mut session, &program, "first", (200, 100), 0x00ff_0000);
    open(&mut session, &program, "second", (200, 100), 0x0000_00ff);

    urgent(&mut session, &program, first, true);
    session.eventually(|session| wants_attention(session, "first"));
    // Taken back by its program, it no longer wants it.
    urgent(&mut session, &program, first, false);
    session.eventually(|session| !wants_attention(session, "first"));

    // Said again, until it has focus.
    urgent(&mut session, &program, first, true);
    session.eventually(|session| wants_attention(session, "first"));
    assert!(!wants_attention(&session, "second"));
    session.compositor_mut().perform(&Action::FocusNext);
    session.step();
    let desktop = session.compositor().desktop();
    let focused = desktop.focused().and_then(|id| desktop.window(id));
    assert_eq!(focused.map(|window| window.app_id.as_str()), Some("first"));
    assert!(!wants_attention(&session, "first"), "it has it");
}

#[test]
fn a_window_that_is_not_being_shown_is_left_where_it_was() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    session.compositor_mut().perform(&Action::NewWorkspace);
    session.settle();
    assert_eq!(session.draw().at(100, 80), BACKGROUND);
    assert_eq!(size_of(&mut session, &program, window), (200, 100));

    session.compositor_mut().perform(&Action::PreviousWorkspace);
    session.settle();
    assert_eq!(session.draw().at(100, 80), RED);
}

#[test]
fn a_menu_of_a_program_written_for_x11_is_shown_where_the_program_puts_it() {
    let (mut session, program) = session();
    open(&mut session, &program, "xapp", (400, 300), 0x00ff_0000);
    session.eventually(|session| session.draw().at(310, 210) == RED);

    // A menu places itself, and is over the window it belongs to.
    let area = (300, 200, 50, 40);
    let menu = create(&mut session, &program, "menu", area, (0x0000_00ff, true));
    show(&mut session, &program, menu, true);
    session.eventually(|session| session.draw().at(310, 210) == BLUE);
    assert_eq!(windows(&session).len(), 1, "it is no window of the desktop");
    assert_eq!(session.draw().at(360, 210), RED, "beside it");

    // The pointer reaches it.
    click(&mut session, 310, 210);
    let clicked = |event: &Told| match event {
        Told::ButtonPress(press) => Some(press.event),
        _ => None,
    };
    assert_eq!(told(&mut session, &program, clicked), menu);

    show(&mut session, &program, menu, false);
    session.eventually(|session| session.draw().at(310, 210) == RED);
    // By the time the window manager hears of another window, it has
    // heard that the menu is gone.
    open(&mut session, &program, "after", (50, 50), 0x0000_ff00);
}

/// Says that a window is a process's, as a program does of each of its
/// windows, menus included.
fn owned(session: &mut Session, program: &RustConnection, window: u32, process: u32) {
    meanwhile(session, || {
        let pid = program.intern_atom(false, b"_NET_WM_PID").unwrap();
        let pid = pid.reply().unwrap().atom;
        program
            .change_property32(
                PropMode::REPLACE,
                window,
                pid,
                AtomEnum::CARDINAL,
                &[process],
            )
            .unwrap();
        program.flush().unwrap();
    });
}

#[test]
fn the_menus_of_a_program_with_a_private_window_are_not_in_a_picture() {
    let private = "rules:\n  - match: { app_id: xwallet }\n    private: true\n";
    let blank = "capture { background: #00ff00; }";
    let mut session = Session::with_config(&[("rules.yaml", private), ("theme.css", blank)]);
    start(&mut session);
    let program = connect(&mut session);
    let area = (0, 0, 400, 300);
    let wallet = create(
        &mut session,
        &program,
        "xwallet",
        area,
        (0x00ff_0000, false),
    );
    owned(&mut session, &program, wallet, 4242);
    show(&mut session, &program, wallet, true);
    session.eventually(|session| session.draw().at(200, 150) == RED);

    // Its menu, reaching past it, and a menu of another program.
    let mut menu = |name: &str, area, process| {
        let menu = create(&mut session, &program, name, area, (0x0000_00ff, true));
        owned(&mut session, &program, menu, process);
        show(&mut session, &program, menu, true);
    };
    menu("menu", (380, 280, 50, 40), 4242);
    menu("other", (500, 400, 50, 40), 9999);
    // Beside them, a window of a program written for Wayland, which says
    // nothing of a process.
    let mut wayland = session.connect();
    session.open(&mut wayland, "notes", (10, 10), GREEN);
    session.eventually(|session| {
        let screen = session.draw();
        (
            screen.at(390, 290),
            screen.at(410, 300),
            screen.at(510, 410),
        ) == (BLUE, BLUE, BLUE)
    });

    let mut camera = crate::capture::camera(&mut session);
    let taking = camera.capture(0, false);
    let (shot, _) = crate::capture::snap(&mut session, &mut camera, &taking);
    assert_eq!(
        shot.at(390, 290),
        GREEN,
        "over its window, the window's blank"
    );
    assert_eq!(shot.at(410, 300), BACKGROUND, "past it, what is under it");
    assert_eq!(shot.at(510, 410), BLUE, "and another program's as it is");
    assert_eq!(session.draw().at(410, 300), BLUE, "on the screen, as ever");
}

#[test]
fn programs_written_for_x11_do_not_run_when_that_is_turned_off() {
    let mut session = Session::with_config(&[("config.yaml", "xwayland: { enabled: false }\n")]);
    session.compositor_mut().start_xwayland(None);
    session.step();
    assert_eq!(display(&session), None);
    assert_eq!(session.compositor().problems(), [] as [String; 0]);
}

#[test]
fn the_x_server_is_started_once_and_a_number_that_is_taken_is_a_problem() {
    let (mut session, _program) = session();
    let first = display(&session).unwrap();
    session.compositor_mut().start_xwayland(None);
    assert_eq!(display(&session), Some(first.clone()), "the same one");

    let taken = first.trim_start_matches(':').parse().unwrap();
    let mut other = Session::new();
    other.compositor_mut().start_xwayland(Some(taken));
    other.step();
    assert_eq!(display(&other), None);
    let problems = other.compositor().problems().join("\n");
    assert!(
        problems.contains("cannot run programs written for X11"),
        "{problems}"
    );
}

/// The number of the process that is the session's X server: the one
/// started as `Xwayland` with the session's number.
pub(crate) fn server(session: &Session) -> Option<u32> {
    let number = display(session)?;
    let ours = |process: &std::fs::DirEntry| {
        let line = std::fs::read(process.path().join("cmdline")).unwrap_or_default();
        let mut words = line.split(|byte| *byte == 0);
        let server = words.next().is_some_and(|word| word.ends_with(b"Xwayland"));
        server && words.next() == Some(number.as_bytes())
    };
    let mut processes = std::fs::read_dir("/proc").unwrap().flatten();
    let process = processes.find(ours)?;
    process.file_name().to_str()?.parse().ok()
}

/// What the session's X server was started with in its environment, once
/// it has been, each as `NAME=value`.
fn environment_of(session: &mut Session) -> Vec<String> {
    wait(session, |session| server(session).is_some());
    let process = server(session).unwrap();
    let environment = std::fs::read(format!("/proc/{process}/environ")).unwrap();
    let words = environment
        .split(|byte| *byte == 0)
        .filter(|word| !word.is_empty());
    words
        .map(|word| String::from_utf8_lossy(word).into_owned())
        .collect()
}

#[test]
fn an_x_server_is_started_with_what_embeds_the_compositor_gives_it() {
    let mut session = Session::new();
    // Off the graphics card, as every X server of the tests is to be, with
    // a mark beside that nothing else gives it: first one, then, in its
    // place, another.
    let off_card = || {
        [
            ("XWAYLAND_NO_GLAMOR".into(), "1".into()),
            ("LIBGL_ALWAYS_SOFTWARE".into(), "1".into()),
        ]
    };
    let [glamor, software] = off_card();
    let before = ("OMORFOS_TESTS_BEFORE".into(), "replaced".into());
    let compositor = session.compositor_mut();
    compositor.x11_environment(vec![glamor, software, before]);
    let [glamor, software] = off_card();
    let given = ("OMORFOS_TESTS_GIVEN".into(), "embedded".into());
    compositor.x11_environment(vec![glamor, software, given]);
    start(&mut session);
    let environment = environment_of(&mut session);
    let given = [
        "XWAYLAND_NO_GLAMOR=1",
        "LIBGL_ALWAYS_SOFTWARE=1",
        "OMORFOS_TESTS_GIVEN=embedded",
    ];
    for given in given.map(str::to_owned) {
        assert!(environment.contains(&given), "{environment:?}");
    }
    // What was given before is replaced, not added to.
    let before = |word: &&String| word.starts_with("OMORFOS_TESTS_BEFORE=");
    assert_eq!(environment.iter().find(before), None, "{environment:?}");
}

/// When the process `process` was started, in ticks since the machine
/// was, which tells it from another given its number since; or nothing,
/// where it has ended, whether or not it has been waited for yet.
fn alive_since(process: u32) -> Option<u64> {
    let stat = match std::fs::read_to_string(format!("/proc/{process}/stat")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return None,
        stat => stat.unwrap(),
    };
    // The name, in brackets, may hold spaces; after it the state is the
    // third field, and the start time the twenty-second.
    let (_, fields) = stat.rsplit_once(')').unwrap();
    let fields: Vec<_> = fields.split_whitespace().collect();
    let ended = ["Z", "X", "x"].contains(&fields[0]);
    (!ended).then(|| fields[19].parse().unwrap())
}

#[test]
fn the_x_servers_of_the_tests_draw_without_the_graphics_card() {
    let (mut session, _program) = session();
    let environment = environment_of(&mut session);
    for without in ["XWAYLAND_NO_GLAMOR=1", "LIBGL_ALWAYS_SOFTWARE=1"] {
        let without = without.to_owned();
        assert!(environment.contains(&without), "{environment:?}");
    }
    // Nor has it WSL's driver open, which is where one was stuck: it has
    // opened all it opens by the time it lets a program connect.
    let process = server(&session).unwrap();
    let started = alive_since(process);
    assert!(started.is_some(), "the X server has ended");
    let mut open = Vec::new();
    for descriptor in std::fs::read_dir(format!("/proc/{process}/fd")).unwrap() {
        let descriptor = descriptor.unwrap();
        match std::fs::read_link(descriptor.path()) {
            Ok(file) => open.push(file),
            // Closed between being listed and being read: not the driver,
            // which it keeps open. That the X server itself has not gone
            // is seen below.
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => panic!("{error}"),
        }
    }
    // What was read was of the X server, the same one, still running: one
    // that had gone would have nothing open, and nothing to find.
    assert!(!open.is_empty(), "nothing the X server has open was read");
    let same = alive_since(process) == started;
    assert!(same, "the X server ended while what it had open was read");
    let driver = std::path::Path::new("/dev/dxg");
    assert!(!open.iter().any(|file| file == driver), "{open:?}");
}

#[test]
fn neither_the_configuration_nor_the_sessions_environment_reaches_an_x_server() {
    // What would choose the program run as the X server is no setting:
    // the configuration that tries is refused, and the X server started as
    // ever.
    let config = "xwayland: { environment: { PATH: /nowhere } }\n";
    let mut session = Session::with_config(&[("config.yaml", config)]);
    let problems = session.compositor().problems().join("\n");
    assert!(problems.contains("environment"), "{problems}");
    start(&mut session);
    let environment = environment_of(&mut session);
    let path = |word: &&String| word.starts_with("PATH=");
    let path = environment.iter().find(path).unwrap();
    assert!(!path.contains("/nowhere"), "{path}");
    // Nor does what the programs of the session are given, which the
    // configuration decides much of.
    let given = session.compositor().session_environment();
    for (name, _) in given {
        let prefix = format!("{name}=");
        let found = environment.iter().find(|word| word.starts_with(&prefix));
        assert_eq!(found, None, "{name} reached the X server");
    }
}

/// Kills the session's X server, and waits for it to be gone.
fn kill_server(session: &mut Session) {
    wait(session, |session| server(session).is_some());
    let process = server(session).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &process.to_string()])
        .status();
    assert!(killed.unwrap().success());
    wait(session, |session| server(session) != Some(process));
}

/// Kills the session's X server, and waits for another to have been
/// started in its place and to be ready: one a test let the compositor's
/// clock run on past ten seconds while it was starting would be ended
/// for not being ready (#349).
fn kill_and_recover(session: &mut Session) {
    kill_server(session);
    wait(session, |session| server(session).is_some());
    drop(connect(session));
}

/// Kills the session's X server and takes hold of its number before the
/// compositor has heard, as what is left of an X server that stopped can
/// for a moment.
#[track_caller]
fn kill_and_hold(session: &mut Session) -> UnixListener {
    wait(session, |session| server(session).is_some());
    let number = display(session).unwrap();
    let name = format!("/tmp/.X11-unix/X{}", number.trim_start_matches(':'));
    let name = SocketAddr::from_abstract_name(name).unwrap();
    let process = server(session).unwrap();
    let killed = std::process::Command::new("kill")
        .args(["-9", &process.to_string()])
        .status();
    assert!(killed.unwrap().success());
    // The compositor is not let carry on meanwhile, so it cannot have
    // started another.
    for _ in 0..5000 {
        if let Ok(held) = UnixListener::bind_addr(&name) {
            return held;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the number of an X server killed was never let go of")
}

/// Whether the compositor is waiting to try again to start an X server:
/// nothing else in these sessions has it wait for a moment so short.
fn retrying(session: &Session) -> bool {
    let soon = session.now + Duration::from_millis(100);
    session
        .compositor()
        .deadline()
        .is_some_and(|due| due < soon)
}

#[test]
fn an_x_server_is_started_again_once_its_number_is_let_go_of() {
    let (mut session, _program, _alone) = session_alone();
    let number = display(&session);

    let held = kill_and_hold(&mut session);
    // It is tried again and again, with nowhere for it yet.
    wait(&mut session, retrying);
    for _ in 0..20 {
        session.step();
    }
    assert_eq!(server(&session), None, "there is nowhere for it yet");
    assert_eq!(display(&session), number, "and it is still to be there");
    assert_eq!(session.compositor().problems(), [] as [String; 0]);
    assert!(retrying(&session), "it is tried again");

    drop(held);
    wait(&mut session, |session| server(session).is_some());
    assert_eq!(display(&session), number);
    let program = connect(&mut session);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
}

#[test]
fn an_x_server_whose_number_is_never_let_go_of_is_a_problem() {
    let (mut session, _program, _alone) = session_alone();

    let _held = kill_and_hold(&mut session);
    wait(&mut session, retrying);
    session.advance(Duration::from_secs(6));
    wait(&mut session, |session| display(session).is_none());

    let problems = session.compositor().problems().join("\n");
    assert!(
        problems.contains("cannot run programs written for X11"),
        "{problems}"
    );
}

/// A session with an X server and a program connected to it, with no
/// other test starting an X server for as long as the guard is kept.
fn session_alone() -> (Session, RustConnection, File) {
    let alone = alone();
    let mut session = Session::new();
    session.compositor_mut().start_xwayland(None);
    let program = connect(&mut session);
    (session, program, alone)
}

#[test]
fn an_x_server_that_dies_is_started_again_where_programs_expect_to_find_it() {
    let (mut session, program, _alone) = session_alone();
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let mut other = session.connect();
    session.open(&mut other, "app", (50, 50), GREEN);
    assert_eq!(windows(&session).len(), 2);
    let number = display(&session);

    kill_and_recover(&mut session);

    // Nothing is kept of what the one that stopped drew its windows on.
    // The next numbers its windows from one again, and one that said its
    // number before its surface did was paired with a surface of the last,
    // which is gone, and never shown: the window opened below, in four
    // runs of sixty of the nightly stress of 19 November 2026. Here it is
    // so every time, or not at all.
    let kept = (1..=64).filter(|serial| session.compositor().x11_surface_numbered(*serial));
    assert_eq!(kept.count(), 0, "of the X server that stopped");

    // The user is told, as of something that has happened and not of
    // something that is wrong: for a while, and then no longer.
    let happened: Vec<String> = session.compositor().events().map(str::to_owned).collect();
    assert_eq!(happened.len(), 1, "{happened:?}");
    assert!(
        happened[0].contains("has been started again"),
        "{happened:?}"
    );
    assert_eq!(session.compositor().problems(), [] as [String; 0]);
    session.step();
    assert_ne!(session.draw().at(400, 30), BACKGROUND, "in the notice");
    assert!(session.compositor_mut().deadline().is_some());
    session.advance(Duration::from_secs(11));
    assert_eq!(session.compositor().events().count(), 0);
    assert_eq!(session.draw().at(400, 30), BACKGROUND);

    // Its windows went with it, and those of other programs did not.
    session.eventually(|session| windows(session).len() == 1);
    assert_eq!(windows(&session)[0].0, "app");
    session.roundtrip(&mut other);

    // A program started now finds an X server where the last one was.
    assert_eq!(display(&session), number);
    let again = connect(&mut session);
    open(&mut session, &again, "back", (200, 100), 0x0000_00ff);
    assert_eq!(windows(&session).len(), 2);
}

#[test]
fn a_program_that_closes_the_window_managers_connection_ends_only_its_x_server() {
    let (mut session, program, _alone) = session_alone();
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let mut other = session.connect();
    session.open(&mut other, "app", (50, 50), GREEN);
    let before = server(&session);
    let number = display(&session);
    let manager = atom(&mut session, &program, "WM_S0");

    // X11 lets any program close any other's connection, the window
    // manager's among them; and it goes on drawing, as programs do. Once
    // the X server has been ended this fails, which is not the test's.
    meanwhile(&mut session, || {
        let owner = program.get_selection_owner(manager).unwrap();
        let owner = owner.reply().unwrap().owner;
        program.kill_client(owner).unwrap();
        program.flush().unwrap();
        let screen = &program.setup().roots[0];
        let window = program.generate_id().unwrap();
        let look = CreateWindowAux::new().background_pixel(0x0000_00ff);
        let (depth, class) = (screen.root_depth, WindowClass::INPUT_OUTPUT);
        let _ = program.create_window(
            depth,
            window,
            screen.root,
            0,
            0,
            100,
            100,
            0,
            class,
            screen.root_visual,
            &look,
        );
        let _ = program.map_window(window);
        let _ = program.flush();
    });

    // That X server is ended, and another started where it was; the
    // compositor goes on, and the program written for Wayland with it.
    wait(&mut session, |session| {
        let now = server(session);
        now.is_some() && now != before
    });
    session.eventually(|session| windows(session).len() == 1);
    assert_eq!(windows(&session)[0].0, "app");
    session.roundtrip(&mut other);
    assert_eq!(display(&session), number);
    let again = connect(&mut session);
    open(&mut session, &again, "back", (200, 100), 0x0000_00ff);
    assert_eq!(windows(&session).len(), 2);
}

#[test]
fn an_x_server_that_dies_before_it_is_ready_is_started_again_too() {
    let _alone = alone();
    let mut session = Session::new();
    session.compositor_mut().start_xwayland(None);

    kill_and_recover(&mut session);

    let program = connect(&mut session);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    assert_eq!(windows(&session).len(), 1);
}

/// A program put in Xwayland's place that never says it is ready, and
/// ends as Xwayland would once its connection to the compositor is
/// closed. It writes a line to `started` in `directory` each time it is
/// started, and is run in place of Xwayland while `directory` is first
/// on the `PATH` an X server is started with. It is in zsh, which the
/// tests need already, run without its files: dash cannot read from a
/// descriptor past 9.
fn never_ready(directory: &std::path::Path) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    stand_in(directory, "exec cat <&\"$WAYLAND_SOCKET\" > /dev/null")
}

/// A program put in Xwayland's place, as [`never_ready`] is, that says it
/// is ready and then answers nothing, not even to its window manager. It
/// ends as its connection to the compositor is closed, or thirty seconds
/// on, so that a compositor left waiting on it fails the test rather than
/// holding up the run.
fn ready_and_silent(directory: &std::path::Path) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    let ready = "for ((i = 1; i < $#; i++)); do \
        [[ $argv[i] == -displayfd ]] && print -u $argv[i+1] 1; done";
    let silent = "exec timeout 30 cat <&\"$WAYLAND_SOCKET\" > /dev/null";
    stand_in(directory, &format!("{ready}\n{silent}"))
}

/// A program put in Xwayland's place, as [`never_ready`] says, that does
/// what `script` says once it has written that it was started.
fn stand_in(
    directory: &std::path::Path,
    script: &str,
) -> Vec<(std::ffi::OsString, std::ffi::OsString)> {
    use std::os::unix::fs::PermissionsExt;
    let rest = std::env::var_os("PATH").unwrap_or_default();
    let mut rest: Vec<_> = std::env::split_paths(&rest).collect();
    let zsh = rest
        .iter()
        .map(|place| place.join("zsh"))
        .find(|zsh| zsh.exists());
    let started = directory.join("started");
    let script = format!(
        "#!{} -f\necho started >> '{}'\n{script}\n",
        zsh.unwrap().display(),
        started.display()
    );
    let program = directory.join("Xwayland");
    std::fs::write(&program, script).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
    rest.insert(0, directory.to_owned());
    vec![("PATH".into(), std::env::join_paths(rest).unwrap())]
}

#[test]
fn an_x_server_that_is_ready_wakes_the_compositor_for_nothing() {
    let (mut session, _program) = session();
    session.settle();
    wait(&mut session, |session| {
        session.compositor().deadline().is_none()
    });
}

/// How many times the program in Xwayland's place in `directory` has
/// been started.
fn starts(directory: &std::path::Path) -> usize {
    let started = std::fs::read_to_string(directory.join("started"));
    started.unwrap_or_default().lines().count()
}

#[test]
fn an_x_server_that_never_says_it_is_ready_is_started_again_and_then_given_up_on() {
    let _alone = alone();
    let mut session = Session::new();
    let directory = tempfile::TempDir::new().unwrap();
    let directory = directory.path();
    let environment = never_ready(directory);
    session.compositor_mut().x11_environment(environment);
    session.compositor_mut().start_xwayland(None);
    // The loop wakes at once to start counting, and then when it is due,
    // ten seconds after the turn that first saw it, which `wait` takes
    // with the clock standing.
    let due = session.compositor().deadline();
    assert!(due.is_some_and(|due| due <= std::time::Instant::now()));
    wait(&mut session, |_| starts(directory) == 1);
    let ten = Duration::from_secs(10);
    assert_eq!(session.compositor().deadline(), Some(session.now + ten));

    session.advance(Duration::from_secs(9));
    assert_eq!(starts(directory), 1, "waited for a while yet");
    assert_eq!(session.compositor().events().count(), 0);

    session.advance(Duration::from_secs(1));
    wait(&mut session, |_| starts(directory) == 2);
    let happened: Vec<String> = session.compositor().events().map(str::to_owned).collect();
    assert!(
        happened
            .iter()
            .any(|said| said.contains("not get ready within 10 seconds")),
        "{happened:?}"
    );

    // One that is never ready is given up on as one that keeps stopping is.
    for again in 3..=4 {
        session.advance(Duration::from_secs(10));
        wait(&mut session, |_| starts(directory) == again);
    }
    session.advance(Duration::from_secs(10));
    wait(&mut session, |session| display(session).is_none());
    let problems = session.compositor().problems().join("\n");
    assert!(problems.contains("keeps stopping"), "{problems}");
    assert_eq!(starts(directory), 4);
}

/// Sends the process numbered `process` the signal named `signal`.
fn signal(process: u32, signal: &str) {
    let sent = std::process::Command::new("kill")
        .args([&format!("-{signal}"), &process.to_string()])
        .status();
    assert!(sent.unwrap().success());
}

/// Lets `process`, stopped, go on as what is returned is dropped, or
/// thirty seconds on if that is never: on a thread of its own, as a
/// compositor left waiting on it would hold the test's, so that the test
/// then fails rather than holding up the run.
fn let_go_on(process: u32) -> std::sync::mpsc::Sender<()> {
    let (going, gone) = std::sync::mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _ = gone.recv_timeout(Duration::from_secs(30));
        signal(process, "CONT");
    });
    going
}

#[test]
fn an_x_server_that_stops_answering_as_it_is_waited_on_is_cut_off_and_started_again() {
    let _alone = alone();
    let mut session = Session::new();
    // A second rather than ten, as only what embeds the compositor can say.
    session
        .compositor_mut()
        .x11_answered_within(Duration::from_secs(1));
    session.compositor_mut().start_xwayland(None);
    let program = connect(&mut session);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let mut client = session.connect();
    session.open(&mut client, "app", (50, 50), GREEN);
    let process = server(&session).unwrap();
    // Stopped, the X server answers nothing, and reads nothing the
    // compositor writes to it.
    signal(process, "STOP");
    let going = let_go_on(process);
    // What a program written for Wayland copies is offered to those
    // written for X11, and the compositor asks the X server for a name for
    // each kind, waiting for each answer in its turn (`docs/UPSTREAM.md`).
    let began = std::time::Instant::now();
    client.copy("from wayland");
    session.roundtrip(&mut client);
    wait(&mut session, |session| {
        session
            .compositor()
            .events()
            .any(|said| said.contains("did not answer for 1 seconds"))
    });
    let waited = began.elapsed();
    drop(going);
    // Under way at two looks a second apart: at least a second, and at
    // most two, then at most another asking the X server itself, and some
    // time for a loaded machine besides; the X server let go on, by the
    // test, at thirty.
    assert!(waited >= Duration::from_secs(1), "{waited:?}");
    assert!(waited < Duration::from_secs(20), "{waited:?}");
    // Let go on, the X server that was cut off reads that it was, and ends,
    // and another is started in its place, with its number.
    wait(&mut session, |session| {
        server(session).is_some_and(|now| now != process)
    });
    drop(connect(&mut session));
    assert_eq!(
        windows(&session).len(),
        1,
        "the program written for X11 closed with it"
    );
}

/// How many times the user has been told that the X server did not
/// answer for a second.
fn not_answering(session: &Session) -> usize {
    let events = session.compositor().events();
    events
        .filter(|said| said.contains("did not answer for 1 seconds"))
        .count()
}

/// Has the X server of `session`, managed, stop answering as the
/// compositor waits on it for what `client` copies, and waits until it has
/// been cut off and another started in its place.
fn cut_off(session: &mut Session, client: &mut Client) {
    drop(connect(session));
    let process = server(session).unwrap();
    let told = not_answering(session);
    signal(process, "STOP");
    let going = let_go_on(process);
    client.copy("from wayland");
    session.roundtrip(client);
    wait(session, |session| not_answering(session) > told);
    drop(going);
    wait(session, |session| {
        server(session).is_some_and(|now| now != process)
    });
}

#[test]
fn an_x_server_that_went_on_a_minute_forgives_the_cuts_before_it() {
    let _alone = alone();
    let mut session = Session::new();
    session
        .compositor_mut()
        .x11_answered_within(Duration::from_secs(1));
    session.compositor_mut().start_xwayland(None);
    let mut client = session.connect();
    session.open(&mut client, "app", (50, 50), GREEN);
    cut_off(&mut session, &mut client);
    cut_off(&mut session, &mut client);
    // The third in a row would be given up on; one that went on a minute
    // first is started again.
    drop(connect(&mut session));
    session.advance(Duration::from_secs(60));
    cut_off(&mut session, &mut client);
    drop(connect(&mut session));
    let problems = session.compositor().problems().join("\n");
    assert!(!problems.contains("keeps stopping"), "{problems}");
}

#[test]
fn a_turn_held_up_by_anything_but_the_x_server_leaves_the_x_server_be() {
    let _alone = alone();
    let mut session = Session::new();
    // A second for the X server to answer each time it is asked, which
    // it does well within even on a loaded machine.
    let within = Duration::from_secs(1);
    session.compositor_mut().x11_answered_within(within);
    session.compositor_mut().start_xwayland(None);
    let program = connect(&mut session);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let process = server(&session).unwrap();
    // A turn taken and not followed by another, as the loop would sleep
    // between them, is a turn still under way for the watch: held up here
    // by the test, for long enough for the watch to look many times. The
    // X server answers it each time, and is not what the turn waits on.
    session.step();
    std::thread::sleep(within * 5);
    session.settle();
    assert_eq!(server(&session), Some(process), "the same X server");
    assert_eq!(session.compositor().events().count(), 0);
    assert_eq!(windows(&session).len(), 1);
    drop(connect(&mut session));
}

#[test]
fn an_x_server_that_answers_nothing_as_it_is_managed_is_cut_off_and_given_up_on_the_third_time() {
    let _alone = alone();
    let mut session = Session::new();
    let directory = tempfile::TempDir::new().unwrap();
    let directory = directory.path();
    session
        .compositor_mut()
        .x11_environment(ready_and_silent(directory));
    session
        .compositor_mut()
        .x11_answered_within(Duration::from_secs(1));
    let began = std::time::Instant::now();
    session.compositor_mut().start_xwayland(None);
    // Ready, it is managed, which waits on it in the turn; cut off, it
    // is started again, and again, and the third time given up on,
    // however far apart: by the clock, which stands, the three are no
    // further apart than three that stop as soon as they start, and
    // those would be started again a third time.
    wait(&mut session, |session| display(session).is_none());
    let waited = began.elapsed();
    let problems = session.compositor().problems().join("\n");
    assert!(problems.contains("keeps stopping"), "{problems}");
    let happened: Vec<String> = session.compositor().events().map(str::to_owned).collect();
    let cut = happened
        .iter()
        .filter(|said| said.contains("did not answer for 1 seconds"));
    assert_eq!(cut.count(), 2, "{happened:?}");
    assert_eq!(starts(directory), 3);
    // Each cut after at most three seconds, and some time for a loaded
    // machine besides; each left waiting thirty.
    assert!(waited < Duration::from_secs(30), "{waited:?}");
}

#[test]
fn an_x_server_that_keeps_dying_is_given_up_on() {
    let (mut session, _program, _alone) = session_alone();
    for _ in 0..3 {
        kill_and_recover(&mut session);
    }

    kill_server(&mut session);
    wait(&mut session, |session| display(session).is_none());
    let problems = session.compositor().problems().join("\n");
    assert!(problems.contains("keeps stopping"), "{problems}");

    // Once it has gone a while without stopping, it is trusted again.
    session.advance(Duration::from_secs(120));
    session.compositor_mut().start_xwayland(None);
    assert!(display(&session).is_some());
    kill_and_recover(&mut session);
    let program = connect(&mut session);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
}

/// What a program written for X11 calls the clipboard, or what is
/// selected and pasted with the middle button.
fn selection(primary: bool) -> &'static str {
    if primary { "PRIMARY" } else { "CLIPBOARD" }
}

/// Lets the compositor and a program written for Wayland carry on until
/// `done`, as `meanwhile` does for the compositor alone.
#[track_caller]
fn until(
    session: &mut Session,
    client: &mut Client,
    mut done: impl FnMut(&mut Session, &mut Client) -> bool,
) {
    for _ in 0..5000 {
        session.roundtrip(client);
        if done(session, client) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("what was waited for never came about");
}

/// Has a program written for X11 hold `text` as the clipboard or the
/// selection, answering whoever asks for it, until told to `stop`, when
/// it lets go of it.
fn hold(program: &RustConnection, window: u32, names: [u32; 3], text: &str, stop: &AtomicBool) {
    let [which, targets, plain] = names;
    program
        .set_selection_owner(window, which, x11rb::CURRENT_TIME)
        .unwrap();
    program.flush().unwrap();
    while !stop.load(Ordering::Relaxed) {
        while let Some(event) = program.poll_for_event().unwrap() {
            let Told::SelectionRequest(asked) = event else {
                continue;
            };
            let (to, property) = (asked.requestor, asked.property);
            if asked.target == targets {
                // What forms it can be had in: as text.
                let forms = [targets, plain];
                program
                    .change_property32(PropMode::REPLACE, to, property, AtomEnum::ATOM, &forms)
                    .unwrap();
            } else {
                program
                    .change_property8(
                        PropMode::REPLACE,
                        to,
                        property,
                        asked.target,
                        text.as_bytes(),
                    )
                    .unwrap();
            }
            let answer = SelectionNotifyEvent {
                response_type: SELECTION_NOTIFY_EVENT,
                sequence: 0,
                time: asked.time,
                requestor: to,
                selection: asked.selection,
                target: asked.target,
                property,
            };
            program
                .send_event(false, to, EventMask::NO_EVENT, answer)
                .unwrap();
            program.flush().unwrap();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    program
        .set_selection_owner(x11rb::NONE, which, x11rb::CURRENT_TIME)
        .unwrap();
    program.flush().unwrap();
}

/// Has a program written for X11 ask for the clipboard or the selection
/// as text, and returns what it is given, if anything.
#[track_caller]
fn fetch(program: &RustConnection, window: u32, names: [u32; 3]) -> Option<String> {
    let [which, plain, into] = names;
    program
        .convert_selection(window, which, plain, into, x11rb::CURRENT_TIME)
        .unwrap();
    program.flush().unwrap();
    for _ in 0..5000 {
        while let Some(event) = program.poll_for_event().unwrap() {
            let Told::SelectionNotify(answer) = event else {
                continue;
            };
            if answer.property == x11rb::NONE {
                return None;
            }
            let given = program
                .get_property(false, window, into, AtomEnum::ANY, 0, 1024)
                .unwrap();
            return String::from_utf8(given.reply().unwrap().value).ok();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the program was never answered");
}

/// Waits until the X server has someone to ask for the clipboard or the
/// selection: the window manager, on behalf of a program written for
/// Wayland that holds it.
#[track_caller]
fn held(session: &mut Session, program: &RustConnection, which: u32) {
    meanwhile(session, || {
        for _ in 0..5000 {
            let owner = program.get_selection_owner(which).unwrap();
            if owner.reply().unwrap().owner != x11rb::NONE {
                return;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        unreachable!("no one ever held it");
    });
}

/// Whether a program written for Wayland is being offered the clipboard,
/// or the selection.
fn offered(client: &Client, primary: bool) -> bool {
    if primary {
        client.state.primary.is_some()
    } else {
        client.state.selection.is_some()
    }
}

#[test]
fn what_a_program_written_for_x11_copies_or_selects_can_be_pasted_by_any_other() {
    for primary in [false, true] {
        let (mut session, program) = session();
        let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
        let names = [selection(primary), "TARGETS", "UTF8_STRING"];
        let names = names.map(|name| atom(&mut session, &program, name));
        let stop = AtomicBool::new(false);

        std::thread::scope(|scope| {
            scope.spawn(|| hold(&program, window, names, "from x11", &stop));
            // A program written for Wayland opens, takes the keyboard, and
            // is offered what the other holds.
            let mut client = session.connect();
            session.open(&mut client, "app", (50, 50), GREEN);
            until(&mut session, &mut client, |_, client| {
                offered(client, primary)
            });

            let pipe = if primary {
                client.paste_selection()
            } else {
                client.paste()
            };
            let mut pipe = pipe.unwrap();
            let reading = scope.spawn(move || {
                let mut pasted = String::new();
                pipe.read_to_string(&mut pasted).unwrap();
                pasted
            });
            until(&mut session, &mut client, |_, _| reading.is_finished());
            assert_eq!(reading.join().unwrap(), "from x11");

            // When the program lets go of it, it is no longer on offer.
            stop.store(true, Ordering::Relaxed);
            until(&mut session, &mut client, |_, client| {
                !offered(client, primary)
            });
        });
    }
}

/// Has a program written for X11 take the clipboard and hand `text` to
/// the first who asks for it as text, answering what forms it comes in
/// meanwhile, and then no more; or none, if told to `stop` first.
fn hand_once(
    program: &RustConnection,
    window: u32,
    names: [u32; 3],
    (text, stop): (&str, &AtomicBool),
) {
    let [which, targets, plain] = names;
    program
        .set_selection_owner(window, which, x11rb::CURRENT_TIME)
        .unwrap();
    program.flush().unwrap();
    while !stop.load(Ordering::Relaxed) {
        let Some(event) = program.poll_for_event().unwrap() else {
            std::thread::sleep(Duration::from_millis(1));
            continue;
        };
        let Told::SelectionRequest(asked) = event else {
            continue;
        };
        let (to, property) = (asked.requestor, asked.property);
        let handed = asked.target != targets;
        if handed {
            program
                .change_property8(PropMode::REPLACE, to, property, plain, text.as_bytes())
                .unwrap();
        } else {
            let forms = [targets, plain];
            program
                .change_property32(PropMode::REPLACE, to, property, AtomEnum::ATOM, &forms)
                .unwrap();
        }
        let answer = SelectionNotifyEvent {
            response_type: SELECTION_NOTIFY_EVENT,
            sequence: 0,
            time: asked.time,
            requestor: to,
            selection: asked.selection,
            target: asked.target,
            property,
        };
        program
            .send_event(false, to, EventMask::NO_EVENT, answer)
            .unwrap();
        program.flush().unwrap();
        if handed {
            return;
        }
    }
}

#[test]
fn a_paste_from_x11_under_way_as_the_window_managers_connection_is_cut_is_finished() {
    let (mut session, program, _alone) = session_alone();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let names = [selection(false), "TARGETS", "UTF8_STRING"];
    let names = names.map(|name| atom(&mut session, &program, name));
    let manager = atom(&mut session, &program, "WM_S0");
    // More than a pipe holds, so that most of it is still to be written to
    // the program pasting it once the connection is cut.
    let text = "x".repeat(1 << 20);
    let stop = AtomicBool::new(false);

    std::thread::scope(|scope| {
        let handing = scope.spawn(|| hand_once(&program, window, names, (&text, &stop)));
        let _stopping = Stopping(&stop);
        let mut client = session.connect();
        session.open(&mut client, "app", (50, 50), GREEN);
        until(&mut session, &mut client, |_, client| {
            offered(client, false)
        });
        let mut pipe = client.paste().unwrap();
        until(&mut session, &mut client, |_, _| handing.is_finished());
        // Under way: some of it written, without the pipe being read, and
        // the rest waiting to be.
        let readable = |pipe: &std::io::PipeReader| {
            let mut ready = [rustix::event::PollFd::new(
                pipe,
                rustix::event::PollFlags::IN,
            )];
            let none = rustix::event::Timespec::default();
            rustix::event::poll(&mut ready, Some(&none)).unwrap() > 0
        };
        wait(&mut session, |_| readable(&pipe));

        // The manager's connection cut, as any program may cut it, and its
        // X server ended and another started, as when nothing is pasted.
        let before = server(&session);
        meanwhile(&mut session, || {
            let owner = program.get_selection_owner(manager).unwrap();
            let owner = owner.reply().unwrap().owner;
            program.kill_client(owner).unwrap();
            program.flush().unwrap();
        });
        wait(&mut session, |session| {
            let now = server(session);
            now.is_some() && now != before
        });

        // What had come from the X server is written all the same, to the
        // end. Read here, as the session goes on, without waiting: a read
        // that waited would wait for good where the writing had stopped.
        rustix::fs::fcntl_setfl(&pipe, rustix::fs::OFlags::NONBLOCK).unwrap();
        let (mut pasted, mut ended) = (0, false);
        let mut read = vec![0; 1 << 16];
        for _ in 0..5000 {
            match pipe.read(&mut read) {
                Ok(0) => {
                    ended = true;
                    break;
                }
                Ok(count) => pasted += count,
                Err(error) => assert_eq!(error.kind(), std::io::ErrorKind::WouldBlock),
            }
            session.step();
            std::thread::sleep(Duration::from_millis(1));
        }
        assert!(ended, "the end was never written");
        assert_eq!(pasted, text.len());
    });
}

/// Has a program that [`hold`]s what it copied let go of it once dropped,
/// as when a test fails, so that the test ends.
struct Stopping<'a>(&'a AtomicBool);

impl Drop for Stopping<'_> {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[test]
fn a_kind_a_program_written_for_x11_offers_that_no_kind_is_written_as_is_not_passed_on() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    // A kind as Smithay passes one on, with a `/`, and longer than any
    // message to a program written for Wayland may be.
    let long = format!("text/{}", "x".repeat(5000));
    let names = [selection(false), "TARGETS", long.as_str()];
    let names = names.map(|name| atom(&mut session, &program, name));
    let stop = AtomicBool::new(false);

    std::thread::scope(|scope| {
        scope.spawn(|| hold(&program, window, names, "from x11", &stop));
        let _stopping = Stopping(&stop);
        let mut client = session.connect();
        session.open(&mut client, "app", (50, 50), GREEN);
        until(&mut session, &mut client, |_, client| {
            offered(client, false)
        });
        let formats = client.state.formats.clone();
        let longest = omorfos_ipc::copied::LONGEST_KIND;
        assert!(
            formats.iter().all(|kind| kind.len() <= longest),
            "{formats:?}"
        );
        // And it is still there to be offered more.
        session.roundtrip(&mut client);
        assert!(offered(&client, false));
    });
}

#[test]
fn what_the_keeper_keeps_of_a_copy_from_x11_leaves_x11_with_the_program_that_copied_it() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let names = [selection(false), "TARGETS", "UTF8_STRING"];
    let names = names.map(|name| atom(&mut session, &program, name));
    let stop = AtomicBool::new(false);
    let owner = |session: &mut Session| {
        meanwhile(session, || {
            let owner = program.get_selection_owner(names[0]).unwrap();
            owner.reply().unwrap().owner
        })
    };

    std::thread::scope(|scope| {
        scope.spawn(|| hold(&program, window, names, "from x11", &stop));
        let mut client = session.connect();
        session.open(&mut client, "app", (50, 50), GREEN);
        until(&mut session, &mut client, |_, client| {
            offered(client, false)
        });
        // The keeper offers it in the copier's place, saying it is its own,
        // as `omorfos-clipboard` does: programs written for X11 go on
        // asking the program that copied it, which still has it, as `xsel`
        // does, and need not have the keyboard to.
        client.copy_as(
            "from x11",
            &["text/plain;charset=utf-8", "application/x-omorfos-kept"],
        );
        for _ in 0..5 {
            session.roundtrip(&mut client);
        }
        let still = owner(&mut session);
        // Once the program lets go, what is kept is offered to them. It is
        // told to let go whatever was found, so that a test that fails
        // ends.
        stop.store(true, Ordering::Relaxed);
        assert_eq!(still, window, "still the program that copied it");
        until(&mut session, &mut client, |session, _| {
            let now = owner(session);
            now != x11rb::NONE && now != window
        });
    });

    // A copy that is not the keeper's is offered at once, as before, and
    // takes the clipboard from the program that held it.
    let (mut session, program) = self::session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let names = [selection(false), "TARGETS", "UTF8_STRING"];
    let names = names.map(|name| atom(&mut session, &program, name));
    let stop = AtomicBool::new(false);
    let owner = |session: &mut Session| {
        meanwhile(session, || {
            let owner = program.get_selection_owner(names[0]).unwrap();
            owner.reply().unwrap().owner
        })
    };
    std::thread::scope(|scope| {
        scope.spawn(|| hold(&program, window, names, "from x11", &stop));
        let mut client = session.connect();
        session.open(&mut client, "app", (50, 50), GREEN);
        until(&mut session, &mut client, |_, client| {
            offered(client, false)
        });
        client.copy("from wayland");
        let taken = (0..500).any(|_| {
            session.roundtrip(&mut client);
            let now = owner(&mut session);
            now != x11rb::NONE && now != window
        });
        stop.store(true, Ordering::Relaxed);
        assert!(taken, "the window manager holds it for the copy");
    });
}

#[test]
fn what_any_other_program_copies_or_selects_can_be_pasted_by_one_written_for_x11() {
    for primary in [false, true] {
        let (mut session, program) = session();
        let mut client = session.connect();
        session.open(&mut client, "app", (50, 50), GREEN);
        if primary {
            client.select("from wayland");
        } else {
            client.copy("from wayland");
        }
        session.roundtrip(&mut client);

        // A program written for X11 opens, takes the keyboard, and asks.
        let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
        let names = [selection(primary), "UTF8_STRING", "PASTED"];
        let names = names.map(|name| atom(&mut session, &program, name));
        held(&mut session, &program, names[0]);
        let pasted = std::thread::scope(|scope| {
            let fetching = scope.spawn(|| fetch(&program, window, names));
            until(&mut session, &mut client, |_, _| fetching.is_finished());
            fetching.join().unwrap()
        });
        assert_eq!(pasted.as_deref(), Some("from wayland"));
    }
}

#[test]
fn what_about_copies_can_be_pasted_by_a_program_written_for_x11() {
    let (mut session, program) = session();
    let mut client = session.connect();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    session.compositor_mut().perform(&Action::About);
    session.settle();
    copy_about(&mut session);
    session.settle();

    let names = ["CLIPBOARD", "UTF8_STRING", "PASTED"];
    let names = names.map(|name| atom(&mut session, &program, name));
    held(&mut session, &program, names[0]);
    let pasted = std::thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(&program, window, names));
        until(&mut session, &mut client, |_, _| fetching.is_finished());
        fetching.join().unwrap()
    });
    let pasted = pasted.unwrap_or_default();
    assert!(pasted.starts_with("omorfos "), "{pasted}");
}

/// Clicks the button of "About" that copies.
fn copy_about(session: &mut Session) {
    let (x, y) = crate::about::COPY;
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let click = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(click, 0);
    }
}

#[test]
fn what_about_copied_stays_on_the_clipboard_when_a_program_written_for_x11_lets_go_of_its_own() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let names = ["CLIPBOARD", "TARGETS", "UTF8_STRING"];
    let names = names.map(|name| atom(&mut session, &program, name));
    let stop = AtomicBool::new(false);

    std::thread::scope(|scope| {
        let holding = scope.spawn(|| hold(&program, window, names, "from x11", &stop));
        let mut client = session.connect();
        session.open(&mut client, "app", (50, 50), GREEN);
        until(&mut session, &mut client, |_, client| {
            offered(client, false)
        });
        session.compositor_mut().perform(&Action::About);
        session.settle();

        // The program lets go of what it copied, and before the compositor
        // has heard so, "About" copies.
        stop.store(true, Ordering::Relaxed);
        while !holding.is_finished() {
            std::thread::sleep(Duration::from_millis(1));
        }
        copy_about(&mut session);
        session.settle();
        session.roundtrip(&mut client);

        let mut pipe = client.paste().unwrap();
        let reading = scope.spawn(move || {
            let mut pasted = String::new();
            pipe.read_to_string(&mut pasted).unwrap();
            pasted
        });
        until(&mut session, &mut client, |_, _| reading.is_finished());
        let pasted = reading.join().unwrap();
        assert!(pasted.starts_with("omorfos "), "{pasted}");
    });
}

#[test]
fn a_program_written_for_x11_without_the_keyboard_is_not_given_what_was_copied() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    // Another program has the keyboard, and copies something.
    let mut client = session.connect();
    session.open(&mut client, "app", (50, 50), GREEN);
    client.copy("private to whoever is focused");
    session.roundtrip(&mut client);

    let names = ["CLIPBOARD", "UTF8_STRING", "PASTED"];
    let names = names.map(|name| atom(&mut session, &program, name));
    // There is someone to ask, who says no.
    held(&mut session, &program, names[0]);
    let pasted = std::thread::scope(|scope| {
        let fetching = scope.spawn(|| fetch(&program, window, names));
        until(&mut session, &mut client, |_, _| fetching.is_finished());
        fetching.join().unwrap()
    });
    assert_eq!(pasted, None);
}

/// A session set up as `config` says, with an X server and a program
/// connected to it.
fn session_with(config: &str) -> (Session, RustConnection) {
    let mut session = Session::with_config(&[("config.yaml", config)]);
    start(&mut session);
    let program = connect(&mut session);
    (session, program)
}

/// A screen that draws two pixels to a unit, with programs written for
/// X11 drawing for it.
const NATIVE: &str = "output: { scale: 2 }\nxwayland: { scaling: native }\n";

/// What the X server keeps for programs to read about how things are to
/// look, which is where older programs learn how dense the screen is.
fn resources(session: &mut Session, program: &RustConnection) -> String {
    meanwhile(session, || {
        let root = program.setup().roots[0].root;
        let (kind, text) = (AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING);
        let kept = program.get_property(false, root, kind, text, 0, 4096);
        String::from_utf8(kept.unwrap().reply().unwrap().value).unwrap()
    })
}

/// The settings toolkits follow, as the window manager publishes them.
fn settings(session: &mut Session, program: &RustConnection) -> Vec<u8> {
    let published = atom(session, program, "_XSETTINGS_S0");
    let kept = atom(session, program, "_XSETTINGS_SETTINGS");
    meanwhile(session, || {
        let owner = program.get_selection_owner(published).unwrap();
        let owner = owner.reply().unwrap();
        let settings = program.get_property(false, owner.owner, kept, AtomEnum::ANY, 0, 4096);
        settings.unwrap().reply().unwrap().value
    })
}

/// Whether some bytes have others among them.
fn has(all: &[u8], some: &[u8]) -> bool {
    all.windows(some.len()).any(|window| window == some)
}

#[test]
fn on_a_dense_screen_a_program_written_for_x11_draws_with_as_many_pixels_as_it_has() {
    let (mut session, program) = session_with(NATIVE);

    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    // Its two hundred pixels are a hundred units, in a frame of ours.
    let (frame, ..) = frame(&session);
    assert_eq!((frame.size.width, frame.size.height), (100 + 2, 50 + 49));
    assert_eq!(size_of(&mut session, &program, window), (200, 100));
    // And each of them is a pixel of the screen: the window is drawn from
    // 2 to 202 across and from 96 to 196 down.
    session.eventually(|session| session.draw().at(100, 100) == RED);
    let picture = session.draw();
    assert_eq!(picture.at(3, 97), RED, "its first pixel");
    assert_eq!(picture.at(200, 120), RED, "its last column");
    assert_eq!(picture.at(100, 194), RED, "its last rows");
    for (x, y, place) in [(210, 120, "beside it"), (100, 204, "below it")] {
        let seen = picture.at(x, y);
        assert!(shaded(seen, BACKGROUND), "{place}: {seen:#x}");
    }
}

/// What programs written for X11 are told on a screen of two pixels to a
/// unit, with the pointer as it is by default.
const POINTER_AT_TWO: &str = "Xft.dpi:\t192\nXcursor.size:\t48\nXcursor.theme:\tomorfos-dark\n";

#[test]
fn programs_written_for_x11_are_told_of_a_new_pointer_though_the_screen_is_as_it_was() {
    let (mut session, program) = session_with(NATIVE);
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let mut told = String::new();
    for _ in 0..5000 {
        told = resources(&mut session, &program);
        if !told.is_empty() {
            break;
        }
    }
    assert_eq!(told, POINTER_AT_TWO);

    // omorfos's own pointer is told as the theme it is installed as in
    // the scheme, which is told again when the scheme changes.
    let light = format!("{NATIVE}appearance: {{ scheme: light }}\n");
    session.write_config("config.yaml", &light);
    session.compositor_mut().reload_config();
    session.step();
    for _ in 0..5000 {
        told = resources(&mut session, &program);
        if told.contains("light") {
            break;
        }
    }
    assert_eq!(
        told,
        "Xft.dpi:\t192\nXcursor.size:\t48\nXcursor.theme:\tomorfos-light\n"
    );
    assert!(has(&settings(&mut session, &program), b"omorfos-light"));

    let larger =
        format!("{NATIVE}cursor: {{ theme: Adwaita, size: 32 }}\nicons: {{ theme: Papirus }}\n");
    session.write_config("config.yaml", &larger);
    session.compositor_mut().reload_config();
    session.step();
    for _ in 0..5000 {
        told = resources(&mut session, &program);
        if told.contains("Adwaita") {
            break;
        }
    }
    assert_eq!(
        told,
        "Xft.dpi:\t192\nXcursor.size:\t64\nXcursor.theme:\tAdwaita\n"
    );
    let followed = settings(&mut session, &program);
    assert!(
        has(&followed, b"Adwaita"),
        "the theme's name, in the settings"
    );
    assert!(has(&followed, b"Inter, sans-serif 11"), "and the font");
    assert!(has(&followed, b"Papirus"), "and the icons");
    assert!(
        has(&followed, b"close,minimize,maximize:"),
        "and where the buttons of a titlebar stand"
    );
}

#[test]
fn programs_written_for_x11_are_not_told_again_of_a_change_that_is_nothing_to_them() {
    let (mut session, program) = session_with("");
    open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);
    let before = settings(&mut session, &program);

    // The launcher's sums are nothing to them: the settings are as they
    // were, down to the number that goes up each time they are sent.
    session.write_config("config.yaml", "launcher: { sums: false }\n");
    session.compositor_mut().reload_config();
    session.step();
    assert_eq!(settings(&mut session, &program), before);

    // Whether things move is something to them.
    let still = "launcher: { sums: false }\nappearance: { reduce_motion: true }\n";
    session.write_config("config.yaml", still);
    session.compositor_mut().reload_config();
    session.step();
    assert_ne!(settings(&mut session, &program), before);
}

#[test]
fn programs_written_for_x11_are_told_how_dense_the_screen_is_and_when_that_changes() {
    let (mut session, program) = session_with(NATIVE);
    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    // Older programs read it once, where the X server keeps such things.
    let mut told = String::new();
    for _ in 0..5000 {
        told = resources(&mut session, &program);
        if !told.is_empty() {
            break;
        }
    }
    // And the pointer, as large in their pixels as it is everywhere else.
    assert_eq!(told, POINTER_AT_TWO);
    // Toolkits follow it as it changes.
    let followed = settings(&mut session, &program);
    let names = [
        "Xft/DPI",
        "Gdk/WindowScalingFactor",
        "Gdk/UnscaledDPI",
        "Gtk/CursorThemeSize",
        "Gtk/CursorThemeName",
        "Gtk/FontName",
        "Net/IconThemeName",
        "Gtk/DecorationLayout",
        "Gtk/EnableAnimations",
    ];
    for name in names {
        assert!(has(&followed, name.as_bytes()), "{name}");
    }

    // What else is kept there is left as it is.
    meanwhile(&mut session, || {
        let root = program.setup().roots[0].root;
        let (kind, text) = (AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING);
        let with = b"Other.thing:\t1\nXft.dpi:\t192\n";
        program
            .change_property8(PropMode::REPLACE, root, kind, text, with)
            .unwrap();
        program.flush().unwrap();
    });

    // The screen becomes less dense. The window is as large as it was,
    // which is now half as many pixels, and programs are told. A window
    // of a program written for Wayland is told in its own way.
    let mut other = session.connect();
    session.open(&mut other, "app", (50, 50), GREEN);
    let less = "output: { scale: 1 }\nxwayland: { scaling: native }\n";
    session.write_config("config.yaml", less);
    session.compositor_mut().reload_config();
    session.step();
    for _ in 0..5000 {
        told = resources(&mut session, &program);
        if told.contains("96") {
            break;
        }
    }
    let pointer = "Xft.dpi:\t96\nXcursor.size:\t24\nXcursor.theme:\tomorfos-dark\n";
    assert_eq!(told, format!("Other.thing:\t1\n{pointer}"));
    assert_eq!(size_of(&mut session, &program, window), (100, 50));
    session.roundtrip(&mut other);
}

#[test]
fn programs_written_for_x11_are_stretched_to_size_unless_asked_to_draw_for_the_screen() {
    let (mut session, program) = session_with("output: { scale: 2 }\n");

    let window = open(&mut session, &program, "xapp", (200, 100), 0x00ff_0000);

    // Its two hundred pixels are two hundred units, each drawn as four.
    let (frame, ..) = frame(&session);
    assert_eq!((frame.size.width, frame.size.height), (200 + 2, 100 + 49));
    assert_eq!(size_of(&mut session, &program, window), (200, 100));
    session.eventually(|session| session.draw().at(300, 200) == RED);
    for _ in 0..50 {
        session.step();
    }
    let told = resources(&mut session, &program);
    assert_eq!(
        told,
        "Xft.dpi:\t96\nXcursor.size:\t24\nXcursor.theme:\tomorfos-dark\n"
    );
}

/// Set in the program the test below starts, which is the test binary
/// run again to be a program written for X11 that omorfos started.
const STARTED_FOR_X11: &str = "OMORFOS_TEST_STARTED_FOR_X11";

/// Where the test is run as that program: once the file the variable
/// names is there, it shows a window, saying nothing of its process, and
/// keeps it until the X server goes. It goes with the X server too if the
/// file never comes, as where the test failed first, so as not to hold
/// what the test's output is read from.
fn started_for_x11() -> bool {
    let Some(go) = std::env::var_os(STARTED_FOR_X11) else {
        return false;
    };
    let (program, _) = RustConnection::connect(None).unwrap();
    while !std::path::Path::new(&go).exists() {
        if program.poll_for_event().is_err() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let screen = &program.setup().roots[0];
    let window = program.generate_id().unwrap();
    let look = CreateWindowAux::new().background_pixel(0x0000_ff00);
    let (depth, class, visual) = (
        screen.root_depth,
        WindowClass::INPUT_OUTPUT,
        screen.root_visual,
    );
    program
        .create_window(
            depth,
            window,
            screen.root,
            0,
            0,
            200,
            100,
            0,
            class,
            visual,
            &look,
        )
        .unwrap();
    program.map_window(window).unwrap();
    program.flush().unwrap();
    while program.wait_for_event().is_ok() {}
    true
}

#[test]
fn a_window_of_a_program_written_for_x11_named_by_a_token_a_minute_old_waits_unseen() {
    let (mut session, program) = session();
    open(&mut session, &program, "player", (200, 100), 0x00ff_0000);
    session.compositor_mut().perform(&Action::Fullscreen);
    session.step();
    let active = |session: &Session| session.compositor().desktop().active_workspace();
    assert_eq!(active(&session), 1);
    // The token omorfos gave a program it started, named by a window of
    // another a minute later.
    let token = session.started_saying("$DESKTOP_STARTUP_ID");
    session.advance(Duration::from_secs(61));
    let (startup, utf8) = (
        atom(&mut session, &program, "_NET_STARTUP_ID"),
        atom(&mut session, &program, "UTF8_STRING"),
    );
    let window = create(
        &mut session,
        &program,
        "late",
        (0, 0, 200, 100),
        (0x0000_00ff, false),
    );
    meanwhile(&mut session, || {
        program
            .change_property8(PropMode::REPLACE, window, startup, utf8, token.as_bytes())
            .unwrap();
        program.flush().unwrap();
    });
    let all = |session: &Session| session.compositor().desktop().windows().count();
    let before = all(&session);
    show(&mut session, &program, window, true);
    session.eventually(|session| all(session) > before);
    session.step();
    assert_eq!(active(&session), 1, "left where the user was");
}

#[test]
fn a_window_of_a_program_written_for_x11_is_shown_if_omorfos_started_it() {
    if started_for_x11() {
        return;
    }
    let (mut session, program) = session();
    open(&mut session, &program, "player", (200, 100), 0x00ff_0000);
    session.compositor_mut().perform(&Action::Fullscreen);
    session.step();
    let active = |session: &Session| session.compositor().desktop().active_workspace();
    // A program started here, which shows its window once told to, and
    // says which process it is.
    let directory = tempfile::tempdir().unwrap();
    let (go, process) = (directory.path().join("go"), directory.path().join("pid"));
    let tests = std::env::current_exe().unwrap();
    let name = "x11::a_window_of_a_program_written_for_x11_is_shown_if_omorfos_started_it";
    let script = format!(
        "echo $$ > '{}' && {STARTED_FOR_X11}='{}' exec '{}' --exact {name} --nocapture",
        process.display(),
        go.display(),
        tests.display()
    );
    let command = omorfos_config::Command::new("sh", ["-c".to_owned(), script]).unwrap();
    session
        .compositor_mut()
        .perform(&Action::Spawn(command.into()));
    let said = |_: &Session| std::fs::read_to_string(&process).unwrap_or_default();
    session.eventually(|session| said(session).ends_with('\n'));
    let process: u32 = said(&session).trim().parse().unwrap();
    let token = session.started_saying("$DESKTOP_STARTUP_ID");
    let (startup, utf8) = (
        atom(&mut session, &program, "_NET_STARTUP_ID"),
        atom(&mut session, &program, "UTF8_STRING"),
    );
    let pid = atom(&mut session, &program, "_NET_WM_PID");
    let next = |session: &mut Session| {
        session.compositor_mut().perform(&Action::NextWorkspace);
        session.step();
    };
    let shown = |session: &mut Session, name: &str, say: &(dyn Fn(u32) + Sync)| {
        let window = create(
            session,
            &program,
            name,
            (0, 0, 200, 100),
            (0x0000_00ff, false),
        );
        meanwhile(session, || {
            say(window);
            program.flush().unwrap();
        });
        let all = |session: &Session| session.compositor().desktop().windows().count();
        let before = all(session);
        show(session, &program, window, true);
        // The clock still, so that the token named does not age while the
        // X server is slow to say the window is shown.
        wait(session, |session| all(session) > before);
        session.step();
        active(session) == 0
    };

    // Named by the token it was started with.
    let named = |window| {
        let bytes = token.as_bytes();
        program
            .change_property8(PropMode::REPLACE, window, startup, utf8, bytes)
            .unwrap();
    };
    assert!(shown(&mut session, "named", &named));

    // Not one that says it is of a process it started: a program writes
    // what it says, and the X server knows which process it is.
    next(&mut session);
    let claimed = |window| {
        program
            .change_property32(
                PropMode::REPLACE,
                window,
                pid,
                AtomEnum::CARDINAL,
                &[process],
            )
            .unwrap();
    };
    assert!(!shown(&mut session, "claimed", &claimed));

    // Nor by a token a program made with no right to move focus, which is
    // kept only to say its window wants attention.
    let refused = refused_token(&mut session);
    let pretended = |window| {
        let bytes = refused.as_bytes();
        program
            .change_property8(PropMode::REPLACE, window, startup, utf8, bytes)
            .unwrap();
    };
    assert!(!shown(&mut session, "pretended", &pretended));

    // But the first window of the process it started, which says nothing.
    let windows = |session: &Session| session.compositor().desktop().windows().count();
    let before = windows(&session);
    std::fs::write(&go, "").unwrap();
    session.eventually(|session| windows(session) > before);
    session.step();
    assert_eq!(active(&session), 0);

    // And not one nobody asked for, though urgent before it was shown:
    // it waits unseen, wanting the user's attention.
    next(&mut session);
    let pressing = |window| hint(&program, window, true);
    assert!(!shown(&mut session, "unasked", &pressing));
    assert!(wants_attention(&session, "unasked"));

    // The program started goes with the X server, and is waited for, as a
    // build that counts what runs writes that down as it ends: one cut
    // short by the tests' end leaves what every test ran unreadable. The
    // compositor waits for its programs only while it runs.
    drop(session);
    let started = rustix::process::Pid::from_raw(process.cast_signed()).unwrap();
    let options = rustix::process::WaitOptions::empty();
    rustix::process::waitpid(Some(started), options).unwrap();
}

#[test]
fn started_again_under_a_holder_the_x_server_has_the_number_the_session_had() {
    let _alone = alone();
    let mut before = Session::new();
    before.compositor_mut().start_xwayland(None);
    let number = display(&before).unwrap();
    let number: u32 = number.trim_start_matches(':').parse().unwrap();
    before.eventually(|before| server(before).is_some());
    let old = server(&before);
    // The compositor before goes, and its X server with it, which holds
    // the number for a moment after.
    drop(before);

    let mut session = Session::new();
    let told = omorfos_ipc::hold::Told {
        display: Some(number),
        ..omorfos_ipc::hold::Told::default()
    };
    let (mut holder, _) = crate::hold::hold(&mut session, &told);
    session.compositor_mut().start_xwayland(None);
    let expected = format!(":{number}");
    assert_eq!(
        display(&session).as_deref(),
        Some(expected.as_str()),
        "at once"
    );
    // A program that connects while the old one is still going is turned
    // away, as when an X server is started again; one after finds the new.
    wait(&mut session, |session| {
        server(session).is_some_and(|new| Some(new) != old)
    });
    let program = connect(&mut session);
    open(&mut session, &program, "xapp", (100, 100), 0x00ff_0000);
    assert_eq!(display(&session).as_deref(), Some(expected.as_str()));
    // The holder knew the number already.
    assert_eq!(
        holder.said(),
        [omorfos_ipc::hold::Word::Up, omorfos_ipc::hold::Word::Shown]
    );
}

#[test]
fn the_first_compositor_under_a_holder_tells_it_the_number_its_x_server_took() {
    let _starting = shared();
    let mut session = Session::new();
    let (mut holder, _) = crate::hold::hold(&mut session, &omorfos_ipc::hold::Told::default());
    session.compositor_mut().start_xwayland(None);
    let number = display(&session).unwrap();
    let number: u32 = number.trim_start_matches(':').parse().unwrap();
    session.step();
    let said = holder.said();
    assert!(
        said.contains(&omorfos_ipc::hold::Word::Display(number)),
        "{said:?}"
    );
}

#[test]
fn the_compositors_new_version_waits_for_the_windows_of_programs_written_for_x11_to_close() {
    let (mut session, program) = session();
    let window = open(&mut session, &program, "game", (200, 100), BLUE);
    let (_holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    session.compositor_mut().perform(&Action::RestartCompositor);
    assert!(!session.compositor().stepping_down(), "the game is open");
    let _own = updated(&mut session);
    session.advance(Duration::from_secs(10));
    assert!(
        !session.compositor().stepping_down(),
        "the game would close with its X server"
    );
    let waits = |session: &Session| {
        let problems = session.compositor().problems();
        let waits = problems.iter().filter(|problem| problem.contains("X11"));
        waits.count()
    };
    assert_eq!(waits(&session), 1);
    session.advance(Duration::from_secs(10));
    assert_eq!(waits(&session), 1, "said once");
    show(&mut session, &program, window, false);
    session.advance(Duration::from_secs(10));
    assert!(!session.compositor().stepping_down(), "still connected");
    drop(program);
    session.eventually(|session| session.compositor().stepping_down());
}

#[test]
fn a_wayland_programs_x_connection_survives_a_request_to_restart_and_an_update() {
    let (mut session, program) = session();
    let (_holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    let mut client = session.connect();
    let _window = session.open_decorated(&mut client, "browser", (200, 100), BLUE);
    let reply = |session: &mut Session| {
        meanwhile(session, || {
            program.get_input_focus().unwrap().reply().unwrap()
        });
    };
    reply(&mut session);
    session.compositor_mut().perform(&Action::RestartCompositor);
    assert!(!session.compositor().stepping_down(), "X is still in use");
    reply(&mut session);
    let _own = updated(&mut session);
    session.advance(Duration::from_secs(7200));
    assert!(
        !session.compositor().stepping_down(),
        "even after the deadline"
    );
    reply(&mut session);
    drop(program);
    session.advance(Duration::from_secs(10));
    session.eventually(|session| session.compositor().stepping_down());
}

#[test]
fn a_wayland_firefox_started_by_the_compositor_has_no_x_server_to_lose() {
    // Test both policies in processes of their own. The session's choice
    // of backend is inherited and cannot be set on a single thread.
    let Ok(mode) = std::env::var("OMORFOS_TEST_BROWSER") else {
        for (key, value, mode) in [
            ("XDG_SESSION_TYPE", "wayland", "wayland"),
            ("GDK_BACKEND", "x11", "x11"),
            ("MOZ_ENABLE_WAYLAND", "0", "x11"),
            ("MOZ_DISABLE_WAYLAND", "1", "x11"),
            ("GDK_BACKEND", "wayland", "wayland"),
        ] {
            let ran = std::process::Command::new(std::env::current_exe().unwrap())
                .args([
                    "--exact",
                    "x11::a_wayland_firefox_started_by_the_compositor_has_no_x_server_to_lose",
                ])
                .env_remove("GDK_BACKEND")
                .env_remove("MOZ_ENABLE_WAYLAND")
                .env_remove("MOZ_DISABLE_WAYLAND")
                .env(key, value)
                .env("OMORFOS_TEST_BROWSER", mode)
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&ran.stdout);
            assert!(
                ran.status.success() && said.contains("1 passed"),
                "{key}={value}: {said}"
            );
        }
        return;
    };
    let mut session = Session::new();
    start(&mut session);
    let (_holder, _relays, _, _socket) = relayed(&mut session);
    let x = display(&session).unwrap();
    session.compositor_mut().set_socket_name("wayland-relayed");
    let browser = if mode == "wayland" { "" } else { x.as_str() };
    for (name, wanted) in [
        ("firefox-esr", browser),
        ("firefox", browser),
        ("editor", x.as_str()),
    ] {
        let program = session.config.path().join(name);
        let marker = program.with_extension("environment");
        runnable(
            &program,
            "#!/bin/sh\nprintf '%s %s' \"$WAYLAND_DISPLAY\" \"${DISPLAY-}\" > \"$0.new\" && mv \"$0.new\" \"$0.environment\"",
        );
        let spawn = serde_json::json!({ "spawn": [program] });
        session
            .compositor_mut()
            .perform(&serde_json::from_value(spawn).unwrap());
        let expected = format!("wayland-relayed {wanted}");
        session.eventually(|_| std::fs::metadata(&marker).is_ok_and(|meta| meta.len() > 0));
        assert_eq!(std::fs::read_to_string(marker).unwrap(), expected);
    }
}
