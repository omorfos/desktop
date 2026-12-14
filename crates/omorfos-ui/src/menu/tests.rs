use omorfos_config::{Color, Part, State, States, Theme};

use super::*;
use crate::{Canvas, Scale, Text};

const ENTRIES: [Entry<'static>; 3] = [
    Entry {
        label: "List",
        on: true,
        apart: false,
        disabled: None,
    },
    Entry {
        label: "Grid",
        on: false,
        apart: false,
        disabled: None,
    },
    Entry {
        label: "Show as tables",
        on: false,
        apart: true,
        disabled: None,
    },
];

/// Why Grid takes nothing, in [`DISABLED`].
const WHY: &str = "needs a wider window";

/// The same, Grid taking nothing for now, and saying why.
const DISABLED: [Entry<'static>; 3] = [
    ENTRIES[0],
    Entry {
        disabled: Some(WHY),
        ..ENTRIES[1]
    },
    ENTRIES[2],
];

const MODEL: Model<'static> = Model {
    heading: "View",
    entries: &ENTRIES,
};

fn argb(color: Color) -> u32 {
    u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
}

fn style(part: Part, states: States) -> omorfos_config::Style {
    Theme::default().style(part, states)
}

/// The menu laid out and painted at `(10, 20)` as `viewing` says, on a
/// ground of pure red that it is to hide.
fn painted(viewing: &Viewing) -> (Canvas, Laid, Vec<Signs>) {
    painted_of(&MODEL, viewing)
}

/// The menu `model` says laid out and painted at `(10, 20)` as `viewing`
/// says, on a ground of pure red.
fn painted_of(model: &Model<'_>, viewing: &Viewing) -> (Canvas, Laid, Vec<Signs>) {
    let theme = Theme::default();
    let mut text = Text::new();
    let laid = lay_out(&mut text, &theme, model);
    let (width, height) = (laid.size.0 + 20, laid.size.1 + 40);
    let mut canvas = Canvas::scaled(width, height, Scale::ONE);
    canvas.fill((0, 0, width, height), Color::rgb(255, 0, 0));
    let signs = paint(
        &mut canvas,
        &mut text,
        &theme,
        (model, &laid),
        (viewing, (10, 20)),
    );
    (canvas, laid, signs)
}

/// The pixel `(x, y)` of `canvas`, the place given in units.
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

/// `area` moved by `(x, y)`.
const fn moved((left, top, wide, tall): Area, (x, y): (i32, i32)) -> Area {
    (left + x, top + y, wide, tall)
}

#[test]
fn a_menu_is_its_heading_then_its_rows_as_tall_as_a_menus_with_a_line_before_a_group() {
    let theme = Theme::default();
    let mut text = Text::new();
    let laid = lay_out(&mut text, &theme, &MODEL);
    let heading = style(Part::MenuHeading, States::NONE);
    let (_, top, wide, tall) = laid.heading;
    assert_eq!((top, tall), (1, heading.height), "under its edge");
    assert_eq!(laid.rows.len(), 3);
    let row = style(Part::MenuItem, States::NONE).height;
    assert_eq!(laid.rows[0].1, top + heading.height.cast_signed());
    assert_eq!(laid.rows[1].1, laid.rows[0].1 + row.cast_signed());
    // A line's room between Grid and Show as tables.
    assert_eq!(laid.lines, [(1, laid.rows[2].1 - 9, wide, 9)]);
    assert_eq!(laid.rows[2].1, laid.rows[1].1 + row.cast_signed() + 9);
    assert_eq!(
        laid.size.1,
        (laid.rows[2].1 + row.cast_signed() + 1).unsigned_abs()
    );
    // As wide as the widest row's words, with a sign before them and a
    // tick after, each as far from them as the row's start is from its
    // sign, at the heavier state's words.
    let item = style(Part::MenuItem, States::NONE).inset();
    let font = theme.font(Part::MenuItem, States::NONE);
    let words = text.measure("Show as tables", font);
    assert!(laid.size.0 >= words + item.across() + 2 * (SIGN + item.left) + 2);
    for each in &laid.rows {
        assert_eq!((each.0, each.2), (1, laid.size.0 - 2), "edge to edge");
    }
}

