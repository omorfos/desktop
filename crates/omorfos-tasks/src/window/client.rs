//! The task manager's window on the screen: a Wayland client with one
//! window, `omorfos_shell::window`'s, which hands the window's events and
//! the readings to its [`Pane`] and puts what that paints on the window.
//!
//! Nothing here decides what is shown or what a key means; that is the
//! pane's. This carries: events and readings go in, pictures come out.

use std::error::Error;
use std::ffi::OsString;
use std::io::{self, Read, Write};
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use omorfos_config::{Idle, Store, Theme};
use omorfos_i18n::Words;
use omorfos_shell::theming::Theming;
use omorfos_shell::window::{Asked, Event, Globals, Kept, Ready, Window};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::{ReadEventsGuard, WaylandError};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_pointer, wl_region, wl_registry,
    wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_dispatch, delegate_noop,
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1, ext_background_effect_surface_v1,
};
use wayland_protocols::ext::idle_notify::v1::client::{
    ext_idle_notification_v1, ext_idle_notifier_v1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use super::{Pace, Pane};
use crate::read::Units;
use crate::readings::{Readings, Reads, Taken, WARM_UP};
use crate::watch::Watch;
use crate::window::{Places, Told};

/// Why the window could not go on.
pub type Failure = Box<dyn Error + Send + Sync>;

/// What program the window is, as its desktop entry is named.
const APP_ID: &str = "omorfos-tasks";

/// Its own size, in units of layout, while the compositor leaves its size
/// to it: room for every column, and a screenful of rows.
const SIZE: (u32, u32) = (800, 560);

/// What the compositor is to offer for a window to be made at all.
const MISSING: &str = "the compositor offers no window: it lacks wl_compositor, wl_shm, \
                       xdg_wm_base or wp_viewporter";

/// What the window is made with: what reads the system, and how often; the
/// machine's units and where its processes are read, which a process is
/// checked under before it is ended; the configuration it looks as, which
/// it follows while it is open, and what it says; and how large it is
/// while the compositor leaves its size to it.
pub struct Setup {
    /// What reads the system, once each time it is called, on a thread of
    /// its own.
    pub reads: Reads,
    /// How long it is from one reading to the next, until a pace is
    /// chosen in the View menu, which ticks every second whatever this is.
    pub every: Duration,
    /// How soon after the first reading the second is begun, at most
    /// `every`: a quarter of a second as the window is opened, so that
    /// what is counted between two readings is there almost at once
    /// (ADR 139).
    pub warm_up: Duration,
    /// The units of the machine read.
    pub units: Units,
    /// Where the processes are read, `/` but in the tests.
    pub root: PathBuf,
    /// The configuration it is drawn as, its theme followed as it changes
    /// while the window is open, as by the sun or by hand, so that it stays
    /// one sheet with the titlebar the compositor draws (ADR 138); or none,
    /// where there is none to follow, and it looks as omorfos does.
    pub config: Option<Store>,
    /// What it says.
    pub words: Words,
    /// Its own size, in units of layout.
    pub size: (u32, u32),
    /// How long the user is to have done nothing for the compositor to
    /// say they are away: about as long as the screens take to go off,
    /// so that the click or key that wakes them, which the compositor says
    /// they are back with first, answers no question (ADR 138). None where
    /// they never go off.
    pub away: Option<Duration>,
    /// Whether motion is reduced, as `appearance.reduce_motion` says: the
    /// sidebar is then there at once, and does not slide.
    pub still: bool,
}

/// The task manager's window: a connection to the compositor, the window
/// on it, and the readings of the system.
///
/// It does nothing by itself. Whoever has it calls [`TaskWindow::turn`]
/// when there may be something to do, or leaves it to
/// [`TaskWindow::serve`].
pub struct TaskWindow {
    connection: Connection,
    queue: EventQueue<App>,
    app: App,
    /// The readings, and how often the reading thread was last told to
    /// read, which is the pane's, as the View menu chooses.
    readings: Readings,
    paced: Pace,
    /// The configuration it follows, if it has one, and why it is looked
    /// at each second rather than watched, if it is, until that is asked.
    theming: Option<Theming>,
    unwatched: Option<io::Error>,
    /// How many readings it has taken.
    taken: u64,
    /// What it waits for the connection to be ready for besides being read
    /// from: written to, where the compositor has not read all it was sent.
    out: PollFlags,
}

impl TaskWindow {
    /// The task manager's window on the Wayland connection `wayland`, made
    /// as `setup` says, its readings begun at once.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be used, or the readings
    /// cannot be begun.
    pub fn new(wayland: UnixStream, setup: Setup) -> Result<Self, Failure> {
        let Setup {
            reads,
            every,
            warm_up,
            units,
            root,
            config,
            words,
            size,
            away,
            still,
        } = setup;
        let theme = config
            .as_ref()
            .map_or_else(Theme::default, |config| config.current().theme.clone());
        let (theming, unwatched) = config.map(Theming::follow).unzip();
        let title = words.say("window-title", &[]);
        let mut pane = Pane::new(Watch::new(units, root), theme, words);
        pane.reduce_motion(still);
        let paced = pane.pace();
        // The least it can be, as the theme's sizes say (ADR 138).
        let window = Window::new(Asked {
            title,
            app_id: APP_ID.to_owned(),
            size,
            least: pane.least(),
        });
        let connection = Connection::from_socket(wayland).map_err(Failure::from);
        connection.and_then(|connection| {
            let readings = Readings::start(reads, every, warm_up).map_err(Failure::from);
            readings.map(|readings| {
                let queue = connection.new_event_queue();
                connection.display().get_registry(&queue.handle(), ());
                // Answered once everything the compositor offers is said.
                connection.display().sync(&queue.handle(), ());
                Self {
                    connection,
                    queue,
                    app: App::new(window, pane, away),
                    readings,
                    paced,
                    theming,
                    unwatched: unwatched.flatten(),
                    taken: 0,
                    out: PollFlags::empty(),
                }
            })
        })
    }

    /// Does whatever there is to do, without waiting, at the time `now`,
    /// counted from when it started: takes in what the compositor says and
    /// the readings handed over, and draws the window where anything shown
    /// changed. Returns whether it is done with: asked to close.
    ///
    /// # Errors
    ///
    /// Returns an error once the compositor has gone or stopped making
    /// sense, or offers no window.
    pub fn turn(&mut self, now: Duration) -> Result<bool, Failure> {
        // Whether reading with nothing to read counts as a failure depends
        // on how the library was built, so the outcome is not looked at
        // here. A real failure is kept by the connection and comes back
        // from everything after it, down to the flush that ends the turn.
        let _ = self.queue.prepare_read().map(ReadEventsGuard::read);
        let handled = self.queue.dispatch_pending(&mut self.app);
        let handle = self.queue.handle();
        handled
            .map_err(Failure::from)
            .and_then(|_| {
                self.retheme(now);
                self.app.show(&handle)
            })
            .map(|()| {
                // What the user did first, on the window as it was painted,
                // so that a reading handed over with it, as with the pointer
                // coming onto the list, is held as they meant it to be.
                let closed = self.app.act(now);
                let pace = self.app.pane.pace();
                if pace != self.paced {
                    self.readings.pace(pace.every());
                    self.paced = pace;
                }
                for Taken { look, elapsed } in self.readings.taken.try_iter() {
                    self.app.pane.take(look, elapsed);
                    self.taken = self.taken.saturating_add(1);
                }
                closed
            })
            .and_then(|closed| self.app.draw(now, &handle).map(|()| closed))
            .and_then(|closed| {
                // The pointer takes the shape of what it is over, as painted;
                // nothing is asked where that is the shape it has.
                self.app.window.point_as(self.app.pane.pointing());
                self.flush().map(|()| closed)
            })
    }

    /// Takes in the configuration as it is at `now`, where it is followed,
    /// and draws the window in its theme where that changed, as the
    /// compositor draws its titlebar. A watcher of it that can no longer be
    /// read is let go, and the configuration looked at each second
    /// instead, and why said by [`TaskWindow::serve`].
    fn retheme(&mut self, now: Duration) {
        if let Some(theming) = self.theming.as_mut()
            && theming.refresh(now)
        {
            self.app.pane.retheme(theming.config().theme.clone());
        }
    }

    /// Why the configuration is looked at each second rather than watched
    /// for changes, where it cannot be watched, for the program to say:
    /// once, as it opens.
    pub fn unwatched(&mut self) -> Option<io::Error> {
        self.unwatched.take()
    }

    /// Sends what has been asked of the compositor: what it has no room
    /// for yet, as while it is slow to read, is sent once it has, and the
    /// window waits to be able to write meanwhile.
    fn flush(&mut self) -> Result<(), Failure> {
        match self.connection.flush() {
            Err(WaylandError::Io(error)) if error.kind() == io::ErrorKind::WouldBlock => {
                self.out = PollFlags::OUT;
                Ok(())
            }
            flushed => {
                self.out = PollFlags::empty();
                flushed.map_err(Failure::from)
            }
        }
    }

    /// How many readings it has taken, shown or held.
    #[must_use]
    pub const fn readings(&self) -> u64 {
        self.taken
    }

    /// Whether the compositor last said the user is away, as it does once
    /// they have done nothing for as long as [`Setup::away`] says.
    #[must_use]
    pub const fn away(&self) -> bool {
        self.app.presence.gone
    }

    /// Runs the window, asleep until there is something to do, until it is
    /// asked to close. Why its configuration stopped being watched, where
    /// it did, is said on `errors`, once, as it is then looked at each
    /// second instead.
    ///
    /// # Errors
    ///
    /// As for [`TaskWindow::turn`], and once the wait for something to do
    /// fails, as it does not when only interrupted.
    pub fn serve(&mut self, errors: &mut dyn Write) -> Result<(), Failure> {
        let started = Instant::now();
        let mut woken = Ok(());
        loop {
            let turned = woken.map_err(Failure::from);
            if turned.and_then(|()| self.turn(started.elapsed()))? {
                return Ok(());
            }
            say_unwatched(errors, self.theming.as_mut().and_then(Theming::lost));
            let readings = &self.readings.woken;
            let theming = self.theming.as_ref();
            let mut sources = [
                PollFd::new(&self.connection, PollFlags::IN | self.out),
                PollFd::new(readings, PollFlags::IN),
                PollFd::from_borrowed_fd(awaited(theming, readings.as_fd()), PollFlags::IN),
            ];
            // As long as there is nothing to do: until the scheme's next
            // step while it turns, the configuration is to be looked at, or
            // a tooltip waited for is due.
            let now = started.elapsed();
            let longest = theming.and_then(|theming| theming.longest(now));
            let tip = self.app.pane.deadline().map(|due| due.saturating_sub(now));
            let longest = waiting(longest.into_iter().chain(tip).min());
            let slept = sleep(&mut sources, longest.as_ref());
            // A byte for each reading handed over, and no more than two of
            // them, as the thread waits while one has not been taken.
            let handed = sources[1].revents().contains(PollFlags::IN);
            woken = slept.and_then(|()| {
                let mut said = [0; 8];
                let read = handed.then(|| (&self.readings.woken).read(&mut said));
                read.transpose().map(drop)
            });
        }
    }

    /// Where everything of the window was last painted, in units of layout
    /// from its top left corner, if it has been.
    #[must_use]
    pub fn places(&self) -> Option<&Places> {
        self.app.pane.places()
    }

    /// What a screen reader is to be told of the window now, as a value,
    /// until it is told through AccessKit (ADR 138).
    #[must_use]
    pub fn told(&mut self) -> Told {
        self.app.pane.told()
    }
}

/// What wakes the window when its configuration changes, where it is
/// followed and watched, `theming`; where it is not, `otherwise`, which is
/// waited for already, stands in its place.
fn awaited<'a>(theming: Option<&'a Theming>, otherwise: BorrowedFd<'a>) -> BorrowedFd<'a> {
    theming.and_then(Theming::as_fd).unwrap_or(otherwise)
}

/// Waits until one of `sources` is ready, or `longest` has gone by, where
/// there is a longest. A wait that is interrupted, as by a signal, is waited
/// again.
///
/// # Errors
///
/// Returns an error where the kernel refuses the wait, which says so.
fn sleep(sources: &mut [PollFd<'_>], longest: Option<&Timespec>) -> io::Result<()> {
    let polled = rustix::io::retry_on_intr(|| poll(sources, longest));
    polled.map(drop).map_err(|error| {
        let error = io::Error::from(error);
        io::Error::new(
            error.kind(),
            format!("waiting for something to do: {error}"),
        )
    })
}

/// How long to wait, as the kernel is told it, for `longest`, if there is
/// a longest: a wait longer than it can be told, which none is, as long as
/// it can be.
fn waiting(longest: Option<Duration>) -> Option<Timespec> {
    longest.map(|longest| Timespec {
        tv_sec: i64::try_from(longest.as_secs()).unwrap_or(i64::MAX),
        tv_nsec: i64::from(longest.subsec_nanos()),
    })
}

/// The task manager's window on the Wayland display whose socket is at
/// `display`, or on the connection the compositor handed over where it
/// handed one, reading this machine, as the configuration the environment
/// names, as `variable` looks it up, has it look, in `words`; until it is
/// asked to close. Why the configuration cannot be watched, where it
/// cannot, or stopped being, is said on `errors`.
pub(crate) fn run(
    display: &Path,
    variable: &dyn Fn(&str) -> Option<String>,
    words: Words,
    errors: &mut dyn Write,
) -> Result<(), Failure> {
    let root = PathBuf::from("/");
    let (config, idle, still) = configured(variable);
    let setup = Setup {
        reads: Reads::under(&root),
        every: Pace::default().every(),
        warm_up: WARM_UP,
        units: Units::of_this_machine(),
        root,
        config,
        words,
        size: SIZE,
        away: away(idle.screen_off),
        still,
    };
    let connected = omorfos_shell::connect(display);
    let connected = connected.map_err(|error| format!("{}: {error}", display.display()));
    connected
        .map_err(Failure::from)
        .and_then(|wayland| TaskWindow::new(wayland, setup))
        .and_then(|mut window| {
            say_unwatched(errors, window.unwatched());
            window.serve(errors)
        })
}

/// Says on `errors` that the configuration is looked at each second, and
/// why, where it cannot be watched, `why`: once as the window opens, and
/// once more where it stops being watched while the window is open, as
/// the portal says it. If even that cannot be said, there is nobody to say
/// it to.
fn say_unwatched(errors: &mut dyn Write, why: Option<io::Error>) {
    if let Some(why) = why {
        let _ = writeln!(
            errors,
            "omorfos-tasks: its configuration is looked at each second, as it cannot be \
             watched for changes: {why}"
        );
    }
}

/// The configuration the window is to look as, to be followed while it is
/// open, and when the screens go off and whether motion is reduced: as the
/// user's configuration, which the environment `variable` looks up finds,
/// has them, or as it last loaded where it does not load now, as the
/// compositor keeps it; and none, and as omorfos has them, where there is
/// none. When the screens go off and motion are read once, as the window
/// opens.
fn configured(variable: &dyn Fn(&str) -> Option<String>) -> (Option<Store>, Idle, bool) {
    let set = |name: &str| variable(name).map(OsString::from);
    let (home, config) = (set("HOME"), set("XDG_CONFIG_HOME"));
    let runtime = set("XDG_RUNTIME_DIR");
    let config = omorfos_config::config_dir(config.as_deref(), home.as_deref());
    config.map_or_else(
        || (None, Idle::default(), false),
        |config| {
            let store = Store::open_in_session(config, runtime.as_deref());
            let general = &store.current().general;
            let (idle, still) = (general.idle, general.appearance.reduce_motion);
            (Some(store), idle, still)
        },
    )
}

/// How long the user is to have done nothing to be taken to be away, where
/// the screens go off after `screen_off` seconds of it: a second less, so
/// that the compositor has said they are away before the screens are off,
/// but never less than a second; and never, where they never go off.
fn away(screen_off: u32) -> Option<Duration> {
    let seconds = screen_off.saturating_sub(1).max(1);
    (screen_off > 0).then(|| Duration::from_secs(u64::from(seconds)))
}

/// What the Wayland connection's events act on.
struct App {
    window: Window,
    pane: Pane,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    shell: Option<xdg_wm_base::XdgWmBase>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    decorations: Option<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
    shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    /// What blurs what is behind the window, which it stands on the glass
    /// of its titlebar over where offered (ADR 138).
    effects: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    /// The first seat, and its keyboard and pointer, once asked for.
    seat: Option<wl_seat::WlSeat>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    /// What tells of the user being away and back, if the compositor
    /// offers it from its second version, which tells of input alone; and
    /// what it tells by, once asked for, and for how long being away is.
    notifier: Option<ext_idle_notifier_v1::ExtIdleNotifierV1>,
    idle: Option<ext_idle_notification_v1::ExtIdleNotificationV1>,
    away: Option<Duration>,
    presence: Presence,
    /// Whether the compositor has said everything it offers.
    listed: bool,
    /// Whether the window has been put on the screen.
    shown: bool,
    /// Whether the compositor asked for it to be drawn anew, as at a new
    /// size, since it last was.
    redraw: bool,
}

impl AsMut<Window> for App {
    fn as_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl App {
    /// Nothing offered yet, `window` not yet shown, showing `pane`, the
    /// user taken to be away after doing nothing for `away`, if ever.
    const fn new(window: Window, pane: Pane, away: Option<Duration>) -> Self {
        Self {
            window,
            pane,
            compositor: None,
            shm: None,
            shell: None,
            viewporter: None,
            scales: None,
            decorations: None,
            shapes: None,
            effects: None,
            seat: None,
            keyboard: None,
            pointer: None,
            notifier: None,
            idle: None,
            away,
            presence: Presence {
                gone: false,
                back: false,
            },
            listed: false,
            shown: false,
            redraw: false,
        }
    }

    /// Puts the window on the screen once the compositor has said what it
    /// offers, if it is not on it yet.
    fn show(&mut self, handle: &QueueHandle<Self>) -> Result<(), Failure> {
        if !self.listed || self.shown {
            return Ok(());
        }
        let needed = self.compositor.as_ref().zip(self.shell.as_ref());
        let needed = needed.zip(self.viewporter.as_ref()).zip(self.shm.as_ref());
        let Some((((compositor, shell), viewporter), _)) = needed else {
            return Err(MISSING.into());
        };
        let globals = Globals {
            compositor,
            shell,
            viewporter,
            scales: self.scales.as_ref(),
            decorations: self.decorations.as_ref(),
            shapes: self.shapes.as_ref(),
            effects: self.effects.as_ref(),
        };
        self.window.show(globals, handle);
        self.shown = true;
        // Told of input alone, as what keeps the screens on while a film
        // plays does not keep them on behind a lock.
        let timeout = self.away.map(|away| {
            let millis = u32::try_from(away.as_millis());
            millis.unwrap_or(u32::MAX)
        });
        let asked = self.notifier.as_ref().zip(self.seat.as_ref()).zip(timeout);
        self.idle = asked.map(|((notifier, seat), timeout)| {
            notifier.get_input_idle_notification(timeout, seat, handle, ())
        });
        Ok(())
    }

    /// Hands what happened to the window to the pane, at `now`, the user
    /// coming back first, as the compositor says so before it hands on the
    /// input they come back with. Returns whether it was asked to close.
    fn act(&mut self, now: Duration) -> bool {
        if std::mem::take(&mut self.presence.back) {
            self.pane.back(now);
        }
        let mut closed = false;
        for event in self.window.events() {
            match event {
                Event::Draw => self.redraw = true,
                Event::Closed => closed = true,
                Event::Focused(focused) => self.pane.focus_window(focused, now),
                Event::Pointer(pointer) => self.pane.pointer(pointer, now),
                Event::Key { key, code } => closed |= self.pane.key(&key, code, now),
                Event::Released(code) => self.pane.released(code, now),
            }
        }
        closed
    }

    /// Draws the window, at `now`, where it is to be drawn anew or anything
    /// shown changed.
    fn draw(&mut self, now: Duration, handle: &QueueHandle<Self>) -> Result<(), Failure> {
        // Asked for while the compositor is not ready for it, it is drawn
        // once it is, as the window says with a draw then.
        // Drawn too while the sidebar slides, a frame at a time, and on
        // another ground, as when the keyboard goes.
        self.pane.stand_on(self.window.ground());
        let asked = std::mem::take(&mut self.redraw) | self.pane.stale() | self.pane.moving(now);
        let due = self.window.due(asked);
        let drawn = self.shm.as_ref().filter(|_| due).map_or(Ok(()), |shm| {
            let (canvas, changed) = self.pane.draw(self.window.size(), self.window.scale());
            let drawn = self.window.draw(shm, canvas, &changed, handle);
            drawn.map(|()| self.pane.shown(now))
        });
        drawn.map_err(Failure::from)
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        app: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        // A registry also says when something goes, which leaves the
        // window with what it has.
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            app.global(registry, (name, &interface, version), handle);
        }
    }
}

impl App {
    /// Binds what the compositor offers that the window is made with, the
    /// global `name`, an `interface` at `version`.
    fn global(
        &mut self,
        registry: &wl_registry::WlRegistry,
        (name, interface, version): (u32, &str, u32),
        handle: &QueueHandle<Self>,
    ) {
        let app = self;
        match interface {
            "wl_compositor" => {
                app.compositor = Some(registry.bind(name, version.min(4), handle, ()));
            }
            "wl_shm" => app.shm = Some(registry.bind(name, 1, handle, ())),
            "xdg_wm_base" => app.shell = Some(registry.bind(name, version.min(5), handle, ())),
            "wp_viewporter" => app.viewporter = Some(registry.bind(name, 1, handle, ())),
            "wp_fractional_scale_manager_v1" => {
                app.scales = Some(registry.bind(name, 1, handle, ()));
            }
            "zxdg_decoration_manager_v1" => {
                app.decorations = Some(registry.bind(name, 1, handle, ()));
            }
            "wp_cursor_shape_manager_v1" => {
                app.shapes = Some(registry.bind(name, 1, handle, ()));
            }
            "ext_background_effect_manager_v1" => {
                app.effects = Some(registry.bind(name, 1, handle, ()));
            }
            "ext_idle_notifier_v1" if version >= 2 => {
                app.notifier = Some(registry.bind(name, 2, handle, ()));
            }
            // From 7 the layout of the keyboard comes in sealed memory,
            // which needs no file of the compositor's anywhere. Each seat's
            // keys and pointer reach the window; the first says when the
            // user is away.
            "wl_seat" => {
                let seat = registry.bind(name, version.min(7), handle, ());
                app.seat = app.seat.take().or(Some(seat));
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(
        app: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        // The pointer and the keyboard are asked for where the seat has
        // them, as asking for one it has never had is an error, and once:
        // told again, the window keeps those it has.
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let typing = capabilities.contains(wl_seat::Capability::Keyboard);
            let keyboard = app.keyboard.take();
            app.keyboard = keyboard.or_else(|| typing.then(|| seat.get_keyboard(handle, ())));
            let pointing = capabilities.contains(wl_seat::Capability::Pointer);
            let pointer = app.pointer.take();
            app.pointer = pointer.or_else(|| pointing.then(|| seat.get_pointer(handle, ())));
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for App {
    fn event(
        app: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // All the compositor offers was said before this.
        app.listed = true;
    }
}

impl Dispatch<ext_idle_notification_v1::ExtIdleNotificationV1, ()> for App {
    fn event(
        app: &mut Self,
        _: &ext_idle_notification_v1::ExtIdleNotificationV1,
        event: ext_idle_notification_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Away, or back, which is said before the input they came back
        // with is handed on.
        let back = matches!(event, ext_idle_notification_v1::Event::Resumed);
        app.presence.back |= back;
        app.presence.gone = !back;
    }
}

/// Whether the user is away, as the compositor last said, and whether they
/// have come back since the window last acted on it.
#[derive(Debug, Clone, Copy)]
struct Presence {
    gone: bool,
    back: bool,
}

delegate_dispatch!(App: [xdg_wm_base::XdgWmBase: ()] => Window);
delegate_dispatch!(App: [wl_callback::WlCallback: Ready] => Window);
delegate_dispatch!(App: [wl_buffer::WlBuffer: Kept] => Window);
delegate_dispatch!(App: [xdg_surface::XdgSurface: ()] => Window);
delegate_dispatch!(App: [xdg_toplevel::XdgToplevel: ()] => Window);
delegate_dispatch!(App: [zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1: ()] => Window);
delegate_dispatch!(App: [wp_fractional_scale_v1::WpFractionalScaleV1: ()] => Window);
delegate_dispatch!(App: [wl_pointer::WlPointer: ()] => Window);
delegate_dispatch!(App: [wl_keyboard::WlKeyboard: ()] => Window);
delegate_dispatch!(App: [ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1: ()] => Window);
delegate_noop!(App: ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1);
delegate_noop!(App: wl_region::WlRegion);
delegate_noop!(App: wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: wl_shm_pool::WlShmPool);
delegate_noop!(App: wp_viewporter::WpViewporter);
delegate_noop!(App: wp_viewport::WpViewport);
delegate_noop!(App: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
delegate_noop!(App: zxdg_decoration_manager_v1::ZxdgDecorationManagerV1);
delegate_noop!(App: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(App: wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(App: ext_idle_notifier_v1::ExtIdleNotifierV1);

#[cfg(test)]
mod tests;
