//! The sealed prompt: what asks for a secret, such as the administrator's
//! password, shown so that no program can imitate it.
//!
//! It is a surface on the overlay layer of a program with the `ask` role.
//! While one is up the compositor dims everything else, which no program
//! can do to the screen, and gives the keyboard to the prompt alone: no
//! binding, no other program and no input method sees a key, and the
//! pointer reaches nothing else. A window that draws a password box is
//! just a window, with the desktop bright round it.
//!
//! See `docs/adr/0037-who-may-do-what.md` and `docs/adr/0048-asking-for-a-secret.md`.

use omorfos_config::{Part, States};
use omorfos_ui::Area;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::utils::with_renderer_surface_state;
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::desktop::{LayerSurface, WindowSurfaceType, layer_map_for_output};
use smithay::output::Output;
use smithay::reexports::wayland_server::Resource;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Point, Rectangle, Size};
use smithay::wayland::compositor::{RectangleKind, SurfaceAttributes, with_states};
use smithay::wayland::shell::wlr_layer::Layer;

use crate::Scale;
use crate::compositor::{Compositor, Element, View, color};
use crate::glass::{self, Pane};
use crate::roles::Roles;
use crate::shadows::Shadowing;
use crate::surfaces;

/// What is drawn round a prompt that asks for a secret.
#[derive(Debug)]
pub(crate) struct Seal {
    /// What dims each screen.
    dims: Vec<(Output, SolidColorBuffer)>,
    /// The shadow the prompt's box casts on the dim, as a question's.
    shadow: Option<Shadowing>,
    /// Preallocated scratch space for prompts up besides the active one,
    /// reused across turns so keyboard checks allocate nothing (#333).
    pub(crate) others: Vec<WlSurface>,
}

impl Default for Seal {
    fn default() -> Self {
        Self {
            dims: Vec::new(),
            shadow: None,
            others: Vec::with_capacity(4),
        }
    }
}

/// Whether `layer` is a prompt that asks for a secret: its program has
/// the role.
fn asks(layer: &LayerSurface) -> bool {
    let client = layer.wl_surface().client();
    Compositor::roles(client.as_ref()).has(Roles::ASK)
}

/// Where the prompt's box is on its surface of `size`: within the bounds
/// of the region it takes the pointer in, as it keeps room beside the box
/// to shake it in and moves that region with the box; the whole surface
/// where it says no region, as other panels are taken to be.
fn boxed(surface: &WlSurface, size: Size<i32, Logical>) -> Rectangle<i32, Logical> {
    let whole = Rectangle::from_size(size);
    let region = with_states(surface, |states| {
        let mut attributes = states.cached_state.get::<SurfaceAttributes>();
        attributes.current().input_region.clone()
    });
    let rects = region.iter().flat_map(|region| region.rects.iter());
    let added = rects.filter(|(kind, _)| matches!(kind, RectangleKind::Add));
    let bounds = added.map(|(_, rect)| *rect).reduce(Rectangle::merge);
    bounds
        .and_then(|bounds| bounds.intersection(whole))
        .unwrap_or(whole)
}

impl Compositor {
    /// The prompt that asks for a secret, if one is up, the screen it is on
    /// and where on the screens it is.
    pub(crate) fn sealed(&self) -> Option<(Output, WlSurface, Point<i32, Logical>)> {
        self.heads.iter().find_map(|head| {
            let layers = layer_map_for_output(&head.output);
            let asks = layers.layers_on(Layer::Overlay).find(|layer| asks(layer));
            asks.map(|layer| {
                let within = crate::compositor::layer_origin(&layers, layer);
                let at = head.area().loc + within;
                (head.output.clone(), layer.wl_surface().clone(), at)
            })
        })
    }

    /// Whether the prompt that asks for a secret has a picture on it: until
    /// it has, nobody can see it, and Enter, Escape or a press is meant
    /// for what is on the screen, not taken for its answer (ADR 48).
    pub(crate) fn sealed_drawn(&self) -> bool {
        self.sealed().is_some_and(|(_, surface, _)| {
            with_renderer_surface_state(&surface, |state| state.buffer().is_some()) == Some(true)
        })
    }

