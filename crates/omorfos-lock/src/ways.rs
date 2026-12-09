//! The ways of unlocking, each asked by a helper of its own at once: the
//! password always, and a finger and a security key where the
//! configuration offers them and PAM is set up for them.

use std::io::{BufRead, BufReader, Write};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::Sender;
use std::time::{Duration, Instant};

use omorfos_i18n::Words;
use omorfos_shell::said::{Said, heard};

/// How long a way waits to be asked again after it failed without a try
/// being submitted (or on a way other than the password), so that one that
/// fails at once does not keep the lock screen busy starting it (#351).
const AGAIN: Duration = Duration::from_secs(1);

/// A way of unlocking.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    /// The user's password, or whatever the system's login asks.
    Password,
    /// A finger on the reader.
    Fingerprint,
    /// A security key touched.
    Key,
}

impl Way {
    /// The PAM service it is asked through.
    #[must_use]
    pub const fn service(self) -> &'static str {
        match self {
            Self::Password => "omorfos-lock",
            Self::Fingerprint => "omorfos-lock-fingerprint",
            Self::Key => "omorfos-lock-key",
        }
    }
}

/// What a way has come to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Came {
    /// The user is who they say: the session is to be unlocked.
    Right,
    /// The password typed was not right.
    Wrong,
    /// Nothing that ends it yet.
    Going,
}

/// A way being asked.
#[derive(Debug)]
pub(crate) struct Asking {
    pub(crate) way: Way,
    /// What it last said, to be shown.
    pub(crate) said: String,
    /// Whether it is asking for the secret, which may be typed now.
    pub(crate) asks: bool,
    /// What is known of the current conversation, which counts for how
    /// it ends.
    pub(crate) begun: Begun,
    /// Whether it has been found not to be set up here, and is not shown.
    pub(crate) gone: bool,
    helper: Option<Helper>,
    /// When to ask it again, after it failed.
    again: Option<Instant>,
}

/// What is known of a way's current conversation, which counts for how
/// it ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Begun {
    /// Nothing more than that it was begun.
    Plainly,
    /// The user has submitted an answer in it, so that a failure before
    /// one (such as `pam_faillock` set to `requisite`, or a helper that
    /// dies at once) waits before asking again and is no wrong try (#351).
    Answered,
    /// It was begun as the machine woke, when a reader or a key may not
    /// yet be back: its saying it is not there is then a failure, asked
    /// again after a second, and does not leave it off (#350).
    Woke,
}

/// A helper asking PAM, and where what is typed goes.
#[derive(Debug)]
struct Helper {
    child: Child,
    told: ChildStdin,
}

