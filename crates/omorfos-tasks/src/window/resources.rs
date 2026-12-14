//! The view of the machine's resources (ADR 138): under the row of
//! controls, whose View menu chooses how the graphs are shown, a list of
//! graphs that scrolls, each in a tile under its title
//! and what it says now, the featured first, then More, its graphs and what
//! has no history to draw, in words. As a list, a graph is a row of its
//! own; as a grid, as many stand side by side in a row as the width holds,
//! each as wide as the theme's `chart` at the least, two at least, or it
//! is the list.
//!
//! Each graph is a stop of Tab. The pointer over one points at a moment,
//! the reading it is nearest, and the arrows, Home and End on any move it
//! from the keyboard, Escape putting it away: one moment for every graph,
//! as each graph's readings are taken together. Every graph shown marks it
//! with a fine line across it, and its head says its figure then, and when
//! that was, in place of its newest, so that all can be compared and
//! nothing is drawn over any graph (ADR 138); the pointer leaving the
//! graphs puts it away, the newest figures back. It is drawn again only as
//! the moment changes. Show as tables, in the View menu, or g, puts each
//! graph's readings as a table in its place, the newest first, which the
//! arrows, the pages, Home and End scroll. The list scrolls by whole rows,
//! a bar at its right saying where in it one is, and a shade at each edge
//! past which there is more (ADR 123).
//!
//! The moment moved by the keyboard, or a reading chosen in a table, stays
//! that reading as readings arrive, until it is older than the graphs show;
//! the pointer's is whatever reading is under it, as they move beneath it.
//! Each graph is known by what it is of, not by its place (ADR 138). Its
//! graphs are made only while the view is shown, and a table's rows only as
//! it is shown after its readings change.

use std::time::Duration;

use omorfos_config::{Part, States};
use omorfos_shell::typing::Key;
use omorfos_ui::chart::{self, Readings, Top};
use omorfos_ui::field::{Reach, Way};
use omorfos_ui::table::{self, Holds};
use omorfos_ui::{Area, Canvas, Scale, inset, scrolling};

use super::figures::{self, Chart, Kind, SPAN};
use super::{By, GAP, Layout, PAGE_DOWN, PAGE_UP, Pane, Places, Shown, Stop, Target};

/// How tall a featured graph is, and one under More, in units of layout.
const FEATURED: u32 = 124;
const SMALL: u32 = 88;

/// How far the wheel turns to scroll the list by one of what is in it.
const STEP: f64 = 40.0;

/// How wide the column of when a reading was taken is at the least, and
/// each of a table's columns of figures.
const WHEN: u32 = 96;
const FIGURES: u32 = 112;

/// What is in a row of the list of graphs, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    /// Graphs side by side, by their places among them, from the first
    /// up to the second: one in a list.
    Charts(usize, usize),
    /// The heading of what matters less.
    More,
    /// A line of what is said in words, by its place among them.
    Said(usize),
}

/// The pieces a graph is shown with: its lines, as the chart widget takes
/// them, and what is written at the top and foot of its axis of the figure.
struct Pieces<'a> {
    series: Vec<&'a [f64]>,
    figures: &'a (String, String),
}

impl Pane {
    /// How tall the head of a graph's tile is: as tall as what it says
    /// now, in a tile's figure, or its title, if that is taller.
    fn graph_head(&self) -> u32 {
        let figure = self.theme.font(Part::TasksFigure, States::NONE).line();
        figure.max(self.theme.font(Part::TasksHeading, States::NONE).line())
    }

    /// How many graphs a list `width` wide holds side by side, each as wide
    /// as the theme's `chart` at the least in its tile: one at least.
    pub(super) fn fit_across(&self, width: u32) -> usize {
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        let least = self.theme.style(Part::Chart, States::NONE).min_width;
        let tile = least.saturating_add(pad.across()).saturating_add(GAP);
        let fits = width.saturating_add(GAP) / tile.max(1);
        usize::try_from(fits).unwrap_or(usize::MAX).max(1)
    }

    /// How tall the tile of a featured graph is: its padding, its head and
    /// its graph.
    pub(super) fn featured_tile(&self) -> u32 {
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        pad.down() + self.graph_head() + FEATURED
    }

