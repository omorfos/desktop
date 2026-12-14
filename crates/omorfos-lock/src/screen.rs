//! The lock screen as a Wayland client: the session locked, a surface on
//! every screen with the time, and once a key or a button is pressed who
//! is to unlock it, a field for the password and what each way of
//! unlocking says; and the session unlocked once one says yes.

use std::error::Error;
use std::ffi::OsString;
use std::io;
use std::mem;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::sync::mpsc::{self, Receiver, Sender};
use std::time::{Duration, Instant, SystemTime};

use omorfos_config::{
    Alarm, Color, Fit, Font, Part, SleepWatch, State, States, Store, Style, Theme, Transition,
};
use omorfos_i18n::{LOCK, Words};
use omorfos_shell::pasting::{Forms, Pasting};
use omorfos_shell::said::Said;
use omorfos_shell::shake::{FRAME, SHAKING, shaken};
use omorfos_shell::sheet::Sheet;
use omorfos_shell::typing::{Key, Repeat, Typing};
use omorfos_ui::{Blink, Canvas, Image, Pressing, Scale, Text, sign};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::pipe::{PipeFlags, pipe_with};
use wayland_client::backend::ReadEventsGuard;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer,
    wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1, ext_session_lock_surface_v1, ext_session_lock_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};

use crate::User;
use crate::power::{Act, Button, Power, Told};
use crate::ways::{Asking, Begun, Came, Way, Ways};

/// Why the lock screen could not go on.
pub type Failure = Box<dyn Error + Send + Sync>;

/// The longest secret taken in, in characters.
const LONGEST: usize = 1024;

/// How large the time is drawn, in points.
const CLOCK: u32 = 64;

/// How wide the field is, and how tall it and each line of the lock
/// screen are at least, in units of layout: as tall as their text needs,
/// where that is taller.
const FIELD: (u32, u32) = (320, 36);
const LINE: u32 = 28;

/// How tall a line of what the lock screen says is, and its field, in
/// units of layout, in a theme: as tall as their text needs, and no less
/// than built in, so that text set larger is drawn whole.
#[derive(Clone, Copy)]
struct Rows {
    /// A line of what is said, as under the field and above the buttons.
    line: u32,
    /// The field, with its padding and border, in whichever state it is
    /// tallest in.
    field: u32,
}

impl Rows {
    fn of(theme: &Theme) -> Self {
        let said = theme.font(Part::LockDialog, States::NONE).line();
        // The field is laid out once, and drawn with the keyboard on it or
        // not: as tall as it is in whichever state the theme makes it
        // tallest in, so that none of them cuts what is typed.
        let typed = |states| theme.font(Part::LockInput, states).line();
        let field = theme.tallest(Part::LockInput, typed);
        Self {
            line: said.max(LINE),
            field: field.max(FIELD.1),
        }
    }
}

/// How large the face is, in units of layout, and in pixels as it is read:
/// enough for a screen of three pixels to a unit.
const FACE: u32 = 96;
const FACE_READ: u32 = FACE * 3;

/// How large the name is drawn, in points, and the initials in a face of
/// none's own.
const NAME: u32 = 20;
const INITIALS: u32 = 32;

/// The room kept clear at each side of the screen, in units of layout:
/// "far", as the design has it.
const MARGIN: u32 = 24;

/// The room between two power buttons, and below them, in units of
/// layout; they are as large as the theme makes a question's button.
const GAP: u32 = 12;
const BOTTOM: u32 = 24;

/// How far below its place what comes into view starts, in units of
/// layout.
const RISE: f32 = 16.0;

/// How long the lock screen waits for a key before it shows only the time
/// again, emptying the field.
const REST: Duration = Duration::from_secs(30);

/// The pointer's first button, the left of a mouse for the right hand:
/// the only one that presses anything.
const FIRST_BUTTON: u32 = 0x110;

/// How tall what the eye says it does is drawn at least, in units of
/// layout: as tall as its text needs with room round it, where that is
/// taller.
const TIP: u32 = 24;

/// The lock screen: a connection to the compositor as a Wayland client,
/// and the helpers asking PAM.
pub struct Lock {
    connection: Connection,
    queue: EventQueue<Shell>,
    shell: Shell,
    /// What the helpers and `omorfos-session` said, and what wakes the
    /// lock screen when they do.
    heard: Receiver<(Way, Said)>,
    told: Receiver<Told>,
    senders: Senders,
    woken: OwnedFd,
}

/// What the helpers and `omorfos-session` say through, and wake the lock
/// screen by.
struct Senders {
    heard: Sender<(Way, Said)>,
    told: Sender<Told>,
    waker: Waker,
}

/// What wakes the lock screen from another thread.
#[derive(Clone)]
struct Waker(Arc<OwnedFd>);

impl Waker {
    fn wake(&self) {
        // A wake-up already waiting is as good.
        let _ = rustix::io::write(&*self.0, &[1]);
    }
}

impl Lock {
    /// A lock screen on the Wayland connection `wayland`, looking as the
    /// configuration in `config` has it, or for a file there that does not
    /// load, the copy of it the compositor kept in `kept`, for the user
    /// called `user`, asking each of `ways` by a helper that is `helper`.
    /// Their face is the first of theirs that reads as a picture; with
    /// none, there is none. With `power`, `omorfos-session` and the words
    /// it is always asked with first, it offers to sleep, restart, shut
    /// down and log out.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be used.
    pub fn new(
        wayland: UnixStream,
        (config, kept): (&Path, Option<&Path>),
        (helper, user): (PathBuf, User),
        ways: &[Way],
        power: Option<(PathBuf, Vec<OsString>)>,
    ) -> Result<Self, Failure> {
        let room = (FACE_READ, FACE_READ);
        let face = user.faces.iter().find_map(|path| {
            let read = omorfos_wallpaper::picture::read(path, Fit::Fill, room);
            read.ok().map(|face| face.circled())
        });
        let connection = Connection::from_socket(wayland).map_err(Failure::from);
        let piped = pipe_with(PipeFlags::CLOEXEC | PipeFlags::NONBLOCK).map_err(Failure::from);
        connection.and_then(|connection| {
            piped.map(|(woken, waking)| {
                let queue = connection.new_event_queue();
                connection.display().get_registry(&queue.handle(), ());
                let (sender, heard) = mpsc::channel();
                let (teller, told) = mpsc::channel();
                let mut shell = Shell::new(
                    Store::open(config).starting_from(kept),
                    (user.called, face),
                    Ways::new(ways, helper, user.name, Words::of(&LOCK)),
                );
                shell.power = power.map(|program| Power::new(program, Words::of(&LOCK)));
                Self {
                    connection,
                    queue,
                    shell,
                    heard,
                    told,
                    senders: Senders {
                        heard: sender,
                        told: teller,
                        waker: Waker(Arc::new(waking)),
                    },
                    woken,
                }
            })
        })
    }

    /// Has it read the time by `reads`, which says how the time reads and
    /// how long until it reads differently, in place of the clock where the
    /// user is: a test's clock, held as it is to be.
    #[must_use]
    pub fn reading_the_time_by(mut self, reads: fn() -> (String, Duration)) -> Self {
        self.shell.reads = reads;
        self
    }

    /// Has it take how long the machine has slept since it started from
    /// `asleep`, in milliseconds, in place of the clocks: a test's, as no
    /// test can put the machine to sleep.
    #[must_use]
    pub fn time_asleep_by(mut self, asleep: Arc<AtomicU64>) -> Self {
        self.shell.sleep.set_clock(asleep);
        self
    }

    /// Stops every helper, replaces the channel they speak on so nothing
    /// from before a sleep can arrive after it, and schedules every
    /// available way to be asked again at `now` (#350).
    fn reset_ways(&mut self, now: Instant) {
        self.shell.ways.restart(now);
        let (sender, heard) = mpsc::channel();
        self.heard = heard;
        self.senders.heard = sender;
        self.shell.stale = true;
    }

    /// Does whatever there is to do, without waiting: hears the compositor
    /// and the helpers, locks the session once it can, puts a surface on
    /// every screen, starts the helpers that are due, and draws. Returns
    /// whether the session has been unlocked, which is when the lock screen
    /// is done.
    ///
    /// # Errors
    ///
    /// Returns an error once the compositor has gone, or would not have the
    /// session locked by this program.
    pub fn turn(&mut self, now: Instant) -> Result<bool, Failure> {
        // Whether reading with nothing to read counts as a failure depends
        // on how the library was built; a real failure comes back from the
        // flush that ends the turn.
        let _ = self.queue.prepare_read().map(ReadEventsGuard::read);
        self.shell.now = now;
        // Whether the machine slept is known before anything read is taken
        // in: what was typed before it is forgotten before Enter, waiting
        // behind it, can hand it to the password's helper.
        self.shell.dozed = self.shell.slept();
        let dispatched = self.queue.dispatch_pending(&mut self.shell);
        // Re-check after dispatching: if the machine slept after the check
        // above or while a helper was already checking, stop every helper
        // and drop its channel before `after()` can take in a pre-sleep
        // answer (#350).
        if self.shell.dozed || self.shell.slept() {
            self.reset_ways(now);
        }
        dispatched
            .map_err(Failure::from)
            .and_then(|_| self.after(now))
    }