#[test]
fn a_point_is_on_the_row_it_is_inside_and_on_nothing_over_the_heading_or_a_line() {
    let theme = Theme::default();
    let laid = lay_out(&mut Text::new(), &theme, &MODEL);
    let middle = |(left, top, wide, tall): Area| {
        (left + wide.cast_signed() / 2, top + tall.cast_signed() / 2)
    };
    for (place, row) in laid.rows.iter().enumerate() {
        assert_eq!(hit(&laid, middle(*row)), Some(place));
    }
    assert_eq!(hit(&laid, middle(laid.heading)), None, "the heading");
    assert_eq!(hit(&laid, middle(laid.lines[0])), None, "the line");
    let (left, top, wide, _) = laid.rows[0];
    assert_eq!(hit(&laid, (left - 1, top)), None);
    assert_eq!(hit(&laid, (left + wide.cast_signed(), top)), None);
}

#[test]
fn up_and_down_walk_the_rows_no_further_than_the_ends_and_enter_chooses_where_it_is() {
    let mut viewing = Viewing::keyed_on(1);
    let mut press = |key| (viewing.key(key, &ENTRIES), viewing.lit);
    assert_eq!(press(Key::Up), (Keyed::Taken, Some(0)));
    assert_eq!(press(Key::Up), (Keyed::Taken, Some(0)), "no further");
    assert_eq!(press(Key::Down), (Keyed::Taken, Some(1)));
    assert_eq!(press(Key::End), (Keyed::Taken, Some(2)));
    assert_eq!(press(Key::Down), (Keyed::Taken, Some(2)), "no further");
    assert_eq!(press(Key::Home), (Keyed::Taken, Some(0)));
    assert_eq!(press(Key::Choose), (Keyed::Chose(0), Some(0)));
    // Opened by the pointer, nothing lit: a key lights the first, or the
    // last at End, and chooses nothing.
    for (key, lit) in [
        (Key::Down, 0),
        (Key::Up, 0),
        (Key::Home, 0),
        (Key::Choose, 0),
        (Key::End, 2),
    ] {
        let mut viewing = Viewing::default();
        assert_eq!(viewing.key(key, &ENTRIES), Keyed::Taken, "{key:?}");
        assert_eq!((viewing.lit, viewing.keyed), (Some(lit), true), "{key:?}");
    }
    // The pointer lights a row, raised; and no row, none.
    let mut viewing = Viewing::keyed_on(2);
    viewing.point(Some(1));
    assert_eq!((viewing.lit, viewing.keyed), (Some(1), false));
    viewing.point(None);
    assert_eq!(viewing.lit, None);
    // With no rows, nothing.
    assert_eq!(Viewing::default().key(Key::Down, &[]), Keyed::Taken);
}

