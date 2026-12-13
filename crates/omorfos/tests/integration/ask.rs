//! polkit's agent, `omorfos-ask`, run against a compositor as it is in a
//! session: polkit, standing in for the real one on a bus of the test's
//! own, asks it to ask; the user types in the sealed prompt; and polkit's
//! helper, standing in too, says whether that was right.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::collections::HashMap;
use std::io::{BufRead, BufReader};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use omorfos::{Input, Roles};
use omorfos_ask::pinentry::{Key, Wanted};
use omorfos_ask::{AGENT, Account, Asking, Layout, PATH, Places};
use omorfos_config::{KeyNames, Part, States, Theme};
use omorfos_i18n::{ASK, Words};
use omorfos_ui::{Area, Text};
use smithay::input::keyboard::Keycode;
use zbus::blocking::connection::Builder;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::{Header, Message};
use zbus::zvariant::{OwnedValue, Value};

use crate::common::{HEIGHT, Session, WIDTH, key};

/// A bus of the test's own, gone when the test is.
struct Daemon {
    child: Child,
    address: String,
    _directory: tempfile::TempDir,
}

impl Daemon {
    fn start() -> Self {
        let directory = tempfile::TempDir::new().unwrap();
        let listen = format!("--address=unix:path={}/bus", directory.path().display());
        // Killed by the kernel once the thread that started it ends, so
        // that a test killed before it could stop it leaves none running.
        let mut child = Command::new("setpriv")
            .args(["--pdeathsig", "KILL", "--", "dbus-daemon", "--session"])
            .args(["--nofork", "--print-address=1", &listen])
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut address = String::new();
        let stdout = child.stdout.take().unwrap();
        BufReader::new(stdout).read_line(&mut address).unwrap();
        Self {
            child,
            address: address.trim().to_owned(),
            _directory: directory,
        }
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Who registered as the agent, and for which session.
type Registered = Arc<Mutex<Vec<(String, String, String)>>>;

/// polkit's authority, which takes the agent of a session.
struct Authority {
    registered: Registered,
}

#[zbus::interface(name = "org.freedesktop.PolicyKit1.Authority")]
impl Authority {
    #[zbus(name = "RegisterAuthenticationAgent")]
    #[expect(
        clippy::needless_pass_by_value,
        reason = "the interface macro hands each argument over as it is sent"
    )]
    fn register(
        &self,
        #[zbus(header)] header: Header<'_>,
        subject: (String, HashMap<String, OwnedValue>),
        locale: String,
        // A string, as polkit has it, not an object's path.
        path: String,
    ) {
        assert_eq!(subject.0, "unix-session");
        assert_eq!(path, PATH);
        let session = String::try_from(subject.1["session-id"].clone()).unwrap();
        let sender = header.sender().unwrap().to_string();
        let mut registered = self.registered.lock().unwrap();
        registered.push((sender, session, locale));
    }
}

/// polkit, standing in for the real one.
struct Polkit {
    connection: Connection,
    registered: Registered,
}

impl Polkit {
    fn start(daemon: &Daemon) -> Self {
        let registered = Registered::default();
        let authority = Authority {
            registered: Arc::clone(&registered),
        };
        let connection = Builder::address(daemon.address.as_str())
            .unwrap()
            .name("org.freedesktop.PolicyKit1")
            .unwrap()
            .serve_at("/org/freedesktop/PolicyKit1/Authority", authority)
            .unwrap()
            .build()
            .unwrap();
        Self {
            connection,
            registered,
        }
    }

    /// The agent that registered, once one has.
    fn agent(&self) -> Option<String> {
        let registered = self.registered.lock().unwrap();
        registered.first().map(|(agent, _, _)| agent.clone())
    }
}

/// Asks the agent to ask the user, as polkit does, for the request whose
/// cookie is the file the helper writes down what it was asked in; for
/// `uids` and `gids`, and someone of a kind it does not know. It is sent
/// before this returns, and its answer waited for on a thread of its own.
fn begin(
    connection: &Connection,
    agent: &str,
    cookie: &Path,
    identities: (&[u32], &[u32]),
) -> JoinHandle<Result<(), String>> {
    begin_with(connection, agent, cookie, identities, ASKED, HashMap::new())
}

/// What polkit says it asks for, where a test does not say otherwise.
const ASKED: &str = "Authentication is needed to install software";

/// What the box polkit's request is asked in says, as the agent has it
/// once polkit's helper has asked for the password: polkit's `message` and
/// the command it gave, for `user`.
fn polkit_asks(message: &str, command: Option<&str>, user: (&str, Account)) -> Asking {
    let words = Words::in_locale(&ASK, "en_GB.UTF-8");
    let said = (message.to_owned(), command.map(str::to_owned));
    let mut asking = omorfos_ask::of_polkit(&words, said, user);
    "Password: ".clone_into(&mut asking.question);
    asking
}

/// The box that asks what `asking` says, as the agent lays it out under
/// `theme` on a screen with `room` units of height for it: where
/// everything of it is (ADR 119).
fn laid(theme: &Theme, asking: &Asking, room: Option<u32>) -> Layout {
    Layout::of(&mut Text::new(), (theme, KeyNames::Signs), asking, room)
}

/// The boxes most tests see, on the tests' screen under the built-in
/// theme: polkit's, asking the user at the keyboard for what [`begin`]
/// says; and GnuPG's, for a key of Alice's, whose fingerprint takes a
/// second line, so that its field is lower.
fn boxes() -> &'static [Layout; 2] {
    static BOXES: std::sync::OnceLock<[Layout; 2]> = std::sync::OnceLock::new();
    BOXES.get_or_init(|| {
        let theme = Theme::default();
        let polkit = polkit_asks(ASKED, None, ("me", Account::Own));
        let key = Key {
            name: "Alice <alice@example.org>".to_owned(),
            fingerprint: "0123 4567 89AB CDEF 0123 4567 89AB CDEF 0123 4567".to_owned(),
        };
        let wanted = Wanted {
            key: Some(key),
            ..Wanted::default()
        };
        let gnupg = omorfos_ask::of_key(&Words::in_locale(&ASK, "en_GB.UTF-8"), &wanted);
        [laid(&theme, &polkit, None), laid(&theme, &gnupg, None)]
    })
}

/// polkit's box, as most tests see it.
fn at() -> &'static Layout {
    &boxes()[0]
}

/// Where on a screen `screen` large, in units, `area` of the box `laid`
/// is, the box scrolled `scrolled` units down: its surface is in the
/// middle of the screen.
fn placed(laid: &Layout, (area, scrolled): (Area, u32), screen: (i32, i32)) -> Area {
    let (wide, tall) = laid.surface();
    let left = (screen.0 - wide.cast_signed()) / 2;
    let top = (screen.1 - tall.cast_signed()) / 2;
    let (x, y, across, down) = laid.on_surface(area, scrolled);
    (left + x, top + y, across, down)
}

/// Where on the tests' screen `area` of the box `laid` is.
fn on_screen(laid: &Layout, area: Area) -> Area {
    placed(laid, (area, 0), (WIDTH, HEIGHT))
}

/// The middle of `area`.
fn middle((x, y, width, height): Area) -> (f64, f64) {
    let middle = |at: i32, across: u32| f64::from(at + across.cast_signed() / 2);
    (middle(x, width), middle(y, height))
}

/// As [`begin`], with polkit's `said` message and `details` map.
fn begin_with(
    connection: &Connection,
    agent: &str,
    cookie: &Path,
    (uids, gids): (&[u32], &[u32]),
    said: &str,
    details: HashMap<&str, &str>,
) -> JoinHandle<Result<(), String>> {
    let identity = |kind: &str, key: &str, number: u32| {
        let details = HashMap::from([(key.to_owned(), Value::from(number))]);
        (kind.to_owned(), details)
    };
    let mut identities: Vec<_> = uids
        .iter()
        .map(|uid| identity("unix-user", "uid", *uid))
        .collect();
    identities.extend(gids.iter().map(|gid| identity("unix-group", "gid", *gid)));
    identities.push(identity("unix-netgroup", "id", 1));
    let asked = (
        "org.example.install",
        said,
        "",
        details,
        cookie.display().to_string(),
        identities,
    );
    let message = Message::method_call(PATH, "BeginAuthentication")
        .unwrap()
        .destination(agent)
        .unwrap()
        .interface(AGENT)
        .unwrap()
        .build(&asked)
        .unwrap();
    let serial = message.primary_header().serial_num();
    // Listening before it is sent, so that the answer is not missed.
    let replies = MessageIterator::from(connection);
    connection.send(&message).unwrap();
    std::thread::spawn(move || {
        for reply in replies.flatten() {
            let header = reply.header();
            if header.reply_serial() == Some(serial) {
                let refused = header.error_name().map(ToString::to_string);
                return refused.map_or(Ok(()), Err);
            }
        }
        Err("the bus went away".to_owned())
    })
}

/// The user at the keyboard, and another, as the system lists them.
fn people(directory: &Path) -> (PathBuf, PathBuf) {
    let me = rustix::process::getuid().as_raw();
    let users = directory.join("passwd");
    let groups = directory.join("group");
    let listed = format!("root:x:0:0::/root:/bin/sh\nme:x:{me}:{me}::/home/me:/bin/sh\n");
    std::fs::write(&users, listed).unwrap();
    std::fs::write(&groups, "root:x:0:\nsudo:x:27:me\n").unwrap();
    (users, groups)
}

/// The agent, started for the session, and polkit, once it has registered.
struct Asker {
    polkit: Polkit,
    agent: String,
    running: JoinHandle<String>,
    directory: tempfile::TempDir,
    daemon: Daemon,
}

fn start(session: &mut Session) -> Asker {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/polkit-helper");
    start_with(session, helper)
}

/// The same, with the helper at `helper`.
fn start_with(session: &mut Session, helper: PathBuf) -> Asker {
    start_with_door(session, helper, |directory| {
        Some(directory.join(omorfos_ask::DOOR))
    })
}

/// The same, with the door GnuPG's pinentry asks at where `door` says, in
/// the agent's directory. The box for a new passphrase, answered, waits
/// for it to be asked again for a minute and more, as no test but one
/// about that wait ending is to be caught by it however slow the machine.
fn start_with_door(
    session: &mut Session,
    helper: PathBuf,
    door: impl FnOnce(&Path) -> Option<PathBuf>,
) -> Asker {
    let again_within = crate::common::patience(ms(60_000));
    start_with_everything(session, helper, door, again_within)
}

/// The same, with the box for a new passphrase, answered, waiting
/// `again_within` for it to be asked again.
fn start_with_everything(
    session: &mut Session,
    helper: PathBuf,
    door: impl FnOnce(&Path) -> Option<PathBuf>,
    again_within: std::time::Duration,
) -> Asker {
    let daemon = Daemon::start();
    let polkit = Polkit::start(&daemon);
    let directory = tempfile::TempDir::new().unwrap();
    let (users, groups) = people(directory.path());
    let places = Places {
        system: daemon.address.clone(),
        session: Some("7".to_owned()),
        locale: "en_GB.UTF-8".to_owned(),
        helper,
        users,
        groups,
        me: rustix::process::getuid().as_raw(),
        config: Some(session.config.path().to_owned()),
        kept: None,
        wayland: None,
        door: door(directory.path()),
        pinentry: pinentry(),
        again_within,
    };
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, Roles::ASK)
        .unwrap();
    let running =
        std::thread::spawn(move || crate::keeper::said(omorfos_ask::run(&places, theirs)));
    // Starting omorfos-ask and registering with polkit depends on wall-clock
    // scheduling under load (#312), so wait by real time scaled by
    // OMORFOS_TEST_TIME_SCALE rather than a fixed turn count.
    session.eventually_within(std::time::Duration::from_secs(10), |_| {
        polkit.agent().is_some() || running.is_finished()
    });
    let agent = polkit.agent();
    assert!(
        agent.is_some(),
        "omorfos-ask did not register with polkit (exited: {})",
        running.is_finished()
    );
    let agent = agent.unwrap();
    Asker {
        polkit,
        agent,
        running,
        directory,
        daemon,
    }
}

/// The colour of the prompt's box, as the theme has it.
fn question() -> u32 {
    let colour = Theme::default()
        .style(Part::Password, States::NONE)
        .background;
    u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue])
}

/// Where on the screen the middle of `area` of polkit's box is: the box
/// is in the middle.
fn on_prompt(area: Area) -> (f64, f64) {
    middle(on_screen(at(), area))
}

/// Whether a prompt is up, polkit's or GnuPG's, by the colour near its top
/// left corner.
fn up(session: &mut Session) -> bool {
    let picture = session.draw();
    boxes().iter().any(|laid| {
        let (left, top, ..) = on_screen(laid, (0, 0, 0, 0));
        picture.at(left + 12, top + 12) == question()
    })
}

/// Waits for the prompt to be up, taking what is typed in its field, and
/// to have been given the keyboard. polkit's is up from when its helper is
/// started, and takes no key, Escape among them, until the helper asks for
/// the password: which comes after the helper writes down whom it was
/// asked for, and on a busy machine any while after (#310).
fn wait_up(session: &mut Session) {
    session.eventually(|session| up(session) && typing(session));
    for _ in 0..10 {
        session.step();
    }
}

fn tap(session: &mut Session, code: Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

fn click(session: &mut Session, at: (f64, f64)) {
    session
        .compositor_mut()
        .input(Input::Motion { x: at.0, y: at.1 }, 0);
    for pressed in [true, false] {
        session.compositor_mut().input(
            Input::Button {
                button: 0x110,
                pressed,
            },
            0,
        );
    }
}

/// What the helper wrote down.
fn helped(cookie: &Path) -> String {
    std::fs::read_to_string(cookie).unwrap_or_default()
}

/// Lets the helper of `cookie`, one ending `-slow`, ask for the password,
/// once polkit's box is seen up and not yet taking keys, and waits for it
/// to take them; then holds back the next helper of the same cookie, as
/// for a wrong password, until it is let ask in its turn.
///
/// What is on the screen may be from before what the asker is doing now,
/// on a busy machine: a box taking keys, from before polkit's was put up in
/// its place or asked again, though the asker is now checking and takes
/// none, Escape among them (#310). Held back from asking, it shows its box
/// not taking them, which has to be seen first; a box seen taking keys
/// after that is the one asking now.
fn released(session: &mut Session, cookie: &Path) {
    session.eventually(|session| up(session) && !typing(session));
    let mut go = cookie.as_os_str().to_owned();
    go.push(".go");
    std::fs::write(&go, "").unwrap();
    wait_up(session);
    std::fs::remove_file(&go).unwrap();
}

#[test]
fn the_password_typed_in_the_sealed_prompt_is_checked_by_polkits_helper() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let registered = asker.polkit.registered.lock().unwrap().clone();
    assert_eq!(registered[0].1, "7", "for this session");
    assert_eq!(registered[0].2, "en_GB.UTF-8");
    let cookie = asker.directory.path().join("asked-slow");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[0, me], &[]),
    );
    released(&mut session, &cookie);
    assert!(
        helped(&cookie).starts_with("user me\n"),
        "the user's own password"
    );

    // Wrong first, and asked again, afresh.
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.eventually(|_| helped(&cookie).matches("user me").count() == 2);
    assert!(helped(&cookie).contains("typed a\n"));
    assert!(!answer.is_finished());
    released(&mut session, &cookie);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    // Shown and hidden again by the button, which types nothing.
    click(&mut session, on_prompt(at().eye));
    click(&mut session, on_prompt(at().eye));
    // Authenticate answers only once the box has been up a moment (ADR
    // 111), by the asker's clock, which on a busy machine runs on past
    // anything the test could wait: so it is clicked, every so many turns,
    // until it answers. One too soon does nothing; one after it answered
    // reaches a box checking what was typed, which takes nothing, or none.
    let mut turns = 0_u32;
    session.eventually(|session| {
        if turns.is_multiple_of(20) {
            click(session, on_prompt(at().go));
        }
        turns += 1;
        answer.is_finished()
    });
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(helped(&cookie).ends_with("typed atx\n"));
    session.eventually(|session| !up(session));
    assert!(!asker.running.is_finished());
}

