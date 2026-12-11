//! The server side of the IPC socket.
//!
//! Peers are other programs of the same user: panels, scripts, `omorfosctl`.
//! They are still treated as untrusted in one respect that matters to a
//! compositor: none of them may make it wait or grow without bound. All
//! socket I/O is non-blocking, messages and buffers are capped, and a peer
//! that breaks a rule is simply dropped.

use std::collections::HashMap;
use std::fs;
use std::io::{self, Read, Write};
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use omorfos_config::{Action, OfferedMode};
use omorfos_core::WindowId;
use omorfos_ipc::{
    LONGEST_COPY, LONGEST_RADIO_KIND, MAX_MESSAGE, MOST_RADIOS, PROTOCOL, Placed, Reply, Request,
    State, Window, Workspace, decode, encode,
};
use serde::Deserialize;
use smithay::reexports::calloop::RegistrationToken;
use smithay::reexports::rustix::net::sockopt::socket_peercred;
use smithay::utils::{Logical, Rectangle};

use crate::outputs::Head;
use crate::{Compositor, bridge};

/// The most peers served at once. Further connections are refused.
const MAX_PEERS: usize = 32;

/// The most unsent output held for one peer, in bytes. A peer that falls
/// further behind than this is not reading, and is dropped.
const MAX_BACKLOG: usize = 1024 * 1024;

/// The most requests read from one peer in a turn: more than a peer that
/// is served sends between two, and few enough that one that never stops
/// writing does not keep the turn from ending. The rest are read in the
/// turns after.
const MOST_LINES: usize = 64;

/// How long to wait before trying again to send a peer what its socket
/// would not take.
const RETRY: Duration = Duration::from_millis(20);

/// The listening socket and the peers connected to it.
#[derive(Debug)]
pub(crate) struct Server {
    listener: UnixListener,
    path: PathBuf,
    /// The user who may connect: the owner of the socket file.
    owner: u32,
    peers: Vec<Peer>,
    /// The state last sent to subscribers, and what it was made from.
    published: Option<Published>,
    /// Whether the session was locked, and its locker covered, as last
    /// sent to those that follow only that.
    told_lock: Option<omorfos_ipc::Lock>,
    /// When peers that could not be sent everything are tried again, or
    /// the socket listened to again.
    pub(crate) retry: Option<Instant>,
    /// What wakes the event loop when a peer connects.
    listening: Option<RegistrationToken>,
    /// Whether the socket is not being listened to, as one that could not
    /// be accepted from, when no descriptor was left; it is tried again at
    /// each turn, and listened to again once it can be.
    paused: bool,
}

/// The state last sent to subscribers, with what it was made from that
/// is not in it as it is: so that a turn in which none of it changed need
/// not make the state again to know it is the same.
#[derive(Debug)]
struct Published {
    /// As it was sent, within what a message may be.
    state: State,
    /// The count of the desktop's and the screens' changes then.
    changes: u64,
    /// What was said then, before the state was cut to fit.
    said: Said,
}

/// What the state says that the compositor keeps as it is, before the
/// state is cut to fit a message.
#[derive(Debug)]
struct Said {
    problems: Vec<String>,
    advice: Vec<String>,
    events: Vec<String>,
    radios: Vec<omorfos_ipc::Radio>,
}

impl Said {
    fn of(state: &State) -> Self {
        Self {
            problems: state.problems.clone(),
            advice: state.advice.clone(),
            events: state.events.clone(),
            radios: state.radios.clone(),
        }
    }
}

/// What a peer that is sent the state whenever it changes wants it for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Follows {
    /// To know it.
    State,
    /// To show the user what is wrong, so that the compositor need not.
    Problems,
    /// To know only whether the session is locked, and its locker
    /// covered, which however many windows there are is a short line.
    Lock,
}

#[derive(Debug)]
struct Peer {
    stream: UnixStream,
    /// Bytes received that do not yet end in a newline.
    inbox: Vec<u8>,
    /// Bytes still to be sent.
    outbox: Vec<u8>,
    /// Whether it is sent the state whenever that changes, and what for.
    follows: Option<Follows>,
    /// Subscribed, but not yet sent the state for the first time.
    waiting: bool,
    alive: bool,
    /// Whether it still takes what is sent it. A write to it that fails
    /// does not end it at once: it may have said something, and gone,
    /// before that was read. It is read once more, as each turn reads
    /// before it writes, and let go of at the next write.
    listening: bool,
    /// What wakes the event loop when the peer writes, to be removed with
    /// the peer.
    wake: Option<RegistrationToken>,
    /// What it says the programs it speaks for ask the session to be kept
    /// from, while it is connected.
    kept: Kept,
    /// What it says of the machine's radios, if it speaks for them, while
    /// it is connected.
    radios: Option<Vec<omorfos_ipc::Radio>>,
}

