//! The launcher as a program: its box on the screen, the keyboard, and the
//! request that starts what was picked.
//!
//! Nothing here decides what the launcher shows or what a key means; that
//! is [`Picker`]. This carries: keys and the pointer go in, pictures go
//! out, and one request goes to the compositor at the end.

use std::error::Error;
use std::io;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use omorfos_config::{Config, Easing, Mode, Part, States, Store, Theme};
use omorfos_i18n::{LAUNCHER, Words};
use omorfos_ipc::Client as Ipc;
use omorfos_shell::sheet::Sheet;
use omorfos_shell::typing::{Key as Typed, Typing};
use omorfos_shell::whole;
use omorfos_ui::field::{Edit, Way};
use omorfos_ui::{Area, Blink, Canvas, Glide, Motion, Scale, Text};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::ReadEventsGuard;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer, wl_keyboard,
    wl_output, wl_pointer, wl_region, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::blossom::{Blossom, Fold};
use crate::kept;
use crate::pasting::{self, Pasting};
use crate::{App, Icons, Key, ModeGlass, Numbers, Outcome, Picker, View};

/// Why the launcher could not go on.
pub type Failure = Box<dyn Error + Send + Sync>;

/// The left button of a mouse, as Linux numbers it.
const LEFT_BUTTON: u32 = 0x110;

/// How far a notch of a wheel scrolls, as the compositor says it: a row
/// of the list. A touchpad says less at a time.
const NOTCH: f64 = 15.0;

/// How far the pointer goes, in units of layout across and down together,
/// before a row under it is taken to be chosen by it, after the launcher
/// changed size under it (#180, finding 20).
const MOVED: i32 = 4;

/// Whether a row under the pointer is chosen by it: not while it rests
/// where it was as the launcher last changed size under it (#180, finding
/// 20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Rest {
    /// It has gone [`MOVED`] since, or the launcher has not changed size.
    Moved,
    /// The launcher changed size while the pointer was not on it, and has
    /// not been told where it is since.
    Unplaced,
    /// It rests here.
    At((i32, i32)),
}

/// The most rows one turn of the wheel goes by, more than the list ever
/// shows.
const MOST_SCROLLED: f64 = 64.0;

/// The most times a held key is taken again in one turn. A program that
/// was kept from running for a while does not then type a screenful.
const MOST_REPEATS: usize = 8;

/// The launcher: a connection to the compositor as a Wayland client, one to
/// its own socket, and the box on the screen.
///
/// It does nothing by itself. Whoever has it calls [`Launcher::turn`] when
/// there may be something to do, or leaves it to [`Launcher::serve`].
pub struct Launcher {
    connection: Connection,
    queue: EventQueue<Shell>,
    shell: Shell,
    /// Where what is typed is kept once it is done with, if anywhere, and
    /// how many seconds it is kept for, as the configuration says (ADR 122).
    typed: Option<PathBuf>,
    forget: u32,
}

impl Launcher {
    /// A launcher on the Wayland connection `wayland`, offering `apps` with
    /// their pictures from `icons`, themed and set up from the
    /// configuration in `config`, a file of it that does not load as the
    /// compositor keeps it in `kept`, if that says where, reading sums as
    /// `numbers`. What is picked
    /// is asked for over `commands`, a connection to the compositor's own
    /// socket.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be used.
    pub fn new(
        wayland: UnixStream,
        commands: Ipc,
        (config, kept): (&Path, Option<&Path>),
        apps: Vec<App>,
        icons: Icons,
        numbers: Numbers,
    ) -> Result<Self, Failure> {
        let connection = Connection::from_socket(wayland);
        connection.map_err(Failure::from).map(|connection| {
            let queue = connection.new_event_queue();
            connection.display().get_registry(&queue.handle(), ());
            let store = Store::open(config).starting_from(kept);
            let config = store.current();
            let mut picker = Picker::new(apps, config.general.launcher, numbers);
            picker.name_keys(config.general.appearance.key_names);
            let mut icons = icons;
            icons.set_theme(&config.general.icons.theme);
            Self {
                connection,
                queue,
                shell: Shell::new(config.theme.clone(), commands, picker, icons)
                    .blinking(blinks(config))
                    .reading_as(config.keys.ordinary()),
                typed: None,
                forget: config.general.launcher.forget.get(),
            }
        })
    }

    /// The same launcher showing every program as a grid, each one's icon
    /// over its name, if `grid`, rather than as a list.
    #[must_use]
    pub fn in_grid(mut self, grid: bool) -> Self {
        // The grid is the programs' mode.
        let view = if grid {
            View::Mode(Mode::Programs)
        } else {
            View::Generic
        };
        self.shell.picker.set_view(view);
        self
    }

    /// The same launcher, keeping what is typed in it, and the mode, at
    /// `path` once it is done with ([`Launcher::leave`]), for as long as the
    /// configuration says (ADR 122); or nowhere, without one.
    #[must_use]
    pub fn keeping(mut self, path: Option<&Path>) -> Self {
        self.typed = path.map(Path::to_owned);
        self
    }

    /// The same launcher with what was kept where it keeps what is typed
    /// taken up again, as of `now`, if it was kept recently enough: the
    /// mode, and what was typed, all of it chosen.
    #[must_use]
    pub fn taking_up(mut self, now: SystemTime) -> Self {
        let kept = self.typed.as_deref();
        let kept = kept.and_then(|path| kept::taken_up(path, now, self.forget));
        if let Some((view, typed)) = kept {
            self.shell.picker.take_up(view, &typed);
        }
        self
    }

    /// Keeps what is typed in it, and the mode, as of `now`, once it is
    /// done with, where it was told to keep them; or, with nothing typed,
    /// as when Escape closed it, or once Enter or a click on a row took
    /// what was found, forgets what was kept there (ADR 122).
    ///
    /// # Errors
    ///
    /// Returns why what was typed could not be kept, or forgotten.
    pub fn leave(&self, now: SystemTime) -> Result<(), Failure> {
        let picker = &self.shell.picker;
        // What Enter took was what was typed for, and is forgotten.
        let taken = self.shell.done == Some(Done::Taken);
        let left =
            self.typed
                .as_deref()
                .map_or(Ok(()), |path| match picker.kept().filter(|_| !taken) {
                    Some(kept) => kept::keep(path, kept, now),
                    None => kept::forget(path),
                });
        left.map_err(Failure::from)
    }

    /// Does whatever there is to do, without waiting, at the time `now`,
    /// counted from when the program started: takes in the keys the
    /// compositor reports, takes a key that is being held again if it is
    /// time to, and draws the launcher if it changed. Returns whether the
    /// launcher is done with: a program was picked, or it was dismissed.
    ///
    /// # Errors
    ///
    /// Returns an error once the compositor has gone or stopped making
    /// sense.
    pub fn turn(&mut self, now: Duration) -> Result<bool, Failure> {
        self.shell.now = now;
        // Whether reading with nothing to read counts as a failure depends
        // on how the library was built, so the outcome is not looked at
        // here. A real failure is kept by the connection and comes back
        // from everything after it, down to the flush that ends the turn.
        let _ = self.queue.prepare_read().map(ReadEventsGuard::read);
        let handled = self.queue.dispatch_pending(&mut self.shell);
        let handled = handled.map(drop).map_err(Failure::from);
        self.shell.take_paste();
        self.shell.repeat(now);
        self.shell.linger(now);
        // A row on its way to another look is drawn again as it goes, and
        // the cursor as it blinks.
        self.shell.stale |= self.shell.motion.due(now);
        self.shell.stale |= self.shell.blink.changed(now);
        self.shell.stale |= self.shell.behind(now);
        handled
            .and_then(|()| {
                let shown = self.shell.show(&self.queue.handle());
                shown.map_err(Failure::from)
            })
            .and_then(|()| self.connection.flush().map_err(Failure::from))
            .and_then(|()| {
                let sent = std::mem::replace(&mut self.shell.sent, Ok(()));
                sent.map_err(Failure::from)
            })
            .map(|()| self.shell.done.is_some())
    }

