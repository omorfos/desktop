//! The line between two windows that share a workspace: drawn, pointed
//! at, and dragged to give one more room and the other less.
//!
//! Where the line is, and how far it may go, is the desktop model's
//! business. See `docs/adr/0039-windows-sharing-a-workspace.md`. Where it
//! goes by itself, put back in the middle or cutting more once a part has
//! closed, it eases there with the frames either side of it, as those do
//! (`docs/adr/0072-a-window-told-once-it-has-drawn.md`).

use std::sync::Arc;
use std::time::Duration;

use omorfos_config::{Color, Config, Edges, Line, Part, State, States};
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use omorfos_core::{Arrangement, Home, Offer, WindowId};
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::element::utils::CropRenderElement;
use smithay::backend::renderer::element::{Id, Kind};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::output::Output;
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::utils::{Logical, Point, Rectangle};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::SurfaceCachedState;

use crate::Scale;
use crate::compositor::{Compositor, Element, Mapped, Painted, Told, View, color, logical_size};
use crate::icons::{Icon, WindowIcons, icon_pixels};
use crate::input::Drag;
use crate::outputs::Head;
use crate::paint::{self, Text};
use crate::sent::Way;
use crate::surfaces;
use crate::x11::Role;

/// How far either side of a line the pointer takes hold of it, in units
/// of layout. The line itself is a hair wide.
const GRIP: i32 = 4;
/// How near a corner of the screen a frame dragged to an edge is offered
/// a quarter and not a half.
const CORNER: i32 = 64;
/// How strong the wash is that shows where a frame being dragged would be
/// put, out of 255.
const WASH: u8 = 80;

/// The lines being drawn, and what the pointer last did with one.
#[derive(Debug, Default)]
pub(crate) struct Lines {
    /// Each line's place and colour, and what it is drawn from, kept for
    /// as long as neither changes so that a line that has not moved is
    /// not drawn again.
    drawn: Vec<(Rect, Color, SolidColorBuffer)>,
    /// The lines of every output as they were last laid, each with where
    /// it is drawn on its way there.
    laid: Vec<Laid>,
    /// When a line was last pressed on, which is what a second press has
    /// to follow closely to be a double click.
    pub(crate) pressed: Option<u32>,
    /// The windows offered in parts with nothing in them, on every output,
    /// as they were when the lines were last laid.
    offers: Vec<Offer>,
    /// Their titles, painted, each kept until it would be painted
    /// differently.
    titles: Vec<Written>,
}

/// Paints the title of `window`, offered with its title on `line` and its
/// picture at `picture`, at `scale` and under the pointer or not: after its
/// icon, if it has one; and for a private window, its icon large in the
/// middle of its blank.
fn write(
    (text, icons): (&mut Text, &mut WindowIcons),
    config: &Arc<Config>,
    (window, title, icon, private): (WindowId, String, Option<Icon>, bool),
    (line, picture): (Rect, Rect),
    (scale, hovered): (Scale, bool),
) -> Written {
    let room = line.size.width;
    let states = States::NONE.when(State::Hovered, hovered);
    let ink = config.theme.style(Part::Offer, states).color;
    let pixels = icon_pixels(paint::LARGE_ICON, scale);
    let mut image = |icon: &Icon| match icon {
        Icon::Named(name) => icons.picture(name, pixels, ink).cloned(),
        Icon::Given(_) => None,
    };
    let image = icon.as_ref().map(&mut image);
    let before = match (&icon, image.as_ref()) {
        (Some(_), Some(Some(image))) => paint::Before::Icon(image),
        (Some(_), _) => paint::Before::Room,
        (None, _) => paint::Before::Nothing,
    };
    let canvas = paint::offer_title(
        text,
        (&config.theme, states),
        (&title, before),
        (room, line.size.height),
        scale,
    );
    // A private window's icon in the middle of its blank, as
    // large as it is drawn where a picture would be.
    let side = paint::LARGE_ICON
        .min(picture.size.width)
        .min(picture.size.height);
    let middle = picture.origin.offset(
        ((picture.size.width - side) / 2).cast_signed(),
        ((picture.size.height - side) / 2).cast_signed(),
    );
    let large = match (&icon, image.as_ref()) {
        (Some(Icon::Given(buffer)), _) => Some(Large::Given(buffer.clone())),
        (_, Some(Some(image))) => Some(Large::Painted(Painted::new(&paint::large_icon(
            image, side, scale,
        )))),
        _ => None,
    };
    let large = large
        .filter(|_| private)
        .map(|large| (Rect::new(middle, DomainSize::new(side, side)), large));
    Written {
        window,
        title,
        icon,
        private,
        room,
        scale,
        hovered,
        config: Arc::clone(config),
        at: line.origin,
        pixels: Painted::new(&canvas),
        large,
        ids: [Id::new(), Id::new()],
    }
}

