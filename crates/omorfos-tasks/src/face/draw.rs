//! What the face shows, as lines: a head of what the machine is doing, the
//! table of processes, what has just happened, and a foot of what the keys
//! do. Every line is cut to the terminal's width, and there are no more of
//! them than it has rows; but what asks and what has just happened are
//! broken into words over as many lines as they take, so that nothing of
//! them is cut, the key that answers least of all.

use omorfos_i18n::{Value, Words};

use super::format::{Side, bytes, cut, fit, percent, width, wrapped};
use super::{END, Face, Mode, NO, YES};
use crate::end::Ending;
use crate::model::{Column, Order};
use crate::screen::{Line, Size, Style};
use crate::watch::{Keys, Said};

mod head;

/// How many sensors' heat is shown, the hottest first.
const HOTTEST: usize = 3;

/// The columns of the table, each by the message that heads it, as wide as
/// what it holds is in columns of the terminal, and the side it keeps to;
/// but the command line, which takes what is left. Each is widened to its
/// head and the sign of the order, wherever that is.
const COLUMNS: [(Column, &str, usize, Side); 5] = [
    (Column::Number, "column-number", 7, Side::Right),
    (Column::User, "column-user", 9, Side::Left),
    (Column::Processor, "column-processor", 10, Side::Right),
    (Column::Memory, "column-memory", 9, Side::Right),
    (Column::Name, "column-name", 15, Side::Left),
];

/// The columns left out where the width cannot hold them all, the least
/// needed first, so that the name is shown.
const LEAST_NEEDED: [Column; 2] = [Column::User, Column::Number];

/// How wide the column of names is on a terminal of at least
/// [`WIDE_TERMINAL`] columns, where it leaves the command line enough: wide
/// enough for most names of programs, which the kernel cuts at 15 bytes
/// but the command line has whole.
const WIDE_NAME: usize = 20;
const WIDE_TERMINAL: usize = 100;

/// What is before each row: the sign of the chosen one, and nothing.
const CHOSEN: &str = "> ";
const UNCHOSEN: &str = "  ";

/// What stands between the columns of the table.
const GRID: &str = "  ";

/// What stands between one key and what it does and the next at the foot:
/// two spaces, as each key stands out from what it does, so that the keys
/// fit one line of a terminal 110 columns wide.
const APART: &str = "  ";

/// A column of the table as it is shown: what heads it, how wide it is,
/// and the side it keeps to.
struct Shown {
    column: Column,
    head: String,
    width: usize,
    side: Side,
}

impl Face {
    /// The lines it shows on a terminal of `size`, its words `words`, drawn
    /// in what the Linux console has where it is `console`. The head takes
    /// up to half of the rows, or more where it has not even a line for each
    /// part, so long as the table keeps its head and a row, a line parting it
    /// from the table where there is room, or an empty one where graphs are
    /// not drawn, the rows of processes what is left, and the table
    /// scrolls to keep the chosen row in view. The cursor stands where a
    /// screen reader is to follow: at the start of what has just happened,
    /// until the next key; otherwise at the start of the chosen row, or of
    /// the head of the table where none is; and at the foot, where a
    /// question is asked or a search typed.
    pub(crate) fn draw(&mut self, size: Size, words: &Words, console: bool) -> Vec<Line> {
        self.found();
        let columns = usize::from(size.columns);
        let height = usize::from(size.rows);
        let browsing = matches!(self.mode, Mode::Browsing);
        let asking = matches!(self.mode, Mode::Asking(_));
        let said = self.watch.said.as_ref().map_or_else(Vec::new, |said| {
            broken(&said_line(said, words, console), columns, browsing)
        });
        let foot = self.foot(columns, words, console);
        // What was said and the question asked stay, however short the
        // terminal: the head gives way to them, leaving the head of the
        // table its line.
        let [most, longest] = room_of_head(height, said.len(), foot.len(), asking);
        let rows = most.saturating_sub(1);
        let mut lines = self.head(columns, rows, longest, words, console);
        let most = most.max(lines.len().min(longest));
        lines.truncate(most);
        if lines.len() < most {
            lines.push(self.parting(columns, console));
        }
        // The head, the head of the table, what was said and the foot.
        let taken = lines.len() + 1 + said.len() + foot.len();
        let rows = height.saturating_sub(taken);
        // Moved by a page at most of the rows a page of text could be.
        self.page = i16::try_from(rows.max(1)).unwrap_or(i16::MAX);
        let follows = browsing && said.is_empty();
        self.table(rows, columns, words, console, follows, &mut lines);
        lines.extend(said);
        lines.extend(foot);
        // Where they do not fit even so, what is above the question goes
        // before it does; otherwise what is at the foot goes first.
        let over = lines.len().saturating_sub(height);
        if asking {
            lines.drain(..over);
        } else {
            lines.truncate(height);
        }
        for line in &mut lines {
            let kept = cut(&line.text, columns).len();
            line.truncate(kept);
        }
        lines
    }

