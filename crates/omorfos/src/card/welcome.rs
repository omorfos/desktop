//! The card: a few steps, one at a time, from a welcome to the keys that
//! matter, light or dark, a wallpaper and the applications that open what;
//! which of its parts has the keyboard, how it is drawn and what a key or a
//! click does to it. Every step has Back and Next; put away or finished,
//! it keeps what was chosen.
//!
//! Nothing here knows of Wayland or of files.

use omorfos_config::{
    ButtonSide, Color, Edges, KeyNames, Line, Part, Scheme, SchemeChoice, State, States, Style,
    Theme,
};
use omorfos_ui::{Area, Canvas, Image, Pressing, Text, inset};

use crate::Scale;
use crate::bridge;
use crate::card::paint as cards;
use crate::card::walk::Walk;
use crate::icons::WindowIcons;

/// The room between what stands side by side, and between a row of
/// pictures and what is under it.
const GAP: u32 = 10;

/// How wide the card is, whatever the theme says: wide enough for the line
/// at its foot to say how it is put away whole, in English and in Polish,
/// beside its buttons (ADR 123).
const WIDTH: u32 = 740;

/// How many rows of a list the room for a step's own has, a row as tall as
/// one of the card of the keys'.
const ROWS: u32 = 6;

/// How much of a picture's box is left around the picture, to show the
/// box's look through.
const FRAME: u32 = 4;

/// How wide each of Back and Next is, and how tall all the buttons are.
/// How wide Back and Next are, alike so that the dots between them stay
/// where they are as Next becomes Finish; as tall as the theme makes a
/// question's button.
const BUTTON: u32 = 120;

/// How large the mark is on the first step.
const MARK: u32 = 96;

/// How large a dot is that says which step it is, and the room between;
/// and how wide the one of the step it is at is.
const DOT: u32 = 8;
/// How much room is over a step's heading, and between it and what it
/// shows.
const UNDER_HEADING: u32 = 24;
/// How large the tick on the picture in use is, in its top right corner.
const TICK: u32 = 18;
const DOT_SHOWN: u32 = 20;

/// How many pictures stand side by side, the rest in rows under them.
const ACROSS: u32 = 3;
const ACROSS_PLACES: usize = 3;

/// The schemes offered, in the order they stand.
pub(crate) const SCHEMES: [SchemeChoice; 3] =
    [SchemeChoice::Dark, SchemeChoice::Light, SchemeChoice::Auto];

/// A key, as the card understands keys.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Key {
    /// To the one on the left.
    Left,
    /// To the one on the right.
    Right,
    /// To the row above.
    Up,
    /// To the row below.
    Down,
    /// To the next of everything, round: Tab.
    Next,
    /// To the one before, round: Shift+Tab.
    Back,
    /// Do what has the keyboard.
    Enter,
    /// Close the card.
    Escape,
}

/// A step of the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Step {
    /// The mark, and a word of welcome.
    Welcome,
    /// What the keys that matter do.
    Keys,
    /// Light, dark or with the day.
    Scheme,
    /// The wallpapers that come with omorfos.
    Wallpaper,
    /// The applications that open each kind of thing.
    Applications,
}

/// What on the card a key or a click can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Focus {
    /// The wallpaper offered in this place.
    Wallpaper(usize),
    /// The scheme in this place of [`SCHEMES`].
    Scheme(usize),
    /// Back to the step before.
    Back,
    /// On to the next step, or done on the last.
    Next,
    /// Done, with what was chosen kept.
    /// The button that closes it in its top corner, putting it away as
    /// Escape and a press beside it do
    /// (ADR 123).
    Close,
    /// The row of the keys step this many down, cut short, which the
    /// keyboard may be on to show all of it, as on "About" (finding 1 of
    /// the review of the three cards).
    Row(usize),
}

/// Something on the card cut short: what it belongs to, where it is on the
/// card, and all it says, a line each, to be shown while the pointer or the
/// keyboard is on it (finding 1 of the review of the three cards).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cut {
    pub(crate) on: Focus,
    pub(crate) place: Area,
    pub(crate) says: Vec<String>,
}

/// A choice made on the card, to be saved.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Choice {
    /// The wallpaper offered in this place.
    Wallpaper(usize),
    /// A scheme.
    Scheme(SchemeChoice),
}

/// What comes of a key or a click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outcome {
    /// The card stays, perhaps looking different.
    Stay,
    /// This is to be saved, and the card stays.
    Choose(Choice),
    /// The card is done with.
    Close,
}

/// What the card says, in the user's language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Said {
    /// Its heading on the first step.
    pub(crate) title: String,
    /// Under it.
    pub(crate) greeting: String,
    /// The heading of the step of the keys.
    pub(crate) keys: String,
    /// The heading of the step that offers light or dark.
    pub(crate) scheme: String,
    /// The heading of the step that offers a wallpaper.
    pub(crate) wallpaper: String,
    /// The heading of the step of the applications.
    pub(crate) applications: String,
    /// Under the applications.
    pub(crate) chosen_elsewhere: String,
    /// In place of an application, where none is set.
    pub(crate) none: String,
    /// The schemes' names, as [`SCHEMES`] has them.
    pub(crate) schemes: [String; 3],
    /// On the button back.
    pub(crate) back: String,
    /// On the button on.
    pub(crate) next: String,
    /// On the button on, on the last step.
    pub(crate) finish: String,
    /// The line at its foot that says how it is put away: its words before
    /// Escape and after it, where Escape is drawn as a key (ADR 123).
    pub(crate) put_away: (String, String),
    /// The same, Escape named in it, where keys are named.
    pub(crate) put_away_named: String,
}

/// An application that opens a kind of thing: what the kind is called, and
/// the application's name and icon, if one is set.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Opener {
    /// The kind, as "The web".
    pub(crate) kind: String,
    /// The application's name, if one is set.
    pub(crate) name: Option<String>,
    /// Its icon, if it has one.
    pub(crate) icon: Option<Image>,
}

/// What the card offers and shows, besides its words.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shown {
    /// The mark, for the first step, dark and light.
    pub(crate) marks: (Option<Image>, Option<Image>),
    /// Keys, as they are pressed, and what they do.
    pub(crate) rows: Vec<(String, String)>,
    /// A small picture of the desktop in each of [`SCHEMES`].
    pub(crate) schemes: Vec<Image>,
    /// The wallpapers offered, drawn small, and the name of each (finding
    /// 10 of the review of 1 December 2026).
    pub(crate) wallpapers: Vec<Image>,
    pub(crate) wallpaper_names: Vec<String>,
    /// What opens each kind of thing.
    pub(crate) openers: Vec<Opener>,
}

/// The card's state: what it shows, which step it is at, what is in use,
/// and what has the keyboard and the pointer.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Card {
    said: Said,
    shown: Shown,
    /// The steps, those with nothing to offer left out.
    steps: Vec<Step>,
    /// Which of them it is at.
    step: usize,
    /// The step it was at before, and how far its dots have gone, from 0
    /// to 1, from showing that one to showing this one (as the maintainer
    /// asked).
    came_from: usize,
    along: f32,
    /// The scheme it is drawn in, whose mark it shows.
    drawn_in: Scheme,
    /// Which wallpaper is in use, if one of those offered is.
    wallpaper: Option<usize>,
    /// The scheme in use.
    scheme: SchemeChoice,
    focus: Focus,
    /// What it has measured of its words, for its layout to hold them.
    fit: Fit,
    /// What it cut short as it was last painted.
    cuts: Vec<Cut>,
    /// What is ringed: what has the keyboard, once a key has moved it
    /// since the pointer was last pressed, as the pointer has no need of
    /// the ring (finding 7 of the review of 1 December 2026); walked by Tab
    /// as on the other cards.
    walk: Walk<Focus>,
    hovered: Option<Focus>,
    /// What the pointer's button went down on, pressed as it is let go
    /// there (ADR 113).
    pressing: Pressing<Focus>,
    /// Why the last choice was not saved.
    problem: Option<String>,
    /// The side a titlebar's buttons stand, whose top corner the button
    /// that closes it is in.
    side: ButtonSide,
    /// How keys are named, as `appearance.key_names` has it: Escape, in the
    /// line at its foot, by the name printed on it or by its name.
    named: KeyNames,
}

/// Where the card's parts are, under a theme.
/// What the card has measured of its words, for its layout to hold them
/// (finding 2 of the review of the three cards): how wide it is, no wider
/// than its screen allows (finding 9); how wide Back and Next are;
/// and how many lines the line at its foot takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Fit {
    width: u32,
    /// How many rows of pictures the step that shows most of them needs.
    pictures: u32,
    back: u32,
    next: u32,
    lines: u32,
}

impl Default for Fit {
    /// As wide as they are at the theme's size, on one line.
    fn default() -> Self {
        Self {
            width: WIDTH,
            pictures: 1,
            back: BUTTON,
            next: BUTTON,
            lines: 1,
        }
    }
}

/// How wide a button of the card is to be to hold `label` in whichever of
/// its states it is widest in, and no narrower than `least`.
fn button_wide(text: &mut Text, theme: &Theme, (label, least): (&str, u32)) -> u32 {
    let states = [
        States::NONE,
        States::NONE.with(State::Active),
        States::NONE.with(State::Focused),
        States::NONE.with(State::Active).with(State::Focused),
    ];
    let widths = states.map(|states| {
        let (style, font) = omorfos_ui::button_look(theme, Part::WelcomeButton, states);
        let wide = text
            .measure(label, font)
            .saturating_add(style.inset().across());
        style.fit(wide)
    });
    widths.into_iter().fold(least, u32::max)
}

struct Layout {
    whole: Area,
    /// The heading of a step.
    heading: Area,
    /// The room for a step's own, and how tall a row of it is.
    body: Area,
    pitch: u32,
    /// How tall a line of its details is, as the names under its pictures
    /// and the lines of its greeting.
    told: u32,
    /// Why a choice was not saved, over the buttons.
    problem: Area,
    /// The dots that say which step it is, under what each step shows.
    dots: Area,
    /// The line at its foot, from border to border, its hairline over it,
    /// and how far across its words may go, short of the buttons.
    legend: (Area, u32),
    /// Back and Next, at the right of the foot.
    back: Area,
    next: Area,
}

impl Layout {
    /// It with what was measured by default, as at the theme's size in
    /// English.
    #[cfg(test)]
    fn new(theme: &Theme) -> Self {
        Self::fitted(theme, Fit::default())
    }

