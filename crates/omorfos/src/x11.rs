//! Programs written for X11.
//!
//! They talk to `Xwayland`, an X server that is itself a Wayland client of
//! this compositor, and the compositor is the window manager that X server
//! expects to find. An X11 window is then a window like any other: it is
//! placed, framed, focused and closed by the same desktop model.
//!
//! See `docs/adr/0027-xwayland.md`.

use std::borrow::Cow;
use std::ffi::OsString;
use std::fmt::Display;
use std::io;
use std::os::fd::OwnedFd;
use std::os::unix::net::UnixStream;
use std::process::Stdio;
use std::sync::Arc;
use std::time::{Duration, Instant};

use omorfos_config::{Config, Cursor, X11Scaling};
use omorfos_core::geometry::Rect;
use omorfos_core::{Desktop, WindowId};
use omorfos_ipc::copied::LONGEST_KIND;
use smithay::backend::input::KeyState;
use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::desktop::Window;
use smithay::input::Seat;
use smithay::input::keyboard::{KeyboardTarget, KeysymHandle, ModifiersState};
use smithay::reexports::calloop::RegistrationToken;
use smithay::reexports::calloop::ping::{Ping, make_ping};
use smithay::reexports::rustix::event::{self, PollFd, PollFlags, Timespec};
use smithay::reexports::rustix::io::{Errno, retry_on_intr};
use smithay::reexports::rustix::net::{
    self, AddressFamily, SocketAddrUnix, SocketFlags, SocketType, sockopt,
};
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel::State as ToplevelState;
use smithay::reexports::wayland_server::backend::{ClientId, DisconnectReason};
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DisplayHandle};
use smithay::utils::{IsAlive, Logical, Rectangle, Serial, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::seat::WaylandFocus;
use smithay::wayland::selection::SelectionTarget;
use smithay::wayland::selection::data_device::{
    clear_data_device_selection, current_data_device_selection_userdata,
    request_data_device_client_selection, set_data_device_selection,
};
use smithay::wayland::selection::primary_selection::{
    clear_primary_selection, current_primary_selection_userdata, request_primary_client_selection,
    set_primary_selection,
};
use smithay::wayland::shell::xdg::{ToplevelSurface, XdgToplevelSurfaceData};
use smithay::wayland::xwayland_shell::{XWaylandShellHandler, XWaylandShellState};
use smithay::xwayland::xwm::settings::Value;
use smithay::xwayland::xwm::{Reorder, ResizeEdge, WmWindowProperty, XwmId};
use smithay::xwayland::{X11Surface, X11Wm, XWayland, XWaylandClientData, XwmHandler};
use x11rb::connection::Connection;
use x11rb::protocol::xproto::{AtomEnum, ConnectionExt, PropMode};
use x11rb::rust_connection::{DefaultStream, PollMode, RustConnection, Stream};
use x11rb::utils::RawFdContainer;
use x11rb::wrapper::ConnectionExt as _;

use crate::compositor::{Compositor, Mapped, logical_size, set};
use crate::handlers::{self, Offer};
use crate::input::Wanted;
use crate::restarts::{Cuts, LATELY, Restarts};
use crate::tiles;

mod connections;
mod watchdog;

pub(crate) use connections::Wait;
use watchdog::{Heartbeat, Turn, Watch};

/// What a window is to the program it belongs to.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Role {
    /// A window of a program written for Wayland.
    Xdg(ToplevelSurface),
    /// A window of a program written for X11.
    X11(X11Surface),
}

/// Where a window has been put, and in what state.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Placed {
    /// The part of the frame that is the window's own.
    pub(crate) client: Rect,
    pub(crate) maximized: bool,
    pub(crate) fullscreen: bool,
    /// Whether it fills a part of a workspace it shares, with other
    /// windows or the edges of the screen all round it.
    pub(crate) tiled: bool,
}

impl Role {
    /// Asks the program to close the window.
    pub(crate) fn close(&self) {
        match self {
            Self::Xdg(toplevel) => toplevel.send_close(),
            // The only failure is the X server having gone, and the window
            // with it.
            Self::X11(window) => drop(window.close()),
        }
    }

    /// What has the keyboard when the window does.
    pub(crate) fn focus(&self, surface: &WlSurface) -> Focus {
        match self {
            Self::Xdg(_) => Focus::Surface(surface.clone()),
            Self::X11(window) => Focus::X11(window.clone()),
        }
    }

    /// Tells the program whether its window has focus and, if it is being
    /// shown, where it is and in what state. Nothing is said that the
    /// program already knows.
    ///
    /// A program written for Wayland is told anything new only once it has
    /// drawn what it was told last, `shown` being the size of what it
    /// shows: while it is still drawing one size, what it is to be waits,
    /// and it is told the latest when it is done, so that one that is slow
    /// to draw is not asked for every size a window passes through as its
    /// edge is dragged. Its states wait with its size, which they go with:
    /// told it is no longer maximized, it is told the size it is to be.
    pub(crate) fn arrange(
        &self,
        activated: bool,
        placed: Option<Placed>,
        shown: Size<i32, Logical>,
    ) {
        match self {
            Self::Xdg(toplevel) => {
                if !drawn(toplevel, shown) {
                    return;
                }
                toplevel.with_pending_state(|state| {
                    set(&mut state.states, ToplevelState::Activated, activated);
                    if let Some(placed) = placed {
                        set(
                            &mut state.states,
                            ToplevelState::Maximized,
                            placed.maximized,
                        );
                        set(
                            &mut state.states,
                            ToplevelState::Fullscreen,
                            placed.fullscreen,
                        );
                        // Told it has something against every edge, a
                        // program draws its window square and without a
                        // shadow.
                        for edge in [
                            ToplevelState::TiledLeft,
                            ToplevelState::TiledRight,
                            ToplevelState::TiledTop,
                            ToplevelState::TiledBottom,
                        ] {
                            set(&mut state.states, edge, placed.tiled);
                        }
                        state.size = Some(logical_size(placed.client.size));
                    }
                });
                toplevel.send_pending_configure();
            }
            Self::X11(window) => {
                // Each of these fails only if the X server has gone.
                if window.is_activated() != activated {
                    let _ = window.set_activated(activated);
                }
                let Some(placed) = placed else {
                    return;
                };
                if window.is_maximized() != placed.maximized {
                    let _ = window.set_maximized(placed.maximized);
                }
                if window.is_fullscreen() != placed.fullscreen {
                    let _ = window.set_fullscreen(placed.fullscreen);
                }
                // A program written for X11 places its menus by where its
                // window is, so it is told that as well as its size.
                let corner = (placed.client.origin.x, placed.client.origin.y);
                let area = Rectangle::new(corner.into(), logical_size(placed.client.size));
                if window.geometry() != area {
                    let _ = window.configure(area);
                }
            }
        }
    }
}

impl Role {
    /// Whether the program is behind with its window, which is `wanted`
    /// large and which it shows `shown` large: it has not yet drawn since
    /// it was told that size, and shows another. One that has drawn since,
    /// at whatever size, is not: it has heard, and chosen. A program
    /// written for X11 is never taken to be, not being asked in a way that
    /// is answered.
    pub(crate) fn behind(&self, wanted: Size<i32, Logical>, shown: Size<i32, Logical>) -> bool {
        match self {
            Self::Xdg(toplevel) => with_states(toplevel.wl_surface(), |states| {
                let data = states.data_map.get::<XdgToplevelSurfaceData>();
                let attributes = data.and_then(|data| data.lock().ok());
                let told =
                    attributes.is_none_or(|attributes| attributes.current.size == Some(wanted));
                !told && shown != wanted
            }),
            Self::X11(_) => false,
        }
    }
}

/// Whether the program has drawn its window at the last size it was
/// asked: it has acknowledged it and drawn since, or what it shows, at
/// `shown`, is that size already, as when it is asked to stay as large as
/// it is and need not draw again. One whose state cannot be read is taken
/// to have.
fn drawn(toplevel: &ToplevelSurface, shown: Size<i32, Logical>) -> bool {
    with_states(toplevel.wl_surface(), |states| {
        let data = states.data_map.get::<XdgToplevelSurfaceData>();
        let attributes = data.and_then(|data| data.lock().ok());
        attributes.is_none_or(|attributes| {
            let asked = attributes.current_server_state().size;
            attributes.current.size == asked || asked == Some(shown)
        })
    })
}

/// What has the keyboard.
#[derive(Debug, Clone, PartialEq)]
pub enum Focus {
    /// A surface of a program written for Wayland, or one of ours.
    Surface(WlSurface),
    /// A window of a program written for X11, which is told so by way of
    /// the X server as well.
    X11(X11Surface),
}

impl IsAlive for Focus {
    fn alive(&self) -> bool {
        match self {
            Self::Surface(surface) => surface.alive(),
            Self::X11(window) => window.alive(),
        }
    }
}

impl WaylandFocus for Focus {
    fn wl_surface(&self) -> Option<Cow<'_, WlSurface>> {
        match self {
            Self::Surface(surface) => Some(Cow::Borrowed(surface)),
            Self::X11(window) => window.wl_surface().map(Cow::Owned),
        }
    }
}

impl KeyboardTarget<Compositor> for Focus {
    fn enter(
        &self,
        seat: &Seat<Compositor>,
        data: &mut Compositor,
        keys: Vec<KeysymHandle<'_>>,
        serial: Serial,
    ) {
        match self {
            Self::Surface(surface) => KeyboardTarget::enter(surface, seat, data, keys, serial),
            Self::X11(window) => KeyboardTarget::enter(window, seat, data, keys, serial),
        }
    }