#[test]
fn a_menu_is_solid_its_heading_dim_and_the_row_the_keyboard_is_on_the_accent() {
    let (canvas, laid, _) = painted(&Viewing::keyed_on(1));
    let ground = argb(Color::rgb(255, 0, 0));
    // Solid: the red under it is not seen through it, inside its edge.
    let menu = style(Part::Menu, States::NONE);
    let mut solid = menu.background;
    solid.alpha = u8::MAX;
    let (_, top, _, tall) = moved(laid.heading, (10, 20));
    assert_eq!(at(&canvas, (14, top + tall.cast_signed() - 2)), argb(solid));
    // The heading's words, dim.
    let heading = moved(laid.heading, (10, 20));
    assert!(ink(&canvas, heading, argb(solid)) > 10, "its words");
    // The row the keyboard is on in the accent; the others the menu's.
    let keyed = style(Part::MenuItem, States::NONE.with(State::Focused));
    let row = |place: usize| moved(laid.rows[place], (10, 20));
    let (left, top, _, tall) = row(1);
    let inside = (left + 4, top + tall.cast_signed() / 2);
    assert_eq!(at(&canvas, inside), argb(keyed.background));
    let (left, top, _, tall) = row(0);
    assert_eq!(
        at(&canvas, (left + 4, top + tall.cast_signed() / 2)),
        argb(solid)
    );
    // Nothing outside it.
    assert_eq!(at(&canvas, (5, 15)), ground);
    // Each row's words, after the room for its sign.
    let item = style(Part::MenuItem, States::NONE).inset();
    let (left, top, wide, tall) = row(2);
    let room = (left + item.left.cast_signed(), top + 4, SIGN, tall - 8);
    assert_eq!(ink(&canvas, room, argb(solid)), 0, "its sign's room");
    let words = (
        left + (item.left + SIGN + item.left).cast_signed(),
        top + 4,
        wide / 2,
        tall - 8,
    );
    assert!(ink(&canvas, words, argb(solid)) > 20, "its words");
    // The line between the groups.
    let (left, top, wide, _) = moved(laid.lines[0], (10, 20));
    let separator = style(Part::MenuSeparator, States::NONE).color;
    let middle = top + 4;
    assert_eq!(
        at(&canvas, (left + wide.cast_signed() / 2, middle)),
        argb(separator)
    );
}

#[test]
fn the_pointers_row_is_raised_and_the_one_held_drawn_pressed() {
    let mut viewing = Viewing::default();
    viewing.point(Some(2));
    let (canvas, laid, _) = painted(&viewing);
    let raised = style(Part::MenuItem, States::NONE.with(State::Hovered)).background;
    let (left, top, _, tall) = moved(laid.rows[2], (10, 20));
    assert_eq!(
        at(&canvas, (left + 4, top + tall.cast_signed() / 2)),
        argb(raised)
    );
    // Held, the accent's tint over the menu: neither raised nor as it was.
    viewing.pressed = Some(2);
    let (canvas, ..) = painted(&viewing);
    let mut solid = style(Part::Menu, States::NONE).background;
    solid.alpha = u8::MAX;
    let pressed = at(&canvas, (left + 4, top + tall.cast_signed() / 2));
    assert_ne!(pressed, argb(raised));
    assert_ne!(pressed, argb(solid));
}

#[test]
fn the_row_chosen_has_its_sign_and_a_tick_in_the_accent_and_the_others_no_tick() {
    let (_, laid, signs) = painted(&Viewing::default());
    let on = style(Part::MenuSign, States::NONE.with(State::Active)).color;
    let off = style(Part::MenuSign, States::NONE).color;
    assert_ne!(on, off);
    assert_eq!(signs.len(), 3);
    let item = style(Part::MenuItem, States::NONE).inset();
    let (left, top, wide, tall) = moved(laid.rows[0], (10, 20));
    let down = top + (tall - SIGN).cast_signed() / 2;
    assert_eq!(
        signs[0],
        Signs {
            sign: (left + item.left.cast_signed(), down, SIGN, SIGN),
            tick: Some((
                left + (wide - item.right - SIGN).cast_signed(),
                down,
                SIGN,
                SIGN
            )),
            color: on,
        }
    );
    assert_eq!((signs[1].tick, signs[1].color), (None, off));
    // On the row the keyboard is on, in its colour, on the accent.
    let (_, _, signs) = painted(&Viewing::keyed_on(0));
    let keyed = States::NONE.with(State::Focused).with(State::Active);
    assert_eq!(signs[0].color, style(Part::MenuSign, keyed).color);
}

