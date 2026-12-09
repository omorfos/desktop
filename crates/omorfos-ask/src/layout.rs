//! Where everything of the box is: laid out as every box that asks is
//! (ADR 92), within the theme's padding, what is asked, the lines under
//! it, the field in the band and the buttons at the bottom right, every
//! row as tall as its text in the theme's fonts, so that larger text is
//! not cut (ADR 119). Where the screen is too short for it, the note that
//! says how it is told from a fake goes first; if it is still too tall,
//! as much of it as there is room for is shown, and it scrolls as one.

use std::mem;

use omorfos_config::{Font, KeyNames, Part, State, States, Theme};
use omorfos_shell::shake::SHAKE;
use omorfos_ui::legend::{self, Said};
use omorfos_ui::{Area, Text};

use crate::prompt::{Asking, Button, Labels, label};

/// How wide the box is, in units of layout.
pub const WIDTH: u32 = 440;

/// The room between what is said and the field's label, and between the
/// label and the field.
const GAP: u32 = 6;
/// The room between the field and what is said under it.
const UNDER: u32 = 8;
/// The room between what is said under the field and the hairline of the
/// foot.
const OVER_FOOT: u32 = 3;
/// How far under the foot's hairline the buttons begin, where the hint is
/// beside them.
const HAIRLINE: u32 = 21;
/// The room above the buttons where the hint has a line of its own, and
/// between two of them, as in every box that asks.
const ABOVE: u32 = 16;
const BETWEEN: u32 = 8;
/// The room either side of the words of the button that switches.
const SWITCH_PADDING: u32 = 8;
/// How far from the edge of its window a control scrolled to is kept, for
/// the ring round it.
const CLEAR: u32 = 6;

/// How tall a row of text in `font` is: its line, and a little between it
/// and the next.
const fn row(font: &Font) -> u32 {
    font.line().saturating_add(2)
}

/// What the box says, wrapped to fit it in the theme's fonts, never cut
/// (ADR 119).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Lines {
    /// What the box says it is.
    pub heading: Vec<String>,
    /// What is asked for, as polkit says it.
    pub message: Vec<String>,
    /// The command polkit gave, broken anywhere.
    pub command: Vec<String>,
    /// What the user can check to tell the box from a fake; none where
    /// the screen is too short for it.
    pub note: Vec<String>,
    /// What the field is called.
    pub label: Vec<String>,
}

/// Where everything of the box is, within it, and how much of it its
/// screen has room for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Layout {
    /// What it says, as wrapped.
    pub lines: Lines,
    /// How large the box is, all of it.
    pub size: (u32, u32),
    /// Where each line of what it says it is is.
    pub heading: Vec<Area>,
    /// Where each line of what is asked for is.
    pub message: Vec<Area>,
    /// Where each line of the command is.
    pub command: Vec<Area>,
    /// Where each line of the note is.
    pub note: Vec<Area>,
    /// Where each line of the field's label is.
    pub label: Vec<Area>,
    /// Where the button is that switches to the next administrator, where
    /// polkit lists more than one.
    pub switch: Option<Area>,
    /// Where the field is that the secret is typed into.
    pub field: Area,
    /// Where the eye is, at the end of the field.
    pub eye: Area,
    /// Where what went wrong, and that Caps Lock is on, is said.
    pub under: Area,
    /// Where the foot is: its hairline, and the hint that Escape gives up.
    pub foot: Area,
    /// How far across the foot the hint's words may go.
    pub hint: u32,
    /// Where the button is that gives up.
    pub cancel: Area,
    /// Where the button is that goes on.
    pub go: Area,
    /// How tall a surface the compositor is asked for: the box with its
    /// note, whatever of it is then shown, so that what the compositor
    /// answers says how much room there is.
    pub asks: u32,
    /// How tall the surface is drawn.
    pub surface: u32,
    /// How much of the box's height is shown.
    pub window: u32,
    /// How far down the surface the box begins.
    pub down: i32,
}

/// Breaks `token` across characters so that every line fits in `room`,
/// taking at least one character on each line so nothing is ever cut.
fn break_word(text: &mut Text, token: &str, room: u32, font: &Font) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for ch in token.chars() {
        let mut next = line.clone();
        next.push(ch);
        if !line.is_empty() && text.measure(&next, font) > room {
            lines.push(mem::replace(&mut line, ch.to_string()));
        } else {
            line = next;
        }
    }
    lines.extend((!line.is_empty()).then_some(line));
    lines
}

/// Wraps `said` in `font` to fit within `room`, breaking on whitespace
/// where possible and across characters for any token wider than `room`,
/// so nothing is ever cut (ADR 119).
fn wrap_full(text: &mut Text, said: &str, room: u32, font: &Font) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in said.split_whitespace() {
        if !line.is_empty() {
            let longer = format!("{line} {word}");
            if text.measure(&longer, font) <= room {
                line = longer;
                continue;
            }
            lines.push(mem::take(&mut line));
        }
        // A word wider than the room goes on as many lines as it takes,
        // the last of them going on with the words after it.
        let mut broken = break_word(text, word, room, font);
        line = broken.pop().unwrap_or_default();
        lines.extend(broken);
    }
    lines.extend((!line.is_empty()).then_some(line));
    lines
}