    /// Into `lines`, the table, `columns` wide, of the columns that fit: the
    /// head of its columns, in bold, the sign of the order on the column
    /// sorted by, and `rows` of processes from the first in view, which is
    /// moved to keep the chosen one in view, in reverse; each cell in its
    /// column, two spaces apart. Where `follows`, the cursor stands at the
    /// start of the chosen row, or of the head where none is.
    fn table(
        &mut self,
        rows: usize,
        columns: usize,
        words: &Words,
        console: bool,
        follows: bool,
        lines: &mut Vec<Line>,
    ) {
        let shown = layout(columns, self.watch.tasks.order(), words, console);
        let mut head = UNCHOSEN.to_owned();
        for column in &shown {
            head.push_str(&fit(&column.head, column.width, column.side));
            head.push_str(GRID);
        }
        head.push_str(&words.say("column-command", &[]));
        let mut head = Line::styled(head, Style::BOLD);
        head.cursor = (follows && self.watch.tasks.chosen_place().is_none()).then_some(0);
        lines.push(head);

        let count = self.watch.tasks.rows().len();
        if let Some(chosen) = self.watch.tasks.chosen_place() {
            if chosen < self.top {
                self.top = chosen;
            } else if chosen >= self.top + rows {
                self.top = chosen + 1 - rows;
            }
        }
        self.top = self.top.min(count.saturating_sub(rows));
        let chosen = self.watch.tasks.chosen_place();
        for (place, row) in self
            .watch
            .tasks
            .rows()
            .enumerate()
            .skip(self.top)
            .take(rows)
        {
            let process = row.process;
            let is_chosen = chosen == Some(place);
            let mut text = if is_chosen { CHOSEN } else { UNCHOSEN }.to_owned();
            for column in &shown {
                let cell = match column.column {
                    Column::Number => process.id.number().to_string(),
                    Column::User => process.user.to_string(),
                    Column::Processor => percent(words, row.processor),
                    #[expect(
                        clippy::cast_precision_loss,
                        reason = "the bytes a process holds are far fewer than a float holds \
                                  exactly"
                    )]
                    Column::Memory => bytes(words, row.memory as f64),
                    Column::Name => process.name.clone(),
                };
                // A figure cut would read as another: it is whole, or not
                // there.
                let whole = column.side == Side::Left || width(&cell) <= column.width;
                let cell = if whole { cell.as_str() } else { "" };
                text.push_str(&fit(cell, column.width, column.side));
                text.push_str(GRID);
            }
            text.push_str(&process.command);
            let style = if is_chosen {
                Style::REVERSE
            } else {
                Style::PLAIN
            };
            let mut row = Line::styled(text, style);
            row.cursor = (follows && is_chosen).then_some(0);
            lines.push(row);
        }
        if count == 0 && !self.typed.is_empty() {
            lines.push(Line::plain(
                words.say("nothing-matches", &[("typed", Value::Words(&self.typed))]),
            ));
        }
    }

    /// What parts the head from the table, `columns` wide: a line, in what
    /// the Linux console has where `console`; but where graphs are not drawn,
    /// for a screen reader or a braille display, an empty one, as a row of
    /// line characters would be read aloud as noise.
    fn parting(&self, columns: usize, console: bool) -> Line {
        if self.graphs {
            rule(columns, console)
        } else {
            Line::plain(String::new())
        }
    }

    /// The foot, in as many lines `columns` wide as it takes: where the
    /// screen is held still, a line that says so, in words over as many
    /// lines as it takes; and after it what the keys are doing.
    fn foot(&self, columns: usize, words: &Words, console: bool) -> Vec<Line> {
        let space = words.say("key-space", &[]);
        let mut lines = if self.watch.held.is_some() {
            let held = words.say("held", &[("space", Value::Words(&space))]);
            broken(&held, columns, false)
        } else {
            Vec::new()
        };
        lines.extend(self.keys(columns, words, console, &space));
        lines
    }

    /// What the keys are doing, in as many lines `columns` wide as it
    /// takes, nothing said of a key parted from it: the question being
    /// asked, in words over as many lines as it takes, the cursor at its
    /// start; what is being searched for, the cursor after it, and what
    /// Enter and Escape do to it; or what the keys do, each key standing out
    /// as a key and then what it does, plain, after what is searched for
    /// where it is kept, the key that holds the screen still called `space`.
    fn keys(&self, columns: usize, words: &Words, console: bool, space: &str) -> Vec<Line> {
        let key = |key: &str, does: &str| {
            let mut line = Line::plain(String::new());
            line.push(key, Style::KEY);
            line.push(" ", Style::PLAIN);
            line.push(&words.say(does, &[]), Style::PLAIN);
            line
        };
        let escape = words.say("key-escape", &[]);
        let enter = words.say("key-enter", &[]);
        let clear = || key(&escape, "search-clear");
        let typed = [("typed", Value::Words(&self.typed))];
        let mut said = Vec::new();
        match &self.mode {
            Mode::Asking(question) => {
                let message = match question.ending() {
                    Ending::Term => "ask-end",
                    Ending::Kill => "ask-kill",
                };
                let number = question.id().number().to_string();
                let (yes, no) = (YES.to_string(), NO.to_string());
                let asked = words.say(
                    message,
                    &[
                        ("name", Value::Words(question.name())),
                        ("number", Value::Words(&number)),
                        ("yes", Value::Words(&yes)),
                        ("no", Value::Words(&no)),
                        ("enter", Value::Words(&enter)),
                        ("escape", Value::Words(&escape)),
                    ],
                );
                return broken(&asked, columns, true);
            }
            Mode::Searching => {
                let mut searching = Line::plain(words.say("searching", &typed));
                searching.cursor = Some(searching.text.len());
                said.push(searching);
                said.push(key(&enter, "search-keep"));
                said.push(clear());
            }
            Mode::Browsing => {
                if !self.typed.is_empty() {
                    said.push(Line::plain(words.say("searched", &typed)));
                    said.push(clear());
                }
                let tab = words.say("key-tab", &[]);
                let end = END.to_string();
                let keys = [
                    (arrows(console), "foot-choose"),
                    ("/", "foot-search"),
                    (&end, "foot-end"),
                    ("c m n p u", "foot-sort"),
                    ("t", "foot-kernel"),
                    (&tab, "foot-details"),
                    ("g", "foot-graphs"),
                    (space, "foot-hold"),
                    ("q", "foot-quit"),
                ];
                said.extend(keys.map(|(name, does)| key(name, does)));
            }
        }
        wrap(said, columns)
    }
}

