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

use std::time::Duration;

use omorfos_config::{Part, States};
use omorfos_ui::Area;
use smithay::backend::renderer::element::Kind;
use smithay::backend::renderer::element::solid::{SolidColorBuffer, SolidColorRenderElement};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::desktop::{LayerSurface, WindowSurfaceType, layer_map_for_output};
use smithay::input::keyboard::Keycode;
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
#[derive(Debug, Default)]
pub(crate) struct Seal {
    /// What dims each screen.
    dims: Vec<(Output, SolidColorBuffer)>,
    /// The shadow the prompt's box casts on the dim, as a question's.
    shadow: Option<Shadowing>,
}

/// How long the keyboard is held back from everything once a prompt that
/// asked for a secret has gone without being answered, after the last key
/// went down or up, with none down: as long as browsers keep a question from being
/// answered by what was meant for something else.
pub(crate) const HELD_BACK: Duration = Duration::from_millis(500);

/// How long an answer to a prompt that asks for a secret counts for: a
/// prompt that goes longer than this after it was last answered goes
/// unanswered. A prompt asked again after a wrong password stays up, and
/// what asked may give up while the next is being typed (ADR 48).
pub(crate) const ANSWER_LASTS: Duration = Duration::from_secs(1);

/// How long the same keys may be down while the keyboard is held back
/// before they are let go of, to nothing, and the keyboard handed back:
/// something lying on a key is not to hold it back for good (#180).
pub(crate) const STUCK: Duration = Duration::from_secs(5);

/// The last thing done to a prompt that asks for a secret.
#[derive(Debug, Default, Clone, Copy)]
enum Answer {
    /// Nothing, or more of what is typed into it.
    #[default]
    None,
    /// Enter or Escape, or a press of the pointer, the compositor not yet
    /// having taken its turn after it: given at that turn.
    Just,
    /// An answer, at this time by the compositor's clock.
    At(Duration),
}

/// What has the keyboard to itself while a secret is typed into it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Guard {
    /// A prompt that asks for a secret, by its surface.
    Prompt(WlSurface),
    /// The lock screen, whichever locker shows it and whichever of its
    /// surfaces has the keyboard: it goes when the session is unlocked.
    Lock,
}

/// What becomes of the keyboard as a prompt that asks for a secret goes
/// (#180, finding 26), or the lock screen (#307). A prompt goes when the user answers it, and also
/// when what asked gives up, as polkit does when the program that asked
/// ends its request: then whoever is typing goes on typing the secret, and
/// Enter, into whatever would have the keyboard next. So a prompt that
/// goes unanswered leaves the keyboard to nothing until every key is up and
/// [`HELD_BACK`] has gone by with none pressed, or until the pointer is
/// pressed, where the user means to type next; what is typed meanwhile
/// reaches nothing. The lock screen likewise, however it goes: a finger
/// or a security key says yes as readily as the password does, and
/// whoever was typing the password goes on typing it, into a prompt under
/// the lock as readily as into a window; and the compositor cannot see the
/// lock screen's field, so it never takes the lock as answered, Enter
/// there or not.
#[derive(Debug, Default)]
pub(crate) struct Withholding {
    /// The prompt that was up as the keyboard was last given out, or the
    /// lock screen, if either was.
    prompt: Option<Guard>,
    /// Whether the last thing done to it was an answer, Enter or Escape
    /// or a press of the pointer, and when.
    answered: Answer,
    /// Whether it is held back from a prompt that asks for a secret too,
    /// not only until every key is up: the lock screen went, and what is
    /// typed may be the rest of the password, which is not
    /// the prompt's either, whether it was up under the lock or is put up
    /// meanwhile. Only ever set while it is held back.
    from_prompt: bool,
    /// While the keyboard is held back: when a key last went down or up,
    /// or the prompt went, by the compositor's clock.
    since: Option<Duration>,
    /// How long after that, with no key down, it is let go: [`HELD_BACK`],
    /// or nothing for a prompt that was answered with a key still down.
    lasts: Duration,
    /// Whether it is to be held back from the compositor's next turn: a key
    /// went down or up since the last, whose clock may be long before.
    stirred: bool,
    /// The keys let go of, to nothing, while still down, as they had been
    /// down too long: their going up is nobody's.
    forgotten: Vec<Keycode>,
}

impl Withholding {
    /// Takes in that `prompt` is up, a prompt or the lock screen, or neither
    /// is, at `now`, the compositor's
    /// turn, with a key `down` or not: one that has gone unanswered, as the
    /// lock screen always goes, holds the keyboard back, and one answered with a key still down, as the
    /// last of a secret rolled into Enter, holds it back until every key
    /// is up, so that whatever has the keyboard next is not told the key
    /// is held. An answer given since the last turn was given now, the
    /// clock being that of the last turn until this one, which may have
    /// been long before; and it counts for [`ANSWER_LASTS`] only, and for
    /// the prompt it was given to.
    pub(crate) fn seen(&mut self, prompt: Option<&Guard>, down: bool, now: Duration) {
        if let Answer::Just = self.answered {
            self.answered = Answer::At(now);
        }
        let answered = matches!(self.answered, Answer::At(at) if now <= at + ANSWER_LASTS);
        let changed = self.prompt.as_ref() != prompt;
        // Nothing is typed into the lock screen as an answer, so it goes
        // unanswered, and the keyboard is held back however it was
        // unlocked.
        let unlocked = changed && self.prompt == Some(Guard::Lock);
        // One that only waited, the keyboard held back from it for the lock
        // screen having gone, was given nothing, and its going holds back
        // nothing longer.
        if changed && self.prompt.is_some() && (!answered || down) && !self.from_prompt {
            self.since = Some(now);
            self.lasts = if answered { Duration::ZERO } else { HELD_BACK };
        }
        if unlocked {
            self.from_prompt = true;
        }
        // A prompt put up anew, or another in its place, has the keyboard,
        // and what became of the last no longer counts; but one in place of
        // another not before every key typed into that one is up, as it
        // would be told they are held, and of their going up; and none, up
        // under the lock or put up after, while the keyboard is held back
        // for the lock screen having gone, but the lock screen itself, come
        // again.
        if changed && prompt.is_some() {
            self.answered = Answer::None;
            let waits = self.from_prompt && prompt != Some(&Guard::Lock);
            if !waits {
                self.from_prompt = false;
                // Keys down that were typed elsewhere, as into a prompt
                // just gone or at the lock screen, or that the keyboard is
                // held back for, are not the new one's to be told of.
                if down && (self.prompt.is_some() || self.since.is_some()) {
                    self.since = Some(now);
                    self.lasts = Duration::ZERO;
                } else {
                    self.release();
                }
            }
        }
        self.prompt = prompt.cloned();
    }