    /// It under `theme`, holding what `fit` says its words need.
    fn fitted(theme: &Theme, fit: Fit) -> Self {
        // Drawn as the cards are (ADR 126): a row as tall as one of the card
        // of the keys, with its keys, or taller where its text needs it, as
        // at twice the size (ADR 123); half of it holds a line, as under
        // the mark and under a picture.
        let card = theme.style(Part::About, States::NONE);
        let line = cards::keys_row(theme).max(cards::about_row(theme));
        let pitch = theme.tall(Part::AboutItem, States::NONE, line);
        let room = fit.width.saturating_sub(card.inset().across());
        let (left, top) = (
            card.inset().left.cast_signed(),
            card.inset().top.cast_signed(),
        );
        let at = |down: u32| top.saturating_add_unsigned(down);
        // The heading a row, or a line of the large font it is written in
        // where that is taller.
        let head = pitch.max(theme.font(Part::WelcomeHeading, States::NONE).line());
        // Clear of the button that closes it at either end, so that it
        // stays in the middle whichever side that is on (ADR 123).
        let bead = theme.style(Part::AboutClose, States::NONE);
        let (pressed, _) = omorfos_ui::closing::place(&bead, fit.width, ButtonSide::Left);
        let kept = pressed.2.saturating_sub(card.inset().left);
        // As much room over the heading as under it, the button that
        // closes it left in its corner, as the maintainer asked.
        let heading = (
            left.saturating_add_unsigned(kept),
            at(UNDER_HEADING),
            room.saturating_sub(2 * kept),
            head,
        );
        // The room for a step's own: six rows of the card, or as many rows
        // of pictures as it offers with their names, whichever is taller.
        let told = theme.font(Part::AboutDetail, States::NONE).line();
        let (_, pictured) = picture_size(room, told);
        let step = (ROWS * pitch).max(GAP + fit.pictures * pictured);
        // Set apart from the heading, as the maintainer asked trying it.
        let below = UNDER_HEADING + head + UNDER_HEADING;
        let body = (left, at(below), room, step);
        // Why a choice was not saved, in two lines of its words.
        let problem = (left, at(below + step), room, 2 * told);
        // Under what each step shows, and why a choice was not saved, the
        // dots; under them, the line at its foot, under a hairline from
        // border to border, with its buttons at the right (ADR 123).
        let dotted = below + step + 2 * told + GAP;
        let dots = (left, at(dotted), room, 2 * DOT);
        let hairline = dotted + 2 * DOT + GAP;
        let line = theme.style(Part::AboutLegend, States::NONE);
        let foot = hairline + line.inset().top;
        // As tall as the line of a button's words, in whichever state is
        // tallest, as with the keyboard on it.
        let tall = theme.tallest(Part::WelcomeButton, |states| {
            theme.font(Part::WelcomeButton, states).line()
        });
        // From the right: Next and Back, each as wide as its words.
        let from = |right: u32| left.saturating_add_unsigned(room.saturating_sub(right));
        let next = (from(fit.next), at(foot), fit.next, tall);
        let back = (from(fit.next + GAP + fit.back), at(foot), fit.back, tall);
        // The foot as tall as the buttons, or as the line's lines.
        let lines = omorfos_ui::legend::tall(theme, 0, fit.lines) - line.inset().down();
        let tall = tall.max(lines);
        let edge = card.border.left.width;
        let across = fit.width.saturating_sub(edge + card.border.right.width);
        let legend = (
            edge.cast_signed(),
            at(hairline),
            across,
            line.inset().top + tall,
        );
        // Its words as far as Back, where it is on every step but the
        // first.
        let words = back
            .0
            .saturating_sub_unsigned(GAP)
            .saturating_sub_unsigned(edge + line.inset().left)
            .max(0)
            .unsigned_abs();
        let height = (foot + tall).saturating_add(card.inset().down());
        Self {
            whole: (0, 0, fit.width, height),
            heading,
            body,
            pitch,
            told,
            problem,
            dots,
            legend: (legend, words),
            back,
            next,
        }
    }

    /// The row of the body `place` rows down.
    fn row(&self, place: usize) -> Area {
        let (left, top, width, _) = self.body;
        let down = u32::try_from(place)
            .unwrap_or(u32::MAX)
            .saturating_mul(self.pitch);
        (left, top.saturating_add_unsigned(down), width, self.pitch)
    }

    /// `count` pictures across the body, [`ACROSS`] to a row, as wide as
    /// they can be with the room between them, as tall as a screen would
    /// make them, with room under each for its bar and its name.
    fn pictures(&self, count: usize) -> Vec<Area> {
        let (left, top, room, _) = self.body;
        let ((cell, tall), down) = picture_size(room, self.told);
        let places = 0..u32::try_from(count).unwrap_or(0);
        places
            .map(|place| {
                let (column, row) = (place % ACROSS, place / ACROSS);
                (
                    left.saturating_add_unsigned(column * (cell + GAP)),
                    top.saturating_add_unsigned(GAP + row * down),
                    cell,
                    tall,
                )
            })
            .collect()
    }
}

/// How large each picture is, `room` across [`ACROSS`] to a row, as wide
/// as it can be with the room between them and as tall as a screen would
/// make it; and how far down the next row is, under its name a line of
/// `told` tall.
const fn picture_size(room: u32, told: u32) -> ((u32, u32), u32) {
    let cell = room.saturating_sub(GAP * (ACROSS - 1)) / ACROSS;
    let tall = cell.saturating_sub(2 * FRAME) * 9 / 16 + 2 * FRAME;
    ((cell, tall), tall + GAP / 2 + told + GAP)
}

/// Whether `point` is in `area`.
fn inside((left, top, width, height): Area, (x, y): (i32, i32)) -> bool {
    (left..left.saturating_add_unsigned(width)).contains(&x)
        && (top..top.saturating_add_unsigned(height)).contains(&y)
}

impl Card {
    /// A card saying `said` and showing `shown`, with `wallpaper` and
    /// `scheme` in use, at its first step, Next having the keyboard. A step
    /// with nothing to offer, as the wallpapers with none installed, is
    /// left out.
    #[must_use]
    pub(crate) fn new(
        said: Said,
        shown: Shown,
        (wallpaper, scheme): (Option<usize>, SchemeChoice),
    ) -> Self {
        let steps = [
            (Step::Welcome, true),
            (Step::Keys, !shown.rows.is_empty()),
            (Step::Scheme, true),
            (Step::Wallpaper, !shown.wallpapers.is_empty()),
            (Step::Applications, !shown.openers.is_empty()),
        ];
        let steps = steps.into_iter().filter(|(_, any)| *any);
        Self {
            said,
            wallpaper: wallpaper.filter(|place| *place < shown.wallpapers.len()),
            steps: steps.map(|(step, _)| step).collect(),
            shown,
            step: 0,
            came_from: 0,
            along: 1.0,
            scheme,
            drawn_in: Scheme::Dark,
            fit: Fit::default(),
            cuts: Vec::new(),
            focus: Focus::Next,
            walk: Walk::default(),
            hovered: None,
            pressing: Pressing::new(),
            problem: None,
            side: ButtonSide::Left,
            named: KeyNames::Signs,
        }
    }

    /// Names keys as `named` says, in the line at its foot; says whether
    /// that changes how it looks.
    pub(crate) fn name_keys(&mut self, named: KeyNames) -> bool {
        let changed = self.named != named;
        self.named = named;
        changed
    }

    /// Puts the button that closes it in the top corner on `side`, as a
    /// titlebar's buttons stand; says whether that moves it.
    pub(crate) fn buttons(&mut self, side: ButtonSide) -> bool {
        let moved = self.side != side;
        self.side = side;
        moved
    }

    /// Where the button that closes it is under `theme`: the box a press
    /// takes, and its bead.
    fn close(&self, theme: &Theme) -> (Area, Area) {
        let bead = theme.style(Part::AboutClose, States::NONE);
        omorfos_ui::closing::place(&bead, self.fit.width, self.side)
    }

    /// How large the card is under `theme`, in units of layout: the same
    /// at every step.
    #[cfg(test)]
    #[must_use]
    pub(crate) fn size(theme: &Theme) -> (u32, u32) {
        let (_, _, width, height) = Layout::new(theme).whole;
        (width, height)
    }

    /// The step it is at.
    #[must_use]
    pub(crate) fn step(&self) -> Step {
        self.steps[self.step]
    }

    /// What has the keyboard.
    #[cfg(test)]
    #[must_use]
    pub(crate) const fn focus(&self) -> Focus {
        self.focus
    }

    /// Whether it is at its last step.
    const fn last(&self) -> bool {
        self.step + 1 >= self.steps.len()
    }

    /// The choices the step it is at offers, left to right.
    fn choices(&self) -> Vec<Focus> {
        match self.step() {
            Step::Scheme => (0..SCHEMES.len()).map(Focus::Scheme).collect(),
            Step::Wallpaper => (0..self.shown.wallpapers.len())
                .map(Focus::Wallpaper)
                .collect(),
            Step::Welcome | Step::Keys | Step::Applications => Vec::new(),
        }
    }

    /// Everything that can have the keyboard at this step, in the order Tab
    /// goes, as they stand: the button that closes it, in its top corner,
    /// as on the other cards; its choices; then its buttons from the left,
    /// Back but on the first, and Next (finding 6 of the review of 1
    /// December 2026).
    fn focusable(&self) -> Vec<Focus> {
        let back = (self.step > 0).then_some(Focus::Back);
        let mut all = vec![Focus::Close];
        all.extend(self.choices());
        // Its rows cut short, as "About"'s are stops.
        let rows = self.cuts.iter().map(|cut| cut.on);
        all.extend(rows.filter(|on| matches!(on, Focus::Row(_))));
        all.extend(back);
        all.push(Focus::Next);
        all
    }

    /// Of the choices of the step it is at, the one in use.
    fn in_use(&self) -> Option<Focus> {
        let scheme = SCHEMES.iter().position(|scheme| *scheme == self.scheme);
        match self.step() {
            Step::Scheme => scheme.map(Focus::Scheme),
            Step::Wallpaper => self.wallpaper.map(Focus::Wallpaper),
            Step::Welcome | Step::Keys | Step::Applications => None,
        }
    }

