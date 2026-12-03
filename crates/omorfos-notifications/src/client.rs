//! The notifications as a program: their place on the screen, the pointer,
//! and the time.
//!
//! Nothing here decides which notifications are showing or how they look;
//! that is [`Stack`]. This carries: what the bus hears goes in, pictures go
//! out, clicks come back, and programs are told what became of what they
//! sent.

use std::io::{self, Write};
use std::mem;
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use omorfos_config::{Following, Part, States, Store};
use omorfos_icons::Icons;
use omorfos_ipc::{Client as Ipc, Reply, Request, Steady};
use omorfos_shell::sheet::Sheet;
use omorfos_ui::{Glide, Motion, Scale, Text};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::ReadEventsGuard;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::{Bus, Clicked, Event, Failure, Key, Reason, Stack};

/// The left and right buttons of a mouse, as Linux numbers them.
const LEFT_BUTTON: u32 = 0x110;
const RIGHT_BUTTON: u32 = 0x111;

/// The keys a notification is worked with, as Linux numbers them: where
/// they are on every layout, so that they are read without one.
const ESCAPE: u32 = 1;
const TAB: u32 = 15;
const ENTER: u32 = 28;
const SPACE: u32 = 57;
const KEYPAD_ENTER: u32 = 96;
const UP: u32 = 103;
const LEFT: u32 = 105;
const RIGHT: u32 = 106;
const DOWN: u32 = 108;

/// The modifier Shift is, in the layouts the compositor hands out.
const SHIFT: u32 = 1;

/// The notifications: a connection to the compositor as a Wayland client,
/// the service on the bus, and what is showing.
///
/// It does nothing by itself. Whoever has it calls [`Notifier::turn`] when
/// there may be something to do, or leaves it to [`Notifier::serve`].
pub struct Notifier {
    connection: Connection,
    queue: EventQueue<Shell>,
    shell: Shell,
    bus: Bus,
    /// Where the compositor says what is wrong with the session, which is
    /// shown among the notifications. Absent outside a session that has
    /// it, where the compositor shows that itself.
    news: Option<Steady>,
    /// Tells when the theme may have changed, or has it looked at each
    /// second while it cannot be watched.
    following: Following,
}

impl Notifier {
    /// Notifications on the Wayland connection `wayland`, heard of over
    /// `bus`, themed and set up from the configuration in `config`,
    /// starting from what was kept of it in the directory given beside it,
    /// if one is, as the compositor does ([`Store::keep_in`]); with the
    /// pictures that are named looked up in `icons`.
    ///
    /// `news` is a connection to the compositor's own socket, on which it
    /// is asked to say what is wrong with the session, so that it can be
    /// shown among the notifications, made again at `socket` once it
    /// closes, where that is given, as the compositor is started anew under
    /// the relay. Without one, or if it cannot be asked, the compositor
    /// goes on showing that itself.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be used.
    pub fn new(
        wayland: UnixStream,
        bus: Bus,
        (news, socket): (Option<Ipc>, Option<&Path>),
        (config, kept): (&Path, Option<&Path>),
        icons: Icons,
    ) -> Result<Self, Failure> {
        let socket = socket.map(Path::to_owned);
        let asked = Some(Request::ShowProblems);
        let news = news.and_then(|news| Steady::new(news, asked, socket, Duration::ZERO).ok());
        let connection = Connection::from_socket(wayland);
        connection.map_err(Failure::from).map(|connection| {
            let queue = connection.new_event_queue();
            connection.display().get_registry(&queue.handle(), ());
            let store = Store::open(config).starting_from(kept);
            let (following, why) = Following::of(&store);
            if let Some(why) = why {
                // If even that cannot be said, there is nobody to say it to.
                let _ = writeln!(
                    io::stderr(),
                    "omorfos-notifications: {}: looked at each second, as it cannot be watched \
                     for changes: {why}",
                    config.display()
                );
            }
            Self {
                connection,
                queue,
                shell: Shell::new(store, icons),
                bus,
                news,
                following,
            }
        })
    }

