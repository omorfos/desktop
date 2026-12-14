//! The task manager's face in a terminal (ADR 137): what it holds, what
//! each key and each reading does to it, and, in [`draw`], what it shows
//! of it, as lines. What it does that is not about the terminal, it has
//! its [`Watch`] do, which a window's face wraps as well (ADR 138).
//!
//! It knows nothing of the terminal: it is handed each key, decoded, and
//! each reading, and is asked for its lines at a size.

use std::cell::Cell;
use std::io;
use std::path::PathBuf;

use crate::end::{Answer, Question};
use crate::keys::Key;
use crate::model::{Column, LONGEST};
use crate::process::Reading;
use crate::read::Units;
use crate::system::System;
use crate::watch::{Elapsed, Watch};

mod draw;
/// How figures are written, which a window writes them as too.
pub(crate) mod format;

/// The keys that answer a question yes and no, and the key that asks
/// whether the chosen process is to be ended: taken here, and named from
/// here in what asks and in what is said, so that the words name the keys
/// that are taken, in every language.
const YES: char = 'y';
const NO: char = 'n';
const END: char = 'e';

/// The key that holds the screen still, and lets it go on.
const HOLD: char = ' ';

/// How many rows of a part of the whole head keep, each by its own place,
/// the most lines it has taken: those after them keep theirs together, by
/// the last place.
const PLACES: usize = 256;

/// What the program is to do after a key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Did {
    /// Go on.
    Go,
    /// Go on, a question now asked: what was typed with the key that asked
    /// it, and has not been read yet, is not to answer it unseen.
    Asked,
    /// Quit.
    Quit,
}

/// What the keys are doing.
#[derive(Debug)]
enum Mode {
    /// Choosing a row, sorting, and the rest the foot lists.
    Browsing,
    /// Typing what to search for.
    Searching,
    /// Answering whether a process is to be ended.
    Asking(Question),
}

/// Whether the rows have been found by what is typed to search for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Found {
    /// By all of it.
    Yes,
    /// Not since it was pasted to.
    NotYet,
}

/// The face in a terminal: what it watches, and what the user is doing
/// with it there.
#[derive(Debug)]
pub(crate) struct Face {
    /// The processes and the system, read, held, and ended, and what has
    /// just happened, said above the foot until the next key.
    watch: Watch,
    mode: Mode,
    /// What is searched for, as typed.
    typed: String,
    /// Whether the rows have been found by what is typed since it was last
    /// pasted to: they are found once the paste is in, as it is drawn or
    /// the next key comes, and not again for each character of it.
    found: Found,
    /// The first row in view, and how many are in view, as last drawn: a
    /// page, which Page Up and Page Down move the choice by.
    top: usize,
    page: i16,
    /// Whether the kernel's threads are among the rows.
    kernel: bool,
    /// Whether the head is shown whole, every part of the machine with its
    /// graphs, or quiet, a bar each for what gets a user out of trouble.
    whole: bool,
    /// Whether the bars and the graphs are drawn, or their figures alone,
    /// for a screen reader or a braille display.
    graphs: bool,
    /// The widest the names and the figures of the whole head have been,
    /// which their columns are kept as wide as, so that the grid does not
    /// move as a figure narrows: set as the head is drawn, and let go by Tab
    /// and where the terminal is made wider or narrower.
    widest: Cell<[usize; 2]>,
    /// The most lines each row of the whole head has taken, by the place of
    /// its part and its own among the part's rows, which it keeps, so that
    /// the head does not gain and lose a line as a figure widens and
    /// narrows: set as the head is drawn, and let go as `widest` is.
    taken: [Cell<[u8; PLACES]>; 10],
    /// The most lines each part of the whole head has needed, by its place
    /// among the parts: to say every figure it has, or its first and how
    /// many more there are; and for its devices' first rows. It keeps them,
    /// so that the head does not gain and lose a line as a count fits
    /// beside a figure and then does not, or as figures side by side fit
    /// fewer lines: set as the head is drawn, and let go as `widest` is.
    needed: [Cell<[usize; 2]>; 10],
    /// How wide the head was last drawn, in columns.
    columns: Cell<Option<usize>>,
    /// What the keys were doing when [`Face::switched`] was last asked.
    switched: Option<std::mem::Discriminant<Mode>>,
}