    fn leave(&self, seat: &Seat<Compositor>, data: &mut Compositor, serial: Serial) {
        match self {
            Self::Surface(surface) => KeyboardTarget::leave(surface, seat, data, serial),
            Self::X11(window) => KeyboardTarget::leave(window, seat, data, serial),
        }
    }

    fn key(
        &self,
        seat: &Seat<Compositor>,
        data: &mut Compositor,
        key: KeysymHandle<'_>,
        state: KeyState,
        serial: Serial,
        time: u32,
    ) {
        match self {
            Self::Surface(surface) => {
                KeyboardTarget::key(surface, seat, data, key, state, serial, time);
            }
            Self::X11(window) => KeyboardTarget::key(window, seat, data, key, state, serial, time),
        }
    }

    fn modifiers(
        &self,
        seat: &Seat<Compositor>,
        data: &mut Compositor,
        modifiers: ModifiersState,
        serial: Serial,
    ) {
        match self {
            Self::Surface(surface) => {
                KeyboardTarget::modifiers(surface, seat, data, modifiers, serial);
            }
            Self::X11(window) => KeyboardTarget::modifiers(window, seat, data, modifiers, serial),
        }
    }
}

/// An X server that has been started.
#[derive(Debug)]
struct Server {
    process: XWayland,
    /// The Wayland client it is.
    client: Client,
    /// What wakes the loop when it says it is ready, until it has.
    waking: Option<RegistrationToken>,
    /// How far it has got with saying it is ready.
    readiness: Readiness,
    /// When its window manager was started, to know whether it went on
    /// long enough to forgive the cuts before it.
    managed: Option<Instant>,
    /// Whether the watch on the turn cut it off, once its window manager
    /// is let go of: then, stopped, it did not answer.
    cut_off: bool,
}

/// How far an X server has got with saying it is ready for a window
/// manager, which it is given [`READY_WITHIN`] to do (#349).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Readiness {
    /// Started, and not yet seen by a turn, which is when its time begins:
    /// one started outside a turn, as the session's first is, has no time
    /// of the compositor's to go by until then.
    Started,
    /// Waited for until then.
    Due(Instant),
    /// It has said so.
    Ready,
}

impl Server {
    /// Begins its time at `now`, unless it has begun or it is ready.
    fn seen(&mut self, now: Instant) {
        if self.readiness == Readiness::Started {
            self.readiness = Readiness::Due(now + READY_WITHIN);
        }
    }

    /// Whether it has been waited for past its time at `now`.
    fn late(&self, now: Instant) -> bool {
        matches!(self.readiness, Readiness::Due(due) if due <= now)
    }
}

/// How long an X server is given to say it is ready, from the first turn
/// that sees it waiting, before it is ended and started again in its place,
/// as one that stops is (#349, ADR 140). Xwayland is ready within a second
/// or two; the rest is for a machine that is busy, as at login.
const READY_WITHIN: Duration = Duration::from_secs(10);

/// Sees that what the window manager has asked of the X server has been
/// sent to it.
///
/// Smithay leaves some of what it asks, such as that a selection is now
/// held, waiting to be sent along with whatever is asked next. Until then
/// no program written for X11 knows of it, and next may be a long time.
/// Asking something that has an answer sends everything, and the answer
/// to this is short: which screen comes first, which is none.
fn sent(manager: &X11Wm) {
    let _ = manager.get_randr_primary_output();
}

/// The nearest whole number to a value that is small and not negative.
fn rounded(value: f64) -> i32 {
    #[expect(
        clippy::cast_possible_truncation,
        reason = "the value is a few hundred thousand at most, and a cast saturates"
    )]
    let rounded = value.round() as i32;
    rounded
}

/// Leaves `resources`, how many dots there are to an inch (`Xft.dpi`) and
/// the pointer's size and theme (`Xcursor.size`, `Xcursor.theme`), among
/// the resources the X server at `display` keeps for programs to read, in
/// place of what was there for them and beside whatever else is.
///
/// Nothing depends on this having worked: a program that is not told
/// draws small. Resources longer than [`RESOURCES_READ`] are not changed,
/// nor are they where they cannot be read.
///
/// The X server is reached through its sockets alone. Told `:N`, x11rb
/// goes on to TCP, to port 6000 + N of this machine, when they turn it
/// away, as they do while the X server is started again: what listens
/// there is never the session's X server, but may be another, as one
/// forwarded by SSH from 6010 up, which would be given these settings;
/// and where a port with nothing on it does not refuse, the thread would
/// wait for ever.
///
/// What is still waited for once `within` has passed is given up on
/// ([`Bounded`]), so that an X server that answers nothing ends this
/// thread rather than keeping it for good, one more each time the scale
/// changes (#349, ADR 140). The resources are then not set until what
/// they say changes again.
fn set_resources(display: &str, resources: &[(&str, String); 3], within: Duration) {
    let (kind, text) = (AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING);
    let connected = Bounded::connect(display, within).ok();
    // The session's X server is started with no `-auth`, so it asks for
    // no authorisation of what connects to it through its sockets.
    let connected = connected.and_then(|stream| RustConnection::connect_to_stream(stream, 0).ok());
    let _ = connected.and_then(|server| {
        let root = server.setup().roots.first().map(|screen| screen.root);
        root.and_then(|root| {
            let had = server.get_property(false, root, kind, text, 0, RESOURCES_READ);
            let had = had.ok().and_then(|had| had.reply().ok());
            // Resources longer than are read are left as they are: written
            // back, what was not read of them would be lost. Of another
            // kind than text, they are given back with nothing of them, and
            // are written over, as programs reading them would not read
            // them.
            let had = had.filter(|had| had.bytes_after == 0 || had.type_ != u32::from(text));
            had.and_then(|had| {
                let had = String::from_utf8_lossy(&had.value);
                let ours = resources
                    .each_ref()
                    .map(|(name, value)| format!("{name}:\t{value}"));
                let theirs = |line: &&str| {
                    let name = line.split(':').next().unwrap_or_default();
                    resources.iter().all(|(ours, _)| name != *ours)
                };
                let others = had.lines().filter(theirs);
                let lines: Vec<&str> = others.chain(ours.iter().map(String::as_str)).collect();
                let bytes = format!("{}\n", lines.join("\n"));
                let set =
                    server.change_property8(PropMode::REPLACE, root, kind, text, bytes.as_bytes());
                set.ok().and_then(|set| set.check().ok())
            })
        })
    });
}

/// How much of the resources an X server keeps is read, in fours of bytes:
/// 64 KiB, many times what a session's come to. Any program written for X11
/// may make them as long as it likes, and read whole they would be copied
/// several times over in the compositor, which a large enough property
/// would end; longer, they are left as they are.
const RESOURCES_READ: u32 = 16 * 1024;

/// How long the thread that sets the X server's resources waits on it
/// before it gives up: as long as it is given to say it is ready (#349,
/// ADR 140).
const ANSWERED_WITHIN: Duration = READY_WITHIN;

/// A connection to an X server through one of its sockets, whose waits
/// fail once `within` of starting to connect has passed.
///
/// x11rb waits on its own connections with no bound: an X server that has
/// stopped, that never takes a connection from its queue (Smithay's
/// sockets keep a queue of one), or that answers a byte at a time, would
/// keep the thread that asked for good. x11rb's own stream does the
/// reading and the writing, without waiting. What is there to read is
/// read without a wait, so one that keeps the socket always full to read
/// is not bounded by this, which only what holds its socket in place of
/// the X server could do.
#[derive(Debug)]
struct Bounded {
    stream: DefaultStream,
    /// When what is still waited for is given up on.
    until: Instant,
}

impl Bounded {
    /// Connects to the X server numbered as `display` (`:N`) says, through
    /// its abstract socket, or else the one in [`SOCKETS`], as x11rb does:
    /// but not where the abstract socket's queue stayed full, as waiting
    /// for room in the other's, the same X server's, would wait as long
    /// again.
    fn connect(display: &str, within: Duration) -> io::Result<Self> {
        let until = Instant::now() + within;
        let path = format!("{SOCKETS}/X{}", display.trim_start_matches(':'));
        let to = |address: Result<SocketAddrUnix, Errno>| {
            address.and_then(|address| {
                let socket = net::socket_with(
                    AddressFamily::UNIX,
                    SocketType::STREAM,
                    SocketFlags::CLOEXEC,
                    None,
                );
                socket.and_then(|socket| {
                    // How long a connection waits for room in the queue.
                    sockopt::set_socket_timeout(&socket, sockopt::Timeout::Send, Some(within))
                        .and_then(|()| retry_on_intr(|| net::connect(&socket, &address)))
                        .map(|()| socket)
                })
            })
        };
        let connected =
            to(SocketAddrUnix::new_abstract_name(path.as_bytes())).or_else(|error| match error {
                Errno::AGAIN => Err(error),
                _ => to(SocketAddrUnix::new(path.as_str())),
            });
        connected
            .map(UnixStream::from)
            .map_err(io::Error::from)
            .and_then(DefaultStream::from_unix_stream)
            .map(|(stream, _)| Self { stream, until })
    }
}

