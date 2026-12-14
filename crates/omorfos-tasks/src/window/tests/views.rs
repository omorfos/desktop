//! The window's two views, its head of figures and its graphs (ADR 138).

use super::*;
use crate::window::figures::tests::{machine, many_cores};
use crate::window::{Layout, On, Shown, View, figures, resources};
use omorfos_ui::Pointing;

/// A window wide enough for every tile.
const WIDE: (u32, u32) = (1600, 700);

/// A reading of one process, which has run `step` times ten ticks, and of
/// the machine, as [`machine`] says it at `step`.
fn reading_at(step: u64) -> Look {
    let processes = vec![process(10, "busy", step * 10)];
    (Ok(Reading { processes }), machine(step))
}

/// A window that has read the machine three times, a second apart, with
/// the keyboard, painted `size` large in `view`.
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

/// The keys that walk the keyboard: the arrows left and right, Home and
/// End.
fn walk(way: Way, reach: Reach) -> (Key, u32) {
    let key = Key::Move {
        way,
        reach,
        choosing: false,
    };
    (key, 105)
}

#[test]
fn a_press_let_go_on_an_entry_of_the_sidebar_shows_its_view_and_one_let_go_elsewhere_nothing() {
    let mut pane = machined(WIDE, View::Processes);
    let places = pane.places().unwrap().clone();
    assert_eq!(places.views.len(), 2);
    assert!(places.list.2 == 0 && places.table.2 > 0, "the processes");
    // Pressed on Resources and let go off it, nothing.
    let resources = middle(places.views[1]);
    pane.point_at(resources, Duration::ZERO);
    assert_eq!(pane.sidebar.pointer, Some(1), "drawn under the pointer");
    assert_eq!(pane.pointing(), Pointing::Arrow);
    let left = |pressed| Pointer::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    pane.pointer(left(true), Duration::ZERO);
    pane.point_at(middle(places.search), Duration::ZERO);
    pane.pointer(left(false), Duration::ZERO);
    assert_eq!(pane.view, View::Processes);
    assert_eq!(pane.sidebar.pointer, None);
    // Let go on it, its view.
    pane.click_at(resources, Duration::ZERO);
    assert_eq!(pane.view, View::Resources);
    pane.paint(WIDE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    assert!(places.list.2 > 0 && places.table.2 == 0, "the resources");
    // No head of figures: a tile for each graph, and no footnote.
    assert_eq!(places.tiles.len(), places.charts.len());
    assert_eq!(places.notes, (0, 0, 0, 0));
    assert_eq!(
        pane.told().views,
        [
            ("Processes".to_owned(), false),
            ("Resources".to_owned(), true)
        ]
    );
    // And back; a press on the sidebar off its entries is nothing.
    pane.click_at(middle(places.views[0]), Duration::ZERO);
    assert_eq!(pane.view, View::Processes);
    let (left, top, wide, tall) = places.sidebar;
    let below = (left + wide.cast_signed() / 2, top + tall.cast_signed() - 20);
    pane.click_at((f64::from(below.0), f64::from(below.1)), Duration::ZERO);
    assert_eq!(pane.hovered, Target::Sidebar);
    assert_eq!(pane.view, View::Processes);
}

#[test]
fn the_sidebar_is_one_stop_walked_by_up_and_down_and_enter_shows_the_view_it_is_on() {
    let mut pane = machined(WIDE, View::Processes);
    press(&mut pane, (Key::Previous, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Sidebar);
    assert_eq!(pane.told().on, On::Sidebar("Processes".to_owned()));
    pane.stale();
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert!(pane.stale(), "the ring moved");
    assert_eq!(pane.view, View::Processes, "walked to, not shown");
    assert_eq!(pane.told().on, On::Sidebar("Resources".to_owned()));
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.view, View::Resources);
    assert_eq!(pane.focus, Stop::Sidebar, "the keyboard stays");
    // Home, End and Up walk them too, and Space shows one.
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(pane.sidebar.keyboard, 0);
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    assert_eq!(pane.sidebar.keyboard, 1);
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    press(&mut pane, typed(" "), Duration::ZERO);
    assert_eq!(pane.view, View::Processes);
    // A key that is nothing to them changes nothing, and Escape beside the
    // content does nothing either.
    pane.stale();
    press(&mut pane, typed("x"), Duration::ZERO);
    press(&mut pane, walk(Way::On, Reach::Character), Duration::ZERO);
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    assert!(!pane.stale());
    assert_eq!(pane.focus, Stop::Sidebar);
    // In the view of the resources, Tab goes from Hold on to the View
    // button at the end of the row, the sidebar, then the graphs, and
    // passes the list and End task by.
    pane.show(View::Resources);
    pane.focus = Stop::Hold;
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::View);
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Sidebar);
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Chart(0));
    pane.focus = Stop::Search;
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Hold);
    let count = pane.resources.charts.len();
    pane.focus = Stop::Chart(0);
    for _ in 0..6 {
        press(&mut pane, (Key::Previous, TAB), Duration::ZERO);
    }
    assert_eq!(pane.focus, Stop::Chart(count - 1), "round, back");
}

#[test]
fn a_view_shown_while_the_keyboard_is_on_a_stop_of_the_other_puts_it_in_the_sidebar() {
    let mut pane = machined(SIZE, View::Processes);
    pane.focus = Stop::List;
    pane.point_at(row(&pane, 0), Duration::ZERO);
    assert!(pane.watch.tasks.order_held());
    pane.show(View::Resources);
    assert_eq!(pane.focus, Stop::Sidebar);
    assert!(
        !pane.watch.tasks.order_held(),
        "the pointer is over no list"
    );
    // Shown again, nothing changes.
    pane.stale();
    pane.show(View::Resources);
    assert!(!pane.stale());
}

