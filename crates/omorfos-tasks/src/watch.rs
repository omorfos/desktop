//! What the task manager does whatever face it is shown in (ADR 138): it
//! takes each reading, or holds it while the user reads, counts each figure
//! over the time since the reading it is counted from, asks whether a
//! process is to be ended and does as it is answered, offers `SIGKILL` for
//! one that outlived `SIGTERM`, and says what has just happened. A face
//! wraps it, and adds what is its own: its keys or its pointer, and what
//! it draws of this.

use std::io;
use std::path::PathBuf;
use std::time::Duration;

use omorfos_i18n::{Value, Words};

use crate::end::{Answer, Ending, Question, Refused, Yes};
use crate::gauges::Gauges;
use crate::model::{Choice, Column, Order, Tasks};
use crate::process::{Id, Process, Reading};
use crate::read::Units;
use crate::system::System;

/// A process, as what is said of it names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Named {
    /// Its name.
    pub(crate) name: String,
    /// Its number.
    pub(crate) number: i32,
}

impl Named {
    /// `process`, named.
    pub(crate) fn of(process: &Process) -> Self {
        Self {
            name: process.name.clone(),
            number: process.id.number(),
        }
    }
}

/// What has just happened, said until the user does something.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Said {
    /// A process was to be ended, and none was chosen.
    NothingChosen,
    /// A process was asked to end, with `SIGTERM`.
    Asked(Named),
    /// A process was killed, with `SIGKILL`.
    Killed(Named),
    /// A process asked to end had not, at the reading after.
    StillRunning(Named),
    /// The chosen process ended.
    Ended(Named),
    /// A process was not ended, and why.
    Refused(Refused, Named),
    /// The processes could not be read, and why, in English.
    Unreadable(String),
}

/// What a face says of its own way of doing what is said, as by which
/// keys: each a message and what it names, as `arrows` for the first and
/// `end` for the second.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Keys<'a> {
    /// That a process is to be chosen first, and how.
    pub(crate) nothing_chosen: (&'a str, &'a str),
    /// That a process asked to end has not, and how to have it killed.
    pub(crate) still_running: (&'a str, &'a str),
}

impl Said {
    /// What it says, in words, as `keys` has a face say what is its own.
    pub(crate) fn words(&self, words: &Words, keys: &Keys<'_>) -> String {
        let named = |message: &str, named: &Named, more: &[(&str, Value<'_>)]| {
            let number = named.number.to_string();
            let mut values = vec![
                ("name", Value::Words(&named.name)),
                ("number", Value::Words(&number)),
            ];
            values.extend_from_slice(more);
            words.say(message, &values)
        };
        match self {
            Self::NothingChosen => {
                let (message, arrows) = keys.nothing_chosen;
                words.say(message, &[("arrows", Value::Words(arrows))])
            }
            Self::Asked(process) => named("asked-to-end", process, &[]),
            Self::Killed(process) => named("killed", process, &[]),
            Self::StillRunning(process) => {
                let (message, end) = keys.still_running;
                named(message, process, &[("end", Value::Words(end))])
            }
            Self::Ended(process) => named("ended", process, &[]),
            Self::Refused(Refused::Replaced, process) => named("replaced", process, &[]),
            Self::Refused(Refused::Gone, process) => named("gone", process, &[]),
            Self::Refused(Refused::Zombie, process) => named("zombie", process, &[]),
            Self::Refused(Refused::NotAllowed, process) => named("not-allowed", process, &[]),
            Self::Refused(Refused::Itself, process) => named("itself", process, &[]),
            Self::Refused(Refused::Failed(error), process) => {
                let error = io::Error::from(*error).to_string();
                named("failed", process, &[("error", Value::Words(&error))])
            }
            Self::Unreadable(error) => words.say("unreadable", &[("error", Value::Words(error))]),
        }
    }
}

/// How long it is since each model was last given a reading: what a figure
/// counted between two readings is counted over, so that it is right where
/// a reading was not shown, as while it is held, or the processes could
/// not be read.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Since {
    /// Since the processes were last shown.
    pub(crate) processes: Duration,
    /// Since the system was last shown.
    pub(crate) system: Duration,
}

