//! The overview (ADR 76): every window of the workspace shown on a screen
//! laid out small side by side, to pick one from, drawn by the compositor
//! as the switcher is (ADR 38). Where each goes is the desktop model's
//! business (`omorfos_core::overview`).
//!
//! Opened, each window glides from where it is on the screen to its place
//! in the overview over [`GLIDE`], and back again as it closes, while the
//! screen behind dims and blurs; the windows themselves are not drawn on
//! that screen meanwhile. A window that is minimized has nowhere on the
//! screen to glide from, and fades in and out where it is in the overview.
//! With `appearance.reduce_motion` every window fades in and out in its
//! place. Showing one program's windows alone, the others fade where they
//! stand as it opens, and back as it closes. The window picked, by the pointer or the arrows, has a border
//! round it and its title under it; Enter or a click goes to it, Escape or
//! a click elsewhere closes the overview where it was. The window gone to
//! is given focus once the overview has closed, so that it does not come
//! up over its own picture on the way.
//!
//! A workspace of the strip pressed and carried a little way goes along it
//! with the pointer, a little larger and above the others, which glide
//! aside to show where it would go; let go on the strip it is put there,
//! and let go off it or at Escape it goes back (ADR 121).

use std::sync::Arc;
use std::time::Duration;

use omorfos_config::{ButtonSide, Config, Easing, Part, State, States};
use omorfos_core::geometry::{Point as DomainPoint, Rect};
use omorfos_core::{OverviewMetrics, WindowId, WorkspaceId, overview};
use omorfos_ui::Pressing;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::element::utils::CropRenderElement;
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::desktop::layer_map_for_output;
use smithay::input::keyboard::Keysym;
use smithay::output::Output;
use smithay::utils::{Logical, Point, Rectangle, Size};
use smithay::wayland::shell::wlr_layer::Layer;

use crate::Scale;
use crate::compositor::{Compositor, Element, Painted, Told, View, color, layer_origin};
use crate::fingers::Fingers;
use crate::glass::{self, Pane};
use crate::outputs::domain;
use crate::paint;
use crate::pictures::{Exact, whole};
use crate::surfaces;

/// How long a window takes to glide to its place in the overview, and
/// back, as long as `docs/DESIGN.md` gives something moving to where it
/// was sent.
const GLIDE: Duration = Duration::from_millis(240);
/// The room between one window and the next, in units of layout.
const GAP: u32 = 24;
/// The least room between the overview and the edges of the screen.
const MARGIN: u32 = 32;
/// How tall each workspace in the strip is, as a share of the screen.
const STRIP: f64 = 0.12;
/// How far fingers go up the touchpad to open the overview all the way, in
/// the units the touchpad tells, about the pixels of the pointer.
const REACH: f64 = 300.0;
/// How far inside the bottom of the window picked its title is.
const INSIDE: u32 = 8;

/// Where the overview shows what it shows, while it is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Overviewed {
    /// Each window, where it is shown once it has glided there, in the
    /// order they are walked.
    pub windows: Vec<(WindowId, Rect)>,
    /// The window picked.
    pub picked: Option<WindowId>,
    /// Each workspace of the screen, in the strip, and whether it is the
    /// one shown.
    pub workspaces: Vec<(Rect, bool)>,
    /// The workspace under the pointer, by its place in the strip, or, one
    /// past the last, the button that makes a new one.
    pub hovered: Option<usize>,
    /// The button after the strip that makes a new workspace, while one can
    /// be made: not while the last is empty.
    pub add: Option<Rect>,
}

/// The overview, open or not.
#[derive(Debug, Default)]
pub(crate) struct Overview {
    /// The overview, while it is open, or closing.
    open: Option<Looking>,
    /// What dims the screen behind it, kept as large as the screen and of
    /// the theme's colour, so that it is the same from one frame to the
    /// next.
    dim: SolidColorBuffer,
    /// The desktop's colour behind each workspace in the strip, kept as
    /// large as it, in the order of the strip.
    grounds: Vec<SolidColorBuffer>,
    /// The blank of each private window to be blank, kept as large as it
    /// is drawn: by the window, and the workspace in the strip it is
    /// drawn on, or none for where it is laid out itself.
    blanks: Vec<(Blank, SolidColorBuffer)>,
    /// What the pointer's button went down on, while it is held.
    pressing: Pressing<Target>,
    /// The window the pointer's button went down on, while it is held, to
    /// be carried to a workspace in the strip once the pointer has gone a
    /// little way.
    carrying: Option<Carry>,
    /// A window let go where nothing is, gliding back to its place from
    /// where it was drawn as it was let go, and since when.
    returning: Option<(WindowId, Exact, Duration)>,
    /// The workspace of the strip the pointer's button went down on, while
    /// it is held, to be carried along the strip once the pointer has gone
    /// a little way (ADR 121).
    lifting: Option<Lift>,
    /// Where each workspace of the strip was drawn as its place in it last
    /// changed, and since when, for it to glide from there to its place.
    sliding: Vec<(WorkspaceId, Exact, Duration)>,
}

/// A workspace of the strip pressed, and the pointer since: where it went
/// down and where it is, and whether it has gone far enough to carry the
/// workspace rather than go to it. One made for windows is not carried,
/// but gone that far it is not gone to either, as a desktop is not.
#[derive(Debug, Clone, Copy)]
struct Lift {
    workspace: WorkspaceId,
    /// Whether it is a desktop, which alone is carried along the strip.
    desktop: bool,
    from: DomainPoint,
    at: DomainPoint,
    carried: bool,
    /// When it began to be carried, and so to grow.
    since: Duration,
}

/// How much larger a workspace carried along the strip is drawn than the
/// others, so that it is seen to be above them.
const LIFTED: f64 = 1.1;

/// Where a workspace carried along the strip is drawn, its place in the
/// strip being `slot`: grown `share` of the way to [`LIFTED`] about the
/// point of it the pointer took it by, `from`, which goes with the
/// pointer, `at`.
fn lifted(slot: Exact, (from, at): (DomainPoint, DomainPoint), share: f32) -> Exact {
    let (left, top, wide, tall) = slot;
    let scale = (LIFTED - 1.0).mul_add(f64::from(share), 1.0);
    let across = ((f64::from(from.x) - left) / wide.max(1.0)).clamp(0.0, 1.0);
    let down = ((f64::from(from.y) - top) / tall.max(1.0)).clamp(0.0, 1.0);
    let (wide, tall) = (wide * scale, tall * scale);
    (
        across.mul_add(-wide, f64::from(at.x)),
        down.mul_add(-tall, f64::from(at.y)),
        wide,
        tall,
    )
}

/// The place in the strip, from zero, that a workspace carried along it
/// would be put in were it let go at `at`, its places being `slots`: the
/// one whose middle is nearest across, while `at` is over the strip, or
/// none off it.
fn landing(slots: &[Rect], at: DomainPoint) -> Option<usize> {
    let (first, last) = slots.first().zip(slots.last())?;
    let left = first.origin.x - GAP.cast_signed();
    let right = last.origin.x + last.size.width.cast_signed() + GAP.cast_signed();
    let top = first.origin.y - GAP.cast_signed();
    let bottom = first.origin.y + first.size.height.cast_signed() + GAP.cast_signed();
    let over = (left..right).contains(&at.x) && (top..bottom).contains(&at.y);
    let middle = |slot: &Rect| slot.origin.x + slot.size.width.cast_signed() / 2;
    let nearest = slots
        .iter()
        .enumerate()
        .min_by_key(|(_, slot)| (middle(slot) - at.x).abs());
    nearest.map(|(place, _)| place).filter(|_| over)
}

/// The place of each of `count` workspaces in the strip, the one at `from`
/// taken out and put at `to`, the others closing up and moving aside.
fn shuffled(count: usize, from: usize, to: usize) -> Vec<usize> {
    let mut order: Vec<usize> = (0..count).filter(|at| *at != from).collect();
    order.insert(to.min(order.len()), from);
    let mut places = vec![0; count];
    for (place, at) in order.into_iter().enumerate() {
        places[at] = place;
    }
    places
}

/// A workspace in the overview's strip.
#[derive(Debug, Clone, Copy)]
struct InStrip {
    /// Its place among its screen's workspaces.
    index: usize,
    /// Which of its screen's desktops it is, from zero; none for one made
    /// for windows, which comes after the desktop it was made from.
    desktop: Option<usize>,
    /// Whether its screen is showing it.
    shown: bool,
    /// What it is known by.
    id: WorkspaceId,
}

/// The desktop each of `places` is, or comes after, as a desktop's
/// workspaces made for windows do.
fn groups(places: &[InStrip]) -> Vec<usize> {
    let mut desktops = 0_usize;
    let each = places.iter().map(|place| {
        desktops += usize::from(place.desktop.is_some());
        desktops.saturating_sub(1)
    });
    each.collect()
}

/// The place of each workspace in the strip, each in the group of the
/// desktop `groups` says, the group of desktop `from` taken out and put at
/// `to`, the others closing up and moving aside, each group's workspaces
/// staying together in their order.
fn regrouped(groups: &[usize], from: usize, to: usize) -> Vec<usize> {
    let count = groups.last().map_or(0, |last| last + 1);
    let moved = shuffled(count, from, to);
    let mut order: Vec<usize> = (0..groups.len()).collect();
    order.sort_by_key(|at| moved.get(groups[*at]).copied());
    let mut places = vec![0; groups.len()];
    for (place, at) in order.into_iter().enumerate() {
        places[at] = place;
    }
    places
}

/// A rectangle of the desktop model, as near `exact` as whole units go.
fn rounded((left, top, wide, tall): Exact) -> Rect {
    let size = |length: f64| whole(length).max(0).cast_unsigned();
    Rect::new(
        DomainPoint::new(whole(left), whole(top)),
        omorfos_core::geometry::Size::new(size(wide), size(tall)),
    )
}