#[test]
fn giving_up_says_so_to_polkit() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    tap(&mut session, key::ESCAPE);
    session.eventually(|_| answer.is_finished());
    let refused = answer.join().unwrap().unwrap_err();
    assert!(refused.contains("Cancelled"), "{refused}");
    // Gone, as it fades out, before the next is asked.
    session.eventually(|session| !up(session));

    // And by the button, for a member of a group that may.
    let cookie = asker.directory.path().join("again");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[], &[27]),
    );
    wait_up(&mut session);
    click(&mut session, on_prompt(at().cancel));
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());
    session.eventually(|session| !up(session));
}

#[test]
fn polkit_may_give_up_asking_and_ask_again() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let me = rustix::process::getuid().as_raw();
    let first = asker.directory.path().join("first");
    let second = asker.directory.path().join("second");
    let answer = begin(&asker.polkit.connection, &asker.agent, &first, (&[me], &[]));
    wait_up(&mut session);
    // Asked again meanwhile, the second waits for the first.
    let next = begin(
        &asker.polkit.connection,
        &asker.agent,
        &second,
        (&[me], &[]),
    );
    let cancel = |cookie: &Path| {
        let cookie = cookie.display().to_string();
        let agent = asker.agent.as_str();
        let reply = asker.polkit.connection.call_method(
            Some(agent),
            PATH,
            Some(AGENT),
            "CancelAuthentication",
            &(cookie,),
        );
        reply.unwrap();
    };
    // Given up on while it waits, it is never asked.
    cancel(&second);
    session.eventually(|_| next.is_finished());
    assert!(next.join().unwrap().is_err());
    // And the one being asked, which a third then takes the place of.
    let third = asker.directory.path().join("third");
    let last = begin(&asker.polkit.connection, &asker.agent, &third, (&[me], &[]));
    cancel(&first);
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());
    session.eventually(|_| !helped(&third).is_empty());
    cancel(&third);
    session.eventually(|_| last.is_finished());
    assert!(last.join().unwrap().is_err());
    assert_eq!(helped(&second), "", "nothing was checked of the second");
}

#[test]
fn a_request_nobody_here_may_say_yes_to_is_given_up_at_once() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[4242], &[]),
    );
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());
    assert_eq!(helped(&cookie), "", "nothing was checked");
}

#[test]
fn only_polkit_is_heard() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let other = Builder::address(asker.daemon.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let cookie = asker.directory.path().join("asked");
    let answer = begin(&other, &asker.agent, &cookie, (&[0], &[]));
    session.eventually(|_| answer.is_finished());
    let refused = answer.join().unwrap().unwrap_err();
    assert!(refused.contains("AccessDenied"), "{refused}");
    // Nor is anything but what an agent is asked.
    let reply = asker.polkit.connection.call_method(
        Some(asker.agent.as_str()),
        PATH,
        Some(AGENT),
        "Explode",
        &(),
    );
    assert!(reply.unwrap_err().to_string().contains("UnknownMethod"));
    let reply = asker.polkit.connection.call_method(
        Some(asker.agent.as_str()),
        "/elsewhere",
        Some(AGENT),
        "BeginAuthentication",
        &(),
    );
    assert!(reply.unwrap_err().to_string().contains("UnknownMethod"));
    let reply = asker.polkit.connection.call_method(
        Some(asker.agent.as_str()),
        PATH,
        Some(AGENT),
        "BeginAuthentication",
        &("too few",),
    );
    assert!(reply.unwrap_err().to_string().contains("InvalidArgs"));
}

#[test]
fn the_agent_does_not_believe_another_program_that_polkit_has_gone() {
    let mut session = Session::new();
    let asker = start(&mut session);
    // Any user may send a signal on the system's bus, straight to the
    // agent, in the bus's words.
    let liar = Builder::address(asker.daemon.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let said = ("org.freedesktop.PolicyKit1", ":1.1", "");
    liar.emit_signal(
        Some(asker.agent.as_str()),
        "/forged",
        "org.example.Forged",
        "NameOwnerChanged",
        &said,
    )
    .unwrap();
    for _ in 0..50 {
        session.step();
    }
    assert!(!asker.running.is_finished(), "it goes on");
    // Polkit going in truth still ends it.
    drop(asker.polkit);
    session.eventually(|_| asker.running.is_finished());
}

#[test]
fn the_agent_ends_once_polkit_has_gone() {
    let mut session = Session::new();
    let asker = start(&mut session);
    drop(asker.polkit);
    session.eventually(|_| asker.running.is_finished());
    assert_eq!(
        asker.running.join().unwrap(),
        "polkit can no longer be heard"
    );
}

/// The colour of the border of the field while it is typed into, or not.
fn field_border(typing: bool) -> u32 {
    let states = if typing {
        States::NONE.with(omorfos_config::State::Focused)
    } else {
        States::NONE
    };
    let colour = Theme::default()
        .style(Part::PasswordInput, states)
        .border
        .top
        .color;
    u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue])
}

/// The box whose field is being typed into, polkit's or GnuPG's, by the
/// colour of its field's border where that box has it.
fn typed_into(session: &mut Session) -> Option<&'static Layout> {
    let border = field_border(true);
    let picture = session.draw();
    boxes().iter().find(|laid| {
        let (left, top, ..) = on_screen(laid, laid.field);
        picture.at(left + 20, top) == border
    })
}

/// Whether the field is being typed into.
fn typing(session: &mut Session) -> bool {
    typed_into(session).is_some()
}

#[test]
fn what_is_typed_can_be_taken_back_and_what_types_nothing_is_passed_over() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked-open");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    tap(&mut session, key::X);
    tap(&mut session, key::BACKSPACE);
    // Tab types nothing that could be shown, nor does a chord.
    tap(&mut session, key::TAB);
    session.compositor_mut().input(
        Input::Key {
            code: key::CONTROL,
            pressed: true,
        },
        0,
    );
    tap(&mut session, key::A);
    session.compositor_mut().input(
        Input::Key {
            code: key::CONTROL,
            pressed: false,
        },
        0,
    );
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    // A click on the field is no button.
    click(&mut session, on_prompt(at().field));
    // Nor is the pointer anywhere once it has left the box.
    session
        .compositor_mut()
        .input(Input::Motion { x: 2.0, y: 2.0 }, 0);
    // Gone on, a click on Cancel after is too late to count.
    tap(&mut session, key::RETURN);
    click(&mut session, on_prompt(at().cancel));
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
}

#[test]
fn keys_pressed_while_it_is_not_yet_asked_are_not_taken() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked-slow");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    session.eventually(up);
    for _ in 0..10 {
        session.step();
    }
    assert!(!typing(&mut session), "up, and not yet asking");
    tap(&mut session, key::X);
    // The prompt is given time to have heard the key, and the helper only
    // then asks: a helper that asked sooner, as one busy machine had it,
    // would have the key typed into the field.
    let heard = std::time::Instant::now() + std::time::Duration::from_millis(300);
    while std::time::Instant::now() < heard {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let mut go = cookie.clone().into_os_string();
    go.push(".go");
    std::fs::write(go, "").unwrap();
    session.eventually(typing);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()), "{}", helped(&cookie));
}

#[test]
fn escape_and_cancel_work_while_waiting_for_the_helper_or_checking() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let me = rustix::process::getuid().as_raw();

    // Escape cancels immediately while waiting for the helper to ask (#318).
    let cookie = asker.directory.path().join("escape-slow");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    session.eventually(up);
    assert!(!typing(&mut session), "up, and not yet asking");
    tap(&mut session, key::ESCAPE);
    session.eventually(|_| answer.is_finished());
    let refused = answer.join().unwrap().unwrap_err();
    assert!(refused.contains("Cancelled"), "{refused}");
    session.eventually(|session| !up(session));

    // Clicking Go is ignored while checking, while clicking Cancel cancels
    // immediately (#318).
    let cookie = asker.directory.path().join("cancel-check-slow");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    tap(&mut session, key::RETURN);
    session.eventually(|session| !typing(session));
    // Wait past ADR 111's real-time confirm grace (500 ms) so clicking Go
    // reaches answered() and is refused by the checking state.
    std::thread::sleep(std::time::Duration::from_millis(600));
    click(&mut session, on_prompt(at().go));
    for _ in 0..30 {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!answer.is_finished(), "Go does not answer while checking");
    click(&mut session, on_prompt(at().cancel));
    session.eventually(|_| answer.is_finished());
    let refused = answer.join().unwrap().unwrap_err();
    assert!(refused.contains("Cancelled"), "{refused}");
    session.eventually(|session| !up(session));
}

#[test]
fn a_helper_that_cannot_be_started_or_started_again_gives_up() {
    let mut session = Session::new();
    let asker = start_with(
        &mut session,
        PathBuf::from("/nowhere/polkit-agent-helper-1"),
    );
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());

    // One that goes once it has been tried.
    let mut session = Session::new();
    let directory = tempfile::TempDir::new().unwrap();
    let helper = directory.path().join("polkit-agent-helper-1");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/polkit-helper");
    std::fs::copy(fixture, &helper).unwrap();
    let asker = start_with(&mut session, helper.clone());
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    std::fs::remove_file(&helper).unwrap();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());
}

#[test]
fn a_prompt_whose_screen_goes_is_given_up() {
    let mut session = Session::new();
    let other = session.add_output((WIDTH, HEIGHT));
    session.step();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let first = session.output();
    session.compositor_mut().remove_output(&first);
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());
    drop(other);
}

#[test]
fn the_prompt_is_drawn_at_the_scale_of_its_screen() {
    let mut session = Session::with_config(&[("config.yaml", "output: { scale: 1.25 }\n")]);
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let _answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    // In the middle of a screen 512 by 384 units large, each unit a pixel
    // and a quarter.
    let scaled = |units: i32| units * 5 / 4;
    let (left, top, ..) = placed(at(), ((0, 0, 0, 0), 0), (512, 384));
    let inside = (scaled(left + 12), scaled(top + 12));
    session.eventually(|session| session.draw().at(inside.0, inside.1) == question());
}

#[test]
fn the_agent_ends_with_the_session() {
    let mut session = Session::new();
    let asker = start(&mut session);
    drop(session);
    let begun = std::time::Instant::now();
    while !asker.running.is_finished() {
        assert!(
            begun.elapsed() < std::time::Duration::from_secs(10),
            "never ended"
        );
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    assert_eq!(asker.running.join().unwrap(), "the session ended");
}

#[test]
fn the_agent_looks_for_the_compositor_where_the_environment_says() {
    let directory = tempfile::TempDir::new().unwrap();
    let runtime = directory.path().as_os_str().to_owned();
    let variable = move |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some(runtime.clone()),
        "WAYLAND_DISPLAY" => Some(std::ffi::OsString::from("wayland-9")),
        "LANG" => Some(std::ffi::OsString::from("pl_PL.UTF-8")),
        _ => None,
    };
    let failure = omorfos_ask::start(&variable).to_string();
    let socket = directory.path().join("wayland-9");
    assert!(
        failure.starts_with(&format!("{}: ", socket.display())),
        "{failure}"
    );
}

#[test]
fn the_agent_cannot_start_without_its_session_or_polkit() {
    // Where the compositor is reached, but not told which session this is.
    let directory = tempfile::TempDir::new().unwrap();
    let _listening = std::os::unix::net::UnixListener::bind(directory.path().join("w")).unwrap();
    let runtime = directory.path().as_os_str().to_owned();
    let variable = move |name: &str| match name {
        "XDG_RUNTIME_DIR" => Some(runtime.clone()),
        "WAYLAND_DISPLAY" => Some(std::ffi::OsString::from("w")),
        _ => None,
    };
    let failure = omorfos_ask::start(&variable).to_string();
    assert!(failure.contains("XDG_SESSION_ID"), "{failure}");

    // Told, on a bus with no polkit on it.
    let mut session = Session::new();
    let daemon = Daemon::start();
    let (users, groups) = people(directory.path());
    let places = Places {
        system: daemon.address.clone(),
        session: Some("7".to_owned()),
        locale: "C".to_owned(),
        helper: PathBuf::from("/nowhere"),
        users,
        groups,
        me: 0,
        config: None,
        kept: None,
        wayland: None,
        door: None,
        pinentry: PathBuf::from("/nowhere"),
        again_within: omorfos_ask::AGAIN_WITHIN,
    };
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, Roles::ASK)
        .unwrap();
    let running = std::thread::spawn(move || omorfos_ask::run(&places, theirs).to_string());
    session.eventually(|_| running.is_finished());
    let failure = running.join().unwrap();
    assert!(failure.contains("PolicyKit1"), "{failure}");
}

/// Whether the box is where it rests: its left edge where it is in the
/// middle of the screen.
fn at_rest(session: &mut Session) -> bool {
    let (left, top, ..) = on_screen(at(), (0, 0, 0, 0));
    let picture = session.draw();
    picture.at(left + 3, top + 40) == question() && picture.at(left - 3, top + 40) != question()
}

/// Asks, types what is not right, and returns the session and the box up
/// again, with the configuration `files`.
fn wrong(files: &[(&str, &str)]) -> (Session, Asker, JoinHandle<Result<(), String>>) {
    let mut session = Session::with_config(files);
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    assert!(at_rest(&mut session));
    // Shown, and told so, the box keeps still until there is cause.
    session.send_frames(std::time::Duration::from_millis(1));
    session.step();
    assert!(at_rest(&mut session));
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.eventually(|_| helped(&cookie).matches("user me").count() == 2);
    (session, asker, answer)
}

#[test]
fn the_box_shakes_when_what_was_typed_was_not_right_and_comes_to_rest() {
    // The tests' sessions keep still unless a part says otherwise.
    let theme = "dialog.password { transition: 120ms; }\n";
    let (mut session, _asker, _answer) = wrong(&[("theme.css", theme)]);
    // Frames are shown a sixtieth of a second apart, by the time the
    // compositor tells them at; and only once the box has asked for the
    // next, as a screen would show it: a clock that ran on while the box
    // was late in drawing would leave its shake over before it was seen.
    let mut shown = 0;
    let mut frame = |session: &mut Session| {
        let output = session.output();
        if session.compositor().awaits_frame(&output) {
            shown += 16;
            session.send_frames(std::time::Duration::from_millis(shown));
        }
    };
    let mut moved = false;
    session.eventually(|session| {
        frame(session);
        moved |= !at_rest(session);
        moved
    });
    session.eventually(|session| {
        frame(session);
        at_rest(session)
    });
}

#[test]
fn a_theme_that_moves_nothing_or_motion_reduced_has_the_box_keep_still() {
    // The tests' sessions keep still unless a part says otherwise, as the
    // question does here but for the setting.
    let moving = ("theme.css", "dialog.password { transition: 120ms; }\n");
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let still: [&[(&str, &str)]; 2] = [
        &[("theme.css", "dialog.password { transition: none; }\n")],
        &[moving, reduced],
    ];
    for files in still {
        let (mut session, _asker, _answer) = wrong(files);
        for _ in 0..30 {
            session.send_frames(std::time::Duration::from_millis(16));
            assert!(at_rest(&mut session), "{files:?}");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }
}

/// Whether `pixel` is red, as a hard red shadow is over the dim, however
/// much of it shows.
fn red(pixel: u32) -> bool {
    let (red, green, blue) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
    red > green + 0x40 && red > blue + 0x40
}

/// Where the box's left edge is, on a row across its middle, and whether
/// a hard red shadow four pixels wide is right beside it: red two pixels
/// out, and the dimmed desktop six out.
fn edge_shadowed(session: &mut Session) -> (i32, bool) {
    let row = HEIGHT / 2;
    let picture = session.draw();
    let dim = picture.at(5, row);
    let edge = (0..WIDTH).find(|x| picture.at(*x, row) != dim && !red(picture.at(*x, row)));
    let edge = edge.unwrap();
    let shadowed = red(picture.at(edge - 2, row)) && picture.at(edge - 6, row) == dim;
    (edge, shadowed)
}

#[test]
fn the_box_casts_its_shadow_where_it_is_as_it_shakes() {
    let theme = "dialog.password { transition: 120ms; box-shadow: 0 0 0 4px #ff0000; }\n";
    let (mut session, _asker, _answer) = wrong(&[("theme.css", theme)]);
    let rest = on_screen(at(), (0, 0, 0, 0)).0;
    // The time each frame is shown at is held still until the box has
    // been drawn as it is then, however long it takes to draw: first a
    // moment into the shake, which it is shown moved at; then after it.
    let held_at = |session: &mut Session, at: u64, moved: bool| {
        session.eventually(|session| {
            session.send_frames(std::time::Duration::from_millis(at));
            let (edge, shadowed) = edge_shadowed(session);
            assert!(shadowed, "the shadow is beside the box at {edge}");
            (edge != rest) == moved
        });
    };
    held_at(&mut session, 16, true);
    held_at(&mut session, 16 + 1000, false);
}

#[test]
fn the_eye_says_what_it_does_when_the_pointer_rests_on_it() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let _answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    // Under the end of the field, where the tooltip is.
    let field = on_screen(at(), at().field);
    let left = field.0 + field.2.cast_signed();
    let top = field.1 + field.3.cast_signed();
    let under = (left - 30, top + 12);
    // A stretch across it, which its words cross.
    let row = |session: &mut Session| {
        let picture = session.draw();
        (under.0 - 100..under.0)
            .map(|x| picture.at(x, under.1))
            .collect::<Vec<_>>()
    };
    let before = row(&mut session);
    let eye = on_prompt(at().eye);
    session
        .compositor_mut()
        .input(Input::Motion { x: eye.0, y: eye.1 }, 0);
    session.eventually(|session| row(session) != before);
    // And not once it has gone.
    session
        .compositor_mut()
        .input(Input::Motion { x: 2.0, y: 2.0 }, 0);
    session.eventually(|session| row(session) == before);
}

