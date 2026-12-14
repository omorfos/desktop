//! The sidebar of the two views (ADR 138, DESIGN.md "A folded sidebar"):
//! open beside the content where there is room, folded to a strip of its
//! signs by its button or by itself where the window is narrow, the
//! content following it as it folds and opens; folded, its entries are
//! pressed and walked as open and tell their words in a tooltip; and where
//! there is no room for it open, its button opens it over the content.

use super::*;
use crate::window::figures::tests::machine;
use crate::window::side::Tip;
use crate::window::{On, View};
use omorfos_ui::sidebar;

/// A window as wide as the one the maintainer tried.
const WIDE: (u32, u32) = (900, 620);

/// A window too narrow for the sidebar open beside the content.
const NARROW: (u32, u32) = (640, 500);

/// A window that has read the machine three times, given the keyboard,
/// and painted `size` large over the processes.
fn machined(size: (u32, u32)) -> Pane {
    let mut pane = pane();
    for step in 1..=3 {
        let processes = vec![process(10, "busy", step * 10)];
        pane.take((Ok(Reading { processes }), machine(step)), SECOND);
    }
    pane.focus_window(true, Duration::ZERO);
    pane.paint(size, Scale::ONE);
    pane
}

/// The window painted `size` large, which sets whatever is to move on
/// its way, and again once it has got where it was going: a second after
/// the time last told.
fn settled(pane: &mut Pane, size: (u32, u32)) -> Places {
    pane.paint(size, Scale::ONE);
    let later = pane.now + SECOND;
    pane.moving(later);
    pane.paint(size, Scale::ONE);
    pane.places().unwrap().clone()
}

/// How wide the sidebar is open, as the theme says.
fn side() -> u32 {
    sidebar::width(&Theme::default())
}

/// How wide it is folded to its strip.
fn strip() -> u32 {
    sidebar::strip(&Theme::default())
}

/// How narrow a window can be with the sidebar open beside the content.
fn narrowest() -> u32 {
    side() + Theme::default().style(Part::Tasks, States::NONE).min_width
}

/// The window's gutter at its left.
fn gutter_left() -> i32 {
    let room = Theme::default().style(Part::Tasks, States::NONE).padding;
    room.left.cast_signed()
}

#[test]
fn the_sidebar_stands_open_beside_the_content_where_there_is_room_and_as_its_strip_where_not() {
    let mut pane = machined(WIDE);
    let places = pane.places().unwrap().clone();
    // From under the row of controls to the window's foot, at its left;
    // its entries level with the top of the content.
    let (left, top, wide, tall) = places.sidebar;
    assert_eq!((left, wide), (0, side()));
    assert_eq!(top + tall.cast_signed(), 620);
    assert!(top > places.search.1 + places.search.3.cast_signed());
    assert_eq!(places.views[0].1, places.tiles[0].1);
    assert!(places.table.0 > side().cast_signed());
    assert!(!pane.told().folded);
    assert_eq!(pane.told().views.len(), 2);
    // Narrower than it and the content's least width, it is its strip by
    // itself, beside the content, each entry square.
    let at = narrowest();
    assert!((700..=760).contains(&at), "{at}");
    assert_eq!(
        settled(&mut pane, (at, 620)).sidebar.2,
        side(),
        "still open"
    );
    let places = settled(&mut pane, (at - 1, 620));
    assert_eq!(places.sidebar.2, strip());
    assert_eq!(places.views.len(), 2);
    assert!(
        places.views.iter().all(|entry| entry.2 == entry.3),
        "square"
    );
    assert_eq!(
        places.table.0,
        strip().cast_signed() + gutter_left(),
        "beside it"
    );
    assert!(pane.told().folded);
    // Told its entries all the same.
    assert_eq!(
        pane.told().views,
        [
            ("Processes".to_owned(), true),
            ("Resources".to_owned(), false)
        ]
    );
    // Wide again, open again.
    assert_eq!(settled(&mut pane, WIDE).sidebar.2, side());
}

#[test]
fn a_window_opened_narrow_shows_the_strip_at_once_and_does_not_fold_as_it_opens() {
    let mut pane = pane();
    pane.paint(NARROW, Scale::ONE);
    assert_eq!(pane.places().unwrap().sidebar.2, strip());
    assert!(!pane.moving(Duration::ZERO));
}

