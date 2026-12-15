//! The compositor together with the event loop that drives it.
//!
//! A [`Session`] owns the loop, the Wayland display and the [`Compositor`].
//! It waits for clients, hands their requests to the compositor, brings it
//! up to date and sends the replies. A backend adds what only it has: where
//! input comes from, as further sources on the loop, and where pixels go, as
//! the work it does each turn.
//!
//! See `docs/adr/0009-session-and-event-loop.md`.

use std::cell::Cell;
use std::error::Error;
use std::io;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::{Duration, Instant};

use omorfos_ipc::hold::{self, Told};
use omorfos_ipc::relay::{Hand, Received};

use smithay::reexports::calloop;
use smithay::reexports::calloop::generic::Generic;
use smithay::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay::reexports::calloop::{
    EventLoop, Interest, LoopHandle, Mode, PostAction, RegistrationToken,
};
use smithay::reexports::wayland_server::{Display, ListeningSocket};

use crate::Compositor;
use crate::Roles;
use crate::seat::HeldSeat;

/// How much the compositor keeps, in bytes, of what it has to send a
/// program that is not reading, once the program's socket is full. A
/// program busy for a while, with the pointer moved over its window, is
/// not disconnected for it, while one that never reads is, before it has
/// cost more than this. See `docs/adr/0045-a-program-that-is-not-reading.md`.
const KEPT_FOR_A_PROGRAM: usize = 1 << 20;

/// A compositor and the event loop that drives it.
#[derive(Debug)]
pub struct Session {
    event_loop: EventLoop<'static, Compositor>,
    compositor: Compositor,
    /// The display, which holds every program's connection. It is kept
    /// here rather than in an event source of the loop: the loop does not
    /// let go of what is in it when it is dropped, as Smithay's window
    /// manager for X11 puts in it a source that holds the loop itself, and
    /// a session ended is to end the connections of the programs it
    /// served. Dropped last, after the compositor, which speaks to it.
    display: Display<Compositor>,
}

impl Session {
    /// Creates a session whose compositor reads its configuration from
    /// `config_directory`. See [`Compositor::new`].
    ///
    /// # Errors
    ///
    /// Returns an error if the event loop or the Wayland display cannot be
    /// created, or if [`Compositor::new`] fails.
    pub fn new(config_directory: impl Into<PathBuf>) -> Result<Self, Box<dyn Error>> {
        let config_directory = config_directory.into();
        EventLoop::try_new()
            .map_err(Box::from)
            .and_then(|event_loop| {
                Display::new()
                    .map(|display| {
                        // Before any program connects: it holds for those
                        // that connect after.
                        display
                            .handle()
                            .set_default_max_buffer_size(KEPT_FOR_A_PROGRAM);
                        (event_loop, display)
                    })
                    .map_err(Box::from)
            })
            .and_then(|(event_loop, display)| {
                Compositor::new(display.handle(), event_loop.handle(), config_directory)
                    .map(|compositor| (event_loop, display, compositor))
            })
            .and_then(|(event_loop, mut display, compositor)| {
                // The descriptor that says when clients have something to
                // say is duplicated only to wake the loop. What they said is
                // read each turn, once the loop's sources have been heard.
                // A connection cut is let go of only where some client has
                // said something (`docs/UPSTREAM.md`, under wayland-rs),
                // but for the X server's where the compositor itself cuts
                // it, which `let_go_of_cut` lets go of before clients are
                // next read from.
                let clients = display.backend().poll_fd().try_clone_to_owned();
                clients
                    .map(|clients| Generic::new(clients, Interest::READ, Mode::Level))
                    .map_err(Box::from)
                    .and_then(|clients| {
                        let handle = event_loop.handle();
                        handle
                            .insert_source(clients, |_, _, _: &mut Compositor| {
                                Ok(PostAction::Continue)
                            })
                            .map_err(Box::from)
                    })
                    .map(|_| Self {
                        event_loop,
                        compositor,
                        display,
                    })
            })
    }

    /// Accepts the clients that connect to `socket` from now on, each with
    /// `roles`.
    ///
    /// The socket a session is known by is for any program that finds it,
    /// and is served with no roles: what a program may do beyond the
    /// ordinary comes from the compositor having started it, not from its
    /// having found a socket.
    ///
    /// # Errors
    ///
    /// Returns an error if the socket cannot be added to the event loop.
    pub fn serve(&mut self, socket: ListeningSocket, roles: Roles) -> Result<(), Box<dyn Error>> {
        self.serve_on(socket, roles)
    }