impl Stream for Bounded {
    fn poll(&self, mode: PollMode) -> io::Result<()> {
        let wanted = [
            (mode.readable(), PollFlags::IN),
            (mode.writable(), PollFlags::OUT),
        ];
        let flags = wanted
            .into_iter()
            .filter_map(|(wanted, flag)| wanted.then_some(flag))
            .fold(PollFlags::empty(), |all, flag| all | flag);
        let mut fd = [PollFd::new(&self.stream, flags)];
        // Waited for again where a signal broke in, for what time is left.
        let ready = retry_on_intr(|| {
            let left = self.until.saturating_duration_since(Instant::now());
            let left = Timespec {
                tv_sec: left.as_secs().try_into().unwrap_or(i64::MAX),
                tv_nsec: left.subsec_nanos().into(),
            };
            event::poll(&mut fd, Some(&left))
        });
        ready.map_err(io::Error::from).and_then(|ready| {
            (ready > 0).then_some(()).ok_or_else(|| {
                io::Error::new(io::ErrorKind::TimedOut, "the X server did not answer")
            })
        })
    }

    fn read(&self, buffer: &mut [u8], fds: &mut Vec<RawFdContainer>) -> io::Result<usize> {
        self.stream.read(buffer, fds)
    }

    fn write(&self, buffer: &[u8], fds: &mut Vec<RawFdContainer>) -> io::Result<usize> {
        self.stream.write(buffer, fds)
    }
}

/// How long the number of an X server that stopped is tried for, when
/// something still holds it.
const TAKING_AGAIN: Duration = Duration::from_secs(5);
/// How long after finding the number held it is tried again.
const TRYING_AGAIN: Duration = Duration::from_millis(50);

/// What programs written for X11 are told of how things are to look.
#[derive(Debug, Clone, PartialEq)]
struct Told {
    /// How many pixels they draw to a unit of layout.
    scale: f64,
    /// Their pointer, its theme named as it is installed.
    cursor: Cursor,
    /// The font to write in, as GTK writes one.
    font: String,
    /// The name of the icon theme.
    icons: String,
    /// Where the buttons of a titlebar stand, for toolkits that draw their
    /// own, as GNOME writes it.
    buttons: String,
    /// Whether they may move what they draw, as motion is not to be
    /// reduced.
    animated: bool,
}

/// The X server and what the compositor keeps as its window manager.
#[derive(Debug)]
pub(crate) struct X11 {
    shell: XWaylandShellState,
    /// The X server, once it has been started.
    server: Option<Server>,
    /// When the X server was started again after stopping, lately.
    restarts: Restarts,
    /// What programs written for X11 have been told, once the X server
    /// could be told, and the configuration it was worked out from.
    told: Option<(Told, Arc<Config>)>,
    /// An X server that has stopped and is to be replaced, once its window
    /// manager has heard the last of it. It is kept until then because it
    /// holds its number, which the next is to have.
    stopped: Option<Server>,
    /// The number an X server is to be started with in place of one that
    /// stopped and could not be yet, with when to give up, and when to
    /// try next if nothing happens sooner.
    again: Option<(u32, Instant, Instant)>,
    /// The number the session's X server had under the compositor before,
    /// which the next is to have, until it is tried.
    held: Option<u32>,
    /// The window manager, once the X server is ready for one.
    wm: Option<X11Wm>,
    /// The window manager last let go of, when its X server's connection
    /// to it closed. Smithay goes on asking for the manager by its id for
    /// what it left behind: a copy or paste under way, and each commit of
    /// a surface that X server named. It is answered with this one until
    /// another is let go of, and is never the one an X server waits for.
    lost: Option<X11Wm>,
    /// The X server's connection to the compositor, once the compositor
    /// has cut it, for the session to let go of before clients are next
    /// read from: in the same turn where its window manager's connection
    /// closed, and in the next where it was not ready in time.
    cut: Option<ClientId>,
    /// Windows that are to be shown and are not part of the desktop, the
    /// last to come last: those that manage themselves, which menus and
    /// tooltips are, and any that have yet to draw anything.
    apart: Vec<(X11Surface, WlSurface)>,
    /// Whether a program written for X11 holds the clipboard, and the
    /// selection, as the X server has them.
    clipboard: Holding,
    primary: Holding,
    /// What each X server is started with in its environment besides what
    /// Smithay gives it, and after it: set only by what embeds the
    /// compositor, through [`Compositor::x11_environment`].
    environment: Vec<(OsString, OsString)>,
    /// The compositor's turn, as the watch on it sees it (#349).
    turn: Arc<Turn>,
    /// What wakes the loop once the watch cuts an X server off, once the
    /// turn is marked for the watch: as the first window manager starts.
    woken: Option<Ping>,
    /// The watch on the turn for the window manager there is, or being
    /// started, which ends as it is dropped.
    watching: Option<Watch>,
    /// How many times in a row an X server has been cut off.
    cuts: Cuts,
    /// How long the turn is let wait on the X server before it is cut off:
    /// [`READY_WITHIN`] but where what embeds the compositor says, through
    /// [`Compositor::x11_answered_within`].
    answered_within: Duration,
}

/// Whether a program written for X11 holds a selection, and what is
/// offered in its place that was kept back from the X server meanwhile.
#[derive(Debug, Default)]
struct Holding {
    held: bool,
    back: Option<Vec<String>>,
}

/// The form `omorfos-clipboard` offers what it keeps in beside the others,
/// by which what it keeps is known; its `MARK`.
const KEPT: &str = "application/x-omorfos-kept";

/// The most kinds of what was copied passed on between programs written
/// for X11 and those written for Wayland: more than any program offers that
/// has something to give, as text, pictures and files. Each costs the X
/// server a name it keeps for as long as it runs, and the compositor a wait
/// on it whenever a program asks which kinds there are; and each a program
/// written for Wayland a message. Far fewer than a program may offer
/// ([`omorfos_ipc::copied::MOST_KINDS`]), each kept as long as it may be.
const MOST_KINDS: usize = 32;

/// Of the `kinds` a program offers what it copied in, those offered to
/// programs of the other kind, written for X11 or for Wayland: the first
/// [`MOST_KINDS`] that are no longer than a kind is and are written as one
/// is, in the order given, which is the program's own from the best. A kind
/// longer than a message to a program written for Wayland may be would end
/// each that it was offered to.
fn passed_on(kinds: Vec<String>) -> Vec<String> {
    let written = |kind: &String| {
        kind.len() <= LONGEST_KIND
            && !kind.is_empty()
            && kind.bytes().all(|byte| byte.is_ascii_graphic())
    };
    kinds.into_iter().filter(written).take(MOST_KINDS).collect()
}

impl X11 {
    /// Whether a program written for X11 holds the clipboard, or the
    /// selection.
    fn holding(&mut self, which: SelectionTarget) -> &mut Holding {
        match which {
            SelectionTarget::Clipboard => &mut self.clipboard,
            SelectionTarget::Primary => &mut self.primary,
        }
    }

    pub(crate) fn new(display: &DisplayHandle) -> Self {
        Self {
            shell: XWaylandShellState::new::<Compositor>(display),
            server: None,
            restarts: Restarts::default(),
            told: None,
            stopped: None,
            again: None,
            held: None,
            wm: None,
            lost: None,
            cut: None,
            apart: Vec::new(),
            clipboard: Holding::default(),
            primary: Holding::default(),
            environment: Vec::new(),
            turn: Arc::default(),
            woken: None,
            watching: None,
            cuts: Cuts::default(),
            answered_within: READY_WITHIN,
        }
    }

    /// The windows that manage themselves and are showing, with the
    /// surface each is drawn from: the last to come is on top.
    pub(crate) fn unmanaged(&self) -> impl DoubleEndedIterator<Item = &(X11Surface, WlSurface)> {
        let apart = self.apart.iter();
        apart.filter(|(window, _)| window.is_override_redirect())
    }

    /// The X server's connection to the compositor, if it was cut since
    /// this was last asked, to be let go of.
    pub(crate) const fn take_cut(&mut self) -> Option<ClientId> {
        self.cut.take()
    }

    /// When to try again to start an X server in place of one that
    /// stopped, if its number could not be had yet, or to end one that has
    /// not said it is ready in time. One that no turn has seen yet is seen
    /// at `now`, when its time begins.
    pub(crate) fn deadline(&self, now: Instant) -> Option<Instant> {
        let readiness = self.server.as_ref().map(|server| server.readiness);
        let due = readiness.and_then(|readiness| match readiness {
            Readiness::Started => Some(now),
            Readiness::Due(due) => Some(due),
            Readiness::Ready => None,
        });
        let again = self.again.map(|(.., next)| next);
        due.into_iter().chain(again).min()
    }

    /// What programs written for X11 are to be told to connect to, once
    /// the X server has been started.
    pub(crate) fn display(&self) -> Option<OsString> {
        let number = self.number();
        number.map(|number| format!(":{number}").into())
    }

    /// The number of the session's X server, once it has been started or
    /// is to be: one that is about to be replaced is replaced where it was,
    /// and one the session had before is had again.
    fn number(&self) -> Option<u32> {
        let server = self.server.as_ref().or(self.stopped.as_ref());
        let number = server.map(|server| server.process.display_number());
        let number = number.or(self.again.map(|(number, ..)| number));
        number.or(self.held)
    }
}

impl Compositor {
    /// Starts the X server that programs written for X11 run through,
    /// unless the configuration turns it off or it has been started.
    /// `Xwayland` has to be installed.
    ///
    /// `display` is the number the X server is to have, as in `DISPLAY=:1`.
    /// Without one, the first that is free is taken.
    ///
    /// Not being able to start it is a problem the user is told of.
    pub fn start_xwayland(&mut self, display: Option<u32>) {
        if !self.config().general.xwayland.enabled || self.x11.server.is_some() {
            return;
        }
        // The number the session had, where it was started again, is taken
        // as one that stopped is: its X server may hold it for a moment yet.
        match display.or(self.held_display()) {
            Some(number) if display.is_none() => self.x11.held = Some(number),
            display => {
                let started = self.spawn_x11(display);
                self.started_x11(started);
            }
        }
    }

