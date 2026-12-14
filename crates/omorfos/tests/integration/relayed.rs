//! The compositor behind the relay (ADR 61): it serves the programs the
//! relay hands it, knows each by the process the relay says it is, and
//! steps down when the relay goes.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::cell::RefCell;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::rc::Rc;
use std::time::Duration;

use omorfos::{Input, Roles};
use omorfos_config::Action;
use omorfos_ipc::hold::{Told, Word};
use omorfos_ipc::relay::{self, Hand, Program, Started};
use wayland_protocols::ext::image_copy_capture::v1::client::ext_image_copy_capture_frame_v1::FailureReason;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use wayland_protocols::wp::text_input::zv3::client::zwp_text_input_v3::ZwpTextInputV3;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use crate::capture::{ask, develop, snap_sized};
use crate::common::{Client, Event, HEIGHT, LayerShape, Session, TEXT, WIDTH, key, read_text};
use crate::cursors::{color_at, pointer_at, theme};
use crate::gpu::drawable;
use crate::hold::{Holder, hold_with};
use crate::holding::{nudge, pointed};
use crate::taskbar::{entry, listing};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED};

/// Puts `session` under a holder that has it served by a relay with nothing
/// kept for it, which says so; returns the holder, the relay's end of its
/// connection to the compositor, where the socket is, and the socket.
pub(crate) fn relayed(session: &mut Session) -> (Holder, OwnedFd, PathBuf, UnixListener) {
    let relayed = unready(session);
    relay::send(relayed.1.as_fd(), &Hand::Ready, &[]).unwrap();
    session.step();
    relayed
}

/// Puts `session` under a holder as [`relayed`] does, with a relay that has
/// not yet said that what it kept is ready.
pub(crate) fn unready(session: &mut Session) -> (Holder, OwnedFd, PathBuf, UnixListener) {
    let path = session.config.path().join("wayland-relayed");
    let socket = UnixListener::bind(&path).unwrap();
    let (relays, compositor) = relay::pair().unwrap();
    let told = Told {
        relayed: true,
        ..Told::default()
    };
    let holder = hold_with(session, &told, &[compositor.as_fd(), socket.as_fd()]);
    // The socket is the relay's to serve, and kept open as it would be.
    (holder, relays, path, socket)
}

/// Hands the compositor, as the relay would, a program it says is
/// `process`; returns the program's end.
fn hand(session: &mut Session, relays: &OwnedFd, process: u32) -> Client {
    let (program, theirs) = UnixStream::pair().unwrap();
    let who = Hand::Program(Program {
        pid: process,
        uid: 0,
        gid: 0,
        number: None,
    });
    relay::send(relays.as_fd(), &who, &[theirs.as_fd()]).unwrap();
    session.step();
    session.adopt(program)
}

/// A program of a name its own, running until it is dropped.
struct Sleeper(Child);

impl Drop for Sleeper {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

#[test]
fn a_program_the_relay_hands_over_is_served() {
    let mut session = Session::new();
    let (_holder, relays, _, _socket) = relayed(&mut session);
    let mut client = hand(&mut session, &relays, std::process::id());
    session.open(&mut client, "app", (200, 100), RED);
    assert_eq!(session.draw().at(10, 10), RED);
}

#[test]
fn a_program_is_known_by_the_process_the_relay_says_it_is() {
    let mut session = Session::new();
    let (_holder, relays, _, _socket) = relayed(&mut session);
    let sleeper = Sleeper(Command::new("sleep").arg("30").spawn().unwrap());
    // Started, a process is named for its program only a moment later: the
    // kernel lets the one that started it go on before it renames it.
    let comm = format!("/proc/{}/comm", sleeper.0.id());
    session.eventually(|_| std::fs::read_to_string(&comm).unwrap_or_default() == "sleep\n");
    let mut client = hand(&mut session, &relays, sleeper.0.id());

    // Refused, the program is named for the user by its process, which is
    // the one the relay said and not the relay's, nor this one's.
    let strip = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 20),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    let _held = client.layer(&strip);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::LayerClosed));
    let said: Vec<&str> = session.compositor().events().collect();
    assert!(
        said.iter().any(|said| said.starts_with("`sleep` asked")),
        "{said:?}"
    );
}

#[test]
fn a_program_that_renames_itself_as_it_asks_again_is_told_of_once() {
    let mut session = Session::new();
    let (_holder, relays, _, _socket) = relayed(&mut session);
    // A shell that calls itself what it reads, each time it reads a line.
    let mut renaming = Command::new("bash")
        .args([
            "-c",
            "while read -r name; do printf %s \"$name\" > /proc/self/comm; done",
        ])
        .stdin(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let mut names = renaming.stdin.take().unwrap();
    let renaming = Sleeper(renaming);
    let comm = format!("/proc/{}/comm", renaming.0.id());
    let mut client = hand(&mut session, &relays, renaming.0.id());
    let strip = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 20),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    let mut held = Vec::new();
    for name in ["first", "second", "third"] {
        writeln!(names, "{name}").unwrap();
        session.eventually(|_| {
            std::fs::read_to_string(&comm)
                .unwrap_or_default()
                .trim_end()
                == name
        });
        held.push(client.layer(&strip));
        session.roundtrip(&mut client);
        session.roundtrip(&mut client);
    }
    let said: Vec<&str> = session.compositor().events().collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(said[0].starts_with("`first` asked"), "{said:?}");
}

#[test]
fn what_the_relay_hands_that_is_not_a_program_and_its_connection_is_passed_over() {
    let mut session = Session::new();
    let (_holder, relays, _, _socket) = relayed(&mut session);
    let (_ours, theirs) = UnixStream::pair().unwrap();
    relay::send(relays.as_fd(), &Hand::Socket, &[theirs.as_fd()]).unwrap();
    let alone = Hand::Program(Program {
        pid: 1,
        uid: 0,
        gid: 0,
        number: None,
    });
    relay::send(relays.as_fd(), &alone, &[]).unwrap();
    session.step();

    let mut client = hand(&mut session, &relays, std::process::id());
    session.open(&mut client, "app", (200, 100), RED);
    assert_eq!(session.draw().at(10, 10), RED);
}

#[test]
fn the_compositor_does_not_serve_the_socket_the_relay_serves() {
    let mut session = Session::new();
    let (_holder, _relays, path, _socket) = relayed(&mut session);
    let mut stray = UnixStream::connect(&path).unwrap();
    // wl_display.sync, which a compositor serving the socket would answer.
    let mut sync = 1_u32.to_ne_bytes().to_vec();
    sync.extend((12_u32 << 16).to_ne_bytes());
    sync.extend(2_u32.to_ne_bytes());
    stray.write_all(&sync).unwrap();
    session.step();
    session.step();
    stray.set_nonblocking(true).unwrap();
    let mut answer = [0; 64];
    assert!(stray.read(&mut answer).is_err(), "nothing is said to it");
}

#[test]
fn when_the_relay_goes_the_compositor_steps_down_to_be_started_anew() {
    let mut session = Session::new();
    let (mut holder, relays, _, _socket) = relayed(&mut session);
    session.step();
    holder.said();
    drop(relays);
    // Heard once its connection closes, which a program another test is
    // starting may hold open for a moment.
    session.eventually(|session| session.compositor().stepping_down());
    session.step();
    assert!(holder.said().contains(&Word::SteppingDown));
}

#[test]
fn relayed_with_no_socket_beside_it_is_not_held() {
    let mut session = Session::new();
    let (_relays, compositor) = relay::pair().unwrap();
    let (holder, theirs) = UnixStream::pair().unwrap();
    let told = Told {
        relayed: true,
        ..Told::default()
    };
    omorfos_ipc::hold::give(&holder, &told.written(), &[compositor.as_fd()]).unwrap();
    assert!(session.inner().hold(theirs).is_err());
}

/// A relay, as the tests step it, and the holder's end of its connection.
pub(crate) struct Relayed {
    pub(crate) relay: Rc<RefCell<omorfos_relay::Relay>>,
    /// What the relay has said, of programs let go.
    pub(crate) said: Rc<RefCell<Vec<u8>>>,
    holder: OwnedFd,
    socket: UnixListener,
    pub(crate) path: PathBuf,
    _directory: tempfile::TempDir,
}

impl Relayed {
    /// A relay handed a socket of its own.
    pub(crate) fn new() -> Self {
        let directory = tempfile::TempDir::new().unwrap();
        let path = directory.path().join("wayland-kept");
        let socket = UnixListener::bind(&path).unwrap();
        let (holder, relays) = relay::pair().unwrap();
        relay::send(holder.as_fd(), &Hand::Socket, &[socket.as_fd()]).unwrap();
        Self {
            relay: Rc::new(RefCell::new(omorfos_relay::Relay::new(relays))),
            said: Rc::default(),
            holder,
            socket,
            path,
            _directory: directory,
        }
    }

    /// Starts a compositor joined to the relay, which steps it with itself.
    fn compositor(&self) -> (Session, Holder) {
        self.compositor_with(|_| ())
    }

    /// Starts a compositor as [`Relayed::compositor`] does, with `prepared`
    /// done to it before it is joined.
    pub(crate) fn compositor_with(&self, prepared: impl FnOnce(&mut Session)) -> (Session, Holder) {
        let (session, holder, _) = self.compositor_and_end(prepared);
        (session, holder)
    }

    /// Starts a compositor as [`Relayed::compositor_with`] does, its
    /// holder having `told` it what it tells it, as the number of the
    /// session's X server.
    pub(crate) fn compositor_told_with(
        &self,
        told: Told,
        prepared: impl FnOnce(&mut Session),
    ) -> (Session, Holder) {
        let (session, holder, _) = self.compositor_told(told, prepared);
        (session, holder)
    }

    /// Starts a compositor as [`Relayed::compositor_with`] does, and keeps
    /// a copy of its end of its connection to the relay, for a test to hand
    /// the relay what the compositor would. It is to be dropped before the
    /// compositor ends, for the relay to see it go.
    fn compositor_and_end(
        &self,
        prepared: impl FnOnce(&mut Session),
    ) -> (Session, Holder, OwnedFd) {
        self.compositor_told(Told::default(), prepared)
    }

    /// Starts a compositor as [`Relayed::compositor_and_end`] does, the
    /// holder having been `told` what it tells it, beside that it is relayed.
    fn compositor_told(
        &self,
        told: Told,
        prepared: impl FnOnce(&mut Session),
    ) -> (Session, Holder, OwnedFd) {
        let mut session = Session::new();
        prepared(&mut session);
        let (relays, compositor) = relay::pair().unwrap();
        let told = Told {
            relayed: true,
            ..told
        };
        let holder = hold_with(
            &mut session,
            &told,
            &[compositor.as_fd(), self.socket.as_fd()],
        );
        relay::send(self.holder.as_fd(), &Hand::Compositor, &[relays.as_fd()]).unwrap();
        session.stepped.push(self.stepping());
        (session, holder, compositor)
    }

