//! A window: an ordinary application's surface, placed, sized and framed
//! by the compositor (ADR 138), as any program's is.
//!
//! A program keeps a [`Window`], binds what the compositor offers itself,
//! as it does for a sheet, and once it has what a window is made with
//! hands it over with [`Window::show`]. The events of the window's
//! objects, and of the pointer and the keyboard the program gets from its
//! seat, it hands on to the window with `delegate_dispatch!`; what they
//! come to it takes back as plain values with [`Window::events`], and
//! draws the window with [`Window::draw`] whenever one of them is
//! [`Event::Draw`] or it has something new to show, and [`Window::due`]
//! says the compositor is ready for it: the frame of the last picture has
//! come, as the program hands on its callback's events too.
//!
//! The compositor is asked to draw the window's frame, its titlebar and
//! its border, where it offers to (`xdg-decoration`); where it does not,
//! or says the program is to, the window carries on without one, and
//! [`Window::frame`] says which it was. Its size is the compositor's to
//! say: a size it tells is the size drawn at, and told nothing, as a
//! window floating is, it keeps its own. It is drawn at the scale of the
//! screen it is on and shown at its size in units of layout, as every
//! surface of the shell is.
//!
//! It stands on the glass of its titlebar, one sheet with it (ADR 138):
//! where the compositor offers `ext-background-effect-v1` it is asked for
//! what is behind the whole window blurred, and [`Window::ground`] says
//! what the program is to paint under everything else, the titlebar's
//! glass with focus or without, as the compositor says the window is
//! `activated`, solid where the compositor says it blurs nothing behind a
//! program, as where the user wants transparency reduced. It is drawn
//! again, with [`Event::Draw`], whenever that changes. Focus is the
//! desktop's, as the titlebar's is, and not the keyboard's: the launcher, a
//! menu or a panel that takes the keyboard leaves the window the one with
//! focus, and its titlebar and its ground with it. KDE's protocol for the same is not asked
//! through: it never says whether blur may be had, and so the ground would
//! be solid all the same (ADR 64).

use std::io;

use omorfos_ui::{Area, Canvas, Pointing, Scale};
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_pointer, wl_region, wl_shm, wl_shm_pool,
    wl_surface,
};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1, ext_background_effect_surface_v1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use crate::sheet::Sheet;
use crate::typing::{Key, Typing};

mod effects;
mod ground;
mod kept;
mod ping;

pub use ground::Ground;
pub use kept::Kept;
pub(crate) use kept::Pixels;

/// The shapes the pointer can be asked to take over the window.
pub use wp_cursor_shape_device_v1::Shape;

/// What a window is called, and how large it is to be.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    /// Its title, which the compositor puts in its titlebar.
    pub title: String,
    /// What program it is, by the name its desktop entry has without
    /// `.desktop`, which the compositor finds its icon by.
    pub app_id: String,
    /// Its own size in units of layout: what it is while the compositor
    /// leaves its size to it.
    pub size: (u32, u32),
    /// The least it can be, in units of layout, which the compositor is
    /// asked to keep it to.
    pub least: (u32, u32),
}

/// What the compositor offers that a window is made with: what makes a
/// surface, what makes it a window, and what sizes it, which it cannot be
/// without; and what scales it, frames it and shapes the pointer over it,
/// which it does without where they are not offered.
#[derive(Debug, Clone, Copy)]
pub struct Globals<'a> {
    /// `wl_compositor`.
    pub compositor: &'a wl_compositor::WlCompositor,
    /// `xdg_wm_base`.
    pub shell: &'a xdg_wm_base::XdgWmBase,
    /// `wp_viewporter`.
    pub viewporter: &'a wp_viewporter::WpViewporter,
    /// `wp_fractional_scale_manager_v1`, if offered: without it the window
    /// is drawn a pixel to a unit.
    pub scales: Option<&'a wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    /// `zxdg_decoration_manager_v1`, if offered: without it the window has
    /// no frame but what it draws.
    pub decorations: Option<&'a zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
    /// `wp_cursor_shape_manager_v1`, if offered: without it the pointer
    /// over the window is whatever the compositor makes it.
    pub shapes: Option<&'a wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    /// `ext_background_effect_manager_v1`, if offered: without it nothing
    /// behind the window is blurred, and its ground is solid.
    pub effects: Option<&'a ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
}

/// Who draws the window's frame, its titlebar and its border.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Frame {
    /// The compositor does, as it was asked to and has not said otherwise.
    Compositor,
    /// Nobody but the window: the compositor offers none, or said the
    /// program is to draw its own.
    Own,
}

impl Frame {
    /// Who draws the frame, as the compositor's answer `mode` says: only
    /// what it says it draws is the compositor's.
    fn of(mode: WEnum<zxdg_toplevel_decoration_v1::Mode>) -> Self {
        if mode == WEnum::Value(zxdg_toplevel_decoration_v1::Mode::ServerSide) {
            Self::Compositor
        } else {
            Self::Own
        }
    }
}

/// What happened to a window, for its program to act on.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// It is to be drawn: for the first time, at a new size or scale, or on
    /// another ground.
    Draw,
    /// It is asked to close, as by the close button of its titlebar.
    Closed,
    /// The keyboard came to it, or went from it: what it rings and the
    /// menus it opens go by this, and not what it stands on, which goes by
    /// the desktop's focus, as its titlebar does ([`Window::ground`]).
    Focused(bool),
    /// The pointer did something over it.
    Pointer(Pointer),
    /// A key went down.
    Key {
        /// What it does, as every field of the shell reads keys.
        key: Key,
        /// The key, as the compositor numbers it, for what [`Key`] does
        /// not name.
        code: u32,
    },
    /// A key went up, by the number the compositor gives it.
    Released(u32),
}

