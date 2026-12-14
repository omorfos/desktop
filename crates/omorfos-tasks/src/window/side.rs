//! The window's sidebar (ADR 138, DESIGN.md "A folded sidebar"): the two
//! views, Processes and Resources, each its sign and its words, in a
//! column at the window's left under the row of controls, and the button
//! at the row's start that folds it, which stays in sight.
//!
//! Folded, by that button or by itself where the window is narrower than
//! the sidebar open and the content's least width, it is a strip of the
//! entries' signs beside the content, each still pressed and walked by the
//! keyboard as open, and telling its words in a tooltip: once the pointer
//! has rested on it half a second, and at once where the keyboard rings it
//! (ADR 117). The button has its tooltip too, of what a press does. It
//! folds and opens over the theme's transitions, the content beside it
//! following, and its signs where they are; where there is no room for it
//! open beside the content, its button opens it over the content, nothing
//! under it moving, until an entry is chosen, the keyboard leaves it, a
//! press lands off it, or Escape. Whether it is folded is kept while the
//! window is open.

use std::time::Duration;

use omorfos_config::Part;
use omorfos_icons::Sign;
use omorfos_shell::typing::Key;
use omorfos_ui::field::{Reach, Way};
use omorfos_ui::{Area, Canvas, Scale, sidebar, tooltip};

use super::{Button, Pane, Stop, Target, View, signs};

/// Each view's sign, in the order of [`View::ALL`].
const SIGNS: [Sign; 2] = [Sign::Tasks, Sign::Activity];

/// Whether the sidebar is folded by its button, which is kept while the
/// window is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Fold {
    /// Open beside the content, where there is room for it.
    Open,
    /// Folded to its strip, as its button left it.
    Folded,
}

/// What has a tooltip in the sidebar's corner of the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Tip {
    /// The button that folds the sidebar: what a press does.
    Fold,
    /// An entry of the folded sidebar, by its place: its words.
    Entry(usize),
}

impl Pane {
    /// Whether there is room for the sidebar open beside the content, in
    /// the window as wide as it was last laid out.
    fn room_for_sidebar(&self) -> bool {
        sidebar::docks(&self.theme, (self.width, Part::Tasks), false)
    }

    /// Whether the sidebar is open over the content: there is no room for
    /// it beside it, and its button opened it.
    pub(super) fn over(&self) -> bool {
        self.overlay.is_some() && !self.room_for_sidebar()
    }

    /// Whether the sidebar is to be open: beside the content, where there
    /// is room and it is not folded, or over it.
    pub(super) fn open(&self) -> bool {
        (self.fold == Fold::Open && self.room_for_sidebar()) || self.over()
    }

    /// How wide the sidebar beside the content is, as last painted: as wide
    /// as it is, where there is room for it open; its strip otherwise, as
    /// it opens over the content.
    pub(super) fn beside(&self) -> u32 {
        if self.room_for_sidebar() {
            self.slid
        } else {
            sidebar::strip(&self.theme)
        }
    }

    /// Sends the sidebar open or folded, as it is to be at the time last
    /// told, and keeps how wide it is then; at once where it has not yet
    /// been painted, so that a window opened narrow does not fold as it
    /// opens.
    pub(super) fn glide_sidebar(&mut self, first: bool) {
        let open = self.open();
        if first {
            self.slide.put(open);
        } else {
            self.slide.go(open, self.now);
        }
        self.slid = self.slide.width(self.now);
    }

    /// Folds the sidebar open over the content back to its strip, the
    /// keyboard given back to where it was before it came into it, or,
    /// where that is no longer, to the button that folds it.
    pub(super) fn fold_back(&mut self) {
        if !self.over() {
            return;
        }
        let back = self.overlay.take().unwrap_or(Stop::Fold);
        let here = self.stops().contains(&back);
        self.focus = if here { back } else { Stop::Fold };
        self.stale = true;
    }

    /// Takes in that the keyboard has moved off the sidebar, by Tab or
    /// Shift+Tab: open over the content, it folds back.
    pub(super) fn left_sidebar(&mut self) {
        if self.focus != Stop::Sidebar && self.overlay.take().is_some() {
            self.stale = true;
        }
    }