/// Whether the keyboard is on the button in `area` of the prompt, by the
/// colour of the ring round it, just above its top: close round the eye,
/// which is in the field, and a little way out from the others.
fn ringed(session: &mut Session, area: Area) -> bool {
    let (x, y, across, _) = on_screen(at(), area);
    let colour = Theme::default()
        .style(
            Part::PasswordButton,
            States::NONE.with(omorfos_config::State::Focused),
        )
        .outline
        .color;
    let ring = u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue]);
    let (left, top) = (x + across.cast_signed() / 2, y);
    let picture = session.draw();
    (1..=4).any(|up| picture.at(left, top - up) == ring)
}

/// Presses Tab with Shift held.
fn back_tab(session: &mut Session) {
    let shift = |session: &mut Session, pressed| {
        session.compositor_mut().input(
            Input::Key {
                code: key::SHIFT,
                pressed,
            },
            0,
        );
    };
    shift(session, true);
    tap(session, key::TAB);
    shift(session, false);
}

/// A row across the field, which shows what is typed.
fn field_row(session: &mut Session) -> Vec<u32> {
    let (left, top, across, down) = on_screen(at(), at().field);
    let middle = top + down.cast_signed() / 2;
    let picture = session.draw();
    (left..left + across.cast_signed())
        .map(|x| picture.at(x, middle))
        .collect()
}

#[test]
fn the_buttons_are_reached_with_tab_and_pressed_with_enter() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    session.eventually(typing);
    let hidden = field_row(&mut session);
    // The eye first, which Enter has show what is typed.
    tap(&mut session, key::TAB);
    session.eventually(|session| ringed(session, at().eye) && !typing(session));
    tap(&mut session, key::RETURN);
    session.eventually(|session| field_row(session) != hidden);
    // Then Cancel, Authenticate, and round to the field.
    tap(&mut session, key::TAB);
    session.eventually(|session| ringed(session, at().cancel) && !ringed(session, at().eye));
    tap(&mut session, key::TAB);
    session.eventually(|session| ringed(session, at().go) && !ringed(session, at().cancel));
    tap(&mut session, key::TAB);
    session.eventually(|session| typing(session) && !ringed(session, at().go));
    // And back.
    back_tab(&mut session);
    session.eventually(|session| ringed(session, at().go));
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(helped(&cookie).ends_with("typed atx\n"));
}

#[test]
fn typing_goes_back_to_the_field_and_enter_on_cancel_gives_up() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    for _ in 0..2 {
        back_tab(&mut session);
    }
    session.eventually(|session| ringed(session, at().cancel));
    tap(&mut session, key::A);
    session.eventually(|session| typing(session) && !ringed(session, at().cancel));
    for _ in 0..2 {
        back_tab(&mut session);
    }
    session.eventually(|session| ringed(session, at().cancel));
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    let refused = answer.join().unwrap().unwrap_err();
    assert!(refused.contains("Cancelled"), "{refused}");
}

/// Presses `code` down, or lets it go.
fn key_down(session: &mut Session, code: Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

#[test]
fn backspace_held_takes_out_one_character_after_another_as_keys_repeat() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    for _ in 0..6 {
        tap(&mut session, key::Q);
    }
    // Held until no dot is left where they are drawn, which one press alone
    // would not do; that more are taken out than there are is nothing.
    let undotted = |session: &mut Session| {
        let row = field_row(session);
        row[12..60].iter().all(|pixel| *pixel == row[150])
    };
    session.eventually(|session| !undotted(session));
    key_down(&mut session, key::BACKSPACE, true);
    session.eventually(undotted);
    key_down(&mut session, key::BACKSPACE, false);
    for code in [key::A, key::T, key::X, key::RETURN] {
        tap(&mut session, code);
    }
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
}

#[test]
fn ctrl_and_a_chooses_all_that_is_typed_to_take_out_and_super_and_a_does_not() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let chosen = |session: &mut Session, held: Keycode| {
        key_down(session, held, true);
        tap(session, key::A);
        key_down(session, held, false);
    };
    // Chosen with Ctrl, as in every program (ADR 125), and taken out at
    // once by Backspace. Super and A, the desktop's, chooses nothing: what
    // is typed after it goes after what is there, and not over it.
    for code in [key::Q, key::Q] {
        tap(&mut session, code);
    }
    chosen(&mut session, key::CONTROL);
    tap(&mut session, key::BACKSPACE);
    for code in [key::A, key::T] {
        tap(&mut session, code);
    }
    chosen(&mut session, key::SUPER);
    for code in [key::X, key::RETURN] {
        tap(&mut session, code);
    }
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
}

#[test]
fn ctrl_and_a_chooses_all_that_is_typed_for_what_is_typed_next_to_take_its_place() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let chosen = |session: &mut Session, held: Keycode| {
        key_down(session, held, true);
        tap(session, key::A);
        key_down(session, held, false);
    };
    // Chosen with Ctrl, and typed over.
    for code in [key::Q, key::Q] {
        tap(&mut session, code);
    }
    chosen(&mut session, key::CONTROL);
    for code in [key::A, key::T, key::X, key::RETURN] {
        tap(&mut session, code);
    }
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
}

// --- GnuPG's passphrases ------------------------------------------------

/// The pinentry, as the workspace builds it beside the tests.
fn pinentry() -> PathBuf {
    let tests = std::env::current_exe().unwrap();
    let built = tests
        .parent()
        .and_then(Path::parent)
        .unwrap()
        .join("omorfos-pinentry");
    assert!(
        built.exists(),
        "omorfos-pinentry is built with the workspace: {}",
        built.display()
    );
    built
}

/// What every home of GnuPG's here tells its agent. How many times a
/// passphrase is hashed is said: left to itself, the agent times how many
/// it can do in a tenth of a second, which on a busy machine is as
/// unreliable as anything timed. And the agent asks no smart card: with
/// one plugged in, as a security key may be, GnuPG signs with the card's
/// key by default, which no home here holds, and asks for no passphrase.
const AGENT_CONF: &str = "allow-loopback-pinentry\ns2k-count 65536\ndisable-scdaemon\n";

/// A home of GnuPG's of its own, private to the user as GnuPG wants it.
fn home_of_gnupg() -> tempfile::TempDir {
    use std::os::unix::fs::PermissionsExt;

    let home = tempfile::TempDir::new().unwrap();
    std::fs::set_permissions(home.path(), std::fs::Permissions::from_mode(0o700)).unwrap();
    home
}

/// Alice's key, whose passphrase is `atx`: the files of a home of GnuPG's
/// that holds it, by where they are in it. It is made once, for every test
/// to have a copy of. Making a key is not what is tested, takes GnuPG a
/// while on a busy machine, and now and then fails there with "Corrupted
/// protection", in other projects' tests too (GnuPG's T5309); what its
/// agent said is kept, so that a failure says more.
fn alices_key() -> &'static [(PathBuf, Vec<u8>)] {
    static KEY: std::sync::OnceLock<Vec<(PathBuf, Vec<u8>)>> = std::sync::OnceLock::new();
    KEY.get_or_init(|| {
        let home = home_of_gnupg();
        let log = home.path().join("agent.log");
        let conf = format!("{AGENT_CONF}log-file {}\n", log.display());
        std::fs::write(home.path().join("gpg-agent.conf"), conf).unwrap();
        let made = Command::new("gpg")
            .env("GNUPGHOME", home.path())
            .args(["--batch", "--yes", "--pinentry-mode", "loopback"])
            .args(["--passphrase", "atx", "--quick-gen-key"])
            .args(["Alice <alice@example.org>", "ed25519", "sign", "never"])
            .output()
            .unwrap();
        let _ = Command::new("gpgconf")
            .env("GNUPGHOME", home.path())
            .args(["--kill", "all"])
            .status();
        assert!(
            made.status.success(),
            "{}\ngpg-agent said:\n{}",
            String::from_utf8_lossy(&made.stderr),
            std::fs::read_to_string(&log).unwrap_or_default()
        );
        let files = ["pubring.kbx", "trustdb.gpg"].map(PathBuf::from);
        let keys = std::fs::read_dir(home.path().join("private-keys-v1.d")).unwrap();
        let keys = keys.map(|key| Path::new("private-keys-v1.d").join(key.unwrap().file_name()));
        files
            .into_iter()
            .chain(keys)
            .map(|file| {
                let held = std::fs::read(home.path().join(&file)).unwrap();
                (file, held)
            })
            .collect()
    })
}

/// A home of GnuPG's of its own, whose agent asks with the pinentry, and a
/// key in it of Alice's whose passphrase is `atx`. Its agent is stopped
/// when it goes.
struct Gnupg {
    home: tempfile::TempDir,
    runtime: PathBuf,
}

impl Gnupg {
    fn new(asker: &Asker) -> Self {
        use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};

        let home = home_of_gnupg();
        // A new passphrase is let be short and all letters: GnuPG would
        // otherwise ask to confirm it, which the pinentry says no to.
        let conf = format!(
            "{AGENT_CONF}pinentry-program {}\nmin-passphrase-len 0\nmin-passphrase-nonalpha 0\n",
            pinentry().display()
        );
        std::fs::write(home.path().join("gpg-agent.conf"), conf).unwrap();
        std::fs::DirBuilder::new()
            .mode(0o700)
            .create(home.path().join("private-keys-v1.d"))
            .unwrap();
        for (file, held) in alices_key() {
            let mut copy = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(home.path().join(file))
                .unwrap();
            std::io::Write::write_all(&mut copy, held).unwrap();
        }
        Self {
            home,
            runtime: asker.directory.path().to_owned(),
        }
    }

    /// `gpg`, in this home, as a program of the session runs it.
    fn gpg(&self, options: &[&str]) -> Command {
        let mut gpg = Command::new("gpg");
        gpg.env("GNUPGHOME", self.home.path())
            .env("XDG_RUNTIME_DIR", &self.runtime)
            .args(["--batch", "--yes"])
            .args(options);
        gpg
    }

    /// Changes the key's passphrase, which asks for the one it has and for
    /// a new one twice, on a thread of its own; and says whether it was
    /// changed.
    fn change(&self) -> JoinHandle<bool> {
        let mut changing = self.gpg(&["--pinentry-mode", "ask", "--passwd", "alice@example.org"]);
        std::thread::spawn(move || changing.output().is_ok_and(|done| done.status.success()))
    }

    /// Whether the key's passphrase is `passphrase`: whether it signs with
    /// it, given as GnuPG is told it by a program, not in the prompt, and
    /// not by the agent having it already.
    fn has(&self, passphrase: &str) -> bool {
        // Not by what the agent keeps of the key once unlocked.
        let forgot = Command::new("gpgconf")
            .env("GNUPGHOME", self.home.path())
            .args(["--reload", "gpg-agent"])
            .status()
            .unwrap();
        assert!(forgot.success());
        let mut signing = self.gpg(&["--pinentry-mode", "loopback", "--passphrase"]);
        signing.args([passphrase, "--sign"]);
        signing.arg(self.home.path().join("gpg-agent.conf"));
        signing.output().unwrap().status.success()
    }

    /// Signs a file, which asks for the key's passphrase, on a thread of its
    /// own; and says whether it was signed.
    fn sign(&self) -> JoinHandle<bool> {
        let file = self.home.path().join("note.txt");
        std::fs::write(&file, "hello").unwrap();
        let mut signing = self.gpg(&["--pinentry-mode", "ask", "--sign"]);
        signing.arg(&file);
        std::thread::spawn(move || signing.output().is_ok_and(|output| output.status.success()))
    }
}

impl Drop for Gnupg {
    fn drop(&mut self) {
        let _ = Command::new("gpgconf")
            .env("GNUPGHOME", self.home.path())
            .args(["--kill", "gpg-agent"])
            .status();
    }
}

#[test]
fn a_gnupg_passphrase_is_asked_in_the_sealed_prompt_and_given_to_gpg_agent() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);

    let signed = gnupg.sign();
    wait_up(&mut session);
    // Wrong first: the agent asks again, and the box says so as it shakes.
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.eventually(|session| !up(session) || signed.is_finished());
    wait_up(&mut session);
    assert!(!signed.is_finished(), "asked again");
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    tap(&mut session, key::RETURN);
    finished(&mut session, &signed);
    assert!(signed.join().unwrap(), "signed with the key");
    session.eventually(|session| !up(session));
}

#[test]
fn a_gnupg_passphrase_given_up_on_signs_nothing() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);

    let signed = gnupg.sign();
    wait_up(&mut session);
    tap(&mut session, key::ESCAPE);
    finished(&mut session, &signed);
    assert!(!signed.join().unwrap());
}

#[test]
fn a_pinentry_not_started_by_gpg_agent_is_not_heard() {
    use std::io::{Read, Write};

    let mut session = Session::new();
    let asker = start(&mut session);
    // Whatever is not the pinentry gpg-agent started, as this test is not,
    // is let in at the door and turned away at once: what it holds of the
    // door is closed on it, unread, which it is waited for, so that it is so
    // every time rather than as the threads happen to run. Closed with what
    // it said unread, it is told so first, and that the end has come after.
    // It asks as a pinentry would: let in, it would be asked for, and
    // its connection kept open for the answer. It may be turned away before
    // it has said all of it, and then it is told so as it writes (#292).
    let door = asker.directory.path().join(omorfos_ask::DOOR);
    let mut stranger = UnixStream::connect(&door).unwrap();
    let turned_away = |error: &std::io::Error| {
        use std::io::ErrorKind::{BrokenPipe, ConnectionReset};
        matches!(error.kind(), BrokenPipe | ConnectionReset)
    };
    let said = stranger.write_all(b"ASK passphrase first - -\n");
    assert!(
        said.as_ref().map_or_else(turned_away, |()| true),
        "{said:?}"
    );
    stranger.set_nonblocking(true).unwrap();
    let mut read = [0; 1];
    session.eventually(|_| match stranger.read(&mut read) {
        Ok(read) => read == 0,
        Err(error) => turned_away(&error),
    });
    assert!(!up(&mut session), "it is asked for nothing");
    let mut started = Command::new(pinentry())
        .env("XDG_RUNTIME_DIR", asker.directory.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let mut asking = started.stdin.take().unwrap();
    asking.write_all(b"GETPIN\nBYE\n").unwrap();
    drop(asking);
    // It is turned away when the agent next looks, and says so to whoever
    // asked it.
    let said = std::thread::spawn(move || started.wait_with_output().unwrap().stdout);
    session.eventually(|_| said.is_finished());
    let said = String::from_utf8(said.join().unwrap()).unwrap();
    assert!(said.contains("ERR 83886165"), "{said}");
    assert!(!up(&mut session), "and nothing is asked");
}

#[test]
fn without_a_door_for_gnupg_polkit_is_still_asked_for() {
    let mut session = Session::new();
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/polkit-helper");
    let asker = start_with_door(&mut session, helper, |_| {
        Some(PathBuf::from("/nowhere/door"))
    });
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished() || helped(&cookie).contains("typed atx"));
    assert!(!asker.running.is_finished());
}

#[test]
fn a_gnupg_passphrase_whose_agent_goes_is_asked_for_no_longer() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);

    let signed = gnupg.sign();
    wait_up(&mut session);
    let stopped = Command::new("gpgconf")
        .env("GNUPGHOME", gnupg.home.path())
        .args(["--kill", "gpg-agent"])
        .status()
        .unwrap();
    assert!(stopped.success());
    session.eventually(|session| !up(session));
    finished(&mut session, &signed);
    assert!(!signed.join().unwrap());
}

