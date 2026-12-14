//! A chart: readings over time, a line for each series of them, and the
//! moment pointed at by the pointer or the keyboard marked by a fine line
//! across it, from the top of its readings to the axis of time (ADR 138).
//! The moment is a place among the readings, which every chart of the same
//! readings lines up with, so that a caller can mark the same moment on
//! several at once and nothing is drawn over any: what is said of it is
//! the caller's to write elsewhere, as in the chart's head. It is laid out,
//! pointed at and painted here, as a table is, with no Wayland in it: its
//! caller keeps a [`Viewing`], hands it the keys, asks [`hit`] which
//! reading the pointer is nearest, and paints what that comes to.
//!
//! The theme's `chart`, `chart > axis`, `chart > line` and
//! `chart > crosshair` say how it looks; `chart > readout`, the box beside
//! the reading pointed at that stood over the chart until 8 December 2026,
//! is drawn by nothing now. It has no words of its own: what is written
//! along its axes and what is said of a reading are its caller's, in the
//! caller's language. Its series are told apart by more
//! than colour: the first three are each drawn in dashes of their own, a
//! fourth as the first again, and each has a mark at its newest reading.
//!
//! Nothing of it moves but the readings: nothing in it is animated, so
//! with motion reduced there is nothing to reduce. What a screen reader is
//! to be told is a plain value, [`told`], until how it is told is decided
//! (ADR 138); and its readings can be had as the rows of a
//! [`table`](crate::table), for its caller to show them as one in its place.

use std::ops::Range;
use std::time::Duration;

use omorfos_config::{Color, Edges, Part, State, States, Theme};

use crate::table::Row;
use crate::{Area, Canvas, Scale, Text, inset};

/// The shape the pointer takes over a graph: the arrow, which its fine
/// lines are drawn from (DESIGN.md, "The pointer").
pub const POINTING: crate::Pointing = crate::Pointing::Arrow;

/// The room between the figures and the axis they are written along, in
/// units of layout.
const GAP: u32 = 4;
/// How wide a series' line is, in units of layout.
const STROKE: f64 = 2.0;
/// How wide the mark at a series' newest reading is, across, in units of
/// layout: wider than the line, so that it is seen on it.
const MARK: f64 = 6.0;
/// The dashes each series is drawn in, by its place among them, from the
/// first again after the last: how long each dash is between its round
/// ends, which reach as far again as the line is wide, and the room after
/// it, in units of layout; an unbroken line for the first, dashes for the
/// second and dots for the third.
const DASHES: [Option<(f64, f64)>; 3] = [None, Some((8.0, 6.0)), Some((0.0, 5.0))];

/// What the top of a chart's axis of the figure stands for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Top {
    /// A most fixed by the caller, as 1.0 for a share or 100 for degrees:
    /// a reading above it is drawn at it.
    Fixed(f64),
    /// The largest reading shown, of any series.
    Largest,
}

/// The readings a chart shows.
#[derive(Debug, Clone, Copy)]
pub struct Readings<'a> {
    /// The values of each series, oldest first, ending at the newest: the
    /// last of each was read at the newest time, and one shorter than the
    /// others began later.
    pub series: &'a [&'a [f64]],
    /// How long before the newest reading each was read, oldest first, the
    /// newest's none: one for each place a reading is in.
    pub ago: &'a [Duration],
    /// How far back the axis of time reaches: a reading older is not shown.
    pub span: Duration,
    /// What the top of the axis of the figure stands for.
    pub top: Top,
}

impl Readings<'_> {
    /// The places of the readings shown, oldest first: those read no
    /// longer ago than [`Readings::span`].
    #[must_use]
    pub fn shown(&self) -> Range<usize> {
        let first = self.ago.partition_point(|ago| *ago > self.span);
        first..self.ago.len()
    }

    /// What the top of the axis of the figure stands for: the most fixed,
    /// or the largest reading shown, and nothing where none is more.
    #[must_use]
    pub fn most(&self) -> f64 {
        match self.top {
            Top::Fixed(most) => most,
            Top::Largest => {
                let values = self
                    .series
                    .iter()
                    .flat_map(|series| self.shown().filter_map(|place| self.value(series, place)));
                values.fold(0.0, f64::max)
            }
        }
    }

    /// The place of each reading shown, and how long before the newest it
    /// was read, oldest first.
    fn places(&self) -> impl Iterator<Item = (usize, Duration)> {
        let first = self.shown().start;
        self.ago.iter().copied().enumerate().skip(first)
    }

    /// The value of `series` at `place`, where it has one there: a series
    /// ends at the newest place, however long it is.
    fn value(&self, series: &[f64], place: usize) -> Option<f64> {
        let at = place
            .saturating_add(series.len())
            .checked_sub(self.ago.len())?;
        series.get(at).copied()
    }

    /// How far up the axis of the figure `value` is, from 0 at its foot to
    /// 1 at its top, of `most`: no further than either, and at the foot
    /// where it is not a number.
    fn height(value: f64, most: f64) -> f64 {
        between_ends(value / most)
    }
}

/// `share` kept from 0 to 1, and 0 where it is not a number, as nothing
/// divided by nothing is.
#[expect(
    clippy::manual_clamp,
    reason = "`clamp` leaves what is not a number as it is, which is to be 0"
)]
fn between_ends(share: f64) -> f64 {
    share.max(0.0).min(1.0)
}

/// What a chart shows: its readings, and its caller's words for them.
#[derive(Debug, Clone, Copy)]
pub struct Model<'a> {
    /// The readings.
    pub readings: Readings<'a>,
    /// What it is called, as "Processor".
    pub name: &'a str,
    /// What its newest reading says, as "14%".
    pub newest: &'a str,
    /// What is written at the top of the axis of the figure and at its
    /// foot, as "100%" and "0%".
    pub figures: (&'a str, &'a str),
    /// How wide the figures along the axis of the figure are taken to be
    /// at the least, in units of layout: the widest of several charts shown
    /// together, as their caller measures it, so that their axes, and the
    /// moment marked on each, stand in one line; nothing for its own.
    pub figures_least: u32,
    /// What is written under the axis of time at its oldest end and at its
    /// newest, as "1 minute" and "now".
    pub times: (&'a str, &'a str),
    /// Whether the room under the first series is filled.
    pub filled: bool,
    /// What is said of the reading pointed at, a line at a time: its
    /// value, when it was read, and the figures that go with it.
    pub said: &'a [&'a str],
}

/// Where everything of a chart is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Laid {
    /// How large it is.
    pub size: (u32, u32),
    /// Where its axes are: the box whose left side is the axis of the
    /// figure and whose foot is the axis of time.
    pub plot: Area,
    /// Where its readings are drawn: inside the axes.
    pub room: Area,
}

/// Lays out a chart `size` large showing `model`: inside its border and
/// padding, as wide as they are in whichever state they are widest, so
/// that nothing in it moves as the keyboard comes and goes, its axes, with
/// the figures at the left of them, as wide as the wider, or as
/// [`Model::figures_least`] where that is wider, and half a line of them
/// above them; under them a line of the times.
#[must_use]
pub fn lay_out(text: &mut Text, theme: &Theme, size: (u32, u32), model: &Model<'_>) -> Laid {
    let edges = edges(theme);
    let line = theme.font(Part::ChartAxis, States::NONE).line();
    let figures = theme.monospace_font(Part::ChartAxis, States::NONE);
    let (top, foot) = model.figures;
    let widest = text
        .measure(top, &figures)
        .max(text.measure(foot, &figures))
        .max(model.figures_least);
    let left = edges.left.saturating_add(widest).saturating_add(GAP);
    let above = edges.top.saturating_add(line / 2);
    let right = size.0.saturating_sub(edges.right);
    let below = size.1.saturating_sub(edges.bottom.saturating_add(line));
    let plot = (
        i32::try_from(left).unwrap_or(i32::MAX),
        i32::try_from(above).unwrap_or(i32::MAX),
        right.saturating_sub(left),
        below.saturating_sub(above),
    );
    let axis = theme.style(Part::ChartAxis, States::NONE);
    Laid {
        size,
        plot,
        room: inset(plot, axis.inset()),
    }
}

