//! Glass (`backdrop-filter`, ADR 33): what is behind a part, blurred and
//! drawn under it, where its background lets it be seen.
//!
//! The sheets of glass are found as the scene is laid out, each as where
//! in what is drawn its glass goes and where what is behind it begins.
//! Then, deepest first, so that glass over glass has the lower in its
//! picture, what is behind each is drawn into a picture of its own and
//! blurred. Each sheet keeps its picture and a damage tracker of its own,
//! which says whether anything behind it has changed since; if nothing
//! has, the picture is used again, and the screen's tracker sees nothing
//! to draw again. A sheet with nothing behind it but the desktop takes its
//! part of one picture of the whole desktop, blurred once.
//!
//! The blur is made by a [`Frosting`]: in software, read back from the
//! renderer, which is what the tests draw and what any other is held to;
//! by a shader, on a graphics card that blurred a picture at startup as
//! the software does; or not at all, when glass is drawn solid in its
//! part's colour.

use std::any::Any;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;

use omorfos_config::{Color, Style};
use omorfos_ui::Blur;
use smithay::backend::allocator::Fourcc;
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::element::memory::{
    MemoryRenderBuffer, MemoryRenderBufferRenderElement,
};
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::element::utils::{
    Relocate, RelocateRenderElement, RescaleRenderElement,
};
use smithay::backend::renderer::element::{Element as _, Id, Kind, RenderElement};
use smithay::backend::renderer::utils::{CommitCounter, DamageSet, OpaqueRegions};
use smithay::backend::renderer::{
    Bind, Color32F, ExportMem, ImportAll, ImportMem, Offscreen, Renderer, Texture,
};
use smithay::utils::{Buffer, Logical, Physical, Point, Rectangle, Scale, Size, Transform};

use crate::capture::Held;
use crate::compositor::{Element, View, color};
use crate::corners::{self, Names, Strip};
use crate::scaling::{self, Around};

/// What blurs what is behind glass, for a renderer `R` that draws what is
/// behind into a `P` (ADR 33). There are two: [`Software`], which is the
/// specification, and a shader, which is held to it at startup.
pub trait Frosting<R: Renderer, P> {
    /// Blurs `picture`, `size` pixels large, by `blur`, into `made`: what it
    /// made of the same picture the time before, if anything, which it may
    /// draw into again. Whether it did.
    fn blur(
        &mut self,
        renderer: &mut R,
        picture: (&mut P, Size<i32, Physical>),
        blur: &Blur,
        made: &mut Option<Box<dyn Any>>,
    ) -> bool;

    /// What draws `made`, what it blurred, at `area` of a screen that has
    /// `scale` pixels to a unit, `opacity` of it to be seen; none if it is
    /// not something it made.
    fn element(
        &self,
        renderer: &mut R,
        made: &dyn Any,
        at: (Rectangle<i32, Physical>, f64, f32),
    ) -> Option<Rc<dyn RenderElement<R>>>;
}

/// The blur made on the CPU, from a picture of what is behind glass read
/// back from the renderer: the specification, which the tests draw.
/// Reading a picture back from a graphics card makes it wait, so it is not
/// for one.
#[derive(Debug, Clone, Copy, Default)]
pub struct Software;

impl<R, P> Frosting<R, P> for Software
where
    R: Renderer + ImportMem + ExportMem + Bind<P> + 'static,
    R::TextureId: Clone + Texture + Send + 'static,
{
    fn blur(
        &mut self,
        renderer: &mut R,
        (picture, size): (&mut P, Size<i32, Physical>),
        blur: &Blur,
        made: &mut Option<Box<dyn Any>>,
    ) -> bool {
        let whole = Rectangle::<i32, Buffer>::from_size((size.w, size.h).into());
        let read = renderer.bind(picture).ok().and_then(|framebuffer| {
            let read = renderer.copy_framebuffer(&framebuffer, whole, Fourcc::Abgr8888);
            read.ok()
        });
        let pixels = read
            .as_ref()
            .and_then(|read| renderer.map_texture(read).ok());
        let blurred = pixels.map(|pixels| {
            let (width, height) = (size.w.unsigned_abs(), size.h.unsigned_abs());
            blur.apply(pixels, (width, height))
        });
        blurred.is_some_and(|blurred| {
            let kept = made.as_mut().and_then(|made| made.downcast_mut::<Made>());
            if let Some(Made(buffer, _)) = kept {
                let mut context = buffer.render();
                let drawn = context.draw(|into| {
                    for (to, from) in into.iter_mut().zip(&blurred) {
                        *to = *from;
                    }
                    Ok::<_, std::convert::Infallible>(vec![whole])
                });
                drawn.is_ok()
            } else {
                let buffer = MemoryRenderBuffer::from_slice(
                    &blurred,
                    Fourcc::Abgr8888,
                    (size.w, size.h),
                    1,
                    Transform::Normal,
                    None,
                );
                *made = Some(Box::new(Made(buffer, size)));
                true
            }
        })
    }

    fn element(
        &self,
        renderer: &mut R,
        made: &dyn Any,
        (area, scale, opacity): (Rectangle<i32, Physical>, f64, f32),
    ) -> Option<Rc<dyn RenderElement<R>>> {
        let made = made.downcast_ref::<Made>();
        let element = made.and_then(|Made(buffer, made)| {
            // All of what was made, drawn as large as `area`, whatever size
            // it was made.
            let size = area.size.to_f64().to_logical(scale).to_i32_round();
            let whole = Rectangle::from_size((f64::from(made.w), f64::from(made.h)).into());
            let at = area.loc.to_f64();
            let kind = Kind::Unspecified;
            let made = MemoryRenderBufferRenderElement::from_buffer(
                renderer,
                at,
                buffer,
                Some(opacity),
                Some(whole),
                Some(size),
                kind,
            );
            made.ok()
        });
        element.map(|element| Rc::new(element) as Rc<dyn RenderElement<R>>)
    }
}

