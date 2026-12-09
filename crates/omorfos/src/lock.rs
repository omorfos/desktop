//! Locking the session, and knowing when the user is away.
//!
//! A screen locker is an ordinary client that asks for the session to be
//! locked and then shows a surface to unlock it with. What makes a lock
//! worth having is on this side: while it holds, nothing but that surface
//! may be seen or reached.
//!
//! That is kept true by doing it in as few places as possible, each of
//! which takes over completely:
//!
//! - drawing: [`Compositor::render`] draws the lock surface on black and
//!   returns before it looks at anything else;
//! - input: [`Compositor::input`] hands every event to
//!   [`Compositor::guarded_input`] and returns, so key bindings, the menu,
//!   drags and every window are never consulted; but for the one key bound
//!   to typing with the next layout, which changes how the password is
//!   typed and reaches nothing of the session (ADR 52);
//! - the keyboard: it is given to the lock surface, or to nothing; and
//!   as the lock goes, by a finger or by the password, it is held back
//!   as after a prompt that asks for a secret (ADR 48 and 52).
//!
//! The session stays locked if the locker dies. Only an unlock from the
//! locker that locked it, or a new locker taking over from a dead one,
//! changes that; and an unlock as the machine goes to sleep, or once it
//! has woken before the locker has acknowledged a configure sent on
//! waking, leaves it locked, for a locker started then to take (ADR 127).
//!
//! See `docs/adr/0014-idle-and-session-lock.md`.

use std::sync::Arc;
use std::sync::atomic::AtomicU64;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use omorfos_config::{Action, Forgotten, SLEPT, SleepWatch, monotonic_ms};

use smithay::backend::input::{Axis, ButtonState, KeyState};
use smithay::backend::renderer::buffer_dimensions;
use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::desktop::WindowSurfaceType;
use smithay::desktop::utils::under_from_surface_tree;
use smithay::input::keyboard::{FilterResult, Keycode, Keysym, KeysymHandle, ModifiersState};
use smithay::input::pointer::{AxisFrame, ButtonEvent};
use smithay::output::Output;
use smithay::reexports::wayland_protocols::ext::session_lock::v1::server::ext_session_lock_manager_v1::{
    self, ExtSessionLockManagerV1,
};
use smithay::reexports::wayland_protocols::ext::session_lock::v1::server::ext_session_lock_surface_v1::{
    self, ExtSessionLockSurfaceV1,
};
use smithay::reexports::wayland_protocols::ext::session_lock::v1::server::ext_session_lock_v1::{
    self, ExtSessionLockV1,
};
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_output::WlOutput;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{SERIAL_COUNTER, Serial};
use smithay::wayland::compositor::{
    self, BufferAssignment, SurfaceAttributes, get_parent, with_states,
};
use smithay::wayland::idle_inhibit::IdleInhibitHandler;
use smithay::reexports::wayland_protocols::ext::idle_notify::v1::server::ext_idle_notification_v1::{
    self, ExtIdleNotificationV1,
};
use smithay::reexports::wayland_protocols::ext::idle_notify::v1::server::ext_idle_notifier_v1::{
    self, ExtIdleNotifierV1,
};
use smithay::reexports::wayland_server::backend::ClientId;
use smithay::reexports::wayland_server::{
    Client, DataInit, Dispatch, DisplayHandle, GlobalDispatch, New, delegate_global_dispatch,
};
use smithay::wayland::idle_notify::{
    IdleNotificationUserData, IdleNotifierHandler, IdleNotifierState,
};
use smithay::wayland::viewporter::ViewportCachedState;
use smithay::delegate_idle_inhibit;

use crate::Input;
use crate::bridge::{self, Chord};
use crate::compositor::Compositor;
use crate::input::{Placed, virtual_terminal};
use crate::roles::{Asked, Roles};

/// Surface role for `ext-session-lock-v1` surfaces.
const LOCK_SURFACE_ROLE: &str = "ext_session_lock_surface_v1";

/// A lock on the session. While the compositor holds one, the session is
/// locked.
#[derive(Debug)]
pub(crate) struct Lock {
    /// The locker's hold on the session. The lock is its to release, and
    /// nobody else's while it lives. A session that came up locked is held
    /// by nobody until a locker takes it.
    by: Option<ExtSessionLockV1>,
    /// What the locker shows on each output, once it has something to
    /// show there.
    surfaces: Vec<GuardSurface>,
    /// Whether the locker has not yet been told `locked`, waiting for a
    /// frame without anything of the session in it to be shown on every
    /// output.
    unconfirmed: bool,
    /// Whether what the locker shows is covered, as the machine sleeps.
    veil: Veil,
}

impl Lock {
    /// Whether the locker has heard that the machine last woke, if it
    /// slept: it has acknowledged the configure one of its lock surfaces
    /// was sent on waking. What it asks after that, it asked knowing; what
    /// it asks before, it may have asked before the machine slept, its
    /// requests being handled in the order it made them (#375).
    fn heard_woken(&self) -> bool {
        match self.veil {
            Veil::Off => true,
            Veil::Covered { .. } => false,
            Veil::Lifting { .. } => self
                .surfaces
                .iter()
                .any(|entry| matches!(entry.woken, Woken::Acked | Woken::Answered)),
        }
    }
}

/// A lock surface held by the active locker on one output, together with
/// its configures and where it stands with the one sent on waking (#353).
#[derive(Debug)]
struct GuardSurface {
    output: Output,
    surface: WlSurface,
    protocol: ExtSessionLockSurfaceV1,
    /// Configures sent and not yet acknowledged: `(serial, (width, height))`.
    pending: Vec<(Serial, (u32, u32))>,
    /// The size last asked for that could not be sent, as the locker had
    /// [`MAX_PENDING_CONFIGURES`] unacknowledged: sent once it
    /// acknowledges one.
    unsent: Option<(u32, u32)>,
    /// The last configure acknowledged by the locker.
    acked: Option<(Serial, (u32, u32))>,
    /// Where it stands with the configure sent on waking.
    woken: Woken,
    /// Whether the commit being handled was found valid as the protocol
    /// asks (set in the pre-commit hook and taken by `lock_drawn`).
    valid: bool,
}

/// Where a lock surface stands with the configure it is sent as the
/// machine wakes: covered until it has answered it (#353).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Woken {
    /// Nothing is asked of it: shown as the veil allows.
    Answered,
    /// One is owed, not yet sent, as the locker has not acknowledged
    /// enough of those sent before.
    Owed,
    /// Sent with this serial, and not yet acknowledged.
    Sent(Serial),
    /// Acknowledged: the next valid commit of the lock surface answers it.
    Acked,
}

/// The most configures a lock surface is sent that it has not
/// acknowledged, so that one that acknowledges none cannot grow
/// `GuardSurface::pending` without bound. None sent is forgotten, as a
/// locker may acknowledge any of them; what is asked for beyond is sent,
/// as last asked, once it acknowledges one.
const MAX_PENDING_CONFIGURES: usize = 64;