    /// The number of the session's X server, once it has been started or
    /// is to be.
    pub(crate) fn x11_number(&self) -> Option<u32> {
        self.x11.number()
    }

    /// Whether a surface is kept for the window an X server numbered
    /// `serial`, to pair the two by. None is, of an X server that has
    /// stopped: the next gives its windows the same numbers.
    #[must_use]
    pub fn x11_surface_numbered(&self, serial: u64) -> bool {
        self.x11.shell.surface_for_serial(serial).is_some()
    }

    /// Sets what each X server started from now on, one started again
    /// among them, has in its environment besides what Smithay gives it.
    /// Smithay passes on two of the compositor's own variables, `PATH` and
    /// `XDG_RUNTIME_DIR`, and nothing else of its environment, and sets one
    /// of its own, `WAYLAND_SOCKET`, the descriptor of the X server's
    /// connection to the compositor, which is never to be given here. What
    /// is given here is set after all three, so it replaces any of them it
    /// names: a `PATH` decides which program is run as the X server, and a
    /// variable such as `LD_PRELOAD` what runs inside it.
    ///
    /// It is therefore for the program that embeds the compositor alone,
    /// as its tests do, which keep the X server off the graphics card so
    /// that a driver that hangs cannot hang them (#321). It is never to be reachable
    /// from anything the compositor reads, its configuration or a request
    /// over IPC, nor from the session's environment: what could set it
    /// could run anything as the user, in the session's place.
    pub fn x11_environment(&mut self, environment: Vec<(OsString, OsString)>) {
        self.x11.environment = environment;
    }

    /// Sets how long the compositor's turn is let wait on the X server
    /// before the X server is cut off and started again (#349, ADR 140):
    /// ten seconds, as long as one is given to be ready, but where this
    /// says, for each window manager started after.
    ///
    /// It is for the program that embeds the compositor alone, as its
    /// tests do, so that a test of an X server that stops answering does
    /// not wait ten seconds, twice. A session never sets it, and nothing
    /// the compositor reads can.
    pub fn x11_answered_within(&mut self, within: Duration) {
        self.x11.answered_within = within;
    }

    /// Keeps a watch on the turn for the window manager about to be
    /// started, with a copy of its connection to the X server numbered as
    /// said (`:N`): the first time, the loop marks the turn for it from
    /// then on. Without a thread for it, or what wakes the loop, which
    /// fail only where the compositor has as many files open as it may,
    /// the turn is not watched, as before there was a watch, and they are
    /// tried again as the next window manager is started.
    fn watch_turn(&mut self, (copy, display): (UnixStream, String)) -> Option<Watch> {
        let woken = self.x11.woken.clone().or_else(|| {
            let made = make_ping().ok();
            let marked = made.and_then(|(woken, source)| {
                let heartbeat = Heartbeat::new(Arc::clone(&self.x11.turn), source);
                // Heard only to wake the loop, as the cut is dealt with as
                // the turn goes on.
                let inserted = self.event_loop.insert_source(heartbeat, |(), (), _| ());
                inserted.ok().map(|_| woken)
            });
            self.x11.woken.clone_from(&marked);
            marked
        });
        let turn = Arc::clone(&self.x11.turn);
        let within = self.x11.answered_within;
        woken.and_then(|woken| watchdog::watch(turn, (copy, display), within, woken))
    }

    /// Starts an X server with the number `display`, or the first that is
    /// free.
    fn spawn_x11(&self, display: Option<u32>) -> io::Result<(XWayland, Client)> {
        let environment = self.x11.environment.iter().cloned();
        let quiet = Stdio::null;
        XWayland::spawn(
            &self.display,
            display,
            environment,
            true,
            quiet(),
            quiet(),
            |_| (),
        )
    }

    /// Takes up an X server that has been started, or tells the user that
    /// it could not be, and why where that is known.
    fn started_x11(&mut self, started: io::Result<(XWayland, Client)>) {
        // Only a start that failed needs to know why, which takes a read of
        // the kernel's release and a look at the sockets' directory; one
        // that did not names no problem.
        let said = started.as_ref().err().map(|_| {
            let release = std::fs::read_to_string(KERNEL).unwrap_or_default();
            cannot_run(std::path::Path::new(SOCKETS), &release)
        });
        let started = self.or_problem(said.unwrap_or_default(), started);
        self.x11.server = started.map(|(process, client)| Server {
            // The loop is woken when the X server says it is ready, which
            // is noticed the next time round.
            waking: self.wake_on(process.poll_fd()),
            process,
            client,
            readiness: Readiness::Started,
            managed: None,
            cut_off: false,
        });
        // It is to know how many of its pixels there are to a unit of
        // layout before any program draws with it.
        self.x11.told = None;
        // And programs others start, where it is.
        self.autostarted.environment.1 = false;
        self.size_x11_pixels(self.x11_scale());
    }

    /// How many pixels programs written for X11 draw to a unit of layout:
    /// as many as the densest screen has, so that they are sharp on it, or
    /// one if the configuration has them stretched.
    fn x11_scale(&self) -> f64 {
        let native = self.config().general.xwayland.scaling == X11Scaling::Native;
        let densest = self.heads.iter().map(|head| head.scale.factor());
        let densest = densest.fold(1.0, f64::max);
        if native { densest } else { 1.0 }
    }

    /// Says how many pixels of the X server's there are to a unit of
    /// layout. Smithay goes by this for the size of everything the X
    /// server draws and for where everything of its is.
    fn size_x11_pixels(&self, scale: f64) {
        let server = self.x11.server.as_ref();
        let known = server.and_then(|server| server.client.get_data::<XWaylandClientData>());
        let _ = known.map(|known| known.compositor_state.set_client_scale(scale));
    }

    /// Tells programs written for X11 how dense the screen is, and what
    /// their pointer is, when the X server is first there to tell and
    /// whenever either changes. They are told in the two places such
    /// programs look: the settings toolkits follow as they change, and the
    /// resources older programs read once.
    fn scale_x11(&mut self) {
        if self.x11.wm.is_none() {
            return;
        }
        let scale = self.x11_scale();
        // Nothing it is worked out from has changed if the scale has not,
        // nor the configuration, which a reload, or day turning into night,
        // puts another in the place of.
        let current = self.store.current();
        let asked = self.x11.told.as_ref().is_some_and(|(told, from)| {
            Arc::ptr_eq(from, current) && told.scale.total_cmp(&scale).is_eq()
        });
        if asked {
            return;
        }
        let config = Arc::clone(current);
        let told = Told {
            scale,
            cursor: Cursor {
                theme: config.general.cursor.theme_in(config.scheme).into_owned(),
                ..config.general.cursor.clone()
            },
            font: config.theme.font_name(),
            icons: config.general.icons.theme.clone(),
            buttons: config
                .theme
                .button_layout(config.general.appearance.buttons),
            animated: !config.general.appearance.reduce_motion,
        };
        // A configuration that changed in something else tells them nothing
        // new.
        let same = self.x11.told.as_ref().is_some_and(|(had, _)| *had == told);
        self.x11.told = Some((told.clone(), Arc::clone(&config)));
        if same {
            return;
        }
        let Told {
            cursor,
            font,
            icons,
            buttons,
            animated,
            ..
        } = told;
        self.size_x11_pixels(scale);
        // Windows that are there already are as large as they were, which
        // is now a different number of the X server's pixels.
        for mapped in &self.windows {
            if let Role::X11(window) = &mapped.role {
                let _ = window.configure(None);
            }
        }
        // Toolkits scale what they draw by whole numbers, and their text
        // by the rest.
        let whole = scale.floor().max(1.0);
        let dots = 96.0 * 1024.0;
        let pointer = f64::from(cursor.size.get());
        let settings = [
            ("Xft/DPI", dots * scale),
            ("Gdk/UnscaledDPI", dots * scale / whole),
            ("Gdk/WindowScalingFactor", whole),
            // The pointer is as many of the X server's pixels as it takes
            // to be the size it is everywhere else.
            ("Gtk/CursorThemeSize", pointer * scale),
        ];
        let settings = settings.map(|(name, value)| (name.to_owned(), Value::from(rounded(value))));
        let named = [
            ("Gtk/CursorThemeName", cursor.theme.clone()),
            ("Gtk/FontName", font),
            ("Net/IconThemeName", icons),
            ("Gtk/DecorationLayout", buttons),
        ];
        let named = named.map(|(name, value)| (name.to_owned(), Value::from(value)));
        let animations = (
            "Gtk/EnableAnimations".to_owned(),
            Value::from(i32::from(animated)),
        );
        let settings = settings.into_iter().chain(named).chain([animations]);
        let manager = self.x11.wm.as_mut();
        // The only failure is the X server having gone.
        let _ = manager.map(|manager| {
            let _ = manager.set_xsettings(settings);
            sent(manager);
        });
        let resources = [
            ("Xft.dpi", rounded(96.0 * scale).to_string()),
            ("Xcursor.size", rounded(pointer * scale).to_string()),
            ("Xcursor.theme", cursor.theme),
        ];
        let display = self
            .x11
            .display()
            .and_then(|display| display.into_string().ok());
        // Asked of the X server from a thread of its own: it may not
        // answer until it has had an answer from here.
        let _ = display.map(|display| {
            omorfos_ipc::threads::start("omorfos: X resources", move || {
                set_resources(&display, &resources, ANSWERED_WITHIN);
            })
        });
    }