    /// What steps the relay once, without waiting.
    fn stepping(&self) -> Box<dyn FnMut()> {
        let (relay, said) = (Rc::clone(&self.relay), Rc::clone(&self.said));
        Box::new(move || {
            relay
                .borrow_mut()
                .step(Some(Duration::ZERO), &mut *said.borrow_mut());
        })
    }

    /// Steps the relay alone, as it is with no compositor.
    pub(crate) fn step(&self) {
        self.relay
            .borrow_mut()
            .step(Some(Duration::ZERO), &mut *self.said.borrow_mut());
    }

    /// Steps the relay alone until `client` has been told what `wanted`
    /// looks for, and returns all it was told. The relay sees the
    /// compositor go only once every copy of its end has closed, which a
    /// test starting a program meanwhile holds for a moment.
    #[track_caller]
    fn told(&self, client: &mut Client, wanted: impl Fn(&[Event]) -> bool) -> Vec<Event> {
        let mut told = Vec::new();
        for _ in 0..5000 {
            self.step();
            client.receive().unwrap();
            told.extend(client.take_events());
            if wanted(&told) {
                return told;
            }
            std::thread::sleep(Duration::from_millis(1));
        }
        unreachable!("never told: {told:?}");
    }

    /// Checks that the one program connected was kept, and if not, says
    /// what the relay said of it.
    fn kept(&self) {
        let said = String::from_utf8_lossy(&self.said.borrow()).into_owned();
        assert_eq!(
            self.relay.borrow().programs(),
            1,
            "the program kept: {said}"
        );
    }
}

#[test]
fn a_window_kept_by_the_relay_is_shown_by_the_next_compositor_as_it_was() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut client, "app", (200, 100), RED);
    assert_eq!(first.draw().at(10, 10), RED);

    client.take_events();

    // The compositor ends, and another is started in its place.
    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);

    // The program goes on as it did, none the wiser: the keyboard and the
    // pointer, back where they were, are not said to have left.
    second.roundtrip(&mut client);
    let told = client.take_events();
    let focus = |event: &Event| {
        matches!(
            event,
            Event::KeyboardLeave
                | Event::KeyboardEnter
                | Event::PointerLeave
                | Event::PointerEnter { .. }
        )
    };
    assert!(!told.iter().any(focus), "{told:?}");
    client.fill(&window.surface, (200, 100), GREEN);
    second.roundtrip(&mut client);
    second.roundtrip(&mut client);
    assert_eq!(second.draw().at(10, 10), GREEN);
}

#[test]
fn the_pointers_shape_is_named_under_the_enter_the_program_knows() {
    let relayed = Relayed::new();
    // The pointer over where the window is, in each compositor.
    let hovering = |session: &mut Session| {
        theme(session);
        let over = Input::Motion { x: 50.0, y: 50.0 };
        session.compositor_mut().input(over, 0);
    };
    let (mut first, first_holder) = relayed.compositor_with(hovering);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    first.roundtrip(&mut client);
    client.take_events();
    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor_with(hovering);
    second.eventually(|session| session.draw().at(100, 80) == RED);
    second.roundtrip(&mut client);
    let pointer = |event: &Event| matches!(event, Event::PointerLeave | Event::PointerEnter { .. });
    let told = client.take_events();
    assert!(
        !told.iter().any(pointer),
        "it keeps the enter it knows: {told:?}"
    );

    client.set_cursor_shape(Shape::Text);
    second.roundtrip(&mut client);
    assert_eq!(color_at(&mut second, 50, 50), BLUE);
}

/// A program with a window, kept through the end of `first`, and the
/// compositor joined after it, prepared by `next`, showing the window again.
fn restarted(
    relayed: &Relayed,
    first: impl FnOnce(&mut Session),
    next: impl FnOnce(&mut Session),
) -> (Session, Holder, Client) {
    let (mut session, holder) = relayed.compositor_with(first);
    let mut client = session.adopt(UnixStream::connect(&relayed.path).unwrap());
    session.open(&mut client, "app", (200, 100), RED);
    drop((session, holder));
    relayed.step();
    relayed.step();
    let (mut session, holder) = relayed.compositor_with(next);
    session.eventually(|session| session.draw().at(10, 10) == RED);
    session.roundtrip(&mut client);
    (session, holder, client)
}

#[test]
fn what_buffers_a_program_may_make_is_told_once_through_a_restart() {
    let relayed = Relayed::new();
    let offering = |session: &mut Session| {
        let compositor = session.compositor_mut();
        compositor.offer_gpu_buffers(0, drawable()).unwrap();
    };
    let (mut first, holder) = relayed.compositor_with(offering);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let _feedback = client.gpu_feedback();
    first.open(&mut client, "app", (200, 100), RED);
    let told = |events: Vec<Event>| events.iter().filter(|e| **e == Event::FedBack).count();
    assert_eq!(told(client.take_events()), 1);

    drop((first, holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor_with(offering);
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    relayed.kept();
    // GTK 4.18 lets go of what it should not as it is told again, and ends.
    assert_eq!(told(client.take_events()), 0, "told again");
}

#[test]
fn a_screen_new_to_the_program_is_offered_by_a_name_it_can_bind() {
    let relayed = Relayed::new();
    let (mut session, _holder, mut client) = restarted(
        &relayed,
        |_| (),
        |session| {
            session.add_output((640, 480));
        },
    );
    session.roundtrip(&mut client);
    assert_eq!(
        client.state.screens.len(),
        2,
        "told of the new one, and bound it"
    );

    // Live again, one plugged in and taken out is as the program knows it.
    let plugged = session.add_output((320, 200));
    session.roundtrip(&mut client);
    // Bound as it was offered, the binding is sent the next time.
    session.roundtrip(&mut client);
    assert_eq!(client.state.screens.len(), 3);
    session.compositor_mut().remove_output(&plugged);
    session.roundtrip(&mut client);
    assert!(!client.state.outputs_left.is_empty(), "told it is gone");
}

#[test]
fn a_program_bound_to_a_screen_the_next_compositor_does_not_have_is_kept_and_told_it_is_gone() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor_with(|session| {
        session.add_output((640, 480));
    });
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.roundtrip(&mut client);
    assert_eq!(client.state.screens.len(), 2);
    drop((first, holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|second| {
        second.roundtrip(&mut client);
        !client.state.outputs_left.is_empty()
    });
    relayed.kept();
    second.open(&mut client, "app", (200, 100), RED);
    assert_eq!(second.draw().at(10, 10), RED);
}

#[test]
fn a_program_that_never_let_go_of_a_screen_pulled_out_is_kept_by_the_next_compositor() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    let pulled = first.add_output((640, 480));
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    assert_eq!(client.state.screens.len(), 2);
    // It is told, and does not say it is done with the screen, as one
    // that bound it below the version it can be let go of at cannot.
    first.compositor_mut().remove_output(&pulled);
    first.roundtrip(&mut client);
    assert!(!client.state.outputs_left.is_empty(), "told it is gone");
    drop((first, holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    relayed.kept();
}

#[test]
fn what_the_compositor_before_offered_goes_nowhere_and_the_next_ones_offers_are_the_programs() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    client.copy("before");
    first.roundtrip(&mut client);
    first.roundtrip(&mut client);
    let stale = client.state.selection.clone().unwrap();
    drop((first, holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);

    // Asked of an offer of the compositor before, nothing comes; and it is
    // destroyed as the program likes.
    let (nothing, writer) = std::io::pipe().unwrap();
    stale.receive("text/plain;charset=utf-8".to_owned(), writer.as_fd());
    drop(writer);
    stale.destroy();
    second.roundtrip(&mut client);
    let said = read_text(nothing);
    assert_eq!(said, "");

    // What is copied now is offered, and pasted, as before.
    client.copy("after");
    second.roundtrip(&mut client);
    second.roundtrip(&mut client);
    let pasted = client.paste().unwrap();
    second.roundtrip(&mut client);
    second.roundtrip(&mut client);
    let text = read_text(pasted);
    assert_eq!(text, "after");
}

#[test]
fn a_decorated_window_drawn_through_a_viewport_is_shown_again_as_it_was() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open_decorated(&mut client, "app", (200, 100), RED);
    client.watch_scale(&window.surface);
    client.fill_plain(&window.surface, (200, 100), GREEN);
    first.roundtrip(&mut client);
    first.roundtrip(&mut client);
    let (titlebar, inside) = ((20, 5), (20, 60));
    let before = first.draw();
    let framed = before.at(titlebar.0, titlebar.1);
    assert_eq!(before.at(inside.0, inside.1), GREEN);
    assert_ne!(framed, GREEN, "a titlebar");
    assert!(client.state.told.scale.is_some(), "told its scale");
    client.take_events();
    client.state.told.scale = None;

    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(inside.0, inside.1) == GREEN);
    assert_eq!(
        second.draw().at(titlebar.0, titlebar.1),
        framed,
        "framed as before"
    );
    second.roundtrip(&mut client);
    // Neither is told again what has not changed.
    let told = client.take_events();
    let decoration = told
        .iter()
        .any(|event| matches!(event, Event::Decoration { .. }));
    assert!(!decoration, "{told:?}");
    assert_eq!(client.state.told.scale, None);
}

#[test]
fn a_window_drawn_in_parts_is_shown_again_with_each_where_and_over_what_it_was() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut client, "app", (200, 100), RED);
    // A part drawn on its own, one drawn with it, shown only once it is
    // committed, and one drawn with the window and put under the first.
    let over = client.subsurface(&window.surface, (10, 10), (40, 40), GREEN);
    let inner = client.surface();
    client.part_of(&inner, &over).set_position(5, 5);
    client.fill(&inner, (10, 10), BLUE);
    over.commit();
    let under = client.surface();
    let below = client.part_of(&under, &window.surface);
    below.set_position(30, 30);
    below.place_below(&over);
    client.fill(&under, (40, 40), BLUE);
    window.surface.commit();
    first.roundtrip(&mut client);
    let parts = [
        (12, 12, GREEN),
        (18, 18, BLUE),
        (35, 35, GREEN),
        (60, 45, BLUE),
    ];
    let shown = |session: &mut Session| {
        let drawn = session.draw();
        parts.iter().all(|(x, y, color)| drawn.at(*x, *y) == *color) && drawn.at(150, 50) == RED
    };
    assert!(shown(&mut first), "drawn in parts");
    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(shown);
}

