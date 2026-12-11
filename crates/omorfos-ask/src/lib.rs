//! What asks the user for a secret: for now, polkit's agent for the
//! session, which asks for the administrator's password when a program
//! wants to do what needs it, such as installing software.
//!
//! polkit asks the agent to ask; the agent chooses whose password to ask
//! for, the user's own if they may say yes, and runs polkit's helper,
//! which checks it. The question is put to the user in the sealed prompt:
//! the compositor dims the session behind it and gives it the keyboard
//! alone, which it does for this program only, as it was started with the
//! `ask` role. See `docs/adr/0048-asking-for-a-secret.md`.

mod agent;
pub mod assuan;
mod clean;
mod door;
mod helper;
mod layout;
mod people;
pub mod pinentry;
mod prompt;

use omorfos_i18n::{ASK, Value, Words};
use std::collections::VecDeque;
use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::io::Write;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

pub use agent::{AGENT, Agent, Asked, Begin, PATH, POLKIT};
pub use clean::clean;
pub use door::NAME as DOOR;
use door::{Door, Passing};
pub use helper::Helper;
pub use layout::{Layout, Lines, WIDTH};
use omorfos_config::Store;
use omorfos_ipc::help::About;
pub use omorfos_shell::said::{Said, heard};
pub use omorfos_shell::shake::{SHAKE, SHAKING, shaken};
pub use people::{Identity, Person, chosen, named, ordered, users};
use pinentry::{Again, Step, Wanted};
pub use prompt::{
    Account, Answer, Asking, Button, Desk, Labels, Went, eye_says, label, paint, shown,
};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use rustix::pipe::{PipeFlags, pipe_with};
use zbus::message::Message;

/// What it says of itself, when asked and in its manual page.
pub const ABOUT: About = About {
    name: "omorfos-ask",
    what: "What asks the user of an omorfos session for a secret: polkit's agent, in the sealed prompt.",
    usage: "",
    commands: &[],
    options: &[],
    examples: &[],
    notes: "The omorfos compositor starts it, with the `ask` role.",
    version: env!("CARGO_PKG_VERSION"),
};

/// What it says of itself, when asked and in its manual page.
pub const PINENTRY: About = About {
    name: "omorfos-pinentry",
    what: "What gpg-agent starts to ask for a passphrase, in the sealed prompt of the omorfos desktop.",
    usage: "",
    commands: &[],
    options: &[],
    examples: &[],
    notes: "gpg-agent starts it where `pinentry-program` in gpg-agent.conf names it, and\n\
            speaks with it on its standard input and output.",
    version: env!("CARGO_PKG_VERSION"),
};

/// Why the program cannot go on, in words for the user.
pub type Failure = Box<dyn Error + Send + Sync>;

/// Where polkit's helper is installed, by the distributions that put it
/// in different places.
const HELPERS: [&str; 3] = [
    "/usr/lib/polkit-1/polkit-agent-helper-1",
    "/usr/libexec/polkit-agent-helper-1",
    "/usr/lib/policykit-1/polkit-agent-helper-1",
];

/// Where the system bus is when the environment does not say.
const SYSTEM_BUS: &str = "unix:path=/run/dbus/system_bus_socket";

/// Where what is spoken to is found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Places {
    /// The system's bus, which polkit is on.
    pub system: String,
    /// The session polkit knows this one as.
    pub session: Option<String>,
    /// The language things are to be said in.
    pub locale: String,
    /// polkit's helper, which checks a secret.
    pub helper: PathBuf,
    /// The system's list of users.
    pub users: PathBuf,
    /// The system's list of groups.
    pub groups: PathBuf,
    /// The number of the user at the keyboard.
    pub me: u32,
    /// Where the configuration is, for the look of the prompt.
    pub config: Option<PathBuf>,
    /// Where the compositor keeps a copy of each file of it that loaded,
    /// for one that does not load now to be as it was.
    pub kept: Option<PathBuf>,
    /// Where the compositor is, unless it handed over a connection.
    pub wayland: Option<PathBuf>,
    /// Where `omorfos-pinentry` asks for a passphrase to be asked, in the
    /// runtime directory.
    pub door: Option<PathBuf>,
    /// The pinentry that may ask there: the one installed beside this.
    pub pinentry: PathBuf,
    /// How long the box for a new passphrase, once answered, waits for
    /// the same pinentry to ask for it again, ahead of whatever else
    /// waits; and how long after Escape on it that pinentry's asking again
    /// is told it was given up.
    pub again_within: Duration,
}