    /// Whether two graphs can stand side by side in the list, in the window
    /// as wide as it was last laid out: so that a grid is a grid, and the
    /// View menu says the list where it is not (ADR 138).
    pub(super) fn grid_fits(&self) -> bool {
        let room = self.room();
        let list = self.content_width().saturating_sub(room.left + room.right);
        self.fit_across(list.saturating_sub(GAP)) >= 2
    }

    /// How the graphs are laid out as shown: as a grid where it is chosen
    /// and two fit side by side; otherwise as a list.
    pub(super) fn shown_layout(&self) -> Layout {
        if self.layout == Layout::Grid && self.grid_fits() {
            Layout::Grid
        } else {
            Layout::List
        }
    }

    /// How many graphs stand in a row of the list `width` wide, its bar's
    /// room taken: one in a list, and in a grid as many as fit, or one
    /// where fewer than two do.
    fn across(&self, width: u32) -> usize {
        match self.layout {
            Layout::List => 1,
            Layout::Grid => self.fit_across(width),
        }
    }

    /// How large a graph is, in a tile `width` wide, featured or not.
    fn graph_size(&self, width: u32, featured: bool) -> (u32, u32) {
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        let tall = if featured { FEATURED } else { SMALL };
        (width.saturating_sub(pad.across()), tall)
    }

    /// What is in each row of the list of graphs `width` wide, and how
    /// tall it is: graphs side by side, each in its tile under its head,
    /// as many as [`Self::across`] says, the featured and those under More
    /// in rows of their own.
    fn items(&self, width: u32) -> Vec<(Item, u32)> {
        let charts = &self.resources.charts;
        let heading = self.theme.font(Part::TableHeader, States::NONE).line();
        let line = self.theme.font(Part::Table, States::NONE).line();
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        let tile = |graph: u32| pad.down() + self.graph_head() + graph;
        let across = self.across(width);
        let rows = |(from, to): (usize, usize), tall: u32| {
            (from..to)
                .step_by(across)
                .map(move |first| (Item::Charts(first, (first + across).min(to)), tall))
        };
        let featured = charts.iter().take_while(|chart| chart.featured).count();
        let mut items: Vec<(Item, u32)> = rows((0, featured), tile(FEATURED)).collect();
        let said = &self.resources.words;
        if featured < charts.len() || !said.is_empty() {
            items.push((Item::More, heading));
        }
        items.extend(rows((featured, charts.len()), tile(SMALL)));
        items.extend((0..said.len()).map(|place| (Item::Said(place), line)));
        items
    }

    /// How wide each graph's tile is in a row of the list `width` wide, as
    /// many as [`Self::across`] says sharing it, [`GAP`] between each two.
    fn tile_width(&self, width: u32) -> u32 {
        let across = u32::try_from(self.across(width)).unwrap_or(1);
        width.saturating_sub(GAP * (across - 1)) / across
    }

    /// The first of `items` in sight at the most in a list `room` tall: the
    /// first from which the rest all fit.
    fn last_first(items: &[(Item, u32)], room: u32) -> usize {
        let mut below = 0_u32;
        let mut first = items.len();
        for (at, (_, tall)) in items.iter().enumerate().rev() {
            below = below.saturating_add(*tall).saturating_add(GAP);
            if below.saturating_sub(GAP) > room {
                break;
            }
            first = at;
        }
        first.min(items.len().saturating_sub(1))
    }

    /// How wide the graphs' tiles span and how tall the list of graphs was
    /// when last painted.
    fn list_room(&self) -> Option<(u32, u32)> {
        self.laid
            .as_ref()
            .map(|(places, _)| (chart_width(places), places.list.3))
    }