    /// The rest of a turn, once the compositor has been heard.
    fn after(&mut self, now: Instant) -> Result<bool, Failure> {
        let mut drained = [0; 64];
        while rustix::io::read(&self.woken, &mut drained).is_ok_and(|read| read > 0) {}
        let heard: Vec<(Way, Said)> = self.heard.try_iter().collect();
        for said in heard {
            // A finger that did not match is shown, if only the time was, as
            // is any other way's error, and what PAM says of a password a
            // try was made with; a password helper failing before a try
            // does not wake a resting lock screen or reset the idle rest
            // timer (#351).
            let tried = || {
                let mut asking = self.shell.ways.asking.iter();
                asking.any(|asking| asking.way == Way::Password && asking.begun == Begun::Answered)
            };
            let shown = match said {
                (Way::Password, Said::Error(_)) => tried(),
                (_, Said::Error(_)) => true,
                _ => false,
            };
            if shown {
                self.shell.wake();
            }
            match self.shell.ways.heard(said, now) {
                Came::Right => self.shell.held = Held::Unlocking,
                Came::Wrong => self.shell.shake(),
                Came::Going => {}
            }
            self.shell.stale = true;
        }
        if let Some(power) = self.shell.power.as_mut() {
            let mut failed = false;
            for told in self.told.try_iter() {
                failed |= matches!(told, Told::Done(_, Err(_)));
                power.told(told);
                self.shell.stale = true;
            }
            // Why something could not be done is shown, if only the time
            // was: as it is since Sleep was pressed.
            if failed {
                self.shell.wake();
            }
        }
        let refused = (self.shell.held == Held::Refused).then_some(());
        let lockable = refused.map_or(Ok(()), |()| {
            Err(Failure::from(
                "the session is being locked by another program",
            ))
        });
        let handle = self.queue.handle();
        let gone_on = lockable.and_then(|()| {
            let gone_on = self.shell.go_on(now, &handle, &self.senders);
            gone_on.map_err(Failure::from)
        });
        gone_on.and_then(|done| {
            self.connection
                .flush()
                .map(|()| done)
                .map_err(Failure::from)
        })
    }

    /// When there will next be something to do without anything having
    /// happened: the time changing, a helper due to be asked again, the
    /// lock screen due to show only the time again, a key held due to be
    /// done again, or the cursor due to blink.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        let clock = self.shell.clock.as_ref().map(|(_, changes)| *changes);
        let rest = match self.shell.view {
            View::Awake { until } => until,
            View::Resting => None,
        };
        let repeat = self.shell.repeat.deadline();
        let blinks = self.shell.blink.deadline(self.shell.now);
        clock
            .into_iter()
            .chain(self.shell.again)
            .chain(rest)
            .chain(repeat)
            .chain(blinks)
            .min()
    }

    /// Runs the lock screen, asleep until there is something to do, until
    /// the session is unlocked, or it cannot go on, which it says why.
    ///
    /// # Errors
    ///
    /// Returns why it could not go on.
    pub fn serve(&mut self) -> Result<(), Failure> {
        loop {
            match self.turn(Instant::now()) {
                Ok(false) => {}
                ended => return ended.map(drop),
            }
            let longest = self
                .deadline()
                .map(|due| due.saturating_duration_since(Instant::now()));
            let longest = longest.and_then(|longest| Timespec::try_from(longest).ok());
            let readable = PollFlags::IN;
            // Without an alarm, what wakes it from another thread stands in.
            let alarm = self.shell.alarm.as_ref();
            let alarm = alarm.map_or(self.woken.as_fd(), AsFd::as_fd);
            // What is being pasted, as it arrives, wakes it too; with
            // nothing being pasted, the connection is waited on twice.
            let pasting = self.shell.pasting.as_ref().map(Pasting::source);
            let pasting = pasting.unwrap_or_else(|| self.connection.as_fd());
            let mut sources = [
                PollFd::new(&self.connection, readable),
                PollFd::new(&self.woken, readable),
                PollFd::new(&alarm, readable),
                PollFd::new(&pasting, readable),
            ];
            // A wait that is interrupted is a wake-up like any other.
            let _ = poll(&mut sources, longest.as_ref());
        }
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        // No helper outlives the lock screen.
        self.shell.ways.stop();
    }
}

/// What the Wayland connection's events act on.
struct Shell {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    manager: Option<ext_session_lock_manager_v1::ExtSessionLockManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    clipboards: Option<wl_data_device_manager::WlDataDeviceManager>,
    /// What the clipboard is offered to it through, while it has the
    /// keyboard.
    clipboard: Option<wl_data_device::WlDataDevice>,
    /// What is on the clipboard, as last offered, with the forms it can be
    /// had in.
    copied: Option<wl_data_offer::WlDataOffer>,
    /// What is being pasted, as far as it has arrived.
    pasting: Option<Pasting>,
    /// The session lock, once asked for, and how far it has got.
    lock: Option<ext_session_lock_v1::ExtSessionLockV1>,
    held: Held,
    screens: Vec<Screen>,
    store: Store,
    text: Text,
    typing: Typing,
    /// What says Caps Lock is on, in the user's language.
    caps: String,
    typed: String,
    /// The screen on which what is typed is shown as it is, the eye at
    /// the end of its field open, and not as a dot for each character:
    /// the one screen the eye was pressed on, as another may be a
    /// projector's, only while the user has it so, and never past a try,
    /// Escape, being left alone or the machine sleeping.
    open: Option<u32>,
    /// What the eye says it does: show what is typed, and hide it.
    eye: (String, String),
    /// Whether all that is typed is chosen, as Ctrl and A choose it, to be
    /// typed over or taken out at once.
    marked: bool,
    /// The key held down, done again as keys repeat.
    repeat: Repeat,
    /// The time of the turn being taken, which keys going down are timed
    /// by.
    now: Instant,
    ways: Ways,
    /// The power buttons, if they are offered.
    power: Option<Power>,
    /// Where the pointer is: on which screen, and where on it, in units of
    /// layout; the button it is over; and one pressed, to be done.
    pointer: Option<(u32, (f64, f64))>,
    hovered: Option<Control>,
    /// The button the pointer's button went down on, pressed as it is let
    /// go there (ADR 113).
    pressing: Pressing<Control>,
    chosen: Option<Button>,
    /// The button the keyboard is on, reached with Tab; on none, it is on
    /// the field.
    focused: Option<Control>,
    /// What the user is called, and their face, cut to a circle.
    called: String,
    face: Option<Image>,
    /// Whether only the time is shown.
    view: View,
    /// While who is to unlock comes into view, or goes out of it: when the
    /// first frame of that was shown, once one has been, and how long it
    /// has moved for since, in milliseconds, as the compositor tells the
    /// time of each.
    moving: Option<(Option<u32>, u32)>,
    /// How much of it was in view when it last began to come or go, so that
    /// turning back halfway does not jump.
    from: f32,
    /// What the clock reads, and when it reads differently.
    clock: Option<(String, Instant)>,
    /// How the time is read, and how long until it reads differently.
    reads: fn() -> (String, Duration),
    /// What rings when the clock on the wall comes to when the time reads
    /// differently, or is set, as it is when the machine wakes from sleep:
    /// the time until then, waited for by how long has passed, does not
    /// move while the machine sleeps. Without one, the time is read again
    /// only by that.
    alarm: Option<Alarm>,
    /// Watches for the machine having slept since the last turn.
    sleep: SleepWatch,
    /// Whether the machine was found to have slept as this turn began: a
    /// key or a button read in it, as one pressed before the sleep and not
    /// yet taken in, is not taken for someone there.
    dozed: bool,
    /// When a helper is next due to be asked again.
    again: Option<Instant>,
    /// While the field shakes, after a wrong password: when the first frame
    /// of it was shown, once one has been, and how long it has shaken for
    /// since, in milliseconds, as the compositor tells the time of each.
    shaking: Option<(Option<u32>, u32)>,
    /// The field's cursor blinking, from the last key.
    blink: Blink<Instant>,
    /// Whether what is on the screens may not be what should be.
    stale: bool,
}

/// What the lock screen shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum View {
    /// Only the time, until a key or a button is pressed.
    Resting,
    /// Who is to unlock, the field and what each way says as well, until
    /// it has been left alone for a while: when that is, once a turn has
    /// said, after the last key.
    Awake { until: Option<Instant> },
}

/// How far the session lock has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Held {
    /// Asked for, or to be, and not yet said to be locked.
    Asking,
    /// Locked, as the compositor says.
    Locked,
    /// Not to be had: the compositor would not have the session locked by
    /// this program, as when another holds it.
    Refused,
    /// A way has said the user is who they say, and it is to be unlocked.
    Unlocking,
}

/// A screen, and the lock surface on it.
struct Screen {
    global: u32,
    output: wl_output::WlOutput,
    face: Option<Face>,
}

/// A lock surface.
struct Face {
    sheet: Sheet,
    /// The role of its surface, and what tells its scale: destroyed with
    /// it, as the screen goes.
    role: ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
    scaling: wp_fractional_scale_v1::WpFractionalScaleV1,
    /// How large the compositor made it, in units of layout, once it has
    /// said; and how many pixels the screen has to a unit.
    size: (u32, u32),
    scale: Scale,
    /// The buttons drawn on it, the eye among them, and where.
    buttons: Vec<(Control, Area)>,
}

/// What on the lock screen is pressed, by the pointer or, reached with
/// Tab, by Enter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Control {
    /// The eye at the end of the field, which shows what is typed or hides
    /// it again.
    Eye,
    /// A power button.
    Power(Button),
}

/// An area in units of layout: from the left, from the top, across and
/// down.
type Area = (i32, i32, u32, u32);

impl Shell {
    fn new(store: Store, (called, face): (String, Option<Image>), ways: Ways) -> Self {
        // The cursor blinks as the box shakes: unless the theme has it move
        // nothing, or motion is to be reduced.
        let config = store.current();
        let moves = config.theme.style(Part::LockDialog, States::NONE);
        let still = moves.transition.duration == 0 || config.general.appearance.reduce_motion;
        let words = Words::of(&LOCK);
        Self {
            compositor: None,
            shm: None,
            viewporter: None,
            scales: None,
            manager: None,
            seat: None,
            clipboards: None,
            clipboard: None,
            copied: None,
            pasting: None,
            lock: None,
            held: Held::Asking,
            screens: Vec::new(),
            store,
            text: Text::new(),
            typing: Typing::default(),
            caps: words.say("caps-lock", &[]),
            typed: String::new(),
            open: None,
            eye: (
                words.say("show-password", &[]),
                words.say("hide-password", &[]),
            ),
            marked: false,
            repeat: Repeat::default(),
            now: Instant::now(),
            ways,
            power: None,
            pointer: None,
            hovered: None,
            pressing: Pressing::new(),
            chosen: None,
            focused: None,
            called,
            face,
            view: View::Resting,
            moving: None,
            from: 0.0,
            clock: None,
            reads: the_time,
            // A lock screen that cannot have one locks all the same: the
            // time it shows is then late after a sleep, until a minute.
            alarm: Alarm::new().ok(),
            sleep: SleepWatch::new(),
            dozed: false,
            again: None,
            shaking: None,
            blink: Blink::new(Instant::now(), still),
            stale: true,
        }
    }

