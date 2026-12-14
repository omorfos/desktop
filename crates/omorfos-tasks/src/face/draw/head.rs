//! The head: what the machine is doing, quiet unless asked for more (ADR
//! 137).
//!
//! Quiet, as it is first shown, it has what gets a user out of trouble: a
//! line each for the processor, memory and what is waiting, its name in
//! bold, then its figure, before the bar of it so that a screen reader says
//! it first, a bar across what is left of the width coloured by how full it
//! is, and beside them the load and the swap in use; and under them a line
//! naming what else there is and the key, Tab, that shows it. Where the
//! width is too little, the bars go first, then what is beside them; the
//! figures stay.
//!
//! Whole, as Tab shows it, it is one table, every row on one grid: the
//! part's name in a column of its own, then what the row is of (a device,
//! a sensor, a core, what was waited for), then its figure, whole and set
//! to the right, and then its graph, across the width that is left, from
//! the same column on every row. A device of two figures is two rows, its
//! name on the first. A graph is drawn of the last readings, the latest at
//! the right, each as a share of a most: of the whole, for a share of the
//! time; of all there is, for memory; of [`HOT`], for heat; and of the
//! most among those drawn, for a rate, which has no most of its own. Where
//! the width leaves a graph narrower than [`NARROWEST`], there are none:
//! the figures in words are what it is for.
//!
//! The head has at most the rows it is given, or more where they have not
//! even the lines each part's first figure takes and what the machine does
//! not say, and gives them in the order [`Head::whole`] says: each part a
//! line, then a line more to each part but the cores whose count of what it
//! does not show needs one, each device its first row, and only then the
//! cores the line their count needs, the devices' first rows before the
//! cores more than one (the maintainer's choice of 8 December 2026). A part
//! with fewer lines than rows keeps its first figure, then as many more as
//! fit, then how many figures are not shown, where there is room for that;
//! an interface that has moved nothing in its history is left out.
//!
//! A row too wide for one line is broken over lines, its name first and then
//! its figure, each broken into words where it is wider than a line. Each row
//! keeps the most lines it has taken since the head was last laid out anew
//! (the maintainer's rule of 8 December 2026): where it takes fewer, as a
//! disk's does when it is still again, its name and its figure stand on lines
//! of their own though they would fit one, and the lines they do not fill are
//! left empty; and nothing stands beside the last line of a row over several,
//! so that its part takes as many lines whether the row fills them or not. So
//! a row does not make the head gain and lose a line from one reading to the
//! next. What a row has taken is kept by its place among its part's rows, not
//! by the device that stands there: a device that comes to another place, as a
//! sensor does as the sensors are sorted by their heat, or one added, can take
//! a line more there, once, which the place then keeps; and a place the part
//! no longer has, as of a disk taken out, keeps nothing of it off its own
//! columns. So too each part keeps the most lines it has needed: those it
//! takes with every figure it does not show counted, the count's line with
//! them, which turn on whether the count fits beside a figure; and those its
//! devices' first rows take side by side, which turn on how wide their
//! figures are, and for the sensors on the order their heat sorts them in.
//! At every height it is given the lines it was when it needed most, as far
//! as that height reaches, and the lines it does not fill are left empty.
//! So, once each row and each part has taken its most, the head keeps its
//! length, reading after reading; but a part of more than [`PLACES`] rows,
//! those from the last place on kept together, can grow once by as many
//! lines as it has rows from that place on, as each of them is laid before
//! those after it have taken theirs. Only
//! what the user does lets go of it: the terminal made wider or narrower
//! (its height alone changes nothing of it), or Tab putting the head away.
//!
//! A part's name is in bold and its figures are not; a figure that is
//! nothing is faint, and nothing else is but the lines, which say nothing.

use std::cell::Cell;

use omorfos_i18n::{Value, Words};

use super::{HOTTEST, rule};
use crate::face::format::{
    Side, amount, bytes, figure, fill, fit, graph, peaked, percent, rate, used_of, width, wrapped,
};
use crate::face::{Face, PLACES};
use crate::gauges::{Figures, History, Ring, Track};
use crate::screen::{Colour, Line, Style};
use crate::system::{Pressure, Status};

/// How many readings the graph of a figure shows where its part is on one
/// line, as of a disk or a sensor.
const SMALL: usize = 8;

/// The fewest readings a graph of the grid, or of a core, is drawn of:
/// narrower, it would say too little to be worth its room.
const NARROWEST: usize = 8;

/// What stands between each figure and the next on a line, between each
/// device and the next, and between cores side by side: spaces, not a
/// comma, as a graph ends a figure with blanks where its latest readings
/// were none, and a comma after them would stand apart from what it ends.
const APART: &str = "   ";

/// What stands between the columns of the quiet head, and of the grid.
const GAP: &str = "  ";

/// The heat a graph of heat is drawn up to, in degrees Celsius: about where
/// a processor holds itself back.
const HOT: f64 = 100.0;

/// The narrowest a bar is drawn, its brackets with it: narrower, it would
/// say too little to be worth its room.
const BAR: usize = 10;

/// Where a bar turns yellow and where red, as a share of the whole: of a
/// share of the processor's time or of memory, from three fifths and from
/// most of it; and of the time tasks waited, which hurts sooner, from a
/// tenth and from three.
const SHARE: [f64; 2] = [0.60, 0.85];
const WAITED: [f64; 2] = [0.10, 0.30];

/// The parts of the head, by the messages that name them, in the order
/// they are shown.
const PARTS: [&str; 10] = [
    "processor",
    "cores",
    "memory",
    "swap",
    "waiting",
    "disks",
    "network",
    "heat",
    "battery",
    "graphics",
];

/// Each part, by its place among [`PARTS`].
const PROCESSOR: usize = 0;
const CORES: usize = 1;
const MEMORY: usize = 2;
const SWAP: usize = 3;
const WAITING: usize = 4;
const DISKS: usize = 5;
const NETWORK: usize = 6;
const HEAT: usize = 7;
const BATTERY: usize = 8;
const GRAPHICS: usize = 9;

/// The group each part is in, by its place among [`PARTS`]: the processor
/// and its cores; memory, swap and what is waiting; and the devices, the
/// disks, the network, the heat, the battery and the graphics card. A line
/// parts one group from the next: three groups, not a part each, as the
/// lines are the last to be given rows, and two fit where five would not.
const GROUPS: [usize; 10] = [0, 0, 1, 1, 1, 2, 2, 2, 2, 2];

/// The parts only the whole head shows, by their places among [`PARTS`],
/// and the messages that name them under the quiet head.
const MORE: [(usize, &str); 6] = [
    (CORES, "more-cores"),
    (DISKS, "more-disks"),
    (NETWORK, "more-network"),
    (HEAT, "more-heat"),
    (BATTERY, "more-battery"),
    (GRAPHICS, "more-graphics"),
];

/// Whether `value` is nothing, which its figure is faint for: nothing, not
/// near it, as a figure that rounds to it is still something.
fn nothing(value: f64) -> bool {
    value == 0.0
}

/// A figure, or words in its place: what it says, and how it stands out.
#[derive(Debug, Clone)]
struct Figure {
    text: String,
    style: Style,
}

impl Figure {
    /// Words, as `measuring...`.
    fn word(text: String) -> Self {
        Self {
            text,
            style: Style::PLAIN,
        }
    }

    /// A figure, said `text`: faint where it is `nothing`.
    fn of(text: String, nothing: bool) -> Self {
        let style = if nothing { Style::DIM } else { Style::PLAIN };
        Self { text, style }
    }
}

/// What a graph is drawn of: a history, the most its values are a share of,
/// and how it is drawn, `width` readings wide and in ASCII where told so.
#[derive(Debug, Clone, Copy)]
struct Plot<'a> {
    ring: &'a Ring,
    most: f64,
    draw: fn(&Ring, f64, usize, bool) -> String,
}