#[test]
fn its_button_folds_it_to_its_strip_and_opens_it_kept_while_the_window_is_open() {
    let mut pane = machined(WIDE);
    let fold = middle(pane.places().unwrap().fold);
    pane.point_at(fold, Duration::ZERO);
    assert_eq!(pane.pointing(), Pointing::Arrow);
    pane.click_at(fold, Duration::ZERO);
    let places = settled(&mut pane, WIDE);
    assert_eq!(places.sidebar.2, strip(), "folded");
    assert_eq!(places.views.len(), 2, "its signs still there");
    assert_eq!(places.table.0, strip().cast_signed() + gutter_left());
    assert!(pane.told().folded);
    // Kept as the views are shown, and as the window is drawn again.
    pane.show(View::Resources);
    assert_eq!(settled(&mut pane, WIDE).sidebar.2, strip());
    pane.show(View::Processes);
    // From the keyboard, Enter on it opens it.
    pane.focus = Stop::Fold;
    let fold_told = |name: &str, folded| On::Fold {
        name: name.to_owned(),
        folded,
    };
    assert_eq!(pane.told().on, fold_told("Show sidebar", true));
    let now = pane.now;
    press(&mut pane, (Key::Enter, ENTER), now);
    assert_eq!(settled(&mut pane, WIDE).sidebar.2, side());
    assert_eq!(pane.told().on, fold_told("Hide sidebar", false));
    // Folded with the keyboard in it, the keyboard stays, on its strip.
    pane.focus = Stop::Sidebar;
    let now = pane.now;
    pane.click_at(fold, now);
    assert_eq!(pane.focus, Stop::Sidebar);
    assert!(!pane.over());
    // A key that is nothing to it does nothing, once the keyboard is used.
    let now = pane.now;
    press(&mut pane, typed("x"), now);
    pane.stale();
    press(&mut pane, typed("x"), now);
    assert!(!pane.stale());
}

#[test]
fn folded_its_entries_are_pressed_and_walked_by_the_keyboard_as_open() {
    let mut pane = machined(WIDE);
    pane.fold = side::Fold::Folded;
    let places = settled(&mut pane, WIDE);
    let now = pane.now;
    pane.click_at(middle(places.views[1]), now);
    assert_eq!(pane.view, View::Resources);
    assert!(!pane.over(), "no more opens it");
    pane.focus = Stop::Sidebar;
    press(&mut pane, (Key::Up, 103), now);
    press(&mut pane, (Key::Enter, ENTER), now);
    assert_eq!(pane.view, View::Processes);
    assert_eq!(pane.told().on, On::Sidebar("Processes".to_owned()));
    assert_eq!(settled(&mut pane, WIDE).sidebar.2, strip(), "still folded");
}

#[test]
fn the_fold_buttons_sign_says_what_a_press_does_fold_or_open() {
    let mut pane = machined(WIDE);
    let ground = argb(ground());
    let ink = |pane: &mut Pane| {
        let canvas = pane.paint(WIDE, Scale::ONE);
        let (left, top, wide, tall) = pane.places().unwrap().fold;
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        (top..top + tall)
            .flat_map(|y| (left..left + wide).map(move |x| (x, y)))
            .map(|(x, y)| canvas.at(x, y))
            .collect::<Vec<u32>>()
    };
    // The sign's arrow points into its frame's panel, or out of it.
    let open = ink(&mut pane);
    pane.fold = side::Fold::Folded;
    let folded = ink(&mut pane);
    assert_ne!(open, folded, "another sign");
    let drawn = folded.iter().filter(|pixel| **pixel != ground).count();
    assert!(drawn > 20, "a sign is drawn");
}

#[test]
fn it_folds_and_opens_over_the_themes_times_the_content_following_and_its_signs_staying() {
    let mut pane = machined(WIDE);
    let open = pane.places().unwrap().clone();
    // Pressed long after the pointer last moved, it goes from the press.
    let fold = middle(open.fold);
    pane.point_at(fold, Duration::ZERO);
    let at = Duration::from_secs(10);
    for pressed in [true, false] {
        let button = LEFT_BUTTON;
        pane.pointer(Pointer::Button { button, pressed }, at);
    }
    pane.paint(WIDE, Scale::ONE);
    assert!(pane.moving(at + ms(40)), "on its way");
    pane.paint(WIDE, Scale::ONE);
    let partway = pane.places().unwrap().clone();
    let wide = partway.sidebar.2;
    assert!(strip() < wide && wide < side(), "{wide}");
    assert!(partway.table.0 < open.table.0, "the content follows");
    assert_eq!(partway.table.0, wide.cast_signed() + gutter_left());
    let corner = |places: &Places| places.views.iter().map(|e| (e.0, e.1)).collect::<Vec<_>>();
    assert_eq!(corner(&partway), corner(&open), "the signs where they were");
    // Folded over the quicker time, and drawn there, still.
    let folded = at + ms(500);
    assert!(pane.moving(folded));
    pane.paint(WIDE, Scale::ONE);
    assert!(!pane.moving(folded));
    assert_eq!(pane.places().unwrap().sidebar.2, strip());
    // And open again.
    pane.click_at(fold, folded);
    pane.paint(WIDE, Scale::ONE);
    assert!(pane.moving(folded + ms(40)));
    assert_eq!(settled(&mut pane, WIDE).sidebar.2, side());
}