/// What the pointer did over a window, where, in units of layout from its
/// top left corner.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Pointer {
    /// It came onto the window, here.
    Entered(f64, f64),
    /// It went off it.
    Left,
    /// It moved to here.
    Moved(f64, f64),
    /// A button went down or came up, as Linux numbers it.
    Button {
        /// Which: `0x110` the left.
        button: u32,
        /// Whether it went down.
        pressed: bool,
    },
    /// The wheel or the touchpad scrolled it, so far rightwards and
    /// downwards.
    Scrolled {
        /// Rightwards.
        across: f64,
        /// Downwards.
        down: f64,
    },
}

/// What the compositor has said of a window's size, as a value: what it
/// last told, and what the window is drawn at once it has been configured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Configure {
    /// The window's own size, kept while it is told nothing.
    own: (u32, u32),
    /// What was last told, a side of 0 being the window's to choose, not
    /// yet acted on until the surface is configured.
    told: (u32, u32),
    /// The size it is drawn at, once it has been configured.
    size: Option<(u32, u32)>,
}

impl Configure {
    /// A window `own` large, and never less than `least`, told nothing yet.
    fn new(own: (u32, u32), least: (u32, u32)) -> Self {
        Self {
            own: (own.0.max(least.0), own.1.max(least.1)),
            told: (0, 0),
            size: None,
        }
    }

    /// Takes in the size the compositor told, which is acted on once the
    /// surface is configured. Less than nothing is nothing.
    fn told(&mut self, (width, height): (i32, i32)) {
        let side = |told: i32| u32::try_from(told).unwrap_or(0);
        self.told = (side(width), side(height));
    }

    /// Takes in the surface being configured, with all that was told
    /// before it, and says whether the window is to be drawn: the first
    /// time, and whenever its size changed.
    fn configured(&mut self) -> bool {
        let chosen = |told: u32, own: u32| if told == 0 { own } else { told };
        let size = (
            chosen(self.told.0, self.own.0),
            chosen(self.told.1, self.own.1),
        );
        self.size.replace(size) != Some(size)
    }

    /// Whether it has been configured, and may be drawn on.
    const fn ready(&self) -> bool {
        self.size.is_some()
    }

    /// The size it is drawn at, in units of layout: its own until the
    /// compositor has said otherwise.
    fn size(&self) -> (u32, u32) {
        self.size.unwrap_or(self.own)
    }
}

/// What a window asks the compositor to say once it has shown its last
/// picture, and is ready for the next (ADR 138): the user data of that
/// frame's callback, whose events the program hands on to the window.
#[derive(Debug, Clone, Copy)]
pub struct Ready;

/// Whether the compositor is ready for a window's next picture, and
/// whether one was asked for while it was not: so that the window draws no
/// more often than it is shown, and a compositor slow to read, as while the
/// screens are off, is sent nothing it is not ready for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Pacing {
    /// A picture is on the window whose frame has not yet come.
    waiting: bool,
    /// Another was asked for meanwhile.
    wanted: bool,
}

impl Pacing {
    /// Asks for a picture, and says whether it is to be drawn now: one
    /// asked for while the last has not been shown is kept for when it
    /// has.
    const fn ask(&mut self) -> bool {
        self.wanted |= self.waiting;
        !self.waiting
    }

    /// Takes in that a picture has been put on the window.
    const fn drawn(&mut self) {
        self.waiting = true;
        self.wanted = false;
    }

    /// Takes in that the compositor is ready for the next, and says
    /// whether one was asked for meanwhile, to be drawn now.
    const fn ready(&mut self) -> bool {
        self.waiting = false;
        std::mem::replace(&mut self.wanted, false)
    }
}

/// A window, before and after it is on the screen.
#[derive(Debug)]
pub struct Window {
    asked: Asked,
    /// Its objects, once it has been shown.
    made: Option<Made>,
    configure: Configure,
    pacing: Pacing,
    scale: Scale,
    frame: Frame,
    /// The keyboard as it is, for telling what a key does.
    typing: Typing,
    /// What makes the pointer take a shape, if the compositor offers it,
    /// what does it for the window's pointer, once it has come onto it,
    /// and the serial of its coming, while it is on it.
    shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    device: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    entered: Option<u32>,
    /// The shape the pointer is to take over it, as the widget under it
    /// says.
    pointing: Pointing,
    /// Whether the compositor last said it is the window with focus,
    /// `activated`, which is taken with the size told with it, once the
    /// surface is configured.
    told_active: bool,
    /// Whether it is the window with focus, as it was last configured.
    focused: bool,
    /// Whether the compositor last said a program may have what is behind
    /// it blurred.
    may_blur: bool,
    /// What has happened that the program has not yet taken.
    events: Vec<Event>,
    /// The pictures it keeps with the compositor (ADR 139).
    buffers: kept::Buffers,
}

/// A window's objects.
#[derive(Debug)]
struct Made {
    sheet: Sheet,
    xdg: xdg_surface::XdgSurface,
    toplevel: xdg_toplevel::XdgToplevel,
    decoration: Option<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1>,
    scaled: Option<wp_fractional_scale_v1::WpFractionalScaleV1>,
    /// What asks for what is behind it blurred, what makes the region it
    /// is asked for, and the size that was last asked for, if any.
    effect: Option<Effect>,
}

