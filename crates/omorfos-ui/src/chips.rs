//! A row of chips, which choose one of a few, as the task manager's views
//! (ADR 138, DESIGN.md): pills side by side, the one chosen filled, the row
//! one stop of Tab. It is laid out, pointed at and painted here, as a table
//! is, with no Wayland in it: its caller keeps a [`Viewing`], hands it the
//! keys, asks [`hit`] which chip the pointer is on, and paints what that
//! comes to.
//!
//! The theme's `chips > chip` says how each looks. Its words are its
//! caller's, in the caller's language, and so are the signs that may lead
//! them: a row laid out with room for a sign before each chip's words
//! says where each goes, and in what colour, for its caller to draw, as
//! the crate of the signs is built on this one. The one chosen is told by more than
//! its colour: it is filled where the others are edged, and its words are
//! heavier. Left and Right walk the keyboard along the row, Home and End to
//! its ends, and Enter or Space choose the chip it is on; a press chooses
//! as it is let go, which its caller sees to (ADR 113). Nothing of it
//! moves by itself. What a screen reader is to be told is a plain value,
//! [`told`], until how it is told is decided (ADR 138).

use omorfos_config::{Color, Part, State, States, Theme};

use crate::{Area, Canvas, Text, button, button_look, inset};

/// The shape the pointer takes over a chip: the arrow, as over a button
/// (DESIGN.md, "The pointer").
pub const POINTING: crate::Pointing = crate::Pointing::Arrow;

/// The room between two chips, in units of layout: room for the ring of
/// the one the keyboard is on, which stands 4 out from it, and as much
/// again.
pub const GAP: u32 = 8;

/// Where each chip of a row stands, and how large the row is.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Laid {
    /// Each chip's box, in the order of their labels.
    pub chips: Vec<Area>,
    /// How large the row is, from the left of the first to the right of
    /// the last.
    pub size: (u32, u32),
    /// The room before each chip's words for a sign its caller draws
    /// there, as [`leads`] says where; nothing where the chips have none.
    pub lead: u32,
}

/// Lays out a row of chips saying `labels`, from `(left, top)`: each as
/// wide as its words and the theme's padding, and as tall as the theme
/// says, in the state it is widest in, so that nothing moves as one is
/// chosen; [`GAP`] between each two.
#[must_use]
pub fn lay_out(text: &mut Text, theme: &Theme, labels: &[&str], at: (i32, i32)) -> Laid {
    lay_out_led(text, theme, (labels, 0), at)
}

/// Lays out a row of chips saying `labels`, as [`lay_out`] does, each with
/// room `lead` wide before its words for a sign: a sign's size and the room
/// between an icon and its label (DESIGN.md).
#[must_use]
pub fn lay_out_led(
    text: &mut Text,
    theme: &Theme,
    (labels, lead): (&[&str], u32),
    (left, top): (i32, i32),
) -> Laid {
    let mut chips = Vec::with_capacity(labels.len());
    let mut across = 0_u32;
    let mut tall = 0;
    for label in labels {
        let wide = theme.most(|states| chip_size(text, theme, (label, lead), states).0);
        let high = theme.most(|states| theme.style(Part::Chip, states).height);
        if !chips.is_empty() {
            across = across.saturating_add(GAP);
        }
        let from = left.saturating_add_unsigned(across);
        chips.push((from, top, wide, high));
        across = across.saturating_add(wide);
        tall = tall.max(high);
    }
    Laid {
        chips,
        size: (across, tall),
        lead,
    }
}

/// How large a chip saying `label`, with room `lead` before it, is in
/// `states`.
fn chip_size(
    text: &mut Text,
    theme: &Theme,
    (label, lead): (&str, u32),
    states: States,
) -> (u32, u32) {
    let style = theme.style(Part::Chip, states);
    let font = theme.font(Part::Chip, states);
    let wide = text
        .measure(label, font)
        .saturating_add(style.inset().across())
        .saturating_add(lead);
    (style.fit(wide), style.height)
}

/// A key a row of chips answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The arrow left.
    Left,
    /// The arrow right.
    Right,
    /// Home.
    Home,
    /// End.
    End,
    /// Enter or Space, which choose.
    Choose,
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// The row took it, whether or not anything moved.
    Taken,
    /// It chose the chip at this place among them.
    Chose(usize),
    /// It is nothing to the row: the caller's.
    Passed,
}

