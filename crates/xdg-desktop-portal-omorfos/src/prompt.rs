//! Asking the user, over everything on the screen, whether to give an
//! application what it asked for, or which colour on the screen to give it.
//!
//! The question is a box in the middle of the screen, above everything
//! and with the keyboard, saying which application asks and what for,
//! with a button to give it and one not to. Enter gives it and Escape
//! does not, as do the buttons. It is drawn as the `question` parts of the
//! theme.
//!
//! A colour is picked from pictures of the screens, each shown still over
//! all of its own, under a crosshair and beside a round loupe that shows the pixels
//! round the pointer larger: a click of the left button, or Enter, picks
//! the colour under the pointer, and Escape or another button picks none.
//! Picking it is the user's say, so nothing else is asked.

use std::fs::File;
use std::io::{self, Write};
use std::mem;
use std::os::fd::{AsFd, BorrowedFd, OwnedFd};
use std::os::unix::fs::FileExt;
use std::os::unix::net::UnixStream;
use std::sync::Arc;
use std::time::{Duration, Instant};

use omorfos_config::{Color, Config, Part, State, States, Store, Theme};
use omorfos_i18n::{Value, Words};
use omorfos_shell::sheet::Sheet;
use omorfos_shell::{picture, whole};
use omorfos_ui::question::{self, Asked, Laid, Line};
use omorfos_ui::{Answering, Canvas, Held, Scale, Text};
use rustix::event::{PollFd, PollFlags, Timespec, poll};
use wayland_client::backend::ReadEventsGuard;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm,
    wl_shm_pool, wl_subcompositor, wl_subsurface, wl_surface,
};
use wayland_client::{Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_noop};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::presentation_time::client::{wp_presentation, wp_presentation_feedback};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use xkbcommon::xkb;

use crate::Failure;

/// How wide the box is, in units of layout; the rest of its layout is a
/// question's (`omorfos_ui::question`).
const WIDTH: u32 = 440;

/// The size a picture of a screen is taken to be until its surface is
/// placed, as large as a box.
const UNPLACED: (u32, u32) = (WIDTH, 150);

/// The left button of a mouse, as Linux numbers it.
const LEFT_BUTTON: u32 = 0x110;

/// The button that keeps what was asked for, where the keyboard starts,
/// and the one that gives it (ADR 111).
const KEEP: usize = 0;
const GIVE: usize = 1;

/// The largest keyboard layout taken in, in bytes.
const LARGEST_KEYMAP: u32 = 1024 * 1024;

/// What the user said.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Give the application what it asked for.
    Give,
    /// Do not, or pick no colour.
    Keep,
    /// The colour picked, red, green and blue.
    Picked([u8; 3]),
}

/// A picture of a screen to pick a colour from: what the screen is called,
/// how many pixels across and down it is, and its pixels from the top
/// left, three bytes to each, red, green and blue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Still {
    /// What the screen is called, which the picture is shown on.
    pub screen: String,
    /// Its size in pixels.
    pub size: (u32, u32),
    /// Its pixels.
    pub pixels: Vec<u8>,
}

impl Still {
    /// The colour at a place on the screen, when the picture is shown
    /// `shown` units large: as many pixels across and down as there are
    /// units in that, whatever the screen's scale.
    fn at(&self, at: (i32, i32), shown: (u32, u32)) -> Option<[u8; 3]> {
        self.place(at, shown).and_then(|place| self.pixel(place))
    }

    /// The pixel at a place on the screen, when the picture is shown
    /// `shown` units large, by its column and row.
    fn place(&self, (x, y): (i32, i32), shown: (u32, u32)) -> Option<(i64, i64)> {
        let along = |at: i32, shown: u32, pixels: u32| {
            let at = i64::from(at.max(-1));
            let pixel = at * i64::from(pixels) / i64::from(shown.max(1));
            (0..i64::from(pixels)).contains(&pixel).then_some(pixel)
        };
        let (width, height) = self.size;
        along(x, shown.0, width).zip(along(y, shown.1, height))
    }

    /// The colour of the pixel in `column` and `row`, if there is one.
    fn pixel(&self, (column, row): (i64, i64)) -> Option<[u8; 3]> {
        let (width, height) = self.size;
        let inside =
            (0..i64::from(width)).contains(&column) && (0..i64::from(height)).contains(&row);
        // An index too large to be one has no pixel there.
        let index = (row * i64::from(width) + column) * 3;
        let index = usize::try_from(index)
            .ok()
            .filter(|_| inside)
            .unwrap_or(usize::MAX);
        let pixel = self.pixels.get(index..index.saturating_add(3))?;
        Some([pixel[0], pixel[1], pixel[2]])
    }

    /// The picture, to be shown pixel for pixel.
    fn canvas(&self) -> Canvas {
        let (width, height) = self.size;
        let mut canvas = Canvas::new(width, height);
        let pixels = self.pixels.as_chunks::<3>().0.iter().zip(0..);
        for (&[red, green, blue], at) in pixels {
            let (x, y) = (at % width.max(1), at / width.max(1));
            let colour = Color::rgb(red, green, blue);
            canvas.blend(x.cast_signed(), y.cast_signed(), colour, u8::MAX);
        }
        canvas
    }
}

/// How large the loupe beside the pointer is across, in units of layout;
/// how many pixels across it shows; how wide its ring is; and how far it
/// is from the pointer.
const LOUPE: u32 = 120;
const SEEN: u32 = 15;
const RING: u32 = 2;
const LOUPE_AWAY: i32 = 24;

/// Paints the loupe for the pixel in `place` of `still`: the pixels round
/// it, each a square, in a circle with a ring round it in `ring`, and the
/// one in the middle outlined in black or white, whichever it is not.
fn paint_loupe(still: &Still, (column, row): (i64, i64), ring: Color, scale: Scale) -> Canvas {
    let mut canvas = Canvas::scaled(LOUPE, LOUPE, scale);
    let size = canvas.width().max(1);
    let thick = RING * size / LOUPE;
    let cell = |at: u32| i64::from(at * SEEN / size) - i64::from(SEEN / 2);
    let middle = still.pixel((column, row)).unwrap_or_default();
    let light = middle
        .iter()
        .map(|&channel| u32::from(channel))
        .sum::<u32>()
        > 3 * 128;
    let outline = if light {
        Color::rgb(0, 0, 0)
    } else {
        Color::rgb(255, 255, 255)
    };
    // Twice as far from the middle as it is, to keep to whole numbers.
    let far = |at: u32| i64::from(2 * at + 1) - i64::from(size);
    let (outer, inner) = (i64::from(size).pow(2), i64::from(size - 2 * thick).pow(2));
    for y in 0..size {
        for x in 0..size {
            let distance = far(x).pow(2) + far(y).pow(2);
            let (across, down) = (cell(x), cell(y));
            let edge = |at: u32| cell(at) != cell(at.saturating_sub(1)) || cell(at) != cell(at + 1);
            let centre = across == 0 && down == 0 && (edge(x) || edge(y));
            let shown = still
                .pixel((column + across, row + down))
                .unwrap_or_default();
            let colour = match (distance <= inner, centre) {
                (true, true) => outline,
                (true, false) => Color::rgb(shown[0], shown[1], shown[2]),
                (false, _) => ring,
            };
            if distance <= outer {
                canvas.blend(x.cast_signed(), y.cast_signed(), colour, u8::MAX);
            }
        }
    }
    canvas
}