impl GuardSurface {
    /// Asks for a configure of `size`, sent now unless
    /// [`MAX_PENDING_CONFIGURES`] are unacknowledged. Unless `force` is
    /// set, nothing is asked for if `size` is what was last asked for.
    fn configure(&mut self, size: (u32, u32), force: bool) -> Option<Serial> {
        let last = self.unsent.or_else(|| {
            let last = self.pending.last().or(self.acked.as_ref());
            last.map(|&(_, last)| last)
        });
        if !force && last == Some(size) {
            return None;
        }
        if self.pending.len() >= MAX_PENDING_CONFIGURES {
            self.unsent = Some(size);
            return None;
        }
        Some(self.send(size))
    }

    /// Sends a configure of `size`.
    fn send(&mut self, size: (u32, u32)) -> Serial {
        let serial = SERIAL_COUNTER.next_serial();
        self.pending.push((serial, size));
        self.protocol.configure(serial.into(), size.0, size.1);
        serial
    }

    /// Sends the configure of `size` that it is to answer on waking, or
    /// owes it until there is room.
    fn wake(&mut self, size: (u32, u32)) {
        self.woken = self.configure(size, true).map_or(Woken::Owed, Woken::Sent);
    }

    /// Acknowledges a pending configure `serial`, and those sent before it.
    /// Returns whether `serial` was among the pending configures.
    fn ack(&mut self, serial: Serial) -> bool {
        let Some(pos) = self.pending.iter().position(|&(s, _)| s == serial) else {
            return false;
        };
        let (_, size) = self.pending[pos];
        let acked = &self.pending[..=pos];
        if matches!(self.woken, Woken::Sent(need) if acked.iter().any(|&(sent, _)| sent == need)) {
            self.woken = Woken::Acked;
        }
        self.pending.drain(..=pos);
        self.acked = Some((serial, size));
        if let Some(size) = self.unsent.take() {
            let sent = self.send(size);
            if self.woken == Woken::Owed {
                self.woken = Woken::Sent(sent);
            }
        }
        true
    }
}

/// Whether `surface` already has a buffer attached (pending or committed).
fn has_buffer(surface: &WlSurface) -> bool {
    let pending = with_states(surface, |states| {
        let mut guard = states.cached_state.get::<SurfaceAttributes>();
        matches!(guard.pending().buffer, Some(BufferAssignment::NewBuffer(_)))
    });
    pending
        || with_renderer_surface_state(surface, |state| state.buffer().is_some()).unwrap_or(false)
}

/// Logical size of `buffer` on `surface`, honouring `wp_viewport` if set.
fn committed_size(
    viewport: &ViewportCachedState,
    attrs: &SurfaceAttributes,
    buffer: &WlBuffer,
) -> Option<(u32, u32)> {
    buffer_dimensions(buffer).map(|size| {
        let logical = viewport
            .size()
            .unwrap_or_else(|| size.to_logical(attrs.buffer_scale, attrs.buffer_transform.into()));
        (logical.w.unsigned_abs(), logical.h.unsigned_abs())
    })
}

/// Whether what the locker shows is covered with black, as it is while
/// the machine sleeps: what is on the screen as it goes to sleep is what
/// it shows again on waking, before the locker has drawn anew, and the
/// time among it would be wrong (ADR 127).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Veil {
    /// Not covered.
    Off,
    /// Covered: how long the machine had slept, since it started, when it
    /// was; and whether it has been shown so on every screen.
    Covered { slept: Duration, shown: bool },
    /// The machine has woken, a post-wake configure has been sent to every
    /// live lock surface, and each surface stays covered until it is
    /// committed after acknowledging its post-wake configure; and whether every
    /// screen still holds the black shown before sleep (#353).
    Lifting { shown: bool },
}

/// Reconstructs the full 64-bit monotonic millisecond timestamp of a
/// 32-bit input stamp `time` relative to `now`, picking the 32-bit wrap
/// closest to `now`.
fn unwrap_ms(time: u32, now: u64) -> u64 {
    let [a, b, c, d, ..] = now.to_le_bytes();
    let low = u32::from_le_bytes([a, b, c, d]);
    let delta = i64::from(time.wrapping_sub(low).cast_signed());
    now.saturating_add_signed(delta)
}

/// What is known of whether the user is there.
#[derive(Debug)]
pub(crate) struct Presence {
    /// Whether something on screen is asking for the session to stay awake.
    pub(crate) kept_awake: bool,
    /// Whether there has been input since the compositor was last brought
    /// up to date.
    pub(crate) stirred: bool,
    /// When the user was last known to be there.
    last_active: Option<Instant>,
    /// Whether the screens are to be on, and if not whether they are off.
    screens: Screens,
    /// Whether input has come since they were last not to be on, which
    /// wakes them as the compositor is next brought up to date: the first
    /// such input is the one that wakes them.
    pub(crate) woken: bool,
    /// The time away the session was last locked for, and the one the
    /// machine was last put to sleep for, each known by when the user was
    /// last there before it: each is done once a time away.
    locked_for: Option<Instant>,
    slept_for: Option<Instant>,
    /// The session kept awake, as the user asked, while it is.
    pub(crate) awake: Option<Awake>,
    /// Tracks how long the machine has slept since it started, and when a
    /// sleep was last noticed (monotonic milliseconds), so input stamped
    /// before a sleep is dropped while locked (#350).
    sleep: SleepWatch,
    woke_at: Option<u64>,
    /// Whether the machine is about to sleep, as `omorfos-session` says,
    /// until it says the machine has woken: an unlock meanwhile would have
    /// it sleep and wake unlocked, and leaves the session locked instead.
    machine: Machine,
}

/// Whether the machine is about to sleep, as `omorfos-session` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Machine {
    /// Awake, or nothing said.
    Awake,
    /// About to sleep, or asleep, until it is said to have woken: what
    /// says so says it again each time it starts, so that a word lost as
    /// it ended while the machine slept is not lost for good.
    GoingToSleep,
}

/// The session kept awake, as the user asked: whatever else is so, the
/// user is taken to be there.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Awake {
    /// For how long at most, from when it was asked.
    lasts: Option<Duration>,
    /// When it ends, once the compositor has been brought up to date since
    /// it was asked.
    until: Option<Instant>,
    /// When that is by the wall clock, in seconds since the Unix epoch, as
    /// programs are told it.
    said: Option<u64>,
}

impl Awake {
    /// Kept awake for `seconds` at most, or until asked again.
    pub(crate) fn asked(seconds: Option<u32>) -> Self {
        let lasts = seconds.map(|seconds| Duration::from_secs(u64::from(seconds)));
        let epoch = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default();
        Self {
            lasts,
            until: None,
            said: lasts.map(|lasts| (epoch + lasts).as_secs()),
        }
    }

