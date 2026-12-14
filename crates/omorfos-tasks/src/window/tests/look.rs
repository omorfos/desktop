//! How the window looks (ADR 138, "The look"): its parts on one gutter,
//! its quiet search, Hold as a toggle, its tiles, its foot, and its graphs
//! in tiles, each told by more than colour.

use super::*;
use crate::window::View;
use crate::window::figures::tests::machine;
use omorfos_ui::Pointing;

/// A window wide enough for every tile, and as wide as the window the
/// maintainer tried.
const WIDE: (u32, u32) = (900, 620);

/// A reading of one process, and of the machine, as [`machine`] says it
/// at `step`.
fn reading_at(step: u64) -> Look {
    let processes = vec![process(10, "busy", step * 10)];
    (Ok(Reading { processes }), machine(step))
}

/// A window that has read the machine three times, a second apart, given
/// the keyboard, and painted `size` large in `view`.
fn machined(size: (u32, u32), view: View) -> Pane {
    let mut pane = pane();
    for step in 1..=3 {
        pane.take(reading_at(step), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(view);
    pane.paint(size, Scale::ONE);
    pane
}

fn style(part: Part, states: States) -> omorfos_config::Style {
    Theme::default().style(part, states)
}

/// The room at every side of what is in the window, as the theme says.
fn gutter() -> Edges<u32> {
    style(Part::Tasks, States::NONE).padding
}

/// How many pixels of `canvas` in `area` are `color`.
fn count_of(canvas: &Canvas, (left, top, width, height): Area, color: Color) -> usize {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| (x, y)))
        .filter(|(x, y)| canvas.at(*x, *y) == argb(color))
        .count()
}

/// How many pixels of `canvas` in `area` are not `ground`: where there is
/// ink, of whatever font draws it.
fn inked(canvas: &Canvas, (left, top, width, height): Area, ground: Color) -> usize {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| (x, y)))
        .filter(|(x, y)| canvas.at(*x, *y) != argb(ground))
        .count()
}

/// How bright `color` is, as the sum of its channels.
fn brightness(color: Color) -> u32 {
    u32::from(color.red) + u32::from(color.green) + u32::from(color.blue)
}

/// The brightest of the pixels of `canvas` in `area`, as [`brightness`]
/// says: ink drawn in a colour never brighter than it, over a darker
/// ground, at its edges a mix of the two.
fn brightest(canvas: &Canvas, (left, top, width, height): Area) -> u32 {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| (x, y)))
        .map(|(x, y)| {
            let [_, red, green, blue] = canvas.at(x, y).to_be_bytes();
            u32::from(red) + u32::from(green) + u32::from(blue)
        })
        .max()
        .unwrap_or(0)
}

/// The band `reach` wide just outside `area`, along its left side, where a
/// ring 2 out from it is drawn.
/// How far from the window's left the content's gutter is: the sidebar's
/// width where it stands beside the content, and the gutter.
fn content_left(pane: &Pane) -> i32 {
    (pane.beside() + gutter().left).cast_signed()
}

fn left_of((left, top, _, height): Area, reach: u32) -> Area {
    (left - reach.cast_signed(), top, reach, height)
}

#[test]
fn the_fold_button_starts_the_row_the_search_spans_the_content_to_hold_and_the_view_button_ends_it()
{
    let pane = machined(WIDE, View::Processes);
    let places = pane.places().unwrap().clone();
    let room = gutter();
    let side = omorfos_ui::sidebar::width(&Theme::default());
    // The button that folds the sidebar on the gutter, over the sidebar,
    // hit at 24 by 24 at least.
    let (fold_left, fold_top, fold_wide, fold_tall) = places.fold;
    assert_eq!(
        (fold_left, fold_top),
        (room.left.cast_signed(), room.top.cast_signed())
    );
    assert!(fold_wide >= 24 && fold_tall >= 24);
    assert!(fold_left + fold_wide.cast_signed() < side.cast_signed());
    // The search after it, across to Hold, where it stays as the sidebar
    // folds and opens.
    let (left, top, wide, tall) = places.search;
    let after = fold_left + (fold_wide + GAP).cast_signed();
    assert_eq!((left, top), (after, fold_top));
    let input = style(Part::TasksInput, States::NONE);
    assert_eq!(tall, input.height);
    let (hold_left, hold_top, hold_wide, hold_tall) = places.hold;
    assert_eq!(left + (wide + GAP).cast_signed(), hold_left, "to Hold");
    assert_eq!(hold_top, top);
    assert!(
        hold_wide >= 24 && hold_tall >= 24,
        "hit at 24 by 24 at least"
    );
    // The View button after Hold, at the end of the row.
    let (view_left, view_top, view_wide, _) = places.view;
    assert_eq!(hold_left + (hold_wide + GAP).cast_signed(), view_left);
    let right = view_left + view_wide.cast_signed();
    assert_eq!(right, (WIDE.0 - room.right).cast_signed());
    assert_eq!(view_top, top);
    // And the same row in the other view.
    let other = machined(WIDE, View::Resources);
    let there = other.places().unwrap();
    let row = |places: &Places| (places.fold, places.search, places.hold, places.view);
    assert_eq!(row(there), row(&places));
    // A theme may hold it narrower.
    let held = Theme::parse("tasks > input { max-width: 200px }").unwrap();
    let mut pane = Pane::new(
        Watch::new(UNITS, PathBuf::from("/")),
        held,
        Words::in_languages(&TASKS, &[]),
    );
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.places().unwrap().search.2, 200);
}