    /// Does whatever there is to do, without waiting, at the time `now`,
    /// counted from when the program started: takes in what programs sent,
    /// lets go of the notifications whose time is up, draws what changed,
    /// and tells programs what became of theirs.
    ///
    /// # Errors
    ///
    /// Returns an error once the compositor or the bus has gone. The
    /// program is of no use after that.
    pub fn turn(&mut self, now: Duration) -> Result<(), Failure> {
        // Whether reading with nothing to read counts as a failure depends
        // on how the library was built, so the outcome is not looked at
        // here. A real failure is kept by the connection and comes back
        // from everything after it, down to the flush that ends the turn.
        let _ = self.queue.prepare_read().map(ReadEventsGuard::read);
        // What the pointer does is taken in as of now.
        self.shell.now = now;
        let handled = self.queue.dispatch_pending(&mut self.shell);
        let handled = handled.map(drop).map_err(Failure::from);
        // A notification on its way to another look is drawn again as it
        // goes.
        self.shell.stale |= self.shell.motion.due(now);
        handled
            .and_then(|()| self.learn(now))
            .and_then(|()| self.hear(now))
            .and_then(|()| {
                let shown = self.shell.show(&self.queue.handle(), now);
                self.shell.glide(now);
                shown.map_err(Failure::from)
            })
            .and_then(|()| self.connection.flush().map_err(Failure::from))
    }

    /// Takes in what the compositor has said is wrong with the session.
    fn learn(&mut self, now: Duration) -> Result<(), Failure> {
        let shell = &mut self.shell;
        let heard = self.news.as_mut().map_or(Ok(()), |news| {
            news.hear(now, |reply| shell.told(&reply, now))
        });
        heard.map_err(Failure::from)
    }

    /// When there will next be something to do without anything having
    /// happened: when the next notification's time runs out, one that is
    /// changing colour is due to be drawn again, one on its way to its
    /// place is to be moved on, or the next step of day turning into night.
    #[must_use]
    pub fn deadline(&self) -> Option<Duration> {
        let gone = self.shell.stack.deadline();
        let drawn = self.shell.motion.deadline();
        let gliding = self.shell.gliding;
        let turning = self.shell.store.turns();
        let due = gone.into_iter().chain(drawn).chain(gliding);
        due.chain(turning).min()
    }

    /// Runs the notifications, asleep until there is something to do,
    /// until they cannot go on. Returns why.
    pub fn serve(&mut self) -> Failure {
        let started = Instant::now();
        loop {
            let now = started.elapsed();
            if let Err(failure) = self.turn(now) {
                return failure;
            }
            let mut sources = vec![
                PollFd::new(&self.connection, PollFlags::IN),
                PollFd::new(&self.bus, PollFlags::IN),
            ];
            let following = self.following.as_fd();
            sources.extend(following.map(|fd| PollFd::from_borrowed_fd(fd, PollFlags::IN)));
            let news = self.news.iter().filter_map(Steady::waited);
            sources.extend(news.map(|news| PollFd::from_borrowed_fd(news, PollFlags::IN)));
            let longest = self.deadline().map(|deadline| deadline.saturating_sub(now));
            // While the compositor is away, until it is tried again.
            let again = self.news.as_ref().and_then(|news| news.until(now));
            let unwatched = self.following.longest();
            let longest = longest.into_iter().chain(again).chain(unwatched).min();
            let longest = longest.and_then(|longest| Timespec::try_from(longest).ok());
            // A wait that is interrupted is a wake-up like any other, and
            // anything worse shows in the turn that follows.
            let _ = poll(&mut sources, longest.as_ref());
        }
    }

    /// Takes in what programs sent and what time has done, and tells
    /// programs what is no longer showing.
    fn hear(&mut self, now: Duration) -> Result<(), Failure> {
        let shell = &mut self.shell;
        let mut lost = false;
        for event in self.bus.events() {
            match event {
                Event::Show(note) => {
                    let crowded = shell.stack.show(note, now);
                    shell.gone.extend(crowded.map(|id| (id, Reason::Expired)));
                }
                Event::Close(id) => {
                    let closed = shell.stack.close(id);
                    shell.gone.extend(closed.then_some((id, Reason::Closed)));
                }
                Event::Lost => lost = true,
            }
            shell.stale = true;
        }
        // What omorfos itself said goes too, and no program is told.
        let before = shell.stack.len();
        let expired = shell.stack.expire(now);
        shell.stale |= shell.stack.len() != before;
        shell
            .gone
            .extend(expired.into_iter().map(|id| (id, Reason::Expired)));

        let changed = self.following.refresh(&mut shell.store);
        let reloaded = changed.map(|changed| {
            if changed {
                shell.settle();
            }
        });
        // Day turning into night, or night into day, a step at a time.
        shell.stale |= shell.store.at(now);
        // A click is told of before the notification's going is.
        let mut clicked = mem::take(&mut shell.clicked).into_iter();
        let clicked = clicked.try_for_each(|(id, key)| self.bus.invoked(id, &key));
        let mut gone = mem::take(&mut shell.gone).into_iter();
        let told = gone.try_for_each(|(id, reason)| self.bus.closed(id, reason));
        let told = clicked.and(told);
        let bus = if lost {
            Err("the bus that notifications are sent over has gone".into())
        } else {
            Ok(())
        };
        reloaded.map_err(Failure::from).and(told).and(bus)
    }
}

