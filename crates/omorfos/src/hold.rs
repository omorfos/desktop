//! The compositor under `omorfos-hold`, which holds the session while the
//! compositor is started again (ADR 60).
//!
//! The holder hands the compositor the socket programs connect to, and
//! tells it what the compositor before it left: whether the session was
//! locked, which number its X server had, and whether what starts with the
//! session has been started already. The compositor says back, as each
//! changes, what the next one would need to be told.

use std::io::Write;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::{Duration, Instant};

use omorfos_ipc::hold::{self, Told, Word};
use omorfos_ipc::relay::{self, Hand};
use smithay::backend::renderer::sync::SyncPoint;
use smithay::input::keyboard::Layout;
use smithay::output::Output;

use crate::compositor::{Compositor, Drawn};
use crate::presentation::Feedback;

/// How long a compositor under a relay waits, at most, to be told that
/// what the relay kept for it is ready before it shows the session. The
/// relay makes it all again in a few turns of the two; one that does not
/// say so, as one started before it could, is waited for no longer.
const CATCHING_UP: Duration = Duration::from_secs(1);

/// Whether the session is shown, by a compositor under a relay that may be
/// making again for it what it kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Showing {
    /// Not yet, and not yet waited for.
    Waiting,
    /// Not until the relay says it is ready, or this passes.
    Until(Instant),
    /// It is.
    Shown,
}

/// The holder, as the compositor knows it.
#[derive(Debug)]
pub(crate) struct Holder {
    /// The compositor's end of the connection the holder started it with.
    connection: UnixStream,
    told: Told,
    /// What the holder knows, from having been told it or from what it
    /// told.
    said: Said,
    /// Whether the compositor is ending to be started again, and if so
    /// whether as its new version though the session is in use.
    stepping_down: Option<bool>,
    showing: Showing,
    /// The graphics card the compositor before left the screens showing
    /// what it drew on, until it is taken.
    before: Option<OwnedFd>,
}

/// What the holder knows of the session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Said {
    up: bool,
    /// Whether the session has been shown.
    shown: bool,
    locked: bool,
    display: Option<u32>,
    /// The place of the keyboard's layout typed with among those
    /// configured.
    layout: u32,
    stepping_down: Option<bool>,
}

impl Said {
    /// The words that tell one who knows `self` what is now so.
    fn words_for(self, now: Self) -> impl Iterator<Item = Word> {
        let up = (now.up && !self.up).then_some(Word::Up);
        let shown = (now.shown && !self.shown).then_some(Word::Shown);
        let lock = if now.locked {
            Word::Locked
        } else {
            Word::Unlocked
        };
        let locked = (now.locked != self.locked).then_some(lock);
        let display = now.display.filter(|_| now.display != self.display);
        let layout = (now.layout != self.layout).then_some(Word::Layout(now.layout));
        let stepping = now.stepping_down.filter(|_| self.stepping_down.is_none());
        // Said first, for a holder that does not know it to step down still.
        let updated = stepping
            .filter(|regardless| *regardless)
            .map(|_| Word::Updated);
        let stepping = stepping.map(|_| Word::SteppingDown);
        [
            up,
            shown,
            locked,
            display.map(Word::Display),
            layout,
            updated,
            stepping,
        ]
        .into_iter()
        .flatten()
    }
}