#[test]
fn gnupg_waits_its_turn_behind_polkit_and_is_asked_once_polkit_gives_up() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let me = rustix::process::getuid().as_raw();
    let cookie = asker.directory.path().join("asked");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);

    // Asked meanwhile, GnuPG waits, once its pinentry has knocked.
    let signed = gnupg.sign();
    knocked(&mut session, &asker);
    for _ in 0..100 {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!signed.is_finished(), "it waits");
    let polkits = said_above(&mut session);
    let reply = asker.polkit.connection.call_method(
        Some(asker.agent.as_str()),
        PATH,
        Some(AGENT),
        "CancelAuthentication",
        &(cookie.display().to_string(),),
    );
    reply.unwrap();
    session.eventually(|_| answer.is_finished());
    // What is typed into polkit's box once it has gone, into GnuPG's before
    // it is shown (#348), or into GnuPG's until the keyboard is quiet, the
    // user still typing for polkit's, is not for GnuPG.
    typing_across(&mut session, |session| {
        up(session) && said_above(session) != polkits
    });
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    tap(&mut session, key::RETURN);
    finished(&mut session, &signed);
    assert!(signed.join().unwrap(), "then it is asked");
}

/// Types as a user still typing does, a key every 20 milliseconds, until
/// `put_up` holds of the screen and for 600 milliseconds after, so that
/// whenever the box put up has the keyboard, a key comes to it within half
/// a second; then leaves the keyboard quiet for longer than half a second.
fn typing_across(session: &mut Session, mut put_up: impl FnMut(&mut Session) -> bool) {
    let mut since = None;
    while since.is_none_or(|since: std::time::Instant| since.elapsed() < ms(600)) {
        tap(session, key::Q);
        session.step();
        std::thread::sleep(ms(20));
        if since.is_none() && put_up(session) {
            since = Some(std::time::Instant::now());
        }
    }
    let quiet = std::time::Instant::now();
    while quiet.elapsed() < ms(800) {
        session.step();
        std::thread::sleep(ms(10));
    }
}

#[test]
fn polkit_asked_once_gnupgs_pinentry_has_gone_takes_nothing_typed_for_it_until_quiet() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let signed = gnupg.sign();
    wait_up(&mut session);
    let gnupgs = said_above(&mut session);
    let me = rustix::process::getuid().as_raw();
    let cookie = asker.directory.path().join("asked");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    for _ in 0..50 {
        session.step();
        std::thread::sleep(ms(10));
    }
    // GnuPG's agent goes as its passphrase is typed.
    let stopped = Command::new("gpgconf")
        .env("GNUPGHOME", gnupg.home.path())
        .args(["--kill", "gpg-agent"])
        .status()
        .unwrap();
    assert!(stopped.success());
    typing_across(&mut session, |session| {
        up(session) && said_above(session) != gnupgs
    });
    for code in [key::A, key::T, key::X, key::RETURN] {
        tap(&mut session, code);
    }
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_ok(), "only `atx` was typed");
    finished(&mut session, &signed);
    assert!(!signed.join().unwrap());
}

#[test]
fn gnupg_asked_once_polkits_helper_cannot_be_started_takes_nothing_typed_until_quiet() {
    let mut session = Session::new();
    let directory = tempfile::TempDir::new().unwrap();
    let helper = directory.path().join("polkit-agent-helper-1");
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/polkit-helper");
    std::fs::copy(fixture, &helper).unwrap();
    let asker = start_with(&mut session, helper.clone());
    let gnupg = Gnupg::new(&asker);
    let me = rustix::process::getuid().as_raw();
    let cookie = asker.directory.path().join("asked");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let polkits = said_above(&mut session);
    let signed = gnupg.sign();
    knocked(&mut session, &asker);
    // The helper cannot be started again to check what is typed.
    std::fs::remove_file(&helper).unwrap();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    typing_across(&mut session, |session| {
        up(session) && said_above(session) != polkits
    });
    session.eventually(|_| answer.is_finished());
    assert!(answer.join().unwrap().is_err());
    for code in [key::A, key::T, key::X, key::RETURN] {
        tap(&mut session, code);
    }
    finished(&mut session, &signed);
    assert!(signed.join().unwrap(), "only `atx` was typed");
}

#[test]
fn polkit_asking_while_a_new_passphrase_is_typed_waits_until_it_is_asked_again() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let changed = gnupg.change();
    let had = type_in(&mut session, &asker, &[], &[key::A, key::T, key::X]);
    session.eventually(|session| up(session) && said_above(session) != had);
    let me = rustix::process::getuid().as_raw();
    let cookie = asker.directory.path().join("asked-slow");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    // polkit's request in line meanwhile.
    for _ in 0..100 {
        session.step();
        std::thread::sleep(ms(10));
    }
    let new = type_in(&mut session, &asker, &had, &[key::Q, key::A, key::T]);
    // The box after it asks for it again, not polkit's.
    assert!(
        helped(&cookie).is_empty(),
        "polkit's helper started too soon"
    );
    type_in(&mut session, &asker, &new, &[key::Q, key::A, key::T]);
    finished(&mut session, &changed);
    assert!(changed.join().unwrap());
    assert!(!answer.is_finished(), "polkit's request waits");
    // The box still taking keys can be GnuPG's last one (#401).
    session.eventually(|_| !helped(&cookie).is_empty());
    released(&mut session, &cookie);
    tap(&mut session, key::ESCAPE);
    session.eventually(|_| answer.is_finished());
    let refused = answer.join().unwrap().unwrap_err();
    assert!(refused.contains("Cancelled"), "{refused}");
}

#[test]
fn the_box_for_a_new_passphrase_waits_a_second_at_most_to_be_asked_again_taking_nothing() {
    let mut session = Session::new();
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), crate::windows::RED);
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/polkit-helper");
    let door = |directory: &Path| Some(directory.join(omorfos_ask::DOOR));
    // Long beside what the test does before it looks, and well within how
    // long it waits for the box to go.
    let within = crate::common::patience(ms(3000));
    let asker = start_with_everything(&mut session, helper, door, within);
    let gnupg = Gnupg::new(&asker);
    let changed = gnupg.change();
    let had = type_in(&mut session, &asker, &[], &[key::A, key::T, key::X]);
    let (new, stopped) = new_given_unasked_again(&mut session, &gnupg, &had);
    // The box stays up and takes nothing typed.
    for _ in 0..10 {
        tap(&mut session, key::Q);
        session.step();
        std::thread::sleep(ms(10));
    }
    assert!(up(&mut session), "kept");
    // It goes unasked again once its wait is over, though nothing else
    // happens.
    session.eventually(|session| !up(session));
    drop(stopped);
    // Asked again after all, the box comes after one unanswered, and takes
    // nothing typed while the user may still be typing on (#389).
    typing_across(&mut session, |session| {
        up(session) && said_above(session) != new
    });
    for code in [key::Q, key::A, key::T, key::RETURN] {
        tap(&mut session, code);
    }
    finished(&mut session, &changed);
    assert!(changed.join().unwrap(), "only `qat` was typed again");
    session.roundtrip(&mut app);
    let told = app.take_events();
    assert!(
        !told
            .iter()
            .any(|event| matches!(event, crate::common::Event::Key { .. })),
        "typed into the window: {told:?}"
    );
}

#[test]
fn escape_on_the_box_kept_for_a_new_passphrase_gives_the_change_up_unasked_again() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let changed = gnupg.change();
    let had = type_in(&mut session, &asker, &[], &[key::A, key::T, key::X]);
    let (_, stopped) = new_given_unasked_again(&mut session, &gnupg, &had);
    tap(&mut session, key::ESCAPE);
    session.eventually(|session| !up(session));
    // Asking again, it is told the change was given up, and nothing is put
    // up.
    drop(stopped);
    let mut shown = false;
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !changed.is_finished() && std::time::Instant::now() < deadline {
        session.step();
        shown |= up(&mut session);
        std::thread::sleep(ms(5));
    }
    assert!(!shown, "asked again");
    assert!(changed.is_finished(), "GnuPG did not finish in a minute");
    changed.join().unwrap();
    assert!(gnupg.has("atx"), "the key keeps the passphrase it had");
    assert!(!gnupg.has("qat"));
}

/// Types `qat` into the box for a new passphrase, once it is up after
/// the box shown `had`, with its pinentry stopped, and Enter: the box is
/// answered, and its pinentry does not ask again until it is let go on.
/// Returns what the box says above its field, and the pinentry stopped.
fn new_given_unasked_again(
    session: &mut Session,
    gnupg: &Gnupg,
    had: &[u32],
) -> (Vec<u32>, Stopped) {
    session.eventually(|session| up(session) && said_above(session) != had);
    wait_up(session);
    let new = said_above(session);
    for code in [key::Q, key::A, key::T] {
        tap(session, code);
    }
    session.eventually(dotted);
    let stopped = Stopped::stop(pinentry_of(gnupg));
    tap(session, key::RETURN);
    // Answered once the field is typed into no longer.
    session.eventually(|session| !dotted(session));
    assert!(up(session), "kept");
    (new, stopped)
}

/// A process stopped, let go on as this is dropped, however the test
/// ends: a pinentry left stopped would keep its `gpg-agent` waiting.
struct Stopped(String);

impl Stopped {
    fn stop(pid: String) -> Self {
        signalled(&pid, "STOP");
        Self(pid)
    }
}

impl Drop for Stopped {
    fn drop(&mut self) {
        let sent = Command::new("kill").args(["-CONT", &self.0]).status();
        let sent = sent.is_ok_and(|sent| sent.success());
        assert!(sent || std::thread::panicking(), "CONT to {}", self.0);
    }
}

/// The pinentry `gnupg`'s agent started, by its process.
fn pinentry_of(gnupg: &Gnupg) -> String {
    let ours = std::fs::canonicalize(pinentry()).unwrap();
    let home = gnupg.home.path().as_os_str().as_encoded_bytes().to_owned();
    let started_here = |process: &Path| {
        let stat = std::fs::read_to_string(process.join("stat")).unwrap_or_default();
        let parent = stat
            .rsplit_once(") ")
            .and_then(|(_, after)| after.split(' ').nth(1));
        let agent = parent.map(|parent| Path::new("/proc").join(parent).join("cmdline"));
        let agent = agent.and_then(|agent| std::fs::read(agent).ok());
        agent.is_some_and(|agent| agent.split(|byte| *byte == 0).any(|arg| arg == home))
    };
    let processes = std::fs::read_dir("/proc").unwrap().filter_map(Result::ok);
    let found = processes.map(|process| process.path()).find(|process| {
        std::fs::read_link(process.join("exe")).ok().as_ref() == Some(&ours)
            && started_here(process)
    });
    assert!(found.is_some(), "the pinentry is not running");
    found
        .unwrap()
        .file_name()
        .unwrap()
        .to_string_lossy()
        .into_owned()
}

/// Sends process `pid` the signal `signal`, by its name.
fn signalled(pid: &str, signal: &str) {
    let sent = Command::new("kill")
        .args([&format!("-{signal}"), pid])
        .status()
        .unwrap();
    assert!(sent.success(), "{signal} to {pid}");
}

/// The pinentries the asker has let in at its door and not yet answered,
/// each by the number the kernel knows its connection by. A connection
/// there that the asker has accepted is listed as connected, the sixth of
/// what the kernel lists of it, until the asker closes it, which it does as
/// it gives the pinentry what was typed.
fn let_in(asker: &Asker) -> Vec<String> {
    let door = asker.directory.path().join(omorfos_ask::DOOR);
    let door = door.to_string_lossy().into_owned();
    let sockets = std::fs::read_to_string("/proc/net/unix").unwrap();
    let connected = sockets.lines().filter_map(|socket| {
        let fields: Vec<&str> = socket.split_whitespace().collect();
        let there = fields.last() == Some(&door.as_str()) && fields.get(5) == Some(&"03");
        there.then(|| fields[6].to_owned())
    });
    connected.collect()
}

/// Keeps the session going until `done`, giving up after a minute, as
/// `failure` says: how long GnuPG takes is its own affair, the more so
/// with other tests at work.
fn until(session: &mut Session, done: impl FnMut() -> bool, failure: &str) {
    assert!(waited(session, done), "{failure}");
}

/// Keeps the session going until `done`, for a minute at most; and says
/// whether it was done.
fn waited(session: &mut Session, mut done: impl FnMut() -> bool) -> bool {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    while !done() && std::time::Instant::now() < deadline {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    done()
}

/// Keeps the session going until GnuPG's pinentry has knocked at the
/// asker's door and been let in, which is when it is in line to be asked:
/// the asker takes it in before it hears anything polkit says next.
fn knocked(session: &mut Session, asker: &Asker) {
    let knocked = || !let_in(asker).is_empty();
    until(
        session,
        knocked,
        "GnuPG's pinentry did not knock in a minute",
    );
}

/// Keeps the session going until `gnupg`, a program of GnuPG's running on
/// a thread of its own, is done: GnuPG takes its time over a key, the more
/// so with other tests at work, so it is given up on only after a minute.
fn finished<T>(session: &mut Session, gnupg: &JoinHandle<T>) {
    until(
        session,
        || gnupg.is_finished(),
        "GnuPG did not finish in a minute",
    );
}

/// Whether anything has been typed in the field, by the dots it shows.
fn dotted(session: &mut Session) -> bool {
    // In the box being typed into, GnuPG's or polkit's; and in none, none.
    let Some(laid) = typed_into(session) else {
        return false;
    };
    let picture = session.draw();
    let (left, top, _, down) = on_screen(laid, laid.field);
    let left = left + 8;
    let middle = top + down.cast_signed() / 2;
    let focused = States::NONE.with(omorfos_config::State::Focused);
    let colour = Theme::default()
        .style(Part::PasswordInput, focused)
        .background;
    let field = u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue]);
    // Past where the line that marks where the next will go stands in an
    // empty field.
    (left + 3..left + 40).any(|x| picture.at(x, middle) != field)
}

/// Types `word` in the sealed prompt for the pinentry that has knocked,
/// once it shows something else above its field than `before` did, and
/// goes on; then waits for the asker to have given it what was typed, so
/// that what is typed next is for the next. Returns what the prompt
/// showed above its field, for the next to be told from it.
///
/// What is on the screen does not say when the asker has given it: once
/// what was typed is taken, the prompt shows an empty field until it is
/// taken down, and what is typed meanwhile is for nobody.
fn type_in(session: &mut Session, asker: &Asker, before: &[u32], word: &[Keycode]) -> Vec<u32> {
    let mut asking = Vec::new();
    let knocked = || {
        asking = let_in(asker);
        !asking.is_empty()
    };
    until(
        session,
        knocked,
        "GnuPG's pinentry did not knock in a minute",
    );
    // The box answered before may still be up, taking nothing more; nor
    // does the next take anything before the compositor has its picture
    // (#348).
    session.eventually(|session| up(session) && said_above(session) != before);
    wait_up(session);
    let shown = said_above(session);
    for code in word {
        tap(session, *code);
    }
    session.eventually(dotted);
    tap(session, key::RETURN);
    let answered = || let_in(asker).iter().all(|now| !asking.contains(now));
    // What the screen and the door say then tells which side it was that
    // did not get on: the keys, the asker or the pinentry.
    assert!(
        waited(session, answered),
        "the asker did not answer GnuPG in a minute: of {asking:?} let in, {:?} were still \
         connected; the asker had {}; the prompt was {}, with {}",
        let_in(asker),
        if asker.running.is_finished() {
            "ended"
        } else {
            "not ended"
        },
        if up(session) { "up" } else { "down" },
        if dotted(session) {
            "something typed"
        } else {
            "nothing typed"
        },
    );
    shown
}

#[test]
fn a_new_passphrase_is_asked_for_twice_in_the_sealed_prompt() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let mut changing = gnupg.gpg(&["--pinentry-mode", "ask", "--passwd", "alice@example.org"]);
    let changed =
        std::thread::spawn(move || changing.output().is_ok_and(|done| done.status.success()));

    // The one it has, then the new one, and the new one again.
    let had = type_in(&mut session, &asker, &[], &[key::A, key::T, key::X]);
    let new = type_in(&mut session, &asker, &had, &[key::Q, key::A, key::T]);
    type_in(&mut session, &asker, &new, &[key::Q, key::A, key::T]);
    finished(&mut session, &changed);
    assert!(changed.join().unwrap());
    let signed = gnupg
        .gpg(&[
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            "qat",
            "--sign",
        ])
        .arg(gnupg.home.path().join("gpg-agent.conf"))
        .output()
        .unwrap();
    assert!(signed.status.success(), "the key has the new one");
}

