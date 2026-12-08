//! The keyboard held back from everything, or from all but a prompt that
//! asks for a secret, as a prompt or the lock screen goes: who has the
//! keyboard, decided in one step for each key, press of the pointer and
//! turn of the compositor, by one machine.
//!
//! A prompt that asks for a secret goes when the user answers it, and also
//! when what asked gives up, as polkit does when the program that asked
//! ends its request; the lock screen goes when a finger or a security key
//! says yes as readily as when the password does. Then whoever is typing
//! goes on typing the secret, and Enter, into whatever would have the
//! keyboard next. So the keyboard is held back from everything until every
//! key is up and [`HELD_BACK`] has gone by with none pressed, or until the
//! pointer is pressed where the user means to type next; and keys that
//! stay down [`STUCK`] long are let go of, to nothing. See
//! `docs/adr/0048-asking-for-a-secret.md` and
//! `docs/adr/0052-the-lock-screen.md`.

use std::time::Duration;

use smithay::input::keyboard::Keycode;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;

/// How long the keyboard is held back from everything once a prompt that
/// asked for a secret has gone without being answered, or the lock screen
/// has gone, after the last key went down or up, with none down: as long as
/// browsers keep a question from being answered by what was meant for
/// something else.
pub(crate) const HELD_BACK: Duration = Duration::from_millis(500);

/// How long an answer to a prompt that asks for a secret counts for: a
/// prompt that goes longer than this after it was last answered goes
/// unanswered. A prompt asked again after a wrong password stays up, and
/// what asked may give up while the next is being typed (ADR 48).
pub(crate) const ANSWER_LASTS: Duration = Duration::from_secs(1);

/// How long the same keys may be down while the keyboard is held back from
/// everything before they are let go of, to nothing, and the keyboard
/// handed back: something lying on a key is not to hold it back for good
/// (#180).
pub(crate) const STUCK: Duration = Duration::from_secs(5);

/// How many keys are kept room for, down or let go of, without allocating:
/// more than are ever held at once.
const KEYS: usize = 16;

/// How many prompts up besides the active one are kept room for without
/// allocating.
const PROMPTS: usize = 4;

/// What has the keyboard to itself, as it is now: the lock screen, or a
/// prompt that asks for a secret, known by `P`, its surface.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Guard<P> {
    /// The lock screen, whichever locker shows it and whichever of its
    /// surfaces has the keyboard.
    Lock,
    /// A prompt that asks for a secret.
    Prompt(P),
}

/// What was last seen to have the keyboard to itself, and what is known
/// of it.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Up<P> {
    /// The lock screen.
    Lock,
    /// A prompt that asks for a secret.
    Prompt {
        /// Which prompt it is.
        id: P,
        /// Whether it has been given the keyboard: one that only waited
        /// was typed nothing into, and its going holds nothing back.
        has: bool,
        /// When it was last answered, by Enter, Escape or a press of the
        /// pointer, by the input's clock, if the last thing done to it was
        /// an answer.
        answered: Option<Duration>,
    },
}

/// Whether the keyboard is held back, and from what.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Phase {
    /// It is not.
    Free,
    /// From everything, or with `all` not, from all but a prompt that asks
    /// for a secret, until every key is up and [`HELD_BACK`] has gone by
    /// with none pressed, `since` the later of the hold's start and the
    /// last change in which keys are down.
    Half {
        /// Whether a prompt is held back from too.
        all: bool,
        /// When the half second, or the five seconds of keys down, count
        /// from.
        since: Duration,
    },
    /// From everything until every key is up, the keys down being typed
    /// into something gone; `since` as for [`Phase::Half`].
    KeysUp {
        /// When the five seconds of keys down count from.
        since: Duration,
        /// Whether a prompt waits for the keys to be up that was put up as
        /// the keyboard was held back for half a second, as one typed into
        /// went unanswered or a session taken over was not yet shown: if it
        /// goes before it has the keyboard, the half second is owed still,
        /// and the hold is [`Phase::Half`] again (#354). A press of the
        /// pointer ends that half second, as it ends any.
        owed: bool,
    },
}

/// What is so as a key, a press of the pointer or a turn comes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Facts<'a, P> {
    /// What has the keyboard to itself now, if anything does.
    pub(crate) up_now: Option<Guard<P>>,
    /// The other prompts that ask for a secret up besides the one in `up_now`,
    /// as on another screen.
    pub(crate) others: &'a [P],
    /// Whether the session, taken over from a compositor before, is not
    /// yet shown.
    pub(crate) unshown: bool,
}

/// What becomes of a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// It goes where it would, to whatever has the keyboard; and whether
    /// that changed with it, as a prompt is seen gone, so that it is to be
    /// given out anew first.
    Given {
        /// Whether what is to have the keyboard changed.
        moved: bool,
    },
    /// It reaches nothing: no binding and no program; and whether what is
    /// to have the keyboard changed with it, as with the last key up of
    /// those it was held back for, so that it is to be given out anew.
    Withheld {
        /// Whether what is to have the keyboard changed.
        moved: bool,
    },
    /// It was let go of already, and is nobody's, its repeats and its
    /// going up alike.
    Dropped,
}

/// What a turn decided.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Turned {
    /// Whether what is to have the keyboard changed.
    pub(crate) moved: bool,
    /// How many keys down were let go of, to nothing, as they had been
    /// down too long: the last of those [`Withholding::lend_forgotten`]
    /// lends.
    pub(crate) let_go: usize,
}

/// What is to have the keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Holder {
    /// The lock screen.
    Lock,
    /// The prompt that asks for a secret.
    Prompt,
    /// Whatever of the session would have it.
    Session,
    /// Nothing: it is held back.
    Nothing,
}

/// The keyboard held back, as one machine. Behind a lock it is never held
/// back: the keys are the lock screen's.
#[derive(Debug, Clone)]
pub(crate) struct Withholding<P = WlSurface> {
    /// What was last seen to have the keyboard to itself.
    up: Option<Up<P>>,
    /// Whether it is held back, and from what.
    phase: Phase,
    /// The keys down, as the machine has been told of them.
    down: Vec<Keycode>,
    /// The keys let go of, to nothing, while still down, as they had been
    /// down too long: their going up is nobody's.
    forgotten: Vec<Keycode>,
    /// Whether the session is being taken over from a compositor before,
    /// whose user may have been typing a secret as it went, and has not
    /// been shown yet: the half second counts from when it is.
    coming_up: bool,
    /// The other prompts that were up besides the prompt with the keyboard
    /// when a key was pressed into it, and are still up: if it goes and one
    /// of them is up next, that one was up already rather than put up in its
    /// place, and the rest of the secret is not to reach it (#333).
    beside: Vec<P>,
}

impl<P> Default for Withholding<P> {
    fn default() -> Self {
        Self {
            up: None,
            phase: Phase::Free,
            down: Vec::with_capacity(KEYS),
            forgotten: Vec::with_capacity(KEYS),
            coming_up: false,
            beside: Vec::with_capacity(PROMPTS),
        }
    }
}

impl<P: Clone + PartialEq> Withholding<P> {
    /// Takes in that the session is taken over from a compositor before,
    /// and not yet shown: the keyboard is held back from everything, but a
    /// prompt put up meanwhile, from the step in which it is first shown.
    pub(crate) const fn take_over(&mut self) {
        self.coming_up = true;
    }

    /// Takes in a key pressed in the prompt that asks for a secret, or a
    /// press of the pointer on it, at `now`, by the input's clock: `answer`
    /// if it answers it.
    pub(crate) fn typed(&mut self, answer: bool, now: Duration) {
        if let Some(Up::Prompt { answered, .. }) = &mut self.up {
            *answered = answer.then_some(now);
        }
    }

    /// What is to have the keyboard.
    pub(crate) const fn holder(&self) -> Holder {
        match (&self.up, self.phase) {
            (Some(Up::Lock), _) => Holder::Lock,
            (Some(Up::Prompt { .. }), Phase::Free | Phase::Half { all: false, .. }) => {
                Holder::Prompt
            }
            (Some(Up::Prompt { .. }), Phase::Half { all: true, .. } | Phase::KeysUp { .. }) => {
                Holder::Nothing
            }
            (None, Phase::Free) => Holder::Session,
            (None, Phase::Half { .. } | Phase::KeysUp { .. }) => Holder::Nothing,
        }
    }

    /// While nothing has the keyboard, when the hold counts from: the
    /// phases in which it is held back from what would have it, and only
    /// those.
    const fn held_since(&mut self) -> Option<&mut Duration> {
        match (&self.up, &mut self.phase) {
            (Some(Up::Lock), _)
            | (Some(Up::Prompt { .. }), Phase::Free | Phase::Half { all: false, .. })
            | (None, Phase::Free) => None,
            (
                Some(Up::Prompt { .. }),
                Phase::Half { all: true, since } | Phase::KeysUp { since, .. },
            )
            | (None, Phase::Half { since, .. } | Phase::KeysUp { since, .. }) => Some(since),
        }
    }

    /// When a turn is next to end the hold, by the compositor's clock: half
    /// a second after `since` with no key down; five seconds after with a
    /// key down that nothing has; and never while the session is not yet
    /// shown, or nothing is held back.
    pub(crate) fn ends(&self) -> Option<Duration> {
        let since = match self.phase {
            _ if self.coming_up => None,
            Phase::Free => None,
            Phase::Half { since, .. } | Phase::KeysUp { since, .. } => Some(since),
        };
        let after = if self.down.is_empty() {
            Some(HELD_BACK)
        } else {
            (self.holder() == Holder::Nothing).then_some(STUCK)
        };
        since.zip(after).map(|(since, after)| since + after)
    }

    /// Lends the keys let go of, to nothing, while still down, the last
    /// [`Turned::let_go`] of them by the turn that let go of them, for the
    /// keyboard to be told they are up: to be given back, by
    /// [`Withholding::give_back_forgotten`], with the room kept for them.
    pub(crate) fn lend_forgotten(&mut self) -> Vec<Keycode> {
        std::mem::take(&mut self.forgotten)
    }

    /// Takes back the keys [`Withholding::lend_forgotten`] lent.
    pub(crate) fn give_back_forgotten(&mut self, forgotten: Vec<Keycode>) {
        self.forgotten = forgotten;
    }

    /// Takes in `code` going down, or repeating, or going up, if `pressed`
    /// is not, at `now`, by the compositor's clock, with `facts` as they
    /// are: first a session taken over, then what has the keyboard to
    /// itself if that changed, as a screen unplugged between turns takes a
    /// prompt with it, then the key; and says what becomes of it. A key
    /// let go of already takes in nothing: it is nobody's.
    pub(crate) fn key(
        &mut self,
        code: Keycode,
        pressed: bool,
        facts: Facts<'_, P>,
        now: Duration,
    ) -> Verdict {
        if let Some(at) = self.forgotten.iter().position(|kept| *kept == code) {
            if !pressed {
                self.forgotten.swap_remove(at);
            }
            return Verdict::Dropped;
        }
        let before = self.holder();
        self.come_up(facts.up_now == Some(Guard::Lock), facts.unshown, now);
        let seen = self.observe(facts.up_now, facts.others, now);
        let was_down = self.down.contains(&code);
        if pressed && !was_down {
            self.down.push(code);
            if self.holder() == Holder::Prompt {
                for other in facts.others {
                    if !self.beside.contains(other) {
                        self.beside.push(other.clone());
                    }
                }
            }
        } else if !pressed {
            self.down.retain(|kept| *kept != code);
        }
        // Only a change in which keys are down puts the end off, so that a
        // key lying on the keyboard, repeating, is still let go of in time,
        // and one said to go up that was not down changes nothing.
        let changed = pressed != was_down;
        let Some(since) = self.held_since() else {
            return Verdict::Given {
                moved: self.settled(before) || seen,
            };
        };
        if changed {
            *since = now;
        }
        // Every key up, it is over; but a session taken over and not yet
        // shown is held back still, as it was.
        if matches!(self.phase, Phase::KeysUp { .. }) && self.down.is_empty() {
            self.phase = if self.coming_up {
                Phase::Half {
                    all: false,
                    since: now,
                }
            } else {
                Phase::Free
            };
        }
        Verdict::Withheld {
            moved: self.settled(before) || seen,
        }
    }

    /// Takes in a press of the pointer at `now`, with `facts` as they are:
    /// the half second is over; but keys down that nothing has hold the
    /// keyboard back until they are up, and a press never takes it from
    /// what has it, as a prompt typed into; and nothing while the session
    /// is unshown. Whether what is to have the keyboard changed.
    pub(crate) fn click(&mut self, facts: Facts<'_, P>, now: Duration) -> bool {
        let before = self.holder();
        let unshown = facts.unshown;
        self.come_up(facts.up_now == Some(Guard::Lock), unshown, now);
        let seen = self.observe(facts.up_now, facts.others, now);
        let had = self.holder() != Holder::Nothing;
        // A press ends the half second owed for a prompt waiting in place
        // of one gone, as it would have without it.
        if let Phase::KeysUp { since, owed: true } = self.phase
            && !unshown
        {
            self.phase = Phase::KeysUp { since, owed: false };
        }
        if let Phase::Half { since, .. } = self.phase
            && !unshown
        {
            self.phase = if self.down.is_empty() || had {
                Phase::Free
            } else {
                Phase::KeysUp { since, owed: false }
            };
        }
        self.settled(before) || seen
    }

    /// Takes in the compositor's turn at `now`, with `facts` as they are:
    /// first a session taken over, then what has the keyboard to itself if
    /// that changed, then the hold's end if it is due, keys down let go
    /// of, to nothing, if that is why.
    pub(crate) fn turn(&mut self, facts: Facts<'_, P>, now: Duration) -> Turned {
        let before = self.holder();
        self.come_up(facts.up_now == Some(Guard::Lock), facts.unshown, now);
        let changed = self.observe(facts.up_now, facts.others, now);
        let due = self.ends().is_some_and(|ends| now >= ends);
        let let_go = if due { self.down.len() } else { 0 };
        if due {
            self.forgotten.append(&mut self.down);
            self.phase = Phase::Free;
        }
        let moved = self.settled(before);
        Turned {
            moved: changed || moved,
            let_go,
        }
    }

    /// Holds a session taken over back from the step it is first shown in,
    /// at `now`, while it is `unshown` or as it is first shown; but not
    /// behind a `lock`, where the keys are its, and never less than it is:
    /// from a prompt too, or until keys typed before it was put up are up.
    const fn come_up(&mut self, lock: bool, unshown: bool, now: Duration) {
        if self.coming_up {
            if !lock {
                self.phase = match self.phase {
                    Phase::KeysUp { owed, .. } => Phase::KeysUp { since: now, owed },
                    Phase::Half { all, .. } => Phase::Half { all, since: now },
                    Phase::Free => Phase::Half {
                        all: false,
                        since: now,
                    },
                };
            }
            self.coming_up = unshown;
        }
    }

