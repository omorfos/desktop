//! The moment pointed at on the graphs (ADR 138, asked 8 December 2026):
//! one moment, shared by every graph shown, drawn on each as a fine line
//! and said in each graph's head in place of its newest figure, with when
//! it was; nothing over any graph.

use super::*;
use crate::window::figures::tests::machine;
use crate::window::{Layout, On, View};

/// A window wide enough for two graphs side by side.
const WIDE: (u32, u32) = (900, 650);

/// A reading of one process, and of the machine at `step`, its memory in
/// use a mebibyte more at each.
fn varied(step: u64) -> Look {
    let mut system = machine(step);
    let total = 1 << 30;
    system.memory.total = Some(total);
    system.memory.available = Some(total - (step << 20));
    let processes = vec![process(10, "busy", step * 10)];
    (Ok(Reading { processes }), system)
}

/// A window that has read [`varied`] machines a second apart, from the
/// first to `last`, with the keyboard, painted in the view of the
/// resources.
fn full(last: u64) -> Pane {
    let mut pane = pane();
    for step in 1..=last {
        pane.take(varied(step), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(View::Resources);
    pane.paint(WIDE, Scale::ONE);
    pane
}

/// The point `across` the room of the graph at `place`, and half way
/// down it, in the window, as last painted.
fn in_graph(pane: &Pane, place: usize, across: f64) -> (f64, f64) {
    let places = pane.places().unwrap();
    let (_, area) = places.charts.iter().find(|(at, _)| *at == place).unwrap();
    let (_, laid) = pane
        .charts_laid
        .iter()
        .find(|(at, _)| *at == place)
        .unwrap();
    let (left, top, width, height) = laid.room;
    (
        f64::from(area.0 + left) + f64::from(width) * across,
        f64::from(area.1 + top) + f64::from(height) / 2.0,
    )
}

/// Where the fine line of the moment is across the room of the graph at
/// `place` on `canvas`, as last painted, from the room's left: the columns
/// of its colour down more than half the room, wherever the graph's own
/// line crosses it.
fn line_in(pane: &Pane, canvas: &Canvas, place: usize) -> Vec<u32> {
    let (_, area) = *pane
        .places()
        .unwrap()
        .charts
        .iter()
        .find(|(at, _)| *at == place)
        .unwrap();
    let (_, laid) = pane
        .charts_laid
        .iter()
        .find(|(at, _)| *at == place)
        .unwrap();
    let (left, top, width, height) = laid.room;
    let down = (area.1 + top).unsigned_abs();
    let from = (area.0 + left).unsigned_abs();
    let color = Theme::default()
        .style(Part::ChartCrosshair, States::NONE)
        .color;
    let inked = |column: u32| {
        (down..down + height)
            .filter(|row| canvas.at(column, *row) == argb(color))
            .count()
    };
    (from..from + width)
        .filter(|column| inked(*column) * 2 > height as usize)
        .map(|column| column - from)
        .collect()
}

/// What the head of each graph in sight says at its right, by its place.
fn heads(pane: &Pane) -> Vec<(usize, (String, Option<String>))> {
    let places = pane.places().unwrap();
    let shown = places.charts.iter().map(|(place, _)| *place);
    shown.map(|place| (place, says(pane, place))).collect()
}

#[test]
fn pointing_at_a_moment_on_one_graph_marks_it_on_every_graph_shown_and_each_head_says_its_figure_then()
 {
    let mut pane = full(60);
    let memory = 1;
    let still = pane.paint(WIDE, Scale::ONE);
    let newest: Vec<_> = heads(&pane);
    assert!(newest.iter().all(|(_, (_, when))| when.is_none()), "now");
    // Half way across the memory's graph: a minute of readings at the
    // right half of two minutes, so the oldest of them.
    pane.point_at(in_graph(&pane, memory, 0.5), Duration::ZERO);
    let moment = pane.moment.unwrap();
    let canvas = pane.paint(WIDE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    let ago = pane.taken[moment].as_secs_f64();
    let foot = places.list.1 + places.list.3.cast_signed();
    let whole = places.charts.iter();
    let whole = whole.filter(|(_, area)| area.1 + area.3.cast_signed() <= foot);
    let whole: Vec<(usize, Area)> = whole.copied().collect();
    assert!(whole.len() >= 4, "{whole:?}");
    for (place, _) in &whole {
        // The same moment on each, as far across its room as the moment
        // is from the newest, a pixel wide.
        let (_, laid) = pane.charts_laid.iter().find(|(at, _)| at == place).unwrap();
        let width = f64::from(laid.room.2);
        let expected = (width * (1.0 - ago / 120.0)).floor();
        let line = line_in(&pane, &canvas, *place);
        assert_eq!(line.len(), 1, "{place}: a pixel wide: {line:?}");
        assert!(
            (f64::from(line[0]) - expected).abs() <= 1.0,
            "{place}: {line:?}"
        );
        assert!(line_in(&pane, &still, *place).is_empty(), "{place}");
    }
    // Each head says its figure then, and when that was, as the memory's
    // in use was a mebibyte a reading less.
    let when = figures::when(&pane.words, pane.taken[moment]);
    assert_eq!(when, "59 s ago");
    for (place, (figure, said)) in heads(&pane) {
        assert_eq!(said.as_deref(), Some(when.as_str()), "{place}");
        let chart = &pane.resources.charts[place];
        let at = figures::head_at(chart, &pane.words, moment, pane.taken.len());
        assert_eq!(figure, at.unwrap_or_default(), "{place}");
    }
    let (figure, _) = says(&pane, memory);
    assert_eq!(figure, "1.0 MiB", "in use alone");
    // Drawn: the head's right differs from the newest's; and where the
    // figure then is the newest's, as the processor's half a minute ago,
    // by when alone, written before it.
    let (left, top, wide, _) = places.tiles[0];
    let head = (left + wide.cast_signed() / 2, top, wide / 2, 40);
    assert_ne!(pixels(&canvas, head), pixels(&still, head));
    pane.point_at(in_graph(&pane, 0, 0.75), Duration::ZERO);
    assert_eq!(says(&pane, 0).0, pane.resources.charts[0].newest);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (now, then) = (pixels(&still, head), pixels(&canvas, head));
    let apart = now.iter().zip(&then).filter(|(one, other)| one != other);
    assert!(apart.count() > 30);
    pane.point_at(in_graph(&pane, memory, 0.5), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    // Moved along it, the moment moves on every graph; drawn again only as
    // the moment changes.
    pane.stale();
    pane.point_at(in_graph(&pane, 0, 0.5), Duration::ZERO);
    assert!(!pane.stale(), "the same moment, on another graph");
    pane.point_at(in_graph(&pane, 0, 0.9999), Duration::ZERO);
    assert!(pane.stale());
    assert_eq!(pane.moment, Some(59), "the newest");
    // Off the graphs, as onto the gap between two, the newest figures and
    // no lines again.
    let (_, one) = places.charts[0];
    let gap = (
        f64::from(one.0 + one.2.cast_signed()) + 12.0,
        f64::from(one.1) + 20.0,
    );
    pane.point_at(gap, Duration::ZERO);
    assert_eq!(pane.moment, None);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(heads(&pane), newest);
    for (place, _) in &whole {
        assert!(line_in(&pane, &canvas, *place).is_empty(), "{place}");
    }
    pane.point_at(in_graph(&pane, 0, 0.5), Duration::ZERO);
    // Shown as tables, the heads say their newest, the moment kept for
    // the graphs again.
    pane.shown = Shown::Tables;
    assert_eq!(heads(&pane), newest);
    pane.shown = Shown::Graphs;
    assert_ne!(heads(&pane), newest);
    pane.pointer(Pointer::Left, Duration::ZERO);
    assert_eq!(pane.moment, None, "and off the window");
}

/// The pixels of `canvas` in `area`.
fn pixels(canvas: &Canvas, (left, top, width, height): Area) -> Vec<u32> {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| canvas.at(x, y)))
        .collect()
}

#[test]
fn the_keys_on_any_graph_move_the_one_moment_and_the_graph_they_are_on_tells_it() {
    let mut pane = full(60);
    pane.focus = Stop::Chart(0);
    let left = (
        Key::Move {
            way: Way::Back,
            reach: Reach::Character,
            choosing: false,
        },
        105,
    );
    press(&mut pane, left.clone(), Duration::ZERO);
    assert_eq!(pane.moment, Some(59), "from none, the newest");
    press(&mut pane, left, Duration::ZERO);
    assert_eq!(pane.moment, Some(58));
    // Every head says it, the memory's too.
    for (place, (_, when)) in heads(&pane) {
        assert_eq!(when.as_deref(), Some("1 s ago"), "{place}");
    }
    // On the memory's graph the keys go on from the same moment, and it
    // tells its figure then and when.
    pane.focus = Stop::Chart(1);
    let left = (
        Key::Move {
            way: Way::Back,
            reach: Reach::Character,
            choosing: false,
        },
        105,
    );
    press(&mut pane, left, Duration::ZERO);
    assert_eq!(pane.moment, Some(57));
    let On::Chart { pointed, .. } = pane.told().on else {
        panic!("on a graph");
    };
    let pointed = pointed.unwrap();
    assert_eq!(pointed[..2], ["58 MiB", "2 s ago"]);
    // Escape puts it away on every graph.
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    assert_eq!(pane.moment, None);
    assert!(heads(&pane).iter().all(|(_, (_, when))| when.is_none()));
}

#[test]
fn the_keyboards_moment_stays_at_its_time_as_readings_come_on_every_graph() {
    let mut pane = full(120);
    pane.focus = Stop::Chart(0);
    press(
        &mut pane,
        (
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                choosing: false,
            },
            102,
        ),
        Duration::ZERO,
    );
    let memory = says(&pane, 1);
    assert_eq!(memory.1.as_deref(), Some("1 min 59 s ago"));
    // Its own reading, a second older, at the next; then older than the
    // graphs show, and gone from all.
    pane.focus = Stop::Chart(1);
    press(
        &mut pane,
        (
            Key::Move {
                way: Way::On,
                reach: Reach::Character,
                choosing: false,
            },
            106,
        ),
        Duration::ZERO,
    );
    let before = says(&pane, 1);
    pane.take(varied(121), SECOND);
    pane.paint(WIDE, Scale::ONE);
    let after = says(&pane, 1);
    assert_eq!(after.0, before.0, "the same reading's figure");
    assert_eq!(after.1.as_deref(), Some("1 min 59 s ago"));
    pane.take(varied(122), SECOND);
    pane.paint(WIDE, Scale::ONE);
    pane.take(varied(123), SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.moment, None);
    assert_eq!(says(&pane, 1).1, None);
}

#[test]
fn a_graph_with_nothing_read_at_the_moment_says_when_alone() {
    // The processor's share is had from the second reading.
    let mut pane = full(3);
    pane.focus = Stop::Chart(1);
    press(
        &mut pane,
        (
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                choosing: false,
            },
            102,
        ),
        Duration::ZERO,
    );
    assert_eq!(pane.moment, Some(0));
    assert_eq!(says(&pane, 0), (String::new(), Some("2 s ago".to_owned())));
    assert_eq!(says(&pane, 1).0, "1.0 MiB");
}

