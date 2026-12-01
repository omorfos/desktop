//! What a card lists that scrolls: painted once, shown through a window,
//! with the shade at each edge past which there is more, the thin bar that
//! says where in it one is, and the ring round it while the keyboard is on
//! it (ADR 123). Each card's list is one, so that it scrolls, shades and is
//! pointed at alike on all of them.

use omorfos_config::{Part, States, Style, Theme};
use omorfos_core::geometry::{Point as DomainPoint, Rect};
use omorfos_ui::scrolling::OnBar;
use omorfos_ui::{Area, Canvas};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::utils::{Logical, Point, Rectangle};

use crate::Scale;
use crate::compositor::{Element, Painted, View, logical};

/// How far out from the right of what a card lists the bar that says where
/// in it one is stands, in the padding round it, so that it neither covers
/// nor touches what is listed: less than the padding at the right of the
/// box "About" lists what is someone else's in, and of the card, less the
/// bar's width.
const SCROLLBAR_OUT: u32 = 8;

/// How wide the bar takes a press, about its middle, however thin it is
/// drawn: as wide as anything pressed is at least (DESIGN.md).
const SCROLLBAR_PRESSED: f64 = 24.0;

/// What a card lists that scrolls, and how it is shown.
#[derive(Debug)]
pub(crate) struct List {
    /// All of it, painted once.
    painted: Painted,
    /// Where on the screen its window is.
    shown: Rect,
    scale: Scale,
    /// How far a line of it is, as an arrow scrolls it, in units of layout.
    line: u32,
    /// How far down it has been scrolled, in units of layout, and how far
    /// it was as that was last looked at.
    scrolled: f64,
    noted: f64,
    /// The shades at the top and the foot of its window, shown as far as it
    /// is scrolled from each: how they look, them painted, and how deep
    /// they are.
    shades: (Style, Painted, Painted, u32),
    /// The bar that says where in it one is, while it is shown: how it
    /// looks, and it painted, as wide as it is and as tall as what is shown
    /// of it makes it.
    bar: Option<(Style, Painted, (u32, u32))>,
    /// The ring round its window, while the keyboard is on it.
    ring: Option<(Style, Painted)>,
}

impl List {
    /// `canvas`, shown through the window `shown` on the screen, at
    /// `scale`, a line of it `line` tall, shaded as `theme` says while the
    /// keyboard is not on it.
    pub(crate) fn new(
        theme: &Theme,
        canvas: &Canvas,
        (shown, line): (Rect, u32),
        scale: Scale,
    ) -> Self {
        Self {
            painted: Painted::new(canvas),
            shades: shades(
                theme.style(Part::AboutShade, States::NONE),
                (shown.size.width, scale),
            ),
            shown,
            scale,
            line,
            scrolled: 0.0,
            noted: 0.0,
            bar: None,
            ring: None,
        }
    }

    /// How far down it has been scrolled, in units of layout.
    pub(crate) const fn scrolled(&self) -> f64 {
        self.scrolled
    }

    /// Whether it is longer than its window, and so scrolls.
    pub(crate) fn scrolls(&self) -> bool {
        self.painted.height() > self.shown.size.height
    }

    /// How much longer it is than its window.
    fn hidden(&self) -> u32 {
        self.painted.height().saturating_sub(self.shown.size.height)
    }

    /// Scrolls it `by` units of layout further down, or up if less than
    /// nothing: no further than its end, nor back past its top.
    pub(crate) fn scroll(&mut self, by: f64) {
        self.scrolled = (self.scrolled + by).clamp(0.0, f64::from(self.hidden()));
    }

    /// Scrolls it as far as it was, `scrolled`, as it is painted again,
    /// which is not taken for its having been scrolled.
    pub(crate) fn restore(&mut self, scrolled: f64) {
        self.scroll(scrolled);
        self.noted = self.scrolled;
    }

    /// Scrolls it no further than it must for `place` on it to be whole in
    /// its window.
    pub(crate) fn reveal(&mut self, (_, y, _, high): Area) {
        let (top, window) = (f64::from(y), f64::from(self.shown.size.height));
        let foot = top + f64::from(high);
        let by = if top < self.scrolled {
            top - self.scrolled
        } else {
            (foot - window - self.scrolled).max(0.0)
        };
        self.scroll(by);
    }