    /// Takes in a key pressed in the prompt, `answer` if it answers it.
    pub(crate) const fn typed(&mut self, answer: bool) {
        self.answered = if answer { Answer::Just } else { Answer::None };
    }

    /// Whether the keyboard is held back from everything.
    pub(crate) const fn holding(&self) -> bool {
        self.since.is_some()
    }

    /// Whether it is held back from a prompt that asks for a secret too:
    /// until every key is up, the keys down being another's, or for as
    /// long as from everything else, the lock screen having gone.
    pub(crate) const fn holding_everything(&self) -> bool {
        self.since.is_some() && (self.lasts.is_zero() || self.from_prompt)
    }

    /// Holds the keyboard back from the compositor's next turn: as a key
    /// goes down or up while it is held back, and as a compositor takes
    /// over a session another left, whose user may have been typing a
    /// secret into it as it went. The time is taken at the turn, as the
    /// clock until then is that of the last, which may be long before.
    pub(crate) fn hold(&mut self) {
        self.since.get_or_insert(Duration::ZERO);
        self.lasts = HELD_BACK;
        self.touched();
    }

    /// Takes in a key going down or up while the keyboard is held back: it
    /// is held back from the compositor's next turn, for as long as it was.
    pub(crate) const fn touched(&mut self) {
        self.stirred = true;
    }

    /// Takes in a press of the pointer, with a key `down` or not, which is
    /// where the user means to type next: the half second is over, but a
    /// key still down holds the keyboard back until it is up, as whatever
    /// had the keyboard next would be told it is held.
    pub(crate) const fn pressed(&mut self, down: bool) {
        if down {
            self.lasts = Duration::ZERO;
        } else {
            self.release();
        }
    }

    /// Lets the keyboard go to whoever would have it.
    pub(crate) const fn release(&mut self) {
        self.since = None;
        self.stirred = false;
        self.from_prompt = false;
    }

    /// Takes in the compositor's turn at `now`: held back from now, if it
    /// was stirred since the last; let go if no key is `down` and it has
    /// been held back long enough, or if the same keys have been down for
    /// [`STUCK`] while it was `held` from everything, which says whether
    /// they are to be let go of, to nothing. Not so behind a lock, where
    /// the keys are the lock screen's, Shift held there among them.
    pub(crate) fn settle(&mut self, (down, held): (bool, bool), now: Duration) -> bool {
        if std::mem::take(&mut self.stirred) {
            self.since = Some(now);
        }
        let stuck = held && down && self.since.is_some_and(|since| now >= since + STUCK);
        let long = self.since.is_some_and(|since| now >= since + self.lasts);
        if stuck || (long && !down) {
            self.release();
        }
        stuck
    }

    /// When the keyboard is next to be looked at again, by the compositor's
    /// clock, while it is held back: once it has been long enough, or with
    /// a key `down`, once that has been down too long, if it is `held` from
    /// everything meanwhile; otherwise not until a key goes up.
    pub(crate) fn due(&self, (down, held): (bool, bool)) -> Option<Duration> {
        let after = if down { STUCK } else { self.lasts };
        let since = self.since.filter(|_| held || !down);
        since.map(|since| since + after)
    }

    /// Takes in that `key`, down, was let go of, to nothing.
    pub(crate) fn forget(&mut self, key: Keycode) {
        self.forgotten.push(key);
    }

    /// Whether `key`, going down or up, was let go of already, and is
    /// nobody's: going down, it is repeating, and is kept; going up, it is
    /// the last of it, and is then no longer kept.
    pub(crate) fn forgets(&mut self, key: Keycode, pressed: bool) -> bool {
        let at = self.forgotten.iter().position(|kept| *kept == key);
        if pressed {
            at.is_some()
        } else {
            at.map(|at| self.forgotten.swap_remove(at)).is_some()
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
    pub(crate) fn sealed_elements<R>(
        &self,
        renderer: &mut R,
        output: &Output,
        view: View,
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
        // The prompt itself, if it is a program's that asks for a secret.
        let prompt = self.sealed().filter(|(on, ..)| on == output);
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
        let boxed = self.sealing().filter(|_| on == *output);
        let glass = boxed.and_then(|(_, (x, y, width, height), _, part)| {
            let area = Rectangle::new(
                (x, y).into(),
                (width.cast_signed(), height.cast_signed()).into(),
            );
            let key = glass::key(&"the sealed prompt");
            let looks = self.config().theme.style(part, States::NONE);
            Pane::of(&looks, (area, view), (key, elements.len(), 0), 1.0)
        });
        let shadow = self.seal.shadow.as_ref().filter(|_| on == *output);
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
