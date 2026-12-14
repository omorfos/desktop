//! Painting again only where the window changed (ADR 139): each pixel of
//! a window painted again in part is as painting it whole paints it.

use super::*;
use crate::window::figures::tests::machine;
use crate::window::{Changes, Shown, View};

/// A window large enough for a list of graphs that scrolls.
const WIDE: (u32, u32) = (900, 620);

/// The scales the window is painted at: whole, a fraction, and the
/// maintainer's.
const SCALES: [f64; 3] = [1.0, 1.5, 2.0];

/// The glass behind the window seen through: what is painted on it again
/// over what was painted before, not over nothing, shows.
const GLASS: Ground = Ground {
    focused: true,
    blurred: true,
};

/// A window on [`GLASS`] that has read the machine and `count` processes
/// three times, given the keyboard, and drawn `size` large at `scale` in
/// `view`, as its window draws it.
fn machined(count: i32, at: ((u32, u32), Scale), view: View) -> Pane {
    machined_in(Theme::default(), count, at, view)
}

/// As [`machined`], in `theme`.
fn machined_in(theme: Theme, count: i32, (size, scale): ((u32, u32), Scale), view: View) -> Pane {
    let watch = Watch::new(UNITS, PathBuf::from("/"));
    let mut pane = Pane::new(watch, theme, Words::in_languages(&TASKS, &[]));
    pane.stand_on(GLASS);
    for step in 1..=3 {
        let processes = (0..count)
            .map(|at| process(100 + at, &format!("p{at:02}"), step))
            .collect();
        pane.take((Ok(Reading { processes }), machine(step)), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(view);
    drawn(&mut pane, (size, scale));
    pane
}

/// Draws `pane` `size` large at `scale` as its window does, for as long as
/// it says it changed; and says where each drawing changed it, nothing
/// for all of it.
fn drawn(pane: &mut Pane, (size, scale): ((u32, u32), Scale)) -> Vec<Vec<Area>> {
    let mut drawings = Vec::new();
    while pane.stale() {
        let (_, parts) = pane.draw(size, scale);
        drawings.push(parts);
    }
    drawings
}

/// Checks that `pane`, which changed, is drawn again `size` large at
/// `scale` as its window draws it only in part, in no more than `most` of
/// it, each pixel that changed in what it says changed, as the window
/// writes and shows only that; and that each of its pixels is then as
/// painting it whole paints it.
fn drawn_in_part(pane: &mut Pane, (size, scale): ((u32, u32), Scale), most: f64) -> Vec<Area> {
    let window = f64::from(size.0) * f64::from(size.1);
    let mut drawings = 0;
    let mut drawn = Vec::new();
    while pane.stale() {
        let before = pane.picture.clone().unwrap();
        let (after, parts) = pane.draw(size, scale);
        let covered: f64 = parts
            .iter()
            .map(|&(_, _, wide, tall)| f64::from(wide) * f64::from(tall))
            .sum();
        assert!(covered > 0.0, "in part");
        assert!(covered <= window * most, "{} of it", covered / window);
        let said = |(x, y): (u32, u32)| {
            parts.iter().any(|&(left, top, wide, tall)| {
                let across = scale.pixels(left)..scale.pixels(left + wide.cast_signed());
                let down = scale.pixels(top)..scale.pixels(top + tall.cast_signed());
                across.contains(&x.cast_signed()) && down.contains(&y.cast_signed())
            })
        };
        let width = after.width();
        let pixels = before.bytes().chunks(4).zip(after.bytes().chunks(4));
        let changed = pixels.enumerate().filter(|(_, (one, other))| one != other);
        let at = changed.map(|(at, _)| u32::try_from(at).unwrap());
        let unsaid = at.map(|at| (at % width, at / width)).find(|&at| !said(at));
        assert_eq!(unsaid, None, "changed where it was not said, at {scale:?}");
        drawn.extend(parts);
        drawings += 1;
    }
    assert!(drawings > 0, "it changed");
    let in_part = pane.picture.clone().unwrap();
    pane.changes = Changes::Whole;
    let (whole, _) = pane.draw(size, scale);
    assert_eq!(unlike(&in_part, whole), None, "at {scale:?}");
    drawn
}

/// The first pixel two canvases of a size differ in, if they do.
fn unlike(one: &Canvas, other: &Canvas) -> Option<(u32, u32)> {
    let mut pixels = one.bytes().chunks(4).zip(other.bytes().chunks(4));
    let at = pixels.position(|(one, other)| one != other)?;
    let (at, width) = (u32::try_from(at).unwrap(), one.width());
    Some((at % width, at / width))
}

/// The point `across` the room of the graph at `place`, from its left, and
/// half way down, in the window, as last painted.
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

/// The wheel turned `down` units.
const fn wheeled(down: f64) -> Pointer {
    Pointer::Scrolled { across: 0.0, down }
}

#[test]
fn the_moment_moved_on_the_graphs_is_painted_again_only_where_it_is_marked_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(1, at, View::Resources);
        pane.point_at(in_graph(&pane, 1, 0.75), Duration::ZERO);
        drawn(&mut pane, at);
        // Along a graph, to another reading.
        pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
        drawn_in_part(&mut pane, at, 0.25);
        // To another graph, and another reading.
        pane.point_at(in_graph(&pane, 0, 0.5), Duration::ZERO);
        drawn_in_part(&mut pane, at, 0.25);
        // Off the graphs, onto the head of a tile, which puts it away.
        let (left, top, wide, _) = pane.places().unwrap().tiles[0];
        let head = (
            f64::from(left) + f64::from(wide) / 2.0,
            f64::from(top) + 4.0,
        );
        pane.point_at(head, Duration::ZERO);
        assert_eq!(pane.moment, None);
        drawn_in_part(&mut pane, at, 0.25);
        // And back.
        pane.point_at(in_graph(&pane, 2, 0.75), Duration::ZERO);
        drawn_in_part(&mut pane, at, 0.25);
    }
}