impl Compositor {
    /// Takes up what the holder handed over: `connection` to it, what it
    /// was `told`, the `socket` programs connect to, which it serves, and
    /// the `card` the screens show what the compositor before drew on, if
    /// they do.
    pub(crate) fn take_up_holder(
        &mut self,
        connection: UnixStream,
        told: Told,
        socket: &Path,
        card: Option<OwnedFd>,
    ) -> std::io::Result<()> {
        // A socket handed over has a name, which programs are told, and
        // the IPC socket is beside it, named after it.
        let name = socket.file_name().unwrap_or_default();
        let directory = socket.parent().unwrap_or(socket);
        self.set_socket_name(name);
        let ipc = omorfos_ipc::socket_path(None, Some(directory.as_os_str()), Some(name));
        let listened = ipc.into_iter().try_for_each(|path| self.listen_ipc(path));
        listened.map(|()| {
            let Told {
                again,
                relayed,
                locked,
                older,
                layout,
                ..
            } = told;
            // The first is typed with until another is chosen.
            let said = Said {
                up: false,
                shown: false,
                locked: told.locked,
                display: told.display,
                layout: layout.unwrap_or(0),
                stepping_down: None,
            };
            self.holder = Some(Holder {
                connection,
                told,
                said,
                stepping_down: None,
                // A session shown before the relay has made again what it
                // kept would be shown without it, the panel and the
                // wallpaper missing for a moment, as a blink.
                showing: if relayed {
                    Showing::Waiting
                } else {
                    Showing::Shown
                },
                before: card,
            });
            // Started again on a session in use, as after the compositor
            // before ended unasked, whoever was typing goes on: into a box
            // that asked for a password, which may not be up again yet, or
            // not at all. What is typed goes nowhere until half a second
            // has gone by with no key, as after a box withdrawn (ADR 48),
            // counted from when the session is first shown.
            if again {
                self.withholding.hold();
            }
            if older {
                let older = self.words.say("older", &[]);
                self.problems.push(older);
            }
            if let Some(layout) = layout {
                self.type_with(layout);
            }
            // A session that was locked is locked before anything of it
            // could be drawn, and the locker started to unlock it: under a
            // relay, once it has handed over what it kept, unless the
            // locker was among it.
            if locked {
                self.come_up_locked();
                if !relayed {
                    self.start_locker();
                }
            }
        })
    }

    /// Whether this compositor was started after another in the same
    /// login, which started what starts with the session: it is not to
    /// be started twice.
    #[must_use]
    pub fn started_again(&self) -> bool {
        self.holder.as_ref().is_some_and(|holder| holder.told.again)
    }

    /// Whether the compositor is ending to be started again, rather than
    /// ending the session.
    #[must_use]
    pub fn stepping_down(&self) -> bool {
        let holder = self.holder.as_ref();
        holder.is_some_and(|holder| holder.stepping_down.is_some())
    }

    /// The graphics card the compositor before handed over as it stepped
    /// down, open, with the screens showing what it drew on it, if it did;
    /// once. The screens are to be taken as they are, and the card kept
    /// open until each shows what this one draws: closed, it takes what it
    /// shows with it (ADR 62).
    pub fn take_screens_before(&mut self) -> Option<OwnedFd> {
        self.holder.as_mut().and_then(|holder| holder.before.take())
    }

    /// Hands the holder `card`, the graphics card the screens show what was
    /// drawn on, as the compositor steps down, for the holder to keep it
    /// open and hand it to the next, which takes the screens as they are
    /// (ADR 62). Nothing, unless it is stepping down under a holder.
    pub fn hand_screens(&self, card: BorrowedFd<'_>) {
        let holder = self.holder.as_ref();
        let holder = holder.filter(|holder| holder.stepping_down.is_some());
        // What cannot be handed is not: the screens go dark, as before.
        let _ = holder.map(|holder| hold::give(&holder.connection, &Word::Showing.line(), &[card]));
    }

    /// The number the holder says the session's X server had, which the
    /// next is to have.
    pub(crate) fn held_display(&self) -> Option<u32> {
        self.holder.as_ref().and_then(|holder| holder.told.display)
    }

    /// Ends the compositor to be started again by the holder, without
    /// asking the programs in the session to end first: they are the
    /// session's, which goes on. With no holder there is nothing to start
    /// it again, and it is refused.
    pub(crate) fn restart_compositor(&mut self) {
        self.step_down(false);
    }

    /// Ends the compositor to be started again by the holder, as its new
    /// version where one is installed, telling it the next is to say so if
    /// that is `regardless` of the session being in use.
    pub(crate) fn step_down(&mut self, regardless: bool) {
        // Where the pointer is is said only with another change until now.
        self.tell_relay(true);
        if let Some(holder) = self.holder.as_mut() {
            holder.stepping_down = Some(regardless);
            self.running = false;
            // Before any program's connection closes, which the relay would
            // otherwise take for each being let go of, unless its own closes
            // soon after (ADR 61).
            let relay = self.autostarted.parts.relay.as_ref();
            let _ = relay.map(|relay| relay::send(relay.as_fd(), &Hand::Going, &[]));
        } else {
            let said = self.words.say("not-held", &[]);
            self.refused.say(&said);
        }
    }