#[test]
fn a_program_that_named_the_pointers_shape_names_it_again_once_the_pointer_is_back() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor_with(theme);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    assert_eq!(pointer_at(&mut first, 50, 50), GREEN, "the ordinary one");
    first.roundtrip(&mut client);
    client.set_cursor_shape(Shape::Text);
    first.roundtrip(&mut client);
    assert_eq!(color_at(&mut first, 50, 50), BLUE);
    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();

    // Told the pointer has come back, it says again what it is to look
    // like, as it would to any compositor.
    let (mut second, _holder) = relayed.compositor_with(theme);
    second.eventually(|session| session.draw().at(150, 90) == RED);
    pointer_at(&mut second, 50, 50);
    second.roundtrip(&mut client);
    let told = client.take_events();
    let back = |event: &Event| matches!(event, Event::PointerEnter { .. });
    assert!(told.iter().any(back), "{told:?}");
    client.set_cursor_shape(Shape::Text);
    second.roundtrip(&mut client);
    assert_eq!(color_at(&mut second, 50, 50), BLUE);
}

#[test]
fn a_program_watching_how_large_a_screen_is_is_not_told_again_what_has_not_changed() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    client.watch_screen_size();
    first.roundtrip(&mut client);
    let sized = |event: &Event| matches!(event, Event::ScreenSize(..));
    assert!(client.take_events().iter().any(sized), "told its size");
    first.open(&mut client, "app", (200, 100), RED);
    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    let told = client.take_events();
    assert!(!told.iter().any(sized), "{told:?}");
}

#[test]
fn a_field_is_told_what_is_typed_into_it_by_its_own_count_of_what_it_said() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    // A field is entered only while there is an input method to type in it.
    let mut typist = first.connect_as(Roles::INPUT);
    let _method = typist.input_method();
    first.roundtrip(&mut typist);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let field = client.text_input();
    first.open(&mut client, "app", (200, 100), RED);
    assert!(client.take_events().contains(&Event::TextEnter));
    // Enabled, then moved: two commits.
    field.enable();
    field.set_cursor_rectangle(10, 10, 2, 16);
    field.commit();
    field.set_cursor_rectangle(20, 10, 2, 16);
    field.commit();
    first.roundtrip(&mut client);
    drop((first, holder, typist));
    relayed.step();
    relayed.step();
    relayed.kept();

    let (mut second, _holder) = relayed.compositor();
    let mut typist = second.connect_as(Roles::INPUT);
    let method = typist.input_method();
    second.roundtrip(&mut typist);
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    let told = client.take_events();
    let left = told.iter().position(|event| *event == Event::TextLeave);
    let entered = told.iter().position(|event| *event == Event::TextEnter);
    assert!(
        left.zip(entered)
            .is_some_and(|(left, entered)| left < entered),
        "{told:?}"
    );
    // Back in the field, the program enables it again, as on any enter.
    field.enable();
    field.set_cursor_rectangle(20, 10, 2, 16);
    field.commit();
    second.roundtrip(&mut client);
    second.roundtrip(&mut typist);
    typist.type_text(&method, "日本");
    second.roundtrip(&mut typist);
    second.roundtrip(&mut client);
    let typed = client.take_events();
    assert!(
        typed.contains(&Event::TextCommitted("日本".to_owned())),
        "{typed:?}"
    );
    assert!(
        typed.contains(&Event::TextDone(3)),
        "three commits: {typed:?}"
    );
}

#[test]
fn a_window_that_said_where_its_edges_are_is_shown_again_by_them() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    // The window proper is the middle of a larger surface, as it is for an
    // application that draws a shadow around itself, as `foot` does.
    let window = client.toplevel("app", "app");
    first.roundtrip(&mut client);
    window.xdg_surface.set_window_geometry(30, 20, 200, 100);
    client.fill(&window.surface, (260, 160), RED);
    first.roundtrip(&mut client);
    first.roundtrip(&mut client);
    let placed = |session: &mut Session| {
        let drawn = session.draw();
        drawn.at(229, 139) == RED && drawn.at(231, 141) == BACKGROUND
    };
    assert!(placed(&mut first), "its shadow off the screen");
    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(placed);
    second.roundtrip(&mut client);
    relayed.kept();
}

#[test]
fn a_window_that_asked_for_what_is_behind_it_blurred_has_it_so_by_the_next_compositor() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    first.blurring();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let _red = first.open(&mut client, "red", (200, 400), RED);
    // Cascaded to 32 across and down, and asking from 172 to 272 across,
    // over the red window's edge.
    let clear = first.open(&mut client, "clear", (300, 200), 0);
    let _effect = client.blur_behind(&clear.surface, &[(140, 0, 100, 100)]);
    clear.surface.commit();
    first.roundtrip(&mut client);
    first.settle();
    let blurred = |session: &mut Session| (session.draw().at(204, 80) >> 16) & 0xff > 0x40;
    assert!(blurred(&mut first), "blurred past the red window's edge");
    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.blurring();
    second.eventually(blurred);
    second.roundtrip(&mut client);
    relayed.kept();
}

#[test]
fn a_window_that_asked_through_kdes_protocol_for_a_region_blurred_has_it_by_the_next_compositor() {
    let relayed = Relayed::new();
    let (mut first, holder) = relayed.compositor();
    first.blurring();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let _red = first.open(&mut client, "red", (200, 400), RED);
    // As above, and only by its top: blurred at 80 down and not at 200.
    let clear = first.open(&mut client, "clear", (300, 200), 0);
    let _blur = client.kde_blur(&clear.surface, Some(&[(140, 0, 100, 100)]));
    clear.surface.commit();
    first.roundtrip(&mut client);
    first.settle();
    let red = |session: &mut Session, y| (session.draw().at(204, y) >> 16) & 0xff > 0x40;
    let blurred = |session: &mut Session| red(session, 80) && !red(session, 200);
    assert!(blurred(&mut first), "blurred past the red window's edge");
    drop((first, holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.blurring();
    second.eventually(blurred);
    second.roundtrip(&mut client);
    relayed.kept();
}

#[test]
fn a_program_with_a_menu_open_is_kept_and_told_the_menu_is_done() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut client, "app", (200, 100), RED);
    let (surface, popup, _positioner) = client.popup(&window, (10, 20), (50, 30));
    first.roundtrip(&mut client);
    client.fill(&surface, (50, 30), GREEN);
    first.roundtrip(&mut client);
    client.take_events();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    assert!(
        client.take_events().contains(&Event::PopupDone),
        "the menu is over, as the compositor before closed it"
    );

    // Put away and shown again in the same surface, as a toolkit does, it
    // is a menu of the next compositor's.
    surface.attach(None, 0, 0);
    surface.commit();
    popup.destroy();
    let (_popup, _positioner) = client.popup_on(&surface, &window, (10, 20), (50, 30));
    second.roundtrip(&mut client);
    assert!(
        client
            .take_events()
            .iter()
            .any(|event| matches!(event, Event::PopupConfigure { .. })),
        "configured as a menu"
    );
    client.fill(&surface, (50, 30), BLUE);
    second.roundtrip(&mut client);
    assert_eq!(client.error(), None);
    second.eventually(|session| session.draw().at(15, 25) == BLUE);
}

#[test]
fn a_program_told_of_a_swipe_under_way_is_kept_and_told_it_was_cancelled() {
    use omorfos::{Gesture, Input};
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    let _gestures = client.gestures();
    first
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    first.roundtrip(&mut client);
    // Of five fingers, as three and four are the desktop's.
    let begun = Gesture::SwipeBegin { fingers: 5 };
    first.compositor_mut().input(Input::Gesture(begun), 0);
    first.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Gesture(begun)));

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    let told = client.take_events();
    assert!(
        told.contains(&Event::Gesture(Gesture::SwipeEnd { cancelled: true })),
        "{told:?}"
    );

    // Gestures go on being told.
    second
        .compositor_mut()
        .input(Input::Motion { x: 60.0, y: 50.0 }, 0);
    let pinch = Gesture::PinchBegin { fingers: 2 };
    second.compositor_mut().input(Input::Gesture(pinch), 0);
    second.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Gesture(pinch)));
}

/// Puts the pointer over where a window opens first.
fn hovering(session: &mut Session) {
    let over = Input::Motion { x: 50.0, y: 50.0 };
    session.compositor_mut().input(over, 0);
}

#[test]
fn a_program_holding_the_pointer_holds_it_again_once_the_next_compositor_is_up() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor_with(hovering);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let game = first.open(&mut client, "game", (200, 100), RED);
    let _relative = client.relative_pointer();
    let all = client.region((0, 0, 200, 100));
    let _lock = client.lock_pointer(&game.surface, Some(&all));
    all.destroy();
    first.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::PointerLocked));

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor_with(hovering);
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    let told = client.take_events();
    let held = |event: &Event| matches!(event, Event::PointerLocked | Event::PointerUnlocked);
    let held: Vec<&Event> = told.iter().filter(|event| held(event)).collect();
    assert_eq!(
        held,
        [&Event::PointerUnlocked, &Event::PointerLocked],
        "let go of as the compositor went, and held again: {told:?}"
    );

    // Held, the pointer stays, and how far it moved is told.
    let told = nudge(&mut second, &mut client, 10.0, 10.0);
    let moved = |event: &Event| {
        matches!(
            event,
            Event::RelativeMotion {
                by: (10.0, 10.0),
                ..
            }
        )
    };
    assert!(told.iter().any(moved), "{told:?}");
    assert_eq!(pointed(&told), None);
    assert_eq!(client.error(), None);
}

#[test]
fn a_program_that_held_the_pointer_once_is_not_held_again_and_may_ask_anew() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor_with(hovering);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let game = first.open(&mut client, "game", (200, 100), RED);
    let lock = client.lock_pointer_once(&game.surface);
    first.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::PointerLocked));

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor_with(hovering);
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    let told = client.take_events();
    assert!(told.contains(&Event::PointerUnlocked), "{told:?}");
    assert!(!told.contains(&Event::PointerLocked), "{told:?}");
    let told = nudge(&mut second, &mut client, 10.0, 10.0);
    assert_eq!(pointed(&told), Some((60.0, 60.0)), "the user has it");

    // Over, it is let go of, and the program asks again.
    lock.destroy();
    let _again = client.lock_pointer_once(&game.surface);
    second.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::PointerLocked));
    assert_eq!(client.error(), None);
}

#[test]
fn a_program_told_the_user_is_away_is_told_they_are_back_and_away_again_by_the_next() {
    use crate::idle::{AWAY, SOON, idles_within};
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    first.roundtrip(&mut client);
    client.watch_idle(AWAY);
    assert!(idles_within(&mut first, &mut client, SOON));

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    // The next compositor counts from when it started, so the program is
    // not left thinking the user away while they may be back.
    let told = client.take_events();
    let back = told.iter().position(|event| *event == Event::Back);
    assert!(back.is_some(), "{told:?}");
    let after = &told[back.unwrap()..];
    // Said already, on a machine slow to draw.
    let again = after.contains(&Event::Idle) || idles_within(&mut second, &mut client, SOON);
    assert!(again, "away again");
    assert_eq!(client.error(), None);
}