/// What the hint at the foot says: Escape drawn as a key, or named, as
/// `key_names` has keys.
pub(crate) fn hint(labels: &Labels, key_names: KeyNames) -> Said {
    match key_names {
        KeyNames::Words => Said {
            before: labels.esc_hint_words.clone(),
            key: None,
            after: String::new(),
        },
        KeyNames::Signs => Said {
            before: labels.esc_hint.0.clone(),
            key: Some(legend::ESCAPE.0),
            after: labels.esc_hint.1.clone(),
        },
    }
}

/// `count` rows `tall` each, `room` across from `left`, from `top` down,
/// which is left under the last.
fn rows(top: &mut i32, (left, room): (i32, u32), tall: u32, count: usize) -> Vec<Area> {
    (0..count)
        .map(|_| {
            let area = (left, *top, room, tall);
            *top = top.saturating_add_unsigned(tall);
            area
        })
        .collect()
}

/// The tallest line of `part`'s words in any of its states: the box is
/// laid out once, and a part of it drawn in states a theme may write
/// larger, as with the keyboard on it, picked out or dim.
fn tallest(theme: &Theme, part: Part) -> u32 {
    most(|states| theme.font(part, states).line())
}

/// The most that `measure` says of any of the states a part of the box is
/// drawn in: with the keyboard on it or not, picked out or not, and dim,
/// while what was typed is checked, or not.
fn most(mut measure: impl FnMut(States) -> u32) -> u32 {
    let mut largest = 0;
    for drawn in 0..8_u8 {
        let states = States::NONE
            .when(State::Focused, drawn & 1 != 0)
            .when(State::Active, drawn & 2 != 0)
            .when(State::Disabled, drawn & 4 != 0);
        largest = largest.max(measure(states));
    }
    largest
}

/// The most that `wide` says of a button of the box in any of the states
/// it is drawn in, given how wide the words of `label` are in that state's
/// font: measured once for each font, as a theme seldom has more than one
/// and setting words is the slow part of laying the box out.
fn widest(
    text: &mut Text,
    theme: &Theme,
    label: &str,
    mut wide: impl FnMut(States, u32) -> u32,
) -> u32 {
    let mut measured: Vec<(&Font, u32)> = Vec::new();
    most(|states| {
        let font = theme.font(Part::PasswordButton, states);
        let known = measured.iter().find(|(seen, _)| *seen == font);
        let words = known.map_or_else(|| text.measure(label, font), |(_, words)| *words);
        measured.push((font, words));
        wide(states, words)
    })
}

/// How large a button of the box saying `label` is: as [`omorfos_ui::button_size`]
/// has it in whichever of its states it is largest in, and no less tall
/// than its words.
fn button(text: &mut Text, theme: &Theme, label: &str) -> (u32, u32) {
    let part = Part::PasswordButton;
    let wide = widest(text, theme, label, |states, words| {
        let style = theme.style(part, states);
        style.fit(words.saturating_add(style.inset().across()))
    });
    let tall = most(|states| theme.style(part, states).height);
    (wide, tall.max(tallest(theme, part).saturating_add(4)))
}

/// Where the foot and the two buttons are, from `top` down, within `left`
/// and `room` across of a box `wide` whose border is `sides` wide: the buttons at
/// the right, the one that goes on last, with the hint beside them where
/// there is room for it; on a line of its own over them where there is
/// not; and one button over the other where they do not fit side by side.
/// And how far across the hint may go, and where the box's padding begins
/// under them.
fn foot(
    text: &mut Text,
    (theme, key_names): (&Theme, KeyNames),
    asking: &Asking,
    (top, left, room, (wide, sides)): (i32, i32, u32, (u32, (u32, u32))),
) -> (Area, u32, [Area; 2], i32) {
    let (cancel_wide, tall) = button(text, theme, &asking.labels.cancel);
    let (go_wide, _) = button(text, theme, &asking.go);
    let right = left.saturating_add_unsigned(room);
    let across = wide.saturating_sub(sides.0 + sides.1);
    let said = hint(&asking.labels, key_names);
    let abreast = cancel_wide.saturating_add(BETWEEN).saturating_add(go_wide) <= room;
    let beside = room
        .saturating_sub(cancel_wide.saturating_add(go_wide))
        .saturating_sub(BETWEEN * 2);
    // How tall the hint's line is, how far across it its words may go, and
    // how far down from it the buttons begin.
    let (hint_tall, reach, down) = if abreast && legend::wide(text, theme, &said) <= beside {
        let hint_tall = (HAIRLINE + tall).max(legend::tall(theme, 0, 1));
        (hint_tall, beside, hint_tall - tall)
    } else {
        let inside = theme.style(Part::AboutLegend, States::NONE).inset();
        let within = across.saturating_sub(inside.across());
        let lines = legend::lines(text, theme, &said, within);
        let hint_tall = legend::tall(theme, 0, lines);
        (hint_tall, within, hint_tall + ABOVE)
    };
    let line = (sides.0.cast_signed(), top, across, hint_tall);
    let buttons = top.saturating_add_unsigned(down);
    if abreast {
        let go = (right - go_wide.cast_signed(), buttons, go_wide, tall);
        let cancel_left = go.0 - (BETWEEN + cancel_wide).cast_signed();
        let cancel = (cancel_left, buttons, cancel_wide, tall);
        let end = buttons.saturating_add_unsigned(tall);
        return (line, reach, [cancel, go], end);
    }
    let cancel = (left, buttons, room, tall);
    let under = buttons.saturating_add_unsigned(tall + BETWEEN);
    let go = (left, under, room, tall);
    let end = under.saturating_add_unsigned(tall);
    (line, reach, [cancel, go], end)
}

