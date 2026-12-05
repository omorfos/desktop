//! The prompt: a box in the middle of the screen that asks for a secret,
//! on the overlay layer, with the keyboard. Started with the `ask` role,
//! it is sealed by the compositor: the session is dimmed behind it, and
//! nothing else sees a key while it is up.
//!
//! It says what is asked for, whose secret it wants, and has a field the
//! secret is typed into, shown as dots unless asked to be shown, and
//! buttons to show it, to give up and to go on. Enter goes on and Escape
//! gives up. It is drawn as the `question` parts of the theme.

use std::io;
use std::mem;
use std::os::fd::{AsFd, BorrowedFd};
use std::os::unix::net::UnixStream;
use std::time::Instant;

use omorfos_config::{Color, Font, KeyNames, Part, State, States, Store, Style, Theme};
use omorfos_i18n::{Value, Words};
use omorfos_shell::pasting::{Forms, Pasting};
use omorfos_shell::shake::{FRAME, SHAKE, SHAKING, shaken};
use omorfos_shell::sheet::Sheet;
use omorfos_shell::typing::{Key, Repeat, Typing};
use omorfos_shell::whole;
use omorfos_ui::{Answering, Area, Blink, Canvas, Scale, Text};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::ReadEventsGuard;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_data_device, wl_data_device_manager, wl_data_offer,
    wl_display, wl_keyboard, wl_pointer, wl_region, wl_registry, wl_seat, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use crate::Failure;

/// How large the box is, in units of layout.
pub const SIZE: (u32, u32) = (440, 260);

/// The room between the edge of the box and what is in it.
const MARGIN: i32 = 20;

/// Where the button is that switches to the next administrator polkit lists,
/// when there is more than one (ADR 119).
pub const SWITCH: Area = (MARGIN + 400 - 116, 94, 116, 24);

/// Where the field is that the secret is typed into.
pub const FIELD: Area = (MARGIN, 124, 400, 32);

/// Where the eye is, at the end of the field, that shows what is typed or
/// hides it again.
pub const EYE: Area = (MARGIN + 400 - 30, 128, 24, 24);

/// How large the surface is, in units of layout: the box, and the room it
/// shakes in.
pub const SURFACE: (u32, u32) = (SIZE.0 + 2 * SHAKE.unsigned_abs(), SIZE.1);
/// Where the button is that gives up.
pub const CANCEL: Area = (168, 208, 120, 32);
/// Where the button is that goes on.
pub const GO: Area = (300, 208, 120, 32);

/// The left button of a mouse, as Linux numbers it.
const LEFT_BUTTON: u32 = 0x110;

/// The longest secret taken in, in characters.
const LONGEST: usize = 1024;

/// Whose account is being asked for, and whether polkit offered other
/// administrators to switch to (ADR 119).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Account {
    /// The user at the keyboard (or no account, as for GnuPG), alone.
    #[default]
    Own,
    /// Someone other than the user at the keyboard, alone.
    Other,
    /// The user at the keyboard, with other administrators available.
    OwnAmongOthers,
    /// Someone other than the user at the keyboard, with others available.
    OtherAmongOthers,
}

impl Account {
    /// Builds an [`Account`] from whether the user is someone else (`other`)
    /// and whether polkit offered more than one administrator (`others`).
    #[must_use]
    pub const fn of(other: bool, others: bool) -> Self {
        match (other, others) {
            (false, false) => Self::Own,
            (true, false) => Self::Other,
            (false, true) => Self::OwnAmongOthers,
            (true, true) => Self::OtherAmongOthers,
        }
    }

    /// Whether the password asked for belongs to another account.
    #[must_use]
    pub const fn is_other(self) -> bool {
        matches!(self, Self::Other | Self::OtherAmongOthers)
    }

    /// Whether another administrator can be switched to.
    #[must_use]
    pub const fn has_others(self) -> bool {
        matches!(self, Self::OwnAmongOthers | Self::OtherAmongOthers)
    }
}

/// What the prompt asks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asking {
    /// What the box says it is, in words of ours alone.
    pub heading: String,
    /// What the button that goes on says, in words of ours alone.
    pub go: String,
    /// What is asked for, as polkit says it.
    pub message: String,
    /// The `program` detail polkit gives, such as the command `pkexec` runs,
    /// shown under `message` in the monospaced font, broken anywhere.
    pub command: Option<String>,
    /// Whose secret it is.
    pub user: String,
    /// Whether `user` is someone else and whether others may be chosen.
    pub account: Account,
    /// What is asked, as PAM says it: `Password: ` most often.
    pub question: String,
    /// Whether the answer may be shown as it is typed.
    pub open: bool,
    /// What went wrong, or something to know, said under the field.
    pub said: String,
    /// Whether `said` is an error (drawn in `--danger` after its sign) rather
    /// than neutral info.
    pub error: bool,
    /// Whether what was typed is being checked, and nothing more can be
    /// typed meanwhile.
    pub checking: bool,
    /// The box's own words, in the user's language: boxed, as the same for
    /// every box asked, and bulky beside what else is held for one.
    pub labels: Box<Labels>,
}

/// The box's own words, in the user's language (ADR 79): what the field
/// is where PAM asks for the password, what the eye beside it does, and
/// the button that gives up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Labels {
    /// What the field is, where PAM asks for the user's password.
    pub password: String,
    /// What pressing the eye does while what is typed is hidden.
    pub show: String,
    /// What pressing it does while it is shown.
    pub hide: String,
    /// What the button that gives up says.
    pub cancel: String,
    /// What says Caps Lock is on, while it is.
    pub caps_lock: String,
    /// What the user can check to tell this sealed box from a fake (ADR 119).
    pub note: String,
    /// What the foot's hint says before and after Escape, drawn as a key.
    pub esc_hint: (String, String),
    /// What the foot's hint says when keys are named in words.
    pub esc_hint_words: String,
    /// What the button that switches administrator says (ADR 119).
    pub switch_user: String,
}

impl Labels {
    /// The words `words` has for them, for `user`'s password (`other` when
    /// `user` is not the person at the keyboard).
    #[must_use]
    pub fn of(words: &Words, user: &str, other: bool) -> Self {
        let escape = omorfos_ui::legend::ESCAPE;
        let password_key = if other {
            "password-for-other"
        } else {
            "password-for"
        };
        Self {
            password: words.say(password_key, &[("user", Value::Words(user))]),
            show: words.say("show-password", &[]),
            hide: words.say("hide-password", &[]),
            cancel: words.say("cancel", &[]),
            caps_lock: words.say("caps-lock", &[]),
            note: words.say("real-note", &[]),
            esc_hint: words.say_around_key("esc-cancels"),
            esc_hint_words: words.say("esc-cancels", &[("key", Value::Words(escape.1))]),
            switch_user: words.say("switch-user", &[]),
        }
    }
}

/// What the user did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// Went on, with what they typed.
    Typed(String),
    /// Switched to the next administrator polkit listed.
    Switch,
    /// Gave up.
    Cancel,
}

/// A button, by what it does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Button {
    /// Switches to the next administrator polkit listed.
    Switch,
    /// Shows what is typed, or hides it again.
    Show,
    /// Gives up.
    Cancel,
    /// Goes on.
    Go,
}

/// Cancel, which gives up and where nothing is given, and Authenticate,
/// as the box is answered (ADR 111).
const CANCEL_AT: usize = 0;
const GO_AT: usize = 1;

/// Where `button` is among those that answer: Authenticate goes on, and
/// any other gives up.
const fn answered_by(button: Button) -> usize {
    match button {
        Button::Go => GO_AT,
        Button::Cancel | Button::Show | Button::Switch => CANCEL_AT,
    }
}

/// The button at a place on the box, if there is one.
#[must_use]
pub fn button_at((x, y): (i32, i32), lower: i32) -> Option<Button> {
    button_at_rows((x, y), (lower, lower))
}

/// The button at a place on the box when the body above the label grew by
/// `body` units and the whole section above the field grew by `total` units.
fn button_at_rows((x, y): (i32, i32), (body, total): (i32, i32)) -> Option<Button> {
    let inside = |(left, top, width, height): Area| {
        let (right, bottom) = (left + width.cast_signed(), top + height.cast_signed());
        (left..right).contains(&x) && (top..bottom).contains(&y)
    };
    [
        (below(SWITCH, body), Button::Switch),
        (below(EYE, total), Button::Show),
        (below(CANCEL, total), Button::Cancel),
        (below(GO, total), Button::Go),
    ]
    .into_iter()
    .find_map(|(area, button)| inside(area).then_some(button))
}

/// What the field is called: whose password it is, as `labels` says,
/// where PAM asks for one, and what PAM asks otherwise.
#[must_use]
pub fn label(question: &str, labels: &Labels) -> String {
    let question = question.trim().trim_end_matches(':').trim_end();
    if question.eq_ignore_ascii_case("password") {
        labels.password.clone()
    } else {
        question.to_owned()
    }
}

/// What the field shows of `typed`: itself if it may be shown, and a dot
/// for each character otherwise.
#[must_use]
pub fn shown(typed: &str, open: bool) -> String {
    if open {
        typed.to_owned()
    } else {
        "\u{2022}".repeat(typed.chars().count())
    }
}

/// What the tooltip over the eye says: what pressing it does, as
/// `labels` says it.
#[must_use]
pub fn eye_says(labels: &Labels, open: bool) -> &str {
    if open { &labels.hide } else { &labels.show }
}

/// Paints an anti-aliased shape in `area`, in `ink`, sampling each pixel in
/// four places so that curves and edges are smooth.
fn paint_shape(
    canvas: &mut Canvas,
    (area, scale): (Area, Scale),
    ink: Color,
    inside: impl Fn(f64, f64) -> bool,
) {
    let (left, top, across, down) = area;
    let (left, top) = (scale.pixels(left), scale.pixels(top));
    let (across, down) = (
        scale.pixels(across.cast_signed()),
        scale.pixels(down.cast_signed()),
    );
    for row in 0..down {
        for column in 0..across {
            let (x, y) = (f64::from(column), f64::from(row));
            let quarters = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
            let hit = quarters
                .iter()
                .filter(|(dx, dy)| inside(x + dx, y + dy))
                .count();
            let coverage = u8::try_from(hit * 255 / 4).unwrap_or(u8::MAX);
            if hit > 0 {
                canvas.blend(left + column, top + row, ink, coverage);
            }
        }
    }
}