/// What a row of chips is showing, which its caller keeps from one frame
/// to the next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewing {
    /// The chip chosen, by its place among them.
    pub chosen: usize,
    /// The chip the keyboard is on, by its place among them.
    pub keyboard: usize,
    /// Whether the row has the keyboard, so that the chip it is on is
    /// ringed.
    pub focused: bool,
    /// The chip the pointer is on, as [`hit`] says.
    pub pointer: Option<usize>,
}

impl Viewing {
    /// Answers `key` in a row of `count` chips: Left and Right move the
    /// keyboard to the chip before or after, no further than the ends,
    /// Home and End to the ends; Enter or Space choose the chip it is on.
    /// With no chips, every key is the caller's.
    pub fn key(&mut self, key: Key, count: usize) -> Keyed {
        let Some(last) = count.checked_sub(1) else {
            return Keyed::Passed;
        };
        let at = self.keyboard.min(last);
        self.keyboard = match key {
            Key::Left => at.saturating_sub(1),
            Key::Right => at.saturating_add(1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Choose => {
                self.choose(at);
                return Keyed::Chose(at);
            }
        };
        Keyed::Taken
    }

    /// Chooses the chip at `place`, as a press let go on it does, and puts
    /// the keyboard on it.
    pub const fn choose(&mut self, place: usize) {
        self.chosen = place;
        self.keyboard = place;
    }
}

/// The chip of a row laid out as `laid` that the point `(x, y)` is on,
/// by its place among them; none between them or off the row.
#[must_use]
pub fn hit(laid: &Laid, (x, y): (i32, i32)) -> Option<usize> {
    let within = |at: i32, from: i32, length: u32| {
        i64::from(at) >= i64::from(from) && i64::from(at) < i64::from(from) + i64::from(length)
    };
    laid.chips
        .iter()
        .position(|&(left, top, wide, tall)| within(x, left, wide) && within(y, top, tall))
}

/// The states the chip at `place` is in, as `viewing` says.
fn states(place: usize, viewing: &Viewing) -> States {
    States::NONE
        .when(State::Active, place == viewing.chosen)
        .when(State::Hovered, viewing.pointer == Some(place))
        .when(State::Focused, viewing.focused && viewing.keyboard == place)
}

/// Where the room for a sign is in the chip at `area` saying `label`, in
/// `states`, with room `lead` before its words: at the left of the sign
/// and the words together in the middle of the chip, as tall as the chip.
fn lead_of(
    text: &mut Text,
    theme: &Theme,
    (label, area, lead): (&str, Area, u32),
    states: States,
) -> Area {
    let (style, font) = button_look(theme, Part::Chip, states);
    let (left, _, room, _) = inset(area, style.inset());
    let words = text.measure(label, font);
    let from = left.saturating_add_unsigned(room.saturating_sub(lead + words) / 2);
    (from, area.1, lead, area.3)
}

/// Paints a row of chips saying `labels`, laid out as `laid`, on `canvas`,
/// as `viewing` says: each a pill, the one chosen filled, the one under
/// the pointer as the theme has it hovered, and the one the keyboard is
/// on ringed while the row has it; and where they are laid out with room
/// for a sign, their words after it, the room left for their caller.
pub fn paint(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    (labels, laid): (&[&str], &Laid),
    viewing: &Viewing,
) {
    for (place, (label, area)) in labels.iter().zip(&laid.chips).enumerate() {
        let states = states(place, viewing);
        let (style, font) = button_look(theme, Part::Chip, states);
        if laid.lead == 0 {
            button(canvas, text, (&style, font), (label, *area));
            continue;
        }
        canvas.draw_box(*area, &style);
        let (from, top, lead, tall) = lead_of(text, theme, (label, *area, laid.lead), states);
        let words = text.measure(label, font);
        let words = (from.saturating_add_unsigned(lead), top, words, tall);
        text.draw(canvas, label, words, style.color, font);
    }
}

/// Where the sign before each chip's words goes in a row laid out as
/// `laid` with room for one, and in what colour, that of the chip's words
/// in the state `viewing` has it in; nothing where it has no room for
/// signs.
#[must_use]
pub fn leads(
    text: &mut Text,
    theme: &Theme,
    (labels, laid): (&[&str], &Laid),
    viewing: &Viewing,
) -> Vec<(Area, Color)> {
    if laid.lead == 0 {
        return Vec::new();
    }
    let chips = labels.iter().zip(&laid.chips).enumerate();
    chips
        .map(|(place, (label, area))| {
            let states = states(place, viewing);
            let (style, _) = button_look(theme, Part::Chip, states);
            let lead = lead_of(text, theme, (label, *area, laid.lead), states);
            (lead, style.color)
        })
        .collect()
}

/// What a screen reader is to be told of a row of chips (ADR 138): that it
/// is a group of which one is chosen, each chip by its words and whether it
/// is the one, and the chip the keyboard is on while the row has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<'a> {
    /// What it is, as AT-SPI names it: a radio group, of which one is
    /// chosen at a time.
    pub role: &'static str,
    /// Each chip, by its words, and whether it is the one chosen.
    pub chips: Vec<(&'a str, bool)>,
    /// The chip the keyboard is on, where the row has it.
    pub keyboard: Option<&'a str>,
}

/// What a screen reader is to be told of a row of chips saying `labels`,
/// as `viewing` says.
#[must_use]
pub fn told<'a>(labels: &[&'a str], viewing: &Viewing) -> Told<'a> {
    let keyed = viewing.focused.then_some(viewing.keyboard);
    Told {
        role: "radio group",
        chips: labels
            .iter()
            .enumerate()
            .map(|(place, label)| (*label, place == viewing.chosen))
            .collect(),
        keyboard: keyed.and_then(|place| labels.get(place).copied()),
    }
}