    /// Scrolls the list of graphs, its graphs `width` across and the list
    /// where `shown` says, by as far as the wheel turned, `down` units, by
    /// whole rows, what is left over kept for the next turn; no further
    /// than its top, nor than its foot.
    pub(super) fn wheel_resources(&mut self, down: f64, (width, shown): (u32, Area)) {
        let room = shown.3;
        let last = Self::last_first(&self.items(width), room);
        self.wheeled += down;
        let steps = (self.wheeled / STEP).trunc();
        self.wheeled -= steps * STEP;
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a number of graphs, which saturates at the ends"
        )]
        let steps = steps as i64;
        let first = i64::try_from(self.first).unwrap_or(i64::MAX);
        let wanted = first.saturating_add(steps);
        let last = i64::try_from(last).unwrap_or(i64::MAX);
        let kept = wanted.clamp(0, last);
        if kept != wanted {
            self.wheeled = 0.0;
        }
        let kept = usize::try_from(kept).unwrap_or(0);
        // Scrolled, the graph under the pointer is another, found as the
        // list is painted again: the lines of this one are put away.
        // All of which is in the list, painted again alone.
        if kept != self.first {
            self.changed_in([shown]);
            self.put_away_pointed();
            self.hovered = Target::Resources;
        }
        self.first = kept;
    }

    /// Makes the graphs of the resources again, of the readings shown now,
    /// and keeps what each was showing (ADR 138): each graph known by what
    /// it is of, not by its place, so that one coming or going before it
    /// moves neither the keyboard nor what is chosen in its table; the
    /// moment the keyboard moved, and the reading chosen in a table,
    /// followed as readings join at the newest end and the oldest are let
    /// go, and nothing once it is older than the graphs show. The pointer's
    /// moment is left to be found again under it, once painted.
    pub(super) fn sync_resources(&mut self) {
        let read = self.watch.readings;
        let resources = figures::resources(&self.watch, &self.words);
        let taken = figures::taken(self.watch.gauges.history());
        let (added, dropped) = self.resources_of.map_or((0, 0), |(of, kept)| {
            let added = usize::try_from(read.saturating_sub(of)).unwrap_or(usize::MAX);
            (
                added,
                kept.saturating_add(added).saturating_sub(taken.len()),
            )
        });
        let shown = readings(&[], &taken, Top::Largest).shown();
        let kinds: Vec<Kind> = self
            .resources
            .charts
            .iter()
            .map(|chart| chart.kind)
            .collect();
        let was = |kind: Kind| kinds.iter().position(|each| *each == kind);
        if self.moment_by == By::Keys {
            self.moment = self
                .moment
                .and_then(|place| place.checked_sub(dropped))
                .filter(|place| shown.contains(place));
        }
        // A table's rows are the newest first: each reading added moves the
        // rest down by one. One moved past the last is older than the graph
        // shows, as it stays, and so chosen no longer. A graph new since
        // starts at its newest; and a table on its newest row, as one
        // nobody has moved, keeps the newest: its first row in sight is
        // never below the one chosen, so it is at its top too.
        let tables = resources.charts.iter().map(|chart| {
            let at = was(chart.kind).and_then(|at| self.chart_tables.get(at));
            at.copied()
                .map_or_else(table::Viewing::default, |mut viewing| {
                    if viewing.chosen != 0 {
                        viewing.chosen = viewing.chosen.saturating_add(added);
                        viewing.first = viewing.first.saturating_add(added);
                    }
                    viewing
                })
        });
        let tables = tables.collect();
        let count = resources.charts.len();
        let moved = |place: usize| {
            let kind = kinds.get(place)?;
            resources
                .charts
                .iter()
                .position(|chart| chart.kind == *kind)
        };
        // The keyboard on a graph gone, as the battery taken out, is left
        // on the one now in its place, or the last left, or Hold, the stop
        // before them.
        if let Stop::Chart(place) = self.focus {
            let place = moved(place).unwrap_or(place);
            self.focus = if place < count {
                Stop::Chart(place)
            } else {
                count.checked_sub(1).map_or(Stop::Hold, Stop::Chart)
            };
        }
        if let Target::Chart(place, pointed) = self.hovered {
            self.hovered = moved(place).map_or(Target::Resources, |at| Target::Chart(at, pointed));
        }
        self.chart_tables = tables;
        self.chart_rows.clear();
        self.chart_rows.resize_with(count, || None);
        self.resources = resources;
        self.taken = taken;
        self.resources_of = Some((read, self.taken.len()));
        // What is written along each graph's axis of the figure, once a
        // reading, not each time it is painted.
        let axes = self.resources.charts.iter().map(|chart| self.axis(chart));
        self.axes = axes.collect();
    }

    /// Scrolls the list of graphs as little as keeps the graph at `place`
    /// whole in sight.
    pub(super) fn keep_in_sight(&mut self, place: usize) {
        let Some((width, room)) = self.list_room() else {
            return;
        };
        let items = self.items(width);
        // Its row: among the featured, or after them and the heading of
        // More.
        let charts = &self.resources.charts;
        let featured = charts.iter().take_while(|chart| chart.featured).count();
        let across = self.across(width);
        let at = if place < featured {
            place / across
        } else {
            featured.div_ceil(across) + 1 + (place - featured) / across
        };
        self.first = self.first.min(at);
        let reach = |first: usize| {
            items[first..=at]
                .iter()
                .fold(0_u32, |sum, (_, tall)| sum.saturating_add(*tall + GAP))
                .saturating_sub(GAP)
        };
        while self.first < at && reach(self.first) > room {
            self.first += 1;
        }
    }

    /// What of the view of the resources the point `(x, y)` is on, as it
    /// was last painted as `places` says.
    pub(super) fn resources_target(&self, (x, y): (i32, i32), places: &Places) -> Target {
        let within = |(left, top, width, height): Area| {
            (left..left.saturating_add_unsigned(width)).contains(&x)
                && (top..top.saturating_add_unsigned(height)).contains(&y)
        };
        if !within(places.list) {
            return Target::Nothing;
        }
        let over = places.charts.iter().find(|(_, area)| within(*area));
        let Some(&(place, (left, top, ..))) = over else {
            return Target::Resources;
        };
        let laid = self
            .charts_laid
            .iter()
            .find(|(laid, _)| *laid == place)
            .map(|(_, laid)| laid);
        // Which reading is nearest across is had from when each was taken
        // and where the graph was laid out alone: nothing is written, nor
        // its lines gathered, as the pointer moves.
        let pointed = laid
            .filter(|_| self.shown == Shown::Graphs)
            .and_then(|laid| {
                let model = chart::Model {
                    readings: readings(&[], &self.taken, Top::Largest),
                    name: "",
                    newest: "",
                    figures: ("", ""),
                    figures_least: 0,
                    times: ("", ""),
                    filled: false,
                    said: &[],
                };
                chart::hit((&model, laid), (x - left, y - top))
            });
        Target::Chart(place, pointed)
    }

    /// What is written at the top and foot of the axis of the figure of
    /// `chart`, its readings taken as they now are.
    fn axis(&self, chart: &Chart) -> (String, String) {
        #[cfg(test)]
        PIECES_MADE.set(PIECES_MADE.get() + 1);
        let series: Vec<&[f64]> = chart.series.iter().map(Vec::as_slice).collect();
        let most = match chart.top {
            Top::Fixed(most) => most,
            Top::Largest => readings(&series, &self.taken, chart.top).most(),
        };
        (
            figures::write(&self.words, chart.unit, most),
            figures::write(&self.words, chart.unit, 0.0),
        )
    }

    /// Does what `key`, numbered `code`, does with the keyboard on the
    /// graph at `place`: the arrows, Home and End move the moment pointed
    /// at on every graph, and Escape puts it away; or, shown as a table,
    /// the arrows, the pages, Home and End scroll its rows.
    pub(super) fn chart_key(&mut self, place: usize, key: &Key, code: u32) {
        if self.shown == Shown::Tables {
            return self.chart_table_key(place, key, code);
        }
        let chart_key = match key {
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                ..
            } => chart::Key::Home,
            Key::Move {
                way: Way::On,
                reach: Reach::Line,
                ..
            } => chart::Key::End,
            Key::Move { way: Way::Back, .. } => chart::Key::Left,
            Key::Move { way: Way::On, .. } => chart::Key::Right,
            Key::Escape => chart::Key::Escape,
            _ => return,
        };
        let Some(chart) = self.resources.charts.get(place) else {
            return;
        };
        let series: Vec<&[f64]> = chart.series.iter().map(Vec::as_slice).collect();
        let mut viewing = chart::Viewing {
            pointed: self.moment,
            focused: false,
        };
        let keyed = viewing.key(chart_key, &readings(&series, &self.taken, chart.top));
        // The moment is the keyboard's now, on every graph, though the
        // pointer rests on one, until the pointer moves.
        if keyed == chart::Keyed::Taken {
            self.stale |= viewing.pointed != self.moment;
            self.moment = viewing.pointed;
            self.moment_by = By::Keys;
        }
    }

    /// Does what `key`, numbered `code`, does to the table of the graph at
    /// `place`.
    fn chart_table_key(&mut self, place: usize, key: &Key, code: u32) {
        let table_key = match key {
            Key::Up => table::Key::Up,
            Key::Down => table::Key::Down,
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                ..
            } => table::Key::Home,
            Key::Move {
                way: Way::On,
                reach: Reach::Line,
                ..
            } => table::Key::End,
            Key::Nothing if code == PAGE_UP => table::Key::PageUp,
            Key::Nothing if code == PAGE_DOWN => table::Key::PageDown,
            _ => return,
        };
        let width = self
            .laid
            .as_ref()
            .map_or(0, |(places, _)| self.tile_width(chart_width(places)));
        let (Some(chart), Some(viewing), Some(kept)) = (
            self.resources.charts.get(place),
            self.chart_tables.get_mut(place),
            self.chart_rows.get_mut(place),
        ) else {
            return;
        };
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        let tall = if chart.featured { FEATURED } else { SMALL };
        let size = (width.saturating_sub(pad.across()), tall);
        let shown = kept_rows(kept, chart, &self.words, &self.taken);
        let columns = shown.columns();
        let laid = table::lay_out(&self.theme, size, &columns);
        let model = shown.model(&columns);
        let was = *viewing;
        // With none chosen, as where the reading chosen is older than the
        // graph shows, a key that moves the choice chooses the newest, and
        // not one counted from past the oldest.
        if viewing.keyboard == table::Keyboard::Rows && viewing.chosen >= model.rows.len() {
            viewing.choose(0, &model, &laid);
        } else {
            viewing.key(table_key, &model, &laid);
        }
        self.stale |= *viewing != was;
    }

    /// Paints the view of the resources on `canvas` at `scale`, where
    /// `places` says: as much of the list of graphs as is in sight, from the first scrolled to, with the bar that says
    /// where in it one is; and says where each graph in sight is.
    pub(super) fn paint_resources(
        &mut self,
        canvas: &mut Canvas,
        mut places: Places,
        scale: Scale,
    ) -> (Places, table::Laid) {
        let (left, top, wide, room) = places.list;
        let width = chart_width(&places);
        let items = self.items(width);
        self.first = self.first.min(Self::last_first(&items, room));
        let least = self.figures_least(&items, room);
        canvas.painting_at((left, top), (wide, room), |list| {
            let tile_width = self.tile_width(width);
            let mut down = 0_u32;
            self.charts_laid.clear();
            for (item, tall) in items.iter().skip(self.first) {
                if down >= room {
                    break;
                }
                let at = down.cast_signed();
                // What the list says between the tiles, which a reading may
                // change.
                if !matches!(item, Item::Charts(..)) {
                    places.readings.push((left, top + at, width, *tall));
                }
                match *item {
                    Item::Charts(from, to) => {
                        for (column, place) in (from..to).enumerate() {
                            let column = u32::try_from(column).unwrap_or(0);
                            let from = (column * (tile_width + GAP)).cast_signed();
                            let tile = (from, at, tile_width, *tall);
                            let style = self.theme.style(Part::TasksTile, States::NONE);
                            list.draw_box(tile, &style);
                            let (inside, head, ..) = inset(tile, style.inset());
                            let featured = self.resources.charts[place].featured;
                            let size = self.graph_size(tile_width, featured);
                            self.paint_title(list, place, ((inside, head), size.0));
                            let under = head + self.graph_head().cast_signed();
                            let laid_at = ((inside, under), size);
                            self.paint_chart(list, place, laid_at, least);
                            let (across, down) = (left + inside, top + under);
                            places.charts.push((place, (across, down, size.0, size.1)));
                            places
                                .tiles
                                .push((left + from, top + at, tile_width, *tall));
                            // Inside it, from its head to the graph's foot.
                            let below = (down + size.1.cast_signed()).abs_diff(top + head);
                            let inside = (left + from, top + head, tile_width, below);
                            places.readings.push(inside);
                        }
                    }
                    Item::More => {
                        let font = self.theme.font(Part::TableHeader, States::NONE);
                        let color = self.theme.style(Part::TableHeader, States::NONE).color;
                        let more = self.words.say("window-more", &[]);
                        self.text
                            .draw(list, &more, (0, at, width, *tall), color, font);
                    }
                    Item::Said(place) => {
                        let font = self.theme.font(Part::Table, States::NONE);
                        let color = self.theme.style(Part::Table, States::NONE).color;
                        let said = self.resources.words.get(place).map_or("", String::as_str);
                        self.text
                            .draw(list, said, (0, at, width, *tall), color, font);
                    }
                }
                down = down.saturating_add(*tall + GAP);
            }
            // A shade at each edge past which there is more, over the tiles, as
            // a card's list has (ADR 123).
            let (above, long) = reach(&items, self.first);
            places.reach = (above, long);
            let hidden = f64::from(long.saturating_sub(room));
            let shade = self.theme.style(Part::TableShade, States::NONE);
            let looks = (shade.color, shade.height);
            let shown = (0, 0, width, room);
            let scrolled = (f64::from(above), hidden);
            let shades = &mut self.shades;
            scrolling::paint_shades(list, shades, shown, scrolled, looks, scale);
        });
        self.paint_list_bar(canvas, &items, places.list);
        let laid = table::lay_out(&self.theme, (0, 0), &[]);
        (places, laid)
    }

    /// How wide the widest figures along the axes of the graphs of `items`
    /// in sight in a list `room` tall are, from the first scrolled to: which
    /// every graph in sight takes, so that their axes, and the moment marked
    /// on each, stand in one line (ADR 138); nothing where they are tables.
    fn figures_least(&mut self, items: &[(Item, u32)], room: u32) -> u32 {
        if self.shown == Shown::Tables {
            return 0;
        }
        let mut down = 0_u32;
        let mut figures = Vec::new();
        for (item, tall) in items.iter().skip(self.first) {
            if down >= room {
                break;
            }
            let places = match *item {
                Item::Charts(from, to) => from..to,
                Item::More | Item::Said(_) => 0..0,
            };
            for place in places {
                let (top, foot) = &self.axes[place];
                figures.extend([top, foot]);
            }
            down = down.saturating_add(*tall + GAP);
        }
        let font = self.theme.monospace_font(Part::ChartAxis, States::NONE);
        let text = &mut self.text;
        let widest = figures.iter().map(|said| text.measure(said, &font));
        widest.max().unwrap_or(0)
    }

    /// Paints the bar at the right of the list of `items` at `area` that
    /// says where in it one is, where not all of it is in sight.
    fn paint_list_bar(&self, canvas: &mut Canvas, items: &[(Item, u32)], area: Area) {
        let (left, top, wide, room) = area;
        let (above, long) = reach(items, self.first);
        let Some((down, tall)) = scrolling::scrollbar(f64::from(above), long, room) else {
            return;
        };
        let bar = self.theme.style(Part::TableScrollbar, States::NONE);
        let across = wide.saturating_sub(bar.margin.right + bar.min_width);
        let area = (
            left.saturating_add_unsigned(across),
            top.saturating_add_unsigned(down),
            bar.min_width,
            tall,
        );
        canvas.draw_box(area, &bar);
    }

    /// Where what the moment changes is on the graphs in sight, as they
    /// were last painted, were it `moment`: the head of each tile, which
    /// says the figure then, and where it is marked on each graph.
    pub(super) fn marks(&self, moment: Option<usize>) -> Vec<Area> {
        let viewing = chart::Viewing {
            pointed: moment,
            focused: false,
        };
        let places = self.laid.iter().map(|(places, _)| places);
        let marks = places.flat_map(|places| {
            let charts = places.tiles.iter().zip(&places.charts);
            let heads = charts.map(|(&(left, top, wide, _), &(_, (_, under, ..)))| {
                (left, top, wide, under.abs_diff(top))
            });
            let laid = self.charts_laid.iter().zip(&places.charts);
            let lines = laid.filter_map(move |((place, laid), &(_, (x, y, ..)))| {
                let chart = &self.resources.charts[*place];
                let pieces = Pieces {
                    series: chart.series.iter().map(Vec::as_slice).collect(),
                    figures: &self.axes[*place],
                };
                let model = model(chart, &pieces, &self.taken, &self.times);
                let (left, top, wide, tall) = chart::marked((&model, laid), &viewing)?;
                Some((x + left, y + top, wide, tall))
            });
            heads.chain(lines)
        });
        marks.collect()
    }

    /// What the head of the graph of `chart` says at its right: its figure
    /// at the moment pointed at, nothing where it read nothing then, and
    /// when that was; or, where no moment is pointed at, or the graphs are
    /// shown as tables, its newest figure alone.
    pub(super) fn head_says(&self, chart: &Chart) -> (String, Option<String>) {
        let shown = readings(&[], &self.taken, Top::Largest).shown();
        // The moment pointed at, where it is among the readings shown, and
        // how long ago it was taken, found together.
        let moment = self
            .moment
            .filter(|moment| self.shown == Shown::Graphs && shown.contains(moment))
            .and_then(|moment| self.taken.get(moment).map(|ago| (moment, *ago)));
        moment.map_or_else(
            || (chart.newest.clone(), None),
            |(moment, ago)| {
                let count = self.taken.len();
                let figure = figures::head_at(chart, &self.words, moment, count);
                let when = figures::when(&self.words, ago);
                (figure.unwrap_or_default(), Some(when))
            },
        )
    }

    /// Paints the head of the tile of the graph at `place` on `list`, from
    /// `(left, top)` and `width` wide: its name at the left, as a tile's
    /// title, in no more than half of it, and what it says at the right, as
    /// [`Self::head_says`] has it, its figure as a tile's figure is written
    /// and when that was before it, small and dim, as a tile's words beside
    /// its figure are, in what the name leaves, so that in a narrow tile of
    /// a grid the figure is whole where it can be.
    fn paint_title(
        &mut self,
        list: &mut Canvas,
        place: usize,
        ((left, top), width): ((i32, i32), u32),
    ) {
        let chart = &self.resources.charts[place];
        let (figure, when) = self.head_says(chart);
        let tall = self.graph_head();
        let font = self.theme.font(Part::TasksHeading, States::NONE);
        let color = self.theme.style(Part::TasksHeading, States::NONE).color;
        let named = self.text.measure(&chart.name, font).min(width / 2);
        self.text
            .draw(list, &chart.name, (left, top, named, tall), color, font);
        let font = self.theme.font(Part::TasksFigure, States::NONE);
        let color = self.theme.style(Part::TasksFigure, States::NONE).color;
        let room = width.saturating_sub(named + GAP);
        let wide = self.text.measure(&figure, font).min(room);
        let from = left.saturating_add_unsigned(width.saturating_sub(wide));
        self.text
            .draw(list, &figure, (from, top, wide, tall), color, font);
        // When, before the figure, in what is left.
        let Some(when) = when else {
            return;
        };
        let tile = Part::TasksTile;
        let (font, color) = (
            self.theme.font(tile, States::NONE),
            self.theme.style(tile, States::NONE).color,
        );
        let gap = if wide > 0 { GAP } else { 0 };
        let room = room.saturating_sub(wide + gap);
        let said = self.text.measure(&when, font).min(room);
        let at = from.saturating_sub_unsigned(said + gap);
        self.text
            .draw(list, &when, (at, top, said, tall), color, font);
    }

    /// Paints the graph at `place` on `list` at `(at, size)`, its top left and size, at its scale:
    /// as a graph, or as a table of its readings. The graphs and what each
    /// shows are made together, as the readings are shown, before they are
    /// painted, so that each graph painted has what it shows.
    fn paint_chart(
        &mut self,
        list: &mut Canvas,
        place: usize,
        (at, size): ((i32, i32), (u32, u32)),
        least: u32,
    ) {
        let chart = &self.resources.charts[place];
        let keyed = self.ringed(Stop::Chart(place));
        if self.shown == Shown::Tables {
            let kept = &mut self.chart_rows[place];
            let shown = kept_rows(kept, chart, &self.words, &self.taken);
            let columns = shown.columns();
            let laid = table::lay_out(&self.theme, size, &columns);
            let model = shown.model(&columns);
            let viewing = &mut self.chart_tables[place];
            viewing.focused = keyed;
            let drawn = (&model, &laid);
            let viewing = (&*viewing, &mut self.shades);
            table::paint(&mut self.text, &self.theme, drawn, viewing, (list, at));
            return;
        }
        let viewing = chart::Viewing {
            focused: keyed,
            pointed: self.moment,
        };
        let pieces = Pieces {
            series: chart.series.iter().map(Vec::as_slice).collect(),
            figures: &self.axes[place],
        };
        let model = chart::Model {
            figures_least: least,
            ..model(chart, &pieces, &self.taken, &self.times)
        };
        let laid = chart::lay_out(&mut self.text, &self.theme, size, &model);
        chart::paint(
            &mut self.text,
            &self.theme,
            (&model, &laid),
            &viewing,
            (list, at),
        );
        self.charts_laid.push((place, laid));
    }
}