    /// Runs the launcher, asleep until there is something to do, until it
    /// is done with.
    ///
    /// # Errors
    ///
    /// As for [`Launcher::turn`].
    pub fn serve(&mut self) -> Result<(), Failure> {
        let started = Instant::now();
        loop {
            let now = started.elapsed();
            if self.turn(now)? {
                return Ok(());
            }
            // What is being pasted, as it arrives, wakes it too; with
            // nothing being pasted, the connection is waited on twice.
            let pasting = self.shell.pasting.as_ref().map(Pasting::source);
            let pasting = pasting.unwrap_or_else(|| self.connection.as_fd());
            let mut sources = [
                PollFd::new(&self.connection, PollFlags::IN),
                PollFd::new(&pasting, PollFlags::IN),
            ];
            let longest = self.deadline().map(|due| due.saturating_sub(now));
            let longest = longest.and_then(|longest| Timespec::try_from(longest).ok());
            // A wait that is interrupted is a wake-up like any other, and
            // anything worse shows in the turn that follows.
            let _ = poll(&mut sources, longest.as_ref());
        }
    }

    /// When there will next be something to do without anything having
    /// happened: when a key that is being held is due to be taken again,
    /// a row that is changing colour is due to be drawn again, or the
    /// cursor is due to blink.
    #[must_use]
    pub fn deadline(&self) -> Option<Duration> {
        let held = self.shell.held.map(|(_, due)| due);
        let drawn = self.shell.motion.deadline();
        let blinks = self.shell.blink.deadline(self.shell.now);
        // Its size as it glides, a frame at a time.
        let now = self.shell.now;
        let glides = self
            .shell
            .gliding(now)
            .then(|| now.saturating_add(Motion::FRAME));
        // The modes going, once the pointer has had its time to cross.
        let lingers = self.shell.leaving.map(|left| left.saturating_add(LINGERS));
        // The modes coming out, a frame at a time.
        let modes = self.shell.modes.as_ref();
        let blooms = modes.filter(|modes| modes.moving(now));
        let blooms = blooms.map(|_| now.saturating_add(Motion::FRAME));
        // And folding back, one let go at a time.
        let folds = modes.and_then(|modes| modes.next_to_go(now));
        held.into_iter()
            .chain(drawn)
            .chain(blinks)
            .chain(glides)
            .chain(lingers)
            .chain(blooms)
            .chain(folds)
            .min()
    }
}

/// Whether the modes are read from the left, and so come out from the left
/// and fold back from the right: in every language the desktop speaks so
/// far. Read from the right, they would come from the right (ADR 123).
const FROM_THE_LEFT: bool = true;

/// How long the launcher takes to glide from one size to the next.
const GLIDES: Duration = Duration::from_millis(200);

/// How long the modes stay after the pointer leaves the launcher and them,
/// so that it can cross the room between the two (ADR 123).
const LINGERS: Duration = Duration::from_millis(300);

/// Slides the lit row's ground, `lit`, to the row lit at `now` in what
/// `picker` shows under `theme`, from the row lit before, if the launcher
/// `moves`; and puts it there at once if none was.
fn slide(
    (picker, theme): (&mut Picker, &Theme),
    lit: &mut Option<Lit>,
    now: Duration,
    moves: bool,
) {
    let place = picker.lit_place(theme);
    let next = match (place, lit.take()) {
        (Some((across, down)), Some(mut lit)) => {
            lit.across.go(across, now, moves);
            lit.down.go(down, now, moves);
            Some(lit)
        }
        (Some((across, down)), None) => Some(Lit {
            across: slide_at(across),
            down: slide_at(down),
            drawn: (across, down),
        }),
        (None, _) => None,
    };
    let slid = next.map(|lit| lit.now(now));
    picker.slide_lit(slid.filter(|slid| Some(*slid) != place));
    *lit = next.map(|lit| Lit {
        drawn: lit.now(now),
        ..lit
    });
}

/// Turns the field's sign at `now` from the last mode's, `shown`, into the
/// one `picker` shows, and fades in what that mode shows, if the launcher
/// `moves` and the mode has changed, and on until it is the one shown
/// alone; `turn` is the mode it turns from and since when, while it turns.
fn turn_sign(
    picker: &mut Picker,
    (shown, turn): (&mut Option<View>, &mut Option<(View, Duration)>),
    now: Duration,
    moves: bool,
) {
    // The first picture is of the mode it opens in, with nothing to turn
    // from.
    let view = picker.view();
    if let Some(last) = shown.filter(|last| *last != view) {
        *turn = moves.then_some((last, now));
    }
    *shown = Some(view);
    let share = |began: Duration| {
        let gone = now.saturating_sub(began).as_secs_f32();
        (gone / TURNS.as_secs_f32()).min(1.0)
    };
    let turned = turn.map(|(from, began)| (from, share(began)));
    picker.turn_sign(turned.map(|(from, share)| (from, Easing::EaseInOut.at(share))));
    picker.fade_in(turned.map(|(_, share)| Easing::EaseOut.at(share)));
    *turn = turn.filter(|_| turned.is_some_and(|(_, share)| share < 1.0));
}

/// How long the field's sign takes to turn into another mode's.
const TURNS: Duration = Duration::from_millis(220);

/// How long the lit row's ground takes to slide to another row.
const SLIDES: Duration = Duration::from_millis(150);

/// The lit row's ground at `place` along one line, sliding as it does.
fn slide_at(place: i32) -> Glide {
    Glide::at(place).taking(SLIDES)
}

/// One side of the launcher, `length` long, gliding as it does.
fn glide_at(length: u32) -> Glide {
    Glide::at(length.cast_signed()).taking(GLIDES)
}

/// Whether the field's cursor blinks under `config`: as the launcher moves,
/// unless motion is to be reduced, or the theme has the launcher move
/// nothing, which is how a theme turns movement off.
fn blinks(config: &Config) -> bool {
    let moves = config.theme.style(Part::Launcher, States::NONE);
    moves.transition.duration > 0 && !config.general.appearance.reduce_motion
}

