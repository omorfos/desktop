use super::*;
use crate::process::{Id, Process, Reading};
use crate::read::Units;
use crate::system::System;
use crate::testing::{Sleeping, signal, stubborn};
use crate::watch::Said;
use omorfos_config::Color;
use omorfos_i18n::TASKS;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::sync::Arc;

const UNITS: Units = Units {
    ticks_per_second: 100,
    page_size: 4096,
};

const SECOND: Duration = Duration::from_secs(1);
const SIZE: (u32, u32) = (560, 400);

/// Keys, as the compositor numbers them.
const ENTER: u32 = 28;
const TAB: u32 = 15;
const ESCAPE: u32 = 1;
const DELETE: u32 = 111;
const LETTER: u32 = 30;

const fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

/// A process numbered `number`, called `name`, that has run `ticks`.
fn process(number: i32, name: &str, ticks: u64) -> Process {
    Process {
        id: Id::new(number, 1000).unwrap(),
        parent: 1,
        name: name.to_owned(),
        command: format!("/usr/bin/{name}"),
        user: Arc::from("u"),
        ticks,
        threads: 1,
        resident: 1,
        kernel: false,
    }
}

/// A reading of `processes`.
fn look(processes: &[Process]) -> Look {
    let processes = processes.to_vec();
    (Ok(Reading { processes }), System::default())
}

/// What a window in the tests stands on, as its window says: its
/// titlebar's glass with the keyboard, solid, as where nothing behind it is
/// blurred, so that what is drawn on it is seen as it is.
const SOLID: Ground = Ground {
    focused: true,
    blurred: false,
};

/// The colour of [`SOLID`] in the theme omorfos has.
fn ground() -> Color {
    SOLID.color(&Theme::default())
}

/// A window over nothing read yet, under the real root, where a process
/// is checked before it is ended, in English and the theme omorfos has,
/// on [`SOLID`] ground.
fn pane() -> Pane {
    let watch = Watch::new(UNITS, PathBuf::from("/"));
    let mut pane = Pane::new(watch, Theme::default(), Words::in_languages(&TASKS, &[]));
    pane.stand_on(SOLID);
    pane
}

/// A window over nothing, never painted.
fn unpainted() -> Pane {
    pane()
}

/// A window that has read `processes` twice, the second time with each
/// having run `ticks` more, the first of them busiest, and painted, with
/// the keyboard.
fn reading(processes: &[(i32, &str, u64)]) -> Pane {
    let mut pane = pane();
    let at = |ticks: &dyn Fn(u64) -> u64| {
        let each = processes.iter();
        let each = each.map(|&(number, name, more)| process(number, name, ticks(more)));
        each.collect::<Vec<Process>>()
    };
    pane.take(look(&at(&|_| 0)), SECOND);
    pane.take(look(&at(&|more| more)), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane
}

/// The names of the rows, in order.
fn names(pane: &Pane) -> Vec<String> {
    let rows = pane.watch.tasks.rows();
    rows.map(|row| row.process.name.clone()).collect()
}

/// The middle of `area`.
fn middle((left, top, width, height): Area) -> (f64, f64) {
    (
        f64::from(left) + f64::from(width) / 2.0,
        f64::from(top) + f64::from(height) / 2.0,
    )
}

/// The middle of the `row`th row of the table, as last painted.
fn row(pane: &Pane, row: u32) -> (f64, f64) {
    let places = pane.places().unwrap();
    let (top, tall) = places.rows;
    (
        f64::from(places.table.0) + 44.0,
        f64::from(top) + f64::from(tall) * (f64::from(row) + 0.5),
    )
}

impl Pane {
    /// Paints it `size` large at `scale` as the window draws it, in part
    /// where it may be, and gives a copy of what it painted.
    pub(crate) fn paint(&mut self, size: (u32, u32), scale: Scale) -> Canvas {
        self.draw(size, scale).0.clone()
    }

    /// The pointer moved to `(x, y)` at `now`.
    fn point_at(&mut self, (x, y): (f64, f64), now: Duration) {
        self.pointer(Pointer::Moved(x, y), now);
    }

    /// A click of the left button at `at`, at `now`.
    fn click_at(&mut self, at: (f64, f64), now: Duration) {
        self.point_at(at, now);
        for pressed in [true, false] {
            let button = LEFT_BUTTON;
            self.pointer(Pointer::Button { button, pressed }, now);
        }
    }
}

impl Pane {
    /// The View menu's row at `place`, in the window, as last painted.
    fn menu_row(&self, place: usize) -> Area {
        let ((x, y, ..), laid) = self.menu_laid.as_ref().unwrap();
        let (left, top, wide, tall) = laid.rows[place];
        (left + x, top + y, wide, tall)
    }

    /// Chooses the View menu's row at `place` with the pointer, in a window
    /// `size` large: its button pressed, the menu painted, and the row
    /// pressed.
    fn choose_in_menu(&mut self, place: usize, size: (u32, u32)) {
        let button = middle(self.places().unwrap().view);
        self.click_at(button, Duration::ZERO);
        self.paint(size, Scale::ONE);
        self.click_at(middle(self.menu_row(place)), Duration::ZERO);
        self.paint(size, Scale::ONE);
    }
}

/// `key`, numbered `code`, pressed and let go at `now`.
fn press(pane: &mut Pane, (key, code): (Key, u32), now: Duration) {
    pane.key(&key, code, now);
    pane.released(code, now);
}

fn typed(text: &str) -> (Key, u32) {
    (Key::Typed(text.to_owned()), LETTER)
}

/// The question's buttons, as last painted.
fn buttons(pane: &Pane) -> [Area; 2] {
    pane.places().unwrap().question.unwrap().1
}

/// The window painted `size` large once the sidebar has got where it was
/// going, as it folds or opens: a second after the time last told.
fn arrived(pane: &mut Pane, size: (u32, u32)) -> Canvas {
    pane.paint(size, Scale::ONE);
    let later = pane.now + SECOND;
    pane.moving(later);
    pane.paint(size, Scale::ONE)
}

fn argb(color: Color) -> u32 {
    u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
}

/// Whether any pixel of `canvas` in `area` is `color`.
fn any_of(canvas: &Canvas, (left, top, width, height): Area, color: Color) -> bool {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height).any(|y| (left..left + width).any(|x| canvas.at(x, y) == argb(color)))
}