/// How far in from a chart's edge what is in it begins, on each side: its
/// border and padding, in the state where they are widest.
fn edges(theme: &Theme) -> Edges<u32> {
    let side = |of: fn(&Edges<u32>) -> u32| {
        theme.most(|states| of(&theme.style(Part::Chart, states).inset()))
    };
    Edges {
        top: side(|edges| edges.top),
        right: side(|edges| edges.right),
        bottom: side(|edges| edges.bottom),
        left: side(|edges| edges.left),
    }
}

/// Where the readings of a chart are drawn: the room inside its axes, how
/// far back its axis of time reaches, and what the top of its axis of the
/// figure stands for.
struct Frame {
    room: (f64, f64, f64, f64),
    span: f64,
    most: f64,
}

impl Frame {
    fn new(readings: &Readings<'_>, laid: &Laid) -> Self {
        let (left, top, width, height) = laid.room;
        Self {
            room: (
                f64::from(left),
                f64::from(top),
                f64::from(width),
                f64::from(height),
            ),
            span: readings.span.as_secs_f64(),
            most: readings.most(),
        }
    }

    /// How far across a reading read `ago` is drawn, in units of layout:
    /// the newest at the right of the room, and one as old as the axis
    /// reaches at its left.
    fn across(&self, ago: Duration) -> f64 {
        let (left, _, width, _) = self.room;
        // Of an axis that reaches back no time at all, its newest reading
        // at the right, which divides nothing by nothing.
        let back = between_ends(ago.as_secs_f64() / self.span);
        left + width * (1.0 - back)
    }

    /// How far down `value` is drawn, in units of layout.
    fn down(&self, value: f64) -> f64 {
        let (_, top, _, height) = self.room;
        top + height * (1.0 - Readings::height(value, self.most))
    }
}

/// Where each reading of `series` shown is drawn, oldest first.
fn points(readings: &Readings<'_>, frame: &Frame, series: &[f64]) -> Vec<(f64, f64)> {
    let point = |(place, ago)| {
        let value = readings.value(series, place)?;
        Some((frame.across(ago), frame.down(value)))
    };
    readings.places().filter_map(point).collect()
}

/// How far across the moment pointed at is drawn, in units of layout,
/// where it is among the readings shown, whether or not any series has a
/// reading there.
fn moment_at(readings: &Readings<'_>, frame: &Frame, viewing: &Viewing) -> Option<f64> {
    let (_, ago) = readings
        .places()
        .find(|(place, _)| viewing.pointed == Some(*place))?;
    Some(frame.across(ago))
}

/// A key a chart answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The arrow left.
    Left,
    /// The arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Escape.
    Escape,
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// The chart took it.
    Taken,
    /// It is nothing to the chart: the caller's.
    Passed,
}

/// What a chart is showing, which its caller keeps from one frame to the
/// next: the reading pointed at, by the pointer, as [`hit`] says, or by
/// the keyboard, which move the same lines; and whether it has the
/// keyboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewing {
    /// The reading pointed at, by its place among the readings: a place
    /// not among those shown points at nothing.
    pub pointed: Option<usize>,
    /// Whether the chart has the keyboard, so that it is ringed.
    pub focused: bool,
}

impl Viewing {
    /// Answers `key` in a chart of `readings`: Left and Right point at the
    /// reading before or after the one pointed at, and from none at the
    /// newest, no further than the oldest and the newest shown; Home and
    /// End at those; and Escape puts the reading pointed at away, or is the
    /// caller's where none is. With no reading shown, every key is the
    /// caller's.
    pub fn key(&mut self, key: Key, readings: &Readings<'_>) -> Keyed {
        let shown = readings.shown();
        if shown.is_empty() {
            return Keyed::Passed;
        }
        let last = shown.end.saturating_sub(1);
        // A place pointed at past those shown, from readings since gone,
        // is taken as the nearest of them.
        let at = self.pointed.map(|at| at.clamp(shown.start, last));
        self.pointed = match (key, at) {
            (Key::Escape, None) => return Keyed::Passed,
            (Key::Escape, Some(_)) => None,
            (Key::Left, Some(at)) => Some(at.saturating_sub(1).max(shown.start)),
            (Key::Right, Some(at)) => Some(at.saturating_add(1).min(last)),
            (Key::Left | Key::Right | Key::End, _) => Some(last),
            (Key::Home, _) => Some(shown.start),
        };
        Keyed::Taken
    }
}

/// How far round the fine line at the moment pointed at [`marked`] reaches,
/// in units: as far as the pixels it is drawn in, rounded at each canvas it
/// is drawn through, may be from where it is in units.
const MARGIN: u32 = 2;

/// Where the fine line at the moment `viewing` points at is drawn in a
/// chart showing `model` laid out as `laid`, from its top left in units:
/// the column it is in, from the top of the readings' room to the axis of
/// time, and `MARGIN` round it, which holds it at any scale; nothing
/// where no reading shown is pointed at. What is drawn again only there,
/// as the moment moves, is drawn as it would be with all the rest
/// (ADR 139).
#[must_use]
pub fn marked((model, laid): (&Model<'_>, &Laid), viewing: &Viewing) -> Option<Area> {
    let frame = Frame::new(&model.readings, laid);
    let across = moment_at(&model.readings, &frame, viewing)?;
    let (_, top, _, height) = laid.room;
    let margin = MARGIN.cast_signed();
    Some((
        whole(across).saturating_sub(margin),
        top.saturating_sub(margin),
        1 + 2 * MARGIN,
        height.saturating_add(2 * MARGIN),
    ))
}

/// The place of the reading of a chart showing `model` laid out as `laid`
/// the point `(x, y)` from its top left is nearest across, of those shown,
/// where it is within the axes; none outside them, or where no reading is
/// shown.
#[must_use]
pub fn hit((model, laid): (&Model<'_>, &Laid), (x, y): (i32, i32)) -> Option<usize> {
    let (left, top, width, height) = laid.plot;
    let within = |at: i32, from: i32, length: u32| {
        i64::from(at) >= i64::from(from) && i64::from(at) < i64::from(from) + i64::from(length)
    };
    if !(within(x, left, width) && within(y, top, height)) {
        return None;
    }
    let readings = &model.readings;
    let frame = Frame::new(readings, laid);
    let far = |ago: Duration| (frame.across(ago) - f64::from(x)).abs();
    let nearest = readings
        .places()
        .min_by(|(_, one), (_, other)| far(*one).total_cmp(&far(*other)));
    nearest.map(|(place, _)| place)
}

/// `units` as a whole number of them, rounded down, as far as an `i32`
/// goes.
#[expect(
    clippy::cast_possible_truncation,
    reason = "a place on a chart, which saturates at the ends"
)]
fn whole(units: f64) -> i32 {
    units.floor() as i32
}