/// Runs a launcher offering `apps`, with their pictures from `icons`, in
/// the session whose Wayland socket is at `wayland` and whose own socket is
/// at `socket`, themed and set up from the configuration and what is kept
/// of it, `config`, reading sums as `numbers`; as a grid, if `grid`.
pub(crate) fn run(
    (wayland, socket, typed): (&Path, &Path, Option<&Path>),
    config: (&Path, Option<&Path>),
    (apps, icons, numbers): (Vec<App>, Icons, Numbers),
    grid: bool,
) -> Result<(), Failure> {
    let streams = omorfos_shell::connect(wayland);
    let streams = streams.and_then(|wayland| Ipc::connect(socket).map(|ipc| (wayland, ipc)));
    let launcher = streams
        .map_err(Failure::from)
        .and_then(|(wayland, commands)| {
            let launcher = Launcher::new(wayland, commands, config, apps, icons, numbers);
            launcher.map(|launcher| {
                // Opened onto every program, it is not what was typed that
                // was asked for, and it keeps nothing, and forgets nothing.
                let typed = typed.filter(|_| !grid);
                let launcher = launcher.in_grid(grid).keeping(typed);
                launcher.taking_up(SystemTime::now())
            })
        });
    launcher.and_then(|mut launcher| {
        launcher.serve()?;
        launcher.leave(SystemTime::now())
    })
}

/// What the launcher's surfaces are made with: the compositor, shared
/// memory, layer shell and viewporter.
type Globals<'a> = (
    (&'a wl_compositor::WlCompositor, &'a wl_shm::WlShm),
    (
        &'a zwlr_layer_shell_v1::ZwlrLayerShellV1,
        &'a wp_viewporter::WpViewporter,
    ),
);

/// What the Wayland connection's events act on.
struct Shell {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layers: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    keyboard: Option<wl_keyboard::WlKeyboard>,
    pointer: Option<wl_pointer::WlPointer>,
    clipboards: Option<wl_data_device_manager::WlDataDeviceManager>,
    /// What the clipboard is offered to it through, while it has the
    /// keyboard, as to any program that has it.
    clipboard: Option<wl_data_device::WlDataDevice>,
    /// What is on the clipboard, as last offered, with the forms it can be
    /// had in.
    copied: Option<wl_data_offer::WlDataOffer>,
    /// What is being pasted, as far as it has arrived.
    pasting: Option<Pasting>,
    /// What covers the rest of the screen, to dim it, and for the
    /// compositor to close the launcher at a press on it.
    backdrop: Option<Backdrop>,
    /// The launcher's box, once there is everything needed to make it.
    face: Option<Face>,
    /// The modes, each on a surface of its own over the box, while they
    /// are shown (ADR 123).
    modes: Option<Modes>,
    /// The screen the box is on, once the compositor has said, which the
    /// modes are put on too.
    output: Option<wl_output::WlOutput>,
    picker: Picker,
    icons: Icons,
    theme: Theme,
    text: Text,
    /// What it says, in the user's language.
    words: Words,
    /// The keyboard as it is, for telling what a key types.
    typing: Typing,
    /// What the time is, as whoever runs the launcher last said.
    now: Duration,
    /// How long a key is held before it is taken again, and how long
    /// between each time after that, if held keys repeat at all.
    repeating: Option<(Duration, Duration)>,
    /// The key that is being held, and when it is next taken again.
    held: Option<(u32, Duration)>,
    /// Where on the launcher the pointer is, while it is on it.
    over: Option<(i32, i32)>,
    /// Where in the row of modes the pointer is, while it is on one of
    /// them rather than on the box; and where in the row the glass it is on
    /// is.
    over_modes: Option<(i32, i32)>,
    on_glass: Option<(i32, i32)>,
    /// When the pointer left the box or the modes, while the modes stay
    /// for it to cross between them.
    leaving: Option<Duration>,
    /// Whether it has moved since the launcher last changed size under it.
    rest: Rest,
    /// How far it has been scrolled since it last went by a row, downwards.
    scrolled: f64,
    /// Where what was picked is asked for.
    commands: Ipc,
    /// Whether it could be asked for.
    sent: io::Result<()>,
    /// The rows that are on their way from one look to another.
    motion: Motion,
    /// The field's cursor blinking, from the last key or click.
    blink: Blink<Duration>,
    /// Whether the launcher moves: its size gliding from one to the next,
    /// as its cursor blinks.
    moves: bool,
    /// The lit row's ground, sliding to the row lit, while one is.
    lit: Option<Lit>,
    /// The mode last shown, none before the first picture, and the one the
    /// field's sign is turning from and since when, while it turns.
    shown: Option<View>,
    turn: Option<(View, Duration)>,
    /// Whether the launcher may look different from what is on the screen.
    stale: bool,
    /// Whether the launcher is done with, and if so how.
    done: Option<Done>,
}

/// How the launcher came to be done with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Done {
    /// It was closed, or lost what it needs: what was typed is kept, as
    /// ADR 122 has it.
    Closed,
    /// Enter, or a click on a row, took what it found, which is what was
    /// typed for: it is forgotten (ADR 122's addendum).
    Taken,
}

/// Which of the launcher's surfaces something is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Which {
    Backdrop,
    Box,
    /// A mode's glass, by its place in the row of modes.
    Mode(usize),
}

impl Modes {
    /// Takes every surface down at once.
    fn destroy(self) {
        self.each.into_iter().for_each(Glass::destroy);
    }

    /// Whether any mode is yet to come out, or still rising, at `now`,
    /// while they are not going.
    fn moving(&self, now: Duration) -> bool {
        let coming = self.blossom.filter(|_| self.going.is_none());
        coming.is_some_and(|blossom| blossom.moving(self.count, now))
    }

    /// Whether a mode that is out at `now` is not where it is to be, while
    /// they are not going.
    fn due(&self, now: Duration) -> bool {
        let coming = self.blossom.filter(|_| self.going.is_none());
        coming.is_some_and(|blossom| {
            let row = (blossom, self.at, self.count);
            let out = blossom.out(self.count, now);
            let mut each = self.each.iter().filter(|glass| out.contains(&glass.place));
            each.any(|glass| Some(spot(row, (glass.place, glass.mode.area()), now)) != glass.put)
        })
    }

    /// When the next of them is let go as they fold back, if they are going
    /// and one still stands.
    fn next_to_go(&self, now: Duration) -> Option<Duration> {
        self.going.and_then(|fold| fold.next(self.count, now))
    }

    /// Lets go of each that no longer stands at `now` as they fold back, for
    /// the compositor to fade it out. Says whether none stands.
    fn let_go(&mut self, now: Duration) -> bool {
        if let Some(fold) = self.going {
            let standing = fold.standing(self.count, now);
            let gone = self
                .each
                .extract_if(.., |glass| !standing.contains(&glass.place));
            gone.for_each(Glass::destroy);
        }
        self.each.is_empty()
    }