    /// What a key comes to. Whatever it moves the keyboard onto is ringed.
    pub(crate) fn key(&mut self, key: Key) -> Outcome {
        let all = self.focusable();
        let choices = self.choices();
        let along = choices.iter().position(|focus| *focus == self.focus);
        let focus = match (key, along) {
            (Key::Escape, _) => return Outcome::Close,
            (Key::Enter, _) => {
                let outcome = self.press(self.focus);
                self.walk.set(self.focus);
                return outcome;
            }
            // Tab as on the other cards: from nothing ringed to the first,
            // or back to the last.
            (Key::Next, _) => self.walk.tab(&all, false).unwrap_or(self.focus),
            (Key::Back, _) => self.walk.tab(&all, true).unwrap_or(self.focus),
            (Key::Left, Some(place)) => choices[place.saturating_sub(1)],
            (Key::Right, Some(place)) => choices[(place + 1).min(choices.len() - 1)],
            // A row at a time among the pictures, to Next from the last.
            (Key::Down, Some(place)) => choices
                .get(place + ACROSS_PLACES)
                .copied()
                .unwrap_or(Focus::Next),
            (Key::Up, Some(place)) => choices[place.checked_sub(ACROSS_PLACES).unwrap_or(place)],
            // From the buttons, up to the last row, at what is in use where
            // that is on it.
            (Key::Up, None) => {
                let last_row = choices.len().saturating_sub(1) / ACROSS_PLACES * ACROSS_PLACES;
                let in_use = self.in_use().filter(|focus| {
                    choices.iter().position(|choice| choice == focus) >= Some(last_row)
                });
                let first = choices.get(last_row).copied();
                in_use.or(first).unwrap_or(self.focus)
            }
            (Key::Left, None) if self.focus == Focus::Next && self.step > 0 => Focus::Back,
            (Key::Right, None) if self.focus == Focus::Back => Focus::Next,
            _ => self.focus,
        };
        self.focus = focus;
        self.walk.set(focus);
        Outcome::Stay
    }

    /// What pressing `focus` comes to, by a key or a click.
    fn press(&mut self, focus: Focus) -> Outcome {
        match focus {
            Focus::Close => Outcome::Close,
            Focus::Row(_) => Outcome::Stay,
            Focus::Next if self.last() => Outcome::Close,
            Focus::Next => self.go(self.step + 1),
            Focus::Back => self.go(self.step.saturating_sub(1)),
            Focus::Wallpaper(place) => {
                self.put(focus);
                Outcome::Choose(Choice::Wallpaper(place))
            }
            Focus::Scheme(place) => {
                self.put(focus);
                Outcome::Choose(Choice::Scheme(SCHEMES[place]))
            }
        }
    }

    /// Puts what Enter presses on `focus`, the ring with it where there is
    /// one.
    fn put(&mut self, focus: Focus) {
        self.focus = focus;
        self.walk.follow(focus);
    }

    /// Goes to the step `step`, Next having the keyboard.
    fn go(&mut self, step: usize) -> Outcome {
        (self.came_from, self.along) = (self.step, 0.0);
        self.step = step;
        self.put(Focus::Next);
        self.hovered = None;
        self.problem = None;
        Outcome::Stay
    }

    /// What is at `x`, `y` on the card at this step, if anything a click
    /// means something on.
    pub(crate) fn focus_at(&self, x: i32, y: i32, theme: &Theme) -> Option<Focus> {
        self.at(x, y, theme)
    }

    /// What is at `x`, `y` on the card at this step, if anything a click
    /// means something on.
    fn at(&self, x: i32, y: i32, theme: &Theme) -> Option<Focus> {
        let mut areas = self.areas(&Layout::fitted(theme, self.fit));
        areas.push((Focus::Close, self.close(theme).0));
        let found = areas.into_iter().find(|(_, area)| inside(*area, (x, y)));
        found.map(|(focus, _)| focus)
    }

    /// Where each of what can have the keyboard is, at this step.
    fn areas(&self, layout: &Layout) -> Vec<(Focus, Area)> {
        let choices = self.choices();
        let pictures = layout.pictures(choices.len());
        let mut areas: Vec<(Focus, Area)> = choices.into_iter().zip(pictures).collect();
        let back = (self.step > 0).then_some((Focus::Back, layout.back));
        areas.extend(back);
        areas.push((Focus::Next, layout.next));
        areas
    }

    /// Where on it what the keyboard is on is: a button, a choice, the
    /// button that closes it or a row cut short.
    pub(crate) fn ringed(&self, theme: &Theme) -> Option<Area> {
        let layout = Layout::fitted(theme, self.fit);
        let mut areas = self.areas(&layout);
        areas.push((Focus::Close, self.close(theme).1));
        areas.extend(self.cuts.iter().map(|cut| (cut.on, cut.place)));
        let on = self.walk.on();
        let found = areas.into_iter().find(|(focus, _)| Some(*focus) == on);
        found.map(|(_, area)| area)
    }

    /// Takes in that the pointer is off the card: nothing of it is under
    /// it, and what a press went down on is not pressed while it is off
    /// (finding 2 of the review of 1 December 2026). Says whether that
    /// changes how it looks.
    pub(crate) fn left(&mut self) -> bool {
        self.pressing.moved(None);
        self.hovered.take().is_some()
    }

    /// Takes in where the pointer is on the card, in units of layout, and
    /// says whether that changes how it looks.
    pub(crate) fn point(&mut self, x: i32, y: i32, theme: &Theme) -> bool {
        let over = self.at(x, y, theme);
        self.pressing.moved(over);
        let changed = over != self.hovered;
        self.hovered = over;
        changed
    }

    /// What a click at `x`, `y` on the card comes to: the button pressed
    /// and let go there.
    #[cfg(test)]
    pub(crate) fn click(&mut self, x: i32, y: i32, theme: &Theme) -> Outcome {
        self.pointer_down(x, y, theme);
        self.pointer_up(Some((x, y)), theme)
    }

    /// Takes the pointer's button going down at `x`, `y` on the card:
    /// what is there is pressed as the button is let go on it (ADR 113).
    pub(crate) fn pointer_down(&mut self, x: i32, y: i32, theme: &Theme) {
        let over = self.at(x, y, theme);
        self.walk.forget();
        self.pressing.press(over);
    }

    /// Takes the pointer's button being let go `at` a place on the card,
    /// or off it: on what it went down on, that is pressed; anywhere else,
    /// nothing.
    pub(crate) fn pointer_up(&mut self, at: Option<(i32, i32)>, theme: &Theme) -> Outcome {
        let over = at.and_then(|(x, y)| self.at(x, y, theme));
        let held = self.pressing.release(over);
        held.map_or(Outcome::Stay, |focus| self.press(focus))
    }

    /// Takes in that `choice` was saved, and is in use.
    pub(crate) fn saved(&mut self, choice: Choice) {
        self.problem = None;
        match choice {
            Choice::Wallpaper(place) => self.wallpaper = Some(place),
            Choice::Scheme(scheme) => self.scheme = scheme,
        }
    }

    /// Measures its words under `theme`, for its layout to hold them, on
    /// a screen `across` wide: as wide as it is, or as the screen allows
    /// within the margins of `margin`; its buttons, then the line at its
    /// foot in the room they leave; whether that changed it.
    pub(crate) fn measure(
        &mut self,
        text: &mut Text,
        theme: &Theme,
        (across, margin): (u32, u32),
    ) -> bool {
        let said = &self.said;
        let next = button_wide(text, theme, (&said.next, BUTTON));
        let most = self.shown.schemes.len().max(self.shown.wallpapers.len());
        let rows = u32::try_from(most.div_ceil(ACROSS_PLACES))
            .unwrap_or(1)
            .max(1);
        let buttons = Fit {
            width: WIDTH.min(across.saturating_sub(2 * margin)),
            pictures: rows,
            back: button_wide(text, theme, (&said.back, BUTTON)),
            next: button_wide(text, theme, (&said.finish, next)),
            lines: 1,
        };
        let (_, room) = Layout::fitted(theme, buttons).legend;
        let lines = omorfos_ui::legend::lines(text, theme, &self.put_away(), room);
        let fit = Fit { lines, ..buttons };
        let changed = fit != self.fit;
        self.fit = fit;
        changed
    }

    /// What the line at its foot says: how it is put away, Escape drawn as a
    /// key where keys are drawn by their signs.
    fn put_away(&self) -> omorfos_ui::legend::Said {
        let escape = omorfos_ui::legend::ESCAPE;
        match self.named {
            KeyNames::Words => omorfos_ui::legend::Said {
                before: self.said.put_away_named.clone(),
                key: None,
                after: String::new(),
            },
            KeyNames::Signs => omorfos_ui::legend::Said {
                before: self.said.put_away.0.clone(),
                key: Some(escape.0),
                after: self.said.put_away.1.clone(),
            },
        }
    }

    /// Draws it in `scheme`, its mark with it, as the scheme in use
    /// changes while it is shown; whether that changed it.
    pub(crate) fn draw_in(&mut self, scheme: Scheme) -> bool {
        let changed = self.drawn_in != scheme;
        self.drawn_in = scheme;
        changed
    }

    /// Shows the keys as `rows` has them, as they are bound now, in place
    /// of those it was made with (#148). The steps stay as they were: the
    /// keys' step, where there was one, then says none are bound.
    pub(crate) fn rebound(&mut self, rows: Vec<(String, String)>) -> bool {
        let changed = self.shown.rows != rows;
        self.shown.rows = rows;
        changed
    }

    /// Takes in why a choice was not saved, to say it.
    pub(crate) fn refused(&mut self, why: String) {
        self.problem = Some(why);
    }

    /// The states `focus` is drawn in: under the pointer, held, and with
    /// the keyboard on it, once a key has moved that there.
    fn states(&self, focus: Focus) -> States {
        States::NONE
            .when(State::Hovered, self.hovered == Some(focus))
            .when(State::Pressed, self.pressing.held() == Some(focus))
            .when(State::Focused, self.walk.on() == Some(focus))
    }