/// Paints an eye in `area`, in `ink`: open, as what is typed is shown; or
/// struck through, as it is hidden.
fn paint_eye(canvas: &mut Canvas, (area, scale): (Area, Scale), ink: Color, open: bool) {
    let (across, down) = (
        scale.pixels(area.2.cast_signed()),
        scale.pixels(area.3.cast_signed()),
    );
    let (wide, high) = (f64::from(across), f64::from(down));
    let thick = f64::from(scale.pixels(2).max(1));
    paint_shape(canvas, (area, scale), ink, |x, y| {
        // From the middle, the eye half as wide as the area and its lids
        // meeting at its corners.
        let (u, v) = ((x - wide / 2.0) / (wide * 0.45), y - high / 2.0);
        let lid = wide * 0.45 * 0.55 * (1.0 - u * u);
        let outline = u.abs() <= 1.0 && (v.abs() - lid).abs() <= thick / 2.0;
        let pupil = (x - wide / 2.0).hypot(v) <= wide * 0.16;
        // Hidden, a stroke from one corner to the other.
        let stroke = (x * high - y * wide).abs() / wide.hypot(high) <= thick / 2.0;
        outline || pupil || (!open && stroke)
    });
}

/// How wide and tall a sign beside what is said under the field is, in
/// units, and the room between it and its words.
const SIGN: u32 = 12;
const SIGN_GAP: u32 = 5;

/// Paints a ringed exclamation sign in `area`, in `ink`, beside an error.
fn paint_error_sign(canvas: &mut Canvas, (area, scale): (Area, Scale), ink: Color) {
    let half = f64::from(scale.pixels(area.2.cast_signed())) / 2.0;
    paint_shape(canvas, (area, scale), ink, |x, y| {
        let (u, v) = ((x - half) / half, (y - half) / half);
        let ring = (u.hypot(v) - 0.82).abs() <= 0.14;
        let stem = u.abs() <= 0.13 && (-0.48..=0.14).contains(&v);
        let dot = u.hypot(v - 0.42) <= 0.14;
        ring || stem || dot
    });
}

/// Paints a Caps Lock sign (an upward arrow over a bar) in `area`, in `ink`.
fn paint_caps_sign(canvas: &mut Canvas, (area, scale): (Area, Scale), ink: Color) {
    let half = f64::from(scale.pixels(area.2.cast_signed())) / 2.0;
    paint_shape(canvas, (area, scale), ink, |x, y| {
        let (u, v) = ((x - half) / half, (y - half) / half);
        let head = (-0.82..=-0.05).contains(&v) && u.abs() <= (v + 0.82) * 0.95;
        let shaft = u.abs() <= 0.28 && (-0.05..=0.42).contains(&v);
        let bar = u.abs() <= 0.46 && (0.62..=0.84).contains(&v);
        head || shaft || bar
    });
}

/// Paints what was said under the field (an error in `--danger` after its
/// sign, or neutral info in `--text-dim`) and, while Caps Lock is on, its
/// notice in `--warning` after its sign — both on the same line when both
/// are shown (#180, finding 9).
fn paint_under_field(
    canvas: &mut Canvas,
    (text, theme, scale): (&mut Text, &Theme, Scale),
    (asking, caps): (&Asking, Option<&str>),
    (by, lower): (i32, i32),
) {
    let row_room = SIZE.0 - MARGIN.unsigned_abs() * 2;
    let top = FIELD.1 + FIELD.3.cast_signed() + 8 + lower;
    let font = theme.font(Part::PasswordDetail, States::NONE);
    let mut said_room = row_room;
    if let Some(caps) = caps {
        let ink = theme.warning();
        let wide = SIGN + SIGN_GAP + text.measure(caps, font);
        let at = if asking.said.is_empty() {
            MARGIN
        } else {
            said_room = row_room.saturating_sub(wide + 8);
            MARGIN + row_room.saturating_sub(wide).cast_signed()
        };
        paint_caps_sign(canvas, (along((at, top + 4, SIGN, SIGN), by), scale), ink);
        let caps_room = row_room
            .saturating_sub((at - MARGIN).unsigned_abs())
            .saturating_sub(SIGN + SIGN_GAP);
        let words = along(
            (at + (SIGN + SIGN_GAP).cast_signed(), top, caps_room, 20),
            by,
        );
        text.draw(canvas, caps, words, ink, font);
    }
    if !asking.said.is_empty() {
        let (x, room, ink) = if asking.error {
            let ink = theme.danger();
            paint_error_sign(
                canvas,
                (along((MARGIN, top + 4, SIGN, SIGN), by), scale),
                ink,
            );
            (
                MARGIN + (SIGN + SIGN_GAP).cast_signed(),
                said_room.saturating_sub(SIGN + SIGN_GAP),
                ink,
            )
        } else {
            (
                MARGIN,
                said_room,
                theme.style(Part::PasswordDetail, States::NONE).color,
            )
        };
        text.draw(
            canvas,
            &asking.said,
            along((x, top, room, 20), by),
            ink,
            font,
        );
    }
}

/// Moves `area` along by `by` units.
const fn along((left, top, across, down): Area, by: i32) -> Area {
    (left + by, top, across, down)
}

/// Moves `area` down by `lower` units, as what is under what is asked for
/// is, by the lines it takes beyond its first.
const fn below((left, top, across, down): Area, lower: i32) -> Area {
    (left, top + lower, across, down)
}

/// How tall a line of what is asked for is, in units.
const MESSAGE_LINE: i32 = 20;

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
        if text.measure(word, font) <= room {
            word.clone_into(&mut line);
        } else {
            let mut broken = break_word(text, word, room, font);
            line = broken.pop().unwrap_or_default();
            lines.extend(broken);
        }
    }
    lines.extend((!line.is_empty()).then_some(line));
    lines
}

/// Wrapped lines of the box's body: what is asked for, any `program`
/// command polkit gave, the note naming what the user can check, and the
/// field's label so `(another account)` is never truncated (ADR 119).
#[derive(Default)]
struct Body {
    message: Vec<String>,
    command: Vec<String>,
    note: Vec<String>,
    label: Vec<String>,
}

/// What is asked for, the `program` command under it if polkit gave one,
/// the note naming what the user can check, and the field label, wrapped to
/// fit the box in their fonts, never cut (ADR 119).
fn wrapped(text: &mut Text, theme: &Theme, asking: &Asking) -> Body {
    let room = SIZE.0 - MARGIN.unsigned_abs() * 2;
    let font = theme.font(Part::PasswordDetail, States::NONE);
    let message = wrap_full(text, &asking.message, room, font);
    let mono = theme.monospace_font(Part::PasswordDetail, States::NONE);
    let command = asking
        .command
        .as_deref()
        .map(|command| break_word(text, command, room, &mono))
        .unwrap_or_default();
    let note = wrap_full(text, &asking.labels.note, room, font);
    let label_room = if asking.account.has_others() {
        room.saturating_sub(SWITCH.2 + 8)
    } else {
        room
    };
    let called = label(&asking.question, &asking.labels);
    let label = wrap_full(text, &called, label_room, font);
    Body {
        message,
        command,
        note,
        label,
    }
}

/// How far down the label row and Switch button move, by the lines of
/// `message` and `note` beyond their first and every line of `command`.
fn body_lower(body: &Body) -> i32 {
    let extra = body.message.len().max(1) - 1 + body.command.len() + body.note.len().max(1) - 1;
    i32::try_from(extra).unwrap_or_default() * MESSAGE_LINE
}

/// How far down everything below the label row goes, including any wrapped
/// lines of `label` beyond its first: the box is that much taller.
fn lower(body: &Body) -> i32 {
    let label_extra = i32::try_from(body.label.len().max(1) - 1).unwrap_or_default() * MESSAGE_LINE;
    body_lower(body) + label_extra
}

/// Paints the wrapped message, any monospace `program` command, and the
/// real-or-fake note under them in `--text-dim`.
fn paint_detail(canvas: &mut Canvas, text: &mut Text, theme: &Theme, body: &Body, by: i32) {
    let room = SIZE.0 - MARGIN.unsigned_abs() * 2;
    let detail = theme.style(Part::PasswordDetail, States::NONE);
    let font = theme.font(Part::PasswordDetail, States::NONE);
    let mut top = MARGIN + 28;
    for said in &body.message {
        let line = along((MARGIN, top, room, MESSAGE_LINE.unsigned_abs()), by);
        text.draw(canvas, said, line, detail.color, font);
        top += MESSAGE_LINE;
    }
    if !body.command.is_empty() {
        let mono = theme.monospace_font(Part::PasswordDetail, States::NONE);
        for said in &body.command {
            let line = along((MARGIN, top, room, MESSAGE_LINE.unsigned_abs()), by);
            text.draw(canvas, said, line, detail.color, &mono);
            top += MESSAGE_LINE;
        }
    }
    for said in &body.note {
        let line = along((MARGIN, top, room, MESSAGE_LINE.unsigned_abs()), by);
        text.draw(canvas, said, line, detail.color, font);
        top += MESSAGE_LINE;
    }
}