#[test]
fn the_list_of_graphs_scrolled_is_painted_again_alone_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(1, at, View::Resources);
        let list = pane.places().unwrap().list;
        pane.point_at(in_graph(&pane, 0, 0.5), Duration::ZERO);
        drawn(&mut pane, at);
        assert!(pane.moment.is_some());
        pane.pointer(wheeled(40.0), Duration::ZERO);
        assert_eq!(pane.first, 1);
        drawn_in_part(&mut pane, at, 0.9);
        // All of it painted is in the list.
        assert_eq!(pane.places().unwrap().list, list);
        pane.pointer(wheeled(100_000.0), Duration::ZERO);
        drawn_in_part(&mut pane, at, 0.9);
    }
}

#[test]
fn the_table_scrolled_is_painted_again_alone_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        pane.point_at(row(&pane, 0), Duration::ZERO);
        drawn(&mut pane, at);
        pane.pointer(wheeled(320.0), Duration::ZERO);
        assert_eq!(pane.viewing.first, 10);
        drawn_in_part(&mut pane, at, 0.9);
    }
}

/// What `count` processes and the machine say at the `step`th reading.
fn read_at(count: i32, step: u64) -> Look {
    let processes = (0..count)
        .map(|at| process(100 + at, &format!("p{at:02}"), step))
        .collect();
    (Ok(Reading { processes }), machine(step))
}

#[test]
fn a_reading_taken_is_painted_again_only_where_readings_are_shown_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        // The graphs, the same as tables, and the processes.
        let mut graphs = machined(1, at, View::Resources);
        let mut tables = machined(1, at, View::Resources);
        tables.shown = Shown::Tables;
        drawn(&mut tables, at);
        let mut processes = machined(40, at, View::Processes);
        for (pane, count, most) in [
            (&mut graphs, 1, 0.75),
            (&mut tables, 1, 0.75),
            (&mut processes, 40, 0.85),
        ] {
            pane.take(read_at(count, 4), SECOND);
            drawn_in_part(pane, at, most);
        }
    }
}

