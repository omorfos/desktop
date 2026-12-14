//! The graphs of the resources as a list or as a grid (ADR 138): the View
//! menu that chooses which, where it stands, its rows, their signs and
//! ticks, the keys and presses on it, and the graphs side by side as many
//! as the width holds.

use super::*;
use crate::window::figures::Kind;
use crate::window::figures::tests::machine;
use crate::window::{Layout, MenuRow, On, Pace, Shown, View};
use omorfos_ui::Pointing;

/// A window as wide as the one the maintainer tried.
const WIDE: (u32, u32) = (900, 620);

/// A window that has read the machine three times, a second apart, given
/// the keyboard, drawn by `theme`, and painted `size` large in `view`.
fn machined_in(theme: Theme, size: (u32, u32), view: View) -> Pane {
    let watch = Watch::new(UNITS, PathBuf::from("/"));
    let mut pane = Pane::new(watch, theme, Words::in_languages(&TASKS, &[]));
    pane.stand_on(SOLID);
    for step in 1..=3 {
        let processes = vec![process(10, "busy", step * 10)];
        pane.take((Ok(Reading { processes }), machine(step)), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.show(view);
    pane.paint(size, Scale::ONE);
    pane
}

/// The same, in the theme omorfos has.
fn machined(size: (u32, u32), view: View) -> Pane {
    machined_in(Theme::default(), size, view)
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

/// The tops of the tiles of the graphs in sight, and how many graphs stand
/// in the first row of them.
fn first_row(pane: &Pane) -> usize {
    let tiles = &pane.places().unwrap().tiles;
    tiles.iter().take_while(|tile| tile.1 == tiles[0].1).count()
}

/// How wide a graph's tile is at the least in a grid, as the theme says
/// it: the least width of a graph, `chart`'s, and the tile's padding.
fn least(theme: &Theme) -> u32 {
    let chart = theme.style(Part::Chart, States::NONE).min_width;
    chart + theme.style(Part::TasksTile, States::NONE).inset().across()
}

#[test]
fn the_view_button_ends_the_row_and_its_menu_hangs_under_it_titled_view_its_rows_and_their_ticks() {
    let mut pane = machined(WIDE, View::Resources);
    let places = pane.places().unwrap().clone();
    let room = Theme::default().style(Part::Tasks, States::NONE).padding;
    // At the end of the row of controls, on the gutter, Hold before it.
    let (left, top, wide, tall) = places.view;
    assert_eq!(left + wide.cast_signed(), (900 - room.right).cast_signed());
    assert_eq!((top, tall), (places.hold.1, places.hold.3));
    assert_eq!(places.hold.0 + (places.hold.2 + GAP).cast_signed(), left);
    // In the same place in the view of the processes.
    let other = machined(WIDE, View::Processes);
    assert_eq!(other.places().unwrap().view, places.view);
    // Pressed, its menu hangs under it, its right edge under the button's,
    // over what is there, and it says what it holds.
    assert_eq!(places.menu, None);
    pane.click_at(middle(places.view), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let menu = pane.places().unwrap().menu.unwrap();
    assert_eq!(menu.0 + menu.2.cast_signed(), left + wide.cast_signed());
    assert_eq!(menu.1, top + tall.cast_signed() + 4);
    let told = pane.told();
    let rows = [
        row("List", false, None),
        row("Grid", true, None),
        row("Show as tables", false, None),
        row("Every second", true, None),
        row("Every 2 seconds", false, None),
        row("Every 5 seconds", false, None),
    ];
    assert_eq!(told.menu, rows);
    assert_eq!(told.on, On::View(true), "opened by the pointer, no row lit");
    // Its rows' signs and the tick of the layout chosen in the accent, the
    // others in the menu's sign's colour.
    let theme = Theme::default();
    let on = theme
        .style(Part::MenuSign, States::NONE.with(State::Active))
        .color;
    let off = theme.style(Part::MenuSign, States::NONE).color;
    let item = theme.style(Part::MenuItem, States::NONE).inset();
    let sign =
        |(left, top, _, tall): Area| (left + item.left.cast_signed(), top + 6, 16, tall - 12);
    let tick = |(left, top, wide, tall): Area| {
        let right = left + (wide - item.right).cast_signed();
        (right - 16, top + 6, 16, tall - 12)
    };
    let list = pane.menu_row(0);
    let grid = pane.menu_row(1);
    // Ink nearer the colour than the menu's ground, as a sign drawn
    // smooth is.
    let mut ground = theme.style(Part::Menu, States::NONE).background;
    ground.alpha = u8::MAX;
    let near = |area: Area, ink: Color| {
        let (left, top, wide, tall) = area;
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        let apart = |pixel: u32, to: Color| {
            let [_, red, green, blue] = pixel.to_be_bytes();
            u32::from(red.abs_diff(to.red))
                + u32::from(green.abs_diff(to.green))
                + u32::from(blue.abs_diff(to.blue))
        };
        (top..top + tall)
            .flat_map(|y| (left..left + wide).map(move |x| (x, y)))
            .filter(|(x, y)| {
                let pixel = canvas.at(*x, *y);
                apart(pixel, ink) * 2 < apart(pixel, ground)
            })
            .count()
    };
    assert!(near(sign(grid), on) > 10, "Grid's sign");
    assert!(near(tick(grid), on) > 6, "Grid's tick");
    assert!(near(sign(list), off) > 10, "List's sign");
    assert_eq!(near(tick(list), on), 0, "no tick on List");
    // Its heading, dim, over its rows.
    let heading = theme.style(Part::MenuHeading, States::NONE).color;
    let above = (
        menu.0 + 4,
        menu.1 + 2,
        menu.2 - 8,
        (list.1 - menu.1).unsigned_abs() - 2,
    );
    assert!(any_of(&canvas, above, heading), "View");
}

#[test]
fn enter_space_or_down_on_the_view_button_opens_its_menu_on_the_layout_chosen_and_walks_it() {
    let mut pane = machined(WIDE, View::Resources);
    pane.focus = Stop::View;
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Grid".to_owned()), "Down");
    // Up walks it; Enter lays the graphs out as its row says and closes
    // it, the keyboard back on the button.
    pane.first = 1;
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("List".to_owned()));
    assert_eq!(pane.layout, Layout::Grid, "walking chooses nothing");
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!((pane.layout, pane.first), (Layout::List, 0), "from the top");
    assert_eq!((pane.menu, pane.focus), (None, Stop::View));
    // Space opens it on the layout chosen; Down, Up, Home and End walk it.
    press(&mut pane, typed(" "), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("List".to_owned()), "Space");
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    assert_eq!(
        pane.told().on,
        On::Menu("Every 5 seconds".to_owned()),
        "End"
    );
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Every 2 seconds".to_owned()), "Up");
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("List".to_owned()), "Home");
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Grid".to_owned()), "Down");
    press(&mut pane, walk(Way::Back, Reach::Line), Duration::ZERO);
    // Any other key is the menu's and does nothing, and draws nothing.
    pane.stale();
    press(&mut pane, typed("x"), Duration::ZERO);
    press(&mut pane, walk(Way::On, Reach::Character), Duration::ZERO);
    assert!(!pane.stale());
    assert_eq!(pane.search.text(), "", "nothing typed");
    // Escape closes it, nothing chosen, the keyboard on the button.
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    assert_eq!(
        (pane.menu, pane.focus, pane.layout),
        (None, Stop::View, Layout::List)
    );
    // Enter opens it; the row the keyboard is on is the accent.
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let keyed = Theme::default()
        .style(Part::MenuItem, States::NONE.with(State::Focused))
        .background;
    let (left, top, _, tall) = pane.menu_row(0);
    assert!(any_of(
        &canvas,
        (left + 2, top + tall.cast_signed() / 2, 2, 1),
        keyed
    ));
    // Tab closes it and goes on from the button.
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!((pane.menu, pane.focus), (None, Stop::Sidebar));
    // Other keys on the button open nothing.
    pane.focus = Stop::View;
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.menu, None);
}

#[test]
fn a_row_is_chosen_as_a_press_is_let_go_on_it_and_a_press_off_the_menu_closes_it_and_does_nothing_else()
 {
    let mut pane = machined(WIDE, View::Resources);
    let places = pane.places().unwrap().clone();
    pane.click_at(middle(places.view), Duration::ZERO);
    assert_eq!(pane.focus, Stop::View);
    pane.paint(WIDE, Scale::ONE);
    // Under the pointer a row is lit, raised; the arrow over it.
    let list = middle(pane.menu_row(0));
    pane.point_at(list, Duration::ZERO);
    assert_eq!(pane.menu.unwrap().lit, Some(0));
    assert_eq!(pane.pointing(), Pointing::Arrow);
    let left = |pressed| Pointer::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    // Pressed on it and let go off it, on another row or off the menu,
    // nothing; the menu stays.
    pane.pointer(left(true), Duration::ZERO);
    pane.point_at(middle(pane.menu_row(1)), Duration::ZERO);
    pane.pointer(left(false), Duration::ZERO);
    assert_eq!(pane.layout, Layout::Grid);
    assert!(pane.menu.is_some());
    pane.point_at(list, Duration::ZERO);
    pane.pointer(left(true), Duration::ZERO);
    pane.point_at(middle(places.hold), Duration::ZERO);
    pane.pointer(left(false), Duration::ZERO);
    assert_eq!(pane.layout, Layout::Grid);
    assert!(pane.menu.is_some());
    assert!(pane.watch.held.is_none(), "nor Hold");
    pane.point_at(list, Duration::ZERO);
    // Pressed and let go on it, chosen, and the menu closed.
    pane.click_at(list, Duration::ZERO);
    assert_eq!(pane.layout, Layout::List);
    assert_eq!(pane.menu, None);
    // A press off it, on Hold, closes it and holds nothing.
    pane.click_at(middle(places.view), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    pane.click_at(middle(places.hold), Duration::ZERO);
    assert_eq!(pane.menu, None);
    assert!(pane.watch.held.is_none(), "Hold not pressed");
    // A press on its button closes it.
    pane.click_at(middle(places.view), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    assert!(pane.menu.is_some());
    pane.click_at(middle(places.view), Duration::ZERO);
    assert_eq!(pane.menu, None);
    // So does the keyboard leaving the window, and the other view shown.
    pane.click_at(middle(places.view), Duration::ZERO);
    pane.focus_window(false, Duration::ZERO);
    assert_eq!(pane.menu, None);
    pane.focus_window(true, Duration::ZERO);
    pane.click_at(middle(places.view), Duration::ZERO);
    pane.show(View::Processes);
    assert_eq!(pane.menu, None);
    // A press on its heading chooses nothing and leaves it open.
    pane.show(View::Resources);
    pane.paint(WIDE, Scale::ONE);
    pane.click_at(middle(pane.places().unwrap().view), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    let menu = pane.places().unwrap().menu.unwrap();
    pane.click_at(
        (f64::from(menu.0) + 8.0, f64::from(menu.1) + 6.0),
        Duration::ZERO,
    );
    assert!(pane.menu.is_some());
    assert_eq!(pane.layout, Layout::List);
}

#[test]
fn a_grid_puts_as_many_graphs_to_a_row_as_the_width_holds_each_at_the_themes_least_width() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(0, WIDE);
    assert_eq!(first_row(&pane), 1, "a list, one to a row");
    pane.choose_in_menu(1, WIDE);
    let theme = Theme::default();
    assert!(theme.style(Part::Chart, States::NONE).min_width >= 200);
    for (width, many) in [(900, 2), (1280, 3)] {
        pane.paint((width, 620), Scale::ONE);
        let places = pane.places().unwrap().clone();
        assert_eq!(first_row(&pane), many, "{width}");
        // Side by side, in reading order, each as wide and at its least.
        let row: Vec<(usize, Area)> = places.charts[..many].to_vec();
        for (at, pair) in row.windows(2).enumerate() {
            assert_eq!(pair[0].0 + 1, pair[1].0, "{width}: in order");
            assert_eq!(pair[0].1.1, pair[1].1.1, "{width}: {at}");
            assert!(pair[0].1.0 < pair[1].1.0, "{width}: {at}");
        }
        let tiles = &places.tiles[..many];
        assert!(tiles.iter().all(|tile| tile.2 == tiles[0].2), "{width}");
        assert!(tiles[0].2 >= least(&theme), "{width}: {tiles:?}");
        // From the gutter to the bar, GAP apart.
        let (left, _, wide, _) = places.list;
        assert_eq!(tiles[0].0, left);
        let last = tiles[many - 1];
        let right = last.0 + last.2.cast_signed();
        assert!(right <= left + (wide - GAP).cast_signed(), "{width}");
        let many_i = i32::try_from(many).unwrap();
        assert!(
            right > left + (wide - GAP).cast_signed() - many_i,
            "{width}"
        );
        assert_eq!(tiles[1].0, tiles[0].0 + (tiles[0].2 + GAP).cast_signed());
    }
    // The least width is the theme's.
    let loose = Theme::parse("chart { min-width: 100px }").unwrap();
    let mut many = machined_in(loose, WIDE, View::Resources);
    many.choose_in_menu(1, WIDE);
    many.paint(WIDE, Scale::ONE);
    assert!(first_row(&many) > 2, "{}", first_row(&many));
}

#[test]
fn chosen_a_grid_is_the_list_where_only_one_graph_fits_and_a_grid_again_once_more_do() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(1, WIDE);
    pane.paint((600, 620), Scale::ONE);
    assert_eq!(pane.layout, Layout::Grid, "still chosen");
    assert_eq!(first_row(&pane), 1);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(first_row(&pane), 2);
}

#[test]
fn the_layout_chosen_is_kept_as_the_views_are_shown() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(1, WIDE);
    pane.show(View::Processes);
    pane.paint(WIDE, Scale::ONE);
    pane.show(View::Resources);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.layout, Layout::Grid);
    assert_eq!(first_row(&pane), 2);
    pane.focus = Stop::View;
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().menu[1], row("Grid", true, None));
}