    /// Whether the session is shown: not while it is kept from the screens
    /// until what a relay kept for this compositor has been made again.
    pub(crate) fn showing(&self) -> bool {
        let holder = self.holder.as_ref();
        holder.is_none_or(|holder| holder.showing == Showing::Shown)
    }

    /// What drawing `output` comes to while the session is kept from the
    /// screens, as it is until what a relay kept for this compositor has
    /// been made again: nothing, so the screen goes on showing what it did,
    /// and the damage tracker knows nothing has been drawn.
    pub(crate) fn hidden(&self, output: &Output) -> Option<Drawn> {
        let holder = self.holder.as_ref();
        holder
            .filter(|holder| holder.showing != Showing::Shown)
            .map(|_| Drawn {
                damage: None,
                sync: SyncPoint::signaled(),
                feedback: Feedback::none(output),
            })
    }

    /// Takes in that the relay has made again all it kept for this
    /// compositor: the session is shown.
    pub fn relay_ready(&mut self) {
        // Shown in this turn, the keyboard held back as the session was is
        // held back from it: the turn may come long after the last, whose
        // time it was held back from (ADR 48).
        self.hold_until_shown();
        // A relay is handed over only by the holder.
        let holder = self.holder.iter_mut();
        holder.for_each(|holder| holder.showing = Showing::Shown);
    }

    /// Holds the keyboard back, started again, until the session is shown:
    /// the half second it is held back for is counted from then, as what
    /// typing would reach is not seen until it is (ADR 48).
    pub(crate) fn hold_until_shown(&mut self) {
        if self.started_again() && !self.showing() {
            self.withholding.hold();
        }
    }

    /// Shows the session as of `now` if the relay has been waited for as
    /// long as it may be.
    pub(crate) fn wait_for_relay(&mut self, now: Instant) {
        if let Some(holder) = self.holder.as_mut() {
            holder.showing = match holder.showing {
                Showing::Waiting => Showing::Until(now + CATCHING_UP),
                Showing::Until(by) if by <= now => Showing::Shown,
                showing => showing,
            };
        }
    }

    /// When the session is shown though the relay has not said it is
    /// ready, while it is waited for.
    pub(crate) fn shown_by(&self) -> Option<Instant> {
        match self.holder.as_ref()?.showing {
            Showing::Until(by) => Some(by),
            Showing::Waiting | Showing::Shown => None,
        }
    }

    /// Says, as of `now`, that the compositor before took up this new
    /// version though the session was in use, if the holder said so, once.
    pub(crate) fn say_if_updated(&mut self, now: Instant) {
        let holder = self.holder.as_mut();
        if holder.is_some_and(|holder| std::mem::take(&mut holder.told.updated)) {
            let updated = self.words.say("updated", &[]);
            self.happened(&updated, now);
        }
    }

    /// Types with the keyboard's layout in the place `layout` among those
    /// configured, as the compositor before did, if there is one there:
    /// the configuration may have changed since.
    fn type_with(&mut self, layout: u32) {
        let keyboard = self.keyboard.clone();
        keyboard.with_xkb_state(self, |mut context| {
            let xkb = context.xkb().lock();
            let known = xkb.is_ok_and(|xkb| xkb.layouts().any(|known| known == Layout(layout)));
            if known {
                context.set_layout(Layout(layout));
            }
        });
    }

    /// The place of the keyboard's layout typed with among those
    /// configured.
    fn typed_with(&mut self) -> Option<u32> {
        let keyboard = self.keyboard.clone();
        keyboard.with_xkb_state(self, |context| {
            let xkb = context.xkb().lock();
            xkb.ok().map(|xkb| xkb.active_layout().0)
        })
    }

    /// Tells the holder what has changed since it was last told.
    pub(crate) fn tell_holder(&mut self) {
        let locked = self.is_locked();
        let display = self.x11_number();
        let shown = self.showing();
        let layout = self.holder.is_some().then(|| self.typed_with()).flatten();
        let Some(holder) = self.holder.as_mut() else {
            return;
        };
        let now = Said {
            up: true,
            shown,
            locked,
            display,
            layout: layout.unwrap_or(holder.said.layout),
            stepping_down: holder.stepping_down,
        };
        // What cannot be said is not said: a holder that does not read is
        // one that has gone, and the session with it.
        for word in holder.said.words_for(now) {
            let _ = (&holder.connection).write_all(word.line().as_bytes());
        }
        holder.said = now;
    }
}
