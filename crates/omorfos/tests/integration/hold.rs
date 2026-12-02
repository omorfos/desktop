//! The compositor under `omorfos-hold`, which holds the session while the
//! compositor is started again (ADR 60): it serves the socket it is
//! handed, says what the holder is to keep, and comes up as the last one
//! left the session.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::assert_matches;
use std::io::Read;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use omorfos_config::Action;
use omorfos_ipc::hold::{self, Heard, Told, Word};
use omorfos_ipc::relay::{self, Hand};

use omorfos::Input;

use crate::common::{Client, Event, HEIGHT, Session, WIDTH, key, runnable};
use crate::windows::RED;

/// The holder's end of the connection to a compositor it started, with
/// what has been heard on it so far.
pub(crate) struct Holder {
    connection: UnixStream,
    heard: Heard,
}

impl Holder {
    /// The words the compositor has said since last asked.
    pub(crate) fn said(&mut self) -> Vec<Word> {
        let mut bytes = [0; 256];
        let mut words = Vec::new();
        while let Ok(read) = self.connection.read(&mut bytes) {
            if read == 0 {
                break;
            }
            words.extend(self.heard.hear(&bytes[..read]));
        }
        words
    }

    /// The words the compositor has said since last asked, and how many
    /// descriptors it handed with them.
    pub(crate) fn handed(&mut self) -> (Vec<Word>, usize) {
        let mut bytes = [0; 256];
        let (mut words, mut fds) = (Vec::new(), 0);
        while let Ok((read @ 1.., handed)) = hold::read(&self.connection, &mut bytes) {
            words.extend(self.heard.hear(&bytes[..read]));
            fds += handed.len();
        }
        (words, fds)
    }
}

/// Puts `session` under a holder that tells it `told` and hands it a socket
/// in the session's own directory, as `omorfos-hold` hands one in the
/// runtime directory; returns the holder and where the socket is.
pub(crate) fn hold(session: &mut Session, told: &Told) -> (Holder, PathBuf) {
    let path = session.config.path().join("wayland-held");
    let socket = UnixListener::bind(&path).unwrap();
    let holder = hold_with(session, told, &[socket.as_fd()]);
    (holder, path)
}