#[test]
fn while_the_pointer_is_over_the_list_a_reading_changes_the_figures_and_not_the_places() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    assert_eq!(names(&pane), ["busy", "idle"]);
    pane.point_at(row(&pane, 1), Duration::ZERO);
    assert!(pane.watch.tasks.order_held());

    // The idle one is now the busier; under the pointer, nothing moves.
    let later = [process(10, "busy", 110), process(11, "idle", 300)];
    pane.take(look(&later), SECOND);
    assert_eq!(names(&pane), ["busy", "idle"]);

    // Off the list, as onto the search, they are sorted again.
    let search = middle(pane.places().unwrap().search);
    pane.point_at(search, Duration::ZERO);
    assert!(!pane.watch.tasks.order_held());
    assert_eq!(names(&pane), ["idle", "busy"]);

    // And off the window.
    pane.point_at(row(&pane, 0), Duration::ZERO);
    assert!(pane.watch.tasks.order_held());
    pane.pointer(Pointer::Left, Duration::ZERO);
    assert!(!pane.watch.tasks.order_held());
}

#[test]
fn on_a_heading_just_pressed_to_sort_by_it_the_rows_go_on_being_sorted_as_readings_come() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    let (left, top, ..) = pane.places().unwrap().table;
    // Pressed on the name's heading, twice, from A and then from Z: what
    // it is sorted by is the press's, and the pointer stays.
    let heading = (f64::from(left) + 20.0, f64::from(top) + 4.0);
    pane.click_at(heading, Duration::ZERO);
    pane.click_at(heading, Duration::ZERO);
    assert_eq!(names(&pane), ["idle", "busy"]);
    assert!(
        !pane.watch.tasks.order_held(),
        "aimed at no row, nothing to hold still"
    );

    // As a search is typed with the pointer left there, what it finds
    // goes on being sorted: renamed, the rows change places.
    press(&mut pane, typed("bin"), Duration::ZERO);
    assert_eq!(pane.search.text(), "bin");
    let later = [process(10, "zany", 110), process(11, "idle", 300)];
    pane.take(look(&later), SECOND);
    assert_eq!(names(&pane), ["zany", "idle"]);
}

#[test]
fn on_a_heading_the_busiest_rises_as_readings_come() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    let (left, top, ..) = pane.places().unwrap().table;
    pane.point_at(
        (f64::from(left) + 20.0, f64::from(top) + 4.0),
        Duration::ZERO,
    );
    let later = [process(10, "busy", 110), process(11, "idle", 300)];
    pane.take(look(&later), SECOND);
    assert_eq!(names(&pane), ["idle", "busy"]);
}

#[test]
fn a_key_that_changes_nothing_of_the_search_leaves_rows_held_under_the_pointer_where_they_are() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    pane.point_at(row(&pane, 1), Duration::ZERO);
    pane.take(
        look(&[process(10, "busy", 110), process(11, "idle", 300)]),
        SECOND,
    );
    assert_eq!(names(&pane), ["busy", "idle"], "held");
    pane.focus = Stop::List;
    press(&mut pane, (Key::Back(Reach::Character), 14), Duration::ZERO);
    assert_eq!(names(&pane), ["busy", "idle"], "nothing typed to take back");
    // Where it does change, both found again, in "/usr/bin/", they are
    // sorted again, as a search sorts.
    press(&mut pane, typed("i"), Duration::ZERO);
    assert_eq!(names(&pane), ["idle", "busy"]);
}

#[test]
fn a_press_on_a_row_chooses_its_process_which_stays_chosen_as_the_rows_move() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    assert!(pane.watch.tasks.chosen().is_none());
    pane.click_at(row(&pane, 1), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
    let chosen = |pane: &Pane| {
        pane.watch
            .tasks
            .chosen()
            .map(|row| row.process.name.clone())
    };
    assert_eq!(chosen(&pane).as_deref(), Some("idle"));
    pane.pointer(Pointer::Left, Duration::ZERO);
    pane.take(
        look(&[process(10, "busy", 110), process(11, "idle", 300)]),
        SECOND,
    );
    assert_eq!(names(&pane), ["idle", "busy"]);
    assert_eq!(chosen(&pane).as_deref(), Some("idle"));
}