    /// Fills `self.seal.others` with the prompts up besides `active`, on
    /// every screen, without allocating when up to four are up (#333).
    pub(crate) fn fill_other_prompts(&mut self, active: Option<&WlSurface>) {
        self.seal.others.clear();
        let Some(active) = active else {
            return;
        };
        for head in &self.heads {
            let layers = layer_map_for_output(&head.output);
            for layer in layers.layers_on(Layer::Overlay) {
                let surface = layer.wl_surface();
                if asks(layer) && surface != active {
                    self.seal.others.push(surface.clone());
                }
            }
        }
    }

    /// What seals the session, if anything does: the screen it is on, where
    /// its box is on the screens, the scale of that screen, and the part
    /// of the theme its box is drawn as. A prompt that asks for a secret,
    /// `dialog.password`, or the question whether to start the machine
    /// again or turn it off, `dialog.question`.
    fn sealing(&self) -> Option<(Output, Area, Scale, Part)> {
        let asking = self.cards.leave.shown.as_ref();
        let asking = asking.filter(|_| self.cards.leave.asked.is_some());
        let asked = asking.map(|asking| {
            let (output, area, scale) = asking.sealed();
            (output, area, scale, Part::Question)
        });
        let prompt = self.sealed_box();
        let prompt = prompt.map(|(output, area, scale)| (output, area, scale, Part::Password));
        prompt.or(asked)
    }

    /// Where the prompt's box is on the screens, if one is up, the screen
    /// it is on and its scale.
    fn sealed_box(&self) -> Option<(Output, Area, Scale)> {
        self.heads.iter().find_map(|head| {
            let layers = layer_map_for_output(&head.output);
            let asks = layers.layers_on(Layer::Overlay).find(|layer| asks(layer));
            asks.map(|layer| {
                let size = layers.layer_geometry(layer).unwrap_or_default().size;
                let within = boxed(layer.wl_surface(), size);
                let at = head.area().loc + crate::compositor::layer_origin(&layers, layer);
                let at = at + within.loc;
                let size = within.size;
                let area = (at.x, at.y, size.w.unsigned_abs(), size.h.unsigned_abs());
                (head.output.clone(), area, head.scale)
            })
        })
    }

    /// Points the pointer at the prompt, if it is over it, and at nothing
    /// otherwise: nothing else is to be reached while it asks.
    pub(crate) fn point_at_sealed(&mut self, time: u32) {
        let point = self.pointer_location;
        let focus = self.heads.iter().find_map(|head| {
            let layers = layer_map_for_output(&head.output);
            let asks = layers.layers_on(Layer::Overlay).find(|layer| asks(layer));
            asks.and_then(|layer| {
                let within = crate::compositor::layer_origin(&layers, layer);
                let origin = head.area().loc + within;
                let under = layer.surface_under(point - origin.to_f64(), WindowSurfaceType::ALL);
                under.map(|(surface, offset)| (surface, (offset + origin).to_f64()))
            })
        });
        self.move_pointer(focus, time);
    }

    /// Keeps the dim of each screen as large as the screen and of the
    /// theme's colour, so that it is the same from one frame to the next
    /// and nothing is drawn again for it; and the shadow the prompt's box
    /// casts, as its part's, where the box is.
    ///
    /// Nothing half done goes on under a prompt: a menu or a drag would
    /// not see the keys or the button that end it.
    pub(crate) fn update_seal(&mut self) {
        if self.sealing().is_some() {
            self.menu = None;
            self.drag = None;
        }
        let theme = &self.store.current().theme;
        let dim = theme.style(Part::Sealed, States::NONE).ground();
        let had = self.seal.shadow.take();
        self.seal.shadow = self.sealing().and_then(|(_, area, scale, part)| {
            let boxed = theme.style(part, States::NONE);
            self.animation.shades.cast(&boxed, scale, area, had)
        });
        let heads = &self.heads;
        let dims = &mut self.seal.dims;
        dims.retain(|(output, _)| heads.iter().any(|head| head.output == *output));
        for head in heads {
            let (output, size) = (&head.output, head.area().size);
            let known = dims.iter().position(|(kept, _)| kept == output);
            let index = known.unwrap_or_else(|| {
                dims.push((output.clone(), SolidColorBuffer::default()));
                dims.len() - 1
            });
            dims[index].1.update(size, color(dim));
        }
    }