/// A window pressed in the overview, and the pointer since: where it went
/// down and where it is, and whether it has gone far enough to carry the
/// window rather than choose it.
#[derive(Debug, Clone, Copy)]
struct Carry {
    window: WindowId,
    from: DomainPoint,
    at: DomainPoint,
    carried: bool,
    /// When it began to be carried, and so to shrink.
    since: Duration,
}

/// How large a window carried gets, against a workspace in the strip, so
/// that what it is to be let go on can be seen past it.
const CARRIED: f64 = 0.8;
/// How much of a window carried is seen, once it has shrunk.
const CARRIED_SEEN: f32 = 0.7;

/// Where a window carried is drawn, `now` where it would be but for being
/// carried, shrunk `share` of the way to `CARRIED` of a workspace in the
/// strip, `tile`, about the point of it the pointer took it by, `from`,
/// which goes with the pointer, `at`.
fn shrunk(now: Exact, (from, at): (DomainPoint, DomainPoint), tile: Exact, share: f32) -> Exact {
    let (left, top, wide, tall) = now;
    let small = (CARRIED * tile.2 / wide.max(1.0)).min(CARRIED * tile.3 / tall.max(1.0));
    let scale = (small.min(1.0) - 1.0).mul_add(f64::from(share), 1.0);
    // The point it was taken by, as a share of it across and down.
    let across = ((f64::from(from.x) - left) / wide.max(1.0)).clamp(0.0, 1.0);
    let down = ((f64::from(from.y) - top) / tall.max(1.0)).clamp(0.0, 1.0);
    let (wide, tall) = (wide * scale, tall * scale);
    (
        across.mul_add(-wide, f64::from(at.x)),
        down.mul_add(-tall, f64::from(at.y)),
        wide,
        tall,
    )
}

/// Which of a private window's blanks one is: on which workspace in the
/// strip, by its place there, or none for where it is laid out itself.
type Blank = (Option<usize>, WindowId);

/// The overview while it is open.
#[derive(Debug)]
struct Looking {
    /// The screen it is on, as it was when it opened.
    screen: Rect,
    /// Which of the desktop's screens that is.
    output: usize,
    /// The program whose windows alone it shows, by its application, or
    /// none for every window of the workspace.
    program: Option<String>,
    /// When it was opened, by the compositor's clock.
    opened: Duration,
    /// How open it is on its way to being: from how open, to how open,
    /// since when. From none to all as it opens, back to none as it
    /// closes, and on from where the fingers let it go.
    way: (f32, f32, Duration),
    /// Fingers on the touchpad carrying it open or closed, while they are.
    held: Option<Held>,
    /// When each window came into it, and so began to glide to its place:
    /// as it opened, or as its workspace was gone to.
    entered: Vec<(WindowId, Duration)>,
    /// The workspace in the strip under the pointer, by its place there.
    hovered: Option<usize>,
    /// The window picked, by the pointer or the arrows, which has a button
    /// to close it.
    picked: Option<WindowId>,
    /// Whether it is closing.
    closing: bool,
    /// The window to be gone to once it has closed.
    chosen: Option<WindowId>,
    /// The border and title of the window picked, kept until they would
    /// be painted differently.
    painted: Option<Drawn>,
    /// How much there is to see of each button that closes, which comes
    /// while it can be pressed and goes once it cannot.
    closes: Vec<(Closing, f32)>,
}

/// What the overview draws besides the windows, and what it was painted
/// from.
#[derive(Debug)]
struct Drawn {
    config: Arc<Config>,
    scale: Scale,
    /// How large each workspace in the strip is.
    strip: (u32, u32),
    /// The border of a workspace in the strip: as it is, shown, under the
    /// pointer, and both.
    rings: [Painted; 4],
    /// The button that makes a new workspace: as it is, and under the
    /// pointer.
    adds: [Painted; 2],
    /// The button that closes a window or a workspace: as it is, and on
    /// the window picked, `thumbnail:checked`.
    close: [Painted; 2],
    /// The border and title of the window picked, if there is one.
    picked: Option<Picked>,
}

/// What a press in the overview is on, acted on as it is let go there
/// (ADR 113).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Target {
    /// A button that closes something.
    Close(Closing),
    /// The button after the strip, that makes a new workspace.
    Add,
    /// A workspace in the strip.
    Strip(WorkspaceId),
    /// A window, or nothing, which closes the overview.
    Elsewhere(Option<WindowId>),
}

/// What a button in the overview closes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum Closing {
    /// A window, as its titlebar's button would.
    Window(WindowId),
    /// A desktop, by what it is known by, its windows given to the one
    /// beside it.
    Workspace(WorkspaceId),
}

/// Where the button that closes what is at `place` in the overview, or
/// "About", is: in the middle of its top corner on `side`, the side a
/// titlebar's buttons stand.
pub(crate) fn close_of(place: Rect, side: ButtonSide) -> Rect {
    let wide = paint::OVERVIEW_CLOSE;
    let half = (wide / 2).cast_signed();
    let x = match side {
        ButtonSide::Left => place.origin.x,
        ButtonSide::Right => place.origin.x + place.size.width.cast_signed(),
    };
    Rect::new(
        DomainPoint::new(x - half, place.origin.y - half),
        omorfos_core::geometry::Size::new(wide, wide),
    )
}

/// The glass under the button that closes what is at `place`, round, as
/// the theme makes a menu glass, `key` telling it from others, put in at
/// `at` among what is drawn, what is behind it beginning there, as
/// see-through as `opacity` says.
pub(crate) fn close_glass(
    theme: &omorfos_config::Theme,
    (place, side, view): (Rect, ButtonSide, View),
    (key, at): (u64, usize),
    opacity: f32,
) -> Option<Pane> {
    let mut style = theme.style(Part::Menu, States::NONE);
    style.radius = paint::OVERVIEW_CLOSE / 2;
    let area = crate::compositor::logical(close_of(place, side));
    Pane::of(&style, (area, view), (key, at, at), opacity)
}

/// What tells the button that closes `closing` from others that fade, and
/// its glass from other glass.
fn close_key(closing: Closing) -> u64 {
    glass::key(&("the overview's close button", closing))
}

/// Where the button that closes what is at `place` is drawn, and how
/// large, on `side`.
fn button(place: Rect, side: ButtonSide) -> (Point<f64, Logical>, Size<i32, Logical>) {
    let at = close_of(place, side);
    let corner = Point::from((f64::from(at.origin.x), f64::from(at.origin.y)));
    (
        corner,
        Size::from((at.size.width.cast_signed(), at.size.height.cast_signed())),
    )
}

/// The border and title of the window picked, and what they were painted
/// from.
#[derive(Debug)]
struct Picked {
    window: WindowId,
    title: String,
    size: (u32, u32),
    ring: Painted,
    label: Painted,
}

/// A window in the overview: where it is drawn now, how much of it is
/// seen, and where it goes once it has glided there.
#[derive(Debug, Clone, Copy)]
struct Card {
    window: WindowId,
    now: Exact,
    seen: f32,
    place: Rect,
}

/// How the overview is laid out on `screen`.
fn metrics(screen: Rect) -> OverviewMetrics {
    let strip = f64::from(screen.size.height) * STRIP;
    OverviewMetrics {
        strip: whole(strip).max(0).cast_unsigned(),
        gap: GAP,
        margin: MARGIN,
    }
}

/// How far a glide that began at `began` has got by `clock`, from 0 to 1,
/// easing in and out.
fn glided(began: Duration, clock: Duration) -> f32 {
    let share = clock.saturating_sub(began).as_secs_f32() / GLIDE.as_secs_f32();
    Easing::EaseInOut.at(share.min(1.0))
}

/// `from` and `to` mixed, `share` of the way from one to the other.
fn between(from: Exact, to: Exact, share: f32) -> Exact {
    let share = f64::from(share);
    let mix = |from: f64, to: f64| (to - from).mul_add(share, from);
    (
        mix(from.0, to.0),
        mix(from.1, to.1),
        mix(from.2, to.2),
        mix(from.3, to.3),
    )
}

/// A rectangle of the desktop model, worked out in fractions.
fn exact(rect: Rect) -> Exact {
    (
        f64::from(rect.origin.x),
        f64::from(rect.origin.y),
        f64::from(rect.size.width),
        f64::from(rect.size.height),
    )
}

impl Overview {
    /// Closes the overview at once, choosing nothing.
    pub(crate) fn close(&mut self) {
        self.open = None;
    }
}

/// Fingers carrying the overview open or closed.
#[derive(Debug, Clone, Copy)]
struct Held {
    /// How open it was as they began.
    from: f32,
    /// How far they have gone toward opening it since, up the touchpad
    /// for the whole overview and down it for a program's windows.
    moved: f64,
    /// How fast, open being more.
    fingers: Fingers,
    /// Whether what is shown follows them, as it does unless motion is to
    /// be reduced.
    carried: bool,
    /// Whether fingers going up the touchpad open it: the whole overview,
    /// where down opens a program's windows.
    up: bool,
}

impl Held {
    /// How open the fingers have taken it.
    fn reached(&self) -> f32 {
        let reached = self.moved.mul_add(1.0 / REACH, f64::from(self.from));
        #[expect(
            clippy::cast_possible_truncation,
            reason = "a share from 0 to 1 by the clamp"
        )]
        let reached = reached.clamp(0.0, 1.0) as f32;
        reached
    }

    /// How open it is shown: as far as the fingers have taken it, or, with
    /// motion reduced, as it was as they began.
    fn shown(&self) -> f32 {
        if self.carried {
            self.reached()
        } else {
            self.from
        }
    }
}