#[test]
fn the_head_has_a_tile_for_each_figure_fewer_where_narrow_and_never_one_cut() {
    let mut pane = machined(WIDE, View::Processes);
    let tiles = pane.places().unwrap().tiles.clone();
    assert_eq!(tiles.len(), 4, "every tile, at 900 wide");
    let told = pane.told();
    assert_eq!(
        told.head,
        [
            "Processor 50% load 1.0",
            "Memory 4.0 GiB of 16 GiB, swap 1.0 GiB",
            "Busiest disk 50% sda",
            "Network 1.5 MiB/s in 1.0 MiB/s, out 512 KiB/s",
            "2 programs ended for want of memory",
        ]
    );
    // Each figure whole in its tile, beside its spark line.
    let check = |pane: &mut Pane| {
        let tiles = pane.places().unwrap().tiles.clone();
        let theme = pane.theme.clone();
        let figure = theme.font(Part::TasksFigure, States::NONE);
        let pad = theme.style(Part::TasksTile, States::NONE).inset().across();
        for (tile, area) in pane.head.tiles.clone().iter().zip(&tiles) {
            let wide = pane.text.measure(&tile.figure, figure);
            assert!(wide + pad <= area.2, "{}: {wide} in {area:?}", tile.figure);
        }
        tiles.len()
    };
    assert_eq!(check(&mut pane), 4);
    // Narrower, fewer, the first kept.
    pane.paint((480, 400), Scale::ONE);
    let fewer = check(&mut pane);
    assert!((1..4).contains(&fewer), "{fewer}");
    // Too narrow for even one, none; and the table as high as ever.
    pane.paint((60, 400), Scale::ONE);
    assert_eq!(check(&mut pane), 0);
    let narrow = pane.places().unwrap().table.1;
    pane.paint(SIZE, Scale::ONE);
    assert_eq!(pane.places().unwrap().table.1, narrow);
}