#[test]
fn choosing_the_layout_already_shown_keeps_the_place_scrolled_to() {
    let mut pane = machined(WIDE, View::Resources);
    pane.paint(WIDE, Scale::ONE);
    pane.first = 1;
    pane.choose_in_menu(1, WIDE);
    assert_eq!((pane.layout, pane.first), (Layout::Grid, 1));
}

#[test]
fn in_a_grid_tab_reaches_the_graphs_in_reading_order_and_each_is_kept_in_sight() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(1, WIDE);
    pane.paint(WIDE, Scale::ONE);
    let count = pane.resources.charts.len();
    pane.focus = Stop::Sidebar;
    let mut seen = Vec::new();
    for _ in 0..count {
        press(&mut pane, (Key::Next, TAB), Duration::ZERO);
        seen.push(pane.focus);
        pane.paint(WIDE, Scale::ONE);
        let Stop::Chart(place) = pane.focus else {
            panic!("{:?}", pane.focus);
        };
        let places = pane.places().unwrap();
        let (_, area) = places.charts.iter().find(|(at, _)| *at == place).unwrap();
        let foot = places.list.1 + places.list.3.cast_signed();
        assert!(area.1 >= places.list.1, "{place}");
        assert!(area.1 + area.3.cast_signed() <= foot, "{place}: whole");
    }
    let read: Vec<Stop> = (0..count).map(Stop::Chart).collect();
    assert_eq!(seen, read);
    // And back to the first, from the top.
    pane.focus = Stop::Sidebar;
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.first, 0);
}