#[test]
fn when_is_said_in_seconds_under_a_minute_and_in_minutes_and_seconds_past_it() {
    let words = Words::in_languages(&TASKS, &[]);
    let when = |seconds| figures::when(&words, Duration::from_secs(seconds));
    assert_eq!(when(0), "now");
    assert_eq!(when(59), "59 s ago");
    assert_eq!(when(60), "1 min ago");
    assert_eq!(when(75), "1 min 15 s ago");
    assert_eq!(when(120), "2 min ago");
}

#[test]
fn at_the_newest_moment_each_head_says_what_it_says_now_but_memory_and_swap_in_use_alone_and_the_battery_its_charge()
 {
    let mut pane = pane();
    for step in 1..=3 {
        let processes = vec![process(10, "busy", step * 10)];
        pane.take((Ok(Reading { processes }), machine(step)), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(View::Resources);
    pane.paint(WIDE, Scale::ONE);
    pane.focus = Stop::Chart(0);
    press(
        &mut pane,
        (
            Key::Move {
                way: Way::On,
                reach: Reach::Line,
                choosing: false,
            },
            107,
        ),
        Duration::ZERO,
    );
    let count = pane.taken.len();
    let said: Vec<(String, String)> = pane
        .resources
        .charts
        .iter()
        .map(|chart| {
            let then = figures::head_at(chart, &pane.words, count - 1, count);
            (chart.newest.clone(), then.unwrap())
        })
        .collect();
    let alone = [
        ("Battery", "BAT0 80%"),
        ("Memory", "4.0 GiB"),
        ("Swap", "1.0 GiB"),
    ];
    let alone = alone.map(|(name, then)| (place_of(&pane, name), then));
    for (place, (now, then)) in said.iter().enumerate() {
        match alone.iter().find(|(at, _)| *at == place) {
            Some((_, alone)) => assert_eq!(then, alone, "{now}"),
            None => assert_eq!(then, now, "{place}"),
        }
    }
    // And nothing where nothing was read then: before the history.
    let chart = &pane.resources.charts[0];
    assert_eq!(figures::head_at(chart, &pane.words, 0, 9), None);
}

/// The place of the graph of `name` among them.
fn place_of(pane: &Pane, name: &str) -> usize {
    let charts = &pane.resources.charts;
    charts.iter().position(|chart| chart.name == name).unwrap()
}

#[test]
fn the_graphs_in_sight_share_the_room_of_their_widest_figures_so_the_moment_is_one_line_down_them()
{
    let mut pane = full(60);
    pane.layout = Layout::List;
    pane.paint(WIDE, Scale::ONE);
    pane.point_at(in_graph(&pane, 0, 0.75), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    // The processor's "100%" and the memory's "1.0 GiB" are written in one
    // column, the axes right of it in one line.
    let lefts: Vec<i32> = places
        .charts
        .iter()
        .map(|(place, area)| {
            let (_, laid) = pane.charts_laid.iter().find(|(at, _)| at == place).unwrap();
            area.0 + laid.plot.0
        })
        .collect();
    assert!(lefts.len() >= 2, "{lefts:?}");
    assert!(lefts.iter().all(|left| *left == lefts[0]), "{lefts:?}");
    // And the moment's line in one column down every graph in sight.
    let foot = places.list.1 + places.list.3.cast_signed();
    let whole = places.charts.iter();
    let whole = whole.filter(|(_, area)| area.1 + area.3.cast_signed() <= foot);
    let columns: Vec<Vec<u32>> = whole
        .map(|(place, _)| line_in(&pane, &canvas, *place))
        .collect();
    assert!(columns.len() >= 2 && columns[0].len() == 1, "{columns:?}");
    assert!(
        columns.iter().all(|line| *line == columns[0]),
        "{columns:?}"
    );
}

/// What the head of the graph at `place` says at its right.
fn says(pane: &Pane, place: usize) -> (String, Option<String>) {
    pane.head_says(&pane.resources.charts[place])
}

#[test]
fn the_keyboards_moment_is_kept_as_the_views_are_shown_and_the_pointers_put_away() {
    let mut pane = full(3);
    pane.focus = Stop::Chart(1);
    press(
        &mut pane,
        (
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                choosing: false,
            },
            102,
        ),
        Duration::ZERO,
    );
    pane.show(View::Processes);
    pane.show(View::Resources);
    assert_eq!(pane.moment, Some(0), "the keyboard's");
    pane.paint(WIDE, Scale::ONE);
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    pane.show(View::Processes);
    assert_eq!(pane.moment, None, "the pointer's");
}

#[test]
fn of_several_batteries_the_head_at_a_moment_says_the_charge_of_each_that_had_one() {
    let words = Words::in_languages(&TASKS, &[]);
    let chart = figures::Chart {
        kind: figures::Kind::Battery,
        name: "Battery".to_owned(),
        newest: String::new(),
        labels: vec!["BAT0".to_owned(), "BAT1".to_owned()],
        series: vec![vec![0.5, 0.6], vec![0.9]],
        unit: figures::Unit::Share,
        top: chart::Top::Fixed(1.0),
        filled: true,
        featured: true,
    };
    let at = |place| figures::head_at(&chart, &words, place, 2);
    assert_eq!(
        at(0).as_deref(),
        Some("BAT0 50%"),
        "the second put in since"
    );
    assert_eq!(at(1).as_deref(), Some("BAT0 60%; BAT1 90%"));
}