#[test]
fn a_screen_reader_is_told_the_menu_its_rows_the_one_chosen_and_the_keyboards() {
    let mut viewing = Viewing::default();
    assert_eq!(
        told(&MODEL, &viewing),
        Told {
            role: "menu",
            heading: "View",
            entries: ENTRIES.to_vec(),
            keyboard: None,
        }
    );
    viewing.point(Some(1));
    assert_eq!(told(&MODEL, &viewing).keyboard, None, "the pointer's");
    viewing.key(Key::Down, &ENTRIES);
    assert_eq!(told(&MODEL, &viewing).keyboard, Some("Show as tables"));
    viewing.lit = Some(7);
    assert_eq!(told(&MODEL, &viewing).keyboard, None, "past them");
}

const MODEL_DISABLED: Model<'static> = Model {
    heading: "View",
    entries: &DISABLED,
};

#[test]
fn the_keyboard_passes_a_row_that_takes_nothing_and_lands_on_none() {
    let mut viewing = Viewing::keyed_on(0);
    let mut press = |key| (viewing.key(key, &DISABLED), viewing.lit);
    assert_eq!(press(Key::Down), (Keyed::Taken, Some(2)), "over Grid");
    assert_eq!(press(Key::Up), (Keyed::Taken, Some(0)), "back over it");
    assert_eq!(press(Key::End), (Keyed::Taken, Some(2)));
    assert_eq!(press(Key::Home), (Keyed::Taken, Some(0)));
    // At an end that takes nothing, the nearest that does.
    let last = [ENTRIES[0], ENTRIES[1], DISABLED[1]];
    let mut viewing = Viewing::keyed_on(0);
    assert_eq!(viewing.key(Key::End, &last), Keyed::Taken);
    assert_eq!(viewing.lit, Some(1));
    assert_eq!(viewing.key(Key::Down, &last), Keyed::Taken);
    assert_eq!(viewing.lit, Some(1), "nothing past it takes a key");
    let first = [DISABLED[1], ENTRIES[0], ENTRIES[2]];
    let mut viewing = Viewing::default();
    assert_eq!(viewing.key(Key::Home, &first), Keyed::Taken);
    assert_eq!(viewing.lit, Some(1));
    assert_eq!(viewing.key(Key::Up, &first), Keyed::Taken);
    assert_eq!(viewing.lit, Some(1), "nothing before it takes a key");
    // Opened on one that takes nothing, the arrows go on to the nearest
    // that does, past it or, where none is, before it.
    let mut viewing = Viewing::keyed_on(0);
    assert_eq!(viewing.key(Key::Up, &first), Keyed::Taken);
    assert_eq!(viewing.lit, Some(1));
    let mut viewing = Viewing::keyed_on(2);
    assert_eq!(viewing.key(Key::Down, &last), Keyed::Taken);
    assert_eq!(viewing.lit, Some(1));
    // Lit where it was opened, on one that takes nothing, Enter chooses
    // nothing; and where none takes anything, no key lights one.
    let mut viewing = Viewing::keyed_on(1);
    assert_eq!(viewing.key(Key::Choose, &DISABLED), Keyed::Taken);
    let none = [DISABLED[1], DISABLED[1]];
    let mut viewing = Viewing::default();
    assert_eq!(viewing.key(Key::Down, &none), Keyed::Taken);
    assert_eq!(viewing.lit, None);
}

