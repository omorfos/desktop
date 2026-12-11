//! The part of the session that runs all session: it locks the screen
//! when logind asks, and before the machine sleeps, and holds the sleep
//! back until the screen is locked, so that the machine never wakes
//! unlocked.
//!
//! logind lets a program delay sleep by holding a file it hands out
//! (`Inhibit`, in `delay` mode), and says when the machine is about to
//! sleep and when it has woken (`PrepareForSleep`). The compositor says
//! when the session is locked: a locker holds it, and nothing of the
//! session is on any screen. What to do when is [`Watch`], a value made
//! from what has been heard; the rest is plumbing.

use omorfos_i18n::Words;
use std::path::Path;
use std::sync::mpsc::{self, Sender};
use std::time::{Duration, Instant};

use omorfos_ipc::{Client, Reply, Request};
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::Type;
use zbus::names::{InterfaceName, MemberName};
use zbus::zvariant::{ObjectPath, OwnedFd, OwnedObjectPath, OwnedValue};

use crate::{Failure, Places, connect, shown};

/// logind, on the system's bus.
pub(crate) const LOGIND: &str = "org.freedesktop.login1";
/// Where its manager is.
pub(crate) const MANAGER_PATH: &str = "/org/freedesktop/login1";
/// What its manager is.
pub(crate) const MANAGER: &str = "org.freedesktop.login1.Manager";
/// What a session of its is.
const SESSION: &str = "org.freedesktop.login1.Session";

/// How long logind waits for sleep to be let go before it sleeps anyway,
/// where it does not say: its own default.
const DELAY: Duration = Duration::from_secs(5);

/// What is heard, from logind and from the compositor.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Heard {
    /// The machine is about to sleep, or has woken.
    Sleeping(bool),
    /// logind asks for the session to be locked.
    LockAsked,
    /// Whether the session is locked, as the compositor says.
    Locked(bool),
    /// Whether what the locker shows is covered on every screen, as the
    /// compositor says.
    Veiled(bool),
}

/// What is to be done about what was heard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Do {
    /// Ask the compositor to lock the session.
    Lock,
    /// Tell the compositor that the machine is about to sleep, for it to
    /// cover what the locker shows.
    Veil,
    /// Ask the compositor whether what the locker shows is covered, and
    /// say what it answers to [`Watch::checked`]: what it said before may
    /// be from before the machine last woke, read only after.
    Check,
    /// Let the machine sleep: once the session is locked, or once nothing
    /// will lock it, or once logind would not wait any longer.
    LetSleep {
        /// Whether it is to be said that the machine woke unlocked: it
        /// was to have been locked, and was not in time.
        warn: bool,
    },
    /// Tell the compositor that the machine has woken, and hold the next
    /// sleep back until it is let go.
    Wake,
}

/// What is known, and what is being waited for.
#[derive(Debug)]
pub(crate) struct Watch {
    /// How long logind waits for sleep to be let go.
    delay: Duration,
    /// Whether the session is locked.
    locked: bool,
    /// When the compositor was last asked to lock, until it has.
    asked: Option<Instant>,
    /// While the machine waits to sleep, when it is let go whatever
    /// happens.
    sleeping: Option<Instant>,
    /// Whether a sleep that was to be locked has been let go and the
    /// machine has not yet woken: logind no longer waits, and an unlock
    /// meanwhile would have it sleep, and wake, unlocked.
    going: bool,
}

impl Watch {
    /// Nothing heard yet, where logind waits `delay` for sleep to be let
    /// go.
    pub(crate) const fn new(delay: Duration) -> Self {
        Self {
            delay,
            locked: false,
            asked: None,
            sleeping: None,
            going: false,
        }
    }

    /// What to do on hearing `heard` at `now`.
    pub(crate) fn heard(&mut self, heard: Heard, now: Instant) -> Option<Do> {
        match heard {
            Heard::Locked(locked) => {
                let was = std::mem::replace(&mut self.locked, locked);
                // The locker asked for has come.
                self.asked = self.asked.filter(|_| !locked);
                // A sleep that was to be locked is locked whatever happens
                // before it: unlocked while it is held, or after it was let
                // go and before the machine sleeps, it is locked again.
                let about_to_sleep = self.sleeping.is_some() || self.going;
                if was && !locked && about_to_sleep {
                    return self.lock(now);
                }
                // Locked as the machine waits to sleep, what the locker
                // first drew is covered before it is let go: asked once,
                // however often the compositor says it is locked.
                let now_locked = locked && !was;
                self.sleeping.filter(|_| now_locked).map(|_| Do::Veil)
            }
            // Said covered, with a sleep held: asked, as what is said is
            // not known to be from after the compositor was told of it.
            Heard::Veiled(veiled) => self.sleeping.filter(|_| veiled).map(|_| Do::Check),
            // Told of every sleep, however covered it was last said to
            // be: told of none, it would neither cover the locker nor
            // refuse an unlock as the machine sleeps.
            Heard::Sleeping(true) if self.locked => {
                self.sleeping = Some(now + self.delay);
                Some(Do::Veil)
            }
            Heard::Sleeping(true) => {
                self.sleeping = Some(now + self.delay);
                self.lock(now)
            }
            // Woken, whether or not sleep was let go: logind may not have
            // waited. What held it then holds nothing now.
            Heard::Sleeping(false) => {
                self.sleeping = None;
                self.going = false;
                Some(Do::Wake)
            }
            Heard::LockAsked => self.lock(now),
        }
    }

    /// What to do once the compositor, told of the sleep, has answered
    /// whether what the locker shows is covered: let go of it if it is.
    pub(crate) fn checked(&mut self, veiled: bool) -> Option<Do> {
        let waiting = self.sleeping.take_if(|_| veiled);
        waiting.map(|_| self.let_go(false))
    }