impl Places {
    /// Where they are, as the environment says: looked up by `variable`,
    /// which is passed in so that this can be tested without touching the
    /// environment. The helper is wherever the system installed it.
    #[must_use]
    pub fn from(variable: &dyn Fn(&str) -> Option<OsString>) -> Self {
        let text = |name| {
            variable(name)
                .map(OsString::into_string)
                .and_then(Result::ok)
        };
        // As the C library has it for what is said in words.
        let locale = omorfos_i18n::locale("LC_MESSAGES", &|name| {
            variable(name).and_then(|value| value.into_string().ok())
        });
        let helper = HELPERS
            .iter()
            .map(PathBuf::from)
            .find(|helper| helper.exists());
        let (home, config) = (variable("HOME"), variable("XDG_CONFIG_HOME"));
        let (runtime, display) = (variable("XDG_RUNTIME_DIR"), variable("WAYLAND_DISPLAY"));
        Self {
            system: text("DBUS_SYSTEM_BUS_ADDRESS").unwrap_or_else(|| SYSTEM_BUS.to_owned()),
            session: text("XDG_SESSION_ID"),
            locale: locale.unwrap_or_else(|| "C".to_owned()),
            helper: helper.unwrap_or(PathBuf::from(HELPERS[0])),
            users: PathBuf::from("/etc/passwd"),
            groups: PathBuf::from("/etc/group"),
            me: rustix::process::getuid().as_raw(),
            config: omorfos_config::config_dir(config.as_deref(), home.as_deref()),
            kept: omorfos_config::kept_dir(runtime.as_deref()),
            door: runtime
                .as_ref()
                .map(|runtime| Path::new(runtime).join(door::NAME)),
            wayland: runtime.zip(display).map(socket),
            pinentry: beside("omorfos-pinentry"),
            again_within: AGAIN_WITHIN,
        }
    }
}

/// Where the program called `name` is installed beside this one.
fn beside(name: &str) -> PathBuf {
    let own = std::env::current_exe().ok();
    let folder = own
        .as_deref()
        .and_then(Path::parent)
        .unwrap_or(Path::new("/usr/bin"));
    folder.join(name)
}

/// Where the compositor's socket is: the display's, in the runtime
/// directory.
fn socket((runtime, display): (OsString, OsString)) -> PathBuf {
    Path::new(&runtime).join(display)
}

/// Asks for the session the environment describes, until it cannot go on,
/// and returns why.
#[must_use]
pub fn start(variable: &dyn Fn(&str) -> Option<OsString>) -> Failure {
    let places = Places::from(variable);
    let Some(wayland) = places.wayland.clone() else {
        return "this is not an omorfos session: XDG_RUNTIME_DIR or WAYLAND_DISPLAY is not set"
            .into();
    };
    match omorfos_shell::connect(&wayland) {
        Ok(stream) => run(&places, stream),
        Err(error) => format!("{}: {error}", wayland.display()).into(),
    }
}

/// Asks over the connection to the compositor `stream`, with what is
/// found where `places` says, until it cannot go on, and returns why.
#[must_use]
pub fn run(places: &Places, stream: UnixStream) -> Failure {
    let Some(session) = places.session.as_deref() else {
        return "polkit is told which session this is by XDG_SESSION_ID, which is not set".into();
    };
    // Without the door, polkit is still asked for; GnuPG is not. It is open
    // before polkit is told of the agent, so that once polkit may ask, GnuPG
    // may too.
    let door = places.door.as_deref().and_then(|path| {
        let opened = Door::open(path, places.pinentry.clone());
        opened
            .inspect_err(|error| note(&format!("{}: {error}", path.display())))
            .ok()
    });
    let config = places.config.clone().unwrap_or_default();
    let desk = Desk::new(
        stream,
        Store::open(&config).starting_from(places.kept.as_deref()),
    );
    let agent = desk.and_then(|desk| {
        let agent = Agent::open(&places.system, session, &places.locale);
        agent.map(|agent| (agent, desk))
    });
    let waking = pipe_with(PipeFlags::CLOEXEC | PipeFlags::NONBLOCK).map_err(Failure::from);
    let ready = agent.and_then(|ready| waking.map(|waking| (ready, waking)));
    match ready {
        Ok(((agent, desk), waking)) => serve(places, (&agent, door.as_ref()), desk, waking),
        Err(failure) => failure,
    }
}