/// How far down `items` the first in sight, at `first`, is, and how long
/// they are, from the top of the first to the foot of the last.
fn reach(items: &[(Item, u32)], first: usize) -> (u32, u32) {
    let height = |items: &[(Item, u32)]| {
        items
            .iter()
            .fold(0_u32, |sum, (_, tall)| sum.saturating_add(*tall + GAP))
    };
    let above = height(&items[..first.min(items.len())]);
    (above, height(items).saturating_sub(GAP))
}

/// How wide each graph's tile is in the list `places` says: the list, but
/// the room of its bar at its right.
pub(super) fn chart_width(places: &Places) -> u32 {
    places.list.2.saturating_sub(GAP)
}

/// The readings of `series`, taken as `taken` says, over a graph's span,
/// up to `top`.
fn readings<'a>(series: &'a [&'a [f64]], taken: &'a [Duration], top: Top) -> Readings<'a> {
    Readings {
        series,
        ago: taken,
        span: SPAN,
        top,
    }
}

/// What a graph of `chart` shows, with `pieces`, its readings taken as
/// `taken` says, and its axis of time from `times`: nothing said of the
/// moment pointed at, which its head says.
fn model<'a>(
    chart: &'a Chart,
    pieces: &'a Pieces<'a>,
    taken: &'a [Duration],
    times: &'a (String, String),
) -> chart::Model<'a> {
    chart::Model {
        readings: readings(&pieces.series, taken, chart.top),
        name: &chart.name,
        newest: &chart.newest,
        figures: (&pieces.figures.0, &pieces.figures.1),
        figures_least: 0,
        times: (&times.0, &times.1),
        filled: chart.filled,
        said: &[],
    }
}