impl Face {
    /// Nothing read yet, of a machine of `units` whose processes are read
    /// under `root`.
    pub(crate) fn new(units: Units, root: PathBuf) -> Self {
        Self {
            watch: Watch::new(units, root),
            mode: Mode::Browsing,
            typed: String::new(),
            found: Found::Yes,
            top: 0,
            page: 1,
            kernel: false,
            whole: false,
            graphs: true,
            widest: Cell::new([0, 0]),
            taken: [const { Cell::new([0; PLACES]) }; 10],
            needed: [const { Cell::new([0; 2]) }; 10],
            columns: Cell::new(None),
            switched: None,
        }
    }

    /// Whether what the keys do has changed since this was last asked, as
    /// from choosing a row to typing a search or answering a question, or
    /// back; and the first time it is asked.
    pub(crate) fn switched(&mut self) -> bool {
        let now = std::mem::discriminant(&self.mode);
        self.switched.replace(now) != Some(now)
    }

    /// Takes a reading of the processes, or why there is none, and one of
    /// the system, each part made `elapsed` after the last: shown at once,
    /// or, while the screen is held still, kept, the newest in place of any
    /// before it, to be shown once it goes on.
    pub(crate) fn take(
        &mut self,
        reading: io::Result<Reading>,
        system: System,
        elapsed: impl Into<Elapsed>,
    ) {
        self.watch.take(reading, system, elapsed);
    }

    /// Does what `key` does. A capital letter does what its small one does,
    /// as no key is a capital, so that Caps Lock left on does not leave
    /// every key doing nothing; but in a search, where it is typed as it is.
    pub(crate) fn press(&mut self, key: Key) -> Did {
        self.watch.said = None;
        if key == Key::Interrupt {
            return Did::Quit;
        }
        if !matches!(key, Key::Pasted(_)) {
            self.found();
        }
        let key = match (&self.mode, key) {
            (Mode::Searching, key) => key,
            (_, Key::Char(character)) => Key::Char(character.to_ascii_lowercase()),
            (_, key) => key,
        };
        match std::mem::replace(&mut self.mode, Mode::Browsing) {
            Mode::Asking(question) => self.answer(question, key),
            Mode::Searching => self.search(key),
            Mode::Browsing => return self.browse(key),
        }
        Did::Go
    }

    /// Whether a question is asked, and waits for its answer.
    pub(crate) const fn asking(&self) -> bool {
        matches!(self.mode, Mode::Asking(_))
    }

    /// Answers `question` with `key`, as [`said`] has it; and nothing with
    /// any other, which leaves it asked.
    fn answer(&mut self, question: Question, key: Key) {
        match said(key) {
            // No: the question, and the process it held, are let go.
            Some(answer) => self.watch.answer(question, answer),
            None => self.mode = Mode::Asking(question),
        }
    }

    /// Does what `key` does to what is typed to search for: a character,
    /// typed or pasted, is added to it and Backspace takes the last away,
    /// the rows found by it as it is typed; Enter keeps it, and Escape lets
    /// it go. The keys that move the choice move it, and Tab, which is no
    /// character, shows the head whole or puts it away.
    fn search(&mut self, key: Key) {
        match key {
            Key::Char(character) => {
                self.push(character);
                self.find();
            }
            Key::Pasted(character) => {
                self.push(character);
                self.found = Found::NotYet;
                self.mode = Mode::Searching;
            }
            Key::Tab => {
                self.turn_head();
                self.mode = Mode::Searching;
            }
            Key::Backspace => {
                self.typed.pop();
                self.find();
            }
            Key::Enter => {}
            Key::Escape => {
                self.typed.clear();
                self.watch.tasks.search("");
            }
            other => {
                self.mode = Mode::Searching;
                self.navigate(other);
            }
        }
    }