impl<'a> Plot<'a> {
    /// Of `ring`, each value as a share of `most`.
    fn share(ring: &'a Ring, most: f64) -> Self {
        Self {
            ring,
            most,
            draw: |ring, most, width, console| graph(ring.values(), most, width, console),
        }
    }

    /// Of `ring`, which has no most of its own, as a rate: each value as a
    /// share of the most among those drawn.
    fn peak(ring: &'a Ring) -> Self {
        Self {
            ring,
            most: 0.0,
            draw: |ring, _, width, console| peaked(ring.values(), width, console),
        }
    }

    /// Of `ring`, the power into a battery and out of it, below nothing:
    /// as a rate, whichever way it goes.
    fn power(ring: &'a Ring) -> Self {
        Self {
            ring,
            most: 0.0,
            draw: |ring, _, width, console| peaked(ring.values().map(f64::abs), width, console),
        }
    }

    /// The graph, `width` readings wide, in ASCII where `console`.
    fn drawn(&self, width: usize, console: bool) -> String {
        (self.draw)(self.ring, self.most, width, console)
    }
}

/// A row of the grid: what it is of, where it is of something, as a device
/// or a sensor; its figure; and what its graph is drawn of.
#[derive(Debug)]
struct Row<'a> {
    name: Option<String>,
    figure: Option<Figure>,
    plot: Option<Plot<'a>>,
}

/// A device of a part: its rows, one at least.
type Device<'a> = Vec<Row<'a>>;

/// How wide each column of the grid is, after the names of the parts: of
/// what a row is of, none where no row is of anything; of the figures; and
/// of the graphs, none where they are not drawn.
#[derive(Debug, Clone, Copy)]
struct Grid {
    name: usize,
    figure: usize,
    graph: usize,
}

impl Grid {
    /// The grid of `rows` in `room` columns, its names and figures at
    /// least as wide as `widest` says they have been, which it is set to:
    /// each column as wide as the widest of its cells, and the graphs across
    /// what is left, where `graphs` and that is [`NARROWEST`] at least. None
    /// where `room` cannot hold the names and the figures whole.
    fn of<'r>(
        rows: impl Iterator<Item = &'r Row<'r>>,
        room: usize,
        graphs: bool,
        widest: &Cell<[usize; 2]>,
    ) -> Option<Self> {
        let [name, figure] = rows.fold(widest.get(), |[name, figure], row| {
            let [named, said] = Self::widths(row);
            [name.max(named), figure.max(said)]
        });
        widest.set([name, figure]);
        let fixed = Self::fixed(name, figure);
        let graph = room.saturating_sub(fixed + GAP.len());
        let graph = if graphs && graph >= NARROWEST {
            graph
        } else {
            0
        };
        (fixed <= room).then_some(Self {
            name,
            figure,
            graph,
        })
    }

    /// How wide what `row` is of and its figure are.
    fn widths(row: &Row<'_>) -> [usize; 2] {
        let name = row.name.as_deref().map_or(0, width);
        let figure = row.figure.as_ref().map_or(0, |figure| width(&figure.text));
        [name, figure]
    }

    /// How wide a column of names `name` wide and one of figures `figure`
    /// wide are together, two spaces apart where there are names.
    fn fixed(name: usize, figure: usize) -> usize {
        let gap = if name > 0 { GAP.len() } else { 0 };
        name + gap + figure
    }

    /// `row` on the grid, in ASCII where `console`: each cell in its column
    /// two spaces from the one before, up to the last that says anything.
    fn row(self, row: &Row<'_>, console: bool) -> Line {
        let mut cells: Vec<(&str, Style, usize, Side)> = Vec::with_capacity(3);
        if self.name > 0 {
            let name = row.name.as_deref().unwrap_or_default();
            cells.push((name, Style::PLAIN, self.name, Side::Left));
        }
        let (said, style) = row
            .figure
            .as_ref()
            .map_or(("", Style::PLAIN), |figure| (&*figure.text, figure.style));
        cells.push((said, style, self.figure, Side::Right));
        let graph = row
            .plot
            .filter(|_| self.graph > 0)
            .map(|plot| plot.drawn(self.graph, console));
        if let Some(graph) = &graph {
            cells.push((graph, Style::PLAIN, self.graph, Side::Left));
        }
        // Up to the last that says anything.
        let said = cells
            .iter()
            .rposition(|cell| !cell.0.is_empty())
            .map_or(0, |last| last + 1);
        let mut line = Line::plain(String::new());
        for (at, &(text, style, width, side)) in cells.iter().enumerate().take(said) {
            if at > 0 {
                line.push(GAP, Style::PLAIN);
            }
            // Each column is as wide as the widest of its cells.
            let fill = " ".repeat(width.saturating_sub(self::width(text)));
            if side == Side::Right {
                line.push(&fill, Style::PLAIN);
            }
            line.push(text, style);
            if side == Side::Left && at + 1 < said {
                line.push(&fill, Style::PLAIN);
            }
        }
        line
    }
}

/// How the rows of a part are laid: on a grid; or, where the width cannot
/// hold the part's names and figures side by side, each row broken into
/// words over lines `room` wide, its name before its figure where both fit
/// on one, so that nothing of either is cut, and otherwise each on lines of
/// its own.
#[derive(Debug, Clone, Copy)]
enum Layout {
    Grid(Grid),
    Broken(usize),
}