#[test]
fn in_a_grid_the_wheel_scrolls_a_row_of_graphs_at_a_time() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(1, WIDE);
    pane.paint(WIDE, Scale::ONE);
    let list = pane.places().unwrap().list;
    pane.point_at(middle(list), Duration::ZERO);
    pane.pointer(
        Pointer::Scrolled {
            across: 0.0,
            down: 40.0,
        },
        Duration::ZERO,
    );
    assert_eq!(pane.first, 1);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.places().unwrap().charts[0].0, 2, "the second row");
}

#[test]
fn in_a_grid_each_graph_shown_as_a_table_is_its_tiles_width_and_its_keys_scroll_it() {
    let mut pane = machined(WIDE, View::Resources);
    pane.choose_in_menu(1, WIDE);
    pane.shown = Shown::Tables;
    pane.focus = Stop::Chart(1);
    pane.paint(WIDE, Scale::ONE);
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.chart_tables[1].chosen, 1);
    let places = pane.places().unwrap();
    let ((_, one), (_, other)) = (places.charts[0], places.charts[1]);
    assert_eq!(one.1, other.1, "side by side");
    let pad = Theme::default()
        .style(Part::TasksTile, States::NONE)
        .inset()
        .across();
    assert_eq!(one.2 + pad, places.tiles[0].2);
}