/// What asks the compositor for what is behind a window blurred: the
/// object of the surface, what makes the region it is asked for, and the
/// size of the window that region was last made for.
#[derive(Debug)]
struct Effect {
    surface: ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
    compositor: wl_compositor::WlCompositor,
    asked: Option<(u32, u32)>,
}

impl Effect {
    /// Asks for what is behind the whole of a window `size` large blurred,
    /// with its next commit, unless that is what was last asked: the
    /// compositor keeps it to the window proper and its rounded corners.
    fn ask<S>(&mut self, size: (u32, u32), handle: &QueueHandle<S>)
    where
        S: Dispatch<wl_region::WlRegion, ()> + 'static,
    {
        if self.asked == Some(size) {
            return;
        }
        let region = self.compositor.create_region(handle, ());
        region.add(0, 0, size.0.cast_signed(), size.1.cast_signed());
        self.surface.set_blur_region(Some(&region));
        region.destroy();
        self.asked = Some(size);
    }
}

impl Made {
    /// Destroys them, the role before the surface, as the protocols have
    /// it.
    fn destroy(self) {
        self.effect
            .iter()
            .for_each(|effect| effect.surface.destroy());
        self.decoration
            .iter()
            .for_each(zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1::destroy);
        self.scaled
            .iter()
            .for_each(wp_fractional_scale_v1::WpFractionalScaleV1::destroy);
        self.toplevel.destroy();
        self.xdg.destroy();
        self.sheet.destroy();
    }
}

impl Window {
    /// A window as `asked`, not yet on the screen.
    #[must_use]
    pub fn new(asked: Asked) -> Self {
        let configure = Configure::new(asked.size, asked.least);
        Self {
            asked,
            made: None,
            configure,
            pacing: Pacing::default(),
            scale: Scale::ONE,
            frame: Frame::Own,
            typing: Typing::default(),
            shapes: None,
            device: None,
            entered: None,
            pointing: Pointing::Arrow,
            told_active: false,
            focused: false,
            may_blur: false,
            events: Vec::new(),
            buffers: kept::Buffers::default(),
        }
    }

    /// Puts the window on the screen, made with what the compositor
    /// offers, `globals`, in place of any it was on before. It is drawn
    /// once the compositor has said it may be, with [`Event::Draw`].
    pub fn show<S>(&mut self, globals: Globals<'_>, handle: &QueueHandle<S>)
    where
        S: Dispatch<wl_surface::WlSurface, ()>
            + Dispatch<wp_viewport::WpViewport, ()>
            + Dispatch<xdg_surface::XdgSurface, ()>
            + Dispatch<xdg_toplevel::XdgToplevel, ()>
            + Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, ()>
            + Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()>
            + Dispatch<ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1, ()>
            + 'static,
    {
        self.close();
        let surface = globals.compositor.create_surface(handle, ());
        let viewport = globals.viewporter.get_viewport(&surface, handle, ());
        let xdg = globals.shell.get_xdg_surface(&surface, handle, ());
        let toplevel = xdg.get_toplevel(handle, ());
        toplevel.set_title(self.asked.title.clone());
        toplevel.set_app_id(self.asked.app_id.clone());
        let (wide, tall) = self.asked.least;
        toplevel.set_min_size(wide.cast_signed(), tall.cast_signed());
        // Asked for before the first commit, so that the first size the
        // compositor tells already leaves room for the frame.
        let decoration = globals.decorations.map(|decorations| {
            let decoration = decorations.get_toplevel_decoration(&toplevel, handle, ());
            decoration.set_mode(zxdg_toplevel_decoration_v1::Mode::ServerSide);
            decoration
        });
        let scaled = globals
            .scales
            .map(|scales| scales.get_fractional_scale(&surface, handle, ()));
        let effect = globals.effects.map(|effects| Effect {
            surface: effects.get_background_effect(&surface, handle, ()),
            compositor: globals.compositor.clone(),
            asked: None,
        });
        // The compositor answers this by configuring it.
        surface.commit();
        self.frame = decoration
            .as_ref()
            .map_or(Frame::Own, |_| Frame::Compositor);
        self.configure = Configure::new(self.asked.size, self.asked.least);
        // A frame asked of a surface gone may never come.
        self.pacing = Pacing::default();
        self.shapes = globals.shapes.cloned();
        self.made = Some(Made {
            sheet: Sheet::new(surface, viewport),
            xdg,
            toplevel,
            decoration,
            scaled,
            effect,
        });
    }

    /// Takes the window off the screen, if it is on it.
    pub fn close(&mut self) {
        self.made.take().into_iter().for_each(Made::destroy);
        self.buffers.clear();
        self.device
            .take()
            .iter()
            .for_each(wp_cursor_shape_device_v1::WpCursorShapeDeviceV1::destroy);
        self.entered = None;
        // Gone from the screen, it has focus no longer.
        self.told_active = false;
        self.focused = false;
    }

    /// Whether a picture is to be drawn now, where `asked` says one is
    /// wanted: once the compositor has said the window may be drawn on, and
    /// has shown the last picture put on it. One asked for before it has is
    /// kept, and asked for again with [`Event::Draw`] once it has.
    pub fn due(&mut self, asked: bool) -> bool {
        asked && self.configure.ready() && self.pacing.ask()
    }

    /// Puts `canvas` on the window, as large as it is, once the compositor
    /// has said it may be drawn on, with what is shared with the
    /// compositor through `shm`, and asks to be told when the compositor
    /// is ready for the next, as [`Window::due`] says. Before then it does
    /// nothing.
    ///
    /// `changed` is what changed since the picture before, in units of
    /// layout, or everything where it is empty: only that is written into
    /// a picture kept with the compositor, with what that picture is
    /// behind, and the compositor is told only that changed (ADR 139).
    ///
    /// # Errors
    ///
    /// Returns an error if the picture cannot be handed over; what was on
    /// the window stays.
    pub fn draw<S>(
        &mut self,
        shm: &wl_shm::WlShm,
        canvas: &Canvas,
        changed: &[Area],
        handle: &QueueHandle<S>,
    ) -> io::Result<()>
    where
        S: Dispatch<wl_buffer::WlBuffer, Kept>
            + Dispatch<wl_shm_pool::WlShmPool, ()>
            + Dispatch<wl_callback::WlCallback, Ready>
            + Dispatch<wl_region::WlRegion, ()>
            + 'static,
    {
        let size = self.configure.size();
        let ready = self.configure.ready();
        let Some(made) = self.made.as_mut().filter(|_| ready) else {
            return Ok(());
        };
        let changed = kept::in_pixels(canvas, changed);
        let put = self.buffers.put(shm, canvas, &changed, handle);
        put.map(|buffer| {
            // Asked for with the commit that puts the picture on, as what
            // is behind it blurred is, at its size.
            made.sheet.surface().frame(handle, Ready);
            if let Some(effect) = made.effect.as_mut() {
                effect.ask(size, handle);
            }
            made.sheet.show_part(&buffer, size, &changed);
            self.pacing.drawn();
        })
    }

    /// Has the pointer take the shape `pointing` names over the window, as
    /// the widget under it says (DESIGN.md, "The pointer"): now if it is on
    /// it, and each time it comes onto it, where the compositor offers to.
    /// Nothing is asked of the compositor where the shape is the one it
    /// already has, so that a program may say it after every event; says
    /// whether it was another.
    pub fn point_as(&mut self, pointing: Pointing) -> bool {
        if pointing == self.pointing {
            return false;
        }
        self.pointing = pointing;
        let device = self.device.as_ref().zip(self.entered);
        device.inspect(|(device, serial)| device.set_shape(*serial, shape_of(pointing)));
        true
    }

    /// Its size, in units of layout: as the compositor last told it, or
    /// its own.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        self.configure.size()
    }