    /// What a step that can fail came to, the failure being told to the
    /// user as a problem, by the message called `said`, with why.
    fn or_problem<T, E: Display>(&mut self, said: &str, result: Result<T, E>) -> Option<T> {
        match result {
            Ok(done) => Some(done),
            Err(error) => {
                let why = error.to_string();
                let said = self
                    .words
                    .say(said, &[("why", omorfos_i18n::Value::Words(&why))]);
                self.problems.found(said);
                None
            }
        }
    }

    /// Looks after the X server: becomes its window manager once it is
    /// ready for one, and starts it again if it has stopped.
    pub(crate) fn manage_x11(&mut self, now: Instant) {
        // An X server that has stopped is no longer a client of ours.
        let display = self.display.clone();
        let stopped = |server: &mut Server| server.client.get_credentials(&display).is_err();
        if let Some(server) = self.x11.server.take_if(stopped) {
            // Stopped as the watch on the turn cut it off, it did not
            // answer; and one cut off time after time is given up on,
            // unless one went on a while between.
            let since = server.managed;
            let lasted = since.is_some_and(|since| now.saturating_duration_since(since) >= LATELY);
            let again = self.x11.cuts.allow(server.cut_off, lasted);
            let why = if server.cut_off {
                ("x11-not-answering", self.x11.answered_within)
            } else {
                ("x11-restarted", READY_WITHIN)
            };
            self.x11.stopped = self.recover_x11(server, now, why, again);
        }
        let x11 = &mut self.x11;
        let starting = x11.server.as_mut().filter(|_| x11.wm.is_none());
        let ready = starting.and_then(|server| {
            // An X server that is not ready yet has nothing to take.
            let socket = server.process.take_socket().ok().flatten()?;
            server.readiness = Readiness::Ready;
            let display = format!(":{}", server.process.display_number());
            Some((socket, display, server.client.clone(), server.waking.take()))
        });
        if let Some((socket, display, client, waking)) = ready {
            // It has said what it had to say, and would wake the loop for
            // ever after if it were still listened to.
            self.stop_waking(waking);
            // The turn is watched from before the window manager is
            // started, as starting it waits on the X server too, with a
            // copy of its connection to cut it off by. Without a copy, as
            // where the compositor has as many files open as it may, it
            // is not watched, as without a thread for the watch.
            let copy = socket.try_clone().ok();
            let watch = copy.and_then(|copy| self.watch_turn((copy, display)));
            let manager = X11Wm::start_wm(self.event_loop.clone(), socket, client);
            let cut = watch.as_ref().is_some_and(Watch::cut);
            match manager {
                // It did not answer as it was being managed: it is ended,
                // and started again, as one whose manager it cut off. One
                // started all the same, cut as it was, is kept with its
                // watch, and its X server dealt with as it lets go of it.
                Err(_) if cut => {
                    let server = self.x11.server.iter_mut();
                    server.for_each(|server| server.cut_off = true);
                    self.end_x11();
                }
                manager => {
                    self.x11.wm = self.or_problem("x11-cannot-manage", manager);
                    let started = self.x11.wm.is_some();
                    let server = self.x11.server.iter_mut();
                    server.for_each(|server| server.managed = started.then_some(now));
                    self.x11.watching = watch.filter(|_| started);
                }
            }
        }
        // One that has not said it is ready in time, what it said in this
        // turn heard first, is ended, and started again as one that stops
        // is (#349). Never ready, it had no window manager to hear the last
        // of it, so it is not kept as one that stopped is: it is let go of
        // here, given up on or not, and that cuts its connection to the
        // compositor, once. The session lets go of the cut in the next
        // turn, before anything else can cut it again
        // (`docs/UPSTREAM.md`), and an Xwayland reading that connection
        // then ends.
        if let Some(server) = self.x11.server.take_if(|server| server.late(now)) {
            let client = server.client.id();
            let again = self.recover_x11(server, now, ("x11-not-ready", READY_WITHIN), true);
            let number = again.map(|server| server.process.display_number());
            self.x11.cut = Some(client);
            self.x11.again = number.map(|number| (number, now + TAKING_AGAIN, now));
        }
        // The window manager of an X server that stopped is kept until it
        // has heard everything that X server had still to say. Only then
        // is there room for another.
        let free = self.x11.wm.is_none();
        if let Some(stopped) = self.x11.stopped.take_if(|_| free) {
            // Its number is free the moment it is let go of, and is taken
            // again at once, before anything else can have it.
            let number = stopped.process.display_number();
            drop(stopped);
            self.x11.again = Some((number, now + TAKING_AGAIN, now));
        }
        if let Some(number) = self.x11.held.take() {
            self.x11.again = Some((number, now + TAKING_AGAIN, now));
        }
        if let Some((number, until, _)) = self.x11.again.take() {
            let started = self.spawn_x11(Some(number));
            // What is left of the one that stopped can hold on to the
            // number for a moment after it is known to have stopped: a
            // process is not gone all at once. It is tried again until it
            // can be had, and not for ever.
            let held = |error: &io::Error| error.kind() == io::ErrorKind::AddrInUse && now < until;
            if started.as_ref().is_err_and(held) {
                self.x11.again = Some((number, until, now + TRYING_AGAIN));
            } else {
                self.started_x11(started);
            }
        }
        // The time of one started here, or since the last turn, begins in
        // this one.
        if let Some(server) = self.x11.server.as_mut() {
            server.seen(now);
        }
        self.scale_x11();
    }

    /// Stops waking the loop for what an X server has to say.
    fn stop_waking(&self, waking: Option<RegistrationToken>) {
        if let Some(waking) = waking {
            self.event_loop.remove(waking);
        }
    }

    /// Clears up after an X server that has stopped, and starts another in
    /// its place, with the same number so that programs already told where
    /// it is can still find it. One that keeps stopping is given up on.
    /// The user is told so, or why it was started again, as a message
    /// that takes how long it was given, to be ready or to answer. One to
    /// be replaced is given back, to be let go of once its number can be
    /// taken; one given up on has been let go of. It is given up on where
    /// it has stopped too often lately, or where it is not `again` to be
    /// started.
    #[must_use]
    fn recover_x11(
        &mut self,
        mut server: Server,
        now: Instant,
        (why, within): (&str, Duration),
        again: bool,
    ) -> Option<Server> {
        self.stop_waking(server.waking.take());
        // Every window it had has gone with it.
        let gone = self.windows.iter();
        let gone = gone.filter(|mapped| matches!(mapped.role, Role::X11(_)));
        let gone: Vec<WindowId> = gone.map(|mapped| mapped.id).collect();
        for id in gone {
            self.remove_window(id);
        }
        self.x11.apart.clear();
        self.x11.told = None;
        // Nor is anything kept of the surfaces it drew them on. Smithay
        // keeps each by the number the X server gave it, to pair it with
        // its window, and goes on keeping it after they are paired and
        // after the X server has gone (`docs/UPSTREAM.md`). The next X
        // server numbers its windows from one again, and a window of its
        // that says its number before its surface does was paired with
        // the surface of a window of this one, which is gone, and never
        // shown. So what pairs them is made anew for each X server.
        self.display.remove_global::<Self>(self.x11.shell.global());
        self.x11.shell = XWaylandShellState::new::<Self>(&self.display);

        if again && self.x11.restarts.allow(now) {
            let within = i64::try_from(within.as_secs()).unwrap_or(i64::MAX);
            let within = omorfos_i18n::Value::Number(within);
            let said = self.words.say(why, &[("seconds", within)]);
            self.happened(&said, now);
            Some(server)
        } else {
            let said = self.words.say("x11-keeps-stopping", &[]);
            self.problems.found(said);
            None
        }
    }

    /// Has the X server put a window that is being given the keyboard
    /// over its others, as the desktop has it.
    pub(crate) fn raise_x11(&mut self, focus: Option<&Focus>) {
        if let (Some(Focus::X11(window)), Some(manager)) = (focus, self.x11.wm.as_mut()) {
            // The only failure is the X server having gone.
            let _ = manager.raise_window(window);
        }
    }

    /// Tells programs written for X11 what a program written for Wayland
    /// has copied or selected, in what forms, or that it no longer has.
    ///
    /// What the keeper keeps of what a program written for X11 still holds
    /// is kept back: the X server goes on asking that program for it, as it
    /// would anywhere, which a program need not have the keyboard to do, as
    /// `xsel` does not for an editor in a terminal. It is offered once the
    /// program lets go of it.
    pub(crate) fn offer_to_x11(&mut self, which: SelectionTarget, kinds: Option<Vec<String>>) {
        let kept = kinds
            .as_ref()
            .is_some_and(|kinds| kinds.iter().any(|kind| kind == KEPT));
        let holding = self.x11.holding(which);
        if kept && holding.held {
            holding.back = kinds;
            return;
        }
        *holding = Holding::default();
        let kinds = kinds.map(passed_on);
        let manager = self.x11.wm.as_mut();
        // The only failure is the X server having gone.
        let _ = manager.map(|manager| {
            let _ = manager.new_selection(which, kinds);
            sent(manager);
        });
    }

    /// Has what a program written for X11 copied or selected written to
    /// `to`, in the form `kind`, for a program written for Wayland that is
    /// pasting it.
    pub(crate) fn send_from_x11(&mut self, which: SelectionTarget, kind: String, to: OwnedFd) {
        let handle = self.event_loop.clone();
        let manager = self.x11.wm.as_mut();
        // A failure leaves the program that asked with nothing to read.
        let _ = manager.map(|manager| manager.send_selection(which, kind, to, handle));
    }