/// Paints the field's wrapped label row(s) and, when polkit offered several
/// administrators, the Switch user button beside it (ADR 119, finding 14).
fn paint_label(
    canvas: &mut Canvas,
    (text, theme): (&mut Text, &Theme),
    (asking, lines, focused): (&Asking, &Body, Option<Button>),
    (by, row_lower): (i32, i32),
) {
    let room = SIZE.0 - MARGIN.unsigned_abs() * 2;
    let detail = theme.style(Part::PasswordDetail, States::NONE);
    let font = theme.font(Part::PasswordDetail, States::NONE);
    let label_room = if asking.account.has_others() {
        let states = States::NONE
            .when(State::Focused, focused == Some(Button::Switch))
            .when(State::Disabled, asking.checking);
        let (style, bfont) = omorfos_ui::button_look(theme, Part::PasswordButton, states);
        omorfos_ui::button(
            canvas,
            text,
            (&style, bfont),
            (
                &asking.labels.switch_user,
                along(below(SWITCH, row_lower), by),
            ),
        );
        room.saturating_sub(SWITCH.2 + 8)
    } else {
        room
    };
    let label_ink = if asking.account.is_other() {
        theme.warning()
    } else {
        detail.color
    };
    let mut top = SWITCH.1 + 2 + row_lower;
    for said in &lines.label {
        text.draw(
            canvas,
            said,
            along((MARGIN, top, label_room, MESSAGE_LINE.unsigned_abs()), by),
            label_ink,
            font,
        );
        top += MESSAGE_LINE;
    }
}

/// Paints the box, `shift` units from where it rests: what is asked for,
/// the field with what is typed shown or hidden and the eye that shows or
/// hides it, what was said, the buttons with the one that goes on picked
/// out and the one the keyboard is on, if it is on one, as such; and, while
/// the pointer or the keyboard is on the eye, what the eye is for.
#[must_use]
pub fn paint(
    theme: &Theme,
    text: &mut Text,
    scale: Scale,
    asked: (&Asking, (&str, bool), bool),
    looks: (i32, bool, Option<Button>),
) -> Canvas {
    let lines = wrapped(text, theme, asked.0);
    paint_lines(
        theme,
        text,
        scale,
        &lines,
        asked,
        looks,
        (true, None, KeyNames::Signs),
    )
}

/// Paints the box as [`paint`] does, with what is asked for in `lines`
/// as they were wrapped when it was asked: wrapping them for each frame
/// held the box back as it shook. The cursor is drawn only if the `cursor`
/// half of its blink is the one it is shown in, `caps` is drawn under the
/// field while Caps Lock is on, and `key_names` chooses whether `Esc` at
/// the foot is drawn as a key or named in words.
fn paint_lines(
    theme: &Theme,
    text: &mut Text,
    scale: Scale,
    lines: &Body,
    (asking, (typed, marked), open): (&Asking, (&str, bool), bool),
    (shift, on_eye, focused): (i32, bool, Option<Button>),
    (cursor, caps, key_names): (bool, Option<&str>, KeyNames),
) -> Canvas {
    let lower = lower(lines);
    let taller = lower.unsigned_abs();
    let (width, height) = SURFACE;
    let mut canvas = Canvas::scaled(width, height + taller, scale);
    let by = SHAKE + shift;
    let whole_box = theme.style(Part::Password, States::NONE);
    canvas.draw_box((by, 0, SIZE.0, SIZE.1 + taller), &whole_box);
    let room = SIZE.0 - MARGIN.unsigned_abs() * 2;
    let font = theme.font(Part::Password, States::NONE);
    let line = along((MARGIN, MARGIN, room, 24), by);
    text.draw(&mut canvas, &asking.heading, line, whole_box.color, font);
    paint_detail(&mut canvas, text, theme, lines, by);
    paint_label(
        &mut canvas,
        (text, theme),
        (asking, lines, focused),
        (by, body_lower(lines)),
    );
    let (field_area, eye) = (below(FIELD, lower), below(EYE, lower));
    // Typed into while the keyboard is on the field, and not on a button.
    let typed_into = !asking.checking && focused.is_none();
    let typing = if typed_into {
        States::NONE.with(State::Focused)
    } else {
        States::NONE
    };
    // Being checked, the field and Authenticate take no key or press, while
    // Cancel stays open (ADR 111, #318).
    let typing = typing.when(State::Disabled, asking.checking);
    let field = theme.style(Part::PasswordInput, typing);
    canvas.draw_box(along(field_area, by), &field);
    let font = theme.font(Part::PasswordInput, typing);
    let (left, top, across, down) = field_area;
    // The text stops short of the eye.
    let within = along((left + 8, top + 6, across - 48, down - 12), by);
    let showing = shown(typed, open || asking.open);
    let (left, top, room, tall) = within;
    let at = text.measure(&showing, font).min(room.saturating_sub(1));
    let ink = if marked {
        // All of it chosen: what is typed on what the theme marks it with.
        let chosen = theme.style(Part::PasswordSelection, typing);
        canvas.fill((left, top, at, tall), chosen.ground());
        chosen.color
    } else {
        field.color
    };
    text.draw(&mut canvas, &showing, within, ink, font);
    // A line where the next character will go, while it may be typed and
    // is in the half of its blink it is shown in, which stays in the field
    // however much has been typed.
    if typed_into && cursor && !marked {
        let margin = tall / 5;
        let caret = (
            left.saturating_add_unsigned(at),
            top.saturating_add_unsigned(margin),
            1,
            tall.saturating_sub(margin * 2),
        );
        canvas.fill(caret, field.color);
    }
    // A question whose answer may be seen has nothing to hide.
    if !asking.open {
        paint_eye(&mut canvas, (along(eye, by), scale), field.color, open);
        // The keyboard on the eye rings it as it would a button, but close
        // round it: it is in the field, with no room to stand off from it.
        let eye_states = States::NONE.when(State::Focused, focused == Some(Button::Show));
        let ringed = theme.style(Part::PasswordButton, eye_states);
        let ring = Style {
            border: ringed.border,
            outline: ringed.outline,
            radius: ringed.radius,
            ..Style::NONE
        };
        canvas.draw_box(along(eye, by), &ring);
    }
    paint_under_field(
        &mut canvas,
        (text, theme, scale),
        (asking, caps),
        (by, lower),
    );
    paint_foot(
        &mut canvas,
        (text, theme),
        (&asking.labels, key_names),
        (
            (whole_box.border.left.width, whole_box.border.right.width),
            by,
            lower,
        ),
    );
    paint_buttons(&mut canvas, theme, text, (asking, focused), (by, lower));
    if (on_eye || focused == Some(Button::Show)) && !asking.open {
        paint_tooltip(
            &mut canvas,
            theme,
            text,
            (eye_says(&asking.labels, open), by, lower),
        );
    }
    canvas
}

/// Paints the foot's hairline and `"Esc cancels"` hint in `--text-dim`,
/// beside the buttons (ADR 119, finding 12).
fn paint_foot(
    canvas: &mut Canvas,
    (text, theme): (&mut Text, &Theme),
    (labels, key_names): (&Labels, KeyNames),
    ((left, right), by, lower): ((u32, u32), i32, i32),
) {
    let said = match key_names {
        KeyNames::Words => omorfos_ui::legend::Said {
            before: labels.esc_hint_words.clone(),
            key: None,
            after: String::new(),
        },
        KeyNames::Signs => omorfos_ui::legend::Said {
            before: labels.esc_hint.0.clone(),
            key: Some(omorfos_ui::legend::ESCAPE.0),
            after: labels.esc_hint.1.clone(),
        },
    };
    let foot = along(
        (
            left.cast_signed(),
            CANCEL.1 - 21 + lower,
            SIZE.0.saturating_sub(left + right),
            CANCEL.3 + 21,
        ),
        by,
    );
    let words = (CANCEL.0 - MARGIN - 8).unsigned_abs();
    omorfos_ui::legend::paint(canvas, (text, theme), &said, (foot, words));
}

/// Paints the button that gives up and the one that goes on, `by` units
/// along and `lower` down: the second picked out, and the one the keyboard
/// is on, `focused`, as such.
fn paint_buttons(
    canvas: &mut Canvas,
    theme: &Theme,
    text: &mut Text,
    (asking, focused): (&Asking, Option<Button>),
    (by, lower): (i32, i32),
) {
    let on_it = |button: Button, states: States| {
        if focused == Some(button) {
            states.with(State::Focused)
        } else {
            states
        }
    };
    let picked = States::NONE.with(State::Active);
    let cancel = asking.labels.cancel.as_str();
    let buttons = [
        (
            below(CANCEL, lower),
            cancel,
            on_it(Button::Cancel, States::NONE),
        ),
        (
            below(GO, lower),
            asking.go.as_str(),
            on_it(Button::Go, picked).when(State::Disabled, asking.checking),
        ),
    ];
    for (area, label, states) in buttons {
        let (style, font) = omorfos_ui::button_look(theme, Part::PasswordButton, states);
        omorfos_ui::button(canvas, text, (&style, font), (label, along(area, by)));
    }
}

/// Paints what the eye is for, under it, ending where the field does.
fn paint_tooltip(
    canvas: &mut Canvas,
    theme: &Theme,
    text: &mut Text,
    (says, by, lower): (&str, i32, i32),
) {
    let style = theme.style(Part::Tooltip, States::NONE);
    let font = theme.font(Part::Tooltip, States::NONE);
    let across = text.measure(says, font) + 16;
    let (field_left, field_top, field_across, field_down) = below(FIELD, lower);
    let right = field_left + field_across.cast_signed();
    let area = (
        right - across.cast_signed(),
        field_top + field_down.cast_signed() + 4,
        across,
        24,
    );
    let area = along(area, by);
    canvas.draw_box(area, &style);
    let (left, top, across, down) = area;
    text.draw(
        canvas,
        says,
        (left + 8, top + 4, across - 16, down - 8),
        style.color,
        font,
    );
}

/// The box on the screen.
struct Face {
    sheet: Sheet,
    layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    fraction: wp_fractional_scale_v1::WpFractionalScaleV1,
    /// Whether the compositor has made room for it.
    ready: bool,
    scale: Scale,
    /// The question it was put up for, counted as [`Shell::question`]
    /// counts them: the first that may have been shown on it.
    first: u64,
}

impl Face {
    fn close(self) {
        self.fraction.destroy();
        self.layer.destroy();
        self.sheet.destroy();
    }
}

/// What the box is put on the screen with.
#[derive(Clone)]
struct Globals {
    compositor: wl_compositor::WlCompositor,
    shm: wl_shm::WlShm,
    layers: zwlr_layer_shell_v1::ZwlrLayerShellV1,
    viewporter: wp_viewporter::WpViewporter,
    scales: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
}