/// Paints a chart showing `model` laid out as `laid`, as `viewing` says,
/// on `onto` with its top left corner at `at`, at its scale: its box, ringed where it has the keyboard; its axes, with
/// the figures and the times written along them; the room under its first
/// series filled, where its caller asks; each series' line in its dashes,
/// with a mark at its newest reading; and, at the moment pointed at, a fine
/// line a pixel of the screen wide from the top of the readings' room down
/// to the axis of time, over nothing else. Of a canvas kept to a part of
/// itself, only as much of it as lands there is painted (ADR 139).
pub fn paint(
    text: &mut Text,
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    viewing: &Viewing,
    (onto, at): (&mut Canvas, (i32, i32)),
) {
    let (width, height) = laid.size;
    let scale = onto.scale();
    onto.painting_at(at, (width, height), |canvas| {
        let states = States::NONE.when(State::Focused, viewing.focused);
        canvas.draw_box((0, 0, width, height), &theme.style(Part::Chart, states));
        paint_axes(canvas, text, theme, (model, laid), states);
        let readings = &model.readings;
        let frame = Frame::new(readings, laid);
        let line = theme.style(Part::ChartLine, states);
        paint_series(canvas, (readings, &frame), (&line, model.filled), scale);
        if let Some(across) = moment_at(readings, &frame, viewing) {
            let hair = theme.style(Part::ChartCrosshair, states).color;
            hairline(canvas, (across, &frame), hair, scale);
        }
    });
}

/// Paints each series of `readings` in `frame`, at `scale`, as `line`
/// says: the room under the first filled where `filled`, each series' line
/// in its dashes, and a mark at its newest reading.
fn paint_series(
    canvas: &mut Canvas,
    (readings, frame): (&Readings<'_>, &Frame),
    (line, filled): (&omorfos_config::Style, bool),
    scale: Scale,
) {
    let first = readings.series.first().filter(|_| filled);
    if let Some(first) = first {
        let points = points(readings, frame, first);
        fill(canvas, (&points, frame), line.background, scale);
    }
    let dashes = DASHES.iter().cycle();
    for (series, dashes) in readings.series.iter().zip(dashes) {
        let points = points(readings, frame, series);
        for run in dashed(&points, *dashes) {
            canvas.draw_stroke(&run, STROKE, line.color, 1.0);
        }
        if let Some(newest) = points.last() {
            canvas.draw_stroke(&[*newest, *newest], MARK, line.color, 1.0);
        }
    }
}

/// A spark line: the readings of a chart alone, `size` large at `scale`,
/// as a small graph beside a figure said in words, with no box, no axes
/// and nothing written, on nothing; each series' line in its dashes and as
/// the theme's `chart > line` says, a mark at its newest reading, and the
/// room under the first filled where `filled`. Inside its edges by half a
/// mark, so that the mark is drawn whole.
#[must_use]
pub fn spark(
    theme: &Theme,
    readings: &Readings<'_>,
    (width, height): (u32, u32),
    filled: bool,
    scale: Scale,
) -> Canvas {
    let mut canvas = Canvas::scaled(width, height, scale);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "half of a small constant width"
    )]
    let half = (MARK / 2.0).ceil() as u32;
    let room = (
        i32::try_from(half).unwrap_or(0),
        i32::try_from(half).unwrap_or(0),
        width.saturating_sub(2 * half),
        height.saturating_sub(2 * half),
    );
    let laid = Laid {
        size: (width, height),
        plot: room,
        room,
    };
    let frame = Frame::new(readings, &laid);
    let line = theme.style(Part::ChartLine, States::NONE);
    paint_series(&mut canvas, (readings, &frame), (&line, filled), scale);
    canvas
}

/// Paints the axes of a chart showing `model` laid out as `laid`, in
/// `states`, and what is written along them: the figures at the left of the
/// axis of the figure, ending a gap before it, the top's level with its top
/// and the foot's with its foot; the times under the axis of time, the
/// oldest from its left and the newest to its right.
fn paint_axes(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    (model, laid): (&Model<'_>, &Laid),
    states: States,
) {
    let axis = theme.style(Part::ChartAxis, states);
    canvas.draw_box(laid.plot, &axis);
    let (left, top, width, height) = laid.plot;
    let under = top.saturating_add_unsigned(height);
    let font = theme.font(Part::ChartAxis, states);
    let figures = theme.monospace_font(Part::ChartAxis, states);
    let line = font.line();
    let (highest, lowest) = model.figures;
    for (said, level) in [(highest, top), (lowest, under)] {
        let wide = text.measure(said, &figures);
        let from = left.saturating_sub_unsigned(GAP.saturating_add(wide));
        let area = (from, level.saturating_sub_unsigned(line / 2), wide, line);
        text.draw(canvas, said, area, axis.color, &figures);
    }
    let (oldest, newest) = model.times;
    text.draw(canvas, oldest, (left, under, width, line), axis.color, font);
    let wide = text.measure(newest, font).min(width);
    let from = left.saturating_add_unsigned(width.saturating_sub(wide));
    text.draw(canvas, newest, (from, under, wide, line), axis.color, font);
}

/// Fills the room under the line through `points`, down to the foot of
/// `frame`'s room, with `color`, at `scale`: from where the line is across
/// the middle of each column of pixels, and in a column under two pieces
/// of it, as where the readings were not in order, once, from the higher.
fn fill(canvas: &mut Canvas, (points, frame): (&[(f64, f64)], &Frame), color: Color, scale: Scale) {
    let factor = scale.factor();
    let (_, top, _, height) = frame.room;
    let foot = whole((top + height) * factor);
    // Only the pixels it may be drawn on are gone through, a rectangle of
    // them at a time, and in it each run of a row at once, as a row of
    // pixels lies together and a column does not.
    let all = (0..i32::MAX, 0..i32::MAX);
    let mut tops = Vec::new();
    canvas.in_regions(all, |canvas, columns, rows| {
        let foot = foot.min(rows.end);
        // How far down each column of the rectangle it starts, or that it
        // has none of it.
        tops.clear();
        tops.resize(columns.len(), i32::MAX);
        for pair in points.windows(2) {
            let pixels = |(x, y): (f64, f64)| (x * factor, y * factor);
            let ((from_x, from_y), (to_x, to_y)) = (pixels(pair[0]), pixels(pair[1]));
            for column in whole(from_x).max(columns.start)..whole(to_x).min(columns.end) {
                // Where the line is across the middle of the column.
                let along = (f64::from(column) + 0.5 - from_x) / (to_x - from_x);
                let line = whole((from_y + (to_y - from_y) * along.clamp(0.0, 1.0)).round());
                let at = column.abs_diff(columns.start) as usize;
                tops[at] = tops[at].min(line);
            }
        }
        let first = tops.iter().copied().min().unwrap_or(i32::MAX);
        let left = columns.start.unsigned_abs();
        for row in first.max(rows.start)..foot {
            let mut from = None;
            for (at, top) in (0_u32..).zip(tops.iter().chain([&i32::MAX])) {
                match (from, *top <= row) {
                    (None, true) => from = Some(at),
                    (Some(start), false) => {
                        canvas.cover(row.unsigned_abs(), left + start..left + at, color);
                        from = None;
                    }
                    _ => {}
                }
            }
        }
    });
}

/// The pieces of the line through `points` that are drawn in `dashes`: all
/// of it in one where there are none; each a polyline, a dash of no length
/// being a dot.
fn dashed(points: &[(f64, f64)], dashes: Option<(f64, f64)>) -> Vec<Vec<(f64, f64)>> {
    let Some((on, off)) = dashes else {
        return vec![points.to_vec()];
    };
    let mut runs = Vec::new();
    let mut run: Vec<(f64, f64)> = points.first().copied().into_iter().collect();
    let (mut drawing, mut left) = (true, on);
    for pair in points.windows(2) {
        let ((mut x, mut y), (to_x, to_y)) = (pair[0], pair[1]);
        let mut length = (to_x - x).hypot(to_y - y);
        // Each end of a dash or of the room after it on this piece.
        while length > left {
            let share = left / length;
            (x, y) = (x + (to_x - x) * share, y + (to_y - y) * share);
            if drawing {
                run.push((x, y));
                runs.push(std::mem::take(&mut run));
            } else {
                run = vec![(x, y)];
            }
            length -= left;
            drawing = !drawing;
            left = if drawing { on } else { off };
        }
        left -= length;
        if drawing {
            run.push((to_x, to_y));
        }
    }
    if drawing {
        runs.push(run);
    }
    runs
}

/// Draws the fine line at `across` in `frame`, from the top of its room
/// down to the axis of time, in `color`, a pixel of the screen wide at
/// `scale`.
fn hairline(canvas: &mut Canvas, (across, frame): (f64, &Frame), color: Color, scale: Scale) {
    let factor = scale.factor();
    let (_, top, _, height) = frame.room;
    let x = whole(across * factor);
    for row in whole(top * factor)..whole((top + height) * factor) {
        canvas.blend(x, row, color, u8::MAX);
    }
}

/// What a screen reader is to be told of a chart (ADR 138): that it is a
/// chart, what its caller calls it, what its newest reading says, and what
/// is said of the reading pointed at, where one is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<'a> {
    /// What it is, as AT-SPI names it: a chart.
    pub role: &'static str,
    /// What its caller calls it.
    pub name: &'a str,
    /// What its newest reading says.
    pub newest: &'a str,
    /// The reading pointed at, where one shown is.
    pub pointed: Option<Pointed<'a>>,
}

