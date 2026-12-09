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
use omorfos_shell::clean::clean;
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
    /// Whether that is of something gone wrong, shown as such: in the
    /// colour of danger, after its sign (#180, finding 9).
    pub(crate) error: bool,
    /// Whether it is asking for the secret, which may be typed now.
    pub(crate) asks: bool,
    /// What is known of the current conversation, which counts for how
    /// it ends.
    pub(crate) begun: Begun,
    /// How far its conversation with PAM has come, which what PAM says
    /// is read by.
    stage: Stage,
    /// What the password's conversation has told before it asks, while
    /// what went wrong is shown, and whether that is of an error: shown
    /// once it asks or ends, and not line by line over what is said.
    told: Option<(String, bool)>,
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

impl Asking {
    /// Shows what was told before it asked and held back, if anything was.
    fn show_told(&mut self) {
        if let Some((told, error)) = self.told.take() {
            self.said = told;
            self.error = error;
        }
    }
}

/// How far a conversation with PAM has come. What PAM says before it asks
/// is of what came before, as `pam_faillock` tells of an account locked as
/// the next conversation begins; what it says after is of the try typed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    /// Begun, with nothing said yet.
    Begun,
    /// Something told, and nothing asked yet.
    Told,
    /// The secret asked for.
    Asked,
}

impl Stage {
    /// As it is once something has been told: no further than asked.
    const fn told(self) -> Self {
        match self {
            Self::Begun | Self::Told => Self::Told,
            Self::Asked => Self::Asked,
        }
    }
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
            error: false,
            asks: false,
            begun: Begun::Plainly,
            stage: Stage::Begun,
            told: None,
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
                Said::Secret(_) | Said::Open(_) if password => {
                    asking.asks = true;
                    asking.stage = Stage::Asked;
                    asking.show_told();
                }
                // Only the password is typed into; a way that asks for more,
                // as a key may for its PIN, is not asked here.
                Said::Secret(_) | Said::Open(_) => {
                    asking.said = self.words.say("types", &[]);
                    asking.error = false;
                    asking.gone = true;
                    asking.again = None;
                    asking.helper.take().into_iter().for_each(Helper::stop);
                }
                // What PAM said went wrong with the password typed is kept
                // until the next try, not written over by what it tells
                // after, in the same conversation (#180, finding 9). What
                // it tells as the next begins is shown over it: that is
                // how `pam_faillock` tells of an account locked.
                Said::Info(_) if password && asking.error && asking.stage == Stage::Asked => {}
                Said::Info(what) | Said::Error(what) => {
                    let error = matches!(said, Said::Error(_));
                    let words = shown(&self.words, asking.way, error, what);
                    // What has no words to it is nothing to show, and
                    // leaves what is said.
                    if !words.trim().is_empty() {
                        // What the password's modules tell in more lines
                        // than one before they ask is one account, as
                        // that an account is locked and for how long:
                        // neither line takes the other's place. Over what
                        // went wrong, it is shown only once it is whole,
                        // so that what is said does not change line by
                        // line each time it is told again.
                        // Whether it is held back is the conversation's,
                        // decided by its first line: an error it tells
                        // first is not then held back as one gone before.
                        let more = password && asking.stage == Stage::Told;
                        let begins = asking.stage == Stage::Begun && asking.error;
                        let held = password
                            && asking.stage != Stage::Asked
                            && (asking.told.is_some() || begins);
                        if held {
                            asking.told = Some(match asking.told.take() {
                                Some((told, was)) => (joined(&told, &words), was || error),
                                None => (kept(words), error),
                            });
                        } else if more {
                            asking.error = asking.error || error;
                            asking.said = joined(&asking.said, &words);
                        } else {
                            asking.error = error;
                            asking.said = kept(words);
                        }
                        asking.stage = asking.stage.told();
                    }
                }
                Said::Wrong | Said::Unavailable => {
                    asking.show_told();
                    asking.asks = false;
                    asking.helper.take().into_iter().for_each(Helper::stop);
                    // What another way said is of the try that ended, and
                    // is not shown until it says something again: a key
                    // taken out says nothing, and is not to be shown.
                    if !password {
                        asking.said.clear();
                        asking.error = false;
                    }
                    let unavailable = said == Said::Unavailable;
                    let begun = std::mem::replace(&mut asking.begun, Begun::Plainly);
                    let wrong_try = password && !unavailable && begun == Begun::Answered;
                    // The password is never left off, whatever its helper
                    // says, and is asked again at once after a wrong try;
                    // a conversation that ended without an answer, or
                    // another way, waits a second so a fast failure does
                    // not spin (#351), as the password does where it failed
                    // without asking, as for an account locked.
                    asking.gone = unavailable && !password && begun != Begun::Woke;
                    let stage = std::mem::replace(&mut asking.stage, Stage::Begun);
                    let wait = if wrong_try { Duration::ZERO } else { AGAIN };
                    // What the password's modules told before it failed
                    // without asking is why, as `pam_faillock` set to
                    // `requisite` tells of an account locked: said as what
                    // went wrong, though no try was (#180, finding 9).
                    if password && !unavailable && stage == Stage::Told {
                        asking.error = true;
                    }
                    asking.again = (!asking.gone).then_some(now + wait);
                    if wrong_try {
                        // What PAM said went wrong says why, and is kept;
                        // anything else gives way to that it was not
                        // right, as in the boxes that ask.
                        if !asking.error {
                            asking.said = self.words.say("wrong", &[]);
                        }
                        asking.error = true;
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
        password.error = false;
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
            asking.stage = Stage::Begun;
            asking.told = None;
            asking.said.clear();
            asking.error = false;
            asking.again = (!asking.gone).then_some(now);
        }
    }
}