#[test]
fn a_graphs_figure_takes_the_room_its_name_leaves_and_is_drawn_whole_where_it_fits() {
    // The swap's figure made a little longer than half its graph's head,
    // as it is 900 wide in the fonts it was first drawn in, whatever the
    // monospaced font installed: its size in points found from what it
    // measures at the built-in 14.
    let built_in = Theme::default();
    let pad = built_in.style(Part::TasksTile, States::NONE).inset();
    let figured = built_in.font(Part::TasksFigure, States::NONE);
    let at_14 = Text::new().measure("1.0 GiB of 2.0 GiB", figured);
    let inner = swap_tile(&machined(WIDE, View::Resources)).2 - pad.across();
    let points = 14 * inner * 11 / (at_14 * 20) + 1;
    let larger = format!("tasks > tile > figure {{ font-size: {points}pt }}");
    let theme = Theme::parse(&larger).unwrap();
    let figure = theme.style(Part::TasksFigure, States::NONE).color;
    let font = theme.font(Part::TasksFigure, States::NONE);
    let needs = Text::new().measure("1.0 GiB of 2.0 GiB", font);
    let mut pane = machined_in(theme.clone(), WIDE, View::Resources);
    pane.choose_in_menu(1, WIDE);
    let canvas = pane.paint(WIDE, Scale::ONE);
    assert_eq!(first_row(&pane), 2, "two side by side");
    let (left, top, wide, _) = swap_tile(&pane);
    let swap = pane
        .resources
        .charts
        .iter()
        .find(|chart| chart.kind == Kind::Swap);
    assert_eq!(swap.unwrap().newest, "1.0 GiB of 2.0 GiB");
    let inner = wide - pad.across();
    assert!(
        needs > inner / 2,
        "longer than half its head: {needs} of {inner}"
    );
    // Its last letter whole at its right, not cut short by an ellipsis,
    // which has no ink in the top half of the line.
    let right = left + (wide - pad.right).cast_signed();
    let line = font.line();
    let last = (right - 10, top + pad.top.cast_signed() + 2, 10, line / 2);
    assert!(any_of(&canvas, last, figure), "drawn whole");
}