#[test]
fn what_the_machine_does_not_say_has_no_tile_and_is_said_under_the_head() {
    let mut pane = pane();
    for _ in 0..2 {
        let processes = vec![process(10, "busy", 0)];
        pane.take((Ok(Reading { processes }), System::default()), SECOND);
    }
    let canvas = pane.paint(SIZE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    assert_eq!(places.tiles, []);
    assert_eq!(
        pane.told().head,
        ["Not reported by this machine: the processor, memory, disks, network"]
    );
    let dim = Theme::default().style(Part::TasksTile, States::NONE).color;
    assert!(any_of(&canvas, places.notes, dim));
}

/// The middle of the room of the graph at `place`, in the window, and its
/// right, as last painted.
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

#[test]
fn the_pointer_over_a_graph_points_at_the_moment_nearest_and_its_graph_tells_what_goes_with_it() {
    let mut pane = machined(WIDE, View::Resources);
    // Memory's, which is read from the first reading.
    pane.focus = Stop::Chart(1);
    // Three readings, a second apart, of two minutes, are at the right: at
    // three quarters across, the oldest is the nearest.
    pane.point_at(in_graph(&pane, 1, 0.75), Duration::ZERO);
    assert_eq!(pane.moment, Some(0));
    let pointed = |pane: &mut Pane| match pane.told().on {
        On::Chart { pointed, .. } => pointed,
        on => panic!("{on:?}"),
    };
    let said = pointed(&mut pane).unwrap();
    assert_eq!(
        said[..3],
        ["4.0 GiB", "2 s ago", "cached 3.0 GiB  buffers 1.0 MiB"]
    );
    // Drawn again only as the moment changes.
    pane.stale();
    pane.point_at(in_graph(&pane, 1, 0.5), Duration::ZERO);
    assert!(!pane.stale(), "the same reading");
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert!(pane.stale(), "the newest");
    assert_eq!(pane.moment, Some(2));
    // The arrow over a graph.
    assert_eq!(pane.pointing(), Pointing::Arrow);
    // Off it, nothing is pointed at.
    let view = middle(pane.places().unwrap().view);
    pane.point_at(view, Duration::ZERO);
    assert!(pane.stale());
    assert_eq!(pane.moment, None);
    assert_eq!(pointed(&mut pane), None);
    // Drawn: the fine line at the moment, which is not there without it,
    // and nothing over the graph beside it.
    pane.point_at(in_graph(&pane, 1, 0.75), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (_, area) = pane.places().unwrap().charts[1];
    let theme = Theme::default();
    let hair = theme.style(Part::ChartCrosshair, States::NONE).color;
    let raised = theme.style(Part::ChartReadout, States::NONE).background;
    // Inside the axes, where nothing else is drawn in its colour.
    let (_, laid) = pane.charts_laid.iter().find(|(at, _)| *at == 1).unwrap();
    let (left, top, width, height) = laid.room;
    let room = (area.0 + left, area.1 + top, width, height);
    assert!(any_of(&canvas, room, hair));
    assert!(!any_of(&canvas, area, raised), "no box over it");
    pane.pointer(Pointer::Left, Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert!(!any_of(&canvas, room, hair));
    // A reading at which the processor had no share yet says when alone.
    pane.focus = Stop::Chart(0);
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(pointed(&mut pane), Some(vec!["2 s ago".to_owned()]));
}

#[test]
fn the_graphs_readouts_say_what_goes_with_each_kind_of_figure() {
    let mut pane = machined(WIDE, View::Resources);
    let kinds: Vec<String> = pane
        .resources
        .charts
        .iter()
        .map(|chart| chart.name.clone())
        .collect();
    let mut said = Vec::new();
    for place in 0..kinds.len() {
        pane.focus = Stop::Chart(place);
        let end = walk(Way::On, Reach::Line);
        press(&mut pane, end, Duration::ZERO);
        let On::Chart { pointed, .. } = pane.told().on else {
            panic!("on a graph");
        };
        said.push(pointed.unwrap().join(" | "));
    }
    let expected = [
        "50% | now | core 0 80%  core 1 20%",
        "4.0 GiB | now | cached 3.0 GiB  buffers 1.0 MiB | dirty 2.0 MiB  being written 0 B | \
         shared 512 MiB  kernel, reclaimable 256 MiB | major faults 7.0/s",
        "1.0 GiB | now | in 8.0 KiB/s, out 0 B/s",
        "processor 1.0%  memory 5.0%  input and output 25% | now",
        "nvme0n1 10%  sda 50% | now | nvme0n1: read 0 B/s, wrote 0 B/s | sda: read 2.0 MiB/s, \
         wrote 1.0 MiB/s | sda: 2.0 ms a request",
        "received 1.0 MiB/s  sent 512 KiB/s | now | wlan0: received 1.0 MiB/s, sent 512 KiB/s",
        "61 °C | now | Package id 0 54 °C",
        "80% | now | BAT0 9.5 W",
        "50% | now | card0 memory 1.0 GiB of 8.0 GiB",
        "running 3  blocked 1 | now",
        "10/s | now",
        "dirty 2.0 MiB  being written 0 B | now",
        "core 0 3.4 GHz  core 1 800 MHz | now",
    ];
    assert_eq!(said, expected, "{kinds:?}");
}

#[test]
fn the_keyboard_moves_the_reading_pointed_at_a_reading_at_a_time_and_escape_puts_it_away() {
    let mut pane = machined(WIDE, View::Resources);
    pane.focus = Stop::Sidebar;
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Chart(0));
    // Memory's, read from the first reading.
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Chart(1));
    let when = |pane: &mut Pane| match pane.told().on {
        On::Chart { pointed, .. } => pointed.map(|said| said[1].clone()),
        on => panic!("{on:?}"),
    };
    assert_eq!(when(&mut pane), None);
    pane.stale();
    let left = walk(Way::Back, Reach::Character);
    press(&mut pane, left.clone(), Duration::ZERO);
    assert!(pane.stale());
    assert_eq!(
        when(&mut pane).as_deref(),
        Some("now"),
        "from none, the newest"
    );
    press(&mut pane, left, Duration::ZERO);
    assert_eq!(when(&mut pane).as_deref(), Some("1 s ago"));
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(when(&mut pane).as_deref(), Some("2 s ago"), "Home");
    press(&mut pane, walk(Way::On, Reach::Character), Duration::ZERO);
    assert_eq!(when(&mut pane).as_deref(), Some("1 s ago"));
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    assert_eq!(when(&mut pane), None);
    // Escape again, and a key that is nothing to it, change nothing.
    pane.stale();
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    press(&mut pane, typed("x"), Duration::ZERO);
    assert!(!pane.stale());
    // The graph the keyboard is on, ringed.
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (_, area) = pane.places().unwrap().charts[1];
    let ring = Theme::default().style(Part::Chart, States::NONE.with(State::Focused));
    let (_, other) = pane.places().unwrap().charts[0];
    assert!(!any_of(
        &canvas,
        (other.0, other.1 + 40, 2, 20),
        ring.border.left.color
    ));
    let edge = (area.0, area.1 + 40, 2, 20);
    assert!(any_of(&canvas, edge, ring.border.left.color));
}

#[test]
fn show_as_tables_puts_each_graphs_readings_as_a_table_newest_first_and_g_does_too() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(2, WIDE);
    assert_eq!(pane.shown, Shown::Tables);
    pane.focus = Stop::Chart(0);
    let chosen = |pane: &mut Pane| match pane.told().on {
        On::Readings { name, chosen } => (name, chosen),
        on => panic!("{on:?}"),
    };
    let cell = |when: &str| {
        Some(vec![
            ("When".to_owned(), when.to_owned()),
            ("Processor".to_owned(), "50%".to_owned()),
        ])
    };
    assert_eq!(chosen(&mut pane), ("Processor".to_owned(), cell("now")));
    // Its rows walked as a table's.
    pane.paint(WIDE, Scale::ONE);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(chosen(&mut pane).1, cell("1 s ago"));
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    // The oldest, at which the processor had no share yet, says nothing.
    let oldest = vec![
        ("When".to_owned(), "2 s ago".to_owned()),
        ("Processor".to_owned(), String::new()),
    ];
    assert_eq!(chosen(&mut pane).1, Some(oldest.clone()));
    press(&mut pane, (Key::Nothing, PAGE_UP), Duration::ZERO);
    assert_eq!(chosen(&mut pane).1, cell("now"));
    press(&mut pane, (Key::Nothing, PAGE_DOWN), Duration::ZERO);
    assert_eq!(chosen(&mut pane).1, Some(oldest.clone()), "Page Down");
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(chosen(&mut pane).1, cell("now"), "Home");
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(chosen(&mut pane).1, cell("1 s ago"), "Up");
    pane.stale();
    press(&mut pane, typed("x"), Duration::ZERO);
    assert!(!pane.stale(), "nothing to a table");
    // Drawn as a table: its headings' words where the graph was.
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (_, area) = pane.places().unwrap().charts[0];
    let heading = Theme::default()
        .style(Part::TableHeader, States::NONE)
        .color;
    assert!(any_of(&canvas, (area.0, area.1, 200, 28), heading));
    // g puts the graphs back, and the tables again, the View menu open or
    // not, its row ticked while they are tables; but in the search, where
    // it is typed.
    press(&mut pane, typed("g"), Duration::ZERO);
    assert_eq!(pane.shown, Shown::Graphs);
    press(&mut pane, typed("G"), Duration::ZERO);
    assert_eq!(pane.shown, Shown::Tables);
    pane.focus = Stop::View;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    let told = pane.told();
    assert_eq!(told.on, On::Menu("Show as tables".to_owned()));
    assert!(told.menu[2].on, "{:?}", told.menu);
    press(&mut pane, typed("g"), Duration::ZERO);
    assert_eq!(pane.shown, Shown::Graphs);
    assert!(!pane.told().menu[2].on);
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.shown, Shown::Tables, "Enter on its row");
    assert_eq!(pane.told().menu, [], "and the menu closed");
    pane.shown = Shown::Graphs;
    pane.focus = Stop::Search;
    press(&mut pane, typed("g"), Duration::ZERO);
    assert_eq!(pane.shown, Shown::Graphs);
    assert_eq!(pane.search.text(), "g");
    // Over a table, the pointer points at no reading.
    pane.shown = Shown::Tables;
    pane.paint(WIDE, Scale::ONE);
    pane.point_at(in_room(&pane, 0), Duration::ZERO);
    assert_eq!(pane.hovered, Target::Chart(0, None));
    // In the view of the processes, g is typed into the search from the
    // list.
    pane.show(View::Processes);
    pane.focus = Stop::List;
    press(&mut pane, typed("g"), Duration::ZERO);
    assert_eq!(pane.shown, Shown::Tables);
    assert_eq!(pane.search.text(), "gg");
}

