use std::time::Duration;

use omorfos_config::{Color, Part, State, States, Theme};

use super::*;
use crate::{Canvas, Scale, Text};

const LABELS: [&str; 2] = ["Processes", "Resources"];

/// Where the sidebar stands in the tests: under a row 64 tall, in a window
/// 300 tall.
const AREA: Area = (0, 64, 168, 236);

fn argb(color: Color) -> u32 {
    u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
}

fn style(part: Part, states: States) -> omorfos_config::Style {
    Theme::default().style(part, states)
}

/// Each sign drawn: the entry's place, where its top left was, and in
/// what colour.
type Signed = Vec<(usize, (i32, i32), Color)>;

/// The sidebar laid out over `area` and painted as `viewing` says, on a
/// ground of pure red; and where each entry's sign was drawn, and in
/// what.
fn painted_over(area: Area, viewing: &Viewing) -> (Canvas, Laid, Signed) {
    let theme = Theme::default();
    let laid = lay_out(&theme, area, LABELS.len());
    let mut canvas = Canvas::scaled(300, 300, Scale::ONE);
    canvas.fill((0, 0, 300, 300), Color::rgb(255, 0, 0));
    let mut signs = Vec::new();
    paint(
        &mut canvas,
        &mut Text::new(),
        &theme,
        (&LABELS, &laid),
        viewing,
        &mut |_: &mut Canvas, place, at, color| signs.push((place, at, color)),
    );
    (canvas, laid, signs)
}

/// The same over [`AREA`], open.
fn painted(viewing: &Viewing) -> (Canvas, Laid) {
    let (canvas, laid, _) = painted_over(AREA, viewing);
    (canvas, laid)
}

fn at(canvas: &Canvas, (x, y): (i32, i32)) -> u32 {
    canvas.at(x.unsigned_abs(), y.unsigned_abs())
}

/// How many pixels of `area` are not `ground`.
fn ink(canvas: &Canvas, (left, top, width, height): Area, ground: u32) -> usize {
    let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
    (top..top + height)
        .flat_map(|y| (left..left + width).map(move |x| (x, y)))
        .filter(|&(x, y)| canvas.at(x, y) != ground)
        .count()
}

#[test]
fn a_sidebar_is_as_wide_as_the_theme_says_and_stands_beside_the_content_only_where_both_fit() {
    let theme = Theme::default();
    let wide = style(Part::Sidebar, States::NONE).min_width;
    assert_eq!(width(&theme), wide);
    assert!(wide >= 160, "room for its words");
    let least = style(Part::Tasks, States::NONE).min_width;
    assert!(least > 0);
    let both = wide + least;
    assert!(docks(&theme, (both, Part::Tasks), false));
    assert!(!docks(&theme, (both - 1, Part::Tasks), false), "too narrow");
    assert!(
        !docks(&theme, (both + 400, Part::Tasks), true),
        "folded away"
    );
    // The least a window of the task manager can be folds it.
    assert!(!docks(&theme, (400, Part::Tasks), false));
}

#[test]
fn its_entries_stand_inside_its_padding_from_its_top_as_tall_as_the_theme_says() {
    let theme = Theme::default();
    let laid = lay_out(&theme, AREA, 3);
    let pad = style(Part::Sidebar, States::NONE).inset();
    let tall = style(Part::SidebarItem, States::NONE).height;
    assert_eq!(tall, 32, "as a menu's entry");
    assert_eq!(laid.area, AREA);
    for (place, &(left, top, wide, high)) in laid.entries.iter().enumerate() {
        let place = u32::try_from(place).unwrap();
        assert_eq!(left, pad.left.cast_signed());
        assert_eq!(wide, AREA.2 - pad.across());
        assert_eq!(high, tall);
        assert_eq!(top, (64 + pad.top + place * (tall + GAP)).cast_signed());
    }
    assert_eq!(lay_out(&theme, AREA, 0).entries, []);
}

#[test]
fn a_point_is_on_the_entry_it_is_inside_and_on_nothing_between_or_off_them() {
    let laid = lay_out(&Theme::default(), AREA, 2);
    let (left, top, wide, tall) = laid.entries[0];
    assert_eq!(hit(&laid, (left, top)), Some(0));
    let bottom = top + tall.cast_signed() - 1;
    assert_eq!(hit(&laid, (left + wide.cast_signed() - 1, bottom)), Some(0));
    assert_eq!(hit(&laid, (left + 4, bottom + 2)), None, "between");
    assert_eq!(hit(&laid, (left + 4, laid.entries[1].1 + 2)), Some(1));
    assert_eq!(hit(&laid, (left - 1, top + 4)), None);
    assert_eq!(hit(&laid, (left + 4, top - 1)), None);
}