/// The lines of a border round `area`, each as wide as it says, inside it.
fn edges(area: Rect, border: Edges<Line>) -> impl Iterator<Item = (Rect, Color)> {
    let (left, top) = (area.origin.x, area.origin.y);
    let (width, height) = (area.size.width, area.size.height);
    let right = left + width.saturating_sub(border.right.width).cast_signed();
    let bottom = top + height.saturating_sub(border.bottom.width).cast_signed();
    let lines = [
        (
            DomainPoint::new(left, top),
            DomainSize::new(width, border.top.width),
            border.top,
        ),
        (
            DomainPoint::new(left, bottom),
            DomainSize::new(width, border.bottom.width),
            border.bottom,
        ),
        (
            DomainPoint::new(left, top),
            DomainSize::new(border.left.width, height),
            border.left,
        ),
        (
            DomainPoint::new(right, top),
            DomainSize::new(border.right.width, height),
            border.right,
        ),
    ];
    let shown = lines
        .into_iter()
        .filter(|(_, size, _)| size.width > 0 && size.height > 0);
    shown.map(|(at, size, line)| (Rect::new(at, size), line.color))
}

/// A private window's icon, shown large in its blank: painted, if it is an
/// icon of a theme, or the pixels its program gave, which the renderer
/// draws.
#[derive(Debug)]
enum Large {
    Painted(Painted),
    Given(WlBuffer),
}

/// The title of a window offered in a part with nothing in it, painted
/// after its icon, with what it was painted from; and, for a private
/// window, its icon large in its blank.
#[derive(Debug)]
struct Written {
    window: WindowId,
    title: String,
    /// Its icon, if it has one, and whether it is private, which has its
    /// icon shown large where its picture would be.
    icon: Option<Icon>,
    private: bool,
    /// How wide it may be, the scale it was painted at, and whether the
    /// pointer was over its box.
    room: u32,
    scale: Scale,
    hovered: bool,
    /// The configuration it was painted by, whose theme it follows.
    config: Arc<Config>,
    /// Where it is drawn, in the middle of the line it is written on.
    at: DomainPoint,
    pixels: Painted,
    /// Where the icon is drawn large, and what is drawn there; and what
    /// the renderer draws an icon a program gave by, beside the title and
    /// large.
    large: Option<(Rect, Large)>,
    ids: [Id; 2],
}

/// A line as it was laid: on which output, where the desktop has it, and
/// where it is drawn on its way there.
#[derive(Debug)]
struct Laid {
    output: usize,
    line: omorfos_core::Line,
    way: Way,
}

impl Lines {
    /// Whether a line is drawn on its way to where it is, as of `now`.
    pub(crate) fn going(&self, now: Duration) -> bool {
        self.laid
            .iter()
            .any(|laid| laid.way.now(now) != laid.way.to())
    }
}

/// Whether a frame drawn at `over` lies across `line`, reaching past it on
/// both sides, as one does on its way past it: not one beside it, which
/// the line may touch, as it lies along the edge of the part after it.
fn astride(over: Rect, line: Rect) -> bool {
    let upright = line.size.width <= line.size.height;
    let (from, to, start, end) = if upright {
        (
            i64::from(over.origin.x),
            over.right(),
            i64::from(line.origin.x),
            line.right(),
        )
    } else {
        (
            i64::from(over.origin.y),
            over.bottom(),
            i64::from(line.origin.y),
            line.bottom(),
        )
    };
    over.intersection(line).is_some() && from < start && to > end
}