#[test]
fn a_press_chooses_the_process_painted_where_it_lands_though_a_reading_moved_the_rows_since() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    assert_eq!(names(&pane), ["busy", "idle"], "as painted");
    // A reading, not yet painted, puts the idle one first.
    pane.take(
        look(&[process(10, "busy", 110), process(11, "idle", 300)]),
        SECOND,
    );
    assert_eq!(names(&pane), ["idle", "busy"]);
    pane.click_at(row(&pane, 1), Duration::ZERO);
    let chosen = pane
        .watch
        .tasks
        .chosen()
        .map(|row| row.process.name.clone());
    assert_eq!(chosen.as_deref(), Some("idle"), "what was painted there");
    // A press on a row whose process has gone since, its row with it,
    // chooses nothing in its place.
    let mut gone = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    gone.take(look(&[process(11, "idle", 20)]), SECOND);
    assert_eq!(names(&gone), ["idle"]);
    gone.click_at(row(&gone, 0), Duration::ZERO);
    assert_eq!(gone.watch.tasks.chosen_place(), None, "busy has gone");
    // Nor does a press where no row was painted, though a key has made
    // the rows again since, with one there now.
    let mut grown = reading(&[(10, "busy", 100)]);
    grown.take(
        look(&[process(10, "busy", 110), process(11, "new", 0)]),
        SECOND,
    );
    grown.focus = Stop::List;
    press(&mut grown, (Key::Down, 108), Duration::ZERO);
    assert_eq!(grown.watch.tasks.chosen_place(), Some(0));
    grown.click_at(row(&grown, 1), Duration::ZERO);
    assert_eq!(
        grown.watch.tasks.chosen_place(),
        Some(0),
        "nothing painted there"
    );
}

#[test]
fn a_press_on_a_heading_sorts_by_its_column_and_again_the_other_way() {
    let mut pane = reading(&[(10, "b", 100), (11, "c", 10), (12, "a", 50)]);
    let places = pane.places().unwrap().clone();
    let (left, top, ..) = places.table;
    let heading = (f64::from(left) + 20.0, f64::from(top) + 4.0);
    pane.click_at(heading, Duration::ZERO);
    assert_eq!(names(&pane), ["a", "b", "c"], "by name, from A");
    pane.click_at(heading, Duration::ZERO);
    assert_eq!(names(&pane), ["c", "b", "a"]);
}

#[test]
fn tab_goes_round_the_fold_button_the_search_hold_view_the_sidebar_the_list_and_end_task_where_it_can_end_anything()
 {
    let mut pane = reading(&[(10, "busy", 100)]);
    assert_eq!(pane.focus, Stop::List, "where it starts");
    // From the list, with nothing chosen to end, round to the button.
    let next = (Key::Next, TAB);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Fold);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Search);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Hold);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::View);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Sidebar);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
    // Come to the list with nothing chosen, its first row is.
    assert_eq!(pane.watch.tasks.chosen_place(), Some(0));
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::End);
    press(&mut pane, next.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Fold);
    press(&mut pane, next, Duration::ZERO);
    assert_eq!(pane.focus, Stop::Search);
    let back = (Key::Previous, TAB);
    press(&mut pane, back.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Fold);
    press(&mut pane, back.clone(), Duration::ZERO);
    assert_eq!(pane.focus, Stop::End);

    // With nothing to end, Tab passes End task by.
    let mut empty = reading(&[]);
    empty.focus = Stop::List;
    press(&mut empty, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(empty.focus, Stop::Fold);
    press(&mut empty, back, Duration::ZERO);
    assert_eq!(empty.focus, Stop::List);
}

#[test]
fn what_is_typed_on_the_list_searches_with_the_keyboard_kept_there() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    pane.focus = Stop::List;
    press(&mut pane, typed("i"), Duration::ZERO);
    press(&mut pane, typed("d"), Duration::ZERO);
    assert_eq!(pane.search.text(), "id");
    assert_eq!(names(&pane), ["idle"]);
    assert_eq!(pane.focus, Stop::List);
    press(&mut pane, (Key::Back(Reach::Character), 14), Duration::ZERO);
    assert_eq!(pane.search.text(), "i");
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    assert_eq!(pane.search.text(), "");
    assert_eq!(names(&pane), ["busy", "idle"]);
}

#[test]
fn the_search_is_edited_as_a_field_is_and_enter_or_down_go_on_to_the_list() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    // The keyboard in the search, as a press on it or Tab gives it.
    pane.focus = Stop::Search;
    for (key, said) in [
        (Key::Typed("idqx".to_owned()), "idqx"),
        (Key::Back(Reach::Character), "idq"),
        (
            Key::Move {
                way: Way::Back,
                reach: Reach::Character,
                choosing: false,
            },
            "idq",
        ),
        (Key::Delete(Reach::Character), "id"),
        (Key::Typed("l".to_owned()), "idl"),
        (Key::Undo, "id"),
        (Key::Redo, "idl"),
        (Key::All, "idl"),
        (Key::Typed("idle".to_owned()), "idle"),
        (Key::Up, "idle"),
    ] {
        press(&mut pane, (key.clone(), LETTER), Duration::ZERO);
        assert_eq!(pane.search.text(), said, "{key:?}");
    }
    assert_eq!(names(&pane), ["idle"]);
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
    assert_eq!(pane.watch.tasks.chosen_place(), Some(0));
    pane.focus = Stop::Search;
    press(&mut pane, (Key::Escape, ESCAPE), Duration::ZERO);
    assert_eq!(pane.search.text(), "");
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
}