    /// The window of a program written for X11 that is part of the desktop.
    fn managed(&self, window: &X11Surface) -> Option<&Mapped> {
        let role = Role::X11(window.clone());
        self.windows.iter().find(|mapped| mapped.role == role)
    }

    /// Hands a window of a program written for X11 to the desktop once it
    /// has drawn something to show.
    pub(crate) fn map_x11_if_ready(&mut self, surface: &WlSurface) {
        let mut apart = self.x11.apart.iter();
        let found =
            apart.position(|(window, own)| own == surface && !window.is_override_redirect());
        let drawn = with_renderer_surface_state(surface, |state| state.buffer().is_some());
        let Some(index) = found.filter(|_| drawn == Some(true)) else {
            return;
        };
        let (x11, _) = self.x11.apart.remove(index);
        let window = Window::new_x11_window(x11.clone());
        window.on_commit();
        let size = x11.geometry().size;
        let size = omorfos_core::geometry::Size::new(size.w.unsigned_abs(), size.h.unsigned_abs());
        let (app_id, title) = (
            handlers::held_id(x11.class()),
            handlers::held_title(x11.title()),
        );
        let listed = self.foreign_toplevels.new_toplevel::<Self>(&title, &app_id);
        crate::kept::listed(self.autostarted.parts.relay.as_ref(), &listed, None);
        // A window that does not draw its own titlebar is given ours.
        let decorated = !x11.is_decorated();
        let at = self.pointer_position();
        let id = self.desktop.add_window(app_id, title, size, at, decorated);
        // The process is the X server's to say, not the window's: a
        // program writes its own `_NET_WM_PID`, and could name one omorfos
        // has just started to take its activation. One the server cannot
        // say is of no process omorfos started.
        let process = x11.get_client_pid().ok().filter(|pid| *pid != 0);
        let (pid, startup) = (process, x11.startup_id());
        let urgent = urgent(&x11);
        self.windows.push(Mapped {
            id,
            window,
            surface: surface.clone(),
            role: Role::X11(x11),
            listed,
            kept_by: None,
            reply: None,
        });
        // How small it said it can be before it was shown.
        let least = self.windows.last().map_or_default(tiles::least);
        self.desktop.set_least(id, least);
        if self.asked_for(surface, pid, startup) {
            self.desktop.activate(id);
        }
        // Urgent before it was shown, it wants attention, unless shown to
        // the user with focus.
        self.desktop.want_attention(id, urgent);
    }

    /// Lets go of a window of a program written for X11 that is no longer
    /// to be shown.
    fn forget_x11(&mut self, window: &X11Surface) {
        self.x11.apart.retain(|(apart, _)| apart != window);
        if let Some(id) = self.managed(window).map(|mapped| mapped.id) {
            self.remove_window(id);
        }
    }

    /// Applies an operation to a window of a program written for X11, if
    /// it is part of the desktop.
    fn on_x11(&mut self, window: &X11Surface, operation: impl FnOnce(&mut Desktop, WindowId)) {
        if let Some(id) = self.managed(window).map(|mapped| mapped.id) {
            operation(&mut self.desktop, id);
        }
    }

    /// Starts moving or resizing the frame of a window of a program
    /// written for X11, which has asked for it.
    fn begin_x11(&mut self, window: &X11Surface, wanted: impl FnOnce(&Self, WindowId) -> Wanted) {
        if let Some(id) = self.managed(window).map(|mapped| mapped.id) {
            let wanted = wanted(self, id);
            self.begin(id, wanted);
        }
    }
}

impl XWaylandShellHandler for Compositor {
    fn xwayland_shell_state(&mut self) -> &mut XWaylandShellState {
        &mut self.x11.shell
    }

    fn surface_associated(&mut self, _: XwmId, surface: WlSurface, window: X11Surface) {
        // From here on the window has something to be drawn from. One
        // that does not manage itself joins the desktop once it has drawn,
        // which it may have already.
        self.x11.apart.push((window, surface.clone()));
        self.map_x11_if_ready(&surface);
    }
}

/// Whether a window of a program written for X11 says, in its hints, that
/// it is urgent: that it wants the user's attention.
fn urgent(window: &X11Surface) -> bool {
    window.hints().is_some_and(|hints| hints.urgent)
}

impl XwmHandler for Compositor {
    fn xwm_state(&mut self, id: XwmId) -> &mut X11Wm {
        // The one asked for, the current one first: Smithay names an X
        // server's client for its manager only as it starts one, and each
        // started is kept, as the current one or the one last let go of.
        let x11 = &mut self.x11;
        let managers = x11.wm.iter_mut().chain(x11.lost.iter_mut());
        #[expect(
            clippy::expect_used,
            reason = "a manager once started is kept, current or let go of"
        )]
        let manager = managers
            .min_by_key(|manager| manager.id() != id)
            .expect("no X11 window manager");
        manager
    }

    fn new_window(&mut self, _: XwmId, _: X11Surface) {}

    fn new_override_redirect_window(&mut self, _: XwmId, _: X11Surface) {}

    fn map_window_request(&mut self, _: XwmId, window: X11Surface) {
        // Every window may be shown. It joins the desktop when it has
        // drawn something.
        let _ = window.set_mapped(true);
    }

    fn mapped_override_redirect_window(&mut self, _: XwmId, _: X11Surface) {}

    fn unmapped_window(&mut self, _: XwmId, window: X11Surface) {
        self.forget_x11(&window);
    }

    fn destroyed_window(&mut self, _: XwmId, window: X11Surface) {
        self.forget_x11(&window);
    }

    fn configure_request(
        &mut self,
        _: XwmId,
        window: X11Surface,
        _x: Option<i32>,
        _y: Option<i32>,
        width: Option<u32>,
        height: Option<u32>,
        _reorder: Option<Reorder>,
    ) {
        // A window that is not part of the desktop yet may be whatever
        // size it likes. One that is has the size the desktop gave it.
        if self.managed(&window).is_none() {
            let mut area: Rectangle<i32, Logical> = window.geometry();
            let wide = width.and_then(|width| i32::try_from(width).ok());
            let tall = height.and_then(|height| i32::try_from(height).ok());
            area.size.w = wide.unwrap_or(area.size.w);
            area.size.h = tall.unwrap_or(area.size.h);
            let _ = window.configure(area);
        }
    }

    fn configure_notify(
        &mut self,
        _: XwmId,
        _: X11Surface,
        _: Rectangle<i32, Logical>,
        _: Option<u32>,
    ) {
    }

    fn property_notify(&mut self, _: XwmId, window: X11Surface, property: WmWindowProperty) {
        let title =
            (property == WmWindowProperty::Title).then(|| handlers::held_title(window.title()));
        if let Some((mapped, title)) = self.managed(&window).zip(title) {
            mapped.listed.send_title(&title);
            mapped.listed.send_done();
            let id = mapped.id;
            self.desktop.set_title(id, title);
        }
        // A program written for X11 says how small it can be in a property
        // of its own, which it may change without drawing anything new.
        let hints = (property == WmWindowProperty::NormalHints).then_some(());
        let least = self.managed(&window).zip(hints);
        if let Some((id, least)) = least.map(|(mapped, ())| (mapped.id, tiles::least(mapped))) {
            self.desktop.set_least(id, least);
        }
        // Its urgency, which ICCCM has a program say in its hints, as
        // wanting the user's attention.
        let hints = (property == WmWindowProperty::Hints).then_some(());
        if let Some((mapped, ())) = self.managed(&window).zip(hints) {
            let id = mapped.id;
            self.desktop.want_attention(id, urgent(&window));
        }
    }

    fn maximize_request(&mut self, _: XwmId, window: X11Surface) {
        self.on_x11(&window, |desktop, id| desktop.set_maximized(id, true));
    }

    fn unmaximize_request(&mut self, _: XwmId, window: X11Surface) {
        self.on_x11(&window, |desktop, id| desktop.set_maximized(id, false));
    }

    fn fullscreen_request(&mut self, _: XwmId, window: X11Surface) {
        self.on_x11(&window, |desktop, id| desktop.set_fullscreen(id, true));
    }

    fn unfullscreen_request(&mut self, _: XwmId, window: X11Surface) {
        self.on_x11(&window, |desktop, id| desktop.set_fullscreen(id, false));
    }

    fn resize_request(&mut self, _: XwmId, window: X11Surface, _: u32, _: ResizeEdge) {
        // Whichever edge was asked for, the corner nearest the pointer is
        // what is dragged, as with a drag begun from the keyboard.
        self.begin_x11(&window, |compositor, id| {
            let frame = compositor.frame_facts(id);
            Wanted::Resize(frame.nearest_corner(compositor.pointer_position()))
        });
    }

    fn move_request(&mut self, _: XwmId, window: X11Surface, _: u32) {
        self.begin_x11(&window, |_, _| Wanted::Move);
    }

    fn allow_selection_access(&mut self, _: XwmId, _: SelectionTarget) -> bool {
        // As for programs written for Wayland: what has been copied is for
        // whoever has the keyboard, and no one else. Programs written for
        // X11 share it among themselves, which cannot be helped.
        matches!(self.keyboard.current_focus(), Some(Focus::X11(_)))
    }

    fn send_selection(&mut self, _: XwmId, which: SelectionTarget, kind: String, to: OwnedFd) {
        // A program written for X11 is pasting what a program written for
        // Wayland copied, which that program is asked for. If it has gone,
        // there is nothing to paste. What the compositor copied itself, it
        // writes.
        match which {
            SelectionTarget::Clipboard => {
                // Smithay's own borrow of what is on offer ends here, before
                // it is asked for again.
                let offer = current_data_device_selection_userdata::<Self>(&self.seat)
                    .as_deref()
                    .cloned();
                match offer {
                    Some(Offer::Text(text)) => self.hand_over(&text, to),
                    _ => {
                        let _ = request_data_device_client_selection(&self.seat, kind, to);
                    }
                }
            }
            SelectionTarget::Primary => {
                let _ = request_primary_client_selection(&self.seat, kind, to);
            }
        }
    }

    fn new_selection(&mut self, _: XwmId, which: SelectionTarget, kinds: Vec<String>) {
        // What a program written for X11 has copied or selected is offered
        // by the compositor on its behalf, in the kinds that may be.
        *self.x11.holding(which) = Holding {
            held: true,
            back: None,
        };
        let kinds = passed_on(kinds);
        match which {
            SelectionTarget::Clipboard => {
                set_data_device_selection(&self.display, &self.seat, kinds, Offer::X11);
            }
            SelectionTarget::Primary => {
                set_primary_selection(&self.display, &self.seat, kinds, Offer::X11);
            }
        }
    }

    fn cleared_selection(&mut self, _: XwmId, which: SelectionTarget) {
        let held = std::mem::take(self.x11.holding(which));
        // What was kept back meanwhile is offered now, in its place.
        if let Some(back) = held.back {
            self.offer_to_x11(which, Some(back));
            return;
        }
        // It is taken back only if it is still what is on offer: one made
        // on behalf of the X server, and not text of the compositor's own.
        match which {
            SelectionTarget::Clipboard => {
                // Smithay's own borrow of what is on offer is let go of
                // before it is cleared.
                let offer = current_data_device_selection_userdata::<Self>(&self.seat);
                let ours = matches!(offer.as_deref(), Some(Offer::X11));
                drop(offer);
                let _ = ours.then(|| clear_data_device_selection(&self.display, &self.seat));
            }
            SelectionTarget::Primary => {
                let ours = current_primary_selection_userdata(&self.seat).is_some();
                let _ = ours.then(|| clear_primary_selection(&self.display, &self.seat));
            }
        }
    }

    fn disconnected(&mut self, _: XwmId) {
        // The X server it was for has no more to say to it. It is kept for
        // what Smithay may still ask of it, and there is room for another.
        self.x11.lost = self.x11.wm.take().or(self.x11.lost.take());
        // Nor is the turn watched for it any longer: what its X server
        // does next is told by whether the watch cut it off.
        let watch = self.x11.watching.take();
        let cut = watch.is_some_and(|watch| watch.cut());
        let server = self.x11.server.iter_mut();
        server.for_each(|server| server.cut_off |= cut);
        // An X server can go on without it, where a program closed the
        // manager's connection, as X11 lets any program do to any other.
        // Its windows would be shown unmanaged, and nothing would ever
        // start another manager for it, so it is ended, and started again
        // as one that stops is: its connection to us is cut, and Xwayland
        // ends as it is closed. Cutting it only marks it so; it is closed
        // where clients are next read from, and only if one of them has
        // said something, which an idle X server need never do. So the
        // session lets go of it by name before the turn is out
        // (`docs/UPSTREAM.md`).
        self.end_x11();
    }
}

