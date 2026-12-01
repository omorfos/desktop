//! The cards the compositor shows in the middle of the screen, "About" and
//! the card of the keys that matter: what each is as it is shown, how it is
//! brought up to date and drawn, and what the keyboard and the pointer do
//! to it (ADR 123, ADR 126).

pub(crate) mod paint;

pub(crate) mod dressed;
pub(crate) mod greeting;
pub(crate) mod input;
pub(crate) mod list;
pub(crate) mod walk;
pub(crate) mod welcome;

use std::time::{Duration, Instant};

use omorfos_config::{
    ButtonSide, Config, Font, KeyNames, Part, Scheme, State, States, Style, Theme,
};
use omorfos_core::System;
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use omorfos_i18n::Words;
use omorfos_ui::{Area, Seen};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::utils::{Logical, Point, Rectangle};

use crate::Scale;
use crate::bridge;
use crate::card::dressed::Dressed;
use crate::card::list::List;
use crate::card::paint as cards;
use crate::card::paint::{Cut, Drawn};
use crate::card::walk::Walk;
use crate::compositor::{Card, Compositor, Element, NOTICE_MARGIN, Painted, View, logical};
use crate::glass::{self, Pane};
use crate::icons::WindowIcons;
use crate::outputs::Head;
use crate::paint::{Motion, Text};
use crate::shadows::{Shades, Shadowing};
use crate::tips::Tip;
use omorfos_ui::scrolling::OnBar;

/// The widest "About" gets, in units of layout.
const ABOUT_WIDTH: u32 = 640;

/// What `CREDITS.md` said as omorfos was built, for "About" to show.
const CREDITS: &str = include_str!("../../../../docs/CREDITS.md");

/// What of "About" or the card of the keys the keyboard is on, after Tab
/// (ADR 123).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum OnCard {
    /// The button that closes it.
    Close,
    /// Its button that copies.
    Copy,
    /// A row of what it lists cut short, which shows all of itself, by
    /// its place among them, those shown still first (ADR 123's addendum).
    Row(usize),
    /// What it lists, which the keys of scrolling scroll.
    List,
}

/// What "About" says omorfos is: its version, for a release, as `0.1.0` or
/// `0.2.0-rc1`; or the build `make` names anything else, built from a
/// commit no release is tagged on, as `nightly-07dde664`.
pub(crate) fn shown_version() -> &'static str {
    named_build(option_env!("OMORFOS_BUILD"), env!("CARGO_PKG_VERSION"))
}

/// `build`, where it names one, or else `version`.
fn named_build(build: Option<&'static str>, version: &'static str) -> &'static str {
    build.filter(|build| !build.is_empty()).unwrap_or(version)
}

/// omorfos's mark in `scheme`, as large as "About" draws it, in pixels at
/// `scale`; none where it cannot be drawn.
fn about_mark(scheme: Scheme, scale: Scale) -> Option<omorfos_ui::Image> {
    let side = scale.pixels(cards::ABOUT_MARK.cast_signed()).unsigned_abs();
    let brand = match scheme {
        Scheme::Dark => omorfos_brand::Scheme::Dark,
        Scheme::Light => omorfos_brand::Scheme::Light,
    };
    let drawn = omorfos_brand::draw(&omorfos_brand::mark(brand), (side, side));
    drawn.and_then(|png| omorfos_icons::decode_png(&png))
}

/// What "About" lists of `system` and what is someone else's, `room`
/// across, with room for the button that copies, `copy` large: what the
/// computer is still and what is someone else's in a box that scrolls,
/// where that leaves the box room for a few lines of it, or all of them, of
/// `fits` under its head; or else all of it as one, to scroll as one
/// (ADR 123). Says what scrolls, what is still where there is that, and
/// where the button that copies goes.
fn about_listing(
    (text, words): (&mut Text, &Words),
    theme: &Theme,
    system: &System,
    ((room, copy, scale), fits): ((u32, (u32, u32), Scale), u32),
) -> (Drawn, Option<Drawn>, Area) {
    let credits = omorfos_core::credits(CREDITS);
    let listed = (system, credits.as_slice());
    let set = theme.style(Part::AboutBox, States::NONE);
    let inside = room.saturating_sub(set.inset().across());
    let looks = ((room, inside), copy, scale);
    let (computer, boxed, at) = cards::about_apart((text, words), theme, listed, looks);
    if cards::about_boxes(theme, fits, (computer.0.units().1, boxed.0.units().1)) {
        (boxed, Some(computer), at)
    } else {
        let looks = (room, copy, scale);
        let (list, copy, cuts) = cards::about_list((text, words), theme, listed, looks);
        ((list, cuts), None, copy)
    }
}

