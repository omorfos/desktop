//! A sidebar: the column at the start of a program's window that holds
//! its views, as the task manager's Processes and Resources, and Settings'
//! and Files' to come (DESIGN.md, "A folded sidebar"). It is laid out,
//! pointed at and painted here, as a table is, with no Wayland in it: its
//! caller keeps a [`Viewing`], hands it the keys, asks [`hit`] which entry
//! the pointer is on, and paints what that comes to.
//!
//! The theme's `sidebar` says how wide it is and how it looks, and
//! `sidebar > item` each entry: a sign and then its words, the view shown
//! told by more than its colour, heavier and marked at its start. Up and
//! Down walk the keyboard along the entries, Home and End to the ends, and
//! Enter or Space show the view of the one it is on; a press shows it as it
//! is let go, which its caller sees to (ADR 113). The entries are one stop
//! of Tab.
//!
//! It can be folded, by a button its caller keeps in sight, and is folded
//! by itself where the window is too narrow for it and the content's least
//! width ([`docks`]): folded, it is a strip of its entries' signs, each
//! entry square, [`strip`] wide, which can still be pressed and walked by
//! the keyboard, and whose words its caller shows in a tooltip. It folds
//! and opens over the theme's transitions ([`Slide`]), and its signs stay
//! where they are as it does. What a screen reader is to be told is a
//! plain value, [`told`], the same folded or not, until how it is told is
//! decided (ADR 138).

use std::time::Duration;

use omorfos_config::{Color, Part, State, States, Theme};

use crate::{Area, Canvas, Glide, Pointing, Text, inset};

/// The shape the pointer takes over a sidebar and its entries: the arrow
/// (DESIGN.md, "The pointer").
pub const POINTING: Pointing = Pointing::Arrow;

/// The room between two entries, in units of layout: half the room of the
/// ring of the one the keyboard is on, which stands 4 out from it, so that
/// a ring meets the next entry and does not cover it.
pub const GAP: u32 = 4;

/// How large the sign before an entry's words is, square, in units of
/// layout (DESIGN.md, Icons).
pub const SIGN: u32 = 16;

/// How wide a sidebar is open, as the theme's `sidebar` `min-width` says.
#[must_use]
pub fn width(theme: &Theme) -> u32 {
    theme.style(Part::Sidebar, States::NONE).min_width
}

/// How wide a sidebar is folded to its signs: each entry as wide as it is
/// tall, within the sidebar's padding and edge.
#[must_use]
pub fn strip(theme: &Theme) -> u32 {
    let inset = theme.style(Part::Sidebar, States::NONE).inset();
    inset.across().saturating_add(entry_height(theme))
}

/// How tall an entry is, in whichever state it is tallest.
fn entry_height(theme: &Theme) -> u32 {
    theme.most(|states| theme.style(Part::SidebarItem, states).height)
}

/// Whether a sidebar stands beside the content in a window `wide` across:
/// it is not `folded`, and the window holds it and the content's least
/// width, the `min-width` of `content`, the part the content stands on.
#[must_use]
pub fn docks(theme: &Theme, (wide, content): (u32, Part), folded: bool) -> bool {
    let least = theme.style(content, States::NONE).min_width;
    !folded && wide >= width(theme).saturating_add(least)
}

/// Where a sidebar is, and each of its entries.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Laid {
    /// The sidebar.
    pub area: Area,
    /// Each entry, in the order of their labels, inside its padding, from
    /// its top, [`GAP`] apart.
    pub entries: Vec<Area>,
}

/// Lays out a sidebar of `count` entries over `area`: each as wide as it
/// is within its padding, and as tall as the theme's `sidebar > item`.
#[must_use]
pub fn lay_out(theme: &Theme, area: Area, count: usize) -> Laid {
    let style = theme.style(Part::Sidebar, States::NONE);
    let (left, top, wide, _) = inset(area, style.inset());
    let tall = entry_height(theme);
    let step = tall.saturating_add(GAP).cast_signed();
    let rows = (0..count).scan(top, |down, _| {
        let at = *down;
        *down = down.saturating_add(step);
        Some((left, at, wide, tall))
    });
    Laid {
        area,
        entries: rows.collect(),
    }
}