    /// When it ends, if it does and has begun.
    pub(crate) const fn until(self) -> Option<Instant> {
        self.until
    }

    /// When it ends by the wall clock, if it does, as programs are told.
    pub(crate) const fn said(self) -> Option<u64> {
        self.said
    }
}

/// Whether the screens are on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Screens {
    /// They are to be on.
    On,
    /// They are to be off.
    ToBeOff,
    /// They are off: the backend has said it turned them off.
    Off,
}

impl Presence {
    /// How long the machine has slept since it started.
    fn asleep(&self) -> Duration {
        self.sleep.elapsed()
    }
}

impl Default for Presence {
    fn default() -> Self {
        Self {
            kept_awake: false,
            stirred: false,
            last_active: None,
            screens: Screens::On,
            woken: false,
            locked_for: None,
            slept_for: None,
            awake: None,
            sleep: SleepWatch::new(),
            woke_at: None,
            machine: Machine::Awake,
        }
    }
}

impl Compositor {
    /// Offers the `ext-session-lock-v1` global to clients outside a sandbox.
    pub(crate) fn register_session_lock(display: &DisplayHandle) {
        display.create_global::<Self, ExtSessionLockManagerV1, ()>(1, ());
    }

    /// Locks the session with nobody holding the lock, as a compositor
    /// started again while it was locked comes up: nothing of the session
    /// is shown or reached until a locker takes the lock and lets it go.
    pub(crate) fn come_up_locked(&mut self) {
        self.lock = Some(Lock {
            by: None,
            surfaces: Vec::new(),
            unconfirmed: false,
            veil: Veil::Off,
        });
    }

    /// Takes the machine to be awake, whatever was last said, as if it
    /// were said to have woken: what would say it woke has been given up
    /// on, and an unlock would otherwise be refused for good. The locker
    /// is sent the configure of a wake, which, once it has acknowledged
    /// it, lets it unlock (#375).
    pub(crate) fn take_as_awake(&mut self) {
        self.sleeping(false);
    }

    /// Whether the session is locked.
    #[must_use]
    pub const fn is_locked(&self) -> bool {
        self.lock.is_some()
    }

    /// Whether the session is locked with nobody holding the lock, as a
    /// compositor started again while it was locked comes up, and as a
    /// locker that ended leaves it.
    pub(crate) fn is_held_by_none(&self) -> bool {
        let lock = self.lock.as_ref();
        lock.is_some_and(|lock| lock.by.as_ref().is_none_or(|by| !by.is_alive()))
    }

    /// Whether the session is locked and the locker has been told so: a
    /// frame with nothing of the session in it has been shown on every
    /// output. Until then what was on the screen may still be.
    pub(crate) fn is_locked_for_certain(&self) -> bool {
        self.lock.as_ref().is_some_and(|lock| !lock.unconfirmed)
    }

    /// Whether what the locker shows is covered on every screen, as it is
    /// asked to be before the machine sleeps.
    pub(crate) fn is_veiled_for_certain(&self) -> bool {
        let lock = self.lock.as_ref();
        lock.is_some_and(|lock| matches!(lock.veil, Veil::Covered { shown: true, .. }))
    }

    /// Whether what the locker shows is covered on any screen.
    #[must_use]
    pub fn is_veiled(&self) -> bool {
        self.lock
            .as_ref()
            .is_some_and(|lock| lock.veil != Veil::Off)
    }

    /// Says that the machine is about to sleep, or has woken. About to
    /// sleep with the session locked, what the locker shows is covered on
    /// every screen; woken, each live lock surface is sent a fresh
    /// configure and stays covered until it is committed after
    /// acknowledging it (#353).
    pub(crate) fn sleeping(&mut self, sleeping: bool) {
        self.presence.machine = if sleeping {
            Machine::GoingToSleep
        } else {
            Machine::Awake
        };
        let Some(was) = self.lock.as_ref().map(|lock| lock.veil) else {
            return;
        };
        let all_blanked = self.presence.screens == Screens::Off
            || self.every_head().all(|head| head.blanked.get());
        let slept = self.presence.asleep();
        let next = match (sleeping, was) {
            (true, Veil::Off) => Veil::Covered {
                slept,
                shown: false,
            },
            (true, Veil::Lifting { shown }) => Veil::Covered {
                slept,
                shown: shown && all_blanked,
            },
            (false, Veil::Covered { shown, .. }) => Veil::Lifting { shown },
            (_, veil) => veil,
        };
        self.lock.iter_mut().for_each(|lock| lock.veil = next);
        // Shown covered once a frame drawn from now on has been shown on
        // every screen, as a lock is.
        if sleeping && matches!(next, Veil::Covered { shown: false, .. }) {
            for head in self.every_head() {
                head.blanked.set(false);
            }
        }
        match (was, next) {
            (Veil::Covered { .. }, Veil::Lifting { .. }) => self.wake_lock_surfaces(),
            (Veil::Lifting { .. }, Veil::Covered { .. }) => {
                // Putting the machine back to sleep clears any pending wake
                // ack so it cannot satisfy the next wake (#353).
                for entry in self.lock.iter_mut().flat_map(|lock| &mut lock.surfaces) {
                    entry.woken = Woken::Answered;
                }
            }
            _ => {}
        }
    }

    /// Notes that `surface` has committed, which, if it is a live lock
    /// surface itself and the commit was valid, either notices that the
    /// machine has woken (sending post-wake configures while keeping the
    /// cover down) or, once it has acknowledged its post-wake configure,
    /// answers it (#353). Whether the commit brought a new buffer does not
    /// matter: what is promised is an answer, not fresh pixels.
    pub(crate) fn lock_drawn(&mut self, surface: &WlSurface) {
        let asleep = self.presence.asleep();
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        let Some(entry) = lock
            .surfaces
            .iter_mut()
            .find(|entry| entry.surface == *surface)
        else {
            return;
        };
        if !std::mem::take(&mut entry.valid) {
            return;
        }
        match lock.veil {
            Veil::Covered {
                slept: before,
                shown,
            } if asleep >= before + SLEPT => {
                lock.veil = Veil::Lifting { shown };
                self.wake_lock_surfaces();
            }
            Veil::Lifting { .. } if entry.woken == Woken::Acked => {
                entry.woken = Woken::Answered;
                lock.veil = Veil::Lifting { shown: false };
                self.maybe_lift_veil();
            }
            Veil::Off | Veil::Covered { .. } | Veil::Lifting { .. } => {}
        }
    }