/// How much of what PAM tells in many lines is kept, in bytes: more than
/// the widest screen shows on the one line it is said on, and little to
/// draw, however much a module tells (#378).
const TOLD: usize = 1024;

/// `told` and then `more`, as one, as [`kept`] keeps it.
fn joined(told: &str, more: &str) -> String {
    kept(format!("{told} {more}"))
}

/// What is told, no longer than [`TOLD`]: cut short at a character, as
/// what is past it is past the edge of the screen.
fn kept(mut told: String) -> String {
    let mut end = TOLD.min(told.len());
    while !told.is_char_boundary(end) {
        end -= 1;
    }
    told.truncate(end);
    told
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
    // PAM's own words are a module's, or whatever it was told: nothing in
    // them is let hide or reorder what is shown (ADR 119).
    ours.map_or_else(|| clean(what), |name| words.say(name, &[]))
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
    fn what_went_wrong_is_marked_so_unless_it_has_no_words_and_until_the_next_try() {
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let password = |ways: &Ways| (ways.asking[0].said.clone(), ways.asking[0].error);
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        let asked = |ways: &mut Ways| {
            heard(ways, Said::Secret("Password: ".to_owned()));
            assert!(ways.answer("typed"));
        };
        asked(&mut ways);
        heard(&mut ways, Said::Info("One more try is left".to_owned()));
        assert_eq!(password(&ways), ("One more try is left".to_owned(), false));
        // An error with nothing to it is not one to show a sign for: not
        // one of spaces, nor one of what is not shown at all.
        heard(&mut ways, Said::Error("  ".to_owned()));
        heard(&mut ways, Said::Error("\u{200B}\u{202E}\x1b".to_owned()));
        assert_eq!(password(&ways), ("One more try is left".to_owned(), false));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        assert_eq!(password(&ways), ("That was not right".to_owned(), true));
        // PAM's own account of it is kept, by what it tells after, by an
        // error with nothing to it and by the try ending.
        asked(&mut ways);
        heard(&mut ways, Said::Error("The account is locked".to_owned()));
        heard(&mut ways, Said::Info("One more try is left".to_owned()));
        heard(&mut ways, Said::Error(" \u{200B}".to_owned()));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        assert_eq!(password(&ways), ("The account is locked".to_owned(), true));
        // It goes with the next try, which it is not of.
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert!(password(&ways).1, "still said while it is typed");
        assert!(ways.answer("typed"));
        assert_eq!(password(&ways), (String::new(), false));
    }

    #[test]
    fn what_pam_tells_as_it_is_asked_again_after_a_wrong_try_is_said() {
        // As pam_faillock tells of an account locked: not as an error, and
        // as the next conversation begins (#180, finding 9).
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        // Told before it asks, with nothing gone wrong before, it is
        // shown as it is told.
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        let locked = "The account is locked due to 3 failed logins.";
        heard(&mut ways, Said::Info(locked.to_owned()));
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert_eq!(ways.asking[0].said, locked);
        // And after a try that was asked for and typed.
        assert!(ways.answer("x"));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        assert_eq!(ways.asking[0].said, "That was not right");
        heard(&mut ways, Said::Info(locked.to_owned()));
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert_eq!(ways.asking[0].said, locked);
        assert!(!ways.asking[0].error, "told, as PAM tells it");
    }

    #[test]
    fn what_went_wrong_is_not_shown_by_halves_while_pam_tells_it_again() {
        // Told again in lines as each conversation begins, as an account
        // locked is, what is said does not change at each line, nor lose
        // the colour of danger, but only once the whole is told.
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        let password = |ways: &Ways| (ways.asking[0].said.clone(), ways.asking[0].error);
        let locked = "The account is locked. (10 minutes left)".to_owned();
        for _ in 0..2 {
            heard(&mut ways, Said::Info("The account is locked.".to_owned()));
            heard(&mut ways, Said::Info("(10 minutes left)".to_owned()));
            // No try, as nothing was asked (#351), but why there is none.
            assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
            assert_eq!(password(&ways), (locked.clone(), true));
        }
        heard(&mut ways, Said::Info("The account is".to_owned()));
        assert_eq!(password(&ways), (locked.clone(), true), "not by halves");
        heard(&mut ways, Said::Info("unlocked.".to_owned()));
        assert_eq!(password(&ways), (locked, true), "nor whole before it ends");
        // Asked, it is told whole, as PAM told it.
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert_eq!(
            password(&ways),
            ("The account is unlocked.".to_owned(), false)
        );
        // And where it ended without asking, as what went wrong.
        assert!(ways.answer("x"));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        heard(&mut ways, Said::Error("No such".to_owned()));
        heard(&mut ways, Said::Info("account".to_owned()));
        assert_eq!(password(&ways), ("That was not right".to_owned(), true));
        heard(&mut ways, Said::Unavailable);
        assert_eq!(password(&ways), ("No such account".to_owned(), true));
        // What goes wrong once it has asked is said as it is said, the
        // last in place of the one before.
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert!(ways.answer("x"));
        heard(&mut ways, Said::Error("Expired".to_owned()));
        heard(&mut ways, Said::Error("Not changed".to_owned()));
        heard(
            &mut ways,
            Said::Error("Ask whoever looks after it".to_owned()),
        );
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        assert_eq!(
            password(&ways),
            ("Ask whoever looks after it".to_owned(), true)
        );
    }

    #[test]
    fn an_error_told_first_before_asking_is_kept_with_what_is_told_after_it() {
        // With nothing gone wrong before: what is held back is decided by
        // the conversation, not line by line (#378).
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        heard(&mut ways, Said::Error("No such account".to_owned()));
        heard(
            &mut ways,
            Said::Info("Ask whoever looks after it".to_owned()),
        );
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(
            (ways.asking[0].said.as_str(), ways.asking[0].error),
            ("No such account Ask whoever looks after it", true)
        );
    }

    #[test]
    fn what_pam_tells_in_many_lines_before_it_asks_is_kept_short() {
        // A module that tells and tells, and never asks, or asks only after
        // a great many lines, does not have the lock screen draw them all.
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let line = "\u{e9}".repeat(100);
        for _ in 0..10_000 {
            ways.heard((Way::Password, Said::Info(line.clone())), now);
        }
        assert!(ways.asking[0].said.len() <= TOLD, "said grows");
        assert!(ways.asking[0].said.starts_with(&line));
        // Held back over what went wrong, the same.
        ways.heard((Way::Password, Said::Secret("Password: ".to_owned())), now);
        assert!(ways.answer("x"));
        ways.heard((Way::Password, Said::Wrong), now);
        for _ in 0..10_000 {
            ways.heard((Way::Password, Said::Info(line.clone())), now);
        }
        ways.heard((Way::Password, Said::Secret("Password: ".to_owned())), now);
        assert!(ways.asking[0].said.len() <= TOLD, "held grows");
        assert!(ways.asking[0].said.starts_with(&line));
        // And one line, however long, as a module may tell.
        ways.heard((Way::Password, Said::Info(line.repeat(100))), now);
        assert!(ways.asking[0].said.len() <= TOLD, "one line");
        assert!(ways.asking[0].said.starts_with(&line));
    }

    #[test]
    fn a_wake_forgets_what_went_wrong_before_the_sleep_and_what_was_held() {
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert!(ways.answer("x"));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        // Told something as the next begins, held back over what went wrong.
        heard(&mut ways, Said::Info("The account is locked.".to_owned()));
        ways.restart(now);
        // Nothing of it is said, nor marked as gone wrong, after waking.
        assert_eq!(
            (ways.asking[0].said.as_str(), ways.asking[0].error),
            ("", false)
        );
        // And what is told as the first conversation after it begins is
        // shown at once, not held back over what went before the sleep.
        heard(&mut ways, Said::Info("Place a finger".to_owned()));
        assert_eq!(ways.asking[0].said, "Place a finger");
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert_eq!(ways.asking[0].said, "Place a finger");
    }

    #[test]
    fn what_pam_told_before_it_failed_without_asking_is_why_and_is_kept() {
        // As pam_faillock does where it is `requisite`: it tells of the
        // account locked and fails, asking nothing.
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        // In two lines, which are one account: neither takes the other's
        // place.
        heard(&mut ways, Said::Info("The account is locked.".to_owned()));
        heard(&mut ways, Said::Info("(10 minutes left)".to_owned()));
        let locked = "The account is locked. (10 minutes left)";
        assert_eq!(ways.asking[0].said, locked);
        assert!(!ways.asking[0].error, "told so far");
        // No wrong try, as no password was handed over (#351) ...
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(ways.asking[0].said, locked);
        // ... but what went wrong, all the same.
        assert!(ways.asking[0].error, "and is what went wrong");
        // It is not asked again at once, over and over, but a moment later.
        assert_eq!(ways.asking[0].again, Some(now + AGAIN));
        // One that failed without a word leaves it said.
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(ways.asking[0].said, locked);
        // One that asked and was answered wrongly is asked again at once.
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        assert!(ways.answer("x"));
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Wrong);
        assert_eq!(ways.asking[0].again, Some(now));
        // An error told before asking is why, as what is only told is.
        // What it tells after an error there is still of what went wrong.
        heard(&mut ways, Said::Error("No such account".to_owned()));
        heard(
            &mut ways,
            Said::Info("Ask whoever looks after it".to_owned()),
        );
        let none = "No such account Ask whoever looks after it";
        assert_eq!(heard(&mut ways, Said::Wrong), Came::Going);
        assert_eq!(
            (ways.asking[0].said.as_str(), ways.asking[0].error),
            (none, true)
        );
    }

    #[test]
    fn what_pam_says_is_shown_without_what_would_hide_or_reorder_it() {
        let words = Words::in_languages(&LOCK, &[]);
        let mut ways = Ways::new(&[Way::Password], PathBuf::new(), String::new(), words);
        let now = Instant::now();
        let heard = |ways: &mut Ways, said: Said| ways.heard((Way::Password, said), now);
        heard(&mut ways, Said::Secret("Password: ".to_owned()));
        heard(&mut ways, Said::Info("One \u{202E}more\x1b try".to_owned()));
        assert_eq!(ways.asking[0].said, "One more try");
        heard(&mut ways, Said::Error("Locked\u{200B}\n out".to_owned()));
        assert_eq!(ways.asking[0].said, "Locked out");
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