    /// How far a line of it is, as an arrow scrolls it.
    pub(crate) fn line(&self) -> f64 {
        f64::from(self.line)
    }

    /// How far a page of it is: all that is shown of it, less a line, so
    /// that the last line of one page is the first of the next.
    pub(crate) fn page(&self) -> f64 {
        let lines = self.shown.size.height.saturating_sub(self.line);
        f64::from(lines.max(self.line))
    }

    /// Whether it has been scrolled since this was last asked.
    pub(crate) fn moved(&mut self) -> bool {
        let moved = self.noted.to_bits() != self.scrolled.to_bits();
        self.noted = self.scrolled;
        moved
    }

    /// What part of its bar `point` is on, or near enough that a press there
    /// is taken as on it: across as wide as a press needs, about where the
    /// bar is drawn, and down its window; none where it does not scroll.
    pub(crate) fn bar_at(&self, point: DomainPoint) -> Option<OnBar> {
        let wide = self.bar.as_ref().map_or(1, |(_, _, (wide, _))| *wide);
        let middle = f64::from(self.shown.origin.x)
            + f64::from(self.shown.size.width + SCROLLBAR_OUT)
            + f64::from(wide) / 2.0;
        let across = (f64::from(point.x) + 0.5 - middle).abs() < SCROLLBAR_PRESSED / 2.0;
        let down = f64::from(point.y - self.shown.origin.y);
        let looks = (self.painted.height(), self.shown.size.height);
        across
            .then(|| omorfos_ui::scrolling::on_bar(down, self.scrolled, looks))
            .flatten()
    }

    /// Scrolls it as its thumb, taken where it was scrolled `from` units
    /// down, has been dragged `by` units.
    pub(crate) fn drag(&mut self, from: f64, by: f64) {
        let looks = (self.painted.height(), self.shown.size.height);
        self.scrolled = omorfos_ui::scrolling::dragged(from, by, looks);
    }

    /// Whether `point` is over its window.
    pub(crate) fn at(&self, point: DomainPoint) -> bool {
        self.shown.contains(point)
    }

    /// Where on the screen `place` on it is, as it is scrolled, `out`
    /// further out on every side: as much of it as is in its window, made
    /// `tall` at least, about its middle; and how far down what is drawn of
    /// it that is.
    pub(crate) fn seen(
        &self,
        place: Area,
        (tall, out): (f64, u32),
    ) -> Option<(Rectangle<f64, Logical>, f64)> {
        seen(self.shown, self.scrolled, place, (tall, out))
    }

    /// Paints the ring round its window again if it is to look otherwise,
    /// as `style` says: only while it has an outline, as while the
    /// keyboard is on it.
    pub(crate) fn dress_ring(&mut self, style: Style) {
        if self.ring.as_ref().map(|(was, _)| was) == Some(&style) {
            return;
        }
        let out = style.outline_offset.saturating_add(style.outline.width);
        let (wide, high) = (self.shown.size.width, self.shown.size.height);
        let ring = (out > 0).then(|| {
            let mut canvas = Canvas::scaled(wide + 2 * out, high + 2 * out, self.scale);
            let inside = (out.cast_signed(), out.cast_signed(), wide, high);
            canvas.draw_box(inside, &style);
            (style, Painted::new(&canvas))
        });
        self.ring = ring;
    }

    /// Paints the shades at its edges again if they are to look otherwise,
    /// as `style` says, as while the keyboard is on it.
    pub(crate) fn dress_shades(&mut self, style: Style) {
        if self.shades.0 != style {
            self.shades = shades(style, (self.shown.size.width, self.scale));
        }
    }

    /// Paints the bar that says where in it one is again if it is to look
    /// otherwise, as `style` says, while it is to be shown and it scrolls;
    /// or takes it away.
    pub(crate) fn dress_bar(&mut self, style: Option<Style>) {
        let (list, window) = (self.painted.height(), self.shown.size.height);
        let tall = omorfos_ui::scrolling::scrollbar(0.0, list, window).map(|(_, tall)| tall);
        let Some((style, tall)) = style.zip(tall) else {
            self.bar = None;
            return;
        };
        if self.bar.as_ref().is_some_and(|(was, ..)| *was == style) {
            return;
        }
        let wide = style.min_width.max(1);
        let mut canvas = Canvas::scaled(wide, tall, self.scale);
        canvas.draw_box((0, 0, wide, tall), &style);
        self.bar = Some((style, Painted::new(&canvas), (wide, tall)));
    }