    /// Lifts `Veil::Lifting` to `Veil::Off` once at least one live lock
    /// surface exists and none still awaits a post-wake configure (#353).
    fn maybe_lift_veil(&mut self) {
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        if matches!(lock.veil, Veil::Lifting { .. })
            && lock.by.as_ref().is_some_and(Resource::is_alive)
            && !lock.surfaces.is_empty()
            && !lock
                .surfaces
                .iter()
                .any(|entry| entry.woken != Woken::Answered)
        {
            lock.veil = Veil::Off;
        }
    }

    /// Sends a fresh post-wake configure to every live lock surface and
    /// requires each to acknowledge it before a commit can uncover that
    /// surface (#353).
    fn wake_lock_surfaces(&mut self) {
        let sizes: Vec<(u32, u32)> = self
            .lock
            .iter()
            .flat_map(|lock| &lock.surfaces)
            .map(|entry| {
                let size = self.area_of(&entry.output).size;
                (size.w.unsigned_abs(), size.h.unsigned_abs())
            })
            .collect();
        for (entry, size) in self
            .lock
            .iter_mut()
            .flat_map(|lock| &mut lock.surfaces)
            .zip(sizes)
        {
            entry.wake(size);
        }
    }

    /// Has it take how long the machine has slept since it started from
    /// `asleep`, in milliseconds, in place of the clocks: a test's, as no
    /// test can put the machine to sleep.
    pub fn time_asleep_by(&mut self, asleep: Arc<AtomicU64>) {
        self.presence.sleep.set_clock(asleep);
    }

    /// Checks whether the machine has slept since the last check; if so,
    /// records the monotonic millisecond timestamp so lock-surface presses
    /// stamped at or before it are dropped (#350).
    pub(crate) fn check_sleep(&mut self) {
        if self.presence.sleep.slept() {
            self.presence.woke_at = Some(monotonic_ms());
        }
    }

    /// Whether a 32-bit monotonic millisecond input stamp `time` is at or
    /// before the last detected sleep, compared as full 64-bit stamps
    /// reconstructed relative to now (#350).
    pub(crate) fn before_wake(&self, time: u32) -> bool {
        self.presence
            .woke_at
            .is_some_and(|woke| unwrap_ms(time, monotonic_ms()) <= woke)
    }

    /// The surfaces the locker is showing, and the output each is on.
    fn lock_surfaces(&self) -> impl Iterator<Item = &GuardSurface> {
        self.lock.iter().flat_map(|lock| &lock.surfaces)
    }

    /// The surface the locker is showing on `output`, if the session is
    /// locked and it has one there.
    pub(crate) fn lock_surface_on(&self, output: &Output) -> Option<&WlSurface> {
        self.lock_surfaces()
            .find(|entry| entry.output == *output)
            .map(|entry| &entry.surface)
    }

    /// The surface to draw on `output` while locked: hidden while covered
    /// for sleep or while this surface still awaits its post-wake configure
    /// (#353).
    pub(crate) fn shown_lock_surface_on(&self, output: &Output) -> Option<&WlSurface> {
        self.lock
            .iter()
            .filter(|lock| !matches!(lock.veil, Veil::Covered { .. }))
            .flat_map(|lock| &lock.surfaces)
            .find(|entry| entry.output == *output && entry.woken == Woken::Answered)
            .map(|entry| &entry.surface)
    }

    /// Removes `surface` from the active lock surfaces when its `wl_surface`
    /// is destroyed, and rechecks whether the veil may lift.
    fn lock_surface_destroyed(&mut self, surface: &WlSurface) {
        self.lock
            .iter_mut()
            .for_each(|lock| lock.surfaces.retain(|entry| entry.surface != *surface));
        self.maybe_lift_veil();
    }

    /// The lock surface that has the keyboard: the one on the output the
    /// pointer is on, or failing that any there is.
    pub(crate) fn lock_focus(&self) -> Option<&WlSurface> {
        let here = self.pointer_head().map(|head| &head.output);
        here.and_then(|output| self.lock_surface_on(output))
            .or_else(|| self.lock_surfaces().next().map(|entry| &entry.surface))
    }

    /// Stops showing a lock surface on an output that has gone.
    pub(crate) fn forget_lock_surface(&mut self, output: &Output) {
        if let Some(lock) = &mut self.lock {
            lock.surfaces.retain(|entry| entry.output != *output);
        }
        self.maybe_lift_veil();
    }

    /// Handles input while the session is locked, or while a prompt asks
    /// for a secret over it. Everything goes to the lock surface or the
    /// prompt, or nowhere.
    ///
    /// The one thing still acted on is switching virtual terminal, which
    /// leads to a login prompt and not into the session.
    pub(crate) fn guarded_input(&mut self, event: Placed, time: u32) {
        match event {
            Placed::Key { code, pressed } => self.guarded_key(code, pressed, time),
            Placed::Motion { x, y } => {
                self.pointer_location = (x, y).into();
                if self.is_locked() {
                    self.point_at_lock(time);
                } else {
                    self.point_at_sealed(time);
                }
            }
            Placed::Button { button, pressed } => {
                // A press of the pointer on a prompt answers it, or chooses
                // where to type, which a key does not undo: on one with a
                // picture on it, which can be seen.
                if pressed && !self.is_locked() {
                    let now = self.clock();
                    let drawn = self.sealed_drawn();
                    self.withholding.typed(drawn, now);
                }
                let state = if pressed {
                    ButtonState::Pressed
                } else {
                    ButtonState::Released
                };
                let pointer = self.pointer.clone();
                let event = ButtonEvent {
                    serial: SERIAL_COUNTER.next_serial(),
                    time,
                    button,
                    state,
                };
                pointer.button(self, &event);
                pointer.frame(self);
            }
            Placed::Scroll {
                horizontal,
                vertical,
            } => {
                let frame = AxisFrame::new(time)
                    .value(Axis::Horizontal, horizontal)
                    .value(Axis::Vertical, vertical);
                let pointer = self.pointer.clone();
                pointer.axis(self, frame);
                pointer.frame(self);
            }
            // Nothing a gesture does is done behind a lock or a prompt.
            Placed::Gesture(_) => {}
        }
    }