#[test]
fn on_the_list_the_arrows_pages_and_ends_choose_and_enter_on_a_heading_sorts() {
    let processes: Vec<(i32, String, u64)> = (0..40)
        .map(|at| {
            (
                100 + at,
                format!("p{at:02}"),
                u64::try_from(400 - at).unwrap(),
            )
        })
        .collect();
    let processes: Vec<(i32, &str, u64)> = processes
        .iter()
        .map(|(number, name, ticks)| (*number, name.as_str(), *ticks))
        .collect();
    let mut pane = reading(&processes);
    pane.focus = Stop::List;
    let place = |pane: &Pane| pane.watch.tasks.chosen_place();
    // A page is the rows in sight under the headings.
    let places = pane.places().unwrap();
    let (top, tall) = places.rows;
    let (_, table_top, _, table_height) = places.table;
    let in_sight = (table_height - (top - table_top).unsigned_abs()) / tall;
    let in_sight = Some(usize::try_from(in_sight).unwrap());
    let line = |way| Key::Move {
        way,
        reach: Reach::Line,
        choosing: false,
    };
    for (key, code, chosen) in [
        (Key::Down, 108, Some(0)),
        (Key::Down, 108, Some(1)),
        (Key::Up, 103, Some(0)),
        (line(Way::On), 107, Some(39)),
        (line(Way::Back), 102, Some(0)),
        (Key::Nothing, PAGE_DOWN, in_sight),
        (Key::Nothing, PAGE_UP, Some(0)),
        // Nothing else that types nothing does anything.
        (Key::Nothing, 59, Some(0)),
    ] {
        press(&mut pane, (key.clone(), code), Duration::ZERO);
        assert_eq!(place(&pane), chosen, "{key:?} {code}");
    }
    // Up from the first row reaches the headings, the one sorted by, and
    // Enter sorts by it the other way, the least first.
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.viewing.keyboard, table::Keyboard::Heading(2));
    let right = Key::Move {
        way: Way::On,
        reach: Reach::Character,
        choosing: false,
    };
    press(&mut pane, (right, 106), Duration::ZERO);
    let left = Key::Move {
        way: Way::Back,
        reach: Reach::Character,
        choosing: false,
    };
    press(&mut pane, (left, 105), Duration::ZERO);
    assert_eq!(pane.viewing.keyboard, table::Keyboard::Heading(2));
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(names(&pane).first().map(String::as_str), Some("p39"));
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    assert_eq!(pane.viewing.keyboard, table::Keyboard::Rows);
}

#[test]
fn the_wheel_over_the_list_scrolls_it_and_elsewhere_nothing() {
    let processes: Vec<(i32, String, u64)> = (0..40)
        .map(|at| (100 + at, format!("p{at:02}"), 1))
        .collect();
    let processes: Vec<(i32, &str, u64)> = processes
        .iter()
        .map(|(number, name, ticks)| (*number, name.as_str(), *ticks))
        .collect();
    let mut pane = reading(&processes);
    let search = middle(pane.places().unwrap().search);
    pane.point_at(search, Duration::ZERO);
    let down = Pointer::Scrolled {
        across: 0.0,
        down: 320.0,
    };
    pane.pointer(down, Duration::ZERO);
    assert_eq!(pane.viewing.first, 0);
    pane.point_at(row(&pane, 0), Duration::ZERO);
    pane.pointer(down, Duration::ZERO);
    assert_eq!(pane.viewing.first, 10, "ten rows of 32");

    // Before it is painted, nothing is anywhere.
    let mut unpainted = unpainted();
    unpainted.pointer(Pointer::Entered(50.0, 200.0), Duration::ZERO);
    unpainted.pointer(down, Duration::ZERO);
    assert_eq!(unpainted.viewing.first, 0);
    assert!(!unpainted.watch.tasks.order_held());
    // Nor does a key on the table, whose rows have no places yet.
    unpainted.take(look(&[process(10, "busy", 0)]), SECOND);
    unpainted.focus = Stop::List;
    press(&mut unpainted, (Key::Down, 108), Duration::ZERO);
    assert_eq!(unpainted.watch.tasks.chosen_place(), None);
}