/// Lays the box out whole, `wide` across, with the note or without it.
fn laid(
    text: &mut Text,
    look: (&Theme, KeyNames),
    asking: &Asking,
    (wide, noted): (u32, bool),
) -> Layout {
    let theme = look.0;
    let whole = theme.style(Part::Password, States::NONE);
    let inset = whole.inset();
    let room = wide.saturating_sub(inset.across());
    let left = inset.left.cast_signed();
    let right = left.saturating_add_unsigned(room);
    let across = (left, room);
    let head = theme.font(Part::Password, States::NONE);
    let detail = theme.font(Part::PasswordDetail, States::NONE);
    let mono = theme.monospace_font(Part::PasswordDetail, States::NONE);
    // The button that switches, where polkit lists more than one who may
    // answer: as wide as its words, and no wider than half the box.
    let switch_tall = tallest(theme, Part::PasswordButton).saturating_add(6);
    let switch_wide = asking.account.has_others().then(|| {
        let words = widest(text, theme, &asking.labels.switch_user, |_, words| words);
        (words + SWITCH_PADDING * 2).min(room / 2)
    });
    let label_room = switch_wide.map_or(room, |wide| room.saturating_sub(wide + BETWEEN));
    let note = if noted {
        asking.labels.note.as_str()
    } else {
        ""
    };
    let command = asking.command.as_deref().unwrap_or_default();
    let lines = Lines {
        heading: wrap_full(text, &asking.heading, room, head),
        message: wrap_full(text, &asking.message, room, detail),
        command: break_word(text, command, room, &mono),
        note: wrap_full(text, note, room, detail),
        label: wrap_full(
            text,
            &label(&asking.question, &asking.labels),
            label_room,
            detail,
        ),
    };

    let mut top = inset.top.cast_signed();
    let heading_row = head.line().saturating_add(8);
    let heading = rows(&mut top, across, heading_row, lines.heading.len());
    // A line is kept for what is asked though nothing is, and for the
    // label before PAM has asked, so that the box does not grow as it does.
    let said_from = top;
    let message = rows(&mut top, across, row(detail), lines.message.len());
    top = top.max(said_from.saturating_add_unsigned(row(detail)));
    let command = rows(&mut top, across, row(&mono), lines.command.len());
    let note = rows(&mut top, across, row(detail), lines.note.len());
    top = top.saturating_add_unsigned(GAP);

    // The label, its first line in the middle of the button that switches,
    // at its left, whether there is one or not, so that the field is where
    // it is either way; and under them whichever is taller.
    let switch = switch_wide.map(|wide| (right - wide.cast_signed(), top, wide, switch_tall));
    let centred = switch_tall.saturating_sub(row(detail)) / 2;
    let mut label_top = top.saturating_add_unsigned(centred);
    let labelled = (left, label_room);
    let label = rows(&mut label_top, labelled, row(detail), lines.label.len());
    top = label_top
        .max(top.saturating_add_unsigned(switch_tall.max(row(detail))))
        .saturating_add_unsigned(GAP);

    let field_tall = tallest(theme, Part::PasswordInput).saturating_add(14);
    let field = (left, top, room, field_tall);
    let eye_side = field_tall.saturating_sub(8);
    let eye = (
        right - 6 - eye_side.cast_signed(),
        top + 4,
        eye_side,
        eye_side,
    );
    top = top.saturating_add_unsigned(field_tall + UNDER);
    let under = (left, top, room, row(detail));
    top = top.saturating_add_unsigned(row(detail) + OVER_FOOT);

    let sides = (whole.border.left.width, whole.border.right.width);
    let within = (top, left, room, (wide, sides));
    let (foot, hint, [cancel, go], end) = foot(text, look, asking, within);
    let height = end.unsigned_abs().saturating_add(inset.bottom);
    Layout {
        lines,
        size: (wide, height),
        heading,
        message,
        command,
        note,
        label,
        switch,
        field,
        eye,
        under,
        foot,
        hint,
        cancel,
        go,
        asks: height,
        surface: height,
        window: height,
        down: 0,
    }
}

impl Layout {
    /// Lays out the box that asks what `asking` says, in `look`'s theme
    /// and as it has keys named, on a screen with `available` units of
    /// height for it, where that is known: whole where there is room for
    /// it; else without its note; and, if that is still too tall, as much
    /// of it as there is room for, to be scrolled (ADR 119).
    #[must_use]
    pub fn of(
        text: &mut Text,
        look: (&Theme, KeyNames),
        asking: &Asking,
        available: Option<u32>,
    ) -> Self {
        Self::within(text, look, asking, (None, available))
    }