/// Where the loupe goes for a pointer at `at` on a picture `shown` large:
/// below and to the right of it, or above or to the left where there is no
/// room there.
fn loupe_at((x, y): (i32, i32), (width, height): (u32, u32)) -> (i32, i32) {
    let across = LOUPE.cast_signed();
    let side = |at: i32, room: u32| {
        let after = at + LOUPE_AWAY;
        if after + across <= room.cast_signed() {
            after
        } else {
            at - LOUPE_AWAY - across
        }
    };
    (side(x, width), side(y, height))
}

/// The loupe's surface, over the picture to pick from.
struct Loupe {
    surface: wl_surface::WlSurface,
    over: wl_subsurface::WlSubsurface,
    viewport: wp_viewport::WpViewport,
}

impl Loupe {
    fn close(self) {
        self.viewport.destroy();
        self.over.destroy();
        self.surface.destroy();
    }
}

/// What is being asked of the user.
#[derive(Debug, Clone)]
enum Asking {
    /// Whether to give `app` what it asked for.
    Question(String, Question),
    /// Which colour of the screens in the pictures, one of each, to give.
    Pick(Vec<Still>),
}

/// What an application asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Question {
    /// A picture of the screen, once.
    Picture,
    /// To see the screen for as long as it is shared.
    Share,
}

impl Question {
    /// The messages of what it is said to want, of what that would let it
    /// see, and of what the button that gives it says (ADR 79).
    const fn messages(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Picture => ("picture-asked", "picture-warning", "picture-give"),
            Self::Share => ("share-asked", "share-warning", "share-give"),
        }
    }
}

/// What the box says an application wants, in `words`: it, by name, or a
/// program if it has none, as one not in a sandbox has not.
#[must_use]
pub fn asking(words: &Words, app: &str, question: Question) -> String {
    let who = if app.is_empty() {
        words.say("a-program", &[])
    } else {
        app.to_owned()
    };
    words.say(question.messages().0, &[("app", Value::Words(&who))])
}

/// What a box asking `question` of `app` says in `words`: what is asked,
/// and its buttons, the one that keeps last but one and the one that gives
/// last.
fn asked(words: &Words, app: &str, question: Question) -> (String, [String; 2]) {
    let (_, _, give) = question.messages();
    let buttons = [words.say("cancel", &[]), words.say(give, &[])];
    (asking(words, app, question), buttons)
}

/// The line under what is asked, in `words`: the warning.
fn warning(words: &Words, question: Question) -> String {
    words.say(question.messages().1, &[])
}

/// How the box asking `question` of `app` is laid out under `theme`, in
/// `words`.
#[must_use]
pub(crate) fn laid(
    theme: &Theme,
    (text, words): (&mut Text, &Words),
    (app, question): (&str, Question),
) -> Laid<2> {
    let warning = warning(words, question);
    let (said, buttons) = asked(words, app, question);
    let asked = Asked {
        question: &said,
        lines: &[Line::Whole(&warning)],
        room: 0,
        buttons: buttons.each_ref().map(String::as_str),
    };
    question::lay_out(text, theme, WIDTH, &asked)
}

/// The button at a place on the box laid out as `laid`, if there is one.
#[must_use]
pub fn button_at(laid: &Laid<2>, at: (i32, i32)) -> Option<Answer> {
    let answers = [Answer::Keep, Answer::Give];
    question::button_at(laid, at).and_then(|index| answers.get(index).copied())
}

/// What a key is to the question, by what it types (ADR 111); nothing, if
/// it is a modifier, which is held with another.
fn held(sym: xkb::Keysym) -> Option<Held> {
    match sym {
        xkb::Keysym::Return | xkb::Keysym::KP_Enter | xkb::Keysym::space => Some(Held::Enter),
        xkb::Keysym::Escape => Some(Held::Escape),
        xkb::Keysym::Tab | xkb::Keysym::Right => Some(Held::On),
        xkb::Keysym::ISO_Left_Tab | xkb::Keysym::Left => Some(Held::Back),
        _ => (!sym.is_modifier_key()).then_some(Held::Other),
    }
}

/// Paints the box: what is asked, and the two buttons, the one that gives
/// in the colour of what is picked out, the one the keyboard is on,
/// `focus`, as such, and the one under the pointer, `hovered`, as that.
#[must_use]
pub fn paint(
    theme: &Theme,
    (text, words): (&mut Text, &Words),
    (scale, focus, hovered): (Scale, usize, Option<usize>),
    (app, question): (&str, Question),
) -> Canvas {
    let warning = warning(words, question);
    let (said, buttons) = asked(words, app, question);
    let asked = Asked {
        question: &said,
        lines: &[Line::Whole(&warning)],
        room: 0,
        buttons: buttons.each_ref().map(String::as_str),
    };
    let laid = question::lay_out(text, theme, WIDTH, &asked);
    let mut states = [States::NONE, States::NONE.with(State::Active)];
    for (index, states) in states.iter_mut().enumerate() {
        *states = states
            .when(State::Focused, index == focus)
            .when(State::Hovered, hovered == Some(index));
    }
    question::paint_question(text, theme, (&asked, &laid), states, scale)
}

/// Says in the session's log how far putting the question up has got,
/// so that what went wrong can be found out.
fn note(said: &str) {
    let _ = writeln!(io::stderr(), "xdg-desktop-portal-omorfos: {said}");
}

/// The box on the screen, or a picture over one screen.
struct Face {
    /// Which of the pictures it shows, if it is one.
    still: Option<usize>,
    sheet: Sheet,
    layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    fraction: wp_fractional_scale_v1::WpFractionalScaleV1,
    /// How large the compositor has made it, once it has said.
    ready: Option<(u32, u32)>,
    scale: Scale,
    /// The loupe over a picture to pick from, once it has been shown.
    loupe: Option<Loupe>,
    /// What the compositor is to say of the last thing put on it while
    /// the question is not yet shown: whether it was drawn on the screen.
    told: Option<wp_presentation_feedback::WpPresentationFeedback>,
}

impl Face {
    /// Takes the box off the screen.
    fn close(self) {
        self.loupe.into_iter().for_each(Loupe::close);
        self.fraction.destroy();
        self.layer.destroy();
        self.sheet.destroy();
    }
}

/// What the box is put on the screen with.
#[derive(Clone)]
struct Globals {
    compositor: wl_compositor::WlCompositor,
    shm: wl_shm::WlShm,
    layers: zwlr_layer_shell_v1::ZwlrLayerShellV1,
    viewporter: wp_viewporter::WpViewporter,
    scales: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
    subsurfaces: wl_subcompositor::WlSubcompositor,
    shapes: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1,
    presentation: wp_presentation::WpPresentation,
}