    fn guarded_key(&mut self, code: Keycode, pressed: bool, time: u32) {
        let keyboard = self.keyboard.clone();
        // What is typed now is the user's secret. The only grab of the
        // keyboard there is, is an input method's, and it is let go of
        // rather than shown the secret; it grabs again when next it is
        // asked to type, once the session is open.
        if keyboard.is_grabbed() {
            keyboard.unset_grab(self);
        }
        let state = if pressed {
            KeyState::Pressed
        } else {
            KeyState::Released
        };
        let serial = SERIAL_COUNTER.next_serial();
        let taken = keyboard.input(self, code, state, serial, time, |compositor, held, key| {
            // A key whose press was taken before the guard went up, such as
            // an arrow handed on as Home or End, is let go of the same way,
            // or its stand-in stays held in the keyboard after the unlock
            // (#332).
            if !pressed && compositor.forget_taken(code) {
                return FilterResult::Intercept(false);
            }
            // The key for the next layout is acted on behind the lock, the
            // one binding that is: a password in another layout than the
            // one typed with cannot be typed without it, and it reaches
            // nothing of the session (#180, finding 9). The lock screen
            // does not see the key, nor its going up.
            if pressed && compositor.is_locked() && compositor.next_layout_key(held, &key) {
                compositor.taken.suppressed.push(code);
                return FilterResult::Intercept(true);
            }
            // Enter and Escape answer a prompt; any other key is more of
            // what is being typed into it. Behind a lock they are the lock
            // screen's, and answer nothing: the compositor cannot see its
            // field, so the lock is never taken as answered (ADR 52). Nor
            // do they answer a prompt with no picture on it yet, which
            // nobody has seen to answer.
            if pressed && !compositor.is_locked() {
                let sym = key.modified_sym();
                let answer = matches!(sym, Keysym::Return | Keysym::KP_Enter | Keysym::Escape)
                    && compositor.sealed_drawn();
                let now = compositor.clock();
                compositor.withholding.typed(answer, now);
            }
            match virtual_terminal(key.modified_sym()) {
                Some(terminal) => {
                    if pressed {
                        compositor.terminal_wanted = Some(terminal);
                    }
                    FilterResult::Intercept(false)
                }
                None => FilterResult::Forward,
            }
        });
        if let Some((handed, pressed)) = self.taken.handing.take() {
            self.hand_on(handed, pressed, serial, time);
        }
        // Once the keyboard has done with the key, as a binding is acted
        // on.
        if taken == Some(true) {
            self.next_layout();
        }
    }

    /// Whether `key`, going down with `held`, is the one bound, alone, to
    /// typing with the next layout: read as a binding is, by the first
    /// layout that writes in Latin letters, and never a modifier, which no
    /// binding is acted on by.
    fn next_layout_key(&self, held: &ModifiersState, key: &KeysymHandle<'_>) -> bool {
        let keysym = key
            .raw_latin_sym_or_raw_current_sym()
            .unwrap_or(key.modified_sym());
        let chord = Chord {
            modifiers: bridge::modifiers(held),
            keysym: keysym.raw(),
        };
        !keysym.is_modifier_key() && self.bindings.bound(&chord) == Some(&Action::NextLayout)
    }

    /// Points the pointer at the lock surface on the output it is on, if it
    /// is over it, and at nothing otherwise.
    fn point_at_lock(&mut self, time: u32) {
        let head = self.head_at(self.pointer_location);
        let focus = head.and_then(|head| {
            let surface = self.lock_surface_on(&head.output)?;
            let origin = head.area().loc;
            let all = WindowSurfaceType::ALL;
            under_from_surface_tree(surface, self.pointer_location, origin, all)
        });
        let focus = focus.map(|(surface, origin)| (surface, origin.to_f64()));
        self.move_pointer(focus, time);
    }

    /// Tells each lock surface how large its output is, which is the size
    /// it has to be.
    pub(crate) fn configure_lock_surfaces(&mut self) {
        let sizes: Vec<(u32, u32)> = self
            .lock
            .iter()
            .flat_map(|lock| &lock.surfaces)
            .map(|entry| {
                let size = self.area_of(&entry.output).size;
                (size.w.unsigned_abs(), size.h.unsigned_abs())
            })
            .collect();
        for (entry, size) in self
            .lock
            .iter_mut()
            .flat_map(|lock| &mut lock.surfaces)
            .zip(sizes)
        {
            entry.configure(size, false);
        }
    }

    /// Tells the locker that the session is locked, if it has not been told
    /// and a frame showing nothing of the session has been drawn on every
    /// output since it asked, and none was then refused, or every screen
    /// is off; and says the locker is covered, by as much, once it was
    /// asked to be.
    pub(crate) fn confirm_lock(&mut self) {
        // A screen that mirrors another shows the session as much as that
        // one does; one that is off shows nothing.
        let mirrors = self.aside.mirrors.iter().map(|mirror| &mirror.head);
        let shown = self.heads.iter().chain(mirrors);
        let blanked = shown.into_iter().all(|head| head.blanked.get());
        if !blanked && self.presence.screens != Screens::Off {
            return;
        }
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        if std::mem::take(&mut lock.unconfirmed) {
            lock.by.iter().for_each(ExtSessionLockV1::locked);
        }
        // Covered, likewise, once a frame of black has been shown.
        if let Veil::Covered { slept, .. } = lock.veil {
            lock.veil = Veil::Covered { slept, shown: true };
        }
    }

    /// Works out whether something on screen is asking for the session not
    /// to go idle, and says so to those waiting for it to.
    ///
    /// A window that is not shown has no say, and while the session is
    /// locked nothing of it is shown.
    pub(crate) fn update_idle_inhibition(&mut self) {
        self.inhibitors.retain(Resource::is_alive);
        let shown = |surface: &WlSurface| {
            let mut root = surface.clone();
            while let Some(parent) = get_parent(&root) {
                root = parent;
            }
            self.is_shown(&root)
        };
        // As the user asked, or a program by way of what speaks for it.
        let asked = self.presence.awake.is_some() || self.kept_from().idle;
        let inhibited = !self.is_locked() && (asked || self.inhibitors.iter().any(shown));
        self.presence.kept_awake = inhibited;
        self.idle.set_is_inhibited(inhibited);
    }

    /// Says that the screens are off, as [`Compositor::screens_on`] asked,
    /// which a backend that drives screens says once it has turned them
    /// off. A screen that is off shows nothing of the session, so a lock
    /// asked for meanwhile is as good as shown, and the locker is told so
    /// without waiting for a frame that will not be drawn until the user
    /// is back.
    pub fn screens_turned_off(&mut self) {
        if self.presence.screens == Screens::ToBeOff {
            self.presence.screens = Screens::Off;
        }
    }

    /// Says that the last frame drawn for `output` was not shown, as when
    /// the card refused it, so that a locked frame drawn there does not
    /// count as showing nothing of the session: what the screen shows is
    /// what it showed before. The next frame that is drawn counts again.
    pub fn not_shown(&mut self, output: &Output) {
        let mirrors = self.aside.mirrors.iter().map(|mirror| &mirror.head);
        let shown = self.heads.iter().chain(mirrors);
        for head in shown.filter(|head| head.output == *output) {
            head.blanked.set(false);
        }
    }

    /// Whether the screens are to be on. They are turned off once there has
    /// been no input for as long as the configuration says, and on again at
    /// the next. A backend that drives screens acts on this each turn.
    #[must_use]
    pub fn screens_on(&self) -> bool {
        self.presence.screens == Screens::On
    }

    /// When the user was last known to be there, if they have been.
    pub(crate) const fn last_active(&self) -> Option<Instant> {
        self.presence.last_active
    }