    /// Puts each mode that is out where it is to be at `now`, drawing
    /// with `paint` one drawn for the first time, or every one if `again`.
    fn place(
        &mut self,
        (now, again): (Duration, bool),
        paint: &mut dyn FnMut(&ModeGlass) -> Canvas,
        shm: &wl_shm::WlShm,
        handle: &QueueHandle<Shell>,
    ) -> io::Result<()> {
        // Nothing is out until they have begun to come.
        let Some(blossom) = self.blossom else {
            return Ok(());
        };
        let mut put = Ok(());
        let row = (blossom, self.at, self.count);
        let out = blossom.out(self.count, now);
        for glass in self
            .each
            .iter_mut()
            .filter(|glass| out.contains(&glass.place))
        {
            let (left, top) = spot(row, (glass.place, glass.mode.area()), now);
            let spot = Some((left, top));
            if glass.put != spot {
                glass
                    .layer
                    .set_margin(top.cast_signed(), 0, 0, left.cast_signed());
            }
            let (_, _, wide, tall) = glass.mode.area();
            if again || glass.put.is_none() {
                let canvas = paint(&glass.mode);
                let shown = glass.sheet.put(shm, &canvas, (wide, tall), handle);
                // Put up only once its picture is: one that could not be is
                // drawn again with the next, as the error goes on up.
                glass.put = shown.is_ok().then_some((left, top));
                put = put.and(shown);
            } else {
                // The same picture, where it has got to. One already in its
                // place while another is still on its way is committed as it
                // is, which costs the compositor next to nothing.
                glass.sheet.surface().commit();
                glass.put = spot;
            }
        }
        put
    }
}

/// Where the mode `place` in a row of modes, whose glass is `area` in it,
/// is to be put on the screen at `now`, its left and its top, once it is
/// out: of `count` modes coming out as `blossom` has them, the row standing
/// `at` once they are all out.
fn spot(
    (blossom, at, count): (Blossom, (u32, u32), usize),
    (place, area): (usize, Area),
    now: Duration,
) -> (u32, u32) {
    let down = blossom.at(place, count, now);
    let (left, top) = at;
    (left.saturating_add_signed(area.0), top.saturating_add(down))
}

/// The modes, each on a surface of its own over the launcher's box, and
/// how they come out and fold back (ADR 123).
struct Modes {
    /// Each that still stands, and how many there were.
    each: Vec<Glass>,
    count: usize,
    /// Where the row of them stands once they are all out: its left across
    /// the screen and its top down it.
    at: (u32, u32),
    /// How many pixels the screen has to a unit, as the box is drawn.
    scale: Scale,
    /// When they began to come out, once the compositor had said each may
    /// be drawn on; and when they began to fold back, once they are going.
    blossom: Option<Blossom>,
    going: Option<Fold>,
}

/// A mode's own surface, its glass.
struct Glass {
    /// Its place in the row of modes, from the left; the mode on it, and
    /// where it is in the row, and how large.
    place: usize,
    mode: ModeGlass,
    sheet: Sheet,
    layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    /// Where it was last put on the screen, once it has been drawn.
    put: Option<(u32, u32)>,
    /// Whether the compositor has said it may be drawn on.
    ready: bool,
}

impl Glass {
    /// Takes the surface down, for the compositor to fade it out.
    fn destroy(self) {
        self.layer.destroy();
        self.sheet.destroy();
    }
}

/// The surface behind the launcher's box, as large as the screen.
struct Backdrop {
    sheet: Sheet,
    /// How large the compositor has said it is, once it has.
    size: Option<(u32, u32)>,
    /// The size it was last drawn at.
    drawn: Option<(u32, u32)>,
}

impl Backdrop {
    /// Draws it in the theme's colour for it, if it has a size it has not
    /// been drawn at.
    fn draw(
        &mut self,
        shm: &wl_shm::WlShm,
        theme: &Theme,
        handle: &QueueHandle<Shell>,
    ) -> io::Result<()> {
        let Some((width, height)) = self.size.filter(|size| self.drawn != Some(*size)) else {
            return Ok(());
        };
        let shade = theme.style(Part::LauncherBackdrop, States::NONE).ground();
        // Nothing at all is the same at any size, so one pixel of it will
        // do. A colour is drawn at its full size: stretched from less, it
        // would fade towards the edges of the screen.
        let (wide, tall) = if shade.alpha == 0 {
            (1, 1)
        } else {
            (width, height)
        };
        let mut canvas = Canvas::new(wide, tall);
        canvas.fill((0, 0, wide, tall), shade);
        let put = self.sheet.put(shm, &canvas, (width, height), handle);
        put.map(|()| self.drawn = self.size)
    }
}

/// The launcher's surface.
/// The lit row's ground on its way to the row lit, in the list as a whole,
/// and where it was last drawn.
#[derive(Debug, Clone, Copy)]
struct Lit {
    across: Glide,
    down: Glide,
    drawn: (i32, i32),
}

impl Lit {
    /// Where it has got to at `now`.
    fn now(&self, now: Duration) -> (i32, i32) {
        (self.across.now(now), self.down.now(now))
    }
}

struct Face {
    sheet: Sheet,
    layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    /// How large it was last asked to be, and how far from the top of
    /// the screen.
    size: (u32, u32),
    top: u32,
    /// Whether the compositor has said the surface may be drawn on.
    ready: bool,
    /// How many pixels the screen has to a unit.
    scale: Scale,
    /// Its width and height on their way to the size it is to be, which
    /// it is drawn at as they go.
    glide: (Glide, Glide),
}

impl Shell {
    /// The same, its field reading copying, pasting and the rest from Ctrl
    /// if the keys are the `ordinary` way's, or else from Super (ADR 101),
    /// and the row of modes showing that key for each.
    fn reading_as(mut self, ordinary: bool) -> Self {
        self.typing.read_as(ordinary);
        self.picker.hold_for_modes(ordinary);
        self
    }

    fn new(theme: Theme, commands: Ipc, mut picker: Picker, icons: Icons) -> Self {
        let words = Words::of(&LAUNCHER);
        picker.speak(&words);
        Self {
            compositor: None,
            shm: None,
            layers: None,
            viewporter: None,
            scales: None,
            keyboard: None,
            pointer: None,
            clipboards: None,
            clipboard: None,
            copied: None,
            pasting: None,
            backdrop: None,
            face: None,
            modes: None,
            output: None,
            picker,
            icons,
            theme,
            text: Text::new(),
            words,
            typing: Typing::default(),
            now: Duration::ZERO,
            repeating: None,
            held: None,
            over: None,
            over_modes: None,
            on_glass: None,
            leaving: None,
            rest: Rest::Moved,
            scrolled: 0.0,
            commands,
            sent: Ok(()),
            motion: Motion::new(),
            blink: Blink::new(Duration::ZERO, true),
            moves: false,
            lit: None,
            shown: None,
            turn: None,
            // Worth trying to show from the very first turn.
            stale: true,
            done: None,
        }
    }

    /// The same, its cursor blinking and its size gliding, if it is to
    /// move.
    const fn blinking(mut self, blinks: bool) -> Self {
        self.blink = Blink::new(Duration::ZERO, !blinks);
        self.moves = blinks;
        self
    }

    /// Whether the launcher's size is still on its way at `now`.
    fn gliding(&self, now: Duration) -> bool {
        let face = self.face.iter();
        let sized = face
            .into_iter()
            .any(|face| face.glide.0.moving(now) || face.glide.1.moving(now));
        let lit = self.lit.iter();
        sized
            || self.turn.is_some()
            || lit
                .into_iter()
                .any(|lit| lit.across.moving(now) || lit.down.moving(now))
    }

    /// Whether the launcher was last drawn at another size than its size
    /// has got to at `now`: on its way, or just arrived.
    fn behind(&self, now: Duration) -> bool {
        let face = self.face.iter();
        face.into_iter().any(|face| {
            let (width, height) = (face.glide.0.now(now), face.glide.1.now(now));
            face.size != (width.unsigned_abs(), height.unsigned_abs())
        }) || self.lit.iter().any(|lit| lit.drawn != lit.now(now))
            || self.turn.is_some()
    }