    /// When sleep is to be let go of if nothing is heard before.
    pub(crate) const fn due(&self) -> Option<Instant> {
        self.sleeping
    }

    /// What to do once [`Self::due`] has come with nothing heard: it is
    /// said that the machine slept unlocked, unless it was locked and only
    /// the locker not yet covered.
    pub(crate) fn waited(&mut self) -> Option<Do> {
        let waiting = self.sleeping.take();
        waiting.map(|_| self.let_go(!self.locked))
    }

    /// What to do once the compositor has said that nothing will lock the
    /// session, since none is set to, or that it will not cover the
    /// locker, being too old to: the user is told of the first by the
    /// compositor, and the machine is not kept awake for either.
    pub(crate) fn refused(&mut self) -> Option<Do> {
        self.asked = None;
        let waiting = self.sleeping.take();
        waiting.map(|_| self.let_go(false))
    }

    /// Lets the machine sleep, a sleep that was to be locked until it has
    /// woken.
    const fn let_go(&mut self, warn: bool) -> Do {
        self.going = true;
        Do::LetSleep { warn }
    }

    /// Asks for the session to be locked, unless it is or has just been
    /// asked to be: a locker started twice is one too many.
    fn lock(&mut self, now: Instant) -> Option<Do> {
        let recently = self.asked.is_some_and(|at| now < at + self.delay);
        if self.locked || recently {
            return None;
        }
        self.asked = Some(now);
        Some(Do::Lock)
    }
}

/// Runs until the compositor ends, following the machine's radios, and
/// locking the session when logind asks and before the machine sleeps. A
/// machine without logind has nothing to lock before and nobody to ask,
/// and this only follows the radios.
///
/// # Errors
///
/// If the compositor cannot be reached, or logind's bus goes away.
pub fn watch(places: &Places) -> Result<(), Failure> {
    let compositor = places.compositor.as_deref();
    let compositor = compositor.ok_or("there is no compositor to lock the session of")?;
    let news = Client::connect(compositor);
    let news = news.and_then(|mut news| news.send(&Request::FollowLock).map(|()| news))?;
    let (radios, told, shown) = (
        places.rfkill.clone(),
        compositor.to_owned(),
        (places.session.clone(), places.locale.clone()),
    );
    let _ = omorfos_ipc::threads::start("omorfos-session: radios", move || {
        let (shown, locale) = shown;
        crate::radios::follow(&radios, &told, (shown.as_deref(), &locale));
    });
    // One before this may have ended while the machine slept, without
    // saying it woke: until told, the compositor would let nothing unlock
    // the session (ADR 127). Said unless logind says the machine is about
    // to sleep: where it cannot be asked, nothing else would say it.
    let Ok(bus) = connect(&places.system) else {
        woken(compositor)?;
        return ended(news);
    };
    // Listened to before sleep is held back, so that nothing said in
    // between goes unheard while it is.
    let signals = signals(&bus);
    // Said before sleep is held back, which may fail, and after what
    // logind says is listened to, so that a sleep it says is coming is
    // told to the compositor after this.
    if preparing(&bus) != Some(true) {
        woken(compositor)?;
    }
    // logind not being there is the one failure that is not one: anything
    // else, a logind too busy to answer in time, ends this, and it is
    // started again, here or once the machine has woken.
    let held = inhibit(&bus);
    if let Err(error) = &held
        && absent(error)
    {
        return ended(news);
    }
    let mut held = Some(held?);
    let mut watch = Watch::new(delay(&bus));
    let (tell, heard) = mpsc::channel();
    let (told, followed) = (tell.clone(), tell.clone());
    let _ = omorfos_ipc::threads::start("omorfos-session: signals", move || listen(signals, &told));
    let asked = compositor.to_owned();
    let _ = omorfos_ipc::threads::start("omorfos-session: news", move || {
        follow(news, &asked, &followed);
    });
    loop {
        // While nothing is due, as good as for ever: none is waited for
        // longer than an `Instant` can count.
        let due = watch
            .due()
            .map(|at| at.saturating_duration_since(Instant::now()));
        let mut done = match heard.recv_timeout(due.unwrap_or(Duration::MAX)) {
            Ok(Ok(heard)) => watch.heard(heard, Instant::now()),
            Ok(Err(ended)) => return ended,
            // Never cut off, since `tell` is kept here till the end: it
            // has waited.
            Err(_) => watch.waited(),
        };
        while let Some(action) = done.take() {
            done = match action {
                Do::Lock if ask(compositor, &lock()) => None,
                // Asked at once, as it may be covered already and say
                // nothing new.
                Do::Veil if ask(compositor, &Request::Sleeping { sleeping: true }) => {
                    Some(Do::Check)
                }
                Do::Lock | Do::Veil => watch.refused(),
                Do::Check => watch.checked(veiled(compositor)),
                Do::LetSleep { warn: warned } => {
                    drop(held.take());
                    if warned {
                        warn(places);
                    }
                    None
                }
                // As at the start: a logind too busy to hold sleep back
                // ends this, to be started again and hold it then, rather
                // than the next sleep coming before the lock.
                Do::Wake => {
                    // One not told would let nothing unlock the session:
                    // this ends, to be started again and tell it then.
                    woken(compositor)?;
                    held = Some(inhibit(&bus)?);
                    None
                }
            };
        }
    }
}

/// What is told by one of the threads that listen: something heard, or
/// that what it listened to has ended, and how.
type Told = Result<Heard, Result<(), Failure>>;

