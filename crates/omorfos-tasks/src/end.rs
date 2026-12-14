//! Ending a process: asked first, and only of the process asked about
//! (ADR 137).
//!
//! A process is held by a descriptor of its own, a `pidfd`, from when the
//! question is asked, and its number checked to name still the process the
//! row showed, by when it started. The descriptor is opened before the
//! check, not after: a number checked first could be given to another
//! process before it was held. Held so, the process the question named is
//! the one the signal goes to, even where it ends meanwhile and its number
//! is given to another. The process held is checked to be the one `/proc`
//! numbers so, by what `/proc` says of the descriptor: where the task
//! manager runs in a namespace of processes other than the one `/proc` was
//! made in, a number names another process in each. One that has ended,
//! and whose parent has not yet waited for it, is not asked of: there is
//! nothing of it left to end.
//!
//! The question can only be answered once, and only [`Answer::Yes`]
//! yields what ends the process: [`Answer::default`] is
//! [`Answer::No`], the answer a face gives for Enter alone and for Escape.

use std::fs;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::Path;

use rustix::io::Errno;
use rustix::process::{PidfdFlags, Signal, pidfd_open, pidfd_send_signal};

use crate::parse;
use crate::process::{Id, Process};

/// How a process is to be ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Asked to end, with `SIGTERM`, which it may first tidy up after, or
    /// refuse.
    Term,
    /// Ended with `SIGKILL`, which it cannot refuse nor tidy up after: for
    /// one still there after it was asked.
    Kill,
}

/// Why a process was not ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// Its number now names another process, which is left alone.
    Replaced,
    /// It has ended already.
    Gone,
    /// It has ended, and its parent has not yet waited for it: nothing of
    /// it is left to end, and its row goes once its parent does.
    Zombie,
    /// It is not the user's to end, as another user's is not.
    NotAllowed,
    /// It is the task manager itself, which is quit rather than ended, so
    /// that the terminal it has is given back as it was.
    Itself,
    /// The kernel refused it otherwise, as with no descriptor left; what
    /// it said becomes an [`std::io::Error`] to be put in words.
    Failed(Errno),
}

/// What a question about ending a process was answered.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Answer {
    /// End it.
    Yes,
    /// Leave it: also what Enter alone and Escape answer.
    #[default]
    No,
}

/// Whether a process is to be ended, asked of the user, the process held
/// meanwhile.
#[derive(Debug)]
pub struct Question {
    held: OwnedFd,
    id: Id,
    name: String,
    ending: Ending,
}

/// A question answered yes: what ends the process.
#[derive(Debug)]
pub struct Yes(Question);

impl Question {
    /// Asks whether `process` is to be ended so, holding it from now on.
    ///
    /// # Errors
    ///
    /// [`Refused::Replaced`] where its number, under `root`, now names a
    /// process started at another time, or what is read of it there is not
    /// understood; [`Refused::Gone`] where it has ended;
    /// [`Refused::Zombie`] where it has ended and not yet been waited for;
    /// [`Refused::Itself`] where it is the process asking;
    /// and [`Refused::Failed`] where it cannot be held, or what is read of
    /// it cannot be read for another reason.
    pub fn ask(root: &Path, process: &Process, ending: Ending) -> Result<Self, Refused> {
        if u32::try_from(process.id.number()) == Ok(std::process::id()) {
            return Err(Refused::Itself);
        }
        let held = pidfd_open(process.id.pid(), PidfdFlags::empty()).map_err(refused)?;
        check(root, held.as_raw_fd(), process)?;
        Ok(Self {
            held,
            id: process.id,
            name: process.name.clone(),
            ending,
        })
    }

    /// The process asked about.
    #[must_use]
    pub fn id(&self) -> Id {
        self.id
    }

    /// Its name, as the question names it.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// How it is to be ended.
    #[must_use]
    pub fn ending(&self) -> Ending {
        self.ending
    }