    /// Draws the card at `scale`, under `theme`, in the cards' own parts,
    /// as "About" and the card of the keys are (ADR 126): its keys drawn as
    /// keys as `naming` has them, their signs drawn by `icons`.
    /// Says what it cut short.
    #[must_use]
    pub(crate) fn paint(
        &self,
        (text, icons, naming): (&mut Text, &mut WindowIcons, &bridge::KeyWords),
        theme: &Theme,
        scale: Scale,
    ) -> (Canvas, Vec<Cut>) {
        let mut cuts = Vec::new();
        let layout = Layout::fitted(theme, self.fit);
        let (_, _, width, height) = layout.whole;
        let mut canvas = Canvas::scaled(width, height, scale);
        canvas.draw_box(layout.whole, &theme.style(Part::About, States::NONE));
        let heading = match self.step() {
            Step::Welcome => &self.said.title,
            Step::Keys => &self.said.keys,
            Step::Scheme => &self.said.scheme,
            Step::Wallpaper => &self.said.wallpaper,
            Step::Applications => &self.said.applications,
        };
        // In the middle, as the cards' heads are, in a part of its own
        // (ADR 123).
        let style = theme.style(Part::WelcomeHeading, States::NONE);
        let font = theme.font(Part::WelcomeHeading, States::NONE);
        text.draw_centered(&mut canvas, heading, layout.heading, style.color, font);
        match self.step() {
            Step::Welcome => self.paint_welcome(&mut canvas, text, theme, &layout),
            Step::Keys => {
                let tools = (&mut *text, &mut *icons, naming);
                self.paint_keys((&mut canvas, &mut cuts), tools, (theme, scale), &layout);
            }
            Step::Scheme => {
                let names = self.said.schemes.iter().map(String::as_str);
                let pictures = self.shown.schemes.iter().zip(names).collect();
                self.paint_pictures((&mut canvas, &mut cuts), (text, theme), &layout, pictures);
            }
            Step::Wallpaper => {
                let names = self.shown.wallpaper_names.iter().map(String::as_str);
                let names = names.chain(std::iter::repeat(""));
                let pictures = self.shown.wallpapers.iter().zip(names).collect();
                self.paint_pictures((&mut canvas, &mut cuts), (text, theme), &layout, pictures);
            }
            Step::Applications => self.paint_openers(&mut canvas, text, theme, &layout),
        }
        self.paint_foot(&mut canvas, text, theme, &layout);
        // The button that closes it, in its top corner.
        let bead = theme.style(Part::AboutClose, self.states(Focus::Close));
        omorfos_ui::closing::paint(&mut canvas, &bead, self.close(theme).1);
        (canvas, cuts)
    }

    /// Whether its dots are on their way from one step to the next.
    pub(crate) fn moving(&self) -> bool {
        self.along < 1.0
    }

    /// Takes its dots `along` of their way, from 0 to 1, from the step it
    /// was at to the one it is at; whether that changes how it looks.
    pub(crate) fn dots_along(&mut self, along: f32) -> bool {
        let along = along.clamp(0.0, 1.0);
        let changed = (along - self.along).abs() > f32::EPSILON;
        self.along = along;
        changed
    }

    /// Where each of its dots is in `area`, and in what colour, under
    /// `theme`, as far as they have gone from the step it was at to the one
    /// it is at: the one shown wide in the accent, those done filled dim,
    /// those to come hollow, the wide one narrowing as the next widens,
    /// their colours on their way between, eased out.
    pub(crate) fn dots(&self, area: Area, theme: &Theme) -> Vec<(Area, Color)> {
        let accent = theme.style(Part::WelcomeButton, States::NONE.with(State::Active));
        let dim = theme.style(Part::AboutDetail, States::NONE).color;
        let colour = |place: usize, at: usize| match place.cmp(&at) {
            std::cmp::Ordering::Less => dim,
            std::cmp::Ordering::Equal => accent.background,
            std::cmp::Ordering::Greater => Color::rgba(0, 0, 0, 0),
        };
        let share = omorfos_config::Easing::EaseOut.at(self.along);
        let count = self.steps.len();
        let places = dot_places_between(count, (self.came_from, self.step), share, area);
        let colours = (0..count)
            .map(|place| colour(place, self.came_from).toward(colour(place, self.step), share));
        places.into_iter().zip(colours).collect()
    }

    /// Notes what it cut short as it was painted, its rows among them
    /// stops of Tab.
    pub(crate) fn cut(&mut self, cuts: Vec<Cut>) {
        self.cuts = cuts;
    }

    /// What of it is to be shown whole, where on it, and all it says: what
    /// cut short the keyboard is on, or else what the pointer is on, at
    /// `pointer` on it, where it is.
    pub(crate) fn tip(&self, pointer: Option<(i32, i32)>) -> Option<&Cut> {
        let keyed = self.walk.on();
        let ringed = self.cuts.iter().find(|cut| Some(cut.on) == keyed);
        let under = |cut: &&Cut| {
            let (left, top, width, height) = cut.place;
            pointer.is_some_and(|(x, y)| {
                (left..left.saturating_add_unsigned(width)).contains(&x)
                    && (top..top.saturating_add_unsigned(height)).contains(&y)
            })
        };
        ringed.or_else(|| self.cuts.iter().find(under))
    }

    /// Draws the mark in the middle at the top, and the greeting under it.
    fn paint_welcome(&self, canvas: &mut Canvas, text: &mut Text, theme: &Theme, layout: &Layout) {
        let (left, top, room, _) = layout.body;
        let middle = left.saturating_add_unsigned(room.saturating_sub(MARK) / 2);
        let mark = match self.drawn_in {
            Scheme::Dark => &self.shown.marks.0,
            Scheme::Light => &self.shown.marks.1,
        };
        let mark_at = (middle, top.saturating_add_unsigned(GAP), MARK, MARK);
        if let Some(image) = mark {
            canvas.draw_image(mark_at, image);
        }
        let said = theme.style(Part::AboutDetail, States::NONE);
        let font = theme.font(Part::AboutDetail, States::NONE);
        let lines = text.wrap(&self.said.greeting, room, font, 3);
        let (below, line) = (MARK + 2 * GAP, layout.told);
        for (place, words) in (0_u32..).zip(&lines) {
            let down = top.saturating_add_unsigned(below + place * line);
            text.draw_centered(canvas, words, (left, down, room, line), said.color, font);
        }
    }

    /// Draws a row of what it lists, as the cards' rows are: a hairline
    /// over it, as the theme's `dialog.about > item` has it.
    fn hairline(canvas: &mut Canvas, theme: &Theme, row: Area) {
        let edge = Style {
            background: Color::rgba(0, 0, 0, 0),
            ..theme.style(Part::AboutItem, States::NONE)
        };
        canvas.draw_box(row, &edge);
    }

    /// Draws what each key does at the left of a row, and its keys at the
    /// right, drawn as keys, as the card of the keys has them (findings 9
    /// of the review of 1 December 2026; ADR 123).
    fn paint_keys(
        &self,
        (canvas, cuts): (&mut Canvas, &mut Vec<Cut>),
        (text, icons, naming): (&mut Text, &mut WindowIcons, &bridge::KeyWords),
        (theme, scale): (&Theme, Scale),
        layout: &Layout,
    ) {
        let said = theme.style(Part::About, States::NONE);
        let font = theme.font(Part::About, States::NONE);
        for (place, (keys, does)) in self.shown.rows.iter().enumerate() {
            let (left, top, room, tall) = layout.row(place);
            Self::hairline(canvas, theme, (left, top, room, tall));
            let at = ((left, top), (room, tall));
            let keyed = (keys.as_str(), naming);
            let wide = cards::keys_at_right(canvas, (text, icons), keyed, at, (theme, scale));
            let room = room.saturating_sub(wide + GAP);
            text.draw(canvas, does, (left, top, room, tall), said.color, font);
            let row = (left, top, layout.body.2, tall);
            // Cut short, noted with all it says, and ringed where the
            // keyboard is on it, as "About"'s rows are.
            if text.measure(does, font) > room {
                cuts.push(Cut {
                    on: Focus::Row(place),
                    place: row,
                    says: vec![does.clone(), keys.clone()],
                });
            }
            let focused = self.states(Focus::Row(place));
            let ring = theme.style(Part::AboutItem, focused);
            canvas.draw_box(
                row,
                &Style {
                    background: Color::rgba(0, 0, 0, 0),
                    border: Style::NONE.border,
                    outline: ring.outline,
                    ..Style::NONE
                },
            );
        }
    }

    /// Draws `pictures` side by side, each in a box of its own with its
    /// name under it, the one in use bordered and the one the keyboard is
    /// on ringed (ADR 126); and why the last choice was not saved, wrapped.
    fn paint_pictures(
        &self,
        (canvas, cuts): (&mut Canvas, &mut Vec<Cut>),
        (text, theme): (&mut Text, &Theme),
        layout: &Layout,
        pictures: Vec<(&Image, &str)>,
    ) {
        let in_use = self.in_use();
        let places = layout.pictures(pictures.len());
        let told = theme.style(Part::AboutDetail, States::NONE);
        let told_font = theme.font(Part::AboutDetail, States::NONE);
        let each = places.iter().zip(pictures).zip(self.choices());
        for ((area, (picture, name)), focus) in each {
            let states = self
                .states(focus)
                .when(State::Active, in_use == Some(focus));
            let style = theme.style(Part::WelcomeThumbnail, states);
            canvas.draw_box(*area, &style);
            // The picture inside its box, rounded as much as the box's
            // corners leave it, so that it keeps inside them and the ring.
            let inside = inset(*area, style.inset());
            let radius = style.radius.saturating_sub(style.inset().top);
            canvas.draw_image_rounded(inside, picture, radius);
            // The one in use ticked, the ring being the keyboard's alone
            // (finding 6 of the review of the three cards).
            if in_use == Some(focus) {
                Self::paint_tick(canvas, theme, *area);
            }
            let (left, top, width, height) = *area;
            let under = top.saturating_add_unsigned(height + GAP / 2);
            let named = (left, under, width, layout.told);
            text.draw_centered(canvas, name, named, told.color, told_font);
            // A name cut short is noted with all of it, shown while the
            // picture is ringed or the pointer is on it.
            if text.measure(name, told_font) > width {
                cuts.push(Cut {
                    on: focus,
                    place: (left, top, width, height + GAP / 2 + layout.told),
                    says: vec![name.to_owned()],
                });
            }
        }
        self.paint_problem(canvas, (text, theme), layout);
    }

    /// Draws a tick in the top right corner of `area`, in a disc of the
    /// colours of the button that goes on.
    fn paint_tick(canvas: &mut Canvas, theme: &Theme, (left, top, width, _): Area) {
        let on = theme.style(Part::WelcomeButton, States::NONE.with(State::Active));
        let x = left.saturating_add_unsigned(width.saturating_sub(TICK + FRAME));
        let y = top.saturating_add_unsigned(FRAME);
        let disc = Style {
            background: on.background,
            radius: TICK / 2,
            ..Style::NONE
        };
        canvas.draw_box((x, y, TICK, TICK), &disc);
        let size = f64::from(TICK);
        let at =
            |(across, down): (f64, f64)| (f64::from(x) + across * size, f64::from(y) + down * size);
        let points = [(0.28, 0.52), (0.44, 0.68), (0.74, 0.34)].map(at);
        canvas.draw_stroke(&points, 2.0, on.color, 1.0);
    }