/// Holds the machine's next sleep back until what is returned is dropped.
fn inhibit(bus: &Connection) -> zbus::Result<OwnedFd> {
    let why = "The screen is locked before the machine sleeps";
    let asked = ("sleep", "omorfos", why, "delay");
    let reply = bus.call_method(Some(LOGIND), MANAGER_PATH, Some(MANAGER), "Inhibit", &asked);
    reply.and_then(|reply| reply.body().deserialize())
}

/// Whether `error` says that logind is not on the bus at all, as on a
/// machine without it.
fn absent(error: &zbus::Error) -> bool {
    let unknown = "org.freedesktop.DBus.Error.ServiceUnknown";
    matches!(error, zbus::Error::MethodError(name, ..) if name.as_str() == unknown)
}

/// How long logind waits for sleep to be let go.
fn delay(bus: &Connection) -> Duration {
    // Asked as any call is, and given up on as one is.
    let asked = (MANAGER, "InhibitDelayMaxUSec");
    let properties = Some("org.freedesktop.DBus.Properties");
    let reply = bus.call_method(Some(LOGIND), MANAGER_PATH, properties, "Get", &asked);
    let value: Option<OwnedValue> = reply.ok().and_then(|reply| reply.body().deserialize().ok());
    let said = value.and_then(|value| u64::try_from(value).ok());
    said.map_or(DELAY, Duration::from_micros)
}

/// Whether logind says the machine is about to sleep, if it says.
fn preparing(bus: &Connection) -> Option<bool> {
    let asked = (MANAGER, "PreparingForSleep");
    let properties = Some("org.freedesktop.DBus.Properties");
    let reply = bus.call_method(Some(LOGIND), MANAGER_PATH, properties, "Get", &asked);
    let value: Option<OwnedValue> = reply.ok().and_then(|reply| reply.body().deserialize().ok());
    value.and_then(|value| bool::try_from(value).ok())
}

/// Tells the compositor that the machine has woken.
///
/// # Errors
///
/// If it cannot be told. One too old to have covered the locker answers
/// that it does not know the request, and has nothing to show again.
fn woken(compositor: &Path) -> Result<(), Failure> {
    let told = Request::Sleeping { sleeping: false };
    let connected = Client::connect(compositor);
    let answer =
        connected.and_then(|mut client| client.send(&told).and_then(|()| client.receive()));
    answer.map(drop).map_err(Failure::from)
}

/// What logind says, from now on: that the machine is about to sleep or
/// has woken, and that this session is to be locked.
fn signals(bus: &Connection) -> zbus::Result<(MessageIterator, Option<OwnedObjectPath>)> {
    // Only what logind itself says is heard: the bus delivers a signal
    // from a name only if it comes from whoever has the name.
    let rule = zbus::MatchRule::builder()
        .msg_type(Type::Signal)
        .sender(LOGIND);
    let signals = rule.and_then(|rule| MessageIterator::for_match_rule(rule.build(), bus, None));
    let asked = bus.call_method(
        Some(LOGIND),
        MANAGER_PATH,
        Some(MANAGER),
        "GetSession",
        &("auto",),
    );
    // Outside a session nothing asks it to lock, and sleep still does.
    let session = asked.ok().and_then(|reply| reply.body().deserialize().ok());
    signals.map(|signals| (signals, session))
}

/// Tells what logind says until it can no longer be heard: its bus goes
/// away, or it could not be listened to at all.
fn listen(heard: zbus::Result<(MessageIterator, Option<OwnedObjectPath>)>, tell: &Sender<Told>) {
    // Nothing to tell, if it could not be listened to.
    let heard = heard.into_iter();
    heard.for_each(|(signals, session)| tell_signals(signals, session.as_ref(), tell));
    let _ = tell.send(Err(Err("logind can no longer be heard".into())));
}

/// Tells each thing logind says that is heeded, until it stops.
fn tell_signals(signals: MessageIterator, session: Option<&OwnedObjectPath>, tell: &Sender<Told>) {
    for message in signals.flatten() {
        let header = message.header();
        let said = header.interface().map(InterfaceName::as_str);
        let member = header.member().map(MemberName::as_str);
        let path = header.path().map(ObjectPath::as_str);
        let ours = session.map(|session| session.as_str());
        let heard = match (said, member) {
            (Some(MANAGER), Some("PrepareForSleep")) => message
                .body()
                .deserialize::<bool>()
                .ok()
                .map(Heard::Sleeping),
            // logind's `Unlock` is never heeded: a locked session is
            // opened by its user's secret and nothing else.
            (Some(SESSION), Some("Lock")) => (path == ours).then_some(Heard::LockAsked),
            _ => None,
        };
        if let Some(heard) = heard {
            let _ = tell.send(Ok(heard));
        }
    }
}

/// Waits for the compositor to end, hearing nothing else of it.
///
/// # Errors
///
/// If what it says cannot be read, which leaves no way to hear it end.
fn ended(mut news: Client) -> Result<(), Failure> {
    loop {
        if let Err(error) = news.receive() {
            return gone(error);
        }
    }
}

/// Tells whether the session is locked each time the compositor says it
/// changed, until the compositor ends, or says what cannot be read as
/// that: a failure, as this then no longer knows whether the session is
/// locked, to be started again rather than end as if it were meant to.
///
/// A compositor too old to say it alone, which answers that it does not
/// know what is asked, is followed by its whole state, from `compositor`,
/// as before: the watcher may be a newer version than the compositor
/// that starts it.
fn follow(mut news: Client, compositor: &Path, tell: &Sender<Told>) {
    let mut asked_again = false;
    let ended = loop {
        let lock = match news.receive() {
            Ok(Reply::Error { .. }) if !asked_again => {
                asked_again = true;
                let subscribed = Client::connect(compositor);
                match subscribed.and_then(|mut news| news.send(&Request::Subscribe).map(|()| news))
                {
                    Ok(subscribed) => news = subscribed,
                    Err(error) => break Err(error.into()),
                }
                continue;
            }
            Ok(reply) => reply.into_lock(),
            Err(error) => break gone(error),
        };
        let Some(lock) = lock else {
            break Err(Failure::from(
                "the compositor said what is not whether it is locked",
            ));
        };
        let _ = tell.send(Ok(Heard::Locked(lock.locked)));
        let _ = tell.send(Ok(Heard::Veiled(lock.veiled)));
    };
    let _ = tell.send(Err(ended));
}

