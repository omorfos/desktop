//! The watch kept on the compositor's turn while it may be waiting on its
//! X server (#349, ADR 140).
//!
//! Smithay's window manager asks the X server things and waits for each
//! answer on the compositor's own thread, in the turn: in what omorfos
//! asks of it, and in what it does by itself as it hears the X server
//! (`docs/UPSTREAM.md`). An X server that answers nothing, or waits itself
//! on the compositor, freezes the whole desktop, and nothing in the turn
//! can end the wait, as the turn is what waits.
//!
//! So a thread of its own watches. The event loop marks when each turn
//! begins and that it has ended ([`Heartbeat`]), at no cost but a lock
//! taken twice a turn, and without waking the loop. The watch looks as
//! often as the X server is given to answer; the same turn under way at
//! two looks in a row has been under way at least that long, and is
//! stuck. If the X server, asked on a connection of the watch's own, does
//! not answer either, it is what the turn waits on, and if the turn is
//! still stuck once it has been asked, a copy of the window manager's
//! connection is shut down, so that the wait fails and the turn goes on,
//! and the X server is dealt with as one that stops is: started again,
//! the user told why.

use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError, Sender, TryRecvError};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

use smithay::reexports::calloop::ping::{Ping, PingError, PingSource};
use smithay::reexports::calloop::{
    self, EventIterator, EventSource, Poll, PostAction, Readiness, Token, TokenFactory,
};
use x11rb::errors::ConnectError;
use x11rb::rust_connection::RustConnection;

use super::Bounded;

/// The compositor's turn, as the watch sees it.
#[derive(Debug, Default)]
pub(crate) struct Turn {
    /// When the turn under way began, or none while the loop sleeps
    /// between turns.
    began: Mutex<Option<Instant>>,
}

impl Turn {
    fn mark(&self, began: Option<Instant>) {
        *self.began.lock().unwrap_or_else(PoisonError::into_inner) = began;
    }