/// What [`Software`] makes: what it blurred, and how many pixels large.
struct Made(MemoryRenderBuffer, Size<i32, Physical>);

/// What a [`Frosting`] draws, among what the compositor draws.
pub(crate) struct Frosted<R: Renderer>(Rc<dyn RenderElement<R>>);

impl<R: Renderer> smithay::backend::renderer::element::Element for Frosted<R> {
    fn id(&self) -> &Id {
        self.0.id()
    }

    fn current_commit(&self) -> CommitCounter {
        self.0.current_commit()
    }

    fn src(&self) -> Rectangle<f64, Buffer> {
        self.0.src()
    }

    fn transform(&self) -> Transform {
        self.0.transform()
    }

    fn geometry(&self, scale: Scale<f64>) -> Rectangle<i32, Physical> {
        self.0.geometry(scale)
    }

    fn damage_since(
        &self,
        scale: Scale<f64>,
        commit: Option<CommitCounter>,
    ) -> DamageSet<i32, Physical> {
        self.0.damage_since(scale, commit)
    }

    fn opaque_regions(&self, scale: Scale<f64>) -> OpaqueRegions<i32, Physical> {
        self.0.opaque_regions(scale)
    }

    fn alpha(&self) -> f32 {
        self.0.alpha()
    }
}

impl<R: Renderer> RenderElement<R> for Frosted<R> {
    fn draw(
        &self,
        frame: &mut R::Frame<'_, '_>,
        src: Rectangle<f64, Buffer>,
        dst: Rectangle<i32, Physical>,
        damage: &[Rectangle<i32, Physical>],
        opaque_regions: &[Rectangle<i32, Physical>],
    ) -> Result<(), R::Error> {
        self.0.draw(frame, src, dst, damage, opaque_regions)
    }
}

/// The most a blur made otherwise may differ from the software's, in any
/// channel of any pixel, and be taken for it: what rounding each pass, and
/// how finely a graphics card weighs the pixels it samples between, make
/// of it.
const ROUNDING: u8 = 4;

/// How large the picture `frosting` is tried on is, and how far it is
/// blurred: twice halved, so that a pass down and one up each draw from
/// what another drew.
const TRIED: (i32, i32) = (48, 32);
const TRIED_BLUR: u32 = 6;

/// Why a blur is not kept for glass, for the user to be told in their
/// language.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Unlike {
    /// It could not be made, for this, in the words of what failed.
    Unmade(String),
    /// It could not blur a picture to be tried.
    Untried,
    /// It blurred the picture otherwise than it should, by as much as this
    /// in 255.
    Otherwise(u8),
}

/// Whether `frosting` blurs as [`Software`] does, within rounding: a small
/// picture with sharp edges, of colours and of what can be seen through, is
/// blurred by it, drawn, and read back. If not, why not.
pub(crate) fn check<R, P>(renderer: &mut R, frosting: &mut dyn Frosting<R, P>) -> Result<(), Unlike>
where
    R: Renderer + ImportAll + ImportMem + ExportMem + Offscreen<P> + Bind<P>,
    R::TextureId: Clone + Texture + Send + 'static,
{
    let (width, height) = (TRIED.0.unsigned_abs(), TRIED.1.unsigned_abs());
    let size = Size::<i32, Physical>::from(TRIED);
    let bytes = tried((width, height));
    let buffer =
        MemoryRenderBuffer::from_slice(&bytes, Fourcc::Abgr8888, TRIED, 1, Transform::Normal, None);
    let shown = MemoryRenderBufferRenderElement::from_buffer(
        renderer,
        Point::default(),
        &buffer,
        None,
        None,
        None,
        Kind::Unspecified,
    );
    let picture = renderer.create_buffer(Fourcc::Abgr8888, (size.w, size.h).into());
    let result = renderer.create_buffer(Fourcc::Abgr8888, (size.w, size.h).into());
    let ready = Blur::new(TRIED_BLUR).zip(shown.ok());
    let ready = ready.zip(picture.ok()).zip(result.ok());
    let tried = ready.and_then(|(((blur, shown), mut picture), mut result)| {
        let mut made = None;
        let blurred = drawn(renderer, shown, (&mut picture, size))
            && frosting.blur(renderer, (&mut picture, size), &blur, &mut made);
        let element = made.as_deref().filter(|_| blurred).and_then(|made| {
            let whole = (Rectangle::from_size(size), 1.0, 1.0);
            frosting.element(renderer, made, whole)
        });
        let shown = element.filter(|element| {
            let element = Frosted(Rc::clone(element));
            drawn(renderer, element, (&mut result, size))
        });
        let read = shown.and_then(|_| read(renderer, (&mut result, size)));
        read.map(|read| (blur.apply(&bytes, (width, height)), read))
    });
    let Some((expected, made)) = tried else {
        return Err(Unlike::Untried);
    };
    let most = expected
        .iter()
        .zip(&made)
        .map(|(expected, made)| expected.abs_diff(*made))
        .max()
        .unwrap_or_default();
    if made.len() == expected.len() && most <= ROUNDING {
        Ok(())
    } else {
        Err(Unlike::Otherwise(most))
    }
}