    /// Locks the session once the compositor offers to, puts a surface on
    /// each screen, asks the ways once it is locked, and draws; or unlocks
    /// it. Returns whether it has been unlocked.
    fn go_on(
        &mut self,
        now: Instant,
        handle: &QueueHandle<Self>,
        senders: &Senders,
    ) -> io::Result<bool> {
        if self.held == Held::Unlocking {
            let lock = self.lock.take();
            lock.iter()
                .for_each(ext_session_lock_v1::ExtSessionLockV1::unlock_and_destroy);
            self.pasting = None;
            wipe(&mut self.typed);
            self.ways.stop();
            return Ok(true);
        }
        if self.clipboard.is_none() {
            self.clipboard = self
                .clipboards
                .as_ref()
                .zip(self.seat.as_ref())
                .map(|(clipboards, seat)| clipboards.get_data_device(seat, handle, ()));
        }
        if self.lock.is_none() {
            self.lock = self
                .manager
                .as_ref()
                .map(|manager| manager.lock(handle, ()));
        }
        // A key held is done again when it is due, as it would be pressed
        // again, and puts off showing only the time as a key does.
        if let Some(code) = self.repeat.due(now) {
            let key = self.typing.pressed(code);
            self.key(key);
            self.view = View::Awake { until: None };
        }
        if let Some(typed) = self.pasting.as_mut().and_then(Pasting::take) {
            self.pasting = None;
            self.key(Key::Typed(typed));
            self.view = View::Awake { until: None };
        }
        match self.view {
            View::Awake { until: None } => {
                self.view = View::Awake {
                    until: Some(now + REST),
                }
            }
            View::Awake { until: Some(until) } if until <= now => self.rest(false),
            View::Awake { .. } | View::Resting => {}
        }
        let mut sleeps = false;
        if self.held == Held::Locked {
            let wake = senders.waker.clone();
            let heard_by = (senders.heard.clone(), move || wake.wake());
            self.again = self.ways.start(now, &heard_by);
            let wake = senders.waker.clone();
            let told_by = (senders.told.clone(), move || wake.wake());
            let chosen = self.chosen.take();
            if let Some(power) = self.power.as_mut() {
                if let Some(button) = chosen {
                    let asked = power.confirming;
                    // Put to sleep from here, the machine is woken to
                    // only the time as well, though it may not have slept
                    // by the next turn, or at all.
                    sleeps = power.pressed(button, &told_by) == Some(Act::Sleep);
                    self.focused = match (asked, power.confirming) {
                        // Asked about, the keyboard is on Cancel, so that
                        // Enter pressed again loses nothing.
                        (_, Some(_)) => Some(Control::Power(Button::No)),
                        // Said no to from the keyboard, it is back on what
                        // was asked about.
                        (Some(act), None) if button == Button::No && self.focused.is_some() => {
                            Some(Control::Power(Button::Act(act)))
                        }
                        // Said yes to, it is back on the field.
                        _ => self.focused.filter(|_| asked.is_none()),
                    };
                }
                // What is offered is asked once the buttons are to be seen.
                if self.view != View::Resting {
                    power.ask(&told_by);
                }
            }
        }
        if sleeps {
            self.rest(true);
        }
        let rang = self.alarm.as_ref().is_some_and(Alarm::rang);
        if rang
            || self
                .clock
                .as_ref()
                .is_none_or(|(_, changes)| *changes <= now)
        {
            let (time, changes) = (self.reads)();
            let at = SystemTime::now() + changes;
            self.alarm.iter().for_each(|alarm| alarm.wake_at(Some(at)));
            self.clock = Some((time, now + changes));
            self.stale = true;
        }
        self.stale |= self.blink.changed(now);
        self.show(handle).map(|()| false)
    }

    /// Puts a lock surface on every screen that has none, and draws those
    /// that are to be drawn again.
    fn show(&mut self, handle: &QueueHandle<Self>) -> io::Result<()> {
        let globals = self.compositor.as_ref().zip(self.shm.as_ref());
        let globals = globals.zip(self.viewporter.as_ref().zip(self.scales.as_ref()));
        let globals = globals.zip(self.lock.as_ref());
        let Some((((compositor, shm), (viewporter, scales)), lock)) = globals else {
            return Ok(());
        };
        for screen in &mut self.screens {
            if screen.face.is_none() {
                let surface = compositor.create_surface(handle, ());
                // What the compositor configures and tells the scale of: the
                // surface's role and its scale, which nothing else is asked.
                let role = lock.get_lock_surface(&surface, &screen.output, handle, screen.global);
                let scaling = scales.get_fractional_scale(&surface, handle, screen.global);
                let viewport = viewporter.get_viewport(&surface, handle, ());
                let face = Face {
                    sheet: Sheet::new(surface, viewport),
                    role,
                    scaling,
                    size: (0, 0),
                    scale: Scale::ONE,
                    buttons: Vec::new(),
                };
                screen.face = Some(face);
            }
        }
        if !mem::take(&mut self.stale) {
            return Ok(());
        }
        let theme = self.store.current().theme.clone();
        let time = self.clock.as_ref().map_or("", |(time, _)| time.as_str());
        let ways = &self.ways;
        // Shaking, the field is drawn again as each frame is shown, until it
        // has shaken for as long as it does.
        let elapsed = self.shaking.map(|(_, elapsed)| elapsed);
        self.shaking = self.shaking.filter(|(_, elapsed)| *elapsed < SHAKING);
        let shift = elapsed.map_or(0, shaken);
        // Coming into view or going, likewise, for as long as the theme
        // says.
        let moves = moves(&theme, self.view == View::Resting);
        let share = self.share(moves);
        // With motion reduced, what moves only fades: the rest is in its
        // place while any of it is in view (#180, finding 19).
        let reduced = self.store.current().general.appearance.reduce_motion;
        let placed = match (reduced, share > 0.0) {
            (false, _) => share,
            (true, seen) => f32::from(u8::from(seen)),
        };
        let lasts = moves.lasts();
        let done = |elapsed: &u32| Duration::from_millis(u64::from(*elapsed)) >= lasts;
        self.moving = self.moving.filter(|(_, elapsed)| !done(elapsed));
        let who = (self.called.as_str(), self.face.as_ref());
        let power = (
            self.power.as_ref(),
            (self.hovered, self.pressing.held()),
            self.focus(),
        );
        let cursor = self.blink.draw(self.now);
        // What the field shows: a dot for each character, but on the
        // screen the eye is open on. What the eye does is said while the
        // pointer or the keyboard is on it.
        let dots = "\u{2022}".repeat(self.typed.chars().count());
        let plain = self.typed.as_str();
        let on_eye = self.hovered == Some(Control::Eye) || self.focus() == Some(Control::Eye);
        let layout = self.typing.layout();
        let faces = self.screens.iter_mut().filter_map(|screen| {
            let face = screen.face.as_mut();
            face.map(|face| (screen.global, face))
        });
        let mut sized = faces.filter(|(_, face)| face.size.0 > 0 && face.size.1 > 0);
        sized.try_for_each(|(global, face)| {
            let open = self.open == Some(global);
            // Shown as it is, what is typed is handed to what draws text,
            // which keeps what it shaped and frees its copies unwiped:
            // an eye opened leaves the password in this program's memory
            // until it ends, as the unlock ends it (ADR 52).
            let showing = if open { plain } else { dots.as_str() };
            let shown = Shown {
                time,
                who,
                typed: (showing, self.marked),
                eye: (open, on_eye.then(|| eye_does(&self.eye, open))),
                cursor,
                ways,
                shift,
                share,
                placed,
                caps: self.typing.caps_lock().then_some(self.caps.as_str()),
                layout: layout.as_deref(),
                power,
            };
            let (canvas, buttons) = paint(&theme, &mut self.text, &shown, face.size, face.scale);
            face.buttons = buttons;
            // Told when each drawing is shown: shaking, that is when the
            // next is due; otherwise it says nothing to do.
            face.sheet.surface().frame(handle, ());
            face.sheet.put(shm, &canvas, face.size, handle)
        })
    }

    /// Acknowledges the size the lock surface on the screen numbered
    /// `global` is given, notes it, and returns whether to redraw now
    /// (always once locked, including same-size post-wake configures, #353).
    fn sized(
        &mut self,
        lock: &ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
        serial: u32,
        global: u32,
        size: (u32, u32),
    ) -> bool {
        lock.ack_configure(serial);
        let screens = self
            .screens
            .iter_mut()
            .filter(|screen| screen.global == global);
        for face in screens.filter_map(|screen| screen.face.as_mut()) {
            face.size = size;
        }
        self.held == Held::Locked
    }

    /// Notes how many pixels the screen numbered `global` has to a unit.
    /// Returns whether that is news.
    fn scaled(&mut self, global: u32, scale: Scale) -> bool {
        let screens = self
            .screens
            .iter_mut()
            .filter(|screen| screen.global == global);
        let mut news = false;
        for face in screens.filter_map(|screen| screen.face.as_mut()) {
            news |= mem::replace(&mut face.scale, scale) != scale;
        }
        news
    }

    /// Shows who is to unlock, if only the time was shown, coming into view
    /// as the theme has things move; and puts off showing only the time
    /// again. Returns whether only the time was shown.
    fn wake(&mut self) -> bool {
        let resting = self.view == View::Resting;
        if resting {
            self.move_from_here();
        }
        // What may be done may have changed while only the time showed;
        // and whoever comes finds what they type hidden, whatever was
        // done while it showed.
        if resting {
            self.power.iter_mut().for_each(Power::refresh);
            self.open = None;
        }
        self.view = View::Awake { until: None };
        self.stale = true;
        resting
    }

    /// A key or a button pressed: shows who is to unlock if only the time
    /// was shown, as [`Shell::wake`] does, unless it was read with a sleep
    /// (ADR 52). Returns whether the press is spent so, and does nothing
    /// else.
    fn roused(&mut self) -> bool {
        self.dozed || self.wake()
    }