/// Where the swap's graph is, in `pane` as it was last painted.
fn swap_tile(pane: &Pane) -> (i32, i32, u32, u32) {
    let places = pane.places().unwrap();
    let charts = &pane.resources.charts;
    let swap = charts.iter().position(|chart| chart.kind == Kind::Swap);
    let at = places
        .charts
        .iter()
        .position(|(place, _)| Some(*place) == swap);
    places.tiles[at.unwrap()]
}

#[test]
fn the_graphs_are_a_grid_where_the_window_opens() {
    let pane = machined(WIDE, View::Resources);
    assert_eq!(pane.layout, Layout::Grid);
    assert_eq!(first_row(&pane), 2, "two side by side, 900 wide");
}

/// Why Grid takes nothing where two graphs cannot stand side by side.
const NARROW: &str = "needs a wider window";

/// A row of the View menu as a screen reader is told it, and why it takes
/// nothing, where it does.
fn row(label: &str, on: bool, disabled: Option<&str>) -> MenuRow {
    MenuRow {
        label: label.to_owned(),
        on,
        disabled: disabled.map(str::to_owned),
    }
}

#[test]
fn a_pace_chosen_in_the_view_menu_is_ticked_and_kept_as_the_views_are_shown() {
    let mut pane = machined(WIDE, View::Resources);
    assert_eq!(pane.pace(), Pace::One, "every second at first");
    // Pressed on its row, every five seconds, and the menu closed.
    pane.click_at(middle(pane.places().unwrap().view), Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    // Apart from Show as tables, as it is from the layouts; each after
    // the other.
    let foot = |(_, top, _, tall): Area| top + tall.cast_signed();
    assert!(pane.menu_row(3).1 > foot(pane.menu_row(2)), "apart");
    assert_eq!(pane.menu_row(4).1, foot(pane.menu_row(3)));
    pane.click_at(middle(pane.menu_row(5)), Duration::ZERO);
    assert_eq!((pane.pace(), pane.menu), (Pace::Five, None));
    assert_eq!(pane.pace().every(), Duration::from_secs(5));
    pane.show(View::Processes);
    pane.show(View::Resources);
    // Opened again, it is ticked, and the others not; and from the
    // keyboard, Enter on Every second reads every second.
    pane.focus = Stop::View;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    let ticked: Vec<_> = pane.told().menu.iter().map(|row| row.on).collect();
    assert_eq!(ticked, [false, true, false, false, false, true]);
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Every second".to_owned()));
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.pace().every(), Duration::from_secs(1));
    assert_eq!(pane.layout, Layout::Grid, "nothing else chosen");
}