impl Helper {
    /// Starts `program` to ask `way` about `user`, and sends each thing it
    /// says to `heard`, up to how it ended, and [`Said::Wrong`] once it has
    /// stopped without saying how it ended.
    ///
    /// The thread that reads it is started first, so that none is left
    /// asking unread if no thread can be, and is handed what it says once
    /// it has started (#364).
    fn start(
        program: &Path,
        (way, user): (Way, &str),
        heard_by: (Sender<(Way, Said)>, impl Fn() + Send + 'static),
    ) -> std::io::Result<Self> {
        let (sender, wake) = heard_by;
        let (hand, handed) = std::sync::mpsc::channel::<ChildStdout>();
        let reading = omorfos_ipc::threads::start("omorfos-lock: helper", move || {
            // One that could not be started hands nothing over, and is
            // asked again by whoever started it: nothing is said for it.
            let Ok(said) = handed.recv() else {
                return;
            };
            let lines = BufReader::new(said).lines().map_while(Result::ok);
            let mut said = lines.filter_map(|line| heard(&line));
            // The first that ends the conversation is how it ended, and
            // nothing said after it is heard.
            let ended = said.any(|said| {
                let ends = matches!(said, Said::Right | Said::Wrong | Said::Unavailable);
                let _ = sender.send((way, said));
                wake();
                ends
            });
            if !ended {
                let _ = sender.send((way, Said::Wrong));
                wake();
            }
        });
        // Named as its service, which is what PAM's modules say they are in
        // the journal; started as `/proc/self/exe`, it would be `exe`.
        let started = reading.and_then(|_| {
            Command::new(program)
                .arg0(way.service())
                .arg("check")
                .arg(way.service())
                .arg(user)
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
        });
        started.and_then(|mut child| {
            // Asked for when it was started, so both are there.
            let pipes = child.stdin.take().zip(child.stdout.take());
            let pipes = pipes.ok_or(std::io::Error::from(std::io::ErrorKind::BrokenPipe));
            pipes.map(|(told, said)| {
                // The thread waits for it, and so is there to take it.
                let _ = hand.send(said);
                Self { child, told }
            })
        })
    }

    fn stop(mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// The ways being asked, and what starts the helpers.
#[derive(Debug)]
pub(crate) struct Ways {
    pub(crate) asking: Vec<Asking>,
    program: PathBuf,
    user: String,
    /// What it says, in the user's language.
    words: Words,
}

impl Ways {
    /// The `ways` to ask about `user`, by helpers that are `program`,
    /// saying what they say of themselves in `words`.
    pub(crate) fn new(ways: &[Way], program: PathBuf, user: String, words: Words) -> Self {
        let asking = ways.iter().map(|way| Asking {
            way: *way,
            said: String::new(),
            asks: false,
            begun: Begun::Plainly,
            gone: false,
            helper: None,
            again: Some(Instant::now()),
        });
        Self {
            asking: asking.collect(),
            program,
            user,
            words,
        }
    }

    /// Starts the helpers that are due to be, and returns when the next
    /// is.
    pub(crate) fn start(
        &mut self,
        now: Instant,
        heard_by: &(Sender<(Way, Said)>, impl Fn() + Clone + Send + 'static),
    ) -> Option<Instant> {
        for asking in &mut self.asking {
            if asking.again.is_some_and(|again| again <= now) {
                asking.again = None;
                let (sender, wake) = (heard_by.0.clone(), heard_by.1.clone());
                let started =
                    Helper::start(&self.program, (asking.way, &self.user), (sender, wake));
                match started {
                    Ok(helper) => asking.helper = Some(helper),
                    // One that cannot be started is tried again later.
                    Err(_) => asking.again = Some(now + AGAIN),
                }
            }
        }
        self.asking.iter().filter_map(|asking| asking.again).min()
    }

    /// Takes in what `way` said, at `now`.
    pub(crate) fn heard(&mut self, (way, said): (Way, Said), now: Instant) -> Came {
        let password = way == Way::Password;
        // A way ended is not asked again, and what its helper's thread says
        // as it ends, as the end of what it read, is not a try (#363).
        let asked = self.asking.iter_mut().filter(|asking| asking.way == way);
        for asking in asked.filter(|asking| !asking.gone) {
            match &said {
                Said::Right => return Came::Right,
                // What PAM asks is said in the field; what it said before
                // stays under it until something is typed.
                Said::Secret(_) | Said::Open(_) if password => asking.asks = true,
                // Only the password is typed into; a way that asks for more,
                // as a key may for its PIN, is not asked here.
                Said::Secret(_) | Said::Open(_) => {
                    asking.said = self.words.say("types", &[]);
                    asking.gone = true;
                    asking.again = None;
                    asking.helper.take().into_iter().for_each(Helper::stop);
                }
                Said::Info(what) => asking.said = shown(&self.words, asking.way, false, what),
                Said::Error(what) => asking.said = shown(&self.words, asking.way, true, what),
                Said::Wrong | Said::Unavailable => {
                    asking.asks = false;
                    asking.helper.take().into_iter().for_each(Helper::stop);
                    // What another way said is of the try that ended, and
                    // is not shown until it says something again: a key
                    // taken out says nothing, and is not to be shown.
                    if !password {
                        asking.said.clear();
                    }
                    let unavailable = said == Said::Unavailable;
                    let begun = std::mem::replace(&mut asking.begun, Begun::Plainly);
                    let wrong_try = password && !unavailable && begun == Begun::Answered;
                    // The password is never left off, whatever its helper
                    // says, and is asked again at once after a wrong try;
                    // a conversation that ended without an answer, or
                    // another way, waits a second so a fast failure does
                    // not spin (#351).
                    asking.gone = unavailable && !password && begun != Begun::Woke;
                    let wait = if wrong_try { Duration::ZERO } else { AGAIN };
                    asking.again = (!asking.gone).then_some(now + wait);
                    if wrong_try {
                        if asking.said.is_empty() {
                            asking.said = self.words.say("wrong", &[]);
                        }
                        return Came::Wrong;
                    }
                }
            }
        }
        Came::Going
    }

    /// Hands what was typed to the password's helper, if it is asking.
    /// Returns whether it was.
    pub(crate) fn answer(&mut self, typed: &str) -> bool {
        let asking = self.asking.iter_mut();
        let mut asking = asking.filter(|asking| asking.way == Way::Password && asking.asks);
        let Some(password) = asking.next() else {
            return false;
        };
        password.asks = false;
        password.begun = Begun::Answered;
        password.said.clear();
        let told = password.helper.as_mut().map(|helper| &mut helper.told);
        // One that has gone says so, and is asked again.
        let _ = told.map(|told| writeln!(told, "{typed}").and_then(|()| told.flush()));
        true
    }

    /// Stops every helper.
    pub(crate) fn stop(&mut self) {
        let helpers = self
            .asking
            .iter_mut()
            .filter_map(|asking| asking.helper.take());
        helpers.for_each(Helper::stop);
    }

    /// Stops every helper and asks every available way again at `now`,
    /// forgetting any question or message from before a sleep, and any
    /// password handed over then, whose answer is not to be heard: a
    /// helper after it that ends without asking is no wrong try (#350).
    pub(crate) fn restart(&mut self, now: Instant) {
        self.stop();
        for asking in &mut self.asking {
            asking.asks = false;
            asking.begun = Begun::Woke;
            asking.said.clear();
            asking.again = (!asking.gone).then_some(now);
        }
    }
}

/// What is shown of what `way` said, `what`, an error or not: a key's and a
/// reader's in our words, in the user's language, as `pam_u2f` has no
/// translations, and PAM's modules speak only English to a program that
/// has not set its locale, which needs `unsafe`. Which finger and which
/// reader fprintd names is lost; what it is to do is not. Anything else is
/// shown as it is said.
fn shown(words: &Words, way: Way, error: bool, what: &str) -> String {
    let ours = match (way, error) {
        (Way::Key, false) => Some("touch-key"),
        (Way::Fingerprint, false) => Some("finger-place"),
        (Way::Fingerprint, true) => Some("finger-wrong"),
        _ => None,
    };
    ours.map_or_else(|| what.to_owned(), |name| words.say(name, &[]))
}

#[cfg(test)]
mod tests {
    use omorfos_i18n::LOCK;

    use super::*;

    /// What each way says once it has said `said`, in `language`.
    fn says(language: &[&str], said: Said, way: Way) -> String {
        let languages: Vec<String> = language.iter().map(|code| (*code).to_owned()).collect();
        let words = Words::in_languages(&LOCK, &languages);
        let ways = [Way::Password, Way::Fingerprint, Way::Key];
        let mut ways = Ways::new(&ways, PathBuf::new(), String::new(), words);
        ways.heard((way, said), Instant::now());
        let asking = ways.asking.iter().find(|asking| asking.way == way);
        asking.map_or_default(|asking| asking.said.clone())
    }

    #[test]
    fn a_key_and_a_reader_are_said_in_our_words_and_in_the_users_language() {
        let info = |said: &str| Said::Info(said.to_owned());
        let error = |said: &str| Said::Error(said.to_owned());
        let touch = info("Please touch the device.");
        assert_eq!(says(&[], touch.clone(), Way::Key), "Touch the security key");
        assert_eq!(
            says(&["pl"], touch, Way::Key),
            "Dotknij klucza bezpieczeństwa"
        );
        let place = info("Place your right index finger on FPC Fingerprint Reader");
        assert_eq!(
            says(&[], place.clone(), Way::Fingerprint),
            "Place a finger on the reader"
        );
        assert_eq!(
            says(&["pl"], place, Way::Fingerprint),
            "Połóż palec na czytniku"
        );
        let failed = error("Failed to match fingerprint");
        assert_eq!(
            says(&["pl"], failed, Way::Fingerprint),
            "Nie rozpoznano odcisku palca"
        );
        // What the password's modules say has no words of ours, and is said
        // as they say it.
        let locked = error("The account is locked");
        assert_eq!(
            says(&["pl"], locked, Way::Password),
            "The account is locked"
        );
    }

    #[test]
    fn a_password_conversation_that_failed_without_an_answer_waits_and_is_not_a_wrong_try() {
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);

        // A helper that dies silently before asking waits AGAIN, does not
        // return Came::Wrong, and does not claim the password was wrong.
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(ways.asking[0].again, Some(now + AGAIN));
        assert_eq!(ways.asking[0].said, "");

        // pam_faillock set to requisite: tells why and fails without asking.
        heard(&mut ways, Said::Info("The account is locked".to_owned()));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(ways.asking[0].again, Some(now + AGAIN));
        assert_eq!(ways.asking[0].said, "The account is locked");

        // A helper that asked, then died before any answer was submitted,
        // still waits AGAIN and is not counted as a wrong try.
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert!(ways.asking[0].asks);
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert!(!ways.asking[0].asks);
        assert_eq!(ways.asking[0].again, Some(now + AGAIN));

        // Once the user answers and it fails, it counts as a wrong try and
        // restarts immediately.
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert!(ways.answer("wrong"));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        assert_eq!(ways.asking[0].again, Some(now));
        assert_eq!(ways.asking[0].said, "That was not right");

        // A subsequent conversation that fails without an answer does not
        // inherit the previous try's answered flag.
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(ways.asking[0].again, Some(now + AGAIN));
    }

    #[test]
    fn a_way_ended_for_asking_what_is_typed_stays_ended_whatever_its_helper_says_after() {
        let words = Words::in_languages(&LOCK, &[]);
        let ways = [Way::Password, Way::Key];
        let mut ways = Ways::new(&ways, PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Key, said), now);
        let key = |ways: &Ways| {
            let asking = &ways.asking[1];
            (asking.gone, asking.again, asking.said.clone())
        };
        let ended = (
            true,
            None,
            "asks for something to be typed, which only the password is".to_owned(),
        );

        // A key asks for its PIN: it is ended and not asked again.
        heard(&mut ways, Said::Secret("PIN: ".to_owned()));
        assert_eq!(key(&ways), ended);
        // Its reader comes to the end of what the helper said, as one
        // stopped does, and says so; nothing it says then counts (#363).
        assert_eq!(
            heard(&mut ways, Said::Error("gone".to_owned())),
            Came::Going
        );
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(heard(&mut ways, Said::Unavailable), Came::Going);
        assert_eq!(key(&ways), ended);
        assert_eq!(heard(&mut ways, Said::Right), Came::Going);
        // The password is asked as ever.
        assert_eq!(ways.heard((Way::Password, Said::Wrong), now), Came::Going);
        assert_eq!(ways.asking[0].again, Some(now + AGAIN));
    }

    #[test]
    fn what_a_helper_says_after_how_it_ended_is_not_heard() {
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures");
        let program = fixtures.join("says-after-ending");
        let (sender, heard) = std::sync::mpsc::channel();
        let helper = Helper::start(&program, (Way::Key, "someone"), (sender, || ())).unwrap();
        // All it is heard to say, once its reader has ended (#364).
        let said: Vec<_> = heard.iter().collect();
        assert_eq!(said, [(Way::Key, Said::Wrong)]);
        helper.stop();
    }

    #[test]
    fn a_helper_that_cannot_be_started_says_nothing_and_is_asked_again_later() {
        let words = Words::in_languages(&LOCK, &[]);
        let program = PathBuf::from("/nowhere/omorfos-lock");
        let mut ways = Ways::new(&[Way::Key], program, "someone".to_owned(), words);
        let (sender, heard) = std::sync::mpsc::channel();
        let now = Instant::now();
        assert_eq!(ways.start(now, &(sender, || ())), Some(now + AGAIN));
        assert!(ways.asking[0].helper.is_none());
        // Its reader, started first, ends with nothing to read, and says
        // nothing that would stop the helper started after it (#364).
        assert_eq!(heard.iter().count(), 0);
    }

    #[test]
    fn a_helpers_reader_is_started_before_it_and_one_that_cannot_be_is_asked_again_later() {
        // Set in the test run by itself as a process of its own, whose
        // limit on processes is its own to lower.
        const STARVED: &str = "OMORFOS_TEST_NO_THREADS";
        let name = "ways::tests::\
            a_helpers_reader_is_started_before_it_and_one_that_cannot_be_is_asked_again_later";
        if std::env::var_os(STARVED).is_none() {
            let ran = Command::new(std::env::current_exe().unwrap())
                .args(["--exact", name, "--nocapture"])
                .env(STARVED, "1")
                .output()
                .unwrap();
            let said = String::from_utf8_lossy(&ran.stdout);
            let err = String::from_utf8_lossy(&ran.stderr);
            assert!(ran.status.success(), "{said}{err}");
            assert!(said.contains("1 passed"), "{said}");
            // Its reader is started first, and is what could not be (#364).
            // That no helper is started after it rests on the error being
            // acted on, which this cannot tell apart: under the limit, the
            // helper could not be started either.
            let starved = "omorfos-lock: helper: no thread could be started";
            assert!(err.contains(starved), "{err}");
            return;
        }
        let words = Words::in_languages(&LOCK, &[]);
        let program = PathBuf::from("/bin/true");
        let mut ways = Ways::new(&[Way::Key], program, "someone".to_owned(), words);
        // No more processes than there are already, of this user's.
        let mut limit = rustix::process::getrlimit(rustix::process::Resource::Nproc);
        limit.current = Some(0);
        rustix::process::setrlimit(rustix::process::Resource::Nproc, limit).unwrap();
        let (sender, _heard) = std::sync::mpsc::channel();
        let now = Instant::now();
        assert_eq!(ways.start(now, &(sender, || ())), Some(now + AGAIN));
        assert!(ways.asking[0].helper.is_none());
    }
}