/// The reading pointed at, as a screen reader is to be told it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pointed<'a> {
    /// Its place among the readings.
    pub place: usize,
    /// What its caller says of it, a line at a time.
    pub said: &'a [&'a str],
}

/// What a screen reader is to be told of a chart showing `model`, as
/// `viewing` says.
#[must_use]
pub fn told<'a>(model: &Model<'a>, viewing: &Viewing) -> Told<'a> {
    let shown = model.readings.shown();
    let pointed = viewing.pointed.filter(|place| shown.contains(place));
    Told {
        role: "chart",
        name: model.name,
        newest: model.newest,
        pointed: pointed.map(|place| Pointed {
            place,
            said: model.said,
        }),
    }
}

/// The readings shown, as the rows of a [`table`](crate::table) of them,
/// the newest first: in each, when it was read, as `when` writes how long
/// before the newest that was, and the value of each series, as `value`
/// writes the value of the series of that place among them, or nothing
/// where that series has no reading there. The caller gives the table its
/// columns, in its own words.
#[must_use]
pub fn rows(
    readings: &Readings<'_>,
    when: impl Fn(Duration) -> String,
    value: impl Fn(usize, f64) -> String,
) -> Vec<Row> {
    let places: Vec<(usize, Duration)> = readings.places().collect();
    let row = |(place, ago): (usize, Duration)| {
        let values = readings.series.iter().enumerate().map(|(at, series)| {
            readings
                .value(series, place)
                .map_or_else(String::new, |read| value(at, read))
        });
        Row {
            cells: std::iter::once(when(ago)).chain(values).collect(),
            ended: false,
        }
    };
    places.into_iter().rev().map(row).collect()
}

#[cfg(test)]
mod tests {
    use std::ops::Range;
    use std::time::Duration;

    use omorfos_config::{Color, Part, State, States, Theme};

    use super::*;
    use crate::{Canvas, Scale, Text};

    const SIZE: (u32, u32) = (400, 200);
    const MINUTE: Duration = Duration::from_secs(60);
    const SAID: [&str; 3] = ["42%", "30 s ago", "busiest: firefox"];

    /// `count` readings five seconds apart, oldest first.
    fn every_five(count: usize) -> Vec<Duration> {
        let back = |at: usize| Duration::from_secs(5 * u64::try_from(at).unwrap());
        (0..count).rev().map(back).collect()
    }