/// What the compositor has said, and the question being asked.
struct Shell {
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    layers: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    subsurfaces: Option<wl_subcompositor::WlSubcompositor>,
    shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    presentation: Option<wp_presentation::WpPresentation>,
    /// What the pointer's shape is set by, once it has been.
    shape: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    /// The box, or a picture over each screen.
    faces: Vec<Face>,
    /// The screens, by what they are called.
    outputs: Vec<(wl_output::WlOutput, String)>,
    /// What is being asked while it is up, and what it is put on the
    /// screen with.
    asked: Option<(Asking, Globals)>,
    answer: Option<Answer>,
    /// Which of the faces the pointer is over, and where on it.
    over: Option<(usize, (i32, i32))>,
    /// How the box asking the question is laid out, while one is asked.
    laid: Option<Laid<2>>,
    /// The configuration it was laid out under.
    laid_by: Option<Arc<Config>>,
    /// How what is asked is being answered (ADR 111): which button the
    /// keyboard is on, and what of the keys and the pointer was meant for
    /// it. Made anew for each question.
    answering: Answering<Instant, 2>,
    /// The surface of this program's that the keyboard is on, if any.
    keyboard: Option<wl_surface::WlSurface>,
    store: Store,
    text: Text,
    /// What it says, in the user's language (ADR 79).
    words: Words,
    layouts: xkb::Context,
    typing: Option<xkb::State>,
    /// Whether what is on the screen may not be what should be.
    stale: bool,
    /// The button the pointer is over, as the box was last drawn.
    hovered: Option<usize>,
    /// Whether the pointer has moved since the loupe was last shown.
    moved: bool,
    /// When the question is to be drawn again, not having been seen in the
    /// frame it was drawn for.
    redraw: Option<Instant>,
}

impl Shell {
    /// What the box is put on the screen with, if the compositor offers
    /// all of it.
    fn globals(&self) -> Option<Globals> {
        let globals = self.compositor.clone().zip(self.shm.clone());
        let globals = globals.zip(self.layers.clone());
        let globals = globals.zip(self.viewporter.clone().zip(self.scales.clone()));
        let globals = globals.zip(self.subsurfaces.clone().zip(self.shapes.clone()));
        let globals = globals.zip(self.presentation.clone());
        globals.map(
            |(
                ((((compositor, shm), layers), (viewporter, scales)), (subsurfaces, shapes)),
                presentation,
            )| {
                Globals {
                    compositor,
                    shm,
                    layers,
                    viewporter,
                    scales,
                    subsurfaces,
                    shapes,
                    presentation,
                }
            },
        )
    }

    /// Notes what the user said, if the question is up to be answered.
    fn answered(&mut self, answer: Option<Answer>) {
        let open = self.asked.is_some() && self.answer.is_none();
        self.answer = answer.filter(|_| open).or(self.answer);
    }

    /// Takes in the keyboard layout the compositor sent.
    fn learn_layout(&mut self, layout: OwnedFd, size: u32) {
        let length = usize::try_from(size.min(LARGEST_KEYMAP)).unwrap_or(0);
        let mut bytes = vec![0; length];
        // Read from the start whatever else has read it: the compositor
        // hands every program the same file.
        let read = File::from(layout).read_exact_at(&mut bytes, 0);
        let text = read.ok().and_then(|()| String::from_utf8(bytes).ok());
        let keymap = text.and_then(|text| {
            let text = text.trim_end_matches('\0').to_owned();
            let (format, flags) = (xkb::KEYMAP_FORMAT_TEXT_V1, xkb::KEYMAP_COMPILE_NO_FLAGS);
            xkb::Keymap::new_from_string(&self.layouts, text, format, flags)
        });
        self.typing = keymap.as_ref().map(xkb::State::new);
    }

    /// Takes in the modifiers the compositor says are held, latched and
    /// locked, and the layout typed with: Shift with Tab goes back (ADR 111).
    fn modifiers(&mut self, (depressed, latched, locked, group): (u32, u32, u32, u32)) {
        // The layout is always said first. What changed is not needed: the
        // next key is looked up in the state as it is.
        let typing = self.typing.as_mut();
        let _ = typing.map(|typing| typing.update_mask(depressed, latched, locked, 0, 0, group));
    }

    /// Takes in a key going down or up, by its `code` (ADR 111): Tab and
    /// the arrows move the keyboard between the buttons, Enter and space
    /// press the one it is on, and Escape keeps; picking a colour, Enter
    /// picks the one under the pointer. A key counts as it is let go, and
    /// only if it went down while the question was up, and the button that
    /// gives answers nothing until a moment after it was shown.
    ///
    /// Only a key on what is up now counts. One pressed on a box already
    /// taken down, which the compositor has not yet let go of, may come
    /// after the next question is put up, and the user never saw that one:
    /// it would answer yes to an application they did not know asked.
    fn keyed(&mut self, code: u32, pressed: bool) {
        let up = self.has_keyboard();
        // The numbers the layout knows keys by are eight higher.
        let sym = xkb::Keycode::new(code.saturating_add(8));
        let typing = self.typing.as_ref().filter(|_| up);
        let Some(held) = typing.and_then(|typing| held(typing.key_get_one_sym(sym))) else {
            return;
        };
        let picking = matches!(self.asked, Some((Asking::Pick(_), _)));
        let now = Instant::now();
        let before = self.answering.focus();
        let chosen = if picking && held == Held::Enter {
            self.answering.press(Some(GIVE), pressed, now)
        } else {
            self.answering.key(code, held, pressed, now)
        };
        self.stale |= self.answering.focus() != before;
        let answer = chosen.and_then(|button| self.answer_of(button));
        self.answered(answer);
    }

    /// What pressing `button` answers: giving, or keeping.
    fn answer_of(&self, button: usize) -> Option<Answer> {
        if button == GIVE {
            self.giving()
        } else {
            Some(Answer::Keep)
        }
    }

    /// What giving is, as Enter or the left button gives: the question's
    /// yes; or the colour under the pointer, once where it is on the
    /// picture is known, and nothing until then.
    fn giving(&self) -> Option<Answer> {
        match self.asked.as_ref().map(|(asking, _)| asking) {
            Some(Asking::Pick(stills)) => {
                let over = self.over.and_then(|(face, at)| {
                    let face = self.faces.get(face);
                    let still =
                        face.and_then(|face| face.still.and_then(|still| stills.get(still)));
                    let shown = face.and_then(|face| face.ready);
                    still.zip(shown).map(|(still, shown)| (still, at, shown))
                });
                let colour = over.and_then(|(still, at, shown)| still.at(at, shown));
                colour.map(Answer::Picked)
            }
            _ => Some(Answer::Give),
        }
    }

    /// Whether the keyboard is on one of the faces up now: a face taken down
    /// is not told the keyboard has left it.
    fn has_keyboard(&self) -> bool {
        let on = self.keyboard.as_ref();
        on.is_some_and(|on| self.faces.iter().any(|face| face.sheet.surface() == on))
    }

    /// Takes every face down, and forgets the keyboard was on one, as no
    /// leave comes for a surface destroyed: the next question would take it
    /// to have the keyboard already (#180).
    fn close_faces(&mut self) {
        let closing = self.has_keyboard();
        self.keyboard = self.keyboard.take().filter(|_| !closing);
        self.faces.drain(..).for_each(Face::close);
    }