    /// The bar that says where in it one is, while it is shown; the shade
    /// at each edge past which there is more, as far as it is scrolled
    /// from that edge; and as much of it as is in its window: each over the
    /// next, as see-through as `opacity` says.
    pub(crate) fn elements<R>(
        &self,
        renderer: &mut R,
        view: View,
        opacity: f32,
        elements: &mut Vec<Element<R>>,
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let shown = self.shown;
        let window = shown.size.height;
        // At its right, clear of it in the padding round it, the bar.
        let bar = self.bar.as_ref().and_then(|(_, bar, (_, tall))| {
            let room = window.saturating_sub(*tall);
            let down = omorfos_ui::scrolling::scrollbar_down(self.scrolled, self.hidden(), room);
            let left = shown.origin.x + (shown.size.width + SCROLLBAR_OUT).cast_signed();
            let corner = Point::<i32, Logical>::from((left, shown.origin.y + down.cast_signed()));
            bar.element(renderer, corner.to_f64(), view, opacity)
        });
        elements.extend(bar);
        let (_, top, foot, depth) = &self.shades;
        let hidden = f64::from(self.hidden());
        let shared = omorfos_ui::scrolling::shade_share(self.scrolled, hidden, f64::from(*depth));
        let under = shown.origin.y + window.saturating_sub(*depth).cast_signed();
        let edges = [(top, shared.0, shown.origin.y), (foot, shared.1, under)];
        for (shade, share, y) in edges.into_iter().filter(|(_, share, _)| *share > 0.0) {
            let corner = Point::<i32, Logical>::from((shown.origin.x, y)).to_f64();
            elements.extend(shade.element(renderer, corner, view, opacity * share));
        }
        let at = Point::<i32, Logical>::from((shown.origin.x, shown.origin.y));
        let rows = (self.scrolled, window);
        elements.extend(
            self.painted
                .rows(renderer, at.to_f64(), rows, view, opacity),
        );
    }

    /// The ring round its window, while the keyboard is on it, as
    /// see-through as `opacity` says.
    pub(crate) fn ring<R>(&self, renderer: &mut R, view: View, opacity: f32) -> Option<Element<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let (style, ring) = self.ring.as_ref()?;
        let out = style.outline_offset.saturating_add(style.outline.width);
        let out = out.cast_signed();
        let corner = (self.shown.origin.x - out, self.shown.origin.y - out);
        let corner = Point::<i32, Logical>::from(corner).to_f64();
        ring.element(renderer, corner, view, opacity)
    }
}

/// Where on the screen `place`, on what is shown through `window` scrolled
/// `scrolled` units down, is, `out` further out on every side, as far as
/// an outline reaches: as much of it as is in the window, made `tall` at
/// least, about its middle; and how far down what is drawn of it that is.
/// None where none of it is in the window.
pub(crate) fn seen(
    window: Rect,
    scrolled: f64,
    (x, y, wide, high): Area,
    (tall, out): (f64, u32),
) -> Option<(Rectangle<f64, Logical>, f64)> {
    let window = logical(window).to_f64();
    let out = f64::from(out);
    let high = f64::from(high) + 2.0 * out;
    let grown = (tall - high).max(0.0);
    let top = window.loc.y + f64::from(y) - out - scrolled - grown / 2.0;
    let corner = Point::from((window.loc.x + f64::from(x) - out, top));
    let size = (f64::from(wide) + 2.0 * out, high + grown);
    let seen = Rectangle::new(corner, size.into()).intersection(window)?;
    Some((seen, seen.loc.y - top - grown / 2.0))
}

/// The shades at the top and the foot of a card's list `width` across, at
/// `scale`, as `style`, the theme's `dialog.about > list > shade`, has
/// them: a glow of its colour round the middle of each edge, as deep as its
/// height; and that height.
fn shades(style: Style, (width, scale): (u32, Scale)) -> (Style, Painted, Painted, u32) {
    let depth = style.height;
    let (top, foot) = omorfos_ui::scrolling::shade(width, depth, style.color, scale);
    (style, Painted::new(&top), Painted::new(&foot), depth)
}