/// A reading of `count` processes at `step`, each having run as long as
/// at every step before, but those numbered as in `busier`, which have run
/// `more` ticks more since, and `larger`, which takes more memory.
fn read_with(count: i32, step: u64, (busier, more): (&[i32], u64), larger: i32) -> Look {
    let processes = (0..count)
        .map(|at| {
            let ticks = if busier.contains(&at) {
                step + more
            } else {
                step
            };
            let resident = if at == larger { 1 << 30 } else { 1 };
            let process = process(100 + at, &format!("p{at:02}"), ticks);
            Process {
                resident,
                ..process
            }
        })
        .collect();
    (Ok(Reading { processes }), machine(step))
}

#[test]
fn a_reading_that_changes_one_row_paints_again_of_the_table_that_row_alone_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        let (table, (top, tall)) = (pane.places().unwrap().table, pane.places().unwrap().rows);
        pane.take(read_with(40, 4, (&[], 0), 5), SECOND);
        let parts = drawn_in_part(&mut pane, at, 0.3);
        let in_table = |part: &&Area| part.0 == table.0 && part.1 >= top;
        let rows: Vec<_> = parts.iter().filter(in_table).collect();
        assert_eq!(
            rows,
            [&(table.0, top + 5 * tall.cast_signed(), table.2, tall)]
        );
    }
}

#[test]
fn a_reading_that_brings_a_row_paints_again_the_table_as_one_part_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        let table = pane.places().unwrap().table;
        // One more, the least busy, at the foot.
        pane.take(read_with(41, 4, (&[], 0), -1), SECOND);
        let parts = drawn_in_part(&mut pane, at, 0.85);
        assert!(parts.contains(&table), "{parts:?}");
    }
}

#[test]
fn a_reading_that_changes_most_rows_paints_again_the_table_as_one_part_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        let table = pane.places().unwrap().table;
        // Each busier than before by another share, in the order they were.
        let processes = (0..40)
            .map(|at| {
                process(
                    100 + at,
                    &format!("p{at:02}"),
                    4 + 2 * u64::try_from(40 - at).unwrap(),
                )
            })
            .collect();
        pane.take((Ok(Reading { processes }), machine(4)), SECOND);
        let parts = drawn_in_part(&mut pane, at, 0.85);
        assert!(parts.contains(&table), "{parts:?}");
    }
}

#[test]
fn a_reading_that_moves_a_row_outlined_round_it_paints_again_as_far_round_as_painted_whole() {
    let outlined = "table > row:checked { outline: 3px solid #ff0000; outline-offset: 2px }";
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let theme = Theme::parse(outlined).unwrap();
        let mut pane = machined_in(theme, 40, at, View::Processes);
        pane.click_at(row(&pane, 3), Duration::ZERO);
        // Left, so that the rows are sorted again.
        pane.point_at(middle(pane.places().unwrap().notes), Duration::ZERO);
        drawn(&mut pane, at);
        // The fourth, chosen, the busiest now: the first.
        let chosen = pane.watch.tasks.chosen().unwrap().process.id;
        let busier = [chosen.number() - 100];
        pane.take(read_with(40, 4, (&busier, 50), -1), SECOND);
        drawn_in_part(&mut pane, at, 0.5);
        assert_eq!(pane.viewing.chosen, 0, "moved");
    }
}

#[test]
fn a_first_reading_finding_nothing_searched_for_lays_the_window_out_anew_and_paints_it_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        // Searched for before anything was read: the table says it is
        // reading, and then that nothing matches, with no rows either time.
        let watch = Watch::new(UNITS, PathBuf::from("/"));
        let mut pane = Pane::new(watch, Theme::default(), Words::in_languages(&TASKS, &[]));
        pane.stand_on(GLASS);
        pane.focus_window(true, Duration::ZERO);
        press(&mut pane, typed("nowhere"), Duration::ZERO);
        drawn(&mut pane, at);
        let before = pane.places().unwrap().clone();
        pane.take(read_at(40, 1), SECOND);
        let (_, parts) = pane.draw(at.0, at.1);
        assert_eq!(parts, [], "whole");
        assert_ne!(pane.places(), Some(&before), "laid out anew");
        assert_eq!(pane.rows.len(), 0, "rows");
    }
}