    /// Does what the button that folds the sidebar does: where there is
    /// room for it beside the content, folds it to its strip or opens it
    /// again, as kept while the window is open; where there is none, opens
    /// it over the content with the keyboard in it, or folds it back.
    pub(super) fn fold(&mut self) {
        self.stale = true;
        if self.room_for_sidebar() {
            self.fold = match self.fold {
                Fold::Open => Fold::Folded,
                Fold::Folded => Fold::Open,
            };
        } else if self.over() {
            self.fold_back();
        } else {
            self.overlay = Some(self.focus);
            self.focus = Stop::Sidebar;
        }
    }

    /// Does what `key` does with the keyboard in the sidebar, Enter or Space
    /// being `pressing`: Up, Down, Home and End walk its entries, Enter or
    /// Space show the view of the one it is on, and Escape folds it back
    /// where it is open over the content.
    pub(super) fn sidebar_key(&mut self, key: &Key, pressing: bool) {
        let walked = match key {
            _ if pressing => sidebar::Key::Choose,
            Key::Up => sidebar::Key::Up,
            Key::Down => sidebar::Key::Down,
            Key::Move {
                way: Way::Back,
                reach: Reach::Line,
                ..
            } => sidebar::Key::Home,
            Key::Move {
                way: Way::On,
                reach: Reach::Line,
                ..
            } => sidebar::Key::End,
            Key::Escape => return self.fold_back(),
            _ => return,
        };
        let was = self.sidebar;
        if let sidebar::Keyed::Chose(place) = self.sidebar.key(walked, View::ALL.len()) {
            self.entry_pressed(place);
        }
        self.stale |= self.sidebar != was;
    }

    /// Takes in a press of the pointer going down on `target`: off the
    /// sidebar open over the content, and off the button that folds it, it
    /// folds back, and the press goes on to what it is on.
    pub(super) fn pressed_off_sidebar(&mut self, target: Target) {
        if !matches!(target, Target::Entry(_) | Target::Sidebar | Target::Fold) {
            self.fold_back();
        }
    }

    /// Shows the view of the entry at `place`, as a press let go on it
    /// does, and folds the sidebar back where it was open over the content.
    pub(super) fn entry_pressed(&mut self, place: usize) {
        self.show(View::ALL[place]);
        self.fold_back();
    }

    /// Whether the sidebar, as last painted, or the tooltip of one of its
    /// entries or of its button, is under the point `(x, y)`, and which of
    /// its entries: a tooltip is what it is of, so that it stays while the
    /// pointer is on it (ADR 117).
    pub(super) fn sidebar_target(&self, (x, y): (i32, i32)) -> Option<Target> {
        let within = |(left, top, wide, tall): Area| {
            (left..left.saturating_add_unsigned(wide)).contains(&x)
                && (top..top.saturating_add_unsigned(tall)).contains(&y)
        };
        if let Some((tip, _)) = self.tip_laid.filter(|(_, area)| within(*area)) {
            return Some(match tip {
                Tip::Fold => Target::Fold,
                Tip::Entry(place) => Target::Entry(place),
            });
        }
        let laid = &self.sidebar_laid;
        within(laid.area).then(|| sidebar::hit(laid, (x, y)).map_or(Target::Sidebar, Target::Entry))
    }

    /// Paints the button that folds the sidebar over `area` at `scale`: its
    /// sign says what a press does, fold it or open it.
    pub(super) fn paint_fold(&mut self, canvas: &mut Canvas, area: Area, scale: Scale) {
        let sign = if self.open() {
            Sign::Fold
        } else {
            Sign::Unfold
        };
        let states = self.button_states(Stop::Fold, Target::Fold);
        let button = Button {
            label: "",
            sign: Some(sign),
            danger: false,
        };
        self.paint_button(canvas, (&button, area), states, scale);
    }

    /// Paints the sidebar over `area`, as wide as it is at the time last
    /// told, at `scale`; and keeps where it and its entries are.
    pub(super) fn paint_sidebar(
        &mut self,
        canvas: &mut Canvas,
        area: Area,
        scale: Scale,
    ) -> Vec<Area> {
        let (left, top, _, tall) = area;
        self.sidebar.focused = self.ringed(Stop::Sidebar);
        let at = (left, top, self.slid, tall);
        let laid = sidebar::lay_out(&self.theme, at, View::ALL.len());
        let labels = self.views.each_ref().map(String::as_str);
        let (text, theme, icons) = (&mut self.text, &self.theme, &mut self.icons);
        let mut sign = |canvas: &mut Canvas, place: usize, at, color| {
            let sign = SIGNS[place];
            signs::draw((&mut *icons, canvas), sign, at, (color, scale));
        };
        sidebar::paint(
            canvas,
            text,
            theme,
            (&labels, &laid),
            &self.sidebar,
            &mut sign,
        );
        let entries = laid.entries.clone();
        self.sidebar_laid = laid;
        entries
    }