#[cfg(test)]
mod tests {
    use omorfos_config::{Color, Part, State, States, Theme};

    use super::*;
    use crate::{Canvas, Scale, Text};

    const LABELS: [&str; 2] = ["Processes", "Resources"];

    fn argb(color: Color) -> u32 {
        u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
    }

    /// What the chips are drawn on: a window's ground.
    fn ground() -> Color {
        Theme::default().style(Part::Table, States::NONE).background
    }

    fn style(states: States) -> omorfos_config::Style {
        Theme::default().style(Part::Chip, states)
    }

    /// The chips laid out from `(20, 10)` and painted as `viewing` says on
    /// a window's ground 300 by 60.
    fn painted(viewing: &Viewing) -> (Canvas, Laid) {
        let theme = Theme::default();
        let mut text = Text::new();
        let laid = lay_out(&mut text, &theme, &LABELS, (20, 10));
        let mut canvas = Canvas::scaled(300, 60, Scale::ONE);
        canvas.fill((0, 0, 300, 60), ground());
        paint(&mut canvas, &mut text, &theme, (&LABELS, &laid), viewing);
        (canvas, laid)
    }

    /// The pixel `(x, y)` of `canvas`, the place given in units.
    fn at(canvas: &Canvas, (x, y): (i32, i32)) -> u32 {
        canvas.at(x.unsigned_abs(), y.unsigned_abs())
    }

    /// A point inside `area`'s padding, left of its words and clear of its
    /// rounded ends: what its ground is.
    fn inside((left, top, _, height): Area) -> (i32, i32) {
        (left + 9, top + height.cast_signed() / 2)
    }

    /// How many pixels in `area` are neither `one` nor `other`: its words.
    fn ink(canvas: &Canvas, (left, top, width, height): Area, one: u32, other: u32) -> usize {
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        (top..top + height)
            .flat_map(|y| (left..left + width).map(move |x| (x, y)))
            .filter(|&(x, y)| ![one, other].contains(&canvas.at(x, y)))
            .count()
    }

    #[test]
    fn chips_stand_side_by_side_as_wide_as_their_words_and_as_tall_as_the_theme_says() {
        let theme = Theme::default();
        let mut text = Text::new();
        let laid = lay_out(&mut text, &theme, &LABELS, (20, 10));
        let [first, second] = [laid.chips[0], laid.chips[1]];
        // As wide as the words of the heavier, chosen, state and the
        // padding, so that nothing moves as one is chosen.
        let bold = theme.font(Part::Chip, States::NONE.with(State::Active));
        for ((_, _, wide, tall), label) in [first, second].into_iter().zip(LABELS) {
            assert_eq!(tall, 32);
            assert!(wide >= text.measure(label, bold) + 24, "{label}");
        }
        assert_eq!((first.0, first.1), (20, 10));
        assert_eq!(second.0, 20 + first.2.cast_signed() + 8, "a gap between");
        assert_eq!(laid.size, (first.2 + 8 + second.2, 32));
        // Padded wider where chosen, as wide as that whichever is chosen:
        // its words measured as they are drawn there, heavier, which in
        // some fonts is narrower than they are otherwise.
        let wider = Theme::parse("chips > chip:checked { padding: 0 40px }").unwrap();
        let laid = lay_out(&mut text, &wider, &LABELS, (20, 10));
        let chosen = wider.font(Part::Chip, States::NONE.with(State::Active));
        assert!(laid.chips[0].2 >= text.measure(LABELS[0], chosen) + 80);
        // None, none.
        let none = lay_out(&mut text, &theme, &[], (0, 0));
        assert_eq!(none, Laid::default());
    }