/// What the compositor has said, and what is being asked.
struct Shell {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layers: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    seat: Option<wl_seat::WlSeat>,
    clipboards: Option<wl_data_device_manager::WlDataDeviceManager>,
    /// What the clipboard is offered to it through, while it has the
    /// keyboard.
    clipboard: Option<wl_data_device::WlDataDevice>,
    /// What is on the clipboard, as last offered, with the forms it can be
    /// had in.
    copied: Option<wl_data_offer::WlDataOffer>,
    /// What is being pasted, as far as it has arrived.
    pasting: Option<Pasting>,
    face: Option<Face>,
    /// What is asked while it is up, and what it is put up with.
    asked: Option<(Asking, Globals)>,
    /// What is typed, and whether it is shown.
    typed: String,
    open: bool,
    /// Whether all that is typed is chosen, as Ctrl and A choose it, to be
    /// typed over or taken out at once.
    marked: bool,
    /// The key held down, done again as keys repeat.
    repeat: Repeat,
    /// The time of the turn being taken, which keys going down are timed
    /// by.
    now: Instant,
    answer: Option<Answer>,
    /// Where the pointer is on the box, while it is over it.
    over: Option<(i32, i32)>,
    /// The surfaces the compositor last gave the keyboard and the pointer
    /// to, which what they do is for until it gives them to another: a box
    /// gone, and the next before it is shown, are not the box shown (#348).
    keyboard_on: Option<wl_surface::WlSurface>,
    pointer_on: Option<wl_surface::WlSurface>,
    /// What the compositor is asked through whether it has taken in a
    /// picture: what it answers comes after every key it sent before.
    display: wl_display::WlDisplay,
    /// How many times something has been asked, the question now among
    /// them; and of which of them the compositor last took in a picture.
    /// Until it has taken in one of the question now, the screen does not
    /// show it (#348).
    question: u64,
    taken: u64,
    /// The button the keyboard is on, reached with Tab; on none, it is on
    /// the field.
    focused: Option<Button>,
    /// How Cancel and Authenticate are being answered (ADR 111):
    /// Authenticate not until the box has been up a moment, and either by
    /// a press only as it is let go on what it went down on. Made anew
    /// with each box, and each request asked afresh in it.
    answering: Answering<Instant, 2>,
    /// The button the pointer's button went down on, if one.
    down: Option<Button>,
    /// What is asked for, any `program` command, and the real-or-fake note
    /// under it, wrapped once as it is asked: the box is as much taller as
    /// they take beyond their baseline lines.
    lines: Body,
    /// While the box shakes: when the first frame of it was shown, once one
    /// has been, and how long it has shaken for since, in milliseconds, as
    /// the compositor tells the time of each frame.
    shaking: Option<(Option<u32>, u32)>,
    store: Store,
    text: Text,
    typing: Typing,
    /// The field's cursor blinking, from the last key.
    blink: Blink<Instant>,
    /// Whether what is on the screen may not be what should be.
    stale: bool,
}

/// Wipes what was typed, so that it is not left in memory.
fn wipe(typed: &mut String) {
    let mut bytes = mem::take(typed).into_bytes();
    bytes.fill(0);
}

impl Shell {
    fn globals(&self) -> Option<Globals> {
        let globals = self.compositor.clone().zip(self.shm.clone());
        let globals = globals.zip(self.layers.clone());
        let globals = globals.zip(self.viewporter.clone().zip(self.scales.clone()));
        globals.map(
            |(((compositor, shm), layers), (viewporter, scales))| Globals {
                compositor,
                shm,
                layers,
                viewporter,
                scales,
            },
        )
    }

    /// Notes what the user did, if something is asked: giving up always works
    /// at once (ADR 111, #318), while submitting waits until nothing is being
    /// checked.
    fn answered(&mut self, answer: Answer) {
        let allowed = self
            .asked
            .as_ref()
            .is_some_and(|(asking, _)| !asking.checking || matches!(answer, Answer::Cancel));
        if allowed && self.answer.is_none() {
            self.answer = Some(answer);
            // A key held as the box is answered was pressed for it, and is
            // not done again into what is asked next (#348).
            self.repeat.stop();
        }
    }

    /// Goes on with what is typed, which is no longer kept here.
    fn go(&mut self) {
        self.marked = false;
        self.pasting = None;
        let typed = mem::take(&mut self.typed);
        self.answered(Answer::Typed(typed));
        self.stale = true;
    }

    /// Types what was pasted once it has all arrived.
    fn take_paste(&mut self) {
        let typed = self.pasting.as_mut().and_then(Pasting::take);
        if let Some(typed) = typed {
            self.pasting = None;
            self.key(Key::Typed(typed));
        }
    }

    /// Whether `on`, the surface the keyboard or the pointer is on, is the
    /// box, and the compositor has taken in a picture on it: of what is
    /// asked `now`, or else of anything asked in the box. What it sent
    /// before then was sent while the screen showed something else, the
    /// box before or the question before, and meant for that (#348).
    fn shown_on(&self, on: Option<&wl_surface::WlSurface>, now: bool) -> bool {
        self.face.as_ref().is_some_and(|face| {
            let since = if now { self.question } else { face.first };
            self.taken >= since && on == Some(face.sheet.surface())
        })
    }

    /// Forgets the key held and the button pressed for what was asked: a
    /// key held is not done again, and a button let go presses nothing, in
    /// what is asked next, on the screen or not yet (#348).
    fn let_go(&mut self) {
        self.down = None;
        self.repeat.stop();
        // Let go on nothing, the press it kept answers nothing, and goes.
        self.answering.press(None, false, self.now);
    }

    /// Takes in a key going down: what it types goes in the field, `⌫`
    /// takes the last character out, Enter goes on and Escape gives up. Tab
    /// and Shift with it move the keyboard to each button and back to the
    /// field, and Enter on a button presses it.
    fn pressed(&mut self, code: u32) {
        // A key is for what is asked only if it went to the box shown for
        // it, and before it was answered: one after Enter in the same turn,
        // to a box gone, or to the next before it is shown, would be kept
        // for what is asked next (#348).
        let on = self.keyboard_on.as_ref();
        if self.answer.is_some() || !self.shown_on(on, false) {
            return;
        }
        let key = self.typing.pressed(code);
        let checking = self
            .asked
            .as_ref()
            .is_none_or(|(asking, _)| asking.checking);
        // Until the compositor has the question now, the screen shows the
        // one before in the same box, of the same request: Escape gives that
        // up as it would this, and nothing else counts.
        if checking || !self.shown_on(on, true) {
            // Escape always refuses at once (ADR 111, #318).
            if matches!(key, Key::Escape) {
                self.answered(Answer::Cancel);
            }
            return;
        }
        // Only what types, or takes out, is done again while it is held:
        // not Enter, Escape or Tab, which do something once.
        let again = matches!(key, Key::Typed(_) | Key::Back(_)) && self.typing.repeats(code);
        self.repeat.pressed(code, again, self.now);
        self.key(key);
    }

    /// Does again the key held down, if it is due by `now` and something is
    /// asked that is not being checked.
    fn repeated(&mut self, now: Instant) {
        let checking = self
            .asked
            .as_ref()
            .is_none_or(|(asking, _)| asking.checking);
        if checking {
            self.repeat.stop();
        } else if let Some(code) = self.repeat.due(now) {
            let key = self.typing.pressed(code);
            self.key(key);
        }
    }

    /// Does what `key` does, going down or held, showing the cursor at
    /// once and blinking from there.
    fn key(&mut self, key: Key) {
        self.blink.restart(self.now);
        // What types, takes out, pastes or chooses is for the field.
        if matches!(key, Key::Typed(_) | Key::Back(_) | Key::All | Key::Paste) {
            self.focused = None;
        }
        match key {
            // Enter presses the button the keyboard is on, at once, and in
            // the field hands over what is typed, as Authenticate does: a
            // wait on Authenticate would guard nothing that Enter in the
            // field does not give at once (ADR 111). It is what is typed
            // that was meant for the box.
            Key::Enter => match self.focus() {
                Some(button) => self.press(button),
                None => self.go(),
            },
            Key::Escape => self.answered(Answer::Cancel),
            Key::All => {
                self.marked = !self.typed.is_empty();
                self.stale = true;
            }
            // A character whatever Backspace is held with: what is typed is
            // not shown, to go by words in.
            Key::Back(_) => {
                // All of it, if all is chosen.
                if mem::take(&mut self.marked) {
                    wipe(&mut self.typed);
                } else {
                    self.typed.pop();
                }
                self.stale = true;
            }
            Key::Typed(mut typed) => {
                // In place of all of it, if all is chosen.
                if mem::take(&mut self.marked) {
                    wipe(&mut self.typed);
                }
                // No more than a secret may be is kept.
                let room = LONGEST.saturating_sub(self.typed.chars().count());
                self.typed.extend(typed.chars().take(room));
                wipe(&mut typed);
                self.stale = true;
            }
            Key::Paste => {
                self.pasting = self.copied.as_ref().and_then(Pasting::ask);
                self.stale = true;
            }
            Key::Next => self.tab(false),
            Key::Previous => self.tab(true),
            // There is no list to go up and down; nor, in a secret that is
            // not shown, anywhere to move to, and nothing to copy, cut or
            // undo.
            Key::Up
            | Key::Down
            | Key::Delete(_)
            | Key::Move { .. }
            | Key::Undo
            | Key::Redo
            | Key::Copy
            | Key::Cut
            | Key::Mode(_)
            | Key::Nothing => {}
        }
    }

    /// The buttons the keyboard may be on, in visual Tab order from the field:
    /// the eye unless nothing is hidden, Cancel, Authenticate, and Switch user
    /// (above the field, reached directly by Shift+Tab from the field).
    fn buttons(&self) -> Vec<Button> {
        let switch = self
            .asked
            .as_ref()
            .is_some_and(|(asking, _)| asking.account.has_others())
            .then_some(Button::Switch);
        let hidden = self.asked.as_ref().is_some_and(|(asking, _)| !asking.open);
        let eye = hidden.then_some(Button::Show);
        eye.into_iter()
            .chain([Button::Cancel, Button::Go])
            .chain(switch)
            .collect()
    }