/// A graph's readings as a table: its headings, when each reading was
/// taken and the value of each line, and its rows, the newest first.
#[derive(Debug)]
pub(super) struct Rows {
    headings: Vec<String>,
    rows: Vec<table::Row>,
}

impl Rows {
    /// The table's columns: when, in words, then a column of figures for
    /// each line, the later left out first where the table is narrow.
    pub(super) fn columns(&self) -> Vec<table::Column<'_>> {
        self.headings
            .iter()
            .enumerate()
            .map(|(at, heading)| table::Column {
                heading,
                holds: if at == 0 {
                    Holds::Words
                } else {
                    Holds::Figures
                },
                least: if at == 0 { WHEN } else { FIGURES },
                dropped: (at > 0).then_some(0),
            })
            .collect()
    }

    /// What the table shows, of `columns`.
    pub(super) fn model<'a>(&'a self, columns: &'a [table::Column<'a>]) -> table::Model<'a> {
        table::Model {
            columns,
            rows: &self.rows,
            sorted: None,
            ended: "",
            nothing: "",
        }
    }
}

#[cfg(test)]
thread_local! {
    /// How many tables of a graph's readings have been made on this
    /// thread, for the tests to see that one is not made again while its
    /// readings are the same.
    pub(super) static TABLES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
    /// How many times what a graph is shown with has been made on this
    /// thread, its figures written, for the tests to see that the pointer
    /// moving over a graph makes none.
    pub(super) static PIECES_MADE: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

/// The table of the readings of `chart`, taken as `taken` says, in
/// `words`, as `kept` keeps it: made there first where it has not been
/// since the readings last changed.
pub(super) fn kept_rows<'a>(
    kept: &'a mut Option<Rows>,
    chart: &Chart,
    words: &omorfos_i18n::Words,
    taken: &[Duration],
) -> &'a Rows {
    kept.get_or_insert_with(|| {
        #[cfg(test)]
        TABLES_MADE.set(TABLES_MADE.get() + 1);
        shown_table(chart, words, taken)
    })
}

/// The readings of `chart`, taken as `taken` says, as a table, in
/// `words`.
fn shown_table(chart: &Chart, words: &omorfos_i18n::Words, taken: &[Duration]) -> Rows {
    let series: Vec<&[f64]> = chart.series.iter().map(Vec::as_slice).collect();
    let readings = readings(&series, taken, chart.top);
    let rows = chart::rows(
        &readings,
        |ago| figures::when(words, ago),
        |_, value| figures::write(words, chart.unit, value),
    );
    let headings = std::iter::once(words.say("column-when", &[]))
        .chain(chart.labels.iter().cloned())
        .collect();
    Rows { headings, rows }
}