    /// Acts on what a key or a click came to, showing the cursor at once,
    /// and blinking from there.
    fn take(&mut self, outcome: Outcome) {
        self.blink.restart(self.now);
        match outcome {
            Outcome::Stay => self.stale = true,
            Outcome::Close => self.done = Some(Done::Closed),
            Outcome::Start(request) => {
                self.sent = self.commands.send(&request);
                self.done = Some(Done::Taken);
            }
            Outcome::Ask(request) => {
                self.sent = self.commands.send(&request);
                self.stale = true;
            }
        }
    }

    /// Takes in where the pointer now is on the surface it is on.
    fn moved(&mut self, x: f64, y: f64) {
        let (x, y) = (whole(x), whole(y));
        self.over = Some((x, y));
        // Held down since it was pressed in the field, it chooses what it
        // goes over.
        let (theme, text) = (&self.theme, &mut self.text);
        self.stale |= self.picker.drag(x, y, theme, text);
        // A row that came under a pointer at rest, as the list grew, is
        // not chosen by it until it moves.
        let from = match self.rest {
            Rest::Moved => None,
            Rest::Unplaced => Some((x, y)),
            Rest::At(at) => Some(at),
        };
        let still = from.filter(|(across, down)| (x - across).abs() + (y - down).abs() < MOVED);
        self.rest = still.map_or(Rest::Moved, Rest::At);
        if still.is_none() {
            self.stale |= self.picker.point(x, y, &self.theme);
        }
        self.picker.pressed_over(x, y, &self.theme, &mut self.text);
    }

    /// Takes in the pointer leaving the box or the modes: the modes stay
    /// for a while, for it to cross to the other.
    fn left(&mut self) {
        self.over = None;
        self.over_modes = None;
        self.on_glass = None;
        let (theme, text) = (&self.theme, &mut self.text);
        self.stale |= self.picker.point_modes(None, theme, text);
        self.picker.pressed_over_modes(None, theme, text);
        self.leaving = Some(self.now);
    }

    /// Takes in the pointer moving to a point of a mode's glass, `glass`
    /// being where that is in the row of modes: it marks the mode it is
    /// over, and keeps them shown.
    fn moved_on_modes(&mut self, (x, y): (f64, f64), glass: (i32, i32)) {
        let at = (whole(x) + glass.0, whole(y) + glass.1);
        self.over_modes = Some(at);
        let (theme, text) = (&self.theme, &mut self.text);
        self.stale |= self.picker.point_modes(Some(at), theme, text);
        self.stale |= self.picker.hover(true);
        self.picker.pressed_over_modes(Some(at), theme, text);
    }

    /// Hides the modes at `now` if the pointer left the box and them long
    /// enough ago without coming back to either.
    fn linger(&mut self, now: Duration) {
        if self
            .leaving
            .is_some_and(|left| now >= left.saturating_add(LINGERS))
        {
            self.leaving = None;
            self.stale |= self.picker.hover(false);
        }
    }

    /// Where in the row of modes the glass that `surface` is is, if it is
    /// a mode's. The backdrop takes no pointer, so what the pointer is on
    /// that is not a mode's is the box.
    fn glass_of(&self, surface: &wl_surface::WlSurface) -> Option<(i32, i32)> {
        let each = self.modes.iter().flat_map(|modes| modes.each.iter());
        let mut glasses = each.filter(|glass| glass.sheet.surface() == surface);
        glasses
            .next()
            .map(|glass| (glass.mode.area().0, glass.mode.area().1))
    }

    /// Takes in the pointer moving to a point of the box or of a mode's
    /// glass, whichever it is on, in that one's own units.
    fn moved_on(&mut self, x: f64, y: f64) {
        match self.on_glass {
            Some(glass) => self.moved_on_modes((x, y), glass),
            None => self.moved(x, y),
        }
    }

    /// Takes in a scroll of the wheel or the touchpad, `by` so far downwards:
    /// the list scrolled a row for each notch, the chosen row kept as it is
    /// while it is in sight, and what is less than a notch kept for the
    /// next.
    fn scroll(&mut self, by: f64) {
        let scrolled = self.scrolled + by;
        let whole = (scrolled / NOTCH).trunc();
        let mut rows = whole.clamp(-MOST_SCROLLED, MOST_SCROLLED);
        // Beyond the most, nothing is kept: it went past the end anyway.
        self.scrolled = if whole.abs() > MOST_SCROLLED {
            0.0
        } else {
            scrolled % NOTCH
        };
        while rows >= 1.0 {
            self.stale |= self.picker.scroll(1);
            rows -= 1.0;
        }
        while rows <= -1.0 {
            self.stale |= self.picker.scroll(-1);
            rows += 1.0;
        }
    }

    /// Does what `key` does to the list, as a key held is taken `again`
    /// if it is one.
    fn take_key(&mut self, key: Key, again: bool) {
        let outcome = if again {
            self.picker.key_again(key)
        } else {
            self.picker.key(key)
        };
        self.take(outcome);
    }

    /// Asks for what is on the clipboard, as text, if it can be had so; it
    /// is typed once it has arrived. Pasting again before then pastes the
    /// later.
    fn paste(&mut self) {
        let copied = self.copied.as_ref();
        let forms = copied.and_then(|copied| copied.data::<Forms>());
        let forms = forms.map_or_default(Forms::taken);
        let text = pasting::TEXTS
            .into_iter()
            .find(|text| forms.iter().any(|form| form == text));
        // A pipe that cannot be made is nothing pasted.
        let piped = copied
            .zip(text)
            .and_then(|asked| io::pipe().ok().map(|pipe| (asked, pipe)));
        let asked = piped.map(|((copied, text), (from, to))| {
            copied.receive(text.to_owned(), to.as_fd());
            Pasting::new(from)
        });
        self.pasting = asked;
    }

    /// Types what was pasted once it has all arrived.
    fn take_paste(&mut self) {
        let typed = self.pasting.as_mut().and_then(Pasting::take);
        if let Some(typed) = typed {
            self.pasting = None;
            self.take_key(Key::Text(typed), false);
        }
    }

    /// Takes in the keyboard layout the compositor sent.
    fn learn_layout(&mut self, layout: OwnedFd, size: u32) {
        self.typing.learn_layout(layout, size);
        // A launcher that cannot be typed in, nor dismissed with a key, is
        // worse than none.
        let lost = (!self.typing.known()).then_some(Done::Closed);
        self.done = self.done.or(lost);
    }

    /// Takes in a key going down: it is taken once now, and again and
    /// again while it stays down, if it is a key that repeats.
    fn pressed(&mut self, code: u32) {
        self.press(code, false);
        let repeats = self.typing.repeats(code);
        let repeating = self.repeating.filter(|_| repeats);
        let held = repeating.map(|(delay, _)| (code, self.now.saturating_add(delay)));
        // A key that does not repeat, such as Shift, going down leaves the
        // one that is being held as it is.
        self.held = held.or(self.held);
    }

    /// Takes in a key coming up.
    fn released(&mut self, code: u32) {
        self.held = self.held.filter(|(held, _)| *held != code);
    }