/// Whether `element` was drawn into `into`, `size` large, by itself, on
/// nothing.
fn drawn<R, P, E>(renderer: &mut R, element: E, (into, size): (&mut P, Size<i32, Physical>)) -> bool
where
    R: Renderer + Bind<P>,
    E: RenderElement<R>,
{
    let mut tracker = OutputDamageTracker::new(size, 1.0, Transform::Normal);
    renderer.bind(into).is_ok_and(|mut framebuffer| {
        let none = Color32F::TRANSPARENT;
        let drawn = tracker.render_output(renderer, &mut framebuffer, 0, &[element], none);
        drawn.is_ok()
    })
}

/// What `from`, `size` large, holds, read back.
fn read<R, P>(renderer: &mut R, (from, size): (&mut P, Size<i32, Physical>)) -> Option<Vec<u8>>
where
    R: Renderer + ExportMem + Bind<P>,
{
    let framebuffer = renderer.bind(from).ok();
    let read = framebuffer.and_then(|framebuffer| {
        let area = Rectangle::from_size((size.w, size.h).into());
        renderer
            .copy_framebuffer(&framebuffer, area, Fourcc::Abgr8888)
            .ok()
    });
    read.and_then(|read| renderer.map_texture(&read).ok().map(<[u8]>::to_vec))
}

/// The picture a frosting is tried on, `width` by `height`, its pixels red,
/// green, blue and alpha, premultiplied: a third red; a third white above
/// and nothing below; and a third blue, half seen through.
fn tried((width, height): (u32, u32)) -> Vec<u8> {
    let mut bytes = Vec::new();
    for y in 0..height {
        for x in 0..width {
            let pixel = match (x * 3 / width, y * 2 / height) {
                (0, _) => [255, 0, 0, 255],
                (1, 0) => [255, 255, 255, 255],
                (1, _) => [0, 0, 0, 0],
                _ => [0, 0, 128, 128],
            };
            bytes.extend(pixel);
        }
    }
    bytes
}

/// The least glass is blurred, in units of layout, whatever the theme
/// asks: glass is never see-through and not blurred (DESIGN.md). Less
/// leaves what is behind sharp enough to be read, and a bright line in a
/// wallpaper along the edge of the screen, under a panel, a line still;
/// this much spreads it over about a panel's height, a glow. It is half
/// of what the built-in theme blurs glass by.
const LEAST_BLUR: u32 = 16;

/// A sheet of glass in a scene being laid out.
#[derive(Debug, Clone)]
pub(crate) struct Pane {
    /// Which sheet it is, from one frame to the next.
    key: u64,
    /// Where its glass goes in what is drawn, counted from the top down:
    /// under its part's own pixels.
    pub(crate) at: usize,
    /// Where what is behind it begins: under its part's shadow too, which
    /// is part of it and not behind it.
    pub(crate) under: usize,
    /// Where it is, in pixels of the output.
    area: Rectangle<i32, Physical>,
    /// What of that it takes.
    shape: Shape,
    /// How far what is behind it is blurred, in pixels.
    blur: u32,
    /// The colour it is solid in where it is not blurred; none for glass a
    /// program asked for, which is then left as the program drew it.
    color: Option<Color>,
    /// How much of it there is to see as its part comes or goes, from 0 to
    /// 1.
    opacity: f32,
}