    /// Takes in that the question has the keyboard after not having it, as
    /// when the session it was asked behind is unlocked: what gives waits
    /// again as it did when the question was first seen (ADR 111). Not so
    /// the pointer coming onto it, as it does on its way to a button, nor a
    /// picture to pick from.
    fn again(&mut self) {
        if let Some((Asking::Question(..), _)) = &self.asked {
            self.answering.again(Instant::now());
        }
    }

    /// Takes in a button of the pointer going down or up: on the box, the
    /// button under the pointer; on a picture, the left picks the colour
    /// and any other keeps. It counts as it is let go on what it went down
    /// on (ADR 111).
    fn pointed(&mut self, button: u32, pressed: bool) {
        let picking = matches!(self.asked, Some((Asking::Pick(_), _)));
        let on = match (picking, button) {
            (true, LEFT_BUTTON) => Some(GIVE),
            (true, _) => Some(KEEP),
            (false, LEFT_BUTTON) => {
                let on = self.laid.as_ref().zip(self.over);
                on.and_then(|(laid, (_, at))| question::button_at(laid, at))
            }
            (false, _) => None,
        };
        // A press going down while the question has not the keyboard was
        // meant for what had it, as a prompt for a secret over it that went
        // as the press came: it is on nothing (#180).
        let on = on.filter(|_| !pressed || self.has_keyboard());
        let chosen = self.answering.press(on, pressed, Instant::now());
        let answer = chosen.and_then(|button| self.answer_of(button));
        self.answered(answer);
    }

    /// Puts the box up while there is a question, takes it down when
    /// there is not, and draws it if it no longer shows what it should.
    fn show(&mut self, handle: &QueueHandle<Self>) -> io::Result<()> {
        // The button under the pointer is lit, and drawn again as the
        // pointer comes onto it or leaves it.
        let on = self.laid.as_ref().zip(self.over);
        let hovered = on.and_then(|(laid, (_, at))| question::button_at(laid, at));
        self.stale |= mem::replace(&mut self.hovered, hovered) != hovered;
        let shown = if mem::take(&mut self.stale) {
            self.show_face(handle)
        } else {
            Ok(())
        };
        shown.and_then(|()| {
            if mem::take(&mut self.moved) {
                self.show_loupe(handle)
            } else {
                Ok(())
            }
        })
    }

    /// Shows the loupe where the pointer is over a picture to pick from,
    /// and nothing while where it is is not known.
    fn show_loupe(&mut self, handle: &QueueHandle<Self>) -> io::Result<()> {
        let Some((Asking::Pick(stills), globals)) = &self.asked else {
            return Ok(());
        };
        // It is over one screen at a time: the one the pointer is on.
        let (on, at) = self.over.unzip();
        for (index, face) in self.faces.iter_mut().enumerate() {
            let away = face.loupe.take_if(|_| Some(index) != on);
            let _ = away.map(|loupe| {
                loupe.close();
                face.sheet.surface().commit();
            });
        }
        let ring = self
            .store
            .current()
            .theme
            .style(Part::Question, States::NONE);
        let ring = ring.border.top.color;
        let face = on.and_then(|on| self.faces.get_mut(on));
        let still = face.and_then(|face| {
            let still = face.still.and_then(|still| stills.get(still));
            still.map(|still| (face, still))
        });
        // Nothing, while where the pointer is is not known.
        still.zip(at).map_or(Ok(()), |((face, still), at)| {
            let shown = face.ready.unwrap_or(UNPLACED);
            let parent = face.sheet.surface();
            let loupe = face.loupe.get_or_insert_with(|| {
                let surface = globals.compositor.create_surface(handle, ());
                let over = globals
                    .subsurfaces
                    .get_subsurface(&surface, parent, handle, ());
                over.set_desync();
                let viewport = globals.viewporter.get_viewport(&surface, handle, ());
                Loupe {
                    surface,
                    over,
                    viewport,
                }
            });
            let place = still.place(at, shown);
            let canvas = place.map(|place| paint_loupe(still, place, ring, face.scale));
            let buffer = canvas
                .map(|canvas| picture(&globals.shm, &canvas, handle))
                .transpose();
            let at = loupe_at(at, shown);
            buffer.map(|buffer| {
                loupe.over.set_position(at.0, at.1);
                loupe.surface.attach(buffer.as_ref(), 0, 0);
                let size = LOUPE.cast_signed();
                loupe.viewport.set_destination(size, size);
                loupe.surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
                loupe.surface.commit();
                // Where it is is taken with what it is over.
                parent.commit();
            })
        })
    }

    /// Puts the box or the picture up while there is something to ask,
    /// takes it down when there is not, and draws it if it no longer shows
    /// what it should.
    fn show_face(&mut self, handle: &QueueHandle<Self>) -> io::Result<()> {
        let Some((asking, globals)) = &self.asked else {
            self.close_faces();
            // Where the pointer was on it, and what it lit, are nothing to
            // what comes next.
            self.over = None;
            self.hovered = None;
            return Ok(());
        };
        // A box is as large as its layout makes it, under the theme as it
        // is now: laid out again, and made that large, if the theme changes
        // while it is up, so that a press is taken where its buttons are
        // drawn. A picture is as large as its screen.
        let config = self.store.current();
        let same = self
            .laid_by
            .as_ref()
            .is_some_and(|by| Arc::ptr_eq(by, config));
        let up = !self.faces.is_empty();
        if !up || !same {
            let had = mem::replace(
                &mut self.laid,
                match asking {
                    Asking::Question(app, question) => {
                        let writing = (&mut self.text, &self.words);
                        Some(laid(&config.theme, writing, (app, *question)))
                    }
                    Asking::Pick(_) => None,
                },
            );
            // Its buttons moved, a press aimed at where they were drawn
            // before would land on another: the half second before it gives
            // starts again, and what was held down is forgotten (ADR 111).
            if up && had != self.laid {
                self.answering.again(Instant::now());
            }
            self.laid_by = Some(Arc::clone(config));
            let size = self.laid.as_ref().map(|laid| laid.size);
            let faces = &self.faces;
            let sized = size
                .into_iter()
                .flat_map(|size| faces.iter().map(move |face| (face, size)));
            for (face, (width, height)) in sized {
                face.layer.set_size(width, height);
            }
        }
        if self.faces.is_empty() {
            // In the middle of the screen, above everything, with the
            // keyboard; or a picture of each screen, all over it.
            let on: Vec<_> = match asking {
                Asking::Pick(stills) => {
                    let outputs = &self.outputs;
                    let on = stills.iter().enumerate().map(|(index, still)| {
                        let on = outputs.iter().find(|(_, name)| *name == still.screen);
                        (Some(index), on.map(|(output, _)| output.clone()))
                    });
                    on.collect()
                }
                Asking::Question(..) => vec![(None, None)],
            };
            let size = self.laid.as_ref().map(|laid| laid.size);
            let made = on
                .into_iter()
                .map(|on| Face::new(globals, on, size, handle));
            self.faces = made.collect();
            note("putting the question up");
        }
        let theme = &self.store.current().theme;
        let shm = &globals.shm;
        let (text, words) = (&mut self.text, &self.words);
        let (focus, hovered) = (self.answering.focus(), self.hovered);
        // Until the question is seen to be on the screen, the compositor is
        // asked to say when what is put up is.
        let unseen = !self.answering.is_shown();
        let presentation = &globals.presentation;
        let ready = self
            .faces
            .iter_mut()
            .filter_map(|face| face.ready.map(|shown| (face, shown)));
        let painted = ready.map(|(face, shown)| {
            // A box is shown as large as it is laid out, whatever room the
            // compositor made for it: on a screen shorter than it, it runs off
            // the foot, rather than being squashed into the room, where its
            // buttons would be drawn elsewhere than a press is taken on
            // them (#400). A picture covers the screen it is of.
            let (canvas, shown) = match asking {
                Asking::Question(app, question) => {
                    let drawn = (face.scale, focus, hovered);
                    let canvas = paint(theme, (text, words), drawn, (app, *question));
                    let laid = canvas.units();
                    (canvas, laid)
                }
                Asking::Pick(stills) => {
                    // Each picture's face is made with it, so there is one.
                    let still = face.still.and_then(|still| stills.get(still));
                    (still.map_or(Canvas::new(1, 1), Still::canvas), shown)
                }
            };
            let first = face.sheet.blank();
            if unseen {
                let told = presentation.feedback(face.sheet.surface(), handle, ());
                face.told = Some(told);
            }
            face.sheet.put(shm, &canvas, shown, handle).map(|()| {
                if first {
                    note(&format!(
                        "the question is up, at {} to one",
                        face.scale.factor()
                    ));
                }
            })
        });
        // One for each face put up; nothing is kept, a `()` taking no room.
        let painted: io::Result<Vec<()>> = painted.collect();
        painted.map(drop)
    }
}