#[test]
fn a_program_typing_with_a_keyboard_of_its_own_types_with_it_through_the_next() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    // A program with the role to type, as the compositor starts it.
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::INPUT.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut typist = first.adopt(ours);
    let keyboard = typist.virtual_keyboard();
    let mut app = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut app, "app", (200, 100), RED);
    first.roundtrip(&mut typist);
    assert_eq!(typist.error(), None);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    assert_eq!(relayed.relay.borrow().programs(), 2, "both kept");
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut app);
    app.take_events();

    // Its keymap is the next compositor's too.
    let a = key::A.raw() - 8;
    keyboard.key(0, a, 1);
    keyboard.key(0, a, 0);
    second.roundtrip(&mut typist);
    second.roundtrip(&mut app);
    assert_eq!(typist.error(), None);
    let told = app.take_events();
    let typed = Event::Key {
        code: a,
        pressed: true,
    };
    assert!(told.contains(&typed), "{told:?}");
}

/// Whether anything blue is on the screen.
fn blue_shown(session: &mut Session) -> bool {
    let picture = session.draw();
    (0..HEIGHT).any(|y| (0..WIDTH).any(|x| picture.at(x, y) == BLUE))
}

#[test]
fn an_input_method_types_through_the_next_compositor_in_the_field_it_typed_in() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    // An input method, as the compositor starts one with the role.
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::INPUT.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut typist = first.adopt(ours);
    let method = typist.input_method();
    first.roundtrip(&mut typist);
    let mut app = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let field = app.text_input();
    first.open(&mut app, "app", (200, 100), RED);
    // Typing in the field, with its popup beside it and every key taken,
    // one held as the compositor goes.
    let typing_in = |field: &ZwpTextInputV3| {
        field.enable();
        field.set_cursor_rectangle(10, 10, 2, 16);
        field.commit();
    };
    typing_in(&field);
    first.roundtrip(&mut app);
    let popup = typist.input_popup(&method);
    typist.fill(&popup, (40, 20), BLUE);
    let _grab = typist.grab_keyboard(&method);
    first.roundtrip(&mut typist);
    first.roundtrip(&mut typist);
    assert!(blue_shown(&mut first), "its popup shown");
    let held = Input::Key {
        code: key::A,
        pressed: true,
    };
    first.compositor_mut().input(held, 0);
    first.roundtrip(&mut typist);
    typist.take_events();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    assert_eq!(relayed.relay.borrow().programs(), 2, "both kept");
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut typist);
    let a = key::A.raw() - 8;
    let told = typist.take_events();
    let let_go = Event::GrabbedKey {
        code: a,
        pressed: false,
    };
    assert!(
        told.starts_with(&[Event::TypingOff, Event::TypingDone, let_go]),
        "{told:?}"
    );

    // Back in the field, the program enables it again, as on any enter, and
    // what is typed goes into it.
    second.eventually(|session| {
        session.roundtrip(&mut app);
        app.state.events.contains(&Event::TextEnter)
    });
    typing_in(&field);
    second.eventually(|session| {
        session.roundtrip(&mut app);
        session.roundtrip(&mut typist);
        typist.state.events.contains(&Event::TypingOn)
    });
    assert!(blue_shown(&mut second), "its popup shown again");
    typist.type_text(&method, "日本");
    second.roundtrip(&mut typist);
    second.roundtrip(&mut app);
    let typed = app.take_events();
    assert!(
        typed.contains(&Event::TextCommitted("日本".to_owned())),
        "{typed:?}"
    );
    assert!(
        typed.contains(&Event::TextDone(2)),
        "as the field counts its commits, not discarded: {typed:?}"
    );
    // Every key is taken still.
    second.compositor_mut().input(held, 0);
    second.roundtrip(&mut typist);
    let pressed = Event::GrabbedKey {
        code: a,
        pressed: true,
    };
    assert!(typist.take_events().contains(&pressed));
    assert_eq!(typist.error(), None);
    assert_eq!(app.error(), None);
}

/// What shares a window, as the compositor `session` starts it, with the
/// role to take pictures and to list windows, handed to the relay over
/// `towards`, the compositor's end of its connection to it.
fn sharing(session: &mut Session, towards: OwnedFd) -> Client {
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::CAPTURE.with(Roles::PANEL).bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    session.adopt(ours)
}

#[test]
fn pictures_of_a_window_go_on_through_the_next_compositor() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| {});
    let mut camera = sharing(&mut first, towards);
    let mut app = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut app, "app", (200, 100), RED);
    first.roundtrip(&mut camera);
    // As the portal shares a window: nothing of the camera's names the
    // window once its pictures are being taken.
    let taking = camera.capture_window_alone("app");
    first.roundtrip(&mut camera);
    let (picture, _) = snap_sized(&mut first, &mut camera, &taking, (200, 100));
    assert_eq!(picture.at(10, 10), RED);

    drop((first, first_holder));
    let (mut second, _holder) = relayed.compositor_with(|_| {});
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut camera);
    let told = camera.take_events();
    assert!(!told.contains(&Event::CaptureStopped), "{told:?}");
    // What the window shows now, under the next compositor, is in the next
    // picture of it.
    app.fill(&window.surface, (200, 100), GREEN);
    second.roundtrip(&mut app);
    let (picture, told) = snap_sized(&mut second, &mut camera, &taking, (200, 100));
    assert!(told.contains(&Event::ShotReady), "{told:?}");
    assert_eq!(picture.at(10, 10), GREEN);
    assert_eq!(camera.error(), None);
    assert_eq!(app.error(), None);
}

#[test]
fn pictures_of_a_window_whose_program_goes_while_the_compositor_is_away_stop() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| {});
    let mut camera = sharing(&mut first, towards);
    let mut app = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut app, "app", (200, 100), RED);
    first.roundtrip(&mut camera);
    let taking = camera.capture_window_alone("app");
    first.roundtrip(&mut camera);
    // A picture asked for, which fails as the compositor goes.
    let (_file, buffer) = camera.shot_buffer((200, 100));
    let _asked = ask(&camera, &taking, &buffer);
    first.roundtrip(&mut camera);

    drop((first, first_holder));
    // Kept, its window awaited from the next compositor, until its program
    // goes.
    let failed = Event::ShotFailed(FailureReason::Unknown);
    let told = relayed.told(&mut camera, |told| told.contains(&failed));
    assert!(!told.contains(&Event::CaptureStopped), "{told:?}");
    drop(app);
    let told = relayed.told(&mut camera, |told| told.contains(&Event::CaptureStopped));
    assert_eq!(relayed.relay.borrow().programs(), 1, "{told:?}");
    assert_eq!(camera.error(), None);
}

/// The pointer shown, over the first screen at 300, 200.
fn pointing(session: &mut Session) {
    session.compositor_mut().show_pointer();
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 200.0 }, 0);
}

#[test]
fn pictures_of_a_screen_go_on_through_the_next_compositor() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(pointing);
    // What shares the screen, as the compositor starts it, with the role to
    // take pictures and to list windows.
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::CAPTURE.with(Roles::PANEL).bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut camera = first.adopt(ours);
    let mut app = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut app, "app", (200, 100), RED);
    first.roundtrip(&mut camera);
    // Pictures of the screen, one taken and the next asked for, which waits
    // for something to change; another made but not yet asked for; the
    // pointer followed.
    let taking = camera.capture(0, false);
    let waiting = camera.capture(0, false);
    let (_cursor, _pointer) = camera.capture_pointer(0);
    first.roundtrip(&mut camera);
    let (file, buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let taken = ask(&camera, &taking, &buffer);
    let told = develop(&mut first, &mut camera);
    assert!(told.contains(&Event::PointerAt(300, 200)), "{told:?}");
    taken.destroy();
    let under_way = ask(&camera, &taking, &buffer);
    let (later_file, later_buffer) = camera.shot_buffer((WIDTH, HEIGHT));
    let later = camera.shot(&waiting);
    later.attach_buffer(&later_buffer);
    later.damage_buffer(0, 0, WIDTH, HEIGHT);
    let told = develop(&mut first, &mut camera);
    assert!(!told.contains(&Event::ShotReady), "{told:?}");

    drop((first, first_holder));
    // The picture asked for is told it failed, as one may, and the pointer
    // that it left.
    let told = relayed.told(&mut camera, |told| told.contains(&Event::PointerLeft));
    assert_eq!(relayed.relay.borrow().programs(), 2, "both kept");
    assert!(
        told.contains(&Event::ShotFailed(FailureReason::Unknown)),
        "{told:?}"
    );
    under_way.destroy();

    let (mut second, _holder) = relayed.compositor_with(pointing);
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut camera);
    second.step();
    second.roundtrip(&mut camera);
    // What a buffer has to be is as it was, and is not told again; the
    // pointer is back where it was.
    let told = camera.take_events();
    assert!(
        !told.iter().any(|event| matches!(
            event,
            Event::CaptureSize(..) | Event::CaptureFormat(_) | Event::CaptureKnown
        )),
        "{told:?}"
    );
    assert!(told.contains(&Event::PointerEntered), "{told:?}");
    assert!(told.contains(&Event::PointerAt(300, 200)), "{told:?}");
    // The picture made before is taken once asked for, and the next of the
    // screen once asked for anew, each of all of it.
    later.capture();
    let told = develop(&mut second, &mut camera);
    assert!(told.contains(&Event::ShotReady), "{told:?}");
    let again = ask(&camera, &taking, &buffer);
    let told = develop(&mut second, &mut camera);
    assert!(told.contains(&Event::ShotReady), "{told:?}");
    again.destroy();
    later.destroy();
    for file in [&file, &later_file] {
        let picture = crate::common::Picture::read(file, WIDTH);
        assert_eq!(picture.at(10, 10), RED);
        assert_eq!(picture.at(300, 300), BACKGROUND);
    }
    assert_eq!(camera.error(), None);
    assert_eq!(app.error(), None);
}