    /// What has a tooltip that `target` is, as painted: the button that
    /// folds the sidebar, and an entry of the sidebar folded to its strip,
    /// whose words are not shown.
    fn tip_of(&self, target: Target) -> Option<Tip> {
        let folded = self.slid <= sidebar::strip(&self.theme);
        match target {
            Target::Fold => Some(Tip::Fold),
            Target::Entry(place) if folded => Some(Tip::Entry(place)),
            _ => None,
        }
    }

    /// Takes in that the pointer is over `target`, at the time last told:
    /// a tooltip waits for it to rest there, or goes.
    pub(super) fn rest_on(&mut self, target: Target) {
        let tip = self.tip_of(target);
        self.stale |= self.resting.over(tip, self.now);
    }

    /// Takes in a press of the pointer: the tooltip goes, and stays away
    /// until the pointer leaves what it was of.
    pub(super) fn tip_pressed(&mut self) {
        self.stale |= self.resting.clicked();
    }

    /// Puts the tooltip shown away at Escape, before anything else is done
    /// with it (DESIGN.md, Keys). Returns whether there was one.
    pub(super) fn put_tip_away(&mut self) -> bool {
        let shown = self.resting.clicked();
        self.stale |= shown;
        shown
    }

    /// Takes in where the keyboard is, as it is used: on the button that
    /// folds the sidebar, or on an entry of the folded sidebar, its tooltip
    /// is shown at once; anywhere else, none.
    pub(super) fn ring_tip(&mut self) {
        let ringed = match self.focus {
            Stop::Fold => Some(Target::Fold),
            Stop::Sidebar => Some(Target::Entry(self.sidebar.keyboard)),
            _ => None,
        };
        let tip = ringed.and_then(|target| self.tip_of(target));
        self.stale |= self.resting.ringed(tip);
    }

    /// When a tooltip waited for is to be shown, for the window to wake
    /// then though nothing else happens.
    pub(crate) fn deadline(&self) -> Option<Duration> {
        self.resting.deadline()
    }

    /// Paints the tooltip shown, if one is, at `scale` on `canvas`: under
    /// the button that folds the sidebar, laid over `fold`, or against the
    /// right of the folded sidebar, level with its entry; and keeps where it
    /// is.
    pub(super) fn paint_tip(&mut self, canvas: &mut Canvas, fold: Area, scale: Scale) {
        let shown = self.resting.shown().copied();
        let tip = shown.and_then(|tip| match tip {
            Tip::Fold => {
                let (left, top, _, tall) = fold;
                let words = if self.open() {
                    "window-fold"
                } else {
                    "window-unfold"
                };
                let at = (left, top + tall.cast_signed());
                Some((tip, (self.words.say(words, &[]), at, None)))
            }
            // An entry is one of the views, laid out before its tooltip.
            Tip::Entry(place) => {
                let laid = &self.sidebar_laid;
                let (left, wide) = (laid.area.0, laid.area.2);
                let entry = laid.entries.get(place).zip(self.views.get(place));
                entry.map(|(&(_, top, _, tall), words)| {
                    let at = (left + wide.cast_signed(), top);
                    (tip, (words.clone(), at, Some(tall)))
                })
            }
        });
        self.tip_laid = tip.map(|(tip, (words, (left, top), level))| {
            let drawn = tooltip(&mut self.text, &self.theme, &[words], scale);
            let (wide, tall) = drawn.units();
            // Level with the middle of its entry.
            let down = level.map_or(0, |level| (level.cast_signed() - tall.cast_signed()) / 2);
            let at = (left, top + down);
            canvas.draw_over_at(at, &drawn, 1.0);
            (tip, (at.0, at.1, wide, tall))
        });
    }

    /// Has nothing move where `still`, as where motion is reduced: the
    /// sidebar folds and opens at once.
    pub(crate) const fn reduce_motion(&mut self, still: bool) {
        self.slide = self.slide.with_motion(!still);
    }

    /// Whether the sidebar is another width at `now`, which is taken as
    /// the time, than it was last painted, as it folds or opens, or a
    /// tooltip waited for is now due: so that it is drawn again, a frame at
    /// a time, until it is drawn as it is to be.
    pub(crate) fn moving(&mut self, now: Duration) -> bool {
        self.now = now;
        let due = self.resting.at(now);
        due || self.slide.width(now) != self.slid
    }
}