#[test]
fn a_row_that_takes_nothing_is_no_place_for_the_pointer_and_is_drawn_dim_and_unlit() {
    let theme = Theme::default();
    let laid = lay_out(&mut Text::new(), &theme, &MODEL_DISABLED);
    let middle = |(left, top, wide, tall): Area| {
        (left + wide.cast_signed() / 2, top + tall.cast_signed() / 2)
    };
    assert_eq!(hit(&laid, middle(laid.rows[0])), Some(0));
    assert_eq!(hit(&laid, middle(laid.rows[1])), None, "as the heading is");
    // Lit by the keyboard where it was opened, it is drawn as no row lit:
    // on the menu's own ground, its words and sign dim.
    let (canvas, laid, signs) = painted_of(&MODEL_DISABLED, &Viewing::keyed_on(1));
    let mut solid = style(Part::Menu, States::NONE).background;
    solid.alpha = u8::MAX;
    let (left, top, _, tall) = moved(laid.rows[1], (10, 20));
    assert_eq!(
        at(&canvas, (left + 4, top + tall.cast_signed() / 2)),
        argb(solid)
    );
    let disabled = States::NONE.with(State::Disabled);
    let dim = style(Part::MenuItem, disabled).color;
    assert_ne!(dim, style(Part::MenuItem, States::NONE).color);
    assert_eq!(signs[1].color, style(Part::MenuSign, disabled).color);
    assert_ne!(signs[1].color, style(Part::MenuSign, States::NONE).color);
    let item = style(Part::MenuItem, States::NONE).inset();
    let (left, top, wide, tall) = moved(laid.rows[1], (10, 20));
    let words = (
        left + (item.left + SIGN + item.left).cast_signed(),
        top,
        wide / 2,
        tall,
    );
    let (wl, wt, ww, wh) = words;
    let inked_in = |ink: Color| {
        (wt..wt + wh.cast_signed())
            .flat_map(|y| (wl..wl + ww.cast_signed()).map(move |x| (x, y)))
            .filter(|&point| at(&canvas, point) == argb(ink))
            .count()
    };
    assert!(inked_in(dim) > 0, "its words dim");
    assert_eq!(inked_in(style(Part::MenuItem, States::NONE).color), 0);
}

#[test]
fn a_screen_reader_is_told_which_row_takes_nothing_and_why() {
    let told = told(&MODEL_DISABLED, &Viewing::default());
    assert_eq!(told.entries, DISABLED.to_vec());
    assert_eq!(told.entries[1].disabled, Some(WHY));
}

#[test]
fn a_row_that_takes_nothing_says_why_after_its_words_dim_so_that_it_is_not_told_by_colour_alone() {
    let theme = Theme::default();
    let mut text = Text::new();
    let font = theme.font(Part::MenuItem, States::NONE.with(State::Disabled));
    let item = style(Part::MenuItem, States::NONE).inset();
    // Wide enough for its words and why, a gap between them, as for the
    // rest: the sign and the tick, as far from the words as from the ends.
    let laid = lay_out(&mut text, &theme, &MODEL_DISABLED);
    let plain = lay_out(&mut text, &theme, &MODEL);
    let said = text.measure("Grid", font) + item.left + text.measure(WHY, font);
    let edges = style(Part::Menu, States::NONE).border.widths();
    let room = item.across() + 2 * (SIGN + item.left) + edges.left + edges.right;
    assert_eq!(laid.size.0, plain.size.0.max(said + room));
    assert!(laid.size.0 > plain.size.0, "wider for it");
    // Drawn after its words, in their dim colour, right of where "Grid"
    // ends, where nothing is drawn on a row that takes a press.
    let (canvas, laid, _) = painted_of(&MODEL_DISABLED, &Viewing::default());
    let (left, top, _, tall) = moved(laid.rows[1], (10, 20));
    let words = left + (item.left + SIGN + item.left).cast_signed();
    let after = words + (text.measure("Grid", font) + item.left).cast_signed();
    let dim = style(Part::MenuItem, States::NONE.with(State::Disabled)).color;
    let width = text.measure(WHY, font).cast_signed();
    let inked = (top..top + tall.cast_signed())
        .flat_map(|y| (after..after + width).map(move |x| (x, y)))
        .filter(|&point| at(&canvas, point) == argb(dim))
        .count();
    assert!(inked > 20, "said, dim: {inked}");
    let (plain, plain_laid, _) = painted_of(&MODEL, &Viewing::default());
    let (_, top, _, tall) = moved(plain_laid.rows[1], (10, 20));
    let ink = style(Part::MenuItem, States::NONE).color;
    let inked = (top..top + tall.cast_signed())
        .flat_map(|y| (after..after + width).map(move |x| (x, y)))
        .filter(|&point| at(&plain, point) == argb(ink))
        .count();
    assert_eq!(inked, 0, "nothing after Grid that takes a press");
}