    /// Takes up what `omorfos-hold` hands over `holder`, the compositor's
    /// end of the connection it was started with, as [`Handed::take`] and
    /// [`Session::take_up`] do.
    ///
    /// # Errors
    ///
    /// Returns an error if either does.
    pub fn hold(&mut self, holder: UnixStream) -> Result<(), Box<dyn Error>> {
        Handed::take(holder).and_then(|handed| self.take_up(handed))
    }

    /// Takes up what `omorfos-hold` handed over: serves the socket it
    /// hands, with the IPC socket beside it, comes up as the holder says
    /// the compositor before it left the session, and tells it from then
    /// on what it is to keep. See `docs/adr/0060-the-session-outlives-the-compositor.md`.
    ///
    /// # Errors
    ///
    /// Returns an error if the IPC socket cannot be opened.
    pub fn take_up(&mut self, handed: Handed) -> Result<(), Box<dyn Error>> {
        let Handed {
            holder,
            told,
            relay,
            socket,
            path,
            card,
            seat: _,
        } = handed;
        // Neither is ever to make the compositor wait.
        socket
            .set_nonblocking(true)
            .and_then(|()| holder.set_nonblocking(true))
            .and_then(|()| self.compositor.take_up_holder(holder, told, &path, card))
            .map_err(Box::from)
            .and_then(|()| match relay {
                Some(relay) => self.serve_relay(relay),
                None => self.serve_on(socket, Roles::NONE),
            })
    }

    /// Takes the programs the relay hands over `relay`, each with who it
    /// is; and, once the relay has gone, steps down, as they have gone with
    /// it, for the holder to start a relay and a compositor anew.
    fn serve_relay(&mut self, relay: OwnedFd) -> Result<(), Box<dyn Error>> {
        // The keeper of the clipboard is handed to it, to be kept.
        let parts = relay.try_clone();
        let _ = parts.map(|parts| self.compositor.relay_parts(parts));
        let relay = Generic::new(relay, Interest::READ, Mode::Level);
        self.event_loop
            .handle()
            .insert_source(relay, |_, relay, compositor| {
                Ok(take_relayed(relay.as_fd(), compositor))
            })
            .map(drop)
            .map_err(Box::from)
    }