    /// Takes the key that is being held again, as often as is due by
    /// `now`.
    fn repeat(&mut self, now: Duration) {
        let interval = self
            .repeating
            .map_or(Duration::MAX, |(_, interval)| interval);
        for _ in 0..MOST_REPEATS {
            let Some((code, due)) = self
                .held
                .filter(|(_, due)| *due <= now && self.done.is_none())
            else {
                return;
            };
            self.press(code, true);
            self.held = Some((code, due.saturating_add(interval)));
        }
        // Too far behind to catch up: carry on from now.
        self.held = self
            .held
            .map(|(code, _)| (code, now.saturating_add(interval)));
    }

    /// Takes a key that was pressed, by its number, or held and taken
    /// `again`.
    fn press(&mut self, code: u32, again: bool) {
        // Read as every field of the shell reads keys, Ctrl and A, or Super
        // and A, choosing all that is typed.
        let key = match self.typing.pressed(code) {
            Typed::Enter => Some(Key::Enter),
            Typed::Escape => Some(Key::Escape),
            Typed::Back(reach) => Some(Key::Edit(Edit::Remove {
                way: Way::Back,
                reach,
            })),
            Typed::Delete(reach) => Some(Key::Edit(Edit::Remove {
                way: Way::On,
                reach,
            })),
            Typed::Move {
                way,
                reach,
                choosing,
            } => Some(Key::Edit(Edit::Move {
                way,
                reach,
                choosing,
            })),
            Typed::Undo => Some(Key::Edit(Edit::Undo)),
            Typed::Redo => Some(Key::Edit(Edit::Redo)),
            Typed::Copy => Some(Key::Copy),
            Typed::Cut => Some(Key::Cut),
            Typed::Paste => {
                self.paste();
                None
            }
            Typed::All => Some(Key::All),
            Typed::Up => Some(Key::Up),
            Typed::Down => Some(Key::Down),
            Typed::Typed(typed) => Some(Key::Text(typed)),
            Typed::Mode(number) => Some(Key::Mode(number)),
            Typed::Next | Typed::Previous | Typed::Nothing => None,
        };
        // A key that types nothing, such as Shift, is no key to the launcher.
        if let Some(key) = key {
            self.take_key(key, again);
        }
    }

    /// Puts the launcher on the screen if it is not there, and draws it if
    /// it no longer shows what it should.
    fn show(&mut self, handle: &QueueHandle<Self>) -> io::Result<()> {
        // The modes coming out are put where they have got to, and nothing
        // else drawn again for them.
        let changed = std::mem::take(&mut self.stale);
        let due = self.modes.as_ref().is_some_and(|modes| modes.due(self.now));
        if !changed {
            self.fold_back(self.now);
            return match (due, self.shm.as_ref()) {
                (true, Some(shm)) => self.rise(&shm.clone(), handle),
                _ => Ok(()),
            };
        }
        let globals = self.compositor.as_ref().zip(self.shm.as_ref());
        let globals = globals.zip(self.layers.as_ref());
        let globals = globals.zip(self.viewporter.as_ref().zip(self.scales.as_ref()));
        // Until the compositor has offered everything, there is nothing to
        // draw with. Each offer makes this worth trying again.
        let Some((((compositor, shm), layers), (viewporter, scales))) = globals else {
            return Ok(());
        };
        // The backdrop first, so that the box is put over it.
        let backdrop = self.backdrop.take().unwrap_or_else(|| {
            let surface = compositor.create_surface(handle, ());
            let layer = layers.get_layer_surface(
                &surface,
                None,
                zwlr_layer_shell_v1::Layer::Overlay,
                "launcher-backdrop".to_owned(),
                handle,
                Which::Backdrop,
            );
            // Every edge of the screen, panels and all.
            layer.set_anchor(zwlr_layer_surface_v1::Anchor::all());
            layer.set_exclusive_zone(-1);
            // It takes no pointer: what is behind it is pointed at and
            // scrolled through it, and the compositor closes the launcher
            // at a press there.
            let nowhere = compositor.create_region(handle, ());
            surface.set_input_region(Some(&nowhere));
            nowhere.destroy();
            let viewport = viewporter.get_viewport(&surface, handle, ());
            surface.commit();
            Backdrop {
                sheet: Sheet::new(surface, viewport),
                size: None,
                drawn: None,
            }
        });
        let behind = self.backdrop.insert(backdrop);
        let screen = behind.size;
        let behind = behind.draw(shm, &self.theme, handle);
        // Until the backdrop is told how large the screen is, the box cannot
        // be told where to stand, nor how many rows it has room for.
        let Some((across, screen)) = screen else {
            return behind;
        };
        self.picker.fit(&self.theme, screen);
        let (width, height) = self.picker.size(&self.theme);
        let top = self.picker.top(&self.theme, screen);
        let made = (compositor, layers, (viewporter, scales));
        let face = self
            .face
            .take()
            .unwrap_or_else(|| make_face(made, (width, height), top, handle));
        let face = self.face.insert(face);
        if !face.ready {
            return behind;
        }
        // As many rows as match, and the screen it is on may have changed:
        // the size glides there, if the launcher moves, and is drawn as
        // large as it has got.
        let (now, moves) = (self.now, self.moves);
        face.glide.0.go(width.cast_signed(), now, moves);
        face.glide.1.go(height.cast_signed(), now, moves);
        let size = (face.glide.0.now(now), face.glide.1.now(now));
        let size = (size.0.unsigned_abs(), size.1.unsigned_abs());
        self.picker
            .draw_at((size != (width, height)).then_some(size));
        slide((&mut self.picker, &self.theme), &mut self.lit, now, moves);
        let turning = (&mut self.shown, &mut self.turn);
        turn_sign(&mut self.picker, turning, now, moves);
        if (face.size, face.top) != (size, top) {
            // The pointer on it rests where it is: the same point of the
            // screen, on the launcher as it is now, which is in the middle
            // across and its top `top` down.
            let across = (face.size.0.cast_signed() - size.0.cast_signed()) / 2;
            let down = face.top.cast_signed() - top.cast_signed();
            let rest = self.over.map(|(x, y)| Rest::At((x + across, y + down)));
            self.rest = rest.unwrap_or(Rest::Unplaced);
            face.layer.set_size(size.0, size.1);
            face.layer.set_margin(top.cast_signed(), 0, 0, 0);
            (face.size, face.top) = (size, top);
        }
        let (text, icons) = ((&mut self.text, &self.words), &mut self.icons);
        self.motion.begin(self.now);
        let look = (&self.theme, face.scale, self.blink.draw(self.now));
        let canvas = self.picker.paint(text, look, icons, &mut self.motion);
        self.motion.end();
        // As large as it has got, in units of layout.
        let drawn = behind.and(face.sheet.put(shm, &canvas, face.size, handle));
        let (top, scale) = (face.top, face.scale);
        // Proxies, cheap to copy, so that the launcher is free to change.
        let made = (
            (compositor.clone(), shm.clone()),
            (layers.clone(), viewporter.clone()),
        );
        let globals = ((&made.0.0, &made.0.1), (&made.1.0, &made.1.1));
        drawn.and(self.show_modes(globals, (top, across, scale), handle))
    }