#[test]
fn a_passphrase_a_program_asks_gpg_agent_for_itself_names_no_key() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let mut asking = Command::new("gpg-connect-agent");
    asking
        .env("GNUPGHOME", gnupg.home.path())
        .env("XDG_RUNTIME_DIR", asker.directory.path())
        .args([
            "GET_PASSPHRASE --data mine X X Type+your+login+password",
            "/bye",
        ]);
    let given = std::thread::spawn(move || asking.output().unwrap().stdout);

    type_in(&mut session, &asker, &[], &[key::Q, key::A, key::T]);
    finished(&mut session, &given);
    let given = String::from_utf8(given.join().unwrap()).unwrap();
    assert!(given.contains("D qat"), "{given}");
}

#[test]
fn a_gnupg_passphrase_whose_agent_goes_while_it_waits_is_never_asked() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let me = rustix::process::getuid().as_raw();
    let cookie = asker.directory.path().join("asked");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let signed = gnupg.sign();
    knocked(&mut session, &asker);

    // The agent goes while its pinentry waits behind polkit's question.
    let stopped = Command::new("gpgconf")
        .env("GNUPGHOME", gnupg.home.path())
        .args(["--kill", "gpg-agent"])
        .status()
        .unwrap();
    assert!(stopped.success());
    finished(&mut session, &signed);
    assert!(!signed.join().unwrap());
    for _ in 0..50 {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let reply = asker.polkit.connection.call_method(
        Some(asker.agent.as_str()),
        PATH,
        Some(AGENT),
        "CancelAuthentication",
        &(cookie.display().to_string(),),
    );
    reply.unwrap();
    session.eventually(|_| answer.is_finished());
    session.eventually(|session| !up(session));
    for _ in 0..50 {
        session.step();
    }
    assert!(!up(&mut session), "and GnuPG's is not asked after it");
}

#[test]
fn polkit_waits_its_turn_behind_gnupg() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let signed = gnupg.sign();
    wait_up(&mut session);

    // Asked meanwhile, polkit waits for GnuPG's to be answered.
    let me = rustix::process::getuid().as_raw();
    let cookie = asker.directory.path().join("asked-slow");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    for _ in 0..50 {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(helped(&cookie).is_empty(), "its helper is not started yet");
    type_in(&mut session, &asker, &[], &[key::A, key::T, key::X]);
    finished(&mut session, &signed);
    assert!(signed.join().unwrap());
    session.eventually(|_| !helped(&cookie).is_empty());
    // GnuPG's box, taking keys, may still be what is seen.
    released(&mut session, &cookie);
    tap(&mut session, key::ESCAPE);
    session.eventually(|_| answer.is_finished());
}

/// Whether the empty field has a line where the next character goes: ink
/// of the field's colour across its middle near its start, which is
/// nothing else's while nothing is typed, the eye being at its end.
fn cursor(session: &mut Session) -> bool {
    let (left, top, _, down) = on_screen(at(), at().field);
    let colour = Theme::default()
        .style(
            Part::PasswordInput,
            States::NONE.with(omorfos_config::State::Focused),
        )
        .color;
    let ink = u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue]);
    let picture = session.draw();
    let middle = top + down.cast_signed() / 2;
    (left..left + 40).any(|x| picture.at(x, middle) == ink)
}

#[test]
fn the_cursor_blinks_from_the_last_key_unless_nothing_is_to_move() {
    // The tests' sessions keep still unless a part says otherwise, as the
    // box does here. Its clock is the wall's, and it draws in a process of
    // its own, which a loaded machine may keep waiting: a cursor that
    // blinks is watched until it has been seen both ways, for as long as
    // it blinks at most, and one that does not for long enough to have
    // blinked both ways and more.
    let moving = ("theme.css", "dialog.password { transition: 120ms; }\n");
    for (files, blinks) in [(&[moving][..], true), (&[], false)] {
        let mut session = Session::with_config(files);
        let asker = start(&mut session);
        let cookie = asker.directory.path().join("asked");
        let me = rustix::process::getuid().as_raw();
        let _answer = begin(
            &asker.polkit.connection,
            &asker.agent,
            &cookie,
            (&[me], &[]),
        );
        wait_up(&mut session);
        tap(&mut session, key::SHIFT);
        let (mut on, mut off) = (false, false);
        let long = if blinks { 9000 } else { 1500 };
        let watched = std::time::Instant::now() + std::time::Duration::from_millis(long);
        while std::time::Instant::now() < watched && !(on && off) {
            session.step();
            let shown = cursor(&mut session);
            (on, off) = (on || shown, off || !shown);
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!((on, off), (true, blinks), "{files:?}");
    }
}

#[test]
fn a_press_on_authenticate_let_go_off_it_does_nothing() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    // Long enough after it is up that Authenticate may answer.
    std::thread::sleep(std::time::Duration::from_millis(600));
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    session.eventually(typing);
    // Down on Authenticate, let go on the field: nothing.
    let (x, y) = on_prompt(at().go);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    let button = |pressed| Input::Button {
        button: 0x110,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    let (x, y) = on_prompt(at().field);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.compositor_mut().input(button(false), 0);
    for _ in 0..30 {
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    assert!(!answer.is_finished(), "let go off it");
    // Pressed and let go on it, it goes on.
    click(&mut session, on_prompt(at().go));
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(helped(&cookie).ends_with("typed atx\n"));
}

#[test]
fn a_box_that_cannot_be_drawn_ends_the_agent_and_says_why() {
    let name = "ask::a_box_that_cannot_be_drawn_ends_the_agent_and_says_why";
    if !crate::common::starved(name) {
        return;
    }
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let _answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    // Every descriptor taken, as a program can make the process that asks
    // run out of them, and a key typed: the box drawn with it cannot have
    // its picture's memory made, and that is said, as otherwise it would
    // not be drawn until something else changed.
    let taken = crate::common::take_descriptors(0);
    tap(&mut session, key::A);
    session.eventually(|_| asker.running.is_finished());
    drop(taken);
    let failure = asker.running.join().unwrap();
    assert!(failure.contains("os error 24"), "{failure}");
}

/// The prompt's box as it is drawn.
fn boxed(session: &mut Session) -> Vec<u32> {
    box_down_to(session, at().size.1.cast_signed())
}

/// The box above its field, which says what is asked, and for what:
/// nothing typed, taken or blinking in the field changes it while one
/// box is shown.
fn said_above(session: &mut Session) -> Vec<u32> {
    let (_, top, ..) = on_screen(at(), (0, 0, 0, 0));
    let (_, field, ..) = on_screen(at(), at().field);
    box_down_to(session, field - top)
}

/// The prompt's box as it is drawn, from its top down to `down` units
/// below it.
fn box_down_to(session: &mut Session, down: i32) -> Vec<u32> {
    let (wide, _) = at().size;
    let (left, top, ..) = on_screen(at(), (0, 0, 0, 0));
    let picture = session.draw();
    let rows = (top..top + down).step_by(2);
    let places = rows.flat_map(|y| {
        let across = (left..left + wide.cast_signed()).step_by(2);
        across.map(move |x| (x, y))
    });
    places.map(|(x, y)| picture.at(x, y)).collect()
}

/// What a box asks, saying `message`.
fn asking(message: &str) -> Asking {
    Asking {
        heading: "Authenticate".to_owned(),
        go: "Authenticate".to_owned(),
        message: message.to_owned(),
        command: None,
        user: "alice".to_owned(),
        account: Account::Own,
        question: "Password: ".to_owned(),
        open: false,
        said: String::new(),
        error: false,
        checking: false,
        labels: Box::new(omorfos_ask::Labels {
            password: "Password".to_owned(),
            show: "Show".to_owned(),
            hide: "Hide".to_owned(),
            cancel: "Cancel".to_owned(),
            caps_lock: "Caps Lock is on".to_owned(),
            note: "Everything else is dimmed; Super does nothing.".to_owned(),
            esc_hint: (String::new(), " cancels".to_owned()),
            esc_hint_words: "Escape cancels".to_owned(),
            switch_user: "Switch user".to_owned(),
        }),
    }
}

/// What the box's own thread is told to do.
enum Told {
    /// Ask this.
    Ask(String),
    /// Take the box down, as an answered or withdrawn request is, and ask
    /// this at once, as the agent asks what waits.
    Next(String),
    /// Take the box down.
    Dismiss,
    /// End.
    End,
}

/// Runs a box that asks, as the agent does, on a thread of its own over
/// `stream`, doing what it is told and saying what it is answered.
fn desk_on_its_own(
    stream: UnixStream,
    config: PathBuf,
) -> (
    std::sync::mpsc::Sender<Told>,
    std::sync::mpsc::Receiver<omorfos_ask::Answer>,
) {
    let (tell, told) = std::sync::mpsc::channel();
    let (answer, answered) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let store = omorfos_config::Store::open(config).starting_from(None);
        let mut desk = omorfos_ask::Desk::new(stream, store).unwrap();
        loop {
            match told.try_recv() {
                Ok(Told::Ask(message)) => {
                    desk.ask(asking(&message), true);
                }
                Ok(Told::Next(message)) => {
                    desk.dismiss(omorfos_ask::Went::Answered);
                    desk.ask(asking(&message), true);
                }
                Ok(Told::Dismiss) => desk.dismiss(omorfos_ask::Went::Unanswered),
                Ok(Told::End) | Err(std::sync::mpsc::TryRecvError::Disconnected) => break,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
            let Ok(turn) = desk.turn(std::time::Instant::now()) else {
                break;
            };
            if let Some(given) = turn {
                answer.send(given).unwrap();
            }
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
    });
    (tell, answered)
}

/// Takes the compositor's turns, its clock standing still, until
/// `condition` holds: what the box does in the meantime is done in no time
/// by the compositor's clock.
fn without_time(session: &mut Session, mut condition: impl FnMut(&mut Session) -> bool) {
    for _ in 0..2000 {
        if condition(session) {
            return;
        }
        session.step();
        std::thread::sleep(std::time::Duration::from_millis(2));
    }
    unreachable!("the expected state was never reached");
}

#[test]
fn the_next_secret_is_asked_in_a_box_of_its_own() {
    let mut session = Session::new();
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), crate::windows::RED);
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, Roles::ASK)
        .unwrap();
    let (tell, answered) = desk_on_its_own(theirs, session.config.path().to_owned());
    tell.send(Told::Ask(
        "Authentication is needed to install software".to_owned(),
    ))
    .unwrap();
    without_time(&mut session, up);
    let first = boxed(&mut session);
    // The first is given up on with Escape, the user's own answer to it,
    // and the next is asked at once.
    tap(&mut session, key::ESCAPE);
    let mut answer = None;
    without_time(&mut session, |_| {
        answer = answered.try_recv().ok();
        answer.is_some()
    });
    assert_eq!(answer, Some(omorfos_ask::Answer::Cancel));
    tell.send(Told::Next(
        "Authentication is needed to change the time".to_owned(),
    ))
    .unwrap();
    without_time(&mut session, |session| {
        up(session) && boxed(session) != first
    });
    // What asked gives up on the next straight after, unanswered: the
    // answer to the first is not its answer.
    tell.send(Told::Dismiss).unwrap();
    without_time(&mut session, |session| !up(session));
    tap(&mut session, key::A);
    session.step();
    session.roundtrip(&mut app);
    let told = app.take_events();
    tell.send(Told::End).unwrap();
    assert!(
        !told
            .iter()
            .any(|event| matches!(event, crate::common::Event::Key { .. })),
        "typed into the window: {told:?}"
    );
}

/// What a box driven turn by turn is told to do.
enum Step {
    /// Ask this, afresh or not.
    Ask(Box<Asking>, bool),
    /// Take the box down, as it went.
    Dismiss(omorfos_ask::Went),
    /// Take one turn, the time being so much after the box was made.
    Turn(std::time::Duration),
}

/// What a box driven turn by turn says it did: what was answered in its
/// turn, if anything, or why it cannot go on.
type Stepped = Result<Option<omorfos_ask::Answer>, String>;

/// A box that asks, on a thread of its own, that does nothing but what the
/// test tells it, one thing at a time, and says when it has done it. The
/// compositor is stepped only by the test, between them: what reaches the
/// box in which of its turns is the test's to say, and no race of the
/// machine's. So is the time each turn is taken at, which goes on only as
/// the test says, however long the machine takes over it.
struct Lockstep {
    tell: Option<std::sync::mpsc::Sender<Step>>,
    done: std::sync::mpsc::Receiver<Stepped>,
    worker: Option<JoinHandle<()>>,
    /// How long after the box was made its turns are taken.
    at: std::cell::Cell<std::time::Duration>,
}

impl Lockstep {
    /// A box over `stream`, once it has been told what the compositor
    /// offers.
    fn start(session: &mut Session, stream: UnixStream) -> Self {
        let config = session.config.path().to_owned();
        let (tell, told) = std::sync::mpsc::channel::<Step>();
        let (said, done) = std::sync::mpsc::channel();
        let worker = std::thread::spawn(move || {
            let store = omorfos_config::Store::open(config).starting_from(None);
            let mut desk = omorfos_ask::Desk::new(stream, store).unwrap();
            let made = std::time::Instant::now();
            // Made, which the test waits for; and then each step done.
            if said.send(Ok(None)).is_err() {
                return;
            }
            for step in &told {
                let stepped = match step {
                    Step::Ask(asking, afresh) => desk
                        .ask(*asking, afresh)
                        .then_some(None)
                        .ok_or_else(|| "it cannot be asked".to_owned()),
                    Step::Dismiss(went) => {
                        desk.dismiss(went);
                        Ok(None)
                    }
                    Step::Turn(at) => desk.turn(made + at).map_err(|failure| failure.to_string()),
                };
                if said.send(stepped).is_err() {
                    return;
                }
            }
        });
        // Made once the compositor has answered what it asks as it starts.
        without_time(session, |_| match done.try_recv() {
            Ok(_) => true,
            Err(std::sync::mpsc::TryRecvError::Empty) => false,
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                unreachable!("lockstep worker exited before starting");
            }
        });
        Self {
            tell: Some(tell),
            done,
            worker: Some(worker),
            at: std::cell::Cell::default(),
        }
    }

    /// Has the box's turns from now on taken `at` after it was made: time
    /// goes on, and never back.
    #[track_caller]
    fn at(&self, at: std::time::Duration) {
        assert!(at >= self.at.get(), "time went back");
        self.at.set(at);
    }

    /// Has the box do `step`, and says what came of it.
    fn told(&self, step: Step) -> Stepped {
        self.tell.as_ref().unwrap().send(step).unwrap();
        self.done
            .recv_timeout(std::time::Duration::from_secs(30))
            .unwrap()
    }

    #[track_caller]
    fn ask(&self, asking: Asking, afresh: bool) {
        assert_eq!(self.told(Step::Ask(Box::new(asking), afresh)), Ok(None));
    }

    /// Takes the box down, as it `went`. A box taken down unanswered has
    /// the next wait for the keyboard to be quiet, which the tests of
    /// what else keeps a key from the next box leave out, taking each
    /// down as answered.
    #[track_caller]
    fn dismiss(&self, went: omorfos_ask::Went) {
        assert_eq!(self.told(Step::Dismiss(went)), Ok(None));
    }

    /// One turn of the box: what it takes in of what the compositor sent,
    /// and what it sends back.
    #[track_caller]
    fn turn(&self) -> Option<omorfos_ask::Answer> {
        self.told(Step::Turn(self.at.get())).unwrap()
    }
}