    /// Accepts the clients that connect to `socket`, of whichever kind it
    /// is, each with `roles`.
    fn serve_on<S: Listening + AsFd + 'static>(
        &mut self,
        socket: S,
        roles: Roles,
    ) -> Result<(), Box<dyn Error>> {
        let socket = Generic::new(socket, Interest::READ, Mode::Level);
        // The source is told which it is through a cell, not given a handle
        // to the loop, which would hold the loop and never let it go.
        let token = Rc::new(Cell::new(None));
        let ours = Rc::clone(&token);
        self.event_loop
            .handle()
            .insert_source(socket, move |_, socket, compositor| {
                // A program that cannot be taken on, as when no descriptor
                // is left, is neither the end of the session nor a reason
                // to spin on a socket that stays ready: it is listened to
                // again a moment later.
                let accepted = accept_all(&**socket, compositor, roles);
                Ok(accepted.map_or_else(
                    |_| {
                        let said = compositor.words.say("no-descriptors", &[]);
                        compositor.refused.say(&said);
                        listen_again(&compositor.event_loop, ours.get());
                        PostAction::Disable
                    },
                    |()| PostAction::Continue,
                ))
            })
            .map(|inserted| token.set(Some(inserted)))
            .map_err(Box::from)
    }

    /// A handle to the event loop, for adding sources of events such as a
    /// backend's input devices.
    #[must_use]
    pub fn handle(&self) -> LoopHandle<'static, Compositor> {
        self.event_loop.handle()
    }

    /// The compositor.
    #[must_use]
    pub const fn compositor(&self) -> &Compositor {
        &self.compositor
    }

    /// The compositor, to act on.
    pub const fn compositor_mut(&mut self) -> &mut Compositor {
        &mut self.compositor
    }

    /// Takes one turn: waits up to `timeout` for something to happen (for
    /// ever if `None`), handles it, reads what clients have said, brings
    /// the compositor up to date as of `now` and sends clients what they
    /// are owed.
    ///
    /// # Errors
    ///
    /// Returns an error if an event source fails or clients cannot be
    /// written to.
    pub fn dispatch(
        &mut self,
        timeout: Option<Duration>,
        now: Instant,
    ) -> Result<(), Box<dyn Error>> {
        self.dispatch_told(timeout, || now, |_| ())
    }

    /// Takes one turn as [`Session::dispatch`] does, and before clients
    /// are sent what they are owed, has `then` act on the compositor, as a
    /// backend's input would in the same turn: what it produces is sent
    /// with the rest, in the order it came, so that a program takes both in
    /// together, however busy the machine is. A test gives input so that it
    /// arrives with what the turn changed, as a press as a question comes
    /// back.
    ///
    /// # Errors
    ///
    /// As [`Session::dispatch`].
    pub fn dispatch_then(
        &mut self,
        timeout: Option<Duration>,
        now: Instant,
        then: impl FnOnce(&mut Compositor),
    ) -> Result<(), Box<dyn Error>> {
        self.dispatch_told(timeout, || now, then)
    }

    /// Runs one turn as [`Session::dispatch`] does, the compositor told the
    /// time by the clock on the wall once the wait is over: what was due
    /// while it waited is then due, in the same turn.
    ///
    /// # Errors
    ///
    /// As [`Session::dispatch`].
    pub fn dispatch_now(&mut self, timeout: Option<Duration>) -> Result<(), Box<dyn Error>> {
        self.dispatch_told(timeout, Instant::now, |_| ())
    }

    /// Runs one turn, the compositor told the time `now` says after the
    /// wait and what came in it, and `then` acting on it before clients
    /// are sent what they are owed.
    fn dispatch_told(
        &mut self,
        timeout: Option<Duration>,
        now: impl FnOnce() -> Instant,
        then: impl FnOnce(&mut Compositor),
    ) -> Result<(), Box<dyn Error>> {
        let dispatched = self.event_loop.dispatch(timeout, &mut self.compositor);
        // Let go of whether or not the loop failed: a session ended with the
        // X server's connection cut and not let go of would cut it again
        // as it is dropped, which Smithay does not survive.
        let swept = self.let_go_of_cut();
        either_failed(dispatched, swept)
            .and_then(|()| {
                self.compositor.check_sleep();
                let read = self.display.dispatch_clients(&mut self.compositor);
                read.map_err(Box::from)
            })
            .and_then(|_| {
                self.compositor.refresh(now());
                then(&mut self.compositor);
                self.compositor.display.flush_clients().map_err(Box::from)
            })
    }

    /// Lets go of the X server's connection, if the compositor cut it in
    /// the loop's turn, or in the last one's refresh, as it does one not
    /// ready in time, before anything else is read from clients.
    ///
    /// Cut, a connection is only marked so, and is closed where clients
    /// are next read from, and only if one of them has said something.
    /// Read from by name, one marked is read nothing from and closed, and
    /// the read says the pipe is broken. Nothing but this lets go of it
    /// before then, so that is all it can say; any other answer, as
    /// something read, is the turn's error, as one in reading any client
    /// is.
    fn let_go_of_cut(&mut self) -> Result<(), Box<dyn Error>> {
        let cut = self.compositor.x11.take_cut();
        let backend = self.display.backend();
        let read = cut.map(|client| backend.dispatch_single_client(&mut self.compositor, client));
        let wrong = read.and_then(|read| {
            let read_anything = io::Error::other("a connection that was cut was read from");
            read.and(Err::<(), _>(read_anything)).err()
        });
        let wrong = wrong.filter(|error| error.kind() != io::ErrorKind::BrokenPipe);
        wrong.map_or(Ok(()), Err).map_err(Box::from)
    }

    /// Takes turns until the session is asked to end. After each one `turn`
    /// is called, for a backend to draw, and clients are then sent anything
    /// it produced for them.
    ///
    /// Between turns the session sleeps until something happens or the
    /// compositor's [deadline](Compositor::deadline) arrives. When nothing
    /// changes, nothing runs.
    ///
    /// # Errors
    ///
    /// Returns the first error from [`Session::dispatch`] or from `turn`.
    pub fn run(
        &mut self,
        mut turn: impl FnMut(&mut Compositor) -> Result<(), Box<dyn Error>>,
    ) -> Result<(), Box<dyn Error>> {
        let mut outcome = Ok(());
        while outcome.is_ok() && self.compositor.is_running() {
            let asleep = Instant::now();
            let deadline = self.compositor.deadline();
            let timeout = deadline.map(|deadline| deadline.saturating_duration_since(asleep));
            outcome = self
                .dispatch_now(timeout)
                .and_then(|()| turn(&mut self.compositor))
                .and_then(|()| self.compositor.display.flush_clients().map_err(Box::from));
        }
        outcome
    }
}