    /// Takes in that what is to have the keyboard is what it now is, a
    /// prompt that is having been given it: whether that differs from what
    /// it was `before`.
    fn settled(&mut self, before: Holder) -> bool {
        let holder = self.holder();
        if let Some(Up::Prompt { has, .. }) = &mut self.up {
            *has |= holder == Holder::Prompt;
        }
        holder != before
    }

    /// Takes in what has the keyboard to itself now, `up_now`, and which
    /// `others` are up besides it, at `now`: whether it changed.
    fn observe(&mut self, up_now: Option<Guard<P>>, others: &[P], now: Duration) -> bool {
        let same = match (&self.up, &up_now) {
            (None, None) | (Some(Up::Lock), Some(Guard::Lock)) => true,
            (Some(Up::Prompt { id, .. }), Some(Guard::Prompt(now_up))) => id == now_up,
            _ => false,
        };
        if same {
            // A prompt that went while this one stayed up is no longer up
            // beside it.
            self.beside.retain(|kept| others.contains(kept));
            return false;
        }
        let down = !self.down.is_empty();
        let was_beside = match &up_now {
            Some(Guard::Prompt(id)) => self.beside.contains(id),
            _ => false,
        };
        self.beside.clear();
        match self.up.take() {
            // However it was unlocked: the compositor cannot see the lock
            // screen's field, and never takes it as answered.
            Some(Up::Lock) => {
                self.phase = Phase::Half {
                    all: true,
                    since: now,
                }
            }
            Some(Up::Prompt {
                has: true,
                answered,
                ..
            }) => {
                let answered = answered.is_some_and(|at| now <= at + ANSWER_LASTS);
                if !answered {
                    self.phase = Phase::Half {
                        all: false,
                        since: now,
                    };
                } else if down {
                    self.phase = Phase::KeysUp {
                        since: now,
                        owed: false,
                    };
                }
            }
            // One that only waited was typed nothing into; but if it was
            // put up as the keyboard was held back for half a second, that
            // half second is owed still.
            Some(Up::Prompt { has: false, .. }) => {
                if let Phase::KeysUp { since, owed: true } = self.phase {
                    self.phase = Phase::Half { all: false, since };
                }
            }
            None => {}
        }
        match up_now {
            Some(Guard::Lock) => {
                self.phase = Phase::Free;
                self.up = Some(Up::Lock);
            }
            Some(Guard::Prompt(id)) => {
                // A prompt put up after one gone, or as a session is taken
                // over, has the keyboard, but not while keys typed
                // elsewhere are down; nor while the lock screen's going
                // holds it back from everything.
                // As a session is taken over its half second goes on, the
                // prompt having the keyboard meanwhile. But one up already
                // as the one gone was typed into is not put up in its
                // place: it waits, as one put up as the lock screen goes
                // does, and the rest of the secret reaches nothing.
                if let Phase::Half { all: false, since } = self.phase {
                    if was_beside {
                        self.phase = Phase::Half { all: true, since };
                    } else if down {
                        self.phase = Phase::KeysUp { since, owed: true };
                    } else if !self.coming_up {
                        self.phase = Phase::Free;
                    }
                }
                self.up = Some(Up::Prompt {
                    id,
                    has: false,
                    answered: None,
                });
            }
            None => {}
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use std::fmt::Write as _;

    use super::*;

    /// What happens, for the machine to take in, in these tests.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Event {
        /// A key goes down, or repeats, or goes up.
        Key { code: Keycode, pressed: bool },
        /// A button of the pointer is pressed.
        Click,
        /// The compositor takes its turn.
        Turn,
    }

    /// What a step decided: what becomes of the event, whether what is to
    /// have the keyboard changed, and how many keys were let go of.
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    struct Done {
        verdict: &'static str,
        moved: bool,
        let_go: usize,
    }

    impl Withholding<u8> {
        /// Takes `event` in at `now`, with `facts` as they are, by what
        /// takes it in: a key and a press take in only whether the session
        /// is unshown.
        fn step(&mut self, event: Event, facts: Facts<'_, u8>, now: Duration) -> Done {
            let (verdict, moved, let_go) = match event {
                Event::Key { code, pressed } => match self.key(code, pressed, facts, now) {
                    Verdict::Given { moved } => ("given", moved, 0),
                    Verdict::Withheld { moved } => ("withheld", moved, 0),
                    Verdict::Dropped => ("dropped", false, 0),
                },
                Event::Click => ("given", self.click(facts, now), 0),
                Event::Turn => {
                    let turned = self.turn(facts, now);
                    ("given", turned.moved, turned.let_go)
                }
            };
            Done {
                verdict,
                moved,
                let_go,
            }
        }
    }

    /// The machine, its prompts known by a number.
    type Machine = Withholding<u8>;

    /// Keys, as a keyboard's codes.
    const A: Keycode = Keycode::new(38);
    const B: Keycode = Keycode::new(56);
    const C: Keycode = Keycode::new(54);
    /// A key let go of, to nothing, before.
    const F: Keycode = Keycode::new(41);

    /// When each state's hold began, and its last change in keys down.
    const SINCE: Duration = Duration::from_millis(1000);

    const fn ms(millis: u64) -> Duration {
        Duration::from_millis(millis)
    }

    /// The facts with `up_now`, the session shown.
    const fn facts(up_now: Option<Guard<u8>>) -> Facts<'static, u8> {
        Facts {
            up_now,
            others: &[],
            unshown: false,
        }
    }

    /// A second prompt up beside the first in the state-machine walk.
    const BESIDE: [u8; 1] = [2];