/// What `error`, the end of hearing the compositor, means: that it ended,
/// closing the connection, or a failure.
fn gone(error: std::io::Error) -> Result<(), Failure> {
    if error.kind() == std::io::ErrorKind::UnexpectedEof {
        Ok(())
    } else {
        Err(error.into())
    }
}

/// What asks the compositor to lock the session, with the locker its
/// configuration names.
fn lock() -> Request {
    Request::Perform {
        action: serde_json::Value::from("lock"),
    }
}

/// Asks the compositor `asked`, and says whether it did not refuse: to
/// lock, because no locker is named, or to cover the locker, because it is
/// too old to know how. One that could not be asked at all may still do
/// it, and is waited for.
fn ask(compositor: &Path, asked: &Request) -> bool {
    let connected = Client::connect(compositor);
    let answer =
        connected.and_then(|mut client| client.send(asked).and_then(|()| client.receive()));
    !matches!(answer, Ok(Reply::Error { .. }))
}

/// Whether the compositor says, asked now, that what the locker shows is
/// covered: not, if it cannot be asked, and sleep is then held until
/// logind would wait no longer.
fn veiled(compositor: &Path) -> bool {
    let asked = |request: &Request| {
        let connected = Client::connect(compositor);
        connected.and_then(|mut client| client.send(request).and_then(|()| client.receive()))
    };
    // From a compositor too old to say it alone, as its whole state.
    let answer = match asked(&Request::LockState) {
        Ok(Reply::Error { .. }) => asked(&Request::State),
        answer => answer,
    };
    answer
        .ok()
        .and_then(Reply::into_lock)
        .is_some_and(|lock| lock.veiled)
}

/// Says that the machine slept before the session was locked, so that it
/// woke unlocked: shown, where it can be, once it has woken.
fn warn(places: &Places) {
    let bus = places.session.as_deref();
    let bus = bus.and_then(|address| connect(address).ok());
    let words = Words::in_locale(&omorfos_i18n::SESSION, &places.locale);
    let _ = bus.map(|bus| {
        let (title, body) = (
            words.say("unlocked-title", &[]),
            words.say("unlocked-body", &[]),
        );
        shown::warn(&bus, &title, &body)
    });
}

#[cfg(test)]
#[expect(
    clippy::disallowed_methods,
    reason = "a test ends with its threads, and one that cannot be started fails it"
)]
mod tests {
    use std::ffi::OsString;
    use std::path::PathBuf;
    use std::thread::JoinHandle;

    use super::*;
    use crate::stand_in::{self, Compositor, Daemon, Logind, SESSION};

    const DELAY: Duration = Duration::from_secs(5);

    fn after(start: Instant, seconds: u64) -> Instant {
        start + Duration::from_secs(seconds)
    }

