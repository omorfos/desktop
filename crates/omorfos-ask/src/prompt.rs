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
use std::time::{Duration, Instant};

use omorfos_config::{Color, KeyNames, Part, State, States, Store, Style, Theme};
use omorfos_i18n::{Value, Words};
use omorfos_shell::pasting::{Forms, Pasting};
use omorfos_shell::shake::{FRAME, SHAKE, SHAKING, shaken};
use omorfos_shell::sheet::Sheet;
use omorfos_shell::typing::{Key, Repeat, Typing};
use omorfos_shell::whole;
use omorfos_ui::scrolling::{self, scrollbar, shade_share};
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
use crate::layout::{Layout, WIDTH, hint};

/// How far in from the right edge of the box the bar is that says where in
/// it one is, in the box's padding, clear of what it says.
const BAR_IN: u32 = 8;

/// How far a turn of Page Up or Page Down leaves of what was shown, for
/// the eye to keep its place by.
const PAGE_KEEPS: u32 = 40;

/// The left button of a mouse, as Linux numbers it.
const LEFT_BUTTON: u32 = 0x110;

/// Page Up and Page Down, as Linux numbers them, which scroll a box too
/// tall for its screen.
const PAGE_UP: u32 = 104;
const PAGE_DOWN: u32 = 109;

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

/// How a box went: answered, or without an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Went {
    /// The user answered it.
    Answered,
    /// It went without the user answering, as when polkit withdraws what
    /// it asked, GnuPG's pinentry goes, the helper that checks cannot be
    /// started, or the box kept for a new passphrase again was not asked
    /// again in time: the user may still be typing into it.
    Unanswered,
}

/// How long the keyboard is to have been quiet before a box put up in
/// place of one that went unanswered takes a key: the half second the
/// compositor holds the keyboard back for (ADR 48).
const QUIET: Duration = Duration::from_millis(500);

/// A box put up in place of one that went unanswered, waiting for the
/// keyboard to be quiet before it takes a key (ADR 48, addendum of 11
/// December 2026).
#[derive(Debug, Default)]
struct Quiet {
    /// The keys seen down since the box had the keyboard.
    down: Vec<u32>,
    /// Since when no key has been seen to go down or up, counted from the
    /// box having the keyboard; none while it has not.
    since: Option<Instant>,
    /// The keyboard's events read when the compositor was last asked,
    /// once the keyboard had been quiet long enough, to answer after all
    /// it had sent before; none while it has answered.
    asked: Option<u64>,
    /// Whether the compositor answered with no key read meanwhile: every
    /// key read after was sent after.
    settled: bool,
}

impl Quiet {
    /// Whether the keyboard has been quiet long enough by `now`.
    fn over(&self, now: Instant) -> bool {
        self.down.is_empty() && self.since.is_some_and(|since| now >= since + QUIET)
    }

    /// At the end of a turn at `now`, `heard` of the keyboard's events
    /// read so far: what to ask the compositor to answer after all it has
    /// sent, if the keyboard has been quiet long enough and it has not
    /// been asked already. Keys are counted as seen when read, and may be
    /// read late, as when the box's loop was stopped, the machine busy, or
    /// the compositor keeping them back behind what the box had not yet
    /// read: the wait ends only once all that was sent before it is
    /// known to have been read.
    fn asking(&mut self, now: Instant, heard: u64) -> Option<u64> {
        let ask = !self.settled && self.asked.is_none() && self.over(now);
        let asking = ask.then_some(heard);
        self.asked = self.asked.or(asking);
        asking
    }

    /// Takes in the compositor answering what was asked with `asked` of
    /// the keyboard's events read, `heard` read now: the wait is over if
    /// none came meanwhile, and to be asked again once quiet if any did.
    /// An answer to what another box asked is not for this one.
    fn answered(&mut self, asked: u64, heard: u64) {
        let mine = self.asked == Some(asked);
        self.asked = self.asked.filter(|_| !mine);
        self.settled |= mine && asked == heard;
    }

    /// When a turn would ask the compositor, if no key comes first.
    fn deadline(&self) -> Option<Instant> {
        let quiet = !self.settled && self.asked.is_none() && self.down.is_empty();
        self.since.filter(|_| quiet).map(|since| since + QUIET)
    }

    /// Takes in `code` going down, or up, at `now`: either puts the end
    /// off, once the box has the keyboard; until then, what comes is for
    /// the box before, and the wait has not begun.
    fn seen(&mut self, code: u32, down: bool, now: Instant) {
        self.down.retain(|held| *held != code);
        if down {
            self.down.push(code);
        }
        self.since = self.since.and(Some(now));
    }