/// Says in the session's log what became of something asked.
fn note(said: &str) {
    // If even that cannot be said, there is nobody to say it to.
    let _ = writeln!(std::io::stderr(), "omorfos-ask: {said}");
}

/// What waits to be asked: polkit's request, or a passphrase GnuPG asks
/// for.
enum Waiting {
    Polkit(Begin),
    Key(Passing),
}

/// What is being asked.
enum Current {
    Polkit(Box<Request>),
    Key(Passing),
    /// The box for a new passphrase, answered, kept up taking only Escape
    /// until the same pinentry asks for it again.
    Again(Expected),
}

/// How long the box for a new passphrase, once answered, waits for the
/// same pinentry to ask for it again, ahead of whatever else waits: no
/// longer than an answer counts for in the compositor (ADR 48).
pub const AGAIN_WITHIN: Duration = Duration::from_secs(1);

/// A pinentry expected to ask for a new passphrase again, known by its
/// process, until when.
#[derive(Clone, Copy)]
struct Expected {
    pid: i32,
    until: Instant,
}

/// Takes out of what waits the request for a new passphrase again of the
/// pinentry `expected`, if it has asked.
fn taken(waiting: &mut VecDeque<Waiting>, expected: Expected) -> Option<Passing> {
    let mut found = None;
    *waiting = std::mem::take(waiting)
        .into_iter()
        .filter_map(|waiting| match waiting {
            Waiting::Key(passing) if passing.again_of(expected.pid) => {
                found = Some(passing);
                None
            }
            other => Some(other),
        })
        .collect();
    found
}

/// What wakes the loop when the helper has said something.
type Wake = std::sync::Arc<OwnedFd>;

/// A request being asked.
struct Request {
    call: Message,
    cookie: String,
    /// Everyone polkit allows to answer, in offered order (the user at the
    /// keyboard first if among them), and which one is being asked now.
    people: Vec<Person>,
    picked: usize,
    /// Whose secret is asked for, by name.
    user: String,
    asking: Asking,
    /// The helper checking this try, and what it says. A helper given up
    /// on has nobody left to tell.
    helper: Option<Helper>,
    said: Receiver<Said>,
}