/// How many rows the head may take, its line under it with them, on a
/// terminal `height` rows tall, where `said` lines say what has just
/// happened and `foot` are at the foot, which a question being asked, where
/// `asking`, is: half of them, but what was said and the question asked stay
/// however short the terminal, the head giving way to them and leaving the
/// head of the table its line; and, after that, how many it may take where
/// it has not even a line for each part and what is not said: as many as
/// leave the table its head and a row, and what is at the foot.
fn room_of_head(height: usize, said: usize, foot: usize, asking: bool) -> [usize; 2] {
    let kept = said + if asking { foot } else { 0 };
    let most = (height / 2).min(height.saturating_sub(kept + 1));
    let longest = height.saturating_sub(said + foot + 2);
    [most, longest]
}

/// The columns of the table on a terminal `columns` wide, each headed in
/// `words`, the one sorted by with the sign of `order`: in what the Linux
/// console has, a space before it, where `console`. Each is as wide as what
/// it holds and as its head with the sign, wherever the sign is, so that
/// none moves as the order changes. Where the width cannot hold them all,
/// the least needed go first, so that the name is shown; and a figure that
/// does not fit whole is left out, head and all, as a figure cut would
/// read as another. The name, which comes last, is cut where it must be.
fn layout(columns: usize, order: Order, words: &Words, console: bool) -> Vec<Shown> {
    let sign = match (order.descending, console) {
        (true, false) => "▼",
        (false, false) => "▲",
        (true, true) => " v",
        (false, true) => " ^",
    };
    let mut shown: Vec<Shown> = COLUMNS
        .iter()
        .map(|&(column, message, width, side)| {
            let said = words.say(message, &[]);
            let wide = column == Column::Name && columns >= WIDE_TERMINAL;
            let width = if wide { WIDE_NAME } else { width };
            let width = width.max(self::width(&said) + self::width(sign));
            let head = if column == order.by {
                format!("{said}{sign}")
            } else {
                said
            };
            Shown {
                column,
                head,
                width,
                side,
            }
        })
        .collect();
    let needed = |shown: &[Shown]| {
        let cells: usize = shown.iter().map(|column| column.width).sum();
        CHOSEN.len() + cells + GRID.len() * shown.len().saturating_sub(1)
    };
    for least in LEAST_NEEDED {
        if needed(&shown) > columns {
            shown.retain(|column| column.column != least);
        }
    }
    let mut end = CHOSEN.len();
    shown.retain(|column| {
        let fits = column.side == Side::Left || end + column.width <= columns;
        if fits {
            end += column.width + GRID.len();
        }
        fits
    });
    shown
}