    fn began(&self) -> Option<Instant> {
        *self.began.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// The watch kept for one window manager: it goes as this is dropped.
#[derive(Debug)]
pub(crate) struct Watch {
    /// Dropped to end the watch. Nothing is ever sent.
    _kept: Sender<()>,
    /// Whether the watch has cut its X server off, the one of this window
    /// manager and no other.
    cut: Arc<AtomicBool>,
}

impl Watch {
    /// Whether the watch has cut its X server off: one that stopped is
    /// then one that did not answer.
    pub(crate) fn cut(&self) -> bool {
        self.cut.load(Ordering::Acquire)
    }
}

/// What in the event loop marks the turn: begun as the loop wakes, ended
/// as it goes to sleep. It wakes the loop itself only when the watch has
/// cut an X server off, so that what follows is dealt with at once.
#[derive(Debug)]
pub(crate) struct Heartbeat {
    turn: Arc<Turn>,
    woken: PingSource,
}

impl Heartbeat {
    /// Marks `turn` for the event loop it is put in, which it is put in
    /// in a turn under way: that turn is marked as beginning now.
    pub(crate) fn new(turn: Arc<Turn>, woken: PingSource) -> Self {
        turn.mark(Some(Instant::now()));
        Self { turn, woken }
    }
}

impl EventSource for Heartbeat {
    type Event = ();
    type Metadata = ();
    type Ret = ();
    type Error = PingError;

    const NEEDS_EXTRA_LIFECYCLE_EVENTS: bool = true;

    fn process_events<F>(
        &mut self,
        readiness: Readiness,
        token: Token,
        callback: F,
    ) -> Result<PostAction, Self::Error>
    where
        F: FnMut(Self::Event, &mut Self::Metadata) -> Self::Ret,
    {
        self.woken.process_events(readiness, token, callback)
    }

    fn register(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        self.woken.register(poll, factory)
    }

    fn reregister(&mut self, poll: &mut Poll, factory: &mut TokenFactory) -> calloop::Result<()> {
        self.woken.reregister(poll, factory)
    }

    fn unregister(&mut self, poll: &mut Poll) -> calloop::Result<()> {
        self.woken.unregister(poll)
    }

    fn before_sleep(&mut self) -> calloop::Result<Option<(Readiness, Token)>> {
        self.turn.mark(None);
        Ok(None)
    }

    fn before_handle_events(&mut self, _: EventIterator<'_>) {
        self.turn.mark(Some(Instant::now()));
    }
}

/// Keeps the watch on `turn` for the window manager whose connection to
/// the X server numbered as `display` says `socket` is a copy of, the X
/// server given `within` to answer, and `woken` to wake the loop by once
/// it is cut off. The watch looks every `within`, and goes as what is
/// returned is dropped, as the window manager is let go of or could not
/// be started.
///
/// Where no thread can be started, the turn is not watched, as before
/// there was a watch; [`omorfos_ipc::threads::start`] has said so.
pub(crate) fn watch(
    turn: Arc<Turn>,
    (socket, display): (UnixStream, String),
    within: Duration,
    woken: Ping,
) -> Option<Watch> {
    let (kept, watching) = mpsc::channel::<()>();
    let cut = Arc::new(AtomicBool::new(false));
    let cutting = Arc::clone(&cut);
    let started = omorfos_ipc::threads::start("omorfos: X watch", move || {
        let mut seen = None;
        // Until the window manager is let go of. Nothing is ever sent.
        while let Err(RecvTimeoutError::Timeout) = watching.recv_timeout(within) {
            let began = turn.began();
            // The same turn as a look before: under way for at least as
            // long as the X server is given. Seen twice, a turn under way
            // as the whole session was stopped, and the watch with it, as
            // the machine was by a debugger, is not taken for stuck.
            let stuck = began.is_some() && began == seen;
            seen = began;
            // Asking takes time, as long as `within`: a turn that went on
            // meanwhile was not waiting on the X server after all, and a
            // window manager let go of meanwhile is not to be cut.
            let wanted = || matches!(watching.try_recv(), Err(TryRecvError::Empty));
            if stuck && !answers(&display, within) && turn.began() == began && wanted() {
                cutting.store(true, Ordering::Release);
                // Already shut down, by the X server's going, it has
                // nothing to cut: that error is the cut done.
                let _ = socket.shutdown(Shutdown::Both);
                woken.ping();
                break;
            }
        }
    });
    started.ok().map(|_| Watch { _kept: kept, cut })
}

/// Whether the X server numbered as `display` says (`:N`) answers a
/// connection of its own within `within`. One stuck as the turn is, or
/// waiting on the compositor, does not: one that does is not what the
/// turn waits on. Turning the connection away is answering, as one that
/// has as many programs as it takes does, or would were it to ask for
/// authorisation.
fn answers(display: &str, within: Duration) -> bool {
    let connected = Bounded::connect(display, within).ok();
    connected.is_some_and(|stream| {
        let set_up = RustConnection::connect_to_stream(stream, 0);
        matches!(
            set_up,
            Ok(_) | Err(ConnectError::SetupFailed(_) | ConnectError::SetupAuthenticate(_))
        )
    })
}

#[cfg(test)]
mod tests {
    use std::io::{ErrorKind, Read, Write};

    use smithay::reexports::calloop::EventLoop;
    use smithay::reexports::calloop::ping::make_ping;
    use smithay::reexports::rustix::net::{self, SocketFlags};

    use super::*;
    use crate::x11::tests::a_stand_in_x_server;

    #[test]
    fn a_turn_is_marked_from_when_the_loop_wakes_until_it_sleeps_again_and_a_ping_wakes_it() {
        let mut event_loop: EventLoop<'_, u32> = EventLoop::try_new().unwrap();
        let turn = Arc::new(Turn::default());
        assert_eq!(turn.began(), None, "no turn yet");
        let before = Instant::now();
        let (ping, woken) = make_ping().unwrap();
        let heartbeat = Heartbeat::new(Arc::clone(&turn), woken);
        // Put in the loop in a turn, as the compositor does, that turn is
        // under way.
        assert!(turn.began().is_some_and(|began| began >= before));
        let handle = event_loop.handle();
        let token = handle
            .insert_source(heartbeat, |(), (), pinged| *pinged += 1)
            .unwrap();

        let before = Instant::now();
        let mut pinged = 0;
        ping.ping();
        event_loop.dispatch(Duration::ZERO, &mut pinged).unwrap();
        assert_eq!(pinged, 1);
        // Still under way once the loop has heard what woke it, as the
        // turn goes on after it until the loop sleeps again.
        assert!(turn.began().is_some_and(|began| began >= before));

        handle.update(&token).unwrap();
        handle.remove(token);
        event_loop.dispatch(Duration::ZERO, &mut pinged).unwrap();
        assert_eq!(pinged, 1, "taken out of the loop, it is heard no more");
    }

    /// A watch, looking every `within`, on a turn under way since a moment
    /// ago and never ending, for a window manager of the stand-in X server
    /// at `display`: its connection, kept as Smithay keeps it, and the
    /// other end, as the X server's.
    fn watching(display: &str, within: Duration) -> (Arc<Turn>, Watch, [UnixStream; 2]) {
        let turn = Arc::new(Turn::default());
        turn.mark(Some(Instant::now()));
        let (manager, other) = UnixStream::pair().unwrap();
        let (woken, _source) = make_ping().unwrap();
        let copy = manager.try_clone().unwrap();
        let watch = watch(Arc::clone(&turn), (copy, display.to_owned()), within, woken);
        other.set_nonblocking(true).unwrap();
        (turn, watch.unwrap(), [manager, other])
    }

    /// Whether the window manager's connection, whose other end is
    /// `other`, has been cut.
    fn is_cut(mut other: &UnixStream) -> bool {
        match other.read(&mut [0]) {
            Ok(read) => read == 0,
            Err(error) => {
                assert_eq!(error.kind(), ErrorKind::WouldBlock);
                false
            }
        }
    }

    #[test]
    fn a_turn_stuck_on_an_x_server_that_answers_nothing_has_its_window_manager_cut_off() {
        let (display, _, _listening) = a_stand_in_x_server(8);
        let (_turn, watch, [_manager, other]) = watching(&display, Duration::from_millis(100));
        let given = Instant::now() + Duration::from_secs(5);
        while !is_cut(&other) && Instant::now() < given {
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(is_cut(&other), "not cut off");
        assert!(watch.cut());
    }

    /// Has the watch of a turn stuck on the stand-in X server ask it
    /// whether it answers, and once it has, does `meanwhile` with the
    /// turn and the watch, which is kept if it is given back; then says
    /// whether the window manager's connection was cut, and the cut
    /// told, a while after.
    fn cut_after(meanwhile: impl FnOnce(&Turn, Watch) -> Option<Watch>) -> (bool, bool) {
        // Long enough for the test to do what it does while the X server
        // is asked, before it is taken not to answer, on a loaded machine.
        let within = Duration::from_secs(1);
        let (display, _, listening) = a_stand_in_x_server(8);
        let (turn, watch, [_manager, other]) = watching(&display, within);
        // Asked at the second look.
        let _asking = net::accept_with(&listening, SocketFlags::CLOEXEC).unwrap();
        let told = Arc::clone(&watch.cut);
        let _kept = meanwhile(&turn, watch);
        std::thread::sleep(within * 3);
        (is_cut(&other), told.load(Ordering::Acquire))
    }

    #[test]
    fn a_turn_that_goes_on_while_the_x_server_is_asked_has_nothing_cut_off() {
        let cut = cut_after(|turn, watch| {
            turn.mark(None);
            Some(watch)
        });
        assert_eq!(cut, (false, false));
    }

    #[test]
    fn a_window_manager_let_go_of_while_its_x_server_is_asked_is_not_cut_off() {
        let cut = cut_after(|_, watch| {
            drop(watch);
            None
        });
        assert_eq!(cut, (false, false));
    }

    #[test]
    fn an_x_server_that_turns_a_connection_away_has_answered() {
        let (display, _, listening) = a_stand_in_x_server(8);
        let refusing = omorfos_ipc::threads::start("a full x server", move || {
            let connection = net::accept_with(&listening, SocketFlags::CLOEXEC).unwrap();
            let mut connection = UnixStream::from(connection);
            // Asked to set up, with no authorisation, it answers that it
            // failed, saying why in two letters, made four.
            connection.read_exact(&mut [0; 12]).unwrap();
            let failed = [0, 2, 11, 0, 0, 0, 1, 0, b'n', b'o', 0, 0];
            connection.write_all(&failed).unwrap();
        })
        .unwrap();
        assert!(answers(&display, Duration::from_secs(5)));
        refusing.join().unwrap();
    }
}