/// What `omorfos-hold` handed the compositor it started (ADR 60).
#[derive(Debug)]
pub struct Handed {
    /// The compositor's end of the connection it was started with.
    holder: UnixStream,
    told: Told,
    /// The compositor's end of its connection to the relay, where programs
    /// reach it through one (ADR 61).
    relay: Option<OwnedFd>,
    /// The socket programs connect to, served where there is no relay, and
    /// where it is.
    socket: UnixListener,
    path: PathBuf,
    /// The card the screens show what the compositor before drew on (ADR
    /// 62).
    card: Option<OwnedFd>,
    /// The seat the holder keeps, for the compositor to take its devices
    /// from (ADR 63).
    seat: Option<HeldSeat>,
}

impl Handed {
    /// Takes what `omorfos-hold` hands over `holder`, the compositor's end
    /// of the connection it was started with: what it is told, and the
    /// descriptors that come with it, in order.
    ///
    /// # Errors
    ///
    /// Returns an error if nothing is handed over, or if no socket with a
    /// name comes with it.
    pub fn take(holder: UnixStream) -> Result<Self, Box<dyn Error>> {
        let (text, fds) = hold::take(&holder)?;
        let told = Told::read(&text);
        let mut fds = fds.into_iter();
        // Relayed, the connection to the relay comes first, and the socket
        // after it only for its name: the relay serves it (ADR 61).
        let relay = told.relayed.then(|| fds.next()).flatten();
        let socket = fds.next().map(UnixListener::from);
        let socket = socket.ok_or("omorfos-hold handed over no socket to serve")?;
        let address = socket.local_addr().ok();
        let path = address.and_then(|address| address.as_pathname().map(Path::to_owned));
        let path = path.ok_or("the socket omorfos-hold handed over has no name")?;
        // Showing what the compositor before drew, its card comes next, and
        // the seat last.
        let card = told.showing.then(|| fds.next()).flatten();
        let seat = told.seat.clone().zip(fds.next());
        let seat = seat.map(|(name, link)| HeldSeat::new(name, UnixStream::from(link)));
        Ok(Self {
            holder,
            told,
            relay,
            socket,
            path,
            card,
            seat,
        })
    }

    /// The seat the holder keeps, for the compositor to take from it rather
    /// than from libseat, if it keeps one; once.
    pub fn seat(&mut self) -> Option<HeldSeat> {
        self.seat.take()
    }
}

/// What programs connect to: a socket the session bound itself, or one
/// handed to it.
trait Listening {
    /// The next program waiting to connect, if one is.
    fn next(&self) -> io::Result<Option<UnixStream>>;
}

impl Listening for ListeningSocket {
    fn next(&self) -> io::Result<Option<UnixStream>> {
        self.accept()
    }
}

impl Listening for UnixListener {
    fn next(&self) -> io::Result<Option<UnixStream>> {
        let waiting = |error: io::Error| {
            let none = error.kind() == io::ErrorKind::WouldBlock;
            none.then_some(None).ok_or(error)
        };
        self.accept()
            .map(|(stream, _)| Some(stream))
            .or_else(waiting)
    }
}