impl Face {
    /// Puts a box or a picture up with `globals`, on the screen `on` says
    /// if it says one, showing the picture it says if it says one.
    fn new(
        globals: &Globals,
        (still, on): (Option<usize>, Option<wl_output::WlOutput>),
        size: Option<(u32, u32)>,
        handle: &QueueHandle<Shell>,
    ) -> Self {
        let surface = globals.compositor.create_surface(handle, ());
        // The box is named after the part it is drawn as, so that the
        // compositor casts that part's shadow round it; a question comes
        // and goes at once, and is not in the picture it leads to. A
        // picture is named after no part, and casts none.
        let name = if still.is_some() {
            "omorfos-prompt"
        } else {
            Part::Question.namespace().unwrap_or_default()
        };
        let layer = globals.layers.get_layer_surface(
            &surface,
            on.as_ref(),
            zwlr_layer_shell_v1::Layer::Overlay,
            name.to_owned(),
            handle,
            (),
        );
        if let Some((width, height)) = size {
            layer.set_size(width, height);
        } else {
            layer.set_anchor(zwlr_layer_surface_v1::Anchor::all());
            layer.set_exclusive_zone(-1);
        }
        let exclusive = zwlr_layer_surface_v1::KeyboardInteractivity::Exclusive;
        layer.set_keyboard_interactivity(exclusive);
        let viewport = globals.viewporter.get_viewport(&surface, handle, ());
        let fraction = globals.scales.get_fractional_scale(&surface, handle, ());
        surface.commit();
        Self {
            still,
            sheet: Sheet::new(surface, viewport),
            layer,
            fraction,
            ready: None,
            scale: Scale::ONE,
            loupe: None,
            told: None,
        }
    }
}

/// How long after a frame the question was drawn for is not shown it is
/// drawn again, to be told of the next: a few times a second at most.
const REDRAWN: Duration = Duration::from_millis(250);

/// The connection to the compositor, and the question asked over it.
pub struct Desk {
    connection: Connection,
    queue: EventQueue<Shell>,
    shell: Shell,
}

impl Desk {
    /// What the message `name` says, in its words.
    pub(crate) fn say(&self, name: &str) -> String {
        self.shell.words.say(name, &[])
    }

    /// Speaks to the compositor over `stream`, in the look the
    /// configuration in `store` gives and in `words`, once it has said
    /// what it offers,
    /// so that whether a question can be asked is known before any is.
    ///
    /// # Errors
    ///
    /// Returns an error if the connection cannot be used.
    pub fn new(stream: UnixStream, store: Store, words: Words) -> Result<Self, Failure> {
        let connection = Connection::from_socket(stream).map_err(Failure::from);
        let desk = connection.map(|connection| {
            let queue = connection.new_event_queue();
            connection.display().get_registry(&queue.handle(), ());
            let shell = Shell {
                compositor: None,
                shm: None,
                layers: None,
                viewporter: None,
                scales: None,
                subsurfaces: None,
                shapes: None,
                presentation: None,
                shape: None,
                faces: Vec::new(),
                outputs: Vec::new(),
                asked: None,
                answer: None,
                over: None,
                laid: None,
                laid_by: None,
                answering: Answering::new(KEEP),
                keyboard: None,
                store,
                text: Text::new(),
                words,
                layouts: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
                typing: None,
                stale: false,
                hovered: None,
                moved: false,
                redraw: None,
            };
            Self {
                connection,
                queue,
                shell,
            }
        });
        desk.and_then(|mut desk| {
            let heard = desk.queue.roundtrip(&mut desk.shell);
            heard.map(|_| desk).map_err(Failure::from)
        })
    }

    /// The connection, over which pictures are taken as well.
    #[must_use]
    pub const fn connection(&self) -> &Connection {
        &self.connection
    }

    /// Asks the user whether `app` is to have what it asks for. Returns
    /// whether it can be asked: it cannot if the compositor does not offer
    /// what a question is put on the screen with.
    pub fn ask(&mut self, app: &str, question: Question) -> bool {
        self.put(Asking::Question(app.to_owned(), question))
    }

    /// Asks the user to pick a colour from `stills`, pictures of the
    /// screens, each shown over its own. Returns whether it can be asked.
    pub fn pick(&mut self, stills: Vec<Still>) -> bool {
        self.put(Asking::Pick(stills))
    }

    /// Puts up what is asked, if it can be: the compositor offers what it
    /// is put on the screen with.
    fn put(&mut self, asking: Asking) -> bool {
        // Each is put up anew, whatever was up before and is not yet taken
        // down: a box and a picture are not the same shape, and where the
        // pointer was on one is nothing to the next.
        self.shell.close_faces();
        self.shell.over = None;
        let globals = self.shell.globals();
        let asked = globals.is_some();
        self.shell.asked = globals.map(|globals| (asking, globals));
        self.shell.answer = None;
        self.shell.answering = Answering::new(KEEP);
        self.shell.stale = true;
        asked
    }

    /// Takes the question down, answered or not.
    pub fn dismiss(&mut self) {
        self.shell.asked = None;
        self.shell.answer = None;
        self.shell.stale = true;
    }

    /// How many screens there are.
    #[must_use]
    pub const fn screens(&self) -> usize {
        self.shell.outputs.len()
    }

    /// How the desktop looks, as the configuration says.
    #[must_use]
    pub fn theme(&self) -> Theme {
        self.shell.store.current().theme.clone()
    }