impl Layout {
    /// Of `devices`, a part's, on columns of their own in `room`, where the
    /// grid of the whole head does not fit: as wide as their names and their
    /// figures, without graphs; and where even those do not fit, or a row of
    /// them has taken more than a line since the head was last laid out anew
    /// (`kept`), broken.
    fn own(devices: &[Device<'_>], room: usize, kept: bool) -> Self {
        let [name, figure] = devices
            .iter()
            .flatten()
            .map(Grid::widths)
            .fold([0, 0], |[name, figure], [named, said]| {
                [name.max(named), figure.max(said)]
            });
        if !kept && Grid::fixed(name, figure) <= room {
            Self::Grid(Grid {
                name,
                figure,
                graph: 0,
            })
        } else {
            Self::Broken(room)
        }
    }

    /// The lines of `row`, in ASCII where `console`: on a grid, one, as
    /// every row of a grid fits one; broken, as many as `kept` at least, the
    /// most it has taken since the head was last laid out anew, and where
    /// that is more than one, its name and its figure each on lines of their
    /// own, though they would fit one, and empty lines after them for those
    /// they do not fill.
    fn lines(self, row: &Row<'_>, console: bool, kept: usize) -> Vec<Line> {
        let room = match self {
            Self::Grid(grid) => return vec![grid.row(row, console)],
            Self::Broken(room) => room,
        };
        let name = row.name.as_deref().unwrap_or_default();
        let (said, style) = row
            .figure
            .as_ref()
            .map_or(("", Style::PLAIN), |figure| (&*figure.text, figure.style));
        let parts = [(name, Style::PLAIN), (said, style)];
        let parts = parts.into_iter().filter(|(text, _)| !text.is_empty());
        let mut one = Line::plain(String::new());
        for (at, (text, style)) in parts.clone().enumerate() {
            if at > 0 {
                one.push(" ", Style::PLAIN);
            }
            one.push(text, style);
        }
        if kept <= 1 && width(&one.text) <= room {
            return vec![one];
        }
        let mut lines: Vec<Line> = parts
            .flat_map(|(text, style)| {
                wrapped(text, room).into_iter().map(move |text| {
                    let mut line = Line::plain(String::new());
                    line.push(&text, style);
                    line
                })
            })
            .collect();
        // Empty for the lines it has taken and does not fill now.
        lines.resize(lines.len().max(kept), Line::plain(String::new()));
        lines
    }
}

/// `row` as one of several on a line: its name, its figure and, where
/// `graphs`, a graph of [`SMALL`] in ASCII where `console`, each a space
/// apart; and where that is wider than `room`, or the row has taken more
/// than a line since the head was last laid out anew (`kept` the most), as
/// [`Layout::Broken`] has it, over lines, so that nothing of it is cut.
fn piece(row: &Row<'_>, graphs: bool, console: bool, room: usize, kept: usize) -> Vec<Line> {
    let mut line = Line::plain(String::new());
    let mut first = true;
    let mut part = |text: &str, style: Style| {
        if !first {
            line.push(" ", Style::PLAIN);
        }
        line.push(text, style);
        first = false;
    };
    if let Some(name) = &row.name {
        part(name, Style::PLAIN);
    }
    if let Some(figure) = &row.figure {
        part(&figure.text, figure.style);
    }
    let graph = row.plot.filter(|_| graphs);
    if let Some(plot) = graph {
        part(&plot.drawn(SMALL, console), Style::PLAIN);
    }
    if kept <= 1 && width(&line.text) <= room {
        vec![line]
    } else {
        Layout::Broken(room).lines(row, console, kept)
    }
}

/// `pieces` on lines `room` wide, in order: one of a line after the one
/// before, [`APART`], where it fits, and otherwise on the next; and one of
/// several lines on lines of its own, the next on the line after its last.
/// So a row kept over lines it no longer fills, the last of them empty, is
/// followed as it was while it filled them, and its part takes as many
/// lines either way.
fn flow(pieces: &[Vec<Line>], room: usize) -> Vec<Line> {
    let mut lines: Vec<Line> = Vec::new();
    // Whether the last line is of a piece of one line, which another may
    // stand beside.
    let mut open = false;
    for piece in pieces {
        match (piece.as_slice(), lines.last_mut()) {
            ([one], Some(last))
                if open && width(&last.text) + APART.len() + width(&one.text) <= room =>
            {
                last.push(APART, Style::PLAIN);
                last.append(one);
            }
            _ => lines.extend(piece.iter().cloned()),
        }
        open = piece.len() == 1;
    }
    lines
}

/// How many figures are not shown, `left`, said by `message`: whole, as
/// `2 more not shown`, or shorter, as `2 more`.
const COUNTS: [&str; 2] = ["not-shown", "more-unnamed"];

/// `left` figures not shown, said by `message`, one of [`COUNTS`].
fn count(words: &Words, message: &str, left: usize) -> Line {
    let left = i64::try_from(left).unwrap_or(i64::MAX);
    Line::plain(words.say(message, &[("count", Value::Number(left))]))
}

/// `pieces`, a figure each, on `lines` lines `room` wide: all of them where
/// they fit; otherwise as many as fit, the first at least, and how many more
/// there are, said whole where that fits, beside them or on a line of its
/// own, and shorter where it does not, as showing a figure more matters more
/// than saying `not shown`, on the line after them where it does not fit
/// beside them. Where `lines` are fewer
/// than [`fewest`] says that takes, the first alone: a part's first figure
/// is never given up for a count, and a count that has no line is not cut
/// to a figure that reads as another.
fn fitted(pieces: &[Vec<Line>], lines: usize, room: usize, words: &Words) -> Vec<Line> {
    let all = flow(pieces, room);
    let count = pieces.len();
    if all.len() <= lines || count == 1 {
        return all;
    }
    for shown in (1..count).rev() {
        for (at, message) in COUNTS.into_iter().enumerate() {
            let mut tried = pieces[..shown].to_vec();
            tried.push(vec![self::count(words, message, count - shown)]);
            let tried = flow(&tried, room);
            // Said whole only where it fits, on a line of its own too; the
            // shorter as it is, cut only where even it is wider.
            let shortest = at + 1 == COUNTS.len();
            let fits = shortest || tried.iter().all(|line| width(&line.text) <= room);
            if tried.len() <= lines && fits {
                return tried;
            }
        }
    }
    pieces[0].clone()
}

/// The fewest lines `room` wide that [`fitted`] lays `pieces` in with
/// every figure that is not shown counted: all of them, where they take no
/// more; otherwise the first, and how many more there are, beside it or on
/// the line after it.
fn fewest(pieces: &[Vec<Line>], room: usize, words: &Words) -> usize {
    let all = flow(pieces, room).len();
    let count = pieces.len();
    if count == 1 {
        return all;
    }
    let counted = COUNTS.map(|message| {
        let first = [
            pieces[0].clone(),
            vec![self::count(words, message, count - 1)],
        ];
        flow(&first, room).len()
    });
    counted.into_iter().fold(all, usize::min)
}

/// The cores, a row each: how wide each part of a core is when they stand
/// side by side, of its number and of its figure.
struct Cores<'r, 'a> {
    rows: &'r [Device<'a>],
    number: usize,
    figure: usize,
}

impl<'r, 'a> Cores<'r, 'a> {
    /// Of `rows`, the cores, each figure as wide as `whole`, a share of
    /// the whole, is said, or as the widest is.
    fn of(rows: &'r [Device<'a>], whole: &str) -> Self {
        let cells = rows.iter().flatten();
        let number = cells
            .clone()
            .map(|row| row.name.as_deref().map_or(0, width))
            .max()
            .unwrap_or(0);
        let figure = cells
            .filter_map(|row| row.figure.as_ref())
            .map(|figure| width(&figure.text))
            .fold(width(whole), usize::max);
        Self {
            rows,
            number,
            figure,
        }
    }

    /// How wide a core is without its graph: its number, a space and its
    /// figure.
    fn bare(&self) -> usize {
        self.number + 1 + self.figure
    }

    /// How many fit side by side in `room` each `wide`, one at least.
    fn across(room: usize, wide: usize) -> usize {
        ((room + APART.len()) / (wide + APART.len())).max(1)
    }

    /// How many rows they take in `room` without their graphs, as many to
    /// a row as fit.
    fn fewest(&self, room: usize) -> usize {
        self.rows.len().div_ceil(Self::across(room, self.bare()))
    }

    /// How many rows they take in `room` with a graph each of
    /// [`NARROWEST`], where `graphs`; without them, where not.
    fn least(&self, room: usize, graphs: bool) -> usize {
        if graphs {
            let wide = self.bare() + 1 + NARROWEST;
            self.rows.len().div_ceil(Self::across(room, wide))
        } else {
            self.fewest(room)
        }
    }

    /// The cores in `rows`, as many at least as they take without their
    /// graphs ([`Cores::fewest`]), in `room`, their graphs where `graphs`,
    /// in ASCII where `console`: a row each on `grid` where there is one and
    /// as many rows; otherwise side by side, as few to a row as the rows
    /// allow, which always fit, each with a graph as wide as that leaves
    /// where it is [`NARROWEST`] at least, and otherwise without.
    fn lines(
        &self,
        rows: usize,
        room: usize,
        grid: Option<Grid>,
        graphs: bool,
        console: bool,
    ) -> Vec<Line> {
        let count = self.rows.len();
        if let Some(grid) = grid.filter(|_| rows >= count) {
            return self
                .rows
                .iter()
                .flatten()
                .map(|row| grid.row(row, console))
                .collect();
        }
        let across = count.div_ceil(rows.max(1));
        let wide = ((room + APART.len()) / across).saturating_sub(APART.len());
        let drawn = wide.saturating_sub(self.bare() + 1);
        if graphs && drawn >= NARROWEST {
            even(self.cells(Some(drawn), console), across)
        } else {
            even(self.cells(None, console), across)
        }
    }

    /// Each core as it stands beside others: its number, its figure, and
    /// its graph, `graph` wide, where there is one.
    fn cells(&self, graph: Option<usize>, console: bool) -> Vec<Line> {
        self.rows
            .iter()
            .flatten()
            .map(|row| {
                let number = row.name.as_deref().unwrap_or_default();
                let mut cell = Line::plain(fit(number, self.number, Side::Right));
                cell.push(" ", Style::PLAIN);
                let (said, style) = row
                    .figure
                    .as_ref()
                    .map_or(("", Style::PLAIN), |figure| (&*figure.text, figure.style));
                cell.push(&" ".repeat(self.figure - width(said)), Style::PLAIN);
                cell.push(said, style);
                let drawn = graph.zip(row.plot);
                if let Some((graph, plot)) = drawn {
                    cell.push(" ", Style::PLAIN);
                    cell.push(&plot.drawn(graph, console), Style::PLAIN);
                }
                cell
            })
            .collect()
    }
}