    /// How many pixels it is drawn with to a unit: the screen's, as the
    /// compositor says.
    #[must_use]
    pub const fn scale(&self) -> Scale {
        self.scale
    }

    /// Who draws its frame.
    #[must_use]
    pub const fn frame(&self) -> Frame {
        self.frame
    }

    /// What it stands on now, for the program to paint under everything
    /// else: its titlebar's glass, with focus or without as the compositor
    /// last configured it, blurred where the compositor said it may be and
    /// it was asked to be.
    #[must_use]
    pub fn ground(&self) -> Ground {
        let asked = self.made.as_ref().is_some_and(|made| made.effect.is_some());
        Ground {
            focused: self.focused,
            blurred: asked && self.may_blur,
        }
    }

    /// Takes in what the compositor says a program may have behind it,
    /// `flags`, as it says it once bound and again whenever that changes,
    /// as when the user turns transparency down: the ground is blurred
    /// glass only while blur is among them, and solid from when it is not.
    fn told_effects(&mut self, flags: WEnum<ext_background_effect_manager_v1::Capability>) {
        // A compositor newer than the protocol known here may say more
        // beside blur: blur is what is looked for, whatever else is said.
        let blur = ext_background_effect_manager_v1::Capability::Blur.bits();
        let told = match flags {
            WEnum::Value(told) => told.bits(),
            WEnum::Unknown(told) => told,
        };
        let may = told & blur != 0;
        self.reground(|window| window.may_blur = may);
    }

    /// Acknowledges the compositor's configuring of `xdg` at `serial`,
    /// taking in all that was told before it, its size and whether it has
    /// focus, and says whether it is to be drawn: the first time, at a new
    /// size, or on another ground.
    fn configured(&mut self, xdg: &xdg_surface::XdgSurface, serial: u32) -> bool {
        let was = self.ground();
        self.focused = self.told_active;
        let resized = acknowledged(&mut self.configure, xdg, serial);
        resized | (self.ground() != was)
    }

    /// Takes in what changes its ground, as `change` makes it, and has it
    /// drawn again where that changed what it stands on and it has been
    /// drawn on.
    fn reground(&mut self, change: impl FnOnce(&mut Self)) {
        let was = self.ground();
        change(self);
        if self.ground() != was && self.configure.ready() {
            self.events.push(Event::Draw);
        }
    }

    /// What has happened to it since it was last asked, oldest first, each
    /// once.
    pub fn events(&mut self) -> std::vec::Drain<'_, Event> {
        self.events.drain(..)
    }
}

impl<S> Dispatch<wl_callback::WlCallback, Ready, S> for Window
where
    S: Dispatch<wl_callback::WlCallback, Ready> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        _: &Ready,
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        // Its one event: the last picture has been shown, and the one asked
        // for meanwhile, if one was, is to be drawn now.
        let window = state.as_mut();
        if window.pacing.ready() {
            window.events.push(Event::Draw);
        }
    }
}