impl Looking {
    /// How much there is to see of the button that closes `closing`.
    fn close_seen(&self, closing: Closing) -> f32 {
        let found = self.closes.iter().find(|(each, _)| *each == closing);
        found.map_or(0.0, |(_, seen)| *seen)
    }

    /// How open it is at `clock`: none as it opens, all of it once open,
    /// and none again once it has closed; or as far as the fingers have
    /// taken it.
    fn open(&self, clock: Duration) -> f32 {
        let (from, to, began) = self.way;
        let going = (to - from).mul_add(glided(began, clock), from);
        self.held.map_or(going, |held| held.shown())
    }

    /// How far `window` has got to its place at `clock`: as far as the
    /// overview is open, or, for one that came in once it was, as far too
    /// as its own glide in has got.
    fn arrived(&self, window: WindowId, clock: Duration) -> f32 {
        let entered = self.entered.iter().find(|(entered, _)| *entered == window);
        let entered = entered.map_or(clock, |(_, at)| *at);
        let coming = if entered > self.opened {
            glided(entered, clock)
        } else {
            1.0
        };
        coming * self.open(clock)
    }

    /// Whether anything of it is on its way, and to be drawn again a frame
    /// on: fingers carry it, or it glides.
    fn moving(&self, clock: Duration) -> bool {
        let entered = self.entered.iter().map(|(_, at)| *at);
        let latest = entered.fold(self.way.2, Duration::max);
        self.held.is_some() || clock < latest + GLIDE
    }

    /// Closes it from as open as it is at `clock`, going to `chosen` once
    /// it has; unless it is closing already.
    fn close(&mut self, clock: Duration, chosen: Option<WindowId>) {
        if !self.closing {
            self.way = (self.open(clock), 0.0, clock);
            self.closing = true;
            self.chosen = chosen;
            self.held = None;
        }
    }

    /// Whether it is open the whole way at `clock`, and nothing carries it:
    /// as its buttons that close things are shown.
    fn still(&self, clock: Duration) -> bool {
        !self.closing && self.held.is_none() && self.open(clock) >= 1.0
    }

    /// Whether it has closed by `clock`.
    fn closed(&self, clock: Duration) -> bool {
        self.closing && self.held.is_none() && clock >= self.way.2 + GLIDE
    }
}

impl Compositor {
    /// Opens the overview on the screen the pointer is on, or closes it
    /// where it was.
    pub(crate) fn toggle_overview(&mut self) {
        let clock = self.clock();
        if let Some(looking) = self.cards.overview.open.as_mut() {
            looking.close(clock, None);
            return;
        }
        self.open_overview(None, None);
    }

    /// Opens the overview with the windows of the focused window's program
    /// alone, on the screen the pointer is on, or closes the overview
    /// where it was, whichever windows it shows. With no window focused
    /// there is no program to show.
    pub(crate) fn toggle_program_windows(&mut self) {
        let clock = self.clock();
        if let Some(looking) = self.cards.overview.open.as_mut() {
            looking.close(clock, None);
            return;
        }
        let focused = self.desktop.focused();
        let window = focused.and_then(|id| self.desktop.window(id));
        if let Some(program) = window.map(|window| window.app_id.clone()) {
            self.open_overview(None, Some(program));
        }
    }

    /// Opens the overview on the screen the pointer is on, gliding open,
    /// or carried open by `fingers` on the touchpad, with the windows of
    /// `program` alone if one is given.
    fn open_overview(&mut self, fingers: Option<Held>, program: Option<String>) {
        let clock = self.clock();
        self.close_switcher(false);
        let head = self.pointer_head();
        let screen = head.map_or_default(|head| domain(head.area()));
        let output = head.map(|head| head.output.clone());
        let output = self
            .heads
            .iter()
            .position(|head| Some(&head.output) == output.as_ref());
        let output = output.unwrap_or_default();
        let picked = self.desktop.focused();
        // Those there as it opens come in as it does.
        let windows = self.overview_windows(output, program.as_deref());
        let windows = windows.into_iter();
        let entered = windows.map(|(window, _, _)| (window, clock)).collect();
        // Nothing carried from an overview before, closed while it was,
        // nor gliding back.
        self.cards.overview.carrying = None;
        self.cards.overview.returning = None;
        self.cards.overview.lifting = None;
        self.cards.overview.sliding.clear();
        self.cards.overview.open = Some(Looking {
            screen,
            output,
            program,
            opened: clock,
            way: (0.0, 1.0, clock),
            held: fingers,
            entered,
            hovered: None,
            picked,
            closing: false,
            chosen: None,
            painted: None,
            closes: Vec::new(),
        });
    }

    /// Where the overview shows each window once it has glided there, in
    /// the order they are walked, and the one picked; nothing while it is
    /// closed.
    #[must_use]
    pub fn overview_layout(&self) -> Option<Overviewed> {
        let looking = self.cards.overview.open.as_ref()?;
        let cards = self.cards(looking, self.clock());
        let strip = self.strip(looking);
        Some(Overviewed {
            windows: cards.iter().map(|card| (card.window, card.place)).collect(),
            picked: looking.picked,
            workspaces: strip
                .iter()
                .map(|(rect, place)| (*rect, place.shown))
                .collect(),
            hovered: looking.hovered,
            add: self.adder(looking),
        })
    }

    /// Whether the overview is open, or still closing.
    pub(crate) const fn overview_open(&self) -> bool {
        self.cards.overview.open.is_some()
    }

    /// Where the screen the overview is open on is, while it is open.
    pub(crate) fn overview_screen(&self) -> Option<Rect> {
        self.cards
            .overview
            .open
            .as_ref()
            .map(|looking| looking.screen)
    }

    /// Whether the overview is on its way open or closed, and to be drawn
    /// again a frame on.
    pub(crate) fn overview_moving(&self) -> bool {
        let clock = self.clock();
        let looking = self.cards.overview.open.as_ref();
        // A window carried while it shrinks, and one let go while it glides
        // back, are on their way too.
        let overview = &self.cards.overview;
        let carried = overview.carrying.filter(|carry| carry.carried);
        let shrinking = carried.is_some_and(|carry| clock < carry.since + GLIDE);
        let returning = overview
            .returning
            .is_some_and(|(_, _, since)| clock < since + GLIDE);
        // And a workspace carried along the strip while it grows, and those
        // gliding to their places in it.
        let growing = overview
            .lifting
            .is_some_and(|lift| lift.carried && clock < lift.since + GLIDE);
        let sliding = overview.sliding.iter();
        let sliding = sliding
            .into_iter()
            .any(|(_, _, since)| clock < *since + GLIDE);
        let strip = growing || sliding;
        looking.is_some_and(|looking| looking.moving(clock) || shrinking || returning || strip)
    }

    /// Whether a window whose frame is `outer` is on the screen the
    /// overview is on, and is not drawn there while it is open.
    pub(crate) fn hidden_by_overview(&self, outer: Rect) -> bool {
        let looking = self.cards.overview.open.as_ref();
        looking.is_some_and(|looking| on_screen(outer, looking.screen))
    }

    /// The windows of the workspace shown on the overview's screen, or of
    /// `program` alone among them, each with where it is now on the
    /// screen, or, if it is minimized, where it would be, and whether it
    /// is on the screen to glide from.
    fn overview_windows(
        &self,
        output: usize,
        program: Option<&str>,
    ) -> Vec<(WindowId, Rect, bool)> {
        let shown = self.desktop.shown_workspaces().nth(output);
        let listed = self.desktop.windows().filter(|listed| {
            listed.output == output
                && Some(listed.workspace) == shown
                && listed.shown
                && program.is_none_or(|program| listed.window.app_id == program)
        });
        let windows = listed.filter_map(|listed| {
            let id = listed.window.id;
            let on = self.scene.iter().find(|shown| shown.id == id);
            let on = on.zip(self.mapped(id)).map(|(shown, mapped)| {
                let size = surfaces::proper(&mapped.window).size;
                let origin = DomainPoint::new(shown.origin.x, shown.origin.y);
                let size = omorfos_core::geometry::Size::new(
                    size.w.max(1).cast_unsigned(),
                    size.h.max(1).cast_unsigned(),
                );
                Rect::new(origin, size)
            });
            let away = || self.desktop.frame_of(id).map(|frame| frame.geometry);
            on.map(|rect| (id, rect, true))
                .or_else(|| away().map(|rect| (id, rect, false)))
        });
        windows.collect()
    }

    /// The workspaces of screen `output`, in order, as its strip has them:
    /// each desktop, and after it those made from it for windows.
    fn strip_places(&self, output: usize) -> Vec<InStrip> {
        let places = self
            .desktop
            .workspaces()
            .filter(|place| place.output == output);
        let places = places.map(|place| InStrip {
            index: place.index,
            desktop: place.desktop,
            shown: place.shown,
            id: place.id,
        });
        places.collect()
    }

    /// How many desktops screen `output` has in its strip.
    fn strip_desktops(&self, output: usize) -> usize {
        let places = self.strip_places(output).into_iter();
        places.filter(|place| place.desktop.is_some()).count()
    }