#[test]
fn a_taskbar_kept_hears_of_a_window_kept_once_and_that_one_not_kept_has_closed() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    // A taskbar, as the compositor starts it, with the role to list windows.
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::PANEL.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut taskbar = first.adopt(ours);
    let mut app = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut app, "kept", (200, 100), RED);
    // One not through the relay, which goes with the compositor.
    let mut alone = first.connect();
    first.open(&mut alone, "alone", (100, 100), GREEN);
    first.roundtrip(&mut taskbar);
    let both = [entry("kept", "kept window"), entry("alone", "alone window")];
    assert_eq!(listing(&taskbar), both);

    drop((first, first_holder, alone));
    relayed.step();
    relayed.step();
    assert_eq!(relayed.relay.borrow().programs(), 2, "both kept");
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut taskbar);
    assert_eq!(listing(&taskbar), [entry("kept", "kept window")]);
    assert_eq!(taskbar.state.taskbar.len(), 2, "told of each once");

    // What the window says is told under the handle the taskbar has, and a
    // window new to it is new.
    window.role.set_title("renamed".to_owned());
    second.roundtrip(&mut app);
    let mut more = second.connect();
    second.open(&mut more, "new", (100, 100), BLUE);
    second.roundtrip(&mut taskbar);
    let now = [entry("kept", "renamed"), entry("new", "new window")];
    assert_eq!(listing(&taskbar), now);
    window.role.destroy();
    second.roundtrip(&mut app);
    second.roundtrip(&mut taskbar);
    assert_eq!(listing(&taskbar), [entry("new", "new window")]);
    assert_eq!(taskbar.error(), None);
}

#[test]
fn a_program_waiting_to_hear_a_picture_was_shown_is_kept_and_told_it_was_not() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut client, "app", (200, 100), RED);
    let _feedback = client.feedback(&window.surface);
    client.fill(&window.surface, (200, 100), GREEN);
    first.roundtrip(&mut client);
    client.take_events();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == GREEN);
    second.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Discarded));
    assert_eq!(client.error(), None);
}

#[test]
fn a_program_holding_a_token_to_hand_focus_on_is_kept() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    let token = client.request_token(false);
    first.roundtrip(&mut client);
    assert!(client.state.token.take().is_some());

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    // Let go of, it is the relay's to answer for.
    token.destroy();
    second.roundtrip(&mut client);
    let _next = client.request_token(false);
    second.roundtrip(&mut client);
    assert!(
        client.state.token.is_some(),
        "the next compositor gives one"
    );
    assert_eq!(client.error(), None);
}

#[test]
fn a_program_that_keeps_the_screen_awake_gives_its_window_an_icon_and_shares_it_is_kept() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut client, "app", (200, 100), RED);
    let _inhibitor = client.inhibit_idle(&window.surface);
    let (_icons, icon) = client.icon();
    icon.set_name("utilities-terminal".to_owned());
    let _exported = client.export(&window);
    first.roundtrip(&mut client);
    assert!(client.state.exported.take().is_some());

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    assert!(
        client.state.exported.is_some(),
        "told the next compositor's handle"
    );
    assert_eq!(client.error(), None);
}

#[test]
fn a_window_given_an_icon_drawn_in_buffers_made_after_it_is_kept() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut client, "app", (200, 100), RED);
    // As Qt gives one: the icon made, then what it is drawn in, and both
    // destroyed once it is given, the icon first.
    let (icons, icon) = client.icon();
    let buffer = client.buffer((32, 32), BLUE);
    icon.add_buffer(&buffer, 1);
    icons.set_icon(&window.role, Some(&icon));
    icon.destroy();
    buffer.destroy();
    window.surface.commit();
    first.roundtrip(&mut client);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    second.roundtrip(&mut client);
    relayed.kept();
    assert_eq!(client.error(), None);
}

#[test]
fn a_dialog_of_another_programs_window_belongs_to_it_again_once_both_are_kept() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut player = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = first.open(&mut player, "player", (200, 100), RED);
    first.compositor_mut().perform(&Action::Fullscreen);
    let _shared = player.export(&window);
    first.roundtrip(&mut player);
    let handle = player.state.exported.take().unwrap();
    // A portal, through the relay too, makes its dialog belong to the window,
    // and shows it only once the compositor has been started anew.
    let mut portal = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let dialog = portal.toplevel_uncommitted("portal", "choose a file");
    let _imported = portal.import_parent_of(&handle, &dialog);
    dialog.surface.commit();
    first.roundtrip(&mut portal);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    assert_eq!(relayed.relay.borrow().programs(), 2, "both kept");
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut player);
    assert!(
        player.state.exported.is_some(),
        "told the next compositor's handle"
    );
    second.roundtrip(&mut portal);
    portal.fill(&dialog.surface, (100, 50), BLUE);
    second.roundtrip(&mut portal);
    second.roundtrip(&mut portal);
    let desktop = second.compositor().desktop();
    let shown = (desktop.active_workspace(), desktop.frames().count());
    assert_eq!(shown, (1, 2), "with it, over its fullscreen window");
    assert!(!portal.take_events().contains(&Event::ImportGone));
    assert_eq!(portal.error(), None);
}

#[test]
fn a_window_imported_from_a_program_not_kept_is_gone_once_the_compositor_is_started_anew() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    // Shared by a program not through the relay, which goes with the
    // compositor.
    let mut alone = first.connect();
    let window = first.open(&mut alone, "alone", (200, 100), RED);
    let _shared = alone.export(&window);
    first.roundtrip(&mut alone);
    let handle = alone.state.exported.take().unwrap();
    let mut portal = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let dialog = first.open(&mut portal, "portal", (100, 50), BLUE);
    let _imported = portal.import_parent_of(&handle, &dialog);
    first.roundtrip(&mut portal);
    assert!(!portal.take_events().contains(&Event::ImportGone));

    drop((first, first_holder, alone));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.compositor().desktop().windows().count() == 1);
    second.roundtrip(&mut portal);
    assert!(portal.take_events().contains(&Event::ImportGone));
    assert_eq!(portal.error(), None);
}

#[test]
fn a_program_holding_a_buffer_in_the_memory_of_the_card_is_kept() {
    use smithay::backend::allocator::{Fourcc, Modifier};
    let relayed = Relayed::new();
    let offered = |session: &mut Session| {
        session
            .compositor_mut()
            .offer_gpu_buffers(0, drawable())
            .unwrap();
    };
    let (mut first, first_holder) = relayed.compositor_with(offered);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    let memory = tempfile::tempfile().unwrap();
    memory.set_len(16 * 16 * 4).unwrap();
    let format = (Fourcc::Xrgb8888 as u32, u64::from(Modifier::Linear));
    let buffer = client.gpu_buffer(memory.as_fd(), ((16, 16), 64), format);
    first.roundtrip(&mut client);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor_with(offered);
    second.eventually(|session| session.draw().at(10, 10) == RED);
    second.roundtrip(&mut client);
    assert!(!client.take_events().contains(&Event::GpuBufferFailed));
    buffer.destroy();
    second.roundtrip(&mut client);
    assert_eq!(client.error(), None);
}

#[test]
#[ignore = "needs a graphics card this user may use: run with --include-ignored"]
fn a_window_drawn_in_the_memory_of_the_card_is_shown_again_by_the_next_compositor() {
    use smithay::backend::allocator::Fourcc;
    use smithay::reexports::gbm;
    let (card, number) = crate::common::graphics_card();
    let relayed = Relayed::new();
    let offered = |session: &mut Session| {
        session
            .compositor_mut()
            .offer_gpu_buffers(number, drawable())
            .unwrap();
    };
    let (mut first, first_holder) = relayed.compositor_with(offered);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let window = client.toplevel("drawn", "drawn on the card");
    first.roundtrip(&mut client);
    let device = gbm::Device::new(card).unwrap();
    let flags = gbm::BufferObjectFlags::LINEAR | gbm::BufferObjectFlags::RENDERING;
    let mut picture = device
        .create_buffer_object::<()>(64, 32, gbm::Format::Xrgb8888, flags)
        .unwrap();
    picture
        .map_mut(0, 0, 64, 32, |mapped| {
            let row = mapped.stride() as usize;
            for line in mapped.buffer_mut().chunks_mut(row) {
                for pixel in line[..64 * 4].as_chunks_mut::<4>().0 {
                    *pixel = GREEN.to_le_bytes();
                }
            }
        })
        .unwrap();
    let file = picture.fd().unwrap();
    let format = (Fourcc::Xrgb8888 as u32, u64::from(picture.modifier()));
    let buffer = client.gpu_buffer(file.as_fd(), ((64, 32), picture.stride()), format);
    window.surface.attach(Some(&buffer), 0, 0);
    window.surface.damage_buffer(0, 0, 64, 32);
    window.surface.commit();
    first.roundtrip(&mut client);
    first.roundtrip(&mut client);
    assert_eq!(first.draw().at(10, 10), GREEN);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    relayed.kept();
    let (mut second, _holder) = relayed.compositor_with(offered);
    second.eventually(|session| session.draw().at(10, 10) == GREEN);
}

#[test]
fn a_part_handed_back_by_the_relay_has_the_roles_its_compositor_gave_it() {
    let relayed = Relayed::new();
    let (mut session, _holder, towards) = relayed.compositor_and_end(|_| ());
    // What the relay does not know, from the compositor, is passed over.
    relay::send(towards.as_fd(), &Hand::Kept, &[]).unwrap();
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::PANEL.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut panel = session.adopt(ours);
    let strip = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 20),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    let _held = panel.layer(&strip);
    session.roundtrip(&mut panel);
    session.roundtrip(&mut panel);
    let told = panel.take_events();
    let shown = told
        .iter()
        .any(|event| matches!(event, Event::LayerConfigure { .. }));
    assert!(shown && !told.contains(&Event::LayerClosed), "{told:?}");
}

#[test]
fn what_was_copied_is_there_again_from_the_keeper_kept_through_a_restart() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    // The keeper, connected as the compositor starts it: its connection
    // handed to the relay, with the role of keeping the clipboard.
    let directory = tempfile::TempDir::new().unwrap();
    let listener = UnixListener::bind(directory.path().join("wayland-keeper")).unwrap();
    let runtime = directory.path().to_owned();
    let (finished, done) = std::sync::mpsc::channel();
    let keeper = std::thread::spawn(move || {
        let variable = |variable: &str| match variable {
            "XDG_RUNTIME_DIR" => Some(runtime.clone().into_os_string()),
            "WAYLAND_DISPLAY" => Some("wayland-keeper".into()),
            _ => None,
        };
        let limits = omorfos_clipboard::Limits::default();
        let said = crate::keeper::said(omorfos_clipboard::start_with(&variable, limits));
        finished.send(said.clone()).unwrap();
        said
    });
    let (part, _) = listener.accept().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::CLIPBOARD.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));

    // A program copies, the keeper takes it, and the program closes.
    let mut editor = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut editor, "editor", (200, 100), RED);
    editor.copy_as("kept", &[TEXT]);
    first.eventually(|session| {
        session.roundtrip(&mut editor);
        editor.state.replaced
    });
    drop(editor);

    // The compositor ends, and the next has it on the clipboard at once.
    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, second_holder) = relayed.compositor();
    let pasted = |session: &mut Session| {
        let mut terminal = session.connect();
        session.open(&mut terminal, "terminal", (200, 100), BLUE);
        let pipe = terminal.paste();
        session.roundtrip(&mut terminal);
        pipe.map(read_text)
    };
    second.eventually(|session| pasted(session).as_deref() == Some("kept"));
    // With the session gone, the keeper ends, and says nothing went wrong;
    // a keeper that never ends fails the test rather than outliving it.
    drop((second, second_holder, relayed));
    let said = done.recv_timeout(Duration::from_secs(10)).unwrap();
    assert_eq!(said, "the session ended");
    keeper.join().unwrap();
}