    /// Lays the box out as [`Layout::of`] does, on a screen with room for
    /// a surface `available.0` units across and `available.1` down, where
    /// each is known. Where its surface, the box and the room it shakes
    /// in, is wider than that, the box is as much narrower, and what it
    /// says is wrapped to it, so that nothing is cut across either.
    ///
    /// The note goes for the screen's sake alone: where the box and its
    /// note would be too tall without the command, which is the caller's
    /// to make as long as it likes. A command that makes it too tall
    /// makes it scroll, its note still in it.
    #[must_use]
    pub fn within(
        text: &mut Text,
        look: (&Theme, KeyNames),
        asking: &Asking,
        available: (Option<u32>, Option<u32>),
    ) -> Self {
        let shakes = 2 * SHAKE.unsigned_abs();
        let wide = available
            .0
            .map_or(WIDTH, |across| across.saturating_sub(shakes).min(WIDTH));
        let whole = laid(text, look, asking, (wide, true));
        let Some(room) = available.1.filter(|room| *room < whole.size.1) else {
            return whole;
        };
        let commanded: u32 = whole.command.iter().map(|row| row.3).sum();
        let asks = whole.size.1;
        let fitted = if room < asks.saturating_sub(commanded) {
            laid(text, look, asking, (wide, false))
        } else {
            whole
        };
        let window = fitted.size.1.min(room);
        Self {
            asks,
            surface: room,
            window,
            down: ((room - window) / 2).cast_signed(),
            ..fitted
        }
    }

    /// How large the surface is, in units of layout: as much of the box as
    /// is shown, and the room it shakes in.
    #[must_use]
    pub const fn surface(&self) -> (u32, u32) {
        (self.size.0 + 2 * SHAKE.unsigned_abs(), self.surface)
    }

    /// How much of the box is past its window, to be scrolled to.
    #[must_use]
    pub const fn hidden(&self) -> u32 {
        self.size.1.saturating_sub(self.window)
    }

    /// Where `button` is, if the box has it.
    #[must_use]
    pub const fn place(&self, button: Button) -> Option<Area> {
        match button {
            Button::Switch => self.switch,
            Button::Show => Some(self.eye),
            Button::Cancel => Some(self.cancel),
            Button::Go => Some(self.go),
        }
    }

    /// The button at a place on the box, if there is one.
    #[must_use]
    pub fn button_at(&self, (x, y): (i32, i32)) -> Option<Button> {
        let inside = |(left, top, width, height): Area| {
            let (right, bottom) = (left + width.cast_signed(), top + height.cast_signed());
            (left..right).contains(&x) && (top..bottom).contains(&y)
        };
        [Button::Switch, Button::Show, Button::Cancel, Button::Go]
            .into_iter()
            .find(|button| self.place(*button).is_some_and(inside))
    }

    /// Where on the surface, at rest, `area` of the box is once the box is
    /// scrolled `scrolled` units down.
    #[must_use]
    pub const fn on_surface(&self, (left, top, across, down): Area, scrolled: u32) -> Area {
        (
            left + SHAKE,
            top + self.down - scrolled.cast_signed(),
            across,
            down,
        )
    }

    /// The button at a place on the surface, at rest, the box scrolled
    /// `scrolled` units down: none past either end of the box's window,
    /// where what is scrolled out of sight is not to be pressed.
    #[must_use]
    pub fn pointed(&self, (x, y): (i32, i32), scrolled: u32) -> Option<Button> {
        let down = y - self.down;
        (0..self.window.cast_signed())
            .contains(&down)
            .then(|| self.button_at((x - SHAKE, down + scrolled.cast_signed())))
            .flatten()
    }

    /// How far down the box is to be scrolled, from `scrolled`, for what
    /// is typed to be seen: the field, and with it the line under it,
    /// which says what went wrong and that Caps Lock is on, where its
    /// window has room for both.
    #[must_use]
    pub fn typing(&self, scrolled: u32) -> u32 {
        let (left, top, across, _) = self.field;
        let foot = self.under.1.saturating_add_unsigned(self.under.3);
        let both = (left, top, across, (foot - top).unsigned_abs());
        self.showing(self.showing(scrolled, both), self.field)
    }

