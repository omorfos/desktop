//! The model over successive readings: the figures of each process, the
//! rows in the order chosen and found by what is typed, and the row
//! chosen, which is a process and not a place (ADR 137).
//!
//! It knows nothing of files or of the clock: it is handed each reading,
//! and how long it was since the last.

use std::cmp::Ordering;
use std::time::Duration;

use crate::process::{Process, Reading};
use crate::read::Units;

/// The most rows the order held keeps out of their places (ADR 138): those
/// of processes that ended, and those that joined at the bottom. Past it,
/// the hold lets go once, the rows sorted again and the ended let go, and
/// holds on.
pub(crate) const KEPT: usize = 100;

/// The most characters a search takes, in either face: what is typed or
/// pasted past it is let go, so that a whole log pasted by mistake is not
/// searched for, nor keeps the keys behind it waiting.
pub(crate) const LONGEST: usize = 256;

/// What the rows are sorted by.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Column {
    /// Each process's share of the processor.
    Processor,
    /// The memory each holds.
    Memory,
    /// Each one's name, whatever its case.
    Name,
    /// Each one's number.
    Number,
    /// The name of the user each acts as, whatever its case.
    User,
}

/// The order of the rows: by what, and which way. Rows that are the same
/// by it are in the order of their numbers, either way, so that they keep
/// still between readings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Order {
    /// What the rows are sorted by.
    pub by: Column,
    /// Whether the most comes first.
    pub descending: bool,
}

impl Default for Order {
    /// What is busiest first: what the task manager is opened to find.
    fn default() -> Self {
        Self {
            by: Column::Processor,
            descending: true,
        }
    }
}

/// What became of the chosen row as the rows changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Choice {
    /// Its process is still among the rows, wherever they put it; or
    /// nothing was chosen.
    Kept,
    /// Its process has ended, and the row now in its place is chosen
    /// instead, if there is one.
    Ended,
    /// Its process is no longer among the rows, as a search or the kernel's
    /// threads left out leave it out, and the row now in its place is
    /// chosen instead.
    Hidden,
}

/// A row: a process and its figures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Row<'a> {
    /// The process, as the last reading saw it.
    pub process: &'a Process,
    /// Its share of the processor between the last two readings, where one
    /// is a whole core: more than one where it ran on several at once,
    /// none where the reading before did not see it.
    pub processor: f64,
    /// The bytes of memory it holds.
    pub memory: u64,
    /// Whether its process has ended, while the order was held: its row is
    /// kept, with its figures as last seen, until the order is let go.
    pub ended: bool,
}

/// The figures of a process.
#[derive(Debug, Clone, Copy)]
struct Figures {
    processor: f64,
    memory: u64,
}

/// Where the process of a row is.
#[derive(Debug, Clone, Copy)]
enum Place {
    /// Among the last reading's, at this place.
    Running(usize),
    /// Among those that ended while the order was held, at this place.
    Ended(usize),
}

/// The task manager's model: the last reading, its figures, and the rows
/// as they are shown.
#[derive(Debug)]
pub struct Tasks {
    units: Units,
    /// The last reading, its processes in the order of [`Id`](crate::Id).
    reading: Reading,
    /// The figures of each of its processes, in the same order.
    figures: Vec<Figures>,
    /// The rows shown, in order.
    shown: Vec<Place>,
    /// Whether the order of the rows is held, as while the pointer is over
    /// them (ADR 138): a reading changes the figures and not the places.
    held: bool,
    /// The processes that ended while the order was held, with their
    /// figures as last seen, whose rows are kept until it is let go.
    ended: Vec<(Process, Figures)>,
    /// How many rows have joined at the bottom while the order was held.
    joined: usize,
    /// Which processes of the last reading have a row, while the order is
    /// held: kept, so that finding those that have none allocates nothing.
    placed: Vec<bool>,
    order: Order,
    /// What is searched for, in lower case; empty for everything.
    search: String,
    /// Whether the kernel's threads are among the rows.
    kernel: bool,
    /// The chosen process, by its number and start, and the row it is in.
    chosen: Option<(crate::Id, usize)>,
    /// What is to be chosen once there are rows again, where a search left
    /// none while a row was chosen, and nothing has been chosen since.
    pending: Option<Pending>,
}

/// What is to be chosen once a search that left no rows lets some be.
#[derive(Debug, Clone, Copy)]
enum Pending {
    /// The process that was chosen, and the row it was in: chosen again
    /// once it is among the rows, as when the search is let go.
    Process(crate::Id, usize),
    /// The row a process that was chosen was in, which has ended since:
    /// the row now in its place, as for any process chosen that ends.
    Place(usize),
}

impl Tasks {
    /// No rows yet, by a machine of `units`: sorted by what is busiest, the
    /// kernel's threads left out, nothing searched for or chosen.
    #[must_use]
    pub fn new(units: Units) -> Self {
        Self {
            units,
            reading: Reading::default(),
            figures: Vec::new(),
            shown: Vec::new(),
            held: false,
            ended: Vec::new(),
            joined: 0,
            placed: Vec::new(),
            order: Order::default(),
            search: String::new(),
            kernel: false,
            chosen: None,
            pending: None,
        }
    }