#[test]
fn space_on_the_list_and_hold_hold_everything_still_and_let_it_go_on() {
    let mut pane = reading(&[(10, "busy", 100)]);
    pane.focus = Stop::List;
    press(&mut pane, typed(" "), Duration::ZERO);
    assert!(pane.watch.held.is_some());
    pane.focus = Stop::Hold;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert!(pane.watch.held.is_none());
    press(&mut pane, typed(" "), Duration::ZERO);
    assert!(pane.watch.held.is_some());
    // Any other key on it does nothing.
    press(&mut pane, typed("x"), Duration::ZERO);
    assert!(pane.watch.held.is_some());
    // A click on it, let go on it.
    let hold = middle(pane.places().unwrap().hold);
    pane.click_at(hold, Duration::ZERO);
    assert!(pane.watch.held.is_none());
}

#[test]
fn a_button_acts_only_where_the_press_on_it_is_let_go_on_it_and_by_the_left_button() {
    let mut pane = reading(&[(10, "busy", 100)]);
    let places = pane.places().unwrap().clone();
    pane.point_at(middle(places.hold), Duration::ZERO);
    let left = |pressed| Pointer::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    pane.pointer(left(true), Duration::ZERO);
    pane.point_at(middle(places.said), Duration::ZERO);
    pane.pointer(left(false), Duration::ZERO);
    assert!(pane.watch.held.is_none());
    // Nor by another button.
    pane.point_at(middle(places.hold), Duration::ZERO);
    for pressed in [true, false] {
        pane.pointer(
            Pointer::Button {
                button: 0x111,
                pressed,
            },
            Duration::ZERO,
        );
    }
    assert!(pane.watch.held.is_none());
    // A press on the search gives it the keyboard.
    pane.focus = Stop::List;
    pane.click_at(middle(places.search), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Search);
}

#[test]
fn end_task_asks_from_the_keyboard_and_ends_the_process_once_answered_after_the_guard() {
    let sleeping = Sleeping::start();
    let mut sleeping = sleeping;
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    // A frame shown with nothing asked starts no question's guard.
    pane.shown(Duration::ZERO);
    assert!(pane.asking.is_none());
    pane.focus = Stop::List;
    press(&mut pane, (Key::Down, 108), Duration::ZERO);
    press(
        &mut pane,
        (Key::Delete(Reach::Character), DELETE),
        Duration::ZERO,
    );
    assert!(pane.asking.is_some());
    // Keys typed before it is shown do not answer it.
    press(&mut pane, (Key::Next, TAB), ms(1));
    press(&mut pane, (Key::Enter, ENTER), ms(2));
    assert!(pane.asking.is_some());
    assert!(sleeping.running());
    pane.paint(SIZE, Scale::ONE);
    pane.shown(ms(10));
    assert_eq!(pane.asking.as_ref().unwrap().answering.focus(), KEEP);
    press(&mut pane, (Key::Next, TAB), ms(700));
    // Enter too soon after the keyboard moved to End answers nothing.
    press(&mut pane, (Key::Enter, ENTER), ms(800));
    assert!(pane.asking.is_some());
    press(&mut pane, (Key::Enter, ENTER), ms(1300));
    assert!(pane.asking.is_none());
    assert_eq!(sleeping.ended().signal(), Some(signal::TERM));
    let Some(Said::Asked(named)) = &pane.watch.said else {
        panic!("{:?}", pane.watch.said);
    };
    assert_eq!(named.name, "sleep");
}