/// Asks what polkit asks, and what GnuPG asks through `door`, one request
/// after another, until the compositor or polkit can no longer be heard.
fn serve(
    places: &Places,
    (agent, door): (&Agent, Option<&Door>),
    mut desk: Desk,
    (woken, wake): (OwnedFd, OwnedFd),
) -> Failure {
    let wake = std::sync::Arc::new(wake);
    // What the boxes say, in the language the session is in, as polkit is
    // told it.
    let words = Words::in_locale(&ASK, &places.locale);
    let mut waiting: VecDeque<Waiting> = VecDeque::new();
    let mut asked: Option<Current> = None;
    // A pinentry whose box for a new passphrase was given up on as it was
    // to ask again, told so as it does.
    let mut refused: Option<Expected> = None;
    loop {
        let heard = drain(polkit(asked.as_ref()), &woken);
        if let Some(Current::Polkit(request)) =
            asked.take_if(|current| matches!(current, Current::Polkit(_)))
        {
            let mut told =
                |request, said| told((places, &words), &mut desk, agent, request, said, &wake);
            asked = heard
                .into_iter()
                .try_fold(*request, &mut told)
                .map(|request| Current::Polkit(Box::new(request)));
        }
        // What is given up on goes first, the request being asked among it.
        for heard in agent.asked() {
            match heard {
                Asked::Begin(begin) => waiting.push_back(Waiting::Polkit(begin)),
                Asked::Cancel(cookie) => {
                    asked = withdrawn(&mut desk, agent, asked, &mut waiting, &cookie);
                }
            }
        }
        waiting.extend(
            door.iter()
                .flat_map(|door| door.knocked())
                .map(Waiting::Key),
        );
        // A pinentry gpg-agent has given up on has gone, and is asked for no
        // longer.
        waiting.retain(still_wanted);
        if let Some(Current::Key(passing)) = &asked
            && passing.gone()
        {
            desk.dismiss(Went::Unanswered);
            asked = None;
        }
        asked = again_first(&mut desk, asked, &mut waiting, &mut refused);
        // One at a time: the next once this is done.
        while asked.is_none()
            && let Some(next) = waiting.pop_front()
        {
            asked = match next {
                Waiting::Polkit(begin) => begun((places, &words), &mut desk, agent, begin, &wake)
                    .map(|request| Current::Polkit(Box::new(request))),
                Waiting::Key(passing) => {
                    let again = passing.wanted.again != Again::No;
                    if again {
                        desk.shake();
                    }
                    desk.ask(of_key(&words, &passing.wanted), again);
                    Some(Current::Key(passing))
                }
            };
        }
        // What changed is shown, and what the user did taken in; and what
        // that changes is shown in turn, before anything is waited for.
        let answer = match desk.turn(Instant::now()) {
            Ok(answer) => answer,
            // As it is, so that the session ending is known for what it is.
            Err(failure) => return failure,
        };
        if let Some(answer) = answer {
            asked = asked.and_then(|current| match current {
                Current::Polkit(request) => {
                    answered((places, &words), &mut desk, agent, *request, answer, &wake)
                        .map(|request| Current::Polkit(Box::new(request)))
                }
                Current::Key(passing) => {
                    let typed = match answer {
                        Answer::Typed(typed) => Some(typed),
                        Answer::Cancel | Answer::Switch => None,
                    };
                    // A new passphrase, given, is asked for again by the same
                    // pinentry once it has it: the box stays up meanwhile,
                    // taking only Escape, so that nothing typed goes
                    // elsewhere and nothing waiting comes between.
                    if typed.is_some() && passing.wanted.step == Step::New {
                        let mut kept = of_key(&words, &passing.wanted);
                        kept.checking = true;
                        desk.ask(kept, true);
                        let expected = Expected {
                            pid: passing.pid(),
                            until: Instant::now() + places.again_within,
                        };
                        passing.give(typed);
                        return Some(Current::Again(expected));
                    }
                    // Taken down first: whatever gpg-agent asks next, once
                    // the pinentry has its answer, is put up in a box that
                    // comes after this one's going on the same connection
                    // (#348).
                    desk.dismiss(Went::Answered);
                    passing.give(typed);
                    None
                }
                // Given up on with Escape, the only answer it takes: the box
                // goes, and the pinentry is told so as it asks again.
                Current::Again(expected) => {
                    desk.dismiss(Went::Answered);
                    refused = Some(Expected {
                        until: Instant::now() + places.again_within,
                        ..expected
                    });
                    None
                }
            });
            continue;
        }
        if wait((agent, door), &desk, &woken, (&waiting, asked.as_ref())) {
            return "polkit can no longer be heard".into();
        }
    }
}

/// What is asked once the box kept for a new passphrase again has had
/// its due: the same pinentry asking for it again goes ahead of whatever
/// waits, in a box of its own; one that does not ask in time leaves the
/// box unanswered, as the user may be typing on. A pinentry whose kept box
/// was given up on with Escape is told so as it asks again, within as long
/// after the Escape.
fn again_first(
    desk: &mut Desk,
    asked: Option<Current>,
    waiting: &mut VecDeque<Waiting>,
    refused: &mut Option<Expected>,
) -> Option<Current> {
    let now = Instant::now();
    *refused = refused.filter(|refused| now < refused.until);
    if let Some(passing) = refused.and_then(|refused| taken(waiting, refused)) {
        passing.give(None);
    }
    let Some(Current::Again(expected)) = asked else {
        return asked;
    };
    match kept(expected, now, waiting) {
        Kept::Again(again) => {
            desk.dismiss(Went::Answered);
            waiting.push_front(Waiting::Key(again));
            None
        }
        Kept::Late => {
            desk.dismiss(Went::Unanswered);
            None
        }
        Kept::Waiting => asked,
    }
}