/// `cells`, `across` to a row and [`APART`], in as few rows as that takes,
/// the rows as even as they can be, so that the last is not left with one
/// alone.
fn even(cells: Vec<Line>, across: usize) -> Vec<Line> {
    let count = cells.len();
    let rows = count.div_ceil(across);
    let mut cells = cells.into_iter();
    (0..rows)
        .map(|row| {
            // The first rows take one more each of what does not part
            // evenly.
            let taken = count / rows + usize::from(row < count % rows);
            let mut line = Line::plain(String::new());
            for (at, cell) in cells.by_ref().take(taken).enumerate() {
                if at > 0 {
                    line.push(APART, Style::PLAIN);
                }
                line.append(&cell);
            }
            line
        })
        .collect()
}

/// The head as it is made.
struct Head<'a> {
    words: &'a Words,
    console: bool,
    /// Whether graphs are drawn where they fit.
    graphs: bool,
    /// How wide it is, in columns.
    columns: usize,
    /// The name of each part, and how wide their column is: as the
    /// widest, and two spaces.
    names: [String; 10],
    indent: usize,
    lines: Vec<Line>,
    /// What the machine does not say, by the messages that name it.
    absent: Vec<&'static str>,
    /// Each part that says anything, by its place among [`PARTS`], and its
    /// devices, in the order they are shown.
    parts: Vec<(usize, Vec<Device<'a>>)>,
    /// The most lines each row has taken since the head was last laid out
    /// anew, as [`Head::kept`] has them.
    taken: &'a [Cell<[u8; PLACES]>; 10],
    /// The most lines each part has needed since then, as [`Head::needs`]
    /// has them.
    needed: &'a [Cell<[usize; 2]>; 10],
}

impl<'a> Head<'a> {
    /// A head `columns` wide, with its graphs where `graphs`, the most lines
    /// each row has taken and each part needed as `face` has kept them.
    fn new(words: &'a Words, console: bool, graphs: bool, columns: usize, face: &'a Face) -> Self {
        let names = PARTS.map(|part| words.say(part, &[]));
        let indent = names.iter().map(|part| width(part)).max().unwrap_or(0) + 2;
        Self {
            words,
            console,
            graphs,
            columns,
            names,
            indent,
            lines: Vec::new(),
            absent: Vec::new(),
            parts: Vec::new(),
            taken: &face.taken,
            needed: &face.needed,
        }
    }

    /// The most lines the row at the place `at` of `part`, counted over all
    /// of its devices, has taken since the head was last laid out anew; none
    /// where it has not been drawn. A place is kept whatever device stands
    /// there, as the sensors are sorted by their heat; and the last of the
    /// [`PLACES`] is kept for every row from it on.
    fn kept(&self, part: usize, at: usize) -> usize {
        usize::from(self.taken[part].get()[at.min(PLACES - 1)])
    }

    /// `lines`, of the row at the place `at` of `part`, which then has taken
    /// as many, where that is the most it has, as [`Head::kept`] says: so
    /// that it does not take one line and then two as its figure changes.
    fn keep(&self, part: usize, at: usize, lines: Vec<Line>) -> Vec<Line> {
        let mut places = self.taken[part].get();
        let place = &mut places[at.min(PLACES - 1)];
        *place = (*place).max(u8::try_from(lines.len()).unwrap_or(u8::MAX));
        self.taken[part].set(places);
        lines
    }

    /// Whether a row of `part` at one of its first `rows` places, those it
    /// has now, has taken more than a line since the head was last laid out
    /// anew: a place it no longer has, as of a disk taken out, says nothing.
    fn broken(&self, part: usize, rows: usize) -> bool {
        let places = self.taken[part].get();
        places.iter().take(rows).any(|&lines| lines > 1)
    }

    /// What `part` needs, `[first, counted, rows]`: the lines its first
    /// figure takes, those it takes with every figure it does not show
    /// counted, and those its devices' first rows take; but the second and
    /// the third as many as it has needed at most since the head was last
    /// laid out anew, which it then has needed: so that a count that fits
    /// beside a figure at one reading and not at the next, or figures that
    /// fit fewer lines side by side, does not make the head gain and lose a
    /// line.
    fn needs(&self, part: usize, [first, counted, rows]: [usize; 3]) -> [usize; 3] {
        let [most_counted, most_rows] = self.needed[part].get();
        let [counted, rows] = [counted.max(most_counted), rows.max(most_rows)];
        self.needed[part].set([counted, rows]);
        [first, counted, rows]
    }

    /// How many columns there are after the names of the parts.
    fn room(&self) -> usize {
        self.columns.saturating_sub(self.indent)
    }

    /// Which parts say anything.
    fn shown(&self) -> [bool; 10] {
        let mut shown = [false; 10];
        for (part, _) in &self.parts {
            shown[*part] = true;
        }
        shown
    }

    /// A line of `part`, its name in bold, saying `text` after it.
    fn line(&mut self, part: usize, text: &Line) {
        let name = &self.names[part];
        let mut line = Line::plain(String::new());
        line.push(name, Style::BOLD);
        line.push(&" ".repeat(self.indent - width(name)), Style::PLAIN);
        line.append(text);
        self.lines.push(line);
    }

    /// A line of `part` for each of `rows`: the first after its name, and
    /// each after that under what the first says, but an empty one, which a
    /// row keeps where it has taken more lines than it fills, empty.
    fn rows(&mut self, part: usize, rows: &[Line]) {
        for (at, row) in rows.iter().enumerate() {
            if at == 0 {
                self.line(part, row);
            } else if row.text.is_empty() {
                self.lines.push(row.clone());
            } else {
                let mut line = Line::plain(" ".repeat(self.indent));
                line.append(row);
                self.lines.push(line);
            }
        }
    }

    /// `part`, of `devices`: where nothing is said of it, `absent` is among
    /// what the machine does not say, where it is to be told.
    fn add(&mut self, part: usize, absent: Option<&'static str>, devices: Vec<Device<'a>>) {
        if devices.is_empty() {
            self.absent.extend(absent);
        } else {
            self.parts.push((part, devices));
        }
    }