/// Puts `session` under a holder that tells it `told` and hands it `fds`.
pub(crate) fn hold_with(session: &mut Session, told: &Told, fds: &[BorrowedFd<'_>]) -> Holder {
    let (holder, compositor) = UnixStream::pair().unwrap();
    hold::give(&holder, &told.written(), fds).unwrap();
    session.inner().hold(compositor).unwrap();
    holder.set_nonblocking(true).unwrap();
    Holder {
        connection: holder,
        heard: Heard::default(),
    }
}

/// What the compositor tells the programs it starts `name` is.
fn told_programs(session: &Session, name: &str) -> Option<String> {
    let environment = session.compositor().session_environment();
    let mut environment = environment.into_iter();
    let found = environment.find(|(told, _)| *told == name);
    found.map(|(_, value)| value.into_string().unwrap())
}

/// Puts at `path` a program that leaves its `mark` beside the session's
/// IPC socket each time it starts, and keeps running until it is ended.
fn stand_in(path: &Path, mark: &str) {
    let script = format!(
        "#!/bin/sh\nprintf x >> \"$(dirname \"$OMORFOS_SOCKET\")/{mark}\"\nexec sleep 30\n"
    );
    // Written by a process of its own, as one written by this one may not
    // start while another test is starting a program.
    runnable(path, &script);
}

#[test]
fn a_compositor_under_a_holder_serves_the_socket_it_is_handed_and_says_it_is_up() {
    let mut session = Session::new();
    let (mut holder, path) = hold(&mut session, &Told::default());
    session.step();
    assert_eq!(holder.said(), [Word::Up, Word::Shown]);
    assert!(!session.compositor().started_again());

    // Programs are told the socket's name, and find the session there.
    assert_eq!(
        told_programs(&session, "WAYLAND_DISPLAY").as_deref(),
        Some("wayland-held")
    );
    let mut program = session.adopt(UnixStream::connect(&path).unwrap());
    session.open(&mut program, "app", (100, 100), crate::windows::GREEN);

    // And the IPC socket is beside it, named after it.
    let ipc = session.config.path().join("omorfos-wayland-held.sock");
    assert_eq!(
        told_programs(&session, "OMORFOS_SOCKET").as_deref(),
        ipc.to_str()
    );
    let mut peer = omorfos_ipc::Client::connect(&ipc).unwrap();
    let state = session.ask(&mut peer, &omorfos_ipc::Request::State);
    assert_matches!(state, omorfos_ipc::Reply::State(_));

    // It is up once.
    session.advance(Duration::from_secs(1));
    assert_eq!(holder.said(), []);
}

#[test]
fn a_hand_without_a_socket_to_serve_is_refused() {
    let mut session = Session::new();
    let (holder, compositor) = UnixStream::pair().unwrap();
    hold::give(&holder, "\n", &[]).unwrap();
    let refused = session.inner().hold(compositor).unwrap_err();
    assert!(refused.to_string().contains("no socket"), "{refused}");

    // Nor one whose socket has no name to tell programs.
    let (holder, compositor) = UnixStream::pair().unwrap();
    let (nameless, _other) = UnixStream::pair().unwrap();
    hold::give(&holder, "\n", &[nameless.as_fd()]).unwrap();
    let refused = session.inner().hold(compositor).unwrap_err();
    assert!(refused.to_string().contains("no name"), "{refused}");

    // Nor one that never comes.
    let (holder, compositor) = UnixStream::pair().unwrap();
    drop(holder);
    assert!(session.inner().hold(compositor).is_err());
}

#[test]
fn the_holder_hears_when_the_session_is_locked_and_unlocked() {
    let mut session = Session::new();
    let (mut holder, _) = hold(&mut session, &Told::default());
    session.step();
    assert_eq!(holder.said(), [Word::Up, Word::Shown]);

    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    assert_eq!(holder.said(), [Word::Locked]);
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert_eq!(holder.said(), [Word::Unlocked]);
}

#[test]
fn the_holder_hears_which_layout_is_typed_with() {
    let config = "keyboard: { layout: 'us,de' }\n";
    let mut session = Session::with_config(&[("config.yaml", config)]);
    let (mut holder, _) = hold(&mut session, &Told::default());
    session.step();
    assert_eq!(
        holder.said(),
        [Word::Up, Word::Shown],
        "the first is not said"
    );
    session.compositor_mut().perform(&Action::NextLayout);
    session.step();
    assert_eq!(holder.said(), [Word::Layout(1)]);
}

#[test]
fn told_which_layout_was_typed_with_it_comes_up_typing_with_it() {
    let config = "keyboard: { layout: 'us,de' }\n";
    let mut session = Session::with_config(&[("config.yaml", config)]);
    let told = Told {
        layout: Some(1),
        ..Told::default()
    };
    let (mut holder, _) = hold(&mut session, &told);
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    assert_eq!(app.state.layout, 1);
    assert_eq!(holder.said(), [Word::Up, Word::Shown], "nothing new to say");
}

#[test]
fn told_a_layout_it_does_not_have_it_comes_up_typing_with_the_first() {
    // Not the second, as xkb would have it, going round them.
    let config = "keyboard: { layout: 'us,de' }\n";
    let mut session = Session::with_config(&[("config.yaml", config)]);
    let told = Told {
        layout: Some(3),
        ..Told::default()
    };
    let (mut holder, _) = hold(&mut session, &told);
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    assert_eq!(app.state.layout, 0);
    assert!(holder.said().contains(&Word::Layout(0)), "the next is told");
}

#[test]
fn told_the_session_was_locked_it_comes_up_locked_and_starts_its_locker() {
    let locker = "locker: [sh, -c, 'printf x >> \"$(dirname \"$OMORFOS_SOCKET\")/locker\"']\n";
    let mut session = Session::with_config(&[("config.yaml", locker)]);
    let told = Told {
        locked: true,
        ..Told::default()
    };
    let (mut holder, _) = hold(&mut session, &told);
    assert!(session.compositor().is_locked(), "before anything is drawn");
    assert_eq!(session.draw().at(WIDTH / 2, HEIGHT / 2), 0xff00_0000);
    let mark = session.config.path().join("locker");
    session.eventually(|_| mark.exists());
    session.step();
    // The holder knew already.
    assert_eq!(holder.said(), [Word::Up, Word::Shown]);

    // The locker it started takes the lock that nobody held, and lets it
    // go as any locker does.
    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    assert_eq!(holder.said(), []);
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    assert!(!session.compositor().is_locked());
    assert_eq!(holder.said(), [Word::Unlocked]);
}

#[test]
fn started_again_it_starts_its_own_programs_but_not_what_starts_with_the_session() {
    let autostart =
        "autostart: [[sh, -c, 'printf x >> \"$(dirname \"$OMORFOS_SOCKET\")/autostarted\"']]\n";
    let mut session = Session::with_config(&[("config.yaml", autostart)]);
    let panel = session.config.path().join("omorfos-panel");
    stand_in(&panel, "panel");
    session.compositor_mut().set_panel(&panel);
    let told = Told {
        again: true,
        ..Told::default()
    };
    let _held = hold(&mut session, &told);
    assert!(session.compositor().started_again());
    session.compositor_mut().autostart();
    let directory = session.config.path().to_owned();
    session.eventually(|_| directory.join("panel").exists());
    session.advance(Duration::from_secs(2));
    assert!(!directory.join("autostarted").exists());
}

#[test]
fn the_first_compositor_of_a_login_starts_what_starts_with_the_session() {
    let autostart =
        "autostart: [[sh, -c, 'printf x >> \"$(dirname \"$OMORFOS_SOCKET\")/autostarted\"']]\n";
    let mut session = Session::with_config(&[("config.yaml", autostart)]);
    let _held = hold(&mut session, &Told::default());
    session.compositor_mut().autostart();
    let mark = session.config.path().join("autostarted");
    session.eventually(|_| mark.exists());
}

#[test]
fn restarting_the_compositor_under_a_holder_says_so_and_ends_without_asking_programs_to() {
    let mut session = Session::new();
    let (mut holder, _) = hold(&mut session, &Told::default());
    session.step();
    assert_eq!(holder.said(), [Word::Up, Word::Shown]);
    // A program of the user's, which ending the session would ask to end,
    // and which says so if it is.
    let script = "trap 'printf x > \"$(dirname \"$OMORFOS_SOCKET\")/asked\"; exit' TERM; \
                  printf x > \"$(dirname \"$OMORFOS_SOCKET\")/running\"; sleep 30 & wait";
    let command = omorfos_config::Command::new("sh", ["-c".to_owned(), script.to_owned()]);
    session
        .compositor_mut()
        .perform(&Action::Spawn(command.unwrap().into()));
    let directory = session.config.path().to_owned();
    session.eventually(|_| directory.join("running").exists());

    session.compositor_mut().perform(&Action::RestartCompositor);
    session.step();
    assert_eq!(holder.said(), [Word::SteppingDown]);
    assert!(!session.compositor().is_running());
    assert!(session.compositor().stepping_down());
    std::thread::sleep(Duration::from_millis(500));
    assert!(!directory.join("asked").exists(), "it was asked to end");
}

#[test]
fn stepping_down_it_hands_the_holder_the_card_the_screens_show_and_not_before() {
    let mut session = Session::new();
    let (card, _other) = UnixStream::pair().unwrap();
    // With no holder, there is nobody to hand it.
    session.compositor_mut().hand_screens(card.as_fd());
    let (mut holder, _) = hold(&mut session, &Told::default());
    session.step();
    assert_eq!(holder.said(), [Word::Up, Word::Shown]);
    session.compositor_mut().hand_screens(card.as_fd());
    assert_eq!(holder.handed(), (vec![], 0), "not stepping down");

    session.compositor_mut().perform(&Action::RestartCompositor);
    session.step();
    session.compositor_mut().hand_screens(card.as_fd());
    assert_eq!(
        holder.handed(),
        (vec![Word::SteppingDown, Word::Showing], 1)
    );
}

#[test]
fn a_compositor_handed_the_card_the_screens_show_takes_it_once() {
    let mut session = Session::new();
    let path = session.config.path().join("wayland-held");
    let socket = UnixListener::bind(&path).unwrap();
    let (card, _other) = UnixStream::pair().unwrap();
    let told = Told {
        showing: true,
        ..Told::default()
    };
    let _holder = hold_with(&mut session, &told, &[socket.as_fd(), card.as_fd()]);
    assert!(session.compositor_mut().take_screens_before().is_some());
    assert!(session.compositor_mut().take_screens_before().is_none());

    // Handed one it is not told of, as by a holder newer than it would
    // be, it has none.
    let mut session = Session::new();
    let path = session.config.path().join("wayland-held");
    let socket = UnixListener::bind(&path).unwrap();
    let _holder = hold_with(
        &mut session,
        &Told::default(),
        &[socket.as_fd(), card.as_fd()],
    );
    assert!(session.compositor_mut().take_screens_before().is_none());
}

#[test]
fn a_compositor_takes_the_seat_the_holder_keeps_from_it_once() {
    use smithay::backend::session::Session as _;

    let mut session = Session::new();
    let path = session.config.path().join("wayland-held");
    let socket = UnixListener::bind(&path).unwrap();
    let (card, _other) = UnixStream::pair().unwrap();
    let (ours, link) = UnixStream::pair().unwrap();
    let told = Told {
        showing: true,
        seat: Some("seat9".to_owned()),
        ..Told::default()
    };
    let (holder, compositor) = UnixStream::pair().unwrap();
    let fds = [socket.as_fd(), card.as_fd(), link.as_fd()];
    hold::give(&holder, &told.written(), &fds).unwrap();
    let mut handed = omorfos::Handed::take(compositor).unwrap();
    let seat = handed.seat().unwrap();
    assert!(handed.seat().is_none(), "once");
    assert_eq!(seat.seat(), "seat9");
    // What the holder says on the connection handed, last, is heard.
    std::io::Write::write_all(&mut &ours, b"active\n").unwrap();
    seat.wait_until_active().unwrap();
    assert!(seat.is_active());
    session.inner().take_up(handed).unwrap();
    assert!(session.compositor_mut().take_screens_before().is_some());

    // Told of one, and handed no connection for it, it has none.
    let told = Told {
        seat: Some("seat9".to_owned()),
        ..Told::default()
    };
    let (holder, compositor) = UnixStream::pair().unwrap();
    hold::give(&holder, &told.written(), &[socket.as_fd()]).unwrap();
    let mut handed = omorfos::Handed::take(compositor).unwrap();
    assert!(handed.seat().is_none());
}

#[test]
fn restarting_the_compositor_with_nothing_to_start_it_again_is_refused() {
    let mut session = Session::new();
    session.compositor_mut().perform(&Action::RestartCompositor);
    session.settle();
    assert!(session.compositor().is_running());
    assert!(!session.compositor().stepping_down());
    let said: Vec<&str> = session.compositor().events().collect();
    assert!(
        said.iter().any(|said| said.contains("omorfos-hold")),
        "{said:?}"
    );
}

#[test]
fn a_compositor_older_than_the_one_installed_says_the_fix_is_not_in() {
    let mut session = Session::new();
    let told = Told {
        older: true,
        ..Told::default()
    };
    let _held = hold(&mut session, &told);
    let problems = session.compositor().problems().join("\n");
    assert!(
        problems.contains("new version would not start"),
        "{problems}"
    );
}

/// A session under a holder that tells it `told`, with a window opened at
/// once, as one the relay kept is shown again; and a key typed into it.
fn typed_as_it_comes_up(told: &Told) -> (Session, Holder, Client) {
    let mut session = Session::new();
    let (holder, _path) = hold(&mut session, told);
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    tap_a(&mut session);
    (session, holder, app)
}

/// Presses and lets go of A.
fn tap_a(session: &mut Session) {
    for pressed in [true, false] {
        let code = key::A;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

/// Whether `app` was told of any key, or of having the keyboard.
fn keyed(session: &mut Session, app: &mut Client) -> (bool, bool) {
    session.roundtrip(app);
    let told = app.take_events();
    let key = told.iter().any(|event| matches!(event, Event::Key { .. }));
    let entered = told.contains(&Event::KeyboardEnter);
    (key, entered)
}

#[test]
fn started_again_it_holds_the_keyboard_back_for_half_a_second() {
    // Whoever was typing as the compositor before ended, into a box that
    // asks for a password among others, goes on typing.
    let told = Told {
        again: true,
        ..Told::default()
    };
    let (mut session, _holder, mut app) = typed_as_it_comes_up(&told);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "typed into the window that came up"
    );
    session.advance(Duration::from_millis(499));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not yet");
    session.advance(Duration::from_millis(1));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    tap_a(&mut session);
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn the_first_compositor_of_a_login_holds_nothing_back() {
    let (mut session, _holder, mut app) = typed_as_it_comes_up(&Told::default());
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn started_again_a_late_turn_does_not_end_the_hold_on_keys_typed_before_it() {
    let told = Told {
        again: true,
        ..Told::default()
    };
    // The first turn is taken, and a window kept comes back.
    let (mut session, _holder, mut app) = typed_as_it_comes_up(&told);
    assert_eq!(keyed(&mut session, &mut app), (false, false), "held back");
    // The next turn comes 700 ms later, as a compositor coming up is busy;
    // whoever was typing went on meanwhile.
    session.now += Duration::from_millis(700);
    tap_a(&mut session);
    tap_a(&mut session);
    session.step();
    // And goes on.
    tap_a(&mut session);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(
        !key && !entered,
        "typed until the turn before, and the next key reached the window: \
         key={key} entered={entered}"
    );
}

#[test]
fn started_again_under_a_relay_it_holds_the_keyboard_back_from_when_the_session_is_shown() {
    let mut session = Session::new();
    let path = session.config.path().join("wayland-relayed");
    let socket = UnixListener::bind(&path).unwrap();
    let (relays, compositor) = relay::pair().unwrap();
    let told = Told {
        again: true,
        relayed: true,
        ..Told::default()
    };
    let mut holder = hold_with(&mut session, &told, &[compositor.as_fd(), socket.as_fd()]);
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    // What the relay kept takes 800 ms to be made again, and nothing of
    // the session is shown meanwhile.
    session.advance(Duration::from_millis(800));
    assert!(!holder.said().contains(&Word::Shown), "not shown yet");
    relay::send(relays.as_fd(), &Hand::Ready, &[]).unwrap();
    session.step();
    assert!(holder.said().contains(&Word::Shown));
    tap_a(&mut session);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "typed into a window as it is first seen"
    );
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
}

#[test]
fn started_again_under_a_relay_a_late_turn_in_which_it_is_first_shown_does_not_end_the_hold() {
    let mut session = Session::new();
    let path = session.config.path().join("wayland-relayed");
    let socket = UnixListener::bind(&path).unwrap();
    let (relays, compositor) = relay::pair().unwrap();
    let told = Told {
        again: true,
        relayed: true,
        ..Told::default()
    };
    let mut holder = hold_with(&mut session, &told, &[compositor.as_fd(), socket.as_fd()]);
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    // The compositor is busy for 800 ms, as one coming up is, and takes no
    // turn; the relay says it is ready meanwhile. Then one turn.
    session.now += Duration::from_millis(800);
    relay::send(relays.as_fd(), &Hand::Ready, &[]).unwrap();
    session.step();
    assert!(holder.said().contains(&Word::Shown));
    tap_a(&mut session);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(
        !key && !entered,
        "typed into a window in the turn the session was first shown: \
         key={key} entered={entered}"
    );
}

#[test]
fn started_again_locked_a_finger_that_unlocks_mid_password_holds_the_keys() {
    let told = Told {
        again: true,
        locked: true,
        ..Told::default()
    };
    // No locker is started for it: the test's own takes the lock, which
    // one started would race it for.
    let mut session = Session::with_config(&[("config.yaml", "locker: null\n")]);
    let (_holder, _path) = hold(&mut session, &told);
    assert!(session.compositor().is_locked());
    let mut app = session.connect_plain();
    session.step();
    // The locker takes the lock nobody held.
    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    session.open(&mut app, "app", (200, 100), RED);
    session.advance(Duration::from_secs(2));
    tap_a(&mut session);
    session.step();
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    tap_a(&mut session);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(
        !key && !entered,
        "TYPED: handed back at once after a restart"
    );
    session.advance(Duration::from_millis(500));
    assert!(
        keyed(&mut session, &mut app).1,
        "handed back half a second on"
    );
}