/// Shows notifications in the session whose Wayland socket is at `wayland`
/// and whose bus is at `address`, or the session's own if there is none
/// given, until it cannot go on. Returns why.
pub(crate) fn run(
    wayland: &Path,
    address: Option<&str>,
    socket: Option<&Path>,
    config: (&Path, Option<&Path>),
    icons: Icons,
) -> Failure {
    let wayland = omorfos_shell::connect(wayland).map_err(Failure::from);
    let joined = wayland.and_then(|wayland| Bus::open(address).map(|bus| (wayland, bus)));
    // A session without the compositor's own socket shows what is wrong
    // itself.
    let news = socket.and_then(|socket| Ipc::connect(socket).ok());
    let notifier = joined
        .and_then(|(wayland, bus)| Notifier::new(wayland, bus, (news, socket), config, icons));
    match notifier {
        Ok(mut notifier) => notifier.serve(),
        Err(failure) => failure,
    }
}

/// What the Wayland connection's events act on.
struct Shell {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layers: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    pointer: Option<wl_pointer::WlPointer>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    /// Whether Shift is held, which turns Tab round.
    shifted: bool,
    /// The surfaces the notifications are on, one each, from the top.
    faces: Vec<Face>,
    /// The screen they are on, once the compositor has said, until none
    /// is left: the one the first was put on, so that they stay together.
    screen: Option<wl_output::WlOutput>,
    stack: Stack,
    /// The time, as of the turn being taken.
    now: Duration,
    store: Store,
    text: Text,
    icons: Icons,
    /// The notifications that were clicked and whose senders have yet to
    /// be told.
    clicked: Vec<(u32, String)>,
    /// The notifications that are no longer showing and that programs have
    /// yet to be told of, with why.
    gone: Vec<(u32, Reason)>,
    /// The notifications that are on their way from one look to another.
    motion: Motion,
    /// When those on their way to their places are next to be moved on.
    gliding: Option<Duration>,
    /// Whether what is showing may differ from what is on the screen.
    stale: bool,
}

/// The surface a notification is on.
struct Face {
    /// Which notification it is.
    key: Key,
    sheet: Sheet,
    layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    fraction: wp_fractional_scale_v1::WpFractionalScaleV1,
    /// How large the compositor has been asked to make it.
    size: (u32, u32),
    /// How far from the top and the right of the screen it is to go.
    margin: (u32, u32),
    /// How far from the top it is on its way there, once it has been put
    /// anywhere.
    top: Glide,
    /// Whether it has been put anywhere yet.
    placed: bool,
    /// How far from the top and the right of the screen the compositor has
    /// been asked to put it, if it has been.
    at: Option<(i32, i32)>,
    /// Whether the compositor has agreed to that size.
    ready: bool,
    /// How many pixels the screen has to a unit.
    scale: Scale,
}

impl Face {
    /// Asks the compositor to put the surface where it has got to at `now`
    /// on its way to its place, if it has not asked that already. Says
    /// whether it asked.
    fn place(&mut self, now: Duration) -> bool {
        let margin = (self.top.now(now), self.margin.1.cast_signed());
        let moved = Some(margin) != self.at;
        if moved {
            self.layer.set_margin(margin.0, margin.1, 0, 0);
            self.at = Some(margin);
        }
        moved
    }

    /// Gives the surface back.
    fn close(self) {
        self.fraction.destroy();
        self.layer.destroy();
        self.sheet.destroy();
    }
}

/// What the compositor offers that the notifications are drawn with.
type Globals<'a> = (
    &'a wl_compositor::WlCompositor,
    &'a zwlr_layer_shell_v1::ZwlrLayerShellV1,
    &'a wp_viewporter::WpViewporter,
    &'a wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
);