    /// Each workspace in the overview's strip, and where it is shown.
    ///
    /// While a desktop is carried along it, each is where it would be were
    /// that let go where the pointer is, the workspaces made from it for
    /// windows going with it, and the one carried with the pointer, a
    /// little larger; each glides to where it is to be from where it was
    /// drawn as that last changed, or is there at once with motion reduced
    /// (ADR 121).
    fn strip(&self, looking: &Looking) -> Vec<(Rect, InStrip)> {
        let places = self.strip_places(looking.output);
        let groups = groups(&places);
        let slots = self.strip_slots(looking);
        let clock = self.clock();
        let still = self.config().general.appearance.reduce_motion;
        let overview = &self.cards.overview;
        let lift = overview.lifting.filter(|lift| lift.carried);
        let from = lift.and_then(|lift| {
            let lifted = |place: &InStrip| place.id == lift.workspace;
            places.iter().position(lifted).map(|from| (lift, from))
        });
        let order = match from {
            Some((lift, from)) => {
                let to = self.landing_in(looking, lift.at);
                let to = to.unwrap_or(groups[from]);
                regrouped(&groups, groups[from], to)
            }
            None => (0..places.len()).collect(),
        };
        let growing = |since: Duration| if still { 1.0 } else { glided(since, clock) };
        let strip = places.into_iter().zip(order).enumerate();
        let strip = strip.map(|(at, (in_strip, place))| {
            let id = in_strip.id;
            let mut to = exact(slots[place]);
            if let Some((lift, _)) = from.filter(|(_, from)| *from == at) {
                to = lifted(exact(slots[at]), (lift.from, lift.at), growing(lift.since));
            }
            let sliding = overview.sliding.iter().filter(|_| !still);
            let mut sliding = sliding;
            let sliding = sliding.find(|(slid, ..)| *slid == id);
            let now = sliding.map_or(to, |(_, was, since)| {
                between(*was, to, glided(*since, clock))
            });
            (rounded(now), in_strip)
        });
        strip.collect()
    }

    /// Where each place of the strip is, those of the desktops and after
    /// them the button that makes another, as the overview lays them out.
    fn strip_slots(&self, looking: &Looking) -> Vec<Rect> {
        let tiles = self.strip_tiles(looking);
        overview(looking.screen, &[], tiles, metrics(looking.screen)).workspaces
    }

    /// Has each workspace of the strip glide from where it is drawn now to
    /// wherever its place is next, as its place changes.
    fn slide_strip(&mut self) {
        let clock = self.clock();
        let looking = self.cards.overview.open.as_ref();
        let sliding = looking.into_iter().flat_map(|looking| {
            let drawn = self.strip(looking).into_iter();
            drawn.map(move |(rect, place)| (place.id, exact(rect), clock))
        });
        let sliding: Vec<(WorkspaceId, Exact, Duration)> = sliding.collect();
        self.cards.overview.sliding = sliding;
    }

    /// How many places the strip has: one for each workspace, and one
    /// after them for the button that makes a new one, while one can be
    /// made.
    fn strip_tiles(&self, looking: &Looking) -> usize {
        let workspaces = self.strip_places(looking.output).len();
        workspaces + usize::from(self.desktop.makes_another(looking.output))
    }

    /// Where the button after the strip that makes a new workspace is, while
    /// one can be made: not while the last is empty, which a new one would
    /// be beside.
    fn adder(&self, looking: &Looking) -> Option<Rect> {
        let adding = self.desktop.makes_another(looking.output);
        let layout = overview(
            looking.screen,
            &[],
            self.strip_tiles(looking),
            metrics(looking.screen),
        );
        layout.workspaces.last().copied().filter(|_| adding)
    }

    /// Each window in the overview, as it is drawn at `clock`, in the order
    /// they are read and walked.
    fn cards(&self, looking: &Looking, clock: Duration) -> Vec<Card> {
        let windows = self.overview_windows(looking.output, looking.program.as_deref());
        let places: Vec<(WindowId, Rect)> =
            windows.iter().map(|(id, rect, _)| (*id, *rect)).collect();
        let tiles = self.strip_tiles(looking);
        let layout = overview(looking.screen, &places, tiles, metrics(looking.screen));
        let still = self.config().general.appearance.reduce_motion;
        let carried = self.cards.overview.carrying.filter(|carry| carry.carried);
        // A workspace in the strip, which a window carried shrinks to less
        // than; and as far as it has shrunk, at once with motion reduced.
        let tile = layout
            .workspaces
            .first()
            .map_or((1.0, 1.0, 1.0, 1.0), |rect| exact(*rect));
        let shrinking = |since: Duration| if still { 1.0 } else { glided(since, clock) };
        let returning = self.cards.overview.returning;
        let cards = layout.windows.into_iter().map(|(window, place)| {
            let arrived = looking.arrived(window, clock);
            let from = windows
                .iter()
                .find(|(id, _, on)| *id == window && *on && !still);
            let to = exact(place);
            let (now, seen) = from.map_or((to, arrived), |(_, from, _)| {
                (between(exact(*from), to, arrived), 1.0)
            });
            // The one carried goes with the pointer, shrinking about it and
            // fading, so that what it is let go on can be seen past it; its
            // place is where it would be at its size.
            let carry = carried.filter(|carry| carry.window == window);
            if let Some(carry) = carry {
                let share = shrinking(carry.since);
                let (dx, dy) = (carry.at.x - carry.from.x, carry.at.y - carry.from.y);
                let seen = seen * (CARRIED_SEEN - 1.0).mul_add(share, 1.0);
                return Card {
                    window,
                    now: shrunk(now, (carry.from, carry.at), tile, share),
                    seen,
                    place: Rect::new(place.origin.offset(dx, dy), place.size),
                };
            }
            // One let go where nothing is glides back from where it was.
            let back = returning.filter(|(back, _, _)| *back == window);
            let back = back.map(|(_, from, since)| (from, shrinking(since)));
            let (now, seen) = back.map_or((now, seen), |(from, share)| {
                let fade = (1.0 - CARRIED_SEEN).mul_add(share, CARRIED_SEEN);
                (between(from, now, share), seen * fade)
            });
            Card {
                window,
                now,
                seen,
                place,
            }
        });
        cards.collect()
    }

    /// Closes the overview once it has finished closing, and goes to the
    /// window chosen; and closes it while the session is locked, or a
    /// prompt asks for a secret over it.
    pub(crate) fn settle_overview(&mut self) {
        if self.is_locked() || self.sealed().is_some() {
            self.cards.overview.open = None;
        }
        let clock = self.clock();
        let looking = self.cards.overview.open.as_ref();
        let closed = looking.filter(|looking| looking.closed(clock));
        if let Some(chosen) = closed.map(|looking| looking.chosen) {
            self.cards.overview.open = None;
            if let Some(window) = chosen {
                self.desktop.activate(window);
            }
        }
    }

    /// Closes the overview, going to `chosen` once it has.
    fn close_overview(&mut self, chosen: Option<WindowId>) {
        // A press held as it closes acts on nothing when it is next open.
        self.cards.overview.pressing.forget();
        let clock = self.clock();
        let looking = self.cards.overview.open.iter_mut();
        looking.for_each(|looking| looking.close(clock, chosen));
    }

    /// Takes a key pressed while the overview is open: Escape closes it,
    /// Enter goes to the window picked, and the arrows walk the windows.
    /// Returns whether the key was the overview's; any other is left to
    /// bindings, Alt+Tab among them.
    pub(crate) fn overview_key(&mut self, keysym: Keysym) -> bool {
        // Taken out while it is steered, and put back.
        let Some(mut looking) = self.cards.overview.open.take() else {
            return false;
        };
        let clock = self.clock();
        let cards = self.cards(&looking, clock);
        let at = cards
            .iter()
            .position(|card| Some(card.window) == looking.picked);
        let count = cards.len().max(1);
        let walk = |by: usize| {
            let at = at.map_or(0, |at| (at + by) % count);
            cards.get(at).map(|card| card.window)
        };
        let carried = self.cards.overview.lifting.filter(|lift| lift.carried);
        let ours = match keysym {
            // A workspace carried along the strip goes back, and the
            // overview stays.
            Keysym::Escape if carried.is_some() => {
                self.cards.overview.open = Some(looking);
                self.slide_strip();
                self.cards.overview.lifting = None;
                return true;
            }
            Keysym::Escape => {
                looking.close(clock, None);
                true
            }
            Keysym::Return | Keysym::KP_Enter => {
                let picked = looking.picked;
                looking.close(clock, picked);
                true
            }
            Keysym::Right | Keysym::Down => {
                looking.picked = walk(1).or(looking.picked);
                true
            }
            Keysym::Left | Keysym::Up => {
                looking.picked = walk(count - 1).or(looking.picked);
                true
            }
            _ => false,
        };
        self.cards.overview.open = Some(looking);
        ours
    }

    /// The window in the overview at `at`, if one is there.
    fn overview_under(&self, at: DomainPoint) -> Option<WindowId> {
        let looking = self.cards.overview.open.as_ref()?;
        let cards = self.cards(looking, self.clock());
        let under = cards.iter().find(|card| card.place.contains(at));
        under.map(|card| card.window)
    }

    /// The workspace in the overview's strip at `at`, if one is there, and
    /// its place in the strip.
    fn overview_strip_under(&self, at: DomainPoint) -> Option<(usize, InStrip)> {
        let looking = self.cards.overview.open.as_ref()?;
        let strip = self.strip(looking).into_iter().enumerate();
        let mut under = strip.filter(|(_, (rect, _))| rect.contains(at));
        under.next().map(|(place, (_, in_strip))| (place, in_strip))
    }

    /// The button that makes a new workspace, by its place after the strip,
    /// if it is at `at`.
    fn overview_adder_under(&self, at: DomainPoint) -> Option<usize> {
        let looking = self.cards.overview.open.as_ref()?;
        let place = self.strip_places(looking.output).len();
        self.adder(looking)
            .filter(|add| add.contains(at))
            .map(|_| place)
    }