    /// A chart of `series` read `ago`, over a minute, up to 1.
    fn chart<'a>(series: &'a [&'a [f64]], ago: &'a [Duration]) -> Model<'a> {
        Model {
            readings: Readings {
                series,
                ago,
                span: MINUTE,
                top: Top::Fixed(1.0),
            },
            name: "Processor",
            newest: "14%",
            figures: ("100%", "0%"),
            figures_least: 0,
            times: ("1 minute", "now"),
            filled: false,
            said: &SAID,
        }
    }

    /// A colour as the canvas gives a pixel of it back, where it is solid.
    fn argb(color: Color) -> u32 {
        u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
    }

    /// What `top` comes to drawn over `under`, which is solid, as the
    /// canvas blends it.
    fn over(top: Color, under: Color) -> u32 {
        let alpha = u32::from(top.alpha);
        let mix = |top: u8, under: u8| {
            let mixed = (u32::from(top) * alpha + u32::from(under) * (255 - alpha) + 127) / 255;
            u8::try_from(mixed).unwrap()
        };
        argb(Color::rgb(
            mix(top.red, under.red),
            mix(top.green, under.green),
            mix(top.blue, under.blue),
        ))
    }

    fn color(part: Part) -> Color {
        Theme::default().style(part, States::NONE).color
    }

    /// What a chart is drawn on.
    fn ground() -> Color {
        Theme::default().style(Part::Chart, States::NONE).background
    }

    /// Paints `model` `size` large at `scale` as `viewing` says, and says
    /// where it laid it out.
    fn painted(
        model: &Model<'_>,
        size: (u32, u32),
        viewing: &Viewing,
        scale: Scale,
    ) -> (Canvas, Laid) {
        let theme = Theme::default();
        let mut text = Text::new();
        let laid = lay_out(&mut text, &theme, size, model);
        let mut canvas = Canvas::scaled(size.0, size.1, scale);
        paint(
            &mut text,
            &theme,
            (model, &laid),
            viewing,
            (&mut canvas, (0, 0)),
        );
        (canvas, laid)
    }

    /// Where, in units, a reading `ago` seconds old, of `value` of the top,
    /// is drawn in a chart laid out as `laid` over a minute.
    fn at(laid: &Laid, ago: f64, value: f64) -> (f64, f64) {
        let (left, top, width, height) = laid.room;
        (
            f64::from(left) + f64::from(width) * (1.0 - ago / 60.0),
            f64::from(top) + f64::from(height) * (1.0 - value),
        )
    }

    /// The pixel of `units` at `factor` pixels to a unit.
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a pixel of a small canvas"
    )]
    fn pixel(units: f64, factor: f64) -> u32 {
        (units * factor).floor() as u32
    }

    /// How many pixels of `canvas` in the rectangle of pixels `area` are
    /// not the ground.
    fn inked(canvas: &Canvas, (left, top, width, height): (u32, u32, u32, u32)) -> usize {
        let ground = argb(ground());
        let pixels = (top..top + height).flat_map(|y| (left..left + width).map(move |x| (x, y)));
        pixels.filter(|&(x, y)| canvas.at(x, y) != ground).count()
    }

    /// Whether each pixel of the row `y` in `columns` is inked.
    fn along(canvas: &Canvas, y: u32, columns: Range<u32>) -> Vec<bool> {
        let ground = argb(ground());
        columns.map(|x| canvas.at(x, y) != ground).collect()
    }

    /// How many runs of pixels not inked `row` has, and how long its
    /// longest run of inked ones is.
    fn gaps_and_longest(row: &[bool]) -> (usize, usize) {
        let gaps = row.windows(2).filter(|pair| pair[0] && !pair[1]).count();
        let longest = row
            .split(|inked| !inked)
            .map(<[bool]>::len)
            .max()
            .unwrap_or(0);
        (gaps, longest)
    }

    /// The room for the readings in pixels, at one to a unit, as
    /// `(left, top, width, height)`.
    fn room(laid: &Laid) -> (u32, u32, u32, u32) {
        let (left, top, width, height) = laid.room;
        (left.unsigned_abs(), top.unsigned_abs(), width, height)
    }

    #[test]
    fn the_axes_stand_inside_the_padding_right_of_the_widest_figure_and_over_the_times() {
        let theme = Theme::default();
        let mut text = Text::new();
        let ago = every_five(13);
        let model = chart(&[], &ago);
        let laid = lay_out(&mut text, &theme, SIZE, &model);
        let figures = theme.monospace_font(Part::ChartAxis, States::NONE);
        let widest = |text: &mut Text, model: &Model<'_>| {
            let (top, zero) = model.figures;
            text.measure(top, &figures)
                .max(text.measure(zero, &figures))
        };
        let line = theme.font(Part::ChartAxis, States::NONE).line();
        assert_eq!(line, 15);
        // Inside the padding, as wide as with the ring; the figures right
        // of it, and the axis of the figure 4 right of them; half a line of
        // figures above the axes, and a line of times under them.
        let pad = theme.style(Part::Chart, States::NONE).inset().left;
        assert!(pad > 0);
        let left = pad + widest(&mut text, &model) + GAP;
        let above = pad + 7;
        let tall = 200 - pad - 15 - above;
        let plot = (
            left.cast_signed(),
            above.cast_signed(),
            400 - pad - left,
            tall,
        );
        assert_eq!(laid.plot, plot);
        assert_eq!(laid.size, SIZE);
        // The readings inside the axes' hairlines, at the left and foot.
        let room = (plot.0 + 1, above.cast_signed(), plot.2 - 1, plot.3 - 1);
        assert_eq!(laid.room, room);
        // A wider figure, a wider room for the figures.
        let wider = Model {
            figures: ("0", "1 000 000 MiB/s"),
            ..model
        };
        let laid = lay_out(&mut text, &theme, SIZE, &wider);
        let left = pad + widest(&mut text, &wider) + GAP;
        assert_eq!(laid.plot.0, left.cast_signed());
        assert!(laid.plot.0 > plot.0);
        // Shown with it, as one of several whose moments are compared, a
        // chart of narrower figures takes their room, so that the axes of
        // both stand in one line.
        let beside = Model {
            figures_least: widest(&mut text, &wider),
            ..model
        };
        let together = lay_out(&mut text, &theme, SIZE, &beside);
        assert_eq!(together.plot, laid.plot);
        let narrower = Model {
            figures_least: 1,
            ..model
        };
        let alone = lay_out(&mut text, &theme, SIZE, &narrower);
        assert_eq!(alone.plot, plot, "its own where wider");
        // Too small for any, no room at all.
        let tiny = lay_out(&mut text, &theme, (20, 20), &model);
        assert_eq!((tiny.plot.2, tiny.plot.3), (0, 0));
        assert_eq!((tiny.room.2, tiny.room.3), (0, 0));
        // A ring wider than the padding takes room in every state, so that
        // nothing moves as the keyboard comes and goes.
        let ringed = Theme::parse("chart:focus { border: 4px solid red }").unwrap();
        let laid = lay_out(&mut text, &ringed, SIZE, &model);
        assert_eq!((laid.plot.0, laid.plot.1), (plot.0 + 2, plot.1 + 2));
        assert_eq!(laid.plot.2 + 4, plot.2);
        assert_eq!(laid.plot.3 + 4, plot.3);
    }

    #[test]
    fn a_line_has_ink_where_its_values_are_and_none_elsewhere() {
        let ago = every_five(13);
        for (value, others) in [(0.5, [0.25, 0.75]), (0.25, [0.5, 0.75])] {
            let values = [value; 13];
            let series = [&values[..]];
            let model = chart(&series, &ago);
            let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
            let (left, _, width, _) = room(&laid);
            // Clear of the mark at the newest reading.
            let across = left + 1..left + width - 6;
            let row = |value| {
                let y = pixel(at(&laid, 0.0, value).1, 1.0);
                along(&canvas, y, across.clone())
            };
            assert!(row(value).iter().all(|inked| *inked), "{value}");
            for other in others {
                assert!(row(other).iter().all(|inked| !inked), "{value} {other}");
            }
        }
    }

    #[test]
    fn a_shorter_series_ends_at_the_newest_reading_with_the_others() {
        let ago = every_five(13);
        let long = [0.25; 13];
        let short = [0.75; 4];
        let series = [&long[..], &short[..]];
        let model = chart(&series, &ago);
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let (left, _, _, _) = room(&laid);
        // Its first reading at the fourth place from the newest, fifteen
        // seconds ago, and none of it before.
        let (first, y) = at(&laid, 15.0, 0.75);
        let first = pixel(first, 1.0);
        let y = pixel(y, 1.0) - 1;
        assert_eq!(inked(&canvas, (left + 1, y, first - 3 - left, 3)), 0);
        let newest = pixel(at(&laid, 0.0, 0.75).0, 1.0);
        assert!(inked(&canvas, (first, y, newest - first, 3)) > 0);
        assert_eq!(model.readings.shown(), 0..13);
    }

    #[test]
    fn the_axis_of_the_figure_goes_up_to_a_fixed_most_or_to_the_largest_reading() {
        let ago = every_five(13);
        let row = |series: &[&[f64]], top, value: f64| {
            let model = Model {
                readings: Readings {
                    top,
                    ..chart(series, &ago).readings
                },
                ..chart(series, &ago)
            };
            let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
            let (left, _, width, _) = room(&laid);
            // The row of pixels just inside the room at the top and foot.
            let y = at(&laid, 0.0, value).1.clamp(
                f64::from(laid.room.1),
                f64::from(laid.room.1) + f64::from(laid.room.3) - 1.0,
            );
            let row = along(&canvas, pixel(y, 1.0), left + 1..left + width - 6);
            (row.iter().filter(|inked| **inked).count(), row.len())
        };
        let full = |(inked, all): (usize, usize)| inked == all;
        let none = |(inked, _): (usize, usize)| inked == 0;
        // Of a fixed most of 2, a reading of 1 is half way up.
        let ones = [1.0; 13];
        assert!(full(row(&[&ones], Top::Fixed(2.0), 0.5)));
        assert!(none(row(&[&ones], Top::Fixed(2.0), 1.0)));
        // A reading past the most is drawn at it.
        let threes = [3.0; 13];
        assert!(full(row(&[&threes], Top::Fixed(1.0), 1.0)));
        assert!(none(row(&[&threes], Top::Fixed(1.0), 0.5)));
        // To the largest reading of any series, which is at the top.
        let rising: Vec<f64> = (0..13).map(f64::from).collect();
        let most = |series: &[&[f64]], top| {
            let readings = Readings {
                series,
                ago: &ago,
                span: MINUTE,
                top,
            };
            readings.most()
        };
        assert_eq!(most(&[&ones, &rising], Top::Largest), 12.0);
        assert_eq!(most(&[&threes], Top::Largest), 3.0);
        assert!(full(row(&[&threes], Top::Largest, 1.0)));
        assert_eq!(most(&[&ones], Top::Fixed(2.0)), 2.0);
        // Where every reading is nothing, the line lies on the foot, and so
        // does a reading that is not a number.
        let zeros = [0.0; 13];
        assert_eq!(most(&[&zeros], Top::Largest), 0.0);
        assert!(full(row(&[&zeros], Top::Largest, 0.0)));
        assert!(none(row(&[&zeros], Top::Largest, 0.5)));
        let nothing = [f64::NAN; 13];
        assert!(full(row(&[&nothing], Top::Fixed(1.0), 0.0)));
        assert_eq!(most(&[], Top::Largest), 0.0);
    }

    #[test]
    fn readings_older_than_the_axis_of_time_reaches_are_left_out() {
        // Ninety seconds of readings, the axis a minute long.
        let ago = every_five(19);
        let mut values = [1.0; 19];
        values[..6].fill(0.0);
        values[0] = 5.0;
        let series = [&values[..]];
        let model = Model {
            readings: Readings {
                top: Top::Largest,
                ..chart(&series, &ago).readings
            },
            ..chart(&series, &ago)
        };
        assert_eq!(model.readings.shown(), 6..19);
        // The largest older is not the top.
        assert_eq!(model.readings.most(), 1.0);
        // Nothing of the line from the older ones, left of the axes.
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let (left, top, _, height) = room(&laid);
        let middle = (left - 20, top + height / 2 - 10, 18, 20);
        assert_eq!(inked(&canvas, middle), 0);
        // A span of nothing shows the newest alone, at the right.
        let now = Readings {
            span: Duration::ZERO,
            ..model.readings
        };
        assert_eq!(now.shown(), 18..19);
    }

    #[test]
    fn series_are_told_apart_by_their_dashes() {
        let ago = every_five(13);
        let (low, middle, high) = ([0.2; 13], [0.5; 13], [0.8; 13]);
        let series = [&low[..], &middle[..], &high[..]];
        let model = chart(&series, &ago);
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let (left, _, width, _) = room(&laid);
        let row = |value| {
            let y = pixel(at(&laid, 0.0, value).1, 1.0);
            gaps_and_longest(&along(&canvas, y, left + 1..left + width - 6))
        };
        // The first unbroken; the second in dashes; the third in dots.
        assert_eq!(row(0.2).0, 0);
        let (gaps, longest) = row(0.5);
        assert!(gaps > 10 && longest >= 8, "{gaps} {longest}");
        let (gaps, longest) = row(0.8);
        assert!(gaps > 30 && longest <= 4, "{gaps} {longest}");
        // A fourth is drawn as the first again.
        let fourth = [0.35; 13];
        let series = [&low[..], &middle[..], &high[..], &fourth[..]];
        let model = chart(&series, &ago);
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let y = pixel(at(&laid, 0.0, 0.35).1, 1.0);
        let row = along(&canvas, y, left + 1..left + width - 6);
        assert_eq!(gaps_and_longest(&row).0, 0);
    }

    #[test]
    fn each_series_has_a_mark_at_its_newest_reading() {
        let ago = every_five(13);
        let (low, middle, high) = ([0.2; 13], [0.5; 13], [0.8; 2]);
        let series = [&low[..], &middle[..], &high[..]];
        let model = chart(&series, &ago);
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let ground = argb(ground());
        for value in [0.2, 0.5, 0.8] {
            // Wider than the line: inked further above it than the line is,
            // there and not before it.
            let (x, y) = at(&laid, 0.0, value);
            let above = pixel(y - 2.5, 1.0);
            let x = pixel(x, 1.0) - 1;
            assert_ne!(canvas.at(x, above), ground, "{value}");
            assert_eq!(canvas.at(x - 30, above), ground, "{value}");
        }
    }

    #[test]
    fn the_room_under_the_first_series_is_filled_where_the_caller_asks() {
        let theme = Theme::default();
        let ago = every_five(13);
        let (first, second) = ([0.5; 13], [0.8; 13]);
        let series = [&first[..], &second[..]];
        let model = Model {
            filled: true,
            ..chart(&series, &ago)
        };
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let tint = over(
            theme.style(Part::ChartLine, States::NONE).background,
            ground(),
        );
        let (x, under) = at(&laid, 30.0, 0.25);
        let (x, under) = (pixel(x, 1.0), pixel(under, 1.0));
        assert_eq!(canvas.at(x, under), tint);
        // Just over the axis, too.
        let foot = laid.room.1.unsigned_abs() + laid.room.3 - 1;
        assert_eq!(canvas.at(x, foot), tint);
        // Not over the first, under the second.
        let between = pixel(at(&laid, 30.0, 0.65).1, 1.0);
        assert_eq!(canvas.at(x, between), argb(ground()));
        // Unasked, nothing is.
        let plain = chart(&series, &ago);
        let (canvas, _) = painted(&plain, SIZE, &Viewing::default(), Scale::ONE);
        assert_eq!(canvas.at(x, under), argb(ground()));
    }

    #[test]
    fn a_column_under_two_pieces_of_the_line_is_filled_once_from_the_higher() {
        // Read out of order, the third before the second: the line goes
        // back, and its last piece is over the first's columns again.
        let ago = [60, 30, 45, 0].map(Duration::from_secs);
        let first = [0.8, 0.8, 0.2, 0.2];
        let series = [&first[..]];
        let model = Model {
            filled: true,
            ..chart(&series, &ago)
        };
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let theme = Theme::default();
        let tint = over(
            theme.style(Part::ChartLine, States::NONE).background,
            ground(),
        );
        let (x, high) = at(&laid, 40.0, 0.5);
        let low = at(&laid, 40.0, 0.1).1;
        let x = pixel(x, 1.0);
        assert_eq!(canvas.at(x, pixel(high, 1.0)), tint, "under the higher");
        assert_eq!(canvas.at(x, pixel(low, 1.0)), tint, "under both, once");
    }

    #[test]
    fn a_point_is_on_the_nearest_reading_within_the_axes_and_nothing_outside_them() {
        let theme = Theme::default();
        let mut text = Text::new();
        let ago = every_five(13);
        let values = [0.5; 13];
        let series = [&values[..]];
        let model = chart(&series, &ago);
        let laid = lay_out(&mut text, &theme, SIZE, &model);
        let (left, top, width, height) = laid.plot;
        let x = |ago: f64| {
            #[expect(clippy::cast_possible_truncation, reason = "a place in a small chart")]
            let x = at(&laid, ago, 0.0).0.round() as i32;
            x
        };
        let on = |point| hit((&model, &laid), point);
        assert_eq!(on((x(20.0), top + 10)), Some(8));
        // Nearer the one before, and nearer the one after.
        assert_eq!(on((x(22.0), top + 10)), Some(8));
        assert_eq!(on((x(17.0), top + 10)), Some(9));
        // At the axes, the oldest; at their right, the newest; anywhere
        // up and down.
        assert_eq!(on((left, top)), Some(0));
        let right = left + width.cast_signed() - 1;
        let foot = top + height.cast_signed() - 1;
        assert_eq!(on((right, foot)), Some(12));
        // Outside the axes, nothing.
        assert_eq!(on((left - 1, top + 10)), None);
        assert_eq!(on((right + 1, top + 10)), None);
        assert_eq!(on((x(20.0), top - 1)), None);
        assert_eq!(on((x(20.0), foot + 1)), None);
        // Readings older than the axis reaches are not pointed at.
        let older = every_five(19);
        let values = [0.5; 19];
        let series = [&values[..]];
        let model = chart(&series, &older);
        assert_eq!(hit((&model, &laid), (left, top)), Some(6));
        // With no readings, nothing.
        let empty = chart(&[], &[]);
        assert_eq!(hit((&empty, &laid), (x(20.0), top + 10)), None);
    }

    #[test]
    fn the_moment_pointed_at_is_a_line_a_pixel_wide_from_the_top_of_the_room_to_the_axis_of_time() {
        let ago = every_five(13);
        let rising: Vec<f64> = (0..13).map(|at| f64::from(at) / 12.0).collect();
        let series = [&rising[..]];
        let model = chart(&series, &ago);
        let pointed = Viewing {
            pointed: Some(6),
            ..Viewing::default()
        };
        let twice = Scale::new(2.0);
        let (canvas, laid) = painted(&model, SIZE, &pointed, twice);
        let hair = argb(color(Part::ChartCrosshair));
        let ground = argb(ground());
        // Half a minute ago, half way up, in pixels at twice.
        let (x, y) = at(&laid, 30.0, 0.5);
        let (x, y) = (pixel(x, 2.0), pixel(y, 2.0));
        let (left, top, _, height) = room(&laid);
        let (left, top, foot) = (left * 2, top * 2, (top + height) * 2);
        // From the top of the room down to the axis of time, but where the
        // line of the readings crosses it; the columns beside it untouched.
        let clear = |down: u32| down.abs_diff(y) > 8;
        for down in (top..foot).filter(|down| clear(*down)) {
            assert_eq!(canvas.at(x, down), hair, "{down}");
            assert_eq!(canvas.at(x - 1, down), ground, "{down}");
            assert_eq!(canvas.at(x + 1, down), ground, "{down}");
        }
        let axis = argb(
            Theme::default()
                .style(Part::ChartAxis, States::NONE)
                .border
                .bottom
                .color,
        );
        assert_eq!(canvas.at(x, foot), axis);
        assert_eq!(canvas.at(x, top - 2), ground, "not above the room");
        // Nothing across to the axis of the figure, and no box of what is
        // said of it: that is the caller's to say elsewhere.
        for across in left..x - 20 {
            assert_eq!(canvas.at(across, y), ground, "{across}");
        }
        let readout = Theme::default()
            .style(Part::ChartReadout, States::NONE)
            .background;
        let boxed = (0..canvas.height())
            .flat_map(|down| (0..canvas.width()).map(move |across| (across, down)))
            .filter(|&(across, down)| canvas.at(across, down) == argb(readout));
        assert_eq!(boxed.count(), 0);
        // Pointed at nothing, none.
        let (canvas, _) = painted(&model, SIZE, &Viewing::default(), twice);
        assert_eq!(canvas.at(x, top + 4), ground);
        // At a moment no series has a reading at, the line all the same:
        // the moment is the time, which every chart shown marks.
        let short = [0.5; 2];
        let series = [&short[..]];
        let model = chart(&series, &ago);
        let (canvas, _) = painted(&model, SIZE, &pointed, twice);
        assert_eq!(canvas.at(x, top + 4), hair);
        // Nor at a place among none shown.
        let gone = Viewing {
            pointed: Some(40),
            ..Viewing::default()
        };
        let (canvas, _) = painted(&model, SIZE, &gone, twice);
        let anywhere = (left..left + 40).any(|across| canvas.at(across, top + 4) == hair);
        assert!(!anywhere);
    }

    #[test]
    fn where_the_moment_pointed_at_is_marked_holds_all_its_line_changes_at_any_scale() {
        let ago = every_five(13);
        let rising: Vec<f64> = (0..13).map(|at| f64::from(at) / 12.0).collect();
        let series = [&rising[..]];
        let model = chart(&series, &ago);
        for scale in [1.0, 1.25, 1.5, 2.0].map(Scale::new) {
            let (none, laid) = painted(&model, SIZE, &Viewing::default(), scale);
            assert_eq!(marked((&model, &laid), &Viewing::default()), None);
            for place in 0..13 {
                let pointed = Viewing {
                    pointed: Some(place),
                    ..Viewing::default()
                };
                let (canvas, _) = painted(&model, SIZE, &pointed, scale);
                let (left, top, wide, tall) = marked((&model, &laid), &pointed).unwrap();
                let (right, bottom) = (left + wide.cast_signed(), top + tall.cast_signed());
                let (left, top) = (scale.pixels(left), scale.pixels(top));
                let (right, bottom) = (scale.pixels(right), scale.pixels(bottom));
                let (width, height) = (canvas.width(), canvas.height());
                let pixels = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
                let changed: Vec<_> = pixels
                    .filter(|&(x, y)| canvas.at(x, y) != none.at(x, y))
                    .collect();
                assert_ne!(changed, []);
                for (x, y) in changed {
                    let (x, y) = (x.cast_signed(), y.cast_signed());
                    let within = (left..right).contains(&x) && (top..bottom).contains(&y);
                    assert!(within, "{scale:?} {place} at {x}, {y}");
                }
            }
        }
    }

    #[test]
    fn the_arrows_move_the_reading_pointed_at_a_reading_at_a_time_and_escape_puts_it_away() {
        let ago = every_five(13);
        let values = [0.5; 13];
        let series = [&values[..]];
        let readings = chart(&series, &ago).readings;
        let mut viewing = Viewing::default();
        let mut press = |key| (viewing.key(key, &readings), viewing.pointed);
        // From nothing, Left and Right to the newest, Home to the oldest.
        assert_eq!(press(Key::Left), (Keyed::Taken, Some(12)));
        assert_eq!(press(Key::Left), (Keyed::Taken, Some(11)));
        assert_eq!(press(Key::Home), (Keyed::Taken, Some(0)));
        assert_eq!(press(Key::Left), (Keyed::Taken, Some(0)), "no further");
        assert_eq!(press(Key::Right), (Keyed::Taken, Some(1)));
        assert_eq!(press(Key::End), (Keyed::Taken, Some(12)));
        assert_eq!(press(Key::Right), (Keyed::Taken, Some(12)), "no further");
        assert_eq!(press(Key::Escape), (Keyed::Taken, None));
        // With nothing to put away, Escape is the caller's.
        assert_eq!(press(Key::Escape), (Keyed::Passed, None));
        assert_eq!(press(Key::Right), (Keyed::Taken, Some(12)));
        viewing.pointed = None;
        assert_eq!(viewing.key(Key::Home, &readings), Keyed::Taken);
        assert_eq!(viewing.pointed, Some(0));
        viewing.pointed = None;
        assert_eq!(viewing.key(Key::End, &readings), Keyed::Taken);
        assert_eq!(viewing.pointed, Some(12));
        // A place past the readings is taken as the newest.
        viewing.pointed = Some(50);
        viewing.key(Key::Left, &readings);
        assert_eq!(viewing.pointed, Some(11));
        // Only among those shown.
        let older = every_five(19);
        let values = [0.5; 19];
        let series = [&values[..]];
        let readings = chart(&series, &older).readings;
        viewing.key(Key::Home, &readings);
        assert_eq!(viewing.pointed, Some(6));
        viewing.pointed = Some(2);
        viewing.key(Key::Right, &readings);
        assert_eq!(viewing.pointed, Some(7));
        // With no readings, the arrows are the caller's.
        let none = chart(&[], &[]).readings;
        let mut viewing = Viewing::default();
        for key in [Key::Left, Key::Right, Key::Home, Key::End, Key::Escape] {
            assert_eq!(viewing.key(key, &none), Keyed::Passed, "{key:?}");
            assert_eq!(viewing.pointed, None);
        }
    }

    #[test]
    fn the_chart_the_keyboard_is_on_is_ringed_in_the_accent() {
        let ago = every_five(13);
        let values = [0.5; 13];
        let series = [&values[..]];
        let model = chart(&series, &ago);
        let focused = Viewing {
            focused: true,
            ..Viewing::default()
        };
        let ring = Theme::default().style(Part::Chart, States::NONE.with(State::Focused));
        let (canvas, _) = painted(&model, SIZE, &focused, Scale::ONE);
        for (x, y) in [(0, 100), (1, 100), (398, 100), (200, 0), (200, 199)] {
            assert_eq!(canvas.at(x, y), argb(ring.border.left.color), "({x}, {y})");
        }
        assert_eq!(canvas.at(2, 100), argb(ground()));
        let (canvas, _) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        assert_eq!(canvas.at(0, 100), argb(ground()));
    }

    #[test]
    fn the_figures_are_written_beside_the_ends_of_their_axis_and_the_times_under_theirs() {
        let theme = Theme::default();
        let ago = every_five(13);
        let model = chart(&[], &ago);
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let (left, top, width, height) = laid.plot;
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let foot = top + height;
        let line = theme.font(Part::ChartAxis, States::NONE).line();
        let mono = theme.monospace_font(Part::ChartAxis, States::NONE);
        let mut text = Text::new();
        let (top_wide, zero_wide) = (text.measure("100%", &mono), text.measure("0%", &mono));
        // The top figure at the top, the foot's at the foot, each ending
        // before the axis; nothing between them.
        let gutter = |top: u32, wide: u32| (left - GAP - wide, top - line / 2, wide, line);
        assert!(inked(&canvas, gutter(top, top_wide)) > 0);
        assert!(inked(&canvas, gutter(foot, zero_wide)) > 0);
        assert_eq!(
            inked(&canvas, (left - GAP, top - line / 2, GAP, height + line)),
            0
        );
        assert_eq!(
            inked(&canvas, (8, top + line, left - 8, height - 2 * line)),
            0
        );
        // The oldest time under the axis at its left, and the newest at
        // its right; nothing between.
        let under = |from: u32, wide: u32| inked(&canvas, (from, foot + 1, wide, line - 1));
        assert!(under(left, 20) > 0);
        assert!(under(left + width - 20, 20) > 0);
        assert_eq!(under(left + width / 2 - 20, 40), 0);
        // Its axes: a hairline at the left and at the foot.
        let axis = theme.style(Part::ChartAxis, States::NONE).border;
        assert_eq!(canvas.at(left, top + height / 2), argb(axis.left.color));
        assert_eq!(
            canvas.at(left + width / 2, foot - 1),
            argb(axis.bottom.color)
        );
    }

    #[test]
    fn a_chart_with_no_readings_is_its_ground_and_axes_alone() {
        let model = chart(&[], &[]);
        let (canvas, laid) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        let (left, top, width, height) = room(&laid);
        assert_eq!(inked(&canvas, (left, top, width, height)), 0);
        assert_eq!(canvas.at(left, top), argb(ground()));
        let viewing = Viewing {
            pointed: Some(0),
            ..Viewing::default()
        };
        let (canvas, _) = painted(&model, SIZE, &viewing, Scale::ONE);
        assert_eq!(inked(&canvas, (left, top, width, height)), 0, "no moment");
        assert_eq!(told(&model, &viewing).pointed, None);
        // Nor where a series has no readings yet, though the times do.
        let ago = every_five(13);
        let series = [&[][..]];
        let model = Model {
            filled: true,
            ..chart(&series, &ago)
        };
        let (canvas, _) = painted(&model, SIZE, &Viewing::default(), Scale::ONE);
        assert_eq!(inked(&canvas, (left, top, width, height)), 0);
    }

    #[test]
    fn a_screen_reader_is_told_the_chart_its_newest_reading_and_the_one_pointed_at() {
        let ago = every_five(13);
        let values = [0.5; 13];
        let series = [&values[..]];
        let model = chart(&series, &ago);
        let mut viewing = Viewing::default();
        assert_eq!(
            told(&model, &viewing),
            Told {
                role: "chart",
                name: "Processor",
                newest: "14%",
                pointed: None,
            }
        );
        viewing.pointed = Some(4);
        assert_eq!(
            told(&model, &viewing).pointed,
            Some(Pointed {
                place: 4,
                said: &SAID,
            })
        );
        // A place not shown is not told.
        viewing.pointed = Some(13);
        assert_eq!(told(&model, &viewing).pointed, None);
    }

    #[test]
    fn a_spark_line_is_the_readings_alone_with_nothing_round_them() {
        let theme = Theme::default();
        let ago = every_five(13);
        let (low, high) = ([0.25; 13], [0.75; 13]);
        let series = [&low[..], &high[..]];
        let readings = Readings {
            series: &series,
            ago: &ago,
            span: MINUTE,
            top: Top::Fixed(1.0),
        };
        let size = (100, 40);
        let canvas = spark(&theme, &readings, size, false, Scale::ONE);
        assert_eq!((canvas.width(), canvas.height()), size);
        let line = argb(color(Part::ChartLine));
        // Inside its edges by half a mark, a reading of a quarter is drawn a
        // quarter of the way up, and three quarters three quarters up.
        let row = |canvas: &Canvas, share: f64| {
            let y = 3.0 + 34.0 * (1.0 - share);
            (10..80)
                .filter(|&x| canvas.at(x, pixel(y, 1.0)) == line)
                .count()
        };
        assert!(row(&canvas, 0.25) > 60, "the first, unbroken");
        assert!(row(&canvas, 0.75) > 20, "the second, in dashes");
        assert_eq!(row(&canvas, 0.5), 0);
        // No box, no axes, nothing written: nothing at its corners or along
        // its foot and left.
        let clear = |canvas: &Canvas| {
            let left = (0..40).all(|y| canvas.at(0, y) >> 24 == 0);
            let foot = (0..100).all(|x| canvas.at(x, 39) >> 24 == 0);
            left && foot
        };
        assert!(clear(&canvas));
        // Filled where asked, under the first.
        let tint = theme.style(Part::ChartLine, States::NONE).background;
        let filled = spark(&theme, &readings, size, true, Scale::ONE);
        assert_eq!(filled.at(50, 36) >> 24, u32::from(tint.alpha));
        assert_eq!(canvas.at(50, 36) >> 24, 0);
        // At twice, twice the pixels.
        let twice = spark(&theme, &readings, size, false, Scale::new(2.0));
        assert_eq!((twice.width(), twice.height()), (200, 80));
        // With no readings, nothing at all.
        let none = Readings {
            series: &[],
            ago: &[],
            ..readings
        };
        let empty = spark(&theme, &none, size, true, Scale::ONE);
        assert!((0..40).all(|y| (0..100).all(|x| empty.at(x, y) >> 24 == 0)));
    }

    #[test]
    fn the_readings_are_the_rows_of_a_table_the_newest_first() {
        let ago = [10, 5, 0].map(Duration::from_secs);
        let (first, second) = ([0.1, 0.2, 0.3], [0.9]);
        let series = [&first[..], &second[..]];
        let readings = chart(&series, &ago).readings;
        let when = |ago: Duration| format!("{} s", ago.as_secs());
        let value = |series: usize, value: f64| format!("{series}: {value}");
        let cells = |rows: Vec<Row>| {
            rows.into_iter()
                .map(|row| {
                    assert!(!row.ended);
                    row.cells
                })
                .collect::<Vec<_>>()
        };
        assert_eq!(
            cells(rows(&readings, when, value)),
            [
                vec!["0 s", "0: 0.3", "1: 0.9"],
                vec!["5 s", "0: 0.2", ""],
                vec!["10 s", "0: 0.1", ""],
            ]
        );
        // Those shown, and no others.
        let recent = Readings {
            span: Duration::from_secs(5),
            ..readings
        };
        assert_eq!(cells(rows(&recent, when, value)).len(), 2);
    }
}