impl Pane {
    /// The glass under a part drawn as `style`, at `area` in the space, if
    /// the theme makes it glass: blurred, and with a background that can be
    /// seen through. `key` tells it from others; `at` and `under` are as a
    /// pane's are.
    ///
    /// It is within the part's border, as CSS's `background-clip:
    /// padding-box` has it: a border seen through, as the hairline is, lies
    /// over the part's shadow and what is behind, rather than over glass
    /// that shows what is behind without the shadow, a bright ring between
    /// the shadow and the part.
    pub(crate) fn of(
        style: &Style,
        (area, view): (Rectangle<i32, Logical>, View),
        (key, at, under): (u64, usize, usize),
        opacity: f32,
    ) -> Option<Self> {
        let glass = style.blur > 0 && style.see_through();
        let pixels = |units: u32| view.scale.pixels(units.cast_signed()).unsigned_abs();
        // Within its border, its corners as much the less round.
        let border = style.border.widths();
        let area = view.pixels(Rectangle::new(
            area.loc + Point::from((border.left.cast_signed(), border.top.cast_signed())),
            // Nothing, not less, for a part no larger than its border, as
            // one laid out at no size yet.
            Size::from((
                (area.size.w - (border.left + border.right).cast_signed()).max(0),
                (area.size.h - (border.top + border.bottom).cast_signed()).max(0),
            )),
        ));
        let thinnest = border
            .top
            .min(border.right)
            .min(border.bottom)
            .min(border.left);
        glass.then(|| Self {
            key,
            at,
            under,
            area,
            shape: Shape::Rounded {
                radius: view
                    .scale
                    .pixels(style.radius.saturating_sub(thinnest).cast_signed()),
                below: true,
            },
            blur: pixels(style.blur.max(LEAST_BLUR)),
            color: Some(style.ground()),
            opacity,
        })
    }

    /// The glass a program asked for behind it, within `strips`, in pixels
    /// of the output, blurred by `blur` units of `view`; none if there is
    /// nothing within them. It has no tint: the program draws its own.
    pub(crate) fn behind(
        strips: Vec<Rectangle<i32, Physical>>,
        (blur, view): (u32, View),
        (key, at, under): (u64, usize, usize),
        opacity: f32,
    ) -> Option<Self> {
        let area = strips.iter().copied().reduce(Rectangle::merge);
        let blur = view.scale.pixels(blur.max(LEAST_BLUR).cast_signed());
        area.map(|area| Self {
            key,
            at,
            under,
            area,
            shape: Shape::Asked(strips),
            blur: blur.unsigned_abs(),
            color: None,
            opacity,
        })
    }

    /// Glass over the whole of `area` of `view`, which blurs all that is
    /// under it in what is drawn by `blur` units, and is solid in `color`,
    /// as wholly as it is given, where it cannot be blurred: what a window
    /// to be blurred in pictures is under in them, from `at`.
    pub(crate) fn veiling(
        (area, view): (Rectangle<i32, Logical>, View),
        (blur, color): (u32, Color),
        (key, at): (u64, usize),
    ) -> Self {
        let area = view.pixels(area);
        Self {
            key,
            at,
            under: at,
            area,
            shape: Shape::Rounded {
                radius: 0,
                below: true,
            },
            blur: view.scale.pixels(blur.cast_signed()).unsigned_abs(),
            color: Some(color),
            opacity: 1.0,
        }
    }

    /// The same, with what is behind it beginning at `under`.
    pub(crate) fn under(self, under: usize) -> Self {
        Self { under, ..self }
    }

    /// The same, with its top corners rounded by `radius` pixels and its
    /// bottom ones square, as a titlebar is over its window.
    pub(crate) fn rounded_above(self, radius: i32) -> Self {
        Self {
            shape: Shape::Rounded {
                radius,
                below: false,
            },
            ..self
        }
    }

    /// The same, made as large as `around` says about its point, as its
    /// part is as it comes and goes. Its corners are rounded as much, which
    /// at the sizes a part passes through does not show.
    pub(crate) fn scaled(self, around: Around) -> Self {
        let shape = match self.shape {
            Shape::Asked(strips) => {
                let strips = strips
                    .into_iter()
                    .map(|strip| scaling::scaled(strip, around));
                Shape::Asked(strips.collect())
            }
            rounded @ Shape::Rounded { .. } => rounded,
        };
        Self {
            area: scaling::scaled(self.area, around),
            shape,
            ..self
        }
    }

    /// The same, told apart by `from` from the sheet it was while what it
    /// is the glass of was there, so that something fading out as another
    /// like it comes in keeps its own picture.
    pub(crate) fn apart(self, from: &impl Hash) -> Self {
        Self {
            key: key(&(self.key, from)),
            ..self
        }
    }
}

/// What of its area a sheet of glass takes.
#[derive(Debug, Clone)]
enum Shape {
    /// All of it, with its corners rounded by `radius` pixels: all four, or
    /// the top two alone where not `below`.
    Rounded { radius: i32, below: bool },
    /// The parts a program asked for, in pixels of the output, which do
    /// not overlap.
    Asked(Vec<Rectangle<i32, Physical>>),
}

impl Shape {
    /// What it takes of `area`, as strips, into `strips`, which are
    /// emptied first.
    fn strips(&self, area: Rectangle<i32, Physical>, strips: &mut Vec<Rectangle<i32, Physical>>) {
        match *self {
            Self::Rounded {
                radius,
                below: true,
            } => corners::rounded_into(area, radius, strips),
            Self::Rounded {
                radius,
                below: false,
            } => corners::rounded_above_into(area, radius, strips),
            Self::Asked(ref asked) => {
                strips.clear();
                strips.extend_from_slice(asked);
            }
        }
    }
}