impl<S> Dispatch<xdg_surface::XdgSurface, (), S> for Window
where
    S: Dispatch<xdg_surface::XdgSurface, ()> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        xdg: &xdg_surface::XdgSurface,
        event: xdg_surface::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        // Everything told before it is to be taken now: acknowledged, and
        // then drawn, which commits it, if anything drawn changed.
        let window = state.as_mut();
        if let xdg_surface::Event::Configure { serial } = event
            && window.configured(xdg, serial)
        {
            window.events.push(Event::Draw);
        }
    }
}

/// The pointer's shape of the protocol that `pointing` names.
const fn shape_of(pointing: Pointing) -> Shape {
    match pointing {
        Pointing::Arrow => Shape::Default,
        Pointing::Text => Shape::Text,
        Pointing::Hand => Shape::Pointer,
        Pointing::ResizeAcross => Shape::EwResize,
        Pointing::ResizeDown => Shape::NsResize,
        Pointing::Grabbing => Shape::Grabbing,
    }
}

/// Whether `states`, as a configure of the window says them, a word each,
/// say it is the window with focus. What else they say, and a word cut
/// short, which no compositor sends, say nothing of it.
fn activated(states: &[u8]) -> bool {
    let activated = u32::from(xdg_toplevel::State::Activated).to_ne_bytes();
    let (words, _) = states.as_chunks::<4>();
    words.contains(&activated)
}

/// Acknowledges the compositor's configuring of `xdg` at `serial`, and
/// says whether the window is to be drawn, as `configure` takes it.
fn acknowledged(configure: &mut Configure, xdg: &xdg_surface::XdgSurface, serial: u32) -> bool {
    xdg.ack_configure(serial);
    configure.configured()
}

impl<S> Dispatch<xdg_toplevel::XdgToplevel, (), S> for Window
where
    S: Dispatch<xdg_toplevel::XdgToplevel, ()> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        _: &xdg_toplevel::XdgToplevel,
        event: xdg_toplevel::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        let window = state.as_mut();
        match event {
            xdg_toplevel::Event::Configure {
                width,
                height,
                states,
            } => {
                window.configure.told((width, height));
                window.told_active = activated(&states);
            }
            xdg_toplevel::Event::Close => window.events.push(Event::Closed),
            // How large it could be, and what the compositor can do with
            // it, which leaves it as it is.
            _ => {}
        }
    }
}

impl<S> Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, (), S> for Window
where
    S: Dispatch<zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1, ()> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        _: &zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1,
        event: zxdg_toplevel_decoration_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        // Said before the window is first configured, as part of it. Told
        // otherwise than it asked, what it is to draw changes: its own
        // frame, or no longer; once it has been drawn, it is drawn again.
        let window = state.as_mut();
        if let zxdg_toplevel_decoration_v1::Event::Configure { mode } = event
            && let frame = Frame::of(mode)
            && frame != window.frame
        {
            window.frame = frame;
            let again = window.configure.ready().then_some(Event::Draw);
            window.events.extend(again);
        }
    }
}

impl<S> Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, (), S> for Window
where
    S: Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        _: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        // The scale comes in parts of 120 to one. Told the one it already
        // has, there is nothing to draw again.
        let window = state.as_mut();
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let scale = Scale::from_numerator(scale)
            && window.scale != scale
        {
            window.scale = scale;
            window.events.push(Event::Draw);
        }
    }
}