/// A key a sidebar answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The arrow up.
    Up,
    /// The arrow down.
    Down,
    /// Home.
    Home,
    /// End.
    End,
    /// Enter or Space, which show the view of the entry the keyboard is on.
    Choose,
}

/// What a key did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Keyed {
    /// The sidebar took it, whether or not anything moved.
    Taken,
    /// It chose the entry at this place among them.
    Chose(usize),
}

/// What a sidebar is showing, which its caller keeps from one frame to the
/// next.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Viewing {
    /// The entry whose view is shown, by its place among them.
    pub chosen: usize,
    /// The entry the keyboard is on, by its place among them.
    pub keyboard: usize,
    /// Whether the keyboard is in it and is used, so that the entry it is
    /// on is ringed.
    pub focused: bool,
    /// The entry the pointer is on, as [`hit`] says.
    pub pointer: Option<usize>,
}

impl Viewing {
    /// Answers `key` in a sidebar of `count` entries: Up and Down move the
    /// keyboard to the entry before or after, no further than the ends,
    /// Home and End to the ends; Enter or Space choose the entry it is on.
    /// With no entries, nothing moves.
    pub fn key(&mut self, key: Key, count: usize) -> Keyed {
        let Some(last) = count.checked_sub(1) else {
            return Keyed::Taken;
        };
        let at = self.keyboard.min(last);
        self.keyboard = match key {
            Key::Up => at.saturating_sub(1),
            Key::Down => at.saturating_add(1).min(last),
            Key::Home => 0,
            Key::End => last,
            Key::Choose => {
                self.choose(at);
                return Keyed::Chose(at);
            }
        };
        Keyed::Taken
    }

    /// Chooses the entry at `place`, as a press let go on it does, and puts
    /// the keyboard on it.
    pub const fn choose(&mut self, place: usize) {
        self.chosen = place;
        self.keyboard = place;
    }
}

/// The entry of a sidebar laid out as `laid` that the point `(x, y)` is
/// on, by its place among them; none between them or off them.
#[must_use]
pub fn hit(laid: &Laid, (x, y): (i32, i32)) -> Option<usize> {
    let within = |at: i32, from: i32, length: u32| {
        i64::from(at) >= i64::from(from) && i64::from(at) < i64::from(from) + i64::from(length)
    };
    laid.entries
        .iter()
        .position(|&(left, top, wide, tall)| within(x, left, wide) && within(y, top, tall))
}

/// What draws the sign of an entry of a sidebar on a canvas: given the
/// entry's place among them, where the sign's top left is, and the colour
/// of the entry's words.
pub type DrawSign<'a> = dyn FnMut(&mut Canvas, usize, (i32, i32), Color) + 'a;

/// Paints a sidebar of entries saying `labels`, laid out as `laid`, on
/// `canvas`, as `viewing` says: its ground and its edge; each entry, the
/// one shown as the theme has it chosen, the one under the pointer
/// hovered, and the one the keyboard is on ringed while it is focused.
/// Each entry's sign is drawn by `sign`, given the entry's place among
/// them, where the sign's top left is and the colour of its words: as far
/// from the entry's start as from its top, so that it stays where it is as
/// the sidebar folds and opens. Its words follow as far after it, cut
/// short with an ellipsis where the sidebar is open, and at the entry's
/// edge while it is narrower, as it folds, so that they do not change as
/// it goes, and are gone where there is no room for them, folded.
pub fn paint(
    canvas: &mut Canvas,
    text: &mut Text,
    theme: &Theme,
    (labels, laid): (&[&str], &Laid),
    viewing: &Viewing,
    sign: &mut DrawSign<'_>,
) {
    canvas.draw_box(laid.area, &theme.style(Part::Sidebar, States::NONE));
    let open = laid.area.2 >= width(theme);
    for (place, (label, area)) in labels.iter().zip(&laid.entries).enumerate() {
        let states = States::NONE
            .when(State::Active, place == viewing.chosen)
            .when(State::Hovered, viewing.pointer == Some(place))
            .when(State::Focused, viewing.focused && viewing.keyboard == place);
        let style = theme.style(Part::SidebarItem, states);
        let font = theme.font(Part::SidebarItem, states);
        canvas.draw_box(*area, &style);
        let (left, top, wide, tall) = *area;
        let margin = tall.saturating_sub(SIGN) / 2;
        let ahead = margin.cast_signed();
        sign(canvas, place, (left + ahead, top + ahead), style.color);
        let before = margin.saturating_mul(2).saturating_add(SIGN);
        let room = wide.saturating_sub(before.saturating_add(style.padding.right));
        let words = (left + before.cast_signed(), top, room, tall);
        if open {
            text.draw(canvas, label, words, style.color, font);
        } else {
            text.draw_cut(canvas, label, words, 0..room, style.color, font);
        }
    }
}