/// A point inside the graph at `place`, as last painted.
fn in_room(pane: &Pane, place: usize) -> (f64, f64) {
    let (_, area) = pane.places().unwrap().charts[place];
    middle(area)
}

#[test]
fn the_list_of_graphs_scrolls_by_whole_graphs_and_keeps_the_one_the_keyboard_is_on_in_sight() {
    let mut pane = machined(SIZE, View::Resources);
    let room = pane.places().unwrap().list;
    let wheel = |pane: &mut Pane, down| {
        pane.pointer(Pointer::Scrolled { across: 0.0, down }, Duration::ZERO);
    };
    pane.point_at(middle(room), Duration::ZERO);
    wheel(&mut pane, 30.0);
    assert_eq!(pane.first, 0, "less than a step");
    wheel(&mut pane, 10.0);
    assert_eq!(pane.first, 1);
    wheel(&mut pane, 4000.0);
    let last = pane.first;
    assert!(last > 1);
    wheel(&mut pane, 400.0);
    assert_eq!(pane.first, last, "no further than its foot");
    // Painted from there, no featured graph in sight, and a bar at the
    // right.
    let canvas = pane.paint(SIZE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    let count = pane.resources.charts.len();
    let featured = |place: &usize| pane.resources.charts[*place].featured;
    assert!(!places.charts.iter().any(|(place, _)| featured(place)));
    // Right of the graphs, where nothing else is drawn on the ground.
    let ground = argb(Theme::default().style(Part::Table, States::NONE).background);
    let column = room.0.unsigned_abs() + room.2 - 4;
    let rows = room.1.unsigned_abs()..room.1.unsigned_abs() + room.3;
    let barred = |canvas: &Canvas| rows.clone().any(|y| canvas.at(column, y) != ground);
    assert!(barred(&canvas));
    wheel(&mut pane, -100_000.0);
    assert_eq!(pane.first, 0);
    // Off the list, the wheel scrolls nothing.
    pane.point_at(middle(places.view), Duration::ZERO);
    wheel(&mut pane, 400.0);
    assert_eq!(pane.first, 0);
    // Tab onto the last graph scrolls it into sight, whole.
    pane.focus = Stop::Chart(count - 2);
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Chart(count - 1));
    pane.paint(SIZE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    let (_, area) = places
        .charts
        .iter()
        .find(|(at, _)| *at == count - 1)
        .unwrap();
    assert!(area.1 + area.3.cast_signed() <= places.list.1 + places.list.3.cast_signed());
    // And back onto the first, from the top.
    pane.focus = Stop::Sidebar;
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.first, 0);
}

#[test]
fn a_reading_while_held_draws_nothing_and_once_let_go_the_figures_are_the_newest() {
    let mut pane = machined(WIDE, View::Processes);
    pane.focus = Stop::Hold;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    pane.stale();
    let mut quiet = machine(4);
    quiet.load = None;
    pane.take(
        (
            Ok(Reading {
                processes: Vec::new(),
            }),
            quiet,
        ),
        SECOND,
    );
    assert!(!pane.stale());
    assert_eq!(pane.told().head[0], "Processor 50% load 1.0");
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert!(pane.stale());
    assert_eq!(pane.told().head[0], "Processor 50%");
}

#[test]
fn the_keyboard_on_a_graph_gone_is_put_on_the_last_left() {
    let mut pane = machined(WIDE, View::Resources);
    let count = pane.resources.charts.len();
    pane.focus = Stop::Chart(count - 1);
    let mut fewer = machine(4);
    fewer.frequencies.clear();
    pane.take(
        (
            Ok(Reading {
                processes: Vec::new(),
            }),
            fewer,
        ),
        SECOND,
    );
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.focus, Stop::Chart(count - 2));
    // None left, Show as tables.
    let mut none = super::pane();
    none.show(View::Resources);
    none.focus = Stop::Chart(3);
    none.take(
        (
            Ok(Reading {
                processes: Vec::new(),
            }),
            System::default(),
        ),
        SECOND,
    );
    none.take(
        (
            Ok(Reading {
                processes: Vec::new(),
            }),
            System::default(),
        ),
        SECOND,
    );
    none.paint(SIZE, Scale::ONE);
    assert_eq!(none.focus, Stop::Hold);
}

#[test]
fn a_press_on_a_graph_gives_it_the_keyboard_and_off_the_list_is_nothing() {
    let mut pane = machined(WIDE, View::Resources);
    pane.click_at(in_room(&pane, 1), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Chart(1));
    // Pressed on one graph and let go on another does nothing more.
    pane.point_at(in_room(&pane, 0), Duration::ZERO);
    let left = |pressed| Pointer::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    pane.pointer(left(true), Duration::ZERO);
    pane.point_at(in_room(&pane, 1), Duration::ZERO);
    pane.pointer(left(false), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Chart(0), "given as it went down");
    // Between the search and Hold, over neither nor the list, nothing.
    let (left, top, ..) = pane.places().unwrap().hold;
    let (from, _, wide, _) = pane.places().unwrap().search;
    let between = from + wide.cast_signed() + 4;
    pane.point_at((f64::from(between), f64::from(top + 4)), Duration::ZERO);
    assert_eq!(pane.hovered, Target::Nothing);
    assert!(left > between);
}