/// What tells a sheet of glass from another, from one frame to the next,
/// made from what it is the glass of.
pub(crate) fn key(of: &impl Hash) -> u64 {
    let mut hasher = DefaultHasher::new();
    of.hash(&mut hasher);
    hasher.finish()
}

/// A scene laid out: what is drawn, from the top down; the sheets of glass
/// in it; and where the desktop begins in it, which is what is behind
/// everything else.
pub(crate) struct Scene<R>
where
    R: Renderer + ImportAll + ImportMem,
    R::TextureId: Clone + Texture + Send + 'static,
{
    pub(crate) elements: Vec<Element<R>>,
    pub(crate) panes: Vec<Pane>,
    pub(crate) desktop: usize,
}

/// The screen a scene is drawn on: its name, how large it is in pixels,
/// and how many pixels it has to a unit of layout.
pub(crate) type Screen<'a> = (&'a str, Size<i32, Physical>, f64);

/// Glass, and what it keeps between frames.
#[derive(Debug, Default)]
pub(crate) struct Glass {
    /// What each sheet keeps, by the screen it is on and its key. A
    /// screen goes by its name's [`key`], as a sheet goes by its own:
    /// one made from the name would be made anew each turn.
    kept: HashMap<(u64, u64), Kept>,
    /// The desktop of each screen, blurred, by the screen's name's key and
    /// by how far it is blurred, in pixels: one kept for the screen alone was
    /// thrown away by each of two sheets that blur by other amounts, on
    /// every drawing, each blurring the whole screen again and so damaging
    /// it, without end.
    desktops: HashMap<(u64, u32), Option<Picture>>,
    /// How many blurs have been made.
    blurs: u64,
    /// The list the last scene's sheets came in, emptied, for the next
    /// scene's: made once rather than each time a sheet is drawn.
    spare: Vec<Pane>,
}

/// What a sheet keeps from one frame to the next.
#[derive(Debug, Default)]
struct Kept {
    /// What is behind it, blurred, if it is not taken from the desktop's.
    behind: Option<Picture>,
    /// It, solid.
    solid: SolidColorBuffer,
    /// The names its strips go by.
    names: Names,
    /// What it takes, as strips, kept so as to be made only once.
    strips: Vec<Rectangle<i32, Physical>>,
}

/// A picture of what is behind glass, blurred: what it was drawn into, half
/// as large as what it is of, the tracker that says when what it is of
/// changes, the blur, and what the frosting made of it, blurred, once it
/// has, which is drawn as large as what it is of.
#[derive(Debug)]
struct Picture {
    /// What of the screen it is of, in pixels.
    area: Rectangle<i32, Physical>,
    blur: Blur,
    target: Box<dyn Held>,
    tracker: OutputDamageTracker,
    made: Option<Box<dyn Any>>,
    /// How many blurs it has made that have not been counted yet.
    blurs: u64,
    /// What was under it when it was last drawn, with where it was and
    /// what it was drawn over: it is drawn again only once that changes,
    /// and not looked at by its tracker until then.
    seen: (Vec<Under>, Rectangle<i32, Physical>, Color32F),
    /// What is under it now, made in the place of what was, so that
    /// looking makes nothing anew.
    looking: Vec<Under>,
}

/// What of an element under glass says whether it has changed: which it is,
/// its commit, where it is, what of it is drawn, how much of it is seen and
/// how it is turned.
type Under = (
    Id,
    CommitCounter,
    Rectangle<i32, Physical>,
    Rectangle<f64, Buffer>,
    u32,
    Transform,
);

impl Glass {
    /// How many blurs have been made since the compositor started.
    pub(crate) const fn blurs(&self) -> u64 {
        self.blurs
    }

    /// An empty list for the sheets of the next scene, the one the last
    /// came in, so that it is not made anew.
    pub(crate) fn panes(&mut self) -> Vec<Pane> {
        std::mem::take(&mut self.spare)
    }