/// Where each of `lines` is drawn as of `now`, each with the output it is
/// on: on its way from where the line it was before was drawn, if they
/// `move`, and otherwise where it is. A line was the same line of the same
/// output before, lying the same way; or else the nearest of those left
/// that lay the same way, as the line across half a screen is the one
/// across all of it once the other half has closed. One that was not there
/// is there at once.
fn laid(
    mut before: Vec<Laid>,
    lines: Vec<(usize, omorfos_core::Line)>,
    (now, moves): (Duration, bool),
) -> Vec<Laid> {
    let alike = |output: usize, across: bool| {
        move |was: &Laid| was.output == output && was.line.across == across
    };
    // Each finds the same line first, and only then the nearest.
    let same: Vec<Option<Way>> = lines
        .iter()
        .map(|(output, line)| {
            let alike = alike(*output, line.across);
            let found = before
                .iter()
                .position(|was| alike(was) && was.line.which == line.which);
            found.map(|index| before.swap_remove(index).way)
        })
        .collect();
    let apart = |one: Rect, other: Rect| {
        let across = i64::from(one.origin.x) - i64::from(other.origin.x);
        across.abs() + (i64::from(one.origin.y) - i64::from(other.origin.y)).abs()
    };
    same.into_iter()
        .zip(lines)
        .map(|(way, (output, line))| {
            let way = way.or_else(|| {
                let alike = alike(output, line.across);
                let near = before.iter().enumerate().filter(|(_, was)| alike(was));
                let near = near.min_by_key(|(_, was)| apart(was.line.at, line.at));
                let index = near.map(|(index, _)| index);
                index.map(|index| before.swap_remove(index).way)
            });
            let mut way = way.unwrap_or(Way::at(line.at));
            way.go(line.at, now, moves);
            Laid { output, line, way }
        })
        .collect()
}

impl Compositor {
    /// Brings the lines that are drawn up to date with where the desktop
    /// has them and how the theme has them look: on their way there from
    /// where they were drawn if they `move`.
    pub(crate) fn lay_lines(&mut self, moves: bool) {
        let ink = self.config().theme.style(Part::TileLine, States::NONE);
        let ink = ink.color;
        // Only the stretch of a line with a window on each side is drawn,
        // as there is nothing to tell apart across a part with nothing in
        // it (#269). It is taken hold of all along it all the same, where
        // the pointer says so.
        let outputs = 0..self.heads.len();
        let lines = outputs.flat_map(|output| {
            let lines = self.desktop.lines(output).into_iter();
            lines.filter_map(move |line| {
                let at = line.drawn?;
                Some((output, omorfos_core::Line { at, ..line }))
            })
        });
        let before = std::mem::take(&mut self.hover.lines.laid);
        let now = self.clock();
        self.hover.lines.laid = laid(before, lines.collect(), (now, moves));
        // A line that stays where it is while windows glide across it, as
        // two changing places do, is not drawn over them until they are
        // there (#246); one that goes with them, as a cut does that moves,
        // is drawn on its way.
        let gliding: Vec<Rect> = self
            .scene
            .iter()
            .filter(|shown| shown.going())
            .map(|shown| shown.outer)
            .collect();
        let lines: Vec<Rect> = self
            .hover
            .lines
            .laid
            .iter()
            .map(|laid| (laid.way.now(now), laid.way.to()))
            .filter(|(at, to)| at != to || !gliding.iter().any(|over| astride(*over, *at)))
            .map(|(at, _)| at)
            .collect();
        // With them, the part a frame being dragged would be put in if it
        // were let go: a wash of the colour of a focused window's border,
        // and that border round it whole, which is seen over a window of
        // the wash's own colour (#180, finding 11).
        let focused = States::NONE.with(State::Focused);
        let wash = self.config().theme.style(Part::Window, focused);
        let round = wash.border;
        // Its colour as it is, at the wash's share: what draws it makes
        // each channel as faint as that share says, once.
        let wash = Color {
            alpha: WASH,
            ..wash.border.top.color
        };
        let offered = self.offered().map(|(_, at, ..)| at);
        let offered = offered.or_else(|| self.carried_to());
        let offered = offered.into_iter().flat_map(|at| {
            let washed = std::iter::once((at, wash));
            washed.chain(edges(at, round))
        });
        // Over the windows offered in a part with nothing in it, the same
        // wash on the one under the pointer, and a blank in the colour of
        // the `capture` part on any a rule says is private.
        let outputs = 0..self.heads.len();
        self.hover.lines.offers = outputs
            .flat_map(|output| self.desktop.offers(output))
            .collect();
        self.paint_titles();
        let point = self.pointer_position();
        let blank = self.config().theme.style(Part::Capture, States::NONE);
        // Each in its box, washed over whole under the pointer, over the
        // blank of a private one; and round each, the `offer` part's border.
        let theme = &self.config().theme;
        let offers = self.hover.lines.offers.iter();
        let offers = offers.flat_map(|offer| {
            let private = self.desktop.private(offer.window);
            let under = offer.whole.contains(point);
            let blank = private.then_some((offer.at, blank.ground()));
            let states = if under {
                States::NONE.with(State::Hovered)
            } else {
                States::NONE
            };
            let border = theme.style(Part::Offer, states).border;
            let washed = under.then_some((offer.whole, wash));
            washed
                .into_iter()
                .chain(blank)
                .chain(edges(offer.whole, border))
        });
        let lines: Vec<(Rect, Color)> = lines
            .iter()
            .map(|at| (*at, ink))
            .chain(offered)
            .chain(offers)
            .collect();
        let drawn = self.hover.lines.drawn.iter();
        let same = drawn
            .map(|(at, ink, _)| (*at, *ink))
            .eq(lines.iter().copied());
        if !same {
            let buffer = |(at, ink): &(Rect, Color)| {
                (
                    *at,
                    *ink,
                    SolidColorBuffer::new(logical_size(at.size), color(*ink)),
                )
            };
            self.hover.lines.drawn = lines.iter().map(buffer).collect();
        }
    }