    /// Shows the head whole, or puts it away again; and has its grid laid
    /// out anew when it is next shown, so that a figure once wide does not
    /// keep every graph narrower for good, nor a row or a part the most
    /// lines it has taken.
    fn turn_head(&mut self) {
        self.whole = !self.whole;
        self.lay_anew();
    }

    /// Lets go of what the whole head has kept of how it was laid out, the
    /// widths of its columns and the lines its rows have taken and its
    /// parts needed, so that it is laid out anew.
    fn lay_anew(&self) {
        self.widest.set([0, 0]);
        for part in &self.taken {
            part.set([0; PLACES]);
        }
        for part in &self.needed {
            part.set([0; 2]);
        }
    }

    /// Adds `character` to what is searched for, unless that already holds
    /// as many as a search takes.
    fn push(&mut self, character: char) {
        if self.typed.chars().count() < LONGEST {
            self.typed.push(character);
        }
    }

    /// Finds the rows by what was pasted, if anything has been since they
    /// were last found.
    pub(crate) fn found(&mut self) {
        if std::mem::replace(&mut self.found, Found::Yes) == Found::NotYet {
            self.watch.tasks.search(&self.typed);
        }
    }

    /// Finds the rows by what is typed, which is still being typed.
    fn find(&mut self) {
        self.watch.tasks.search(&self.typed);
        self.mode = Mode::Searching;
    }

    /// Does what `key` does while choosing a row.
    fn browse(&mut self, key: Key) -> Did {
        match key {
            Key::Char('q') => return Did::Quit,
            Key::Char('k') => self.watch.tasks.step(-1),
            Key::Char('j') => self.watch.tasks.step(1),
            Key::Char('/') => self.mode = Mode::Searching,
            Key::Escape => {
                self.typed.clear();
                self.watch.tasks.search("");
            }
            Key::Char('c') => self.watch.sort_by(Column::Processor),
            Key::Char('m') => self.watch.sort_by(Column::Memory),
            Key::Char('n') => self.watch.sort_by(Column::Name),
            Key::Char('p') => self.watch.sort_by(Column::Number),
            Key::Char('u') => self.watch.sort_by(Column::User),
            Key::Char('t') => {
                self.kernel = !self.kernel;
                self.watch.tasks.show_kernel(self.kernel);
            }
            Key::Char('g') => self.graphs = !self.graphs,
            Key::Char(HOLD) => self.watch.hold(),
            Key::Tab => self.turn_head(),
            Key::Char(END) | Key::Delete => return self.ask(),
            other => self.navigate(other),
        }
        Did::Go
    }

    /// Moves the choice as `key` does: a row with the arrows, a page of
    /// them with Page Up and Page Down, and to the first and the last with
    /// Home and End. Any other key does nothing.
    fn navigate(&mut self, key: Key) {
        let page = isize::from(self.page);
        let tasks = &mut self.watch.tasks;
        match key {
            Key::Up => tasks.step(-1),
            Key::Down => tasks.step(1),
            Key::PageUp => tasks.step(-page),
            Key::PageDown => tasks.step(page),
            Key::Home => tasks.choose(0),
            Key::End => tasks.choose(usize::MAX),
            _ => {}
        }
    }

    /// Asks whether the chosen process is to be ended, as [`Watch::ask`]
    /// does. [`Did::Asked`] where it is asked.
    fn ask(&mut self) -> Did {
        match self.watch.ask() {
            Some(question) => {
                self.mode = Mode::Asking(question);
                Did::Asked
            }
            None => Did::Go,
        }
    }
}

/// What `key` answers a question: yes with [`YES`] alone, typed, in
/// either case; no with Enter, Escape or [`NO`]; and nothing with any
/// other, nor with what is pasted.
pub(crate) fn said(key: Key) -> Option<Answer> {
    match key {
        Key::Char(character) if character.eq_ignore_ascii_case(&YES) => Some(Answer::Yes),
        Key::Char(character) if character.eq_ignore_ascii_case(&NO) => Some(Answer::No),
        Key::Enter | Key::Escape => Some(Answer::No),
        _ => None,
    }
}

#[cfg(test)]
mod tests;