    #[test]
    fn a_point_is_on_the_chip_it_is_inside_and_nothing_between_or_outside_them() {
        let theme = Theme::default();
        let mut text = Text::new();
        let laid = lay_out(&mut text, &theme, &LABELS, (20, 10));
        let (left, top, wide, tall) = laid.chips[0];
        let right = left + wide.cast_signed();
        assert_eq!(hit(&laid, (left, top)), Some(0));
        assert_eq!(
            hit(&laid, (right - 1, top + tall.cast_signed() - 1)),
            Some(0)
        );
        assert_eq!(hit(&laid, (right + 2, top + 10)), None, "between");
        assert_eq!(hit(&laid, inside(laid.chips[1])), Some(1));
        assert_eq!(hit(&laid, (left - 1, top + 10)), None);
        assert_eq!(hit(&laid, (left + 10, top - 1)), None);
        assert_eq!(hit(&laid, (left + 10, top + 32)), None);
    }

    #[test]
    fn the_arrows_walk_the_keyboard_along_the_row_and_enter_chooses_where_it_is() {
        let mut viewing = Viewing::default();
        let mut press = |key| (viewing.key(key, 3), viewing.keyboard, viewing.chosen);
        assert_eq!(press(Key::Right), (Keyed::Taken, 1, 0), "chooses nothing");
        assert_eq!(press(Key::Right), (Keyed::Taken, 2, 0));
        assert_eq!(press(Key::Right), (Keyed::Taken, 2, 0), "no further");
        assert_eq!(press(Key::Left), (Keyed::Taken, 1, 0));
        assert_eq!(press(Key::Choose), (Keyed::Chose(1), 1, 1));
        assert_eq!(press(Key::End), (Keyed::Taken, 2, 1));
        assert_eq!(press(Key::Home), (Keyed::Taken, 0, 1));
        assert_eq!(press(Key::Left), (Keyed::Taken, 0, 1), "no further");
        // A press let go on one chooses it, the keyboard with it.
        viewing.choose(2);
        assert_eq!((viewing.chosen, viewing.keyboard), (2, 2));
        // With no chips, nothing.
        let mut none = Viewing::default();
        for key in [Key::Left, Key::Right, Key::Home, Key::End, Key::Choose] {
            assert_eq!(none.key(key, 0), Keyed::Passed, "{key:?}");
        }
    }

    #[test]
    fn the_chip_chosen_is_filled_and_the_others_are_edged_on_the_ground() {
        let chosen = States::NONE.with(State::Active);
        let viewing = Viewing {
            chosen: 1,
            ..Viewing::default()
        };
        let (canvas, laid) = painted(&viewing);
        let [plain, filled] = [laid.chips[0], laid.chips[1]];
        assert_eq!(at(&canvas, inside(plain)), argb(ground()));
        assert_eq!(at(&canvas, inside(filled)), argb(style(chosen).background));
        // The one not chosen edged at the middle of its left side.
        let (left, top, _, tall) = plain;
        let edge = argb(style(States::NONE).border.left.color);
        assert_eq!(at(&canvas, (left, top + tall.cast_signed() / 2)), edge);
        // Each its words, in its own colour.
        let on_accent = argb(style(chosen).color);
        let raised = argb(style(chosen).background);
        assert!(ink(&canvas, filled, raised, on_accent) < ink(&canvas, filled, raised, raised));
        assert!(ink(&canvas, plain, argb(ground()), edge) > 0);
        // Nothing drawn round them.
        assert_eq!(at(&canvas, (left - 3, top + 10)), argb(ground()));
    }