    /// Answers the question: what ends the process for [`Answer::Yes`],
    /// nothing for [`Answer::No`], letting the process go.
    #[must_use]
    pub fn answer(self, answer: Answer) -> Option<Yes> {
        (answer == Answer::Yes).then_some(Yes(self))
    }
}

impl Yes {
    /// Ends the process held, as the question said.
    ///
    /// # Errors
    ///
    /// [`Refused::Gone`] where it ended meanwhile, [`Refused::NotAllowed`]
    /// where it is not the user's to end, and [`Refused::Failed`] where the
    /// kernel refused it otherwise.
    pub fn end(self) -> Result<(), Refused> {
        let Self(question) = self;
        let signal = match question.ending {
            Ending::Term => Signal::TERM,
            Ending::Kill => Signal::KILL,
        };
        pidfd_send_signal(&question.held, signal).map_err(refused)
    }
}

/// Whether the process held by the descriptor `held` is `process`, as
/// what is under `root` says: its number there names a process started
/// when the row's did, which has not ended, and is the one held. What is
/// read there and not
/// understood cannot show it to be, and is refused as one that may not be.
fn check(root: &Path, held: RawFd, process: &Process) -> Result<(), Refused> {
    let proc = root.join("proc");
    let stat = proc.join(process.id.number().to_string()).join("stat");
    let stat = parse::stat(&read(&stat)?).ok_or(Refused::Replaced)?;
    if stat.start != process.id.start() {
        return Err(Refused::Replaced);
    }
    // Held and signalled, it would take the signal and stay as it is.
    if stat.state == 'Z' {
        return Err(Refused::Zombie);
    }
    // The number is the row's as `/proc` numbers the processes, which the
    // task manager's own namespace of them, where it runs in another, need
    // not: there the held process may be another.
    let fdinfo = proc.join("self/fdinfo").join(held.to_string());
    match parse::held(&read(&fdinfo)?) {
        Some(number) if number == process.id.number() => Ok(()),
        Some(-1) => Err(Refused::Gone),
        _ => Err(Refused::Replaced),
    }
}

/// What the file of `/proc` at `path` says of a process held: or
/// [`Refused::Gone`] where it cannot be read as the process has ended
/// between being held and being read, and [`Refused::Failed`] where it
/// cannot be read otherwise. An error with no number of the kernel's, which
/// reading a file does not give, is said as one of input and output.
fn read(path: &Path) -> Result<Vec<u8>, Refused> {
    fs::read(path).map_err(|error| {
        match error
            .raw_os_error()
            .map_or(Errno::IO, Errno::from_raw_os_error)
        {
            Errno::NOENT | Errno::SRCH => Refused::Gone,
            other => Refused::Failed(other),
        }
    })
}