#[test]
fn a_reading_while_the_table_shows_nothing_is_painted_again_in_part_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        press(&mut pane, typed("nowhere"), Duration::ZERO);
        drawn(&mut pane, at);
        pane.take(read_at(40, 4), SECOND);
        drawn_in_part(&mut pane, at, 0.85);
        assert_eq!(pane.rows.len(), 0, "rows");
    }
}

#[test]
fn a_reading_in_which_what_is_chosen_has_ended_is_painted_again_in_part_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        pane.click_at(row(&pane, 0), Duration::ZERO);
        drawn(&mut pane, at);
        let chosen = pane.watch.tasks.chosen().unwrap().process.id;
        assert!(pane.can_end());
        // Gone, it can no longer be ended: End task is dimmed, and the foot
        // says what to do.
        let (reading, system) = read_at(40, 4);
        let reading = reading.map(|mut reading| {
            reading.processes.retain(|process| process.id != chosen);
            reading
        });
        pane.take((reading, system), SECOND);
        drawn_in_part(&mut pane, at, 0.85);
        assert!(!pane.can_end());
    }
}

#[test]
fn a_reading_that_says_more_under_the_head_is_painted_again_in_part_as_painted_whole() {
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(40, at, View::Processes);
        let notes = pane.head.notes.clone();
        // Many more programs ended for want of memory.
        let (reading, mut system) = read_at(40, 4);
        system.paging.oom_kills = Some(100);
        pane.take((reading, system), SECOND);
        drawn_in_part(&mut pane, at, 0.85);
        assert_ne!(pane.head.notes, notes);
    }
}

#[test]
fn a_reading_that_says_otherwise_at_the_foot_of_the_list_is_painted_again_in_part_as_painted_whole()
{
    for scale in SCALES.map(Scale::new) {
        let at = (WIDE, scale);
        let mut pane = machined(1, at, View::Resources);
        pane.point_at(in_graph(&pane, 0, 0.5), Duration::ZERO);
        pane.pointer(wheeled(100_000.0), Duration::ZERO);
        drawn(&mut pane, at);
        let said = pane.resources.words.clone();
        // A battery and no heat, for no battery and heat: as many graphs,
        // where they were, and what the machine does not say otherwise.
        let (reading, mut system) = read_at(1, 4);
        system.heat.clear();
        pane.take((reading, system), SECOND);
        drawn(&mut pane, at);
        let (reading, mut system) = read_at(1, 5);
        system.batteries.clear();
        pane.take((reading, system), SECOND);
        drawn_in_part(&mut pane, at, 0.85);
        assert_ne!(pane.resources.words, said);
    }
}

#[test]
fn a_reading_that_takes_a_graph_away_out_of_sight_is_painted_whole_as_the_list_is_shorter() {
    let at = (WIDE, Scale::new(1.5));
    let mut pane = machined(1, at, View::Resources);
    let (reading, mut system) = read_at(1, 4);
    // The battery's, past those in sight: none of them moves, but the bar
    // that says where in the list they are is longer.
    system.batteries.clear();
    let (charts, reach) = (pane.resources.charts.len(), pane.places().unwrap().reach);
    pane.take((reading, system), SECOND);
    let drawings = drawn(&mut pane, at);
    assert_eq!(drawings, [Vec::new()], "whole");
    assert_eq!(pane.resources.charts.len(), charts - 1, "one fewer");
    assert_ne!(pane.places().unwrap().reach, reach);
    let kept = pane.picture.clone().unwrap();
    pane.changes = Changes::Whole;
    let (whole, _) = pane.draw(at.0, at.1);
    assert_eq!(unlike(&kept, whole), None);
}

#[test]
fn the_moment_moved_while_the_sidebar_slides_is_painted_with_all_the_rest() {
    let at = (WIDE, Scale::ONE);
    let mut pane = machined(1, at, View::Resources);
    pane.point_at(in_graph(&pane, 1, 0.75), Duration::ZERO);
    drawn(&mut pane, at);
    pane.fold();
    drawn(&mut pane, at);
    assert!(pane.moving(ms(100)), "sliding");
    pane.point_at(in_graph(&pane, 1, 0.9999), ms(100));
    let drawings = drawn(&mut pane, at);
    assert_eq!(drawings.first(), Some(&Vec::new()), "whole");
}