    /// Puts the modes that are out where they have risen to by now, drawing
    /// any that has only now come out, with what is shared with the
    /// compositor through `shm`.
    fn rise(&mut self, shm: &wl_shm::WlShm, handle: &QueueHandle<Self>) -> io::Result<()> {
        self.place_modes((self.now, false), shm, handle)
    }

    /// Puts the modes that are out where they are to be at `now`, drawing
    /// any that has only now come out, or every one if `again`.
    fn place_modes(
        &mut self,
        (now, again): (Duration, bool),
        shm: &wl_shm::WlShm,
        handle: &QueueHandle<Self>,
    ) -> io::Result<()> {
        let (picker, theme) = (&self.picker, &self.theme);
        let (text, icons) = (&mut self.text, &mut self.icons);
        let placed = self.modes.iter_mut().map(|modes| {
            let look = (theme, modes.scale);
            let mut paint = |mode: &ModeGlass| picker.paint_mode(mode, text, look, icons);
            modes.place((now, again), &mut paint, shm, handle)
        });
        placed.fold(Ok(()), io::Result::and)
    }

    /// Begins folding the modes back, if they are up and not going yet:
    /// each is let go in turn, and takes no pointer meanwhile, so that a
    /// press where it was falls on what is behind it, as one beside the
    /// launcher does.
    fn begin_folding(
        &mut self,
        compositor: &wl_compositor::WlCompositor,
        handle: &QueueHandle<Self>,
    ) {
        let now = self.now;
        let Some(modes) = self.modes.as_mut().filter(|modes| modes.going.is_none()) else {
            return;
        };
        let nowhere = compositor.create_region(handle, ());
        for glass in &modes.each {
            glass.sheet.surface().set_input_region(Some(&nowhere));
            glass.sheet.surface().commit();
        }
        nowhere.destroy();
        // None is moved again. Before any came out, they all go at once;
        // one not out yet is let go unseen in its turn.
        let still = Blossom::new(now, false, FROM_THE_LEFT);
        modes.going = Some(modes.blossom.unwrap_or(still).fold(now));
        self.on_glass = None;
    }

    /// Lets go of each mode that no longer stands at `now` as they fold
    /// back, and of them all once none does.
    fn fold_back(&mut self, now: Duration) {
        let gone = self.modes.as_mut().is_some_and(|modes| modes.let_go(now));
        if gone {
            self.modes = None;
        }
    }

    /// Puts the modes up over the box, whose top is `top` down a screen
    /// `across` wide and which is drawn at `scale`, on the screen the box
    /// is on, while they are shown, each on a surface of its own, coming
    /// out once the compositor has said each may be drawn on; and takes
    /// them down when they are not (ADR 123).
    fn show_modes(
        &mut self,
        ((compositor, shm), (layers, viewporter)): Globals<'_>,
        (top, across, scale): (u32, u32, Scale),
        handle: &QueueHandle<Self>,
    ) -> io::Result<()> {
        let wanted = self.picker.modes_size(&self.theme, &mut self.text);
        // Until the compositor has said which screen the box is on, they
        // wait, so as not to be put on another.
        let (Some((wide, tall)), Some(output)) = (wanted, self.output.as_ref()) else {
            self.begin_folding(compositor, handle);
            self.fold_back(self.now);
            return Ok(());
        };
        // Shown again while they fold back, those still standing go at once,
        // and they come out anew.
        let folding = self
            .modes
            .as_ref()
            .is_some_and(|modes| modes.going.is_some());
        if folding {
            self.modes.take().into_iter().for_each(Modes::destroy);
        }
        // Over the box, with the room the theme keeps under them, in the
        // middle across.
        let room = self
            .theme
            .style(Part::LauncherModes, States::NONE)
            .margin
            .bottom;
        let at = (
            across.saturating_sub(wide) / 2,
            top.saturating_sub(tall.saturating_add(room)),
        );
        if self.modes.is_none() {
            let glasses = self.picker.mode_glasses(&self.theme, &mut self.text);
            let count = glasses.len();
            let made = glasses.into_iter().enumerate().map(|(place, mode)| {
                let area = mode.area();
                let surface = compositor.create_surface(handle, ());
                let layer = layers.get_layer_surface(
                    &surface,
                    Some(output),
                    zwlr_layer_shell_v1::Layer::Overlay,
                    "launcher-modes".to_owned(),
                    handle,
                    Which::Mode(place),
                );
                // Put from the very top left of the screen, panels and all,
                // as the box is, and never given the keyboard, which the box
                // keeps.
                let corner =
                    zwlr_layer_surface_v1::Anchor::Top | zwlr_layer_surface_v1::Anchor::Left;
                layer.set_anchor(corner);
                layer.set_exclusive_zone(-1);
                let none = zwlr_layer_surface_v1::KeyboardInteractivity::None;
                layer.set_keyboard_interactivity(none);
                layer.set_size(area.2, area.3);
                let viewport = viewporter.get_viewport(&surface, handle, ());
                surface.commit();
                Glass {
                    place,
                    mode,
                    sheet: Sheet::new(surface, viewport),
                    layer,
                    put: None,
                    ready: false,
                }
            });
            self.modes = Some(Modes {
                each: made.collect(),
                count,
                at,
                scale,
                blossom: None,
                going: None,
            });
        }
        let (now, moves) = (self.now, self.moves);
        // Once each may be drawn on, they begin to come out, together.
        self.modes.iter_mut().for_each(|modes| {
            (modes.at, modes.scale) = (at, scale);
            let ready = modes.each.iter().all(|glass| glass.ready);
            let began = modes
                .blossom
                .or_else(|| ready.then(|| Blossom::new(now, moves, FROM_THE_LEFT)));
            modes.blossom = began;
        });
        self.place_modes((now, true), shm, handle)
    }
}