#[test]
fn the_search_says_what_it_searches_dim_after_a_magnifier_and_takes_what_is_left_where_narrow() {
    let mut pane = machined(WIDE, View::Processes);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (left, top, wide, tall) = pane.places().unwrap().search;
    let dim = style(Part::TasksPlaceholder, States::NONE).color;
    let inside = style(Part::TasksInput, States::NONE).inset();
    let start = left + inside.left.cast_signed();
    // The magnifier, 16 across, at its start; its words after it.
    let sign = (start, top, 16, tall);
    assert!(count_of(&canvas, sign, dim) > 4, "the magnifier");
    let words = (start + 16, top, wide - 16 - inside.across(), tall);
    assert!(count_of(&canvas, words, dim) > 20, "what it searches");
    assert_eq!(
        pane.words.say("window-search", &[]),
        "Search by name, command or user"
    );
    // Typed into, what is typed in the text's colour, and no words of its
    // own.
    press(&mut pane, typed("bu"), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    // The search has no ground of its own; the window's is under it.
    let ground = ground();
    assert!(inked(&canvas, words, ground) > 20);
    assert!(
        brightest(&canvas, words) > brightness(dim),
        "brighter than dim"
    );
    let far = (start + 120, top, wide - 140, tall);
    assert_eq!(count_of(&canvas, far, dim), 0, "its words gone");
    // As narrow as the window can be, the sidebar folded away by itself,
    // it takes what is left of the row after the button that folds it, and
    // Hold and View stay whole.
    let (narrow, _) = pane.least();
    pane.paint((narrow, 400), Scale::ONE);
    let places = pane.places().unwrap();
    let fold = places.fold;
    assert_eq!(places.search.0, fold.0 + (fold.2 + GAP).cast_signed());
    let hold = places.hold;
    assert_eq!(
        places.search.0 + (places.search.2 + GAP).cast_signed(),
        hold.0
    );
    let view = places.view;
    assert_eq!(hold.0 + (hold.2 + GAP).cast_signed(), view.0);
    assert_eq!(
        view.0 + view.2.cast_signed(),
        (narrow - gutter().right).cast_signed()
    );
    assert!(places.search.2 >= 160, "{:?}", places.search);
}

#[test]
fn the_search_is_ringed_whenever_it_has_the_keyboard_however_it_got_it() {
    // A field that takes typing is ringed while it has the keyboard, as a
    // browser's :focus-visible has it for a text field (DESIGN.md, Focus).
    let mut pane = machined(WIDE, View::Processes);
    let ring = style(Part::TasksInput, States::NONE.with(State::Focused))
        .outline
        .color;
    let caret = style(Part::TasksInput, States::NONE).color;
    let canvas = pane.paint(WIDE, Scale::ONE);
    let search = pane.places().unwrap().search;
    // The window opens with the keyboard on the list, the search quiet.
    assert_eq!(pane.focus, Stop::List, "the keyboard is on the list");
    assert_eq!(count_of(&canvas, left_of(search, 4), ring), 0, "quiet");
    // Brought there by Tab, ringed, its caret shown.
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Search);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(
        count_of(&canvas, left_of(search, 4), ring) > 10,
        "ringed, brought by Tab"
    );
    let (left, top, _, tall) = search;
    let inside = style(Part::TasksInput, States::NONE).inset();
    let text = (left + inside.left.cast_signed() + 16, top, 12, tall);
    assert!(count_of(&canvas, text, caret) > 4, "its caret");
    // Pressed on by the pointer, from elsewhere, it is ringed again.
    pane.click_at(row(&pane, 0), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(count_of(&canvas, left_of(search, 4), ring), 0, "left");
    pane.click_at(middle(search), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(count_of(&canvas, left_of(search, 4), ring) > 10, "clicked");
    assert!(count_of(&canvas, text, caret) > 4, "its caret");
    // Not while the window has not the keyboard.
    pane.focus_window(false, Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(count_of(&canvas, left_of(search, 4), ring), 0, "away");
}

#[test]
fn a_button_is_ringed_only_once_a_key_is_pressed_and_a_press_of_the_pointer_puts_it_away() {
    let mut pane = machined(WIDE, View::Processes);
    let ring = style(Part::TasksButton, States::NONE.with(State::Focused))
        .outline
        .color;
    // Given the keyboard without a key, as by the code of a test, Hold is
    // not ringed; a modifier alone is no use of the keyboard.
    pane.focus = Stop::Hold;
    pane.stale();
    press(&mut pane, (Key::Nothing, 42), Duration::ZERO);
    assert!(!pane.stale());
    let canvas = pane.paint(WIDE, Scale::ONE);
    let hold = pane.places().unwrap().hold;
    assert_eq!(count_of(&canvas, left_of(hold, 4), ring), 0, "no ring");
    // A key, and the ring shows where the keyboard is.
    press(&mut pane, (Key::Previous, TAB), Duration::ZERO);
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Hold);
    assert!(pane.stale());
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(
        count_of(&canvas, left_of(hold, 4), ring) > 10,
        "Hold ringed"
    );
    // A press of the pointer, off anything, and it goes, the keyboard
    // still there.
    pane.click_at(middle(pane.places().unwrap().notes), Duration::ZERO);
    assert!(pane.stale());
    assert_eq!(pane.focus, Stop::Hold);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(count_of(&canvas, left_of(hold, 4), ring), 0);
}

#[test]
fn hold_has_its_sign_and_held_is_filled_with_the_accent_and_heavier_its_words_the_same() {
    let mut pane = machined(WIDE, View::Processes);
    let plain = style(Part::TasksButton, States::NONE);
    let on = style(Part::TasksButton, States::NONE.with(State::Active));
    let canvas = pane.paint(WIDE, Scale::ONE);
    let hold = pane.places().unwrap().hold;
    let (left, top, wide, tall) = hold;
    let inside = plain.inset();
    // Its sign at its start, in its words' colour.
    let sign = (left + inside.left.cast_signed(), top, 16, tall);
    assert!(count_of(&canvas, sign, plain.color) > 4, "its sign");
    assert_eq!(count_of(&canvas, hold, on.background), 0);
    let words = pane.words.say("window-hold", &[]);
    pane.click_at(middle(hold), Duration::ZERO);
    assert!(pane.watch.held.is_some());
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.places().unwrap().hold, hold, "as wide either way");
    // Wide enough for its words whole beside its sign, plain or heavier,
    // whichever the font makes the wider (in DejaVu Sans, "Hold" is a
    // pixel wider plain); as a button of longer words is.
    let theme = Theme::default();
    let heavy = theme.font(Part::TasksButton, States::NONE.with(State::Active));
    let plain = theme.font(Part::TasksButton, States::NONE);
    let widest = Text::new()
        .measure(&words, heavy)
        .max(Text::new().measure(&words, plain));
    // Its sign 4 from its words, as an icon is from its label (DESIGN.md).
    let needs = widest + inside.across() + 16 + 4;
    assert_eq!(wide, needs, "{wide} for {needs}");
    let long = "Show as tables, Hold, Processes";
    let (long_wide, _) = pane.button_size(long, false);
    let widest = Text::new()
        .measure(long, heavy)
        .max(Text::new().measure(long, plain));
    let needs = widest + inside.across();
    assert!(long_wide >= needs, "{long_wide} for {needs}");
    let filled = count_of(&canvas, hold, on.background);
    assert!(filled > (wide * tall / 2) as usize, "filled: {filled}");
    assert!(
        count_of(&canvas, sign, on.color) > 4,
        "its sign on the accent"
    );
    assert_eq!(pane.words.say("window-hold", &[]), words);
    let weight = |states| Theme::default().font(Part::TasksButton, states).weight;
    assert!(weight(States::NONE.with(State::Active)) > weight(States::NONE));
}

/// A window that has read the machine for longer than its graphs reach
/// back, given the keyboard, and painted `size` large over the processes.
fn long_read(size: (u32, u32)) -> Pane {
    let mut pane = pane();
    for step in 1..=130 {
        pane.take(reading_at(step), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.paint(size, Scale::ONE);
    pane
}

#[test]
fn each_tile_is_a_card_its_name_small_and_dim_its_figure_large_and_its_spark_line_across_it() {
    let mut pane = long_read(WIDE);
    // Beside the sidebar three, the last gone whole; four with it folded.
    let beside = pane.places().unwrap().tiles.clone();
    assert_eq!(beside.len(), 3, "{beside:?}");
    pane.fold = side::Fold::Folded;
    let canvas = arrived(&mut pane, WIDE);
    let places = pane.places().unwrap().clone();
    assert_eq!(places.tiles.len(), 4, "{:?}", places.tiles);
    let theme = Theme::default();
    let tile = style(Part::TasksTile, States::NONE);
    let figure = style(Part::TasksFigure, States::NONE).color;
    let line = style(Part::ChartLine, States::NONE).color;
    let small = theme.font(Part::TasksTile, States::NONE).line();
    let large = theme.font(Part::TasksFigure, States::NONE).line();
    let pad = tile.inset();
    for &(left, top, wide, tall) in &places.tiles {
        // Its ground, a step darker than the window's, inside its edge.
        let inside = (left + 4, top + tall.cast_signed() / 2, 2, 2);
        assert_eq!(count_of(&canvas, inside, tile.background), 4);
        let (from, room) = (left + pad.left.cast_signed(), wide - pad.across());
        let mut down = top + pad.top.cast_signed();
        // What it is of, small and dim; then its figure, large.
        let name = (from, down, room, small);
        assert!(inked(&canvas, name, tile.background) > 20, "tile at {left}");
        assert!(brightest(&canvas, name) <= brightness(tile.color), "dim");
        down += small.cast_signed();
        let big = (from, down, room, large);
        assert!(brightest(&canvas, big) > brightness(tile.color), "bright");
        assert!(count_of(&canvas, big, figure) > 20, "large");
        down += (large + small).cast_signed();
        // Under them, its spark line, from near one side to the other.
        let foot = top + tall.cast_signed() - pad.bottom.cast_signed();
        let band = |share: (u32, u32)| {
            let start = from + (room * share.0 / 10).cast_signed();
            (
                start,
                down,
                room * (share.1 - share.0) / 10,
                (foot - down).unsigned_abs(),
            )
        };
        assert!(count_of(&canvas, band((0, 2)), line) > 0, "at its left");
        assert!(count_of(&canvas, band((8, 10)), line) > 0, "at its right");
    }
    // Memory's figure alone, what it is of and the swap in use under it.
    let memory = &pane.head.tiles[1];
    assert_eq!(
        (&*memory.figure, &*memory.detail),
        ("4.0 GiB", "of 16 GiB, swap 1.0 GiB")
    );
}

#[test]
fn what_the_machine_does_not_say_or_has_just_done_is_a_small_dim_footnote_at_the_right() {
    let mut pane = machined(WIDE, View::Processes);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    let note = places.notes;
    let dim = style(Part::TasksTile, States::NONE).color;
    let half = note.2 / 2;
    let (left, right) = (
        (note.0, note.1, half, note.3),
        (note.0 + half.cast_signed(), note.1, half, note.3),
    );
    assert_eq!(pane.head.notes, ["2 programs ended for want of memory"]);
    let ground = ground();
    assert_eq!(inked(&canvas, left, ground), 0, "nothing at its left");
    assert!(inked(&canvas, right, ground) > 20, "at its right");
    assert!(brightest(&canvas, right) <= brightness(dim), "dim");
    let small = Theme::default().font(Part::TasksTile, States::NONE).line();
    assert_eq!(note.3, small);
    // Under the tiles, over the table.
    let last = places.tiles.last().unwrap();
    assert!(note.1 >= last.1 + last.3.cast_signed());
    assert!(places.table.1 >= note.1 + note.3.cast_signed());
}

#[test]
fn the_table_stands_on_the_gutter_and_no_heading_is_cut_however_narrow_the_window() {
    // The words of a heading within a pixel of the words of a tile.
    let tiled = machined(WIDE, View::Processes);
    let places = tiled.places().unwrap();
    let inset = |part: Part| style(part, States::NONE).inset().left.cast_signed();
    let words = places.tiles[0].0 + inset(Part::TasksTile);
    let headed = places.table.0 + inset(Part::TableHeader);
    assert!((words - headed).abs() <= 1, "{words} and {headed}");
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    let room = gutter();
    let theme = Theme::default();
    for width in [420, 560, 900, 1600] {
        let canvas = pane.paint((width, 500), Scale::ONE);
        let places = pane.places().unwrap().clone();
        let (left, top, wide, _) = places.table;
        let gutter = content_left(&pane);
        assert_eq!(left, gutter, "{width}");
        let right = width - room.right;
        assert_eq!(wide, right - gutter.unsigned_abs(), "{width}");
        let (_, laid) = pane.laid.as_ref().unwrap();
        for placed in &laid.columns {
            let heading = &pane.headings[placed.column].0;
            let needs = table::heading_needs(&mut Text::new(), &theme, heading);
            assert!(placed.width >= needs, "{width}: {heading} in {placed:?}");
        }
        // A hairline under the headings, across the table.
        let edge = theme.style(Part::TableHeader, States::NONE).border.bottom;
        let line = (left, top + laid.heading.cast_signed() - 1, wide, 1);
        assert_eq!(
            count_of(&canvas, line, edge.color),
            wide as usize,
            "{width}"
        );
    }
}

#[test]
fn the_foot_is_a_bar_under_a_hairline_a_hint_at_its_left_and_end_task_at_its_right() {
    let mut pane = reading(&[(10, "busy", 100)]);
    let size = (900, 620);
    let canvas = arrived(&mut pane, size);
    let places = pane.places().unwrap().clone();
    let room = gutter();
    let foot = style(Part::TasksFooter, States::NONE);
    // Along the window's foot, however short the list, from the sidebar to
    // the window's edge.
    let beside = omorfos_ui::sidebar::width(&Theme::default());
    let across = size.0 - beside;
    let bar = (
        beside.cast_signed(),
        (size.1 - foot.height).cast_signed(),
        across,
        foot.height,
    );
    assert_eq!(places.foot, bar);
    let hair = (bar.0, bar.1, across, 1);
    assert_eq!(
        count_of(&canvas, hair, foot.border.top.color),
        across as usize
    );
    assert!(
        places.table.1 + places.table.3.cast_signed() <= bar.1,
        "the table above it"
    );
    // End task at its right, in its middle; disabled, dim, and nothing in
    // the colour of danger.
    let end = places.end;
    assert_eq!(
        end.0 + end.2.cast_signed(),
        (size.0 - room.right).cast_signed()
    );
    assert_eq!(
        end.1 + end.3.cast_signed() / 2,
        bar.1 + bar.3.cast_signed() / 2
    );
    let danger = Theme::default().danger();
    assert_eq!(count_of(&canvas, end, danger), 0);
    let dim = style(Part::TasksButton, States::NONE.with(State::Disabled)).color;
    assert!(brightest(&canvas, end) <= brightness(dim), "dim");
    // The hint at its left, dim, in words, while nothing can be ended.
    let ground = ground();
    let said = places.said;
    assert_eq!(said.0, content_left(&pane));
    assert!(inked(&canvas, said, ground) > 20);
    assert!(brightest(&canvas, said) <= brightness(foot.color));
    let hint = "Choose a process to end it";
    assert_eq!(pane.told().foot.as_deref(), Some(hint), "told in words too");
    // A process chosen: End task in the colour of danger, and no hint; the
    // row chosen by the pointer edged, not ringed in the accent.
    let now = pane.now;
    pane.click_at(row(&pane, 0), now);
    let canvas = pane.paint(size, Scale::ONE);
    assert!(any_of(&canvas, end, danger));
    assert_eq!(inked(&canvas, said, ground), 0);
    assert_eq!(pane.told().foot, None);
    let chosen = States::NONE.with(State::Active);
    let edge = style(Part::TableRow, chosen).border.left.color;
    let (top, tall) = pane.places().unwrap().rows;
    let row_edge = (places.table.0, top + 4, 2, tall - 8);
    assert!(count_of(&canvas, row_edge, edge) > 0, "edged");
    let keyed = chosen.with(State::Focused);
    let ring = style(Part::TableRow, keyed).border.left.color;
    assert_eq!(count_of(&canvas, row_edge, ring), 0, "not ringed");
    // What has just happened, in its place, and told in words too.
    let mut empty = reading(&[]);
    empty.focus = Stop::List;
    press(
        &mut empty,
        (Key::Delete(Reach::Character), DELETE),
        Duration::ZERO,
    );
    let first = empty.words.say("window-nothing-chosen", &[]);
    assert_eq!(empty.told().foot, Some(first));
    // In the other view, nothing of the foot.
    empty.show(View::Resources);
    assert_eq!(empty.told().foot, None);
}

#[test]
fn each_graph_is_a_tile_titled_at_the_left_what_it_says_now_large_at_the_right_three_in_sight() {
    let mut pane = machined(WIDE, View::Resources);
    // As a list, one to a row.
    pane.layout = Layout::List;
    let canvas = pane.paint(WIDE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    let theme = Theme::default();
    let tile = style(Part::TasksTile, States::NONE);
    let figure = style(Part::TasksFigure, States::NONE).color;
    let pad = tile.inset();
    let large = theme.font(Part::TasksFigure, States::NONE).line();
    let room = gutter();
    assert!(places.charts.len() >= 2);
    assert_eq!(places.tiles.len(), places.charts.len(), "a tile each");
    for (&(place, chart), &(left, top, wide, tall)) in places.charts.iter().zip(&places.tiles) {
        // The tile on the gutter, the graph inside it under its head.
        assert_eq!(left, content_left(&pane), "{place}");
        assert!(chart.0 >= left + pad.left.cast_signed(), "{place}");
        assert!(chart.0 + chart.2.cast_signed() <= left + (wide - pad.right).cast_signed());
        assert!(chart.1 >= top + (pad.top + large).cast_signed(), "{place}");
        assert!(chart.1 + chart.3.cast_signed() <= top + (tall - pad.bottom).cast_signed());
        let inside = (left + 4, top + tall.cast_signed() / 2, 2, 2);
        assert_eq!(count_of(&canvas, inside, tile.background), 4, "{place}");
        // Its head: its title, in the text's colour, at the left; what it
        // says now, large, at the right, the two read as a pair.
        let from = left + pad.left.cast_signed();
        let half = (wide - pad.across()) / 2;
        let down = top + pad.top.cast_signed();
        let name = (from, down, half, large);
        let now = (from + half.cast_signed(), down, half, large);
        assert!(inked(&canvas, name, tile.background) > 20, "{place}");
        assert!(brightest(&canvas, name) > brightness(tile.color), "{place}");
        assert!(count_of(&canvas, now, figure) > 20, "{place}");
        // Compact: a featured graph about 124 tall.
        if pane.resources.charts[place].featured {
            assert!((120..=150).contains(&chart.3), "{place}: {chart:?}");
        }
    }
    // The graphs straight under the row of controls.
    let under = places.hold.1 + (places.hold.3 + room.top).cast_signed();
    assert_eq!(places.list.1, under);
    // At this size, three featured graphs whole in sight.
    let foot = places.list.1 + places.list.3.cast_signed();
    let whole = places.tiles.iter();
    let whole = whole.filter(|tile| tile.1 + tile.3.cast_signed() <= foot);
    assert!(
        whole.count() >= 3,
        "{:?} in {:?}",
        places.tiles,
        places.list
    );
}

#[test]
fn tab_reads_the_row_of_the_resources_from_the_left_the_view_button_last_then_the_sidebar_and_the_graphs()
 {
    let mut pane = machined(WIDE, View::Resources);
    pane.focus = Stop::Search;
    let mut seen = Vec::new();
    for _ in 0..5 {
        press(&mut pane, (Key::Next, TAB), Duration::ZERO);
        seen.push(pane.focus);
    }
    let read = [
        Stop::Hold,
        Stop::View,
        Stop::Sidebar,
        Stop::Chart(0),
        Stop::Chart(1),
    ];
    assert_eq!(seen, read);
    let places = pane.places().unwrap();
    assert!(places.fold.0 < places.search.0);
    assert!(places.search.0 < places.hold.0);
    assert!(places.hold.0 < places.view.0);
    // The sidebar under the row, at its left, read after it.
    assert!(places.views[0].1 > places.view.1);
}

#[test]
fn the_search_is_raised_under_the_pointer_and_as_it_was_once_the_pointer_leaves() {
    let mut pane = machined(WIDE, View::Processes);
    let search = pane.places().unwrap().search;
    // Past its words, inside its edge.
    let (left, top, wide, tall) = search;
    let inside = (left + wide.cast_signed() - 8, top + tall.cast_signed() / 2);
    let at = |canvas: &Canvas| canvas.at(inside.0.unsigned_abs(), inside.1.unsigned_abs());
    let ground = ground();
    let raised = style(Part::TasksInput, States::NONE.with(State::Hovered)).background;
    assert_ne!(
        argb(raised),
        argb(ground),
        "a ground of its own to be raised to"
    );
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(at(&canvas), argb(ground));
    pane.point_at(middle(search), Duration::ZERO);
    assert!(pane.stale(), "drawn again");
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(at(&canvas), argb(raised), "raised");
    pane.pointer(Pointer::Left, Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(at(&canvas), argb(ground), "as it was");
}

#[test]
fn the_question_reached_by_a_click_rings_where_enter_goes_though_no_key_was_pressed() {
    let sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    pane.click_at(row(&pane, 0), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    let end = pane.places().unwrap().end;
    pane.click_at(middle(end), Duration::ZERO);
    assert!(pane.asking.is_some(), "asked by the pointer alone");
    let canvas = pane.paint(WIDE, Scale::ONE);
    let [keep, _] = buttons(&pane);
    let focused = States::NONE.with(State::Focused);
    let ring = style(Part::QuestionButton, focused).outline;
    assert!(ring.width >= 2);
    assert!(
        count_of(&canvas, left_of(keep, 4), ring.color) > 10,
        "Keep running ringed"
    );
}

/// A window drawn by a theme whose shades are red, which nothing else in
/// it is but End task, that has read the machine and `count` processes
/// three times, given the keyboard, and painted `size` large in `view`.
fn shaded(count: i32, size: (u32, u32), view: View) -> Pane {
    let theme = Theme::parse("table > shade { color: #ff0000 }").unwrap();
    let watch = Watch::new(UNITS, PathBuf::from("/"));
    let mut pane = Pane::new(watch, theme, Words::in_languages(&TASKS, &[]));
    pane.stand_on(SOLID);
    for step in 1..=3 {
        let processes = (0..count)
            .map(|at| process(100 + at, &format!("p{at:02}"), step))
            .collect();
        pane.take((Ok(Reading { processes }), machine(step)), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(view);
    pane.paint(size, Scale::ONE);
    pane
}

/// How many pixels of `canvas` in `area` are red, as a red shade makes
/// what it lies over.
fn reddened(canvas: &Canvas, (left, top, width, height): Area) -> usize {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| (x, y)))
        .filter(|(x, y)| {
            let [_, red, green, blue] = canvas.at(*x, *y).to_be_bytes();
            red > green.saturating_add(40) && red > blue.saturating_add(40)
        })
        .count()
}

/// The bands 6 tall along the top and the foot of `area`.
fn edges((left, top, width, height): Area) -> (Area, Area) {
    let foot = top + (height - 6).cast_signed();
    ((left, top, width, 6), (left, foot, width, 6))
}

#[test]
fn the_processes_are_shaded_under_the_headings_once_scrolled_and_at_the_foot_while_more_are_below()
{
    let mut pane = shaded(40, WIDE, View::Processes);
    let places = pane.places().unwrap().clone();
    let (top, tall) = places.rows;
    let (left, table_top, wide, high) = places.table;
    let room = (left, top, wide, high - (top - table_top).unsigned_abs());
    let (under, foot) = edges(room);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(reddened(&canvas, under), 0, "nothing above");
    assert!(reddened(&canvas, foot) > 100, "more below");
    // Scrolled a row, a shade under the headings.
    pane.point_at(row(&pane, 2), Duration::ZERO);
    let down = |by| Pointer::Scrolled {
        across: 0.0,
        down: by,
    };
    pane.pointer(down(f64::from(tall)), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(reddened(&canvas, under) > 100, "scrolled");
    assert!(reddened(&canvas, foot) > 100, "still more below");
    // At the end, none at the foot.
    pane.pointer(down(100_000.0), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(reddened(&canvas, under) > 100);
    assert_eq!(reddened(&canvas, foot), 0, "nothing below");
}

#[test]
fn the_list_of_graphs_is_shaded_at_the_top_once_scrolled_and_at_the_foot_while_more_is_below() {
    let mut pane = shaded(1, WIDE, View::Resources);
    let list = pane.places().unwrap().list;
    let (top, foot) = edges(list);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(reddened(&canvas, top), 0, "nothing above");
    assert!(reddened(&canvas, foot) > 100, "more below");
    pane.point_at(middle(list), Duration::ZERO);
    let down = |by| Pointer::Scrolled {
        across: 0.0,
        down: by,
    };
    pane.pointer(down(40.0), Duration::ZERO);
    assert_eq!(pane.first, 1);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(reddened(&canvas, top) > 100, "scrolled");
    assert!(reddened(&canvas, foot) > 100, "still more below");
    pane.pointer(down(100_000.0), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(reddened(&canvas, top) > 100);
    assert_eq!(reddened(&canvas, foot), 0, "nothing below");
    // Where all of it is in sight, none.
    let mut tall = shaded(1, (900, 4000), View::Resources);
    let list = tall.places().unwrap().list;
    let canvas = tall.paint((900, 4000), Scale::ONE);
    let (top, foot) = edges(list);
    assert_eq!(reddened(&canvas, top) + reddened(&canvas, foot), 0);
}

#[test]
fn the_pointer_is_a_text_beam_over_the_search_and_an_arrow_over_everything_else_pressed_or_not() {
    let mut pane = machined(WIDE, View::Processes);
    assert_eq!(pane.pointing(), Pointing::Arrow, "off the window");
    let places = pane.places().unwrap().clone();
    pane.point_at(middle(places.search), Duration::ZERO);
    assert_eq!(pane.pointing(), Pointing::Text);
    // Pressing changes nothing.
    let button = LEFT_BUTTON;
    pane.pointer(
        Pointer::Button {
            button,
            pressed: true,
        },
        Duration::ZERO,
    );
    assert_eq!(pane.pointing(), Pointing::Text);
    pane.pointer(
        Pointer::Button {
            button,
            pressed: false,
        },
        Duration::ZERO,
    );
    for (what, at) in [
        ("Hold", middle(places.hold)),
        ("a tile", middle(places.tiles[0])),
        ("a row", row(&pane, 0)),
        ("End task", middle(places.end)),
    ] {
        pane.point_at(at, Duration::ZERO);
        assert_eq!(pane.pointing(), Pointing::Arrow, "{what}");
    }
    pane.pointer(Pointer::Left, Duration::ZERO);
    assert_eq!(pane.pointing(), Pointing::Arrow, "gone");
}

/// What `color` is, stored on a canvas over nothing.
fn stored(color: Color) -> u32 {
    let mut canvas = Canvas::new(1, 1);
    canvas.fill((0, 0, 1, 1), color);
    canvas.at(0, 0)
}

#[test]
fn the_window_stands_on_its_titlebars_glass_as_its_window_says_and_its_table_on_the_same() {
    let theme = Theme::default();
    let mut pane = machined(WIDE, View::Processes);
    for ground in [
        Ground {
            focused: true,
            blurred: true,
        },
        Ground {
            focused: false,
            blurred: true,
        },
        SOLID,
    ] {
        pane.stand_on(ground);
        assert!(pane.stale(), "painted anew on {ground:?}");
        let canvas = pane.paint(WIDE, Scale::ONE);
        let glass = stored(ground.color(&theme));
        // In the gutter at the window's foot, right of the sidebar, and in
        // the table under its one row, where nothing else is drawn.
        assert_eq!(canvas.at(WIDE.0 - 2, WIDE.1 - 2), glass, "{ground:?}");
        let (left, top, wide, tall) = pane.places().unwrap().table;
        let (_, row) = pane.places().unwrap().rows;
        let under = (top + tall.cast_signed() - 4).unsigned_abs();
        assert!(under > (top.unsigned_abs() + 3 * row), "under the rows");
        let across = (left + wide.cast_signed() / 2).unsigned_abs();
        assert_eq!(canvas.at(across, under), glass, "{ground:?}");
    }
    // Told the same again, nothing is painted anew.
    pane.stand_on(SOLID);
    assert!(!pane.stale());
}

#[test]
fn a_theme_changed_while_the_window_is_open_is_painted_at_once_its_ground_among_it() {
    let mut pane = machined(WIDE, View::Processes);
    pane.stand_on(SOLID);
    pane.paint(WIDE, Scale::ONE);
    pane.stale();
    assert!(!pane.stale(), "nothing new");
    // The titlebar's glass red, as a theme edited, or the scheme turning,
    // has it while the window is open; and its headings in larger type.
    let red = "window > titlebar, window:focus-within > titlebar { background: #c82828; }\n\
               table > heading { font-size: 20pt; }\n";
    let theme = Theme::parse(red).unwrap();
    let narrow = pane.headings.clone();
    pane.retheme(theme.clone());
    assert!(pane.stale(), "painted anew");
    let canvas = pane.paint(WIDE, Scale::ONE);
    let glass = stored(SOLID.color(&theme));
    assert_eq!(glass, stored(Color::rgb(0xc8, 0x28, 0x28)));
    assert_eq!(canvas.at(WIDE.0 - 2, WIDE.1 - 2), glass);
    // What was measured in the theme it opened in is measured again.
    let wider = narrow.iter().zip(&pane.headings);
    assert!(
        wider
            .clone()
            .all(|((_, before), (_, after))| after >= before)
    );
    assert!(
        wider
            .clone()
            .any(|((_, before), (_, after))| after > before)
    );
}