    /// The part of a workspace a frame being dragged would be put in if it
    /// were let go where the pointer is: against an edge of its output a
    /// half, and near a corner a quarter. Which window, where the part
    /// is, and which part of which arrangement.
    ///
    /// An edge that another output is beyond is not one: the pointer is on
    /// its way there.
    pub(crate) fn offered(&self) -> Option<(WindowId, Rect, Arrangement, usize)> {
        let Some(Drag::Move { window, .. }) = self.drag else {
            return None;
        };
        let point = self.pointer_location;
        let head = self.head_at(point)?;
        let area = head.area();
        let beyond = |dx: f64, dy: f64| {
            let past = point + Point::from((dx, dy));
            self.heads.iter().any(|head| head.contains(past))
        };
        let (left, top) = (f64::from(area.loc.x), f64::from(area.loc.y));
        let (right, bottom) = (left + f64::from(area.size.w), top + f64::from(area.size.h));
        let corner = f64::from(CORNER);
        // Against an edge, and near one.
        let at = [
            point.x < left + 1.0 && !beyond(-1.0, 0.0),
            point.x >= right - 1.0 && !beyond(1.0, 0.0),
            point.y < top + 1.0 && !beyond(0.0, -1.0),
            point.y >= bottom - 1.0 && !beyond(0.0, 1.0),
        ];
        let near = [
            point.x < left + corner,
            point.x >= right - corner,
            point.y < top + corner,
            point.y >= bottom - corner,
        ];
        let cornered = |side: usize, end: usize| (at[side] && near[end]) || (at[end] && near[side]);
        // Quarters are read down the left and then down the right.
        let quarters = [(0, 2), (0, 3), (1, 2), (1, 3)];
        let quarter = quarters
            .iter()
            .position(|(side, end)| cornered(*side, *end));
        let quarter = quarter.map(|part| (Arrangement::Quarters, part));
        let halves = [
            (Arrangement::SideBySide, 0),
            (Arrangement::SideBySide, 1),
            (Arrangement::Stacked, 0),
            (Arrangement::Stacked, 1),
        ];
        let half = at.iter().position(|at| *at).map(|edge| halves[edge]);
        let (arrangement, part) = quarter.or(half)?;
        let whole = Rect::new(
            DomainPoint::new(area.loc.x, area.loc.y),
            DomainSize::new(area.size.w.unsigned_abs(), area.size.h.unsigned_abs()),
        );
        Some((window, arrangement.parts(whole)[part], arrangement, part))
    }

    /// The part a window being carried from its own would change places
    /// with if it were let go where the pointer is.
    fn carried_to(&self) -> Option<Rect> {
        let Some(Drag::Tile { window }) = self.drag else {
            return None;
        };
        self.desktop.part_under(window, self.pointer_position())
    }