impl<S> Dispatch<wl_pointer::WlPointer, (), S> for Window
where
    S: Dispatch<wl_pointer::WlPointer, ()>
        + Dispatch<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1, ()>
        + AsMut<Self>
        + 'static,
{
    fn event(
        state: &mut S,
        pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<S>,
    ) {
        let window = state.as_mut();
        let told = match event {
            wl_pointer::Event::Enter {
                serial,
                surface_x,
                surface_y,
                ..
            } => {
                window.entered = Some(serial);
                // It takes the window's shape each time it comes: until
                // the window says, it is whatever it was where it came
                // from.
                let shapes = window.shapes.as_ref();
                let device = window
                    .device
                    .take()
                    .or_else(|| shapes.map(|shapes| shapes.get_pointer(pointer, handle, ())));
                let shape = shape_of(window.pointing);
                window.device = device.inspect(|device| device.set_shape(serial, shape));
                Some(Pointer::Entered(surface_x, surface_y))
            }
            wl_pointer::Event::Leave { .. } => {
                window.entered = None;
                Some(Pointer::Left)
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => Some(Pointer::Moved(surface_x, surface_y)),
            wl_pointer::Event::Button { button, state, .. } => Some(Pointer::Button {
                button,
                pressed: state == WEnum::Value(wl_pointer::ButtonState::Pressed),
            }),
            wl_pointer::Event::Axis { axis, value, .. } => {
                let down = axis == WEnum::Value(wl_pointer::Axis::VerticalScroll);
                let (across, down) = if down { (0.0, value) } else { (value, 0.0) };
                Some(Pointer::Scrolled { across, down })
            }
            // Where a scroll came from, and the end of what was said at
            // once, which each event above stands without.
            _ => None,
        };
        window.events.extend(told.map(Event::Pointer));
    }
}

impl<S> Dispatch<wl_keyboard::WlKeyboard, (), S> for Window
where
    S: Dispatch<wl_keyboard::WlKeyboard, ()> + AsMut<Self>,
{
    fn event(
        state: &mut S,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<S>,
    ) {
        let window = state.as_mut();
        match event {
            wl_keyboard::Event::Keymap { fd, size, .. } => window.typing.learn_layout(fd, size),
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                let held = (mods_depressed, mods_latched, mods_locked, group);
                window.typing.modifiers(held);
            }
            wl_keyboard::Event::Key {
                key: code, state, ..
            } => {
                let told = if state == WEnum::Value(wl_keyboard::KeyState::Pressed) {
                    let key = window.typing.pressed(code);
                    Event::Key { key, code }
                } else {
                    Event::Released(code)
                };
                window.events.push(told);
            }
            wl_keyboard::Event::Enter { .. } => window.events.push(Event::Focused(true)),
            wl_keyboard::Event::Leave { .. } => window.events.push(Event::Focused(false)),
            // How keys repeat, which is the program's to do.
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wayland_client::WEnum;
    use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;

    #[test]
    fn before_the_compositor_has_said_anything_the_window_is_its_own_size_and_not_drawn() {
        let configure = Configure::new((200, 100), (0, 0));
        assert!(!configure.ready());
        assert_eq!(configure.size(), (200, 100));
    }

    #[test]
    fn told_nothing_of_its_size_it_keeps_its_own_and_is_drawn_once_configured() {
        let mut configure = Configure::new((200, 100), (0, 0));
        configure.told((0, 0));
        assert!(configure.configured(), "the first time it is drawn");
        assert!(configure.ready());
        assert_eq!(configure.size(), (200, 100));
        configure.told((0, 0));
        assert!(!configure.configured(), "nothing changed, nothing drawn");
    }

    #[test]
    fn a_size_the_compositor_tells_is_the_size_it_is_drawn_at() {
        let mut configure = Configure::new((200, 100), (0, 0));
        configure.told((0, 0));
        configure.configured();
        configure.told((600, 400));
        assert_eq!(configure.size(), (200, 100), "not until it is configured");
        assert!(configure.configured());
        assert_eq!(configure.size(), (600, 400));
        configure.told((600, 400));
        assert!(!configure.configured(), "the same size is not drawn again");
        // Told to choose again, as when it is no longer maximized, it is its
        // own size again.
        configure.told((0, 0));
        assert!(configure.configured());
        assert_eq!(configure.size(), (200, 100));
    }

    #[test]
    fn a_side_told_nothing_is_chosen_by_the_window_and_the_other_kept_to() {
        let mut configure = Configure::new((200, 100), (0, 0));
        configure.told((300, 0));
        configure.configured();
        assert_eq!(configure.size(), (300, 100));
        configure.told((0, 50));
        configure.configured();
        assert_eq!(configure.size(), (200, 50));
    }

    #[test]
    fn a_size_less_than_nothing_is_taken_as_leaving_it_to_the_window() {
        let mut configure = Configure::new((200, 100), (0, 0));
        configure.told((-5, i32::MIN));
        configure.configured();
        assert_eq!(configure.size(), (200, 100));
    }

    #[test]
    fn its_own_size_is_never_less_than_the_least_it_asks_for() {
        let configure = Configure::new((200, 100), (320, 50));
        assert_eq!(configure.size(), (320, 100));
    }

    /// A program with nothing but what answers pings, as a window's does.
    struct Pinged;

    wayland_client::delegate_dispatch!(Pinged: [xdg_wm_base::XdgWmBase: ()] => Window);
    wayland_client::delegate_noop!(Pinged: ignore wayland_client::protocol::wl_registry::WlRegistry);

    /// The words of a Wayland message, as they go over the socket.
    fn wire(words: &[u32]) -> Vec<u8> {
        words.iter().flat_map(|word| word.to_ne_bytes()).collect()
    }

    #[test]
    fn a_ping_from_the_compositor_is_answered_at_once() {
        use std::io::{Read, Write};
        use std::os::unix::net::UnixStream;
        use wayland_client::Proxy;

        // The compositor here is the other end of the socket, which omorfos,
        // which never pings, cannot stand in for.
        let (ours, mut theirs) = UnixStream::pair().unwrap();
        let connection = Connection::from_socket(ours).unwrap();
        let mut queue = connection.new_event_queue();
        let registry = connection.display().get_registry(&queue.handle(), ());
        let shell: xdg_wm_base::XdgWmBase = registry.bind(1, 1, &queue.handle(), ());
        connection.flush().unwrap();
        let id = shell.id().protocol_id();
        // `ping`, the event numbered 0, twelve bytes long, with serial 7.
        theirs.write_all(&wire(&[id, 12 << 16, 7])).unwrap();

        queue.blocking_dispatch(&mut Pinged).unwrap();
        connection.flush().unwrap();

        theirs.set_nonblocking(true).unwrap();
        let mut said = Vec::new();
        let read = theirs.read_to_end(&mut said);
        assert_eq!(read.unwrap_err().kind(), io::ErrorKind::WouldBlock);
        // `pong`, the request numbered 3, with the same serial, last.
        assert!(said.ends_with(&wire(&[id, (12 << 16) | 3, 7])), "{said:?}");
    }

    #[test]
    fn a_picture_is_drawn_once_the_compositor_is_ready_and_one_asked_meanwhile_is_kept_for_then() {
        let mut pacing = Pacing::default();
        assert!(pacing.ask(), "the first at once");
        pacing.drawn();
        assert!(!pacing.ask(), "not before its frame has come");
        assert!(!pacing.ask(), "however many are asked for");
        assert!(pacing.ready(), "one is drawn then");
        assert!(pacing.ask());
        pacing.drawn();
        assert!(!pacing.ready(), "with none asked meanwhile, none");
        assert!(pacing.ask(), "and the next at once");
    }

    #[test]
    fn the_pointer_is_asked_to_take_a_shape_only_when_it_is_another_than_it_has() {
        let mut window = Window::new(Asked {
            title: String::new(),
            app_id: String::new(),
            size: (200, 100),
            least: (0, 0),
        });
        assert!(!window.point_as(Pointing::Arrow), "the arrow it has");
        assert!(window.point_as(Pointing::Text));
        assert!(!window.point_as(Pointing::Text), "nothing asked again");
        assert!(window.point_as(Pointing::Arrow));
    }

    #[test]
    fn each_shape_a_widget_asks_for_is_the_pointer_shape_of_the_same_name() {
        for (pointing, shape) in [
            (Pointing::Arrow, Shape::Default),
            (Pointing::Text, Shape::Text),
            (Pointing::Hand, Shape::Pointer),
            (Pointing::ResizeAcross, Shape::EwResize),
            (Pointing::ResizeDown, Shape::NsResize),
            (Pointing::Grabbing, Shape::Grabbing),
        ] {
            assert_eq!(shape_of(pointing), shape, "{pointing:?}");
        }
    }

    /// A program with a window and nothing else, its objects' events, but
    /// for the compositor's word on blur, let go.
    struct Alone(Window);

    impl AsMut<Window> for Alone {
        fn as_mut(&mut self) -> &mut Window {
            &mut self.0
        }
    }

    wayland_client::delegate_dispatch!(Alone: [
        ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1: ()
    ] => Window);
    wayland_client::delegate_noop!(Alone: ignore wayland_client::protocol::wl_registry::WlRegistry);
    wayland_client::delegate_noop!(Alone: wl_compositor::WlCompositor);
    wayland_client::delegate_noop!(Alone: ignore wl_surface::WlSurface);
    wayland_client::delegate_noop!(Alone: wp_viewporter::WpViewporter);
    wayland_client::delegate_noop!(Alone: wp_viewport::WpViewport);
    wayland_client::delegate_noop!(Alone: ignore xdg_wm_base::XdgWmBase);
    wayland_client::delegate_dispatch!(Alone: [xdg_surface::XdgSurface: ()] => Window);
    wayland_client::delegate_dispatch!(Alone: [xdg_toplevel::XdgToplevel: ()] => Window);
    wayland_client::delegate_noop!(Alone: ignore zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1);
    wayland_client::delegate_noop!(Alone: ignore wp_fractional_scale_v1::WpFractionalScaleV1);
    wayland_client::delegate_noop!(Alone: ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1);

    /// A window 200 by 100, shown on a connection whose other end, the
    /// compositor, is `theirs`, offered what blurs what is behind it where
    /// `effects`: the window, the connection, its queue and what blurs.
    fn shown(
        effects: bool,
    ) -> (
        Alone,
        std::os::unix::net::UnixStream,
        Connection,
        wayland_client::EventQueue<Alone>,
        ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
    ) {
        use std::os::unix::net::UnixStream;
        let (ours, theirs) = UnixStream::pair().unwrap();
        let connection = Connection::from_socket(ours).unwrap();
        let queue = connection.new_event_queue();
        let handle = queue.handle();
        let registry = connection.display().get_registry(&handle, ());
        let compositor: wl_compositor::WlCompositor = registry.bind(1, 4, &handle, ());
        let shell: xdg_wm_base::XdgWmBase = registry.bind(2, 5, &handle, ());
        let viewporter: wp_viewporter::WpViewporter = registry.bind(3, 1, &handle, ());
        let manager: ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1 =
            registry.bind(4, 1, &handle, ());
        let mut window = Alone(Window::new(Asked {
            title: String::new(),
            app_id: String::new(),
            size: (200, 100),
            least: (0, 0),
        }));
        let globals = Globals {
            compositor: &compositor,
            shell: &shell,
            viewporter: &viewporter,
            scales: None,
            decorations: None,
            shapes: None,
            effects: effects.then_some(&manager),
        };
        window.0.show(globals, &handle);
        connection.flush().unwrap();
        (window, theirs, connection, queue, manager)
    }

    /// The compositor says to `manager` that a program may have `flags`.
    fn told(
        theirs: &mut std::os::unix::net::UnixStream,
        manager: &ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1,
        flags: u32,
    ) {
        use std::io::Write;
        use wayland_client::Proxy;
        // `capabilities`, the event numbered 0, twelve bytes long.
        let id = manager.id().protocol_id();
        theirs.write_all(&wire(&[id, 12 << 16, flags])).unwrap();
    }

    #[test]
    fn the_ground_is_blurred_glass_once_the_compositor_says_blur_may_be_had_and_solid_once_not() {
        let (mut window, mut theirs, _connection, mut queue, manager) = shown(true);
        assert_eq!(window.0.ground(), Ground::default(), "solid until told");
        told(&mut theirs, &manager, 1);
        queue.blocking_dispatch(&mut window).unwrap();
        assert!(window.0.ground().blurred);
        // Not yet drawn on, it is not drawn again for it.
        assert_eq!(window.0.events().count(), 0);
        // Drawn on, it is, each time it changes.
        window.0.configure.configured();
        told(&mut theirs, &manager, 0);
        queue.blocking_dispatch(&mut window).unwrap();
        assert!(!window.0.ground().blurred);
        assert_eq!(window.0.events().collect::<Vec<_>>(), [Event::Draw]);
        // Told again what it was told, nothing.
        told(&mut theirs, &manager, 0);
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(window.0.events().count(), 0);
        // Told of what it does not know beside blur, as a newer compositor
        // may, it keeps blur; told of that alone, it has none.
        told(&mut theirs, &manager, 1 | 8);
        queue.blocking_dispatch(&mut window).unwrap();
        assert!(window.0.ground().blurred);
        told(&mut theirs, &manager, 8);
        queue.blocking_dispatch(&mut window).unwrap();
        assert!(!window.0.ground().blurred);
        // Taken off the screen, with what asked for blur, it stands on
        // nothing blurred, and has focus no longer.
        told(&mut theirs, &manager, 1);
        queue.blocking_dispatch(&mut window).unwrap();
        window.0.focused = true;
        assert!(window.0.ground().blurred);
        window.0.close();
        assert_eq!(window.0.ground(), Ground::default());
    }

    /// The compositor configures `window` through `theirs`, as large as it
    /// likes, in `states`, at `serial`.
    fn configured(
        theirs: &mut std::os::unix::net::UnixStream,
        window: &Window,
        states: &[xdg_toplevel::State],
        serial: u32,
    ) {
        use std::io::Write;
        use wayland_client::Proxy;
        let made = window.made.as_ref().unwrap();
        let (toplevel, xdg) = (made.toplevel.id(), made.xdg.id());
        let words: Vec<u32> = states.iter().map(|state| u32::from(*state)).collect();
        let length = u32::try_from(words.len() * 4).unwrap();
        // `configure` of the toplevel, the event numbered 0: a width and a
        // height of 0, its own, and the states as an array; then
        // `configure` of the surface, numbered 0 too, with the serial.
        let size = 8 + 4 + 4 + 4 + length;
        let mut said = vec![toplevel.protocol_id(), size << 16, 0, 0, length];
        said.extend(words);
        said.extend([xdg.protocol_id(), 12 << 16, serial]);
        theirs.write_all(&wire(&said)).unwrap();
    }

    #[test]
    fn a_window_has_focus_as_its_configure_says_and_is_drawn_again_only_where_that_changes_it() {
        use xdg_toplevel::State;
        let (mut window, mut theirs, _connection, mut queue, _) = shown(false);
        configured(&mut theirs, &window.0, &[], 1);
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(
            window.0.events().collect::<Vec<_>>(),
            [Event::Draw],
            "first"
        );
        assert!(!window.0.ground().focused);
        // Told again what it is, it is not drawn again.
        configured(&mut theirs, &window.0, &[], 2);
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(window.0.events().count(), 0);
        // Activated, it has focus, and stands on the glass with it.
        configured(
            &mut theirs,
            &window.0,
            &[State::Maximized, State::Activated],
            3,
        );
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(window.0.events().collect::<Vec<_>>(), [Event::Draw]);
        assert!(window.0.ground().focused);
        // What else it is told changes nothing it stands on.
        configured(&mut theirs, &window.0, &[State::Activated], 4);
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(window.0.events().count(), 0);
        configured(&mut theirs, &window.0, &[], 5);
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(window.0.events().collect::<Vec<_>>(), [Event::Draw]);
        assert!(!window.0.ground().focused, "focus gone elsewhere");
        // Maximized without it, it has none still.
        configured(&mut theirs, &window.0, &[State::Maximized], 6);
        queue.blocking_dispatch(&mut window).unwrap();
        assert_eq!(window.0.events().count(), 0);
        assert!(!window.0.ground().focused);
    }

    #[test]
    fn a_window_not_offered_what_blurs_stands_on_solid_ground_whatever_it_is_told() {
        let (mut window, mut theirs, _connection, mut queue, manager) = shown(false);
        told(&mut theirs, &manager, 1);
        queue.blocking_dispatch(&mut window).unwrap();
        assert!(!window.0.ground().blurred);
    }

    #[test]
    fn a_window_has_focus_only_where_the_states_it_is_told_say_activated() {
        let word = |state: xdg_toplevel::State| u32::from(state).to_ne_bytes();
        let (on, maximized) = (
            word(xdg_toplevel::State::Activated),
            word(xdg_toplevel::State::Maximized),
        );
        assert!(activated(&[maximized, on].concat()));
        assert!(!activated(&maximized));
        assert!(!activated(&[]));
        // A word cut short, which no compositor sends, says nothing.
        assert!(!activated(&on[..3]));
        assert!(!activated(&[maximized, on].concat()[1..]), "out of step");
        let unknown = 0xffu32.to_ne_bytes();
        assert!(!activated(&unknown), "a state it does not know");
    }

    #[test]
    fn the_frame_is_the_compositors_only_when_it_says_it_draws_it() {
        assert_eq!(Frame::of(WEnum::Value(Mode::ServerSide)), Frame::Compositor);
        assert_eq!(Frame::of(WEnum::Value(Mode::ClientSide)), Frame::Own);
        assert_eq!(Frame::of(WEnum::Unknown(7)), Frame::Own);
    }
}