/// "About": whether it is to be shown, what the computer was as it was
/// asked for, and it as it is shown.
#[derive(Debug, Default)]
pub(crate) struct AboutCard {
    /// Where the pointer was when it was asked for, while it is to be
    /// shown, on the screen that was there.
    pub(crate) asked: Option<Point<f64, Logical>>,
    /// What the computer was as it was asked for: read once, and not
    /// again each time it is painted.
    pub(crate) system: System,
    /// When it last copied, on the clock of what moves, while its button
    /// still says so.
    pub(crate) copied: Option<Duration>,
    /// When what it lists was last scrolled, by any means, on the clock of
    /// what moves, while the bar that says where in it one is still shows
    /// for that (ADR 123).
    pub(crate) scrolled_at: Option<Duration>,
    /// Whether it shows the keys that matter, in place of "About" (ADR
    /// 120).
    pub(crate) keys: bool,
    /// What of it the keyboard is on, after Tab: nothing as it opens.
    pub(crate) walk: Walk<OnCard>,
    /// Where the computer it says it is is read from: `/`, but where a test
    /// makes one up.
    pub(crate) root: Option<std::path::PathBuf>,
    /// Where the pointer was, down the screen, and how far what it lists was
    /// scrolled, as the thumb of its bar was taken, while it is held.
    pub(crate) dragging: Option<(i32, f64)>,
    pub(crate) shown: Option<About>,
}