    /// When the screens are due to go off: the configured time after the
    /// user was last there, if a time is configured.
    pub(crate) fn screens_off_at(&self) -> Option<Instant> {
        let after = u64::from(self.config().general.idle.screen_off);
        let since = self.presence.last_active.filter(|_| after > 0);
        since.map(|since| since + Duration::from_secs(after))
    }

    /// Keeps the session awake, for `seconds` at most if they are given, as
    /// the user asks; or, if it is kept awake already, lets it go.
    pub(crate) fn stay_awake(&mut self, seconds: Option<u32>) {
        let was = self.presence.awake.take();
        if was.is_none() {
            self.presence.awake = Some(Awake::asked(seconds));
        }
    }

    /// When the session is to be locked, and when the machine put to sleep,
    /// for the user being away: the configured times after they were last
    /// there, where times are configured and it has not been done yet.
    pub(crate) fn away_at(&self) -> [Option<Instant>; 2] {
        let idle = self.config().general.idle;
        let since = self.presence.last_active;
        let at = |after: u32, done: Option<Instant>| {
            let since = since.filter(|since| after > 0 && done != Some(*since));
            since.map(|since| since + Duration::from_secs(u64::from(after)))
        };
        // What a program asks to be kept from sleeping, as music being
        // played does, is kept so even while the session is locked.
        let sleep = at(idle.sleep, self.presence.slept_for).filter(|_| !self.kept_from().sleep);
        [at(idle.lock, self.presence.locked_for), sleep]
    }

    /// Locks the session, and puts the machine to sleep, once the user has
    /// been away for as long as the configuration says, as of `now`. Each
    /// is done once a time away; the session is not locked again if it is
    /// locked already.
    fn act_on_absence(&mut self, now: Instant) {
        let [lock, sleep] = self.away_at().map(|at| at.is_some_and(|at| at <= now));
        let away = self.presence.last_active;
        if lock {
            self.presence.locked_for = away;
            if !self.is_locked() {
                self.start_locker();
            }
        }
        if sleep {
            self.presence.slept_for = away;
            // Asked as the menu asks it, of what speaks to logind, which
            // has the session locked before the machine sleeps.
            self.ask_session(&["sleep"]);
        }
    }

    /// Notes whether the user is there as of `now`, and settles whether the
    /// screens are on. Something being watched counts as the user being
    /// there, as it does for the session going idle.
    pub(crate) fn rest_or_wake(&mut self, now: Instant) {
        let presence = &mut self.presence;
        // Kept awake for a while, it is from now on that it lasts, and
        // once that is over it is not kept so any longer.
        if let Some(awake) = presence.awake.as_mut() {
            awake.until = awake.until.or(awake.lasts.map(|lasts| now + lasts));
        }
        let over = presence
            .awake
            .and_then(|awake| awake.until)
            .is_some_and(|until| until <= now);
        if over {
            presence.awake = None;
        }
        let here = std::mem::take(&mut presence.stirred) || presence.kept_awake;
        if here || presence.last_active.is_none() {
            presence.last_active = Some(now);
        }
        let on = self.screens_off_at().is_none_or(|at| now < at);
        self.presence.screens = match (on, self.presence.screens) {
            (true, _) => Screens::On,
            (false, Screens::Off) => Screens::Off,
            (false, _) => Screens::ToBeOff,
        };
        // Once they are on, the next time they are off is woken anew.
        self.presence.woken &= self.presence.screens != Screens::On;
        self.act_on_absence(now);
    }
    /// Handles a client's request to lock the session.
    fn lock_requested(&mut self, lock: ExtSessionLockV1) {
        // Locking is for the program that was started to: any other could
        // lock the user out, or show what only looks like a lock.
        let client = lock.client();
        if !Self::roles(client.as_ref()).has(Roles::LOCK) {
            self.refuse(client.as_ref(), Asked::Lock);
            lock.finished();
            return;
        }
        let held = |held: &Lock| held.by.as_ref().is_some_and(Resource::is_alive);
        if self.lock.as_ref().is_some_and(held) {
            // Somebody holds the lock.
            lock.finished();
            return;
        }
        // Nothing half done survives into, or out of, a locked session,
        // nor "About", nor the question whether to leave.
        self.menu = None;
        self.cards.about.asked = None;
        self.cards.leave.asked = None;
        // Nor what was typed in the launcher, which may be private.
        self.forget_typed();
        self.drag = None;
        for head in self.every_head() {
            head.blanked.set(false);
        }
        // Taking over a lock nobody holds as the machine sleeps, what it
        // draws is covered as what the one before drew was.
        let veil = self.lock.as_ref().map_or(Veil::Off, |lock| lock.veil);
        self.lock = Some(Lock {
            by: Some(lock),
            surfaces: Vec::new(),
            unconfirmed: true,
            veil,
        });
        // The keyboard and pointer leave whatever had them at once, not
        // when the session is next brought up to date: input handled in
        // between would otherwise still be the application's.
        let keyboard = self.keyboard.clone();
        keyboard.set_focus(self, None, SERIAL_COUNTER.next_serial());
        self.point_at_lock(0);
        // What the configuration names is forgotten now that the session is
        // locked, so that a machine left locked has no key to use.
        let named = self
            .config()
            .general
            .lock
            .forget
            .iter()
            .map(|forgotten| match forgotten {
                Forgotten::Ssh => "ssh",
                Forgotten::Gpg => "gpg",
            });
        let forget: Vec<&str> = ["forget"].into_iter().chain(named).collect();
        if forget.len() > 1 {
            self.ask_session(&forget);
        }
    }

    /// Unlocks the session and restores pointer focus to the desktop.
    fn unlock(&mut self) {
        // Unlocked as the machine goes to sleep, after `omorfos-session`
        // has let the sleep go, it could sleep before anything locked it
        // again, and wake unlocked (#355). So it stays locked, held by
        // nobody, as when a locker dies, covered as it was, and a locker is
        // started to take it; unless none is set, which could never
        // unlock it. Until it is said to have woken, and the locker has
        // heard so: an unlock made as the lid closed, with a password
        // whose right answer was being taken in then, may be handled only
        // once it is open again (#375).
        let locker = self.config().general.locker.command().is_some();
        let going = self.presence.machine == Machine::GoingToSleep;
        let unheard = self.lock.as_ref().is_some_and(|lock| !lock.heard_woken());
        if let Some(lock) = self.lock.as_mut().filter(|_| (going || unheard) && locker) {
            lock.by = None;
            lock.surfaces.clear();
            self.start_locker();
            return;
        }
        self.lock = None;
        // Whatever a launcher ended as the session locked kept on its way
        // out is forgotten too, before anyone can open it again (ADR 122).
        self.forget_typed();
        // An application may have asked for a drag while the session was
        // locked. It did not get one.
        self.menu = None;
        self.drag = None;
        // Whatever is under the pointer finds out that it is.
        let at = self.pointer_location;
        self.input(Input::Motion { x: at.x, y: at.y }, 0);
    }