impl Shell {
    fn new(store: Store, mut icons: Icons) -> Self {
        let usual = store.current().general.notifications.timeout.get();
        icons.set_theme(&store.current().general.icons.theme);
        Self {
            compositor: None,
            shm: None,
            layers: None,
            viewporter: None,
            scales: None,
            pointer: None,
            keyboard: None,
            shifted: false,
            faces: Vec::new(),
            screen: None,
            stack: Stack::new(usual),
            now: Duration::ZERO,
            store,
            text: Text::new(),
            icons,
            clicked: Vec::new(),
            gone: Vec::new(),
            motion: Motion::new(),
            gliding: None,
            stale: false,
        }
    }

    /// Takes in a configuration that changed.
    fn settle(&mut self) {
        let general = &self.store.current().general;
        self.stack.set_usual(general.notifications.timeout.get());
        self.icons.set_theme(&general.icons.theme);
        self.stale = true;
    }

    /// Takes in something the compositor said on its own socket. Only the
    /// state of the session is of any use here, for what it says is wrong.
    fn told(&mut self, reply: &Reply, now: Duration) {
        if let Reply::State(state) = reply {
            self.stale |= self.stack.tell(&state.problems, &state.events, now);
        }
    }

    /// Takes the key `key`, pressed on the notification with the keyboard:
    /// Tab and the arrows move through it and its buttons, Enter and Space
    /// choose as a click does, and Escape dismisses it, as the other button
    /// does.
    fn pressed(&mut self, key: u32) {
        let clicked = match key {
            TAB => {
                self.stale |= self.stack.step(!self.shifted);
                None
            }
            RIGHT | DOWN | LEFT | UP => {
                self.stale |= self.stack.step(matches!(key, RIGHT | DOWN));
                None
            }
            ENTER | KEYPAD_ENTER | SPACE => self.stack.press(true),
            ESCAPE => self.stack.press(false),
            _ => None,
        };
        if let Some(clicked) = clicked {
            self.took(clicked);
        }
    }

    /// Takes in what a click did, for its program to be told.
    fn took(&mut self, clicked: Clicked) {
        let chose = clicked.chose.map(|chose| (clicked.id, chose));
        self.clicked.extend(chose);
        // One that stays has not gone.
        let gone = (!clicked.stays).then_some((clicked.id, Reason::Dismissed));
        self.gone.extend(gone);
        self.stale = true;
    }

    /// Notes where the pointer is on the notification it is on, `at` in
    /// units of layout from its corner, for a button there to be lit.
    fn aim(&mut self, (x, y): (f64, f64)) {
        let theme = &self.store.current().theme;
        // A surface is a few thousand units at most: as whole units, it fits.
        #[expect(clippy::cast_possible_truncation, reason = "a surface's units fit")]
        let at = (x.floor() as i32, y.floor() as i32);
        self.stale |= self.stack.aim(theme, at);
    }