    /// Each row of `devices`, of `part`, as a figure of a line of several,
    /// as [`piece`] has it, with its graph where `graphs`.
    fn pieces(&self, part: usize, devices: &[Device<'_>], graphs: bool) -> Vec<Vec<Line>> {
        let (room, console) = (self.room(), self.console);
        let rows = devices.iter().flatten().enumerate();
        rows.map(|(at, row)| {
            let kept = self.kept(part, at);
            self.keep(part, at, piece(row, graphs, console, room, kept))
        })
        .collect()
    }

    /// A part's `devices` in `lines` lines: `tabled`, each device's rows a line each
    /// as [`Layout`] lays them, where they fit; otherwise each row a figure
    /// beside the one before, with its graph where all of them fit with
    /// theirs, and, of `pieces`, the figures without their graphs, as
    /// [`fitted`] has them where they do not. Those it does not fill are
    /// left empty, so that the part takes as many lines whichever way it is
    /// laid.
    fn laid(
        &self,
        part: &(usize, Vec<Device<'_>>),
        tabled: &[Vec<Line>],
        pieces: &[Vec<Line>],
        lines: usize,
    ) -> Vec<Line> {
        let mut laid = self.filled(part, tabled, pieces, lines);
        laid.resize(laid.len().max(lines), Line::plain(String::new()));
        laid
    }

    /// The lines [`Head::laid`] fills of the `lines` it is given.
    fn filled(
        &self,
        (part, devices): &(usize, Vec<Device<'_>>),
        tabled: &[Vec<Line>],
        pieces: &[Vec<Line>],
        lines: usize,
    ) -> Vec<Line> {
        if tabled.iter().map(Vec::len).sum::<usize>() <= lines {
            return tabled.concat();
        }
        let room = self.room();
        let drawn = flow(&self.pieces(*part, devices, self.graphs), room);
        if drawn.len() <= lines {
            return drawn;
        }
        fitted(pieces, lines, room, self.words)
    }

    /// The fewest lines [`Head::laid`] lays a part's devices in, as `tabled` and as
    /// `pieces`: its first figure, where a count would take a line more; and
    /// with every figure that is not shown counted.
    fn fewest(
        &self,
        part: &(usize, Vec<Device<'_>>),
        tabled: &[Vec<Line>],
        pieces: &[Vec<Line>],
    ) -> [usize; 2] {
        let first = self.laid(part, tabled, pieces, 1).len();
        let room = self.room();
        let counted = [
            tabled.iter().map(Vec::len).sum(),
            flow(&self.pieces(part.0, &part.1, self.graphs), room).len(),
            fewest(pieces, room, self.words),
        ];
        [
            first,
            counted.into_iter().fold(usize::MAX, usize::min).max(first),
        ]
    }

    /// Each of `parts`, each device's rows a line each, on `grid` where
    /// there is one, and otherwise on columns of the part's own, or broken
    /// where a row of it at a place it has now has taken more than a line.
    fn tabled(
        &self,
        parts: &[(usize, Vec<Device<'_>>)],
        grid: Option<Grid>,
    ) -> Vec<Vec<Vec<Line>>> {
        let (room, console) = (self.room(), self.console);
        parts
            .iter()
            .map(|&(part, ref devices)| {
                let kept = self.broken(part, devices.iter().map(Vec::len).sum());
                let layout = grid.map_or_else(|| Layout::own(devices, room, kept), Layout::Grid);
                let mut at = 0;
                let mut device = |rows: &Device<'_>| -> Vec<Line> {
                    let mut lines = Vec::new();
                    for row in rows {
                        let kept = self.kept(part, at);
                        lines.extend(self.keep(part, at, layout.lines(row, console, kept)));
                        at += 1;
                    }
                    lines
                };
                devices.iter().map(&mut device).collect()
            })
            .collect()
    }

    /// Of each of `parts`, laid as `tabled`, its figures without their
    /// graphs and what it needs, as [`Head::needs`] keeps it: the fewest
    /// lines it takes, as [`Head::fewest`] says, and those its devices'
    /// first rows take, as many as there are devices or as their figures
    /// take side by side, where that is fewer; and of the cores, at the
    /// place `cores` names, a cell each, and the fewest lines they take side
    /// by side, one, and with how many more there are.
    fn figures(
        &self,
        parts: &[(usize, Vec<Device<'_>>)],
        tabled: &[Vec<Vec<Line>>],
        cores: Option<(usize, &Cores<'_, '_>)>,
    ) -> Vec<(Vec<Vec<Line>>, [usize; 3])> {
        let room = self.room();
        let places = parts.iter().zip(tabled).enumerate();
        places
            .map(|(place, (part, tabled))| {
                if let Some((_, cores)) = cores.filter(|(at, _)| *at == place) {
                    let cells = cores.cells(None, self.console).into_iter();
                    let cells: Vec<Vec<Line>> = cells.map(|cell| vec![cell]).collect();
                    let least = [1, fewest(&cells, room, self.words), 1];
                    let needs = self.needs(part.0, least);
                    (cells, needs)
                } else {
                    let pieces = self.pieces(part.0, &part.1, false);
                    let [first, counted] = self.fewest(part, tabled, &pieces);
                    let rows = part.1.len().min(flow(&pieces, room).len());
                    let needs = self.needs(part.0, [first, counted, rows]);
                    (pieces, needs)
                }
            })
            .collect()
    }

    /// The whole head, in `rows` at most where it can be, its grid as wide as
    /// `widest` says it has been, where the width holds it, and each part on
    /// columns of its own where it does not; but a part a row of which has
    /// taken more than a line is broken, each row over as many lines as it has
    /// taken at most, as [`Head::kept`] says.
    /// Where `rows` have not even the lines each part's first figure takes,
    /// with how many more of its figures there are, and for what the machine
    /// does not say, it takes as many more as that needs, up to `longest`. The
    /// rows are given in this order: a line to each part, its first figure, and
    /// what the machine does not say; each part but the cores how many more of
    /// its figures there are, part by part, on a line of its own where that
    /// does not fit beside its first, and where there is no row for that line,
    /// the count is left out; each device its first row, part by part; the
    /// cores how many more of them there are, as the other parts' counts are
    /// (the maintainer's choice of 8 December 2026: the devices' first rows
    /// before the cores more than their line); each part all its rows, part by
    /// part, where it has them; to the cores, as many as they take without
    /// graphs, and then with a graph each of [`NARROWEST`]; a line between each
    /// group of parts, both or neither; and what is left, to the cores. Where
    /// the cores have not the rows they take without graphs, they are side by
    /// side in those they have, as many as fit, and how many more.
    fn whole(mut self, rows: usize, longest: usize, widest: &Cell<[usize; 2]>) -> Vec<Line> {
        let parts = std::mem::take(&mut self.parts);
        let room = self.room();
        let all = parts
            .iter()
            .flat_map(|(_, devices)| devices.iter().flatten());
        let grid = Grid::of(all, room, self.graphs, widest);
        let console = self.console;
        let tabled = self.tabled(&parts, grid);
        let whole = percent(self.words, 1.0);
        let at = parts.iter().position(|(part, _)| *part == CORES);
        let cores = at.map(|at| Cores::of(&parts[at].1, &whole));
        let (pieces, least): (Vec<_>, Vec<_>) = self
            .figures(&parts, &tabled, at.zip(cores.as_ref()))
            .into_iter()
            .unzip();
        let notes = self.notes();
        let [first, counted] = least
            .iter()
            .fold([notes.len(); 2], |[first, counted], [one, all, _]| {
                [first + one, counted + all]
            });
        // More than `rows` where they have not the lines each part takes
        // with its count, up to `longest`.
        let rows = rows.max(counted.min(longest));
        let spare = rows.saturating_sub(first);
        let (given, mut spare) = given(&parts, &least, &tabled, spare);
        let fewest = cores.as_ref().map_or(1, |cores| cores.fewest(room));
        let least = cores
            .as_ref()
            .map_or(1, |cores| cores.least(room, self.graphs));
        let mut cores_given = at.map_or(1, |at| given[at]);
        if fewest.saturating_sub(cores_given) <= spare {
            let wanted = if least.saturating_sub(cores_given) <= spare {
                least
            } else {
                fewest
            };
            spare -= wanted.saturating_sub(cores_given);
            cores_given = cores_given.max(wanted);
        }
        let squeezed = cores_given < fewest;
        let changes = parts
            .windows(2)
            .filter(|pair| GROUPS[pair[0].0] != GROUPS[pair[1].0])
            .count();
        let ruled = self.graphs && changes <= spare;
        if ruled {
            spare -= changes;
        }
        let mut laid: Vec<(usize, Vec<Line>)> = parts
            .iter()
            .zip(tabled)
            .zip(&pieces)
            .zip(given)
            .map(|(((part, tabled), pieces), lines)| {
                (part.0, self.laid(part, &tabled, pieces, lines))
            })
            .collect();
        if let Some((at, cores)) = at.zip(cores.as_ref()) {
            laid[at].1 = if squeezed {
                fitted(&pieces[at], cores_given + spare, room, self.words)
            } else {
                let given = (cores_given + spare).min(cores.rows.len());
                cores.lines(given, room, grid, self.graphs, console)
            };
        }
        let mut group = None;
        for (part, lines) in &laid {
            let now = GROUPS[*part];
            if ruled && group.is_some_and(|group| group != now) {
                self.lines.push(rule(self.columns, self.console));
            }
            group = Some(now);
            self.rows(*part, lines);
        }
        self.finish()
    }

    /// What the machine does not say, where it says nothing of anything,
    /// broken into words over lines as wide as the head, so that nothing of
    /// it is cut.
    fn notes(&self) -> Vec<Line> {
        if self.absent.is_empty() {
            return Vec::new();
        }
        let parts: Vec<String> = self
            .absent
            .iter()
            .map(|part| self.words.say(part, &[]))
            .collect();
        let parts = parts.join(", ");
        let said = self
            .words
            .say("not-reported", &[("parts", Value::Words(&parts))]);
        wrapped(&said, self.columns)
            .into_iter()
            .map(Line::plain)
            .collect()
    }

    /// The lines, and after them what the machine does not say.
    fn finish(mut self) -> Vec<Line> {
        let notes = self.notes();
        self.lines.extend(notes);
        self.lines
    }
}

/// The lines given to each of `parts`, of `spare` more than their first
/// figures take, `least` what each needs, as [`Head::needs`] keeps it, and
/// `tabled` its rows laid a line each; and how many are left, which the cores
/// and the lines between groups of parts are given after, in this order:
/// each part but the cores how many more of its figures there are; each
/// device its first row; the cores how many more of them there are, the
/// devices' first rows before the cores more than their line (the
/// maintainer's choice of 8 December 2026); and each part but the cores
/// all its rows.
fn given(
    parts: &[(usize, Vec<Device<'_>>)],
    least: &[[usize; 3]],
    tabled: &[Vec<Vec<Line>>],
    mut spare: usize,
) -> (Vec<usize>, usize) {
    let mut given: Vec<usize> = least.iter().map(|[first, ..]| *first).collect();
    let at = parts.iter().position(|(part, _)| *part == CORES);
    // How many more of the figures of the part at `place` there are.
    let counting = |place: usize, given: &mut [usize], spare: &mut usize| {
        let [first, counted, _] = least[place];
        let wanted = counted - first;
        if wanted <= *spare {
            given[place] = counted;
            *spare -= wanted;
        }
    };
    let others: Vec<usize> = (0..parts.len())
        .filter(|&place| parts[place].0 != CORES)
        .collect();
    // Each part but the cores how many more of its figures there are.
    for &place in &others {
        counting(place, &mut given, &mut spare);
    }
    // Each device its first row: as many rows as there are devices, or
    // as their figures take side by side, where that is fewer.
    for &place in &others {
        let [.., wanted] = least[place];
        let add = wanted.saturating_sub(given[place]).min(spare);
        given[place] += add;
        spare -= add;
    }
    // The cores how many more of them there are, after the devices'
    // first rows (the maintainer's choice of 8 December 2026).
    if let Some(at) = at {
        counting(at, &mut given, &mut spare);
    }
    // Each part all its rows, where it has them.
    for &place in &others {
        let all: usize = tabled[place].iter().map(Vec::len).sum();
        let wanted = all.saturating_sub(given[place]);
        if wanted <= spare {
            given[place] = given[place].max(all);
            spare -= wanted;
        }
    }
    (given, spare)
}

impl Face {
    /// The head, `columns` wide and in `rows` at most, in `words`, drawn
    /// in what the Linux console has where `console`: quiet, or whole where
    /// it is asked for. Every part is made first, for what the quiet one
    /// names.
    pub(super) fn head(
        &self,
        columns: usize,
        rows: usize,
        longest: usize,
        words: &Words,
        console: bool,
    ) -> Vec<Line> {
        // Made wider or narrower, it is laid out anew: what was kept for
        // the width before is let go. A change of height alone keeps it.
        if self.columns.replace(Some(columns)) != Some(columns) {
            self.lay_anew();
        }
        // Nothing is said yet, nor is anything missing.
        if self.watch.readings == 0 {
            return vec![Line::plain(words.say("reading", &[]))];
        }
        let mut head = Head::new(words, console, self.graphs, columns, self);
        self.made(&mut head);
        if self.whole {
            head.whole(rows, longest, &self.widest)
        } else {
            let mut quiet = Head::new(words, console, self.graphs, columns, self);
            self.quiet(&mut quiet, head.shown());
            quiet.finish()
        }
    }

    /// Into `head`, every part of the machine.
    fn made<'a>(&'a self, head: &mut Head<'a>) {
        let figures = self.watch.gauges.figures();
        let history = self.watch.gauges.history();
        // What is counted between two readings is not yet there at the
        // first, and is not missing.
        let counted = self.watch.readings > 1;
        processor(head, figures, history, counted);
        cores(head, figures, history);
        memory(head, figures, history);
        waiting(head, figures, history);
        traffic(head, figures, history, counted);
        heat(head, figures, history);
        batteries(head, figures, history);
        cards(head, figures, history);
    }

    /// Into `head`, the quiet head: a bar each for the processor, memory
    /// and what is waiting, and the line that names which of the parts of
    /// the whole head that are `shown` there are.
    fn quiet(&self, head: &mut Head<'_>, shown: [bool; 10]) {
        let words = head.words;
        let figures = self.watch.gauges.figures();
        let counted = self.watch.readings > 1;
        let busy = figures.processor.as_ref();
        if busy.is_none() && counted {
            head.absent.push("absent-processor");
        }
        let load = figures.load.map(|load| {
            let one = figure(load.one);
            let said = words.say("load-now", &[("one", Value::Words(&one))]);
            Figure::of(said, nothing(load.one))
        });
        if load.is_none() {
            head.absent.push("absent-load");
        }
        let processor = Gauge {
            part: PROCESSOR,
            figure: busy
                .map(|busy| Figure::of(percent(words, busy.all), nothing(busy.all)))
                .or_else(|| (!counted).then(|| Figure::word(words.say("measuring", &[])))),
            share: busy.map(|busy| (busy.all, SHARE)),
            beside: load,
        };
        let swap = figures.swap.map(|swap| {
            #[expect(
                clippy::cast_precision_loss,
                reason = "a machine's bytes of memory are far fewer than a float holds exactly"
            )]
            let used = bytes(words, swap.used as f64);
            let said = words.say("swap-used", &[("used", Value::Words(&used))]);
            Figure::of(said, swap.used == 0)
        });
        if figures.memory.is_none() {
            head.absent.push("absent-memory");
        }
        if swap.is_none() {
            head.absent.push("absent-swap");
        }
        let memory = Gauge {
            part: MEMORY,
            figure: figures
                .memory
                .map(|memory| Figure::of(used_of(words, "used-of", memory), memory.used == 0)),
            share: figures.memory.map(|memory| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a machine's bytes of memory are far fewer than a float holds \
                              exactly"
                )]
                let share = memory.used as f64 / memory.total as f64;
                (share, SHARE)
            }),
            beside: swap,
        };
        let pressure = &figures.pressure;
        let most = [
            ("waiting-processor", pressure.processor),
            ("waiting-memory", pressure.memory),
            ("waiting-io-short", pressure.io),
        ]
        .into_iter()
        .filter_map(|(message, pressure)| pressure.map(|pressure| (message, pressure)))
        .max_by(|(_, a), (_, b)| a.some.total_cmp(&b.some));
        if most.is_none() {
            head.absent.push("absent-pressure");
        }
        let waiting = Gauge {
            part: WAITING,
            figure: most.map(|(message, Pressure { some, .. })| {
                let said = format!("{} {}", words.say(message, &[]), percent(words, some));
                Figure::of(said, nothing(some))
            }),
            share: most.map(|(_, pressure)| (pressure.some, WAITED)),
            beside: None,
        };
        bars(head, &[processor, memory, waiting]);
        more(head, shown);
    }
}

/// A part of the quiet head: its figure, the share of the whole that its
/// bar is filled to and where its colours change, and what is beside it.
struct Gauge {
    part: usize,
    figure: Option<Figure>,
    share: Option<(f64, [f64; 2])>,
    beside: Option<Figure>,
}

/// Into `head`, a line for each of `gauges` that says anything: its
/// figure, in a column as wide as the widest, then its bar, across what
/// the column of what is beside them leaves; and what is beside it. Where
/// the width leaves a bar too narrow, or none is wanted, there are none;
/// and where what is beside them does not fit even so, it is left out.
fn bars(head: &mut Head<'_>, gauges: &[Gauge]) {
    let widest = |cells: &mut dyn Iterator<Item = &Figure>| {
        cells.map(|cell| width(&cell.text)).max().unwrap_or(0)
    };
    let figures = widest(&mut gauges.iter().filter_map(|gauge| gauge.figure.as_ref()));
    let besides = widest(&mut gauges.iter().filter_map(|gauge| gauge.beside.as_ref()));
    let room = head.room().saturating_sub(figures + GAP.len());
    // What is beside the bars stands a gap after them, where there is any.
    let beside_room = if besides > 0 { GAP.len() + besides } else { 0 };
    let bar = room.saturating_sub(beside_room);
    let drawn = head.graphs && bar >= BAR;
    let beside_fits = besides <= room;
    for gauge in gauges {
        let beside = gauge.beside.as_ref().filter(|_| beside_fits);
        if gauge.figure.is_none() && beside.is_none() {
            continue;
        }
        // Each column is filled out to its width but the last.
        let mut columns = vec![(styled(gauge.figure.as_ref()), figures)];
        if drawn && (gauge.share.is_some() || beside.is_some()) {
            let bar_line = match gauge.share {
                Some((share, steps)) => bar_of(share, bar, steps, head.console),
                None => Line::plain(String::new()),
            };
            columns.push((bar_line, bar));
        }
        columns.extend(beside.map(|beside| (styled(Some(beside)), besides)));
        let last = columns.len() - 1;
        let mut line = Line::plain(String::new());
        for (at, (column, width)) in columns.into_iter().enumerate() {
            let fill = width.saturating_sub(self::width(&column.text));
            line.append(&column);
            if at < last {
                line.push(&" ".repeat(fill), Style::PLAIN);
                line.push(GAP, Style::PLAIN);
            }
        }
        head.line(gauge.part, &line);
    }
}

/// What `cell` says, in its style; nothing where there is none.
fn styled(cell: Option<&Figure>) -> Line {
    let mut line = Line::plain(String::new());
    if let Some(cell) = cell {
        line.push(&cell.text, cell.style);
    }
    line
}

/// A bar `width` wide, its brackets with it, filled to `share` of it, in
/// green, then yellow and then red from each of `steps`, and in ASCII on
/// the console, for `console`.
fn bar_of(share: f64, width: usize, steps: [f64; 2], console: bool) -> Line {
    let inner = width - 2;
    let filled = fill(share, inner, console);
    let colour = match steps {
        [_, red] if share >= red => Colour::Red,
        [yellow, _] if share >= yellow => Colour::Yellow,
        _ => Colour::Green,
    };
    let mut line = Line::plain("[".to_owned());
    line.push(&filled, Style::coloured(colour));
    line.push(&" ".repeat(inner - self::width(&filled)), Style::PLAIN);
    line.push("]", Style::PLAIN);
    line
}

/// Into `head`, the line that names the parts of the whole head that are
/// `shown` in it, after the key that shows them, standing out as a key: as
/// many as fit, and how many more there are where they do not all, so that
/// none is left out unsaid; the first, at least, cut where not even it
/// fits.
fn more(head: &mut Head<'_>, shown: [bool; 10]) {
    let words = head.words;
    let parts: Vec<String> = MORE
        .iter()
        .filter(|(part, _)| shown[*part])
        .map(|(_, message)| words.say(message, &[]))
        .collect();
    if parts.is_empty() {
        return;
    }
    let line = |count: usize| {
        let mut line = Line::plain(String::new());
        line.push(&words.say("key-tab", &[]), Style::KEY);
        let mut named = parts[..count].to_vec();
        let unnamed = i64::try_from(parts.len() - count).unwrap_or(i64::MAX);
        if unnamed > 0 {
            named.push(words.say("more-unnamed", &[("count", Value::Number(unnamed))]));
        }
        let parts = named.join(", ");
        let said = words.say("more", &[("parts", Value::Words(&parts))]);
        line.push(" ", Style::PLAIN);
        line.push(&said, Style::PLAIN);
        line
    };
    let fits = (1..=parts.len())
        .rev()
        .find(|&count| width(&line(count).text) <= head.columns)
        .unwrap_or(1);
    head.lines.push(line(fits));
}

/// How busy the processor is, and on a row of its own, the load.
fn processor<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History, counted: bool) {
    let words = head.words;
    let busy = figures.processor.as_ref();
    if busy.is_none() && counted {
        head.absent.push("absent-processor");
    }
    if figures.load.is_none() {
        head.absent.push("absent-load");
    }
    let busy = busy
        .map(|busy| Row {
            name: None,
            figure: Some(Figure::of(percent(words, busy.all), nothing(busy.all))),
            plot: Some(Plot::share(&history.processor, 1.0)),
        })
        .or_else(|| {
            (!counted).then(|| Row {
                name: None,
                figure: Some(Figure::word(words.say("measuring", &[]))),
                plot: None,
            })
        });
    let load = figures.load.map(|load| {
        let [one, five, fifteen] = [load.one, load.five, load.fifteen].map(figure);
        let said = words.say(
            "load",
            &[
                ("one", Value::Words(&one)),
                ("five", Value::Words(&five)),
                ("fifteen", Value::Words(&fifteen)),
            ],
        );
        let none = [load.one, load.five, load.fifteen].into_iter().all(nothing);
        Row {
            name: None,
            figure: Some(Figure::of(said, none)),
            plot: None,
        }
    });
    let rows: Device<'a> = busy.into_iter().chain(load).collect();
    let devices = if rows.is_empty() {
        Vec::new()
    } else {
        vec![rows]
    };
    head.add(PROCESSOR, None, devices);
}

/// How busy each core is, a row each, by its number, each number as wide
/// as the widest, so that they stand in line.
fn cores<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History) {
    let cores = figures
        .processor
        .as_ref()
        .map_or(&[][..], |busy| &busy.cores);
    let digits = cores
        .iter()
        .map(|core| core.number)
        .max()
        .map_or(1, |number| number.to_string().len());
    // The history of each core is in the order of the figures.
    let devices = cores
        .iter()
        .zip(&history.cores)
        .map(|(core, ring)| {
            vec![Row {
                name: Some(format!("{:>digits$}", core.number)),
                figure: Some(Figure::of(
                    percent(head.words, core.value),
                    nothing(core.value),
                )),
                plot: Some(Plot::share(&ring.value, 1.0)),
            }]
        })
        .collect();
    head.add(CORES, None, devices);
}

/// Memory and swap in use, each of all there is.
fn memory<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History) {
    let words = head.words;
    for (part, usage, ring, absent) in [
        (MEMORY, figures.memory, &history.memory, "absent-memory"),
        (SWAP, figures.swap, &history.swap, "absent-swap"),
    ] {
        let devices = usage
            .map(|usage| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a machine's bytes of memory are far fewer than a float holds exactly"
                )]
                let total = usage.total as f64;
                vec![Row {
                    name: None,
                    figure: Some(Figure::of(
                        used_of(words, "used-of", usage),
                        usage.used == 0,
                    )),
                    plot: Some(Plot::share(ring, total)),
                }]
            })
            .into_iter()
            .collect();
        head.add(part, Some(absent), devices);
    }
}