    /// The button the keyboard is on, if it is one there is; else it is on
    /// the field.
    fn focus(&self) -> Option<Button> {
        self.focused
            .filter(|button| self.buttons().contains(button))
    }

    /// Moves the keyboard on from the field to each button in turn, and
    /// round to the field again; or `back`.
    fn tab(&mut self, back: bool) {
        let buttons = self.buttons();
        let places = buttons.len() + 1;
        let focus = self.focus();
        let on = buttons.iter().position(|button| Some(*button) == focus);
        // The field is the place after the last button.
        let on = on.unwrap_or(buttons.len());
        let to = (if back { on + places - 1 } else { on + 1 }) % places;
        self.focused = buttons.get(to).copied();
        self.stale = true;
    }

    /// Does what `button` does.
    fn press(&mut self, button: Button) {
        match button {
            Button::Switch => self.answered(Answer::Switch),
            Button::Show => {
                self.open = !self.open;
                self.stale = true;
            }
            Button::Cancel => self.answered(Answer::Cancel),
            Button::Go => self.go(),
        }
    }

    /// The button the pointer is on, if any: where it is on the surface,
    /// less the room the box shakes in, among those currently shown.
    fn pointed(&self) -> Option<Button> {
        self.over
            .and_then(|(x, y)| {
                button_at_rows(
                    (x - SHAKE, y),
                    (body_lower(&self.lines), lower(&self.lines)),
                )
            })
            .filter(|button| self.buttons().contains(button))
    }

    /// Takes the pointer in at `at` on the surface, or gone from it, and
    /// draws the box again if it has come onto the eye or left it.
    fn point(&mut self, at: Option<(i32, i32)>) {
        let was = self.pointed() == Some(Button::Show);
        self.over = at;
        self.stale |= was != (self.pointed() == Some(Button::Show));
    }

    /// Takes in a button going down or up on the box: a button of the box
    /// is pressed as it is let go on what it went down on, and
    /// Authenticate not until the box has been up a moment (ADR 111).
    fn clicked(&mut self, button: u32, pressed: bool) {
        let on = self.pointed().filter(|_| button == LEFT_BUTTON);
        let answers = on
            .filter(|on| !matches!(on, Button::Show | Button::Switch))
            .map(answered_by);
        let chosen = self.answering.press(answers, pressed, self.now);
        if pressed {
            self.down = on;
            return;
        }
        let went = self.down.take();
        match on.filter(|on| went == Some(*on)) {
            Some(button @ (Button::Show | Button::Switch)) => self.press(button),
            Some(button) if chosen.is_some() => self.press(button),
            _ => {}
        }
    }

    /// Puts the box up while something is asked, takes it down when it is
    /// not, and draws it if it no longer shows what it should.
    fn show(&mut self, handle: &QueueHandle<Self>) -> io::Result<()> {
        if !mem::take(&mut self.stale) {
            return Ok(());
        }
        let Some((asking, globals)) = &self.asked else {
            self.face.take().into_iter().for_each(Face::close);
            self.over = None;
            return Ok(());
        };
        // A turn that has already produced an answer (as when Enter and
        // the box's screen going arrive together) never opens a new box
        // with the old question's counter (#348).
        if self.face.is_none() && self.answer.is_some() {
            return Ok(());
        }
        let lower = lower(&self.lines);
        let on_eye = self.pointed() == Some(Button::Show);
        let focused = self.focus();
        let face = self
            .face
            .get_or_insert_with(|| Face::new(globals, handle, lower, self.question));
        if !face.ready {
            return Ok(());
        }
        let config = self.store.current();
        let theme = &config.theme;
        let key_names = config.general.appearance.key_names;
        // Shaking, it is drawn again as each frame is shown, until it has
        // shaken for as long as it does.
        let elapsed = self.shaking.map(|(_, elapsed)| elapsed);
        self.shaking = self.shaking.filter(|(_, elapsed)| *elapsed < SHAKING);
        // Told when each drawing is shown: shaking, that is when the next
        // is due; otherwise it says nothing to do.
        let surface = face.sheet.surface();
        surface.frame(handle, ());
        let shift = elapsed.map_or(0, shaken);
        let cursor = self.blink.draw(self.now);
        let caps = self
            .typing
            .caps_lock()
            .then_some(asking.labels.caps_lock.as_str());
        let canvas = paint_lines(
            theme,
            &mut self.text,
            face.scale,
            &self.lines,
            (asking, (&self.typed, self.marked), self.open),
            (shift, on_eye, focused),
            (cursor, caps, key_names),
        );
        // The box takes the pointer and the room it shakes in does not;
        // the compositor casts the box's shadow round that, as it goes.
        let region = globals.compositor.create_region(handle, ());
        let (across, down) = (SIZE.0.cast_signed(), SIZE.1.cast_signed() + lower);
        region.add(SHAKE + shift, 0, across, down);
        surface.set_input_region(Some(&region));
        region.destroy();
        let size = (SURFACE.0, SURFACE.1 + lower.unsigned_abs());
        face.layer.set_size(size.0, size.1);
        let put = face.sheet.put(&globals.shm, &canvas, size, handle);
        // The compositor answers once it has taken in what came before,
        // the picture among it: after every key it sent while it had not.
        if put.is_ok() && self.taken != self.question {
            self.display.sync(handle, Taken(self.question));
        }
        // Up from when it is first drawn, and answering nothing that goes
        // on until a moment after.
        self.answering.shown(self.now);
        put
    }
}

impl Face {
    /// Puts the box on the screen, `lower` units taller than it is with
    /// what is asked for on one line, for the question counted `first`.
    fn new(globals: &Globals, handle: &QueueHandle<Shell>, lower: i32, first: u64) -> Self {
        let surface = globals.compositor.create_surface(handle, ());
        let layer = globals.layers.get_layer_surface(
            &surface,
            None,
            zwlr_layer_shell_v1::Layer::Overlay,
            "omorfos-ask".to_owned(),
            handle,
            (),
        );
        layer.set_size(SURFACE.0, SURFACE.1 + lower.unsigned_abs());
        let exclusive = zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive;
        layer.set_keyboard_interactivity(exclusive);
        let viewport = globals.viewporter.get_viewport(&surface, handle, ());
        let fraction = globals.scales.get_fractional_scale(&surface, handle, ());
        surface.commit();
        Self {
            sheet: Sheet::new(surface, viewport),
            layer,
            fraction,
            ready: false,
            scale: Scale::ONE,
            first,
        }
    }
}

/// The connection to the compositor, and what is asked over it.
pub struct Desk {
    connection: Connection,
    queue: EventQueue<Shell>,
    shell: Shell,
}

impl Desk {
    /// Speaks to the compositor over `stream`, in the look the
    /// configuration in `store` gives, once it has said what it offers.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be used.
    pub fn new(stream: UnixStream, store: Store) -> Result<Self, Failure> {
        let connection = Connection::from_socket(stream).map_err(Failure::from);
        connection.and_then(|connection| {
            let queue = connection.new_event_queue();
            connection.display().get_registry(&queue.handle(), ());
            // The cursor blinks as the box shakes: unless the theme has it
            // move nothing, or motion is to be reduced.
            let config = store.current();
            let moves = config.theme.style(Part::Password, States::NONE);
            let still = moves.transition.duration == 0 || config.general.appearance.reduce_motion;
            let shell = Shell {
                compositor: None,
                shm: None,
                layers: None,
                viewporter: None,
                scales: None,
                seat: None,
                clipboards: None,
                clipboard: None,
                copied: None,
                pasting: None,
                face: None,
                asked: None,
                typed: String::new(),
                marked: false,
                repeat: Repeat::default(),
                now: Instant::now(),
                open: false,
                answer: None,
                over: None,
                keyboard_on: None,
                pointer_on: None,
                display: connection.display(),
                question: 0,
                taken: 0,
                focused: None,
                answering: Answering::new(CANCEL_AT),
                down: None,
                lines: Body::default(),
                shaking: None,
                store,
                text: Text::new(),
                typing: Typing::default(),
                blink: Blink::new(Instant::now(), still),
                stale: false,
            };
            let mut desk = Self {
                connection,
                queue,
                shell,
            };
            let heard = desk.queue.roundtrip(&mut desk.shell);
            desk.shell.clipboard = desk
                .shell
                .clipboards
                .as_ref()
                .zip(desk.shell.seat.as_ref())
                .map(|(clipboards, seat)| {
                    clipboards.get_data_device(seat, &desk.queue.handle(), ())
                });
            heard.map(|_| desk).map_err(Failure::from)
        })
    }

    /// Asks, or says anew what is asked, as when what was typed is being
    /// checked or was not right. What is typed is kept, and shown if it
    /// was, unless `afresh`.
    /// Returns whether it can be asked: it cannot if the compositor does
    /// not offer what the box is put on the screen with.
    pub fn ask(&mut self, asking: Asking, afresh: bool) -> bool {
        self.shell.let_go();
        if afresh {
            wipe(&mut self.shell.typed);
            // Hidden again, for whoever is asked next or tries again
            // (ADR 119).
            self.shell.open = false;
            self.shell.marked = false;
            self.shell.answer = None;
            self.shell.focused = None;
            self.shell.answering = Answering::new(CANCEL_AT);
        }
        if afresh || asking.checking {
            self.shell.pasting = None;
        }
        // What is asked now takes nothing until the compositor has taken
        // in a picture of it (#348).
        self.shell.question = self.shell.question.wrapping_add(1);
        let theme = &self.shell.store.current().theme;
        self.shell.lines = wrapped(&mut self.shell.text, theme, &asking);
        let globals = self.shell.globals();
        let asked = globals.is_some();
        self.shell.asked = globals.map(|globals| (asking, globals));
        self.shell.stale = true;
        asked
    }