/// What programs ask the session to be kept from, through peers that
/// speak for them: going idle, or only sleeping.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Kept {
    pub(crate) idle: bool,
    pub(crate) sleep: bool,
}

impl Server {
    /// Starts listening at `path`, replacing a socket left behind by an
    /// earlier run. The socket is readable and writable by its owner only.
    fn bind(path: PathBuf) -> io::Result<Self> {
        // A leftover file would make the bind fail. If there is none, the
        // removal fails instead, harmlessly.
        let _ = fs::remove_file(&path);
        let owner_only = fs::Permissions::from_mode(0o600);
        UnixListener::bind(&path)
            .and_then(|listener| fs::set_permissions(&path, owner_only).map(|()| listener))
            .and_then(|listener| listener.set_nonblocking(true).map(|()| listener))
            .and_then(|listener| fs::metadata(&path).map(|socket| (listener, socket.uid())))
            .map(|(listener, owner)| Self {
                listener,
                path,
                owner,
                peers: Vec::new(),
                published: None,
                told_lock: None,
                retry: None,
                listening: None,
                paused: false,
            })
    }

    /// Takes on the connections waiting, up to the limit, turning away any
    /// that are not from the socket's owner. `wake` arranges for the event
    /// loop to be woken when a peer that was taken on writes. Returns
    /// whether one waiting could not be taken, as when no descriptor is
    /// left for it.
    fn accept(&mut self, wake: impl Fn(&UnixStream) -> Option<RegistrationToken>) -> bool {
        loop {
            let (stream, _) = match self.listener.accept() {
                Ok(accepted) => accepted,
                Err(error) => return error.kind() != io::ErrorKind::WouldBlock,
            };
            let trusted = same_user(
                socket_peercred(&stream).ok().map(|peer| peer.uid.as_raw()),
                self.owner,
            );
            let room = self.peers.len() < MAX_PEERS;
            let ready = stream.set_nonblocking(true).is_ok();
            self.peers.extend((trusted && room && ready).then(|| {
                let woken = wake(&stream);
                Peer::new(stream, woken)
            }));
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

/// Whether a peer may use the socket: only if its user is known and is the
/// owner.
fn same_user(peer: Option<u32>, owner: u32) -> bool {
    peer == Some(owner)
}

impl Peer {
    /// A peer just taken on, over `stream`, which `wake` wakes the event
    /// loop for when it writes.
    const fn new(stream: UnixStream, wake: Option<RegistrationToken>) -> Self {
        Self {
            stream,
            inbox: Vec::new(),
            outbox: Vec::new(),
            follows: None,
            waiting: false,
            alive: true,
            listening: true,
            wake,
            kept: Kept {
                idle: false,
                sleep: false,
            },
            radios: None,
        }
    }

    /// Reads what has arrived and returns the complete lines, no more than
    /// [`MOST_LINES`]; what is left is read in the turns after.
    ///
    /// Lines are taken out as they arrive, so that no more than one message
    /// and one read is ever held, however fast the peer writes.
    fn read_lines(&mut self) -> Vec<Vec<u8>> {
        let mut chunk = [0; 4096];
        let mut lines = Vec::new();
        // What was read and not taken a turn before comes first.
        self.take_lines(&mut lines);
        while self.alive && lines.len() < MOST_LINES {
            match self.stream.read(&mut chunk) {
                Ok(length) if length > 0 => {
                    self.inbox.extend_from_slice(&chunk[..length]);
                    self.take_lines(&mut lines);
                }
                Err(error) if error.kind() == io::ErrorKind::WouldBlock => break,
                // The peer closed the connection, or it failed.
                _ => self.alive = false,
            }
        }
        lines
    }

    /// Whether it has said more than was read of it in the turn: a whole
    /// line, still to be answered. What is still in its socket wakes the
    /// loop by itself.
    fn more(&self) -> bool {
        self.inbox.contains(&b'\n')
    }

    /// Moves the complete lines out of the inbox. A line longer than a
    /// message may be ends the connection, whether or not it is finished.
    fn take_lines(&mut self, lines: &mut Vec<Vec<u8>>) {
        while lines.len() < MOST_LINES
            && let Some(end) = self.inbox.iter().position(|byte| *byte == b'\n')
        {
            let line: Vec<u8> = self.inbox.drain(..=end).collect();
            self.alive &= line.len() <= MAX_MESSAGE;
            lines.extend(self.alive.then_some(line));
        }
        // What is left is the start of a line, with its newline still to
        // come. One this long is not a message, and waiting for its end
        // would mean buffering it.
        self.alive &= self.inbox.len() < MAX_MESSAGE;
    }

    fn queue(&mut self, reply: &Reply) {
        self.outbox.extend_from_slice(encode(reply).as_bytes());
    }

    /// Sends as much queued output as the socket will take right now. Once
    /// a write fails, nothing more is kept for the peer, and at the next
    /// it is let go of, having been read once more in between.
    fn flush(&mut self) {
        self.alive &= self.listening;
        match self.stream.write(&self.outbox) {
            Ok(sent) => drop(self.outbox.drain(..sent)),
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => {}
            Err(_) => {
                self.listening = false;
                self.outbox.clear();
            }
        }
        self.alive &= self.outbox.len() <= MAX_BACKLOG;
    }
}

impl Compositor {
    /// Starts serving the IPC protocol on a socket at `path`.
    ///
    /// Programs started by the compositor are told where it is through the
    /// `OMORFOS_SOCKET` environment variable.
    ///
    /// # Errors
    ///
    /// Returns an error if the socket cannot be created.
    pub fn listen_ipc(&mut self, path: impl Into<PathBuf>) -> io::Result<()> {
        Server::bind(path.into()).map(|mut server| {
            // Lasts as long as the session: the socket is never replaced.
            server.listening = self.wake_on(&server.listener);
            self.ipc = Some(server);
        })
    }

    /// Whether a program is connected that shows the user what is wrong.
    pub(crate) fn problems_shown_elsewhere(&self) -> bool {
        let peers = self.ipc.iter().flat_map(|server| &server.peers);
        let mut showing = peers.filter(|peer| peer.follows == Some(Follows::Problems));
        showing.any(|peer| peer.alive)
    }

    /// What the peers connected say programs ask the session to be kept
    /// from, all together.
    pub(crate) fn kept_from(&self) -> Kept {
        let peers = self.ipc.iter().flat_map(|server| &server.peers);
        peers.fold(Kept::default(), |all, peer| Kept {
            idle: all.idle || peer.kept.idle,
            sleep: all.sleep || peer.kept.sleep,
        })
    }

    /// Where the IPC socket is, if one is being served.
    pub(crate) fn ipc_path(&self) -> Option<&Path> {
        self.ipc.as_ref().map(|server| server.path.as_path())
    }

    /// Accepts new peers and answers the requests that have arrived.
    pub(crate) fn serve_ipc(&mut self) {
        // The server is moved out while peers are taken on, because each
        // is listened to by the compositor's event loop, and put back
        // before what they ask is read.
        let Some(mut server) = self.ipc.take() else {
            return;
        };
        // One that cannot be taken on is neither the end of the session nor
        // a reason to spin on a socket that stays ready: the socket is not
        // listened to, but tried again a moment later.
        let failed = server.accept(|stream| self.wake_on(stream));
        if failed != server.paused {
            server.paused = failed;
            let listening = server.listening;
            let _ = listening.map(|token| {
                if failed {
                    self.event_loop.disable(&token)
                } else {
                    self.event_loop.enable(&token)
                }
            });
        }
        if failed {
            let said = self.words.say("no-descriptors", &[]);
            self.refused.say(&said);
        }
        let peers = server.peers.len();
        self.ipc = Some(server);
        // What each peer asked is answered with the server back, as an
        // answer may start a program, which is to be told where the socket
        // is, or ask what the peers keep the session from. Each request is
        // read and answered before the next is decoded, so that no more
        // than one peer's lines and one request are held at a time.
        for at in 0..peers {
            let lines = self.with_peer(at, Peer::read_lines);
            for line in lines.into_iter().flatten() {
                self.answer_line(at, line);
            }
        }
    }

    /// Answers what the peer at `at` asked in `line`, or tells it why that
    /// is not a request.
    fn answer_line(&mut self, at: usize, line: Vec<u8>) {
        let request = String::from_utf8(line).map_err(|error| error.to_string());
        let request = request.and_then(|line| decode::<Request>(&line));
        let reply = match request {
            // Answered when the state is next published, moments from
            // now, so that it is sent once and not twice.
            Ok(Request::Subscribe) => {
                self.with_peer(at, |peer| {
                    peer.follows = peer.follows.or(Some(Follows::State));
                    peer.waiting = true;
                });
                None
            }
            Ok(Request::FollowLock) => {
                self.with_peer(at, |peer| {
                    peer.follows = peer.follows.or(Some(Follows::Lock));
                    peer.waiting = true;
                });
                None
            }
            Ok(Request::ShowProblems) => {
                self.with_peer(at, |peer| {
                    peer.follows = Some(Follows::Problems);
                    peer.waiting = true;
                });
                None
            }
            Ok(Request::Hold { idle, sleep }) => {
                self.with_peer(at, |peer| peer.kept = Kept { idle, sleep });
                Some(Reply::Done)
            }
            Ok(Request::Radios { radios })
                if radios.len() > MOST_RADIOS
                    || radios
                        .iter()
                        .any(|radio| radio.kind.len() > LONGEST_RADIO_KIND) =>
            {
                let message = format!(
                    "too many radios, or one named too long: at most {MOST_RADIOS}, each in \
                     {LONGEST_RADIO_KIND} bytes"
                );
                Some(Reply::Error { message })
            }
            Ok(Request::Radios { radios }) => {
                // Kept with the compositor too, as the state is made in
                // `publish_ipc`, while the server is out of its hands.
                self.radios.clone_from(&radios);
                self.with_peer(at, |peer| peer.radios = Some(radios));
                Some(Reply::Done)
            }
            Ok(request) => Some(self.answer(request)),
            Err(message) => Some(Reply::Error { message }),
        };
        let _ = reply.map(|reply| self.with_peer(at, |peer| peer.queue(&reply)));
    }

    /// Does `done` to the peer at `at`, which is there: peers are only
    /// taken on, or let go of, while the server is out, which it never is
    /// while they are answered.
    fn with_peer<T>(&mut self, at: usize, done: impl FnOnce(&mut Peer) -> T) -> Option<T> {
        let peer = self
            .ipc
            .as_mut()
            .and_then(|server| server.peers.get_mut(at));
        peer.map(done)
    }

    /// Sends subscribers the state if it changed, and sends everyone what
    /// is queued for them. Peers that have gone or misbehaved are dropped.
    ///
    /// A peer whose socket would not take everything is tried again a
    /// little after `now`.
    pub(crate) fn publish_ipc(&mut self, now: Instant) {
        let Some(mut server) = self.ipc.take() else {
            return;
        };
        // Made again only for a peer that follows it, and only once
        // something it is made of has changed, or a peer has just asked.
        let of_state = |peer: &Peer| peer.follows.is_some_and(|follows| follows != Follows::Lock);
        let follows = server.peers.iter().any(of_state);
        let same = server
            .published
            .as_ref()
            .is_some_and(|published| self.as_published(published));
        let waiting = server
            .peers
            .iter()
            .any(|peer| peer.waiting && of_state(peer));
        if follows && (!same || waiting) {
            let made = self.ipc_state();
            let said = Said::of(&made);
            let state = crate::fitted::fitted(made);
            let told = server.published.as_ref().map(|published| &published.state);
            let changed = told != Some(&state);
            let update = Reply::State(state.clone());
            for peer in server.peers.iter_mut().filter(|peer| of_state(peer)) {
                if changed || peer.waiting {
                    peer.queue(&update);
                    peer.waiting = false;
                }
            }
            server.published = Some(Published {
                state,
                changes: self.changes,
                said,
            });
        }
        // Made each turn, as it costs nothing, and sent only as it changes.
        let lock = self.ipc_lock();
        let changed = server.told_lock != Some(lock);
        let of_lock = |peer: &&mut Peer| peer.follows == Some(Follows::Lock);
        for peer in server.peers.iter_mut().filter(of_lock) {
            if changed || peer.waiting {
                peer.queue(&Reply::Lock(lock));
                peer.waiting = false;
            }
        }
        server.told_lock = Some(lock);
        for peer in &mut server.peers {
            peer.flush();
        }
        let gone = server.peers.iter().filter(|peer| !peer.alive);
        gone.filter_map(|peer| peer.wake)
            .for_each(|wake| self.event_loop.remove(wake));
        server.peers.retain(|peer| peer.alive);
        // What a peer that has gone said of the radios goes with it.
        let said = server.peers.iter().find_map(|peer| peer.radios.clone());
        self.radios = said.unwrap_or_default();
        // A peer that has said more than was read, or has not been sent
        // everything, is gone back to soon.
        let behind = server
            .peers
            .iter()
            .any(|peer| !peer.outbox.is_empty() || peer.more());
        server.retry = (behind || server.paused).then(|| now + RETRY);
        self.ipc = Some(server);
    }

    fn answer(&mut self, request: Request) -> Reply {
        match request {
            Request::Version => Reply::Version {
                protocol: PROTOCOL,
                compositor: env!("CARGO_PKG_VERSION").to_owned(),
            },
            // A subscription is answered in `publish_ipc`, and what is
            // held is kept with its peer; should one get here it is treated
            // as asking for the state once.
            Request::State
            | Request::Subscribe
            | Request::ShowProblems
            | Request::Hold { .. }
            | Request::Radios { .. } => Reply::State(crate::fitted::fitted(self.ipc_state())),
            // As `FollowLock` would be once, should it get here.
            Request::LockState | Request::FollowLock => Reply::Lock(self.ipc_lock()),
            Request::Placed => Reply::Placed(self.placed()),
            Request::Frames => {
                let screens = self.ipc_screens().into_iter();
                Reply::Frames(
                    screens
                        .map(|screen| self.animation.frames.of(&screen.name))
                        .collect(),
                )
            }
            Request::Reload => {
                self.reload_config();
                Reply::Done
            }
            Request::Sleeping { sleeping } => {
                self.sleeping(sleeping);
                Reply::Done
            }
            Request::Perform { action } => match Action::deserialize(action) {
                Ok(action) => match self.objection(&action) {
                    None => {
                        self.perform(&action);
                        Reply::Done
                    }
                    Some(message) => Reply::Error { message },
                },
                Err(error) => Reply::Error {
                    message: format!("not an action: {error}"),
                },
            },
            Request::Copy { text } if text.len() > LONGEST_COPY => Reply::Error {
                message: format!("too long to copy: {} bytes, of {LONGEST_COPY}", text.len()),
            },
            Request::Copy { text } => {
                self.copy(text.into());
                Reply::Done
            }
            Request::Activate { window } => {
                let id = WindowId::from_raw(window);
                if self.desktop.window(id).is_some() {
                    self.desktop.activate(id);
                    Reply::Done
                } else {
                    Reply::Error {
                        message: format!("there is no window {window}"),
                    }
                }
            }
        }
    }

    /// Why an action cannot be carried out, if it names something that does
    /// not exist. A key binding doing the same is quietly ignored; a peer
    /// is told, because it has no screen to see that nothing happened.
    fn objection(&self, action: &Action) -> Option<String> {
        match action {
            // One past the last is made when asked for.
            Action::Workspace(number) | Action::MoveToWorkspace(number) => {
                (bridge::workspace_index(*number) > self.desktop.workspace_count())
                    .then(|| format!("there is no workspace {}", number.get()))
            }
            Action::JoinWorkspace(id) => {
                let mut places = self.desktop.workspaces();
                let roomy = places.any(|place| place.id.get() == *id && place.room);
                (!roomy).then(|| format!("no workspace {id} has room for a window"))
            }
            // What locks before sleep has to know at once that nothing
            // will, rather than hold the machine awake waiting.
            Action::Lock => self
                .config()
                .general
                .locker
                .command()
                .is_none()
                .then(|| self.words.say("no-locker", &[])),
            _ => None,
        }
    }

    /// Where each window that can be seen is on each screen it is on, the
    /// one on top first: those over the panels, then the rest. Each is its
    /// frame, and how far a picture of it by itself reaches beyond that.
    fn placed(&self) -> Vec<Placed> {
        let mut top_first: Vec<_> = self.scene.iter().rev().collect();
        top_first.sort_by_key(|shown| !shown.over);
        // Nothing of a window rolled up into its titlebar is to be seen.
        let seen = top_first.into_iter().filter(|shown| !shown.shaded);
        let pixels = |units: i32| u32::try_from(units).unwrap_or_default();
        let mut placed = Vec::new();
        for shown in seen {
            let outer = shown.outer;
            let size = (outer.size.width, outer.size.height);
            let size = (size.0.cast_signed(), size.1.cast_signed());
            let area = Rectangle::new((outer.origin.x, outer.origin.y).into(), size.into());
            // All of a picture of it by itself, which takes in its frame.
            let portrayed = self.portrayed(shown.id);
            let pictured = portrayed.map_or(area, |(all, _)| all.merge(area));
            let on = self.heads.iter().filter_map(|head| {
                let screen = head.area();
                let part = area.intersection(screen)?;
                let from = part.loc - screen.loc;
                let scale = head.scale;
                // Each side, in the screen's pixels from its corner.
                let sides = |of: Rectangle<i32, Logical>| {
                    let (near, far) = (of.loc - screen.loc, of.loc + of.size - screen.loc);
                    [near.x, near.y, far.x, far.y].map(|along| scale.pixels(along))
                };
                let (inner, all) = (sides(part), sides(pictured));
                Some(Placed {
                    id: shown.id.raw(),
                    handle: self.handle_of(shown.id),
                    output: head.output.name(),
                    x: pixels(scale.pixels(from.x)),
                    y: pixels(scale.pixels(from.y)),
                    width: pixels(scale.pixels(part.size.w)),
                    height: pixels(scale.pixels(part.size.h)),
                    reach: [
                        pixels(inner[0] - all[0]),
                        pixels(inner[1] - all[1]),
                        pixels(all[2] - inner[2]),
                        pixels(all[3] - inner[3]),
                    ],
                })
            });
            placed.extend(on);
        }
        placed
    }

    /// The screens, in the order they stand, and the ways each can be
    /// driven, written as the configuration writes a mode; and then those
    /// that mirror another, where that one stands, and those that are off,
    /// standing nowhere.
    fn ipc_screens(&self) -> Vec<omorfos_ipc::Screen> {
        let written = |mode: Option<&OfferedMode>| mode.map_or_default(ToString::to_string);
        let screen = |head: &Head, area: Rectangle<i32, Logical>, mirrors: String, off: bool| {
            let mut modes = head.modes.clone();
            let largest = |mode: &OfferedMode| {
                let pixels = u32::from(mode.width) * u32::from(mode.height);
                std::cmp::Reverse((pixels, mode.width, mode.refresh))
            };
            modes.sort_by_key(largest);
            modes.dedup_by_key(|mode| (mode.width, mode.height, mode.refresh));
            omorfos_ipc::Screen {
                name: head.output.name(),
                x: area.loc.x,
                y: area.loc.y,
                width: area.size.w.unsigned_abs(),
                height: area.size.h.unsigned_abs(),
                mode: written(head.mode.as_ref()),
                preferred: written(head.modes.iter().find(|mode| mode.preferred)),
                modes: modes.iter().map(ToString::to_string).collect(),
                mirrors,
                off,
                says: head.identity().map(|identity| omorfos_ipc::Says {
                    maker: identity.maker.clone(),
                    product: identity.product,
                    name: identity.name.clone(),
                    serial: identity.serial.clone(),
                }),
                known: head.known().to_owned(),
                scale: head.scale.factor().to_string(),
                pixel_width: head.pixels().w.unsigned_abs(),
                pixel_height: head.pixels().h.unsigned_abs(),
            }
        };
        let standing = self.arranged().into_iter().map(|index| {
            let head = &self.heads[index];
            screen(head, head.area(), String::new(), false)
        });
        let mirrors = self.aside.mirrors.iter().map(|mirror| {
            let area = self.area_of(&mirror.source);
            screen(&mirror.head, area, mirror.source.name(), false)
        });
        let dark = self.aside.dark.iter().map(|head| {
            let nowhere = Rectangle::default();
            screen(head, nowhere, String::new(), true)
        });
        standing.chain(mirrors).chain(dark).collect()
    }

    /// Whether the state would be as `published` is: whether what it is
    /// made of is as it was then. A window's handle is made and let go of
    /// with the window, and so is the same while the desktop is; and the
    /// configuration, which names the workspaces, is applied by laying the
    /// screens out again, which is counted among the changes.
    fn as_published(&self, published: &Published) -> bool {
        let (state, said) = (&published.state, &published.said);
        let awake = self.presence.awake.map(crate::lock::Awake::said);
        published.changes == self.changes
            && said.problems == self.problems()
            && said.advice == self.advice()
            && self.events().eq(said.events.iter().map(String::as_str))
            && state.locked == self.is_locked_for_certain()
            && state.veiled == self.is_veiled_for_certain()
            && state.awake.map(|awake| awake.until) == awake
            && said.radios == self.radios
    }

    /// Whether the session is locked, and its locker covered, as the state
    /// says.
    fn ipc_lock(&self) -> omorfos_ipc::Lock {
        omorfos_ipc::Lock {
            locked: self.is_locked_for_certain(),
            veiled: self.is_veiled_for_certain(),
        }
    }

    fn ipc_state(&self) -> State {
        let number = |index: usize| u32::try_from(index + 1).unwrap_or(u32::MAX);
        // The desktop counts outputs in the order they were added, which is
        // the order they are kept in here.
        let output = |index: usize| {
            let head = self.heads.get(index);
            head.map_or_default(|head| head.output.name())
        };
        // What a key would count to: desktops have numbers, and a
        // workspace made for a fullscreen window has none.
        let places = self.desktop.workspaces();
        let numbers: HashMap<(usize, usize), u32> = places
            .filter_map(|place| Some(((place.output, place.index), number(place.desktop?))))
            .collect();
        let ids: HashMap<(usize, usize), u64> = self
            .desktop
            .workspaces()
            .map(|place| ((place.output, place.index), place.id.get()))
            .collect();
        State {
            workspaces: self
                .desktop
                .workspaces()
                .map(|place| Workspace {
                    id: place.id.get(),
                    output: output(place.output),
                    number: place.desktop.map_or(0, number),
                    name: self.workspace_name(&place),
                    active: place.shown,
                    kept: place.kept,
                    windows: place.tiles.iter().map(|id| id.raw()).collect(),
                    room: place.room,
                })
                .collect(),
            windows: self
                .desktop
                .windows()
                .map(|listed| Window {
                    id: listed.window.id.raw(),
                    app_id: listed.window.app_id.clone(),
                    title: listed.window.title.clone(),
                    output: output(listed.output),
                    workspace: numbers
                        .get(&(listed.output, listed.workspace))
                        .copied()
                        .unwrap_or_default(),
                    workspace_id: ids
                        .get(&(listed.output, listed.workspace))
                        .copied()
                        .unwrap_or_default(),
                    focused: listed.focused,
                    shown: listed.shown,
                    minimized: listed.minimized,
                    attention: listed.window.wants_attention(),
                    standing: omorfos_ipc::Standing {
                        shaded: listed.standing.shaded,
                        above: listed.standing.above,
                        sticky: listed.standing.sticky,
                    },
                    handle: self.handle_of(listed.window.id),
                })
                .collect(),
            capturing: self.capturing(),
            problems: self.problems().to_vec(),
            advice: self.advice().to_vec(),
            events: self.events().map(str::to_owned).collect(),
            screens: self.ipc_screens(),
            locked: self.is_locked_for_certain(),
            veiled: self.is_veiled_for_certain(),
            awake: self.presence.awake.map(|awake| omorfos_ipc::Awake {
                until: awake.said(),
            }),
            radios: self.radios.clone(),
            left_out: 0,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_owner_of_the_socket_may_use_it() {
        assert!(same_user(Some(1000), 1000));
        assert!(!same_user(Some(1001), 1000), "another user");
        assert!(
            !same_user(Some(0), 1000),
            "not even root is assumed to be welcome"
        );
        assert!(!same_user(None, 1000), "an unidentified peer");
    }

    #[test]
    fn what_a_peer_said_before_it_went_is_heard_though_nothing_more_can_be_sent_it() {
        // A program that asks for something and ends at once, as the
        // launcher does once a program is picked, may be gone before what
        // it said is read, and then a write to it fails.
        let (ours, theirs) = UnixStream::pair().unwrap();
        ours.set_nonblocking(true).unwrap();
        let mut peer = Peer::new(ours, None);
        (&theirs).write_all(b"asked\n").unwrap();
        drop(theirs);

        // Every peer is written to at the end of each turn, whether or not
        // there is anything to send it.
        peer.flush();
        assert!(peer.alive, "still to be read");

        // The next turn reads it, and answers what it asked, which is not
        // kept for it; at the end of the turn it is let go of.
        assert_eq!(peer.read_lines(), [b"asked\n".to_vec()]);
        peer.queue(&Reply::Done);
        peer.flush();
        assert!(peer.outbox.is_empty(), "nothing is kept for it");
        assert!(!peer.alive, "let go of once what it said was read");
    }
}