impl Compositor {
    /// Ends the X server there is, by cutting its connection to the
    /// compositor, for the session to let go of before the turn is out.
    fn end_x11(&mut self) {
        let backend = self.display.backend_handle();
        let ended = |server: &Server| {
            let client = server.client.id();
            backend.kill_client(client.clone(), DisconnectReason::ConnectionClosed);
            client
        };
        self.x11.cut = self.x11.server.as_ref().map(ended);
    }
}

smithay::delegate_xwayland_shell!(Compositor);

/// Where X servers put the sockets programs reach them by.
const SOCKETS: &str = "/tmp/.X11-unix";

/// What the kernel says it is, which under WSL names Microsoft.
const KERNEL: &str = "/proc/sys/kernel/osrelease";

/// What the user is told when an X server cannot be started: that
/// `sockets` is there and cannot be written to, where it is, as under WSL,
/// which keeps it for its own X server, read-only, and is named by the
/// kernel's `release`; or, failing that, why the server said it could not.
/// The X server's own reason, that no number was free, says nothing of
/// the directory.
fn cannot_run(sockets: &std::path::Path, release: &str) -> &'static str {
    use rustix::fs::{Access, access};
    let there = sockets.is_dir();
    let unwritable = there && access(sockets, Access::WRITE_OK).is_err();
    let wsl = release.to_ascii_lowercase().contains("microsoft");
    match (unwritable, wsl) {
        (false, _) => "x11-cannot-run",
        (true, false) => "x11-sockets-read-only",
        (true, true) => "x11-sockets-read-only-wsl",
    }
}

#[cfg(test)]
mod tests {
    use omorfos_ipc::protocols::{OFFERED, X_SERVER};
    use smithay::reexports::wayland_server::Display;

    use super::*;

    /// A number no X server has, with what listens on its TCP port on
    /// every address of this machine's name: where a library that is turned
    /// away by an X server's sockets goes next.
    fn no_x_server_but_its_port() -> (String, Vec<std::net::TcpListener>) {
        use std::net::{TcpListener, ToSocketAddrs};
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::SocketAddr;

        // Past those the X servers of the tests take, and of a session.
        (100..1000)
            .find_map(|number: u16| {
                let path = format!("{SOCKETS}/X{number}");
                let abstract_name = SocketAddr::from_abstract_name(path.as_bytes()).unwrap();
                let socket = std::path::Path::new(&path).exists()
                    || UnixStream::connect_addr(&abstract_name).is_ok();
                let addresses = ("localhost", 6000 + number).to_socket_addrs().unwrap();
                let listening: Result<Vec<_>, _> = addresses.map(TcpListener::bind).collect();
                let listening = listening.ok().filter(|_| !socket);
                listening.map(|listening| (format!(":{number}"), listening))
            })
            .unwrap()
    }

    #[test]
    fn the_x_servers_resources_are_set_through_its_sockets_alone() {
        let (display, listening) = no_x_server_but_its_port();
        for listener in &listening {
            listener.set_nonblocking(true).unwrap();
        }
        let resources =
            ["Xft.dpi", "Xcursor.size", "Xcursor.theme"].map(|name| (name, "1".to_owned()));
        let (done, finished) = std::sync::mpsc::channel();
        let setting = omorfos_ipc::threads::start("resources", move || {
            set_resources(&display, &resources, ANSWERED_WITHIN);
            done.send(()).unwrap();
        })
        .unwrap();
        // Nor is it waited on where nothing there answers.
        finished.recv_timeout(Duration::from_secs(10)).unwrap();
        // Another X server on that port, as one forwarded by SSH, is not
        // told the session's settings. A connection, if made, is queued
        // by the time the worker has finished.
        let reached: Vec<_> = listening
            .iter()
            .filter_map(|listener| listener.accept().ok().map(|(_, from)| from))
            .collect();
        assert_eq!(reached, [], "connected over TCP");
        setting.join().unwrap();
    }

    /// A stand-in X server, which answers only what a test has it answer: a
    /// socket, listening with a queue of `queue`, where an X server of a
    /// number none has would have its abstract socket, with that number and
    /// the address.
    pub(super) fn a_stand_in_x_server(queue: i32) -> (String, SocketAddrUnix, OwnedFd) {
        // Past the numbers `no_x_server_but_its_port` tries: its test
        // connects to each, and would wait on one whose queue is full.
        (2000..3000)
            .find_map(|number: u16| {
                let path = format!("{SOCKETS}/X{number}");
                let address = SocketAddrUnix::new_abstract_name(path.as_bytes()).unwrap();
                let flags = SocketFlags::CLOEXEC;
                let socket = net::socket_with(AddressFamily::UNIX, SocketType::STREAM, flags, None);
                let socket = socket.unwrap();
                let free = !std::path::Path::new(&path).exists();
                let bound = free && net::bind(&socket, &address).is_ok();
                bound.then(|| {
                    net::listen(&socket, queue).unwrap();
                    (format!(":{number}"), address, socket)
                })
            })
            .unwrap()
    }

    /// Whether setting the resources of the X server at `display` ends,
    /// given up on after a fifth of a second, within a few.
    fn the_resources_are_given_up_on(display: String) -> bool {
        let resources =
            ["Xft.dpi", "Xcursor.size", "Xcursor.theme"].map(|name| (name, "1".to_owned()));
        let (done, finished) = std::sync::mpsc::channel();
        omorfos_ipc::threads::start("resources", move || {
            set_resources(&display, &resources, Duration::from_millis(200));
            done.send(()).unwrap();
        })
        .unwrap();
        finished.recv_timeout(Duration::from_secs(5)).is_ok()
    }

    #[test]
    fn the_resources_of_an_x_server_that_never_answers_are_given_up_on() {
        let (display, _, _listening) = a_stand_in_x_server(8);
        assert!(the_resources_are_given_up_on(display));
    }