#[test]
fn where_motion_is_reduced_it_folds_and_opens_at_once() {
    let mut pane = machined(WIDE);
    pane.reduce_motion(true);
    let fold = middle(pane.places().unwrap().fold);
    let at = Duration::from_secs(10);
    pane.click_at(fold, at);
    pane.paint(WIDE, Scale::ONE);
    assert!(!pane.moving(at), "nothing moves");
    assert_eq!(pane.places().unwrap().sidebar.2, strip(), "at once");
    pane.click_at(fold, at);
    pane.paint(WIDE, Scale::ONE);
    assert!(!pane.moving(at));
    assert_eq!(pane.places().unwrap().sidebar.2, side());
}

#[test]
fn folded_an_entry_rested_on_tells_its_words_in_a_tooltip_against_the_strip() {
    let mut pane = machined(WIDE);
    pane.fold = side::Fold::Folded;
    let places = settled(&mut pane, WIDE);
    let rest = pane.now + SECOND;
    pane.point_at(middle(places.views[1]), rest);
    assert_eq!(pane.deadline(), Some(rest + ms(500)), "after half a second");
    assert!(!pane.moving(rest + ms(499)));
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid, None, "not yet");
    assert!(pane.moving(rest + ms(500)), "due, and drawn");
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (tip, area) = pane.tip_laid.unwrap();
    assert_eq!(tip, Tip::Entry(1));
    // Against the strip, level with its entry, over the content.
    let entry = places.views[1];
    assert_eq!(area.0, strip().cast_signed());
    let level = |(_, top, _, tall): Area| 2 * top + tall.cast_signed();
    assert!(
        level(area).abs_diff(level(entry)) <= 1,
        "{area:?} {entry:?}"
    );
    // Its words, and its edge, on what is there.
    let ground = argb(ground());
    let (left, top, wide, tall) = area;
    let inked = (top..top + tall.cast_signed())
        .flat_map(|y| (left..left + wide.cast_signed()).map(move |x| (x, y)))
        .filter(|&(x, y)| canvas.at(x.unsigned_abs(), y.unsigned_abs()) != ground)
        .count();
    let edge = 2 * (wide + tall) as usize;
    assert!(inked > edge + 40, "{inked}: its edge and its words");
    // On the tooltip, the pointer is still on what it is of, and it stays.
    pane.point_at(middle(area), rest + SECOND);
    assert_eq!(pane.hovered, Target::Entry(1));
    pane.paint(WIDE, Scale::ONE);
    assert!(pane.tip_laid.is_some(), "stays while pointed at");
    // A press takes it away, and shows the view, as one on the entry does.
    pane.click_at(middle(area), rest + SECOND);
    assert_eq!(pane.view, View::Resources);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid, None);
    assert_eq!(pane.deadline(), None, "not again until it leaves");
    // Off it and back, it comes again; and Escape puts it away, and does
    // nothing else.
    let back = rest + 3 * SECOND;
    pane.point_at((1.0, 610.0), back);
    pane.point_at(middle(places.views[0]), back);
    pane.moving(back + SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid.map(|(tip, _)| tip), Some(Tip::Entry(0)));
    let focus = pane.focus;
    press(&mut pane, (Key::Escape, ESCAPE), back + SECOND);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!((pane.tip_laid, pane.focus), (None, focus));
    // Open, its words are there, and no tooltip comes.
    pane.fold = side::Fold::Open;
    let open = settled(&mut pane, WIDE);
    let later = pane.now + SECOND;
    pane.point_at(middle(open.views[1]), later);
    assert_eq!(pane.deadline(), None);
}