    /// Whether the machine has slept since the last turn. If it has, only
    /// the time is shown again at once (with no fade-out) and what was
    /// typed is forgotten, as after being left alone: whoever opens a
    /// machine that slept is not known to be who shut it, and the half
    /// minute it is left alone for does not count while it sleeps.
    fn slept(&mut self) -> bool {
        let slept = self.sleep.slept();
        if slept {
            self.rest(true);
        }
        slept
    }

    /// The pointer moved: someone is there, so showing only the time is
    /// put off as a key puts it off, once more than the time is shown; it
    /// does not show more of itself (ADR 112).
    fn stirred(&mut self) {
        if matches!(self.view, View::Awake { .. }) {
            self.view = View::Awake { until: None };
        }
    }

    /// Shows only the time again — at once when `instant` (as after a
    /// sleep), or moving out of view as the theme has things move — and
    /// forgets what was typed, what was being asked about, the button the
    /// keyboard was on and one the pointer's button is held on, which let
    /// go then presses nothing; and whoever comes next finds what they
    /// type hidden.
    fn rest(&mut self, instant: bool) {
        if instant {
            self.moving = None;
            self.from = 0.0;
            self.shaking = None;
            self.clock = None;
        } else {
            self.move_from_here();
        }
        self.view = View::Resting;
        self.repeat.stop();
        self.empty();
        self.open = None;
        self.pressing.forget();
        self.chosen = None;
        self.power.iter_mut().for_each(Power::forget);
        self.focused = None;
        self.stale = true;
    }

    /// How much of who is to unlock, the field and the rest is in view, as
    /// it moves as `transition` says: from 0, only the time, to 1, all of it.
    fn share(&self, transition: Transition) -> f32 {
        let along = self
            .moving
            .map(|(_, elapsed)| transition.progress(Duration::from_millis(u64::from(elapsed))));
        match self.view {
            View::Resting => along.map_or(0.0, |along| self.from * (1.0 - along)),
            View::Awake { .. } => {
                along.map_or(1.0, |along| (1.0 - self.from).mul_add(along, self.from))
            }
        }
    }

    /// Has the view begin to move the other way from where it is, unless the
    /// theme has nothing move that way.
    fn move_from_here(&mut self) {
        let theme = &self.store.current().theme;
        let going = self.view == View::Resting;
        let (here, next) = (moves(theme, going), moves(theme, !going));
        if next.duration > 0 {
            self.from = self.share(here);
            self.moving = Some((None, 0));
        }
    }

    /// The button the pointer is over, if any.
    fn over(&self) -> Option<Control> {
        self.pointer.and_then(|(on, (x, y))| {
            let screens = self.screens.iter().filter(|screen| screen.global == on);
            let mut buttons = screens
                .filter_map(|screen| screen.face.as_ref())
                .flat_map(|face| &face.buttons);
            let inside = |(left, top, across, down): &Area| {
                let (left, top) = (f64::from(*left), f64::from(*top));
                (left..left + f64::from(*across)).contains(&x)
                    && (top..top + f64::from(*down)).contains(&y)
            };
            buttons
                .find(|(_, area)| inside(area))
                .map(|(button, _)| *button)
        })
    }

    /// The button the keyboard is on, if it is one of those shown; else it
    /// is on the field.
    fn focus(&self) -> Option<Control> {
        let shown = self.controls();
        self.focused.filter(|control| shown.contains(control))
    }

    /// What the keyboard may be on besides the field, in the order Tab
    /// reaches them: the eye at the end of the field, and the power
    /// buttons shown. With more screens than one the eye is not among
    /// them, and is opened only by a press on the screen it is on: the
    /// keyboard is on the screen the pointer was left on, which may be a
    /// projector's, and nothing shows which that is (ADR 52).
    fn controls(&self) -> Vec<Control> {
        let power = self.power.as_ref().map_or_default(Power::buttons);
        let power = power.into_iter().map(Control::Power);
        let eye = self.only_screen().map(|_| Control::Eye);
        eye.into_iter().chain(power).collect()
    }

    /// The screen the lock screen is shown on, if it is shown on one
    /// alone.
    fn only_screen(&self) -> Option<u32> {
        let shown = self.screens.iter().filter(|screen| screen.face.is_some());
        let mut shown = shown.map(|screen| screen.global);
        let first = shown.next();
        first.filter(|_| shown.next().is_none())
    }

    /// Forgets the screen numbered `global`, which was unplugged, and
    /// what was on it: its lock surface shows nowhere, and the compositor
    /// keeps the session locked on the rest. The eye is closed, wherever
    /// it was open: on that screen, as the next plugged in may be given
    /// its number; and on another, as who sees which screen has changed.
    /// Where the pointer is the compositor tells, as it moves it off a
    /// screen that goes.
    ///
    /// What was made for it is destroyed, and the screen let go of: the
    /// compositor keeps a surface, and its last picture, until it is.
    fn unplugged(&mut self, global: u32) {
        let (gone, kept) = mem::take(&mut self.screens)
            .into_iter()
            .partition(|screen| screen.global == global);
        self.screens = kept;
        for screen in gone {
            if let Some(face) = screen.face {
                face.role.destroy();
                face.scaling.destroy();
                face.sheet.destroy();
            }
            // Bound at version 3 or later, as the compositor offers it.
            screen.output.release();
        }
        self.open = None;
        self.stale = true;
    }

    /// Does what `control` does, pressed on the screen `here`: the eye
    /// shows what is typed on that screen alone, or hides it again if it
    /// was shown there, at once; a power button is done as the turn goes
    /// on.
    fn press(&mut self, control: Control, here: Option<u32>) {
        match control {
            Control::Eye => self.open = here.filter(|here| self.open != Some(*here)),
            Control::Power(button) => self.chosen = Some(button),
        }
        self.stale = true;
    }

    /// The screen `surface` is the lock surface of, if it is one's.
    fn screen_of(&self, surface: &wl_surface::WlSurface) -> Option<u32> {
        let mut screens = self.screens.iter();
        let on = screens.find(|screen| {
            let face = screen.face.as_ref();
            face.is_some_and(|face| face.sheet.surface() == surface)
        });
        on.map(|screen| screen.global)
    }

    /// Moves the keyboard on from the field to each button in turn, and
    /// round to the field again; or `back`.
    fn tab(&mut self, back: bool) {
        let buttons = self.controls();
        let places = buttons.len() + 1;
        let focus = self.focus();
        let on = buttons.iter().position(|button| Some(*button) == focus);
        // The field is the place after the last button.
        let on = on.unwrap_or(buttons.len());
        let to = (if back { on + places - 1 } else { on + 1 }) % places;
        self.focused = buttons.get(to).copied();
    }

    /// Notes the button the pointer is over, drawn as hovered.
    fn hover(&mut self) {
        let over = self.over();
        let held = self.pressing.held();
        self.pressing.moved(over);
        if over != self.hovered || held != self.pressing.held() {
            self.hovered = over;
            self.stale = true;
        }
    }

    /// Shakes the field, as a wrong password does, unless the theme has
    /// nothing move or motion is to be reduced.
    fn shake(&mut self) {
        let config = self.store.current();
        let moves = config
            .theme
            .style(Part::LockDialog, States::NONE)
            .transition;
        if moves.duration > 0 && !config.general.appearance.reduce_motion {
            self.shaking = Some((None, 0));
        }
    }

    /// Takes in a key going down: what it types goes in the field, `⌫`
    /// takes the last character out, Escape shows only the time again, and
    /// empties it, and Enter hands it
    /// to the password's helper if it is asking. Tab and Shift with it move
    /// the keyboard to each button and back to the field, and Enter on a
    /// button presses it. While only the time is shown, a key shows the
    /// rest and does nothing else, so that a key pressed to wake the screen
    /// is not taken for part of the password; nor does one read with a
    /// sleep do anything.
    fn pressed(&mut self, code: u32) {
        if self.roused() {
            return;
        }
        let key = self.typing.pressed(code);
        // Only what types, or takes out, is done again while it is held:
        // not Enter, Escape or Tab, which do something once.
        let again = matches!(key, Key::Typed(_) | Key::Back(_)) && self.typing.repeats(code);
        self.repeat.pressed(code, again, self.now);
        self.key(key);
    }

    /// Does what `key` does, going down or held, showing the cursor at
    /// once and blinking from there.
    fn key(&mut self, key: Key) {
        self.blink.restart(self.now);
        // What types, takes out, pastes or chooses is for the field.
        if matches!(key, Key::Typed(_) | Key::Back(_) | Key::All | Key::Paste) {
            self.focused = None;
        }
        match key {
            Key::Enter => match self.focus() {
                Some(control) => self.press(control, self.only_screen()),
                None => {
                    // Handed over, it is no longer here to be shown; and
                    // the next try is hidden until it is asked to be seen.
                    if self.ways.answer(&self.typed) {
                        self.empty();
                        self.open = None;
                    }
                }
            },
            // Escape says no to what is being asked about, if anything is,
            // and else shows only the time, as being left alone does.
            Key::Escape => {
                // Whichever, what is typed is hidden.
                self.open = None;
                let power = self.power.as_ref();
                if power.is_some_and(|power| power.confirming.is_some()) {
                    self.chosen = Some(Button::No);
                } else {
                    self.rest(false);
                }
            }
            Key::Next => self.tab(false),
            Key::Previous => self.tab(true),
            Key::All => self.marked = !self.typed.is_empty(),
            // All of it, if all is chosen; else a character whatever
            // Backspace is held with, as what is typed is not shown.
            Key::Back(_) if self.marked => self.empty(),
            Key::Back(_) => {
                self.typed.pop();
            }
            Key::Typed(mut typed) => {
                // In place of all of it, if all is chosen.
                if self.marked {
                    self.empty();
                }
                // No more than a secret may be is kept.
                let room = LONGEST.saturating_sub(self.typed.chars().count());
                self.typed.extend(typed.chars().take(room));
                wipe(&mut typed);
            }
            Key::Paste => self.pasting = self.copied.as_ref().and_then(Pasting::ask),
            // There is no list to go up and down; nor, in a secret that is
            // not shown, anywhere to move to, and nothing to copy, cut or
            // undo; nor a window to close, the lock screen being none.
            Key::Up
            | Key::Down
            | Key::Delete(_)
            | Key::Move { .. }
            | Key::Undo
            | Key::Redo
            | Key::Copy
            | Key::Cut
            | Key::Close
            | Key::Mode(_)
            | Key::Nothing => {}
        }
        self.stale = true;
    }