/// What becomes of the box kept for a new passphrase again, by `now`.
enum Kept {
    /// The pinentry asked again in time: this goes first.
    Again(Passing),
    /// It did not: the box goes unanswered, and what it asks, whenever it
    /// does, waits its turn.
    Late,
    /// It may yet.
    Waiting,
}

/// What becomes of the box kept for `expected` by `now`, taking its
/// asking again out of what waits if it is in time. Late is late, though
/// the asking again was read with it: the user may have been typing on
/// into the box for longer than its wait.
fn kept(expected: Expected, now: Instant, waiting: &mut VecDeque<Waiting>) -> Kept {
    if now >= expected.until {
        return Kept::Late;
    }
    taken(waiting, expected).map_or(Kept::Waiting, Kept::Again)
}

/// Waits until polkit, the compositor, a helper, a pinentry or a paste has
/// something to say, a key or cursor timer is due, or the box kept for a
/// new passphrase again has waited long enough; returns whether polkit
/// has gone.
fn wait(
    (agent, door): (&Agent, Option<&Door>),
    desk: &Desk,
    woken: &OwnedFd,
    (waiting, asked): (&VecDeque<Waiting>, Option<&Current>),
) -> bool {
    let asking = agent.asking();
    let clipboard = desk.pasting().unwrap_or_else(|| desk.as_fd());
    let mut sources = vec![
        PollFd::new(agent, PollFlags::IN),
        PollFd::new(&asking, PollFlags::IN),
        PollFd::new(desk, PollFlags::IN),
        PollFd::new(woken, PollFlags::IN),
        PollFd::new(&clipboard, PollFlags::IN),
    ];
    sources.extend(door.map(|door| PollFd::new(door, PollFlags::IN)));
    let pinentries = waiting.iter().filter_map(|waiting| match waiting {
        Waiting::Key(passing) => Some(passing),
        Waiting::Polkit(_) => None,
    });
    let current = match asked {
        Some(Current::Key(passing)) => Some(passing),
        _ => None,
    };
    sources.extend(
        pinentries
            .chain(current)
            .map(|passing| PollFd::new(passing, PollFlags::IN)),
    );
    // Until something is heard, a key held is due to be done again, or
    // the box kept for a new passphrase again has waited long enough.
    let again = match asked {
        Some(Current::Again(expected)) => Some(expected.until),
        _ => None,
    };
    let longest = (desk.deadline().into_iter().chain(again).min())
        .map(|due| due.saturating_duration_since(Instant::now()));
    let longest = longest.and_then(|longest| Timespec::try_from(longest).ok());
    let _ = poll(&mut sources, longest.as_ref());
    !sources[0].revents().is_empty()
}

/// Whether what waits is still wanted: a pinentry `gpg-agent` has given up
/// on has gone, and is asked for no longer.
fn still_wanted(waiting: &Waiting) -> bool {
    !matches!(waiting, Waiting::Key(passing) if passing.gone())
}

/// The request polkit asks that is being asked, if one is.
fn polkit(asked: Option<&Current>) -> Option<&Request> {
    match asked {
        Some(Current::Polkit(request)) => Some(request),
        _ => None,
    }
}

/// What the prompt says when polkit asks for `user`'s password, in words
/// of ours, as `words` says them, and polkit's: its `message` and the
/// command it gave, if it gave one. It is being checked, taking nothing
/// typed (Escape gives up, and Page Up and Page Down scroll), until
/// polkit's helper asks for the password, in PAM's words.
#[must_use]
pub fn of_polkit(
    words: &Words,
    (message, command): (String, Option<String>),
    (user, account): (&str, Account),
) -> Asking {
    Asking {
        heading: words.say("polkit-heading", &[]),
        go: words.say("polkit-go", &[]),
        message,
        command,
        user: user.to_owned(),
        account,
        question: String::new(),
        open: false,
        said: String::new(),
        error: false,
        checking: true,
        labels: Box::new(Labels::of(words, user, account.is_other())),
    }
}