    #[test]
    fn the_chip_under_the_pointer_is_drawn_hovered_and_the_keyboards_ringed_while_the_row_has_it() {
        let hovered = Viewing {
            pointer: Some(0),
            ..Viewing {
                chosen: 1,
                ..Viewing::default()
            }
        };
        let (canvas, laid) = painted(&hovered);
        let raised = style(States::NONE.with(State::Hovered)).background;
        assert_eq!(at(&canvas, inside(laid.chips[0])), argb(raised));
        // Ringed 2 out from its edge, 2 wide, on the keyboard's chip alone.
        let keyed = Viewing {
            focused: true,
            keyboard: 1,
            ..Viewing::default()
        };
        let (canvas, laid) = painted(&keyed);
        let ring = argb(style(States::NONE.with(State::Focused)).outline.color);
        let ringed = |canvas: &Canvas, (left, top, _, tall): Area| {
            at(canvas, (left - 3, top + tall.cast_signed() / 2)) == ring
        };
        assert!(ringed(&canvas, laid.chips[1]));
        assert!(!ringed(&canvas, laid.chips[0]));
        // Not while the row has not the keyboard.
        let away = Viewing {
            focused: false,
            ..keyed
        };
        let (canvas, laid) = painted(&away);
        assert!(!ringed(&canvas, laid.chips[1]));
    }

    #[test]
    fn chips_led_by_signs_are_wider_by_their_room_and_say_where_each_sign_goes_and_in_what_colour()
    {
        // Room of 20 before each chip's words, as a sign of 16 and the 4
        // between an icon and its label (DESIGN.md).
        let theme = Theme::default();
        let mut text = Text::new();
        let plain = lay_out(&mut text, &theme, &LABELS, (20, 10));
        let led = lay_out_led(&mut text, &theme, (&LABELS, 20), (20, 10));
        assert_eq!(plain.lead, 0);
        assert_eq!(led.lead, 20);
        for (one, other) in plain.chips.iter().zip(&led.chips) {
            assert_eq!(other.2, one.2 + 20, "wider by its room");
            assert_eq!(other.3, one.3);
        }
        assert_eq!(led.chips[1].0, 20 + led.chips[0].2.cast_signed() + 8);
        assert_eq!(led.size.0, plain.size.0 + 40);
        // Each sign before its words, both together in the middle of the
        // chip, in the colour of the chip's words: on the accent where it
        // is chosen.
        let viewing = Viewing {
            chosen: 1,
            ..Viewing::default()
        };
        let leads = leads(&mut text, &theme, (&LABELS, &led), &viewing);
        let chosen = States::NONE.with(State::Active);
        assert_eq!(leads.len(), 2);
        for (place, ((left, top, wide, tall), color)) in leads.iter().copied().enumerate() {
            let (chip_left, chip_top, chip_wide, chip_tall) = led.chips[place];
            let states = if place == 1 { chosen } else { States::NONE };
            assert_eq!(color, style(states).color, "{place}");
            let font = theme.font(Part::Chip, states);
            let words = text.measure(LABELS[place], font);
            let either = (chip_wide - 20 - words) / 2;
            assert_eq!(left, chip_left + either.cast_signed(), "{place}");
            assert_eq!((top, tall), (chip_top, chip_tall), "{place}");
            assert_eq!(wide, 20, "{place}");
        }
        // Painted, the room is left for the sign: no ink in it, the words
        // after it.
        let mut canvas = Canvas::scaled(400, 60, Scale::ONE);
        canvas.fill((0, 0, 400, 60), ground());
        paint(&mut canvas, &mut text, &theme, (&LABELS, &led), &viewing);
        let (left, top, _, tall) = leads[0].0;
        let room = (left, top + 4, 20, tall - 8);
        let edge = argb(style(States::NONE).border.left.color);
        assert_eq!(ink(&canvas, room, argb(ground()), edge), 0, "its room");
        let words = (left + 20, top + 4, 40, tall - 8);
        assert!(ink(&canvas, words, argb(ground()), edge) > 20, "its words");
        // With no room for a sign, none.
        assert_eq!(leads_of(&plain), []);
    }

    /// Where the signs of chips laid out as `laid` go, as nothing chosen.
    fn leads_of(laid: &Laid) -> Vec<(Area, Color)> {
        leads(
            &mut Text::new(),
            &Theme::default(),
            (&LABELS, laid),
            &Viewing::default(),
        )
    }

    #[test]
    fn a_screen_reader_is_told_each_chip_the_one_chosen_and_the_keyboards() {
        let mut viewing = Viewing {
            chosen: 1,
            ..Viewing::default()
        };
        assert_eq!(
            told(&LABELS, &viewing),
            Told {
                role: "radio group",
                chips: vec![("Processes", false), ("Resources", true)],
                keyboard: None,
            }
        );
        viewing.focused = true;
        assert_eq!(told(&LABELS, &viewing).keyboard, Some("Processes"));
        // A place past them is none.
        viewing.keyboard = 5;
        assert_eq!(told(&LABELS, &viewing).keyboard, None);
    }
}