    /// Draws why the last choice was not saved, wrapped, all of it, as it
    /// says what to put right (finding 5 of the review of 1 December 2026).
    fn paint_problem(
        &self,
        canvas: &mut Canvas,
        (text, theme): (&mut Text, &Theme),
        layout: &Layout,
    ) {
        let Some(problem) = &self.problem else {
            return;
        };
        let told = theme.style(Part::AboutDetail, States::NONE);
        let font = theme.font(Part::AboutDetail, States::NONE);
        let (left, top, room, tall) = layout.problem;
        let line = font.line().max(1);
        let lines = text.wrap(
            problem,
            room,
            font,
            usize::try_from(tall / line).unwrap_or(1).max(1),
        );
        for (place, words) in (0_u32..).zip(&lines) {
            let down = top.saturating_add_unsigned(place * line);
            text.draw(canvas, words, (left, down, room, line), told.color, font);
        }
    }

    /// Draws each kind of thing at the left of a row, and the application
    /// that opens it at the right, with its icon, or that none is set; and
    /// under them, wrapped, that they are chosen elsewhere.
    fn paint_openers(&self, canvas: &mut Canvas, text: &mut Text, theme: &Theme, layout: &Layout) {
        let said = theme.style(Part::About, States::NONE);
        let font = theme.font(Part::About, States::NONE);
        let told = theme.style(Part::AboutDetail, States::NONE);
        let told_font = theme.font(Part::AboutDetail, States::NONE);
        let count = u32::try_from(self.shown.openers.len()).unwrap_or(u32::MAX);
        let (left, top, room, height) = layout.body;
        // A row for each, as tall as the card's rows (finding 3 of the
        // review of the three cards); the note under them in the two lines
        // kept for why a choice was refused, which this step, choosing
        // nothing, never says.
        let line = told_font.line().max(1);
        let (_, under, _, kept) = layout.problem;
        let note = text.wrap(
            &self.said.chosen_elsewhere,
            room,
            told_font,
            usize::try_from(kept / line).unwrap_or(2),
        );
        let pitch = (height / count.max(1)).min(layout.pitch);
        let row = |place: u32| {
            (
                left,
                top.saturating_add_unsigned(place * pitch),
                room,
                pitch,
            )
        };
        for (place, opener) in (0..).zip(&self.shown.openers) {
            let area = row(place);
            Self::hairline(canvas, theme, area);
            let (left, top, width, tall) = area;
            // Its name at the right, its icon before it.
            let name = opener.name.as_ref().unwrap_or(&self.said.none);
            let (ink, ink_font) = if opener.name.is_some() {
                (said.color, font)
            } else {
                (told.color, told_font)
            };
            let wide = text.measure(name, ink_font).min(width * 3 / 5);
            let side = tall.saturating_sub(GAP).min(24);
            let after = width.saturating_sub(wide);
            let at = left.saturating_add_unsigned(after);
            text.draw(canvas, name, (at, top, wide, tall), ink, ink_font);
            if let Some(icon) = &opener.icon {
                let x = at.saturating_sub_unsigned(side + GAP);
                let y = top.saturating_add_unsigned(tall.saturating_sub(side) / 2);
                canvas.draw_image((x, y, side, side), icon);
            }
            let kind_room = after.saturating_sub(side + 2 * GAP);
            text.draw(
                canvas,
                &opener.kind,
                (left, top, kind_room, tall),
                told.color,
                told_font,
            );
        }
        for (place, words) in (0_u32..).zip(&note) {
            let down = under.saturating_add_unsigned(place * line);
            text.draw(
                canvas,
                words,
                (left, down, room, line),
                told.color,
                told_font,
            );
        }
    }

    /// Draws the line at its foot that says how it is put away, at its
    /// left, under its hairline, as the cards' do; Back but on the
    /// first step, and Next or Finish, at its right, each a button as a
    /// question's are; and over the foot the dots that say which step it
    /// is.
    fn paint_foot(&self, canvas: &mut Canvas, text: &mut Text, theme: &Theme, layout: &Layout) {
        omorfos_ui::legend::paint(canvas, (text, theme), &self.put_away(), layout.legend);
        let mut button = |canvas: &mut Canvas, focus: Focus, area: Area, said: &str| {
            let states = self.states(focus).when(State::Active, focus == Focus::Next);
            let (style, font) = omorfos_ui::button_look(theme, Part::WelcomeButton, states);
            omorfos_ui::button(canvas, text, (&style, font), (said, area));
        };
        if self.step > 0 {
            button(canvas, Focus::Back, layout.back, &self.said.back);
        }
        let on = if self.last() {
            &self.said.finish
        } else {
            &self.said.next
        };
        button(canvas, Focus::Next, layout.next, on);

        // A dot for each step, ringed in the dim text's colour, which is
        // seen at 3 to 1: the one it is at wider and filled with the
        // accent, those it has been at filled dim, and those to come
        // hollow, so that the step is said by the shape as well as the
        // colour (ADR 123).
        let dim = theme.style(Part::AboutDetail, States::NONE).color;
        for (area, background) in self.dots(layout.dots, theme) {
            let style = Style {
                background,
                border: Edges::all(Line {
                    color: dim,
                    width: 1,
                }),
                radius: DOT / 2,
                ..Style::NONE
            };
            canvas.draw_box(area, &style);
        }
    }
}

/// Where the dots that say which step it is stand, `count` of them, side by
/// side in the middle of `area`, a dot apart, the one of the step `at`
/// wider than the rest.
fn dot_places(count: usize, at: usize, (left, top, room, tall): Area) -> Vec<Area> {
    let wide = |place: usize| if place == at { DOT_SHOWN } else { DOT };
    let all = (0..count).map(wide).map(|dot| dot + DOT).sum::<u32>();
    let mut across = left.saturating_add_unsigned(room.saturating_sub(all.saturating_sub(DOT)) / 2);
    let down = top.saturating_add_unsigned(tall.saturating_sub(DOT) / 2);
    (0..count)
        .map(|place| {
            let dot = (across, down, wide(place), DOT);
            across = across.saturating_add_unsigned(wide(place) + DOT);
            dot
        })
        .collect()
}

/// Where `count` dots stand in `area` `share` of the way from showing the
/// step `from` to showing `to`: each as wide as it is between the two,
/// set as [`dot_places`] sets them.
fn dot_places_between(
    count: usize,
    (from, to): (usize, usize),
    share: f32,
    area: Area,
) -> Vec<Area> {
    let (before, after) = (dot_places(count, from, area), dot_places(count, to, area));
    let wide = |place: usize| {
        let (one, two) = (
            f32::from(u16::try_from(before[place].2).unwrap_or(0)),
            f32::from(u16::try_from(after[place].2).unwrap_or(0)),
        );
        units((two - one).mul_add(share, one))
    };
    let widths: Vec<u32> = (0..count).map(wide).collect();
    let (left, top, room, tall) = area;
    let all = widths.iter().map(|dot| dot + DOT).sum::<u32>();
    let mut across = left.saturating_add_unsigned(room.saturating_sub(all.saturating_sub(DOT)) / 2);
    let down = top.saturating_add_unsigned(tall.saturating_sub(DOT) / 2);
    widths
        .into_iter()
        .map(|wide| {
            let dot = (across, down, wide, DOT);
            across = across.saturating_add_unsigned(wide + DOT);
            dot
        })
        .collect()
}

/// `length`, rounded to whole units.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a dot's width, between two widths of a few units"
)]
fn units(length: f32) -> u32 {
    length.round().max(0.0) as u32
}

#[cfg(test)]
mod tests {
    use omorfos_config::{Accent, Scheme};

    use super::*;

    fn theme() -> Theme {
        Theme::built_in(Scheme::Dark, Accent::default())
    }

    fn said() -> Said {
        let words = |word: &str| word.to_owned();
        Said {
            title: words("Welcome"),
            greeting: words("A few steps to make it yours."),
            keys: words("Keys"),
            scheme: words("Light or dark"),
            wallpaper: words("Wallpaper"),
            applications: words("What opens what"),
            chosen_elsewhere: words("Chosen in Settings"),
            none: words("None"),
            schemes: ["Dark", "Light", "With the day"].map(words),
            back: words("Back"),
            next: words("Next"),
            finish: words("Finish"),
            put_away: (String::new(), words(", or a click outside, puts it away")),
            put_away_named: words("Escape, or a click outside, puts it away"),
        }
    }

    /// `card` drawn under `theme`, its keys by their signs, at the scale of
    /// one.
    fn drawn(card: &Card, theme: &Theme) -> Canvas {
        let words = omorfos_i18n::Words::in_languages(&omorfos_i18n::COMPOSITOR, &[]);
        let naming = bridge::KeyWords::new(KeyNames::Signs, &words);
        let mut icons = WindowIcons::default();
        card.paint((&mut Text::new(), &mut icons, &naming), theme, Scale::ONE)
            .0
    }

    fn picture(colour: u8) -> Image {
        Image::new(16, 9, [colour, 0, 0, 255].repeat(16 * 9)).unwrap()
    }

    fn shown(wallpapers: usize, openers: usize) -> Shown {
        Shown {
            marks: (Some(picture(255)), Some(picture(0))),
            rows: vec![("Super+Return".to_owned(), "Open a terminal".to_owned())],
            schemes: vec![picture(10), picture(20), picture(30)],
            wallpapers: (0..wallpapers).map(|_| picture(40)).collect(),
            wallpaper_names: (0..wallpapers)
                .map(|place| format!("Wallpaper {place}"))
                .collect(),
            openers: (0..openers)
                .map(|place| Opener {
                    kind: format!("Kind {place}"),
                    name: (place % 2 == 0).then(|| format!("App {place}")),
                    icon: (place == 0).then(|| picture(50)),
                })
                .collect(),
        }
    }

    fn card(wallpapers: usize, openers: usize) -> Card {
        let in_use = (Some(1), SchemeChoice::Auto);
        Card::new(said(), shown(wallpapers, openers), in_use)
    }

    fn middle((left, top, width, height): Area) -> (i32, i32) {
        (
            left + (width / 2).cast_signed(),
            top + (height / 2).cast_signed(),
        )
    }

    #[test]
    fn the_keyboard_is_ringed_only_once_a_key_has_moved_it_and_a_press_takes_that() {
        // As a step opens, Next has the keyboard, unringed (finding 7 of
        // the review of 1 December 2026).
        let mut card = card(2, 6);
        let theme = theme();
        let focused = |card: &Card| card.states(Focus::Next).has(State::Focused);
        assert!(!focused(&card));
        card.key(Key::Left);
        card.key(Key::Right);
        assert!(focused(&card), "a key rings it");
        card.pointer_down(-1, -1, &theme);
        assert!(!focused(&card), "a press takes the ring");
        // Tab goes to the button that closes first, as on "About".
        let mut card = Card::new(said(), shown(2, 6), (None, SchemeChoice::Dark));
        card.key(Key::Next);
        assert_eq!(card.focus(), Focus::Close);
    }