    /// How far down the box is to be scrolled, from `scrolled`, for `area`
    /// of it to be in its window, with room for the ring round it: no
    /// further than it has to go, and no further than there is to scroll.
    #[must_use]
    pub fn showing(&self, scrolled: u32, (_, top, _, tall): Area) -> u32 {
        let top = top.max(0).unsigned_abs();
        let (first, last) = (top.saturating_sub(CLEAR), top + tall + CLEAR);
        let to = if first < scrolled {
            first
        } else {
            scrolled.max(last.saturating_sub(self.window))
        };
        to.min(self.hidden())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::prompt::Account;
    use crate::prompt::tests::asking;

    const fn signs(theme: &Theme) -> (&Theme, KeyNames) {
        (theme, KeyNames::Signs)
    }

    /// The box asking what `asking` says under the built-in theme, on a
    /// screen with `available` units for it.
    fn built_in(asking: &Asking, available: Option<u32>) -> Layout {
        Layout::of(
            &mut Text::new(),
            signs(&Theme::default()),
            asking,
            available,
        )
    }

    const fn foot_of((_, top, _, tall): Area) -> i32 {
        top + tall.cast_signed()
    }

    #[test]
    fn every_row_is_within_the_padding_under_the_last_and_as_tall_as_its_text() {
        for size in [11, 22, 40] {
            let theme = Theme::parse(&format!("* {{ font-size: {size}pt; }}")).unwrap();
            let mut text = Text::new();
            let asked = Asking {
                command: Some("/usr/bin/true".to_owned()),
                account: Account::OwnAmongOthers,
                ..asking()
            };
            let laid = Layout::of(&mut text, signs(&theme), &asked, None);
            let inset = theme.style(Part::Password, States::NONE).inset();
            let font = |part| theme.font(part, States::NONE).line();
            let (detail, input) = (font(Part::PasswordDetail), font(Part::PasswordInput));
            let switch = laid.switch.unwrap();
            // From the top down, none over another, each inside the padding.
            let said = [&laid.heading, &laid.message, &laid.command, &laid.note];
            let mut rows: Vec<Area> = said.into_iter().flatten().copied().collect();
            let texts = rows.len() - laid.heading.len();
            rows.extend([switch, laid.field, laid.under, laid.cancel]);
            let right = (WIDTH - inset.right).cast_signed();
            let mut floor = inset.top.cast_signed();
            for row in &rows {
                assert!(row.1 >= floor, "{size}pt: {row:?} under {floor}");
                assert!(row.0 >= inset.left.cast_signed(), "{size}pt: {row:?}");
                assert!(row.0 + row.2.cast_signed() <= right, "{size}pt: {row:?}");
                floor = foot_of(*row);
            }
            assert!(texts >= 3, "what is asked, the command and the note");
            for row in laid.heading.iter().chain(&laid.label) {
                assert!(row.3 >= detail, "{size}pt: {row:?}");
            }
            for row in &rows[laid.heading.len()..][..texts] {
                assert!(row.3 >= detail, "{size}pt: {row:?}");
            }
            assert!(laid.heading[0].3 >= font(Part::Password));
            assert!(laid.field.3 >= input + 12, "{size}pt: its text, and room");
            assert!(laid.under.3 >= detail);
            let button = font(Part::PasswordButton);
            assert!(laid.cancel.3 >= button && laid.go.3 >= button);
            assert!(switch.3 >= button);
            // The label beside the button that switches, neither over the
            // other, and the field under both.
            for row in &laid.label {
                assert!(row.0 + row.2.cast_signed() <= switch.0, "{size}pt");
                assert!(row.1 >= switch.1 && foot_of(*row) <= laid.field.1);
            }
            assert_eq!(switch.0 + switch.2.cast_signed(), right, "at the right");
            // The eye in the field, at its end.
            let eye = laid.eye;
            assert!(eye.1 > laid.field.1 && foot_of(eye) < foot_of(laid.field));
            assert!(eye.0 + eye.2.cast_signed() < right);
            // The buttons last, the padding under them, and all of it shown.
            let end = foot_of(laid.cancel).max(foot_of(laid.go)).unsigned_abs();
            assert_eq!(laid.size, (WIDTH, end + inset.bottom));
            let tall = laid.size.1;
            assert_eq!(
                (laid.asks, laid.surface, laid.window, laid.down),
                (tall, tall, tall, 0)
            );
            assert_eq!(laid.hidden(), 0);
            assert_eq!(laid.surface(), (WIDTH + 2 * SHAKE.unsigned_abs(), tall));
        }
    }

    #[test]
    fn the_hint_is_beside_the_buttons_or_over_them_and_they_abreast_where_there_is_room() {
        let theme = Theme::default();
        let inset = theme.style(Part::Password, States::NONE).inset();
        let (left, right) = (
            inset.left.cast_signed(),
            (WIDTH - inset.right).cast_signed(),
        );
        // As it is: the hint beside the buttons, in the foot with them,
        // the one that goes on last, at the right.
        let beside = built_in(&asking(), None);
        let (cancel, go) = (beside.cancel, beside.go);
        assert_eq!(go.0 + go.2.cast_signed(), right);
        assert_eq!(cancel.0 + (cancel.2 + BETWEEN).cast_signed(), go.0);
        assert_eq!(cancel.1, go.1);
        assert_eq!(foot_of(beside.foot), foot_of(go), "in the foot");
        assert_eq!(beside.foot.1 + HAIRLINE.cast_signed(), go.1);
        assert_eq!(
            left + (beside.hint + BETWEEN).cast_signed(),
            cancel.0,
            "as far as the buttons"
        );
        let mut text = Text::new();
        let said = hint(&asking().labels, KeyNames::Signs);
        assert!(legend::wide(&mut text, &theme, &said) <= beside.hint);
        // A hint too long to be beside them has lines of its own over
        // them, as wide as the box's padding lets it be.
        let mut wordy = asking();
        wordy.labels.esc_hint.1 =
            " gives up on all of this and puts the whole of the box away again".to_owned();
        let over = built_in(&wordy, None);
        let said = hint(&wordy.labels, KeyNames::Signs);
        let lines = legend::lines(&mut text, &theme, &said, over.hint);
        assert_eq!(over.foot.3, legend::tall(&theme, 0, lines));
        assert_eq!(over.foot.1, beside.foot.1);
        assert_eq!(over.cancel.1, foot_of(over.foot) + ABOVE.cast_signed());
        assert_eq!(over.cancel.1, over.go.1, "abreast still");
        assert_eq!(over.go.0 + over.go.2.cast_signed(), right);
        assert!(over.hint > beside.hint);
        assert!(over.size.1 > beside.size.1);
        // Buttons too wide to stand abreast stand one over the other, the
        // one that goes on last, each as wide as the box's padding lets it.
        let long = Asking {
            go: "Authenticate as the administrator of this computer, now".to_owned(),
            ..asking()
        };
        let stacked = built_in(&long, None);
        let room = WIDTH - inset.across();
        assert_eq!((stacked.cancel.0, stacked.cancel.2), (left, room));
        assert_eq!((stacked.go.0, stacked.go.2), (left, room));
        assert_eq!(
            stacked.go.1,
            foot_of(stacked.cancel) + BETWEEN.cast_signed()
        );
        assert_eq!(
            stacked.size.1,
            foot_of(stacked.go).unsigned_abs() + inset.bottom
        );
        // And where keys are named, the hint is its words alone.
        let named = hint(&asking().labels, KeyNames::Words);
        assert_eq!(named.key, None);
        assert!(named.before.contains("Escape"), "{}", named.before);
    }

    #[test]
    fn on_a_short_screen_the_note_goes_first_and_then_the_box_scrolls() {
        let asked = asking();
        let whole = built_in(&asked, None);
        assert!(!whole.note.is_empty(), "its note, where there is room");
        let mut bare = asking();
        bare.labels.note = String::new();
        let bare = built_in(&bare, None).size.1;
        let tall = whole.size.1;
        assert!(bare < tall);
        // Room enough, or more: whole, as where nothing is known of it.
        assert_eq!(built_in(&asked, Some(tall)), whole);
        assert_eq!(built_in(&asked, Some(tall + 100)), whole);
        // A unit short: the note goes, and the box is in the middle of
        // what there is, all of it shown; the compositor is still asked
        // for the whole, so that it says when there is room again.
        let short = built_in(&asked, Some(tall - 1));
        assert!(short.note.is_empty() && short.lines.note.is_empty());
        assert_eq!(
            short.lines.message, whole.lines.message,
            "what is asked stays"
        );
        assert_eq!(short.size.1, bare);
        assert_eq!(
            (short.asks, short.surface, short.window),
            (tall, tall - 1, bare)
        );
        assert_eq!(short.down, ((tall - 1 - bare) / 2).cast_signed());
        assert_eq!(short.hidden(), 0);
        assert_eq!(short.surface().1, tall - 1);
        // Too short for that too: as much of it as there is room for, the
        // rest to be scrolled to.
        let shorter = built_in(&asked, Some(bare - 50));
        assert_eq!(shorter.lines.note, Vec::<String>::new());
        assert_eq!(shorter.size.1, bare);
        assert_eq!(
            (shorter.asks, shorter.surface, shorter.window, shorter.down),
            (tall, bare - 50, bare - 50, 0)
        );
        assert_eq!(shorter.hidden(), 50);
    }

    #[test]
    fn a_control_is_scrolled_to_no_further_than_it_has_to_go() {
        let whole = built_in(&asking(), None);
        let room = whole.size.1 - 150;
        let laid = built_in(&asking(), Some(room));
        let hidden = laid.hidden();
        assert!(hidden > 0 && laid.window == room);
        // In its window already, the box stays where it is.
        assert_eq!(laid.showing(0, laid.heading[0]), 0);
        let field = laid.field;
        let seen = foot_of(field).unsigned_abs() + CLEAR - room;
        assert_eq!(laid.showing(seen, field), seen);
        // Below it: down until it is in, with room for its ring.
        let go = laid.go;
        let down = foot_of(go).unsigned_abs() + CLEAR - room;
        assert!(down > 0 && down <= hidden);
        assert_eq!(laid.showing(0, go), down);
        // Above it: up until it is in, the same.
        let top = laid.heading[0].1.unsigned_abs() - CLEAR;
        assert_eq!(laid.showing(hidden, laid.heading[0]), top);
        // Never further than there is to scroll.
        assert_eq!(laid.showing(0, (0, 10_000, 10, 10)), hidden);
        assert_eq!(laid.showing(hidden, (0, -5, 10, 10)), 0);
        // And where on the surface it is then.
        assert_eq!(
            laid.on_surface(go, down),
            (go.0 + SHAKE, go.1 - down.cast_signed(), go.2, go.3)
        );
        let centred = built_in(&asking(), Some(whole.size.1 - 1));
        assert!(centred.down > 0);
        assert_eq!(
            centred.on_surface(go, 0),
            (go.0 + SHAKE, centred.go.1 + centred.down, go.2, go.3)
        );
    }

    #[test]
    fn a_long_command_makes_the_box_scroll_but_does_not_take_its_note() {
        let plain = built_in(&asking(), None);
        assert!(!plain.note.is_empty(), "its note, where there is room");
        // Room for the box, its note and twenty rows of a command.
        let room = plain.size.1 + 400;
        let asked = Asking {
            command: Some(format!("/tmp/{}", "a".repeat(3000))),
            ..asking()
        };
        let laid = built_in(&asked, Some(room));
        assert!(laid.hidden() > 0, "longer than its screen");
        assert!(
            !laid.lines.note.is_empty(),
            "the screen's to take, not the caller's"
        );
        assert_eq!(laid.asks, laid.size.1, "asked for whole");
        // A unit less than the box and its note take without the command,
        // and it is the screen that is too short: the note goes.
        let short = built_in(&asked, Some(plain.size.1 - 1));
        assert_eq!(short.lines.note, Vec::<String>::new());
        assert_eq!(short.asks, laid.size.1, "asked for whole, its note with it");
    }

    #[test]
    fn a_place_past_the_window_of_a_scrolled_box_is_on_no_button() {
        let whole = built_in(&asking(), None);
        let room = whole.size.1 - 150;
        let laid = built_in(&asking(), Some(room));
        let (x, y, ..) = laid.on_surface(laid.go, 0);
        assert!(y + 2 >= room.cast_signed(), "Authenticate is past the foot");
        assert_eq!(laid.pointed((x + 4, y + 2), 0), None);
        let down = laid.showing(0, laid.go);
        let (x, y, ..) = laid.on_surface(laid.go, down);
        assert_eq!(laid.pointed((x + 4, y + 2), down), Some(Button::Go));
        // Nor over its top: the eye scrolled a unit past it is not there.
        let up = laid.showing(laid.hidden(), laid.eye);
        let (x, y, ..) = laid.on_surface(laid.eye, up);
        assert_eq!(laid.pointed((x + 2, y + 2), up), Some(Button::Show));
        let past = laid.eye.1.unsigned_abs() + 1;
        assert_eq!(laid.on_surface(laid.eye, past).1, -1);
        assert_eq!(laid.pointed((x + 2, -1), past), None);
        assert_eq!(laid.pointed((x + 2, 0), past), Some(Button::Show));
        // And a box in the middle of what there is, is pointed at there.
        let centred = built_in(&asking(), Some(whole.size.1 - 1));
        let (x, y, ..) = centred.on_surface(centred.go, 0);
        assert!(centred.down > 0);
        assert_eq!(centred.pointed((x + 4, y + 2), 0), Some(Button::Go));
        assert_eq!(centred.pointed((x + 4, y + 2 - centred.down), 0), None);
    }

    #[test]
    fn a_part_is_as_large_as_the_largest_of_the_states_it_is_drawn_in() {
        for (rule, part) in [
            ("dialog.password > input:focus", Part::PasswordInput),
            ("dialog.password > input:disabled", Part::PasswordInput),
            ("dialog.password > button:focus", Part::PasswordButton),
            ("dialog.password > button:default", Part::PasswordButton),
            ("dialog.password > button:disabled", Part::PasswordButton),
        ] {
            let theme = Theme::parse(&format!("{rule} {{ font-size: 22pt; }}")).unwrap();
            let mut text = Text::new();
            let several = Asking {
                account: Account::OwnAmongOthers,
                ..asking()
            };
            let laid = Layout::of(&mut text, signs(&theme), &several, None);
            let line = most(|states| theme.font(part, states).line());
            assert!(line > theme.font(part, States::NONE).line(), "{rule}");
            if part == Part::PasswordInput {
                assert!(laid.field.3 >= line + 12, "{rule}: {:?}", laid.field);
                assert!(laid.eye.3 < laid.field.3, "{rule}: the eye within it");
                continue;
            }
            // Each button as tall as its largest words, and as wide.
            let switch = laid.switch.unwrap();
            for (area, label) in [
                (laid.cancel, &several.labels.cancel),
                (laid.go, &several.go),
                (switch, &several.labels.switch_user),
            ] {
                let wide = most(|states| text.measure(label, theme.font(part, states)));
                assert!(area.3 >= line, "{rule}: {area:?}");
                assert!(area.2 >= wide, "{rule}: {area:?} for {wide}");
            }
        }
    }

    #[test]
    fn a_box_wider_than_its_screen_is_as_wide_as_the_screen_and_cuts_nothing_across() {
        let theme = Theme::default();
        let mut text = Text::new();
        let shake = 2 * SHAKE.unsigned_abs();
        let asked = Asking {
            command: Some(format!("/usr/bin/{}", "tool".repeat(30))),
            account: Account::OwnAmongOthers,
            ..asking()
        };
        // Room across for it, or more, or none said: as wide as it is.
        let whole = Layout::of(&mut text, signs(&theme), &asked, None);
        assert_eq!(whole.size.0, WIDTH);
        for wide in [WIDTH + shake, WIDTH + shake + 100] {
            let roomy = Layout::within(&mut text, signs(&theme), &asked, (Some(wide), None));
            assert_eq!(roomy, whole);
        }
        // A screen 1366 across at a scale of four has 341 units.
        let narrow = Layout::within(&mut text, signs(&theme), &asked, (Some(341), None));
        assert_eq!(narrow.size.0, 341 - shake, "with the room it shakes in");
        assert_eq!(narrow.surface().0, 341);
        let inset = theme.style(Part::Password, States::NONE).inset();
        let (left, right) = (
            inset.left.cast_signed(),
            (narrow.size.0 - inset.right).cast_signed(),
        );
        let room = narrow.size.0 - inset.across();
        // Everything of it within its padding.
        let said = [
            &narrow.heading,
            &narrow.message,
            &narrow.command,
            &narrow.note,
            &narrow.label,
        ];
        let rows = said.into_iter().flatten().copied();
        let parts = [
            narrow.switch.unwrap(),
            narrow.field,
            narrow.eye,
            narrow.under,
            narrow.cancel,
            narrow.go,
        ];
        for area in rows.chain(parts) {
            assert!(area.0 >= left, "{area:?}");
            assert!(area.0 + area.2.cast_signed() <= right, "{area:?}");
        }
        assert!(narrow.foot.0 + narrow.foot.2.cast_signed() <= narrow.size.0.cast_signed());
        assert!(narrow.hint <= room);
        // And every line of what it says wrapped to that, none cut.
        let detail = theme.font(Part::PasswordDetail, States::NONE);
        let mono = theme.monospace_font(Part::PasswordDetail, States::NONE);
        assert!(narrow.lines.command.len() > whole.lines.command.len());
        assert_eq!(
            narrow.lines.command.concat(),
            asked.command.clone().unwrap()
        );
        for line in &narrow.lines.command {
            assert!(text.measure(line, &mono) <= room, "{line}");
        }
        assert_eq!(narrow.lines.message.join(" "), asked.message);
        for line in narrow.lines.message.iter().chain(&narrow.lines.note) {
            assert!(text.measure(line, detail) <= room, "{line}");
        }
        assert!(narrow.size.1 > whole.size.1, "taller for it");
        // Short as well: what the compositor is asked for is still as
        // wide as the box would be, and as tall as it is at this width.
        let short = Layout::within(&mut text, signs(&theme), &asked, (Some(341), Some(192)));
        assert_eq!(short.surface(), (341, 192));
        assert_eq!(short.asks, narrow.size.1);
        assert!(short.hidden() > 0);
    }

    #[test]
    fn typing_shows_the_field_and_the_line_under_it_where_both_fit() {
        let whole = built_in(&asking(), None);
        let room = whole.size.1 - 150;
        let laid = built_in(&asking(), Some(room));
        let hidden = laid.hidden();
        // From the end, up to the field; from the top, as far as shows
        // what is said under it, an error or that Caps Lock is on.
        assert_eq!(laid.typing(hidden), laid.showing(hidden, laid.field));
        let under = foot_of(laid.under).unsigned_abs() + CLEAR;
        assert!(under > room, "the line under the field is past the foot");
        assert_eq!(laid.typing(0), under - room);
        assert!(laid.typing(0) > laid.showing(0, laid.field));
        // In a window too short for both, the field.
        let tiny = laid.field.3 + CLEAR * 2;
        let slit = built_in(&asking(), Some(tiny));
        assert_eq!(slit.typing(0), slit.showing(0, slit.field));
    }

    #[test]
    fn each_button_is_where_it_is_laid_and_nowhere_else() {
        let several = Asking {
            account: Account::OwnAmongOthers,
            ..asking()
        };
        let laid = built_in(&several, None);
        let buttons = [Button::Switch, Button::Show, Button::Cancel, Button::Go];
        for button in buttons {
            let (left, top, across, down) = laid.place(button).unwrap();
            let (right, foot) = (left + across.cast_signed(), top + down.cast_signed());
            assert_eq!(laid.button_at((left, top)), Some(button));
            assert_eq!(laid.button_at((right - 1, foot - 1)), Some(button));
            assert_ne!(laid.button_at((right, foot - 1)), Some(button));
            assert_ne!(laid.button_at((left, foot)), Some(button));
            assert_ne!(laid.button_at((left - 1, top)), Some(button));
            assert_ne!(laid.button_at((left, top - 1)), Some(button));
        }
        let field = laid.field;
        assert_eq!(
            laid.button_at((field.0 + 5, field.1 + 5)),
            None,
            "the field"
        );
        assert_eq!(laid.button_at((field.0, laid.cancel.1 + 6)), None);
        // One alone who may answer has no button to switch.
        let alone = built_in(&asking(), None);
        assert_eq!(alone.place(Button::Switch), None);
        let (left, top, ..) = laid.switch.unwrap();
        assert_eq!(alone.button_at((left + 2, top + 2)), None);
    }

    #[test]
    fn a_line_is_kept_for_what_is_asked_and_for_the_label_before_they_are_said() {
        let said = built_in(&asking(), None);
        assert_eq!((said.message.len(), said.label.len()), (1, 1));
        let unsaid = Asking {
            message: String::new(),
            question: String::new(),
            ..asking()
        };
        let unsaid = built_in(&unsaid, None);
        assert!(unsaid.message.is_empty() && unsaid.label.is_empty());
        assert_eq!(unsaid.field, said.field);
        assert_eq!(unsaid.size, said.size);
        // Nor is the field elsewhere where there is a button to switch.
        let several = Asking {
            account: Account::OwnAmongOthers,
            ..asking()
        };
        let several = built_in(&several, None);
        assert_eq!((several.field, several.size), (said.field, said.size));
        let switch = several.switch.unwrap();
        assert!(switch.1 + switch.3.cast_signed() <= several.field.1);
        // A word wider than the box goes on as many lines as it takes, and
        // the words after it go on from its last.
        let theme = Theme::default();
        let mut text = Text::new();
        let font = theme.font(Part::PasswordDetail, States::NONE);
        let long = "w".repeat(120);
        let lines = wrap_full(&mut text, &format!("see {long} run"), 300, font);
        assert!(lines.len() > 2, "{lines:?}");
        assert_eq!(lines[0], "see");
        assert!(lines.iter().all(|line| text.measure(line, font) <= 300));
        assert_eq!(lines.join("").replace(' ', ""), format!("see{long}run"));
        assert!(lines[lines.len() - 1].ends_with(" run"), "{lines:?}");
    }
}