    /// Puts each notification on the screen on a surface of its own, takes
    /// away the surfaces of those that have gone, and draws them if they no
    /// longer show what they should.
    fn show(&mut self, handle: &QueueHandle<Self>, now: Duration) -> io::Result<()> {
        if !mem::take(&mut self.stale) {
            return Ok(());
        }
        let theme = &self.store.current().theme;
        self.stack.fit(theme, &mut self.text);
        let layout = self.stack.layout(theme);
        let mut faces = mem::take(&mut self.faces);
        faces
            .extract_if(.., |face| layout.iter().all(|place| place.key != face.key))
            .for_each(Face::close);
        // With none left, the next is put where the compositor chooses.
        self.screen.take_if(|_| faces.is_empty());
        let globals = self.compositor.as_ref().zip(self.shm.as_ref());
        let globals = globals.zip(self.layers.as_ref());
        let globals = globals.zip(self.viewporter.as_ref().zip(self.scales.as_ref()));
        // Until the compositor has offered everything, there is nothing to
        // draw with. Each offer makes this worth trying again.
        let Some((((compositor, shm), layers), (viewporter, scales))) = globals else {
            self.faces = faces;
            return Ok(());
        };
        let globals = (compositor, layers, viewporter, scales);
        let output = self.screen.clone();
        for place in &layout {
            let found = faces.iter().position(|face| face.key == place.key);
            let face = found.map_or_else(
                || Self::face(place.key, globals, output.as_ref(), handle),
                |found| faces.remove(found),
            );
            self.faces.push(face);
        }
        // Those showing move to make room for one that cannot be drawn yet
        // only once it can, so that the room is not left bare meanwhile.
        let mut faces = layout.iter().zip(&self.faces);
        let waiting = faces.any(|(place, face)| !face.ready || face.size != place.size);
        // They glide to their places, unless the theme has them change at
        // once, which is how a theme turns movement off, or motion is to
        // be reduced; one new to the screen is put in its place.
        let config = self.store.current();
        let changes = theme.style(Part::Notification, States::NONE).transition;
        let glides = changes.duration > 0 && !config.general.appearance.reduce_motion;
        for (place, face) in layout.iter().zip(&mut self.faces) {
            let margin = (place.top, place.right);
            // The compositor answers a new size by agreeing to it, and only
            // then is there a surface of that size to draw on.
            let resized = face.size != place.size;
            face.ready &= !resized;
            let moved = face.margin != margin && (!face.ready || !waiting);
            if resized {
                face.layer.set_size(place.size.0, place.size.1);
                face.size = place.size;
            }
            if moved {
                let top = margin.0.cast_signed();
                if face.placed {
                    face.top.go(top, now, glides);
                } else {
                    face.top = Glide::at(top);
                    face.placed = true;
                }
                face.margin = margin;
            }
            let placed = face.place(now);
            if resized || placed {
                face.sheet.surface().commit();
            }
        }
        let (text, icons) = (&mut self.text, &mut self.icons);
        let (stack, motion) = (&self.stack, &mut self.motion);
        motion.begin(now);
        let mut ready = self.faces.iter_mut().filter(|face| face.ready);
        let drawn = ready.try_for_each(|face| {
            let canvas = stack.paint(face.key, text, theme, face.scale, icons, motion);
            canvas.map_or(Ok(()), |canvas| {
                face.sheet.put(shm, &canvas, face.size, handle)
            })
        });
        motion.end();
        drawn
    }

    /// Moves each notification that is on its way to its place on to where
    /// it has got to at `now`, and notes when to move them on again.
    fn glide(&mut self, now: Duration) {
        for face in &mut self.faces {
            if face.place(now) {
                face.sheet.surface().commit();
            }
        }
        let moving = self.faces.iter().any(|face| face.top.moving(now));
        self.gliding = moving.then(|| now.saturating_add(Motion::FRAME));
    }