/// How long it is since the reading before, of each part of a reading, as
/// each is timed from its own start (ADR 138).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Elapsed {
    /// Since the system's figures were read.
    pub(crate) system: Duration,
    /// Since its processes were.
    pub(crate) processes: Duration,
    /// Whether reading the processes took longer than that, as one held
    /// up by a process stuck in the kernel does: their counters moved for
    /// longer than they would be counted over, and no process is given its
    /// share of the processor from it.
    pub(crate) late: bool,
}

impl From<Duration> for Elapsed {
    /// Both parts read `elapsed` after the last, on time.
    fn from(elapsed: Duration) -> Self {
        Self {
            system: elapsed,
            processes: elapsed,
            late: false,
        }
    }
}

/// The readings held still: the newest taken meanwhile, where any was, to
/// be shown once they go on.
#[derive(Debug, Default)]
pub(crate) struct Held {
    /// The newest reading taken while held, and whether its processes
    /// were read late.
    pub(crate) newest: Option<(io::Result<Reading>, System, bool)>,
}

/// A process asked to end with `SIGTERM`, and whether it has been found
/// not to have at a reading since: it is then offered `SIGKILL`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Asked {
    /// The process asked.
    pub(crate) id: Id,
    /// Whether a reading since has found it still there.
    pub(crate) lasted: bool,
}

/// The models of the processes and of the system, the readings they are
/// given, and the ending of processes: what each face of the task manager
/// wraps.
#[derive(Debug)]
pub(crate) struct Watch {
    /// The processes.
    pub(crate) tasks: Tasks,
    /// The system's figures, and their history.
    pub(crate) gauges: Gauges,
    /// What the processes are read under, which a process is checked
    /// under before it is ended.
    pub(crate) root: PathBuf,
    /// How many readings it has shown, to tell a figure counted between
    /// two readings from one the machine does not say.
    pub(crate) readings: u32,
    /// What has just happened, where anything has.
    pub(crate) said: Option<Said>,
    /// The processes asked to end with `SIGTERM` that were there at the
    /// last reading.
    pub(crate) asked: Vec<Asked>,
    /// Where the readings are held still: they go on being taken, and the
    /// newest is kept, to be shown once they go on.
    pub(crate) held: Option<Held>,
    /// How long it is since each model was last given a reading.
    pub(crate) since: Since,
}

impl Watch {
    /// Nothing read yet, of a machine of `units` whose processes are read
    /// under `root`.
    pub(crate) fn new(units: Units, root: PathBuf) -> Self {
        Self {
            tasks: Tasks::new(units),
            gauges: Gauges::new(units.page_size),
            root,
            readings: 0,
            said: None,
            asked: Vec::new(),
            held: None,
            since: Since::default(),
        }
    }

    /// Takes a reading of the processes, or why there is none, and one of
    /// the system, each part made `elapsed` after the last: shown at once,
    /// or, while held, kept, the newest in place of any before it, to be
    /// shown once it goes on. Says whether it was shown.
    pub(crate) fn take(
        &mut self,
        reading: io::Result<Reading>,
        system: System,
        elapsed: impl Into<Elapsed>,
    ) -> bool {
        let Elapsed {
            system: since_system,
            processes,
            late,
        } = elapsed.into();
        let since = &mut self.since;
        since.processes = since.processes.saturating_add(processes);
        since.system = since.system.saturating_add(since_system);
        if let Some(held) = &mut self.held {
            held.newest = Some((reading, system, late));
            false
        } else {
            self.show(reading, system, late);
            true
        }
    }