    #[test]
    fn shift_and_tab_with_nothing_ringed_goes_to_the_last_stop_as_on_about() {
        // On to the second step by the pointer, nothing ringed; Shift and
        // Tab goes to the last stop, Next, as it does on "About" (finding 7
        // of the review of the three cards).
        let theme = theme();
        let layout = Layout::new(&theme);
        let mut card = card(2, 6);
        let (x, y) = middle(layout.next);
        assert_eq!(card.click(x, y, &theme), Outcome::Stay);
        assert_eq!(card.step(), Step::Keys);
        card.key(Key::Back);
        assert!(card.states(Focus::Next).has(State::Focused), "Next ringed");
        // And Tab from nothing to the first, the button that closes.
        let mut card = card_on_keys(&theme);
        card.key(Key::Next);
        assert!(card.states(Focus::Close).has(State::Focused));
    }

    /// A card on its second step, reached by the pointer.
    fn card_on_keys(theme: &Theme) -> Card {
        let mut card = card(2, 6);
        let (x, y) = middle(Layout::new(theme).next);
        card.click(x, y, theme);
        card
    }

    #[test]
    fn at_twice_the_size_the_rows_of_applications_are_as_tall_as_their_text() {
        // Each row's hairline in magenta, at 22pt: the rows are each a whole
        // row of the card apart, not squeezed for the note under them
        // (finding 3 of the review of the three cards).
        let large = Theme::parse(
            "dialog.about, dialog.about > detail, dialog.about > kbd { font-size: 22pt }\n\
             dialog.about > item { border-top: 1px solid #ff00ff }",
        )
        .unwrap();
        let line = large.font(Part::AboutDetail, States::NONE).line();
        let mut card = card(0, 6);
        while card.step() != Step::Applications {
            card.key(Key::Enter);
        }
        let canvas = drawn(&card, &large);
        let (left, top, _, _) = Layout::new(&large).body;
        let x = left.unsigned_abs() + 4;
        let (_, down) = canvas.units();
        let lines: Vec<u32> = (top.unsigned_abs()..down)
            .filter(|&y| canvas.at(x, y) == 0xffff_00ff)
            .collect();
        assert_eq!(lines.len(), 6, "{lines:?}");
        let apart = lines.windows(2).map(|pair| pair[1] - pair[0]).min();
        let pitch = Layout::new(&large).pitch;
        assert!(pitch >= line);
        assert_eq!(apart, Some(pitch), "a whole row each");
    }

    #[test]
    fn the_mark_is_drawn_in_the_scheme_in_use_as_it_changes() {
        // Its mark dark red, its mark light black (finding 8 of the review
        // of the three cards).
        let theme = theme();
        let layout = Layout::new(&theme);
        let (left, top, room, _) = layout.body;
        let across = left.saturating_add_unsigned(room.saturating_sub(MARK) / 2);
        let mark = (across, top.saturating_add_unsigned(GAP), MARK, MARK);
        let (x, y) = middle(mark);
        let at = |card: &Card| drawn(card, &theme).at(x.unsigned_abs(), y.unsigned_abs());
        let mut card = card(0, 0);
        let dark = at(&card);
        assert!(card.draw_in(Scheme::Light), "changed");
        assert!(!card.draw_in(Scheme::Light), "in it already");
        assert_eq!((dark, at(&card)), (0xffff_0000, 0xff00_0000));
    }

    #[test]
    fn at_twice_the_size_in_polish_its_foot_wraps_and_its_buttons_hold_their_words() {
        // Finding 2 of the review of the three cards: "Pomiń" wider than
        // Skip was, and the line at its foot cut.
        let large = Theme::parse(
            "dialog.about > legend { color: #ff00ff }\n\
             * { font-size: 22pt }",
        )
        .unwrap();
        let words =
            omorfos_i18n::Words::in_languages(&omorfos_i18n::COMPOSITOR, &["pl".to_owned()]);
        let mut card = Card::new(
            crate::welcome::said(&words),
            shown(0, 0),
            (None, SchemeChoice::Dark),
        );
        let mut text = Text::new();
        assert!(card.measure(&mut text, &large, (u32::MAX, 0)), "measured");
        assert!(
            !card.measure(&mut text, &large, (u32::MAX, 0)),
            "the same again"
        );
        let layout = Layout::fitted(&large, card.fit);
        let (wide, _) = omorfos_ui::button_size(
            &mut text,
            (&large, Part::WelcomeButton),
            &words.say("welcome-back", &[]),
        );
        assert!(layout.back.2 >= wide, "{} {wide}", layout.back.2);
        assert!(card.fit.lines >= 2, "{}", card.fit.lines);
        // Its words on a second line, under the first.
        let canvas = drawn(&card, &large);
        let ((left, top, across, tall), _) = layout.legend;
        let line = tall / card.fit.lines;
        let second = (top.unsigned_abs() + line + 4..top.unsigned_abs() + 2 * line)
            .any(|y| (left.unsigned_abs()..across).any(|x| canvas.at(x, y) == 0xffff_00ff));
        assert!(second, "a second line");
        // Its buttons inside the card, in order, apart.
        assert!(layout.back.0 + layout.back.2.cast_signed() < layout.next.0);
    }

    #[test]
    fn the_picture_in_use_has_a_tick_and_the_one_the_keyboard_is_on_a_ring_alone() {
        // Finding 6 of the review of the three cards: two outlines of the
        // accent, hard to tell apart.
        let theme = theme();
        let layout = Layout::new(&theme);
        let accent = theme.style(Part::WelcomeButton, States::NONE.with(State::Active));
        let accent = accent.background;
        let accent = 0xff00_0000
            | u32::from(accent.red) << 16
            | u32::from(accent.green) << 8
            | u32::from(accent.blue);
        // Dark in use; the keyboard on Light.
        let mut card = Card::new(said(), shown(0, 0), (None, SchemeChoice::Dark));
        while card.step() != Step::Scheme {
            card.key(Key::Enter);
        }
        card.key(Key::Up);
        card.key(Key::Right);
        assert_eq!(card.focus(), Focus::Scheme(1));
        let canvas = drawn(&card, &theme);
        let places = layout.pictures(3);
        let corner = |(left, top, width, _): Area| {
            let (right, top) = (left.unsigned_abs() + width, top.unsigned_abs());
            let all =
                (top..top + TICK + 8).flat_map(|y| (right - TICK - 8..right).map(move |x| (x, y)));
            all.filter(|&(x, y)| canvas.at(x, y) == accent).count()
        };
        assert!(corner(places[0]) > 50, "a tick on the one in use");
        assert_eq!(corner(places[1]), 0, "none on the one the keyboard is on");
        // The one in use no longer bordered in the accent, which is the
        // ring's.
        let in_use = theme.style(Part::WelcomeThumbnail, States::NONE.with(State::Active));
        assert_ne!(
            in_use.border.top.color,
            theme
                .style(Part::WelcomeThumbnail, States::NONE.with(State::Focused))
                .outline
                .color
        );
    }

    #[test]
    fn a_row_cut_short_is_a_stop_of_tab_that_enter_leaves_as_it_is() {
        let mut card = card(0, 0);
        card.key(Key::Enter);
        assert_eq!(card.step(), Step::Keys);
        card.cut(vec![Cut {
            on: Focus::Row(0),
            place: (0, 0, 10, 10),
            says: vec!["Open a terminal".to_owned(), "Super+Return".to_owned()],
        }]);
        // From Next, ringed by Enter: round to the bead, then the row.
        card.key(Key::Next);
        card.key(Key::Next);
        assert_eq!(card.focus(), Focus::Row(0));
        assert_eq!(card.key(Key::Enter), Outcome::Stay);
        assert_eq!(card.step(), Step::Keys, "nothing pressed");
        assert_eq!(card.tip(None).map(|cut| cut.on), Some(Focus::Row(0)));
    }

    #[test]
    fn two_rows_of_wallpapers_and_their_names_stand_above_the_dots() {
        // Five wallpapers, in two rows: the second ran over the dots and the
        // foot, as the step had the room of six rows of text alone.
        let theme = theme();
        let mut five = card(5, 0);
        five.measure(&mut Text::new(), &theme, (u32::MAX, 0));
        let layout = Layout::fitted(&theme, five.fit);
        let places = layout.pictures(5);
        let (_, top, _, tall) = places[4];
        let named = top.saturating_add_unsigned(tall + GAP / 2 + layout.told);
        assert!(named <= layout.dots.1, "{named} {:?}", layout.dots);
        // And no taller than one row needs, where there is one.
        let mut one = card(3, 0);
        one.measure(&mut Text::new(), &theme, (u32::MAX, 0));
        assert!(Layout::fitted(&theme, one.fit).whole.3 < layout.whole.3);
    }

    #[test]
    fn the_wide_dot_slides_to_the_next_step_as_the_dots_change_their_colours() {
        let theme = theme();
        let area = Layout::new(&theme).dots;
        let mut card = card(2, 6);
        let at_rest = card.dots(area, &theme);
        assert_eq!(at_rest[0].0.2, DOT_SHOWN, "the first wide, at rest");
        card.key(Key::Enter);
        // As it turns: the dots as they were, the first wide.
        assert!(card.moving());
        let turned = card.dots(area, &theme);
        assert_eq!(turned, at_rest, "as they were");
        // Half way: the first narrowing, the second widening, each between,
        // and their colours on their way.
        assert!(card.dots_along(0.5));
        assert!(!card.dots_along(0.5), "there already");
        let half = card.dots(area, &theme);
        for (place, (dot, _)) in half.iter().take(2).enumerate() {
            assert!(DOT < dot.2 && dot.2 < DOT_SHOWN, "{place}: {dot:?}");
        }
        assert_ne!(half[1].1, at_rest[1].1, "colour on its way");
        // Done: the second wide, in the accent, the first dim.
        card.dots_along(1.0);
        assert!(!card.moving());
        let done = card.dots(area, &theme);
        assert_eq!((done[0].0.2, done[1].0.2), (DOT, DOT_SHOWN));
        assert_eq!(done[1].1, at_rest[0].1, "the accent");
        // Each dot set as dot_places sets them at rest.
        let places: Vec<Area> = done.iter().map(|(place, _)| *place).collect();
        assert_eq!(places, dot_places(card.steps.len(), 1, area));
    }