/// What the kernel's refusal `error` says to the user.
fn refused(error: Errno) -> Refused {
    match error {
        Errno::SRCH => Refused::Gone,
        Errno::PERM => Refused::NotAllowed,
        other => Refused::Failed(other),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sleeping, signal as libc_signal};
    use std::os::unix::process::ExitStatusExt;
    use std::time::Duration;

    fn root() -> &'static Path {
        Path::new("/")
    }

    #[test]
    fn a_process_asked_and_answered_yes_is_ended_by_sigterm() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        let question = Question::ask(root(), &process, Ending::Term).unwrap();
        assert_eq!(
            (question.id(), question.name(), question.ending()),
            (process.id, "sleep", Ending::Term)
        );
        question.answer(Answer::Yes).unwrap().end().unwrap();
        assert_eq!(sleeping.ended().signal(), Some(libc_signal::TERM));
    }

    #[test]
    fn the_task_manager_itself_is_refused_before_it_is_asked_of() {
        // Its own process, as a reading sees it; asking does not signal,
        // so that were it not refused, nothing would be ended yet.
        let stat = parse::stat(&fs::read("/proc/self/stat").unwrap()).unwrap();
        let number = i32::try_from(std::process::id()).unwrap();
        let process = Process {
            id: Id::new(number, stat.start).unwrap(),
            parent: stat.parent,
            name: "omorfos-tasks".to_owned(),
            command: "omorfos-tasks".to_owned(),
            user: std::sync::Arc::from("me"),
            ticks: stat.ticks,
            threads: stat.threads,
            resident: 0,
            kernel: false,
        };
        assert_eq!(
            Question::ask(root(), &process, Ending::Term).err(),
            Some(Refused::Itself)
        );
    }

    #[test]
    fn a_process_asked_again_to_be_killed_is_ended_by_sigkill() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        Question::ask(root(), &process, Ending::Kill)
            .unwrap()
            .answer(Answer::Yes)
            .unwrap()
            .end()
            .unwrap();
        assert_eq!(sleeping.ended().signal(), Some(libc_signal::KILL));
    }

    #[test]
    fn no_and_the_answer_given_by_default_end_nothing() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        assert_eq!(Answer::default(), Answer::No);
        for answer in [Answer::No, Answer::default()] {
            let question = Question::ask(root(), &process, Ending::Kill).unwrap();
            assert!(question.answer(answer).is_none());
        }
        std::thread::sleep(Duration::from_millis(50));
        assert!(sleeping.running());
    }

    #[test]
    fn a_number_now_naming_a_process_started_at_another_time_is_refused_and_left_running() {
        let mut sleeping = Sleeping::start();
        let mut process = sleeping.process();
        process.id = Id::new(process.id.number(), process.id.start() + 1).unwrap();
        let refused = Question::ask(root(), &process, Ending::Kill).unwrap_err();
        assert_eq!(refused, Refused::Replaced);
        std::thread::sleep(Duration::from_millis(50));
        assert!(sleeping.running());
    }

    #[test]
    fn a_process_whose_start_cannot_be_read_is_taken_to_have_ended_and_left_alone() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        let elsewhere = tempfile::tempdir().unwrap();
        let refused = Question::ask(elsewhere.path(), &process, Ending::Kill).unwrap_err();
        assert_eq!(refused, Refused::Gone);
        assert!(sleeping.running());
    }

    /// A root of a test's own, in which the stat of `process` says `stat`,
    /// or, for `None`, is a directory.
    fn root_with_stat(process: &Process, stat: Option<&str>) -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        let path = root
            .path()
            .join("proc")
            .join(process.id.number().to_string())
            .join("stat");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        match stat {
            Some(stat) => fs::write(path, stat).unwrap(),
            None => fs::create_dir(path).unwrap(),
        }
        root
    }

    #[test]
    fn a_start_that_cannot_be_read_for_another_reason_than_its_end_is_said_why_and_left_alone() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        let root = root_with_stat(&process, None);
        let refused = Question::ask(root.path(), &process, Ending::Kill).unwrap_err();
        assert_eq!(refused, Refused::Failed(Errno::ISDIR));
        assert!(sleeping.running());
    }

    #[test]
    fn a_start_not_understood_cannot_be_shown_to_be_the_rows_and_is_left_alone() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        let root = root_with_stat(&process, Some("not a stat"));
        let refused = Question::ask(root.path(), &process, Ending::Kill).unwrap_err();
        assert_eq!(refused, Refused::Replaced);
        assert!(sleeping.running());
    }

    #[test]
    fn a_process_that_has_ended_and_been_waited_for_cannot_be_asked_of() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        sleeping.0.kill().unwrap();
        sleeping.0.wait().unwrap();
        // Were its number given to another process meanwhile, which the
        // kernel does only once it has handed out every other, this would
        // be refused as `Replaced`, and as surely left alone.
        let refused = Question::ask(root(), &process, Ending::Term).unwrap_err();
        assert_eq!(refused, Refused::Gone);
    }

    #[test]
    fn a_process_that_ends_between_the_question_and_the_answer_is_said_to_have() {
        let mut sleeping = Sleeping::start();
        let process = sleeping.process();
        let question = Question::ask(root(), &process, Ending::Term).unwrap();
        sleeping.0.kill().unwrap();
        sleeping.0.wait().unwrap();
        let refused = question.answer(Answer::Yes).unwrap().end().unwrap_err();
        assert_eq!(refused, Refused::Gone);
    }

    #[test]
    fn a_process_ended_and_not_yet_waited_for_is_refused_as_such() {
        let mut child = std::process::Command::new("sh")
            .args(["-c", "exit 0"])
            .spawn()
            .unwrap();
        // Waited for until it has ended, and left there, not collected.
        let pid = rustix::process::Pid::from_raw(i32::try_from(child.id()).unwrap()).unwrap();
        let options =
            rustix::process::WaitIdOptions::EXITED | rustix::process::WaitIdOptions::NOWAIT;
        rustix::process::waitid(rustix::process::WaitId::Pid(pid), options).unwrap();
        let path = format!("/proc/{}/stat", child.id());
        let ended = parse::stat(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(ended.state, 'Z');
        let process = Process {
            id: Id::new(i32::try_from(child.id()).unwrap(), ended.start).unwrap(),
            parent: ended.parent,
            name: ended.name,
            command: String::new(),
            user: std::sync::Arc::from("me"),
            ticks: ended.ticks,
            threads: 1,
            resident: 0,
            kernel: false,
        };
        let refused = Question::ask(root(), &process, Ending::Kill).unwrap_err();
        child.wait().unwrap();
        assert_eq!(refused, Refused::Zombie);
    }

    /// A root of a test's own, in which process 42, started at 1000, is
    /// sleeping, and the descriptor 5 of the reader, if `fdinfo` says, holds
    /// a process `fdinfo` names.
    fn root_holding(fdinfo: Option<&str>) -> (tempfile::TempDir, Process) {
        let process = Process {
            id: Id::new(42, 1000).unwrap(),
            parent: 1,
            name: "sleep".to_owned(),
            command: "sleep 30".to_owned(),
            user: std::sync::Arc::from("me"),
            ticks: 3,
            threads: 1,
            resident: 0,
            kernel: false,
        };
        let stat = "42 (sleep) S 1 42 42 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 1000 0 0\n";
        let root = root_with_stat(&process, Some(stat));
        let fdinfo_of = root.path().join("proc/self/fdinfo");
        fs::create_dir_all(&fdinfo_of).unwrap();
        if let Some(fdinfo) = fdinfo {
            fs::write(fdinfo_of.join("5"), fdinfo).unwrap();
        }
        (root, process)
    }

    #[test]
    fn a_process_held_is_the_rows_only_where_proc_numbers_it_so() {
        let (root, process) = root_holding(Some("pos:\t0\nPid:\t42\n"));
        assert_eq!(check(root.path(), 5, &process), Ok(()));
    }

    #[test]
    fn a_process_held_that_proc_numbers_otherwise_is_refused_as_another() {
        // Numbered otherwise, or not at all in what `/proc` sees, as where
        // the task manager runs in a namespace of processes of its own.
        for fdinfo in ["Pid:\t43\n", "Pid:\t0\n", "pos:\t0\n"] {
            let (root, process) = root_holding(Some(fdinfo));
            assert_eq!(
                check(root.path(), 5, &process),
                Err(Refused::Replaced),
                "{fdinfo:?}"
            );
        }
    }

    #[test]
    fn a_process_held_that_has_ended_and_been_waited_for_is_said_to_have() {
        let (root, process) = root_holding(Some("Pid:\t-1\n"));
        assert_eq!(check(root.path(), 5, &process), Err(Refused::Gone));
        let (root, process) = root_holding(None);
        assert_eq!(check(root.path(), 5, &process), Err(Refused::Gone));
    }

    #[test]
    fn what_the_kernel_refuses_is_told_apart() {
        assert_eq!(refused(Errno::SRCH), Refused::Gone);
        assert_eq!(refused(Errno::PERM), Refused::NotAllowed);
        assert_eq!(refused(Errno::MFILE), Refused::Failed(Errno::MFILE));
    }
}