    /// Shakes the box, as when what was typed was not right; unless the
    /// theme has the question change at once, which is how a theme turns
    /// movement off, or motion is to be reduced.
    pub fn shake(&mut self) {
        let config = self.shell.store.current();
        let moves = config.theme.style(Part::Password, States::NONE);
        if moves.transition.duration > 0 && !config.general.appearance.reduce_motion {
            self.shell.shaking = Some((None, 0));
            self.shell.stale = true;
        }
    }

    /// Takes the box down, and forgets what was typed.
    pub fn dismiss(&mut self) {
        // The box goes at once, and the next request, which may be asked
        // in the same turn, has one of its own: an answer the compositor
        // saw given to this box is not taken for one to the next (ADR 48).
        // Its going is sent with the rest of the turn, ahead of anything
        // of the next box's, on the same connection.
        self.shell.face.take().into_iter().for_each(Face::close);
        self.shell.let_go();
        // The next waits its own moment before it takes a press of
        // Authenticate (ADR 111).
        self.shell.answering = Answering::new(CANCEL_AT);
        self.shell.over = None;
        self.shell.asked = None;
        self.shell.answer = None;
        self.shell.open = false;
        self.shell.focused = None;
        self.shell.marked = false;
        self.shell.pasting = None;
        wipe(&mut self.shell.typed);
        self.shell.stale = true;
    }

    /// Does whatever there is to do by `now`, without waiting: takes in
    /// what the compositor said, does again a key held down if it is due,
    /// and shows what should be shown. Returns what the user did, once
    /// they have.
    ///
    /// # Errors
    ///
    /// Returns an error once the compositor has gone.
    pub fn turn(&mut self, now: Instant) -> Result<Option<Answer>, Failure> {
        let guard = self.queue.prepare_read();
        let mut socket = [PollFd::new(&self.connection, PollFlags::IN)];
        let there = poll(&mut socket, Some(&Timespec::default())).is_ok_and(|ready| ready > 0);
        let _ = guard.filter(|_| there).map(ReadEventsGuard::read);
        self.shell.now = now;
        // A failure is kept by the connection and comes back from the
        // flush that ends the turn.
        let _ = self.queue.dispatch_pending(&mut self.shell);
        self.shell.take_paste();
        self.shell.repeated(now);
        self.shell.stale |= self.shell.blink.changed(now);
        // A drawing fails on making the picture's memory, which the
        // connection never sees: the box would not be drawn again until
        // something else changed.
        let shown = self.shell.show(&self.queue.handle()).map_err(Failure::from);
        let flushed = shown.and_then(|()| self.connection.flush().map_err(Failure::from));
        flushed.map(|()| self.shell.answer.take())
    }

    /// When there will next be something to do without anything having
    /// happened: a key held down due to be done again, or the cursor due
    /// to blink.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        let blinks = self.shell.blink.deadline(self.shell.now);
        self.shell.repeat.deadline().into_iter().chain(blinks).min()
    }

    /// What is being pasted, while it is arriving, to wait on alongside
    /// the connection.
    #[must_use]
    pub fn pasting(&self) -> Option<BorrowedFd<'_>> {
        self.shell.pasting.as_ref().map(Pasting::source)
    }
}