/// What "About"'s card shows: "About", with what the computer is; or the
/// keys that matter as the configuration binds them (ADR 120).
#[derive(Clone, Copy)]
enum Shows<'a> {
    About(&'a System),
    Keys(&'a Config),
}

/// How long the tick takes to be drawn on the button of "About" that
/// copies, and how long the button says it has copied before it is as
/// it was.
const TICK_DRAWN: Duration = Duration::from_millis(300);
/// How tall a button is at least to a press, in units of layout, however
/// small it is drawn (DESIGN.md).
const PRESSED_AT_LEAST: f64 = 24.0;
const COPIED_FOR: Duration = Duration::from_millis(1500);
/// How long the bar that says where in what a card lists one is shows once
/// it is scrolled (ADR 123).
const SCROLLBAR_FOR: Duration = Duration::from_secs(1);
/// What is shown of the rows of a card cut short (ADR 123's addendum).
#[derive(Debug, Default)]
struct Rows {
    /// All of the row the pointer, or the keyboard, is on, while it is;
    /// and whether that was put away, at Escape or a press, until the
    /// pointer leaves the row.
    tip: Option<Tip>,
    away: bool,
    /// The ring round the row the keyboard is on, as it looks and where the
    /// row is, while it is.
    ring: Dressed<(Style, Rectangle<i32, Logical>)>,
}

/// "About omorfos", as it is shown.
#[derive(Debug)]
pub(crate) struct About {
    /// What its button that copies says, before and once it has, in the
    /// user's language.
    says: (String, String),
    theme: Theme,
    scheme: Scheme,
    /// The output it is in the middle of.
    within: Rectangle<i32, Logical>,
    scale: Scale,
    /// Where it is.
    pub(crate) area: Rect,
    /// Where on what it lists its button that copies what the computer is
    /// goes, where it has one: on the heading of what it copies, scrolled
    /// with it (ADR 123).
    copy: Option<Area>,
    /// The bindings it lists the keys that matter as, how copying was
    /// typed, and how keys were named, where it lists them (ADR 120).
    keys: Option<(omorfos_config::Keys, Option<&'static str>, KeyNames)>,
    pixels: Painted,
    /// The button that closes it, always shown, in its top corner on the
    /// side a titlebar's buttons stand (ADR 123): where on the screen a
    /// press takes it, where on it the bead is, and the bead as it was
    /// last painted, in the states it was in, with room round it for its
    /// outline, as far as that reaches.
    close: (Rect, Area),
    bead: Dressed<Style>,
    /// The side a titlebar's buttons stand.
    side: ButtonSide,
    /// How keys were named as it was painted: Escape, in the line at its
    /// foot, by the sign printed on it or by its name (ADR 123).
    named: KeyNames,
    shadow: Option<Shadowing>,
    /// The button that copies, drawn apart, as it changes: as it looks,
    /// and how much of its tick there is.
    button: Dressed<(Style, Option<f64>)>,
    /// What it lists that scrolls: all it lists, or what is someone
    /// else's, in a box of its own, where it has the room for that box.
    pub(crate) list: List,
    /// What the computer is, shown still over that box, where it is, and
    /// its rows cut short, where it has one.
    still: Option<(Painted, Rect, Vec<Cut>)>,
    /// Its rows cut short on what scrolls.
    cuts: Vec<Cut>,
    /// What is shown of its rows cut short.
    rows: Rows,
}

impl About {
    fn paint(
        (text, shades, words, icons): (&mut Text, &mut Shades, &Words, &mut WindowIcons),
        (theme, scheme, content, (buttons, named)): (
            &Theme,
            Scheme,
            Shows<'_>,
            (ButtonSide, KeyNames),
        ),
        within: Rectangle<i32, Logical>,
        scale: Scale,
    ) -> Self {
        let (wide, high) = (within.size.w.unsigned_abs(), within.size.h.unsigned_abs());
        let width = ABOUT_WIDTH.min(wide.saturating_sub(NOTICE_MARGIN * 2));
        let mark = about_mark(scheme, scale);
        let style = theme.style(Part::About, States::NONE);
        let room = width.saturating_sub(style.inset().across());
        let says = (words.say("copy", &[]), words.say("copied", &[]));
        let version = shown_version();
        let heading = words.say("keys-heading", &[]);
        // As much of it as there is room for on the screen, within the
        // margins, which is all of it on most screens.
        let tallest = high.saturating_sub(NOTICE_MARGIN * 2);
        let foot = cards::about_foot_tall((text, words), (theme, named), width);
        let fits =
            |head: &cards::Head<'_>| tallest.saturating_sub(cards::about_head(theme, head, foot));
        let mut still = None;
        let cuts;
        let (list, head, copy, keys) = match content {
            Shows::About(system) => {
                let copy = cards::about_copy_size(text, theme, (&says.0, &says.1));
                let head = cards::Head::About {
                    mark: mark.as_slice(),
                    version,
                };
                let looks = (room, copy, scale);
                let ((list, on_list), computer, at) =
                    about_listing((text, words), theme, system, (looks, fits(&head)));
                (still, cuts) = (computer, on_list);
                (list, head, Some(at), None)
            }
            Shows::Keys(config) => {
                let groups = omorfos_config::matter::bound(config);
                let naming = bridge::KeyWords::new(config.general.appearance.key_names, words);
                let listed = (groups.as_slice(), &naming);
                let (list, on_list) =
                    cards::keys_list((text, words, icons), theme, listed, (room, scale));
                cuts = on_list;
                (
                    list,
                    cards::Head::Titled(&heading),
                    None,
                    Some((
                        config.keys.clone(),
                        config.copying(),
                        config.general.appearance.key_names,
                    )),
                )
            }
        };
        // Where what scrolls would have less than a few lines, "About" goes
        // without its mark, so that what it lists is not crowded out
        // (ADR 123).
        let few = (3 * cards::about_row(theme)).min(list.units().1);
        let head = if still.is_none() && fits(&head) < few {
            head.without_mark()
        } else {
            head
        };
        // What is shown still, and the box under it, where it has them.
        let standing = still.as_ref().map_or(0, |(still, _)| still.units().1);
        let extra = still
            .as_ref()
            .map_or(0, |_| standing + cards::about_box_extra(theme));
        let room = fits(&head).saturating_sub(extra);
        let length = list.units().1.min(room);
        let looks = (width, (standing, length), scale);
        let (canvas, still_at, shown) = cards::about((text, words), (theme, named), &head, looks);
        let (across, down) = canvas.units();
        let left = wide.saturating_sub(across) / 2;
        let top = high.saturating_sub(down) / 2;
        let area = Rect::new(
            DomainPoint::new(
                within.loc.x + left.cast_signed(),
                within.loc.y + top.cast_signed(),
            ),
            DomainSize::new(across, down),
        );
        let on = |(x, y, wide, high): Area| {
            Rect::new(
                DomainPoint::new(area.origin.x + x, area.origin.y + y),
                DomainSize::new(wide, high),
            )
        };
        let placed = (area.origin.x, area.origin.y, across, down);
        let bead = theme.style(Part::AboutClose, States::NONE);
        let (pressed, bead) = omorfos_ui::closing::place(&bead, across, buttons);
        Self {
            theme: theme.clone(),
            scheme,
            within,
            scale,
            area,
            copy,
            keys,
            pixels: Painted::new(&canvas),
            close: (on(pressed), bead),
            bead: Dressed::default(),
            side: buttons,
            named,
            shadow: shades.cast(&style, scale, placed, None),
            button: Dressed::default(),
            list: List::new(theme, &list, (on(shown), cards::about_row(theme)), scale),
            still: still.map(|(still, cut)| (Painted::new(&still), on(still_at), cut)),
            cuts,
            rows: Rows::default(),
            says,
        }
    }

    /// Paints its button that copies again if it is to look otherwise:
    /// as `look` says, with as much of its tick as `tick` says once it has
    /// copied.
    fn dress(&mut self, text: &mut Text, look: (Style, &Font), tick: Option<f64>) {
        let (style, font) = look;
        let Some((.., wide, high)) = self.copy else {
            return;
        };
        let says = (self.says.0.as_str(), self.says.1.as_str());
        let out = dressed::reach(&style);
        let looks = ((wide, high), out, self.scale);
        let paint = || cards::about_copy(text, (&style, font), looks, (tick, says));
        self.button.dress((style, tick), out, paint);
    }

    /// What of it Tab walks, in order: the button that closes it, its
    /// button that copies where it has one, and what it lists where that
    /// is longer than the room for it, and so scrolls.
    pub(crate) fn stops(&self) -> Vec<OnCard> {
        let copy = self.copy.map(|_| OnCard::Copy);
        let rows = (0..self.cuts_seen().count()).map(OnCard::Row);
        let list = self.list.scrolls().then_some(OnCard::List);
        let mut stops: Vec<OnCard> = [Some(OnCard::Close), copy].into_iter().flatten().collect();
        stops.extend(rows);
        stops.extend(list);
        stops
    }

    /// Whether `point` is on its button, which copies, or near enough that
    /// a press there is taken as on it: in as much of it as is in sight of
    /// what it lists, as that is scrolled, made at least as tall as a
    /// press needs.
    pub(crate) fn copies_at(&self, point: DomainPoint) -> bool {
        let point = Point::<f64, Logical>::from((f64::from(point.x), f64::from(point.y)));
        // Only while some of it is to be seen: the room round it a press
        // takes does not make one scrolled out of sight pressable.
        let seen = self.copy_seen(0.0, 0).is_some();
        seen && self
            .copy_seen(PRESSED_AT_LEAST, 0)
            .is_some_and(|(seen, _)| seen.contains(point))
    }

    /// Where on the screen its button that copies is, where it has one, as
    /// what it lists is scrolled, `out` further out on every side, as far
    /// as its outline reaches: as much of it as is in sight, made `tall` at
    /// least, about its middle; and how far down what is drawn of it that
    /// is.
    fn copy_seen(&self, tall: f64, out: u32) -> Option<(Rectangle<f64, Logical>, f64)> {
        let place = self.copy?;
        // On what is shown still, where it has that, which does not scroll.
        match &self.still {
            Some((_, at, _)) => list::seen(*at, 0.0, place, (tall, out)),
            None => self.list.seen(place, (tall, out)),
        }
    }

    /// All of the row cut short it shows, a line each; empty where none.
    pub(crate) fn tooltip(&self) -> &[String] {
        self.rows
            .tip
            .as_ref()
            .map_or(&[], |tip| tip.says.as_slice())
    }

    /// Paints the ring round its row cut short the keyboard is on again if
    /// it is to look otherwise, or be elsewhere, as `ring` says: its
    /// outline alone; or takes it away.
    fn dress_row(&mut self, ring: Option<(Style, Rectangle<i32, Logical>)>) {
        let Some((style, row)) = ring else {
            self.rows.ring.undress();
            return;
        };
        let out = dressed::reach(&style);
        let scale = self.scale;
        let paint = || {
            let (wide, high) = (row.size.w.unsigned_abs(), row.size.h.unsigned_abs());
            let room = |length: u32| length.saturating_add(2 * out);
            let mut canvas = omorfos_ui::Canvas::scaled(room(wide), room(high), scale);
            let outline = Style {
                background: omorfos_config::Color::rgba(0, 0, 0, 0),
                border: Style::NONE.border,
                ..style
            };
            canvas.draw_box((out.cast_signed(), out.cast_signed(), wide, high), &outline);
            canvas
        };
        self.rows.ring.dress((style, row), out, paint);
    }

    /// Puts away all of the row cut short it shows, until the pointer
    /// leaves the row.
    pub(crate) fn put_tip_away(&mut self) {
        self.rows.away |= self.rows.tip.take().is_some();
    }

    /// The row cut short `point` is on, where it is on the screen as much as
    /// is in sight, and all it says.
    fn cut_at(&self, point: DomainPoint) -> Option<(Rectangle<i32, Logical>, Vec<String>)> {
        let point = Point::<f64, Logical>::from((f64::from(point.x), f64::from(point.y)));
        let mut seen = self.cuts_seen().flatten();
        seen.find(|(seen, _)| seen.to_f64().contains(point))
    }

    /// Where on the screen each of its rows cut short is, those shown still
    /// first, as much of it as is in sight, if any is; and all it says.
    fn cuts_seen(&self) -> impl Iterator<Item = Option<(Rectangle<i32, Logical>, Vec<String>)>> {
        let still = self.still.iter().flat_map(|(_, at, cuts)| {
            let seen = |cut: &Cut| list::seen(*at, 0.0, cut.place, (0.0, 0));
            cuts.iter().map(move |cut| (seen(cut), cut))
        });
        let on_list = self.cuts.iter();
        let on_list = on_list.map(|cut| (self.list.seen(cut.place, (0.0, 0)), cut));
        still
            .chain(on_list)
            .map(|(seen, cut)| seen.map(|(seen, _)| (seen.to_i32_round(), cut.says.clone())))
    }

    /// Where on the screen its row cut short at `index` is, those shown
    /// still first, as much of it as is in sight; and all it says.
    fn cut_seen(&self, index: usize) -> Option<(Rectangle<i32, Logical>, Vec<String>)> {
        self.cuts_seen().nth(index).flatten()
    }

    /// Brings its row cut short at `index` whole into sight, where it is on
    /// what scrolls.
    pub(crate) fn reveal(&mut self, index: usize) {
        let still = self.still.as_ref().map_or(0, |(.., cuts)| cuts.len());
        let on_list = index
            .checked_sub(still)
            .and_then(|index| self.cuts.get(index));
        // What is shown still is in sight as it is.
        if let Some(place) = on_list.map(|cut| cut.place) {
            self.list.reveal(place);
        }
    }

    /// Whether `point` is on its button that closes it: in the box a
    /// press takes, round the bead.
    pub(crate) fn closes_at(&self, point: DomainPoint) -> bool {
        self.close.0.contains(point)
    }

    /// Paints its button that closes it again if it is to look otherwise,
    /// as `style` says, with room round it for its outline.
    fn dress_close(&mut self, style: Style) {
        let (.., wide, high) = self.close.1;
        let (reach, scale) = (dressed::reach(&style), self.scale);
        let paint = || {
            let room = |length: u32| length.saturating_add(2 * reach);
            let mut canvas = omorfos_ui::Canvas::scaled(room(wide), room(high), scale);
            let bead = (reach.cast_signed(), reach.cast_signed(), wide, high);
            omorfos_ui::closing::paint(&mut canvas, &style, bead);
            canvas
        };
        self.bead.dress(style, reach, paint);
    }

    /// It, then the shadow under it, as see-through as `opacity` says;
    /// and its glass, if the theme makes it glass.
    pub(crate) fn elements<R>(
        &self,
        renderer: &mut R,
        view: View,
        opacity: f32,
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        // All of the row cut short the pointer is on, over it all, with its
        // glass and its shadow.
        let tip = self.rows.tip.as_ref();
        let glass = tip.and_then(|tip| tip.element(renderer, view, "about's tooltip", elements));
        if let Some(shadow) = tip.and_then(Tip::shadow) {
            shadow.elements(renderer, opacity, view, elements);
        }
        panes.extend(glass.map(|pane| pane.under(elements.len())));
        // The ring round the row cut short the keyboard is on.
        let row = self.rows.ring.look().map(|(_, row)| row.loc);
        let ring = self
            .rows
            .ring
            .worn()
            .zip(row)
            .and_then(|((out, ring), at)| {
                let out = out.cast_signed();
                let corner = Point::<i32, Logical>::from((at.x - out, at.y - out)).to_f64();
                ring.element(renderer, corner, view, opacity)
            });
        elements.extend(ring);
        // The button that closes it, over it, its outline round it.
        let (x, y, ..) = self.close.1;
        let bead = self.bead.worn().and_then(|(reach, bead)| {
            let out = reach.cast_signed();
            let corner = (self.area.origin.x + x - out, self.area.origin.y + y - out);
            let corner = Point::<i32, Logical>::from(corner).to_f64();
            bead.element(renderer, corner, view, opacity)
        });
        elements.extend(bead);
        self.list.elements(renderer, view, opacity, elements);
        let still = self.still.as_ref().and_then(|(still, at, _)| {
            let corner = Point::<i32, Logical>::from((at.origin.x, at.origin.y));
            still.element(renderer, corner.to_f64(), view, opacity)
        });
        elements.extend(still);
        // The button that copies, as much of it and its outline as is in
        // sight, scrolled with what it lists.
        let button = self.button.worn().and_then(|(out, button)| {
            let (seen, from) = self.copy_seen(0.0, out)?;
            let tall = seen.to_i32_round::<i32>().size.h.unsigned_abs();
            button.rows(renderer, seen.loc, (from, tall), view, opacity)
        });
        elements.extend(button);
        // The ring round what it lists, while the keyboard is on it.
        let ring = self.list.ring(renderer, view, opacity);
        elements.extend(ring);
        let at = Point::<i32, Logical>::from((self.area.origin.x, self.area.origin.y));
        elements.extend(self.pixels.element(renderer, at.to_f64(), view, opacity));
        let glass = elements.len();
        if let Some(shadow) = &self.shadow {
            shadow.elements(renderer, opacity, view, elements);
        }
        let style = self.theme.style(Part::About, States::NONE);
        let at = (glass::key(&"about"), glass, elements.len());
        panes.extend(Pane::of(&style, (logical(self.area), view), at, opacity));
    }
}

impl Compositor {
    /// Brings "About" up to date: shown in the middle of the screen it was
    /// asked for on, or of the first if that has gone, while it is to be,
    /// and painted again only if how it would look has changed.
    pub(crate) fn repaint_about(&mut self, config: &Config) {
        let (theme, scheme) = (&config.theme, config.scheme);
        let asked = self.cards.about.asked;
        let screen = asked.and_then(|at| self.head_at(at).or(self.primary_head()));
        let within = screen.map_or_default(Head::area);
        let scale = screen.map_or(Scale::ONE, |screen| screen.scale);
        let wanted = screen.is_some();
        // Put away, nothing of it is held any longer.
        if !wanted {
            self.cards.about.dragging = None;
        }
        // One that is no longer wanted fades out as it was; one painted
        // again is scrolled as far as it was.
        let had = self.cards.about.shown.take();
        let scrolled = had.as_ref().map_or(0.0, |about| about.list.scrolled());
        let pointer = self.pointer_position();
        let copying = had.as_ref().is_some_and(|about| about.copies_at(pointer));
        let (had, closed) = if wanted { (had, None) } else { (None, had) };
        if let Some(about) = closed {
            self.about_goes(about);
        }
        // As the keyboard has it: with Ctrl in the ordinary way, where Super
        // with C is the program's as it is (ADR 78).
        let copy_keys = config.copying();
        let keys = self.cards.about.keys;
        // The keys that matter are worked out from the bindings as they
        // are now, and painted again as soon as they change (ADR 120).
        let shows = |about: &About| match &about.keys {
            Some((bound, was, named)) => {
                keys && *bound == config.keys
                    && *was == copy_keys
                    && *named == config.general.appearance.key_names
            }
            None => !keys,
        };
        let current = had.filter(|about| {
            about.theme == *theme
                && about.scheme == scheme
                && about.within == within
                && about.scale == scale
                && about.side == config.general.appearance.buttons
                && about.named == config.general.appearance.key_names
                && shows(about)
        });
        self.cards.about.shown = match (current, wanted) {
            (Some(about), _) => Some(about),
            (None, true) => {
                let tools = (
                    &mut self.text,
                    &mut self.animation.shades,
                    &self.words,
                    &mut self.switch.icons,
                );
                let side = config.general.appearance.buttons;
                let shows = if keys {
                    Shows::Keys(config)
                } else {
                    Shows::About(&self.cards.about.system)
                };
                let named = config.general.appearance.key_names;
                let what = (theme, scheme, shows, (side, named));
                let mut about = About::paint(tools, what, within, scale);
                about.list.restore(scrolled);
                Some(about)
            }
            (None, false) => None,
        };
        // Its button that copies: under the pointer, or, for a while once
        // it has copied, saying so, with a tick drawn on it.
        let clock = self.animation.clock;
        let since = self.cards.about.copied.map(|at| clock.saturating_sub(at));
        let since = since.filter(|since| *since < COPIED_FOR);
        self.cards.about.copied = self.cards.about.copied.filter(|_| since.is_some());
        let tick = since.map(|since| (since.as_secs_f64() / TICK_DRAWN.as_secs_f64()).min(1.0));
        // The bar that says where in what it lists one is, for a moment
        // once it is scrolled by any means, and while the pointer is over
        // it (ADR 123).
        let about = self.cards.about.shown.as_mut();
        if about.is_some_and(|about| about.list.moved()) {
            self.cards.about.scrolled_at = Some(clock);
        }
        let lately = self.cards.about.scrolled_at;
        let lately = lately.filter(|at| clock.saturating_sub(*at) < SCROLLBAR_FOR);
        self.cards.about.scrolled_at = lately;
        self.dress_about(theme, (pointer, copying), (tick, lately.is_some()));
        let about = self.cards.about.shown.as_ref();
        let share = about.map(|_| self.animation.motion.presence(theme, Part::About, 0));
        self.animation.about_seen = share.unwrap_or(Seen::WHOLE);
    }

    /// Paints again what is drawn over "About" apart, as it is to look:
    /// its button that copies, under the pointer where `copying`, with as
    /// much of its tick as `tick` says; its button that closes; the ring
    /// round what it lists; and the bar of that, shown where `lately`
    /// scrolled, or the pointer, at `pointer`, is over what it lists.
    fn dress_about(
        &mut self,
        theme: &Theme,
        (pointer, copying): (DomainPoint, bool),
        (tick, lately): (Option<f64>, bool),
    ) {
        let keyed = self.cards.about.walk.on();
        // A button is drawn pressed while a press on it is held and the
        // pointer is on it (ADR 113).
        let down = self.cards.pressing.down();
        let states = States::NONE
            .when(State::Hovered, copying)
            .when(State::Pressed, copying && down == Some(Card::AboutCopy))
            .when(State::Active, tick.is_some())
            .when(State::Focused, keyed == Some(OnCard::Copy));
        if let Some(about) = self.cards.about.shown.as_mut() {
            let style = self
                .animation
                .motion
                .style(theme, Part::AboutButton, 0, states);
            let font = theme.font(Part::AboutButton, states);
            about.dress(&mut self.text, (style, font), tick);
            // Its button that closes, always shown; under the pointer as
            // the theme says.
            let closing = about.closes_at(pointer);
            let states = States::NONE
                .when(State::Hovered, closing)
                .when(State::Pressed, closing && down == Some(Card::AboutClose))
                .when(State::Focused, keyed == Some(OnCard::Close));
            let style = self
                .animation
                .motion
                .style(theme, Part::AboutClose, 0, states);
            about.dress_close(style);
            // What it lists, ringed while the keyboard is on it, and its
            // shades and its bar in its states.
            let listed = States::NONE.when(State::Focused, keyed == Some(OnCard::List));
            about.list.dress_ring(theme.style(Part::AboutList, listed));
            about
                .list
                .dress_shades(theme.style(Part::AboutShade, listed));
            // The row cut short the keyboard is on, ringed.
            let row = match keyed {
                Some(OnCard::Row(index)) => about.cut_seen(index),
                _ => None,
            };
            let ringed = theme.style(Part::AboutItem, States::NONE.with(State::Focused));
            about.dress_row(row.map(|(row, _)| (ringed, row)));
            // Its bar: shown for a moment once it is scrolled, while the
            // pointer is over what it lists or its bar, and while its thumb
            // is held, pointed at and held as the theme says.
            let on_bar = about.list.bar_at(pointer);
            let held = self.cards.about.dragging.is_some();
            let barred = lately || about.list.at(pointer) || on_bar.is_some() || held;
            let states = listed
                .when(State::Hovered, on_bar == Some(OnBar::Thumb))
                .when(State::Pressed, held);
            let bar = barred.then(|| theme.style(Part::AboutScrollbar, states));
            about.list.dress_bar(bar);
        }
    }

    /// Brings what is shown of a row of "About" cut short up to date with
    /// where the pointer is: all of it while the pointer is on the row, or
    /// on that or between them, under the row, inside the screen; unless it
    /// was put away, until the pointer leaves the row (ADR 123's addendum).
    pub(crate) fn note_about_row(&mut self) {
        let pointer = self.pointer_location;
        let position = self.pointer_position();
        let theme = &self.store.current().theme;
        let keyed = self.cards.about.walk.on();
        let Some(about) = self.cards.about.shown.as_mut() else {
            return;
        };
        // The row the keyboard is on shows all of itself, whatever the
        // pointer is on.
        if let Some(OnCard::Row(index)) = keyed {
            let found = about.cut_seen(index);
            let tip = about.rows.tip.as_ref();
            let same = |(row, says): &(Rectangle<i32, Logical>, Vec<String>)| {
                tip.is_some_and(|tip| tip.says == *says && tip.keeps(row.loc.to_f64()))
            };
            if found.as_ref().is_some_and(same) {
                return;
            }
            let (within, scale) = (about.within, about.scale);
            about.rows.tip = found.map(|(row, says)| {
                let place = |size| crate::tips::beside(row, within, size);
                let tools = (&mut self.text, &mut self.animation.shades);
                Tip::new(tools, (theme, scale), says, (row, place))
            });
            return;
        }
        if about
            .rows
            .tip
            .as_ref()
            .is_some_and(|tip| tip.keeps(pointer))
        {
            return;
        }
        let found = about.cut_at(position);
        about.rows.away &= found.is_some();
        let (within, scale) = (about.within, about.scale);
        about.rows.tip = found.filter(|_| !about.rows.away).map(|(row, says)| {
            let place = |size| crate::tips::beside(row, within, size);
            let tools = (&mut self.text, &mut self.animation.shades);
            Tip::new(tools, (theme, scale), says, (row, place))
        });
    }

    /// When "About" is to be drawn again of itself: a frame on, while the
    /// tick on its button that copies is being drawn, then when the button
    /// is to be as it was; and when the bar shown once it was scrolled is
    /// to go, whichever is sooner.
    pub(crate) fn about_due(&self) -> Option<Instant> {
        let clock = self.animation.clock;
        let copied = self.cards.about.copied.map(|at| {
            if clock.saturating_sub(at) < TICK_DRAWN {
                clock + Motion::FRAME
            } else {
                at + COPIED_FOR
            }
        });
        // And when the bar shown once it was scrolled goes.
        let scrolled = self.cards.about.scrolled_at.map(|at| at + SCROLLBAR_FOR);
        let next = copied.into_iter().chain(scrolled).min()?;
        self.animation.epoch.map(|epoch| epoch + next)
    }

    /// Puts what the computer is, as "About" shows it, on the clipboard as
    /// text, for any program to paste.
    pub(crate) fn copy_about(&mut self) {
        // The keys that matter have nothing to copy.
        if self.cards.about.keys {
            return;
        }
        let text = self.cards.about.system.text(shown_version());
        self.copy(text.into());
        // Its button says so for a while.
        self.cards.about.copied = Some(self.animation.clock);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn about_says_the_version_of_a_release_and_the_build_of_anything_else() {
        assert_eq!(named_build(None, "0.1.0"), "0.1.0");
        assert_eq!(named_build(Some(""), "0.2.0-rc1"), "0.2.0-rc1", "a release");
        assert_eq!(
            named_build(Some("nightly-07dde664"), "0.1.0"),
            "nightly-07dde664"
        );
    }
}