    /// Puts the frame being dragged in the part that was offered for it,
    /// if one was: on a workspace made for it, cut up that way. On the
    /// desktop it is left where it was before it was dragged, for when it
    /// comes back; or, dragged to another screen, in the middle of that.
    pub(crate) fn drop_at_edge(&mut self) {
        let from = match self.drag {
            Some(Drag::Move { from, size, .. }) => Some(Rect::new(from, size)),
            _ => None,
        };
        if let Some(Drag::Tile { window }) = self.drag {
            // Carried from one part of a workspace to another, it changes
            // places with what is there.
            self.desktop.swap_at(window, self.pointer_position());
        }
        let Some(((window, _, arrangement, part), from)) = self.offered().zip(from) else {
            return;
        };
        let here = self.head_at(self.pointer_location).map(Head::area);
        let was = self.head_for(from).map(Head::area);
        let middle = here.filter(|here| Some(*here) != was).map(|here| {
            let across = here.size.w - from.size.width.cast_signed();
            let down = here.size.h - from.size.height.cast_signed();
            DomainPoint::new(here.loc.x + across / 2, here.loc.y + down / 2)
        });
        let rest = Rect::new(middle.unwrap_or(from.origin), from.size);
        self.desktop.set_geometry(window, rest);
        self.desktop.arrange(window, arrangement, part);
    }

    /// The lines, to be drawn over the windows they are between.
    pub(crate) fn lines(
        &self,
        pixel: impl Fn(Point<f64, Logical>) -> Point<i32, smithay::utils::Physical>,
        scale: f64,
    ) -> impl Iterator<Item = SolidColorRenderElement> {
        self.hover.lines.drawn.iter().map(move |(at, _, buffer)| {
            let corner = Point::<i32, Logical>::from((at.origin.x, at.origin.y));
            let at = pixel(corner.to_f64());
            SolidColorRenderElement::from_buffer(buffer, at, scale, 1.0, Kind::Unspecified)
        })
    }

    /// The window offered in a part with nothing in it that is under the
    /// pointer, if one is and the workspaces are not sliding.
    pub(crate) fn over_offer(&self) -> Option<WindowId> {
        let point = self.pointer_position();
        let point = (self.desktop.slid() == 0).then_some(point)?;
        let offers = self.hover.lines.offers.iter();
        let mut under = offers.filter(|offer| offer.whole.contains(point));
        under.next().map(|offer| offer.window)
    }

    /// Puts the window offered under the pointer in the part it is offered
    /// in.
    pub(crate) fn choose_offered(&mut self, window: WindowId) {
        self.desktop.choose(window, self.pointer_position());
    }

    /// Paints the title of each window offered in a part with nothing in it,
    /// keeping those that would be painted as they were.
    fn paint_titles(&mut self) {
        // With no window offered, and none written before, there is nothing
        // to write, nor to put the icons aside for.
        if self.hover.lines.offers.is_empty() && self.hover.lines.titles.is_empty() {
            return;
        }
        let config = Arc::clone(self.store.current());
        let point = self.pointer_position();
        let mut icons = std::mem::take(&mut self.switch.icons);
        let wanted: Vec<_> = self
            .hover
            .lines
            .offers
            .iter()
            .map(|offer| {
                let window = self.desktop.window(offer.window);
                let title = window.map_or_else(String::new, |window| window.title.clone());
                let app_id = window.map_or("", |window| window.app_id.as_str());
                let scale = self
                    .head_for(offer.title)
                    .map_or(Scale::ONE, |head| head.scale);
                let hovered = offer.whole.contains(point);
                let states = States::NONE.when(State::Hovered, hovered);
                let ink = config.theme.style(Part::Offer, states).color;
                let mapped = self.mapped(offer.window);
                let icon = mapped.and_then(|mapped| {
                    icons.of(
                        &mapped.surface,
                        app_id,
                        icon_pixels(paint::LARGE_ICON, scale),
                        ink,
                    )
                });
                let private = self.desktop.private(offer.window);
                let shown = (title, icon, private);
                (
                    offer.window,
                    shown,
                    (offer.title, offer.at),
                    (scale, hovered),
                )
            })
            .collect();
        let mut had = std::mem::take(&mut self.hover.lines.titles);
        let titles = wanted.into_iter().map(
            |(window, (title, icon, private), (line, picture), (scale, hovered))| {
                let room = line.size.width;
                let same = |kept: &Written| {
                    kept.window == window
                        && kept.title == title
                        && kept.icon == icon
                        && kept.private == private
                        && kept.room == room
                        && kept.scale == scale
                        && kept.hovered == hovered
                        && Arc::ptr_eq(&kept.config, &config)
                };
                let kept = had.iter().position(same).map(|at| had.swap_remove(at));
                let mut painted = kept.unwrap_or_else(|| {
                    write(
                        (&mut self.text, &mut icons),
                        &config,
                        (window, title, icon, private),
                        (line, picture),
                        (scale, hovered),
                    )
                });
                let width = painted.pixels.width();
                let left = (room.saturating_sub(width) / 2).cast_signed();
                painted.at = line.origin.offset(left, 0);
                painted
            },
        );
        self.hover.lines.titles = titles.collect();
        self.switch.icons = icons;
    }