#[test]
fn up_and_down_walk_the_entries_no_further_than_the_ends_and_enter_chooses_where_it_is() {
    let mut viewing = Viewing::default();
    let mut press = |key| (viewing.key(key, 3), viewing.keyboard, viewing.chosen);
    assert_eq!(press(Key::Down), (Keyed::Taken, 1, 0), "chooses nothing");
    assert_eq!(press(Key::Down), (Keyed::Taken, 2, 0));
    assert_eq!(press(Key::Down), (Keyed::Taken, 2, 0), "no further");
    assert_eq!(press(Key::Up), (Keyed::Taken, 1, 0));
    assert_eq!(press(Key::Choose), (Keyed::Chose(1), 1, 1));
    assert_eq!(press(Key::End), (Keyed::Taken, 2, 1));
    assert_eq!(press(Key::Home), (Keyed::Taken, 0, 1));
    assert_eq!(press(Key::Up), (Keyed::Taken, 0, 1), "no further");
    viewing.choose(2);
    assert_eq!((viewing.chosen, viewing.keyboard), (2, 2));
    let mut none = Viewing::default();
    for key in [Key::Up, Key::Down, Key::Home, Key::End, Key::Choose] {
        assert_eq!(none.key(key, 0), Keyed::Taken, "{key:?}");
        assert_eq!(none, Viewing::default(), "{key:?}");
    }
}

#[test]
fn the_view_shown_is_tinted_heavier_and_marked_at_its_start_on_the_sidebars_ground() {
    let viewing = Viewing {
        chosen: 1,
        ..Viewing::default()
    };
    let (canvas, laid) = painted(&viewing);
    let ground = style(Part::Sidebar, States::NONE).background;
    let chosen = style(Part::SidebarItem, States::NONE.with(State::Active));
    let [plain, shown] = [laid.entries[0], laid.entries[1]];
    let middle = |(left, top, wide, tall): Area| {
        (left + wide.cast_signed() - 6, top + tall.cast_signed() / 2)
    };
    // Its ground, not the red under it; and an edge along the content.
    assert_eq!(at(&canvas, (2, 200)), argb(ground));
    let edge = style(Part::Sidebar, States::NONE).border.right.color;
    assert_eq!(at(&canvas, (AREA.2.cast_signed() - 1, 200)), argb(edge));
    assert_eq!(
        at(&canvas, (AREA.2.cast_signed(), 200)),
        argb(Color::rgb(255, 0, 0))
    );
    // The one not shown on the sidebar's ground; the one shown not, and
    // marked in the accent at its start.
    assert_eq!(at(&canvas, middle(plain)), argb(ground));
    assert_ne!(at(&canvas, middle(shown)), argb(ground));
    let mark = chosen.border.left;
    assert!(mark.width >= 2, "a mark, not a hair");
    let (left, top, _, tall) = shown;
    assert_eq!(
        at(&canvas, (left, top + tall.cast_signed() / 2)),
        argb(mark.color)
    );
    // Heavier.
    let theme = Theme::default();
    let weight = |states| theme.font(Part::SidebarItem, states).weight;
    assert!(weight(States::NONE.with(State::Active)) > weight(States::NONE));
    // Each its words.
    for entry in [plain, shown] {
        let (left, top, wide, tall) = entry;
        let words = (left + 32, top + 6, wide / 2, tall - 12);
        assert!(ink(&canvas, words, at(&canvas, middle(entry))) > 20);
    }
}

#[test]
fn the_entry_under_the_pointer_is_raised_and_the_keyboards_ringed_while_it_is_focused() {
    let hovered = Viewing {
        pointer: Some(0),
        chosen: 1,
        ..Viewing::default()
    };
    let (canvas, laid) = painted(&hovered);
    let raised = style(Part::SidebarItem, States::NONE.with(State::Hovered)).background;
    let (left, top, wide, tall) = laid.entries[0];
    let inside = (left + wide.cast_signed() - 6, top + tall.cast_signed() / 2);
    assert_eq!(at(&canvas, inside), argb(raised));
    let keyed = Viewing {
        focused: true,
        keyboard: 1,
        ..Viewing::default()
    };
    let ring = style(Part::SidebarItem, States::NONE.with(State::Focused))
        .outline
        .color;
    let ringed = |canvas: &Canvas, (left, top, _, tall): Area| {
        at(canvas, (left - 3, top + tall.cast_signed() / 2)) == argb(ring)
    };
    let (canvas, laid) = painted(&keyed);
    assert!(ringed(&canvas, laid.entries[1]));
    assert!(!ringed(&canvas, laid.entries[0]));
    let (canvas, laid) = painted(&Viewing {
        focused: false,
        ..keyed
    });
    assert!(
        !ringed(&canvas, laid.entries[1]),
        "not while it is not focused"
    );
}