/// The share of the time some task waited for each of what the kernel
/// tells it for, a row each.
fn waiting<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History) {
    let words = head.words;
    let pressure = &figures.pressure;
    let stalls = &history.pressure;
    let devices = [
        ("waiting-processor", pressure.processor, &stalls.processor),
        ("waiting-memory", pressure.memory, &stalls.memory),
        ("waiting-io", pressure.io, &stalls.io),
    ]
    .into_iter()
    .filter_map(|(message, pressure, stall)| {
        let some = pressure?.some;
        Some(vec![Row {
            name: Some(words.say(message, &[])),
            figure: Some(Figure::of(percent(words, some), nothing(some))),
            plot: Some(Plot::share(&stall.some, 1.0)),
        }])
    })
    .collect();
    head.add(WAITING, Some("absent-pressure"), devices);
}

/// What each disk read and wrote, and each interface received and sent, a
/// second, each on a row of its own, the device named on the first; but an
/// interface that has moved nothing in its history, as one that is down,
/// is left out. None is missing until they have been counted, nor where
/// each there is has moved nothing.
fn traffic<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History, counted: bool) {
    let words = head.words;
    for (part, devices, tracks, inward, outward, absent, quiet_left_out) in [
        (
            DISKS,
            &figures.disks,
            &history.disks,
            "read",
            "written",
            "absent-disks",
            false,
        ),
        (
            NETWORK,
            &figures.interfaces,
            &history.interfaces,
            "received",
            "sent",
            "absent-network",
            true,
        ),
    ] {
        let absent = (counted && devices.is_empty()).then_some(absent);
        // The history of each device is in the order of the figures.
        let rows = devices
            .iter()
            .zip(tracks)
            .filter(|(_, track)| !quiet_left_out || track.moved())
            .map(|(device, track)| {
                [
                    (inward, device.inward, &track.inward),
                    (outward, device.outward, &track.outward),
                ]
                .into_iter()
                .enumerate()
                .map(|(at, (message, rate, ring))| {
                    let said = self::rate(words, rate);
                    let said = words.say(message, &[("rate", Value::Words(&said))]);
                    Row {
                        name: (at == 0).then(|| device.name.to_string()),
                        figure: Some(Figure::of(said, nothing(rate))),
                        plot: Some(Plot::peak(ring)),
                    }
                })
                .collect()
            })
            .collect();
        head.add(part, absent, rows);
    }
}