impl Drop for Lockstep {
    fn drop(&mut self) {
        drop(self.tell.take());
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

/// A box that asks, driven turn by turn, for a session.
fn lockstep(session: &mut Session) -> Lockstep {
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, Roles::ASK)
        .unwrap();
    Lockstep::start(session, theirs)
}

/// Takes turns of the box and of the compositor, one after the other,
/// until `shown` holds of the screen, then one more of the box's, so that
/// it has taken in all the compositor said meanwhile. Nothing is answered
/// meanwhile.
#[track_caller]
fn shown_by(session: &mut Session, desk: &Lockstep, mut shown: impl FnMut(&mut Session) -> bool) {
    for _ in 0..200 {
        assert_eq!(desk.turn(), None);
        session.step();
        if shown(session) {
            assert_eq!(desk.turn(), None);
            return;
        }
    }
    unreachable!("the box was never shown");
}

/// Waits for the box to be up and typed into.
#[track_caller]
fn lockstep_up(session: &mut Session, desk: &Lockstep) {
    shown_by(session, desk, |session| up(session) && typing(session));
}

/// Gives the compositor keys going down and up, which it sends in its next
/// step, all together, to whatever has the keyboard.
fn taps(session: &mut Session, codes: &[Keycode]) {
    for code in codes {
        tap(session, *code);
    }
    session.step();
}

#[test]
fn keys_typed_after_an_answer_are_not_kept_for_what_is_asked_next() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(asking("Authentication is needed to install software"), true);
    lockstep_up(&mut session, &desk);
    // Enter and the keys after it come to the box in one turn, as a quick
    // typist's or a password manager's do.
    taps(&mut session, &[key::RETURN, key::A, key::T]);
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Typed(String::new())));
    // As polkit's agent does: what was typed is checked, and PAM asks
    // something more, in the same box, keeping what is typed as each
    // question after the first does.
    let checking = Asking {
        checking: true,
        ..asking("Authentication is needed to install software")
    };
    desk.ask(checking, false);
    assert_eq!(desk.turn(), None);
    desk.ask(
        Asking {
            question: "Verification code: ".to_owned(),
            ..asking("Authentication is needed to install software")
        },
        false,
    );
    assert_eq!(desk.turn(), None);
    session.step();
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed(String::new())),
        "the keys typed after Enter were taken for the next question"
    );
}

#[test]
fn keys_sent_to_a_box_gone_or_to_the_next_before_it_is_shown_are_not_typed_into_it() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(asking("Enter the passphrase you want for the key"), true);
    lockstep_up(&mut session, &desk);
    let first = boxed(&mut session);
    taps(&mut session, &[key::RETURN]);
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Typed(String::new())));
    // The next passphrase, typed straight after: to the box answered,
    // which the compositor has not yet been told has gone.
    taps(&mut session, &[key::A]);
    // As GnuPG asks a new passphrase again, keeping what is typed.
    desk.dismiss(omorfos_ask::Went::Answered);
    desk.ask(asking("Enter the same passphrase again"), false);
    assert_eq!(desk.turn(), None);
    session.step();
    // To the next box, which the compositor gives the keyboard as soon as
    // it is there, before it is drawn.
    taps(&mut session, &[key::T]);
    shown_by(&mut session, &desk, |session| {
        up(session) && boxed(session) != first
    });
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed(String::new())),
        "keys typed before the box was shown were typed into it"
    );
}

/// What a box asks, saying `message`, of one of several who may answer.
fn among_others(message: &str) -> Asking {
    Asking {
        account: Account::OwnAmongOthers,
        ..asking(message)
    }
}

#[test]
fn a_click_sent_to_a_box_gone_presses_nothing_on_the_next() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(
        among_others("Authentication is needed to install software"),
        true,
    );
    lockstep_up(&mut session, &desk);
    taps(&mut session, &[key::ESCAPE]);
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Cancel));
    // A click where the box had Switch user, sent to the box given up on.
    click(
        &mut session,
        on_box(
            &among_others("Authentication is needed to install software"),
            switch,
        ),
    );
    session.step();
    desk.dismiss(omorfos_ask::Went::Answered);
    desk.ask(
        among_others("Authentication is needed to change the time"),
        true,
    );
    assert_eq!(desk.turn(), None, "the click pressed the next box's button");
}

#[test]
fn a_button_let_go_once_its_box_has_gone_presses_nothing_on_the_next() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(
        among_others("Authentication is needed to install software"),
        true,
    );
    lockstep_up(&mut session, &desk);
    let first = boxed(&mut session);
    // The pointer's button goes down on Switch user...
    let (x, y) = on_box(
        &among_others("Authentication is needed to install software"),
        switch,
    );
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.compositor_mut().input(left_button(true), 0);
    session.step();
    assert_eq!(desk.turn(), None);
    // ... the box goes, and the next is asked, its box where the last
    // was ...
    desk.dismiss(omorfos_ask::Went::Answered);
    desk.ask(
        among_others("Authentication is needed to change the time"),
        true,
    );
    shown_by(&mut session, &desk, |session| {
        up(session) && boxed(session) != first
    });
    // ... and it is let go there.
    session.compositor_mut().input(left_button(false), 0);
    session.step();
    assert_eq!(desk.turn(), None, "the next box's button was pressed");
}

/// The middle of `part` of the box that asks what `asking` says, on the
/// tests' screen.
fn on_box(asking: &Asking, part: impl Fn(&Layout) -> Area) -> (f64, f64) {
    let laid = laid(&Theme::default(), asking, None);
    middle(on_screen(&laid, part(&laid)))
}

/// Where the button that switches to the next administrator is, in a box
/// that has one.
fn switch(laid: &Layout) -> Area {
    laid.switch
        .unwrap_or_else(|| unreachable!("a box with nobody else to switch to"))
}

/// The eye at the end of the field of the box that asks what `asking`
/// says, as it is drawn.
fn eye(session: &mut Session, asking: &Asking) -> Vec<u32> {
    let laid = laid(&Theme::default(), asking, None);
    let (left, top, wide, tall) = on_screen(&laid, laid.eye);
    let picture = session.draw();
    let rows = top..top + tall.cast_signed();
    let places = rows.flat_map(|y| (left..left + wide.cast_signed()).map(move |x| (x, y)));
    places.map(|(x, y)| picture.at(x, y)).collect()
}

#[test]
fn what_is_typed_is_hidden_again_for_the_next_try_or_person_asked() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(among_others(message), true);
    lockstep_up(&mut session, &desk);
    let hidden = eye(&mut session, &among_others(message));
    click(
        &mut session,
        on_box(&among_others(message), |laid| laid.eye),
    );
    shown_by(&mut session, &desk, |session| {
        eye(session, &among_others(message)) != hidden
    });
    // Another administrator picked, as polkit's agent asks for them:
    // afresh. So it is after a wrong password.
    click(&mut session, on_box(&among_others(message), switch));
    session.step();
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Switch));
    desk.ask(among_others(message), true);
    assert_eq!(desk.turn(), None);
    session.step();
    assert!(
        eye(&mut session, &among_others(message)) == hidden,
        "what is typed is still shown"
    );
}

/// What PAM asks next, in the same box, after the password.
fn more(message: &str) -> Asking {
    Asking {
        question: "Verification code: ".to_owned(),
        ..asking(message)
    }
}

#[test]
fn a_key_sent_before_the_compositor_has_the_box_drawn_is_not_typed_into_it() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(asking("Authentication is needed to install software"), true);
    lockstep_up(&mut session, &desk);
    // The box is taken down and the next made in its place, which the
    // compositor says how big it is to be and gives the keyboard.
    desk.dismiss(omorfos_ask::Went::Answered);
    desk.ask(asking("Authentication is needed to change the time"), true);
    assert_eq!(desk.turn(), None);
    session.step();
    // The box puts its first picture on it, which has not yet reached the
    // compositor when keys do: typed into what was on the screen, Escape
    // among them, which gives up on what the screen shows and not on this.
    assert_eq!(desk.turn(), None);
    taps(&mut session, &[key::A, key::ESCAPE]);
    lockstep_up(&mut session, &desk);
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed(String::new())),
        "a key sent before the compositor had the box's picture was typed into it"
    );
}

#[test]
fn a_key_sent_before_the_compositor_has_the_next_question_drawn_is_not_typed_into_it() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // PAM asks something more in the same box, keeping what is typed; the
    // box draws it, and a key reaches the box before the compositor has
    // what it drew.
    desk.ask(more(message), false);
    assert_eq!(desk.turn(), None);
    taps(&mut session, &[key::A]);
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed(String::new())),
        "a key typed while the question before was shown went into the next"
    );
}

#[test]
fn a_click_sent_before_the_compositor_has_the_next_question_drawn_presses_nothing() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    let hidden = eye(&mut session, &asking(message));
    // PAM asks something more in the same box; the box draws it, and a
    // click on the eye reaches the box before the compositor has what it
    // drew, the pointer then going off the box.
    desk.ask(more(message), false);
    assert_eq!(desk.turn(), None);
    click(&mut session, on_box(&asking(message), |laid| laid.eye));
    session
        .compositor_mut()
        .input(Input::Motion { x: 0.0, y: 0.0 }, 0);
    session.step();
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    session.step();
    assert!(
        eye(&mut session, &asking(message)) == hidden,
        "a click sent while the question before was shown opened the eye on the next"
    );
}

#[test]
fn escape_gives_up_while_the_compositor_has_not_yet_the_next_question_in_the_same_box() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // Escape, pressed while the screen shows the question before, of the
    // same request, gives that request up, as it would have then.
    desk.ask(more(message), false);
    assert_eq!(desk.turn(), None);
    taps(&mut session, &[key::ESCAPE]);
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Cancel));
}

#[test]
fn escape_on_a_box_reopened_after_its_screen_goes_before_it_is_drawn_cancels_nothing() {
    let mut session = Session::new();
    let _other = session.add_output((WIDTH, HEIGHT));
    session.step();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // Enter and the screen going arrive in one turn: the box is answered
    // with what was typed while its surface is closed.
    let first = session.output();
    tap(&mut session, key::RETURN);
    session.compositor_mut().remove_output(&first);
    session.step();
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Typed(String::new())));
    // As polkit's agent does while checking: a new box is put on the
    // surviving screen, which gets the keyboard before it has a picture.
    let checking = Asking {
        checking: true,
        ..asking(message)
    };
    desk.ask(checking, false);
    assert_eq!(desk.turn(), None);
    session.step();
    // Escape sent before the new box has a picture cancels nothing.
    taps(&mut session, &[key::ESCAPE]);
    assert_eq!(
        desk.turn(),
        None,
        "Escape cancelled a box put on another screen before it was drawn"
    );
}

#[test]
fn the_question_before_having_been_drawn_does_not_let_keys_into_the_next() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // A question is drawn, and the compositor says it has it, as PAM asks
    // the next, before the box has heard so.
    desk.ask(more(message), false);
    assert_eq!(desk.turn(), None);
    session.step();
    desk.ask(asking(message), false);
    taps(&mut session, &[key::A]);
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed(String::new())),
        "a key typed while the question before was shown went into the next"
    );
}

/// The pointer's left button going down or up.
fn left_button(pressed: bool) -> Input {
    Input::Button {
        button: 0x110,
        pressed,
    }
}

/// So many milliseconds.
fn ms(millis: u64) -> std::time::Duration {
    std::time::Duration::from_millis(millis)
}

#[test]
fn a_press_on_the_eye_let_go_once_the_next_question_is_shown_shows_nothing() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // The pointer off the box, which draws it over nothing of it.
    session
        .compositor_mut()
        .input(Input::Motion { x: 0.0, y: 0.0 }, 0);
    taps(&mut session, &[key::A, key::T]);
    assert_eq!(desk.turn(), None);
    session.step();
    let hidden = eye(&mut session, &asking(message));
    // The pointer's button goes down on the eye...
    let (x, y) = on_box(&asking(message), |laid| laid.eye);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.compositor_mut().input(left_button(true), 0);
    session.step();
    desk.at(ms(1000));
    assert_eq!(desk.turn(), None);
    // ... PAM asks something more in the same box, keeping what is typed,
    // and the box shows it ...
    desk.ask(more(message), false);
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    // ... and the button is let go on the eye there.
    session.compositor_mut().input(left_button(false), 0);
    session
        .compositor_mut()
        .input(Input::Motion { x: 0.0, y: 0.0 }, 0);
    session.step();
    desk.at(ms(2000));
    assert_eq!(desk.turn(), None);
    session.step();
    assert!(
        eye(&mut session, &asking(message)) == hidden,
        "a press that went down on the question before opened the eye on the next"
    );
}

#[test]
fn a_press_on_authenticate_let_go_once_the_next_question_is_shown_gives_nothing() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    taps(&mut session, &[key::A]);
    assert_eq!(desk.turn(), None);
    // The pointer's button goes down on Authenticate, long after the box
    // was put up...
    let (x, y) = on_box(&asking(message), |laid| laid.go);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.compositor_mut().input(left_button(true), 0);
    session.step();
    desk.at(ms(2000));
    assert_eq!(desk.turn(), None);
    // ... PAM asks something more in the same box, keeping what is typed,
    // and the box shows it ...
    desk.ask(more(message), false);
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    // ... and the button is let go on Authenticate there, past any wait.
    session.compositor_mut().input(left_button(false), 0);
    session.step();
    desk.at(ms(4000));
    assert_eq!(
        desk.turn(),
        None,
        "a press that went down on the question before answered the next"
    );
    // Pressed on it and let go again, it answers.
    session.compositor_mut().input(left_button(true), 0);
    session.step();
    desk.at(ms(5000));
    assert_eq!(desk.turn(), None);
    session.compositor_mut().input(left_button(false), 0);
    session.step();
    desk.at(ms(5100));
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_key_held_as_the_next_question_is_asked_is_not_done_again_into_it() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // A key goes down, and is held...
    key_down(&mut session, key::A, true);
    session.step();
    desk.at(ms(1000));
    assert_eq!(desk.turn(), None);
    // ... as PAM asks something more in the same box, keeping what is
    // typed; the box takes its turn long after the key would be done
    // again.
    desk.ask(more(message), false);
    desk.at(ms(3000));
    assert_eq!(desk.turn(), None);
    key_down(&mut session, key::A, false);
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned())),
        "the key held as the next question was asked was done again into it"
    );
}

#[test]
fn page_down_stops_a_key_held_down_being_done_again() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // A letter goes down, and is held ...
    key_down(&mut session, key::Q, true);
    session.step();
    desk.at(ms(1000));
    assert_eq!(desk.turn(), None);
    // ... and Page Down is pressed while it is, and seconds go by.
    taps(&mut session, &[key::PAGE_DOWN]);
    desk.at(ms(1100));
    assert_eq!(desk.turn(), None);
    desk.at(ms(5000));
    assert_eq!(desk.turn(), None);
    key_down(&mut session, key::Q, false);
    taps(&mut session, &[key::RETURN]);
    desk.at(ms(5100));
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("q".to_owned())),
        "the letter held was done again after Page Down"
    );
}

#[test]
fn a_key_held_as_the_box_is_answered_by_a_click_is_not_done_again_into_what_comes_next() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    // A key goes down, and is held...
    key_down(&mut session, key::A, true);
    session.step();
    desk.at(ms(1000));
    assert_eq!(desk.turn(), None);
    // ... as Authenticate is clicked, which the box takes in in the turn
    // the key is due to be done again.
    click(&mut session, on_box(&asking(message), |laid| laid.go));
    session.step();
    desk.at(ms(2000));
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
    // PAM asks something more in the same box, keeping what is typed.
    desk.ask(more(message), false);
    key_down(&mut session, key::A, false);
    shown_by(&mut session, &desk, |session| {
        up(session) && typing(session)
    });
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed(String::new())),
        "the key held as the box was answered was done again into the next question"
    );
}

#[test]
fn a_click_on_the_eye_after_the_box_is_answered_shows_nothing_of_what_comes_next() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    let message = "Authentication is needed to install software";
    desk.ask(asking(message), true);
    lockstep_up(&mut session, &desk);
    let hidden = eye(&mut session, &asking(message));
    // Enter, and a click on the eye straight after, taken in together.
    tap(&mut session, key::RETURN);
    click(&mut session, on_box(&asking(message), |laid| laid.eye));
    session
        .compositor_mut()
        .input(Input::Motion { x: 0.0, y: 0.0 }, 0);
    session.step();
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Typed(String::new())));
    desk.ask(more(message), false);
    assert_eq!(desk.turn(), None);
    session.step();
    assert!(
        eye(&mut session, &asking(message)) == hidden,
        "the eye was opened on what was asked next"
    );
}