#[test]
fn folded_it_is_a_strip_of_square_entries_each_its_sign_and_open_each_its_sign_and_words() {
    let theme = Theme::default();
    let sidebar = style(Part::Sidebar, States::NONE);
    let tall = style(Part::SidebarItem, States::NONE).height;
    let narrow = strip(&theme);
    assert_eq!(narrow, sidebar.inset().across() + tall);
    assert!(narrow < width(&theme) / 2, "{narrow}");
    let (left, top, _, high) = AREA;
    let (canvas, laid, signs) = painted_over((left, top, narrow, high), &Viewing::default());
    for (place, &(left, top, wide, tall)) in laid.entries.iter().enumerate() {
        assert_eq!(wide, tall, "square");
        // Its sign in its middle, in its words' colour; and no words.
        let margin = (tall - SIGN).cast_signed() / 2;
        let ink_of = style(
            Part::SidebarItem,
            States::NONE.when(State::Active, place == 0),
        );
        assert_eq!(
            signs[place],
            (place, (left + margin, top + margin), ink_of.color)
        );
        let under = at(
            &canvas,
            (left + wide.cast_signed() - 2, top + tall.cast_signed() / 2),
        );
        let words = (
            left + margin + SIGN.cast_signed() + 1,
            top + 6,
            4,
            tall - 12,
        );
        assert_eq!(ink(&canvas, words, under), 0, "no words");
    }
    // Open, the same signs where they were, and the words after them.
    let (_, laid, open) = painted_over(AREA, &Viewing::default());
    let at_left: Vec<_> = open.iter().map(|(place, at, _)| (*place, *at)).collect();
    let folded: Vec<_> = signs.iter().map(|(place, at, _)| (*place, *at)).collect();
    assert_eq!(at_left, folded, "the signs stay put as it opens");
    assert!(laid.entries[0].2 > tall, "wider than square");
}

#[test]
fn it_folds_to_its_strip_and_opens_again_over_the_themes_times_or_at_once() {
    let theme = Theme::default();
    let (narrow, wide) = (strip(&theme), width(&theme));
    let takes = style(Part::Sidebar, States::NONE).transition.duration;
    assert!((100..=300).contains(&takes), "{takes}");
    let leaves = style(Part::Sidebar, States::NONE.with(State::Closing));
    let leaves = leaves.transition.duration;
    assert!(leaves < takes, "{leaves} and {takes}");
    let ms = |millis| Duration::from_millis(millis);
    let mut slide = Slide::new(&theme);
    assert_eq!(slide.width(ms(0)), wide, "open");
    assert!(!slide.moving(ms(0)));
    // Folded, over the quicker time, as what goes is quicker than what
    // comes.
    slide.go(false, ms(1000));
    assert!(slide.moving(ms(1000)));
    let half = slide.width(ms(1000 + u64::from(leaves) / 2));
    assert!(narrow < half && half < wide, "{half}");
    assert!(slide.moving(ms(1000 + u64::from(leaves) - 10)));
    assert_eq!(slide.width(ms(1000 + u64::from(leaves))), narrow);
    assert!(!slide.moving(ms(1000 + u64::from(leaves))));
    // Open again; sent where it is going already, it goes on as it was.
    slide.go(true, ms(5000));
    slide.go(true, ms(5000 + u64::from(takes) / 2));
    assert!(slide.moving(ms(5000 + u64::from(takes) - 10)));
    assert_eq!(slide.width(ms(5000 + u64::from(takes))), wide);
    // Put where it is first drawn, at once, though it moves.
    slide.put(false);
    assert_eq!(slide.width(ms(5000 + u64::from(takes))), narrow);
    assert!(!slide.moving(ms(5000 + u64::from(takes))));
    slide.put(true);
    assert_eq!(slide.width(ms(0)), wide);
    // Where motion is reduced, at once.
    let mut slide = slide.with_motion(false);
    slide.go(false, ms(6000));
    assert_eq!(slide.width(ms(6000)), narrow);
    slide.go(true, ms(6001));
    assert_eq!(slide.width(ms(6001)), wide);
}

#[test]
fn a_screen_reader_is_told_each_entry_the_one_shown_the_keyboards_and_whether_it_is_folded() {
    let mut viewing = Viewing {
        chosen: 1,
        ..Viewing::default()
    };
    assert_eq!(
        told(&LABELS, &viewing, (false, true)),
        Told {
            role: "list",
            entries: vec![("Processes", false), ("Resources", true)],
            keyboard: None,
            folded: true,
        }
    );
    assert_eq!(
        told(&LABELS, &viewing, (true, false)).keyboard,
        Some("Processes")
    );
    viewing.keyboard = 5;
    assert_eq!(
        told(&LABELS, &viewing, (true, false)).keyboard,
        None,
        "past them"
    );
}