    /// Takes in the box having the keyboard at `now`, with `held` down as
    /// the compositor says, its keys as `wl_keyboard.enter` writes them:
    /// what was down before is known only by what it says now. Losing the
    /// keyboard needs nothing taken in, as no key comes until it is had
    /// again.
    fn entered(&mut self, held: &[u8], now: Instant) {
        let (keys, _) = held.as_chunks::<4>();
        self.down = keys.iter().map(|key| u32::from_ne_bytes(*key)).collect();
        self.since = Some(now);
        self.settled = false;
    }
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

// The shared eye and signs before what went wrong and before "Caps Lock is
// on" (#180, finding 9).
use omorfos_ui::sign::{
    GAP as SIGN_GAP, SIZE as SIGN, caps as paint_caps_sign, error as paint_error_sign,
    eye as paint_eye,
};

/// Paints what was said under the field (an error in `--danger` after its
/// sign, or neutral info in `--text-dim`) and, while Caps Lock is on, its
/// notice in `--warning` after its sign — both on the same line when both
/// are shown (#180, finding 9).
fn paint_under_field(
    canvas: &mut Canvas,
    (text, theme, scale): (&mut Text, &Theme, Scale),
    (asking, caps): (&Asking, Option<&str>),
    (left, top, row_room, tall): Area,
) {
    let font = theme.font(Part::PasswordDetail, States::NONE);
    // Each sign in the middle of the row, down it.
    let sign_top = top.saturating_add_unsigned(tall.saturating_sub(SIGN) / 2);
    let mut said_room = row_room;
    if let Some(caps) = caps {
        let ink = theme.warning();
        let wide = SIGN + SIGN_GAP + text.measure(caps, font);
        let at = if asking.said.is_empty() {
            left
        } else {
            said_room = row_room.saturating_sub(wide + 8);
            left + row_room.saturating_sub(wide).cast_signed()
        };
        paint_caps_sign(canvas, ((at, sign_top, SIGN, SIGN), scale), ink);
        let caps_room = row_room
            .saturating_sub((at - left).unsigned_abs())
            .saturating_sub(SIGN + SIGN_GAP);
        let words = (at + (SIGN + SIGN_GAP).cast_signed(), top, caps_room, tall);
        text.draw(canvas, caps, words, ink, font);
    }
    if !asking.said.is_empty() {
        let (x, room, ink) = if asking.error {
            let ink = theme.danger();
            paint_error_sign(canvas, ((left, sign_top, SIGN, SIGN), scale), ink);
            (
                left + (SIGN + SIGN_GAP).cast_signed(),
                said_room.saturating_sub(SIGN + SIGN_GAP),
                ink,
            )
        } else {
            (
                left,
                said_room,
                theme.style(Part::PasswordDetail, States::NONE).color,
            )
        };
        text.draw(canvas, &asking.said, (x, top, room, tall), ink, font);
    }
}

/// Moves `area` by `by` units, along and down.
const fn moved((left, top, across, down): Area, by: (i32, i32)) -> Area {
    (left + by.0, top + by.1, across, down)
}

/// Paints what the box says it is, the wrapped message, any monospace
/// `program` command, and the real-or-fake note under them in
/// `--text-dim`, each line where `laid` has it.
fn paint_detail(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    laid: &Layout,
    by: (i32, i32),
) {
    let whole = theme.style(Part::Password, States::NONE);
    let head = theme.font(Part::Password, States::NONE);
    let detail = theme.style(Part::PasswordDetail, States::NONE);
    let font = theme.font(Part::PasswordDetail, States::NONE);
    let mono = theme.monospace_font(Part::PasswordDetail, States::NONE);
    let lines = &laid.lines;
    let parts = [
        (&lines.heading, &laid.heading, whole.color, head),
        (&lines.message, &laid.message, detail.color, font),
        (&lines.command, &laid.command, detail.color, &mono),
        (&lines.note, &laid.note, detail.color, font),
    ];
    for (said, areas, ink, font) in parts {
        for (said, area) in said.iter().zip(areas) {
            text.draw(canvas, said, moved(*area, by), ink, font);
        }
    }
}

/// Paints the field's wrapped label row(s) and, when polkit offered several
/// administrators, the Switch user button beside it (ADR 119, finding 14).
fn paint_label(
    canvas: &mut Canvas,
    (text, theme): (&mut Text, &Theme),
    (asking, laid, focused): (&Asking, &Layout, Option<Button>),
    by: (i32, i32),
) {
    let detail = theme.style(Part::PasswordDetail, States::NONE);
    let font = theme.font(Part::PasswordDetail, States::NONE);
    if let Some(switch) = laid.switch {
        let states = States::NONE
            .when(State::Focused, focused == Some(Button::Switch))
            .when(State::Disabled, asking.checking);
        let (style, bfont) = omorfos_ui::button_look(theme, Part::PasswordButton, states);
        omorfos_ui::button(
            canvas,
            text,
            (&style, bfont),
            (&asking.labels.switch_user, moved(switch, by)),
        );
    }
    let label_ink = if asking.account.is_other() {
        theme.warning()
    } else {
        detail.color
    };
    for (said, area) in laid.lines.label.iter().zip(&laid.label) {
        text.draw(canvas, said, moved(*area, by), label_ink, font);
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
    let laid = Layout::of(text, (theme, KeyNames::Signs), asked.0, None);
    paint_laid(
        theme,
        text,
        scale,
        &laid,
        asked,
        ((looks.0, 0), looks.1, looks.2),
        (true, None, KeyNames::Signs),
    )
}

/// Paints the box as [`paint`] does, as it was laid out in `laid` when it
/// was asked: wrapping its lines for each frame held the box back as it
/// shook. It is drawn `shift` units from where it rests and scrolled
/// `scrolled` units down, as much of it as its window has room for, with
/// the thin bar that says where in it one is and a shade at each edge with
/// more past it, while there is more. The cursor is drawn only if the
/// `cursor` half of its blink is the one it is shown in, `caps` is drawn
/// under the field while Caps Lock is on, and `key_names` chooses whether
/// `Esc` at the foot is drawn as a key or named in words.
fn paint_laid(
    theme: &Theme,
    text: &mut Text,
    scale: Scale,
    laid: &Layout,
    (asking, (typed, marked), open): (&Asking, (&str, bool), bool),
    ((shift, scrolled), on_eye, focused): ((i32, u32), bool, Option<Button>),
    (cursor, caps, key_names): (bool, Option<&str>, KeyNames),
) -> Canvas {
    let (width, height) = laid.surface();
    let mut canvas = Canvas::scaled(width, height, scale);
    // The box whole, as far up as it is scrolled: what is past its window
    // falls off the canvas.
    let by = (SHAKE + shift, laid.down - scrolled.cast_signed());
    let whole_box = theme.style(Part::Password, States::NONE);
    canvas.draw_box(moved((0, 0, laid.size.0, laid.size.1), by), &whole_box);
    paint_detail(&mut canvas, text, theme, laid, by);
    paint_label(&mut canvas, (text, theme), (asking, laid, focused), by);
    let (field_area, eye) = (laid.field, laid.eye);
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
    canvas.draw_box(moved(field_area, by), &field);
    let font = theme.font(Part::PasswordInput, typing);
    let (left, top, across, down) = field_area;
    // The text stops short of the eye.
    let short = across.saturating_sub(eye.2 + 24);
    let within = moved((left + 8, top + 6, short, down.saturating_sub(12)), by);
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
        paint_eye(&mut canvas, (moved(eye, by), scale), field.color, open);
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
        canvas.draw_box(moved(eye, by), &ring);
    }
    paint_under_field(
        &mut canvas,
        (text, theme, scale),
        (asking, caps),
        moved(laid.under, by),
    );
    // The foot's hairline and its hint that Escape gives up, in
    // `--text-dim`, beside the buttons or over them (ADR 119, finding 12).
    let said = hint(&asking.labels, key_names);
    let across = (moved(laid.foot, by), laid.hint);
    omorfos_ui::legend::paint(&mut canvas, (text, theme), &said, across);
    paint_buttons(&mut canvas, theme, text, (asking, focused), (laid, by));
    if (on_eye || focused == Some(Button::Show)) && !asking.open {
        let says = eye_says(&asking.labels, open);
        paint_tooltip(&mut canvas, theme, text, (says, moved(field_area, by)));
    }
    paint_scrolling(&mut canvas, (theme, scale), (laid, scrolled), by.0);
    canvas
}

/// Paints, over a box too tall for its window, the shade at each edge of
/// the window with more past it, as far as it is scrolled from that edge,
/// and at its right the thin bar that says where in it one is, as "About"
/// has them over what it lists (ADR 123); nothing over a box shown whole.
fn paint_scrolling(
    canvas: &mut Canvas,
    (theme, scale): (&Theme, Scale),
    (laid, scrolled): (&Layout, u32),
    by: i32,
) {
    let (list, window) = (laid.size.1, laid.window);
    let Some((down, tall)) = scrollbar(f64::from(scrolled), list, window) else {
        return;
    };
    let shade = theme.style(Part::AboutShade, States::NONE);
    let depth = shade.height.min(window / 2);
    let hidden = f64::from(laid.hidden());
    let shares = shade_share(f64::from(scrolled), hidden, f64::from(depth));
    let (over, under) = scrolling::shade(laid.size.0, depth, shade.color, scale);
    let foot = laid.down + (window - depth).cast_signed();
    for (glow, share, top) in [(over, shares.0, laid.down), (under, shares.1, foot)] {
        // Each of its pixels over the box, as much of it as its share.
        let (left, top) = (scale.pixels(by), scale.pixels(top));
        let tint = Color {
            alpha: u8::MAX,
            ..shade.color
        };
        for y in 0..glow.height() {
            for x in 0..glow.width() {
                let alpha = f64::from(glow.at(x, y) >> 24) * f64::from(share);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a share from 0 to 1 of an alpha from 0 to 255"
                )]
                let coverage = alpha.round() as u8;
                canvas.blend(
                    left + x.cast_signed(),
                    top + y.cast_signed(),
                    tint,
                    coverage,
                );
            }
        }
    }
    // The bar in the padding at the box's right, and no wider than that,
    // whatever the theme has it be: it is never over what the box says.
    let bar = theme.style(Part::AboutScrollbar, States::NONE);
    let padding = theme.style(Part::Password, States::NONE).inset().right;
    let wide = bar.min_width.clamp(1, padding.max(1));
    let within = BAR_IN.min(padding.saturating_sub(wide));
    let left = by + laid.size.0.saturating_sub(within + wide).cast_signed();
    let top = laid.down + down.cast_signed();
    canvas.draw_box((left, top, wide, tall), &bar);
}