/// The stand-in for a program that runs for the whole session as the keeper
/// of `session`, which is started once the compositor has been joined to the
/// relay, as the backend does.
fn keeping(session: &mut Session) {
    let component =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component");
    session.compositor_mut().set_keeper(component);
}

#[test]
fn the_keeper_is_started_through_the_relay_and_not_again_by_the_next_compositor() {
    let relayed = Relayed::new();
    // The stand-in leaves its marks beside the socket for scripts, which a
    // compositor joined to the relay serves beside the relay's.
    let beside = relayed.path.parent().unwrap().to_owned();
    std::fs::write(beside.join("component-does"), "stay").unwrap();
    let started = || std::fs::read_to_string(beside.join("component-started")).unwrap_or_default();
    let (mut first, first_holder) = relayed.compositor_with(keeping);
    first.compositor_mut().autostart();
    // Once the relay has said it kept nothing, through the relay.
    // Made, then written to: read only once it says the process.
    let process = || {
        let said = std::fs::read_to_string(beside.join("component-process")).ok();
        said.filter(|said| !said.is_empty())
    };
    first.eventually(|_| {
        started() == "x" && process().is_some() && relayed.relay.borrow().programs() == 1
    });
    let process = process().unwrap();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor_with(keeping);
    second.compositor_mut().autostart();
    for _ in 0..50 {
        second.step();
    }
    assert_eq!(started(), "x", "the one kept is the keeper");
    assert_eq!(relayed.relay.borrow().programs(), 1);
    let _ = Command::new("kill").arg(process).status();
}

/// What the compositor of `session` says the session is, over its socket
/// for scripts.
#[track_caller]
fn state(session: &mut Session) -> omorfos_ipc::State {
    let environment = session.compositor().session_environment();
    let mut socket = environment.into_iter();
    let (_, ipc) = socket.find(|(name, _)| *name == "OMORFOS_SOCKET").unwrap();
    let mut peer = omorfos_ipc::Client::connect(std::path::Path::new(&ipc)).unwrap();
    match session.ask(&mut peer, &omorfos_ipc::Request::State) {
        omorfos_ipc::Reply::State(state) => state,
        other => unreachable!("{other:?}"),
    }
}

#[test]
fn a_window_comes_back_where_and_as_it_was_and_the_session_as_it_was() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "kept", (200, 100), RED);
    // On the second desktop, shown, and kept above the rest.
    let second_desktop = omorfos_config::WorkspaceNumber::clamped(2);
    for action in [
        Action::MoveToWorkspace(second_desktop),
        Action::Workspace(second_desktop),
        Action::KeepAbove,
    ] {
        first.compositor_mut().perform(&action);
    }
    first.step();
    let before = state(&mut first);
    let window = |state: &omorfos_ipc::State| {
        let window = state.windows.first();
        window.map(|window| (window.workspace, window.standing, window.focused))
    };
    let shown = |state: &omorfos_ipc::State| {
        let shown = state.workspaces.iter().filter(|workspace| workspace.active);
        shown
            .map(|workspace| workspace.number)
            .collect::<Vec<u32>>()
    };
    assert_eq!(shown(&before), [2]);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| !state(session).windows.is_empty());
    let after = state(&mut second);
    assert_eq!(window(&after), window(&before));
    assert_eq!(shown(&after), [2], "the desktop it showed");
}

#[test]
fn windows_that_shared_a_workspace_share_it_again_as_it_was_cut() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "left", (200, 100), RED);
    first
        .compositor_mut()
        .perform(&Action::Tile(omorfos_config::Half::Left));
    first.open(&mut client, "right", (200, 100), BLUE);
    first.step();
    let parts = |session: &Session| {
        let frames = session.compositor().desktop().frames();
        let part = |frame: omorfos_core::Frame<'_>| (frame.window().app_id.clone(), frame.geometry);
        let mut parts: Vec<_> = frames.map(part).collect();
        parts.sort_by_key(|(app, _)| app.clone());
        parts
    };
    let before = parts(&first);
    assert_eq!(before.len(), 2, "both shown, sharing the workspace");
    let lines = first.compositor().desktop().lines(0);
    assert_eq!(lines.len(), 1);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| parts(session).len() == 2);
    assert_eq!(parts(&second), before, "each in the part it had");
    assert_eq!(
        second.compositor().desktop().lines(0),
        lines,
        "cut as it was"
    );
}

#[test]
fn the_desktop_shown_is_shown_again_though_a_window_kept_is_fullscreen_on_another() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    // A window made fullscreen on the second desktop, and then the first
    // shown.
    let second_desktop = omorfos_config::WorkspaceNumber::clamped(2);
    first
        .compositor_mut()
        .perform(&Action::Workspace(second_desktop));
    first.open(&mut client, "terminal", (200, 100), RED);
    first.compositor_mut().perform(&Action::Fullscreen);
    first.roundtrip(&mut client);
    first.compositor_mut().perform(&Action::Workspace(
        omorfos_config::WorkspaceNumber::clamped(1),
    ));
    first.step();
    let before = first.compositor().desktop().desk();
    assert_eq!(
        (before.shown.clone(), before.made.clone()),
        (vec![0], vec![None])
    );

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.compositor().desktop().windows().count() == 1);
    second.step();
    let after = second.compositor().desktop().desk();
    assert_eq!(
        (after.shown, after.made),
        (before.shown, before.made),
        "the first desktop shown, as it was"
    );
}

#[test]
fn the_order_of_the_desktops_and_the_windows_on_each_come_back_with_the_next_compositor() {
    let relayed = Relayed::new();
    let configure = |session: &mut Session, names: &str| {
        session.write_config("config.yaml", &format!("workspaces: [{names}]\n"));
        session.compositor_mut().reload_config();
    };
    let (mut first, first_holder) =
        relayed.compositor_with(|session| configure(session, "web, code"));
    let mut programs: Vec<_> = (0..2)
        .map(|_| first.adopt(UnixStream::connect(&relayed.path).unwrap()))
        .collect();
    // One made third, and then a name added after it, out of the
    // configuration's order (ADR 121).
    let workspace = omorfos_config::WorkspaceNumber::clamped;
    first
        .compositor_mut()
        .perform(&Action::Workspace(workspace(3)));
    first.open(&mut programs[0], "film", (200, 100), RED);
    configure(&mut first, "web, code, mail");
    first
        .compositor_mut()
        .perform(&Action::Workspace(workspace(4)));
    first.open(&mut programs[1], "mail", (200, 100), BLUE);
    first.step();
    let names = |session: &Session| -> Vec<Option<String>> {
        let places = session.compositor().desktop().workspaces();
        places
            .map(|place| place.name.map(|name| name.to_string()))
            .collect()
    };
    let places = |session: &Session| -> Vec<(String, Option<usize>)> {
        let desktop = session.compositor().desktop();
        let mut places: Vec<_> = desktop
            .windows()
            .map(|listed| (listed.window.app_id.clone(), Some(listed.workspace)))
            .collect();
        places.sort();
        places
    };
    let before = (
        names(&first),
        places(&first),
        first.compositor().desktop().desk(),
    );
    let web = Some("web".to_owned());
    assert_eq!(before.0[0], web);
    assert_eq!(before.0[2], None, "the one made between");

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) =
        relayed.compositor_with(|session| configure(session, "web, code, mail"));
    second.eventually(|session| session.compositor().desktop().windows().count() == 2);
    second.step();
    let after = (
        names(&second),
        places(&second),
        second.compositor().desktop().desk(),
    );
    assert_eq!(after, before);
}

/// What the compositor of `session` says it has, asked over IPC by `peer`.
#[track_caller]
fn state_of(session: &mut Session, peer: &mut omorfos_ipc::Client) -> omorfos_ipc::State {
    let omorfos_ipc::Reply::State(state) = session.ask(peer, &omorfos_ipc::Request::State) else {
        unreachable!("expected the state");
    };
    state
}

/// Which window has the keyboard, as the compositor of `session` says to
/// `peer`, by its application.
fn with_the_keyboard(session: &mut Session, peer: &mut omorfos_ipc::Client) -> Option<String> {
    let windows = state_of(session, peer).windows.into_iter();
    windows
        .filter(|window| window.focused)
        .map(|window| window.app_id)
        .next()
}

#[test]
fn the_window_with_the_keyboard_has_it_again_though_another_kept_is_fullscreen_elsewhere() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    // Each window a program's of its own, made again each in its own time.
    let mut programs: Vec<_> = (0..3)
        .map(|_| first.adopt(UnixStream::connect(&relayed.path).unwrap()))
        .collect();
    first.open(&mut programs[0], "foot", (200, 100), RED);
    first.open(&mut programs[1], "firefox", (200, 100), BLUE);
    first.open(&mut programs[2], "ghostty", (200, 100), RED);
    first.compositor_mut().perform(&Action::Fullscreen);
    first.roundtrip(&mut programs[2]);
    first.compositor_mut().perform(&Action::PreviousWorkspace);
    first.step();
    // Given the keyboard, as a click on it does.
    let path = first.listen();
    let mut peer = omorfos_ipc::Client::connect(&path).unwrap();
    let state = state_of(&mut first, &mut peer);
    let firefox = state
        .windows
        .iter()
        .find(|window| window.app_id == "firefox");
    let window = firefox.map(|window| window.id).unwrap();
    first.ask(&mut peer, &omorfos_ipc::Request::Activate { window });
    first.step();
    let before = with_the_keyboard(&mut first, &mut peer);
    assert_eq!(before.as_deref(), Some("firefox"));
    drop(peer);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.compositor().desktop().windows().count() == 3);
    second.step();
    let path = second.listen();
    let mut peer = omorfos_ipc::Client::connect(&path).unwrap();
    let after = with_the_keyboard(&mut second, &mut peer);
    assert_eq!(after.as_deref(), Some("firefox"), "as it was");
    let desk = second.compositor().desktop().desk();
    assert_eq!((desk.shown, desk.made), (vec![0], vec![None]));
}