/// Takes on every program the relay has handed over `relay`; once it has
/// gone, steps down, and says it is to hear no more of it.
fn take_relayed(relay: BorrowedFd<'_>, compositor: &mut Compositor) -> PostAction {
    loop {
        match omorfos_ipc::relay::receive(relay) {
            Ok(Some(Received {
                hand: Some(Hand::Program(program)),
                fds,
            })) => {
                // One that cannot be taken has its connection closed, and
                // the relay lets the program go.
                let stream = fds.into_iter().next().map(UnixStream::from);
                let _ = stream.map(|stream| compositor.insert_relayed(stream, program));
            }
            Ok(Some(Received {
                hand: Some(Hand::Sandboxed(program)),
                fds,
            })) => {
                let stream = fds.into_iter().next().map(UnixStream::from);
                let _ = stream.map(|stream| compositor.insert_relayed_sandboxed(stream, program));
            }
            Ok(Some(Received {
                hand: Some(Hand::Part(program, roles)),
                fds,
            })) => {
                let stream = fds.into_iter().next().map(UnixStream::from);
                let _ = stream.map(|stream| compositor.insert_part(stream, program, roles));
            }
            Ok(Some(Received {
                hand: Some(Hand::Kept),
                ..
            })) => compositor.relay_kept(),
            Ok(Some(Received {
                hand: Some(Hand::Ready),
                ..
            })) => compositor.relay_ready(),
            Ok(Some(Received {
                hand:
                    Some(Hand::Placed {
                        number,
                        toplevel,
                        place,
                    }),
                ..
            })) => compositor.kept_place(number, toplevel, place),
            Ok(Some(Received {
                hand: Some(Hand::Desk(desk)),
                ..
            })) => compositor.relay_desk(&desk),
            // What is not known is passed over.
            Ok(Some(_)) => {}
            Ok(None) => return PostAction::Continue,
            Err(_) => {
                // A broken relay must be replaced even with X clients.
                compositor.step_down(false);
                return PostAction::Remove;
            }
        }
    }
}

/// How long a socket that could not be accepted from is left before it is
/// listened to again.
const AGAIN: Duration = Duration::from_millis(100);

/// Listens to the socket `token` is for again, after [`AGAIN`].
fn listen_again(handle: &LoopHandle<'static, Compositor>, token: Option<RegistrationToken>) {
    let timer = Timer::from_duration(AGAIN);
    let _ = handle.insert_source(timer, move |_, (), compositor| {
        let _ = token.map(|token| compositor.event_loop.enable(&token));
        TimeoutAction::Drop
    });
}

/// Takes on every client waiting to connect.
fn accept_all(
    socket: &impl Listening,
    compositor: &mut Compositor,
    roles: Roles,
) -> io::Result<()> {
    let mut waiting = socket.next();
    while let Ok(Some(stream)) = waiting {
        waiting = compositor
            .insert_client(stream, roles)
            .and_then(|_| socket.next());
    }
    waiting.map(drop)
}

/// What a turn ends with as far as the loop and the letting go of a cut
/// connection after it: the error of whichever failed, or, where both did,
/// one that says both, so that neither is lost.
fn either_failed(
    dispatched: Result<(), calloop::Error>,
    swept: Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    match (dispatched, swept) {
        (Ok(()), swept) => swept,
        (Err(dispatched), Ok(())) => Err(Box::from(dispatched)),
        (Err(dispatched), Err(swept)) => Err(Box::from(format!("{dispatched}, and then {swept}"))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_in_which_nothing_failed_has_not_failed() {
        assert!(either_failed(Ok(()), Ok(())).is_ok());
    }

    #[test]
    fn a_turn_fails_with_the_loops_error_or_with_what_letting_go_said() {
        let dispatched = calloop::Error::IoError(io::Error::other("the loop broke"));
        let failed = either_failed(Err(dispatched), Ok(())).unwrap_err();
        assert_eq!(failed.to_string(), "underlying IO error: the loop broke");

        let swept = Box::from("a connection that was cut was read from");
        let failed = either_failed(Ok(()), Err(swept)).unwrap_err();
        assert_eq!(
            failed.to_string(),
            "a connection that was cut was read from"
        );
    }

    #[test]
    fn a_turn_in_which_both_failed_says_both() {
        let dispatched = calloop::Error::IoError(io::Error::other("the loop broke"));
        let swept = Box::from("a connection that was cut was read from");
        let failed = either_failed(Err(dispatched), Err(swept)).unwrap_err();
        assert_eq!(
            failed.to_string(),
            "underlying IO error: the loop broke, and then a connection that was cut was read from"
        );
    }
}