    /// Takes the pointer moving to `at`: while the overview is open, the
    /// window under it is picked, and the workspace under it is lit.
    /// Returns whether the overview is open, and so has the pointer.
    pub(crate) fn overview_motion(&mut self, at: DomainPoint) -> bool {
        // On a button that closes something, what it closes is still the
        // one under the pointer, though the button reaches past it.
        let target = self.overview_target(at);
        self.cards.overview.pressing.moved(Some(target));
        // Gone far enough from where it was pressed, the window is carried,
        // and letting go no longer chooses it.
        let clock = self.clock();
        if let Some(carry) = self.cards.overview.carrying.as_mut() {
            carry.at = at;
            let far = (at.x - carry.from.x).abs().max((at.y - carry.from.y).abs());
            if !carry.carried && far >= crate::compositor::MENU_DRAG {
                carry.carried = true;
                carry.since = clock;
                self.cards.overview.pressing.forget();
            }
        }
        self.lift_to(at);
        let closing = self.overview_close_under(at);
        let under = self.overview_under(at);
        // Nothing is lit under a workspace carried along the strip.
        let lifted = self.cards.overview.lifting.is_some_and(|lift| lift.carried);
        let strip = self.overview_strip_under(at).map(|(place, _)| place);
        let strip = strip.filter(|_| !lifted);
        let adding = self.overview_adder_under(at).filter(|_| !lifted);
        let Some(looking) = self.cards.overview.open.as_mut() else {
            return false;
        };
        let (under, strip) = match closing {
            Some(Closing::Window(window)) => (Some(window), strip.or(adding)),
            Some(Closing::Workspace(_)) => (under, looking.hovered),
            None => (under, strip.or(adding)),
        };
        // Nor a window picked under it, as letting go there does nothing
        // to the window (#268).
        let under = under.filter(|_| !lifted);
        looking.picked = under.or(looking.picked);
        looking.hovered = strip;
        true
    }

    /// Takes the pointer moving to `at` while a workspace of the strip is
    /// pressed: gone far enough from where it was pressed, it is carried,
    /// and letting go no longer goes to it; carried, the others glide aside
    /// as where it would go changes.
    fn lift_to(&mut self, at: DomainPoint) {
        let clock = self.clock();
        let Some(mut lift) = self.cards.overview.lifting else {
            return;
        };
        let far = (at.x - lift.from.x).abs().max((at.y - lift.from.y).abs());
        if !lift.carried && far >= crate::compositor::MENU_DRAG {
            // A desktop alone is carried, those made from it for windows
            // going with it (ADR 121).
            lift.carried = lift.desktop;
            lift.since = clock;
            self.cards.overview.pressing.forget();
        }
        let looking = self.cards.overview.open.as_ref();
        let landings = looking.map(|looking| {
            let landing = |at| self.landing_in(looking, at);
            (landing(lift.at), landing(at))
        });
        if lift.carried && landings.is_some_and(|(before, after)| before != after) {
            self.slide_strip();
        }
        lift.at = at;
        self.cards.overview.lifting = Some(lift);
    }

    /// Which desktop a desktop carried along the strip of `looking` would
    /// take the place of were it let go at `at`: that of the workspace
    /// whose place is nearest, as [`landing`] finds it, or of the desktop
    /// it was made from.
    fn landing_in(&self, looking: &Looking, at: DomainPoint) -> Option<usize> {
        let places = self.strip_places(looking.output);
        let slots = self.strip_slots(looking);
        let landed = landing(&slots[..places.len().min(slots.len())], at)?;
        groups(&places).get(landed).copied()
    }

    /// The button that closes something under `at`, if one is there: on
    /// the window picked, or on the workspace in the strip under the
    /// pointer while there are others, and while the overview is open the
    /// whole way and nothing carries it.
    fn overview_close_under(&self, at: DomainPoint) -> Option<Closing> {
        let looking = self.cards.overview.open.as_ref()?;
        let clock = self.clock();
        let still = looking.still(clock);
        let cards = self.cards(looking, clock);
        let pointed = cards.iter().filter(|_| still);
        let window = pointed.filter(|card| Some(card.window) == looking.picked);
        let side = self.config().general.appearance.buttons;
        let window = window.filter(|card| close_of(card.place, side).contains(at));
        let window = window.map(|card| Closing::Window(card.window)).next();
        let others = self.strip_desktops(looking.output) > 1;
        let strip = self.strip(looking).into_iter().enumerate();
        let strip = strip.filter(|(place, _)| still && others && looking.hovered == Some(*place));
        // A desktop alone: the windows of a workspace made for them leave
        // it as they leave full screen or their parts.
        let strip = strip.filter(|(_, (_, place))| place.desktop.is_some());
        let mut workspace = strip.filter(|(_, (rect, _))| close_of(*rect, side).contains(at));
        let workspace = workspace.next();
        window.or(workspace.map(|(_, (_, place))| Closing::Workspace(place.id)))
    }

    /// What a press at `at` is on while the overview is open.
    fn overview_target(&self, at: DomainPoint) -> Target {
        if let Some(closing) = self.overview_close_under(at) {
            return Target::Close(closing);
        }
        if self.overview_adder_under(at).is_some() {
            return Target::Add;
        }
        let strip = self.overview_strip_under(at);
        strip.map_or_else(
            || Target::Elsewhere(self.overview_under(at)),
            |(_, place)| Target::Strip(place.id),
        )
    }

    /// Takes the pointer's button going down or up at `at` while the
    /// overview is open: what it went down on acts as it is let go on it
    /// (ADR 113). On the button after the strip it makes a new workspace
    /// and goes to it; on a workspace in the strip it goes to it, and
    /// shows its windows; on a window it goes to it; anywhere else it
    /// closes the overview.
    pub(crate) fn overview_press(&mut self, at: DomainPoint, pressed: bool) {
        let target = self.overview_target(at);
        if pressed {
            self.cards.overview.pressing.press(Some(target));
            let window = match target {
                Target::Elsewhere(window) => window,
                _ => None,
            };
            let since = self.clock();
            self.cards.overview.carrying = window.map(|window| Carry {
                window,
                from: at,
                at,
                carried: false,
                since,
            });
            let workspace = match target {
                Target::Strip(workspace) => Some(workspace),
                _ => None,
            };
            let looking = self.cards.overview.open.as_ref().into_iter();
            let mut places = looking.flat_map(|looking| self.strip_places(looking.output));
            let pressed = places.find(|place| Some(place.id) == workspace);
            self.cards.overview.lifting = pressed.map(|place| Lift {
                workspace: place.id,
                desktop: place.desktop.is_some(),
                from: at,
                at,
                carried: false,
                since,
            });
            return;
        }
        // A workspace carried along the strip is put where it is let go, or
        // goes back off it.
        let lifted = self.cards.overview.lifting.filter(|lift| lift.carried);
        if let Some(lift) = lifted {
            let looking = self.cards.overview.open.as_ref();
            let to = looking.and_then(|looking| self.landing_in(looking, lift.at));
            self.slide_strip();
            self.cards.overview.lifting = None;
            if let Some(to) = to {
                self.desktop.put_workspace(lift.workspace, to);
            }
            return;
        }
        self.cards.overview.lifting = None;
        // Where the one carried is drawn as it is let go, for it to glide
        // back from if it goes nowhere.
        let clock = self.clock();
        let looking = self.cards.overview.open.as_ref();
        let drawn = looking
            .map(|looking| self.cards(looking, clock))
            .unwrap_or_default();
        let carried = self.cards.overview.carrying.take();
        if let Some(carry) = carried.filter(|carry| carry.carried) {
            let card = drawn.iter().find(|card| card.window == carry.window);
            let left = card.map(|card| (carry.window, card.now, clock));
            self.drop_carried(carry.window, target, left);
            return;
        }
        let Some(target) = self.cards.overview.pressing.release(Some(target)) else {
            return;
        };
        let screen = self
            .cards
            .overview
            .open
            .as_ref()
            .map(|looking| looking.screen);
        match target {
            // A window closed as its titlebar's button would, so that its
            // program may ask first; a workspace's windows given to the one
            // beside it. The overview stays open on what is left.
            Target::Close(Closing::Window(window)) => {
                self.mapped(window)
                    .into_iter()
                    .for_each(|mapped| mapped.role.close());
            }
            Target::Close(Closing::Workspace(workspace)) => {
                self.desktop.turn_to(screen.unwrap_or_default().origin);
                self.desktop.close_desktop(workspace);
            }
            // Made at the end, and gone to, empty, for windows to come.
            Target::Add => {
                self.desktop.turn_to(screen.unwrap_or_default().origin);
                self.desktop.new_workspace();
            }
            // Gone to at once, its windows gliding in from where they are.
            Target::Strip(workspace) => {
                self.desktop.turn_to(screen.unwrap_or_default().origin);
                self.desktop.show_workspace(workspace);
            }
            Target::Elsewhere(under) => self.close_overview(under),
        }
    }

    /// Takes the window carried being let go on `target`: on a workspace
    /// in the strip it goes there, if there is room for it there, on the
    /// button after the strip to a new workspace of its own, and anywhere
    /// else back where it was, gliding from where it was `left`. The
    /// workspace shown does not change, and the overview stays open.
    fn drop_carried(
        &mut self,
        window: WindowId,
        target: Target,
        left: Option<(WindowId, Exact, Duration)>,
    ) {
        // Let go where it is already, as on its own desktop, it goes back
        // there too.
        let was = self.desktop.workspace_of(window);
        match target {
            Target::Strip(workspace) => self.desktop.send_to(window, workspace),
            Target::Add => self.desktop.move_to_new_workspace(window),
            Target::Close(_) | Target::Elsewhere(_) => {}
        }
        // Back where it was, gliding from where it was let go.
        if self.desktop.workspace_of(window) == was {
            self.cards.overview.returning = left;
        }
    }