#[test]
fn tab_from_a_stop_no_longer_there_goes_on_to_the_first_or_back_to_the_last() {
    let mut pane = machined(SIZE, View::Processes);
    pane.focus = Stop::End;
    assert!(!pane.can_end(), "nothing chosen");
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Fold);
    pane.focus = Stop::End;
    press(&mut pane, (Key::Previous, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
}

#[test]
fn a_screen_reader_is_told_what_the_keyboard_is_on_in_each_stop() {
    let mut pane = machined(SIZE, View::Processes);
    assert_eq!(pane.told().on, On::List(None), "where it starts");
    pane.focus = Stop::Search;
    assert_eq!(pane.told().on, On::Search(String::new()));
    pane.focus = Stop::Hold;
    assert_eq!(pane.told().on, On::Hold(false));
    pane.focus = Stop::List;
    assert_eq!(pane.told().on, On::List(None), "nothing chosen");
    pane.watch.tasks.choose(0);
    let On::List(Some(cells)) = pane.told().on else {
        panic!("a row chosen");
    };
    assert_eq!(cells[0], ("Name".to_owned(), "busy".to_owned()));
    pane.focus = Stop::End;
    assert_eq!(pane.told().on, On::End);
    // In the view of the resources, the head is not told.
    pane.show(View::Resources);
    assert_eq!(pane.told().head, Vec::<String>::new());
    pane.focus = Stop::View;
    assert_eq!(pane.told().on, On::View(false));
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("List".to_owned()), "opened");
    pane.close_menu();
    // A graph gone is told as nothing.
    pane.focus = Stop::Chart(99);
    assert_eq!(
        pane.told().on,
        On::Chart {
            name: String::new(),
            newest: String::new(),
            pointed: None
        }
    );
}

#[test]
fn the_sidebar_is_not_ringed_while_a_question_is_asked() {
    let sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.watch.tasks.choose(0);
    pane.paint(WIDE, Scale::ONE);
    pane.focus = Stop::Sidebar;
    // Ringed once the keyboard is used.
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    assert!(pane.sidebar.focused);
    let end = middle(pane.places().unwrap().end);
    pane.click_at(end, Duration::ZERO);
    assert!(pane.asking.is_some());
    pane.paint(WIDE, Scale::ONE);
    assert!(!pane.sidebar.focused);
}

#[test]
fn keys_for_a_graph_gone_before_the_window_was_drawn_again_do_nothing() {
    let mut pane = machined(WIDE, View::Resources);
    // The keyboard used already, so that its ring is no change.
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    for shown in [Shown::Graphs, Shown::Tables] {
        pane.shown = shown;
        pane.focus = Stop::Chart(99);
        pane.stale();
        for key in [walk(Way::Back, Reach::Character), (Key::Down, 108)] {
            press(&mut pane, key, Duration::ZERO);
        }
        assert!(!pane.stale(), "{shown:?}");
    }
}

#[test]
fn a_graph_under_more_shown_as_a_table_scrolls_its_rows_too() {
    let mut pane = machined(WIDE, View::Resources);
    pane.shown = Shown::Tables;
    let last = pane.resources.charts.len() - 1;
    assert!(!pane.resources.charts[last].featured);
    pane.focus = Stop::Chart(last);
    pane.paint(WIDE, Scale::ONE);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.chart_tables[last].chosen, 1);
}

/// The machine as [`machine`] says it at `step`, but with a mebibyte of
/// memory in use for each step, so that each reading's figure is its own.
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

/// What is said of the reading pointed at in the graph the keyboard is on.
fn pointed(pane: &mut Pane) -> Option<Vec<String>> {
    match pane.told().on {
        On::Chart { pointed, .. } => pointed,
        on => panic!("{on:?}"),
    }
}

/// The reading chosen in the table the keyboard is on.
fn chosen_reading(pane: &mut Pane) -> Option<Vec<(String, String)>> {
    match pane.told().on {
        On::Readings { chosen, .. } => chosen,
        on => panic!("{on:?}"),
    }
}