    /// A surface for the notification `key` is of: in the top right-hand
    /// corner of `output`, or of the screen the compositor chooses, which
    /// is the one the pointer is on, above everything, and never with the
    /// keyboard.
    fn face(
        key: Key,
        (compositor, layers, viewporter, scales): Globals<'_>,
        output: Option<&wl_output::WlOutput>,
        handle: &QueueHandle<Self>,
    ) -> Face {
        let surface = compositor.create_surface(handle, ());
        let layer = layers.get_layer_surface(
            &surface,
            output,
            zwlr_layer_shell_v1::Layer::Overlay,
            "notification".to_owned(),
            handle,
            (),
        );
        let corner = zwlr_layer_surface_v1::Anchor::Top | zwlr_layer_surface_v1::Anchor::Right;
        layer.set_anchor(corner);
        // Given the keyboard when asked for, to be worked without a pointer.
        layer.set_keyboard_interactivity(zwlr_layer_surface_v1::KeyboardInteractivity::OnDemand);
        let viewport = viewporter.get_viewport(&surface, handle, ());
        let fraction = scales.get_fractional_scale(&surface, handle, ());
        Face {
            key,
            sheet: Sheet::new(surface, viewport),
            layer,
            fraction,
            size: (0, 0),
            margin: (0, 0),
            top: Glide::at(0),
            placed: false,
            at: None,
            ready: false,
            scale: Scale::ONE,
        }
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Shell {
    fn event(
        shell: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        // A registry also says when something goes. If that is the screen
        // the notifications are on, the compositor closes their surfaces,
        // which is heard of there.
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            shell.stale = true;
            match interface.as_str() {
                "wl_compositor" => {
                    shell.compositor = Some(registry.bind(name, version.min(4), handle, ()));
                }
                "wl_shm" => shell.shm = Some(registry.bind(name, 1, handle, ())),
                "zwlr_layer_shell_v1" => shell.layers = Some(registry.bind(name, 1, handle, ())),
                "wp_viewporter" => shell.viewporter = Some(registry.bind(name, 1, handle, ())),
                "wp_fractional_scale_manager_v1" => {
                    shell.scales = Some(registry.bind(name, 1, handle, ()));
                }
                "wl_seat" => {
                    let _: wl_seat::WlSeat = registry.bind(name, version.min(5), handle, ());
                }
                // Only so as to be told which screen a surface is on.
                "wl_output" => {
                    let _: wl_output::WlOutput = registry.bind(name, 1, handle, ());
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        shell.stale = true;
        if let zwlr_layer_surface_v1::Event::Configure { serial, .. } = event {
            layer.ack_configure(serial);
            let faces = shell.faces.iter_mut();
            faces
                .filter(|face| face.layer == *layer)
                .for_each(|face| face.ready = true);
            return;
        }
        // The only other thing it says is that the compositor closed it,
        // as when its screen goes, which is the screen all of them are on.
        // What is showing is put up again together on another.
        mem::take(&mut shell.faces)
            .into_iter()
            .for_each(Face::close);
        shell.screen = None;
    }
}

impl Dispatch<wl_surface::WlSurface, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // A surface is told which screen it is on, and which it is no
        // longer on, which is only ever as it goes. The first to be told
        // says where the rest go.
        if let wl_surface::Event::Enter { output } = event
            && shell.screen.is_none()
        {
            shell.screen = Some(output);
        }
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        fraction: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The scale comes in parts of 120 to one. Told the one it already
        // has, a notification has nothing to do over.
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let scale = Scale::from_numerator(scale)
            && let Some(face) = shell
                .faces
                .iter_mut()
                .find(|face| face.fraction == *fraction && face.scale != scale)
        {
            face.scale = scale;
            shell.stale = true;
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Shell {
    fn event(
        shell: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let pointing = capabilities.contains(wl_seat::Capability::Pointer);
            let pointer = shell.pointer.take();
            shell.pointer = pointer.or_else(|| pointing.then(|| seat.get_pointer(handle, ())));
            let typing = capabilities.contains(wl_seat::Capability::Keyboard);
            let keyboard = shell.keyboard.take();
            shell.keyboard = keyboard.or_else(|| typing.then(|| seat.get_keyboard(handle, ())));
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                let mut faces = shell.faces.iter();
                let on = faces.find(|face| *face.sheet.surface() == surface);
                shell.stale |= shell.stack.point(on.map(|face| face.key), shell.now);
                shell.aim((surface_x, surface_y));
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => shell.aim((surface_x, surface_y)),
            wl_pointer::Event::Leave { .. } => shell.stale |= shell.stack.point(None, shell.now),
            wl_pointer::Event::Button {
                button: button @ (LEFT_BUTTON | RIGHT_BUTTON),
                state: WEnum::Value(state),
                ..
            } => {
                // The left button chooses: one of the notification's
                // buttons, or the notification, which goes; the right one
                // is a way to be rid of it without choosing anything. Each
                // as it is let go on what it went down on (ADR 113).
                if state == wl_pointer::ButtonState::Pressed {
                    shell.stack.pointer_down();
                } else if let Some(clicked) = shell.stack.pointer_up(button == LEFT_BUTTON) {
                    shell.took(clicked);
                }
                shell.stale = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            // The notification given the keyboard has it, and none once it
            // has gone elsewhere.
            wl_keyboard::Event::Enter { surface, .. } => {
                let mut faces = shell.faces.iter();
                let on = faces.find(|face| *face.sheet.surface() == surface);
                shell.stale |= shell.stack.focus(on.map(|face| face.key), shell.now);
            }
            wl_keyboard::Event::Leave { .. } => shell.stale |= shell.stack.focus(None, shell.now),
            wl_keyboard::Event::Modifiers { mods_depressed, .. } => {
                shell.shifted = mods_depressed & SHIFT != 0;
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => shell.pressed(key),
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Shell {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // All a buffer ever says is that the compositor has finished with
        // it, which it does once a newer picture has taken its place.
        buffer.destroy();
    }
}

delegate_noop!(Shell: wl_compositor::WlCompositor);
delegate_noop!(Shell: ignore wl_shm::WlShm);
delegate_noop!(Shell: wl_shm_pool::WlShmPool);
delegate_noop!(Shell: ignore wl_output::WlOutput);
delegate_noop!(Shell: zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(Shell: wp_viewporter::WpViewporter);
delegate_noop!(Shell: wp_viewport::WpViewport);
delegate_noop!(Shell: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
