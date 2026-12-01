//! The cards the compositor shows in the middle of the screen, "About" and
//! the card of the keys that matter: what each is as it is shown, how it is
//! brought up to date and drawn, and what the keyboard and the pointer do
//! to it (ADR 123, ADR 126).

pub(crate) mod paint;

pub(crate) mod input;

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
use crate::card::paint as cards;
use crate::compositor::{Compositor, Element, NOTICE_MARGIN, Painted, View, logical};
use crate::glass::{self, Pane};
use crate::icons::WindowIcons;
use crate::outputs::Head;
use crate::paint::{Motion, Text};
use crate::shadows::{Shades, Shadowing};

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
    /// What it lists, which the keys of scrolling scroll.
    List,
}

/// The shades at the top and the foot of a card's list `width` across, at
/// `scale`, as the theme's `dialog.about > list > shade` has them: its
/// colour at the edge, fading to nothing over its height; and that height.
fn list_shades(theme: &Theme, (width, scale): (u32, Scale)) -> (Painted, Painted, u32) {
    let style = theme.style(Part::AboutShade, States::NONE);
    let depth = style.height;
    let color = style.color;
    let mut top = omorfos_ui::Canvas::scaled(width, depth.max(1), scale);
    let mut foot = omorfos_ui::Canvas::scaled(width, depth.max(1), scale);
    for row in 0..depth {
        // Its own share of the colour, less with each row from the edge.
        let left = u32::from(color.alpha) * (depth - row) / depth;
        let alpha = u8::try_from(left).unwrap_or(u8::MAX);
        let ink = omorfos_config::Color::rgba(color.red, color.green, color.blue, alpha);
        top.fill((0, row.cast_signed(), width, 1), ink);
        foot.fill((0, (depth - 1 - row).cast_signed(), width, 1), ink);
    }
    (Painted::new(&top), Painted::new(&foot), depth)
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
) -> (omorfos_ui::Canvas, Option<omorfos_ui::Canvas>, Area) {
    let credits = omorfos_core::credits(CREDITS);
    let listed = (system, credits.as_slice());
    let set = theme.style(Part::AboutBox, States::NONE);
    let inside = room.saturating_sub(set.inset().across());
    let looks = ((room, inside), copy, scale);
    let (computer, boxed, at) = cards::about_apart((text, words), theme, listed, looks);
    if cards::about_boxes(theme, fits, (computer.units().1, boxed.units().1)) {
        (boxed, Some(computer), at)
    } else {
        let looks = (room, copy, scale);
        let (list, copy) = cards::about_list((text, words), theme, listed, looks);
        (list, None, copy)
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
    pub(crate) keyed: Option<OnCard>,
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
/// How far out from the right of what a card lists the bar that says where
/// in it one is stands, in the padding round it, so that it covers none of
/// what is listed: less than the padding of the box "About" lists what is
/// someone else's in, and of the card, less the bar's width.
const SCROLLBAR_OUT: u32 = 4;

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
    bead: Option<(Style, u32, Painted)>,
    /// The side a titlebar's buttons stand.
    side: ButtonSide,
    /// How keys were named as it was painted: Escape, in the line at its
    /// foot, by the sign printed on it or by its name (ADR 123).
    named: KeyNames,
    shadow: Option<Shadowing>,
    /// The button that copies, drawn apart, as it changes: how it looked,
    /// how much of its tick there was, and how far round it its outline
    /// reached, when it was last painted.
    button: Option<(Style, Option<f64>, u32, Painted)>,
    /// The ring round what it lists, while the keyboard is on that.
    ring: Option<(Style, Painted)>,
    /// The shades at the top and the foot of what it lists, painted once,
    /// shown as far as it is scrolled from each, and how deep they are
    /// (ADR 123).
    shades: (Painted, Painted, u32),
    /// What it lists that scrolls, all of it, and where on the screen it is
    /// shown: all it lists, or what is someone else's, in a box of its own,
    /// where it has the room for that box (ADR 123).
    list: Painted,
    shown: Rect,
    /// What the computer is, shown still over that box, and where, where it
    /// has one.
    still: Option<(Painted, Rect)>,
    /// How far down what it lists has been scrolled, in units of layout,
    /// and how far it was as that was last looked at.
    scrolled: f64,
    noted: f64,
    /// The bar that says where in what it lists one is, while it is shown:
    /// how it looks, and it painted, as wide as it is and as tall as what
    /// is shown of the list makes it (ADR 123).
    bar: Option<(Style, Painted, (u32, u32))>,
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
        let version = env!("CARGO_PKG_VERSION");
        let heading = words.say("keys-heading", &[]);
        // As much of it as there is room for on the screen, within the
        // margins, which is all of it on most screens.
        let tallest = high.saturating_sub(NOTICE_MARGIN * 2);
        let fits = |head: &cards::Head<'_>| tallest.saturating_sub(cards::about_head(theme, head));
        let mut still = None;
        let (list, head, copy, keys) = match content {
            Shows::About(system) => {
                let copy = cards::about_copy_size(text, theme, (&says.0, &says.1));
                let head = cards::Head::About {
                    mark: mark.as_slice(),
                    version,
                };
                let looks = (room, copy, scale);
                let (list, computer, at) =
                    about_listing((text, words), theme, system, (looks, fits(&head)));
                still = computer;
                (list, head, Some(at), None)
            }
            Shows::Keys(config) => {
                let groups = omorfos_config::matter::bound(config);
                let naming = bridge::KeyWords::new(config.general.appearance.key_names, words);
                let listed = (groups.as_slice(), &naming);
                let list = cards::keys_list((text, words, icons), theme, listed, (room, scale));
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
        let standing = still.as_ref().map_or(0, |still| still.units().1);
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
            bead: None,
            side: buttons,
            named,
            shadow: shades.cast(&style, scale, placed, None),
            button: None,
            ring: None,
            shades: list_shades(theme, (shown.2, scale)),
            list: Painted::new(&list),
            shown: on(shown),
            still: still.map(|still| (Painted::new(&still), on(still_at))),
            scrolled: 0.0,
            noted: 0.0,
            bar: None,
            says,
        }
    }

    /// Paints its button that copies again if it is to look otherwise:
    /// as `look` says, with as much of its tick as `tick` says once it has
    /// copied.
    fn dress(&mut self, text: &mut Text, look: (Style, &Font), tick: Option<f64>) {
        let (style, font) = look;
        let same = self
            .button
            .as_ref()
            .is_some_and(|(was, ticked, ..)| *was == style && *ticked == tick);
        if same {
            return;
        }
        let Some((.., wide, high)) = self.copy else {
            return;
        };
        let size = (wide, high);
        let says = (self.says.0.as_str(), self.says.1.as_str());
        let out = style.outline_offset.saturating_add(style.outline.width);
        let looks = (size, out, self.scale);
        let canvas = cards::about_copy(text, (&style, font), looks, (tick, says));
        self.button = Some((style, tick, out, Painted::new(&canvas)));
    }

    /// Paints the ring round what it lists again if it is to look
    /// otherwise, as `style` says: only while it has an outline, as while
    /// the keyboard is on what it lists.
    fn dress_list(&mut self, style: Style) {
        if self.ring.as_ref().map(|(was, _)| was) == Some(&style) {
            return;
        }
        let out = style.outline_offset.saturating_add(style.outline.width);
        let (wide, high) = (self.shown.size.width, self.shown.size.height);
        let ring = (out > 0).then(|| {
            let mut canvas = omorfos_ui::Canvas::scaled(wide + 2 * out, high + 2 * out, self.scale);
            let inside = (out.cast_signed(), out.cast_signed(), wide, high);
            canvas.draw_box(inside, &style);
            (style, Painted::new(&canvas))
        });
        self.ring = ring;
    }

    /// Whether what it lists has been scrolled since this was last asked.
    fn moved(&mut self) -> bool {
        let moved = self.noted.to_bits() != self.scrolled.to_bits();
        self.noted = self.scrolled;
        moved
    }

    /// Whether `point` is over what it lists that scrolls.
    pub(crate) fn lists_at(&self, point: DomainPoint) -> bool {
        self.shown.contains(point)
    }

    /// Paints the bar that says where in what it lists one is again if it
    /// is to look otherwise, as `style` says, while it is to be shown and
    /// what it lists scrolls; or takes it away.
    fn dress_bar(&mut self, style: Option<Style>) {
        let (list, window) = (self.list.height(), self.shown.size.height);
        let tall = omorfos_ui::scrolling::scrollbar(0.0, list, window).map(|(_, tall)| tall);
        let Some((style, tall)) = style.zip(tall) else {
            self.bar = None;
            return;
        };
        if self.bar.as_ref().is_some_and(|(was, ..)| *was == style) {
            return;
        }
        let wide = style.min_width.max(1);
        let mut canvas = omorfos_ui::Canvas::scaled(wide, tall, self.scale);
        canvas.draw_box((0, 0, wide, tall), &style);
        self.bar = Some((style, Painted::new(&canvas), (wide, tall)));
    }

    /// What of it Tab walks, in order: the button that closes it, its
    /// button that copies where it has one, and what it lists where that
    /// is longer than the room for it, and so scrolls.
    pub(crate) fn stops(&self) -> Vec<OnCard> {
        let copy = self.copy.map(|_| OnCard::Copy);
        let scrolls = self.list.height() > self.shown.size.height;
        let list = scrolls.then_some(OnCard::List);
        [Some(OnCard::Close), copy, list]
            .into_iter()
            .flatten()
            .collect()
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
        let (x, y, wide, high) = self.copy?;
        // On what is shown still, where it has that, which does not scroll.
        let (shown, scrolled) = match &self.still {
            Some((_, at)) => (logical(*at).to_f64(), 0.0),
            None => (logical(self.shown).to_f64(), self.scrolled),
        };
        let out = f64::from(out);
        let high = f64::from(high) + 2.0 * out;
        let grown = (tall - high).max(0.0);
        let top = shown.loc.y + f64::from(y) - out - scrolled - grown / 2.0;
        let corner = Point::from((shown.loc.x + f64::from(x) - out, top));
        let size = (f64::from(wide) + 2.0 * out, high + grown);
        let button = Rectangle::new(corner, size.into());
        let seen = button.intersection(shown)?;
        Some((seen, seen.loc.y - top - grown / 2.0))
    }

    /// Whether `point` is on its button that closes it: in the box a
    /// press takes, round the bead.
    pub(crate) fn closes_at(&self, point: DomainPoint) -> bool {
        self.close.0.contains(point)
    }

    /// Paints its button that closes it again if it is to look otherwise,
    /// as `style` says, with room round it for its outline.
    fn dress_close(&mut self, style: Style) {
        if self.bead.as_ref().is_some_and(|(was, ..)| *was == style) {
            return;
        }
        let (.., wide, high) = self.close.1;
        let reach = style.outline_offset.saturating_add(style.outline.width);
        let room = |length: u32| length.saturating_add(2 * reach);
        let mut canvas = omorfos_ui::Canvas::scaled(room(wide), room(high), self.scale);
        let bead = (reach.cast_signed(), reach.cast_signed(), wide, high);
        omorfos_ui::closing::paint(&mut canvas, &style, bead);
        self.bead = Some((style, reach, Painted::new(&canvas)));
    }

    /// Scrolls what it lists `by` units of layout further down, or up if
    /// less than nothing: no further than its end, nor back past its top.
    pub(crate) fn scroll(&mut self, by: f64) {
        let hidden = self.list.height().saturating_sub(self.shown.size.height);
        self.scrolled = (self.scrolled + by).clamp(0.0, f64::from(hidden));
    }

    /// How far a line of what it lists is, as an arrow scrolls it.
    pub(crate) fn line(&self) -> f64 {
        f64::from(cards::about_row(&self.theme))
    }

    /// How far a page of what it lists is: all that is shown of it, less a
    /// line, so that the last line of one page is the first of the next.
    pub(crate) fn page(&self) -> f64 {
        let line = cards::about_row(&self.theme);
        let lines = self.shown.size.height.saturating_sub(line);
        f64::from(lines.max(line))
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
        // The button that closes it, over it, its outline round it.
        let (x, y, ..) = self.close.1;
        let bead = self.bead.as_ref().and_then(|(_, reach, bead)| {
            let out = reach.cast_signed();
            let corner = (self.area.origin.x + x - out, self.area.origin.y + y - out);
            let corner = Point::<i32, Logical>::from(corner).to_f64();
            bead.element(renderer, corner, view, opacity)
        });
        elements.extend(bead);
        let shown = self.shown;
        let at = Point::<i32, Logical>::from((shown.origin.x, shown.origin.y));
        // At the right of what it lists, clear of it in the padding round
        // it, the bar that says where in it one is, while it is shown.
        let bar = self.bar.as_ref().and_then(|(_, bar, (_, tall))| {
            let window = shown.size.height;
            let hidden = self.list.height().saturating_sub(window);
            let room = window.saturating_sub(*tall);
            let down = omorfos_ui::scrolling::scrollbar_down(self.scrolled, hidden, room);
            let left = shown.origin.x + (shown.size.width + SCROLLBAR_OUT).cast_signed();
            let corner = Point::<i32, Logical>::from((left, shown.origin.y + down.cast_signed()));
            bar.element(renderer, corner.to_f64(), view, opacity)
        });
        elements.extend(bar);
        // Over what it lists, the shade at an edge past which there is more,
        // as far as it is scrolled from that edge.
        let (top, foot, depth) = &self.shades;
        let hidden = self.list.height().saturating_sub(shown.size.height);
        let shared =
            omorfos_ui::scrolling::shade_share(self.scrolled, f64::from(hidden), f64::from(*depth));
        let under = shown.origin.y + shown.size.height.saturating_sub(*depth).cast_signed();
        let edges = [(top, shared.0, shown.origin.y), (foot, shared.1, under)];
        for (shade, share, y) in edges.into_iter().filter(|(_, share, _)| *share > 0.0) {
            let corner = Point::<i32, Logical>::from((shown.origin.x, y)).to_f64();
            elements.extend(shade.element(renderer, corner, view, opacity * share));
        }
        let rows = (self.scrolled, shown.size.height);
        elements.extend(self.list.rows(renderer, at.to_f64(), rows, view, opacity));
        let still = self.still.as_ref().and_then(|(still, at)| {
            let corner = Point::<i32, Logical>::from((at.origin.x, at.origin.y));
            still.element(renderer, corner.to_f64(), view, opacity)
        });
        elements.extend(still);
        // The button that copies, as much of it and its outline as is in
        // sight, scrolled with what it lists.
        let button = self.button.as_ref().and_then(|(.., out, button)| {
            let (seen, from) = self.copy_seen(0.0, *out)?;
            let tall = seen.to_i32_round::<i32>().size.h.unsigned_abs();
            button.rows(renderer, seen.loc, (from, tall), view, opacity)
        });
        elements.extend(button);
        // The ring round what it lists, while the keyboard is on it.
        let ring = self.ring.as_ref().and_then(|(style, ring)| {
            let out = style.outline_offset.saturating_add(style.outline.width);
            let out = out.cast_signed();
            let corner = (shown.origin.x - out, shown.origin.y - out);
            let corner = Point::<i32, Logical>::from(corner).to_f64();
            ring.element(renderer, corner, view, opacity)
        });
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
        // One that is no longer wanted fades out as it was; one painted
        // again is scrolled as far as it was.
        let had = self.cards.about.shown.take();
        let scrolled = had.as_ref().map_or(0.0, |about| about.scrolled);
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
                about.scroll(scrolled);
                about.noted = about.scrolled;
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
        let moved = self.cards.about.shown.as_mut().is_some_and(About::moved);
        if moved {
            self.cards.about.scrolled_at = Some(clock);
        }
        let lately = self.cards.about.scrolled_at;
        let lately = lately.filter(|at| clock.saturating_sub(*at) < SCROLLBAR_FOR);
        self.cards.about.scrolled_at = lately;
        let keyed = self.cards.about.keyed;
        let states = States::NONE
            .when(State::Hovered, copying)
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
            let states = States::NONE
                .when(State::Hovered, about.closes_at(pointer))
                .when(State::Focused, keyed == Some(OnCard::Close));
            let style = self
                .animation
                .motion
                .style(theme, Part::AboutClose, 0, states);
            about.dress_close(style);
            // What it lists, ringed while the keyboard is on it.
            let states = States::NONE.when(State::Focused, keyed == Some(OnCard::List));
            about.dress_list(theme.style(Part::AboutList, states));
            let barred = lately.is_some() || about.lists_at(pointer);
            let bar = barred.then(|| theme.style(Part::AboutScrollbar, States::NONE));
            about.dress_bar(bar);
        }
        let about = self.cards.about.shown.as_ref();
        let share = about.map(|_| self.animation.motion.presence(theme, Part::About, 0));
        self.animation.about_seen = share.unwrap_or(Seen::WHOLE);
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
        let text = self.cards.about.system.text(env!("CARGO_PKG_VERSION"));
        self.copy(text.into());
        // Its button says so for a while.
        self.cards.about.copied = Some(self.animation.clock);
    }
}