#[test]
fn a_reading_pointed_at_from_the_keyboard_stays_that_reading_until_older_than_the_graph_shows() {
    // Two minutes of readings, the graph full: each new one lets the
    // oldest go.
    let mut pane = full(120);
    pane.focus = Stop::Chart(1);
    let left = walk(Way::Back, Reach::Character);
    press(&mut pane, left.clone(), Duration::ZERO);
    let newest = pointed(&mut pane).unwrap();
    press(&mut pane, left, Duration::ZERO);
    let before = pointed(&mut pane).unwrap();
    assert_eq!(before[1], "1 s ago");
    assert_ne!(before[0], newest[0], "each reading its own figure");
    pane.take(varied(121), SECOND);
    let after = pointed(&mut pane).unwrap();
    assert_eq!(
        (after[0].as_str(), after[1].as_str()),
        (before[0].as_str(), "2 s ago")
    );
    // The oldest, at the next reading, is older than the graph shows.
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(pointed(&mut pane).unwrap()[1], "1 min 59 s ago");
    pane.take(varied(122), SECOND);
    assert_eq!(pointed(&mut pane), None);
    // Read a minute apart, one is older than the graph shows while still
    // kept: it is pointed at no longer, and the arrow points from none, at
    // the newest.
    let mut slow = super::pane();
    let minute = Duration::from_secs(61);
    for step in 1..=3 {
        slow.take(varied(step), minute);
    }
    slow.show(View::Resources);
    slow.paint(WIDE, Scale::ONE);
    slow.focus = Stop::Chart(1);
    press(&mut slow, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(pointed(&mut slow).unwrap()[1], "1 min 1 s ago");
    slow.take(varied(4), minute);
    assert_eq!(pointed(&mut slow), None);
    press(&mut slow, walk(Way::Back, Reach::Character), Duration::ZERO);
    assert_eq!(pointed(&mut slow).unwrap()[1], "now");
}

#[test]
fn a_reading_chosen_in_a_graphs_table_stays_chosen_as_readings_arrive_until_it_is_gone() {
    let mut pane = full(120);
    pane.shown = Shown::Tables;
    pane.focus = Stop::Chart(1);
    pane.paint(WIDE, Scale::ONE);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    let before = chosen_reading(&mut pane).unwrap();
    assert_eq!(before[0].1, "1 s ago");
    let first = pane.chart_tables[1].first;
    pane.take(varied(121), SECOND);
    let after = chosen_reading(&mut pane).unwrap();
    assert_eq!(after[0].1, "2 s ago");
    assert_eq!(after[1], before[1], "the same reading's figure");
    assert_eq!(
        pane.chart_tables[1].first,
        first + 1,
        "the rows in sight too"
    );
    // The oldest, at the next reading, is gone, and nothing is chosen;
    // then a key chooses from the newest, not from past the last.
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    assert_eq!(chosen_reading(&mut pane).unwrap()[0].1, "1 min 59 s ago");
    pane.take(varied(122), SECOND);
    assert_eq!(chosen_reading(&mut pane), None);
    pane.paint(WIDE, Scale::ONE);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(chosen_reading(&mut pane).unwrap()[0].1, "now");
    // Before the graph is full, nothing is let go, and the rows still
    // move down as each reading joins at the top.
    let mut early = full(3);
    early.shown = Shown::Tables;
    early.focus = Stop::Chart(1);
    early.paint(WIDE, Scale::ONE);
    press(&mut early, (Key::Down, 108), Duration::ZERO);
    let before = chosen_reading(&mut early).unwrap();
    early.take(varied(4), SECOND);
    let after = chosen_reading(&mut early).unwrap();
    assert_eq!((after[0].1.as_str(), &after[1]), ("2 s ago", &before[1]));
}

#[test]
fn a_graphs_table_left_at_its_newest_reading_keeps_the_newest_as_readings_arrive() {
    let mut pane = full(3);
    pane.shown = Shown::Tables;
    pane.focus = Stop::Chart(1);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(chosen_reading(&mut pane).unwrap()[0].1, "now");
    for step in 4..=6 {
        pane.take(varied(step), SECOND);
        let newest = chosen_reading(&mut pane).unwrap();
        assert_eq!(newest[0].1, "now", "at the reading of step {step}");
        let table = pane.chart_tables[1];
        assert_eq!((table.chosen, table.first), (0, 0));
    }
    // Moved off it, the reading chosen is followed.
    pane.paint(WIDE, Scale::ONE);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    let before = chosen_reading(&mut pane).unwrap();
    assert_eq!(before[0].1, "1 s ago");
    pane.take(varied(7), SECOND);
    let after = chosen_reading(&mut pane).unwrap();
    assert_eq!((after[0].1.as_str(), &after[1]), ("2 s ago", &before[1]));
}

/// A window of two minutes of readings with the keyboard on the memory's
/// graph and the pointer resting on it, at its newest reading.
fn keyed_under_the_pointer() -> Pane {
    let mut pane = full(120);
    pane.focus = Stop::Chart(1);
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert_eq!(pointed(&mut pane).unwrap()[1], "now");
    pane
}

#[test]
fn a_key_on_the_graph_under_the_pointer_takes_its_reading_from_the_pointer() {
    let mut pane = keyed_under_the_pointer();
    let left = walk(Way::Back, Reach::Character);
    press(&mut pane, left.clone(), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pointed(&mut pane).unwrap()[1], "1 s ago");
    press(&mut pane, left, Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pointed(&mut pane).unwrap()[1], "2 s ago", "walked back two");
    // The pointer leaving takes the graph back, and puts its lines away.
    pane.pointer(Pointer::Left, Duration::ZERO);
    assert_eq!(pointed(&mut pane), None);
}

#[test]
fn a_key_on_any_graph_takes_the_moment_from_the_pointer_on_another_until_it_moves() {
    let mut pane = full(3);
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert_eq!(pane.moment, Some(2), "the pointer's");
    pane.focus = Stop::Chart(0);
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(pane.moment, Some(0), "the keyboard's");
    // A reading drawn under the resting pointer leaves it the keyboard's,
    // at the same reading.
    pane.take(varied(4), SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.moment, Some(0));
    // The pointer moving takes it back.
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert_eq!(pane.moment, Some(3), "the newest, under it");
}

#[test]
fn a_reading_the_keyboard_took_from_the_pointer_is_followed_as_readings_arrive() {
    let mut pane = keyed_under_the_pointer();
    press(&mut pane, walk(Way::Back, Reach::Character), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    let before = pointed(&mut pane).unwrap();
    pane.take(varied(121), SECOND);
    pane.paint(WIDE, Scale::ONE);
    let after = pointed(&mut pane).unwrap();
    assert_eq!(
        (after[0].as_str(), after[1].as_str()),
        (before[0].as_str(), "2 s ago")
    );
}

#[test]
fn escape_on_the_graph_under_the_pointer_puts_its_lines_away_until_the_pointer_moves() {
    let mut pane = keyed_under_the_pointer();
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(pointed(&mut pane), None);
    assert_eq!(hair(&pane, &canvas, 1), Vec::<u32>::new(), "no lines drawn");
    // The pointer moving takes the graph back.
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert_eq!(pointed(&mut pane).unwrap()[1], "now");
}

#[test]
fn the_pointers_lines_follow_the_reading_under_it_as_readings_move_beneath_it() {
    let mut pane = full(3);
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert_eq!(pane.moment, Some(2), "the newest");
    pane.take(varied(4), SECOND);
    assert!(pane.stale(), "a reading to draw");
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.moment, Some(3), "the newest again");
    assert!(pane.stale(), "drawn again, at it");
    pane.paint(WIDE, Scale::ONE);
    assert!(!pane.stale(), "and then not again");
    // A full graph lets its oldest go, and the reading under the pointer is
    // drawn where it was at once, the next reading at its place.
    let mut full = full(120);
    full.point_at(in_graph(&full, 1, 0.5), Duration::ZERO);
    let under = full.moment;
    assert!(under.is_some());
    let canvas = full.paint(WIDE, Scale::ONE);
    let before = hair(&full, &canvas, 1);
    assert_eq!(before.len(), 1, "{before:?}");
    full.take(varied(121), SECOND);
    full.stale();
    let canvas = full.paint(WIDE, Scale::ONE);
    assert_eq!(hair(&full, &canvas, 1), before);
    assert_eq!(full.moment, under);
    assert!(!full.stale(), "nothing more to draw");
}

/// The columns of the fine line down from the reading pointed at in the
/// graph at `place` on `canvas`, as last painted: those of its colour just
/// over the foot of the graph's room.
fn hair(pane: &Pane, canvas: &Canvas, place: usize) -> Vec<u32> {
    let (_, area) = pane.places().unwrap().charts[place];
    let (_, laid) = pane
        .charts_laid
        .iter()
        .find(|(at, _)| *at == place)
        .unwrap();
    let (left, top, width, height) = laid.room;
    let row = (area.1 + top).unsigned_abs() + height - 2;
    let from = (area.0 + left).unsigned_abs();
    let color = argb(
        Theme::default()
            .style(Part::ChartCrosshair, States::NONE)
            .color,
    );
    (from..from + width)
        .filter(|column| canvas.at(*column, row) == color)
        .collect()
}

/// The place of the graph of `name` among them.
fn place_of(pane: &Pane, name: &str) -> usize {
    let charts = &pane.resources.charts;
    charts.iter().position(|chart| chart.name == name).unwrap()
}

#[test]
fn a_graph_coming_or_going_before_another_moves_neither_the_keyboard_nor_what_is_pointed_at() {
    let mut pane = machined(WIDE, View::Resources);
    let network = place_of(&pane, "Network");
    pane.focus = Stop::Chart(network);
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    pane.chart_tables[network].chosen = 1;
    // Swap goes, before the network.
    let mut swapless = machine(4);
    swapless.memory.swap_total = Some(0);
    let processes = || Reading {
        processes: Vec::new(),
    };
    pane.take((Ok(processes()), swapless), SECOND);
    pane.paint(WIDE, Scale::ONE);
    let moved = place_of(&pane, "Network");
    assert_eq!(moved, network - 1);
    assert_eq!(pane.focus, Stop::Chart(moved));
    assert_eq!(pointed(&mut pane).unwrap()[1], "1 s ago");
    assert_eq!(pane.chart_tables[moved].chosen, 2);
    // And comes back.
    pane.take((Ok(processes()), machine(5)), SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(place_of(&pane, "Network"), network);
    assert_eq!(pane.focus, Stop::Chart(network));
    assert_eq!(pointed(&mut pane).unwrap()[1], "2 s ago");
    // The swap's graph, new again, has its table at its newest.
    let swap = place_of(&pane, "Swap");
    let table = pane.chart_tables[swap];
    assert_eq!((table.chosen, table.first), (0, 0));
}

#[test]
fn the_figures_along_each_graphs_axis_are_written_once_a_reading_and_not_as_it_is_painted() {
    let mut pane = machined(WIDE, View::Resources);
    let before = resources::PIECES_MADE.get();
    pane.stale = true;
    pane.paint(WIDE, Scale::ONE);
    assert!(pane.places().unwrap().charts.len() > 1, "graphs in sight");
    assert_eq!(resources::PIECES_MADE.get(), before, "painted again: none");
    pane.take(reading_at(4), SECOND);
    pane.paint(WIDE, Scale::ONE);
    let graphs = pane.resources.charts.len();
    assert_eq!(resources::PIECES_MADE.get() - before, graphs, "once each");
}

#[test]
fn the_pointer_moving_over_a_graph_writes_none_of_its_figures() {
    let mut pane = machined(WIDE, View::Resources);
    let before = resources::PIECES_MADE.get();
    for across in [0.2, 0.5, 0.75, 0.9999] {
        pane.point_at(in_graph(&pane, 1, across), Duration::ZERO);
    }
    assert_eq!(pane.moment, Some(2), "pointed at all the same");
    assert_eq!(resources::PIECES_MADE.get(), before);
}

#[test]
fn what_the_pointer_was_over_is_known_by_its_graph_until_it_is_found_again() {
    // The processor's graph goes, before the memory's.
    let unbusy = || {
        let mut system = machine(4);
        system.processor = None;
        let processes = Vec::new();
        (Ok(Reading { processes }), system)
    };
    let mut pane = machined(WIDE, View::Resources);
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    pane.take(unbusy(), SECOND);
    pane.told();
    assert_eq!(place_of(&pane, "Memory"), 0);
    assert_eq!(pane.hovered, Target::Chart(0, Some(2)));
    // A graph gone that the pointer was over, over the list.
    let mut pane = machined(WIDE, View::Resources);
    pane.point_at(in_graph(&pane, 0, 0.9999), Duration::ZERO);
    pane.take(unbusy(), SECOND);
    pane.told();
    assert_eq!(pane.hovered, Target::Resources);
}

#[test]
fn a_view_shown_or_the_list_scrolled_under_the_pointer_leaves_no_lines_behind() {
    // Short enough that the list scrolls past the heading of More.
    const SHORT: (u32, u32) = (WIDE.0, 480);
    let mut pane = machined(SHORT, View::Resources);
    // As a list, one to a row.
    pane.layout = Layout::List;
    pane.paint(SHORT, Scale::ONE);
    pane.point_at(in_graph(&pane, 1, 0.9999), Duration::ZERO);
    assert_eq!(pane.moment, Some(2));
    // The processes shown from the keyboard, the pointer still there.
    pane.focus = Stop::Sidebar;
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.view, View::Processes);
    assert_eq!(pane.moment, None);
    // Scrolled by a graph, the moment is the one under the pointer on the
    // graph now under it.
    pane.show(View::Resources);
    pane.paint(SHORT, Scale::ONE);
    let at = in_graph(&pane, 1, 0.9999);
    pane.point_at(at, Duration::ZERO);
    pane.pointer(
        Pointer::Scrolled {
            across: 0.0,
            down: 40.0,
        },
        Duration::ZERO,
    );
    assert_eq!((pane.first, pane.moment), (1, None), "put away");
    pane.paint(SHORT, Scale::ONE);
    assert_eq!(pane.moment, Some(2));
    assert_eq!(pane.hovered, Target::Chart(2, Some(2)));
    // Scrolled past the heading of More, the same graph is still under the
    // pointer: its lines put away as it scrolled are drawn again.
    let featured = place_of(&pane, "Processes started");
    pane.first = featured;
    pane.paint(SHORT, Scale::ONE);
    pane.point_at(in_graph(&pane, featured, 0.9999), Duration::ZERO);
    assert_eq!(pane.moment, Some(2));
    pane.pointer(
        Pointer::Scrolled {
            across: 0.0,
            down: 40.0,
        },
        Duration::ZERO,
    );
    assert_eq!(pane.first, featured + 1);
    pane.stale();
    pane.paint(SHORT, Scale::ONE);
    assert_eq!(pane.hovered, Target::Chart(featured, Some(2)));
    assert!(pane.stale(), "to be drawn again");
}

#[test]
fn the_figures_of_a_view_not_shown_are_not_made_until_it_is() {
    let mut pane = machined(WIDE, View::Processes);
    assert_eq!(pane.resources, figures::Resources::default());
    pane.show(View::Resources);
    pane.told();
    let made = pane.resources.clone();
    assert_eq!(made.charts.len(), 13, "every graph of the machine");
    // A reading while the graphs are shown leaves the head as it was.
    let head = pane.head.clone();
    let mut quiet = machine(4);
    quiet.load = None;
    let nothing = || Reading {
        processes: Vec::new(),
    };
    pane.take((Ok(nothing()), quiet), SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.head, head);
    assert_ne!(pane.resources, made);
    // And one while the processes are leaves the graphs.
    pane.show(View::Processes);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.told().head[0], "Processor 50%");
    let made = pane.resources.clone();
    pane.take((Ok(nothing()), machine(5)), SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.resources, made);
    pane.show(View::Resources);
    pane.told();
    assert_ne!(pane.resources, made);
}