    /// Takes `reading`, made `elapsed` after the last: each process's
    /// share of the processor is what it ran meanwhile. The rows are
    /// sorted again, and the chosen row follows its process; but while the
    /// order is held, each row keeps its place, a process that ended keeps
    /// its row, marked, and a new one joins at the bottom.
    pub fn take(&mut self, mut reading: Reading, elapsed: Duration) -> Choice {
        reading.processes.sort_unstable_by_key(|process| process.id);
        #[expect(
            clippy::cast_precision_loss,
            reason = "ticks a second, a few hundred at most, are exact in a float"
        )]
        let passed = elapsed.as_secs_f64() * self.units.ticks_per_second as f64;
        let last = std::mem::replace(&mut self.reading, reading).processes;
        // Before the figures they were last seen with are replaced.
        let chosen_ended = self.held && self.keep_ended(&last);
        let page_size = self.units.page_size;
        self.figures.clear();
        self.figures
            .extend(self.reading.processes.iter().map(|process| {
                let before = last
                    .binary_search_by_key(&process.id, |last| last.id)
                    .ok()
                    .and_then(|at| last.get(at));
                Figures {
                    processor: before.map_or(0.0, |before| {
                        share(process.ticks.saturating_sub(before.ticks), passed)
                    }),
                    memory: process.resident.saturating_mul(page_size),
                }
            }));
        if !self.held {
            return self.arrange();
        }
        self.join();
        // Past what it may keep, the hold lets go once, and holds on.
        let choice = if self.ended.len() + self.joined > KEPT {
            self.arrange()
        } else {
            self.follow()
        };
        if chosen_ended { Choice::Ended } else { choice }
    }

    /// Holds the order of the rows, or lets it go: while it is held, a
    /// reading changes the figures and not the places, a process that ends
    /// keeps its row, marked as ended, and a new one joins at the bottom,
    /// so that nothing moves between aiming at a row and pressing (ADR
    /// 138). Let go, the rows are sorted again and those of processes that
    /// ended leave; where the chosen one did, the row now in its place is
    /// chosen, its end said already, when it ended.
    pub fn hold_order(&mut self, held: bool) -> Choice {
        self.held = held;
        if held { Choice::Kept } else { self.arrange() }
    }

    /// Whether the order of the rows is held.
    #[must_use]
    pub fn order_held(&self) -> bool {
        self.held
    }

    /// While the order is held, keeps the row of each process shown that
    /// `last` had and the reading just taken has not, as ended, with its
    /// figures as last seen, and has the rest name their processes in the
    /// reading just taken; and says whether the chosen process ended so.
    fn keep_ended(&mut self, last: &[Process]) -> bool {
        let processes = &self.reading.processes;
        let mut chosen_ended = false;
        for place in &mut self.shown {
            let Place::Running(at) = *place else {
                continue;
            };
            let process = &last[at];
            *place = if let Ok(now) = processes.binary_search_by_key(&process.id, |now| now.id) {
                Place::Running(now)
            } else {
                chosen_ended |= self.chosen.is_some_and(|(id, _)| id == process.id);
                self.ended.push((process.clone(), self.figures[at]));
                Place::Ended(self.ended.len() - 1)
            };
        }
        chosen_ended
    }

    /// While the order is held, adds a row at the bottom for each process
    /// to be shown that has none, in the order of their numbers: one new,
    /// or one the search finds now and did not, as once it has become
    /// another program.
    fn join(&mut self) {
        let mut placed = std::mem::take(&mut self.placed);
        placed.clear();
        placed.resize(self.reading.processes.len(), false);
        for &place in &self.shown {
            if let Place::Running(at) = place {
                placed[at] = true;
            }
        }
        let mut shown = std::mem::take(&mut self.shown);
        let before = shown.len();
        shown.extend(
            (0..self.reading.processes.len())
                .filter(|&at| !placed[at] && self.shows(at))
                .map(Place::Running),
        );
        self.joined += shown.len() - before;
        self.shown = shown;
        self.placed = placed;
    }

    /// Sorts the rows by `order`; the chosen row follows its process.
    pub fn sort(&mut self, order: Order) {
        self.order = order;
        self.arrange();
    }

    /// How the rows are sorted.
    #[must_use]
    pub fn order(&self) -> Order {
        self.order
    }

    /// Shows only the processes whose name, command line or user holds
    /// `text`, whatever its case; every process for none.
    pub fn search(&mut self, text: &str) -> Choice {
        // Folded a letter at a time, as what it is looked for in is: the
        // lower case of a whole string can differ, as Greek's final sigma.
        self.search = folded(text).collect();
        self.arrange()
    }

    /// Shows the kernel's threads among the rows, or leaves them out.
    pub fn show_kernel(&mut self, shown: bool) -> Choice {
        self.kernel = shown;
        self.arrange()
    }

    /// The rows, in order.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = Row<'_>> {
        self.shown.iter().map(|&at| self.row(at))
    }

    /// The chosen row, if any is.
    #[must_use]
    pub fn chosen(&self) -> Option<Row<'_>> {
        self.chosen
            .and_then(|(_, place)| self.shown.get(place))
            .map(|&at| self.row(at))
    }

    /// The process followed: the chosen row's, or, where a search left no
    /// rows, the one that was chosen, which is to be chosen again; so that
    /// its ending is said either way.
    #[must_use]
    pub fn followed(&self) -> Option<&Process> {
        match self.pending {
            Some(Pending::Process(id, _)) => self.process(id),
            _ => self.chosen().map(|row| row.process),
        }
    }

    /// Where the chosen row is among the rows, if any is chosen.
    #[must_use]
    pub fn chosen_place(&self) -> Option<usize> {
        self.chosen.map(|(_, place)| place)
    }

    /// Process `id` as the last reading saw it, whether or not it is among
    /// the rows; or `None` where that reading did not see it.
    #[must_use]
    pub fn process(&self, id: crate::Id) -> Option<&Process> {
        let processes = &self.reading.processes;
        let at = processes.binary_search_by_key(&id, |process| process.id);
        at.ok().map(|at| &processes[at])
    }

    /// Chooses the row at `place`, or the last where there are fewer; with
    /// no rows, nothing, and what was chosen before a search left none is
    /// still to be chosen again.
    pub fn choose(&mut self, place: usize) {
        let place = place.min(self.shown.len().saturating_sub(1));
        self.chosen = self
            .shown
            .get(place)
            .map(|&at| (self.row(at).process.id, place));
        if self.chosen.is_some() {
            self.pending = None;
        }
    }

    /// Chooses the row of process `id`, wherever it is now; where it has
    /// none, as it has ended since, nothing is chosen in its place.
    pub fn choose_process(&mut self, id: crate::Id) {
        if let Some(place) = self.place_of(id) {
            self.chosen = Some((id, place));
            self.pending = None;
        }
    }

    /// Where the row of process `id` is among the rows, if it has one.
    fn place_of(&self, id: crate::Id) -> Option<usize> {
        let (processes, gone) = (&self.reading.processes, &self.ended);
        self.shown.iter().position(|&place| match place {
            Place::Running(at) => processes[at].id == id,
            Place::Ended(at) => gone[at].0.id == id,
        })
    }

    /// Chooses the row `by` rows on from the chosen one, down for more and
    /// up for less, stopping at the first and the last; with none chosen,
    /// the first.
    pub fn step(&mut self, by: isize) {
        let place = self
            .chosen
            .map_or(0, |(_, place)| place.saturating_add_signed(by));
        self.choose(place);
    }

    /// The row of the process at `place`.
    fn row(&self, place: Place) -> Row<'_> {
        let (process, &Figures { processor, memory }, ended) = match place {
            Place::Running(at) => (&self.reading.processes[at], &self.figures[at], false),
            Place::Ended(at) => {
                let (process, figures) = &self.ended[at];
                (process, figures, true)
            }
        };
        Row {
            process,
            processor,
            memory,
            ended,
        }
    }

    /// Makes the rows again from the last reading, as they are to be
    /// found and sorted, those of processes that ended while the order was
    /// held let go, and has the chosen row follow its process: where it
    /// was one of those, to the row now in its place, its end said already.
    fn arrange(&mut self) -> Choice {
        // Read before the rows are, as the places of those of processes
        // still running may be of the reading before.
        let said = self
            .chosen
            .and_then(|(_, place)| self.shown.get(place))
            .is_some_and(|place| matches!(place, Place::Ended(_)));
        self.ended.clear();
        self.joined = 0;
        let mut shown = std::mem::take(&mut self.shown);
        shown.clear();
        shown.extend(
            (0..self.reading.processes.len())
                .filter(|&at| self.shows(at))
                .map(Place::Running),
        );
        shown.sort_unstable_by(|&left, &right| self.compare(left, right));
        self.shown = shown;
        match self.follow() {
            Choice::Ended if said => Choice::Kept,
            choice => choice,
        }
    }

    /// Whether process `at` of the last reading is among the rows.
    fn shows(&self, at: usize) -> bool {
        let process = &self.reading.processes[at];
        (self.kernel || !process.kernel)
            && (self.search.is_empty()
                || [&process.name, &process.command, &*process.user]
                    .into_iter()
                    .any(|text| holds(text, &self.search)))
    }

    /// The order of the processes at `left` and `right`.
    fn compare(&self, left: Place, right: Place) -> Ordering {
        let (left, right) = (self.row(left), self.row(right));
        let (a, b) = (left.process, right.process);
        let by = match self.order.by {
            Column::Processor => left.processor.total_cmp(&right.processor),
            Column::Memory => left.memory.cmp(&right.memory),
            Column::Name => folded(&a.name).cmp(folded(&b.name)),
            Column::Number => a.id.number().cmp(&b.id.number()),
            Column::User => folded(&a.user).cmp(folded(&b.user)),
        };
        let by = if self.order.descending {
            by.reverse()
        } else {
            by
        };
        by.then_with(|| a.id.cmp(&b.id))
    }

    /// Has the chosen row follow its process into the rows as they are now,
    /// or, where it is no longer among them, puts it on the row now in its
    /// place; where a search has left no rows, it is kept, to be chosen
    /// again once it is among them, and where it ends meanwhile, its place
    /// is, for the row then in it.
    fn follow(&mut self) -> Choice {
        let processes = &self.reading.processes;
        let ended = |id| {
            processes
                .binary_search_by_key(&id, |process| process.id)
                .is_err()
        };
        match self.pending {
            Some(Pending::Process(id, was)) => {
                if let Some(now) = self.place_of(id) {
                    self.chosen = Some((id, now));
                    self.pending = None;
                    return Choice::Kept;
                }
                if ended(id) {
                    self.pending = Some(Pending::Place(was));
                    return Choice::Ended;
                }
                return Choice::Kept;
            }
            Some(Pending::Place(was)) => {
                self.choose(was);
                return Choice::Kept;
            }
            None => {}
        }
        let Some((id, was)) = self.chosen else {
            return Choice::Kept;
        };
        if let Some(now) = self.place_of(id) {
            self.chosen = Some((id, now));
            return Choice::Kept;
        }
        let ended = ended(id);
        // Kept but where a row is chosen in its place.
        self.pending = Some(if ended {
            Pending::Place(was)
        } else {
            Pending::Process(id, was)
        });
        self.choose(was);
        if ended { Choice::Ended } else { Choice::Hidden }
    }
}