    #[test]
    fn sleep_is_held_back_until_the_session_is_locked_and_its_locker_covered() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        assert_eq!(watch.heard(Heard::Locked(false), start), None);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Lock));
        assert_eq!(watch.due(), Some(after(start, 5)), "logind waits as long");
        let now = after(start, 1);
        assert_eq!(watch.heard(Heard::Locked(false), now), None, "not yet");
        // What the locker draws first, the time among it, is not to be
        // what the screen shows on waking.
        assert_eq!(watch.heard(Heard::Locked(true), now), Some(Do::Veil));
        assert_eq!(watch.heard(Heard::Locked(true), now), None, "asked once");
        assert_eq!(watch.due(), Some(after(start, 5)), "no longer than that");
        assert_eq!(watch.heard(Heard::Veiled(false), now), None, "not yet");
        // Said covered, it is asked, and let go on what it answers.
        assert_eq!(watch.heard(Heard::Veiled(true), now), Some(Do::Check));
        assert_eq!(watch.checked(false), None, "not as it answers");
        assert_eq!(watch.heard(Heard::Veiled(true), now), Some(Do::Check));
        let veiled = Some(Do::LetSleep { warn: false });
        assert_eq!(watch.checked(true), veiled);
        assert_eq!(watch.due(), None);
        assert_eq!(watch.waited(), None, "nothing more is let go");
        assert_eq!(watch.heard(Heard::Sleeping(false), now), Some(Do::Wake));
    }

    #[test]
    fn a_session_unlocked_while_its_sleep_is_held_is_locked_again_before_it_is_let_sleep() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Veil));
        let now = after(start, 1);
        assert_eq!(watch.heard(Heard::Locked(false), now), Some(Do::Lock));
        assert_eq!(watch.due(), Some(after(start, 5)), "still held");
        assert_eq!(watch.heard(Heard::Veiled(false), now), None, "not yet");
        assert_eq!(watch.heard(Heard::Locked(true), now), Some(Do::Veil));
        assert_eq!(watch.heard(Heard::Veiled(true), now), Some(Do::Check));
        let veiled = watch.checked(true);
        assert_eq!(veiled, Some(Do::LetSleep { warn: false }));
    }

    #[test]
    fn a_session_unlocked_while_its_sleep_is_held_and_not_locked_again_in_time_is_said_to_be() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        watch.heard(Heard::Sleeping(true), start);
        assert_eq!(watch.heard(Heard::Locked(false), start), Some(Do::Lock));
        assert_eq!(watch.waited(), Some(Do::LetSleep { warn: true }));
    }

    #[test]
    fn a_session_unlocked_after_its_sleep_was_let_go_is_locked_again() {
        let start = Instant::now();
        // Let go of each way there is, the session to sleep locked.
        let ways: [fn(&mut Watch, Instant) -> Option<Do>; 4] = [
            |watch, _| watch.checked(true),
            |watch, _| watch.waited(),
            |watch, _| watch.refused(),
            |watch, now| {
                watch.checked(true);
                watch.heard(Heard::Sleeping(false), now);
                // Covered before the wake, it is told of this sleep as of
                // any: waking lifted what covered the locker.
                assert_eq!(watch.heard(Heard::Sleeping(true), now), Some(Do::Veil));
                watch.checked(true)
            },
        ];
        for let_go in ways {
            let mut watch = Watch::new(DELAY);
            watch.heard(Heard::Locked(true), start);
            watch.heard(Heard::Sleeping(true), start);
            assert_eq!(
                let_go(&mut watch, start),
                Some(Do::LetSleep { warn: false })
            );
            // logind has not yet put it to sleep, and no longer waits.
            let now = after(start, 1);
            assert_eq!(watch.heard(Heard::Locked(false), now), Some(Do::Lock));
            assert_eq!(watch.due(), None, "nothing is held to let go");
            assert_eq!(watch.heard(Heard::Locked(true), now), None, "nor veiled");
        }
    }

    #[test]
    fn a_session_let_sleep_unlocked_and_locked_late_is_locked_again_if_unlocked_before_it_sleeps() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Sleeping(true), start);
        assert_eq!(watch.waited(), Some(Do::LetSleep { warn: true }));
        let now = after(start, 6);
        assert_eq!(watch.heard(Heard::Locked(true), now), None);
        assert_eq!(watch.heard(Heard::Locked(false), now), Some(Do::Lock));
    }

    #[test]
    fn a_session_unlocked_once_the_machine_has_woken_stays_unlocked() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        watch.heard(Heard::Sleeping(true), start);
        watch.heard(Heard::Veiled(true), start);
        let now = after(start, 60);
        assert_eq!(watch.heard(Heard::Sleeping(false), now), Some(Do::Wake));
        assert_eq!(watch.heard(Heard::Locked(false), now), None);
        // Nor when it was never about to sleep.
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        assert_eq!(watch.heard(Heard::Locked(false), start), None);
    }

    #[test]
    fn a_session_locked_already_is_let_sleep_once_its_locker_is_covered() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        assert_eq!(watch.heard(Heard::Locked(true), start), None);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Veil));
        assert_eq!(watch.due(), Some(after(start, 5)));
        assert_eq!(
            watch.heard(Heard::LockAsked, start),
            None,
            "nor locked again"
        );
        let veiled = watch.checked(true);
        assert_eq!(veiled, Some(Do::LetSleep { warn: false }));
        assert_eq!(watch.due(), None);
    }

    #[test]
    fn a_locked_session_whose_locker_is_not_covered_in_time_is_let_sleep_without_a_warning() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Veil));
        // Locked it is, whatever the screen shows on waking.
        assert_eq!(watch.waited(), Some(Do::LetSleep { warn: false }));
        assert_eq!(watch.heard(Heard::Veiled(true), start), None, "let go");
        assert_eq!(watch.checked(true), None, "nothing more");
    }

    #[test]
    fn a_locker_said_covered_is_told_of_each_sleep_and_let_sleep_only_as_the_compositor_answers() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        assert_eq!(
            watch.heard(Heard::Veiled(true), start),
            None,
            "not sleeping"
        );
        // Said covered before, it is told all the same: what it said may
        // be from before a wake, read only after it (#353).
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Veil));
        assert_eq!(watch.checked(true), Some(Do::LetSleep { warn: false }));
        assert_eq!(watch.due(), None);

        // Woken, and said covered late, by what was sent before the wake.
        watch.heard(Heard::Sleeping(false), start);
        assert_eq!(
            watch.heard(Heard::Veiled(true), start),
            None,
            "not sleeping"
        );
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Veil));
        // Late again, once the compositor has been told of this sleep: it
        // is asked, and not believed.
        assert_eq!(watch.heard(Heard::Veiled(true), start), Some(Do::Check));
        assert_eq!(watch.checked(false), None, "held still");
        assert_eq!(watch.due(), Some(after(start, 5)));
    }

    #[test]
    fn a_compositor_that_will_not_cover_the_locker_lets_the_machine_sleep_at_once() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Locked(true), start);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Veil));
        assert_eq!(watch.refused(), Some(Do::LetSleep { warn: false }));
        assert_eq!(watch.due(), None);
    }

    #[test]
    fn a_session_not_locked_in_time_is_let_sleep_and_said_to_be() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Lock));
        assert_eq!(watch.waited(), Some(Do::LetSleep { warn: true }));
        assert_eq!(watch.due(), None);
        // Woken, and locked only now: nothing is waiting to be let go.
        let now = after(start, 30);
        assert_eq!(watch.heard(Heard::Sleeping(false), now), Some(Do::Wake));
        assert_eq!(watch.heard(Heard::Locked(true), now), None);
    }

    #[test]
    fn a_session_with_nothing_to_lock_it_is_let_sleep_at_once() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        assert_eq!(watch.heard(Heard::Sleeping(true), start), Some(Do::Lock));
        assert_eq!(watch.refused(), Some(Do::LetSleep { warn: false }));
        assert_eq!(watch.due(), None);
        assert_eq!(watch.refused(), None, "nothing is waiting");
        let heard = watch.heard(Heard::LockAsked, after(start, 1));
        assert_eq!(heard, Some(Do::Lock), "a locker may have been named since");
    }

    #[test]
    fn a_machine_woken_before_it_was_let_go_holds_the_next_sleep_back_afresh() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        watch.heard(Heard::Sleeping(true), start);
        assert_eq!(watch.heard(Heard::Sleeping(false), start), Some(Do::Wake));
        assert_eq!(watch.due(), None);
    }

    #[test]
    fn the_session_is_locked_when_logind_asks_once_however_often_it_asks() {
        let start = Instant::now();
        let mut watch = Watch::new(DELAY);
        assert_eq!(watch.heard(Heard::LockAsked, start), Some(Do::Lock));
        assert_eq!(watch.due(), None, "it is not about to sleep");
        assert_eq!(watch.heard(Heard::LockAsked, after(start, 1)), None);
        let heard = watch.heard(Heard::Sleeping(true), after(start, 2));
        assert_eq!(heard, None, "the locker asked for is still on its way");
        // A locker that never came is asked for again.
        let heard = watch.heard(Heard::LockAsked, after(start, 5));
        assert_eq!(heard, Some(Do::Lock));
        // Woken, so that what follows is an unlock like any other.
        watch.heard(Heard::Sleeping(false), after(start, 5));
        watch.heard(Heard::Locked(true), after(start, 6));
        watch.heard(Heard::Locked(false), after(start, 7));
        let heard = watch.heard(Heard::LockAsked, after(start, 8));
        assert_eq!(heard, Some(Do::Lock), "unlocked, it locks again");
    }

    /// Places with a bus and a compositor of the test's own.
    fn places(daemon: &Daemon, compositor: &Compositor) -> Places {
        Places {
            backlights: PathBuf::from("/nowhere"),
            path: OsString::new(),
            session: Some(daemon.address.clone()),
            system: daemon.address.clone(),
            compositor: Some(compositor.path.clone()),
            autostart: Vec::new(),
            desktops: Vec::new(),
            scoper: None,
            journal: PathBuf::from("/nowhere/journal"),
            rfkill: PathBuf::from("/nowhere/rfkill"),
            locale: String::new(),
        }
    }

    /// Watches over a session on a thread of its own, and waits until it
    /// is holding sleep back and following whether the session is locked.
    fn watching(places: Places, logind: &Logind, compositor: &Compositor) -> JoinHandle<String> {
        let running = started(places);
        eventually(|| logind.holds() == [true] && compositor.subscribers() == 1);
        // Said at the start, as one before may not have.
        eventually(|| *compositor.asked.lock().unwrap() == [WOKEN]);
        compositor.asked.lock().unwrap().clear();
        running
    }

    /// Watches over a session on a thread of its own, saying how it ended.
    fn started(places: Places) -> JoinHandle<String> {
        std::thread::spawn(move || match watch(&places) {
            Ok(()) => "ended".to_owned(),
            Err(failure) => failure.to_string(),
        })
    }

    fn eventually(mut done: impl FnMut() -> bool) {
        let start = Instant::now();
        while !done() {
            assert!(start.elapsed() < Duration::from_secs(10), "never happened");
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    /// What is asked of the compositor to lock the session.
    const LOCK: &str = r#"{"perform":{"action":"lock"}}"#;
    /// What the compositor is told as the machine is about to sleep, and
    /// once it has woken.
    const SLEEPING: &str = r#"{"sleeping":{"sleeping":true}}"#;
    const WOKEN: &str = r#"{"sleeping":{"sleeping":false}}"#;

    #[test]
    fn a_locker_the_compositor_says_is_covered_when_asked_is_let_sleep_with_nothing_more_said() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        let _running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        // Locked, and covered at once, as a compositor whose screens are
        // all black already is: it says nothing more of the cover, and is
        // asked.
        compositor.locked_and_covered_unsaid();
        eventually(|| logind.holds() == [false]);
        assert_eq!(*compositor.asked.lock().unwrap(), [LOCK, SLEEPING]);
    }

    #[test]
    fn before_the_machine_sleeps_the_session_is_locked_and_then_let_sleep() {
        let daemon = Daemon::start();
        // Long enough that it is never let go for want of patience.
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        let running = watching(places(&daemon, &compositor), &logind, &compositor);

        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(logind.holds(), [true], "held back while it locks");
        compositor.locked(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK, SLEEPING]);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(logind.holds(), [true], "and while the locker is covered");
        compositor.veiled();
        eventually(|| logind.holds() == [false]);

        // Woken, the compositor is told, and the next sleep is held back.
        logind.sleeping(false);
        eventually(|| logind.holds() == [false, true]);
        let asked = compositor.asked.lock().unwrap().clone();
        assert_eq!(asked, [LOCK, SLEEPING, WOKEN]);
        compositor.end();
        assert_eq!(running.join().unwrap(), "ended", "with the compositor");
    }

    #[test]
    fn a_session_unlocked_after_its_sleep_was_let_go_is_locked_again_before_the_machine_sleeps() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        let running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        compositor.veiled();
        eventually(|| logind.holds() == [false]);

        // Unlocked before logind has put the machine to sleep.
        compositor.locked(false);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK, SLEEPING, LOCK]);
        logind.sleeping(false);
        eventually(|| logind.holds() == [false, true]);
        let asked = compositor.asked.lock().unwrap().clone();
        assert_eq!(asked, [LOCK, SLEEPING, LOCK, WOKEN]);
        compositor.end();
        assert_eq!(running.join().unwrap(), "ended");
    }

    #[test]
    fn started_as_the_machine_sleeps_it_says_nothing_until_it_has_woken() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        logind.sleeping(true);
        let _running = started(places(&daemon, &compositor));
        eventually(|| logind.holds() == [true] && compositor.subscribers() == 1);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(*compositor.asked.lock().unwrap(), Vec::<String>::new());
        logind.sleeping(false);
        eventually(|| *compositor.asked.lock().unwrap() == [WOKEN]);
    }

    #[test]
    fn a_compositor_that_cannot_be_told_the_machine_woke_ends_the_watcher_to_be_started_again() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        let running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        compositor.veiled();
        eventually(|| logind.holds() == [false]);
        compositor.unreachable();
        logind.sleeping(false);
        // Ended with a failure, not with the compositor, and holding the
        // next sleep back only once started again.
        assert_ne!(running.join().unwrap(), "ended");
        assert_eq!(logind.holds(), [false]);
    }

    #[test]
    fn a_watcher_that_cannot_hold_sleep_back_says_the_machine_woke_before_it_ends() {
        let daemon = Daemon::start();
        let logind = stand_in::logind(&daemon);
        logind.refuse_holds();
        let compositor = Compositor::start();
        assert!(watch(&places(&daemon, &compositor)).is_err());
        assert_eq!(*compositor.asked.lock().unwrap(), [WOKEN]);
    }

    #[test]
    fn a_compositor_that_cannot_be_told_the_machine_woke_as_it_starts_ends_the_watcher() {
        let daemon = Daemon::start();
        let _logind = stand_in::logind(&daemon);
        // With logind, and with no system bus to find it on.
        for system in [None, Some("unix:path=/nowhere/bus")] {
            let compositor = Compositor::start();
            compositor.mute();
            let mut places = places(&daemon, &compositor);
            if let Some(system) = system {
                system.clone_into(&mut places.system);
            }
            assert!(watch(&places).is_err());
            assert_eq!(*compositor.asked.lock().unwrap(), [WOKEN]);
        }
    }

    #[test]
    fn logind_is_asked_whether_the_machine_is_about_to_sleep() {
        let daemon = Daemon::start();
        let bus = connect(&daemon.address).unwrap();
        assert_eq!(preparing(&bus), None, "not there to say");
        let logind = stand_in::logind(&daemon);
        assert_eq!(preparing(&bus), Some(false));
        logind.sleeping(true);
        assert_eq!(preparing(&bus), Some(true));
    }

    #[test]
    fn sleep_that_cannot_be_held_back_again_at_waking_ends_the_watcher_to_be_started_again() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        let running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        compositor.veiled();
        eventually(|| logind.holds() == [false]);

        // Too busy at waking to hold the next sleep back: else the next
        // would not wait for the lock.
        logind.refuse_holds();
        logind.sleeping(false);
        eventually(|| running.is_finished());
        let said = running.join().unwrap();
        assert!(said.contains("too busy"), "{said}");
    }

    #[test]
    fn a_machine_that_sleeps_unlocked_says_so_when_it_wakes() {
        let daemon = Daemon::start();
        let logind = stand_in::logind(&daemon);
        let (_service, shown) = stand_in::notifications(&daemon);
        let compositor = Compositor::start();
        let _running = watching(places(&daemon, &compositor), &logind, &compositor);

        logind.sleeping(true);
        // The stand-in waits a fifth of a second.
        eventually(|| logind.holds() == [false]);
        eventually(|| !shown.lock().unwrap().is_empty());
        let (icon, title, level, words) = shown.lock().unwrap()[0].clone();
        assert_eq!((icon.as_str(), level), ("dialog-warning", -1));
        assert_eq!(title, "The screen was not locked before sleep");
        assert!(words.contains("`locker`"), "{words}");
    }

    #[test]
    fn a_compositor_with_nothing_to_lock_with_lets_the_machine_sleep_at_once() {
        let daemon = Daemon::start();
        let logind = stand_in::logind(&daemon);
        let (_service, shown) = stand_in::notifications(&daemon);
        let compositor = Compositor::start();
        compositor.refuse();
        let _running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| logind.holds() == [false]);
        // Let go of because it was refused: waiting until logind would
        // wait no longer warns that the machine slept unlocked.
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(*shown.lock().unwrap(), [], "not waited for");
    }

    #[test]
    fn a_compositor_too_old_to_cover_the_locker_lets_a_locked_machine_sleep_at_once() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let (_service, shown) = stand_in::notifications(&daemon);
        let compositor = Compositor::start();
        let _running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        // Locked, and asked to cover the locker, it answers as one that
        // does not know the request.
        compositor.refuse();
        compositor.locked(true);
        eventually(|| logind.holds() == [false]);
        assert_eq!(*compositor.asked.lock().unwrap(), [LOCK, SLEEPING]);
        std::thread::sleep(Duration::from_millis(300));
        assert_eq!(*shown.lock().unwrap(), [], "it slept locked");
    }

    #[test]
    fn a_warning_with_nowhere_to_be_shown_is_not_shown() {
        let daemon = Daemon::start();
        let logind = stand_in::logind(&daemon);
        let compositor = Compositor::start();
        let places = Places {
            session: None,
            ..places(&daemon, &compositor)
        };
        let _running = watching(places, &logind, &compositor);
        logind.sleeping(true);
        eventually(|| logind.holds() == [false]);
    }

    #[test]
    fn logind_asking_this_session_to_lock_locks_it_and_unlock_is_not_heeded() {
        let daemon = Daemon::start();
        let logind = stand_in::logind(&daemon);
        let compositor = Compositor::start();
        let _running = watching(places(&daemon, &compositor), &logind, &compositor);

        logind.tell("/org/freedesktop/login1/session/_2", "Lock");
        logind.tell(SESSION, "Unlock");
        logind.tell(SESSION, "Lock");
        eventually(|| !compositor.asked.lock().unwrap().is_empty());
        std::thread::sleep(Duration::from_millis(50));
        let asked = compositor.asked.lock().unwrap();
        assert_eq!(*asked, [LOCK], "for this session, once");
    }

    #[test]
    fn without_logind_it_goes_on_until_the_compositor_ends() {
        let daemon = Daemon::start();
        for system in [None, Some("unix:path=/nowhere/bus")] {
            let compositor = Compositor::start();
            let mut places = places(&daemon, &compositor);
            if let Some(system) = system {
                system.clone_into(&mut places.system);
            }
            let running = std::thread::spawn(move || watch(&places).is_ok());
            eventually(|| compositor.subscribers() == 1);
            // Nothing could say it woke otherwise.
            eventually(|| *compositor.asked.lock().unwrap() == [WOKEN]);
            // What the compositor says meanwhile is heard and is nothing to
            // act on.
            compositor.locked(true);
            assert!(!running.is_finished(), "not while the compositor is there");
            compositor.end();
            assert!(running.join().unwrap(), "and then without fault");
        }
    }

    #[test]
    fn what_the_compositor_says_that_cannot_be_read_as_whether_it_is_locked_is_a_failure() {
        let said: [fn(&Compositor); 2] = [Compositor::too_long, Compositor::not_a_state];
        for say in said {
            let daemon = Daemon::start();
            let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
            let compositor = Compositor::start();
            let running = watching(places(&daemon, &compositor), &logind, &compositor);
            say(&compositor);
            // Not an end it meant: started again, it holds sleep back
            // again, where ended well it would never be.
            assert_ne!(running.join().unwrap(), "ended");
        }
    }

    #[test]
    fn a_compositor_too_old_to_say_alone_whether_it_is_locked_is_followed_by_its_state() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        compositor.too_old();
        let running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        compositor.locked(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK, SLEEPING]);
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(
            logind.holds(),
            [true],
            "held back while the locker is uncovered"
        );
        compositor.veiled();
        eventually(|| logind.holds() == [false]);
        compositor.end();
        assert_eq!(running.join().unwrap(), "ended", "with the compositor");
    }

    #[test]
    fn a_compositor_too_old_to_say_alone_whether_it_is_locked_and_gone_is_a_failure() {
        let daemon = Daemon::start();
        let _logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        compositor.too_old_and_gone();
        let running = started(places(&daemon, &compositor));
        assert_ne!(running.join().unwrap(), "ended");
        // Told the machine woke, before it went: what failed is asking it
        // for its state.
        assert_eq!(*compositor.asked.lock().unwrap(), [WOKEN]);
    }

    #[test]
    fn a_compositor_too_old_to_say_alone_whether_it_is_locked_is_asked_its_state_for_the_cover() {
        let daemon = Daemon::start();
        let logind = stand_in::logind_waiting(&daemon, Duration::from_secs(60));
        let compositor = Compositor::start();
        compositor.too_old();
        let _running = watching(places(&daemon, &compositor), &logind, &compositor);
        logind.sleeping(true);
        eventually(|| *compositor.asked.lock().unwrap() == [LOCK]);
        // Covered at once, and said so only when asked: asked in the state.
        compositor.locked_and_covered_unsaid();
        eventually(|| logind.holds() == [false]);
        assert_eq!(*compositor.asked.lock().unwrap(), [LOCK, SLEEPING]);
    }

    #[test]
    fn without_logind_what_cannot_be_read_of_the_compositor_is_a_failure_to_start_again_after() {
        let daemon = Daemon::start();
        let compositor = Compositor::start();
        let mut places = places(&daemon, &compositor);
        "unix:path=/nowhere/bus".clone_into(&mut places.system);
        let running = started(places);
        eventually(|| compositor.subscribers() == 1);
        eventually(|| *compositor.asked.lock().unwrap() == [WOKEN]);
        // What it says is nothing to act on here, but a line that cannot
        // be read leaves no way to hear the compositor end.
        compositor.too_long();
        assert_ne!(running.join().unwrap(), "ended");
    }

    #[test]
    fn a_logind_that_does_not_answer_is_a_failure_to_be_started_again_after() {
        let daemon = Daemon::start();
        let _mute = stand_in::mute_logind(&daemon);
        let compositor = Compositor::start();
        let started = Instant::now();
        assert!(watch(&places(&daemon, &compositor)).is_err());
        assert!(
            started.elapsed() < Duration::from_secs(10),
            "and is not waited for long"
        );
    }

    #[test]
    fn logind_is_waited_on_as_long_as_it_says_it_waits_or_else_five_seconds() {
        let daemon = Daemon::start();
        let bus = connect(&daemon.address).unwrap();
        assert_eq!(delay(&bus), Duration::from_secs(5), "not there to say");
        let _logind = stand_in::logind(&daemon);
        assert_eq!(delay(&bus), Duration::from_millis(200));
    }

    #[test]
    fn without_a_compositor_there_is_no_session_to_watch() {
        let daemon = Daemon::start();
        let compositor = Compositor::start();
        let none = Places {
            compositor: None,
            ..places(&daemon, &compositor)
        };
        let failure = watch(&none).unwrap_err();
        assert_eq!(
            failure.to_string(),
            "there is no compositor to lock the session of"
        );
        let gone = Places {
            compositor: Some(PathBuf::from("/nowhere/ipc.sock")),
            ..none
        };
        assert!(watch(&gone).is_err());
    }

    #[test]
    fn logind_going_away_is_a_failure_to_be_started_again_after() {
        let daemon = Daemon::start();
        let logind = stand_in::logind(&daemon);
        let compositor = Compositor::start();
        let running = watching(places(&daemon, &compositor), &logind, &compositor);
        // Listening, once it is heard to.
        logind.sleeping(true);
        eventually(|| !compositor.asked.lock().unwrap().is_empty());
        drop(daemon);
        assert_eq!(running.join().unwrap(), "logind can no longer be heard");
    }
}