    /// The name of a key, in what is written of a state.
    fn named(code: Keycode) -> &'static str {
        const NAMES: [(Keycode, &str); 4] = [(A, "A"), (B, "B"), (C, "C"), (F, "F")];
        let named = NAMES.iter().find(|(key, _)| *key == code);
        named.map_or("?", |(_, name)| name)
    }

    /// The whole of `machine`, written short: what is up, the phase, the
    /// keys down, the keys forgotten, and whether a session is coming up.
    fn written(machine: &Machine) -> String {
        let mut said = String::new();
        let _ = match &machine.up {
            None => write!(said, "-"),
            Some(Up::Lock) => write!(said, "lock"),
            Some(Up::Prompt { id, has, answered }) => {
                let has = if *has { "+" } else { "" };
                let answered = answered.map_or(String::new(), |at| format!("@{}", at.as_millis()));
                write!(said, "P{id}{has}{answered}")
            }
        };
        let _ = match machine.phase {
            Phase::Free => write!(said, " free"),
            Phase::Half { all, since } => {
                let all = if all { "all" } else { "half" };
                write!(said, " {all}@{}", since.as_millis())
            }
            Phase::KeysUp { since, owed } => {
                let owed = if owed { "-owed" } else { "" };
                write!(said, " up{owed}@{}", since.as_millis())
            }
        };
        let keys = |codes: &[Keycode]| codes.iter().map(|code| named(*code)).collect::<String>();
        let _ = write!(said, " [{}]", keys(&machine.down));
        if !machine.forgotten.is_empty() {
            let _ = write!(said, " f[{}]", keys(&machine.forgotten));
        }
        if machine.coming_up {
            said.push_str(" coming");
        }
        if !machine.beside.is_empty() {
            said.push_str(" beside");
        }
        said
    }

    /// Each state of the table, a class of its own.
    #[derive(Debug, Clone, Copy)]
    enum St {
        Free,
        FreeA,
        Half,
        HalfA,
        All,
        AllA,
        UpA,
        UpAB,
        Lock,
        LockA,
        Had,
        HadA,
        AnsweredA,
        Waits,
        WaitsA,
        HadHalf,
        Coming,
    }

    /// Each event of the table, a class of its own.
    #[derive(Debug, Clone, Copy)]
    enum Ev {
        PressC,
        RepeatA,
        LastUpA,
        UpAOfAB,
        ForgottenUpF,
        UpCNotDown,
        Click,
        Turn499,
        Turn500,
        Turn1000,
        Turn5000,
        ToNone,
        ToP2,
        ToLock,
        TurnUnshown,
        ClickUnshown,
        TurnShown,
    }

    /// A machine as it is in `state`, and what has the keyboard to itself
    /// there. Each has F forgotten, let go of before.
    fn state(name: St) -> (Machine, Option<Guard<u8>>) {
        let prompt = |has, answered| Up::Prompt {
            id: 1,
            has,
            answered,
        };
        let keys_up = |owed| Phase::KeysUp { since: SINCE, owed };
        let (up, phase, down, coming_up): (_, _, &[Keycode], _) = match name {
            St::Free => (None, Phase::Free, &[], false),
            St::FreeA => (None, Phase::Free, &[A], false),
            St::Half => (
                None,
                Phase::Half {
                    all: false,
                    since: SINCE,
                },
                &[],
                false,
            ),
            St::HalfA => (
                None,
                Phase::Half {
                    all: false,
                    since: SINCE,
                },
                &[A],
                false,
            ),
            St::All => (
                None,
                Phase::Half {
                    all: true,
                    since: SINCE,
                },
                &[],
                false,
            ),
            St::AllA => (
                None,
                Phase::Half {
                    all: true,
                    since: SINCE,
                },
                &[A],
                false,
            ),
            St::UpA => (None, keys_up(false), &[A], false),
            St::UpAB => (None, keys_up(false), &[A, B], false),
            St::Lock => (Some(Up::Lock), Phase::Free, &[], false),
            St::LockA => (Some(Up::Lock), Phase::Free, &[A], false),
            St::Had => (Some(prompt(true, None)), Phase::Free, &[], false),
            St::HadA => (Some(prompt(true, None)), Phase::Free, &[A], false),
            St::AnsweredA => (Some(prompt(true, Some(SINCE))), Phase::Free, &[A], false),
            St::Waits => (
                Some(prompt(false, None)),
                Phase::Half {
                    all: true,
                    since: SINCE,
                },
                &[],
                false,
            ),
            St::WaitsA => (Some(prompt(false, None)), keys_up(true), &[A], false),
            St::HadHalf => (
                Some(prompt(true, None)),
                Phase::Half {
                    all: false,
                    since: SINCE,
                },
                &[],
                false,
            ),
            St::Coming => (
                None,
                Phase::Half {
                    all: false,
                    since: SINCE,
                },
                &[],
                true,
            ),
        };
        let up_now = match &up {
            None => None,
            Some(Up::Lock) => Some(Guard::Lock),
            Some(Up::Prompt { id, .. }) => Some(Guard::Prompt(*id)),
        };
        let mut machine = Machine {
            up,
            phase,
            coming_up,
            ..Machine::default()
        };
        machine.down.extend_from_slice(down);
        machine.forgotten.push(F);
        (machine, up_now)
    }

    /// A machine in `state`, and `event` as it comes there: what it is,
    /// with what facts, and when.
    fn setup(state: St, event: Ev) -> (Machine, Event, Facts<'static, u8>, Duration) {
        let (machine, up_now) = self::state(state);
        let at = SINCE + ms(100);
        let key = |code, pressed| Event::Key { code, pressed };
        let same = || facts(up_now.clone());
        let unshown = || Facts {
            up_now: up_now.clone(),
            others: &[],
            unshown: true,
        };
        let (event, facts, now) = match event {
            Ev::PressC => (key(C, true), same(), at),
            Ev::RepeatA => (key(A, true), same(), at),
            Ev::LastUpA | Ev::UpAOfAB => (key(A, false), same(), at),
            Ev::ForgottenUpF => (key(F, false), same(), at),
            // A moment after the hold's start, so that one put off shows.
            Ev::UpCNotDown => (key(C, false), same(), at),
            Ev::Click => (Event::Click, same(), at),
            Ev::Turn499 => (Event::Turn, same(), SINCE + ms(499)),
            Ev::Turn500 => (Event::Turn, same(), SINCE + ms(500)),
            Ev::Turn1000 => (Event::Turn, same(), SINCE + ms(1000)),
            Ev::Turn5000 => (Event::Turn, same(), SINCE + STUCK),
            Ev::ToNone => (Event::Turn, facts(None), at),
            Ev::ToP2 => (Event::Turn, facts(Some(Guard::Prompt(2))), at),
            Ev::ToLock => (Event::Turn, facts(Some(Guard::Lock)), at),
            Ev::TurnUnshown => (Event::Turn, unshown(), at),
            Ev::ClickUnshown => (Event::Click, unshown(), at),
            Ev::TurnShown => (Event::Turn, same(), at),
        };
        (machine, event, facts, now)
    }

    /// `event` taken in by a machine in `state`.
    fn run(state: St, event: Ev) -> (Machine, Done) {
        let (mut machine, event, facts, now) = setup(state, event);
        let done = machine.step(event, facts, now);
        (machine, done)
    }

    /// What each event comes to in each state: the state, the event, the
    /// whole of the machine after, what becomes of the event, whether the
    /// keyboard is to be given out anew, how many keys are let go of, and
    /// when the hold is next due to end, in milliseconds.
    type Row = (
        St,
        Ev,
        &'static str,
        &'static str,
        bool,
        usize,
        Option<u128>,
    );

    #[rustfmt::skip]
    const TABLE: &[Row] = &[
        (St::Free, Ev::PressC, "- free [C] f[F]", "given", false, 0, None),
        (St::Free, Ev::ForgottenUpF, "- free []", "dropped", false, 0, None),
        (St::Free, Ev::Click, "- free [] f[F]", "given", false, 0, None),
        (St::Free, Ev::Turn499, "- free [] f[F]", "given", false, 0, None),
        (St::Free, Ev::Turn500, "- free [] f[F]", "given", false, 0, None),
        (St::Free, Ev::Turn5000, "- free [] f[F]", "given", false, 0, None),
        (St::Free, Ev::ToNone, "- free [] f[F]", "given", false, 0, None),
        (St::Free, Ev::ToP2, "P2+ free [] f[F]", "given", true, 0, None),
        (St::Free, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::Free, Ev::Turn1000, "- free [] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::PressC, "- free [AC] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::RepeatA, "- free [A] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::LastUpA, "- free [] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::ForgottenUpF, "- free [A]", "dropped", false, 0, None),
        (St::FreeA, Ev::Click, "- free [A] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::Turn499, "- free [A] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::Turn500, "- free [A] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::Turn5000, "- free [A] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::ToNone, "- free [A] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::ToP2, "P2+ free [A] f[F]", "given", true, 0, None),
        (St::FreeA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::FreeA, Ev::Turn1000, "- free [A] f[F]", "given", false, 0, None),
        (St::Half, Ev::PressC, "- half@1100 [C] f[F]", "withheld", false, 0, Some(6100)),
        (St::Half, Ev::ForgottenUpF, "- half@1000 []", "dropped", false, 0, Some(1500)),
        (St::Half, Ev::Click, "- free [] f[F]", "given", true, 0, None),
        (St::Half, Ev::Turn499, "- half@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::Half, Ev::Turn500, "- free [] f[F]", "given", true, 0, None),
        (St::Half, Ev::Turn5000, "- free [] f[F]", "given", true, 0, None),
        (St::Half, Ev::ToNone, "- half@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::Half, Ev::ToP2, "P2+ free [] f[F]", "given", true, 0, None),
        (St::Half, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::Half, Ev::Turn1000, "- free [] f[F]", "given", true, 0, None),
        (St::HalfA, Ev::PressC, "- half@1100 [AC] f[F]", "withheld", false, 0, Some(6100)),
        (St::HalfA, Ev::RepeatA, "- half@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::HalfA, Ev::LastUpA, "- half@1100 [] f[F]", "withheld", false, 0, Some(1600)),
        (St::HalfA, Ev::ForgottenUpF, "- half@1000 [A]", "dropped", false, 0, Some(6000)),
        (St::HalfA, Ev::Click, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::HalfA, Ev::Turn499, "- half@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::HalfA, Ev::Turn500, "- half@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::HalfA, Ev::Turn5000, "- free [] f[FA]", "given", true, 1, None),
        (St::HalfA, Ev::ToNone, "- half@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::HalfA, Ev::ToP2, "P2 up-owed@1000 [A] f[F]", "given", true, 0, Some(6000)),
        (St::HalfA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::HalfA, Ev::Turn1000, "- half@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::All, Ev::PressC, "- all@1100 [C] f[F]", "withheld", false, 0, Some(6100)),
        (St::All, Ev::ForgottenUpF, "- all@1000 []", "dropped", false, 0, Some(1500)),
        (St::All, Ev::Click, "- free [] f[F]", "given", true, 0, None),
        (St::All, Ev::Turn499, "- all@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::All, Ev::Turn500, "- free [] f[F]", "given", true, 0, None),
        (St::All, Ev::Turn5000, "- free [] f[F]", "given", true, 0, None),
        (St::All, Ev::ToNone, "- all@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::All, Ev::ToP2, "P2 all@1000 [] f[F]", "given", true, 0, Some(1500)),
        (St::All, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::All, Ev::Turn1000, "- free [] f[F]", "given", true, 0, None),
        (St::AllA, Ev::PressC, "- all@1100 [AC] f[F]", "withheld", false, 0, Some(6100)),
        (St::AllA, Ev::RepeatA, "- all@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::AllA, Ev::LastUpA, "- all@1100 [] f[F]", "withheld", false, 0, Some(1600)),
        (St::AllA, Ev::ForgottenUpF, "- all@1000 [A]", "dropped", false, 0, Some(6000)),
        (St::AllA, Ev::Click, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::AllA, Ev::Turn499, "- all@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::AllA, Ev::Turn500, "- all@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::AllA, Ev::Turn5000, "- free [] f[FA]", "given", true, 1, None),
        (St::AllA, Ev::ToNone, "- all@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::AllA, Ev::ToP2, "P2 all@1000 [A] f[F]", "given", true, 0, Some(6000)),
        (St::AllA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::AllA, Ev::Turn1000, "- all@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::UpA, Ev::PressC, "- up@1100 [AC] f[F]", "withheld", false, 0, Some(6100)),
        (St::UpA, Ev::RepeatA, "- up@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::UpA, Ev::LastUpA, "- free [] f[F]", "withheld", true, 0, None),
        (St::UpA, Ev::ForgottenUpF, "- up@1000 [A]", "dropped", false, 0, Some(6000)),
        (St::UpA, Ev::Click, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::UpA, Ev::Turn499, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::UpA, Ev::Turn500, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::UpA, Ev::Turn5000, "- free [] f[FA]", "given", true, 1, None),
        (St::UpA, Ev::ToNone, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::UpA, Ev::ToP2, "P2 up@1000 [A] f[F]", "given", true, 0, Some(6000)),
        (St::UpA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::UpA, Ev::Turn1000, "- up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::UpAB, Ev::PressC, "- up@1100 [ABC] f[F]", "withheld", false, 0, Some(6100)),
        (St::UpAB, Ev::RepeatA, "- up@1000 [AB] f[F]", "withheld", false, 0, Some(6000)),
        (St::UpAB, Ev::UpAOfAB, "- up@1100 [B] f[F]", "withheld", false, 0, Some(6100)),
        (St::UpAB, Ev::ForgottenUpF, "- up@1000 [AB]", "dropped", false, 0, Some(6000)),
        (St::UpAB, Ev::Click, "- up@1000 [AB] f[F]", "given", false, 0, Some(6000)),
        (St::UpAB, Ev::Turn499, "- up@1000 [AB] f[F]", "given", false, 0, Some(6000)),
        (St::UpAB, Ev::Turn500, "- up@1000 [AB] f[F]", "given", false, 0, Some(6000)),
        (St::UpAB, Ev::Turn5000, "- free [] f[FAB]", "given", true, 2, None),
        (St::UpAB, Ev::ToNone, "- up@1000 [AB] f[F]", "given", false, 0, Some(6000)),
        (St::UpAB, Ev::ToP2, "P2 up@1000 [AB] f[F]", "given", true, 0, Some(6000)),
        (St::UpAB, Ev::ToLock, "lock free [AB] f[F]", "given", true, 0, None),
        (St::UpAB, Ev::Turn1000, "- up@1000 [AB] f[F]", "given", false, 0, Some(6000)),
        (St::Lock, Ev::PressC, "lock free [C] f[F]", "given", false, 0, None),
        (St::Lock, Ev::ForgottenUpF, "lock free []", "dropped", false, 0, None),
        (St::Lock, Ev::Click, "lock free [] f[F]", "given", false, 0, None),
        (St::Lock, Ev::Turn499, "lock free [] f[F]", "given", false, 0, None),
        (St::Lock, Ev::Turn500, "lock free [] f[F]", "given", false, 0, None),
        (St::Lock, Ev::Turn5000, "lock free [] f[F]", "given", false, 0, None),
        (St::Lock, Ev::ToNone, "- all@1100 [] f[F]", "given", true, 0, Some(1600)),
        (St::Lock, Ev::ToP2, "P2 all@1100 [] f[F]", "given", true, 0, Some(1600)),
        (St::Lock, Ev::ToLock, "lock free [] f[F]", "given", false, 0, None),
        (St::Lock, Ev::Turn1000, "lock free [] f[F]", "given", false, 0, None),
        (St::LockA, Ev::PressC, "lock free [AC] f[F]", "given", false, 0, None),
        (St::LockA, Ev::RepeatA, "lock free [A] f[F]", "given", false, 0, None),
        (St::LockA, Ev::LastUpA, "lock free [] f[F]", "given", false, 0, None),
        (St::LockA, Ev::ForgottenUpF, "lock free [A]", "dropped", false, 0, None),
        (St::LockA, Ev::Click, "lock free [A] f[F]", "given", false, 0, None),
        (St::LockA, Ev::Turn499, "lock free [A] f[F]", "given", false, 0, None),
        (St::LockA, Ev::Turn500, "lock free [A] f[F]", "given", false, 0, None),
        (St::LockA, Ev::Turn5000, "lock free [A] f[F]", "given", false, 0, None),
        (St::LockA, Ev::ToNone, "- all@1100 [A] f[F]", "given", true, 0, Some(6100)),
        (St::LockA, Ev::ToP2, "P2 all@1100 [A] f[F]", "given", true, 0, Some(6100)),
        (St::LockA, Ev::ToLock, "lock free [A] f[F]", "given", false, 0, None),
        (St::LockA, Ev::Turn1000, "lock free [A] f[F]", "given", false, 0, None),
        (St::Had, Ev::PressC, "P1+ free [C] f[F]", "given", false, 0, None),
        (St::Had, Ev::ForgottenUpF, "P1+ free []", "dropped", false, 0, None),
        (St::Had, Ev::Click, "P1+ free [] f[F]", "given", false, 0, None),
        (St::Had, Ev::Turn499, "P1+ free [] f[F]", "given", false, 0, None),
        (St::Had, Ev::Turn500, "P1+ free [] f[F]", "given", false, 0, None),
        (St::Had, Ev::Turn5000, "P1+ free [] f[F]", "given", false, 0, None),
        (St::Had, Ev::ToNone, "- half@1100 [] f[F]", "given", true, 0, Some(1600)),
        (St::Had, Ev::ToP2, "P2+ free [] f[F]", "given", true, 0, None),
        (St::Had, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::Had, Ev::Turn1000, "P1+ free [] f[F]", "given", false, 0, None),
        (St::HadA, Ev::PressC, "P1+ free [AC] f[F]", "given", false, 0, None),
        (St::HadA, Ev::RepeatA, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::HadA, Ev::LastUpA, "P1+ free [] f[F]", "given", false, 0, None),
        (St::HadA, Ev::ForgottenUpF, "P1+ free [A]", "dropped", false, 0, None),
        (St::HadA, Ev::Click, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::HadA, Ev::Turn499, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::HadA, Ev::Turn500, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::HadA, Ev::Turn5000, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::HadA, Ev::ToNone, "- half@1100 [A] f[F]", "given", true, 0, Some(6100)),
        (St::HadA, Ev::ToP2, "P2 up-owed@1100 [A] f[F]", "given", true, 0, Some(6100)),
        (St::HadA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::HadA, Ev::Turn1000, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::PressC, "P1+@1000 free [AC] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::RepeatA, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::LastUpA, "P1+@1000 free [] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::ForgottenUpF, "P1+@1000 free [A]", "dropped", false, 0, None),
        (St::AnsweredA, Ev::Click, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::Turn499, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::Turn500, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::Turn5000, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::ToNone, "- up@1100 [A] f[F]", "given", true, 0, Some(6100)),
        (St::AnsweredA, Ev::ToP2, "P2 up@1100 [A] f[F]", "given", true, 0, Some(6100)),
        (St::AnsweredA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::AnsweredA, Ev::Turn1000, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::Waits, Ev::PressC, "P1 all@1100 [C] f[F]", "withheld", false, 0, Some(6100)),
        (St::Waits, Ev::ForgottenUpF, "P1 all@1000 []", "dropped", false, 0, Some(1500)),
        (St::Waits, Ev::Click, "P1+ free [] f[F]", "given", true, 0, None),
        (St::Waits, Ev::Turn499, "P1 all@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::Waits, Ev::Turn500, "P1+ free [] f[F]", "given", true, 0, None),
        (St::Waits, Ev::Turn5000, "P1+ free [] f[F]", "given", true, 0, None),
        (St::Waits, Ev::ToNone, "- all@1000 [] f[F]", "given", true, 0, Some(1500)),
        (St::Waits, Ev::ToP2, "P2 all@1000 [] f[F]", "given", true, 0, Some(1500)),
        (St::Waits, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::Waits, Ev::Turn1000, "P1+ free [] f[F]", "given", true, 0, None),
        (St::WaitsA, Ev::PressC, "P1 up-owed@1100 [AC] f[F]", "withheld", false, 0, Some(6100)),
        (St::WaitsA, Ev::RepeatA, "P1 up-owed@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::WaitsA, Ev::LastUpA, "P1+ free [] f[F]", "withheld", true, 0, None),
        (St::WaitsA, Ev::ForgottenUpF, "P1 up-owed@1000 [A]", "dropped", false, 0, Some(6000)),
        (St::WaitsA, Ev::Click, "P1 up@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::WaitsA, Ev::Turn499, "P1 up-owed@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::WaitsA, Ev::Turn500, "P1 up-owed@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::WaitsA, Ev::Turn5000, "P1+ free [] f[FA]", "given", true, 1, None),
        (St::WaitsA, Ev::ToNone, "- half@1000 [A] f[F]", "given", true, 0, Some(6000)),
        (St::WaitsA, Ev::ToP2, "P2 up-owed@1000 [A] f[F]", "given", true, 0, Some(6000)),
        (St::WaitsA, Ev::ToLock, "lock free [A] f[F]", "given", true, 0, None),
        (St::WaitsA, Ev::Turn1000, "P1 up-owed@1000 [A] f[F]", "given", false, 0, Some(6000)),
        (St::HadHalf, Ev::PressC, "P1+ half@1000 [C] f[F]", "given", false, 0, None),
        (St::HadHalf, Ev::ForgottenUpF, "P1+ half@1000 []", "dropped", false, 0, Some(1500)),
        (St::HadHalf, Ev::Click, "P1+ free [] f[F]", "given", false, 0, None),
        (St::HadHalf, Ev::Turn499, "P1+ half@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::HadHalf, Ev::Turn500, "P1+ free [] f[F]", "given", false, 0, None),
        (St::HadHalf, Ev::Turn5000, "P1+ free [] f[F]", "given", false, 0, None),
        (St::HadHalf, Ev::ToNone, "- half@1100 [] f[F]", "given", true, 0, Some(1600)),
        (St::HadHalf, Ev::ToP2, "P2+ free [] f[F]", "given", true, 0, None),
        (St::HadHalf, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::HadHalf, Ev::Turn1000, "P1+ free [] f[F]", "given", false, 0, None),
        (St::Coming, Ev::PressC, "- half@1100 [C] f[F]", "withheld", false, 0, Some(6100)),
        (St::Coming, Ev::ForgottenUpF, "- half@1000 [] coming", "dropped", false, 0, None),
        (St::Coming, Ev::Click, "- free [] f[F]", "given", true, 0, None),
        (St::Coming, Ev::Turn499, "- half@1499 [] f[F]", "given", false, 0, Some(1999)),
        (St::Coming, Ev::Turn500, "- half@1500 [] f[F]", "given", false, 0, Some(2000)),
        (St::Coming, Ev::Turn5000, "- half@6000 [] f[F]", "given", false, 0, Some(6500)),
        (St::Coming, Ev::ToNone, "- half@1100 [] f[F]", "given", false, 0, Some(1600)),
        (St::Coming, Ev::ToP2, "P2+ free [] f[F]", "given", true, 0, None),
        (St::Coming, Ev::ToLock, "lock free [] f[F]", "given", true, 0, None),
        (St::Coming, Ev::TurnUnshown, "- half@1100 [] f[F] coming", "given", false, 0, None),
        (St::Coming, Ev::TurnShown, "- half@1100 [] f[F]", "given", false, 0, Some(1600)),
        (St::Coming, Ev::ClickUnshown, "- half@1100 [] f[F] coming", "given", false, 0, None),
        (St::Coming, Ev::Turn1000, "- half@2000 [] f[F]", "given", false, 0, Some(2500)),
        (St::Free, Ev::UpCNotDown, "- free [] f[F]", "given", false, 0, None),
        (St::FreeA, Ev::UpCNotDown, "- free [A] f[F]", "given", false, 0, None),
        (St::Half, Ev::UpCNotDown, "- half@1000 [] f[F]", "withheld", false, 0, Some(1500)),
        (St::HalfA, Ev::UpCNotDown, "- half@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::All, Ev::UpCNotDown, "- all@1000 [] f[F]", "withheld", false, 0, Some(1500)),
        (St::AllA, Ev::UpCNotDown, "- all@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::UpA, Ev::UpCNotDown, "- up@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::UpAB, Ev::UpCNotDown, "- up@1000 [AB] f[F]", "withheld", false, 0, Some(6000)),
        (St::Lock, Ev::UpCNotDown, "lock free [] f[F]", "given", false, 0, None),
        (St::LockA, Ev::UpCNotDown, "lock free [A] f[F]", "given", false, 0, None),
        (St::Had, Ev::UpCNotDown, "P1+ free [] f[F]", "given", false, 0, None),
        (St::HadA, Ev::UpCNotDown, "P1+ free [A] f[F]", "given", false, 0, None),
        (St::AnsweredA, Ev::UpCNotDown, "P1+@1000 free [A] f[F]", "given", false, 0, None),
        (St::Waits, Ev::UpCNotDown, "P1 all@1000 [] f[F]", "withheld", false, 0, Some(1500)),
        (St::WaitsA, Ev::UpCNotDown, "P1 up-owed@1000 [A] f[F]", "withheld", false, 0, Some(6000)),
        (St::HadHalf, Ev::UpCNotDown, "P1+ half@1000 [] f[F]", "given", false, 0, Some(1500)),
        (St::Coming, Ev::UpCNotDown, "- half@1100 [] f[F]", "withheld", false, 0, Some(1600)),
    ];

    #[test]
    fn each_event_in_each_state_comes_to_what_the_table_says() {
        for &(state, event, after, verdict, moved, let_go, due) in TABLE {
            let (machine, done) = run(state, event);
            let said = done.verdict;
            let seen = (
                written(&machine),
                said,
                done.moved,
                done.let_go,
                machine.ends().map(|due| due.as_millis()),
            );
            let wanted = (after.to_owned(), verdict, moved, let_go, due);
            assert_eq!(seen, wanted, "{event:?} in {state:?}");
        }
    }

    /// Answers given, or not, and when, in milliseconds.
    type Typed = &'static [(bool, u64)];

    /// A prompt that had the keyboard, answered or not by `typed` at the
    /// times given, and taken down at `gone`: whether the keyboard is held
    /// back after.
    fn held_after(typed: &[(bool, u64)], gone: u64) -> bool {
        let mut machine = Machine::default();
        let _ = machine.step(Event::Turn, facts(Some(Guard::Prompt(1))), ms(0));
        for &(answer, at) in typed {
            machine.typed(answer, ms(at));
        }
        let _ = machine.step(Event::Turn, facts(None), ms(gone));
        machine.holder() == Holder::Nothing
    }

    #[test]
    fn an_answer_counts_for_a_second_from_when_it_was_typed_and_no_longer() {
        let cases: [(Typed, u64, bool); 6] = [
            (&[], 10, true),
            (&[(true, 0)], 1000, false),
            (&[(true, 0)], 1001, true),
            (&[(true, 0), (false, 10)], 20, true),
            (&[(false, 0), (true, 500)], 1500, false),
            (&[(true, 3000)], 3500, false),
        ];
        for (typed, gone, held) in cases {
            assert_eq!(
                held_after(typed, gone),
                held,
                "{typed:?} and gone at {gone}"
            );
        }
    }

    #[test]
    fn an_answer_with_nothing_up_or_the_lock_answers_nothing() {
        let mut machine = Machine::default();
        machine.typed(true, ms(0));
        assert_eq!(written(&machine), "- free []");
        let _ = machine.step(Event::Turn, facts(Some(Guard::Lock)), ms(0));
        machine.typed(true, ms(0));
        let _ = machine.step(Event::Turn, facts(None), ms(10));
        assert_eq!(
            machine.holder(),
            Holder::Nothing,
            "the lock is never answered"
        );
    }

    #[test]
    fn a_session_taken_over_is_held_back_from_the_step_it_is_first_shown_in() {
        let mut machine = Machine::default();
        machine.take_over();
        let unshown = Facts {
            up_now: None,
            others: &[],
            unshown: true,
        };
        let done = machine.step(Event::Turn, unshown.clone(), ms(100));
        assert_eq!((done.moved, machine.ends()), (true, None), "nothing due");
        let _ = machine.step(Event::Click, unshown, ms(200));
        assert_eq!(machine.holder(), Holder::Nothing, "a click ends nothing");
        let _ = machine.step(Event::Turn, facts(None), ms(900));
        assert_eq!(machine.ends(), Some(ms(1400)), "from when it is shown");
        let done = machine.step(Event::Turn, facts(None), ms(1400));
        assert_eq!((done.moved, machine.holder()), (true, Holder::Session));
    }

    #[test]
    fn a_prompt_put_up_with_a_key_down_as_a_session_is_taken_over_waits_until_it_is_up() {
        let mut machine = Machine::default();
        machine.take_over();
        let unshown = |up_now| Facts {
            up_now,
            others: &[],
            unshown: true,
        };
        let pressed = Event::Key {
            code: A,
            pressed: true,
        };
        let _ = machine.step(pressed, unshown(None), ms(0));
        let _ = machine.step(Event::Turn, unshown(Some(Guard::Prompt(1))), ms(100));
        assert_eq!(machine.holder(), Holder::Nothing, "not with A down");
        let _ = machine.step(Event::Turn, unshown(Some(Guard::Prompt(1))), ms(200));
        assert_eq!(machine.holder(), Holder::Nothing, "nor a turn later");
        let shown = facts(Some(Guard::Prompt(1)));
        let _ = machine.step(Event::Turn, shown.clone(), ms(300));
        assert_eq!(machine.holder(), Holder::Nothing, "nor once shown");
        let released = Event::Key {
            code: A,
            pressed: false,
        };
        let done = machine.step(released, shown, ms(400));
        assert_eq!(
            (done.verdict, machine.holder()),
            ("withheld", Holder::Prompt)
        );
    }

    #[test]
    fn a_session_taken_over_is_held_back_still_once_keys_typed_before_a_prompt_are_up() {
        let mut machine = Machine::default();
        machine.take_over();
        let unshown = |up_now| Facts {
            up_now,
            others: &[],
            unshown: true,
        };
        let key = |pressed| Event::Key { code: A, pressed };
        let _ = machine.step(key(true), unshown(None), ms(0));
        let _ = machine.step(Event::Turn, unshown(Some(Guard::Prompt(1))), ms(100));
        let _ = machine.step(Event::Turn, unshown(None), ms(200));
        let _ = machine.step(key(false), unshown(None), ms(300));
        assert_eq!(machine.holder(), Holder::Nothing, "not shown yet");
    }

    #[test]
    fn a_click_never_takes_the_keyboard_from_a_prompt_that_has_it() {
        // A prompt is put up as a session is taken over, and has the
        // keyboard; the session is shown, its half second running; a key
        // typed into the prompt is down as the pointer is pressed.
        let mut machine = Machine::default();
        machine.take_over();
        let unshown = Facts {
            up_now: Some(Guard::Prompt(1)),
            others: &[],
            unshown: true,
        };
        let shown = || facts(Some(Guard::Prompt(1)));
        let _ = machine.step(Event::Turn, unshown, ms(0));
        let _ = machine.step(Event::Turn, shown(), ms(100));
        assert_eq!(written(&machine), "P1+ half@100 []", "the half second runs");
        let pressed = Event::Key {
            code: A,
            pressed: true,
        };
        let done = machine.step(pressed, shown(), ms(150));
        assert_eq!((done.verdict, machine.holder()), ("given", Holder::Prompt));
        let done = machine.step(Event::Click, shown(), ms(200));
        assert_eq!(
            (done.moved, machine.holder()),
            (false, Holder::Prompt),
            "TAKEN: a press took the keyboard from the prompt typed into"
        );
    }

    #[test]
    fn a_key_going_up_that_was_not_down_puts_nothing_off() {
        // Something lies on A as the hold begins; C, never down, is said to
        // go up a moment later.
        let (mut machine, up_now) = state(St::HalfA);
        let released = Event::Key {
            code: C,
            pressed: false,
        };
        let done = machine.step(released, facts(up_now), SINCE + ms(100));
        assert_eq!(done.verdict, "withheld");
        assert_eq!(
            machine.ends(),
            Some(SINCE + STUCK),
            "PUT OFF: the five seconds of A down began again"
        );
    }

    #[test]
    fn keys_let_go_of_are_the_last_forgotten() {
        let (mut machine, up_now) = state(St::UpAB);
        let done = machine.step(Event::Turn, facts(up_now), SINCE + STUCK);
        assert_eq!(done.let_go, 2);
        let lent = machine.lend_forgotten();
        assert_eq!(lent, [F, A, B]);
        let last: Vec<_> = lent.iter().rev().take(done.let_go).copied().collect();
        assert_eq!(last, [B, A], "the last let go of");
        machine.give_back_forgotten(lent);
        assert_eq!(written(&machine), "- free [] f[FAB]", "given back");
    }

    /// What may happen next, in the bounded enumeration.
    #[derive(Debug, Clone, Copy)]
    enum Next {
        Down(Keycode),
        Up(Keycode),
        Click,
        Answer,
        Wait(u64),
        To(Option<u8>),
        ToLock,
        /// The session taken over is shown.
        Shown,
        /// What has the keyboard to itself goes with no turn, as a screen
        /// unplugged between turns takes a prompt with it: the next key or
        /// press is the first to see it gone.
        Unplug,
        /// A second prompt is put up besides the first, on another screen:
        /// the first is still the one that has the keyboard to itself.
        Both,
        /// The screen of the first of two is unplugged, with no turn: the
        /// other, up already, is the one up.
        UnplugFirst,
        /// The second of two goes, at a turn: the first is still up.
        OtherGoes,
    }

    const NEXT: [Next; 15] = [
        Next::Down(A),
        Next::Up(A),
        Next::Down(B),
        Next::Up(B),
        Next::Click,
        Next::Answer,
        Next::Wait(100),
        Next::Wait(500),
        Next::Wait(5000),
        Next::To(None),
        Next::To(Some(1)),
        Next::To(Some(2)),
        Next::ToLock,
        Next::Shown,
        Next::Unplug,
    ];

    /// What may happen next with a prompt up: as ever, another put up
    /// besides it, and the screen of the first of two unplugged.
    const NEXT_OF_TWO: [Next; 18] = [
        Next::Down(A),
        Next::Up(A),
        Next::Down(B),
        Next::Up(B),
        Next::Click,
        Next::Answer,
        Next::Wait(100),
        Next::Wait(500),
        Next::Wait(5000),
        Next::To(None),
        Next::To(Some(1)),
        Next::To(Some(2)),
        Next::ToLock,
        Next::Shown,
        Next::Unplug,
        Next::Both,
        Next::UnplugFirst,
        Next::OtherGoes,
    ];

    /// `next`, written short: a key and + or -, a press, an answer, a wait
    /// of so many milliseconds, a prompt or none or the lock up, or the
    /// session shown.
    fn token(next: Next) -> String {
        match next {
            Next::Down(code) => format!("{}+", named(code)),
            Next::Up(code) => format!("{}-", named(code)),
            Next::Click => "click".to_owned(),
            Next::Answer => "answer".to_owned(),
            Next::Wait(millis) => format!("w{millis}"),
            Next::To(None) => "none".to_owned(),
            Next::To(Some(prompt)) => format!("P{prompt}"),
            Next::ToLock => "lock".to_owned(),
            Next::Shown => "shown".to_owned(),
            Next::Unplug => "unplug".to_owned(),
            Next::Both => "both".to_owned(),
            Next::UnplugFirst => "unplug1".to_owned(),
            Next::OtherGoes => "other-goes".to_owned(),
        }
    }

    /// Steps, as the table of what they do after a sequence names them.
    const AD: Next = Next::Down(A);
    const AU: Next = Next::Up(A);
    const BD: Next = Next::Down(B);
    const BU: Next = Next::Up(B);
    const CLICK: Next = Next::Click;
    const ANSWER: Next = Next::Answer;
    const W100: Next = Next::Wait(100);
    const W500: Next = Next::Wait(500);
    const W5000: Next = Next::Wait(5000);
    const NONE: Next = Next::To(None);
    const P1: Next = Next::To(Some(1));
    const P2: Next = Next::To(Some(2));
    const LOCK: Next = Next::ToLock;
    const SHOWN: Next = Next::Shown;
    const UNPLUG: Next = Next::Unplug;
    const BOTH: Next = Next::Both;
    const UNPLUG1: Next = Next::UnplugFirst;
    const OTHER_GOES: Next = Next::OtherGoes;

    /// Where the enumeration has got to: the machine, what is up, whether
    /// a session taken over is unshown, the time of the last step, and for
    /// each of A and B whether it is down, and whether a hold began since
    /// it went down.
    #[derive(Clone)]
    struct Walk {
        machine: Machine,
        up_now: Option<Guard<u8>>,
        unshown: bool,
        /// Whether another prompt is up besides the one in `up_now`.
        others: bool,
        now: Duration,
        pressed: [bool; 2],
        held_since: [bool; 2],
        /// Whether this walk began from a session taken over.
        taken_over: bool,
        /// Since a prompt that had the keyboard went unanswered, with
        /// nothing since to end the hold that follows: when its half second
        /// counts from, the later of its going and the last change in keys
        /// down.
        owed: Option<Duration>,
        /// What led here, formatted only when needed for a new pair or failure.
        trail: Vec<Next>,
    }

    impl Walk {
        fn facts(&self) -> Facts<'static, u8> {
            Facts {
                up_now: self.up_now.clone(),
                others: if self.others { &BESIDE } else { &[] },
                unshown: self.unshown,
            }
        }

        fn trail_text(&self) -> String {
            let mut text = if self.taken_over {
                "~".to_owned()
            } else {
                String::new()
            };
            for next in &self.trail {
                let _ = write!(text, " {}", token(*next));
            }
            text
        }
    }

    /// Translation-invariant canonical state of a [`Walk`]: every timing
    /// decision in [`Withholding`] depends only on elapsed durations from
    /// `now`, so two walks with the same key produce identical continuations.
    #[derive(Debug, Clone, PartialEq, Eq, Hash)]
    struct MemoKey {
        up: Option<MemoUp>,
        phase: MemoPhase,
        down: Vec<u32>,
        forgotten: Vec<u32>,
        beside: Vec<u8>,
        up_now: Option<u8>,
        flags: [bool; 3],
        pressed: [bool; 2],
        held_since: [bool; 2],
        owed_age: Option<Duration>,
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum MemoUp {
        Lock,
        Prompt {
            id: u8,
            has: bool,
            answered_age: Option<Duration>,
        },
    }

    #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
    enum MemoPhase {
        Free,
        Half { all: bool, age: Duration },
        KeysUp { age: Duration, owed: bool },
    }

    impl MemoKey {
        fn of(walk: &Walk) -> Self {
            let now = walk.now;
            let up = walk.machine.up.as_ref().map(|up| match up {
                Up::Lock => MemoUp::Lock,
                Up::Prompt { id, has, answered } => MemoUp::Prompt {
                    id: *id,
                    has: *has,
                    answered_age: answered.map(|at| now.saturating_sub(at)),
                },
            });
            let phase = match walk.machine.phase {
                Phase::Free => MemoPhase::Free,
                Phase::Half { all, since } => MemoPhase::Half {
                    all,
                    age: now.saturating_sub(since),
                },
                Phase::KeysUp { since, owed } => MemoPhase::KeysUp {
                    age: now.saturating_sub(since),
                    owed,
                },
            };
            let up_now = walk.up_now.as_ref().map(|guard| match guard {
                Guard::Lock => 0,
                Guard::Prompt(id) => *id,
            });
            Self {
                up,
                phase,
                down: walk.machine.down.iter().map(|code| code.raw()).collect(),
                forgotten: walk
                    .machine
                    .forgotten
                    .iter()
                    .map(|code| code.raw())
                    .collect(),
                beside: walk.machine.beside.clone(),
                up_now,
                flags: [walk.machine.coming_up, walk.unshown, walk.others],
                pressed: walk.pressed,
                held_since: walk.held_since,
                owed_age: walk.owed.map(|since| now.saturating_sub(since)),
            }
        }
    }

    fn index(code: Keycode) -> usize {
        usize::from(code == B)
    }

    /// The class of a state: what is up, whether it had the keyboard and
    /// was answered; the phase; how many keys are down; and whether a
    /// session taken over is coming up.
    fn class(machine: &Machine) -> String {
        let up = match &machine.up {
            None => "-".to_owned(),
            Some(Up::Lock) => "lock".to_owned(),
            // Whether it was answered counts only as one that had the
            // keyboard goes.
            Some(Up::Prompt { has: false, .. }) => "P".to_owned(),
            Some(Up::Prompt {
                has: true,
                answered,
                ..
            }) => {
                let answered = if answered.is_some() { " answered" } else { "" };
                format!("P+{answered}")
            }
        };
        let phase = match machine.phase {
            Phase::Free => "free",
            Phase::Half { all: false, .. } => "half",
            Phase::Half { all: true, .. } => "all",
            Phase::KeysUp { owed: false, .. } => "up",
            Phase::KeysUp { owed: true, .. } => "up owed",
        };
        // Whether one key is down or more is told by the event.
        let keys = if machine.down.is_empty() {
            "up"
        } else {
            "down"
        };
        let coming = if machine.coming_up { " coming" } else { "" };
        let others = if machine.beside.is_empty() {
            ""
        } else {
            " beside"
        };
        format!("{up} {phase} keys {keys}{coming}{others}")
    }

    /// The class of `event` coming to `machine` with `facts` at `now`.
    fn event_class(
        machine: &Machine,
        event: Event,
        facts: &Facts<'_, u8>,
        now: Duration,
    ) -> String {
        let changed = match (&machine.up, &facts.up_now) {
            (None, None) | (Some(Up::Lock), Some(Guard::Lock)) => None,
            (Some(Up::Prompt { id, .. }), Some(Guard::Prompt(up))) if id == up => None,
            (_, None) => Some("to none"),
            (_, Some(Guard::Lock)) => Some("to lock"),
            (_, Some(Guard::Prompt(_))) => Some("to P"),
        };
        let what = match event {
            Event::Key { code, pressed } => {
                let forgotten = machine.forgotten.contains(&code);
                let down = machine.down.contains(&code);
                match (pressed, forgotten, down) {
                    (true, true, _) => "repeat forgotten",
                    (true, false, true) => "repeat",
                    (true, false, false) => "press",
                    (false, true, _) => "up forgotten",
                    (false, false, true) if machine.down.len() == 1 => "last up",
                    (false, false, true) => "up of more",
                    (false, false, false) => "up not down",
                }
            }
            Event::Click => "click",
            Event::Turn => match machine.ends() {
                Some(ends) if now >= ends => "turn due",
                Some(_) => "turn early",
                None => "turn",
            },
        };
        let unshown = if facts.unshown { " unshown" } else { "" };
        // The prompt typed into beside another is now alone.
        let alone = if !machine.beside.is_empty() && facts.others.is_empty() {
            " alone"
        } else {
            ""
        };
        let changed = changed.map_or(String::new(), |to| format!(" {to}"));
        format!("{what}{changed}{unshown}{alone}")
    }

    /// The pairs of a state's class and an event's that came, each with
    /// what led to it.
    type Seen = std::collections::BTreeMap<(String, String), String>;

    /// Makes what is so as `next` comes: the time, what is up, whether the
    /// session is shown; and the event it is, and whether it is a turn.
    /// An answer is no step: it is taken in, and is none.
    fn prepare(walk: &mut Walk, next: Next) -> Option<(Event, bool)> {
        let key = |code, pressed| Event::Key { code, pressed };
        match next {
            Next::Down(code) => Some((key(code, true), false)),
            Next::Up(code) => Some((key(code, false), false)),
            Next::Click => Some((Event::Click, false)),
            Next::Unplug => {
                walk.up_now = None;
                walk.others = false;
                None
            }
            Next::Both => {
                walk.up_now = Some(Guard::Prompt(1));
                walk.others = true;
                Some((Event::Turn, true))
            }
            Next::OtherGoes => {
                walk.others = false;
                Some((Event::Turn, true))
            }
            Next::UnplugFirst => {
                walk.up_now = walk.others.then_some(Guard::Prompt(2));
                walk.others = false;
                None
            }
            Next::Answer => {
                walk.machine.typed(true, walk.now);
                None
            }
            Next::Wait(millis) => {
                walk.now += ms(millis);
                Some((Event::Turn, true))
            }
            Next::To(prompt) => {
                walk.up_now = prompt.map(Guard::Prompt);
                walk.others = false;
                Some((Event::Turn, true))
            }
            Next::ToLock => {
                walk.up_now = Some(Guard::Lock);
                walk.others = false;
                Some((Event::Turn, true))
            }
            Next::Shown => {
                walk.unshown = false;
                Some((Event::Turn, true))
            }
        }
    }

    /// Takes `next` in, and checks what holds after every step: what the
    /// step did, if it was one.
    fn walk(walk: &mut Walk, next: Next, seen: &mut Seen) -> Option<Done> {
        walk.trail.push(next);
        let (event, turn) = prepare(walk, next)?;
        let facts = walk.facts();
        let pair = (
            class(&walk.machine),
            event_class(&walk.machine, event, &facts, walk.now),
        );
        seen.entry(pair).or_insert_with(|| walk.trail_text());
        let was = walk.machine.phase;
        let any_down = walk.pressed.contains(&true);
        let went = gone_unanswered(&walk.machine, &facts, walk.now);
        let unshown = facts.unshown;
        // Whether the key going up went down: a release of one that did
        // not is nobody's concern here.
        let was_down = match event {
            Event::Key { code, pressed } => {
                let at = index(code);
                let was = walk.pressed[at];
                if pressed && !was {
                    walk.held_since[at] = false;
                }
                walk.pressed[at] = pressed;
                was
            }
            Event::Click | Event::Turn => false,
        };
        let done = walk.machine.step(event, facts, walk.now);
        let began = was == Phase::Free && walk.machine.phase != Phase::Free;
        if began {
            walk.held_since = [true, true];
        }
        let release = match event {
            Event::Key {
                code,
                pressed: false,
            } if was_down && done.verdict == "given" => Some(code),
            Event::Key { .. } | Event::Click | Event::Turn => None,
        };
        holds(walk, (was, done), turn, release);
        owes(walk, (event, unshown), (any_down, was_down, went), done);
        Some(done)
    }

    /// Whether a prompt that had the keyboard goes, with `facts` as they
    /// are at `now`, other than answered.
    fn gone_unanswered(machine: &Machine, facts: &Facts<'_, u8>, now: Duration) -> bool {
        let Some(Up::Prompt {
            id,
            has: true,
            answered,
        }) = &machine.up
        else {
            return false;
        };
        let answered = answered.is_some_and(|at| now <= at + ANSWER_LASTS);
        !answered && facts.up_now != Some(Guard::Prompt(*id))
    }

    /// Checks, after a step that took in `event`, the session `unshown`
    /// or not, with a key `any_down` before it, the key it moved
    /// `was_down`, and a prompt that had the keyboard `went` unanswered in
    /// it, the promise of the hold such a going begins: no key going down
    /// reaches the session until a press of the pointer, half a second
    /// after the last change in keys down with none down, keys down let go
    /// of, or a prompt or the lock screen that has had the keyboard since
    /// (#354).
    fn owes(
        walk: &mut Walk,
        (event, unshown): (Event, bool),
        flags: (bool, bool, bool),
        done: Done,
    ) {
        let (any_down, was_down, went) = flags;
        if went {
            walk.owed = Some(walk.now);
        }
        if let Event::Key { pressed, .. } = event
            && pressed != was_down
        {
            // A key pressed with none down half a second after the last
            // change comes after the hold.
            let over = walk
                .owed
                .is_some_and(|since| pressed && !any_down && walk.now >= since + HELD_BACK);
            if over {
                walk.owed = None;
            }
            let given = done.verdict == "given" && walk.machine.holder() == Holder::Session;
            let said = format!("{} after{}", written(&walk.machine), walk.trail_text());
            assert!(
                !(pressed && given && walk.owed.is_some()),
                "a key given to the session within the hold: {said}"
            );
            if let Some(since) = &mut walk.owed {
                *since = walk.now;
            }
        }
        let had = match &walk.machine.up {
            Some(Up::Lock | Up::Prompt { has: true, .. }) => true,
            Some(Up::Prompt { has: false, .. }) | None => false,
        };
        let pressed = event == Event::Click && !unshown;
        if had || pressed || done.let_go > 0 {
            walk.owed = None;
        }
    }

    /// Checks what the machine promises, after a step from the phase it
    /// `was` in that did what is `done`, that was a `turn`, or a key
    /// `release`d that had gone down.
    fn holds(walk: &Walk, (was, done): (Phase, Done), turn: bool, release: Option<Keycode>) {
        let machine = &walk.machine;
        let said = format!("{} after{}", written(machine), walk.trail_text());
        if machine.up == Some(Up::Lock) {
            assert_eq!(
                (machine.phase, machine.ends()),
                (Phase::Free, None),
                "{said}"
            );
        }
        if matches!(machine.phase, Phase::KeysUp { .. }) {
            assert!(!machine.down.is_empty(), "{said}");
        }
        // Held back until the keys are up, nothing has the keyboard while
        // they are down, but the lock screen, or as they are let go of:
        // nothing is told of keys typed into something gone.
        if matches!(was, Phase::KeysUp { .. }) && !machine.down.is_empty() && done.let_go == 0 {
            let holder = machine.holder();
            assert!(
                [Holder::Nothing, Holder::Lock].contains(&holder),
                "keys still down given: {said}"
            );
        }
        // Held back from a prompt too, a prompt up is let have the keyboard
        // only as the hold ends: by a press, or the half second.
        if matches!(was, Phase::Half { all: true, .. }) {
            let lowered = matches!(machine.phase, Phase::Half { all: false, .. });
            let prompt = machine.holder() == Holder::Prompt;
            assert!(!(lowered & prompt), "a prompt let have it: {said}");
        }
        let mut held = machine.clone();
        let since = held.held_since().is_some();
        assert_eq!(since, machine.holder() == Holder::Nothing, "{said}");
        if turn {
            assert!(
                machine.ends().is_none_or(|due| due > walk.now),
                "due past: {said}"
            );
            let mut again = machine.clone();
            let twice = again.step(Event::Turn, walk.facts(), walk.now);
            assert_eq!(
                (written(&again), twice.moved, twice.let_go),
                (written(machine), false, 0),
                "{said}"
            );
        }
        if let Some(code) = release
            && machine.up.is_none()
        {
            assert!(
                !walk.held_since[index(code)],
                "a release given after a hold: {said}"
            );
        }
        // Left alone, it is let go of in half a second, or five seconds
        // with keys down that nothing has, once the session is shown.
        let alone = if machine.down.is_empty() {
            Some(HELD_BACK)
        } else {
            (machine.holder() == Holder::Nothing).then_some(STUCK)
        };
        if let Some(alone) = alone.filter(|_| !walk.unshown) {
            let mut left = machine.clone();
            let _ = left.step(Event::Turn, walk.facts(), walk.now);
            let _ = left.step(Event::Turn, walk.facts(), walk.now + alone);
            assert_eq!(left.phase, Phase::Free, "left alone: {said}");
        }
    }

    /// Every sequence of `depth` of `nexts` from `from`, skipping states
    /// already explored to at least `depth` with the same `nexts` set.
    fn every_sequence(
        from: &Walk,
        (nexts, depth): (&[Next], usize),
        seen: &mut Seen,
        visited: &mut std::collections::HashMap<MemoKey, usize>,
    ) {
        if depth == 0 {
            return;
        }
        let key = MemoKey::of(from);
        if visited.get(&key).is_some_and(|&done| done >= depth) {
            return;
        }
        visited.insert(key, depth);
        for next in nexts {
            let mut on = from.clone();
            let _ = walk(&mut on, *next, seen);
            every_sequence(&on, (nexts, depth - 1), seen, visited);
        }
    }

    /// Every sequence of six from a session as it is first, and of five
    /// from one taken over and not yet shown, and from a prompt up with a
    /// second to be put up besides it: the pairs of a state's class and an
    /// event's that came.
    fn reached() -> Seen {
        let mut seen = Seen::new();
        let mut visited = std::collections::HashMap::new();
        every_sequence(&start(false), (&NEXT, 6), &mut seen, &mut visited);
        every_sequence(&start(true), (&NEXT, 5), &mut seen, &mut visited);
        // A prompt up, another put up besides it before or after a key is
        // typed into the first, and the first's screen unplugged, among
        // every other step.
        let mut prompt = start(false);
        let _ = walk(&mut prompt, Next::To(Some(1)), &mut seen);
        let mut visited_two = std::collections::HashMap::new();
        every_sequence(&prompt, (&NEXT_OF_TWO, 5), &mut seen, &mut visited_two);
        seen
    }

    /// Where every sequence starts: a session as it is first, or, `taken
    /// over`, one taken over from a compositor before and not yet shown,
    /// written `~`.
    fn start(taken_over: bool) -> Walk {
        let mut machine = Machine::default();
        if taken_over {
            machine.take_over();
        }
        Walk {
            machine,
            up_now: None,
            unshown: taken_over,
            others: false,
            now: SINCE,
            pressed: [false, false],
            held_since: [false, false],
            taken_over,
            owed: None,
            trail: Vec::with_capacity(8),
        }
    }

    /// Where `trail` leads from where it starts, from a session `taken
    /// over` or not.
    fn replay(taken_over: bool, trail: &[Next]) -> Walk {
        let mut walk = start(taken_over);
        for next in trail {
            let _ = self::walk(&mut walk, *next, &mut Seen::new());
        }
        walk
    }

    /// What a step does in a state that only a sequence of steps leads
    /// to: the sequence, the step, the whole of the machine after, what
    /// becomes of the step, whether the keyboard is to be given out anew,
    /// how many keys are let go of, and when the hold is next due to end,
    /// in milliseconds.
    type Led = (
        bool,
        &'static [Next],
        Next,
        &'static str,
        &'static str,
        bool,
        usize,
        Option<u128>,
    );

    /// What `step` does after `trail`: the whole of the machine after, what
    /// becomes of the step, whether the keyboard is to be given out anew,
    /// how many keys are let go of, and when the hold is next due to end.
    fn led(
        taken_over: bool,
        trail: &[Next],
        step: Next,
    ) -> Option<(String, &'static str, bool, usize, Option<u128>)> {
        let mut walk = replay(taken_over, trail);
        let done = self::walk(&mut walk, step, &mut Seen::new());
        let due = walk.machine.ends().map(|due| due.as_millis());
        let written = written(&walk.machine);
        done.map(|done| (written, done.verdict, done.moved, done.let_go, due))
    }

    /// What each step does in each state that only a sequence of steps
    /// leads to, the pairs of a state's class and an event's that the
    /// table of named states has not.
    #[rustfmt::skip]
    const LED: &[Led] = &[
        (false, &[AD, AD, AD, LOCK, NONE], BU, "- all@1000 [A]", "withheld", false, 0, Some(6000)),
        (false, &[AD, AD, BD, LOCK, NONE], AU, "- all@1000 [B]", "withheld", false, 0, Some(6000)),
        (true, &[AD, AD, LOCK, NONE], CLICK, "- all@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, LOCK, NONE], AU, "- all@1000 [] coming", "withheld", false, 0, None),
        (true, &[AD, AD, LOCK, NONE], BD, "- all@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[AD, AD, LOCK, NONE], AD, "- all@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, LOCK, NONE], SHOWN, "- all@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[AD, AD, LOCK, NONE], P1, "P1 all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, LOCK, NONE], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AD, AD, LOCK, NONE], W100, "- all@1100 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, LOCK, NONE], BU, "- all@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, BD, LOCK, NONE], AU, "- all@1000 [B] coming", "withheld", false, 0, None),
        (false, &[AD, AD, AU, LOCK, NONE], AU, "- all@1000 []", "withheld", false, 0, Some(1500)),
        (true, &[AD, AU, LOCK, NONE], CLICK, "- all@1000 [] coming", "given", false, 0, None),
        (true, &[AD, AU, LOCK, NONE], AD, "- all@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AU, LOCK, NONE], SHOWN, "- all@1000 []", "given", false, 0, Some(1500)),
        (true, &[AD, AU, LOCK, NONE], P1, "P1 all@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, LOCK, NONE], LOCK, "lock free [] coming", "given", true, 0, None),
        (true, &[AD, AU, LOCK, NONE], W100, "- all@1100 [] coming", "given", false, 0, None),
        (true, &[AD, AU, LOCK, NONE], AU, "- all@1000 [] coming", "withheld", false, 0, None),
        (false, &[AD, P1, NONE, W5000, BD], AD, "- free [B] f[A]", "dropped", false, 0, None),
        (false, &[AD, AD, AD, AD, AD], BU, "- free [A]", "given", false, 0, None),
        (false, &[AD, AD, AD, AD, BD], AU, "- free [B]", "given", false, 0, None),
        (false, &[AD, AD, P1, NONE, W5000], AD, "- free [] f[A]", "dropped", false, 0, None),
        (false, &[AD, AD, AD, AD, AU], AU, "- free []", "given", false, 0, None),
        (true, &[], CLICK, "- half@1000 [] coming", "given", true, 0, None),
        (true, &[], AD, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[ANSWER, ANSWER, ANSWER, ANSWER], SHOWN, "- half@1000 []", "given", true, 0, Some(1500)),
        (true, &[ANSWER, ANSWER, ANSWER, ANSWER], P1, "P1+ half@1000 [] coming", "given", true, 0, None),
        (true, &[ANSWER, ANSWER, ANSWER, ANSWER], LOCK, "lock free [] coming", "given", true, 0, None),
        (true, &[ANSWER, ANSWER, ANSWER, ANSWER], W100, "- half@1100 [] coming", "given", true, 0, None),
        (true, &[], AU, "- half@1000 [] coming", "withheld", true, 0, None),
        (false, &[AD, AD, AD, P1, NONE], BU, "- half@1000 [A]", "withheld", false, 0, Some(6000)),
        (false, &[AD, AD, BD, P1, NONE], AU, "- half@1000 [B]", "withheld", false, 0, Some(6000)),
        (true, &[AD, AD, AD, AD], CLICK, "- half@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, AD], AU, "- half@1000 [] coming", "withheld", false, 0, None),
        (true, &[AD, AD, AD, AD], BD, "- half@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[AD], AD, "- half@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, AD, AD], SHOWN, "- half@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[AD, AD, AD, AD], P1, "P1 up-owed@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, AD], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, AD], W100, "- half@1100 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, AD], BU, "- half@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, AD, BD], AU, "- half@1000 [B] coming", "withheld", false, 0, None),
        (false, &[AD, P1, P2, W5000, NONE], AD, "- half@6000 [] f[A]", "dropped", false, 0, Some(6500)),
        (false, &[AD, AD, AU, P1, NONE], AU, "- half@1000 []", "withheld", false, 0, Some(1500)),
        (true, &[AD, AD, AD, AU], AD, "- half@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, AD, AU], P1, "P1+ half@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, AU], LOCK, "lock free [] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, AU], AU, "- half@1000 [] coming", "withheld", false, 0, None),
        (false, &[AD, AD, P1, ANSWER, NONE], BU, "- up@1000 [A]", "withheld", false, 0, Some(6000)),
        (true, &[AD, AD, P1, NONE], CLICK, "- half@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, P1, NONE], AU, "- half@1000 [] coming", "withheld", false, 0, None),
        (true, &[AD, AD, P1, NONE], BD, "- half@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[AD, AD, P1, NONE], AD, "- half@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, P1, NONE], SHOWN, "- half@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[AD, AD, P1, NONE], P1, "P1 up-owed@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, P1, NONE], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AD, AD, P1, NONE], W100, "- half@1100 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, P1, NONE], BU, "- half@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, BD, P1, NONE], AU, "- half@1000 [B] coming", "withheld", false, 0, None),
        (false, &[AD, AD, AD, LOCK, P1], CLICK, "P1 up@1000 [A]", "given", false, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, P1], AU, "P1 all@1000 []", "withheld", false, 0, Some(1500)),
        (false, &[AD, AD, AD, LOCK, P1], BD, "P1 all@1000 [AB]", "withheld", false, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, P1], AD, "P1 all@1000 [A]", "withheld", false, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, P1], W5000, "P1+ free [] f[A]", "given", true, 1, None),
        (false, &[AD, AD, AD, LOCK, P1], W100, "P1 all@1000 [A]", "given", false, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, P1], P2, "P2 all@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, P1], LOCK, "lock free [A]", "given", true, 0, None),
        (false, &[AD, AD, AD, LOCK, P1], NONE, "- all@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, P1], BU, "P1 all@1000 [A]", "withheld", false, 0, Some(6000)),
        (false, &[AD, AD, BD, LOCK, P1], AU, "P1 all@1000 [B]", "withheld", false, 0, Some(6000)),
        (true, &[AD, AD, LOCK, P1], CLICK, "P1 all@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, LOCK, P1], AU, "P1 all@1000 [] coming", "withheld", false, 0, None),
        (true, &[AD, AD, LOCK, P1], BD, "P1 all@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[AD, AD, LOCK, P1], AD, "P1 all@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, LOCK, P1], SHOWN, "P1 all@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[AD, AD, LOCK, P1], P2, "P2 all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, LOCK, P1], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AD, AD, LOCK, P1], NONE, "- all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, LOCK, P1], W100, "P1 all@1100 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, LOCK, P1], BU, "P1 all@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, BD, LOCK, P1], AU, "P1 all@1000 [B] coming", "withheld", false, 0, None),
        (false, &[AD, AD, AU, LOCK, P1], AU, "P1 all@1000 []", "withheld", false, 0, Some(1500)),
        (true, &[AD, AU, LOCK, P1], CLICK, "P1 all@1000 [] coming", "given", false, 0, None),
        (true, &[AD, AU, LOCK, P1], AD, "P1 all@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AU, LOCK, P1], SHOWN, "P1 all@1000 []", "given", false, 0, Some(1500)),
        (true, &[AD, AU, LOCK, P1], P2, "P2 all@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, LOCK, P1], LOCK, "lock free [] coming", "given", true, 0, None),
        (true, &[AD, AU, LOCK, P1], NONE, "- all@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, LOCK, P1], W100, "P1 all@1100 [] coming", "given", false, 0, None),
        (true, &[AD, AU, LOCK, P1], AU, "P1 all@1000 [] coming", "withheld", false, 0, None),
        (false, &[AD, AD, AD, P1, P2], BU, "P2 up-owed@1000 [A]", "withheld", false, 0, Some(6000)),
        (false, &[AD, AD, BD, P1, P2], AU, "P2 up-owed@1000 [B]", "withheld", false, 0, Some(6000)),
        (true, &[AD, AD, AD, P1], CLICK, "P1 up-owed@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, P1], AU, "P1+ half@1000 [] coming", "withheld", true, 0, None),
        (true, &[AD, AD, AD, P1], BD, "P1 up-owed@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[AD, AD, AD, P1], AD, "P1 up-owed@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, AD, P1], SHOWN, "P1 up-owed@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[AD, AD, AD, P1], P2, "P2 up-owed@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, P1], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, P1], NONE, "- half@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, P1], W100, "P1 up-owed@1100 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, P1], BU, "P1 up-owed@1000 [A] coming", "withheld", false, 0, None),
        (true, &[AD, AD, BD, P1], AU, "P1 up-owed@1000 [B] coming", "withheld", false, 0, None),
        (false, &[AD, AD, AD, P1, ANSWER], BU, "P1+@1000 free [A]", "given", false, 0, None),
        (false, &[AD, AD, BD, P1, ANSWER], AU, "P1+@1000 free [B]", "given", false, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], CLICK, "P1+@1000 free []", "given", false, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], AD, "P1+@1000 free [A]", "given", false, 0, None),
        (false, &[AD, P1, P2, ANSWER, W5000], AD, "P2+@1000 free [] f[A]", "dropped", false, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], W100, "P1+@1000 free []", "given", false, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], P2, "P2+ free []", "given", true, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], LOCK, "lock free []", "given", true, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], NONE, "- free []", "given", true, 0, None),
        (false, &[AD, P1, P2, ANSWER, W5000], AU, "P2+@1000 free []", "dropped", false, 0, None),
        (false, &[AD, AD, AU, P1, ANSWER], AU, "P1+@1000 free []", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, SHOWN], CLICK, "P1+@1000 free [A]", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, SHOWN], AU, "P1+@1000 half@1000 []", "given", false, 0, Some(1500)),
        (true, &[P1, AD, ANSWER, SHOWN], BD, "P1+@1000 half@1000 [AB]", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, SHOWN], AD, "P1+@1000 half@1000 [A]", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, SHOWN], W100, "P1+@1000 half@1000 [A]", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, SHOWN], P2, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[P1, AD, ANSWER, SHOWN], LOCK, "lock free [A]", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, SHOWN], NONE, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[P1, AD, ANSWER, SHOWN], BU, "P1+@1000 half@1000 [A]", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], CLICK, "P1+@1000 half@1000 [A] coming", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], AU, "P1+@1000 half@1000 [] coming", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], BD, "P1+@1000 half@1000 [AB] coming", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], AD, "P1+@1000 half@1000 [A] coming", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], SHOWN, "P1+@1000 half@1000 [A]", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], P2, "P2 up@1000 [A] coming", "given", true, 0, None),
        (true, &[AU, P1, AD, ANSWER], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AU, P1, AD, ANSWER], NONE, "- up@1000 [A] coming", "given", true, 0, None),
        (true, &[AU, P1, AD, ANSWER], W100, "P1+@1000 half@1100 [A] coming", "given", false, 0, None),
        (true, &[AU, P1, AD, ANSWER], BU, "P1+@1000 half@1000 [A] coming", "given", false, 0, None),
        (true, &[P1, AD, BD, ANSWER], AU, "P1+@1000 half@1000 [B] coming", "given", false, 0, None),
        (true, &[AU, P1, ANSWER, SHOWN], CLICK, "P1+@1000 free []", "given", false, 0, None),
        (true, &[AU, P1, ANSWER, SHOWN], AD, "P1+@1000 half@1000 [A]", "given", false, 0, None),
        (true, &[AU, P1, ANSWER, SHOWN], W500, "P1+@1000 free []", "given", false, 0, None),
        (true, &[AU, P1, ANSWER, SHOWN], W100, "P1+@1000 half@1000 []", "given", false, 0, Some(1500)),
        (true, &[AU, P1, ANSWER, SHOWN], P2, "P2+ free []", "given", true, 0, None),
        (true, &[AU, P1, ANSWER, SHOWN], LOCK, "lock free []", "given", true, 0, None),
        (true, &[AU, P1, ANSWER, SHOWN], NONE, "- half@1000 []", "given", true, 0, Some(1500)),
        (true, &[AU, P1, ANSWER, SHOWN], AU, "P1+@1000 half@1000 []", "given", false, 0, Some(1500)),
        (true, &[AD, AU, P1, ANSWER], CLICK, "P1+@1000 half@1000 [] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, ANSWER], AD, "P1+@1000 half@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, ANSWER], SHOWN, "P1+@1000 half@1000 []", "given", false, 0, Some(1500)),
        (true, &[AD, AU, P1, ANSWER], P2, "P2+ half@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, ANSWER], LOCK, "lock free [] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, ANSWER], NONE, "- half@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, ANSWER], W100, "P1+@1000 half@1100 [] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, ANSWER], AU, "P1+@1000 half@1000 [] coming", "given", false, 0, None),
        (false, &[AD, P1, P2, W5000, BD], AD, "P2+ free [B] f[A]", "dropped", false, 0, None),
        (false, &[AD, AD, AD, AD, P1], BU, "P1+ free [A]", "given", false, 0, None),
        (false, &[AD, AD, AD, BD, P1], AU, "P1+ free [B]", "given", false, 0, None),
        (false, &[AD, AD, P1, P2, W5000], AD, "P2+ free [] f[A]", "dropped", false, 0, None),
        (false, &[AD, AD, AD, AU, P1], AU, "P1+ free []", "given", false, 0, None),
        (true, &[AU, P1, AD, SHOWN], CLICK, "P1+ free [A]", "given", false, 0, None),
        (true, &[AU, P1, AD, SHOWN], AU, "P1+ half@1000 []", "given", false, 0, Some(1500)),
        (true, &[AU, P1, AD, SHOWN], BD, "P1+ half@1000 [AB]", "given", false, 0, None),
        (true, &[AU, P1, AD, SHOWN], AD, "P1+ half@1000 [A]", "given", false, 0, None),
        (true, &[AU, P1, AD, SHOWN], W100, "P1+ half@1000 [A]", "given", false, 0, None),
        (true, &[AU, P1, AD, SHOWN], P2, "P2 up-owed@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[AU, P1, AD, SHOWN], LOCK, "lock free [A]", "given", true, 0, None),
        (true, &[AU, P1, AD, SHOWN], NONE, "- half@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[AU, P1, AD, SHOWN], BU, "P1+ half@1000 [A]", "given", false, 0, None),
        (true, &[P1, AD, BD, SHOWN], AU, "P1+ half@1000 [B]", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], CLICK, "P1+ half@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], AU, "P1+ half@1000 [] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], BD, "P1+ half@1000 [AB] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], AD, "P1+ half@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], SHOWN, "P1+ half@1000 [A]", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], P2, "P2 up-owed@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, AD], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, AD], NONE, "- half@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, AD], W100, "P1+ half@1100 [A] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, AD], BU, "P1+ half@1000 [A] coming", "given", false, 0, None),
        (true, &[AU, P1, AD, BD], AU, "P1+ half@1000 [B] coming", "given", false, 0, None),
        (true, &[AD, AU, P1, SHOWN], AU, "P1+ half@1000 []", "given", false, 0, Some(1500)),
        (true, &[AD, AD, AU, P1], CLICK, "P1+ half@1000 [] coming", "given", false, 0, None),
        (true, &[AD, AD, AU, P1], AD, "P1+ half@1000 [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AU, P1], SHOWN, "P1+ half@1000 []", "given", false, 0, Some(1500)),
        (true, &[AD, AD, AU, P1], P2, "P2+ half@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AD, AU, P1], LOCK, "lock free [] coming", "given", true, 0, None),
        (true, &[AD, AD, AU, P1], NONE, "- half@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AD, AU, P1], W100, "P1+ half@1100 [] coming", "given", false, 0, None),
        (true, &[AD, AD, AU, P1], AU, "P1+ half@1000 [] coming", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], CLICK, "P1+ free [A]", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], AU, "P1+ free []", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], BD, "P1+ free [AB]", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], AD, "P1+ free [A]", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], W5000, "P1+ free [A]", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], W100, "P1+ free [A]", "given", false, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], P2, "P2 up-owed@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[P1, AD, SHOWN, CLICK], LOCK, "lock free [A]", "given", true, 0, None),
        (true, &[P1, AD, SHOWN, CLICK], NONE, "- half@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[P1, AD, SHOWN, CLICK], BU, "P1+ free [A]", "given", false, 0, None),
        (false, &[AD, AD, AD, AD, LOCK], BU, "lock free [A]", "given", false, 0, None),
        (false, &[AD, AD, AD, BD, LOCK], AU, "lock free [B]", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], CLICK, "lock free [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], AU, "lock free [] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], BD, "lock free [AB] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], AD, "lock free [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], SHOWN, "lock free [A]", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], P1, "P1 all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, LOCK], NONE, "- all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, AD, LOCK], W100, "lock free [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AD, LOCK], BU, "lock free [A] coming", "given", false, 0, None),
        (true, &[AD, AD, BD, LOCK], AU, "lock free [B] coming", "given", false, 0, None),
        (false, &[AD, P1, NONE, W5000, LOCK], AD, "lock free [] f[A]", "dropped", false, 0, None),
        (false, &[AD, AD, AD, AU, LOCK], AU, "lock free []", "given", false, 0, None),
        (true, &[AD, AD, AU, LOCK], CLICK, "lock free [] coming", "given", false, 0, None),
        (true, &[AD, AD, AU, LOCK], AD, "lock free [A] coming", "given", false, 0, None),
        (true, &[AD, AD, AU, LOCK], SHOWN, "lock free []", "given", false, 0, None),
        (true, &[AD, AD, AU, LOCK], P1, "P1 all@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AD, AU, LOCK], NONE, "- all@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AD, AU, LOCK], W100, "lock free [] coming", "given", false, 0, None),
        (true, &[AD, AD, AU, LOCK], AU, "lock free [] coming", "given", false, 0, None),
        (false, &[AD, AD, LOCK, P1, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, LOCK, P1, UNPLUG], AU, "- all@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[AD, AD, LOCK, P1, UNPLUG], BD, "- all@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, LOCK, P1, UNPLUG], AD, "- all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, LOCK, P1, UNPLUG], W5000, "- free [] f[A]", "given", true, 1, None),
        (false, &[AD, AD, LOCK, P1, UNPLUG], BU, "- all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, BD, LOCK, P1, UNPLUG], AU, "- all@1000 [B]", "withheld", true, 0, Some(6000)),
        (true, &[AD, LOCK, P1, UNPLUG], CLICK, "- all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, LOCK, P1, UNPLUG], AU, "- all@1000 [] coming", "withheld", true, 0, None),
        (true, &[AD, LOCK, P1, UNPLUG], BD, "- all@1000 [AB] coming", "withheld", true, 0, None),
        (true, &[AD, LOCK, P1, UNPLUG], AD, "- all@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, LOCK, P1, UNPLUG], SHOWN, "- all@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[AD, LOCK, P1, UNPLUG], BU, "- all@1000 [A] coming", "withheld", true, 0, None),
        (false, &[AD, AU, LOCK, P1, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (false, &[AD, AU, LOCK, P1, UNPLUG], AD, "- all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AU, LOCK, P1, UNPLUG], W500, "- free []", "given", true, 0, None),
        (false, &[AD, AU, LOCK, P1, UNPLUG], AU, "- all@1000 []", "withheld", true, 0, Some(1500)),
        (true, &[AU, LOCK, P1, UNPLUG], CLICK, "- all@1000 [] coming", "given", true, 0, None),
        (true, &[AU, LOCK, P1, UNPLUG], AD, "- all@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AU, LOCK, P1, UNPLUG], SHOWN, "- all@1000 []", "given", true, 0, Some(1500)),
        (true, &[AU, LOCK, P1, UNPLUG], AU, "- all@1000 [] coming", "withheld", true, 0, None),
        (false, &[AD, AD, P1, P2, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, P1, P2, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[AD, AD, P1, P2, UNPLUG], BD, "- half@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, P1, P2, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, P1, P2, UNPLUG], W5000, "- free [] f[A]", "given", true, 1, None),
        (false, &[AD, AD, P1, P2, UNPLUG], BU, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, BD, P1, P2, UNPLUG], AU, "- half@1000 [B]", "withheld", true, 0, Some(6000)),
        (true, &[AD, AD, P1, UNPLUG], CLICK, "- half@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, P1, UNPLUG], AU, "- half@1000 [] coming", "withheld", true, 0, None),
        (true, &[AD, AD, P1, UNPLUG], BD, "- half@1000 [AB] coming", "withheld", true, 0, None),
        (true, &[AD, AD, P1, UNPLUG], AD, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, AD, P1, UNPLUG], SHOWN, "- half@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[AD, AD, P1, UNPLUG], BU, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, BD, P1, UNPLUG], AU, "- half@1000 [B] coming", "withheld", true, 0, None),
        (false, &[AD, AD, P1, ANSWER, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, P1, ANSWER, UNPLUG], AU, "- free []", "withheld", true, 0, None),
        (false, &[AD, AD, P1, ANSWER, UNPLUG], BD, "- up@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, P1, ANSWER, UNPLUG], AD, "- up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, P1, ANSWER, UNPLUG], BU, "- up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, BD, P1, ANSWER, UNPLUG], AU, "- up@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AU, P1, ANSWER, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (false, &[AD, AU, P1, ANSWER, UNPLUG], AD, "- free [A]", "given", true, 0, None),
        (false, &[AD, AU, P1, ANSWER, UNPLUG], AU, "- free []", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, UNPLUG], CLICK, "- up@1000 [A] coming", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, UNPLUG], AU, "- half@1000 [] coming", "withheld", true, 0, None),
        (true, &[P1, AD, ANSWER, UNPLUG], BD, "- up@1000 [AB] coming", "withheld", true, 0, None),
        (true, &[P1, AD, ANSWER, UNPLUG], AD, "- up@1000 [A] coming", "withheld", true, 0, None),
        (true, &[P1, AD, ANSWER, UNPLUG], SHOWN, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[P1, AD, ANSWER, UNPLUG], BU, "- up@1000 [A] coming", "withheld", true, 0, None),
        (true, &[P1, ANSWER, SHOWN, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (true, &[P1, ANSWER, SHOWN, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (true, &[P1, ANSWER, SHOWN, UNPLUG], W500, "- free []", "given", true, 0, None),
        (true, &[P1, ANSWER, SHOWN, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (true, &[AU, P1, ANSWER, UNPLUG], CLICK, "- half@1000 [] coming", "given", true, 0, None),
        (true, &[AU, P1, ANSWER, UNPLUG], AD, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AU, P1, ANSWER, UNPLUG], SHOWN, "- half@1000 []", "given", true, 0, Some(1500)),
        (true, &[AU, P1, ANSWER, UNPLUG], AU, "- half@1000 [] coming", "withheld", true, 0, None),
        (false, &[AD, AD, AD, P1, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, AD, P1, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[AD, AD, AD, P1, UNPLUG], BD, "- half@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, AD, P1, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, AD, P1, UNPLUG], BU, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, BD, P1, UNPLUG], AU, "- half@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, AU, P1, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (false, &[AD, AD, AU, P1, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, P1, P2, W5000, UNPLUG], AD, "P2+ free [] f[A]", "dropped", false, 0, None),
        (false, &[AD, P1, P2, W5000, UNPLUG], AU, "P2+ free []", "dropped", false, 0, None),
        (false, &[AD, AD, AU, P1, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (true, &[P1, AD, SHOWN, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[P1, AD, SHOWN, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (true, &[P1, AD, SHOWN, UNPLUG], BD, "- half@1000 [AB]", "withheld", true, 0, Some(6000)),
        (true, &[P1, AD, SHOWN, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (true, &[P1, AD, SHOWN, UNPLUG], BU, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (true, &[AU, P1, AD, UNPLUG], CLICK, "- half@1000 [A] coming", "given", true, 0, None),
        (true, &[AU, P1, AD, UNPLUG], AU, "- half@1000 [] coming", "withheld", true, 0, None),
        (true, &[AU, P1, AD, UNPLUG], BD, "- half@1000 [AB] coming", "withheld", true, 0, None),
        (true, &[AU, P1, AD, UNPLUG], AD, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AU, P1, AD, UNPLUG], SHOWN, "- half@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[AU, P1, AD, UNPLUG], BU, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[P1, AD, BD, UNPLUG], AU, "- half@1000 [B] coming", "withheld", true, 0, None),
        (true, &[AU, P1, SHOWN, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (true, &[AU, P1, SHOWN, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (true, &[AU, P1, SHOWN, UNPLUG], W500, "- half@1500 []", "given", true, 0, Some(2000)),
        (true, &[AU, P1, SHOWN, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (true, &[AD, AU, P1, UNPLUG], CLICK, "- half@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, P1, UNPLUG], AD, "- half@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, AU, P1, UNPLUG], SHOWN, "- half@1000 []", "given", true, 0, Some(1500)),
        (true, &[AD, AU, P1, UNPLUG], AU, "- half@1000 [] coming", "withheld", true, 0, None),
        (false, &[AD, AD, AD, LOCK, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, UNPLUG], AU, "- all@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[AD, AD, AD, LOCK, UNPLUG], BD, "- all@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, UNPLUG], AD, "- all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, AD, LOCK, UNPLUG], BU, "- all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, BD, LOCK, UNPLUG], AU, "- all@1000 [B]", "withheld", true, 0, Some(6000)),
        (true, &[AD, AD, LOCK, UNPLUG], CLICK, "- all@1000 [A] coming", "given", true, 0, None),
        (true, &[AD, AD, LOCK, UNPLUG], AU, "- all@1000 [] coming", "withheld", true, 0, None),
        (true, &[AD, AD, LOCK, UNPLUG], BD, "- all@1000 [AB] coming", "withheld", true, 0, None),
        (true, &[AD, AD, LOCK, UNPLUG], AD, "- all@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, AD, LOCK, UNPLUG], SHOWN, "- all@1000 [A]", "given", true, 0, Some(6000)),
        (true, &[AD, AD, LOCK, UNPLUG], BU, "- all@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, BD, LOCK, UNPLUG], AU, "- all@1000 [B] coming", "withheld", true, 0, None),
        (false, &[AD, AD, AU, LOCK, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (false, &[AD, AD, AU, LOCK, UNPLUG], AD, "- all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, AD, AU, LOCK, UNPLUG], AU, "- all@1000 []", "withheld", true, 0, Some(1500)),
        (true, &[AD, AU, LOCK, UNPLUG], CLICK, "- all@1000 [] coming", "given", true, 0, None),
        (true, &[AD, AU, LOCK, UNPLUG], AD, "- all@1000 [A] coming", "withheld", true, 0, None),
        (true, &[AD, AU, LOCK, UNPLUG], SHOWN, "- all@1000 []", "given", true, 0, Some(1500)),
        (true, &[AD, AU, LOCK, UNPLUG], AU, "- all@1000 [] coming", "withheld", true, 0, None),
        (false, &[BOTH, AD, AD, AD, ANSWER], CLICK, "P1+@1000 free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG1], CLICK, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, ANSWER], AU, "P1+@1000 free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG1], AU, "P2+ free []", "withheld", true, 0, None),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG], AU, "- free []", "withheld", true, 0, None),
        (false, &[BOTH, AD, AD, AD, ANSWER], BD, "P1+@1000 free [AB] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG1], BD, "P2 up@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG], BD, "- up@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, ANSWER], AD, "P1+@1000 free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG1], AD, "P2 up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG], AD, "- up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, ANSWER], W100, "P1+@1000 free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, ANSWER], P2, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, ANSWER], LOCK, "lock free [A]", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AD, ANSWER], NONE, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, ANSWER], BU, "P1+@1000 free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG1], BU, "P2 up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, ANSWER, UNPLUG], BU, "- up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, BD, ANSWER], AU, "P1+@1000 free [B] beside", "given", false, 0, None),
        (false, &[BOTH, AD, BD, ANSWER, UNPLUG1], AU, "P2 up@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, BD, ANSWER, UNPLUG], AU, "- up@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AU, ANSWER], CLICK, "P1+@1000 free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AU, ANSWER, UNPLUG1], CLICK, "P2+ free []", "given", true, 0, None),
        (false, &[BOTH, AD, AU, ANSWER, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AU, ANSWER], AD, "P1+@1000 free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AU, ANSWER, UNPLUG1], AD, "P2+ free [A]", "given", true, 0, None),
        (false, &[BOTH, AD, AU, ANSWER, UNPLUG], AD, "- free [A]", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AU, ANSWER], W100, "P1+@1000 free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AU, ANSWER], P2, "P2+ free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AU, ANSWER], LOCK, "lock free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AU, ANSWER], NONE, "- free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AU, ANSWER], AU, "P1+@1000 free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AU, ANSWER, UNPLUG1], AU, "P2+ free []", "given", true, 0, None),
        (false, &[BOTH, AD, AU, ANSWER, UNPLUG], AU, "- free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AD, AD], CLICK, "P1+ free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, UNPLUG1], CLICK, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, AD], AU, "P1+ free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, UNPLUG1], AU, "P2 all@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[BOTH, AD, AD, AD, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[BOTH, AD, AD, AD, AD], BD, "P1+ free [AB] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, UNPLUG1], BD, "P2 all@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, UNPLUG], BD, "- half@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD], AD, "P1+ free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, UNPLUG1], AD, "P2 all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, AD], W100, "P1+ free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, AD], P2, "P2 all@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, AD], LOCK, "lock free [A]", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AD, AD], NONE, "- half@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, AD], BU, "P1+ free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, UNPLUG1], BU, "P2 all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, UNPLUG], BU, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, BD], AU, "P1+ free [B] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, BD, UNPLUG1], AU, "P2 all@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, BD, UNPLUG], AU, "- half@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, AU], CLICK, "P1+ free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AU, UNPLUG1], CLICK, "P2+ free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AU, UNPLUG], CLICK, "- free []", "given", true, 0, None),
        (false, &[BOTH], AD, "P1+ free [A] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AU, UNPLUG1], AD, "P2 all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AU, UNPLUG], AD, "- half@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[BOTH, AD, AD, AD, AU], W100, "P1+ free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AD, AU], P2, "P2 all@1000 []", "given", true, 0, Some(1500)),
        (false, &[BOTH, AD, AD, AD, AU], LOCK, "lock free []", "given", true, 0, None),
        (false, &[BOTH, AD, AD, AD, AU], NONE, "- half@1000 []", "given", true, 0, Some(1500)),
        (false, &[BOTH, AD, AD, AD, AU], AU, "P1+ free [] beside", "given", false, 0, None),
        (false, &[BOTH, AD, AD, AU, UNPLUG1], AU, "P2 all@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[BOTH, AD, AD, AU, UNPLUG], AU, "- half@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[P1, AD, LOCK, BOTH, UNPLUG1], CLICK, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[P1, AD, LOCK, BOTH, UNPLUG1], AU, "P2 all@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[P1, AD, LOCK, BOTH, UNPLUG1], BD, "P2 all@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, LOCK, BOTH, UNPLUG1], AD, "P2 all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, LOCK, BOTH, UNPLUG1], W5000, "P2+ free [] f[A]", "given", true, 1, None),
        (false, &[P1, AD, LOCK, BOTH, UNPLUG1], BU, "P2 all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AU, LOCK, BOTH, UNPLUG1], CLICK, "P2+ free []", "given", true, 0, None),
        (false, &[P1, AU, LOCK, BOTH, UNPLUG1], AD, "P2 all@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AU, LOCK, BOTH, UNPLUG1], W500, "P2+ free []", "given", true, 0, None),
        (false, &[P1, AU, LOCK, BOTH, UNPLUG1], AU, "P2 all@1000 []", "withheld", true, 0, Some(1500)),
        (false, &[P1, AD, NONE, BOTH, UNPLUG1], CLICK, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[P1, AD, NONE, BOTH, UNPLUG1], AU, "P2+ free []", "withheld", true, 0, None),
        (false, &[P1, AD, NONE, BOTH, UNPLUG1], BD, "P2 up-owed@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, NONE, BOTH, UNPLUG1], AD, "P2 up-owed@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, NONE, BOTH, UNPLUG1], W5000, "P2+ free [] f[A]", "given", true, 1, None),
        (false, &[P1, AD, NONE, BOTH, UNPLUG1], BU, "P2 up-owed@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, ANSWER, BOTH, UNPLUG1], CLICK, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[P1, AD, ANSWER, BOTH, UNPLUG1], AU, "P2+ free []", "withheld", true, 0, None),
        (false, &[P1, AD, ANSWER, BOTH, UNPLUG1], BD, "P2 up@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, ANSWER, BOTH, UNPLUG1], AD, "P2 up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, ANSWER, BOTH, UNPLUG1], BU, "P2 up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AU, ANSWER, BOTH, UNPLUG1], CLICK, "P2+ free []", "given", true, 0, None),
        (false, &[P1, AU, ANSWER, BOTH, UNPLUG1], AD, "P2+ free [A]", "given", true, 0, None),
        (false, &[P1, AU, ANSWER, BOTH, UNPLUG1], AU, "P2+ free []", "given", true, 0, None),
        (false, &[P1, AD, AD, BOTH, UNPLUG1], CLICK, "P2 up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[P1, AD, AD, BOTH, UNPLUG1], AU, "P2+ free []", "withheld", true, 0, None),
        (false, &[P1, AD, AD, BOTH, UNPLUG1], BD, "P2 up-owed@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, AD, BOTH, UNPLUG1], AD, "P2 up-owed@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, AD, BOTH, UNPLUG1], BU, "P2 up-owed@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, BD, BOTH, UNPLUG1], AU, "P2 up-owed@1000 [B]", "withheld", true, 0, Some(6000)),
        (false, &[P1, AD, AU, BOTH, UNPLUG1], CLICK, "P2+ free []", "given", true, 0, None),
        (false, &[P1, AD, AU, BOTH, UNPLUG1], AD, "P2+ free [A]", "given", true, 0, None),
        (false, &[P1, AD, AU, BOTH, UNPLUG1], AU, "P2+ free []", "given", true, 0, None),
        (false, &[P1, AU, BOTH, AD, AU], AD, "P1+ free [A] beside", "given", false, 0, None),
        (false, &[P1, AD, ANSWER, BOTH, BD], P1, "P1+@1000 free [AB]", "given", false, 0, None),
        (false, &[P1, ANSWER, BOTH, AD, AU], P1, "P1+@1000 free []", "given", false, 0, None),
        (false, &[P1, AD, AD, BOTH, BD], P1, "P1+ free [AB]", "given", false, 0, None),
        (false, &[P1, AU, BOTH, AD, AU], P1, "P1+ free []", "given", false, 0, None),
        // Typed into beside another, which goes: a prompt put up in its
        // place has the keyboard at once.
        (false, &[P1, BOTH, AD, AU], OTHER_GOES, "P1+ free []", "given", false, 0, None),
        (false, &[P1, BOTH, AD, AU, OTHER_GOES], P2, "P2+ free []", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, NONE], CLICK, "- up@1000 [A] coming", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, NONE], AU, "- half@1000 [] coming", "withheld", false, 0, None),
        (true, &[P1, AD, ANSWER, NONE], BD, "- up@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[P1, AD, ANSWER, NONE], AD, "- up@1000 [A] coming", "withheld", false, 0, None),
        (true, &[P1, AD, ANSWER, NONE], SHOWN, "- up@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[P1, AD, ANSWER, NONE], P1, "P1 up@1000 [A] coming", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, NONE], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, NONE], W100, "- up@1100 [A] coming", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, NONE], BU, "- up@1000 [A] coming", "withheld", false, 0, None),
        (false, &[AD, BD, P1, ANSWER, P2], CLICK, "P2 up@1000 [AB]", "given", false, 0, Some(6000)),
        (false, &[AD, P1, ANSWER, P2, UNPLUG], CLICK, "- up@1000 [A]", "given", true, 0, Some(6000)),
        (false, &[AD, P1, ANSWER, W100, P2], AU, "P2+ free []", "withheld", true, 0, None),
        (false, &[AD, P1, ANSWER, P2, UNPLUG], AU, "- free []", "withheld", true, 0, None),
        (false, &[AD, P1, ANSWER, W100, P2], BD, "P2 up@1100 [AB]", "withheld", false, 0, Some(6100)),
        (false, &[AD, P1, ANSWER, P2, UNPLUG], BD, "- up@1000 [AB]", "withheld", true, 0, Some(6000)),
        (false, &[AD, BD, P1, ANSWER, P2], AD, "P2 up@1000 [AB]", "withheld", false, 0, Some(6000)),
        (false, &[AD, P1, ANSWER, P2, UNPLUG], AD, "- up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, BD, P1, ANSWER, P2], W5000, "P2+ free [] f[AB]", "given", true, 2, None),
        (false, &[AD, P1, ANSWER, P2, UNPLUG], W5000, "- free [] f[A]", "given", true, 1, None),
        (false, &[AD, BD, P1, ANSWER, P2], W100, "P2 up@1000 [AB]", "given", false, 0, Some(6000)),
        (false, &[AD, BD, P1, ANSWER, P2], P1, "P1 up@1000 [AB]", "given", true, 0, Some(6000)),
        (false, &[AD, BD, P1, ANSWER, P2], LOCK, "lock free [AB]", "given", true, 0, None),
        (false, &[AD, BD, P1, ANSWER, P2], NONE, "- up@1000 [AB]", "given", true, 0, Some(6000)),
        (false, &[AD, P1, ANSWER, W100, P2], BU, "P2 up@1100 [A]", "withheld", false, 0, Some(6100)),
        (false, &[AD, P1, ANSWER, P2, UNPLUG], BU, "- up@1000 [A]", "withheld", true, 0, Some(6000)),
        (false, &[AD, BD, P1, ANSWER, P2], AU, "P2 up@1000 [B]", "withheld", false, 0, Some(6000)),
        (true, &[P1, AD, ANSWER, P2], CLICK, "P2 up@1000 [A] coming", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, P2], AU, "P2+ half@1000 [] coming", "withheld", true, 0, None),
        (true, &[P1, AD, ANSWER, P2], BD, "P2 up@1000 [AB] coming", "withheld", false, 0, None),
        (true, &[P1, AD, ANSWER, P2], AD, "P2 up@1000 [A] coming", "withheld", false, 0, None),
        (true, &[P1, AD, ANSWER, P2], SHOWN, "P2 up@1000 [A]", "given", false, 0, Some(6000)),
        (true, &[P1, AD, ANSWER, P2], P1, "P1 up@1000 [A] coming", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, P2], LOCK, "lock free [A] coming", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, P2], NONE, "- up@1000 [A] coming", "given", true, 0, None),
        (true, &[P1, AD, ANSWER, P2], W100, "P2 up@1100 [A] coming", "given", false, 0, None),
        (true, &[P1, AD, ANSWER, P2], BU, "P2 up@1000 [A] coming", "withheld", false, 0, None),
        (false, &[P1, AD, NONE, P2, CLICK, NONE], AU, "- free []", "withheld", true, 0, None),
    ];

    #[test]
    fn each_step_after_each_sequence_comes_to_what_the_table_says() {
        for &(taken_over, trail, step, after, verdict, moved, let_go, due) in LED {
            let wanted = (after.to_owned(), verdict, moved, let_go, due);
            let seen = led(taken_over, trail, step);
            assert_eq!(
                seen,
                Some(wanted),
                "{step:?} after {trail:?}, taken over {taken_over}"
            );
        }
    }

    #[test]
    fn every_sequence_keeps_what_the_machine_promises_and_the_table_has_each_pair() {
        let reached = reached();
        let named = TABLE.iter().map(|&(state, event, ..)| {
            let (machine, event, facts, now) = setup(state, event);
            (class(&machine), event_class(&machine, event, &facts, now))
        });
        let led = LED.iter().filter_map(|&(taken_over, trail, step, ..)| {
            let mut walk = replay(taken_over, trail);
            let prepared = prepare(&mut walk, step);
            prepared.map(|(event, _)| {
                let facts = walk.facts();
                let class = class(&walk.machine);
                (class, event_class(&walk.machine, event, &facts, walk.now))
            })
        });
        let tabled: std::collections::BTreeSet<_> = named.chain(led).collect();
        let missing: Vec<_> = reached
            .iter()
            .filter(|(pair, _)| !tabled.contains(*pair))
            .collect();
        let none: Vec<(&(String, String), &String)> = Vec::new();
        assert_eq!(
            missing, none,
            "pairs not in the table, and what led to each"
        );
    }

    #[test]
    fn a_replacement_prompt_as_a_bystander_closes_in_the_same_step_has_the_keyboard() {
        let mut machine = Machine::default();
        let both = Facts {
            up_now: Some(Guard::Prompt(1)),
            others: &[2],
            unshown: false,
        };
        let _ = machine.step(Event::Turn, both.clone(), SINCE);
        let _ = machine.step(
            Event::Key {
                code: A,
                pressed: true,
            },
            both.clone(),
            SINCE,
        );
        let _ = machine.step(
            Event::Key {
                code: A,
                pressed: false,
            },
            both,
            SINCE,
        );
        // Prompt 1 and bystander 2 both close in the same step prompt 3 comes up.
        let done = machine.step(Event::Turn, facts(Some(Guard::Prompt(3))), SINCE);
        assert_eq!(
            (done.moved, machine.holder(), written(&machine)),
            (true, Holder::Prompt, "P3+ free []".to_owned())
        );
    }

    #[test]
    fn a_replacement_prompt_while_a_bystander_stays_up_has_the_keyboard() {
        let mut machine = Machine::default();
        let both = Facts {
            up_now: Some(Guard::Prompt(1)),
            others: &[2],
            unshown: false,
        };
        let _ = machine.step(Event::Turn, both.clone(), SINCE);
        let _ = machine.step(
            Event::Key {
                code: A,
                pressed: true,
            },
            both.clone(),
            SINCE,
        );
        let _ = machine.step(
            Event::Key {
                code: A,
                pressed: false,
            },
            both,
            SINCE,
        );
        // Prompt 1 is replaced by prompt 3 while bystander 2 stays up.
        let replaced = Facts {
            up_now: Some(Guard::Prompt(3)),
            others: &[2],
            unshown: false,
        };
        let done = machine.step(Event::Turn, replaced, SINCE);
        assert_eq!(
            (done.moved, machine.holder(), written(&machine)),
            (true, Holder::Prompt, "P3+ free []".to_owned())
        );
    }
}