/// What the prompt says when GnuPG asks for a passphrase, in words of ours
/// alone (ADR 58), as `words` says them: which passphrase, of which key, as
/// GnuPG lists it.
#[must_use]
pub fn of_key(words: &Words, wanted: &Wanted) -> Asking {
    let (heading, go) = match wanted.step {
        Step::Passphrase => ("passphrase-heading", "passphrase-go"),
        Step::New => ("new-heading", "new-go"),
        Step::NewAgain => ("again-heading", "again-go"),
    };
    let key = wanted.key.as_ref();
    let named = key.map_or_else(|| words.say("unnamed", &[]), |key| key.name.clone());
    let fingerprint = key.map_or_else(String::new, |key| {
        words.say(
            "fingerprint",
            &[("fingerprint", Value::Words(&key.fingerprint))],
        )
    });
    let (said, error) = match wanted.again {
        Again::No => (String::new(), false),
        Again::Wrong => (words.say("not-right", &[]), true),
        Again::Mismatch => (words.say("not-same", &[]), true),
    };
    Asking {
        heading: words.say(heading, &[]),
        go: words.say(go, &[]),
        message: named,
        command: None,
        user: String::new(),
        account: Account::Own,
        question: fingerprint,
        open: false,
        said,
        error,
        checking: false,
        labels: Box::new(Labels::of(words, "", false)),
    }
}

/// What the helper of the request being asked has said since this was
/// last asked.
fn drain(asked: Option<&Request>, woken: &OwnedFd) -> Vec<Said> {
    let mut drained = [0; 64];
    while rustix::io::read(woken, &mut drained).is_ok_and(|read| read > 0) {}
    asked
        .map(|request| request.said.try_iter().collect())
        .unwrap_or_default()
}

/// Starts checking a try of the request's secret.
fn check(places: &Places, request: &mut Request, wake: &Wake) -> bool {
    let (tell, said) = mpsc::channel();
    request.said = said;
    let wake = std::sync::Arc::clone(wake);
    let told = move |said| {
        let _ = tell.send(said);
        let _ = rustix::io::write(&*wake, &[1]);
    };
    let helper = Helper::start(&places.helper, (&request.user, &request.cookie), told);
    let started = helper.is_ok();
    if let Err(error) = &helper {
        let _ = writeln!(
            std::io::stderr(),
            "omorfos-ask: {}: {error}",
            places.helper.display()
        );
    }
    request.helper = helper.ok();
    started
}

/// Starts a helper for `request`, cancelling and dismissing if it cannot be
/// started.
fn start_helper(
    places: &Places,
    desk: &mut Desk,
    agent: &Agent,
    mut request: Request,
    wake: &Wake,
) -> Option<Request> {
    if check(places, &mut request, wake) {
        Some(request)
    } else {
        agent.cancelled(&request.call);
        desk.dismiss(Went::Unanswered);
        None
    }
}

/// Takes up a request polkit asks: whose secret to ask for, and the first
/// try of it. One that cannot be asked is said to have been given up.
fn begun(
    (places, words): (&Places, &Words),
    desk: &mut Desk,
    agent: &Agent,
    begin: Begin,
    wake: &Wake,
) -> Option<Request> {
    let Begin {
        call,
        cookie,
        message,
        command,
        identities,
    } = begin;
    let users = fs::read_to_string(&places.users).unwrap_or_default();
    let groups = fs::read_to_string(&places.groups).unwrap_or_default();
    let people = ordered(
        named(&identities, &people::users(&users), &groups),
        places.me,
    );
    let Some(person) = people.first() else {
        agent.cancelled(&call);
        return None;
    };
    let other = person.uid != places.me;
    let others = people.len() > 1;
    let user = person.name.clone();
    let account = Account::of(other, others);
    let asking = of_polkit(words, (message, command), (&user, account));
    let request = Request {
        call,
        cookie,
        people,
        picked: 0,
        user,
        asking,
        helper: None,
        said: mpsc::channel().1,
    };
    start_helper(places, desk, agent, request, wake)
}