#[test]
fn authenticate_waits_its_moment_again_in_each_box_put_up() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(asking("Authentication is needed to install software"), true);
    lockstep_up(&mut session, &desk);
    let first = boxed(&mut session);
    // Long after the first box was put up, it is taken down and the next
    // put up where it was, without anything being asked afresh.
    desk.dismiss(omorfos_ask::Went::Answered);
    desk.at(ms(1000));
    desk.ask(asking("Authentication is needed to change the time"), false);
    shown_by(&mut session, &desk, |session| {
        up(session) && boxed(session) != first
    });
    click(
        &mut session,
        on_box(
            &asking("Authentication is needed to change the time"),
            |laid| laid.go,
        ),
    );
    session.step();
    assert_eq!(
        desk.turn(),
        None,
        "Authenticate took a click as soon as the next box was up"
    );
}

#[test]
fn the_first_line_on_the_clipboard_is_pasted_into_the_prompt_and_nothing_copied_out() {
    let mut session = Session::new();
    let mut editor = session.connect();
    session.open(&mut editor, "editor", (200, 100), crate::windows::RED);
    editor.copy("atx\nand a second line, which is left out");
    session.roundtrip(&mut editor);
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let chord = |session: &mut Session, code: Keycode| {
        key_down(session, key::CONTROL, true);
        tap(session, code);
        key_down(session, key::CONTROL, false);
    };
    // "q" typed and chosen, for what is pasted to take its place.
    let empty = field_row(&mut session);
    tap(&mut session, key::Q);
    chord(&mut session, key::A);
    session.eventually(|session| field_row(session) != empty);
    let marked = field_row(&mut session);
    chord(&mut session, key::V);
    // Let the prompt ask for the clipboard, the editor write it, and the
    // prompt draw the pasted dots before pressing Enter.
    session.eventually(|session| {
        session.roundtrip(&mut editor);
        editor.state.asked > 0 && field_row(session) != marked
    });
    // Copying or cutting out of a secret field does nothing: what was
    // pasted stays in the field, and the clipboard stays as it was.
    chord(&mut session, key::A);
    chord(&mut session, key::C);
    chord(&mut session, key::X);
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
    // Once the box is down, the editor has the keyboard back and sees the
    // clipboard still holds what it copied.
    session.eventually(|session| {
        session.roundtrip(&mut editor);
        editor.state.selection.is_some()
    });
    let pipe = editor.paste();
    session.roundtrip(&mut editor);
    let text = pipe.map_or_default(crate::common::read_text);
    assert_eq!(text, "atx\nand a second line, which is left out");
}

#[test]
fn polkit_program_detail_is_shown_and_format_characters_stripped() {
    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    // With a `program` detail (and a bidi override U+202E stripped from both),
    // the box grows by a line to show the command under the message.
    let answer = begin_with(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
        "Authentication is needed to run \u{202E}/usr/bin/true",
        HashMap::from([("program", "\u{202E}/usr/bin/true")]),
    );
    let bg = question();
    let said = "Authentication is needed to run /usr/bin/true";
    let wanted = polkit_asks(said, Some("/usr/bin/true"), ("me", Account::Own));
    let taller = laid(&Theme::default(), &wanted, None);
    let row = taller.command[0].3;
    assert_eq!(taller.command.len(), 1, "the command, on a line");
    assert_eq!(taller.size.1, at().size.1 + row, "a line taller");
    let (left, taller_top, ..) = on_screen(&taller, (0, 0, 0, 0));
    assert!(
        taller_top + 4 < on_screen(at(), (0, 0, 0, 0)).1,
        "above the other"
    );
    session.eventually(|session| session.draw().at(left + 12, taller_top + 4) == bg);
    for code in [key::A, key::T, key::X, key::RETURN] {
        tap(&mut session, code);
    }
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
}

/// Pixels of the row under the prompt's field, where errors and Caps Lock
/// are drawn.
fn under_field(session: &mut Session) -> Vec<u32> {
    let (left, top, across, down) = on_screen(at(), at().under);
    let picture = session.draw();
    let rows = top..top + down.cast_signed();
    let places = rows.flat_map(|y| (left..left + across.cast_signed()).map(move |x| (x, y)));
    places.map(|(x, y)| picture.at(x, y)).collect()
}

#[test]
fn caps_lock_and_error_are_drawn_together_under_the_field() {
    let theme = Theme::default();
    let argb = |c: omorfos_config::Color| u32::from_be_bytes([c.alpha, c.red, c.green, c.blue]);
    let danger = argb(theme.danger());
    let warning = argb(theme.warning());

    let mut session = Session::new();
    let asker = start(&mut session);
    // Quiet helper sends FAILURE without PAM_ERROR_MSG so omorfos falls back
    // to its own error message in --danger.
    let cookie = asker.directory.path().join("asked-quiet");
    let me = rustix::process::getuid().as_raw();
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    let initial = under_field(&mut session);
    assert!(!initial.contains(&danger) && !initial.contains(&warning));

    // Caps Lock on: warning sign and notice appear under the field.
    tap(&mut session, key::CAPS_LOCK);
    session.eventually(|session| under_field(session).contains(&warning));

    // Wrong password while Caps Lock is on: both --danger error and
    // --warning Caps Lock appear together on the same line (#180, finding 9).
    tap(&mut session, key::X);
    tap(&mut session, key::RETURN);
    session.eventually(|_| helped(&cookie).matches("user me").count() == 2);
    session.eventually(|session| {
        let row = under_field(session);
        row.contains(&danger) && row.contains(&warning)
    });

    // Turning Caps Lock off removes the warning while keeping the error.
    tap(&mut session, key::CAPS_LOCK);
    let fallback_danger = {
        let mut count = 0;
        session.eventually(|session| {
            let row = under_field(session);
            count = row.iter().filter(|&&p| p == danger).count();
            count > 0 && !row.contains(&warning)
        });
        count
    };

    tap(&mut session, key::ESCAPE);
    session.eventually(|_| answer.is_finished());
    session.eventually(|session| !up(session));

    // When PAM itself sends PAM_ERROR_MSG ("Wrong"), omorfos keeps PAM's
    // message rather than overwriting it with the longer fallback string.
    let pam_cookie = asker.directory.path().join("asked");
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &pam_cookie,
        (&[me], &[]),
    );
    wait_up(&mut session);
    tap(&mut session, key::X);
    tap(&mut session, key::RETURN);
    session.eventually(|_| helped(&pam_cookie).matches("user me").count() == 2);
    let mut pam_danger = 0;
    session.eventually(|session| {
        let row = under_field(session);
        pam_danger = row.iter().filter(|&&p| p == danger).count();
        pam_danger > 0
    });
    assert!(
        pam_danger < fallback_danger,
        "PAM's shorter error ({pam_danger} px) should not be overwritten by fallback ({fallback_danger} px)"
    );
    tap(&mut session, key::ESCAPE);
    session.eventually(|_| answer.is_finished());
}

#[test]
fn mismatched_new_passphrases_ask_again_instead_of_cancelling_gnupg() {
    let theme = Theme::default();
    let c = theme.danger();
    let danger = u32::from_be_bytes([c.alpha, c.red, c.green, c.blue]);

    let mut session = Session::new();
    let asker = start(&mut session);
    let gnupg = Gnupg::new(&asker);
    let mut changing = gnupg.gpg(&["--pinentry-mode", "ask", "--passwd", "alice@example.org"]);
    let changed =
        std::thread::spawn(move || changing.output().is_ok_and(|done| done.status.success()));

    // Current passphrase, then two differing new passphrases: the box asks
    // again with an error instead of returning CANCELLED to GnuPG (#180, finding 9).
    let had = type_in(&mut session, &asker, &[], &[key::A, key::T, key::X]);
    let new = type_in(&mut session, &asker, &had, &[key::Q, key::A, key::T]);
    let again = type_in(&mut session, &asker, &new, &[key::A, key::T, key::X]);
    assert!(
        !changed.is_finished(),
        "GnuPG was not cancelled on mismatch"
    );
    until(
        &mut session,
        || !let_in(&asker).is_empty(),
        "pinentry did not ask again after mismatch",
    );
    session.eventually(|session| under_field(session).contains(&danger));
    // Now two matching passphrases succeed.
    let new = type_in(&mut session, &asker, &again, &[key::Q, key::A, key::T]);
    type_in(&mut session, &asker, &new, &[key::Q, key::A, key::T]);
    finished(&mut session, &changed);
    assert!(changed.join().unwrap());
    let signed = gnupg
        .gpg(&[
            "--pinentry-mode",
            "loopback",
            "--passphrase",
            "qat",
            "--sign",
        ])
        .arg(gnupg.home.path().join("gpg-agent.conf"))
        .output()
        .unwrap();
    assert!(signed.status.success(), "the key has the new passphrase");
}

#[test]
fn polkit_multi_admin_asks_keyboard_user_first_and_can_switch_to_another() {
    let theme = Theme::default();
    let w = theme.warning();
    let warning = u32::from_be_bytes([w.alpha, w.red, w.green, w.blue]);

    let mut session = Session::new();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked-slow");
    let me = rustix::process::getuid().as_raw();
    // polkit lists root first and the user at the keyboard second: the box
    // asks the user at the keyboard first, and offers Switch user to pick
    // root instead (ADR 119, finding 14).
    let answer = begin(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[0, me], &[]),
    );
    released(&mut session, &cookie);
    assert!(
        helped(&cookie).starts_with("user me\n"),
        "asks the user at the keyboard first"
    );

    // The box as it is with more than one who may answer: asking the user
    // at the keyboard, and then root, whose label may take another line.
    let several = |user| laid(&theme, &polkit_asks(ASKED, None, user), None);
    let mine = several(("me", Account::OwnAmongOthers));
    let roots = several(("root", Account::OtherAmongOthers));
    let switch = mine.switch.unwrap();
    assert_eq!(roots.switch, Some(switch), "where it was");
    let label_row = |session: &mut Session, laid: &Layout| {
        let rows = (laid.label[0], laid.label[laid.label.len() - 1]);
        let (left, top, across, _) = on_screen(laid, rows.0);
        let (_, foot, _, down) = on_screen(laid, rows.1);
        let picture = session.draw();
        let places = (top..foot + down.cast_signed())
            .flat_map(|y| (left..left + across.cast_signed()).map(move |x| (x, y)));
        places.map(|(x, y)| picture.at(x, y)).collect::<Vec<u32>>()
    };
    assert!(
        !label_row(&mut session, &mine).contains(&warning),
        "own account is not marked as another account"
    );

    // Click Switch user: stops me's helper and starts root's, highlighting
    // the label in --warning as another account.
    click(&mut session, middle(on_screen(&mine, switch)));
    session.eventually(|_| helped(&cookie).contains("user root\n"));
    released(&mut session, &cookie);
    session.eventually(|session| label_row(session, &roots).contains(&warning));

    for code in [key::A, key::T, key::X, key::RETURN] {
        tap(&mut session, code);
    }
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    assert!(
        helped(&cookie).ends_with("user root\ntyped atx\n"),
        "{}",
        helped(&cookie)
    );
}

/// The colour of the button that goes on, as the theme picks it out.
fn picked() -> u32 {
    let active = States::NONE.with(omorfos_config::State::Active);
    let colour = Theme::default()
        .style(Part::PasswordButton, active)
        .background;
    u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue])
}

/// Turns the wheel `vertical` units down with the pointer at `over`.
fn wheel(session: &mut Session, (x, y): (f64, f64), vertical: f64) {
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    let scroll = Input::Scroll {
        horizontal: 0.0,
        vertical,
    };
    session.compositor_mut().input(scroll, 0);
}

/// The colour of the ring round the button the keyboard is on.
fn ring() -> u32 {
    let focused = States::NONE.with(omorfos_config::State::Focused);
    let colour = Theme::default()
        .style(Part::PasswordButton, focused)
        .outline
        .color;
    u32::from_be_bytes([colour.alpha, colour.red, colour.green, colour.blue])
}

/// A theme with large text.
const LARGE: &str = "* { font-size: 22pt; }\n";

/// What polkit asks for in the tests of a short screen: long enough that,
/// in large text, the field is past the foot of a laptop's screen.
const LONG: &str = "Authentication is needed to install software, and to tell every other \
                    program on this computer that it has been installed, each in its turn, \
                    which may take a while if there are many of them and they are slow";

/// The box on a screen of a size and a scale of its own, as a test of
/// such a screen looks at it.
struct Seen {
    laid: Layout,
    /// How large the screen is, in units, and how many pixels a unit is.
    screen: (i32, i32),
    scale: i32,
}

impl Seen {
    /// polkit's box asking `said` under what `files` configure, as the
    /// agent lays it out on a screen of so many `pixels`.
    fn of(files: &[(&str, &str)], said: &str, pixels: (i32, i32)) -> Self {
        let file = |name| files.iter().find(|file| file.0 == name).map(|file| file.1);
        let theme = Theme::parse(file("theme.css").unwrap_or_default()).unwrap();
        let scale = if file("config.yaml").unwrap().contains("scale: 4") {
            4
        } else {
            2
        };
        let screen = (pixels.0 / scale, pixels.1 / scale);
        let room = (Some(screen.0.unsigned_abs()), Some(screen.1.unsigned_abs()));
        let wanted = polkit_asks(said, None, ("me", Account::Own));
        let look = (&theme, KeyNames::Signs);
        Self {
            laid: Layout::within(&mut Text::new(), look, &wanted, room),
            screen,
            scale,
        }
    }

    /// The colour a place on the box is drawn in, the box scrolled so
    /// far: none if that is off the screen.
    fn colour(&self, session: &mut Session, (x, y): (i32, i32), scrolled: u32) -> Option<u32> {
        let (left, top, ..) = placed(&self.laid, ((x, y, 0, 0), scrolled), self.screen);
        (0..self.screen.1)
            .contains(&top)
            .then(|| session.draw().at(left * self.scale, top * self.scale))
    }

    /// Whether the field is drawn as typed into, the box scrolled so far.
    fn typing(&self, session: &mut Session, scrolled: u32) -> bool {
        let field = self.laid.field;
        self.colour(session, (field.0 + 20, field.1), scrolled) == Some(field_border(true))
    }

    /// Whether Authenticate is drawn, picked out, the box scrolled so far.
    fn go(&self, session: &mut Session, scrolled: u32) -> bool {
        let go = self.laid.go;
        self.colour(session, (go.0 + 4, go.1 + 2), scrolled) == Some(picked())
    }

    /// Whether the button in `area` is ringed, as what the keyboard is
    /// on, just above its top, the box scrolled so far.
    fn ringed(&self, session: &mut Session, area: Area, scrolled: u32) -> bool {
        let (x, y, across, _) = placed(&self.laid, (area, scrolled), self.screen);
        let column = (x + across.cast_signed() / 2) * self.scale;
        let rows = 0..self.screen.1 * self.scale;
        let picture = session.draw();
        (1..=4 * self.scale)
            .map(|up| y * self.scale - up)
            .any(|row| rows.contains(&row) && picture.at(column, row) == ring())
    }

    /// Whether all of `area` is on the screen, the box scrolled so far.
    fn whole(&self, area: Area, scrolled: u32) -> bool {
        let (x, y, across, down) = placed(&self.laid, (area, scrolled), self.screen);
        let (right, foot) = (x + across.cast_signed(), y + down.cast_signed());
        x >= 0 && y >= 0 && right <= self.screen.0 && foot <= self.screen.1
    }
}

/// A session on a laptop's screen, 1366 by 768 pixels, configured by
/// `files`, with polkit asking `said` on it; and the box as it is there.
fn on_a_laptop(
    files: &[(&str, &str)],
    said: &str,
) -> (Session, Asker, JoinHandle<Result<(), String>>, Seen) {
    let mut session = Session::with_config(files);
    session.resize_screen((1366, 768));
    session.step();
    let asker = start(&mut session);
    let cookie = asker.directory.path().join("asked");
    let me = rustix::process::getuid().as_raw();
    let answer = begin_with(
        &asker.polkit.connection,
        &asker.agent,
        &cookie,
        (&[me], &[]),
        said,
        HashMap::new(),
    );
    let seen = Seen::of(files, said, (1366, 768));
    (session, asker, answer, seen)
}

/// Pages down a box too tall for its screen until its field is whole on
/// it, and waits for it to be typed into, as it is once polkit's helper
/// has asked. Returns how far the box is then scrolled, and in how many
/// pages.
fn asked(session: &mut Session, seen: &Seen) -> (u32, u32) {
    // Up, and so with the keyboard, before a key is pressed.
    session.eventually(|session| seen.colour(session, (12, 12), 0) == Some(question()));
    let page = seen.laid.window - 40;
    let (mut scrolled, mut pages) = (0, 0);
    while !seen.whole(seen.laid.field, scrolled) {
        tap(session, key::PAGE_DOWN);
        scrolled = (scrolled + page).min(seen.laid.hidden());
        pages += 1;
    }
    session.eventually(|session| seen.typing(session, scrolled));
    (scrolled, pages)
}