    /// Creates a lock surface for `lock` on `output`, validating the
    /// protocol preconditions and sending its initial configure.
    fn get_lock_surface(
        &mut self,
        lock: &ExtSessionLockV1,
        id: New<ExtSessionLockSurfaceV1>,
        surface: &WlSurface,
        output: &WlOutput,
        init: &mut DataInit<'_, Self>,
    ) {
        let had_role = compositor::get_role(surface).is_some();
        if compositor::give_role(surface, LOCK_SURFACE_ROLE).is_err() || had_role {
            lock.post_error(
                ext_session_lock_v1::Error::Role,
                "surface already has a role",
            );
            return;
        }
        if has_buffer(surface) {
            lock.post_error(
                ext_session_lock_v1::Error::AlreadyConstructed,
                "surface already has a buffer attached",
            );
            return;
        }
        let standing = Output::from_resource(output)
            .and_then(|output| self.head(&output).map(|head| (output, head.area().size)));
        let Some((held, (output, size))) = self
            .lock
            .as_mut()
            .filter(|held| held.by.as_ref() == Some(lock))
            .zip(standing)
        else {
            // Only the active locker's surface on a standing output is ever
            // shown; refused locks and non-standing outputs keep an inert object.
            init.init(id, ());
            return;
        };
        if held.surfaces.iter().any(|entry| entry.output == output) {
            lock.post_error(
                ext_session_lock_v1::Error::DuplicateOutput,
                "output already has a lock surface",
            );
            return;
        }
        let protocol = init.init(id, ());
        let size = (size.w.unsigned_abs(), size.h.unsigned_abs());
        compositor::add_pre_commit_hook::<Self, _>(surface, |compositor, _dh, surface| {
            compositor.validate_lock_commit(surface);
        });
        compositor::add_destruction_hook::<Self, _>(surface, |compositor, surface| {
            compositor.lock_surface_destroyed(surface);
        });
        let mut entry = GuardSurface {
            output,
            surface: surface.clone(),
            protocol,
            pending: Vec::new(),
            unsent: None,
            acked: None,
            woken: Woken::Answered,
            valid: false,
        };
        // Its first configure is, once the machine has woken and before what
        // is covered is shown again, the one it answers.
        if matches!(held.veil, Veil::Lifting { .. }) {
            entry.wake(size);
        } else {
            entry.configure(size, true);
        }
        held.surfaces.push(entry);
    }

    /// Validates a pending commit on a lock surface per `ext-session-lock-v1`
    /// and marks whether it was valid.
    fn validate_lock_commit(&mut self, surface: &WlSurface) {
        let Some(entry) = self
            .lock
            .iter_mut()
            .flat_map(|lock| &mut lock.surfaces)
            .find(|entry| entry.surface == *surface)
        else {
            return;
        };
        let Some((_, expected)) = entry.acked else {
            entry.protocol.post_error(
                ext_session_lock_surface_v1::Error::CommitBeforeFirstAck,
                "committed before the first ack_configure",
            );
            return;
        };
        let current =
            with_renderer_surface_state(surface, |state| state.buffer().cloned()).flatten();
        let check = with_states(surface, |states| {
            let mut guard = states.cached_state.get::<SurfaceAttributes>();
            let attrs = guard.pending();
            let mut viewport = states.cached_state.get::<ViewportCachedState>();
            let viewport = viewport.pending();
            match (attrs.buffer.as_ref(), current.as_deref()) {
                (Some(BufferAssignment::Removed), _) | (None, None) => Err((
                    ext_session_lock_surface_v1::Error::NullBuffer,
                    "lock surface has no buffer attached",
                )),
                // The buffer it had, kept, is an answer as much as a new
                // one, as long as it is still the size acknowledged.
                (Some(BufferAssignment::NewBuffer(buffer)), _) | (None, Some(buffer)) => {
                    if committed_size(viewport, attrs, buffer) == Some(expected) {
                        Ok(())
                    } else {
                        Err((
                            ext_session_lock_surface_v1::Error::DimensionsMismatch,
                            "lock surface dimensions do not match acked configure",
                        ))
                    }
                }
            }
        });
        match check {
            Ok(()) => entry.valid = true,
            Err((error, message)) => entry.protocol.post_error(error, message),
        }
    }

    /// Handles `ext_session_lock_surface_v1::ack_configure`.
    fn ack_lock_configure(&mut self, protocol: &ExtSessionLockSurfaceV1, serial: Serial) {
        let Some(entry) = self
            .lock
            .iter_mut()
            .flat_map(|lock| &mut lock.surfaces)
            .find(|entry| entry.protocol == *protocol)
        else {
            return;
        };
        if !entry.ack(serial) {
            protocol.post_error(
                ext_session_lock_surface_v1::Error::InvalidSerial,
                "wrong configure serial",
            );
        }
    }
}

impl IdleNotifierHandler for Compositor {
    fn idle_notifier_state(&mut self) -> &mut IdleNotifierState<Self> {
        &mut self.idle
    }
}

/// The most notifications of idleness a program may hold at once: more than
/// any asks for, and few enough that one cannot have every key and every
/// move of the pointer set as many timers again as it likes.
const MOST_IDLE: usize = 16;

/// The least time a program in a sandbox is told of the user having been
/// away after, in milliseconds. Told after less, it would be told the
/// moment each key is let go of, in whatever window has the keyboard: when
/// someone types, which is enough to guess at what. A minute is still soon
/// enough for a program to say its user is away (ADR 37).
const LEAST_IDLE_IN_A_SANDBOX: u32 = 60_000;

/// `request`, asking to be told after no less than `least` milliseconds,
/// if it asks to be told of idleness at all.
fn no_sooner(request: ext_idle_notifier_v1::Request, least: u32) -> ext_idle_notifier_v1::Request {
    use ext_idle_notifier_v1::Request;
    match request {
        Request::GetIdleNotification { id, timeout, seat } => Request::GetIdleNotification {
            id,
            timeout: timeout.max(least),
            seat,
        },
        Request::GetInputIdleNotification { id, timeout, seat } => {
            Request::GetInputIdleNotification {
                id,
                timeout: timeout.max(least),
                seat,
            }
        }
        request => request,
    }
}

/// A notification of idleness asked for past the most: it is made, as the
/// protocol has it, and never says anything.
#[derive(Debug)]
pub(crate) struct Unanswered;