/// Takes in what the helper said of the try being checked.
fn told(
    (places, words): (&Places, &Words),
    desk: &mut Desk,
    agent: &Agent,
    mut request: Request,
    said: Said,
    wake: &Wake,
) -> Option<Request> {
    match said {
        Said::Secret(question) => {
            request.asking.open = false;
            request.asking.question = clean(&question);
            request.asking.checking = false;
        }
        Said::Open(question) => {
            request.asking.open = true;
            request.asking.question = clean(&question);
            request.asking.checking = false;
        }
        Said::Error(what) => {
            let cleaned = clean(&what);
            request.asking.error = !cleaned.trim().is_empty();
            request.asking.said = cleaned;
        }
        Said::Info(what) => {
            if !request.asking.error {
                request.asking.said = clean(&what);
            }
        }
        Said::Right => {
            agent.done(&request.call);
            desk.dismiss(Went::Answered);
            return None;
        }
        Said::Wrong | Said::Unavailable => {
            // Another try, afresh, until the user gives up; and the box
            // shakes, as a head does. What PAM already said is kept rather
            // than written over (#180, finding 9).
            desk.shake();
            if !request.asking.error {
                request.asking.said = words.say("polkit-wrong", &[]);
            }
            request.asking.error = true;
            request.asking.checking = true;
            return start_helper(places, desk, agent, request, wake).inspect(|request| {
                desk.ask(request.asking.clone(), true);
            });
        }
    }
    desk.ask(request.asking.clone(), false);
    Some(request)
}

/// Takes in what the user did.
fn answered(
    (places, words): (&Places, &Words),
    desk: &mut Desk,
    agent: &Agent,
    mut request: Request,
    answer: Answer,
    wake: &Wake,
) -> Option<Request> {
    match answer {
        Answer::Typed(typed) => {
            request
                .helper
                .iter_mut()
                .for_each(|helper| helper.answer(&typed));
            let mut typed = typed.into_bytes();
            typed.fill(0);
            request.asking.error = false;
            request.asking.said.clear();
            request.asking.checking = true;
            desk.ask(request.asking.clone(), false);
            Some(request)
        }
        Answer::Switch => {
            request.helper.take().into_iter().for_each(Helper::stop);
            request.picked = (request.picked + 1) % request.people.len();
            let person = &request.people[request.picked];
            let other = person.uid != places.me;
            request.user.clone_from(&person.name);
            request.asking.user.clone_from(&person.name);
            request.asking.account = Account::of(other, true);
            request.asking.labels = Box::new(Labels::of(words, &person.name, other));
            request.asking.error = false;
            request.asking.said.clear();
            request.asking.checking = true;
            start_helper(places, desk, agent, request, wake).inspect(|request| {
                desk.ask(request.asking.clone(), true);
            })
        }
        Answer::Cancel => {
            request.helper.take().into_iter().for_each(Helper::stop);
            agent.cancelled(&request.call);
            desk.dismiss(Went::Answered);
            None
        }
    }
}