/// The heat of the hottest sensors, by what their drivers call them, a row
/// each.
fn heat<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History) {
    let words = head.words;
    // The history of each sensor is in the order of the figures.
    let mut hottest: Vec<_> = figures.heat.iter().zip(&history.heat).collect();
    hottest.sort_by(|(a, _), (b, _)| b.celsius.total_cmp(&a.celsius));
    hottest.truncate(HOTTEST);
    let devices = hottest
        .iter()
        .map(|(heat, track)| {
            let sensor = heat.label.as_deref().unwrap_or(&heat.sensor);
            vec![Row {
                name: Some(sensor.to_owned()),
                figure: Some(Figure::of(
                    amount(words, "celsius", heat.celsius),
                    nothing(heat.celsius),
                )),
                plot: Some(Plot::share(&track.celsius, HOT)),
            }]
        })
        .collect();
    head.add(HEAT, Some("absent-heat"), devices);
}

/// Each battery: its charge, on the row named by it; and on the next, what
/// it is doing and the power through it, as much of that as it says.
fn batteries<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History) {
    let words = head.words;
    let devices = figures
        .batteries
        .iter()
        .map(|battery| {
            let status = battery.status.map(|status| match status {
                Status::Charging => "charging",
                Status::Discharging => "discharging",
                Status::NotCharging => "not-charging",
                Status::Full => "full",
            });
            let charge = battery.charge;
            let rate = battery.rate.map(f64::abs);
            let charged = Row {
                name: Some(battery.name.to_string()),
                figure: charge.map(|charge| Figure::of(percent(words, charge), nothing(charge))),
                plot: ring_of(&history.battery_charge, &battery.name)
                    .filter(|_| charge.is_some())
                    .map(|ring| Plot::share(ring, 1.0)),
            };
            let doing = (status.is_some() || rate.is_some()).then(|| Row {
                name: status.map(|status| words.say(status, &[])),
                figure: rate.map(|rate| Figure::of(amount(words, "watts", rate), nothing(rate))),
                plot: ring_of(&history.batteries, &battery.name)
                    .filter(|_| rate.is_some())
                    .map(Plot::power),
            });
            std::iter::once(charged).chain(doing).collect()
        })
        .collect();
    head.add(BATTERY, Some("absent-battery"), devices);
}