impl Dispatch<ExtIdleNotifierV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        client: &Client,
        notifier: &ExtIdleNotifierV1,
        request: ext_idle_notifier_v1::Request,
        data: &(),
        display: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let held = state
            .idle_asked
            .get(&client.id())
            .copied()
            .unwrap_or_default();
        let room = held < MOST_IDLE;
        match request {
            ext_idle_notifier_v1::Request::GetIdleNotification { id, .. }
            | ext_idle_notifier_v1::Request::GetInputIdleNotification { id, .. }
                if !room =>
            {
                init.init(id, Unanswered);
            }
            request => {
                if !matches!(request, ext_idle_notifier_v1::Request::Destroy) {
                    *state.idle_asked.entry(client.id()).or_default() += 1;
                }
                let least = if Self::outside(client) {
                    0
                } else {
                    LEAST_IDLE_IN_A_SANDBOX
                };
                let request = no_sooner(request, least);
                <IdleNotifierState<Self> as Dispatch<ExtIdleNotifierV1, (), Self>>::request(
                    state, client, notifier, request, data, display, init,
                );
            }
        }
    }
}

impl Dispatch<ExtIdleNotificationV1, IdleNotificationUserData> for Compositor {
    fn request(
        state: &mut Self,
        client: &Client,
        notification: &ExtIdleNotificationV1,
        request: ext_idle_notification_v1::Request,
        data: &IdleNotificationUserData,
        display: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        <IdleNotifierState<Self> as Dispatch<
            ExtIdleNotificationV1,
            IdleNotificationUserData,
            Self,
        >>::request(state, client, notification, request, data, display, init);
    }

    fn destroyed(
        state: &mut Self,
        client: ClientId,
        notification: &ExtIdleNotificationV1,
        data: &IdleNotificationUserData,
    ) {
        let left = state.idle_asked.get_mut(&client).map(|asked| {
            *asked = asked.saturating_sub(1);
            *asked
        });
        if left == Some(0) {
            state.idle_asked.remove(&client);
        }
        <IdleNotifierState<Self> as Dispatch<
            ExtIdleNotificationV1,
            IdleNotificationUserData,
            Self,
        >>::destroyed(state, client, notification, data);
    }
}

impl Dispatch<ExtIdleNotificationV1, Unanswered> for Compositor {
    fn request(
        _: &mut Self,
        _: &Client,
        _: &ExtIdleNotificationV1,
        _: ext_idle_notification_v1::Request,
        _: &Unanswered,
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        // Its one request is to be destroyed, which needs nothing done.
    }
}

delegate_global_dispatch!(Compositor: [ExtIdleNotifierV1: ()] => IdleNotifierState<Compositor>);

impl IdleInhibitHandler for Compositor {
    fn inhibit(&mut self, surface: WlSurface) {
        self.inhibitors.push(surface);
    }

    fn uninhibit(&mut self, surface: WlSurface) {
        self.inhibitors.retain(|inhibitor| *inhibitor != surface);
    }
}

impl GlobalDispatch<ExtSessionLockManagerV1, ()> for Compositor {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        resource: New<ExtSessionLockManagerV1>,
        (): &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(resource, ());
    }

    fn can_view(client: Client, (): &()) -> bool {
        Self::outside(&client)
    }
}

impl Dispatch<ExtSessionLockManagerV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        _: &ExtSessionLockManagerV1,
        request: ext_session_lock_manager_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let ext_session_lock_manager_v1::Request::Lock { id } = request {
            let lock = init.init(id, ());
            state.lock_requested(lock);
        }
    }
}

impl Dispatch<ExtSessionLockV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        lock: &ExtSessionLockV1,
        request: ext_session_lock_v1::Request,
        (): &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        let confirmed_holder = state
            .lock
            .as_ref()
            .is_some_and(|held| !held.unconfirmed && held.by.as_ref() == Some(lock));
        match request {
            ext_session_lock_v1::Request::GetLockSurface {
                id,
                surface,
                output,
            } => state.get_lock_surface(lock, id, &surface, &output, init),
            ext_session_lock_v1::Request::UnlockAndDestroy => {
                if confirmed_holder {
                    state.unlock();
                } else {
                    lock.post_error(
                        ext_session_lock_v1::Error::InvalidUnlock,
                        "this lock does not hold the session, or has not been told it is locked",
                    );
                }
            }
            ext_session_lock_v1::Request::Destroy | _ => {
                if confirmed_holder {
                    lock.post_error(
                        ext_session_lock_v1::Error::InvalidDestroy,
                        "cannot destroy session lock while holding the lock",
                    );
                }
            }
        }
    }
}

impl Dispatch<ExtSessionLockSurfaceV1, ()> for Compositor {
    fn request(
        state: &mut Self,
        _: &Client,
        protocol: &ExtSessionLockSurfaceV1,
        request: ext_session_lock_surface_v1::Request,
        (): &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        if let ext_session_lock_surface_v1::Request::AckConfigure { serial } = request {
            state.ack_lock_configure(protocol, Serial::from(serial));
        }
    }

    fn destroyed(state: &mut Self, _: ClientId, protocol: &ExtSessionLockSurfaceV1, (): &()) {
        state
            .lock
            .iter_mut()
            .for_each(|lock| lock.surfaces.retain(|entry| entry.protocol != *protocol));
        state.maybe_lift_veil();
    }
}
delegate_idle_inhibit!(Compositor);

#[cfg(test)]
mod tests {
    use super::*;
    use smithay::reexports::wayland_server::{Display, backend::ObjectId};

    #[test]
    fn a_matching_viewport_cannot_supply_dimensions_for_an_unreadable_buffer() {
        let display = Display::<()>::new().unwrap();
        let buffer = WlBuffer::from_id(&display.handle(), ObjectId::null()).unwrap();
        let viewport = ViewportCachedState {
            src: None,
            dst: Some((800, 600).into()),
        };

        assert_eq!(
            committed_size(&viewport, &SurfaceAttributes::default(), &buffer),
            None
        );
    }

    #[test]
    fn u32_stamps_are_rebuilt_as_u64_across_wrap_around_and_long_uptime() {
        let now = 50_000_000_u64;
        assert_eq!(unwrap_ms(49_999_500, now), 49_999_500);
        assert_eq!(unwrap_ms(50_000_000, now), 50_000_000);
        assert_eq!(unwrap_ms(50_000_500, now), 50_000_500);

        // Just past the 32-bit millisecond wrap (49.7 days).
        let wrapped = u64::from(u32::MAX) + 5;
        assert_eq!(unwrap_ms(u32::MAX - 495, wrapped), wrapped - 500);
        assert_eq!(unwrap_ms(14, wrapped), wrapped + 10);

        // 30 days after a sleep, a current stamp still compares greater
        // than the wake stamp rather than wrapping behind it.
        let woke = wrapped;
        let thirty_days = 30_u64 * 24 * 60 * 60 * 1000;
        let later = woke + thirty_days;
        let [a, b, c, d, ..] = later.to_le_bytes();
        let stamp = u32::from_le_bytes([a, b, c, d]);
        assert_eq!(unwrap_ms(stamp, later), later);
        assert!(unwrap_ms(stamp, later) > woke);
    }
}