    /// Paints the border and the title of the window picked again, if
    /// what they show, the theme or the scale changed since.
    /// How much there is to see of each button that closes, as it comes
    /// while it can be pressed, on the window picked and on the workspace
    /// in the strip under the pointer, and goes once it cannot: as a menu
    /// comes and goes.
    fn closes(
        &mut self,
        looking: &Looking,
        cards: &[Card],
        theme: &omorfos_config::Theme,
    ) -> Vec<(Closing, f32)> {
        let still = looking.still(self.clock());
        let others = self.strip_desktops(looking.output) > 1;
        // Not on a window being carried, which is not to be closed in
        // passing.
        let carried = self.cards.overview.carrying.filter(|carry| carry.carried);
        let windows = cards.iter().map(|card| {
            let carried = carried.is_some_and(|carry| carry.window == card.window);
            let wanted = still && looking.picked == Some(card.window) && !carried;
            (Closing::Window(card.window), wanted)
        });
        let strip = self.strip(looking).into_iter().enumerate();
        let workspaces = strip.map(|(at, (_, place))| {
            let desktop = place.desktop.is_some();
            let wanted = still && others && desktop && looking.hovered == Some(at);
            (Closing::Workspace(place.id), wanted)
        });
        let wanted: Vec<(Closing, bool)> = windows.chain(workspaces).collect();
        let motion = &mut self.animation.motion;
        let seen = |(closing, wanted)| {
            let seen = motion.fade(theme, Part::Menu, close_key(closing), wanted);
            (closing, seen)
        };
        wanted.into_iter().map(seen).collect()
    }

    pub(crate) fn repaint_overview(&mut self) {
        let config = Arc::clone(self.store.current());
        // What the buttons that close fade by, as `config` goes into what
        // is painted.
        let theme = Arc::clone(&config);
        let scale = self.pointer_scale();
        let clock = self.clock();
        let Some(mut looking) = self.cards.overview.open.take() else {
            return;
        };
        let backdrop = config.theme.style(Part::OverviewBackdrop, States::NONE);
        let size = (
            looking.screen.size.width.cast_signed(),
            looking.screen.size.height.cast_signed(),
        );
        self.cards
            .overview
            .dim
            .update(size, color(backdrop.ground()));
        let cards = self.cards(&looking, clock);
        // A window comes in now, unless it was already in.
        let had = std::mem::take(&mut looking.entered);
        looking.entered = cards
            .iter()
            .map(|card| {
                let had = had.iter().find(|(window, _)| *window == card.window);
                had.copied().unwrap_or((card.window, clock))
            })
            .collect();
        self.size_solids(&looking, &cards, &config);
        let strip = self.strip(&looking);
        let strip = strip.first().map_or((1, 1), |(rect, _)| {
            (rect.size.width.max(1), rect.size.height.max(1))
        });
        let picked = cards
            .iter()
            .find(|card| Some(card.window) == looking.picked)
            .or_else(|| cards.first());
        let title = |window| {
            let listed = self.desktop.window(window);
            listed
                .map(|listed| listed.title.clone())
                .unwrap_or_default()
        };
        let wanted = picked.map(|card| {
            let size = (card.place.size.width, card.place.size.height);
            (card.window, title(card.window), size)
        });
        let window = wanted.as_ref().map(|(window, _, _)| *window);
        let same = |drawn: &Drawn| {
            let had = drawn.picked.as_ref();
            let had = had.map(|picked| (picked.window, &picked.title, picked.size));
            had == wanted
                .as_ref()
                .map(|(window, title, size)| (*window, title, *size))
                && Arc::ptr_eq(&drawn.config, &config)
                && drawn.scale == scale
                && drawn.strip == strip
        };
        if !looking.painted.as_ref().is_some_and(same) {
            let theme = &config.theme;
            let ring =
                |states| Painted::new(&paint::overview_workspace(theme, strip, states, scale));
            let shown = States::NONE.with(State::Active);
            let rings = [
                ring(States::NONE),
                ring(shown),
                ring(States::NONE.with(State::Hovered)),
                ring(shown.with(State::Hovered)),
            ];
            let add = |hovered| Painted::new(&paint::overview_add(theme, strip, hovered, scale));
            let adds = [add(false), add(true)];
            let close = |states| Painted::new(&paint::overview_close(theme, states, scale));
            let close = [close(States::NONE), close(shown)];
            let text = &mut self.text;
            let picked = wanted.map(|(window, title, size)| {
                let ring = Painted::new(&paint::overview_window(theme, size, scale));
                let tall = paint::overview_title_height(theme);
                let wide = size.0.saturating_sub(2 * INSIDE).max(1);
                let label = paint::overview_title(text, theme, (wide, tall), &title, scale);
                Picked {
                    window,
                    title,
                    size,
                    ring,
                    label: Painted::new(&label),
                }
            });
            looking.painted = Some(Drawn {
                config,
                scale,
                strip,
                rings,
                adds,
                close,
                picked,
            });
        }
        // The one picked is one shown, whatever had focus.
        looking.picked = window;
        looking.closes = self.closes(&looking, &cards, &theme.theme);
        self.cards.overview.open = Some(looking);
    }

    /// Adds the overview, on the screen it is on: over each window's
    /// picture, the border of the one picked and its title, and under them
    /// all the dim and blur of the screen, each as open as the overview is.
    /// A private window is shown as any other on the `screen` itself, to
    /// the user it belongs to; in a picture of the screen, blank or blurred
    /// as its rule says, and without its title.
    pub(crate) fn overview_elements<R>(
        &self,
        renderer: &mut R,
        output: &Output,
        (view, screen): (View, bool),
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let here = self.head(output).map(|head| domain(head.area()));
        let looking = self.cards.overview.open.as_ref();
        let looking = looking.filter(|looking| here == Some(looking.screen));
        let drawn =
            looking.and_then(|looking| looking.painted.as_ref().map(|drawn| (looking, drawn)));
        let Some((looking, drawn)) = drawn else {
            return;
        };
        let clock = self.clock();
        let open = looking.open(clock);
        let cards = self.cards(looking, clock);
        let theme = &drawn.config.theme;
        // As the windows stand on the screen, the topmost first, as the
        // scene has them, and those not on it, as a minimized one, under
        // them; the one gone to, while it closes, over them all, as it is
        // raised once there. So nothing changes places as they glide.
        let carried = self.cards.overview.carrying.filter(|carry| carry.carried);
        let height = |window: WindowId| {
            let carried = carried.is_some_and(|carry| carry.window == window);
            let chosen = looking.closing && looking.chosen == Some(window);
            let on = self.scene.iter().position(|shown| shown.id == window);
            std::cmp::Reverse((carried, chosen, on))
        };
        let mut stacked: Vec<&Card> = cards.iter().collect();
        stacked.sort_by_key(|card| height(card.window));
        // A workspace carried along the strip over everything, the windows
        // among them, wherever the pointer takes it (#268).
        let strip = (output, looking, drawn);
        let pass = (view, open, screen);
        self.strip_elements(renderer, strip, pass, true, (elements, panes));
        // A button to close the window under the pointer, and the workspace
        // in the strip under it while there are others, over them, as much
        // as there is of each to see as it comes and goes.
        for card in stacked {
            let closing = Closing::Window(card.window);
            let seen = looking.close_seen(closing);
            if seen > 0.0 {
                let side = drawn.config.general.appearance.buttons;
                // On the window picked, as its ring is drawn, or going from
                // one that was.
                let picked = drawn.picked.as_ref();
                let picked = picked.is_some_and(|picked| picked.window == card.window);
                let close = &drawn.close[usize::from(picked)];
                let drawn_button = close.stretched(renderer, button(card.place, side), view, seen);
                elements.extend(drawn_button);
                let glass = (close_key(closing), elements.len());
                panes.extend(close_glass(theme, (card.place, side, view), glass, seen));
            }
            // The border and title of the one picked just over it, under
            // whatever stands over it.
            let picked = drawn
                .picked
                .as_ref()
                .filter(|picked| picked.window == card.window);
            if let Some(picked) = picked {
                let titled = screen || !self.desktop.private(card.window);
                let picked = (picked, card, titled);
                picked_elements(renderer, picked, theme, (view, open), elements);
            }
            let blanks = &self.cards.overview.blanks;
            let blank = blanks
                .iter()
                .filter(|_| !screen)
                .find(|(blank, _)| *blank == (None, card.window));
            let solid = blank.map(|(_, blank)| {
                let at = view.pixel(Point::<f64, Logical>::from((card.now.0, card.now.1)));
                let scale = view.scale.factor();
                SolidColorRenderElement::from_buffer(blank, at, scale, card.seen, Kind::Unspecified)
            });
            elements.extend(solid.map(Element::Solid));
            let window = (card.window, card.seen);
            let pass = (view, screen);
            self.picture_elements(renderer, window, card.now, pass, (elements, panes));
        }
        // Showing one program's windows, the others on the screen fade where
        // they stand as it opens, under them all, and back as it closes,
        // rather than go at once.
        if looking.program.is_some() {
            let all = self.overview_windows(looking.output, None).into_iter();
            let mut left: Vec<(WindowId, Rect)> = all
                .filter(|(window, _, on)| *on && !cards.iter().any(|card| card.window == *window))
                .map(|(window, rect, _)| (window, rect))
                .collect();
            left.sort_by_key(|(window, _)| height(*window));
            for (window, rect) in left {
                let fading = (window, 1.0 - open);
                let pass = (view, screen);
                self.picture_elements(renderer, fading, exact(rect), pass, (elements, panes));
            }
        }
        self.strip_elements(renderer, strip, pass, false, (elements, panes));
        // The screen behind, dimmed, and blurred if the theme says so.
        let scale = view.scale.factor();
        let dim = &self.cards.overview.dim;
        let dim = SolidColorRenderElement::from_buffer(dim, (0, 0), scale, open, Kind::Unspecified);
        elements.push(Element::Solid(dim));
        let backdrop = theme.style(Part::OverviewBackdrop, States::NONE);
        let blurred = backdrop.blur > 0 && backdrop.see_through();
        let area = here
            .filter(|_| blurred)
            .map(|screen| view.pixels(crate::compositor::logical(screen)));
        // By the name kept, as Smithay's is a copy each time it is asked.
        let name = self.head(output).map_or("", |head| head.name());
        let key = glass::key(&("the overview's backdrop", name));
        let under = elements.len();
        let blur = area.and_then(|area| {
            Pane::behind(vec![area], (backdrop.blur, view), (key, under, under), open)
        });
        panes.extend(blur);
    }