/// Makes the launcher's box, `size` large and `top` down the screen: on the
/// screen the compositor chooses, which is the one the pointer is on, above
/// everything, with the keyboard to itself.
fn make_face(
    (compositor, layers, (viewporter, scales)): (
        &wl_compositor::WlCompositor,
        &zwlr_layer_shell_v1::ZwlrLayerShellV1,
        (
            &wp_viewporter::WpViewporter,
            &wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        ),
    ),
    (width, height): (u32, u32),
    top: u32,
    handle: &QueueHandle<Shell>,
) -> Face {
    let surface = compositor.create_surface(handle, ());
    // On the screen the compositor chooses, which is the one the
    // pointer is on, above everything, with the keyboard to itself.
    let layer = layers.get_layer_surface(
        &surface,
        None,
        zwlr_layer_shell_v1::Layer::Overlay,
        "launcher".to_owned(),
        handle,
        Which::Box,
    );
    // Its top stays where it is put, and it grows and shrinks
    // downwards, so that what is typed does not move; it is put
    // from the very top of the screen, panels and all, as the
    // backdrop covers it.
    layer.set_anchor(zwlr_layer_surface_v1::Anchor::Top);
    layer.set_exclusive_zone(-1);
    layer.set_margin(top.cast_signed(), 0, 0, 0);
    layer.set_size(width, height);
    let exclusive = zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive;
    layer.set_keyboard_interactivity(exclusive);
    let viewport = viewporter.get_viewport(&surface, handle, ());
    scales.get_fractional_scale(&surface, handle, ());
    // The compositor answers this by saying it may be drawn on.
    surface.commit();
    Face {
        sheet: Sheet::new(surface, viewport),
        layer,
        size: (width, height),
        top,
        ready: false,
        scale: Scale::ONE,
        glide: (glide_at(width), glide_at(height)),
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
        // A registry also says when something goes, which is of no
        // interest to a program this short-lived.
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
                "wl_data_device_manager" => {
                    shell.clipboards = Some(registry.bind(name, version.min(3), handle, ()));
                }
                // So that the compositor says which screen the box is on,
                // for the modes to be put on it too.
                "wl_output" => {
                    let _: wl_output::WlOutput = registry.bind(name, version.min(2), handle, ());
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, Which> for Shell {
    fn event(
        shell: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        which: &Which,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            layer.ack_configure(serial);
            let backdrop = shell.backdrop.iter_mut();
            let backdrop = backdrop.filter(|_| *which == Which::Backdrop);
            backdrop.for_each(|backdrop| backdrop.size = Some((width, height)));
            let face = shell.face.iter_mut().filter(|_| *which == Which::Box);
            face.for_each(|face| face.ready = true);
            let each = shell
                .modes
                .iter_mut()
                .flat_map(|modes| modes.each.iter_mut());
            let mode = each.filter(|glass| *which == Which::Mode(glass.place));
            mode.for_each(|glass| glass.ready = true);
            shell.stale = true;
            return;
        }
        // The only other thing each says is that the compositor closed it:
        // the box or the backdrop closes the launcher; the modes are made
        // again as they are shown.
        if matches!(which, Which::Mode(_)) {
            shell.modes.take().into_iter().for_each(Modes::destroy);
            shell.stale = true;
            return;
        }
        // Closed as Enter was read, what Enter took still counts.
        shell.done.get_or_insert(Done::Closed);
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The scale comes in parts of 120 to one. Told the one it already
        // has, the launcher has nothing to do over.
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let scale = Scale::from_numerator(scale)
            && shell.face.iter().any(|face| face.scale != scale)
        {
            shell.face.iter_mut().for_each(|face| face.scale = scale);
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
            let typing = capabilities.contains(wl_seat::Capability::Keyboard);
            let keyboard = shell.keyboard.take();
            shell.keyboard = keyboard.or_else(|| typing.then(|| seat.get_keyboard(handle, ())));
            let pointing = capabilities.contains(wl_seat::Capability::Pointer);
            let pointer = shell.pointer.take();
            shell.pointer = pointer.or_else(|| pointing.then(|| seat.get_pointer(handle, ())));
            // Announced with the seat, as every global is at the start.
            let clipboards = shell.clipboards.as_ref();
            let clipboard = shell.clipboard.take();
            shell.clipboard = clipboard.or_else(|| {
                clipboards.map(|clipboards| clipboards.get_data_device(seat, handle, ()))
            });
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
            wl_keyboard::Event::Keymap { fd, size, .. } => shell.learn_layout(fd, size),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                let held = (mods_depressed, mods_latched, mods_locked, group);
                shell.typing.modifiers(held);
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => shell.pressed(key),
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Released),
                ..
            } => shell.released(key),
            wl_keyboard::Event::RepeatInfo { rate, delay } => {
                // So many times a second, after so many milliseconds. No
                // times a second is not at all.
                let delay = Duration::from_millis(u64::from(delay.unsigned_abs()));
                let rate = u32::try_from(rate).ok().filter(|rate| *rate > 0);
                shell.repeating = rate.map(|rate| (delay, Duration::from_secs(1) / rate));
            }
            // The keyboard went elsewhere: something else wants the user.
            wl_keyboard::Event::Leave { .. } => {
                shell.done.get_or_insert(Done::Closed);
            }
            _ => {}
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
        // A press is told only while the pointer is on it, and so has been
        // told where it is; the backdrop takes no pointer, so it is on the
        // box or on the modes.
        let (x, y) = shell.over.unwrap_or((-1, -1));
        let modes = shell.on_glass.is_some();
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                // Back on either, the modes stay.
                shell.leaving = None;
                shell.on_glass = shell.glass_of(&surface);
                shell.over_modes = None;
                shell.moved_on(surface_x, surface_y);
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                shell.moved_on(surface_x, surface_y);
                // Moving shows the modes, as a pointer only resting where
                // the launcher opened does not (ADR 123).
                shell.stale |= shell.picker.hover(true);
            }
            wl_pointer::Event::Leave { .. } => shell.left(),
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } if !modes => shell.scroll(value),
            wl_pointer::Event::Button {
                button: LEFT_BUTTON,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                let (theme, text) = (&shell.theme, &mut shell.text);
                if modes {
                    let (x, y) = shell.over_modes.unwrap_or((-1, -1));
                    shell.picker.click_modes(x, y, theme, text);
                    shell.stale = true;
                } else {
                    let outcome = shell.picker.click(x, y, theme, text);
                    shell.take(outcome);
                }
            }
            wl_pointer::Event::Button {
                button: LEFT_BUTTON,
                state: WEnum::Value(wl_pointer::ButtonState::Released),
                ..
            } => {
                let (theme, text) = (&shell.theme, &mut shell.text);
                if modes {
                    shell.picker.let_go_modes(shell.over_modes, theme, text);
                    shell.stale = true;
                } else {
                    let outcome = shell.picker.let_go(x, y, theme, text);
                    shell.take(outcome);
                }
            }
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

/// The forms what is on the clipboard can be had in, as they are offered.
#[derive(Debug, Default)]
struct Forms(std::sync::Mutex<Vec<String>>);

impl Forms {
    /// The forms offered so far.
    fn taken(&self) -> Vec<String> {
        self.0.lock().map_or_default(|forms| forms.clone())
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Of what is dragged over it, nothing is taken.
        if let wl_data_device::Event::Selection { id } = event {
            shell.copied = id;
        }
    }

    wayland_client::event_created_child!(Shell, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, Forms::default()),
    ]);
}

impl Dispatch<wl_data_offer::WlDataOffer, Forms> for Shell {
    fn event(
        _: &mut Self,
        _: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        forms: &Forms,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_data_offer::Event::Offer { mime_type } = event {
            // Only this thread ever holds it.
            let _ = forms.0.lock().map(|mut forms| forms.push(mime_type));
        }
    }
}

delegate_noop!(Shell: wl_compositor::WlCompositor);
delegate_noop!(Shell: wl_region::WlRegion);
delegate_noop!(Shell: wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(Shell: ignore wl_shm::WlShm);
delegate_noop!(Shell: wl_shm_pool::WlShmPool);
delegate_noop!(Shell: ignore wl_output::WlOutput);

impl Dispatch<wl_surface::WlSurface, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_surface::WlSurface,
        event: wl_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The screen the launcher is on, which the modes are put on too.
        // The box is on one screen all its life, and the modes come only
        // once it is told which, so the first to be told says where both
        // are; what a surface says after, or of a screen it leaves, which
        // is only ever as it goes, is of no interest to it.
        if let wl_surface::Event::Enter { output } = event
            && shell.output.is_none()
        {
            shell.output = Some(output);
            shell.stale = true;
        }
    }
}
delegate_noop!(Shell: zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(Shell: wp_viewporter::WpViewporter);
delegate_noop!(Shell: wp_viewport::WpViewport);
delegate_noop!(Shell: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