    /// Reads the configuration again, for a look that has changed.
    pub fn reread(&mut self) {
        self.shell.stale |= self.shell.store.reload();
    }

    /// When the question is next to be drawn again, if it is to be: not
    /// having been seen in the frame it was drawn for.
    #[must_use]
    pub const fn due(&self) -> Option<Instant> {
        self.shell.redraw
    }

    /// Does whatever there is to do, without waiting: takes in what the
    /// compositor said, and shows what should be shown. Returns what the
    /// user said, once they have.
    ///
    /// # Errors
    ///
    /// Returns an error once the compositor has gone.
    pub fn turn(&mut self) -> Result<Option<Answer>, Failure> {
        // Only what is there is read: while a picture is picked on another
        // thread, which waits on the connection, reading would wait with it
        // until the compositor said something, and nothing else would be
        // done meanwhile. A real failure is kept by the connection and
        // comes back from everything after it, down to the flush that ends
        // the turn.
        let guard = self.queue.prepare_read();
        let mut socket = [PollFd::new(&self.connection, PollFlags::IN)];
        let there = poll(&mut socket, Some(&Timespec::default())).is_ok_and(|ready| ready > 0);
        let _ = guard.filter(|_| there).map(ReadEventsGuard::read);
        let handled = self.queue.dispatch_pending(&mut self.shell);
        let due = self.shell.redraw.filter(|at| *at <= Instant::now());
        self.shell.stale |= due.is_some();
        self.shell.redraw = self.shell.redraw.filter(|_| due.is_none());
        handled
            .map_err(Failure::from)
            .and_then(|_| {
                let shown = self.shell.show(&self.queue.handle());
                shown.map_err(Failure::from)
            })
            .and_then(|()| self.connection.flush().map_err(Failure::from))
            .map(|()| {
                let answer = self.shell.answer.take();
                // Once answered, the question goes.
                if answer.is_some() {
                    self.dismiss();
                }
                answer
            })
    }
}

impl AsFd for Desk {
    fn as_fd(&self) -> BorrowedFd<'_> {
        self.connection.as_fd()
    }
}