    /// The titles of the windows offered in parts with nothing in them,
    /// under their pictures.
    pub(crate) fn offer_titles<R>(&self, renderer: &mut R, view: View) -> Vec<Element<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let mut elements = Vec::new();
        // Inside the ground of the title, past its padding.
        let inset = self
            .config()
            .theme
            .style(Part::Offer, States::NONE)
            .padding
            .left;
        for title in &self.hover.lines.titles {
            // An icon a program gave, in the room left for it before the
            // title, as tall as the line.
            if let Some(Icon::Given(buffer)) = &title.icon {
                let tall = title.pixels.height();
                let beside = (title.at.x + inset.cast_signed(), title.at.y, tall, tall);
                elements.extend(self.switch.icons.given(
                    renderer,
                    buffer,
                    (beside, 1.0),
                    &title.ids[0],
                    view,
                ));
            }
            let at = Point::<i32, Logical>::from((title.at.x, title.at.y));
            elements.extend(title.pixels.element(renderer, at.to_f64(), view, 1.0));
        }
        elements
    }

    /// The icons of private windows offered in parts with nothing in them,
    /// large in their blanks, to be over the blanks.
    pub(crate) fn offer_icons<R>(&self, renderer: &mut R, view: View) -> Vec<Element<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let mut elements = Vec::new();
        for title in &self.hover.lines.titles {
            let Some((at, large)) = &title.large else {
                continue;
            };
            let area = (at.origin.x, at.origin.y, at.size.width, at.size.height);
            match large {
                Large::Given(buffer) => {
                    elements.extend(self.switch.icons.given(
                        renderer,
                        buffer,
                        (area, 1.0),
                        &title.ids[1],
                        view,
                    ));
                }
                Large::Painted(painted) => {
                    let corner = Point::<i32, Logical>::from((at.origin.x, at.origin.y));
                    elements.extend(painted.element(renderer, corner.to_f64(), view, 1.0));
                }
            }
        }
        elements
    }

    /// The windows offered in parts with nothing in them, drawn small where
    /// each is offered, to be under the lines and what is laid over them.
    /// One a rule says is private is not drawn: a blank is laid over it.
    pub(crate) fn offer_elements<R>(&self, renderer: &mut R, view: View) -> Vec<Element<R>>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let offers = self.hover.lines.offers.iter();
        let offers = offers.filter(|offer| !self.desktop.private(offer.window));
        let shown =
            offers.filter_map(|offer| self.mapped(offer.window).map(|mapped| (offer, mapped)));
        let pictures = shown.flat_map(|(offer, mapped)| {
            // As small as it has to be to fit, which with its shape kept is
            // as small across as down.
            let size = surfaces::proper(&mapped.window).size;
            let factor = f64::from(offer.at.size.width) / f64::from(size.w.max(1));
            let scale = view.scale.factor() * factor;
            let corner = Point::<i32, Logical>::from((offer.at.origin.x, offer.at.origin.y));
            let corner = view.pixel(corner.to_f64());
            let within = surfaces::proper(&mapped.window)
                .loc
                .to_f64()
                .to_physical(scale);
            let at = corner - within.to_i32_round();
            let picture = logical_size(offer.at.size).to_f64();
            let crop = Rectangle::new(
                corner,
                picture.to_physical(view.scale.factor()).to_i32_round(),
            );
            let scale = smithay::utils::Scale::from(scale);
            let surfaces = surfaces::of(renderer, &mapped.window, at, scale, 1.0);
            surfaces
                .into_iter()
                .filter_map(move |surface| CropRenderElement::from_element(surface, scale, crop))
        });
        pictures.map(Element::Cropped).collect()
    }

    /// Hands `told` each window offered in a part with nothing in it on
    /// `output`, which is told that what it drew has been shown, so that
    /// its picture there is kept up to date as it would be on the screen.
    pub(crate) fn each_offered(&self, output: &Output, told: &mut dyn FnMut(Told<'_>)) {
        let here = self.head(output).map(Head::area);
        let offers = self.hover.lines.offers.iter();
        let offers = offers.filter(|offer| {
            let corner = Point::<i32, Logical>::from((offer.at.origin.x, offer.at.origin.y));
            here.is_some_and(|here| here.contains(corner))
        });
        for mapped in offers.filter_map(|offer| self.mapped(offer.window)) {
            told(Told::Window(&mapped.window));
        }
    }

    /// The line the pointer can take hold of where it is: which output's,
    /// which of its lines, and whether it lies across and is dragged up
    /// and down. None is while the workspaces slide.
    pub(crate) fn over_line(&self) -> Option<(usize, usize, bool)> {
        let point = self.pointer_position();
        let point = (self.desktop.slid() == 0).then_some(point)?;
        let outputs = 0..self.heads.len();
        let mut lines = outputs.flat_map(|output| {
            let lines = self.desktop.lines(output).into_iter();
            lines.map(move |line| (output, line))
        });
        lines.find_map(|(output, line)| {
            let (out, up) = if line.across { (0, GRIP) } else { (GRIP, 0) };
            let grip = Rect::new(
                line.at.origin.offset(-out, -up),
                DomainSize::new(
                    line.at.size.width + 2 * out.unsigned_abs(),
                    line.at.size.height + 2 * up.unsigned_abs(),
                ),
            );
            grip.contains(point)
                .then_some((output, line.which, line.across))
        })
    }

    /// Moves the line being dragged to where it is wanted, once every
    /// window that fills a part has drawn itself the size it was last
    /// asked to be. So the line, and the frames either side of it, are
    /// never more than a step ahead of what the windows draw, however
    /// quickly the pointer goes.
    pub(crate) fn catch_line_up(&mut self) {
        let Some(Drag::Line {
            line,
            across,
            wanted: Some(to),
        }) = self.drag
        else {
            return;
        };
        if !self.tiles_drawn() {
            return;
        }
        self.drag = Some(Drag::Line {
            line,
            across,
            wanted: None,
        });
        self.move_line(line, Some(to));
    }

    /// Puts a line let go where it was let go, whether or not the windows
    /// have caught up with it: one that never does cannot hold it back.
    pub(crate) fn let_go_line(&mut self, drag: Drag) {
        if let Drag::Line {
            line,
            wanted: Some(to),
            ..
        } = drag
        {
            self.move_line(line, Some(to));
        }
    }

    /// Whether every window that fills a part of a workspace has drawn
    /// itself the size it was last asked to be. A program written for X11
    /// is not waited for: it is not asked in a way that is answered.
    fn tiles_drawn(&self) -> bool {
        let frames = self.desktop.frames();
        let mut tiles = frames.filter(|frame| frame.fullscreen && frame.home == Home::Shared);
        tiles.all(|frame| {
            let mapped = self.mapped(frame.window().id);
            mapped.is_none_or(|mapped| match &mapped.role {
                Role::Xdg(toplevel) => {
                    let asked = toplevel.with_pending_state(|state| state.size);
                    toplevel.current_state().size == asked
                }
                Role::X11(_) => true,
            })
        })
    }

    /// Moves one of the lines of an output to `to`, or with `None` back to
    /// the middle, as far as the windows either side of it can be made
    /// smaller.
    pub(crate) fn move_line(&mut self, (output, which): (usize, usize), to: Option<DomainPoint>) {
        self.desktop.move_line(output, which, to);
    }
}

/// The least a window says it can be, as its program last told: nothing
/// where it has not said.
pub(crate) fn least(mapped: &Mapped) -> DomainSize {
    let size = match &mapped.role {
        Role::Xdg(toplevel) => with_states(toplevel.wl_surface(), |states| {
            let mut cached = states.cached_state.get::<SurfaceCachedState>();
            cached.current().min_size
        }),
        Role::X11(surface) => surface.min_size().unwrap_or_default(),
    };
    DomainSize::new(size.w.max(0).unsigned_abs(), size.h.max(0).unsigned_abs())
}