#[test]
fn the_keyboard_on_the_strip_or_on_the_fold_button_shows_its_tooltip_at_once() {
    let mut pane = machined(WIDE);
    pane.fold = side::Fold::Folded;
    let places = settled(&mut pane, WIDE);
    let now = pane.now;
    pane.focus = Stop::View;
    press(&mut pane, (Key::Next, TAB), now);
    assert_eq!(pane.focus, Stop::Sidebar);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid.map(|(tip, _)| tip), Some(Tip::Entry(0)));
    press(&mut pane, (Key::Down, 108), now);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid.map(|(tip, _)| tip), Some(Tip::Entry(1)));
    // On to the list, none.
    press(&mut pane, (Key::Next, TAB), now);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid, None);
    // The button that folds it, under it, open or folded.
    pane.focus = Stop::Search;
    press(&mut pane, (Key::Previous, TAB), now);
    assert_eq!(pane.focus, Stop::Fold);
    pane.paint(WIDE, Scale::ONE);
    let (tip, area) = pane.tip_laid.unwrap();
    assert_eq!(tip, Tip::Fold);
    let (left, top, _, tall) = places.fold;
    assert_eq!((area.0, area.1), (left, top + tall.cast_signed()));
    // The pointer on it is on the button.
    pane.point_at(middle(area), now);
    assert_eq!(pane.hovered, Target::Fold);
    // The keyboard moved on, it goes; the pointer resting on it shows it
    // too.
    press(&mut pane, (Key::Next, TAB), now);
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid, None);
    let rest = now + SECOND;
    pane.point_at(middle(places.fold), rest);
    pane.moving(rest + ms(500));
    pane.paint(WIDE, Scale::ONE);
    assert_eq!(pane.tip_laid.map(|(tip, _)| tip), Some(Tip::Fold));
}

#[test]
fn too_narrow_for_it_open_its_button_opens_it_over_the_content_nothing_moving() {
    let mut pane = machined(NARROW);
    let second = |at: u64| Duration::from_secs(at);
    let before = settled(&mut pane, NARROW);
    // Tab into its strip does not open it.
    pane.focus = Stop::View;
    press(&mut pane, (Key::Next, TAB), second(1));
    assert_eq!(pane.focus, Stop::Sidebar);
    assert!(!pane.over());
    // The button opens it over the content, the keyboard in it.
    let opened = |pane: &mut Pane, at: u64| {
        let fold = middle(pane.places().unwrap().fold);
        pane.click_at(fold, second(at));
        settled(pane, NARROW)
    };
    pane.focus = Stop::Hold;
    let places = opened(&mut pane, 2);
    assert!(pane.over());
    assert_eq!(pane.focus, Stop::Sidebar);
    assert_eq!(places.sidebar.2, side());
    assert_eq!(places.table, before.table, "nothing under it moves");
    assert_eq!(places.tiles, before.tiles);
    // Pressed again, folded back, and the keyboard back where it was.
    pane.click_at(middle(places.fold), second(5));
    assert!(!pane.over());
    assert_eq!(pane.focus, Stop::Hold);
    assert_eq!(settled(&mut pane, NARROW).sidebar.2, strip());
    // A press off it, on the search, folds it, and the search has the
    // keyboard.
    let places = opened(&mut pane, 6);
    pane.click_at(middle(places.search), second(9));
    assert!(!pane.over());
    assert_eq!(pane.focus, Stop::Search);
    // A press on its ground off its entries leaves it open.
    let places = opened(&mut pane, 10);
    let (left, top, wide, tall) = places.sidebar;
    let ground = (left + wide.cast_signed() / 2, top + tall.cast_signed() - 10);
    pane.click_at((f64::from(ground.0), f64::from(ground.1)), second(13));
    assert_eq!(pane.hovered, Target::Sidebar);
    assert!(pane.over());
    // A press on Resources shows it and folds it back.
    pane.click_at(middle(places.views[1]), second(13));
    assert_eq!(pane.view, View::Resources);
    assert!(!pane.over());
    assert_eq!(pane.told().views[1], ("Resources".to_owned(), true));
    // Escape folds it back, the keyboard where it was; where that is no
    // longer, as the list after the view changed, on the button.
    pane.focus = Stop::Hold;
    opened(&mut pane, 14);
    press(&mut pane, (Key::Escape, ESCAPE), second(17));
    assert!(!pane.over());
    assert_eq!(pane.focus, Stop::Hold);
    pane.show(View::Processes);
    pane.focus = Stop::List;
    opened(&mut pane, 18);
    press(&mut pane, (Key::Down, 108), second(21));
    press(&mut pane, (Key::Enter, ENTER), second(21));
    assert_eq!(pane.view, View::Resources);
    assert!(!pane.over(), "chosen, folded back");
    assert_eq!(pane.focus, Stop::Fold);
    // Tab out of it folds it back too.
    opened(&mut pane, 22);
    press(&mut pane, (Key::Next, TAB), second(25));
    assert!(!pane.over());
    press(&mut pane, (Key::Previous, TAB), second(25));
    assert_eq!(pane.focus, Stop::Sidebar);
    assert!(!pane.over(), "nor opened again by the keyboard");
    // Escape on its strip, where nothing is open, does nothing.
    press(&mut pane, (Key::Escape, ESCAPE), second(25));
    press(&mut pane, (Key::Escape, ESCAPE), second(25));
    assert_eq!(pane.focus, Stop::Sidebar);
}