    /// Adds the overview's strip of workspaces, `looking` as `drawn` has it,
    /// on `output`, as open as `open`: if `carried`, only the one carried
    /// along it, if one is, to be drawn over all else; if not, each other
    /// workspace, the one under the pointer with a button to close it while
    /// there are others, and the overview is open the whole way, and after
    /// them, the button that makes a new one.
    fn strip_elements<R>(
        &self,
        renderer: &mut R,
        (output, looking, drawn): (&Output, &Looking, &Drawn),
        (view, open, screen): (View, f32, bool),
        carried: bool,
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let lift = self.cards.overview.lifting.filter(|lift| lift.carried);
        let lifted = |place: &InStrip| lift.is_some_and(|lift| lift.workspace == place.id);
        let strip = self.strip(looking).into_iter().enumerate();
        let strip = strip.filter(|(_, (_, place))| lifted(place) == carried);
        for (
            at,
            (
                rect,
                InStrip {
                    index, shown, id, ..
                },
            ),
        ) in strip
        {
            let closing = Closing::Workspace(id);
            let seen = looking.close_seen(closing);
            if seen > 0.0 {
                let side = drawn.config.general.appearance.buttons;
                let placed = button(rect, side);
                // A workspace is not a thumbnail, and is in no state of one.
                let close = &drawn.close[0];
                elements.extend(close.stretched(renderer, placed, view, seen));
                let glass = (close_key(closing), elements.len());
                let theme = &drawn.config.theme;
                panes.extend(close_glass(theme, (rect, side, view), glass, seen));
            }
            let place = (at, index, shown, looking.hovered == Some(at));
            let miniature = (output, looking.screen, rect);
            self.miniature_elements(
                renderer,
                (drawn, place, miniature),
                (view, open, screen),
                (elements, panes),
            );
        }
        // After them, the button that makes a new workspace, while one can
        // be made.
        let add = self.adder(looking).filter(|_| !carried);
        let Some(add) = add else {
            return;
        };
        let hovered = looking.hovered == Some(self.strip_places(looking.output).len());
        let add_at =
            Point::<f64, Logical>::from((f64::from(add.origin.x), f64::from(add.origin.y)));
        let size = (add.size.width.cast_signed(), add.size.height.cast_signed());
        let button = drawn
            .adds
            .get(usize::from(hovered))
            .unwrap_or(&drawn.adds[0]);
        elements.extend(button.stretched(renderer, (add_at, size.into()), view, open));
    }

    /// Adds a workspace in the overview's strip, `rect` on `screen`, its
    /// place among `output`'s workspaces `index`, as open as `open`: its
    /// border, lit if it is `shown` or `hovered`, over its windows where
    /// they stand on it, as they are on the screen itself or in pictures of
    /// it as `on_screen` says, over its wallpaper, over the desktop's
    /// colour.
    #[expect(
        clippy::type_complexity,
        reason = "what is drawn, where, and how, each a few things"
    )]
    fn miniature_elements<R>(
        &self,
        renderer: &mut R,
        (drawn, (strip_at, index, shown, hovered), (output, screen, rect)): (
            &Drawn,
            (usize, usize, bool, bool),
            (&Output, Rect, Rect),
        ),
        (view, open, on_screen): (View, f32, bool),
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let place = exact(rect);
        let at = Point::<f64, Logical>::from((place.0, place.1));
        let size = (
            rect.size.width.cast_signed(),
            rect.size.height.cast_signed(),
        );
        let ring = usize::from(shown) + 2 * usize::from(hovered);
        let ring = drawn.rings.get(ring).unwrap_or(&drawn.rings[0]);
        elements.extend(ring.stretched(renderer, (at, size.into()), view, open));
        let factor = place.2 / f64::from(screen.size.width.max(1));
        let blanks = &self.cards.overview.blanks;
        let looking = (output_index(self, output), screen);
        for (window, room) in self.miniature_windows(looking, (index, shown), place) {
            let blank = blanks
                .iter()
                .filter(|_| !on_screen)
                .find(|(blank, _)| *blank == (Some(strip_at), window));
            let solid = blank.map(|(_, blank)| {
                let at = within(room, place);
                let at = view.pixel(Point::<f64, Logical>::from((at.0, at.1)));
                let scale = view.scale.factor();
                SolidColorRenderElement::from_buffer(blank, at, scale, open, Kind::Unspecified)
            });
            elements.extend(solid.map(Element::Solid));
            let (rooms, pass) = ((room, place, strip_at + 1), (view, on_screen));
            self.picture_within(renderer, (window, open), rooms, pass, (elements, panes));
        }
        // Its wallpaper, as the screen's is, cut to it.
        let layers = layer_map_for_output(output);
        let crop = |at: Point<f64, Logical>| view.pixel(at);
        let from = crop(at);
        let to = crop(Point::from((place.0 + place.2, place.1 + place.3)));
        let crop = Rectangle::new(from, (to - from).to_size());
        let scale = smithay::utils::Scale::from(view.scale.factor() * factor);
        for surface in layers.layers_on(Layer::Background).rev() {
            let origin = layer_origin(&layers, surface).to_f64();
            let corner = Point::<f64, Logical>::from((
                origin.x.mul_add(factor, place.0),
                origin.y.mul_add(factor, place.1),
            ));
            let surfaces = surfaces::of(renderer, surface, view.pixel(corner), scale, open);
            let cropped = surfaces
                .into_iter()
                .filter_map(|surface| CropRenderElement::from_element(surface, scale, crop));
            elements.extend(cropped.map(Element::Cropped));
        }
        let ground = self.cards.overview.grounds.get(strip_at).map(|ground| {
            let at = view.pixel(at);
            let scale = view.scale.factor();
            SolidColorRenderElement::from_buffer(ground, at, scale, open, Kind::Unspecified)
        });
        elements.extend(ground.map(Element::Solid));
    }

    /// The windows of a workspace in the overview's strip, `place`, of
    /// screen `output` that is `screen`, its place among the screen's
    /// workspaces `index`: each with where it is drawn there, as small as
    /// the workspace is, the topmost first, as the scene has them on the
    /// one `shown` and in the order they were made on the others.
    fn miniature_windows(
        &self,
        (output, screen): (Option<usize>, Rect),
        (index, shown): (usize, bool),
        place: Exact,
    ) -> Vec<(WindowId, Exact)> {
        let factor = place.2 / f64::from(screen.size.width.max(1));
        let small = |(left, top, across, down): Exact| {
            (
                (left - f64::from(screen.origin.x)).mul_add(factor, place.0),
                (top - f64::from(screen.origin.y)).mul_add(factor, place.1),
                across * factor,
                down * factor,
            )
        };
        let mut windows: Vec<(WindowId, Rect)> = if shown {
            let scene = self.scene.iter().rev();
            let here = scene.filter(|on| on_screen(on.outer, screen));
            here.map(|on| (on.id, on.outer)).collect()
        } else {
            let listed = self.desktop.windows().filter(|listed| {
                Some(listed.output) == output
                    && listed.workspace == index
                    && listed.shown
                    && !listed.minimized
            });
            let framed = listed.filter_map(|listed| {
                let id = listed.window.id;
                self.desktop.frame_of(id).map(|frame| (id, frame.geometry))
            });
            framed.collect()
        };
        if !shown {
            windows.reverse();
        }
        let windows = windows.into_iter();
        windows
            .map(|(window, frame)| (window, small(exact(frame))))
            .collect()
    }

    /// Hands `told` each window the overview on `output` shows, on its own
    /// or on a workspace in its strip, which is told that what it drew has
    /// been shown, so that it is kept up to date there as it would be on
    /// the screen.
    pub(crate) fn each_overviewed(&self, output: &Output, told: &mut dyn FnMut(Told<'_>)) {
        let here = self.head(output).map(|head| domain(head.area()));
        let looking = self.cards.overview.open.as_ref();
        let looking = looking.filter(|looking| here == Some(looking.screen));
        let shown = looking.into_iter().flat_map(|looking| {
            let listed = self.desktop.windows();
            let on = listed.filter(move |listed| listed.output == looking.output && listed.shown);
            on.filter_map(|listed| self.mapped(listed.window.id))
        });
        for mapped in shown {
            told(Told::Window(&mapped.window));
        }
    }
}