/// How wide a sidebar is as it folds to its strip and opens again: over
/// the theme's transition of `sidebar` as it opens, and the quicker one it
/// has `:state(closing)` as it folds, as what goes is quicker than what
/// comes; or at once where motion is reduced (DESIGN.md, "Movement").
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slide {
    glide: Glide,
    /// How wide it is folded, and open.
    widths: (u32, u32),
    /// How long it takes to open, and to fold.
    takes: (Duration, Duration),
    /// Whether it moves: not where motion is reduced.
    moves: bool,
}

impl Slide {
    /// A sidebar drawn as `theme` says, open.
    #[must_use]
    pub fn new(theme: &Theme) -> Self {
        let open = width(theme);
        let takes = |states| {
            let transition = theme.style(Part::Sidebar, states).transition;
            Duration::from_millis(u64::from(transition.duration))
        };
        let closing = States::NONE.with(State::Closing);
        Self {
            glide: Glide::at(open.cast_signed()),
            widths: (strip(theme), open),
            takes: (takes(States::NONE), takes(closing)),
            moves: true,
        }
    }

    /// The same, moving where it `moves`, and otherwise, as where motion is
    /// reduced, going at once.
    #[must_use]
    pub const fn with_motion(self, moves: bool) -> Self {
        Self { moves, ..self }
    }

    /// Opens it, where `open`, or folds it to its strip, from however wide
    /// it is at `now`: over its time, or at once where it does not move.
    pub fn go(&mut self, open: bool, now: Duration) {
        let (to, takes) = if open {
            (self.widths.1, self.takes.0)
        } else {
            (self.widths.0, self.takes.1)
        };
        // Sent where it is going already, it goes on as it was, as a glide
        // does, over the same time.
        self.glide = self.glide.taking(takes);
        self.glide.go(to.cast_signed(), now, self.moves);
    }

    /// Puts it open, where `open`, or folded, at once, as where it is first
    /// drawn and has not been seen to be otherwise.
    pub fn put(&mut self, open: bool) {
        let to = if open { self.widths.1 } else { self.widths.0 };
        self.glide = Glide::at(to.cast_signed());
    }

    /// How wide it is at `now`.
    #[must_use]
    pub fn width(&self, now: Duration) -> u32 {
        self.glide.now(now).unsigned_abs()
    }

    /// Whether it is on its way at `now`, and is to be drawn again.
    #[must_use]
    pub fn moving(&self, now: Duration) -> bool {
        self.glide.moving(now)
    }
}

/// What a screen reader is to be told of a sidebar (ADR 138): that it is
/// a list of views, of which one is shown, each by its words and whether
/// it is the one, the entry the keyboard is on while it is in it, and
/// whether it is folded away, the same entries folded or not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Told<'a> {
    /// What it is, as AT-SPI names it: a list, of which one entry is
    /// chosen.
    pub role: &'static str,
    /// Each entry, by its words, and whether its view is the one shown.
    pub entries: Vec<(&'a str, bool)>,
    /// The entry the keyboard is on, where it is in the sidebar.
    pub keyboard: Option<&'a str>,
    /// Whether it is folded away.
    pub folded: bool,
}

/// What a screen reader is to be told of a sidebar of entries saying
/// `labels`, as `viewing` says, the keyboard being in it where it is
/// `keyed`, folded away where it is `folded`.
#[must_use]
pub fn told<'a>(labels: &[&'a str], viewing: &Viewing, (keyed, folded): (bool, bool)) -> Told<'a> {
    Told {
        role: "list",
        entries: labels
            .iter()
            .enumerate()
            .map(|(place, label)| (*label, place == viewing.chosen))
            .collect(),
        keyboard: labels.get(viewing.keyboard).copied().filter(|_| keyed),
        folded,
    }
}

#[cfg(test)]
mod tests;