#[test]
fn windows_that_shared_a_frame_share_it_again_in_their_order() {
    let relayed = Relayed::new();
    let (mut first, first_holder) = relayed.compositor();
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open_decorated(&mut client, "editor", (200, 100), RED);
    first.open_decorated(&mut client, "terminal", (200, 100), BLUE);
    // The terminal's tab carried to the editor's titlebar, and the editor
    // shown again.
    crate::dragging::drag(&mut first, crate::dragging::MIDDLE, (150, 40), (100, 10));
    first.roundtrip(&mut client);
    first.compositor_mut().perform(&Action::PreviousTab);
    first.roundtrip(&mut client);
    let tabs = |session: &Session| {
        let frames = session.compositor().desktop().frames();
        let tabs = |frame: omorfos_core::Frame<'_>| {
            let apps = frame.tabs.iter().map(|tab| tab.app_id.clone());
            (apps.collect::<Vec<_>>(), frame.window().app_id.clone())
        };
        frames.map(tabs).collect::<Vec<_>>()
    };
    let before = tabs(&first);
    assert_eq!(before.len(), 1, "one frame");
    assert_eq!(before[0].0.len(), 2, "with both");
    assert_eq!(before[0].1, "editor");

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| {
        tabs(session)
            .first()
            .is_some_and(|(apps, _)| apps.len() == 2)
    });
    assert_eq!(tabs(&second), before, "in their order, the one shown shown");
    assert_eq!(second.draw().at(100, 60), RED);
}

#[test]
fn a_program_in_a_sandbox_is_kept_and_stays_in_it() {
    let relayed = Relayed::new();
    let directory = tempfile::TempDir::new().unwrap();
    let path = directory.path().join("sandbox");
    let (mut first, first_holder) = relayed.compositor();
    // Flatpak makes the sandbox through the relay, and goes.
    let mut flatpak = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let open = flatpak.sandbox(&path);
    first.roundtrip(&mut flatpak);
    drop(flatpak);
    let shown = |client: &Client, name: &str| client.state.offered.iter().any(|it| it == name);
    let inside = |session: &mut Session| {
        let client = session.adopt_once_let_in(UnixStream::connect(&path).unwrap());
        let withheld = crate::roles::WITHHELD
            .iter()
            .all(|name| !shown(&client, name));
        assert!(withheld, "in the sandbox");
        assert!(shown(&client, "xdg_wm_base"));
        client
    };
    let mut app = inside(&mut first);
    first.open(&mut app, "app", (200, 100), GREEN);
    assert_eq!(first.draw().at(10, 10), GREEN);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(10, 10) == GREEN);
    // Still in it, as the next compositor offers it nothing more, and what
    // comes in that way still is.
    second.roundtrip(&mut app);
    let withheld = crate::roles::WITHHELD.iter().all(|name| !shown(&app, name));
    assert!(withheld, "still in the sandbox");
    let _other = inside(&mut second);

    // When the sandbox ends, nothing more can come in that way.
    drop(open);
    second.eventually(|_| UnixStream::connect(&path).is_err());
}

#[test]
fn a_program_in_a_sandbox_that_connects_when_no_descriptor_is_left_is_let_in_once_one_is() {
    let name = "relayed::a_program_in_a_sandbox_that_connects_when_no_descriptor_is_left_is_let_in_once_one_is";
    if !crate::common::starved(name) {
        return;
    }
    let relayed = Relayed::new();
    let directory = tempfile::TempDir::new().unwrap();
    let path = directory.path().join("sandbox");
    let (mut first, _holder) = relayed.compositor();
    let mut flatpak = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let _open = flatpak.sandbox(&path);
    first.roundtrip(&mut flatpak);
    let taken = crate::common::take_descriptors(1);
    let waiting = UnixStream::connect(&path).unwrap();

    // The relay waits rather than spins on the sandbox's socket: a few
    // steps in a while for a relay that waits, thousands for one that
    // spins.
    let until = std::time::Instant::now() + Duration::from_millis(300);
    let mut steps = 0;
    while let Some(left) = until.checked_duration_since(std::time::Instant::now()) {
        relayed
            .relay
            .borrow_mut()
            .step(Some(left), &mut *relayed.said.borrow_mut());
        steps += 1;
    }
    assert!(steps < 20, "it spun, {steps} steps");

    // Once there are descriptors again, it is let in, in the sandbox.
    drop(taken);
    // It is tried again only after a moment, by the relay and by the
    // sandbox's thread, each in its own time.
    first.eventually(|_| relayed.relay.borrow().programs() == 2);
    let mut app = first.adopt(waiting);
    first.open(&mut app, "app", (200, 100), GREEN);
    let windows = first.compositor().desktop().windows().count();
    assert_eq!(windows, 1);
}

#[test]
fn past_as_many_sandboxes_as_one_program_may_have_listened_on_one_made_is_let_go() {
    let relayed = Relayed::new();
    let directory = tempfile::TempDir::new().unwrap();
    let listener = UnixListener::bind(directory.path().join("sandbox")).unwrap();
    let (_open, closing) = UnixStream::pair().unwrap();
    let (mut first, _holder) = relayed.compositor();
    let mut flatpak = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    let most = omorfos_relay::SANDBOXES_EACH;
    for _ in 0..=most {
        flatpak.sandbox_of(&listener, &closing);
    }
    first.roundtrip(&mut flatpak);
    first.step();
    let said = String::from_utf8_lossy(&relayed.said.borrow()).into_owned();
    let let_go = format!("has {most} listened on already");
    assert_eq!(said.matches(&let_go).count(), 1, "{said}");
}

#[test]
fn a_panel_kept_by_the_relay_is_on_its_edge_again_after_a_restart() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::PANEL.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut panel = first.adopt(ours);
    let strip = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 30),
        exclusive_zone: 30,
        keyboard: KeyboardInteractivity::None,
    };
    let _held = first.open_layer(&mut panel, &strip, (WIDTH, 30), BLUE);
    assert_eq!(first.draw().at(5, 5), BLUE);
    first.roundtrip(&mut panel);
    panel.take_events();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    second.eventually(|session| session.draw().at(5, 5) == BLUE);
    // Windows keep clear of it as before, and it is told nothing new.
    let mut client = second.connect();
    second.open(&mut client, "app", (200, 100), RED);
    assert_eq!(second.draw().at(5, 35), RED);
    second.roundtrip(&mut panel);
    let told = panel.take_events();
    let configured = told
        .iter()
        .any(|event| matches!(event, Event::LayerConfigure { .. } | Event::LayerClosed));
    assert!(!configured, "{told:?}");
}