    /// What `scene` draws on `screen`, with the glass of each of its sheets
    /// put under its part: blurred by `frosting`, or solid if there is none,
    /// if `solid`, or if it cannot be blurred. `behind` is what is drawn
    /// where nothing else is.
    pub(crate) fn frost<R, P>(
        &mut self,
        renderer: &mut R,
        screen: Screen<'_>,
        scene: Scene<R>,
        (behind, solid): (Color32F, bool),
        frosting: Option<&mut (dyn Frosting<R, P> + '_)>,
    ) -> Vec<Element<R>>
    where
        R: Renderer + ImportAll + ImportMem + ExportMem + Offscreen<P> + Bind<P>,
        R::TextureId: Clone + Texture + Send + 'static,
        P: std::fmt::Debug + 'static,
    {
        let Scene {
            mut elements,
            mut panes,
            mut desktop,
        } = scene;
        let (name, ..) = screen;
        let here = key(&name);
        self.kept
            .retain(|(on, key), _| *on != here || panes.iter().any(|pane| pane.key == *key));
        self.desktops
            .retain(|(on, blur), _| *on != here || panes.iter().any(|pane| pane.blur == *blur));
        // The deepest first, so that what is put in leaves what is above it
        // where it was.
        panes.sort_by_key(|pane| std::cmp::Reverse(pane.at));
        let mut frosting = frosting.filter(|_| !solid);
        for index in 0..panes.len() {
            let pane = panes[index].clone();
            let at = pane.at.min(elements.len());
            let added = self.glass::<R, P>(
                renderer,
                screen,
                (&pane, &mut elements, desktop),
                (behind, frosting.as_deref_mut()),
            );
            for above in &mut panes[index + 1..] {
                above.under += added * usize::from(above.under >= at);
            }
            desktop += added * usize::from(desktop >= at);
        }
        panes.clear();
        self.spare = panes;
        elements
    }

    /// Puts the glass of `pane` in `elements`, where the pane says, with the
    /// desktop from `desktop` on, cut to its corners: what is behind it
    /// blurred by `frosting` if there is one and it can, else solid.
    /// Returns how many elements it came to.
    fn glass<R, P>(
        &mut self,
        renderer: &mut R,
        (name, size, scale): Screen<'_>,
        (pane, elements, desktop): (&Pane, &mut Vec<Element<R>>, usize),
        (behind, frosting): (Color32F, Option<&mut (dyn Frosting<R, P> + '_)>),
    ) -> usize
    where
        R: Renderer + ImportAll + ImportMem + ExportMem + Offscreen<P> + Bind<P>,
        R::TextureId: Clone + Texture + Send + 'static,
        P: std::fmt::Debug + 'static,
    {
        let here = key(&name);
        let mut kept = self.kept.remove(&(here, pane.key)).unwrap_or_default();
        // What is behind it is drawn half as large, and blurred half as far
        // in its pixels: as wide a blur, from a quarter of the pixels.
        let blur = frosting.zip(Blur::new(pane.blur.div_ceil(2)));
        let blurred = blur.and_then(|(frosting, blur)| {
            let reach = i32::try_from(blur.reach().saturating_mul(2)).unwrap_or(i32::MAX);
            // Within the screen: beyond it is what is inside it, mirrored, as
            // it is of the desktop blurred.
            let needed = Rectangle::new(
                pane.area.loc - Point::from((reach, reach)),
                pane.area.size + Size::from((reach * 2, reach * 2)),
            );
            let around = needed
                .intersection(Rectangle::from_size(size))
                .unwrap_or_default();
            // Anything but the desktop behind it, as far round as the blur
            // reaches, and it is blurred by itself; else it takes its part
            // of the desktop blurred.
            let under = elements.get(pane.under..).unwrap_or_default();
            let between = desktop.saturating_sub(pane.under).min(under.len());
            let covered = under[..between]
                .iter()
                .any(|element| element.geometry(scale.into()).overlaps(around));
            let (slot, area, under) = if covered {
                (&mut kept.behind, room(needed, size), under)
            } else {
                let slot = self.desktops.entry((here, pane.blur)).or_default();
                let desktop = elements.get(desktop..).unwrap_or_default();
                (slot, Rectangle::from_size(size), desktop)
            };
            let had = slot.take().filter(|had| had.is_for(area.size, blur));
            let picture = had.or_else(|| Picture::new::<R, P>(renderer, (area, blur), scale));
            *slot = picture.map(|mut picture| {
                picture.area = area;
                let drawing = (under, behind, scale);
                let blurred = picture.draw::<R, P>(renderer, drawing, &mut *frosting);
                picture.blurs += u64::from(blurred);
                picture
            });
            slot.as_mut().and_then(|picture| {
                self.blurs += std::mem::take(&mut picture.blurs);
                let at = (picture.area, scale, pane.opacity);
                let made = picture.made.as_deref();
                made.and_then(|made| frosting.element(renderer, made, at))
            })
        });
        let solid = pane.color.map(|tint| Color {
            alpha: u8::MAX,
            ..tint
        });
        let logical = pane.area.size.to_f64().to_logical(scale).to_i32_round();
        if let Some(solid) = solid {
            kept.solid.update(logical, color(solid));
        }
        pane.shape.strips(pane.area, &mut kept.strips);
        // Added at the end and turned into place, which makes nothing anew
        // where there is room, as a list of its own to put in would.
        let before = elements.len();
        for (index, &strip) in kept.strips.iter().enumerate() {
            let frosted = blurred.as_ref().and_then(|blurred| {
                let whole = Frosted(Rc::clone(blurred));
                let cut = Strip::of(whole, scale, strip, index, &kept.names);
                cut.map(Element::Frosted)
            });
            // Glass a program asked for that cannot be blurred is not
            // drawn at all.
            let element = frosted.or_else(|| {
                solid?;
                let kind = Kind::Unspecified;
                let at = pane.area.loc;
                let whole = SolidColorRenderElement::from_buffer(
                    &kept.solid,
                    at,
                    scale,
                    pane.opacity,
                    kind,
                );
                Strip::of(whole, scale, strip, index, &kept.names).map(Element::Tinted)
            });
            elements.extend(element);
        }
        self.kept.insert((here, pane.key), kept);
        let added = elements.len() - before;
        let at = pane.at.min(before);
        elements[at..].rotate_right(added);
        added
    }
}

impl Picture {
    /// A picture to draw what is behind glass into, of `area` of the screen,
    /// to be blurred by `blur`; none if the renderer cannot make one, or the
    /// area has nothing in it, as a screen that is not there yet has none:
    /// a picture of nothing is read back as memory that is not there.
    fn new<R, P>(
        renderer: &mut R,
        (area, blur): (Rectangle<i32, Physical>, Blur),
        scale: f64,
    ) -> Option<Self>
    where
        R: Offscreen<P>,
        P: std::fmt::Debug + 'static,
    {
        if area.is_empty() {
            return None;
        }
        let halved = halved(area.size);
        let size = Size::<i32, Buffer>::from((halved.w, halved.h));
        let target = renderer.create_buffer(Fourcc::Abgr8888, size).ok();
        target.map(|target| Self {
            area,
            blur,
            target: Box::new(target),
            tracker: OutputDamageTracker::new(halved, scale, Transform::Normal),
            made: None,
            blurs: 0,
            seen: (Vec::new(), Rectangle::default(), Color32F::TRANSPARENT),
            looking: Vec::new(),
        })
    }

    /// Whether it can be drawn again for what is `size` large, blurred by
    /// `blur`.
    fn is_for(&self, size: Size<i32, Physical>, blur: Blur) -> bool {
        self.area.size == size && self.blur == blur
    }

    /// Draws `under` into it, over `behind`, on a screen of `scale`
    /// pixels to a unit, and has `frosting` blur it again if that changed
    /// anything; whether it did. If nothing under it changed since it was
    /// last blurred, it is not drawn again.
    fn draw<R, P>(
        &mut self,
        renderer: &mut R,
        (under, behind, scale): (&[Element<R>], Color32F, f64),
        frosting: &mut dyn Frosting<R, P>,
    ) -> bool
    where
        R: Renderer + ImportAll + ImportMem + Bind<P>,
        R::TextureId: Clone + Texture + Send + 'static,
        P: std::fmt::Debug + 'static,
    {
        let area = self.area;
        self.looking.clear();
        self.looking.extend(under.iter().filter_map(|element| {
            let geometry = element.geometry(scale.into());
            geometry.overlaps(area).then(|| {
                let seen = (element.alpha().to_bits(), element.transform());
                (
                    element.id().clone(),
                    element.current_commit(),
                    geometry,
                    element.src(),
                    seen.0,
                    seen.1,
                )
            })
        }));
        let (seen, was, drawn_over) = &mut self.seen;
        let now = (&self.looking, area, behind);
        if self.made.is_some() && (&*seen, *was, *drawn_over) == now {
            return false;
        }
        std::mem::swap(seen, &mut self.looking);
        (*was, *drawn_over) = (area, behind);
        // Made half as large about its corner, which is then put at the
        // picture's.
        let corner = Point::from((-self.area.loc.x, -self.area.loc.y));
        let half = Scale::from(0.5);
        let moved: Vec<_> = under
            .iter()
            .map(|element| {
                let made = RescaleRenderElement::from_element(element, self.area.loc, half);
                RelocateRenderElement::from_element(made, corner, Relocate::Relative)
            })
            .collect();
        let size = halved(self.area.size);
        // Something under it changed, or it was never blurred: what the
        // tracker says to draw again is drawn, and it is blurred again.
        let tracker = &mut self.tracker;
        let (blur, made) = (&self.blur, &mut self.made);
        let target = (&mut *self.target as &mut dyn Any).downcast_mut::<P>();
        target.is_some_and(|target| {
            let drawn = renderer.bind(&mut *target).ok().map(|mut framebuffer| {
                let drawn = tracker.render_output(renderer, &mut framebuffer, 1, &moved, behind);
                drawn.is_ok()
            });
            drawn == Some(true) && frosting.blur(renderer, (target, size), blur, made)
        })
    }
}

/// How far apart the sizes of the pictures of what is behind glass are, in
/// pixels: one is kept while what it is needed for grows or shrinks within
/// a step of it, as a part does coming in or going, and moves.
const STEP: i32 = 64;

/// What of a screen `screen` large is drawn behind glass that needs
/// `needed` of it: as large as that rounded up to a whole number of steps,
/// so that a picture made for it is kept while it moves and changes size a
/// little, and moved to be within the screen rather than cut by it, but no
/// larger than the screen. What it takes in beyond `needed` is what is
/// there, beyond the reach of the blur.
fn room(needed: Rectangle<i32, Physical>, screen: Size<i32, Physical>) -> Rectangle<i32, Physical> {
    let stepped = |length: i32, most: i32| ((length + STEP - 1) / STEP * STEP).min(most);
    let size = Size::from((
        stepped(needed.size.w, screen.w),
        stepped(needed.size.h, screen.h),
    ));
    let within = |at: i32, length: i32, most: i32| at.min(most - length).max(0);
    let loc = Point::from((
        within(needed.loc.x, size.w, screen.w),
        within(needed.loc.y, size.h, screen.h),
    ));
    Rectangle::new(loc, size)
}

/// `size` made half as large, rounded up, as what is behind glass is drawn.
fn halved(size: Size<i32, Physical>) -> Size<i32, Physical> {
    Size::from(((size.w + 1) / 2, (size.h + 1) / 2))
}

#[cfg(test)]
mod tests {
    use omorfos_config::{Color, Edges, Line};

    use super::*;
    use crate::Scale;

    /// What `pane` takes, as strips, made into strips that were something
    /// else before, as kept ones are.
    fn strips_of(pane: &Pane) -> Vec<Rectangle<i32, Physical>> {
        let mut strips = vec![Rectangle::new((1, 2).into(), (3, 4).into()); 40];
        pane.shape.strips(pane.area, &mut strips);
        strips
    }
    #[test]
    fn what_is_drawn_behind_glass_keeps_its_size_as_the_glass_moves_across_the_screens_edge() {
        let screen = Size::from((640, 480));
        let needed = |x: i32| Rectangle::new((x, 100).into(), (150, 70).into());
        let rooms: Vec<_> = (560..600)
            .step_by(10)
            .map(|x| room(needed(x), screen))
            .collect();
        for (room, x) in rooms.iter().zip((560..600).step_by(10)) {
            assert_eq!(room.size, Size::from((192, 128)), "a whole number of steps");
            assert!(
                room.contains_rect(
                    needed(x)
                        .intersection(Rectangle::from_size(screen))
                        .unwrap()
                )
            );
            assert_eq!(
                room.loc.x + room.size.w,
                640,
                "within the screen, at its edge"
            );
        }
        // And no larger than the screen.
        let all = room(Rectangle::new((-50, -50).into(), (700, 500).into()), screen);
        assert_eq!(all, Rectangle::from_size(screen));
    }

    #[test]
    fn glass_made_smaller_with_its_part_is_smaller_about_the_same_point() {
        let view = View {
            origin: Point::from((0, 0)),
            scale: Scale::ONE,
        };
        let halved = (Point::from((100, 100)), 0.5);
        let strips = vec![Rectangle::new((0, 0).into(), (200, 100).into())];
        let asked = Pane::behind(strips, (24, view), (1, 0, 0), 1.0).unwrap();
        let asked = asked.scaled(halved);
        let half = Rectangle::new((50, 50).into(), (100, 50).into());
        assert_eq!(asked.area, half);
        assert_eq!(strips_of(&asked), [half]);
        let style = Style {
            background: Color::rgba(0, 0, 0, 128),
            blur: 24,
            radius: 8,
            ..Style::NONE
        };
        let area = Rectangle::new((0, 0).into(), (200, 100).into());
        let tinted = Pane::of(&style, (area, view), (2, 0, 0), 1.0).unwrap();
        let tinted = tinted.scaled(halved);
        assert_eq!(tinted.area, half);
        let rounded = corners::rounded(half, 8);
        assert_eq!(strips_of(&tinted), rounded, "as round as before");
    }

    #[test]
    fn glass_is_within_its_parts_border_so_the_border_lies_over_the_shadow() {
        let view = View {
            origin: Point::from((0, 0)),
            scale: Scale::ONE,
        };
        let hairline = Line {
            width: 1,
            color: Color::rgba(255, 255, 255, 20),
        };
        let style = Style {
            background: Color::rgba(0, 0, 0, 200),
            blur: 24,
            radius: 12,
            border: Edges::all(hairline),
            ..Style::NONE
        };
        let area = Rectangle::new((10, 20).into(), (200, 100).into());
        let pane = Pane::of(&style, (area, view), (3, 0, 0), 1.0).unwrap();
        let inside = Rectangle::new((11, 21).into(), (198, 98).into());
        assert_eq!(pane.area, inside, "within the hairline");
        assert_eq!(
            strips_of(&pane),
            corners::rounded(inside, 11),
            "its corners as much the less round"
        );
        // A border thicker on one side takes that much of it.
        let thick = Style {
            border: Edges {
                left: Line {
                    width: 4,
                    ..hairline
                },
                ..Edges::all(hairline)
            },
            ..style
        };
        let pane = Pane::of(&thick, (area, view), (3, 0, 0), 1.0).unwrap();
        let inside = Rectangle::new((14, 21).into(), (195, 98).into());
        assert_eq!(pane.area, inside);
        // A part laid out at no size, or no larger than its border, has
        // glass of no size, and nothing panics.
        for size in [(0, 0), (1, 1), (2, 2)] {
            let area = Rectangle::new((10, 20).into(), size.into());
            let pane = Pane::of(&style, (area, view), (3, 0, 0), 1.0).unwrap();
            assert_eq!(pane.area.size, (0, 0).into(), "{size:?}");
        }
    }
}