#[test]
fn in_the_view_of_the_processes_the_view_menu_holds_the_paces_alone_and_chooses_for_both() {
    let mut resources = machined(WIDE, View::Resources);
    let mut pane = machined(WIDE, View::Processes);
    // Drawn as it is in the other view.
    let button = pane.places().unwrap().view;
    let (left, top, wide, tall) = button;
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    let (canvas, seen) = (
        pane.paint(WIDE, Scale::ONE),
        resources.paint(WIDE, Scale::ONE),
    );
    let area = || (top..top + tall).flat_map(|y| (left..left + wide).map(move |x| (x, y)));
    assert!(
        area().all(|(x, y)| canvas.at(x, y) == seen.at(x, y)),
        "alike"
    );
    let ground = canvas.at(left, top);
    let inked = area().filter(|&(x, y)| canvas.at(x, y) != ground).count();
    assert!(inked > 20, "drawn: {inked}");
    resources.click_at(middle(resources.places().unwrap().view), Duration::ZERO);
    let seen = resources.paint(WIDE, Scale::ONE);
    // Tab reaches it after Hold, as in the other view.
    let stops = pane.stops();
    let hold = stops.iter().position(|stop| *stop == Stop::Hold).unwrap();
    assert_eq!(stops[hold + 1], Stop::View);
    // Pressed, it holds the paces alone, the one chosen ticked, under its
    // heading as List is in the other: nothing above them to be apart from.
    pane.click_at(middle(pane.places().unwrap().view), Duration::ZERO);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let rows = [
        row("Every second", true, None),
        row("Every 2 seconds", false, None),
        row("Every 5 seconds", false, None),
    ];
    assert_eq!(pane.told().menu, rows);
    let menu = pane.places().unwrap().menu.unwrap();
    let there = resources.places().unwrap().menu.unwrap();
    let below = |row: Area, menu: Area| row.1 - menu.1;
    assert_eq!(
        below(pane.menu_row(0), menu),
        below(resources.menu_row(0), there)
    );
    // Each pace's sign is the one it has in the other view.
    let item = Theme::default().style(Part::MenuItem, States::NONE).inset();
    let (here, from) = (pane.menu_row(0), resources.menu_row(3));
    let corner = |(left, top, ..): Area| (left.unsigned_abs() + item.left, top.unsigned_abs());
    let ((x, y), (u, v)) = (corner(here), corner(from));
    let mut sign = (0..here.3).flat_map(|down| (0..16).map(move |across| (across, down)));
    let same =
        sign.all(|(across, down)| canvas.at(x + across, y + down) == seen.at(u + across, v + down));
    assert!(same, "the pace's sign");
    // Chosen there, it is the pace of both views.
    pane.click_at(middle(pane.menu_row(1)), Duration::ZERO);
    assert_eq!((pane.pace(), pane.menu), (Pace::Two, None));
    // From the keyboard, it opens on the pace chosen.
    pane.focus = Stop::View;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Every 2 seconds".to_owned()));
    // Its keys walk the paces alone.
    press(&mut pane, walk(Way::On, Reach::Line), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Every 5 seconds".to_owned()));
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!((pane.pace(), pane.menu), (Pace::Five, None));
    pane.show(View::Resources);
    pane.focus = Stop::View;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    let ticked: Vec<_> = pane.told().menu.iter().map(|row| row.on).collect();
    assert_eq!(ticked, [false, true, false, false, false, true]);
}

#[test]
fn where_two_graphs_cannot_stand_side_by_side_the_menu_ticks_list_and_its_grid_takes_nothing() {
    let narrow = (600, 620);
    let mut pane = machined(narrow, View::Resources);
    assert_eq!((pane.layout, first_row(&pane)), (Layout::Grid, 1));
    // Opened from the keyboard, on what is shown, which is ticked; Grid
    // takes nothing, and is told so, and why.
    pane.focus = Stop::View;
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("List".to_owned()));
    let rows = vec![
        row("List", true, None),
        row("Grid", false, Some(NARROW)),
        row("Show as tables", false, None),
        row("Every second", true, None),
        row("Every 2 seconds", false, None),
        row("Every 5 seconds", false, None),
    ];
    assert_eq!(pane.told().menu, rows);
    // The arrows pass over it.
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Show as tables".to_owned()));
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("List".to_owned()));
    // Drawn dim, saying why after its words, dim too; no tick at its end,
    // where List's is, in the accent.
    let canvas = pane.paint(narrow, Scale::ONE);
    let theme = Theme::default();
    let disabled = States::NONE.with(State::Disabled);
    let dim = theme.style(Part::MenuItem, disabled).color;
    let grid = pane.menu_row(1);
    assert!(any_of(&canvas, grid, dim), "its words dim");
    let font = theme.font(Part::MenuItem, disabled);
    let item = theme.style(Part::MenuItem, States::NONE).inset();
    let words = grid.0 + (item.left + 16 + item.left).cast_signed();
    let after = words + (Text::new().measure("Grid", font) + item.left).cast_signed();
    let why = (after, grid.1, Text::new().measure(NARROW, font), grid.3);
    assert!(any_of(&canvas, why, dim), "why, after its words, dim");
    let accent = theme
        .style(Part::MenuSign, States::NONE.with(State::Active))
        .color;
    let end = |(left, top, wide, tall): Area| {
        let end = left + (wide - item.right - 16).cast_signed();
        (end, top, 16, tall)
    };
    assert!(
        any_of(&canvas, end(pane.menu_row(0)), accent),
        "List ticked"
    );
    assert!(!any_of(&canvas, end(grid), accent), "Grid not");
    // The pointer over it lights nothing, and a press on it chooses
    // nothing and leaves the menu open.
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    let view = middle(pane.places().unwrap().view);
    pane.click_at(view, Duration::ZERO);
    pane.paint(narrow, Scale::ONE);
    let grid = middle(pane.menu_row(1));
    pane.point_at(grid, Duration::ZERO);
    assert_eq!(pane.menu.unwrap().lit, None);
    pane.click_at(grid, Duration::ZERO);
    assert!(pane.menu.is_some(), "still open");
    assert_eq!(pane.told().menu, rows);
    // Wide enough for two again, the grid is back, ticked, and takes a
    // press; the choice was kept all along.
    pane.click_at(view, Duration::ZERO);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(first_row(&pane), 2);
    pane.focus = Stop::View;
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.told().on, On::Menu("Grid".to_owned()));
    assert_eq!(pane.told().menu[1], row("Grid", true, None));
    assert_eq!(pane.told().menu[0], row("List", false, None));
}

#[test]
fn list_chosen_where_the_grid_takes_nothing_is_kept_once_it_would() {
    let narrow = (600, 620);
    let mut pane = machined(narrow, View::Resources);
    pane.choose_in_menu(0, narrow);
    assert_eq!(pane.layout, Layout::List);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(first_row(&pane), 1, "still the list");
}