    #[test]
    fn its_buttons_and_the_line_at_its_foot_stand_in_the_middle_of_the_foot() {
        // As much room over them, under the hairline, as under them, over
        // the card's edge (as the maintainer asked).
        let theme = theme();
        let layout = Layout::new(&theme);
        let ((_, hairline, _, _), _) = layout.legend;
        let (_, top, _, tall) = layout.next;
        let (_, _, _, height) = layout.whole;
        // Inside the hairline over them and the card's border under them.
        let edge = theme.style(Part::About, States::NONE).border.top.width;
        let over = top - hairline - edge.cast_signed();
        let under = height.cast_signed() - edge.cast_signed() - (top + tall.cast_signed());
        assert_eq!(over, under, "over {over}, under {under}");
    }

    #[test]
    fn up_and_down_go_a_row_at_a_time_among_the_wallpapers() {
        // Five wallpapers, three to a row: Up from Next to the last row,
        // Up to the first, Down to the last, Down to Next (finding 6).
        let mut card = Card::new(said(), shown(5, 0), (None, SchemeChoice::Dark));
        while card.step() != Step::Wallpaper {
            card.key(Key::Enter);
        }
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Wallpaper(3));
        card.key(Key::Right);
        assert_eq!(card.focus(), Focus::Wallpaper(4));
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Wallpaper(1));
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Wallpaper(1), "no row above");
        card.key(Key::Down);
        assert_eq!(card.focus(), Focus::Wallpaper(4));
        card.key(Key::Down);
        assert_eq!(card.focus(), Focus::Next);
    }

    #[test]
    fn next_goes_through_the_steps_back_returns_and_the_last_finishes() {
        let mut card = card(3, 2);
        assert_eq!(card.step(), Step::Welcome);
        assert_eq!(card.focus(), Focus::Next);
        let steps = [
            Step::Keys,
            Step::Scheme,
            Step::Wallpaper,
            Step::Applications,
        ];
        for step in steps {
            assert_eq!(card.key(Key::Enter), Outcome::Stay);
            assert_eq!(card.step(), step);
        }
        assert_eq!(card.key(Key::Enter), Outcome::Close, "finished");
        card.key(Key::Left);
        assert_eq!(card.focus(), Focus::Back);
        card.key(Key::Right);
        assert_eq!(card.focus(), Focus::Next);
        card.key(Key::Left);
        card.key(Key::Enter);
        assert_eq!(card.step(), Step::Wallpaper);
        assert_eq!(
            card.focus(),
            Focus::Next,
            "Next has the keyboard at each step"
        );
    }

    #[test]
    fn a_step_with_nothing_to_offer_is_left_out() {
        let shown = Shown {
            rows: Vec::new(),
            ..shown(0, 0)
        };
        let mut card = Card::new(said(), shown, (None, SchemeChoice::Dark));
        card.key(Key::Enter);
        assert_eq!(card.step(), Step::Scheme);
        assert_eq!(card.key(Key::Enter), Outcome::Close, "the last");
        // On the first step there is no going back.
        let mut first = self::card(1, 1);
        first.key(Key::Left);
        assert_eq!(first.focus(), Focus::Next);
    }

    #[test]
    fn the_bead_and_escape_close_it_at_any_step_and_nothing_else_does() {
        let mut card = card(2, 1);
        card.key(Key::Enter);
        assert_eq!(card.key(Key::Escape), Outcome::Close);
        // Tab goes along the buttons as they stand, Back and Next, then the
        // button in the corner that closes it, and round (ADR 123); Next
        // has the keyboard first.
        card.key(Key::Next);
        assert_eq!(card.focus(), Focus::Close);
        assert_eq!(card.key(Key::Enter), Outcome::Close);
        card.key(Key::Next);
        assert_eq!(card.focus(), Focus::Back, "round to the first button");
        card.key(Key::Back);
        assert_eq!(card.focus(), Focus::Close, "back round");
    }

    #[test]
    fn the_arrows_go_along_the_choices_and_enter_chooses() {
        let mut card = card(3, 0);
        card.key(Key::Enter);
        card.key(Key::Enter);
        assert_eq!(card.step(), Step::Scheme);
        // Up from the buttons goes to the scheme in use.
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Scheme(2));
        card.key(Key::Right);
        assert_eq!(card.focus(), Focus::Scheme(2), "no further");
        card.key(Key::Left);
        assert_eq!(
            card.key(Key::Enter),
            Outcome::Choose(Choice::Scheme(SchemeChoice::Light))
        );
        card.saved(Choice::Scheme(SchemeChoice::Light));
        card.key(Key::Down);
        assert_eq!(card.focus(), Focus::Next);
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Scheme(1), "the one in use now");
        card.key(Key::Down);
        card.key(Key::Enter);
        assert_eq!(card.step(), Step::Wallpaper);
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Wallpaper(1));
        card.key(Key::Left);
        card.key(Key::Left);
        assert_eq!(card.focus(), Focus::Wallpaper(0), "no further");
        assert_eq!(card.key(Key::Enter), Outcome::Choose(Choice::Wallpaper(0)));
        card.saved(Choice::Wallpaper(0));
        // Up on a choice stays.
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Wallpaper(0));
    }

    #[test]
    fn up_where_nothing_is_in_use_goes_to_the_first_and_without_choices_stays() {
        let mut card = Card::new(said(), shown(2, 0), (None, SchemeChoice::Dark));
        for _ in 0..3 {
            card.key(Key::Enter);
        }
        assert_eq!(card.step(), Step::Wallpaper);
        card.key(Key::Up);
        assert_eq!(card.focus(), Focus::Wallpaper(0));
        let mut first = self::card(1, 1);
        first.key(Key::Up);
        assert_eq!(first.focus(), Focus::Next);
    }

    #[test]
    fn twice_the_text_makes_its_rows_and_buttons_taller_rather_than_cut() {
        // A row as tall as one of the card of the keys (ADR 126); a button
        // as a question's.
        let normal = Layout::new(&theme());
        assert_eq!((normal.pitch, normal.next.3), (28, 36));
        let large = Theme::parse(
            "dialog.about, dialog.about > detail, dialog.about > kbd,\n\
             dialog.welcome > button { font-size: 22pt }",
        )
        .unwrap();
        let layout = Layout::new(&large);
        // A row holds a line of 36, and a line of its details, as under a
        // picture, is as tall as one.
        assert!(layout.pitch >= 36, "{}", layout.pitch);
        assert_eq!(layout.told, 36);
        // A button's one line, with no padding over or under.
        assert_eq!(layout.next.3, 36);
        let huge = Theme::parse("dialog.welcome > button { font-size: 30pt }").unwrap();
        assert_eq!(Layout::new(&huge).next.3, 50);
        // Its own, not a question's (ADR 110).
        let question = Theme::parse("dialog.question > button { font-size: 30pt }").unwrap();
        assert_eq!(Layout::new(&question).next.3, 36);
        // The heading, in a part of its own (ADR 123), made larger alone:
        // as tall as a line of it, and the body under it, set apart.
        let heading = Theme::parse("dialog.welcome > heading { font-size: 40pt }").unwrap();
        let heading = Layout::new(&heading);
        assert_eq!(heading.heading.3, 66);
        assert_eq!(
            heading.body.1,
            heading.heading.1 + (66 + UNDER_HEADING).cast_signed()
        );
        // As much room over the heading as under it, inside the card's
        // padding.
        let padding = theme().style(Part::About, States::NONE).inset().top;
        assert_eq!(heading.heading.1, (padding + UNDER_HEADING).cast_signed());
        // Next written larger while it is the one that goes on, or has the
        // keyboard: the buttons as tall as that.
        for rule in [
            "dialog.welcome > button:default { font-size: 30pt }",
            "dialog.welcome > button:focus { font-size: 30pt }",
        ] {
            assert_eq!(
                Layout::new(&Theme::parse(rule).unwrap()).next.3,
                50,
                "{rule}"
            );
        }
        // And the card is as much taller.
        assert!(layout.whole.3 > normal.whole.3);
    }

    #[test]
    fn a_click_does_what_it_is_on_and_the_pointer_lights_it() {
        let theme = theme();
        let layout = Layout::new(&theme);
        let mut card = card(2, 1);
        let (x, y) = middle(layout.next);
        assert!(card.point(x, y, &theme));
        assert!(!card.point(x + 1, y, &theme), "still on it");
        assert_eq!(card.click(x, y, &theme), Outcome::Stay);
        assert_eq!(card.step(), Step::Keys);
        assert!(
            !card.point(-1, -1, &theme),
            "nothing lit on the step gone to"
        );
        let (x, y) = middle(layout.back);
        card.click(x, y, &theme);
        assert_eq!(card.step(), Step::Welcome);
        // Back is not there on the first step.
        assert_eq!(card.click(x, y, &theme), Outcome::Stay);
        assert_eq!(card.step(), Step::Welcome);
        card.key(Key::Enter);
        card.key(Key::Enter);
        let (x, y) = middle(layout.pictures(3)[0]);
        assert_eq!(
            card.click(x, y, &theme),
            Outcome::Choose(Choice::Scheme(SchemeChoice::Dark))
        );
        // In the top left corner, the button that closes it, in its box of
        // 32 though off its bead; in the other, nothing (ADR 123).
        assert_eq!(card.click(2, 2, &theme), Outcome::Close);
        let right = WIDTH.cast_signed() - 2;
        assert_eq!(card.click(right, 2, &theme), Outcome::Stay);
        assert_eq!(card.click(-5, -5, &theme), Outcome::Stay);
        // With a titlebar's buttons at the right, there.
        assert!(card.buttons(ButtonSide::Right));
        assert!(!card.buttons(ButtonSide::Right), "already there");
        assert_eq!(card.click(right, 2, &theme), Outcome::Close);
        assert_eq!(card.click(2, 2, &theme), Outcome::Stay);
    }

    #[test]
    fn a_choice_not_saved_is_said_until_the_next_is_or_the_step_changes() {
        let mut card = card(2, 0);
        card.refused("read only".to_owned());
        assert_eq!(card.problem.as_deref(), Some("read only"));
        card.saved(Choice::Wallpaper(0));
        assert_eq!(card.problem, None);
        card.refused("read only".to_owned());
        card.key(Key::Enter);
        assert_eq!(card.problem, None);
    }

    #[test]
    fn a_wallpaper_said_to_be_in_use_that_is_not_offered_is_none() {
        let card = Card::new(said(), shown(1, 0), (Some(5), SchemeChoice::Dark));
        assert_eq!(card.wallpaper, None);
    }

    /// How many pixels of `area` of `canvas` are not the card's own colour.
    fn inked(canvas: &Canvas, (left, top, width, height): Area) -> usize {
        // As a canvas holds it: each of red, green and blue as much of
        // itself as the colour, which is glass, is there at all.
        let color = theme().style(Part::Launcher, States::NONE).background;
        let share = |channel: u8| {
            let shared = (u16::from(channel) * u16::from(color.alpha) + 127) / 255;
            u8::try_from(shared).unwrap()
        };
        let (red, green, blue) = (share(color.red), share(color.green), share(color.blue));
        let ground = u32::from_be_bytes([color.alpha, red, green, blue]);
        let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
        (top..top + height)
            .flat_map(|y| (left..left + width).map(move |x| (x, y)))
            .filter(|(x, y)| canvas.at(*x, *y) != ground)
            .count()
    }

    #[test]
    fn the_step_is_said_by_the_shape_of_its_dot_as_well_as_its_colour() {
        use omorfos_config::{Accent, Scheme};
        let argb =
            |color: Color| u32::from_be_bytes([color.alpha, color.red, color.green, color.blue]);
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::built_in(scheme, Accent::Cyan);
            let layout = Layout::new(&theme);
            let dim = argb(theme.style(Part::LauncherDescription, States::NONE).color);
            let accent = theme.style(Part::WelcomeButton, States::NONE.with(State::Active));
            let accent = argb(accent.background);
            let mut card = card(2, 6);
            let count = card.steps.len();
            for step in 0..count {
                let canvas = drawn(&card, &theme);
                let ground = canvas.at(layout.dots.0.unsigned_abs(), layout.dots.1.unsigned_abs());
                let places = dot_places(count, step, layout.dots);
                for (place, (x, y, wide, tall)) in places.into_iter().enumerate() {
                    let (x, y) = (x.unsigned_abs(), y.unsigned_abs());
                    // The one it is at wider than the rest.
                    assert_eq!(
                        wide,
                        if place == step { 20 } else { DOT },
                        "{scheme:?} {step}"
                    );
                    assert_eq!(tall, DOT);
                    // Ringed in the dim text's colour, at its top.
                    assert_eq!(
                        canvas.at(x + wide / 2, y),
                        dim,
                        "{scheme:?}: ring of {place}"
                    );
                    // Filled with the accent where it is, dim where it has
                    // been, and hollow where it is to go.
                    let inside = canvas.at(x + wide / 2, y + tall / 2);
                    let filled = match place.cmp(&step) {
                        std::cmp::Ordering::Less => dim,
                        std::cmp::Ordering::Equal => accent,
                        std::cmp::Ordering::Greater => ground,
                    };
                    assert_eq!(inside, filled, "{scheme:?}: dot {place} at {step}");
                }
                card.key(Key::Enter);
                // Its dots at rest where they go.
                card.dots_along(1.0);
            }
        }
    }

    #[test]
    fn its_foot_has_the_room_for_how_it_is_put_away_whole_in_english_and_polish() {
        let theme = Theme::default();
        let (_, room) = Layout::new(&theme).legend;
        let mut text = Text::new();
        let font = theme.font(Part::AboutLegend, States::NONE);
        let key = theme.style(Part::AboutLegendKey, States::NONE);
        let key_font = theme.font(Part::AboutLegendKey, States::NONE);
        let escape = omorfos_ui::legend::ESCAPE;
        let cap = text.measure(escape.0, key_font) + key.inset().across();
        for languages in [Vec::new(), vec!["pl".to_owned()]] {
            let words = omorfos_i18n::Words::in_languages(&omorfos_i18n::COMPOSITOR, &languages);
            let said = crate::welcome::said(&words);
            let (before, after) = &said.put_away;
            let wide = cap + text.measure(before, font) + text.measure(after, font);
            assert!(wide <= room, "{wide} in {room}: {before}{after}");
            let named = text.measure(&said.put_away_named, font);
            assert!(named <= room, "{named} in {room}");
        }
    }

    #[test]
    fn its_foot_says_how_it_is_put_away_at_the_left_its_buttons_at_the_right() {
        // The key in the line at its foot in a colour of its own.
        let keyed = Theme::parse("dialog.about > legend > kbd { background: #ff00ff }").unwrap();
        let layout = Layout::new(&keyed);
        let mut card = card(2, 6);
        let magenta = 0xffff_00ff;
        let ((left, top, _, tall), words) = layout.legend;
        let foot = |canvas: &Canvas, color: u32| {
            let rows = top.unsigned_abs()..(top.unsigned_abs() + tall);
            let all = rows.flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
            all.filter(|&(x, y)| canvas.at(x, y) == color)
                .map(|(x, _)| x)
                .collect::<Vec<_>>()
        };
        // Escape drawn as a key at the left, short of the buttons, which
        // are at the right: Back and Next (ADR 123).
        let painted = drawn(&card, &keyed);
        let key = foot(&painted, magenta);
        assert!(key.len() > 20, "a key");
        let start = left.unsigned_abs() + keyed.style(Part::AboutLegend, States::NONE).inset().left;
        assert!(
            key.iter()
                .min()
                .is_some_and(|x| (start..start + 3).contains(x)),
            "{key:?}"
        );
        assert!(layout.back.0 < layout.next.0);
        assert!(layout.next.0 + layout.next.2.cast_signed() > (WIDTH * 3 / 4).cast_signed());
        assert!(
            start.saturating_add(words) < layout.back.0.unsigned_abs(),
            "words short of Back"
        );
        // Keys named, Escape is in the words, and no key is drawn.
        assert!(card.name_keys(KeyNames::Words));
        assert!(!card.name_keys(KeyNames::Words), "named already");
        let named = drawn(&card, &keyed);
        assert_eq!(foot(&named, magenta), Vec::<u32>::new(), "no key");
        // At twice the size, its words still stop short of Back.
        let large =
            Theme::parse("dialog.about > legend, dialog.about > legend > kbd { font-size: 22pt }")
                .unwrap();
        let layout = Layout::new(&large);
        let ((left, top, _, tall), _) = layout.legend;
        let canvas = drawn(&card, &large);
        let ground = canvas.at(
            layout.back.0.unsigned_abs() - 2,
            top.unsigned_abs() + tall / 2,
        );
        let gap = (layout.back.0.unsigned_abs() - GAP)..layout.back.0.unsigned_abs();
        let rows = (top.unsigned_abs() + 10)..(top.unsigned_abs() + tall);
        let inked = gap.flat_map(|x| rows.clone().map(move |y| (x, y)));
        let inked = inked.filter(|&(x, y)| canvas.at(x, y) != ground).count();
        assert_eq!(inked, 0, "nothing in the room before Back, from {left}");
    }

    #[test]
    fn every_steps_heading_is_written_in_its_own_part() {
        // In its own colour, here magenta, as heavy as its part makes it.
        let theme = Theme::parse("dialog.welcome > heading { color: #ff00ff }").unwrap();
        let layout = Layout::new(&theme);
        let canvas = drawn(&card(2, 6), &theme);
        let (left, top, wide, tall) = layout.heading;
        let rows = top.unsigned_abs()..top.unsigned_abs() + tall;
        let all = rows.flat_map(|y| (0..wide).map(move |x| (left.unsigned_abs() + x, y)));
        let magenta = all.filter(|&(x, y)| canvas.at(x, y) == 0xffff_00ff).count();
        assert!(magenta > 20, "{magenta}");
        assert_eq!(theme.font(Part::WelcomeHeading, States::NONE).weight, 600);
    }

    #[test]
    fn every_steps_heading_is_in_the_middle_across() {
        let theme = theme();
        let layout = Layout::new(&theme);
        let mut card = card(2, 6);
        let (left, top, wide, tall) = layout.heading;
        let middle = left.unsigned_abs() + wide / 2;
        for step in 0..5 {
            let canvas = drawn(&card, &theme);
            // The columns of the heading that have ink in them.
            let column = |x| inked(&canvas, (x, top, 1, tall)) > 0;
            let xs = left..left + wide.cast_signed();
            let inked: Vec<u32> = xs.filter(|&x| column(x)).map(i32::unsigned_abs).collect();
            let (first, last) = (inked[0], inked[inked.len() - 1]);
            let drawn = first.midpoint(last);
            assert!(
                drawn.abs_diff(middle) <= 4,
                "step {step}: {drawn} round {middle}"
            );
            card.key(Key::Enter);
        }
    }

    #[test]
    fn each_step_is_drawn_with_its_own_and_every_one_with_its_buttons() {
        let theme = theme();
        let layout = Layout::new(&theme);
        let mut card = card(2, 6);
        assert_eq!(Card::size(&theme).0, WIDTH);
        for step in 0..5 {
            card.refused("why".to_owned());
            let canvas = drawn(&card, &theme);
            assert!(inked(&canvas, layout.body) > 50, "step {step}");
            assert!(inked(&canvas, layout.next) > 50, "Next, at step {step}");
            // The bead that closes it in the top left corner, 12 in, and
            // nothing in the middle of where it would be in the other, whose
            // curve its square's corner touches.
            assert!(
                inked(&canvas, (12, 12, 16, 16)) > 150,
                "the bead, at {step}"
            );
            let right = (WIDTH - 12 - 12).cast_signed();
            assert_eq!(inked(&canvas, (right, 16, 8, 8)), 0, "nothing at the right");
            assert_eq!(inked(&canvas, layout.back) > 0, step > 0, "Back, at {step}");
            card.key(Key::Enter);
        }
        // Next with the keyboard is ringed: back from nothing to Next, the
        // last, on the first step, which has no Back; its ring round it.
        let mut ringed = self::card(0, 0);
        let around = |(left, top, wide, tall): Area| (left - 4, top - 4, wide + 8, tall + 8);
        let plain = inked(&drawn(&ringed, &theme), around(layout.next));
        ringed.key(Key::Back);
        assert_eq!(ringed.focus(), Focus::Next);
        let focused = inked(&drawn(&ringed, &theme), around(layout.next));
        assert!(focused > plain, "{focused} {plain}");
        // And so is the button that closes it, after Next, its ring round
        // its bead.
        let round = (12 - 4, 12 - 4, 16 + 8, 16 + 8);
        let plain = inked(&drawn(&ringed, &theme), round);
        ringed.key(Key::Next);
        assert_eq!(ringed.focus(), Focus::Close);
        let focused = inked(&drawn(&ringed, &theme), round);
        assert!(focused > plain, "{focused} {plain}");
        // Without a mark, the first step still says hello.
        let shown = Shown {
            marks: (None, None),
            ..shown(0, 0)
        };
        let markless = Card::new(said(), shown, (None, SchemeChoice::Dark));
        let canvas = drawn(&markless, &theme);
        assert!(inked(&canvas, layout.body) > 50);
    }
}