    /// While a prompt asks for a secret: on its screen the prompt, its
    /// glass if the theme makes a question glass, and its shadow, over a
    /// dim of every screen, under which is what is shown as ever.
    ///
    /// In a picture for a capture program (`captured`, ADR 119), the sealed
    /// prompt, its glass and its shadow are left out, leaving the dim over
    /// the session behind it while the capture carries on.
    pub(crate) fn sealed_elements<R>(
        &self,
        renderer: &mut R,
        (output, view, captured): (&Output, View, bool),
        (elements, panes): (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        // The question whether to leave, over the dim as a prompt is.
        let asked = self.cards.leave.asked.is_some();
        let asking = self.cards.leave.shown.as_ref();
        let asking = asking.filter(|asking| asked && asking.output == *output);
        let card = asking.and_then(|asking| {
            let at = asking.at.to_f64();
            asking.pixels.element(renderer, at, view, 1.0)
        });
        elements.extend(card);
        // The prompt itself, if it is a program's that asks for a secret —
        // left out of captures so a screen share never shows the box (ADR 119).
        let hide = captured && self.sealed().is_some();
        let prompt = self.sealed().filter(|(on, ..)| !hide && on == output);
        let shown = prompt.into_iter().flat_map(|(_, surface, at)| {
            surfaces::tree(
                renderer,
                &surface,
                view.pixel(at.to_f64()),
                view.scale.factor(),
                1.0,
                Kind::Unspecified,
            )
        });
        elements.extend(shown.map(Element::Surface));
        let Some((on, ..)) = self.sealing() else {
            return;
        };
        // Its glass is under its box, and what is behind that begins under
        // its shadow: the dim, and the session under it.
        let boxed = self.sealing().filter(|_| !hide && on == *output);
        let glass = boxed.and_then(|(_, (x, y, width, height), _, part)| {
            let area = Rectangle::new(
                (x, y).into(),
                (width.cast_signed(), height.cast_signed()).into(),
            );
            let key = glass::key(&"the sealed prompt");
            let looks = self.config().theme.style(part, States::NONE);
            Pane::of(&looks, (area, view), (key, elements.len(), 0), 1.0)
        });
        let shadow = self.seal.shadow.as_ref().filter(|_| !hide && on == *output);
        if let Some(shadow) = shadow {
            shadow.elements(renderer, 1.0, view, elements);
        }
        panes.extend(glass.map(|pane| pane.under(elements.len())));
        let dim = self.seal.dims.iter().find(|(kept, _)| kept == output);
        let dim = dim.map(|(_, dim)| {
            let scale = view.scale.factor();
            SolidColorRenderElement::from_buffer(dim, (0, 0), scale, 1.0, Kind::Unspecified)
        });
        elements.extend(dim.map(Element::Solid));
        // The session is blurred under the dim, if the theme says so. The
        // glass has no colour of its own, the dim being its tint: where
        // blur cannot be drawn there is the dim alone, as there was before
        // the session was ever blurred, and not a screen of solid colour.
        let sealed = self.config().theme.style(Part::Sealed, States::NONE);
        let head = self.heads.iter().find(|head| head.output == *output);
        let whole = head.map(|head| view.pixels(head.area()));
        let key = glass::key(&("the sealed dim", head.map_or("", |head| head.name())));
        let under = elements.len();
        let blurred = whole.filter(|_| sealed.blur > 0 && sealed.see_through());
        let blurred = blurred.and_then(|whole| {
            Pane::behind(vec![whole], (sealed.blur, view), (key, under, under), 1.0)
        });
        panes.extend(blurred);
    }
}