    /// Empties the field, wiping what was typed.
    fn empty(&mut self) {
        self.pasting = None;
        wipe(&mut self.typed);
        self.marked = false;
    }
}

/// Wipes what was typed, so that it is not left in memory.
fn wipe(typed: &mut String) {
    let mut bytes = mem::take(typed).into_bytes();
    bytes.fill(0);
}

/// What a screen shows.
struct Shown<'a> {
    /// The time.
    time: &'a str,
    /// What the user is called, and their face.
    who: (&'a str, Option<&'a Image>),
    /// What the field shows of what is typed, a dot for each character
    /// unless the eye is open, and whether all of it is chosen.
    typed: (&'a str, bool),
    /// Whether the eye is open; and what it does, said while the pointer
    /// or the keyboard is on it.
    eye: (bool, Option<&'a str>),
    /// Whether the cursor is in the half of its blink it is shown in.
    cursor: bool,
    ways: &'a Ways,
    /// How far the field is moved across as it shakes, in units of layout.
    shift: i32,
    /// How much of who is to unlock, the field and what the ways say is in
    /// view: from 0, only the time, to 1, all of it.
    share: f32,
    /// How far the rest has risen into its place, from 0 to 1: as far as
    /// it is in view, or, with motion reduced, all the way while any of it
    /// is.
    placed: f32,
    /// What says Caps Lock is on, while it is.
    caps: Option<&'a str>,
    /// The name of the layout typed with, where there is more than one.
    layout: Option<&'a str>,
    /// The power buttons, if offered, the one the pointer is over and the
    /// one its button is held on, and the one the keyboard is on.
    power: (Option<&'a Power>, Pointed, Option<Control>),
}

/// The button the pointer is over, and the one its button is held on, if
/// any.
type Pointed = (Option<Control>, Option<Control>);

/// How large the eye is at the end of the field, in units of layout, and
/// how far it is in from the field's end.
const EYE: u32 = 24;
const EYE_IN: u32 = 6;

/// The room between the end of the field and the name of the layout
/// typed with, in units of layout.
const BESIDE: u32 = 12;

/// Paints a screen `size` units large at `scale`: the time, in the middle
/// while it is all there is; and as the rest comes into view, rising into
/// place and out of nothing, who is to unlock, the field with a dot for
/// each character typed, what the password's helper said under it, and
/// what each other way says beneath; and at the bottom, the power buttons,
/// which it returns with where each is.
fn paint(
    theme: &Theme,
    text: &mut Text,
    shown: &Shown,
    size: (u32, u32),
    scale: Scale,
) -> (Canvas, Vec<(Control, Area)>) {
    let (width, height) = size;
    let share = shown.share;
    let mut canvas = Canvas::scaled(width, height, scale);
    let behind = theme.style(Part::Lock, States::NONE).ground();
    canvas.fill((0, 0, width, height), behind);
    let middle = |length: u32| (width.saturating_sub(length) / 2).cast_signed();
    // Who is to unlock is under the time, and the field under them: all of
    // it in the middle, and the time alone in the middle before it.
    // With the power buttons, in what is left above them.
    // Which layout is typed with, beside the field, in the room left
    // after it: a password typed with another is not the password (#180,
    // finding 9). On a screen too narrow to have it whole beside the
    // field, it is on a line of its own under it, before all else that is
    // said there.
    let after = middle(FIELD.0) + (FIELD.0 + BESIDE).cast_signed();
    let room = width
        .saturating_sub(MARGIN)
        .saturating_sub(after.unsigned_abs());
    let font = theme.font(Part::LockDialog, States::NONE);
    let layout = shown
        .layout
        .map(|layout| (layout, text.measure(layout, font) <= room));
    let rows = Rows::of(theme);
    let under = under_field(shown.ways, matches!(layout, Some((_, false))), rows.line);
    let (power_said, row) = power_row(theme, shown.power.0, (height, rows), under);
    let above = height.saturating_sub(row);
    // What is above the field: as much of it as leaves room for all under
    // it, and else only the field (ADR 52, addendum of 9 December 2026).
    let over = Above::fitting(rows.field, above.saturating_sub(under));
    let all = over.tall(rows.field);
    let alone = f32::from(u16::try_from((height / 2).saturating_sub(CLOCK)).unwrap_or(0));
    let centred = (above / 2).saturating_sub(all / 2);
    let raised = above.saturating_sub(all + under);
    let together = f32::from(u16::try_from(centred.min(raised)).unwrap_or(0));
    let mut top = whole((together - alone).mul_add(shown.placed, alone));
    // Text is drawn in the middle of the screen, whole if it fits between
    // its margins, and cut short only if it does not.
    let (left, across) = (MARGIN.cast_signed(), width.saturating_sub(MARGIN * 2));
    // The time, large while it is all there is, and as large as there is
    // room for as the rest comes into its place.
    let points = f32::from(u16::try_from(CLOCK - over.clock).unwrap_or(0));
    let points = CLOCK - whole(points * shown.placed).unsigned_abs();
    let mut font = theme.font(Part::LockClock, States::NONE).clone();
    font.size = omorfos_config::Bounded::clamped(points);
    let ink = theme.style(Part::LockClock, States::NONE).color;
    let area = (left, top, across, points * 2);
    text.draw_centered(&mut canvas, shown.time, area, ink, &font);
    if share <= 0.0 {
        return (canvas, Vec::new());
    }
    top += (points * 2 + over.after_clock).cast_signed() + whole(RISE * (1.0 - shown.placed));
    let faint = |color: Color| Color::rgba(0, 0, 0, 0).toward(color, share);
    // Who is to unlock: their face, and what they are called.
    let (called, face) = shown.who;
    if over.face {
        let area = (middle(FACE), top, FACE, FACE);
        paint_face(theme, (&mut canvas, text), (called, face), (area, share));
        top += (FACE + 8).cast_signed();
    }
    let said = faint(theme.style(Part::LockDialog, States::NONE).color);
    let mut font = theme.font(Part::LockDialog, States::NONE).clone();
    font.size = omorfos_config::Bounded::clamped(NAME);
    // Left out, with the time, where there is no room for it: drawn in no
    // room at all.
    let name = (left, top, across, over.name);
    text.draw_centered(&mut canvas, called, name, said, &font);
    top += (over.name + over.after_name).cast_signed();
    // The field, with a dot for each character typed.
    let ways = shown.ways;
    let password = ways
        .asking
        .iter()
        .find(|asking| asking.way == Way::Password);
    // The field looks focused while the keyboard is on it and it asks.
    let asks = password.is_some_and(|password| password.asks) && shown.power.2.is_none();
    let field = (middle(FIELD.0) + shown.shift, top, FIELD.0, rows.field);
    let on_eye = shown.power.2 == Some(Control::Eye);
    paint_field(
        theme,
        (&mut canvas, text),
        (field, share, scale),
        (shown.typed, (asks, shown.cursor)),
        (shown.eye.0, on_eye),
    );
    // The layout's name beside the field, where it fits; it keeps its
    // place while the field shakes.
    let font = theme.font(Part::LockDialog, States::NONE);
    if let Some((layout, true)) = layout {
        let beside = (after, top, room);
        paint_beside(&mut canvas, text, (layout, beside, rows), (said, font));
    }
    top += rows.field.cast_signed() + 8;
    // Nothing under the field is drawn past the top of the power buttons,
    // or the screen's end: on a screen too short for all of it, what does
    // not fit is left out, the last first.
    let floor = above.cast_signed();
    let fits = |top: i32| top.saturating_add_unsigned(rows.line) <= floor;
    if let Some((layout, false)) = layout.filter(|_| fits(top)) {
        text.draw_centered(
            &mut canvas,
            layout,
            (left, top, across, rows.line),
            said,
            font,
        );
        top += rows.line.cast_signed();
    }
    let under = (left, top, across, rows.line);
    let below = paint_said(theme, (&mut canvas, text), shown, (under, floor, scale));
    // The power buttons first, as they are drawn over the field on a
    // screen too short for both: what is pressed is what is seen.
    let (_, pointed, focused) = shown.power;
    let power = shown.power.0.zip(power_said);
    let mut buttons = power.map_or_else(Vec::new, |(power, said)| {
        let painting = (&mut canvas, &mut *text);
        let asked = (power, said.as_slice(), pointed, focused);
        paint_power(theme, painting, asked, (size, rows.line, share))
    });
    buttons.push((Control::Eye, eye_in(field)));
    // What the eye does, under the end of the field and under all that
    // is said there, which is not to be covered just as someone looks at
    // what they typed; or, with no room left for it under that above the
    // buttons or the screen's end, above the end of the field.
    if let Some(does) = shown.eye.1 {
        let room = (below, floor);
        paint_tip(theme, (&mut canvas, text), does, (field, room, share));
    }
    (canvas, buttons)
}

/// Paints the name of the `layout` typed with beside the field, from
/// `left` and `room` wide, in the middle of the field's height from `top`:
/// whole where its text is the taller of the two.
fn paint_beside(
    canvas: &mut Canvas,
    text: &mut Text,
    (layout, (left, top, room), rows): (&str, (i32, i32, u32), Rows),
    (ink, font): (Color, &Font),
) {
    let tall = rows.field.max(rows.line);
    let raised = ((tall - rows.field) / 2).cast_signed();
    text.draw(canvas, layout, (left, top - raised, room, tall), ink, font);
}

/// Paints who is to unlock in `area`, `share` of it in view: their face,
/// or, without one of their own, a disc as the prompt for a secret looks,
/// with their initials in it.
fn paint_face(
    theme: &Theme,
    (canvas, text): (&mut Canvas, &mut Text),
    (called, face): (&str, Option<&Image>),
    (area, share): (Area, f32),
) {
    match face {
        Some(face) if share < 1.0 => canvas.draw_image(area, &face.faded(share)),
        Some(face) => canvas.draw_image(area, face),
        // Without a face of their own, a disc as the prompt for a secret
        // looks, with their initials in it.
        None => {
            let look = theme.style(Part::LockDialog, States::NONE);
            let circle = Style {
                radius: FACE / 2,
                ..look
            };
            let circle = circle.blended(&Style::NONE, share);
            canvas.draw_box(area, &circle);
            let mut font = theme.font(Part::LockDialog, States::NONE).clone();
            font.size = omorfos_config::Bounded::clamped(INITIALS);
            text.draw_centered(canvas, &initials(called), area, circle.color, &font);
        }
    }
}

/// What pressing the eye does, in the words `eye` has for it: shows what
/// is typed, or, `open`, hides it.
fn eye_does((shows, hides): &(String, String), open: bool) -> &str {
    if open { hides } else { shows }
}

/// Where the eye is in `field`: at its end, in the middle of its height.
const fn eye_in((left, top, across, down): Area) -> Area {
    let along = across.saturating_sub(EYE + EYE_IN).cast_signed();
    let lower = (down.saturating_sub(EYE) / 2).cast_signed();
    (left + along, top + lower, EYE, EYE)
}

/// Paints what the eye `does`, in words, as a tooltip is drawn, `share`
/// of it in view: ending where the `field` the eye is in does, from
/// `below` down if it then ends by `floor`, and else above the field.
fn paint_tip(
    theme: &Theme,
    (canvas, text): (&mut Canvas, &mut Text),
    does: &str,
    (field, (below, floor), share): (Area, (i32, i32), f32),
) {
    let style = theme
        .style(Part::Tooltip, States::NONE)
        .blended(&Style::NONE, share);
    let font = theme.font(Part::Tooltip, States::NONE);
    let across = text.measure(does, font) + 16;
    let tall = font.line().saturating_add(8).max(TIP);
    let (left, field_top, wide, _) = field;
    let right = left + wide.cast_signed();
    let top = if below.saturating_add_unsigned(tall) <= floor {
        below
    } else {
        field_top - (tall + 4).cast_signed()
    };
    let area = (right - across.cast_signed(), top, across, tall);
    canvas.draw_box(area, &style);
    let (left, top, across, down) = area;
    let words = (left + 8, top + 4, across - 16, down - 8);
    text.draw(canvas, does, words, style.color, font);
}

/// Paints what each way says, a line each from `first` down, and under
/// them that Caps Lock is on, while it is: what went wrong in the theme's
/// colour of danger after its sign, and Caps Lock in its colour of what to
/// be wary of after its own, each on a line of its own so that both are
/// said at once (#180, finding 9). Returns where the last line with
/// anything said on it ends, from the top: where `first` begins, if none
/// has.
fn paint_said(
    theme: &Theme,
    (canvas, text): (&mut Canvas, &mut Text),
    shown: &Shown,
    (first, floor, scale): (Area, i32, Scale),
) -> i32 {
    let (left, mut top, across, down) = first;
    let fits = |top: &i32| top.saturating_add_unsigned(down) <= floor;
    let mut below = top;
    let faint = |color: Color| Color::rgba(0, 0, 0, 0).toward(color, shown.share);
    let said = faint(theme.style(Part::LockDialog, States::NONE).color);
    let font = theme.font(Part::LockDialog, States::NONE);
    let first_top = top;
    let tops = (0..).map(move |line: i32| line * down.cast_signed() + first_top);
    let lines = said_lines(shown.ways)
        .zip(tops)
        .take_while(|(_, top)| fits(top));
    for (asking, line_top) in lines {
        let area = (left, line_top, across, down);
        if asking.error {
            let wrong = (faint(theme.danger()), sign::error as Sign);
            paint_signed((canvas, text), (&asking.said, font), (area, scale), wrong);
        } else {
            text.draw_centered(canvas, &asking.said, area, said, font);
        }
        top = line_top + down.cast_signed();
        if !asking.said.is_empty() {
            below = top;
        }
    }
    // What is typed with Caps Lock on is not the password.
    if let Some(caps) = shown.caps.filter(|_| fits(&top)) {
        let wary = (faint(theme.warning()), sign::caps as Sign);
        let area = (left, top, across, down);
        paint_signed((canvas, text), (caps, font), (area, scale), wary);
        below = top + down.cast_signed();
    }
    below
}

/// The ways that have a line under the field: the password's, first,
/// and another only once it has said something, as a key does once it is
/// plugged in, so that the screen does not tell anyone what else would
/// unlock it.
fn said_lines(ways: &Ways) -> impl Iterator<Item = &Asking> {
    ways.asking
        .iter()
        .filter(|asking| !asking.gone && (asking.way == Way::Password || !asking.said.is_empty()))
}

/// How tall what is under the field is, in units of layout: the layout's
/// line, if it is `named` there, a line for each way, and one for Caps
/// Lock whether or not it is on, so that nothing moves as it is pressed,
/// each `line` tall.
fn under_field(ways: &Ways, named: bool, line: u32) -> u32 {
    let lines = u32::from(named) + u32::try_from(said_lines(ways).count()).unwrap_or(u32::MAX) + 1;
    lines.saturating_mul(line).saturating_add(8)
}

/// What is above the field, as much of it as there is room for.
#[derive(Clone, Copy)]
struct Above {
    /// How large the time is drawn as the rest is in view, in points; its
    /// rows are twice that.
    clock: u32,
    /// The room under the time.
    after_clock: u32,
    /// Whether the face is drawn, with the room under it.
    face: bool,
    /// How tall the name is drawn, and the room under it.
    name: u32,
    after_name: u32,
}

impl Above {
    /// As much of what is above the field as fits in `room`, with the
    /// field, `field` tall, under it: all of it, else less, and else
    /// none.
    fn fitting(field: u32, room: u32) -> Self {
        let last = ABOVE[ABOVE.len() - 1];
        let fits = ABOVE.into_iter().find(|over| over.tall(field) <= room);
        fits.unwrap_or(last)
    }

    /// How tall it is, with the field, `field` tall, under it, in units
    /// of layout.
    const fn tall(&self, field: u32) -> u32 {
        let face = if self.face { FACE + 8 } else { 0 };
        self.clock * 2 + self.after_clock + face + self.name + self.after_name + field
    }
}

/// What is above the field, from all of it to none: the first that leaves
/// room for all that is said under the field is drawn (ADR 52, addendum
/// of 9 December 2026). The name's row is of its own size, as the name
/// is drawn at a size of its own.
const ABOVE: [Above; 4] = [
    Above {
        clock: CLOCK,
        after_clock: 16,
        face: true,
        name: LINE,
        after_name: 12,
    },
    Above {
        clock: CLOCK,
        after_clock: 16,
        face: false,
        name: LINE,
        after_name: 12,
    },
    Above {
        clock: CLOCK / 2,
        after_clock: 8,
        face: false,
        name: LINE,
        after_name: 8,
    },
    Above {
        clock: 0,
        after_clock: 0,
        face: false,
        name: 0,
        after_name: 0,
    },
];

/// What paints a sign in an area, at a scale, in a colour.
type Sign = fn(&mut Canvas, (Area, Scale), Color);

/// Paints `words` after their `sign`, both in `ink` and together in the
/// middle of `area`: the sign in the middle of the line, clear of the
/// words, which are cut short only where the two are wider than the area.
fn paint_signed(
    (canvas, text): (&mut Canvas, &mut Text),
    (words, font): (&str, &Font),
    (area, scale): (Area, Scale),
    (ink, sign): (Color, Sign),
) {
    let (left, top, across, down) = area;
    let before = sign::SIZE + sign::GAP;
    let wide = text.measure(words, font).min(across.saturating_sub(before));
    let left = left + (across.saturating_sub(before + wide) / 2).cast_signed();
    let middle = top + (down.saturating_sub(sign::SIZE) / 2).cast_signed();
    sign(canvas, ((left, middle, sign::SIZE, sign::SIZE), scale), ink);
    let after = (left + before.cast_signed(), top, wide, down);
    text.draw(canvas, words, after, ink, font);
}

/// Paints the field for the password in `area`, `share` of it in view:
/// focused if it `asks`, with what it shows of what is `typed`, on what
/// the theme marks it with if all is chosen, and a line where the next
/// character goes while it is typed into and the `cursor` is in the half
/// of its blink it is shown in; and at its end the eye, `open` or struck
/// through, ringed while the keyboard is `on_eye`.
fn paint_field(
    theme: &Theme,
    (canvas, text): (&mut Canvas, &mut Text),
    (area, share, scale): (Area, f32, Scale),
    ((typed, marked), (asks, cursor)): ((&str, bool), (bool, bool)),
    (open, on_eye): (bool, bool),
) {
    let states = if asks {
        States::NONE.with(State::Focused)
    } else {
        States::NONE
    };
    let field = theme
        .style(Part::LockInput, states)
        .blended(&Style::NONE, share);
    canvas.draw_box(area, &field);
    let font = theme.font(Part::LockInput, states);
    // What is typed stops short of the eye.
    let (left_in, top_in, room, tall) = omorfos_ui::inset(area, field.inset());
    let room = room.saturating_sub(EYE + EYE_IN);
    let inside = (left_in, top_in, room, tall);
    let wide = text.measure(typed, font).min(room.saturating_sub(1));
    let ink = if marked {
        // All of it chosen: on what the theme marks it with.
        let chosen = theme
            .style(Part::LockSelection, states)
            .blended(&Style::NONE, share);
        canvas.fill((left_in, top_in, wide, tall), chosen.ground());
        chosen.color
    } else {
        field.color
    };
    text.draw(canvas, typed, inside, ink, font);
    // The eye, in the field's ink. The keyboard on it rings it as it
    // would a button, of which it has only the ring: it is in the field.
    let eye = eye_in(area);
    sign::eye(canvas, (eye, scale), field.color, open);
    let ringed = States::NONE.when(State::Focused, on_eye);
    let ringed = theme.style(Part::LockButton, ringed);
    let ring = Style {
        border: ringed.border,
        outline: ringed.outline,
        radius: ringed.radius,
        ..Style::NONE
    };
    canvas.draw_box(eye, &ring.blended(&Style::NONE, share));
    // A line where the next character will go, while the field is typed
    // into and the cursor is in the half of its blink it is shown in,
    // which stays in the field however much has been typed.
    if asks && cursor && !marked {
        let margin = tall / 5;
        let caret = (
            left_in.saturating_add_unsigned(wide),
            top_in.saturating_add_unsigned(margin),
            1,
            tall.saturating_sub(margin * 2),
        );
        canvas.fill(caret, field.color);
    }
}

/// What is said above the power buttons, if any are offered, and how tall
/// they are with it, with room between those lines and anything else, on a
/// screen `height` tall: as many lines as leave room for the field and
/// what is `under` it, which they never take, however many programs keep
/// the machine awake.
fn power_row(
    theme: &Theme,
    power: Option<&Power>,
    (height, rows): (u32, Rows),
    under: u32,
) -> (Option<Vec<String>>, u32) {
    let tall = omorfos_ui::button_tall(theme, Part::LockButton);
    let left_over = height.saturating_sub(tall + BOTTOM + 8 + 8 + rows.field + under);
    // With nothing offered and nothing to say, nothing is drawn there,
    // nor any room kept.
    let power = power.filter(|power| {
        let quiet = power.offered.held.is_empty() && power.failed.is_empty();
        !(power.buttons().is_empty() && quiet)
    });
    let said = power.map(|power| power_lines(power, left_over / rows.line));
    let row = said.as_ref().map_or(0, |(said, either)| {
        let lines = u32::try_from(said.len()).unwrap_or(u32::MAX) + u32::from(!either);
        tall + BOTTOM + 8 + 8 + lines * rows.line
    });
    (said.map(|(said, _)| said), row)
}

/// What is said above the power buttons, a line each, in at most `room`
/// lines: who keeps the machine from sleeping or turning off, as many as
/// fit, which any program may make many; and what is being asked about,
/// and why what was asked last failed, which always are; and whether
/// either is. A line is kept for them whether or not either is, so that
/// nothing moves as a button asks.
fn power_lines(power: &Power, room: u32) -> (Vec<String>, bool) {
    let asked = power.confirming.and_then(Act::question);
    let asked = asked.map(|asked| power.say(asked));
    let failed = Some(power.failed.clone()).filter(|failed| !failed.is_empty());
    let kept: Vec<String> = asked.into_iter().chain(failed).collect();
    let room = usize::try_from(room).unwrap_or(usize::MAX);
    let held = power
        .held()
        .into_iter()
        .take(room.saturating_sub(kept.len().max(1)));
    let either = !kept.is_empty();
    (held.chain(kept).collect(), either)
}

/// Paints the power buttons along the bottom of a screen `size` units
/// large, `share` of them in view, the one `hovered` and the one `focused`
/// as such; and above
/// them what is being asked about, why what was asked last failed, and who
/// keeps the machine from sleeping or turning off, on lines `line_tall`
/// units tall. Returns where each button is.
fn paint_power(
    theme: &Theme,
    (canvas, text): (&mut Canvas, &mut Text),
    (power, lines, (hovered, pressed), focused): (&Power, &[String], Pointed, Option<Control>),
    ((width, height), line_tall, share): ((u32, u32), u32, f32),
) -> Vec<(Control, Area)> {
    let faint = |color: Color| Color::rgba(0, 0, 0, 0).toward(color, share);
    let said = faint(theme.style(Part::LockDialog, States::NONE).color);
    let font = theme.font(Part::LockDialog, States::NONE);
    let tall = omorfos_ui::button_tall(theme, Part::LockButton);
    let row = height.saturating_sub(BOTTOM + tall).cast_signed();
    let mut top = row - 8 - (line_tall * u32::try_from(lines.len()).unwrap_or(0)).cast_signed();
    let (left, across) = (MARGIN.cast_signed(), width.saturating_sub(MARGIN * 2));
    for line in lines {
        text.draw_centered(canvas, line, (left, top, across, line_tall), said, font);
        top += line_tall.cast_signed();
    }
    let buttons = power.buttons();
    let labels: Vec<String> = buttons
        .iter()
        .map(|button| power.say(button.label()))
        .collect();
    let wide: Vec<u32> = labels
        .iter()
        .map(|label| omorfos_ui::button_size(text, (theme, Part::LockButton), label).0)
        .collect();
    let gaps = GAP * u32::try_from(wide.len().saturating_sub(1)).unwrap_or(0);
    let all = wide.iter().sum::<u32>() + gaps;
    let mut along = (width.saturating_sub(all) / 2).cast_signed();
    let mut placed = Vec::new();
    for ((button, wide), label) in buttons.into_iter().zip(wide).zip(&labels) {
        let mut states = States::NONE;
        if matches!(button, Button::Yes(_)) {
            states = states.with(State::Active);
        }
        let this = Some(Control::Power(button));
        if hovered == this {
            states = states.with(State::Hovered);
        }
        if pressed == this {
            states = states.with(State::Pressed);
        }
        if focused == this {
            states = states.with(State::Focused);
        }
        // Faded in as the rest of the screen is.
        let (style, font) = omorfos_ui::button_look(theme, Part::LockButton, states);
        let style = style.blended(&Style::NONE, share);
        let area = (along, row, wide, tall);
        omorfos_ui::button(canvas, text, (&style, font), (label, area));
        placed.push((Control::Power(button), area));
        along += (wide + GAP).cast_signed();
    }
    placed
}

/// The initials of what someone is called: the first letters of their
/// first and last names, or of their one name.
fn initials(called: &str) -> String {
    let mut names = called.split_whitespace();
    let first = names.next();
    let names = first.into_iter().chain(names.last());
    let letters = names.filter_map(|name| name.chars().next());
    letters.flat_map(char::to_uppercase).collect()
}

/// The nearest whole number of units to `units`.
fn whole(units: f32) -> i32 {
    omorfos_shell::whole(f64::from(units) + 0.5)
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
        // Only screens are taken away.
        if let wl_registry::Event::GlobalRemove { name } = event {
            shell.unplugged(name);
        }
        let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        else {
            return;
        };
        shell.stale = true;
        match interface.as_str() {
            "wl_compositor" => {
                shell.compositor = Some(registry.bind(name, version.min(4), handle, ()));
            }
            "wl_shm" => shell.shm = Some(registry.bind(name, 1, handle, ())),
            "wp_viewporter" => shell.viewporter = Some(registry.bind(name, 1, handle, ())),
            "wp_fractional_scale_manager_v1" => {
                shell.scales = Some(registry.bind(name, 1, handle, ()));
            }
            "ext_session_lock_manager_v1" => {
                shell.manager = Some(registry.bind(name, 1, handle, ()));
            }
            "wl_seat" => {
                shell.seat = Some(registry.bind(name, version.min(5), handle, ()));
            }
            "wl_data_device_manager" => {
                shell.clipboards = Some(registry.bind(name, version.min(3), handle, ()));
            }
            "wl_output" => shell.screens.push(Screen {
                global: name,
                output: registry.bind(name, version.min(4), handle, ()),
                face: None,
            }),
            _ => {}
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Shell {
    fn event(
        _: &mut Self,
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
            let _ = typing.then(|| seat.get_keyboard(handle, ()));
            let pointing = capabilities.contains(wl_seat::Capability::Pointer);
            let _ = pointing.then(|| seat.get_pointer(handle, ()));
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
            wl_keyboard::Event::Keymap { fd, size, .. } => shell.typing.learn_layout(fd, size),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                // What is said of the keyboard may no longer hold: whether
                // Caps Lock is on, and which layout is typed with, which
                // may change with no key pressed here.
                let held = (mods_depressed, mods_latched, mods_locked, group);
                shell.typing.modifiers(held);
                shell.stale = true;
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
            } => shell.repeat.released(key),
            wl_keyboard::Event::RepeatInfo { rate, delay } => shell.repeat.learn((rate, delay)),
            // The keyboard left: its key held is let go where this is not
            // told of it, and is not done again.
            wl_keyboard::Event::Leave { .. } => shell.repeat.stop(),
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
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                let on = shell.screen_of(&surface);
                shell.pointer = on.map(|global| (global, (surface_x, surface_y)));
                shell.hover();
                shell.stirred();
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                let moved = shell.pointer.map(|(on, _)| (on, (surface_x, surface_y)));
                shell.pointer = moved;
                shell.hover();
                shell.stirred();
            }
            wl_pointer::Event::Leave { .. } => {
                shell.pointer = None;
                shell.hover();
            }
            // A button pressed shows who is to unlock, as a key does; and
            // once they are shown, presses the button it is over.
            // A press that wakes it presses nothing; once awake, a button
            // is pressed as the pointer's is let go on the one it went down
            // on (ADR 113). One read with a sleep does neither. Any button
            // of the pointer's wakes it, and only its first presses
            // anything: the eye is not opened by a press that asks for
            // something else, as in the boxes that ask (ADR 119).
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                let woke = shell.roused();
                if button == FIRST_BUTTON {
                    let over = shell.over().filter(|_| !woke);
                    shell.pressing.press(over);
                }
                shell.stale = true;
            }
            wl_pointer::Event::Button {
                button: FIRST_BUTTON,
                state: WEnum::Value(wl_pointer::ButtonState::Released),
                ..
            } => {
                let over = shell.over();
                if let Some(control) = shell.pressing.release(over) {
                    shell.press(control, shell.pointer.map(|(on, _)| on));
                }
                shell.stale = true;
            }
            _ => {}
        }
    }
}