#[test]
fn a_graphs_table_rows_are_made_once_for_each_reading_and_only_where_shown() {
    // Counted on this thread, from before.
    let before = resources::TABLES_MADE.get();
    let made = || resources::TABLES_MADE.get() - before;
    let mut pane = machined(WIDE, View::Resources);
    pane.paint(WIDE, Scale::ONE);
    pane.focus = Stop::Chart(0);
    pane.told();
    assert_eq!(made(), 0, "as graphs");
    pane.shown = Shown::Tables;
    pane.paint(WIDE, Scale::ONE);
    let shown = pane.places().unwrap().charts.len();
    assert_eq!(made(), shown, "one for each in sight");
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    pane.told();
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(made(), shown, "kept");
    pane.take(reading_at(4), SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(made(), 2 * shown, "made again");
}

#[test]
fn of_many_cores_the_head_at_a_moment_says_the_busiest_and_the_fastest_as_it_does_now() {
    let mut pane = pane();
    for step in 1..=3 {
        let (reading, _) = reading_at(step);
        pane.take((reading, many_cores(step)), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(View::Resources);
    pane.paint(WIDE, Scale::ONE);
    let speed = place_of(&pane, "Core speed");
    pane.focus = Stop::Chart(speed);
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    let now = Some("now".to_owned());
    assert_eq!(says(&pane, speed), ("6.3 GHz".to_owned(), now.clone()));
    let processor = place_of(&pane, "Processor");
    let newest = pane.resources.charts[processor].newest.clone();
    assert_eq!(says(&pane, processor), (newest, now));
}

#[test]
fn before_anything_is_read_the_resources_are_empty_and_tab_onto_a_graph_waits_to_be_drawn() {
    let mut pane = pane();
    pane.show(View::Resources);
    let canvas = pane.paint(SIZE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    assert_eq!(places.charts, []);
    let table = Theme::default().style(Part::Table, States::NONE);
    assert!(!any_of(&canvas, places.list, table.color), "no words");
    assert!(
        any_of(&canvas, places.list, ground()),
        "the window's ground"
    );
    // Read, but not yet drawn: Tab onto a graph scrolls nothing yet.
    let mut fresh = super::pane();
    fresh.show(View::Resources);
    fresh.take(reading_at(1), SECOND);
    fresh.take(reading_at(2), SECOND);
    fresh.told();
    fresh.focus = Stop::Sidebar;
    press(&mut fresh, (Key::Next, TAB), Duration::ZERO);
    assert_eq!((fresh.focus, fresh.first), (Stop::Chart(0), 0));
}

/// What the head of the graph at `place` says at its right.
fn says(pane: &Pane, place: usize) -> (String, Option<String>) {
    pane.head_says(&pane.resources.charts[place])
}