/// The share of a core of `ran` ticks over `passed`, or none where no time
/// passed.
fn share(ran: u64, passed: f64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a process's ticks between two readings are far fewer than a float holds exactly"
    )]
    let ran = ran as f64;
    if passed > 0.0 { ran / passed } else { 0.0 }
}

/// `text` in lower case, as it is compared.
fn folded(text: &str) -> impl Iterator<Item = char> + '_ {
    text.chars().flat_map(char::to_lowercase)
}

/// Whether `text` holds `search`, which is in lower case already, whatever
/// the case of `text`; without making a copy of either.
fn holds(text: &str, search: &str) -> bool {
    text.char_indices().any(|(at, _)| {
        let mut rest = folded(&text[at..]);
        search.chars().all(|wanted| rest.next() == Some(wanted))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Id;
    use std::sync::Arc;

    const UNITS: Units = Units {
        ticks_per_second: 100,
        page_size: 4096,
    };

    fn process(number: i32, name: &str, ticks: u64, resident: u64, user: &str) -> Process {
        Process {
            id: Id::new(number, 1000).unwrap(),
            parent: 1,
            name: name.to_owned(),
            command: format!("/usr/bin/{name} --flag"),
            user: Arc::from(user),
            ticks,
            threads: 1,
            resident,
            kernel: false,
        }
    }

    fn reading(processes: Vec<Process>) -> Reading {
        Reading { processes }
    }

    fn names(tasks: &Tasks) -> Vec<&str> {
        tasks.rows().map(|row| row.process.name.as_str()).collect()
    }

    fn chosen(tasks: &Tasks) -> Option<&str> {
        tasks.chosen().map(|row| row.process.name.as_str())
    }

    /// Tasks that have taken `first` and then, a second later, `then`.
    fn tasks(first: Vec<Process>, then: Vec<Process>) -> Tasks {
        let mut tasks = Tasks::new(UNITS);
        tasks.take(reading(first), Duration::from_secs(1));
        tasks.take(reading(then), Duration::from_secs(1));
        tasks
    }

    #[test]
    fn the_share_of_a_process_is_the_ticks_it_ran_over_those_that_passed_and_its_memory_its_pages()
    {
        let tasks = tasks(
            vec![process(1, "a", 100, 10, "u"), process(2, "b", 0, 1, "u")],
            vec![process(1, "a", 150, 10, "u"), process(2, "b", 200, 1, "u")],
        );
        let figures: Vec<_> = tasks
            .rows()
            .map(|row| (row.process.name.as_str(), row.processor, row.memory))
            .collect();
        assert_eq!(figures, [("b", 2.0, 4096), ("a", 0.5, 40960)]);
    }

    #[test]
    fn the_share_is_over_the_time_given_between_readings() {
        let mut tasks = Tasks::new(UNITS);
        tasks.take(reading(vec![process(1, "a", 100, 1, "u")]), Duration::ZERO);
        tasks.take(
            reading(vec![process(1, "a", 150, 1, "u")]),
            Duration::from_millis(500),
        );
        assert_eq!(tasks.chosen_or_first().processor, 1.0);
    }

    #[test]
    fn no_time_between_readings_is_no_share_not_a_division_by_nothing() {
        let mut tasks = Tasks::new(UNITS);
        tasks.take(reading(vec![process(1, "a", 100, 1, "u")]), Duration::ZERO);
        tasks.take(reading(vec![process(1, "a", 150, 1, "u")]), Duration::ZERO);
        assert_eq!(tasks.chosen_or_first().processor, 0.0);
    }

    #[test]
    fn a_process_first_seen_or_given_a_number_another_had_has_no_share_yet() {
        let mut replaced = process(1, "new", 900, 1, "u");
        replaced.id = Id::new(1, 2000).unwrap();
        let tasks = tasks(
            vec![process(1, "old", 100, 1, "u")],
            vec![replaced, process(2, "born", 500, 1, "u")],
        );
        let shares: Vec<_> = tasks.rows().map(|row| row.processor).collect();
        assert_eq!(shares, [0.0, 0.0]);
    }

    #[test]
    fn a_reading_in_any_order_is_matched_with_the_last_by_process() {
        let tasks = tasks(
            vec![process(2, "b", 0, 1, "u"), process(1, "a", 0, 1, "u")],
            vec![process(2, "b", 30, 1, "u"), process(1, "a", 10, 1, "u")],
        );
        let shares: Vec<_> = tasks
            .rows()
            .map(|row| (row.process.name.as_str(), row.processor))
            .collect();
        assert_eq!(shares, [("b", 0.3), ("a", 0.1)]);
    }

    /// Five processes, each first in some order.
    fn five() -> Tasks {
        tasks(
            vec![],
            vec![
                process(5, "zsh", 0, 300, "bob"),
                process(3, "Firefox", 0, 900, "alice"),
                process(4, "bash", 0, 300, "Carol"),
                process(1, "init", 0, 50, "root"),
                process(2, "bash", 0, 100, "alice"),
            ],
        )
    }

    #[test]
    fn rows_are_sorted_by_what_is_chosen_each_way_ties_by_number() {
        let mut tasks = five();
        assert_eq!(tasks.order(), Order::default());
        assert_eq!(
            tasks.order(),
            Order {
                by: Column::Processor,
                descending: true
            }
        );
        assert_eq!(names(&tasks), ["init", "bash", "Firefox", "bash", "zsh"]);
        for (by, descending, expected) in [
            (
                Column::Name,
                false,
                ["bash", "bash", "Firefox", "init", "zsh"],
            ),
            (
                Column::Name,
                true,
                ["zsh", "init", "Firefox", "bash", "bash"],
            ),
            (
                Column::Memory,
                true,
                ["Firefox", "bash", "zsh", "bash", "init"],
            ),
            (
                Column::Memory,
                false,
                ["init", "bash", "bash", "zsh", "Firefox"],
            ),
            (
                Column::Number,
                true,
                ["zsh", "bash", "Firefox", "bash", "init"],
            ),
            (
                Column::User,
                false,
                ["bash", "Firefox", "zsh", "bash", "init"],
            ),
            (
                Column::Processor,
                false,
                ["init", "bash", "Firefox", "bash", "zsh"],
            ),
        ] {
            tasks.sort(Order { by, descending });
            assert_eq!(names(&tasks), expected, "{by:?} descending {descending}");
        }
    }

    #[test]
    fn many_rows_the_same_by_what_is_chosen_are_in_the_order_of_their_numbers_either_way() {
        // Enough rows, and few enough figures among them, that the sort
        // moves rows the same by them past each other.
        let pages = |number: i32| u64::from((number * 7).unsigned_abs() % 5);
        let many: Vec<_> = (1..=200)
            .map(|number| process(number, "same", 0, pages(number), "u"))
            .collect();
        let mut tasks = tasks(vec![], many);
        for descending in [true, false] {
            tasks.sort(Order {
                by: Column::Memory,
                descending,
            });
            let mut expected: Vec<_> = (1..=200).collect();
            expected.sort_by_key(|&number| pages(number));
            if descending {
                expected.sort_by_key(|&number| std::cmp::Reverse(pages(number)));
            }
            let numbers: Vec<_> = tasks.rows().map(|row| row.process.id.number()).collect();
            assert_eq!(numbers, expected);
        }
    }

    #[test]
    fn rows_are_found_by_name_command_line_or_user_whatever_their_case() {
        let mut tasks = five();
        tasks.sort(Order {
            by: Column::Number,
            descending: false,
        });
        tasks.search("BASH");
        assert_eq!(names(&tasks), ["bash", "bash"]);
        tasks.search("bin/fire");
        assert_eq!(names(&tasks), ["Firefox"]);
        tasks.search("aLiCe");
        assert_eq!(names(&tasks), ["bash", "Firefox"]);
        tasks.search("nothing runs so");
        assert_eq!(names(&tasks), Vec::<&str>::new());
        tasks.search("");
        assert_eq!(names(&tasks).len(), 5);
    }

    #[test]
    fn a_search_folds_case_beyond_ascii() {
        let mut tasks = tasks(vec![], vec![process(1, "ŁÓDŹ-Ünï", 0, 1, "u")]);
        tasks.search("łódź-ü");
        assert_eq!(names(&tasks), ["ŁÓDŹ-Ünï"]);
        tasks.search("ünïx");
        assert_eq!(names(&tasks), Vec::<&str>::new());
    }

    #[test]
    fn a_name_is_found_by_itself_typed_whatever_letters_end_it() {
        let mut tasks = tasks(vec![], vec![process(1, "ΟΔΟΣ", 0, 1, "u")]);
        tasks.search("ΟΔΟΣ");
        assert_eq!(names(&tasks), ["ΟΔΟΣ"]);
    }

    #[test]
    fn the_kernels_threads_are_left_out_until_asked_for() {
        let mut thread = process(3, "kworker/0:1", 0, 0, "root");
        thread.kernel = true;
        let mut tasks = tasks(vec![], vec![process(1, "init", 0, 1, "root"), thread]);
        assert_eq!(names(&tasks), ["init"]);
        tasks.show_kernel(true);
        assert_eq!(names(&tasks), ["init", "kworker/0:1"]);
        tasks.show_kernel(false);
        assert_eq!(names(&tasks), ["init"]);
    }

    #[test]
    fn the_chosen_row_is_its_process_and_follows_it_as_the_rows_are_sorted_again() {
        let mut tasks = tasks(
            vec![],
            vec![process(1, "a", 0, 1, "u"), process(2, "b", 0, 1, "u")],
        );
        tasks.sort(Order {
            by: Column::Number,
            descending: false,
        });
        tasks.choose(1);
        assert_eq!((chosen(&tasks), tasks.chosen_place()), (Some("b"), Some(1)));
        tasks.sort(Order {
            by: Column::Number,
            descending: true,
        });
        assert_eq!((chosen(&tasks), tasks.chosen_place()), (Some("b"), Some(0)));
        let followed = tasks.take(
            reading(vec![
                process(1, "a", 500, 1, "u"),
                process(2, "b", 0, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        tasks.sort(Order::default());
        assert_eq!(followed, Choice::Kept);
        assert_eq!((chosen(&tasks), tasks.chosen_place()), (Some("b"), Some(1)));
    }

    #[test]
    fn when_the_chosen_process_ends_the_row_now_in_its_place_is_chosen_and_it_is_said() {
        let mut tasks = tasks(
            vec![],
            vec![
                process(1, "a", 0, 1, "u"),
                process(2, "b", 0, 1, "u"),
                process(3, "c", 0, 1, "u"),
            ],
        );
        tasks.choose(1);
        let followed = tasks.take(
            reading(vec![process(1, "a", 0, 1, "u"), process(3, "c", 0, 1, "u")]),
            Duration::from_secs(1),
        );
        assert_eq!((followed, chosen(&tasks)), (Choice::Ended, Some("c")));
        let followed = tasks.take(
            reading(vec![process(1, "a", 0, 1, "u")]),
            Duration::from_secs(1),
        );
        assert_eq!((followed, chosen(&tasks)), (Choice::Ended, Some("a")));
        let followed = tasks.take(reading(vec![]), Duration::from_secs(1));
        assert_eq!((followed, chosen(&tasks)), (Choice::Ended, None));
        // Its place is kept for the rows to come, and its end said once.
        let mut born = process(1, "born", 0, 1, "u");
        born.id = Id::new(1, 2000).unwrap();
        let followed = tasks.take(reading(vec![born]), Duration::from_secs(1));
        assert_eq!((followed, chosen(&tasks)), (Choice::Kept, Some("born")));
    }

    #[test]
    fn a_process_given_the_chosen_ones_number_is_not_the_chosen_one() {
        let mut tasks = tasks(vec![], vec![process(1, "a", 0, 1, "u")]);
        tasks.choose(0);
        let mut after = process(1, "a", 0, 1, "u");
        after.id = Id::new(1, 5000).unwrap();
        let followed = tasks.take(reading(vec![after]), Duration::from_secs(1));
        assert_eq!(followed, Choice::Ended);
        assert_eq!(tasks.chosen().map(|row| row.process.id.start()), Some(5000));
    }

    #[test]
    fn when_a_search_hides_the_chosen_process_the_row_in_its_place_is_chosen_and_it_is_said() {
        let mut tasks = tasks(
            vec![],
            vec![process(1, "ab", 0, 1, "u"), process(2, "b", 0, 1, "u")],
        );
        tasks.choose(1);
        assert_eq!(tasks.search("ab"), Choice::Hidden);
        assert_eq!(chosen(&tasks), Some("ab"));
        assert_eq!(tasks.search(""), Choice::Kept);
        assert_eq!(chosen(&tasks), Some("ab"));
        let mut thread = process(3, "kthreadd", 0, 0, "root");
        thread.kernel = true;
        tasks.take(
            reading(vec![process(1, "ab", 0, 1, "u"), thread]),
            Duration::from_secs(1),
        );
        assert_eq!(tasks.show_kernel(true), Choice::Kept);
        tasks.choose(1);
        assert_eq!(tasks.show_kernel(false), Choice::Hidden);
        assert_eq!(chosen(&tasks), Some("ab"));
    }

    #[test]
    fn a_search_that_finds_nothing_keeps_the_chosen_process_to_be_chosen_again_once_shown() {
        let mut tasks = five();
        tasks.sort(Order {
            by: Column::Number,
            descending: false,
        });
        tasks.choose(2);
        assert_eq!(chosen(&tasks), Some("Firefox"));
        assert_eq!(tasks.search("nothing runs so"), Choice::Hidden);
        assert_eq!((chosen(&tasks), tasks.chosen_place()), (None, None));
        tasks.step(1);
        assert_eq!(tasks.chosen_place(), None, "there is nothing to choose");
        assert_eq!(tasks.search("bash"), Choice::Kept);
        assert_eq!(chosen(&tasks), None, "not shown yet");
        assert_eq!(tasks.search(""), Choice::Kept);
        assert_eq!(
            (chosen(&tasks), tasks.chosen_place()),
            (Some("Firefox"), Some(2))
        );
        // What is chosen meanwhile is chosen.
        tasks.search("nothing runs so");
        tasks.search("bash");
        tasks.step(1);
        tasks.search("");
        assert_eq!(chosen(&tasks), Some("bash"));
        assert_eq!(tasks.chosen().map(|row| row.process.id.number()), Some(2));
    }

    #[test]
    fn a_process_kept_through_a_search_that_found_nothing_ending_is_said_and_its_place_kept() {
        let mut tasks = five();
        tasks.sort(Order {
            by: Column::Number,
            descending: false,
        });
        tasks.choose(2);
        tasks.search("nothing runs so");
        assert_eq!(
            tasks.followed().map(|process| &*process.name),
            Some("Firefox")
        );
        let without_firefox = || {
            reading(vec![
                process(5, "zsh", 0, 300, "bob"),
                process(4, "bash", 0, 300, "Carol"),
                process(1, "init", 0, 50, "root"),
                process(2, "bash", 0, 100, "alice"),
            ])
        };
        assert_eq!(
            tasks.take(without_firefox(), Duration::from_secs(1)),
            Choice::Ended
        );
        assert_eq!(tasks.followed(), None);
        assert_eq!(
            tasks.take(without_firefox(), Duration::from_secs(1)),
            Choice::Kept,
            "said once"
        );
        // Let go, the row now in its place is chosen, as for any process
        // chosen that ends.
        tasks.search("");
        assert_eq!(tasks.chosen().map(|row| row.process.id.number()), Some(4));
        assert_eq!(tasks.chosen_place(), Some(2));
    }

    #[test]
    fn with_nothing_chosen_nothing_follows() {
        let mut tasks = tasks(vec![], vec![process(1, "a", 0, 1, "u")]);
        assert_eq!(chosen(&tasks), None);
        assert_eq!(tasks.chosen_place(), None);
        assert_eq!(
            tasks.take(reading(vec![]), Duration::from_secs(1)),
            Choice::Kept
        );
    }

    #[test]
    fn the_keyboard_steps_through_the_rows_and_stops_at_either_end() {
        let mut tasks = five();
        tasks.sort(Order {
            by: Column::Number,
            descending: false,
        });
        tasks.step(-1);
        assert_eq!(tasks.chosen_place(), Some(0), "nothing chosen: the first");
        tasks.step(1);
        tasks.step(1);
        assert_eq!(tasks.chosen_place(), Some(2));
        tasks.step(-10);
        assert_eq!(tasks.chosen_place(), Some(0));
        tasks.step(10);
        assert_eq!(tasks.chosen_place(), Some(4));
        tasks.choose(usize::MAX);
        assert_eq!(chosen(&tasks), Some("zsh"));
    }

    #[test]
    fn a_process_of_the_last_reading_is_found_by_its_id_whether_or_not_it_is_shown() {
        let mut tasks = five();
        let id = |number| Id::new(number, 1000).unwrap();
        tasks.search("zsh");
        assert_eq!(
            tasks.process(id(3)).map(|process| &*process.name),
            Some("Firefox")
        );
        assert_eq!(tasks.process(id(9)), None);
        assert_eq!(tasks.process(Id::new(3, 1001).unwrap()), None);
    }

    #[test]
    fn with_no_rows_nothing_can_be_chosen() {
        let mut tasks = Tasks::new(UNITS);
        tasks.choose(0);
        tasks.step(1);
        assert_eq!(tasks.chosen_place(), None);
        assert_eq!(tasks.rows().len(), 0);
    }

    /// The rows' names, and whether each one's process has ended.
    fn marked(tasks: &Tasks) -> Vec<(&str, bool)> {
        tasks
            .rows()
            .map(|row| (row.process.name.as_str(), row.ended))
            .collect()
    }

    /// Three processes, `c` the busiest and `a` the least, sorted so.
    fn three() -> Tasks {
        tasks(
            vec![
                process(1, "a", 0, 1, "u"),
                process(2, "b", 0, 1, "u"),
                process(3, "c", 0, 1, "u"),
            ],
            vec![
                process(1, "a", 10, 1, "u"),
                process(2, "b", 20, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ],
        )
    }

    #[test]
    fn while_the_order_is_held_a_reading_changes_figures_and_not_places() {
        let mut tasks = three();
        assert_eq!(names(&tasks), ["c", "b", "a"]);
        assert!(!tasks.order_held());
        tasks.hold_order(true);
        assert!(tasks.order_held());
        let choice = tasks.take(
            reading(vec![
                process(1, "a", 90, 7, "u"),
                process(2, "b", 20, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        assert_eq!(choice, Choice::Kept);
        let figures: Vec<_> = tasks
            .rows()
            .map(|row| (row.process.name.as_str(), row.processor, row.memory))
            .collect();
        assert_eq!(
            figures,
            [("c", 0.0, 4096), ("b", 0.0, 4096), ("a", 0.8, 28672)]
        );
    }

    #[test]
    fn an_ended_process_keeps_its_row_marked_until_the_hold_ends() {
        let mut tasks = three();
        tasks.hold_order(true);
        let without_b = || {
            reading(vec![
                process(1, "a", 10, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ])
        };
        tasks.take(without_b(), Duration::from_secs(1));
        tasks.take(without_b(), Duration::from_secs(1));
        assert_eq!(marked(&tasks), [("c", false), ("b", true), ("a", false)]);
        let ended = tasks.rows().nth(1).unwrap();
        assert_eq!(
            (ended.processor, ended.memory),
            (0.2, 4096),
            "its figures as last seen"
        );
        assert_eq!(
            tasks.process(Id::new(2, 1000).unwrap()),
            None,
            "not among the processes of the last reading"
        );
        assert_eq!(tasks.hold_order(false), Choice::Kept);
        assert!(!tasks.order_held());
        assert_eq!(marked(&tasks), [("a", false), ("c", false)]);
    }

    #[test]
    fn what_the_held_order_keeps_is_bounded_and_past_it_the_rows_are_sorted_and_held_again() {
        let mut tasks = three();
        tasks.hold_order(true);
        // A short-lived process at each reading: the one before ends,
        // keeping its row, and the next joins at the bottom.
        let mut longest = 0;
        let mut let_go = 0;
        for at in 0..1000_u16 {
            let mut processes = vec![
                process(1, "a", 10 + 30 * u64::from(at), 1, "u"),
                process(2, "b", 20, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ];
            processes.push(process(100 + i32::from(at), "brief", 0, 1, "u"));
            tasks.take(reading(processes), Duration::from_secs(1));
            longest = longest.max(tasks.rows().len());
            let_go += usize::from(names(&tasks).first() == Some(&"a"));
        }
        assert!(longest <= 3 + KEPT, "{longest} rows");
        assert!(longest > 3 + KEPT / 2, "kept while it may be");
        assert!(tasks.order_held(), "held still");
        // Let go once each time it was full, the busiest then sorted first,
        // and held again: `a` is first from then on.
        assert!(let_go > 0 && names(&tasks)[0] == "a", "sorted again");
        let ended = tasks.rows().filter(|row| row.ended).count();
        assert!(ended > 0, "ended rows kept again after");
    }

    #[test]
    fn a_new_process_joins_at_the_bottom_while_the_order_is_held() {
        let mut tasks = three();
        tasks.hold_order(true);
        tasks.take(
            reading(vec![
                process(5, "e", 0, 1, "u"),
                process(1, "a", 10, 1, "u"),
                process(4, "d", 0, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        tasks.take(
            reading(vec![
                process(1, "a", 10, 1, "u"),
                process(3, "c", 30, 1, "u"),
                process(4, "d", 500, 1, "u"),
                process(5, "e", 400, 1, "u"),
                process(6, "f", 0, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        assert_eq!(
            marked(&tasks),
            [
                ("c", false),
                ("b", true),
                ("a", false),
                ("d", false),
                ("e", false),
                ("f", false)
            ]
        );
    }

    #[test]
    fn a_process_found_by_the_search_only_while_the_order_is_held_joins_at_the_bottom() {
        let mut tasks = three();
        tasks.search("c");
        tasks.hold_order(true);
        let mut thread = process(4, "kthreadd-c", 0, 0, "root");
        thread.kernel = true;
        // Process 1 has become another program, of a name the search finds;
        // process 3 another it does not, and keeps its place.
        tasks.take(
            reading(vec![
                process(1, "ac", 10, 1, "u"),
                process(2, "b", 20, 1, "u"),
                process(3, "z", 900, 1, "u"),
                thread,
            ]),
            Duration::from_secs(1),
        );
        assert_eq!(names(&tasks), ["z", "ac"]);
    }

    #[test]
    fn letting_the_order_go_sorts_the_rows_again() {
        let mut tasks = three();
        tasks.hold_order(true);
        tasks.take(
            reading(vec![
                process(1, "a", 90, 1, "u"),
                process(2, "b", 20, 1, "u"),
                process(3, "c", 30, 1, "u"),
                process(4, "d", 20, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        assert_eq!(names(&tasks), ["c", "b", "a", "d"]);
        tasks.hold_order(true);
        assert_eq!(names(&tasks), ["c", "b", "a", "d"], "held twice is held");
        assert_eq!(tasks.hold_order(false), Choice::Kept);
        assert_eq!(names(&tasks), ["a", "b", "c", "d"]);
        assert_eq!(tasks.hold_order(false), Choice::Kept, "let go twice");
    }

    #[test]
    fn sorting_or_searching_while_the_order_is_held_arranges_the_rows_as_asked() {
        let mut tasks = three();
        tasks.hold_order(true);
        tasks.take(
            reading(vec![
                process(1, "a", 90, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        assert_eq!(marked(&tasks), [("c", false), ("b", true), ("a", false)]);
        tasks.search("");
        assert_eq!(marked(&tasks), [("a", false), ("c", false)]);
        assert!(tasks.order_held(), "still held for the readings to come");
        tasks.take(
            reading(vec![
                process(3, "c", 900, 1, "u"),
                process(4, "d", 0, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        assert_eq!(marked(&tasks), [("a", true), ("c", false), ("d", false)]);
    }

    #[test]
    fn the_chosen_process_ending_while_the_order_is_held_is_said_once_and_stays_chosen() {
        let mut tasks = three();
        tasks.choose(1);
        assert_eq!(chosen(&tasks), Some("b"));
        tasks.hold_order(true);
        let without_b = || {
            reading(vec![
                process(1, "a", 10, 1, "u"),
                process(3, "c", 30, 1, "u"),
            ])
        };
        assert_eq!(
            tasks.take(without_b(), Duration::from_secs(1)),
            Choice::Ended
        );
        assert_eq!(chosen(&tasks), Some("b"));
        assert_eq!(tasks.chosen().map(|row| row.ended), Some(true));
        assert_eq!(
            tasks.take(without_b(), Duration::from_secs(1)),
            Choice::Kept,
            "said once"
        );
        tasks.step(1);
        assert_eq!(chosen(&tasks), Some("a"), "the keyboard moves past it");
        tasks.step(-1);
        assert_eq!(tasks.hold_order(false), Choice::Kept, "already said");
        assert_eq!(
            (chosen(&tasks), tasks.chosen_place()),
            (Some("c"), Some(1)),
            "the row now in its place"
        );
    }

    #[test]
    fn a_chosen_process_still_running_is_followed_while_the_order_is_held() {
        let mut tasks = three();
        tasks.choose(2);
        tasks.hold_order(true);
        tasks.take(
            reading(vec![
                process(1, "a", 900, 1, "u"),
                process(2, "b", 20, 1, "u"),
            ]),
            Duration::from_secs(1),
        );
        assert_eq!((chosen(&tasks), tasks.chosen_place()), (Some("a"), Some(2)));
        assert_eq!(tasks.followed().map(|process| &*process.name), Some("a"));
        tasks.hold_order(false);
        assert_eq!((chosen(&tasks), tasks.chosen_place()), (Some("a"), Some(0)));
    }

    impl Tasks {
        /// The chosen row, or the first.
        fn chosen_or_first(&self) -> Row<'_> {
            self.chosen().or_else(|| self.rows().next()).unwrap()
        }
    }
}