    /// Shows a reading of the processes, or why there is none, and one of
    /// the system: each figure counted between two readings over the time
    /// since the one it is counted from was shown; but no process's share
    /// of the processor where its processes were read `late`.
    fn show(&mut self, reading: io::Result<Reading>, system: System, late: bool) {
        match reading {
            Ok(reading) => {
                let chosen = self.tasks.followed().map(Named::of);
                let elapsed = std::mem::take(&mut self.since.processes);
                // No time to count over is no share, as at the first.
                let elapsed = if late { Duration::ZERO } else { elapsed };
                if self.tasks.take(reading, elapsed) == Choice::Ended {
                    self.said = chosen.map(Said::Ended);
                }
                self.follow_asked();
            }
            Err(error) => self.said = Some(Said::Unreadable(error.to_string())),
        }
        self.gauges
            .take(system, std::mem::take(&mut self.since.system));
        self.readings = self.readings.saturating_add(1);
    }

    /// Holds the readings still, or lets them go on, showing the newest
    /// taken meanwhile, where any was.
    pub(crate) fn hold(&mut self) {
        match self.held.take() {
            None => self.held = Some(Held::default()),
            Some(Held { newest }) => {
                if let Some((reading, system, late)) = newest {
                    self.show(reading, system, late);
                }
            }
        }
    }

    /// Sorts the rows by `column`: the other way where they are sorted by
    /// it already, and otherwise the most first for a figure and from A
    /// for a name or a number.
    pub(crate) fn sort_by(&mut self, column: Column) {
        let order = self.tasks.order();
        let descending = if order.by == column {
            !order.descending
        } else {
            matches!(column, Column::Processor | Column::Memory)
        };
        self.tasks.sort(Order {
            by: column,
            descending,
        });
    }

    /// Lets go of each process asked to end that has, and says of one still
    /// there at the first reading since that it has not.
    fn follow_asked(&mut self) {
        let tasks = &self.tasks;
        self.asked.retain(|asked| tasks.process(asked.id).is_some());
        for asked in self.asked.iter_mut().filter(|asked| !asked.lasted) {
            asked.lasted = true;
            let process = tasks.process(asked.id);
            self.said = process.map(|process| Said::StillRunning(Named::of(process)));
        }
    }

    /// Asks whether the chosen process is to be ended: with `SIGKILL` where
    /// it was asked to end with `SIGTERM` and had not at a reading since,
    /// and with `SIGTERM` otherwise. The question, holding the process,
    /// where it is asked; and where it is not, as none is chosen or it
    /// cannot be held, nothing, and why is said.
    pub(crate) fn ask(&mut self) -> Option<Question> {
        let Some(row) = self.tasks.chosen() else {
            self.said = Some(Said::NothingChosen);
            return None;
        };
        let process = row.process;
        let lasted = self
            .asked
            .iter()
            .any(|asked| asked.lasted && asked.id == process.id);
        let ending = if lasted { Ending::Kill } else { Ending::Term };
        match Question::ask(&self.root, process, ending) {
            Ok(question) => Some(question),
            Err(refused) => {
                self.said = Some(Said::Refused(refused, Named::of(process)));
                None
            }
        }
    }

    /// Does as `question` is answered: ends the process it holds for
    /// [`Answer::Yes`], and says so, or why it was not; and lets it go for
    /// [`Answer::No`], saying nothing.
    pub(crate) fn answer(&mut self, question: Question, answer: Answer) {
        let named = Named {
            name: question.name().to_owned(),
            number: question.id().number(),
        };
        let (id, ending) = (question.id(), question.ending());
        let Some(ended) = question.answer(answer).map(Yes::end) else {
            return;
        };
        self.said = Some(match (ended, ending) {
            (Ok(()), Ending::Term) => {
                self.asked.push(Asked { id, lasted: false });
                Said::Asked(named)
            }
            (Ok(()), Ending::Kill) => Said::Killed(named),
            (Err(refused), _) => Said::Refused(refused, named),
        });
    }
}

#[cfg(test)]
mod tests;