/// A line across `columns`, of box-drawing characters, or of `-` in what
/// the Linux console has where `console`: faint, as it says nothing, and
/// all of it the same, so that it is not written again while it stays.
fn rule(columns: usize, console: bool) -> Line {
    let stroke = if console { "-" } else { "─" };
    Line::styled(stroke.repeat(columns), Style::DIM)
}

/// `text` broken into words over lines `columns` wide, as [`wrapped`]
/// breaks it, the cursor at the start of the first where `cursor`.
fn broken(text: &str, columns: usize, cursor: bool) -> Vec<Line> {
    let mut lines: Vec<Line> = wrapped(text, columns)
        .into_iter()
        .map(Line::plain)
        .collect();
    for first in lines.iter_mut().take(1) {
        first.cursor = cursor.then_some(0);
    }
    lines
}

/// `said`, each kept whole, [`APART`] on lines `columns` wide: as many on
/// a line as fit, and the rest on the lines after; one too wide for a
/// line alone, alone on one.
fn wrap(said: Vec<Line>, columns: usize) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    for part in said {
        match lines.last_mut() {
            Some(line) if width(&line.text) + APART.len() + width(&part.text) <= columns => {
                line.push(APART, Style::PLAIN);
                line.append(&part);
            }
            _ => lines.push(part),
        }
    }
    lines
}

/// The arrows up and down, as the foot names them: on the Linux console,
/// whose font may not have the arrows, by the letters that do as they do.
fn arrows(console: bool) -> &'static str {
    if console { "j k" } else { "↑ ↓" }
}

/// What `said` says, in words: naming the arrows, or the letters that do
/// as they do on the console, as what chooses a process, and `e` as what
/// asks to kill one that has not ended.
fn said_line(said: &Said, words: &Words, console: bool) -> String {
    let end = END.to_string();
    let keys = Keys {
        nothing_chosen: ("nothing-chosen", arrows(console)),
        still_running: ("still-running", &end),
    };
    said.words(words, &keys)
}

#[cfg(test)]
mod tests;