#[test]
fn escape_on_the_question_and_enter_on_keep_running_answer_no() {
    let mut sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.paint(SIZE, Scale::ONE);
    for (key, code) in [
        (Key::Escape, ESCAPE),
        (Key::Enter, ENTER),
        (typed(" ").0, LETTER),
    ] {
        pane.watch.tasks.choose(0);
        pane.focus = Stop::End;
        press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
        pane.paint(SIZE, Scale::ONE);
        pane.shown(ms(10));
        // At once: what refuses does not wait.
        press(&mut pane, (key.clone(), code), ms(20));
        assert!(pane.asking.is_none(), "{key:?}");
        assert_eq!(pane.watch.said, None, "{key:?}");
    }
    // A modifier is nothing to it, and another key takes the keyboard
    // back to Keep running.
    pane.focus = Stop::End;
    press(&mut pane, (typed(" ").0, LETTER), Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane.shown(ms(10));
    press(&mut pane, (Key::Nothing, 42), ms(20));
    press(&mut pane, (Key::Next, TAB), ms(700));
    press(&mut pane, typed("x"), ms(800));
    assert_eq!(pane.asking.as_ref().unwrap().answering.focus(), KEEP);
    press(&mut pane, (Key::Nothing, PAGE_DOWN), ms(900));
    assert!(pane.asking.is_some());
    assert!(sleeping.running());
}

#[test]
fn a_double_click_on_end_task_leaves_the_process_running() {
    let mut sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane.click_at(row(&pane, 0), Duration::ZERO);
    let end = middle(pane.places().unwrap().end);
    pane.click_at(end, ms(10));
    pane.click_at(end, ms(15));
    pane.paint(SIZE, Scale::ONE);
    pane.shown(ms(20));
    // The question's own End, pressed too soon, answers nothing either,
    // and has it wait again.
    let [keep, give] = buttons(&pane);
    pane.click_at(middle(give), ms(100));
    pane.click_at(middle(give), ms(550));
    assert!(pane.asking.is_some());
    assert!(sleeping.running());
    // Pressed on End and let go on Keep running, it answers nothing.
    pane.point_at(middle(give), ms(1200));
    let left = |pressed| Pointer::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    pane.pointer(left(true), ms(1200));
    pane.point_at(middle(keep), ms(1200));
    pane.pointer(left(false), ms(1200));
    assert!(pane.asking.is_some());
    assert_eq!(pane.asking.as_ref().unwrap().hovered, Some(KEEP));
    // Gone off the window, it is over none of them.
    pane.pointer(Pointer::Left, ms(1200));
    assert_eq!(pane.asking.as_ref().unwrap().hovered, None);
    // Off the question, a press is nothing to it.
    pane.click_at((2.0, 2.0), ms(1300));
    assert!(pane.asking.is_some());
    pane.click_at(middle(give), ms(1300));
    assert!(pane.asking.is_none());
    assert_eq!(sleeping.ended().signal(), Some(signal::TERM));
}

#[test]
fn a_process_that_outlives_the_reading_after_it_was_asked_to_end_is_offered_force_end() {
    let mut sleeping = stubborn();
    let process = sleeping.process();
    let mut pane = pane();
    pane.take(look(std::slice::from_ref(&process)), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane.click_at(row(&pane, 0), Duration::ZERO);
    let end = middle(pane.places().unwrap().end);
    pane.click_at(end, Duration::ZERO);
    assert_eq!(
        pane.asking.as_ref().unwrap().question.ending(),
        Ending::Term
    );
    pane.paint(SIZE, Scale::ONE);
    pane.shown(Duration::ZERO);
    pane.click_at(middle(buttons(&pane)[1]), SECOND);
    assert!(sleeping.running(), "SIGTERM ignored");
    pane.take(look(&[process]), SECOND);
    assert!(matches!(pane.watch.said, Some(Said::StillRunning(_))));
    // What was said is painted at the foot.
    let canvas = pane.paint(SIZE, Scale::ONE);
    let said = pane.places().unwrap().said;
    let ink = pane.theme.style(Part::Table, States::NONE).color;
    assert!(any_of(&canvas, said, ink), "the end of the process said");

    pane.click_at(end, 2 * SECOND);
    assert_eq!(
        pane.asking.as_ref().unwrap().question.ending(),
        Ending::Kill
    );
    pane.paint(SIZE, Scale::ONE);
    pane.shown(2 * SECOND);
    pane.click_at(middle(buttons(&pane)[1]), 3 * SECOND);
    assert!(matches!(pane.watch.said, Some(Said::Killed(_))));
    assert_eq!(sleeping.ended().signal(), Some(signal::KILL));
}

#[test]
fn the_window_given_back_the_keyboard_has_what_ends_wait_again() {
    let mut sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.watch.tasks.choose(0);
    pane.focus = Stop::End;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane.shown(Duration::ZERO);
    pane.focus_window(false, SECOND);
    pane.focus_window(true, 2 * SECOND);
    let give = middle(buttons(&pane)[1]);
    pane.click_at(give, 2 * SECOND + ms(100));
    assert!(sleeping.running());
    assert!(pane.asking.is_some());
}

#[test]
fn the_user_back_after_being_away_has_what_ends_wait_again() {
    let mut sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.watch.tasks.choose(0);
    pane.focus = Stop::End;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane.shown(Duration::ZERO);
    pane.stale();
    pane.back(10 * SECOND);
    let give = middle(buttons(&pane)[1]);
    pane.click_at(give, 10 * SECOND + ms(100));
    assert!(sleeping.running());
    assert!(pane.asking.is_some());
    pane.click_at(give, 10 * SECOND + ms(600));
    assert!(pane.asking.is_none());
    assert_eq!(sleeping.ended().signal(), Some(signal::TERM));
    // With no question asked, it is nothing.
    pane.stale();
    pane.back(20 * SECOND);
    assert!(!pane.stale());
}

#[test]
fn ctrl_q_or_ctrl_w_closes_the_window_and_with_a_question_up_ends_nothing() {
    let mut searching = reading(&[(10, "busy", 100)]);
    assert!(!searching.key(&typed("q").0, LETTER, Duration::ZERO));
    assert!(
        searching.key(&Key::Close, 17, Duration::ZERO),
        "from the search"
    );

    let mut sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.focus_window(true, Duration::ZERO);
    pane.watch.tasks.choose(0);
    pane.focus = Stop::End;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    pane.paint(SIZE, Scale::ONE);
    pane.shown(Duration::ZERO);
    assert!(pane.key(&Key::Close, 16, 2 * SECOND), "with a question up");
    assert!(pane.asking.is_some(), "left unanswered");
    assert!(sleeping.running());
}

#[test]
fn delete_with_nothing_to_end_asks_nothing_and_says_to_choose_a_process() {
    let mut pane = reading(&[]);
    pane.focus = Stop::List;
    press(
        &mut pane,
        (Key::Delete(Reach::Character), DELETE),
        Duration::ZERO,
    );
    assert!(pane.asking.is_none());
    assert_eq!(pane.watch.said, Some(Said::NothingChosen));
    let keys = Keys {
        nothing_chosen: ("window-nothing-chosen", ""),
        still_running: ("window-still-running", ""),
    };
    let said = pane.watch.said.as_ref().unwrap().words(&pane.words, &keys);
    assert_eq!(said, "Choose a process first");
    // The next key lets it go.
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert_eq!(pane.watch.said, None);
}

#[test]
fn each_column_says_its_figure_and_the_table_what_it_has_where_it_has_no_rows() {
    let mut pane = pane();
    pane.sync();
    assert_eq!(pane.nothing, "Reading the system...");
    let mut big = process(42, "big", 0);
    big.resident = 512;
    pane.take(look(&[big.clone()]), SECOND);
    big.ticks = 150;
    pane.take(look(&[big]), SECOND);
    pane.sync();
    assert_eq!(pane.rows[0].cells, ["big", "u", "150%", "2.0 MiB", "42"]);
    pane.focus = Stop::List;
    press(&mut pane, typed("zz"), Duration::ZERO);
    pane.sync();
    assert_eq!(pane.nothing, "Nothing matches \"zz\"");
}

#[test]
fn the_window_paints_its_parts_where_it_says_they_are() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    let theme = Theme::default();
    let canvas = pane.paint(SIZE, Scale::ONE);
    let places = pane.places().unwrap().clone();
    // The rows, in the table's ink.
    let ink = theme.style(Part::TableRow, States::NONE).color;
    let (top, tall) = places.rows;
    assert!(any_of(&canvas, (0, top, SIZE.0, tall * 2), ink));
    assert!(!any_of(
        &canvas,
        (0, top + 2 * tall.cast_signed(), SIZE.0, tall),
        ink
    ));
    // End task in the ink of danger once something is chosen, which it
    // is not yet.
    let danger = theme.danger();
    assert!(!any_of(&canvas, places.end, danger));
    pane.watch.tasks.choose(0);
    let canvas = pane.paint(SIZE, Scale::ONE);
    assert!(any_of(&canvas, places.end, danger));
    // Hold, under the pointer, a step darker.
    pane.point_at(middle(places.hold), Duration::ZERO);
    let canvas = pane.paint(SIZE, Scale::ONE);
    let raised = theme
        .style(Part::TasksButton, States::NONE.with(State::Hovered))
        .background;
    assert!(any_of(&canvas, places.hold, raised));
    // The search, all of it chosen, marked.
    pane.focus = Stop::Search;
    press(&mut pane, typed("busy"), Duration::ZERO);
    press(&mut pane, (Key::All, LETTER), Duration::ZERO);
    let canvas = pane.paint(SIZE, Scale::ONE);
    let focused = States::NONE.with(State::Focused);
    let mark = theme.style(Part::TasksSelection, focused).ground();
    assert!(any_of(&canvas, places.search, mark));
    assert!(pane.stale());
    assert!(!pane.stale(), "once painted, until something changes");
}

#[test]
fn the_question_is_painted_in_the_middle_of_the_window_over_the_rest() {
    let sleeping = Sleeping::start();
    let mut pane = pane();
    pane.take(look(&[sleeping.process()]), SECOND);
    pane.watch.tasks.choose(0);
    pane.focus = Stop::End;
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    let canvas = pane.paint(SIZE, Scale::ONE);
    let (area, [keep, give]) = pane.places().unwrap().question.unwrap();
    let (left, top, width, height) = area;
    assert_eq!(left + width.cast_signed() / 2, SIZE.0.cast_signed() / 2);
    assert_eq!(top + height.cast_signed() / 2, SIZE.1.cast_signed() / 2);
    // Its ground at its foot, and End on the accent beside Keep running.
    let theme = Theme::default();
    let ground = theme.style(Part::Question, States::NONE).background;
    let foot = (left + 16, top + height.cast_signed() - 6);
    assert_eq!(
        canvas.at(foot.0.unsigned_abs(), foot.1.unsigned_abs()),
        argb(ground)
    );
    let active = States::NONE.with(State::Active);
    let accent = theme.style(Part::QuestionButton, active).background;
    assert!(any_of(&canvas, give, accent));
    assert!(!any_of(&canvas, keep, accent));
    assert!(keep.0 < give.0);
}

#[test]
fn the_pointer_moving_over_what_it_was_over_draws_nothing_anew() {
    let mut pane = reading(&[(10, "busy", 100)]);
    let said = pane.places().unwrap().said;
    let (x, y) = middle(said);
    pane.point_at((x, y), Duration::ZERO);
    pane.stale();
    pane.point_at((x + 4.0, y), Duration::ZERO);
    assert!(!pane.stale(), "still over nothing");
    pane.point_at(row(&pane, 0), Duration::ZERO);
    assert!(pane.stale(), "onto a row");
    pane.point_at(row(&pane, 0), Duration::ZERO);
    assert!(!pane.stale(), "the same row");
    pane.pointer(Pointer::Left, Duration::ZERO);
    assert!(pane.stale(), "off the window, the order let go");
}

#[test]
fn held_a_reading_draws_nothing_anew_nor_does_a_key_that_does_nothing() {
    let mut pane = reading(&[(10, "busy", 100), (11, "idle", 10)]);
    pane.focus = Stop::List;
    press(&mut pane, typed(" "), Duration::ZERO);
    assert!(pane.watch.held.is_some());
    assert!(pane.stale(), "Hold lit");
    pane.take(
        look(&[process(10, "busy", 300), process(11, "idle", 900)]),
        SECOND,
    );
    assert!(!pane.stale(), "a reading while held shows nothing new");
    // A modifier, and keys the list or Hold has no use for, change nothing.
    press(&mut pane, (Key::Nothing, 42), Duration::ZERO);
    assert!(!pane.stale(), "a modifier");
    press(&mut pane, (Key::Copy, 46), Duration::ZERO);
    assert!(!pane.stale(), "nothing to copy on the list");
    pane.focus = Stop::Hold;
    pane.stale();
    press(&mut pane, typed("x"), Duration::ZERO);
    assert!(!pane.stale(), "a letter on Hold");
    // What does something is drawn: Hold let go shows the newest reading.
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert!(pane.stale());
    assert_eq!(names(&pane), ["idle", "busy"]);
    // And Tab, which moves the keyboard.
    pane.focus = Stop::Search;
    pane.stale();
    press(&mut pane, (Key::Next, TAB), Duration::ZERO);
    assert_eq!(pane.focus, Stop::Hold);
    assert!(pane.stale());
    // Enter from the search, a row chosen already, takes it to the list.
    pane.watch.tasks.choose(0);
    pane.focus = Stop::Search;
    pane.stale();
    press(&mut pane, (Key::Enter, ENTER), Duration::ZERO);
    assert_eq!(pane.focus, Stop::List);
    assert!(pane.stale(), "the keyboard moved to the list");
    // Up from the first row, onto the headings, chooses nothing anew.
    pane.paint(SIZE, Scale::ONE);
    pane.stale();
    press(&mut pane, (Key::Up, 103), Duration::ZERO);
    assert!(matches!(pane.viewing.keyboard, table::Keyboard::Heading(_)));
    assert!(pane.stale(), "the keyboard on the headings");
    // Delete with nothing chosen says so; the next key, which does nothing
    // else, lets what was said go.
    let mut empty = reading(&[]);
    empty.focus = Stop::List;
    empty.stale();
    press(
        &mut empty,
        (Key::Delete(Reach::Character), DELETE),
        Duration::ZERO,
    );
    assert!(empty.stale(), "said to choose a process first");
    press(&mut empty, (Key::Nothing, 42), Duration::ZERO);
    assert_eq!(empty.watch.said, None);
    assert!(empty.stale(), "what was said let go");
    // In a question, a modifier is nothing either, and a key that moves
    // the keyboard is drawn.
    let sleeping = Sleeping::start();
    let mut asked = self::pane();
    asked.take(look(&[sleeping.process()]), SECOND);
    asked.watch.tasks.choose(0);
    asked.focus = Stop::End;
    press(&mut asked, (Key::Enter, ENTER), Duration::ZERO);
    asked.paint(SIZE, Scale::ONE);
    asked.shown(Duration::ZERO);
    asked.stale();
    press(&mut asked, (Key::Nothing, 42), SECOND);
    assert!(!asked.stale(), "a modifier in a question");
    press(&mut asked, (Key::Next, TAB), SECOND);
    assert!(asked.stale(), "the keyboard moved to End");
    // Any other key takes it back to Keep running as it goes down.
    asked.key(&typed("x").0, LETTER, SECOND + ms(100));
    assert_eq!(asked.asking.as_ref().unwrap().answering.focus(), KEEP);
    assert!(asked.stale(), "the keyboard back on Keep running");
    asked.released(LETTER, SECOND + ms(100));
    // Answered as a key is let go, the question goes, and is drawn gone,
    // though the pointer is nowhere over the window.
    asked.key(&Key::Escape, ESCAPE, 2 * SECOND);
    asked.stale();
    assert!(asked.asking.is_some(), "Escape answers as it is let go");
    asked.released(ESCAPE, 2 * SECOND);
    assert!(asked.asking.is_none());
    assert!(asked.stale(), "the question drawn gone");
}

#[test]
fn what_each_key_is_to_a_question() {
    let moved = |way, reach| Key::Move {
        way,
        reach,
        choosing: false,
    };
    for (key, code, is) in [
        (Key::Enter, ENTER, Some(Held::Enter)),
        (typed(" ").0, LETTER, Some(Held::Enter)),
        (Key::Escape, ESCAPE, Some(Held::Escape)),
        (Key::Next, TAB, Some(Held::On)),
        (moved(Way::On, Reach::Character), 106, Some(Held::On)),
        (Key::Previous, TAB, Some(Held::Back)),
        (moved(Way::Back, Reach::Character), 105, Some(Held::Back)),
        (moved(Way::Back, Reach::Line), 102, Some(Held::Other)),
        (typed("y").0, LETTER, Some(Held::Other)),
        (Key::Nothing, PAGE_UP, Some(Held::Other)),
        (Key::Nothing, PAGE_DOWN, Some(Held::Other)),
        (Key::Nothing, 42, None),
    ] {
        assert_eq!(held(&key, code), is, "{key:?}");
    }
}

mod views;

mod look;

mod grid;

mod sidebar;

mod moment;

mod parts;