impl Dispatch<wl_registry::WlRegistry, ()> for Shell {
    fn event(
        shell: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        // A registry also says when something goes, which a question in
        // the middle of the screen does not mind.
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            shell.stale = true;
            match interface.as_str() {
                "wl_compositor" => {
                    shell.compositor = Some(registry.bind(name, version.min(4), handle, ()));
                }
                "wl_shm" => shell.shm = Some(registry.bind(name, 1, handle, ())),
                "zwlr_layer_shell_v1" => shell.layers = Some(registry.bind(name, 1, handle, ())),
                "wp_viewporter" => shell.viewporter = Some(registry.bind(name, 1, handle, ())),
                "wp_fractional_scale_manager_v1" => {
                    shell.scales = Some(registry.bind(name, 1, handle, ()));
                }
                "wl_subcompositor" => shell.subsurfaces = Some(registry.bind(name, 1, handle, ())),
                "wp_cursor_shape_manager_v1" => {
                    shell.shapes = Some(registry.bind(name, 1, handle, ()));
                }
                "wp_presentation" => {
                    shell.presentation = Some(registry.bind(name, 1, handle, ()));
                }
                "wl_seat" => {
                    let _: wl_seat::WlSeat = registry.bind(name, version.min(5), handle, ());
                }
                // Each screen says what it is called from the fourth.
                "wl_output" if version >= 4 => {
                    let output = registry.bind(name, 4, handle, ());
                    shell.outputs.push((output, String::new()));
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        layer: &zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
        event: zwlr_layer_surface_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        shell.stale = true;
        if let zwlr_layer_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            layer.ack_configure(serial);
            note("the compositor has made room for the question");
            // A box asked to be as large as it is laid out, and is shown so
            // whatever room is made; a picture, as the screen it is on. Either
            // waits for the room before it is drawn.
            let size = (width, height);
            let faces = shell.faces.iter_mut();
            for face in faces.filter(|face| face.layer == *layer) {
                face.ready = Some(size);
            }
            return;
        }
        // The only other thing it says is that the compositor closed it,
        // as when its screen goes, which is taken for a no.
        note("the compositor took the question down");
        shell.close_faces();
        shell.over = None;
        shell.answered(Some(Answer::Keep));
    }
}

impl Dispatch<wp_fractional_scale_v1::WpFractionalScaleV1, ()> for Shell {
    fn event(
        shell: &mut Self,
        fraction: &wp_fractional_scale_v1::WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // The scale comes in parts of 120 to one. Told the one it already
        // has, there is nothing to draw again.
        let new = |face: &Face, scale: Scale| face.fraction == *fraction && face.scale != scale;
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event
            && let scale = Scale::from_numerator(scale)
            && shell.faces.iter().any(|face| new(face, scale))
        {
            let faces = shell.faces.iter_mut();
            for face in faces.filter(|face| new(face, scale)) {
                face.scale = scale;
            }
            shell.stale = true;
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for Shell {
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let pointing = capabilities.contains(wl_seat::Capability::Pointer);
            let _ = pointing.then(|| seat.get_pointer(handle, ()));
            let typing = capabilities.contains(wl_seat::Capability::Keyboard);
            let _ = typing.then(|| seat.get_keyboard(handle, ()));
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for Shell {
    fn event(
        shell: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap { fd, size, .. } => shell.learn_layout(fd, size),
            // The keyboard comes after not having been on any face up: it
            // leaves before it comes, and is forgotten as a face is taken
            // down, which it is not told to leave.
            wl_keyboard::Event::Enter { surface, .. } => {
                shell.again();
                shell.keyboard = Some(surface);
            }
            wl_keyboard::Event::Leave { .. } => shell.keyboard = None,
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => shell.modifiers((mods_depressed, mods_latched, mods_locked, group)),
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(state),
                ..
            } => shell.keyed(key, state == wl_keyboard::KeyState::Pressed),
            _ => {}
        }
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for Shell {
    fn event(
        shell: &mut Self,
        pointer: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                let on = shell
                    .faces
                    .iter()
                    .position(|face| *face.sheet.surface() == surface);
                shell.over = on.map(|on| (on, (whole(surface_x), whole(surface_y))));
                shell.moved = true;
                // Over a picture to pick from, the pointer is a crosshair.
                if let Some((Asking::Pick(_), globals)) = &shell.asked {
                    let shapes = &globals.shapes;
                    let shape = shell
                        .shape
                        .get_or_insert_with(|| shapes.get_pointer(pointer, handle, ()));
                    shape.set_shape(serial, wp_cursor_shape_device_v1::Shape::Crosshair);
                }
            }
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                let at = (whole(surface_x), whole(surface_y));
                shell.over = shell.over.map(|(on, _)| (on, at));
                shell.moved = true;
            }
            // Gone from the box, it is over none of its buttons.
            wl_pointer::Event::Leave { .. } => {
                shell.over = None;
                shell.moved = true;
            }
            wl_pointer::Event::Button {
                button,
                state: WEnum::Value(state),
                ..
            } => shell.pointed(button, state == wl_pointer::ButtonState::Pressed),
            _ => {}
        }
    }
}

impl Dispatch<wp_presentation_feedback::WpPresentationFeedback, ()> for Shell {
    fn event(
        shell: &mut Self,
        feedback: &wp_presentation_feedback::WpPresentationFeedback,
        event: wp_presentation_feedback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // What is asked is on the screen from when it is first drawn in a
        // frame, not from when it is made, which may be a while before, nor
        // from when it is put up, which behind a lock, or with the screens
        // off, may be long before it is seen (ADR 111). Drawn and then not
        // shown, as when the frame was dropped, it was still drawn for the
        // screen; one put up since, which takes its place, is waited for.
        let latest = shell
            .faces
            .iter()
            .any(|face| face.told.as_ref() == Some(feedback));
        match event {
            wp_presentation_feedback::Event::Presented { .. } => {
                shell.answering.shown(Instant::now());
                shell.faces.iter_mut().for_each(|face| face.told = None);
            }
            // Not shown, as a frame dropped for the next is, or one with
            // nothing new in it: drawn again, and asked again, in a while.
            wp_presentation_feedback::Event::Discarded if latest => {
                shell.redraw = Some(Instant::now() + REDRAWN);
            }
            _ => {}
        }
    }
}

impl Dispatch<wl_buffer::WlBuffer, ()> for Shell {
    fn event(
        _: &mut Self,
        buffer: &wl_buffer::WlBuffer,
        _: wl_buffer::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // All a buffer ever says is that the compositor has finished with
        // it, which it does once a newer picture has taken its place.
        buffer.destroy();
    }
}

impl Dispatch<wl_output::WlOutput, ()> for Shell {
    fn event(
        shell: &mut Self,
        output: &wl_output::WlOutput,
        event: wl_output::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let wl_output::Event::Name { name } = event {
            let known = shell
                .outputs
                .iter_mut()
                .filter(|(known, _)| known == output);
            known.for_each(|(_, called)| called.clone_from(&name));
        }
    }
}

delegate_noop!(Shell: wl_compositor::WlCompositor);
delegate_noop!(Shell: ignore wp_presentation::WpPresentation);
delegate_noop!(Shell: wl_subcompositor::WlSubcompositor);
delegate_noop!(Shell: wl_subsurface::WlSubsurface);
delegate_noop!(Shell: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(Shell: wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
delegate_noop!(Shell: ignore wl_shm::WlShm);
delegate_noop!(Shell: wl_shm_pool::WlShmPool);
delegate_noop!(Shell: ignore wl_surface::WlSurface);
delegate_noop!(Shell: zwlr_layer_shell_v1::ZwlrLayerShellV1);
delegate_noop!(Shell: wp_viewporter::WpViewporter);
delegate_noop!(Shell: wp_viewport::WpViewport);
delegate_noop!(Shell: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);

#[cfg(test)]
mod tests {
    use super::*;

    /// The portal's words in the language of `code`, or in English.
    fn words(code: &str) -> Words {
        Words::in_languages(&omorfos_i18n::PORTAL, &[code.to_owned()])
    }

    #[test]
    fn the_box_says_which_application_asks_or_that_a_program_does() {
        let english = words("en");
        assert_eq!(
            asking(&english, "org.example.App", Question::Picture),
            "org.example.App wants a picture of your screen"
        );
        assert_eq!(
            asking(&english, "", Question::Picture),
            "A program wants a picture of your screen"
        );
        assert_eq!(
            asking(&english, "", Question::Share),
            "A program wants to share your screen"
        );
        let (_, buttons) = asked(&english, "", Question::Share);
        assert_eq!(buttons, ["Cancel", "Share"]);
        assert_eq!(
            warning(&english, Question::Picture),
            "It would see everything on every screen."
        );
    }

    #[test]
    fn the_box_is_in_the_users_language() {
        let polish = words("pl");
        assert_eq!(
            asking(&polish, "org.example.App", Question::Share),
            "org.example.App chce udostępnić twój ekran"
        );
        assert_eq!(
            asking(&polish, "", Question::Picture),
            "Program chce zrobić zdjęcie twojego ekranu"
        );
        let (_, buttons) = asked(&polish, "", Question::Picture);
        assert_eq!(buttons, ["Anuluj", "Zrób zdjęcie"]);
        assert_eq!(
            warning(&polish, Question::Share),
            "Będzie widzieć wszystko na nim, dopóki nie przestaniesz."
        );
    }

    /// A picture two pixels across and one down: red, then blue.
    fn still() -> Still {
        Still {
            screen: "DP-1".to_owned(),
            size: (2, 1),
            pixels: vec![255, 0, 0, 0, 0, 255],
        }
    }

    #[test]
    fn a_colour_is_picked_from_where_the_pointer_is_on_the_picture() {
        let still = still();
        assert_eq!(still.at((0, 0), (2, 1)), Some([255, 0, 0]));
        assert_eq!(still.at((1, 0), (2, 1)), Some([0, 0, 255]));
        // Shown larger than it has pixels, as at a scale of two.
        assert_eq!(still.at((3, 1), (4, 2)), Some([0, 0, 255]));
        // Nowhere on it, nothing.
        for at in [(-1, 0), (0, -1), (2, 0), (0, 1)] {
            assert_eq!(still.at(at, (2, 1)), None, "at {at:?}");
        }
        // Nor where it has no pixels for.
        let short = Still {
            pixels: vec![255, 0, 0],
            ..still
        };
        assert_eq!(short.at((1, 0), (2, 1)), None);
    }

    #[test]
    fn the_loupe_is_below_and_right_of_the_pointer_unless_there_is_no_room() {
        let size = LOUPE.cast_signed();
        assert_eq!(loupe_at((100, 50), (640, 480)), (124, 74));
        let near = (640 - 30, 480 - 30);
        assert_eq!(
            loupe_at(near, (640, 480)),
            (near.0 - LOUPE_AWAY - size, near.1 - LOUPE_AWAY - size)
        );
    }

    /// A picture all of one colour, as large as the loupe shows.
    fn plain(colour: [u8; 3]) -> Still {
        let count = usize::try_from(SEEN * SEEN).unwrap();
        Still {
            screen: "DP-1".to_owned(),
            size: (SEEN, SEEN),
            pixels: colour.repeat(count),
        }
    }

    #[test]
    fn the_loupe_shows_the_pixels_round_the_pointer_larger_in_a_ring() {
        let ring = Color::rgb(1, 2, 3);
        let argb = |[red, green, blue]: [u8; 3]| u32::from_be_bytes([255, red, green, blue]);
        let middle = i64::from(SEEN / 2);
        let dark = paint_loupe(&plain([10, 20, 30]), (middle, middle), ring, Scale::ONE);
        let centre = LOUPE / 2;
        assert_eq!(dark.at(centre, centre), argb([10, 20, 30]), "the picture");
        assert_eq!(dark.at(centre, 1), argb([1, 2, 3]), "the ring");
        assert_eq!(dark.at(0, 0), 0, "and nothing outside it");
        // The pixel picked is outlined in what stands out from it.
        let edge = LOUPE * (SEEN / 2) / SEEN;
        assert_eq!(dark.at(edge, centre), argb([255, 255, 255]));
        let light = paint_loupe(&plain([250, 240, 230]), (middle, middle), ring, Scale::ONE);
        assert_eq!(light.at(edge, centre), argb([0, 0, 0]));
        // Past the edge of the picture there is nothing to show.
        let corner = paint_loupe(&plain([250, 240, 230]), (0, 0), ring, Scale::ONE);
        assert_eq!(corner.at(centre / 2, centre / 2), argb([0, 0, 0]));
    }

    #[test]
    fn a_picture_to_pick_from_is_shown_pixel_for_pixel() {
        let canvas = still().canvas();
        assert_eq!((canvas.width(), canvas.height()), (2, 1));
        assert_eq!(
            (canvas.at(0, 0), canvas.at(1, 0)),
            (0xffff_0000, 0xff00_00ff)
        );
    }

    /// The layout of the box asking for a picture of the screen.
    fn laid_out(theme: &Theme) -> Laid<2> {
        let asked = ("org.example.App", Question::Picture);
        laid(theme, (&mut Text::new(), &words("en")), asked)
    }

    #[test]
    fn an_application_with_the_longest_identifier_is_named_whole_and_its_buttons_go_under_it() {
        // An identifier may be as long as a name on D-Bus, one word with no
        // space, and is what the user says yes to: it is shown whole, not
        // cut short with an ellipsis after a name the user trusts (#400).
        let theme = Theme::default();
        let app = format!("org.mozilla.firefox.{}", "x".repeat(235));
        assert_eq!(
            crate::bus::identified(app.clone()),
            app,
            "an identifier the portal takes"
        );
        let words = words("en");
        let laid = laid(&theme, (&mut Text::new(), &words), (&app, Question::Share));
        let said: String = laid.question.iter().map(|row| row.said.as_str()).collect();
        let asked = asking(&words, &app, Question::Share);
        assert_eq!(said.replace(' ', ""), asked.replace(' ', ""));
        assert!(laid.question.len() > 2, "{:?}", laid.question);
        let short = laid_out(&theme);
        let grown = laid.size.1 - short.size.1;
        assert!(grown > 0, "the box grows to say it");
        assert_eq!(
            laid.buttons.map(|button| button.1),
            short.buttons.map(|button| button.1 + grown.cast_signed()),
            "its buttons go down with it"
        );
    }

    #[test]
    fn each_button_is_where_it_is_laid_out_and_nowhere_else() {
        let laid = laid_out(&Theme::default());
        let [keep, give] = laid.buttons;
        let (right, bottom) = (give.0 + give.2.cast_signed(), give.1 + give.3.cast_signed());
        assert_eq!(button_at(&laid, (give.0, give.1)), Some(Answer::Give));
        assert_eq!(
            button_at(&laid, (right - 1, bottom - 1)),
            Some(Answer::Give)
        );
        assert_eq!(button_at(&laid, (right, bottom - 1)), None);
        assert_eq!(button_at(&laid, (keep.0, keep.1)), Some(Answer::Keep));
        assert_eq!(button_at(&laid, (give.0 - 1, give.1)), None, "between them");
        assert_eq!(button_at(&laid, (40, 30)), None, "on what is said");
        assert_eq!(button_at(&laid, (-1, -1)), None);
        assert!(keep.0 < give.0, "the one that gives last");
    }

    #[test]
    fn the_button_that_gives_is_in_the_colour_of_what_is_picked_out() {
        let theme = Theme::default();
        // The keyboard on neither, as it is on no button but these two.
        let canvas = paint(
            &theme,
            (&mut Text::new(), &words("en")),
            (Scale::ONE, 2, None),
            ("org.example.App", Question::Picture),
        );
        let picked = theme.style(Part::QuestionButton, States::NONE.with(State::Active));
        let unpicked = theme.style(Part::QuestionButton, States::NONE);
        let argb =
            |color: Color| u32::from_be_bytes([color.alpha, color.red, color.green, color.blue]);
        // Near the top left corner of each, clear of the label.
        let laid = laid_out(&theme);
        let [keep, give] = laid.buttons;
        let near = |(left, top, _, _): (i32, i32, u32, u32)| {
            ((left + 4).unsigned_abs(), (top + 2).unsigned_abs())
        };
        let (x, y) = near(give);
        assert_eq!(canvas.at(x, y), argb(picked.background));
        let (x, y) = near(keep);
        assert_eq!(canvas.at(x, y), argb(unpicked.background));
        assert_eq!(canvas.units(), laid.size);
    }

    #[test]
    fn the_button_under_the_pointer_is_lit_as_the_theme_says() {
        let theme = Theme::default();
        // As `laid_out` lays it out.
        let asked = ("org.example.App", Question::Picture);
        let english = words("en");
        let drawn = |hovered| {
            let writing = (&mut Text::new(), &english);
            paint(&theme, writing, (Scale::ONE, 2, hovered), asked)
        };
        let argb =
            |color: Color| u32::from_be_bytes([color.alpha, color.red, color.green, color.blue]);
        let lit = |states: States| argb(theme.style(Part::QuestionButton, states).background);
        let laid = laid_out(&theme);
        // Near the top left corner of each, clear of the label.
        let near = |(left, top, _, _): (i32, i32, u32, u32)| {
            ((left + 4).unsigned_abs(), (top + 2).unsigned_abs())
        };
        let (keep, give) = (near(laid.buttons[KEEP]), near(laid.buttons[GIVE]));
        let hovered = States::NONE.with(State::Hovered);
        let active = States::NONE.with(State::Active);
        let over_keep = drawn(Some(KEEP));
        assert_eq!(over_keep.at(keep.0, keep.1), lit(hovered));
        assert_eq!(over_keep.at(give.0, give.1), lit(active), "and only it");
        let over_give = drawn(Some(GIVE));
        assert_eq!(
            over_give.at(give.0, give.1),
            lit(active.with(State::Hovered))
        );
        assert_eq!(over_give.at(keep.0, keep.1), lit(States::NONE));
        assert_ne!(
            lit(hovered),
            lit(States::NONE),
            "as the built-in theme has it"
        );
    }

    #[test]
    fn the_button_the_keyboard_is_on_is_drawn_so() {
        let theme = Theme::default();
        let asked = ("org.example.App", Question::Share);
        let english = words("en");
        let drawn = |focus| {
            let writing = (&mut Text::new(), &english);
            paint(&theme, writing, (Scale::ONE, focus, None), asked)
        };
        let (on_keep, on_none) = (drawn(KEEP), drawn(2));
        let laid = laid_out(&theme);
        let (left, top, wide, tall) = laid.buttons[KEEP];
        // Somewhere about Cancel looks otherwise, where the theme rings it.
        let around = (left - 6..left + wide.cast_signed() + 6)
            .flat_map(|x| (top - 6..top + tall.cast_signed() + 6).map(move |y| (x, y)));
        let differs = around
            .filter(|(x, y)| {
                on_keep.at(x.unsigned_abs(), y.unsigned_abs())
                    != on_none.at(x.unsigned_abs(), y.unsigned_abs())
            })
            .count();
        assert!(differs > 0, "Cancel is drawn as the keyboard's");
    }
}