/// Gives up on the request known by `cookie`, as polkit says to.
fn withdrawn(
    desk: &mut Desk,
    agent: &Agent,
    asked: Option<Current>,
    waiting: &mut VecDeque<Waiting>,
    cookie: &str,
) -> Option<Current> {
    waiting.retain(|waiting| {
        let Waiting::Polkit(begin) = waiting else {
            return true;
        };
        let keep = begin.cookie != cookie;
        if !keep {
            agent.cancelled(&begin.call);
        }
        keep
    });
    match asked {
        Some(Current::Polkit(mut request)) if request.cookie == cookie => {
            request.helper.take().into_iter().for_each(Helper::stop);
            agent.cancelled(&request.call);
            desk.dismiss(Went::Unanswered);
            None
        }
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_passphrase_asked_again_in_time_goes_first_and_late_waits_its_turn() {
        let now = Instant::now();
        let expected = Expected {
            pid: 7,
            until: now + Duration::from_secs(1),
        };
        let asking = |pid| Waiting::Key(Passing::asking(pid, Step::NewAgain));
        let mut waiting = VecDeque::from([asking(8), asking(7)]);
        let said = |what: Kept| match what {
            Kept::Again(again) => format!("asked again by {}", again.pid()),
            Kept::Late => "late".to_owned(),
            Kept::Waiting => "waiting".to_owned(),
        };
        assert_eq!(said(kept(expected, now, &mut waiting)), "asked again by 7");
        assert_eq!(waiting.len(), 1, "another's waits");
        assert_eq!(said(kept(expected, now, &mut waiting)), "waiting");
        waiting.push_back(asking(7));
        assert_eq!(said(kept(expected, expected.until, &mut waiting)), "late");
        assert_eq!(waiting.len(), 2, "read late, it keeps its place");
    }

    #[test]
    fn places_are_where_the_environment_says() {
        let none = Places::from(&|_| None);
        assert_eq!(none.system, SYSTEM_BUS);
        assert_eq!((none.session, none.locale.as_str()), (None, "C"));
        assert_eq!(none.users, PathBuf::from("/etc/passwd"));
        assert_eq!(none.groups, PathBuf::from("/etc/group"));
        assert_eq!(none.again_within, AGAIN_WITHIN);
        assert_eq!(none.wayland, None);
        assert!(
            HELPERS
                .iter()
                .any(|helper| none.helper == Path::new(helper))
        );
        let all = Places::from(&|name| Some(OsString::from(format!("/{name}"))));
        assert_eq!(all.system, "/DBUS_SYSTEM_BUS_ADDRESS");
        assert_eq!(all.session.as_deref(), Some("/XDG_SESSION_ID"));
        assert_eq!(all.locale, "/LC_ALL");
        assert_eq!(
            all.wayland,
            Some(PathBuf::from("/WAYLAND_DISPLAY")),
            "where it says"
        );
        let lang = Places::from(&|name| (name == "LANG").then(|| OsString::from("pl_PL.UTF-8")));
        assert_eq!(lang.locale, "pl_PL.UTF-8");
        // An empty `LC_ALL` is as none, and `LC_MESSAGES` is before `LANG`.
        let set = [
            ("LC_ALL", ""),
            ("LC_MESSAGES", "pl_PL.UTF-8"),
            ("LANG", "de_DE.UTF-8"),
        ];
        let found = |name: &str| set.iter().find(|(variable, _)| *variable == name);
        let messages = Places::from(&|name| found(name).map(|(_, to)| OsString::from(to)));
        assert_eq!(messages.locale, "pl_PL.UTF-8");
    }

    #[test]
    fn outside_a_session_or_without_its_number_nothing_is_asked() {
        let failure = start(&|_| None).to_string();
        assert!(
            failure.starts_with("this is not an omorfos session"),
            "{failure}"
        );
        let nowhere = |name: &str| match name {
            "XDG_RUNTIME_DIR" => Some(OsString::from("/nowhere")),
            "WAYLAND_DISPLAY" => Some(OsString::from("wayland-0")),
            _ => None,
        };
        assert!(
            start(&nowhere)
                .to_string()
                .starts_with("/nowhere/wayland-0: ")
        );
        // Where a compositor would be, and is reached, but it is not known
        // which session this is.
        let directory = tempfile::TempDir::new().unwrap();
        let _listening =
            std::os::unix::net::UnixListener::bind(directory.path().join("w")).unwrap();
        let runtime = directory.path().as_os_str().to_owned();
        let reached = move |name: &str| match name {
            "XDG_RUNTIME_DIR" => Some(runtime.clone()),
            "WAYLAND_DISPLAY" => Some(OsString::from("w")),
            _ => None,
        };
        assert!(start(&reached).to_string().contains("XDG_SESSION_ID"));
        let (ours, _theirs) = UnixStream::pair().unwrap();
        let places = Places::from(&|_| None);
        let failure = run(&places, ours).to_string();
        assert!(failure.contains("XDG_SESSION_ID"), "{failure}");
        // A compositor that does not answer is no session.
        let (ours, theirs) = UnixStream::pair().unwrap();
        drop(theirs);
        let places = Places {
            session: Some("7".to_owned()),
            ..places
        };
        assert_ne!(run(&places, ours).to_string(), "");
    }
}