impl AsFd for Desk {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.connection.as_fd()
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Shell {
    fn event(
        shell: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    shell.compositor = Some(registry.bind(name, version.min(4), handle, ()));
                }
                "wl_shm" => shell.shm = Some(registry.bind(name, 1, handle, ())),
                "zwlr_layer_shell_v1" => shell.layers = Some(registry.bind(name, 1, handle, ())),
                "wp_viewporter" => shell.viewporter = Some(registry.bind(name, 1, handle, ())),
                "wp_fractional_scale_manager_v1" => {
                    shell.scales = Some(registry.bind(name, 1, handle, ()));
                }
                "wl_seat" => {
                    shell.seat = Some(registry.bind(name, version.min(5), handle, ()));
                }
                "wl_data_device_manager" => {
                    shell.clipboards = Some(registry.bind(name, version.min(3), handle, ()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let zwlr_layer_surface_v1::Event::Configure { serial, .. } = event {
            shell.stale = true;
            layer.ack_configure(serial);
            shell.face.iter_mut().for_each(|face| face.ready = true);
            return;
        }
        // The only other thing it says is that the compositor closed it, as
        // when its screen goes, which is taken for giving up.
        shell.face.take().into_iter().for_each(Face::close);
        shell.over = None;
        shell.answered(Answer::Cancel);
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The scale comes in parts of 120 to one. Told the one it already
        // has, there is nothing to draw again.
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let scale = Scale::from_numerator(scale)
            && shell.face.iter().any(|face| face.scale != scale)
        {
            shell.face.iter_mut().for_each(|face| face.scale = scale);
            shell.stale = true;
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Shell {
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let pointing = capabilities.contains(wl_seat::Capability::Pointer);
            let _ = pointing.then(|| seat.get_pointer(handle, ()));
            let typing = capabilities.contains(wl_seat::Capability::Keyboard);
            let _ = typing.then(|| seat.get_keyboard(handle, ()));
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Which surface the keys are for is all an Enter says to it; the
        // rest of what comes with one is not needed, and it goes on to the
        // arm for what is not.
        if let wl_keyboard::Event::Enter { surface, .. } = &event {
            shell.keyboard_on = Some(surface.clone());
        }
        match event {
            wl_keyboard::Event::Keymap { fd, size, .. } => shell.typing.learn_layout(fd, size),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                let held = (mods_depressed, mods_latched, mods_locked, group);
                let caps = shell.typing.caps_lock();
                shell.typing.modifiers(held);
                shell.stale |= shell.typing.caps_lock() != caps;
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => shell.pressed(key),
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Released),
                ..
            } => shell.repeat.released(key),
            wl_keyboard::Event::RepeatInfo { rate, delay } => shell.repeat.learn((rate, delay)),
            wl_keyboard::Event::Leave { .. } => shell.repeat.stop(),
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                surface,
                surface_x,
                surface_y,
                ..
            } => {
                shell.pointer_on = Some(surface);
                shell.point(Some((whole(surface_x), whole(surface_y))));
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => shell.point(Some((whole(surface_x), whole(surface_y)))),
            wl_pointer::Event::Leave { .. } => shell.point(None),
            // A press on a box gone, or on the next before it is shown, is
            // not one on the box shown; nor is one after it was answered,
            // in the same turn, which would open the eye on what is asked
            // next (#348).
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(state),
                ..
            } if shell.answer.is_none() && shell.shown_on(shell.pointer_on.as_ref(), true) => {
                shell.clicked(button, state == wl_pointer::ButtonState::Pressed);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_callback::WlCallback,
        event: wl_callback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // A drawing was shown, at the time it says; shaking, the next of the
        // shake is due.
        if let wl_callback::Event::Done { callback_data: now } = event
            && let Some((began, elapsed)) = shell.shaking.as_mut()
        {
            // The box was last shown at rest a frame before the first of
            // the shake, which is so far into it; time does not go back.
            let began = *began.get_or_insert(now.saturating_sub(FRAME));
            *elapsed = now.saturating_sub(began);
            shell.stale = true;
        }
    }
}

/// Which question, counted as [`Shell::question`] counts them, a picture
/// was put up for, as the compositor is asked whether it has taken it in.
struct Taken(u64);

impl Dispatch<wl_callback::WlCallback, Taken> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        Taken(question): &Taken,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // All the compositor says is that it has taken in the picture,
        // which may be of a question before the one now.
        shell.taken = *question;
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Shell {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // All a buffer says is that the compositor has finished with it.
        buffer.destroy();
    }
}

impl Dispatch<wl_data_device::WlDataDevice, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_data_device::WlDataDevice,
        event: wl_data_device::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // Of what is dragged over it, nothing is taken.
        if let wl_data_device::Event::Selection { id } = event {
            mem::replace(&mut shell.copied, id)
                .iter()
                .for_each(wl_data_offer::WlDataOffer::destroy);
        }
    }

    wayland_client::event_created_child!(Shell, wl_data_device::WlDataDevice, [
        wl_data_device::EVT_DATA_OFFER_OPCODE => (wl_data_offer::WlDataOffer, Forms::default()),
    ]);
}

impl Dispatch<wl_data_offer::WlDataOffer, Forms> for Shell {
    fn event(
        _: &mut Self,
        _: &wl_data_offer::WlDataOffer,
        event: wl_data_offer::Event,
        forms: &Forms,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        forms.offered(event);
    }
}

delegate_noop!(Shell: wl_compositor::WlCompositor);
delegate_noop!(Shell: wl_data_device_manager::WlDataDeviceManager);
delegate_noop!(Shell: wl_region::WlRegion);
delegate_noop!(Shell: ignore wl_shm::WlShm);
delegate_noop!(Shell: wl_shm_pool::WlShmPool);
delegate_noop!(Shell: ignore wl_surface::WlSurface);
delegate_noop!(Shell: zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(Shell: wp_viewporter::WpViewporter);
delegate_noop!(Shell: wp_viewport::WpViewport);
delegate_noop!(Shell: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);

#[cfg(test)]
mod tests {
    use omorfos_i18n::ASK;

    use super::*;

    #[test]
    fn a_box_drawn_moved_is_where_it_was_moved_to() {
        let theme = Theme::default();
        let mut text = Text::new();
        let background = argb(theme.style(Part::Password, States::NONE).background);
        let left = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&asking(), ("", false), false),
            (-SHAKE, false, None),
        );
        let right = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&asking(), ("", false), false),
            (SHAKE, false, None),
        );
        assert_eq!(left.at(12, 12), background);
        assert_ne!(right.at(12, 12), background, "not yet there");
    }

    fn asking() -> Asking {
        Asking {
            heading: "Authentication is required".to_owned(),
            go: "Authenticate".to_owned(),
            message: "Authentication is needed to install software".to_owned(),
            command: None,
            user: "rafal".to_owned(),
            account: Account::Own,
            question: "Password: ".to_owned(),
            open: false,
            said: String::new(),
            error: false,
            checking: false,
            labels: Box::new(Labels::of(&Words::in_languages(&ASK, &[]), "rafal", false)),
        }
    }

    fn argb(color: Color) -> u32 {
        u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
    }

    /// A place on the box, on the surface it is drawn on at rest.
    fn on((x, y): (i32, i32)) -> (u32, u32) {
        ((x + SHAKE).unsigned_abs(), y.unsigned_abs())
    }

    /// The pixels of `area` on `canvas`, at rest.
    fn pixels(canvas: &Canvas, (left, top, across, down): Area) -> Vec<u32> {
        let (left, top) = on((left, top));
        let rows = top..top + down;
        rows.flat_map(|y| (left..left + across).map(move |x| canvas.at(x, y)))
            .collect()
    }

    #[test]
    fn each_button_is_where_it_is_drawn_and_nowhere_else() {
        assert_eq!(
            button_at((SWITCH.0 + 2, SWITCH.1 + 2), 0),
            Some(Button::Switch)
        );
        assert_eq!(button_at((EYE.0 + 2, EYE.1 + 2), 0), Some(Button::Show));
        assert_eq!(button_at((CANCEL.0, CANCEL.1 + 6), 0), Some(Button::Cancel));
        assert_eq!(
            button_at(
                (GO.0 + GO.2.cast_signed() - 1, GO.1 + GO.3.cast_signed() - 1),
                0
            ),
            Some(Button::Go)
        );
        assert_eq!(
            button_at(
                (GO.0 + GO.2.cast_signed(), GO.1 + GO.3.cast_signed() - 1),
                0
            ),
            None
        );
        assert_eq!(button_at((MARGIN, CANCEL.1 + 6), 0), None, "where Show was");
        assert_eq!(button_at((200, FIELD.1 + 10), 0), None, "on the field");
        // Under a longer question, they are as much lower.
        assert_eq!(button_at((CANCEL.0, CANCEL.1 + 6), 40), None);
        assert_eq!(
            button_at((CANCEL.0, CANCEL.1 + 46), 40),
            Some(Button::Cancel)
        );
    }

    #[test]
    fn a_long_question_is_said_whole_and_the_box_grows_to_say_it() {
        let theme = Theme::default();
        let mut text = Text::new();
        let short = asking();
        let short_lines = wrapped(&mut text, &theme, &short);
        assert_eq!(lower(&short_lines), 0, "one line");
        let long = Asking {
            message: "Authentication is needed to run `/usr/bin/true' as the super user, \
                      which is a long way of saying very little at all"
                .to_owned(),
            ..asking()
        };
        let lines = wrapped(&mut text, &theme, &long);
        assert!(lines.message.len() > 1, "{:?}", lines.message);
        assert_eq!(lines.message.join(" "), long.message, "nothing left out");
        let lower_by = lower(&lines);
        assert_eq!(
            lower_by,
            MESSAGE_LINE * i32::try_from(lines.message.len() - 1).unwrap()
        );
        let canvas = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&long, ("", false), false),
            (0, false, None),
        );
        assert_eq!(
            canvas.units(),
            (SURFACE.0, SURFACE.1 + lower_by.unsigned_abs())
        );
        // The button that goes on is drawn as much lower as it is pressed.
        let picked = theme.style(Part::PasswordButton, States::NONE.with(State::Active));
        let (x, y) = on((GO.0 + 4, GO.1 + 2 + lower_by));
        assert_eq!(canvas.at(x, y), argb(picked.background));
        let (x, y) = on((GO.0 + 4, GO.1 + 2));
        assert_ne!(canvas.at(x, y), argb(picked.background), "not where it was");
        // A 600-character path and a program command are never cut: every
        // character fits on its wrapped lines (ADR 119).
        let path = format!("/usr/bin/{}", "a".repeat(591));
        assert_eq!(path.len(), 600);
        let with_path = Asking {
            message: format!("Authentication is needed to run {path} as root"),
            command: Some(path.clone()),
            ..asking()
        };
        let body = wrapped(&mut text, &theme, &with_path);
        assert!(
            body.message.len() > 4,
            "not capped at four lines: {:?}",
            body.message
        );
        assert!(
            body.command.len() > 4,
            "command wrapped across lines: {:?}",
            body.command
        );
        assert_eq!(
            body.command.concat(),
            path,
            "every character of the path kept"
        );
        let rejoined = body.message.concat();
        assert!(rejoined.contains(&path), "every character kept in message");
        let grown = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&with_path, ("", false), false),
            (0, false, None),
        );
        let expected = lower(&body).unsigned_abs();
        assert_eq!(grown.units(), (SURFACE.0, SURFACE.1 + expected));
        // The real-or-fake note is drawn in `--text-dim` and grows the box
        // without cutting when longer than one line (ADR 119, finding 2).
        let note_row = (
            MARGIN,
            MARGIN + 28 + MESSAGE_LINE,
            SIZE.0 - MARGIN.unsigned_abs() * 2,
            20,
        );
        let bg = argb(theme.style(Part::Password, States::NONE).background);
        let baseline = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&short, ("", false), false),
            (0, false, None),
        );
        assert!(
            pixels(&baseline, note_row).iter().any(|&p| p != bg),
            "real-or-fake note drawn under the message"
        );
        let mut long_note = asking();
        long_note.labels.note = "Everything else on every screen is dimmed, and Super does \
            nothing while this sealed box is up so you can tell it from a fake."
            .to_owned();
        let long_body = wrapped(&mut text, &theme, &long_note);
        assert!(long_body.note.len() > 1, "long note wraps cleanly");
        assert!(lower(&long_body) > 0, "box grows for multi-line note");
    }

    #[test]
    fn the_field_says_whose_password_it_wants_or_what_pam_asks() {
        let labels = asking().labels;
        assert_eq!(label("Password: ", &labels), "Password for rafal");
        assert_eq!(label("password:", &labels), "Password for rafal");
        assert_eq!(label("Verification code: ", &labels), "Verification code");
        // In the user's language, where it has the words.
        let polish = Labels::of(
            &Words::in_languages(&ASK, &["pl".to_owned()]),
            "rafal",
            false,
        );
        assert_eq!(label("Password: ", &polish), "Hasło użytkownika rafal");
        assert_eq!(polish.cancel, "Anuluj");
        let other = Labels::of(&Words::in_languages(&ASK, &[]), "root", true);
        assert_eq!(
            label("Password: ", &other),
            "Password for root (another account)"
        );
    }

    #[test]
    fn what_is_typed_is_shown_as_dots_unless_it_may_be_seen() {
        assert_eq!(shown("zażółć", false), "\u{2022}".repeat(6));
        assert_eq!(shown("zażółć", true), "zażółć");
        assert_eq!(shown("", false), "");
    }

    #[test]
    fn the_button_that_goes_on_is_in_the_colour_of_what_is_picked_out() {
        let theme = Theme::default();
        let mut text = Text::new();
        let canvas = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&asking(), ("secret", false), false),
            (0, false, None),
        );
        let picked = theme.style(Part::PasswordButton, States::NONE.with(State::Active));
        let unpicked = theme.style(Part::PasswordButton, States::NONE);
        let (x, y) = on((GO.0 + 4, GO.1 + 2));
        assert_eq!(canvas.at(x, y), argb(picked.background));
        let (x, y) = on((CANCEL.0 + 4, CANCEL.1 + 2));
        assert_eq!(canvas.at(x, y), argb(unpicked.background));
        assert_eq!(canvas.units(), SURFACE);
        // Being checked, the field is not being typed into.
        let checking = Asking {
            checking: true,
            ..asking()
        };
        let other = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&checking, ("secret", false), true),
            (0, false, None),
        );
        let field = |states| theme.style(Part::PasswordInput, states).border.top.color;
        assert_ne!(
            field(States::NONE),
            field(States::NONE.with(State::Focused))
        );
        let (x, y) = on((FIELD.0, FIELD.1 + 16));
        assert_ne!(canvas.at(x, y), other.at(x, y));
        // What is typed is dim while it is checked, and only then.
        let ink = |states| argb(theme.style(Part::PasswordInput, states).color);
        let dim = ink(States::NONE.with(State::Disabled));
        assert_ne!(dim, ink(States::NONE));
        let field = |canvas: &Canvas| {
            pixels(canvas, FIELD)
                .into_iter()
                .filter(|p| *p == dim)
                .count()
        };
        assert!(field(&other) > 0);
        assert_eq!(field(&canvas), 0);
        // Authenticate says it takes no press while checking (finding 22 of
        // the review of 26 November 2026), while Cancel stays open (#318).
        let off = States::NONE.with(State::Disabled);
        let disabled = theme.style(Part::PasswordButton, off.with(State::Active));
        assert_ne!(disabled.background, picked.background);
        let (x, y) = on((GO.0 + 4, GO.1 + 2));
        assert_eq!(other.at(x, y), argb(disabled.background));
        let (x, y) = on((CANCEL.0 + 4, CANCEL.1 + 2));
        assert_eq!(other.at(x, y), argb(unpicked.background));
    }

    #[test]
    fn what_is_typed_when_all_of_it_is_chosen_is_drawn_on_the_themes_mark() {
        let theme = Theme::default();
        let mut text = Text::new();
        let mut drawn = |marked: bool| {
            paint(
                &theme,
                &mut text,
                Scale::ONE,
                (&asking(), ("secret", marked), false),
                (0, false, None),
            )
        };
        let (plain, marked) = (drawn(false), drawn(true));
        let typing = States::NONE.with(State::Focused);
        let mark = theme.style(Part::PasswordSelection, typing);
        // Just inside where the text begins, above its dots.
        let (left, top, ..) = FIELD;
        let corner = (left + 9, top + 7, 1, 1);
        assert_eq!(pixels(&marked, corner), [argb(mark.background)]);
        assert_ne!(pixels(&plain, corner), [argb(mark.background)]);
    }

    #[test]
    fn a_line_shows_where_the_next_character_goes_while_one_may_be_typed() {
        let theme = Theme::default();
        let mut text = Text::new();
        let field = |states| theme.style(Part::PasswordInput, states);
        let ink = argb(field(States::NONE.with(State::Focused)).color);
        // The first column of the field's text, half way down.
        let (left, top, _, down) = FIELD;
        let start = (left + 8, top + 6, 1, down - 12);
        let middle = (left + 8, top + down.cast_signed() / 2, 1, 1);
        let mut drawn = |asked: &Asking, typed: &str| {
            paint(
                &theme,
                &mut text,
                Scale::ONE,
                (asked, (typed, false), false),
                (0, false, None),
            )
        };
        let empty = drawn(&asking(), "");
        assert_eq!(pixels(&empty, middle), [ink], "at the start, nothing typed");
        assert_ne!(pixels(&empty, start)[0], ink, "short of the field's top");
        // Once something is typed, it is after it.
        let typed = drawn(&asking(), "secret");
        let after = (left + 8 + 40, top + 6, 120, down - 12);
        let between = |canvas: &Canvas| pixels(canvas, after).iter().filter(|&&p| p == ink).count();
        assert!(between(&typed) > 0);
        // However much is typed, it stays in the field, short of the eye.
        let long = drawn(&asking(), &"x".repeat(200));
        let last = (left + 8 + 352 - 1, top + down.cast_signed() / 2, 1, 1);
        assert_eq!(pixels(&long, last), [ink]);
        // While what was typed is being checked, there is none.
        let checking = Asking {
            checking: true,
            ..asking()
        };
        let checked = drawn(&checking, "");
        assert_eq!(
            pixels(&checked, middle),
            [argb(field(States::NONE).background)]
        );
    }

    #[test]
    fn the_eye_is_open_or_struck_through_and_not_there_when_nothing_is_hidden() {
        let theme = Theme::default();
        let mut text = Text::new();
        let ink = argb(
            theme
                .style(Part::PasswordInput, States::NONE.with(State::Focused))
                .color,
        );
        let at = |open: bool, asked: &Asking| {
            let canvas = paint(
                &theme,
                &mut Text::new(),
                Scale::ONE,
                (asked, ("", false), open),
                (0, false, None),
            );
            pixels(&canvas, EYE)
        };
        let hidden = at(false, &asking());
        let showing = at(true, &asking());
        assert!(
            hidden.contains(&ink) && showing.contains(&ink),
            "an eye is drawn"
        );
        assert_ne!(hidden, showing, "struck through, or not");
        // Its corner is where the stroke is, and only that.
        let corner = |eye: &[u32]| eye[EYE.2 as usize + 1];
        assert_ne!(corner(&hidden), corner(&showing));
        let open = Asking {
            open: true,
            ..asking()
        };
        let none = at(false, &open);
        assert!(!none.contains(&ink), "nothing to hide, no eye");
        // At a scale of two it is as sharp.
        let large = paint(
            &theme,
            &mut text,
            Scale::new(2.0),
            (&asking(), ("", false), false),
            (0, false, None),
        );
        assert_eq!(large.units(), SURFACE);
    }

    #[test]
    fn the_eye_says_what_it_does_while_the_pointer_is_on_it() {
        let labels = asking().labels;
        assert_eq!(eye_says(&labels, false), "Show the password");
        assert_eq!(eye_says(&labels, true), "Hide the password");
        let theme = Theme::default();
        let mut text = Text::new();
        // Under the end of the field, where what was said is not.
        let below = (
            FIELD.0 + FIELD.2.cast_signed() - 60,
            FIELD.1 + FIELD.3.cast_signed() + 4,
            60,
            24,
        );
        let away = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&asking(), ("", false), false),
            (0, false, None),
        );
        let over = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&asking(), ("", false), false),
            (0, true, None),
        );
        assert_ne!(pixels(&away, below), pixels(&over, below));
        // Nothing to hide, nothing to say.
        let open = Asking {
            open: true,
            ..asking()
        };
        let still = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&open, ("", false), false),
            (0, false, None),
        );
        let quiet = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&open, ("", false), false),
            (0, true, None),
        );
        assert_eq!(pixels(&still, below), pixels(&quiet, below));
    }

    #[test]
    fn what_was_typed_is_wiped() {
        let mut typed = "secret".to_owned();
        wipe(&mut typed);
        assert_eq!(typed, "");
    }

    #[test]
    fn an_error_and_caps_lock_are_drawn_together_with_their_signs_and_colours() {
        let theme = Theme::default();
        let mut text = Text::new();
        let danger = argb(theme.danger());
        let warning = argb(theme.warning());
        let row = (
            MARGIN,
            FIELD.1 + FIELD.3.cast_signed() + 8,
            SIZE.0 - MARGIN.unsigned_abs() * 2,
            20,
        );
        let has = |canvas: &Canvas, colour: u32| pixels(canvas, row).contains(&colour);

        // Caps Lock alone draws its warning sign and notice in `--warning`.
        let plain = asking();
        let lines = wrapped(&mut text, &theme, &plain);
        let caps_only = paint_lines(
            &theme,
            &mut text,
            Scale::ONE,
            &lines,
            (&plain, ("", false), false),
            (0, false, None),
            (true, Some(&plain.labels.caps_lock), KeyNames::Signs),
        );
        assert!(has(&caps_only, warning), "Caps Lock drawn in --warning");
        assert!(!has(&caps_only, danger), "no error drawn");

        // Error and Caps Lock together draw both `--danger` and `--warning`
        // on the same line under the field (#180, finding 9).
        let wrong = Asking {
            said: "That did not work. Try again.".to_owned(),
            error: true,
            ..asking()
        };
        let both = paint_lines(
            &theme,
            &mut text,
            Scale::ONE,
            &lines,
            (&wrong, ("", false), false),
            (0, false, None),
            (true, Some(&wrong.labels.caps_lock), KeyNames::Words),
        );
        assert!(has(&both, danger), "error drawn in --danger");
        assert!(has(&both, warning), "Caps Lock kept beside the error");
        // Foot hint renders differently when Esc is drawn as a key vs named
        // in words, and focused field is ringed 2 px outside FIELD (findings 10 & 12).
        let foot_hint = (
            MARGIN,
            CANCEL.1,
            (CANCEL.0 - MARGIN - 8).unsigned_abs(),
            CANCEL.3,
        );
        assert_ne!(
            pixels(&caps_only, foot_hint),
            pixels(&both, foot_hint),
            "Esc keycap vs word hint at the foot"
        );
        let ring = argb(
            theme
                .style(Part::PasswordInput, States::NONE.with(State::Focused))
                .outline
                .color,
        );
        let (rx, ry) = on((FIELD.0 - 3, FIELD.1 + 16));
        assert_eq!(
            caps_only.at(rx, ry),
            ring,
            "focused field ringed 2 px outside its border"
        );

        // Neutral PAM info draws without error or warning colours.
        let info = Asking {
            said: "Touch the key".to_owned(),
            error: false,
            ..asking()
        };
        let neutral = paint_lines(
            &theme,
            &mut text,
            Scale::ONE,
            &lines,
            (&info, ("", false), false),
            (0, false, None),
            (true, None, KeyNames::Signs),
        );
        assert!(!has(&neutral, danger) && !has(&neutral, warning));
        assert_ne!(
            pixels(&neutral, row),
            pixels(
                &paint(
                    &theme,
                    &mut text,
                    Scale::ONE,
                    (&plain, ("", false), false),
                    (0, false, None),
                ),
                row
            )
        );
    }

    #[test]
    fn another_account_is_marked_and_switch_user_is_drawn_when_several_may_answer() {
        let theme = Theme::default();
        let mut text = Text::new();
        let warning = argb(theme.warning());
        assert_eq!(Account::of(false, false), Account::Own);
        assert_eq!(Account::of(true, false), Account::Other);
        assert_eq!(Account::of(false, true), Account::OwnAmongOthers);
        assert_eq!(Account::of(true, true), Account::OtherAmongOthers);

        let plain = asking();
        let single = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&plain, ("", false), false),
            (0, false, None),
        );
        let another = Asking {
            user: "root".to_owned(),
            account: Account::OtherAmongOthers,
            labels: Box::new(Labels::of(&Words::in_languages(&ASK, &[]), "root", true)),
            ..asking()
        };
        let multi = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&another, ("", false), false),
            (0, false, Some(Button::Switch)),
        );
        let label_row = (MARGIN, SWITCH.1, SIZE.0 - MARGIN.unsigned_abs() * 2, 24);
        assert!(
            pixels(&multi, label_row).contains(&warning),
            "other-account label highlighted in --warning"
        );
        assert_ne!(
            pixels(&multi, SWITCH),
            pixels(&single, SWITCH),
            "Switch user button drawn when multiple admins exist"
        );
        // A longer username wraps its `(another account)` label rather than
        // truncating it, and Polish `Zmień konto` fits inside SWITCH.
        let long_admin = Asking {
            user: "administrator".to_owned(),
            account: Account::OtherAmongOthers,
            labels: Box::new(Labels::of(
                &Words::in_languages(&ASK, &[]),
                "administrator",
                true,
            )),
            ..asking()
        };
        let long_body = wrapped(&mut text, &theme, &long_admin);
        assert!(
            long_body.label.len() > 1,
            "long other-account label wraps instead of cutting: {:?}",
            long_body.label
        );
        assert!(
            long_body.label.join(" ").contains("(another account)"),
            "warning suffix preserved in full"
        );
        assert_eq!(
            lower(&long_body),
            body_lower(&long_body)
                + MESSAGE_LINE * i32::try_from(long_body.label.len() - 1).unwrap()
        );
        let polish = Labels::of(&Words::in_languages(&ASK, &["pl".to_owned()]), "root", true);
        let bfont = theme.font(Part::PasswordButton, States::NONE);
        assert!(
            text.measure(&polish.switch_user, bfont) + 16 <= SWITCH.2,
            "Polish switch-user label '{}' fits inside {} px",
            polish.switch_user,
            SWITCH.2
        );
    }
}