/// The history among `tracks` of the device called `name`, where it has
/// one: a battery has one only while it says its rate, and a card while
/// its driver says the figure.
fn ring_of<'a>(tracks: &'a [Track], name: &str) -> Option<&'a Ring> {
    tracks
        .iter()
        .find(|track| &*track.name == name)
        .map(|track| &track.ring)
}

/// How busy each graphics card is, and its memory in use, each on a row of
/// its own, the card named on the first, as much of that as its driver
/// says. A card whose driver says only its frequency, as Intel's, is shown
/// as one that says nothing, its load said not to be known, until the head
/// says frequencies.
fn cards<'a>(head: &mut Head<'a>, figures: &Figures, history: &'a History) {
    let words = head.words;
    let devices = figures
        .cards
        .iter()
        .filter(|card| card.busy.is_some() || card.memory.is_some())
        .map(|card| {
            let ring = |tracks| ring_of(tracks, &card.name);
            let name = card.name.to_string();
            let busy = card.busy.map(|busy| {
                let share = percent(words, busy);
                let said = words.say("card-busy", &[("busy", Value::Words(&share))]);
                Row {
                    name: Some(name.clone()),
                    figure: Some(Figure::of(said, nothing(busy))),
                    plot: ring(&history.cards).map(|ring| Plot::share(ring, 1.0)),
                }
            });
            let memory = card.memory.map(|memory| {
                #[expect(
                    clippy::cast_precision_loss,
                    reason = "a card's bytes of memory are far fewer than a float holds exactly"
                )]
                let total = memory.total as f64;
                Row {
                    name: card.busy.is_none().then(|| name.clone()),
                    figure: Some(Figure::of(
                        used_of(words, "card-memory", memory),
                        memory.used == 0,
                    )),
                    plot: ring(&history.card_memory).map(|ring| Plot::share(ring, total)),
                }
            });
            busy.into_iter().chain(memory).collect()
        })
        .collect();
    head.add(GRAPHICS, Some("absent-graphics"), devices);
}