    #[test]
    fn the_resources_of_an_x_server_that_takes_no_more_connections_are_given_up_on() {
        let (display, address, _listening) = a_stand_in_x_server(0);
        // Its queue filled, as an X server's is that has stopped taking
        // what connects to it.
        let mut queued = Vec::new();
        loop {
            let flags = SocketFlags::NONBLOCK | SocketFlags::CLOEXEC;
            let socket = net::socket_with(AddressFamily::UNIX, SocketType::STREAM, flags, None);
            let socket = socket.unwrap();
            match net::connect(&socket, &address) {
                Ok(()) => queued.push(socket),
                Err(full) => {
                    assert_eq!(full, Errno::AGAIN);
                    break;
                }
            }
        }
        assert!(the_resources_are_given_up_on(display));
    }

    #[test]
    fn the_resources_of_an_x_server_that_answers_a_byte_at_a_time_are_given_up_on() {
        let (display, _, listening) = a_stand_in_x_server(8);
        omorfos_ipc::threads::start("trickling", move || {
            let connection = net::accept_with(&listening, SocketFlags::CLOEXEC).unwrap();
            // The start of a setup that succeeded, as long as one can be,
            // and the rest a byte at a time, for ten seconds.
            let answer = [1, 0, 11, 0, 0, 0, 0xff, 0xff].into_iter();
            for byte in answer.chain(std::iter::repeat(0)).take(200) {
                if net::send(&connection, &[byte], net::SendFlags::NOSIGNAL).is_err() {
                    break;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
        })
        .unwrap();
        assert!(the_resources_are_given_up_on(display));
    }

    /// What a stand-in X server was asked, each request whole, as the
    /// resources were set through it: one that answers the root window's
    /// resources as being of the kind `kind`, `value` and `more` bytes
    /// more, and answers every other request as an X server would that
    /// had nothing to say against it.
    fn the_resources_set_through(kind: u32, value: &[u8], more: u32) -> Vec<Vec<u8>> {
        use std::io::{Read, Write};

        use x11rb::protocol::xproto::{Screen, Setup};
        use x11rb::x11_utils::Serialize;

        let (display, _, listening) = a_stand_in_x_server(8);
        let value = value.to_vec();
        let answering = omorfos_ipc::threads::start("an x server", move || {
            let connection = net::accept_with(&listening, SocketFlags::CLOEXEC).unwrap();
            let mut connection = UnixStream::from(connection);
            // Asked to set up, with no authorisation, it answers that it
            // has, with a screen whose root window is 1.
            connection.read_exact(&mut [0; 12]).unwrap();
            let mut setup = Setup {
                status: 1,
                protocol_major_version: 11,
                resource_id_mask: 0x1f_ffff,
                maximum_request_length: u16::MAX,
                roots: vec![Screen {
                    root: 1,
                    ..Screen::default()
                }],
                ..Setup::default()
            };
            setup.length = u16::try_from((setup.serialize().len() - 8) / 4).unwrap();
            connection.write_all(&setup.serialize()).unwrap();
            let mut asked = Vec::new();
            let mut head = [0; 4];
            while connection.read_exact(&mut head).is_ok() {
                let length = usize::from(u16::from_le_bytes([head[2], head[3]])) * 4;
                let mut request = head.to_vec();
                request.resize(length, 0);
                connection.read_exact(&mut request[4..]).unwrap();
                let sequence = u16::try_from(asked.len() + 1).unwrap().to_le_bytes();
                let mut answer = vec![0; 32];
                answer[..4].copy_from_slice(&[1, 8, sequence[0], sequence[1]]);
                // Every request that has an answer is either the one for a
                // property, or one asked only to know the others were taken.
                if request[0] == 20 {
                    let padded = value.len().div_ceil(4) * 4;
                    let words = u32::try_from(padded / 4).unwrap();
                    let bytes = u32::try_from(value.len()).unwrap();
                    answer[4..8].copy_from_slice(&words.to_le_bytes());
                    answer[8..12].copy_from_slice(&kind.to_le_bytes());
                    answer[12..16].copy_from_slice(&more.to_le_bytes());
                    answer[16..20].copy_from_slice(&bytes.to_le_bytes());
                    answer.extend(&value);
                    answer.resize(32 + padded, 0);
                }
                if request[0] == 20 || request[0] == 43 {
                    connection.write_all(&answer).unwrap();
                }
                asked.push(request);
            }
            asked
        })
        .unwrap();
        let resources =
            ["Xft.dpi", "Xcursor.size", "Xcursor.theme"].map(|name| (name, "1".to_owned()));
        let started = Instant::now();
        set_resources(&display, &resources, Duration::from_secs(5));
        assert!(
            started.elapsed() < Duration::from_secs(4),
            "waited on an answer"
        );
        answering.join().unwrap()
    }

    /// What was asked to be written as the resources, of those asked.
    fn written(asked: &[Vec<u8>]) -> Vec<&[u8]> {
        // ChangeProperty, with its length at 20 and what it writes after.
        let written = asked.iter().filter(|request| request[0] == 18);
        written
            .map(|request| {
                // Put in place of what was, on the root window, as text in
                // bytes.
                assert_eq!(request[1], 0, "replaced");
                assert_eq!(request[4..8], 1_u32.to_le_bytes(), "on the root window");
                assert_eq!(request[12..16], STRING.to_le_bytes(), "as text");
                assert_eq!(request[16], 8, "in bytes");
                let length = u32::from_le_bytes(request[20..24].try_into().unwrap());
                &request[24..24 + usize::try_from(length).unwrap()]
            })
            .collect()
    }

    const STRING: u32 = 31;
    const OURS: &[u8] = b"Xft.dpi:\t1\nXcursor.size:\t1\nXcursor.theme:\t1\n";

    #[test]
    fn resources_longer_than_are_read_are_asked_for_in_part_and_left_as_they_are() {
        let asked = the_resources_set_through(STRING, b"", 1);
        assert_eq!(asked[0][0], 20, "asked for a property");
        let length = u32::from_le_bytes(asked[0][20..24].try_into().unwrap());
        assert!(length <= 16 * 1024, "asked for {length} fours of bytes");
        assert_eq!(written(&asked), [&[0_u8; 0]; 0], "written back");
    }

    #[test]
    fn resources_of_another_kind_are_written_over() {
        // What an X server gives of a property asked for as text that is
        // not: its kind, and how long it is, and nothing of it.
        let asked = the_resources_set_through(STRING + 1, b"", 8);
        assert_eq!(written(&asked), [OURS]);
    }

    #[test]
    fn other_resources_are_kept_and_ours_put_in_place_of_what_was() {
        let had = b"Other:\tone\n\nXft.dpi:\t2\n";
        let asked = the_resources_set_through(STRING, had, 0);
        assert_eq!(written(&asked), [[&b"Other:\tone\n\n"[..], OURS].concat()]);
    }

    #[test]
    fn an_x_server_that_cannot_put_its_socket_where_they_go_is_said_to_be_so_and_wsl_by_name() {
        use std::os::unix::fs::PermissionsExt;

        let wsl = "5.15.167.4-microsoft-standard-WSL2\n";
        let elsewhere = "6.12.0-1-amd64\n";
        let sockets = tempfile::TempDir::new().unwrap();
        // Where it can be written to, the X server's own reason is said.
        assert_eq!(cannot_run(sockets.path(), wsl), "x11-cannot-run");
        // And where it is not there at all, which the X server says.
        let missing = sockets.path().join("missing");
        assert_eq!(cannot_run(&missing, elsewhere), "x11-cannot-run");
        // Where it cannot, that is said, and that WSL keeps it.
        let read_only = std::fs::Permissions::from_mode(0o555);
        std::fs::set_permissions(sockets.path(), read_only).unwrap();
        assert_eq!(
            cannot_run(sockets.path(), elsewhere),
            "x11-sockets-read-only"
        );
        assert_eq!(cannot_run(sockets.path(), wsl), "x11-sockets-read-only-wsl");
        let writable = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(sockets.path(), writable).unwrap();
    }

    #[test]
    fn programs_of_the_other_kind_are_offered_a_few_kinds_of_what_was_copied_each_as_a_kind_is() {
        let named = |names: &[&str]| names.iter().map(|&name| name.to_owned()).collect();
        // As a program offers them, the best first.
        let ordinary: Vec<String> = named(&["text/plain;charset=utf-8", "UTF8_STRING", KEPT]);
        assert_eq!(passed_on(ordinary.clone()), ordinary);
        // Ten thousand of a program's own naming: the first few.
        let many: Vec<String> = (0..10_000).map(|at| format!("kind/{at}")).collect();
        assert_eq!(passed_on(many.clone()), many[..MOST_KINDS]);
        // Ones too long, empty, or not written as a kind is, are left out.
        let long = "a".repeat(LONGEST_KIND + 1);
        let odd = named(&[
            "text/plain",
            &long,
            "",
            "with space",
            "ünïcode",
            "image/png",
        ]);
        assert_eq!(passed_on(odd), named(&["text/plain", "image/png"]));
        assert_eq!(
            passed_on(vec!["a".repeat(LONGEST_KIND)]).len(),
            1,
            "as long as may be"
        );
    }

    // No program but the X server is shown it, so it is not among what a
    // program is offered, which the integration tests check.
    #[test]
    fn the_x_servers_own_protocol_is_offered_at_the_version_listed() {
        let display = Display::<Compositor>::new().unwrap();
        let handle = display.handle();
        let x11 = X11::new(&handle);
        let offered = handle
            .backend_handle()
            .global_info(x11.shell.global())
            .unwrap();
        let listed = OFFERED
            .iter()
            .find(|protocol| protocol.interface == X_SERVER);
        let listed = listed.map(|protocol| (protocol.interface, protocol.version));
        assert_eq!(listed, Some((offered.interface.name, offered.version)));
    }
}