impl Dispatch<ext_session_lock_v1::ExtSessionLockV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &ext_session_lock_v1::ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // A way is asked only once the session is locked, so nothing is
        // heard of it after one has said yes.
        shell.held = match event {
            ext_session_lock_v1::Event::Locked => Held::Locked,
            _ => Held::Refused,
        };
        // What was told before is drawn now.
        shell.stale = true;
    }
}

impl Dispatch<ext_session_lock_surface_v1::ExtSessionLockSurfaceV1, u32> for Shell {
    fn event(
        shell: &mut Self,
        lock: &ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // What a lock surface is told before the session is locked is drawn
        // once it is, all at once; after, every configure (even with the
        // same size, as on waking from sleep, #353) draws and commits anew.
        if let ext_session_lock_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
            && shell.sized(lock, serial, *global, (width, height))
        {
            shell.stale = true;
        }
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, u32> for Shell {
    fn event(
        shell: &mut Self,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        global: &u32,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // As for its size: drawn at once while locked, and else once it is.
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && shell.scaled(*global, Scale::from_numerator(scale))
            && shell.held == Held::Locked
        {
            shell.stale = true;
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // A drawing was shown, at the time it says; shaking, or coming into
        // view or going, the next of it is due.
        if let wl_callback::Event::Done { callback_data: now } = event
            && (shell.shaking.is_some() || shell.moving.is_some())
        {
            for moving in [&mut shell.shaking, &mut shell.moving] {
                if let Some((began, elapsed)) = moving.as_mut() {
                    // It was last shown as it was a frame before the first
                    // of the move, which is so far into it; time does not
                    // go back.
                    let began = *began.get_or_insert(now.saturating_sub(FRAME));
                    *elapsed = now.saturating_sub(began);
                    shell.stale = true;
                }
            }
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
        // All a buffer says is that the compositor has finished with it.
        buffer.destroy();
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
            mem::replace(&mut shell.copied, id)
                .iter()
                .for_each(wl_data_offer::WlDataOffer::destroy);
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
        forms.offered(event);
    }
}

delegate_noop!(Shell: wl_compositor::WlCompositor);
delegate_noop!(Shell: wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(Shell: ignore wl_shm::WlShm);
delegate_noop!(Shell: wl_shm_pool::WlShmPool);
delegate_noop!(Shell: ignore wl_surface::WlSurface);
delegate_noop!(Shell: ignore wl_output::WlOutput);
delegate_noop!(Shell: wp_viewporter::WpViewporter);
delegate_noop!(Shell: wp_viewport::WpViewport);
delegate_noop!(Shell: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
delegate_noop!(Shell: ext_session_lock_manager_v1::ExtSessionLockManagerV1);

/// How who is to unlock, the field and the rest move: coming into view as
/// the question comes onto the screen, or `going` as it leaves.
fn moves(theme: &Theme, going: bool) -> Transition {
    let states = States::NONE.when(State::Closing, going);
    theme.style(Part::LockDialog, states).transition
}

/// How the time reads where the user is, and how long until it reads
/// differently.
fn the_time() -> (String, Duration) {
    let (time, changes, _) = omorfos_shell::clock::now();
    (time, changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_eye_says_it_shows_what_is_typed_while_hidden_and_hides_it_while_shown() {
        let words = Words::in_languages(&LOCK, &[]);
        let eye = (
            words.say("show-password", &[]),
            words.say("hide-password", &[]),
        );
        assert_eq!(eye_does(&eye, false), "Show the password");
        assert_eq!(eye_does(&eye, true), "Hide the password");
    }

    /// The lock screen, all of it in view, on a screen `size` units large
    /// in `theme`, with `layout` named as the keyboard's.
    fn painted(theme: &Theme, layout: Option<&str>, size: (u32, u32)) -> Canvas {
        let words = Words::in_languages(&LOCK, &[]);
        let ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let shown = Shown {
            time: "12:00",
            who: ("Someone", None),
            typed: ("", false),
            eye: (false, None),
            cursor: false,
            ways: &ways,
            shift: 0,
            share: 1.0,
            placed: 1.0,
            caps: None,
            layout,
            power: (None, (None, None), None),
        };
        paint(theme, &mut Text::new(), &shown, size, Scale::ONE).0
    }

    #[test]
    fn the_power_buttons_are_as_tall_as_their_words_drawn_whole_and_the_field_keeps_clear() {
        // At 40pt a button's words are a line of 66, and inked over more
        // than the 36 the built-in theme makes it: the buttons grow to
        // their words, drawn whole, and stay as far from the screen's foot;
        // and on a screen too short to centre it, the field stands as far
        // above them as it does from buttons of the built-in size, the room
        // kept for them as large as they are drawn (ADR 136). The buttons
        // are red, to be told from their words.
        let css = "lock > dialog > button { font-size: 40pt; background: #ff0000; \
                   border-radius: 0; }\n";
        let large = Theme::parse(css).unwrap();
        let mut power = Power::new(
            (PathBuf::new(), Vec::new()),
            Words::in_languages(&LOCK, &[]),
        );
        let acts = vec![Act::ShutDown, Act::Restart];
        power.told(Told::Offered(crate::power::Offered {
            acts,
            held: Vec::new(),
        }));
        let words = Words::in_languages(&LOCK, &[]);
        let ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let shown = Shown {
            time: "12:00",
            who: ("Someone", None),
            typed: ("", false),
            eye: (false, None),
            cursor: false,
            ways: &ways,
            shift: 0,
            share: 1.0,
            placed: 1.0,
            caps: None,
            layout: None,
            power: (Some(&power), (None, None), None),
        };
        let (width, height) = (640, 360);
        let mut text = Text::new();
        let laid = |theme: &Theme, text: &mut Text| {
            let (canvas, placed) = paint(theme, text, &shown, (width, height), Scale::ONE);
            let of = |power: bool| {
                placed
                    .iter()
                    .filter(move |(control, _)| matches!(control, Control::Power(_)) == power)
                    .map(|(_, area)| *area)
            };
            let buttons: Vec<Area> = of(true).collect();
            let eye = of(false).next().unwrap();
            (canvas, buttons, eye)
        };
        let (canvas, buttons, eye) = laid(&large, &mut text);
        assert_eq!(buttons.len(), 2, "{buttons:?}");
        let font = large.font(Part::LockButton, States::NONE);
        for (area, said) in buttons.iter().zip(["Shut down", "Restart"]) {
            let (_, top, _, tall) = *area;
            assert_eq!(tall, 66);
            assert_eq!(top.unsigned_abs() + tall + BOTTOM, height);
            drawn_whole(&mut text, &canvas, (*area, 0xffff_0000), (said, font));
        }
        let gap = |buttons: &[Area], eye: Area| buttons[0].1 - (eye.1 + eye.3.cast_signed());
        let (_, built_in, built_in_eye) = laid(&Theme::default(), &mut text);
        assert_eq!(gap(&buttons, eye), gap(&built_in, built_in_eye));
    }

    /// Asserts that `said`, in `font`, is drawn in `area` of `canvas`, whose
    /// ground is `ground`, whole: on as many rows as it is drawn alone, none
    /// of them the area's first or last.
    fn drawn_whole(
        text: &mut Text,
        canvas: &Canvas,
        (area, ground): (Area, u32),
        (said, font): (&str, &Font),
    ) {
        let (left, top, wide, tall) = area;
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let inked = |canvas: &Canvas, y: u32, ground: u32| {
            (left..left + wide).any(|x| canvas.at(x, y) != ground)
        };
        let rows: Vec<u32> = (top..top + tall)
            .filter(|y| inked(canvas, *y, ground))
            .collect();
        assert!(!rows.is_empty(), "{said}: no ink in {area:?}");
        assert!(rows[0] > top, "{said}: ink on the top row of {area:?}");
        assert!(
            rows[rows.len() - 1] < top + tall - 1,
            "{said}: ink on the foot of {area:?}"
        );
        let line = font.line();
        let mut alone = Canvas::new(left + wide, line * 3);
        let white = Color::rgb(255, 255, 255);
        let row = (left.cast_signed(), line.cast_signed(), wide, line);
        text.draw(&mut alone, said, row, white, font);
        let whole: Vec<u32> = (0..line * 3).filter(|y| inked(&alone, *y, 0)).collect();
        let whole = whole[whole.len() - 1] - whole[0] + 1;
        assert_eq!(rows[rows.len() - 1] - rows[0] + 1, whole, "{said}: cut");
    }

    #[test]
    fn the_layout_named_beside_the_field_is_whole_though_its_text_is_the_taller() {
        // At 60pt a line is 100 units, and the field, at the built-in size
        // of what is typed, 36: what names the layout is not cut to that,
        // and is in the middle of the field's height. The field is red, to
        // be found.
        let css = "lock > dialog { font-size: 60pt; }\n\
                   lock > dialog > input { font-size: 11pt; background: #ff0000; }\n";
        let theme = Theme::parse(css).unwrap();
        let (width, height) = (640, 900);
        let named = painted(&theme, Some("Jy"), (width, height));
        let unnamed = painted(&theme, None, (width, height));
        let beside = (width / 2 + FIELD.0 / 2)..width;
        let changed: Vec<u32> = (0..height)
            .filter(|y| beside.clone().any(|x| named.at(x, *y) != unnamed.at(x, *y)))
            .collect();
        let field: Vec<u32> = (0..height)
            .filter(|y| named.at(width / 2, *y) == 0xffff_0000)
            .collect();
        let (first, last) = (changed[0], changed[changed.len() - 1]);
        let (above, below) = (field[0], field[field.len() - 1]);
        // The same name in a row as tall as a line of its text, alone.
        let font = theme.font(Part::LockDialog, States::NONE);
        let mut alone = Canvas::new(width, height);
        let tall = font.line();
        let ink = Color::rgb(255, 255, 255);
        Text::new().draw(&mut alone, "Jy", (0, 100, width, tall), ink, font);
        let inked: Vec<u32> = (0..height)
            .filter(|y| (0..width).any(|x| alone.at(x, *y) != 0))
            .collect();
        let whole = inked[inked.len() - 1] - inked[0] + 1;
        let rows = last - first + 1;
        assert_eq!(rows, whole, "named whole, not cut");
        let (middle, named_middle) = (above + below, first + last);
        let off = middle.abs_diff(named_middle) / 2;
        assert!(off < whole / 4, "{off} rows off the field's middle");
    }

    #[test]
    fn the_initials_are_of_the_first_and_last_names_or_of_the_one() {
        assert_eq!(initials("Some Middle One"), "SO");
        assert_eq!(initials("  someone  "), "S");
        assert_eq!(initials("łukasz żak"), "ŁŻ");
        assert_eq!(initials(""), "");
    }
}