#[test]
fn on_a_short_screen_at_22pt_the_box_scrolls_to_authenticate_which_answers() {
    // 1366 by 768 at a scale of two: 683 by 384 units, two pixels to each.
    const SCREEN: (i32, i32) = (683, 384);
    let files = [
        ("config.yaml", "output: { scale: 2 }\n"),
        ("theme.css", LARGE),
    ];
    let (mut session, asker, answer, seen) = on_a_laptop(&files, LONG);
    let laid = &seen.laid;
    let (field, go, hidden) = (laid.field, laid.go, laid.hidden());
    // Too tall for its screen though its note has gone: as tall as the
    // screen, and the field past its foot.
    assert!(laid.note.is_empty() && hidden > 0, "{hidden}");
    assert_eq!(laid.surface().1, SCREEN.1.unsigned_abs());
    let on_field = (field.0 + 20, field.1);
    assert_eq!(seen.colour(&mut session, on_field, 0), None, "{field:?}");
    // Up from the top of the screen to its foot.
    let top = |session: &mut Session| seen.colour(session, (12, 12), 0) == Some(question());
    session.eventually(top);
    let foot = (12, SCREEN.1 - 2);
    assert_eq!(seen.colour(&mut session, foot, 0), Some(question()));
    // Page Down as far as the field, which is typed into once polkit's
    // helper has asked; and Page Up to the top again, the field out of
    // sight, the keyboard on it still.
    let (shown, pages) = asked(&mut session, &seen);
    for _ in 0..pages {
        tap(&mut session, key::PAGE_UP);
    }
    session.eventually(|session| top(session) && !seen.typing(session, shown));
    // What is typed goes to the field, which is scrolled to, with the
    // line under it.
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    let mut scrolled = laid.typing(0);
    assert!(scrolled > 0, "the field was past the foot");
    session.eventually(|session| seen.typing(session, scrolled));
    // Tab goes to the eye, Cancel and Authenticate, each ringed in its
    // turn and scrolled to, the last no longer.
    let mut last = None;
    for button in [laid.eye, laid.cancel, go] {
        tap(&mut session, key::TAB);
        scrolled = laid.showing(scrolled, button);
        session.eventually(|session| {
            seen.ringed(session, button, scrolled)
                && !seen.typing(session, scrolled)
                && last.is_none_or(|last| !seen.ringed(session, last, scrolled))
        });
        last = Some(button);
    }
    assert!(seen.whole(go, scrolled) && seen.go(&mut session, scrolled));
    // And round to the field, which is scrolled back to.
    tap(&mut session, key::TAB);
    let on_go = scrolled;
    scrolled = laid.typing(scrolled);
    session
        .eventually(|session| seen.typing(session, scrolled) && !seen.ringed(session, go, on_go));
    // The wheel, over the box: up to the top, and down to the end.
    let over = (f64::from(SCREEN.0 / 2), f64::from(SCREEN.1 / 2));
    wheel(&mut session, over, -10_000.0);
    session.eventually(|session| top(session) && !seen.typing(session, scrolled));
    wheel(&mut session, over, f64::from(hidden) - 0.5);
    wheel(&mut session, over, 0.5);
    session.eventually(|session| seen.go(session, hidden));
    // Authenticate, where it is now, answers: clicked every so many turns,
    // as it answers only once the box has been up a moment (ADR 111).
    let on_go = middle(placed(laid, (go, hidden), SCREEN));
    let mut turns = 0_u32;
    session.eventually(|session| {
        if turns.is_multiple_of(20) {
            click(session, on_go);
        }
        turns += 1;
        answer.is_finished()
    });
    assert_eq!(answer.join().unwrap(), Ok(()));
    let cookie = asker.directory.path().join("asked");
    assert!(
        helped(&cookie).ends_with("typed atx\n"),
        "{}",
        helped(&cookie)
    );
}

#[test]
fn what_was_not_right_is_said_in_sight_on_a_short_screen() {
    let files = [
        ("config.yaml", "output: { scale: 2 }\n"),
        ("theme.css", LARGE),
    ];
    let (mut session, asker, _answer, seen) = on_a_laptop(&files, LONG);
    let cookie = asker.directory.path().join("asked");
    let (shown, _) = asked(&mut session, &seen);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.eventually(|_| helped(&cookie).matches("user me").count() == 2);
    // Asked again, the box is not back at its top, where the field and
    // what went wrong would be past its foot, but where both are seen.
    let laid = &seen.laid;
    let scrolled = laid.typing(0);
    assert!(scrolled > 0 && scrolled != shown, "{scrolled} and {shown}");
    assert!(seen.whole(laid.field, scrolled) && seen.whole(laid.under, scrolled));
    assert!(!seen.whole(laid.under, 0));
    // What went wrong is drawn under the field, in the colour of danger.
    let danger = Theme::default().danger();
    let danger = u32::from_be_bytes([danger.alpha, danger.red, danger.green, danger.blue]);
    let (left, top, across, down) = placed(laid, (laid.under, scrolled), seen.screen);
    let (right, foot) = (left + across.cast_signed(), top + down.cast_signed());
    let said = |session: &mut Session| {
        let picture = session.draw();
        (top * 2..foot * 2).any(|y| (left * 2..right * 2).any(|x| picture.at(x, y) == danger))
    };
    session.eventually(|session| seen.typing(session, scrolled) && said(session));
}

#[test]
fn a_screen_made_shorter_keeps_the_button_the_keyboard_is_on_in_sight() {
    let files = [
        ("config.yaml", "output: { scale: 2 }\n"),
        ("theme.css", LARGE),
    ];
    let (mut session, asker, answer, seen) = on_a_laptop(&files, LONG);
    let go = seen.laid.go;
    let (mut scrolled, _) = asked(&mut session, &seen);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    scrolled = seen.laid.typing(scrolled);
    for button in [seen.laid.eye, seen.laid.cancel, go] {
        tap(&mut session, key::TAB);
        scrolled = seen.laid.showing(scrolled, button);
    }
    session.eventually(|session| seen.ringed(session, go, scrolled));
    // The screen 84 units shorter: where the box was scrolled to,
    // Authenticate would be past its foot, the keyboard on it.
    session.resize_screen((1366, 600));
    let shorter = Seen::of(&files, LONG, (1366, 600));
    assert_eq!(shorter.laid.go, go, "laid out as it was, in less room");
    let stayed = scrolled.min(shorter.laid.hidden());
    assert!(!shorter.whole(go, stayed), "{stayed}");
    let kept = shorter.laid.showing(stayed, go);
    assert!(kept > stayed && shorter.whole(go, kept));
    session.eventually(|session| shorter.ringed(session, go, kept));
    // And Enter presses it.
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    let cookie = asker.directory.path().join("asked");
    assert!(helped(&cookie).ends_with("typed atx\n"));
}

#[test]
fn a_box_wider_than_its_screen_is_as_wide_as_the_screen_with_authenticate_whole() {
    // 1366 by 768 at a scale of four: 341 by 192 units, the box and the
    // room it shakes in 456 across.
    let files = [("config.yaml", "output: { scale: 4 }\n")];
    let (mut session, asker, answer, seen) = on_a_laptop(&files, ASKED);
    let laid = &seen.laid;
    assert_eq!(laid.surface(), (341, 192));
    assert!(laid.size.0 < omorfos_ask::WIDTH && laid.hidden() > 0);
    let (mut scrolled, _) = asked(&mut session, &seen);
    // The box from one side's padding to the other, both on the screen.
    let (field, go) = (laid.field, laid.go);
    let over = field.1 - 3;
    let right = laid.size.0.cast_signed() - 12;
    for x in [12, right] {
        let colour = seen.colour(&mut session, (x, over), scrolled);
        assert_eq!(colour, Some(question()), "{x}");
    }
    assert!(seen.whole((0, over, laid.size.0, 1), scrolled));
    // The field's end, in its ring, at the right.
    let end = (field.0 + field.2.cast_signed() - 20, field.1);
    let border = Some(field_border(true));
    assert_eq!(seen.colour(&mut session, end, scrolled), border);
    for code in [key::A, key::T, key::X] {
        tap(&mut session, code);
    }
    scrolled = laid.typing(scrolled);
    // Authenticate, tabbed to, is whole: picked out to its right end.
    for button in [laid.eye, laid.cancel, go] {
        tap(&mut session, key::TAB);
        scrolled = laid.showing(scrolled, button);
    }
    session.eventually(|session| seen.ringed(session, go, scrolled));
    assert!(seen.whole(go, scrolled) && seen.go(&mut session, scrolled));
    let end = (go.0 + go.2.cast_signed() - 8, go.1 + 3);
    assert_eq!(seen.colour(&mut session, end, scrolled), Some(picked()));
    tap(&mut session, key::RETURN);
    session.eventually(|_| answer.is_finished());
    assert_eq!(answer.join().unwrap(), Ok(()));
    let cookie = asker.directory.path().join("asked");
    assert!(helped(&cookie).ends_with("typed atx\n"));
}

/// Ends the wait of a box put up in place of one unanswered, with nothing
/// typed, as its loop does when it wakes at its deadline: a turn that asks
/// the compositor to answer after all it has sent, the compositor's turn
/// answering, and the box's turn taking the answer in.
fn found_quiet(session: &mut Session, desk: &Lockstep) {
    assert_eq!(desk.turn(), None);
    session.step();
    assert_eq!(desk.turn(), None);
}

/// Puts up a box in place of one taken down unanswered, `desk`'s first
/// being typed into as it goes, and waits until the next is shown.
fn put_up_in_place_of_one_unanswered(session: &mut Session, desk: &Lockstep) {
    desk.ask(asking("Authentication is needed to install software"), true);
    lockstep_up(session, desk);
    let first = boxed(session);
    taps(session, &[key::A]);
    assert_eq!(desk.turn(), None);
    // Withdrawn as the user types, and the next put up at once.
    desk.dismiss(omorfos_ask::Went::Unanswered);
    desk.ask(asking("Authentication is needed to change the time"), true);
    shown_by(session, desk, |session| {
        up(session) && boxed(session) != first
    });
}

#[test]
fn a_box_put_up_in_place_of_one_unanswered_takes_no_key_until_the_keyboard_is_quiet() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    // The rest of what was being typed, and Enter: not for this box.
    taps(&mut session, &[key::T, key::RETURN]);
    assert_eq!(desk.turn(), None);
    // Each key puts it off, Escape too, which is taken for no answer.
    desk.at(ms(400));
    taps(&mut session, &[key::X]);
    assert_eq!(desk.turn(), None);
    desk.at(ms(800));
    taps(&mut session, &[key::ESCAPE]);
    assert_eq!(desk.turn(), None);
    // Half a second after the last, it is typed into.
    desk.at(ms(1300));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_box_put_up_in_place_of_one_unanswered_waits_for_a_key_held_to_be_let_go_of() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    desk.at(ms(200));
    let held = Input::Key {
        code: key::T,
        pressed: true,
    };
    session.compositor_mut().input(held, 0);
    session.step();
    assert_eq!(desk.turn(), None);
    // Long after, with the key still down.
    desk.at(ms(1200));
    taps(&mut session, &[key::X, key::RETURN]);
    assert_eq!(desk.turn(), None);
    desk.at(ms(1300));
    let let_go = Input::Key {
        code: key::T,
        pressed: false,
    };
    session.compositor_mut().input(let_go, 0);
    session.step();
    assert_eq!(desk.turn(), None);
    desk.at(ms(1700));
    taps(&mut session, &[key::X]);
    assert_eq!(desk.turn(), None, "half a second from the key let go of");
    desk.at(ms(2300));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_box_put_up_in_place_of_one_unanswered_can_be_cancelled_with_a_click_at_once() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    let next = asking("Authentication is needed to change the time");
    click(&mut session, on_box(&next, |laid| laid.cancel));
    session.step();
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Cancel));
}

#[test]
fn the_quiet_is_counted_from_when_the_box_put_up_has_the_keyboard() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    desk.ask(asking("Authentication is needed to install software"), true);
    lockstep_up(&mut session, &desk);
    let first = boxed(&mut session);
    desk.dismiss(omorfos_ask::Went::Unanswered);
    // The next comes a while later, the user typing meanwhile into what
    // has the keyboard then, which the box does not see.
    desk.at(ms(1000));
    desk.ask(asking("Authentication is needed to change the time"), true);
    shown_by(&mut session, &desk, |session| {
        up(session) && boxed(session) != first
    });
    taps(&mut session, &[key::T, key::RETURN]);
    assert_eq!(desk.turn(), None);
    desk.at(ms(1600));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_box_after_one_answered_takes_keys_at_once_whatever_went_unanswered_before() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    let next = asking("Authentication is needed to change the time");
    click(&mut session, on_box(&next, |laid| laid.cancel));
    session.step();
    assert_eq!(desk.turn(), Some(omorfos_ask::Answer::Cancel));
    let cancelled = boxed(&mut session);
    desk.dismiss(omorfos_ask::Went::Answered);
    desk.ask(asking("Authentication is needed to mount a disk"), true);
    shown_by(&mut session, &desk, |session| {
        up(session) && boxed(session) != cancelled
    });
    taps(&mut session, &[key::A]);
    assert_eq!(desk.turn(), None);
    desk.at(ms(600));
    taps(&mut session, &[key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_box_put_up_in_place_of_one_unanswered_holds_keys_sent_in_its_first_half_second_however_late_it_reads_them()
 {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    // Sent at once, read only when the box next turns, 600 ms after it had
    // the keyboard, as when its loop was stopped meanwhile.
    taps(&mut session, &[key::T, key::RETURN]);
    desk.at(ms(600));
    assert_eq!(desk.turn(), None);
    desk.at(ms(1200));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_box_put_up_in_place_of_one_unanswered_holds_keys_behind_more_than_one_read_of_motion() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    // The pointer moved over the box, and then keys typed, all within its
    // first half second, and read late: more than one read's worth of
    // motion before them does not end the wait before they are seen.
    let (x, y) = on_box(
        &asking("Authentication is needed to change the time"),
        |laid| laid.cancel,
    );
    for step in 0..400_u32 {
        let x = x + f64::from(step % 2);
        session.compositor_mut().input(Input::Motion { x, y }, 0);
    }
    taps(&mut session, &[key::T, key::RETURN]);
    desk.at(ms(600));
    for _ in 0..10 {
        assert_eq!(desk.turn(), None);
    }
    desk.at(ms(1200));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_box_put_up_in_place_of_one_unanswered_holds_keys_the_compositor_kept_back_for_it() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    let (x, y) = on_box(
        &asking("Authentication is needed to change the time"),
        |laid| laid.cancel,
    );
    // Some 280 KB of motion at once, more than the box's connection holds
    // and less than the compositor keeps for a program (ADR 45), and then
    // keys, all within the box's first half second: the compositor keeps
    // the keys back until the box has read what came before them.
    for step in 0..10_000_u32 {
        let x = x + f64::from(step % 2);
        session.compositor_mut().input(Input::Motion { x, y }, 0);
    }
    taps(&mut session, &[key::T, key::RETURN]);
    desk.at(ms(600));
    for _ in 0..200 {
        assert_eq!(desk.turn(), None);
        session.step();
    }
    desk.at(ms(1200));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}

#[test]
fn a_key_read_while_the_compositor_is_asked_whether_all_has_come_puts_the_end_off() {
    let mut session = Session::new();
    let desk = lockstep(&mut session);
    put_up_in_place_of_one_unanswered(&mut session, &desk);
    // Quiet long enough, the box asks the compositor whether all it sent
    // has come; a key comes ahead of the answer.
    desk.at(ms(600));
    assert_eq!(desk.turn(), None);
    taps(&mut session, &[key::T]);
    assert_eq!(desk.turn(), None);
    desk.at(ms(700));
    taps(&mut session, &[key::X, key::RETURN]);
    assert_eq!(desk.turn(), None, "half a second from the key");
    desk.at(ms(1200));
    found_quiet(&mut session, &desk);
    taps(&mut session, &[key::A, key::RETURN]);
    assert_eq!(
        desk.turn(),
        Some(omorfos_ask::Answer::Typed("a".to_owned()))
    );
}