#[test]
fn the_next_compositor_shows_nothing_until_the_panel_and_windows_kept_are_back() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    let (part, ours) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: Roles::PANEL.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(started), &[part.as_fd()]).unwrap();
    drop((part, towards));
    let mut panel = first.adopt(ours);
    let strip = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Top | Anchor::Left | Anchor::Right,
        size: (0, 30),
        exclusive_zone: 30,
        keyboard: KeyboardInteractivity::None,
    };
    let _held = first.open_layer(&mut panel, &strip, (WIDTH, 30), BLUE);
    let mut client = first.adopt(UnixStream::connect(&relayed.path).unwrap());
    first.open(&mut client, "app", (200, 100), RED);
    let picture = first.draw();
    assert_eq!((picture.at(5, 5), picture.at(5, 35)), (BLUE, RED));

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor();
    // Its clock stands still: what it waits for is the relay, not time.
    for _ in 0..5000 {
        second.step();
        let picture = second.draw();
        if picture.damaged {
            assert_eq!((picture.at(5, 5), picture.at(5, 35)), (BLUE, RED));
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("nothing was ever shown");
}

/// What the compositor has handed the relay, over `relays`, since it was
/// last asked.
fn handed(relays: &OwnedFd) -> Vec<Hand> {
    let mut said = Vec::new();
    while let Ok(Some(received)) = relay::receive(relays.as_fd()) {
        said.extend(received.hand);
    }
    said
}

#[test]
fn a_compositor_stepping_down_tells_the_relay_it_is_going_before_it_closes_anything() {
    let mut session = Session::new();
    let (_holder, relays, _path, _socket) = unready(&mut session);
    session.step();
    handed(&relays);
    session.compositor_mut().perform(&Action::RestartCompositor);
    assert_eq!(handed(&relays), [Hand::Going]);
}

#[test]
fn where_the_pointer_is_is_told_the_relay_as_the_compositor_steps_down_and_not_as_it_moves() {
    let mut session = Session::new();
    let (_holder, relays, _path, _socket) = relayed(&mut session);
    session.step();
    let before = handed(&relays);
    assert!(
        matches!(before.as_slice(), [.., Hand::Desk(_)]),
        "{before:?}"
    );

    for _ in 0..3 {
        session
            .compositor_mut()
            .input(Input::Motion { x: 40.0, y: 30.0 }, 0);
        session.step();
    }
    assert_eq!(handed(&relays), [], "nothing for the pointer alone");

    session.compositor_mut().perform(&Action::RestartCompositor);
    let said = handed(&relays);
    let [Hand::Desk(desk), Hand::Going] = said.as_slice() else {
        unreachable!("where the session is, and then going: {said:?}")
    };
    assert!(
        !before.contains(&Hand::Desk(desk.clone())),
        "the pointer moved: {desk}"
    );
}

#[test]
fn a_session_kept_by_the_relay_with_nothing_changing_allocates_little() {
    let relayed = Relayed::new();
    let (mut session, _holder) = relayed.compositor();
    session.blurring();
    let mut client = session.adopt(UnixStream::connect(&relayed.path).unwrap());
    let _window = session.open_decorated(&mut client, "app", (200, 100), RED);
    session.eventually(|session| !session.render());

    // The compositor's turns alone: the relay is stepped between them.
    let stepped = std::mem::take(&mut session.stepped);
    for turn in 0..10 {
        relayed.step();
        let made = allocation_counter::measure(|| {
            session.advance(Duration::from_millis(16));
            session.render();
        });
        assert_eq!(made.count_current, 0, "turn {turn} kept what it made");
        assert!(
            made.count_total <= crate::quiet::GLAZED,
            "turn {turn} allocated {} times, more than {}",
            made.count_total,
            crate::quiet::GLAZED
        );
    }
    session.stepped = stepped;
}

#[test]
fn a_compositor_with_nothing_kept_for_it_shows_the_session_at_once() {
    let relayed = Relayed::new();
    let (mut session, _holder) = relayed.compositor();
    for _ in 0..5000 {
        session.step();
        if session.draw().damaged {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("nothing was ever shown");
}

#[test]
fn a_compositor_never_told_what_was_kept_is_back_shows_the_session_after_a_moment() {
    let mut session = Session::new();
    let (_holder, relays, _path, _socket) = unready(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    session.step();
    assert!(!session.draw().damaged);
    // It wakes to show it in time, with nothing else to wake it.
    let by = session.now + Duration::from_secs(1);
    assert_eq!(session.compositor().deadline(), Some(by));
    session.advance(Duration::from_secs(1));
    assert_eq!(session.draw().at(300, 300), BACKGROUND);
    assert_eq!(session.compositor().deadline(), None);
}

#[test]
fn a_program_started_with_a_role_is_kept_and_not_taken_for_the_keeper() {
    let relayed = Relayed::new();
    let beside = relayed.path.parent().unwrap().to_owned();
    std::fs::write(beside.join("component-does"), "stay").unwrap();
    let started = || std::fs::read_to_string(beside.join("component-started")).unwrap_or_default();
    // Made, then written to: read only once it says the process.
    let process = || {
        let said = std::fs::read_to_string(beside.join("component-process")).ok();
        said.filter(|said| !said.is_empty())
    };
    // The stand-in, started by the configuration with the role the keeper
    // has.
    let component =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component");
    let config = format!(
        "autostart:\n  - {{ run: ['{}'], may: [clipboard] }}\n",
        component.display()
    );
    let (mut first, first_holder) = relayed.compositor_with(|session| {
        session.write_config("config.yaml", &config);
        let reload = Action::ReloadConfig;
        session.compositor_mut().perform(&reload);
    });
    first.compositor_mut().autostart();
    first.eventually(|_| process().is_some() && relayed.relay.borrow().programs() == 1);
    let users = process().unwrap();
    std::fs::remove_file(beside.join("component-process")).unwrap();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    assert_eq!(relayed.relay.borrow().programs(), 1, "kept");
    let (mut second, _holder) = relayed.compositor_with(keeping);
    second.compositor_mut().autostart();
    // The keeper is started, as the one kept is not it.
    second.eventually(|_| started() == "xx" && process().is_some());
    let keeper = process().unwrap();
    for process in [users, keeper] {
        let _ = Command::new("kill").arg(process).status();
    }
}

/// The stand-in for a program that runs for the whole session as the panel
/// of `session`.
fn panelled(session: &mut Session) {
    let component =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component");
    session.compositor_mut().set_panel(component);
}

#[test]
fn a_component_kept_is_known_again_and_started_again_if_it_stops() {
    let relayed = Relayed::new();
    let beside = relayed.path.parent().unwrap().to_owned();
    std::fs::write(beside.join("component-does"), "stay").unwrap();
    let started = || std::fs::read_to_string(beside.join("component-started")).unwrap_or_default();
    // Made, then written to: read only once it says the process.
    let process = || {
        let said = std::fs::read_to_string(beside.join("component-process")).ok();
        said.filter(|said| !said.is_empty())
    };
    let (mut first, first_holder) = relayed.compositor_with(panelled);
    first.compositor_mut().autostart();
    first.eventually(|_| process().is_some() && relayed.relay.borrow().programs() == 1);
    let kept = process().unwrap();
    // Said to the relay as the panel, once there is something to say.
    first.step();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder) = relayed.compositor_with(panelled);
    second.compositor_mut().autostart();
    for _ in 0..50 {
        second.step();
    }
    assert_eq!(started(), "x", "known again, and not started again");

    // It stops, as one that crashed does: it is started again, as one the
    // compositor started itself would be.
    std::fs::remove_file(beside.join("component-process")).unwrap();
    let _ = Command::new("kill").arg(&kept).status();
    second.eventually(|_| started() == "xx" && process().is_some());
    let _ = Command::new("kill").arg(process().unwrap()).status();
}

/// What the holder tells a compositor started while the session was locked.
fn locked() -> Told {
    Told {
        locked: true,
        ..Told::default()
    }
}

#[test]
fn a_locker_kept_locks_the_session_again_with_the_next_compositor_as_it_was() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    // A locker, as the compositor starts one with the role, which a process
    // of its own stands for.
    let mut process = Command::new("sleep").arg("1000").spawn().unwrap();
    let (part, ours) = UnixStream::pair().unwrap();
    let handed = Started {
        pid: process.id(),
        roles: Roles::LOCK.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(handed), &[part.as_fd()]).unwrap();
    drop(part);
    let mut locker = first.adopt(ours);
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    first.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    first.roundtrip(&mut locker);
    first.draw();
    first.send_frames(Duration::from_millis(16));
    first.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    // Said to the relay as the locker, last, as the compositor says the one
    // it started.
    first.step();
    let desk = format!("d2 0 0 test-0 locker:{}", process.id());
    relay::send(towards.as_fd(), &Hand::Desk(desk), &[]).unwrap();
    drop(towards);

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, _holder, _) = relayed.compositor_told(locked(), locking);
    second.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) == GREEN);
    // Said to be locked once the locker would be told so.
    second.eventually(|session| {
        session.send_frames(Duration::from_millis(16));
        state(session).locked
    });
    second.roundtrip(&mut locker);
    assert_eq!(
        locker.take_events(),
        [],
        "told neither that it is locked nor how large to be: it goes on as it was"
    );
    // Locked again by it, it is not taken to be stuck: not ended, which it
    // would be at once, and given a moment to.
    second.advance(Duration::from_secs(6));
    std::thread::sleep(Duration::from_millis(200));
    assert!(
        process.try_wait().unwrap().is_none(),
        "the locker kept runs on"
    );

    // Unlocked by it, as by the locker that locked it.
    lock.unlock_and_destroy();
    second.roundtrip(&mut locker);
    assert!(!second.compositor().is_locked());
    assert_eq!(locker.error(), None);
    let _ = process.kill();
    let _ = process.wait();
}

#[test]
fn a_locker_unlocking_as_the_compositor_starts_again_unlocks_the_session() {
    let relayed = Relayed::new();
    let (mut first, first_holder, towards) = relayed.compositor_and_end(|_| ());
    let mut process = Command::new("sleep").arg("1000").spawn().unwrap();
    let (part, ours) = UnixStream::pair().unwrap();
    let handed = Started {
        pid: process.id(),
        roles: Roles::LOCK.bits(),
    };
    relay::send(towards.as_fd(), &Hand::Started(handed), &[part.as_fd()]).unwrap();
    drop(part);
    let mut locker = first.adopt(ours);
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    first.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    first.roundtrip(&mut locker);
    first.draw();
    first.send_frames(Duration::from_millis(16));
    first.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    first.step();
    let desk = format!("d2 0 0 test-0 locker:{}", process.id());
    relay::send(towards.as_fd(), &Hand::Desk(desk), &[]).unwrap();
    drop(towards);

    drop((first, first_holder));
    relayed.step();
    relayed.step();

    // The user unlocks right as the next compositor starts, before it has
    // drawn its first blank frame and confirmed the replayed lock (#311).
    lock.unlock_and_destroy();
    locker.flush();

    let (mut second, _holder, _) = relayed.compositor_told(locked(), locking);
    // Let the relay replay the lock and answer its sync while the new
    // compositor has not drawn yet.
    for _ in 0..20 {
        second.step();
        relayed.step();
    }
    // Now the compositor draws its blank frame and confirms the lock; only
    // then should the relay pass the unlock on, unlocking cleanly.
    second.eventually(|session| {
        session.draw();
        session.send_frames(Duration::from_millis(16));
        relayed.step();
        !session.compositor().is_locked()
    });
    second.roundtrip(&mut locker);
    assert!(!second.compositor().is_locked());
    assert_eq!(locker.error(), None);
    let _ = process.kill();
    let _ = process.wait();
}

/// The locker in use is the stand-in for a program that runs on.
fn locking(session: &mut Session) {
    let component =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/component");
    let config = format!("locker: ['{}']\n", component.display());
    std::fs::write(session.config.path().join("config.yaml"), config).unwrap();
    session.compositor_mut().reload_config();
}

/// How many times the stand-in has been started beside `relayed`'s socket.
fn started(relayed: &Relayed) -> String {
    let beside = relayed.path.parent().unwrap();
    std::fs::read_to_string(beside.join("component-started")).unwrap_or_default()
}

/// Which process the stand-in last started beside `relayed`'s socket is,
/// once it has said. Made, then written to: read only once it says.
fn running(relayed: &Relayed) -> Option<String> {
    let beside = relayed.path.parent().unwrap();
    let said = std::fs::read_to_string(beside.join("component-process")).ok();
    said.filter(|said| !said.is_empty())
}

/// A compositor that came up locked and started the stand-in as its
/// locker, which locks nothing, followed by the next, come up locked too:
/// the next, and the stand-in's process.
fn locker_kept(relayed: &Relayed) -> (Session, Holder, String) {
    let beside = relayed.path.parent().unwrap();
    std::fs::write(beside.join("component-does"), "stay").unwrap();
    // Come up locked, it starts the locker once the relay has kept none,
    // through the relay.
    let (mut first, first_holder, _) = relayed.compositor_told(locked(), locking);
    assert!(first.compositor().is_locked());
    first.eventually(|_| running(relayed).is_some() && relayed.relay.borrow().programs() == 1);
    let kept = running(relayed).unwrap();
    // Said to the relay as the locker, once there is something to say.
    first.step();

    drop((first, first_holder));
    relayed.step();
    relayed.step();
    let (mut second, holder, _) = relayed.compositor_told(locked(), locking);
    for _ in 0..50 {
        second.step();
    }
    assert_eq!(started(relayed), "x", "known again, and not started again");
    assert!(second.compositor().is_locked());
    std::fs::remove_file(beside.join("component-process")).unwrap();
    (second, holder, kept)
}

#[test]
fn the_locker_kept_through_the_relay_is_started_again_only_once_it_stops() {
    let relayed = Relayed::new();
    let (mut second, _holder, kept) = locker_kept(&relayed);
    // It stops, as one that crashed does: it is started again, as one the
    // compositor started itself would be, the session being locked.
    let _ = Command::new("kill").arg(&kept).status();
    second.eventually(|_| started(&relayed) == "xx" && running(&relayed).is_some());
    let _ = Command::new("kill")
        .arg(running(&relayed).unwrap())
        .status();
}

#[test]
fn the_locker_kept_that_does_not_lock_again_in_time_is_ended_and_another_started() {
    let relayed = Relayed::new();
    let (mut second, _holder, kept) = locker_kept(&relayed);
    second.advance(Duration::from_secs(4));
    assert_eq!(started(&relayed), "x", "given time");
    second.advance(Duration::from_secs(1));
    second.eventually(|_| started(&relayed) == "xx" && running(&relayed).is_some());
    // Ended: gone, or waiting for the test, which started it, to hear so.
    let stat = std::path::Path::new("/proc").join(&kept).join("stat");
    let ended = || {
        let stat = std::fs::read_to_string(&stat).unwrap_or_default();
        stat.rsplit(") ")
            .next()
            .is_none_or(|state| state.starts_with('Z'))
    };
    second.eventually(|_| ended());
    let _ = Command::new("kill")
        .arg(running(&relayed).unwrap())
        .status();
}