impl Compositor {
    /// Takes three fingers or four that began to swipe up the touchpad,
    /// if `up`, or down it: up opens the whole overview, and down closes
    /// it; down opens the windows of the program in front alone, as a
    /// Mac's App Exposé, and up closes them. It follows them from as open
    /// as it is. Says whether there was one to open or close.
    pub(crate) fn overview_swipe_began(&mut self, up: bool, time: u32) -> bool {
        let clock = self.clock();
        let carried = !self.config().general.appearance.reduce_motion;
        let held = |from, up| Held {
            from,
            moved: 0.0,
            fingers: Fingers::down(time),
            carried,
            up,
        };
        let looking = self.cards.overview.open.as_mut();
        let looking = looking.filter(|looking| !looking.closing);
        match looking {
            None => {
                // Down, the program in front's, if there is a window in
                // front to say which.
                let focused = self
                    .desktop
                    .focused()
                    .and_then(|id| self.desktop.window(id));
                let program = focused.map(|window| window.app_id.clone());
                let opens = up || program.is_some();
                if opens {
                    self.open_overview(Some(held(0.0, up)), program.filter(|_| !up));
                }
                opens
            }
            // Closed the way that did not open it, the window picked, under
            // the pointer if it went over one, brought to the front as the
            // fingers begin, so that the windows glide back with it there.
            Some(looking) if up == looking.program.is_some() => {
                looking.held = Some(held(looking.open(clock), !up));
                if let Some(picked) = looking.picked {
                    self.desktop.activate(picked);
                }
                true
            }
            Some(_) => false,
        }
    }

    /// Carries the overview `dy` further down the touchpad with the
    /// fingers, at `time`. Says whether fingers carry it.
    pub(crate) fn overview_swipe_moved(&mut self, dy: f64, time: u32) -> bool {
        let looking = self.cards.overview.open.as_mut();
        let Some(held) = looking.and_then(|looking| looking.held.as_mut()) else {
            return false;
        };
        // Toward opening it, as the fingers go up or down.
        let toward = if held.up { -dy } else { dy };
        held.fingers.went(toward / REACH, time);
        held.moved += toward;
        true
    }

    /// Takes the fingers lifting, or the swipe being `cancelled`: the
    /// overview goes on open from where they let it go, or closes, as
    /// `fingers` decides for every gesture. Closed by them from open, it
    /// goes to the window picked, the one under the pointer if the pointer
    /// went over one, as a click on it would, which was brought to the
    /// front as they began. Says whether fingers carried it.
    pub(crate) fn overview_swipe_ended(&mut self, cancelled: bool) -> bool {
        let clock = self.clock();
        let looking = self.cards.overview.open.as_mut();
        let held = looking.and_then(|looking| looking.held.map(|held| (looking, held)));
        let Some((looking, held)) = held else {
            return false;
        };
        // Opening, how far open it is; closing, how far closed.
        let (reached, opening) = (f64::from(held.reached()), held.from < 0.5);
        let open = if opening {
            held.fingers.go_on(reached, true)
        } else {
            !held.fingers.go_on(1.0 - reached, false)
        };
        let shown = held.shown();
        looking.held = None;
        if !cancelled && open {
            looking.way = (shown, 1.0, clock);
        } else {
            looking.way = (shown, shown, clock);
            // Brought to the front as the fingers began, and gone to.
            let chosen = looking.picked.filter(|_| !opening);
            looking.close(clock, chosen);
        }
        true
    }
}

/// Adds the border round the window picked in the overview, `card`, and
/// its title inside its foot if it is `titled`, as `picked` has them
/// painted, where it is drawn now and as open as the overview is.
fn picked_elements<R>(
    renderer: &mut R,
    (picked, card, titled): (&Picked, &Card, bool),
    theme: &omorfos_config::Theme,
    (view, open): (View, f32),
    elements: &mut Vec<Element<R>>,
) where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Clone + Texture + Send + 'static,
{
    let (left, top, across, down) = card.now;
    let share = across / f64::from(card.place.size.width.max(1));
    let style = theme.style(Part::OverviewWindow, States::NONE.with(State::Active));
    let edges = style.inset();
    let out = |edge: u32| f64::from(edge) * share;
    let tall = f64::from(paint::overview_title_height(theme)) * share;
    let inside = out(INSIDE);
    let label = Point::<f64, Logical>::from((left + inside, top + down - inside - tall));
    let wide = whole(2.0f64.mul_add(-inside, across)).max(1);
    let size = (wide, whole(tall).max(1));
    let label = (label, size.into());
    let label = titled.then(|| picked.label.stretched(renderer, label, view, open));
    elements.extend(label.into_iter().flatten());
    let ring = Point::<f64, Logical>::from((left - out(edges.left), top - out(edges.top)));
    let size = (
        whole(across + out(edges.left) + out(edges.right)),
        whole(down + out(edges.top) + out(edges.bottom)),
    );
    elements.extend(
        picked
            .ring
            .stretched(renderer, (ring, size.into()), view, open),
    );
}

/// Whether a frame that is `outer` is on `screen`: its middle is.
fn on_screen(outer: Rect, screen: Rect) -> bool {
    let middle = DomainPoint::new(
        outer.origin.x + outer.size.width.cast_signed() / 2,
        outer.origin.y + outer.size.height.cast_signed() / 2,
    );
    screen.contains(middle)
}

/// Which of the desktop's screens `output` is.
fn output_index(compositor: &Compositor, output: &Output) -> Option<usize> {
    compositor
        .heads
        .iter()
        .position(|head| head.output == *output)
}

impl Compositor {
    /// Keeps the desktop's colour behind each workspace in the strip, and
    /// each blank of a private window to be blank, as large as it is drawn
    /// with `cards` as they are, and of `config`'s colours.
    fn size_solids(&mut self, looking: &Looking, cards: &[Card], config: &Config) {
        let theme = &config.theme;
        let ground = color(theme.style(Part::Desktop, States::NONE).ground());
        let capture = color(theme.style(Part::Capture, States::NONE).ground());
        let size = |(_, _, across, down): Exact| (whole(across).max(1), whole(down).max(1));
        let strip = self.strip(looking);
        let laid = cards.iter().filter(|card| self.blank(card.window));
        let mut blanks: Vec<(Blank, Exact)> =
            laid.map(|card| ((None, card.window), card.now)).collect();
        let screen = (Some(looking.output), looking.screen);
        for (at, (rect, in_strip)) in strip.iter().enumerate() {
            let place = exact(*rect);
            let shown = (in_strip.index, in_strip.shown);
            let windows = self.miniature_windows(screen, shown, place);
            let blank = windows
                .into_iter()
                .filter(|(window, _)| self.blank(*window));
            blanks.extend(blank.map(|(window, room)| ((Some(at), window), within(room, place))));
        }
        let overview = &mut self.cards.overview;
        overview
            .grounds
            .resize_with(strip.len(), SolidColorBuffer::default);
        for (buffer, (rect, _)) in overview.grounds.iter_mut().zip(&strip) {
            buffer.update(size(exact(*rect)), ground);
        }
        let mut had = std::mem::take(&mut overview.blanks);
        overview.blanks = blanks
            .into_iter()
            .map(|(blank, rect)| {
                let kept = had.iter().position(|(kept, _)| *kept == blank);
                let mut buffer = kept.map_or_default(|at| had.swap_remove(at).1);
                buffer.update(size(rect), capture);
                (blank, buffer)
            })
            .collect();
    }
}

/// The part of `rect` within `clip`, or nothing of it where they do not
/// meet.
fn within(rect: Exact, clip: Exact) -> Exact {
    let left = rect.0.max(clip.0);
    let top = rect.1.max(clip.1);
    let right = (rect.0 + rect.2).min(clip.0 + clip.2);
    let bottom = (rect.1 + rect.3).min(clip.1 + clip.3);
    (left, top, (right - left).max(0.0), (bottom - top).max(0.0))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn slots() -> Vec<Rect> {
        let slot = |x| {
            Rect::new(
                DomainPoint::new(x, 20),
                omorfos_core::geometry::Size::new(100, 60),
            )
        };
        vec![slot(100), slot(220), slot(340)]
    }

    #[test]
    fn a_workspace_carried_would_land_in_the_place_nearest_across_while_over_the_strip() {
        let slots = slots();
        assert_eq!(landing(&slots, DomainPoint::new(150, 50)), Some(0));
        assert_eq!(landing(&slots, DomainPoint::new(281, 50)), Some(1));
        assert_eq!(
            landing(&slots, DomainPoint::new(460, 0)),
            Some(2),
            "just past"
        );
        // Off the strip, above, below or beside it, nowhere.
        for (x, y) in [(150, -5), (150, 105), (75, 50), (465, 50)] {
            assert_eq!(landing(&slots, DomainPoint::new(x, y)), None, "{x}, {y}");
        }
        assert_eq!(landing(&[], DomainPoint::new(0, 0)), None);
    }

    #[test]
    fn the_others_close_up_and_move_aside_for_the_one_carried() {
        assert_eq!(shuffled(4, 0, 2), [2, 0, 1, 3]);
        assert_eq!(shuffled(4, 3, 0), [1, 2, 3, 0]);
        assert_eq!(shuffled(3, 1, 1), [0, 1, 2]);
        assert_eq!(shuffled(3, 0, 9), [2, 0, 1], "past the last is the last");
    }

    #[test]
    fn a_workspace_carried_is_grown_about_where_it_was_taken_and_goes_with_the_pointer() {
        let slot = (100.0, 20.0, 100.0, 60.0);
        let took = DomainPoint::new(150, 50);
        assert_eq!(lifted(slot, (took, took), 0.0), slot, "not yet grown");
        let (left, top, wide, tall) = lifted(slot, (took, DomainPoint::new(250, 50)), 1.0);
        assert!((wide - 110.0).abs() < 1e-9 && (tall - 66.0).abs() < 1e-9);
        // The point it was taken by, its middle, stays under the pointer.
        assert!((left + wide / 2.0 - 250.0).abs() < 1e-9);
        assert!((top + tall / 2.0 - 50.0).abs() < 1e-9);
        assert_eq!(
            rounded((1.4, 2.6, 10.5, -3.0)),
            Rect::new(
                DomainPoint::new(1, 3),
                omorfos_core::geometry::Size::new(11, 0)
            )
        );
    }
}