#[test]
fn the_fold_buttons_sign_alone_stands_in_its_middle() {
    let theme = Theme::default();
    let mut pane = machined(WIDE);
    let canvas = pane.paint(WIDE, Scale::ONE);
    let (left, top, wide, tall) = pane.places().unwrap().fold;
    let button = theme.style(Part::TasksButton, States::NONE);
    assert_eq!(wide, button.inset().across() + 16, "a sign and its padding");
    // As much ink either side of its middle, the button's edge aside.
    let ground = argb(ground());
    let edge = argb(button.border.left.color);
    let half = wide / 2;
    let count = |from: u32| {
        let (from, top) = (left.unsigned_abs() + from, top.unsigned_abs());
        (top + 6..top + tall - 6)
            .flat_map(|y| (from + 4..from + half - 4).map(move |x| (x, y)))
            .filter(|&(x, y)| ![ground, edge].contains(&canvas.at(x, y)))
            .count()
    };
    let (one, other) = (count(0), count(half));
    assert!(
        one.abs_diff(other) * 4 < one.max(other),
        "{one} and {other}"
    );
}

#[test]
fn the_window_is_kept_no_smaller_than_its_content_needs_beside_the_strip() {
    let theme = Theme::default();
    let mut pane = machined(WIDE);
    let (wide, tall) = pane.least();
    // 609 by 382 in the built-in theme (ADR 138).
    assert_eq!((wide, tall), (609, 382));
    // As narrow as the content's least beside the strip.
    let least = theme.style(Part::Tasks, States::NONE).min_width;
    assert_eq!(wide, least + strip());
    let places = settled(&mut pane, (wide, tall));
    assert!(pane.told().folded);
    // The processes: the row of controls, the head, the headings and three
    // rows of the table, and the foot at the window's foot.
    let (_, row) = places.rows;
    let first = places.rows.0;
    let foot = places.foot.1;
    assert!(foot - first >= 3 * row.cast_signed(), "{places:?}");
    assert_eq!(foot + places.foot.3.cast_signed(), tall.cast_signed());
    assert!(!places.tiles.is_empty(), "the head");
    let search = places.search;
    assert!(
        search.0 + search.2.cast_signed() < places.hold.0,
        "the row whole"
    );
    // The resources: a featured graph whole.
    pane.show(View::Resources);
    pane.paint((wide, tall), Scale::ONE);
    let places = pane.places().unwrap().clone();
    let (_, graph) = places.charts[0];
    let list = places.list;
    assert!(graph.1 + graph.3.cast_signed() <= list.1 + list.3.cast_signed());
    // No taller than that needs: a row less would leave two.
    let smaller = (wide, tall - row);
    pane.show(View::Processes);
    pane.paint(smaller, Scale::ONE);
    let places = pane.places().unwrap().clone();
    assert!(places.foot.1 - places.rows.0 < 3 * row.cast_signed());
    // Where a featured graph's tile needs more than the processes do, as
    // under a large title, the window is as tall as that.
    let titled = Theme::parse(
        "tasks > tile > heading { font-size: 72pt } table > row { height: 16px } \
         table > heading { height: 16px } tasks > footer { height: 16px }",
    )
    .unwrap();
    let watch = Watch::new(UNITS, PathBuf::from("/"));
    let mut pane = Pane::new(watch, titled, Words::in_languages(&TASKS, &[]));
    for step in 1..=3 {
        let processes = vec![process(10, "busy", step * 10)];
        pane.take((Ok(Reading { processes }), machine(step)), SECOND);
    }
    let least = pane.least();
    pane.show(View::Resources);
    pane.paint(least, Scale::ONE);
    let places = pane.places().unwrap().clone();
    let (_, graph) = places.charts[0];
    let foot = places.list.1 + places.list.3.cast_signed();
    let pad = theme.style(Part::TasksTile, States::NONE).inset().bottom;
    let under = graph.1 + (graph.3 + pad).cast_signed();
    assert_eq!(under, foot, "whole, its padding under it");
    // As the theme says: a content less narrow, a window less narrow.
    let wider = Theme::parse("tasks { min-width: 640px }").unwrap();
    let watch = Watch::new(UNITS, PathBuf::from("/"));
    let mut pane = Pane::new(watch, wider, Words::in_languages(&TASKS, &[]));
    assert_eq!(pane.least().0, 640 + strip());
}