/// Paints the button that gives up and the one that goes on, where `laid`
/// has them, moved `by`: the second picked out, and the one the keyboard
/// is on, `focused`, as such.
fn paint_buttons(
    canvas: &mut Canvas,
    theme: &Theme,
    text: &mut Text,
    (asking, focused): (&Asking, Option<Button>),
    (laid, by): (&Layout, (i32, i32)),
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
        (laid.cancel, cancel, on_it(Button::Cancel, States::NONE)),
        (
            laid.go,
            asking.go.as_str(),
            on_it(Button::Go, picked).when(State::Disabled, asking.checking),
        ),
    ];
    for (area, label, states) in buttons {
        let (style, font) = omorfos_ui::button_look(theme, Part::PasswordButton, states);
        omorfos_ui::button(canvas, text, (&style, font), (label, moved(area, by)));
    }
}

/// Paints what the eye is for, under the field at `field`, ending where it
/// does, as tall as its words.
fn paint_tooltip(
    canvas: &mut Canvas,
    theme: &Theme,
    text: &mut Text,
    (says, (field_left, field_top, field_across, field_down)): (&str, Area),
) {
    let style = theme.style(Part::Tooltip, States::NONE);
    let font = theme.font(Part::Tooltip, States::NONE);
    let across = text.measure(says, font) + 16;
    let right = field_left + field_across.cast_signed();
    let area = (
        right - across.cast_signed(),
        field_top + field_down.cast_signed() + 4,
        across,
        font.line() + 6,
    );
    canvas.draw_box(area, &style);
    let (left, top, across, down) = area;
    text.draw(
        canvas,
        says,
        (left + 8, top + 3, across - 16, down - 6),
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
    /// How wide and how tall the compositor last said it may be, of what
    /// was asked for: all of it, or as much as its screen has room for.
    room: (Option<u32>, Option<u32>),
    /// Whether it has been drawn, and so seen where it is scrolled to.
    drawn: bool,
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

/// What the box was last laid out for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum LaidFor {
    /// Not what is asked now: it is to be laid out before it is drawn.
    Another,
    /// What is asked now, with as much room as the compositor had said,
    /// if it had.
    This((Option<u32>, Option<u32>)),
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
    /// Where everything of the box is, its words wrapped, laid out once as
    /// it is asked and again when the compositor says how much room there
    /// is for it.
    laid: Layout,
    /// What it was laid out for.
    laid_for: LaidFor,
    /// How far down the box is scrolled, where it is too tall for its
    /// screen, in units; and what of the wheel's turning has not yet come
    /// to a whole unit.
    scrolled: u32,
    wheel: f64,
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
    /// While a box put up in place of one that went unanswered waits for
    /// the keyboard to be quiet.
    quiet: Option<Quiet>,
    /// How many of the keyboard's events have been read that may put off
    /// the end of that wait, or begin it: keys, and the keyboard had.
    heard: u64,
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
        // In place of a box that went unanswered, no key is taken, Escape
        // neither, until the compositor has answered after the keyboard was
        // quiet, no key read meanwhile: each key seen, sent before the box
        // is shown too, puts that off (ADR 48).
        if let Some(quiet) = &mut self.quiet {
            if !quiet.settled {
                quiet.seen(code, true, self.now);
                return;
            }
            self.quiet = None;
        }
        // A key is for what is asked only if it went to the box shown for
        // it, and before it was answered: one after Enter in the same turn,
        // to a box gone, or to the next before it is shown, would be kept
        // for what is asked next (#348).
        let on = self.keyboard_on.as_ref();
        if self.answer.is_some() || !self.shown_on(on, false) {
            return;
        }
        // Page Up and Page Down scroll a box too tall for its screen, and
        // do nothing else: the keyboard stays where it is. They do so while
        // what was typed is checked too, answering nothing; and like any
        // other key, a key held down stops being done again.
        if matches!(code, PAGE_UP | PAGE_DOWN) {
            self.repeat.pressed(code, false, self.now);
            let page = self.laid.window.saturating_sub(PAGE_KEEPS).max(1);
            let to = if code == PAGE_DOWN {
                self.scrolled.saturating_add(page)
            } else {
                self.scrolled.saturating_sub(page)
            };
            self.scroll_to(to);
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
        // And what the keyboard is then on, or is moved to, is scrolled to.
        let shows = matches!(
            key,
            Key::Typed(_) | Key::Back(_) | Key::All | Key::Paste | Key::Next | Key::Previous
        );
        self.act(key);
        if shows {
            self.reveal();
        }
    }

    /// Scrolls the box to `to` units down, or as near as it goes.
    fn scroll_to(&mut self, to: u32) {
        let to = to.min(self.laid.hidden());
        self.stale |= to != self.scrolled;
        self.scrolled = to;
    }

    /// Scrolls the box as the wheel is turned `by` units, a whole unit at
    /// a time, keeping what is left over for the next turn.
    fn scroll(&mut self, by: f64) {
        self.wheel += by;
        let units = whole(self.wheel);
        self.wheel -= f64::from(units);
        self.scroll_to(self.scrolled.saturating_add_signed(units));
    }

    /// Scrolls the box, no further than it has to go, so that what the
    /// keyboard is on is in its window: the button it is on, or the field.
    fn reveal(&mut self) {
        self.scroll_to(self.revealed());
    }

    /// How far down the box is to be scrolled for what the keyboard is on
    /// to be in its window: the button it is on; or the field, with the
    /// line under it that says what went wrong.
    fn revealed(&self) -> u32 {
        let button = self.focus().and_then(|button| self.laid.place(button));
        button.map_or_else(
            || self.laid.typing(self.scrolled),
            |area| self.laid.showing(self.scrolled, area),
        )
    }

    /// Does what `key` does to what is typed, the buttons and the answer.
    fn act(&mut self, key: Key) {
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
            // undo; nor a window to close, a box that asks being none.
            Key::Up
            | Key::Down
            | Key::Delete(_)
            | Key::Move { .. }
            | Key::Undo
            | Key::Redo
            | Key::Copy
            | Key::Cut
            | Key::Close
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
    /// less the room the box shakes in and as far down the box as it is
    /// scrolled, among those currently shown.
    fn pointed(&self) -> Option<Button> {
        self.over
            .and_then(|at| self.laid.pointed(at, self.scrolled))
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
        let config = self.store.current();
        let theme = &config.theme;
        let key_names = config.general.appearance.key_names;
        // Laid out as it is asked, and again once the compositor has said
        // how much room its screen has for it.
        let seen = self.face.as_ref().map(|face| (face.room, face.drawn));
        let (room, drawn) = seen.unwrap_or_default();
        if self.laid_for != LaidFor::This(room) {
            // A box on the screen whose room has changed keeps what the
            // keyboard is on in sight, if it was: a screen made shorter
            // does not leave the button the keyboard is on past its foot.
            // And one that says what went wrong goes to where it says so.
            let resized = self.laid_for != LaidFor::Another;
            let kept = resized && self.revealed() == self.scrolled;
            self.laid = Layout::within(&mut self.text, (theme, key_names), asking, room);
            self.laid_for = LaidFor::This(room);
            self.scrolled = self.scrolled.min(self.laid.hidden());
            if drawn && (kept || asking.error) {
                self.scrolled = self.revealed();
            }
        }
        let on_eye = self.pointed() == Some(Button::Show);
        let focused = self.focus();
        let asks = self.laid.asks;
        let face = self
            .face
            .get_or_insert_with(|| Face::new(globals, handle, asks, self.question));
        if !face.ready {
            return Ok(());
        }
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
        let canvas = paint_laid(
            theme,
            &mut self.text,
            face.scale,
            &self.laid,
            (asking, (&self.typed, self.marked), self.open),
            ((shift, self.scrolled), on_eye, focused),
            (cursor, caps, key_names),
        );
        // The box takes the pointer and the room it shakes in does not;
        // the compositor casts the box's shadow round that, as it goes.
        let region = globals.compositor.create_region(handle, ());
        let laid = &self.laid;
        let (across, down) = (laid.size.0.cast_signed(), laid.window.cast_signed());
        region.add(SHAKE + shift, laid.down, across, down);
        surface.set_input_region(Some(&region));
        region.destroy();
        // Asked for whole, its note with it, whatever of it is drawn: what
        // the compositor answers is then how much room its screen has.
        // And as wide as it would be, however wide it is drawn, likewise.
        let size = laid.surface();
        face.layer
            .set_size(WIDTH + 2 * SHAKE.unsigned_abs(), laid.asks);
        let put = face.sheet.put(&globals.shm, &canvas, size, handle);
        // The compositor answers once it has taken in what came before,
        // the picture among it: after every key it sent while it had not.
        if put.is_ok() && self.taken != self.question {
            self.display.sync(handle, Taken(self.question));
        }
        face.drawn = true;
        // Up from when it is first drawn, and answering nothing that goes
        // on until a moment after.
        self.answering.shown(self.now);
        put
    }
}

impl Face {
    /// Puts the box on the screen, asking for `asks` units of height for
    /// it, for the question counted `first`.
    fn new(globals: &Globals, handle: &QueueHandle<Shell>, asks: u32, first: u64) -> Self {
        let surface = globals.compositor.create_surface(handle, ());
        let layer = globals.layers.get_layer_surface(
            &surface,
            None,
            zwlr_layer_shell_v1::Layer::Overlay,
            "omorfos-ask".to_owned(),
            handle,
            (),
        );
        layer.set_size(WIDTH + 2 * SHAKE.unsigned_abs(), asks);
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
            room: (None, None),
            drawn: false,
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
                laid: Layout::default(),
                laid_for: LaidFor::Another,
                scrolled: 0,
                wheel: 0.0,
                shaking: None,
                store,
                text: Text::new(),
                typing: Typing::default(),
                blink: Blink::new(Instant::now(), still),
                stale: false,
                quiet: None,
                heard: 0,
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
            self.shell.scrolled = 0;
            self.shell.wheel = 0.0;
        }
        if afresh || asking.checking {
            self.shell.pasting = None;
        }
        // What is asked now takes nothing until the compositor has taken
        // in a picture of it (#348).
        self.shell.question = self.shell.question.wrapping_add(1);
        self.shell.laid_for = LaidFor::Another;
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

    /// Takes the box down, and forgets what was typed. One put up in
    /// place of a box that `went` unanswered takes no key until the
    /// keyboard has been quiet for half a second, as the user may still be
    /// typing into the one before.
    pub fn dismiss(&mut self, went: Went) {
        self.shell.quiet = (went == Went::Unanswered).then(Quiet::default);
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
        self.shell.scrolled = 0;
        self.shell.wheel = 0.0;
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
        let heard = self.shell.heard;
        let asking = self
            .shell
            .quiet
            .as_mut()
            .and_then(|quiet| quiet.asking(now, heard));
        if let Some(asked) = asking {
            self.shell
                .display
                .sync(&self.queue.handle(), Quieted(asked));
        }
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
    /// happened: a key held down due to be done again, the cursor due to
    /// blink, or a box put up in place of one unanswered due to ask the
    /// compositor whether all it sent has come.
    #[must_use]
    pub fn deadline(&self) -> Option<Instant> {
        let blinks = self.shell.blink.deadline(self.shell.now);
        let quiet = self.shell.quiet.as_ref().and_then(Quiet::deadline);
        let repeat = self.shell.repeat.deadline().into_iter();
        repeat.chain(blinks).chain(quiet).min()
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
        if let zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            shell.stale = true;
            layer.ack_configure(serial);
            // As wide and as tall as was asked for, or as its screen has
            // room for: none of either leaves it to the box.
            let room = ((width > 0).then_some(width), (height > 0).then_some(height));
            shell.face.iter_mut().for_each(|face| {
                face.ready = true;
                face.room = room;
            });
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
        // Which surface the keys are for is all an Enter says to it but
        // for a box waiting for the keyboard to be quiet, which takes in
        // the keys it says are held; the rest of what comes with one is not
        // needed, and it goes on to the arm for what is not.
        if let wl_keyboard::Event::Enter { surface, .. } = &event {
            shell.keyboard_on = Some(surface.clone());
        }
        let keyed = matches!(
            event,
            wl_keyboard::Event::Enter { .. } | wl_keyboard::Event::Key { .. }
        );
        shell.heard = shell.heard.wrapping_add(u64::from(keyed));
        let now = shell.now;
        if let Some(quiet) = &mut shell.quiet {
            match &event {
                wl_keyboard::Event::Enter { keys, .. } => quiet.entered(keys, now),
                wl_keyboard::Event::Key {
                    key,
                    state: WEnum::Value(wl_keyboard::KeyState::Released),
                    ..
                } => quiet.seen(*key, false, now),
                _ => {}
            }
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
            // The wheel scrolls a box too tall for its screen: the one
            // shown, as a press is taken by it, and not one answered or
            // gone.
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } if shell.answer.is_none() && shell.shown_on(shell.pointer_on.as_ref(), true) => {
                shell.scroll(value);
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

/// How many of the keyboard's events had been read, counted as
/// [`Shell::heard`] counts them, as the compositor was asked to answer
/// after all it had sent, the keyboard having been quiet long enough.
struct Quieted(u64);

impl Dispatch<wl_callback::WlCallback, Quieted> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        Quieted(asked): &Quieted,
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        let heard = shell.heard;
        shell
            .quiet
            .iter_mut()
            .for_each(|quiet| quiet.answered(*asked, heard));
    }
}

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
pub(crate) mod tests {
    use omorfos_i18n::ASK;

    use super::*;

    /// The box laid out whole, its keys drawn by their signs.
    fn laid(text: &mut Text, theme: &Theme, asking: &Asking) -> Layout {
        Layout::of(text, (theme, KeyNames::Signs), asking, None)
    }

    /// The box as it is laid out with the built-in theme.
    fn built_in() -> Layout {
        laid(&mut Text::new(), &Theme::default(), &asking())
    }

    /// How many pixels of `area` of `canvas`, in pixels, are not as the
    /// one at the left of their row, outside the area, is: its ink.
    fn ink(canvas: &Canvas, (left, top, across, down): (u32, u32, u32, u32)) -> usize {
        let rows = top..top + down;
        let inked = rows.flat_map(|y| {
            let ground = canvas.at(left - 2, y);
            (left..left + across).filter(move |x| canvas.at(*x, y) != ground)
        });
        inked.count()
    }

    #[test]
    fn at_22pt_on_a_screen_384_tall_the_box_is_on_the_screen_and_what_is_asked_is_not_cut() {
        let theme = Theme::parse("* { font-size: 22pt; }").unwrap();
        let mut text = Text::new();
        let asked = Asking {
            command: Some("/usr/bin/true --with-a-flag".to_owned()),
            ..asking()
        };
        let look = (&theme, KeyNames::Signs);
        let short = Layout::of(&mut text, look, &asked, Some(384));
        // Wholly on the screen: its surface no taller than it, and what is
        // shown of the box within the surface.
        assert_eq!(short.surface().1, 384);
        assert_eq!(short.down, 0);
        assert!(short.window <= 384, "{}", short.window);
        // Every line of what is asked and of the command is there, each
        // row as tall as its text and as wide as its words at least.
        assert_eq!(short.lines.message.join(" "), asked.message);
        assert_eq!(
            short.lines.command.concat(),
            asked.command.clone().unwrap_or_default()
        );
        let detail = theme.font(Part::PasswordDetail, States::NONE).clone();
        let mono = theme.monospace_font(Part::PasswordDetail, States::NONE);
        let parts = [
            (&short.lines.message, &short.message, &detail),
            (&short.lines.command, &short.command, &mono),
        ];
        let ground = theme.style(Part::Password, States::NONE).ground();
        let color = theme.style(Part::PasswordDetail, States::NONE).color;
        let mut checked = 0;
        for (lines, areas, font) in parts {
            assert_eq!(lines.len(), areas.len());
            for (said, area) in lines.iter().zip(areas) {
                assert!(area.3 >= font.line(), "{said}: {area:?}");
                assert!(text.measure(said, font) <= area.2, "{said}: {area:?}");
                let foot = area.1 + area.3.cast_signed();
                assert!(area.1 >= 0 && foot.unsigned_abs() <= short.size.1);
                // Scrolled to the middle of the window, clear of the shades
                // at its edges, it is drawn with as much ink as where there
                // is room to spare above and below it: none of it is cut.
                let middle = (short.window - area.3) / 2;
                let scrolled = area.1.unsigned_abs().saturating_sub(middle);
                let scrolled = scrolled.min(short.hidden());
                let canvas = paint_laid(
                    &theme,
                    &mut text,
                    Scale::ONE,
                    &short,
                    (&asked, ("", false), false),
                    ((0, scrolled), false, None),
                    (true, None, KeyNames::Signs),
                );
                let (x, y, wide, tall) = short.on_surface(*area, scrolled);
                assert!(y >= 0 && (y.unsigned_abs() + tall) <= 384, "in its window");
                let drawn = ink(&canvas, (x.unsigned_abs(), y.unsigned_abs(), wide, tall));
                let mut spare = Canvas::new(wide + 4, tall + 40);
                spare.fill((0, 0, wide + 4, tall + 40), ground);
                text.draw(&mut spare, said, (2, 0, wide, tall + 40), color, font);
                let whole = ink(&spare, (2, 0, wide, tall + 40));
                assert!(whole > 0, "{said}");
                assert_eq!(drawn, whole, "{said}");
                checked += 1;
            }
        }
        assert!(checked >= 2, "what is asked, and the command");
    }

    #[test]
    fn a_box_too_tall_for_its_window_is_drawn_scrolled_with_its_bar_and_its_shades() {
        const BAR: u32 = 0xffff_00ff;
        let bar = "dialog.about > list > scrollbar { background: #ff00ff; }\n";
        let theme = Theme::parse(bar).unwrap();
        let unshaded = format!("{bar}dialog.about > list > shade {{ color: rgba(0, 0, 0, 0); }}");
        let unshaded = Theme::parse(&unshaded).unwrap();
        let mut text = Text::new();
        let asked = asking();
        let look = (&theme, KeyNames::Signs);
        let whole = Layout::of(&mut text, look, &asked, None);
        let room = whole.size.1 - 150;
        let short = Layout::of(&mut text, look, &asked, Some(room));
        let hidden = short.hidden();
        assert!(hidden > 24, "{hidden}");
        let mut drawn = |theme: &Theme, laid: &Layout, scrolled: u32| {
            paint_laid(
                theme,
                &mut text,
                Scale::ONE,
                laid,
                (&asked, ("", false), false),
                ((0, scrolled), false, None),
                (true, None, KeyNames::Signs),
            )
        };
        let (top, end) = (drawn(&theme, &short, 0), drawn(&theme, &short, hidden));
        assert_eq!(top.units(), short.surface());
        assert_eq!(top.units().1, room);
        // The bar, inside the box at its right, clear of what it says: at
        // the top of the window, and at its foot once scrolled to the end.
        let barred = |canvas: &Canvas| {
            let all = (0..canvas.height()).flat_map(|y| (0..canvas.width()).map(move |x| (x, y)));
            let on: Vec<_> = all.filter(|&(x, y)| canvas.at(x, y) == BAR).collect();
            let rows = on.iter().map(|&(_, y)| y);
            let columns = on.iter().map(|&(x, _)| x);
            (
                rows.clone().min().zip(rows.max()),
                columns.clone().min().zip(columns.max()),
            )
        };
        let (_, tall) = scrollbar(0.0, short.size.1, room).unwrap();
        // Its ends are rounded, so that its first and last rows are faint.
        let (rows, columns) = barred(&top);
        assert_eq!(rows, Some((1, tall - 2)));
        let right = SHAKE.unsigned_abs() + WIDTH;
        let inset = theme.style(Part::Password, States::NONE).inset();
        let (first, last) = columns.unwrap();
        assert!(first >= right - inset.right && last < right, "{columns:?}");
        assert_eq!(barred(&end).0, Some((room - tall + 1, room - 2)));
        // All of it shown, there is none.
        assert_eq!(barred(&drawn(&theme, &whole, 0)), (None, None));
        // The box scrolls as one: the button that goes on is past the
        // window until it is scrolled to.
        let picked = theme.style(Part::PasswordButton, States::NONE.with(State::Active));
        let (x, y, ..) = short.on_surface(short.go, hidden);
        assert!(short.on_surface(short.go, 0).1 + 2 >= room.cast_signed());
        let at = ((x + 4).unsigned_abs(), (y + 2).unsigned_abs());
        assert_eq!(end.at(at.0, at.1), argb(picked.background));
        // A shade at each edge with more past it, and none at the other.
        let depth = theme.style(Part::AboutShade, States::NONE).height;
        let differs = |shaded: &Canvas, plain: &Canvas, rows: std::ops::Range<u32>| {
            let mut all = rows.flat_map(|y| (0..shaded.width()).map(move |x| (x, y)));
            all.any(|(x, y)| shaded.at(x, y) != plain.at(x, y))
        };
        let (plain_top, plain_end) = (
            drawn(&unshaded, &short, 0),
            drawn(&unshaded, &short, hidden),
        );
        assert!(differs(&top, &plain_top, room - depth..room), "more below");
        assert!(!differs(&top, &plain_top, 0..room - depth), "none above");
        assert!(differs(&end, &plain_end, 0..depth), "more above");
        assert!(!differs(&end, &plain_end, depth..room), "none below");
    }

    #[test]
    fn a_bar_the_theme_makes_wider_than_the_box_is_still_drawn() {
        let wide = "dialog.about > list > scrollbar { min-width: 4096px; }";
        let theme = Theme::parse(wide).unwrap();
        let mut text = Text::new();
        let asked = asking();
        let look = (&theme, KeyNames::Signs);
        let whole = Layout::of(&mut text, look, &asked, None);
        let short = Layout::of(&mut text, look, &asked, Some(whole.size.1 - 150));
        let canvas = paint_laid(
            &theme,
            &mut text,
            Scale::ONE,
            &short,
            (&asked, ("", false), false),
            ((0, 0), false, None),
            (true, None, KeyNames::Signs),
        );
        assert_eq!(canvas.units(), short.surface());
        // In the box's padding at its right, and over nothing it says.
        let inset = theme.style(Part::Password, States::NONE).inset();
        // A row across the padding at its top, where the bar begins.
        let ground = argb(theme.style(Part::Password, States::NONE).background);
        let (left, right) = (SHAKE.unsigned_abs(), SHAKE.unsigned_abs() + short.size.0);
        let padding = right - inset.right;
        let row = inset.top / 2;
        for x in left + inset.left..padding {
            assert_eq!(canvas.at(x, row), ground, "{x}");
        }
        assert!((padding..right - 1).any(|x| canvas.at(x, row) != ground));
    }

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

    pub(crate) fn asking() -> Asking {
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
    fn a_long_question_is_said_whole_and_the_box_grows_to_say_it() {
        let theme = Theme::default();
        let mut text = Text::new();
        let short = asking();
        let short_laid = laid(&mut text, &theme, &short);
        assert_eq!(short_laid.message.len(), 1, "one line");
        let long = Asking {
            message: "Authentication is needed to run `/usr/bin/true' as the super user, \
                      which is a long way of saying very little at all"
                .to_owned(),
            ..asking()
        };
        let long_laid = laid(&mut text, &theme, &long);
        let lines = &long_laid.lines;
        assert!(lines.message.len() > 1, "{:?}", lines.message);
        assert_eq!(lines.message.join(" "), long.message, "nothing left out");
        let row = long_laid.message[0].3;
        let lower_by = (row * u32::try_from(lines.message.len() - 1).unwrap()).cast_signed();
        assert_eq!(
            long_laid.size.1,
            short_laid.size.1 + lower_by.unsigned_abs()
        );
        let go = short_laid.go;
        assert_eq!(long_laid.go.1, go.1 + lower_by);
        let canvas = paint(
            &theme,
            &mut text,
            Scale::ONE,
            (&long, ("", false), false),
            (0, false, None),
        );
        assert_eq!(canvas.units(), long_laid.surface());
        // The button that goes on is drawn as much lower as it is pressed.
        let picked = theme.style(Part::PasswordButton, States::NONE.with(State::Active));
        let (x, y) = on((go.0 + 4, go.1 + 2 + lower_by));
        assert_eq!(canvas.at(x, y), argb(picked.background));
        assert_eq!(
            long_laid.button_at((go.0 + 4, go.1 + 2 + lower_by)),
            Some(Button::Go)
        );
        let (x, y) = on((go.0 + 4, go.1 + 2));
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
        let path_laid = laid(&mut text, &theme, &with_path);
        let body = &path_laid.lines;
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
        assert_eq!(grown.units(), path_laid.surface());
        let rows = body.message.len() + body.command.len() - 1;
        assert_eq!(
            path_laid.size.1,
            short_laid.size.1 + row * u32::try_from(rows).unwrap(),
            "as much taller as its lines"
        );
    }

    #[test]
    fn the_note_is_drawn_under_what_is_asked_and_a_longer_one_grows_the_box() {
        // The real-or-fake note is drawn in `--text-dim` and grows the box
        // without cutting when longer than one line (ADR 119, finding 2).
        let theme = Theme::default();
        let mut text = Text::new();
        let short = asking();
        let short_laid = laid(&mut text, &theme, &short);
        let note_row = short_laid.note[0];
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
        let noted = laid(&mut text, &theme, &long_note);
        assert!(
            noted.note.len() > short_laid.note.len(),
            "long note wraps cleanly"
        );
        assert_eq!(noted.lines.note.join(" "), long_note.labels.note);
        assert!(
            noted.size.1 > short_laid.size.1,
            "box grows for multi-line note"
        );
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
        let at = built_in();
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
        let (x, y) = on((at.go.0 + 4, at.go.1 + 2));
        assert_eq!(canvas.at(x, y), argb(picked.background));
        let (x, y) = on((at.cancel.0 + 4, at.cancel.1 + 2));
        assert_eq!(canvas.at(x, y), argb(unpicked.background));
        assert_eq!(canvas.units(), at.surface());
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
        let (x, y) = on((at.field.0, at.field.1 + 16));
        assert_ne!(canvas.at(x, y), other.at(x, y));
        // What is typed is dim while it is checked, and only then.
        let ink = |states| argb(theme.style(Part::PasswordInput, states).color);
        let dim = ink(States::NONE.with(State::Disabled));
        assert_ne!(dim, ink(States::NONE));
        let field = |canvas: &Canvas| {
            pixels(canvas, at.field)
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
        let (x, y) = on((at.go.0 + 4, at.go.1 + 2));
        assert_eq!(other.at(x, y), argb(disabled.background));
        let (x, y) = on((at.cancel.0 + 4, at.cancel.1 + 2));
        assert_eq!(other.at(x, y), argb(unpicked.background));
    }

    #[test]
    fn what_is_typed_when_all_of_it_is_chosen_is_drawn_on_the_themes_mark() {
        let at = built_in();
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
        let (left, top, ..) = at.field;
        let corner = (left + 9, top + 7, 1, 1);
        assert_eq!(pixels(&marked, corner), [argb(mark.background)]);
        assert_ne!(pixels(&plain, corner), [argb(mark.background)]);
    }

    #[test]
    fn a_line_shows_where_the_next_character_goes_while_one_may_be_typed() {
        let at = built_in();
        let theme = Theme::default();
        let mut text = Text::new();
        let field = |states| theme.style(Part::PasswordInput, states);
        let ink = argb(field(States::NONE.with(State::Focused)).color);
        // The first column of the field's text, half way down.
        let (left, top, _, down) = at.field;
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
        let room = (at.field.2 - at.eye.2 - 24).cast_signed();
        let last = (left + 8 + room - 1, top + down.cast_signed() / 2, 1, 1);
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
        let at = built_in();
        let theme = Theme::default();
        let mut text = Text::new();
        let ink = argb(
            theme
                .style(Part::PasswordInput, States::NONE.with(State::Focused))
                .color,
        );
        let eyed = |open: bool, asked: &Asking| {
            let canvas = paint(
                &theme,
                &mut Text::new(),
                Scale::ONE,
                (asked, ("", false), open),
                (0, false, None),
            );
            pixels(&canvas, at.eye)
        };
        let hidden = eyed(false, &asking());
        let showing = eyed(true, &asking());
        assert!(
            hidden.contains(&ink) && showing.contains(&ink),
            "an eye is drawn"
        );
        assert_ne!(hidden, showing, "struck through, or not");
        // Its corner is where the stroke is, and only that.
        let corner = |eye: &[u32]| eye[at.eye.2 as usize + 1];
        assert_ne!(corner(&hidden), corner(&showing));
        let open = Asking {
            open: true,
            ..asking()
        };
        let none = eyed(false, &open);
        assert!(!none.contains(&ink), "nothing to hide, no eye");
        // At a scale of two it is as sharp.
        let large = paint(
            &theme,
            &mut text,
            Scale::new(2.0),
            (&asking(), ("", false), false),
            (0, false, None),
        );
        assert_eq!(large.units(), at.surface());
    }

    #[test]
    fn the_eye_says_what_it_does_while_the_pointer_is_on_it() {
        let labels = asking().labels;
        assert_eq!(eye_says(&labels, false), "Show the password");
        assert_eq!(eye_says(&labels, true), "Hide the password");
        let at = built_in();
        let theme = Theme::default();
        let mut text = Text::new();
        // Under the end of the field, where what was said is not.
        let below = (
            at.field.0 + at.field.2.cast_signed() - 60,
            at.field.1 + at.field.3.cast_signed() + 4,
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
        let at = built_in();
        let row = at.under;
        assert_eq!(row.1, at.field.1 + at.field.3.cast_signed() + 8);
        let has = |canvas: &Canvas, colour: u32| pixels(canvas, row).contains(&colour);

        // Caps Lock alone draws its warning sign and notice in `--warning`.
        let plain = asking();
        let lines = laid(&mut text, &theme, &plain);
        let caps_only = paint_laid(
            &theme,
            &mut text,
            Scale::ONE,
            &lines,
            (&plain, ("", false), false),
            ((0, 0), false, None),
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
        let worded = Layout::of(&mut text, (&theme, KeyNames::Words), &wrong, None);
        assert_eq!(worded.foot, at.foot, "the foot where it was");
        let both = paint_laid(
            &theme,
            &mut text,
            Scale::ONE,
            &worded,
            (&wrong, ("", false), false),
            ((0, 0), false, None),
            (true, Some(&wrong.labels.caps_lock), KeyNames::Words),
        );
        assert!(has(&both, danger), "error drawn in --danger");
        assert!(has(&both, warning), "Caps Lock kept beside the error");
        // Foot hint renders differently when Esc is drawn as a key vs named
        // in words, and focused field is ringed 2 px outside the field
        // (findings 10 & 12).
        let foot_hint = (at.field.0, at.cancel.1, at.hint, at.cancel.3);
        assert!(at.hint > 0, "beside the buttons");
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
        let (rx, ry) = on((at.field.0 - 3, at.field.1 + 16));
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
        let neutral = paint_laid(
            &theme,
            &mut text,
            Scale::ONE,
            &lines,
            (&info, ("", false), false),
            ((0, 0), false, None),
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
        let multi_laid = laid(&mut text, &theme, &another);
        assert_eq!(laid(&mut text, &theme, &plain).switch, None);
        let switch = multi_laid.switch.unwrap();
        let label_row = multi_laid.label[0];
        assert!(
            pixels(&multi, label_row).contains(&warning),
            "other-account label highlighted in --warning"
        );
        assert!(
            label_row.0 + label_row.2.cast_signed() <= switch.0,
            "the label ends before the button"
        );
        assert_ne!(
            pixels(&multi, switch),
            pixels(&single, switch),
            "Switch user button drawn when multiple admins exist"
        );
        assert_eq!(
            multi_laid.button_at((switch.0 + 2, switch.1 + 2)),
            Some(Button::Switch)
        );
        // A longer username wraps its `(another account)` label rather than
        // truncating it, and the button is as wide as its words in Polish.
        // Long enough to take another line in any font.
        let name = "administrator.of.this.whole.machine";
        let long_admin = Asking {
            user: name.to_owned(),
            account: Account::OtherAmongOthers,
            labels: Box::new(Labels::of(&Words::in_languages(&ASK, &[]), name, true)),
            ..asking()
        };
        let long_laid = laid(&mut text, &theme, &long_admin);
        let long_body = &long_laid.lines;
        assert!(
            long_body.label.len() > 1,
            "long other-account label wraps instead of cutting: {:?}",
            long_body.label
        );
        assert!(
            long_body.label.join(" ").contains("(another account)"),
            "warning suffix preserved in full"
        );
        let more = u32::try_from(long_body.label.len() - multi_laid.label.len()).unwrap();
        assert!(
            long_laid.field.1 > multi_laid.field.1
                && long_laid.field.1 <= multi_laid.field.1 + (more * label_row.3).cast_signed(),
            "the field under the label's last line"
        );
        let polish = Asking {
            labels: Box::new(Labels::of(
                &Words::in_languages(&ASK, &["pl".to_owned()]),
                "root",
                true,
            )),
            ..another
        };
        let bfont = theme.font(Part::PasswordButton, States::NONE);
        let words = text.measure(&polish.labels.switch_user, bfont);
        let polish_switch = laid(&mut text, &theme, &polish).switch.unwrap();
        assert!(
            words + 16 <= polish_switch.2,
            "Polish switch-user label '{}' fits inside {} px with its padding",
            polish.labels.switch_user,
            polish_switch.2
        );
    }

    #[test]
    fn keys_said_held_as_the_box_has_the_keyboard_keep_it_from_being_quiet_until_up() {
        let start = Instant::now();
        let mut quiet = Quiet::default();
        let held: Vec<u8> = [42_u32, 30]
            .iter()
            .flat_map(|key| key.to_ne_bytes())
            .collect();
        quiet.entered(&held, start);
        let later = start + QUIET * 4;
        assert!(!quiet.over(later), "while they are down");
        quiet.seen(42, false, start + QUIET);
        assert!(!quiet.over(later), "while one is");
        quiet.seen(30, false, start + QUIET * 2);
        assert!(!quiet.over(start + QUIET * 2 + Duration::from_millis(499)));
        assert!(
            quiet.over(start + QUIET * 3),
            "half a second after the last up"
        );
        quiet.entered(&[], later);
        assert!(
            !quiet.over(later),
            "counted again from the keyboard had again"
        );
    }

    #[test]
    fn the_wait_ends_on_the_answer_to_what_it_asked_with_no_key_read_meanwhile() {
        let start = Instant::now();
        let mut quiet = Quiet::default();
        quiet.entered(&[], start);
        assert_eq!(quiet.deadline(), Some(start + QUIET), "due to ask");
        let half = start + QUIET;
        assert_eq!(quiet.asking(start + Duration::from_millis(499), 1), None);
        assert_eq!(quiet.asking(half, 1), Some(1));
        assert_eq!(quiet.asking(half, 1), None, "asked once");
        assert_eq!(quiet.deadline(), None, "nothing due while asked");
        quiet.answered(0, 1);
        assert!(!quiet.settled, "an answer to what another box asked");
        quiet.answered(1, 1);
        assert!(quiet.settled);
        assert_eq!(quiet.deadline(), None, "nothing due once over");

        // A key read meanwhile puts it off, and it is asked again.
        let mut quiet = Quiet::default();
        quiet.entered(&[], start);
        assert_eq!(quiet.asking(half, 1), Some(1));
        quiet.seen(30, true, half);
        assert_eq!(quiet.deadline(), None, "nothing due while a key is down");
        quiet.seen(30, false, half);
        quiet.answered(1, 3);
        assert!(!quiet.settled);
        assert_eq!(quiet.deadline(), Some(half + QUIET));

        // Over, it begins again as the keyboard is had again.
        quiet.answered(3, 3);
        assert!(!quiet.settled, "what was not asked is no answer");
        assert_eq!(quiet.asking(half + QUIET, 3), Some(3));
        quiet.answered(3, 3);
        assert!(quiet.settled);
        quiet.entered(&[], half + QUIET);
        assert!(!quiet.settled, "had again");
    }

    #[test]
    fn keys_read_before_the_box_has_the_keyboard_do_not_begin_the_wait() {
        let start = Instant::now();
        let mut quiet = Quiet::default();
        quiet.seen(30, true, start);
        quiet.seen(30, false, start);
        assert_eq!(quiet.deadline(), None);
        assert_eq!(quiet.asking(start + QUIET * 4, 2), None);
    }
}
