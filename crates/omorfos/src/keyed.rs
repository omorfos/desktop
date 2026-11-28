//! What says a window is being moved or resized by the keyboard (ADR 116):
//! a card in the middle of the window, on glass, saying what is done to
//! which window, where it is on its screen or how large it is to be, and
//! the keys that move it, keep it and put it back, each drawn as a key.

use omorfos_config::{Part, States, Theme};
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use omorfos_i18n::{Value, Words};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::utils::{Logical, Point};

use crate::Scale;
use crate::compositor::{Compositor, Element, Painted, View, logical};
use crate::glass::{self, Pane};
use crate::input::Keyed;
use crate::paint::{Canvas, Text};
use crate::shadows::Shadowing;

/// How much room each line of the card has beyond its text, the line of
/// what is done, the one under it, and a line of keys beyond its keys; how
/// far apart two keys are, and a key from what it does.
const HEADING_ROOM: u32 = 4;
const DETAIL_ROOM: u32 = 8;
const KEYS_ROOM: u32 = 8;
const KEY_GAP: u32 = 4;
/// The most of a program's name the card says, as a program names itself
/// and could make it wider than the screen.
const LONGEST: usize = 40;

/// A program's name, cut short with an ellipsis past [`LONGEST`].
fn short(name: &str) -> String {
    let mut chars = name.chars();
    let kept: String = chars.by_ref().take(LONGEST).collect();
    if chars.next().is_some() {
        format!("{kept}…")
    } else {
        kept
    }
}

/// How tall each line of the card is, from the fonts the theme gives it:
/// the line of what is done, the one under it, a line of keys, and a key.
fn heights(theme: &Theme) -> (u32, u32, u32, u32) {
    let tall = |part: Part| crate::paint::line_height(theme.font(part, States::NONE).size.get());
    let key = theme.style(Part::MovingKey, States::NONE);
    let key = tall(Part::MovingKey) + key.inset().down();
    (
        tall(Part::Moving) + HEADING_ROOM,
        tall(Part::MovingDetail) + DETAIL_ROOM,
        key + KEYS_ROOM,
        key,
    )
}
const SAID_GAP: u32 = 8;
const GROUP_GAP: u32 = 16;
/// The room before each block of lines of keys: what moves it apart from
/// what is done and where, and what keeps it or puts it back apart from
/// what moves it.
const BLOCK_GAP: u32 = 12;

/// A line of keys: groups of keys, each with what they do.
type Line = Vec<(Vec<String>, String)>;

/// Blocks of lines of keys, set apart from each other.
type Blocks = Vec<Vec<Line>>;

/// The card as it is shown.
#[derive(Debug)]
pub(crate) struct Card {
    /// What it says, a line at a time, as the tests read it.
    says: Vec<String>,
    /// What it was painted for, to know when to paint it again: the
    /// window and how far it has gone, the scale and the look.
    made: (Keyed, Scale, Theme),
    /// Where it is, in the middle of the window as it is drawn, and how
    /// large it is, in units of layout.
    area: Rect,
    size: (u32, u32),
    pixels: Painted,
    shadow: Option<Shadowing>,
}

/// What the card says: what is done, where or how large, and its blocks of
/// lines of keys: those that move or resize it, a line each, and those that
/// keep it or put it back.
fn lines(
    words: &Words,
    resize: bool,
    (program, detail): (&str, String),
) -> (String, String, Blocks) {
    let program = [("program", Value::Words(program))];
    let heading = if resize {
        "resizing-window"
    } else {
        "moving-window"
    };
    let heading = words.say(heading, &program);
    let say = |name: &str| words.say(name, &[]);
    let does = if resize { "keyed-resize" } else { "keyed-move" };
    let keys = |names: &[&str]| {
        names
            .iter()
            .map(|name| (*name).to_owned())
            .collect::<Vec<_>>()
    };
    let blocks = vec![
        vec![
            vec![(keys(&["←", "↑", "↓", "→"]), say(does))],
            vec![(keys(&["Shift"]), say("keyed-larger"))],
            vec![(keys(&["Ctrl"]), say("keyed-finer"))],
        ],
        vec![vec![
            (keys(&["Enter"]), say("keyed-keep")),
            (keys(&["Esc"]), say("keyed-cancel")),
        ]],
    ];
    (heading, detail, blocks)
}

/// What the card says, a line at a time: what is done, where or how
/// large, and each line of keys.
fn said(heading: String, detail: String, blocks: &[Vec<Line>]) -> Vec<String> {
    let mut says = vec![heading, detail];
    let lines = blocks.iter().flatten().map(|line| {
        let groups = line
            .iter()
            .map(|(caps, said)| format!("{} {said}", caps.join(" ")));
        groups.collect::<Vec<_>>().join("  ")
    });
    says.extend(lines);
    says
}

/// How wide a line of keys is.
fn line_width(text: &mut Text, theme: &Theme, line: &Line) -> u32 {
    let key = theme.style(Part::MovingKey, States::NONE);
    let (key_font, said_font) = (
        theme.font(Part::MovingKey, States::NONE),
        theme.font(Part::Moving, States::NONE),
    );
    let groups = line.iter().map(|(keys, said)| {
        let caps = keys
            .iter()
            .map(|cap| text.measure(cap, key_font) + key.inset().across());
        let caps: u32 =
            caps.sum::<u32>() + KEY_GAP * u32::try_from(keys.len()).unwrap_or(0).saturating_sub(1);
        caps + SAID_GAP + text.measure(said, said_font)
    });
    let groups: Vec<u32> = groups.collect();
    groups.iter().sum::<u32>()
        + GROUP_GAP * u32::try_from(groups.len()).unwrap_or(0).saturating_sub(1)
}

/// Paints the card.
fn paint(
    text: &mut Text,
    theme: &Theme,
    (heading, detail, blocks): (&str, &str, &[Vec<Line>]),
    other: (&str, &str, &[Vec<Line>]),
    scale: Scale,
) -> Canvas {
    let (heading_tall, detail_tall, row_tall, cap_tall) = heights(theme);
    let card = theme.style(Part::Moving, States::NONE);
    let font = theme.font(Part::Moving, States::NONE);
    let detail_style = theme.style(Part::MovingDetail, States::NONE);
    let detail_font = theme.font(Part::MovingDetail, States::NONE);
    let key = theme.style(Part::MovingKey, States::NONE);
    let key_font = theme.font(Part::MovingKey, States::NONE);
    let widths: Vec<u32> = blocks
        .iter()
        .flatten()
        .map(|line| line_width(text, theme, line))
        .collect();
    let widest = widths.iter().copied().max().unwrap_or(0);
    // As wide as the card of the other way would be too, so that it does
    // not change width as the one changes to the other.
    let (other_heading, other_detail, other_blocks) = other;
    let others = other_blocks.iter().flatten();
    let others = others
        .map(|line| line_width(text, theme, line))
        .max()
        .unwrap_or(0);
    let widest = widest
        .max(others)
        .max(text.measure(heading, font))
        .max(text.measure(other_heading, font))
        .max(text.measure(detail, detail_font))
        .max(text.measure(other_detail, detail_font));
    let inset = card.inset();
    let rows = u32::try_from(widths.len()).unwrap_or(0);
    let gaps = u32::try_from(blocks.len()).unwrap_or(0) * BLOCK_GAP;
    let (width, height) = (
        widest + inset.across(),
        heading_tall + detail_tall + gaps + rows * row_tall + inset.down(),
    );
    let mut canvas = Canvas::scaled(width, height, scale);
    canvas.draw_box((0, 0, width, height), &card);
    let (left, top) = (inset.left.cast_signed(), inset.top.cast_signed());
    let centred = |wide: u32| left + (widest.saturating_sub(wide) / 2).cast_signed();
    let heading_wide = text.measure(heading, font);
    text.draw(
        &mut canvas,
        heading,
        (centred(heading_wide), top, heading_wide, heading_tall),
        card.color,
        font,
    );
    let detail_wide = text.measure(detail, detail_font);
    let below = top + heading_tall.cast_signed();
    text.draw(
        &mut canvas,
        detail,
        (centred(detail_wide), below, detail_wide, detail_tall),
        detail_style.color,
        detail_font,
    );
    let mut row = below + detail_tall.cast_signed();
    let mut widths = widths.into_iter();
    for block in blocks {
        row += BLOCK_GAP.cast_signed();
        for (line, wide) in block.iter().zip(widths.by_ref()) {
            let mut at = centred(wide);
            let cap_top = row + ((row_tall - cap_tall) / 2).cast_signed();
            for (keys, said) in line {
                for cap in keys {
                    let cap_wide = text.measure(cap, key_font) + key.inset().across();
                    canvas.draw_box((at, cap_top, cap_wide, cap_tall), &key);
                    let inside = (
                        at + key.inset().left.cast_signed(),
                        cap_top,
                        text.measure(cap, key_font),
                        cap_tall,
                    );
                    text.draw(&mut canvas, cap, inside, key.color, key_font);
                    at += (cap_wide + KEY_GAP).cast_signed();
                }
                at += (SAID_GAP - KEY_GAP).cast_signed();
                let said_wide = text.measure(said, font);
                text.draw(
                    &mut canvas,
                    said,
                    (at, row, said_wide, row_tall),
                    card.color,
                    font,
                );
                at += (said_wide + GROUP_GAP).cast_signed();
            }
            row += row_tall.cast_signed();
        }
    }
    canvas
}

impl Card {
    /// Adds the card, as much of it as `opacity` says, with its shadow and
    /// the glass under it: as it is shown, or as it fades out.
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
        let at = Point::<i32, Logical>::from((self.area.origin.x, self.area.origin.y));
        elements.extend(self.pixels.element(renderer, at.to_f64(), view, opacity));
        let glass = elements.len();
        if let Some(shadow) = &self.shadow {
            shadow.elements(renderer, opacity, view, elements);
        }
        let style = self.made.2.style(Part::Moving, States::NONE);
        let area = logical(self.area);
        let key = glass::key(&"keyed");
        panes.extend(Pane::of(
            &style,
            (area, view),
            (key, glass, elements.len()),
            opacity,
        ));
    }
}

impl Compositor {
    /// What the card says, a line at a time; nothing while no window is
    /// moved or resized by the keyboard.
    #[must_use]
    pub fn keyed_card(&self) -> &[String] {
        self.keyed_card.as_ref().map_or(&[], |card| &card.says)
    }

    /// Brings the card up to date with the window moved or resized by the
    /// keyboard, if one is: in the middle of the window as it is drawn,
    /// and painted again only when what it says, or the look, changes.
    pub(crate) fn note_keyed(&mut self) {
        let was = self.keyed_card.take();
        // The card goes with the mode, which ends as its window loses the
        // keyboard or the session is locked, or is drawn no longer.
        let (focused, locked) = (self.desktop.focused(), self.is_locked());
        let going = self
            .keyed
            .filter(|keyed| Some(keyed.window()) == focused && !locked);
        let drawn = going.and_then(|keyed| {
            let mut shown = self.scene.iter();
            let shown = shown.find(|shown| shown.id == keyed.window());
            shown.map(|shown| (keyed, shown.outer))
        });
        let Some((keyed, outer)) = drawn else {
            // Gone with the mode, it fades out as it was.
            if let Some(card) = was {
                self.keyed_card_goes(card);
            }
            return;
        };
        // Painted at the scale of the window's own screen, and again only
        // when where it is to be, or how large, or the look, changes: as it
        // glides, it is only put where the window is drawn.
        let scale = self.head_for(outer).map_or(Scale::ONE, |head| head.scale);
        let made = (keyed, scale, self.store.current().theme.clone());
        let (kept, had) = match was {
            Some(card) if card.made == made => (Some(card), None),
            was => (None, was.and_then(|was| was.shadow)),
        };
        // What it says is worked out only when it is to be painted.
        let words = kept
            .is_none()
            .then(|| (self.card_words(keyed), self.card_words(keyed.other())));
        let text = &mut self.text;
        let (says, pixels, (width, height), had) = kept.map_or_else(
            || {
                let ((heading, detail, keys), other) = words.unwrap_or_default();
                let other = (other.0.as_str(), other.1.as_str(), other.2.as_slice());
                let canvas = paint(text, &made.2, (&heading, &detail, &keys), other, scale);
                let says = said(heading, detail, &keys);
                (says, Painted::new(&canvas), canvas.units(), had)
            },
            |card| (card.says, card.pixels, card.size, card.shadow),
        );
        let middle = (
            outer.origin.x + (outer.size.width / 2).cast_signed(),
            outer.origin.y + (outer.size.height / 2).cast_signed(),
        );
        let corner = DomainPoint::new(
            middle.0 - (width / 2).cast_signed(),
            middle.1 - (height / 2).cast_signed(),
        );
        // The shadow falls where the card is now, made again only as needed.
        let style = made.2.style(Part::Moving, States::NONE);
        let under = (corner.x, corner.y, width, height);
        let shadow = self.animation.shades.cast(&style, scale, under, had);
        // As it comes, it fades in, as the theme says.
        let coming = self.animation.motion.presence(&made.2, Part::Moving, 0);
        self.animation.keyed_seen = coming;
        self.keyed_card = Some(Card {
            says,
            made,
            area: Rect::new(corner, DomainSize::new(width, height)),
            size: (width, height),
            pixels,
            shadow,
        });
    }

    /// What the card says of the window `keyed` moves or resizes: what is
    /// done to which, where its corner is on its screen or how large the
    /// window is to be, and the lines of keys.
    fn card_words(&self, keyed: Keyed) -> (String, String, Blocks) {
        let window = keyed.window();
        let facts = self.frame_facts(window);
        let model = self.desktop.window(window);
        let program = model
            .map(|window| short(&window.app_id))
            .unwrap_or_default();
        let detail = if keyed.resizing() {
            // The window's own size: its frame's, less what decorates it.
            let size = [
                ("width", Value::Number(i64::from(facts.client.width))),
                ("height", Value::Number(i64::from(facts.client.height))),
            ];
            self.words.say("resizing-to", &size)
        } else {
            // From the corner of the screen most of it is on.
            let corner = facts.outer.origin;
            let screen = self.head_for(facts.outer).map(|head| head.area().loc);
            let screen = screen.unwrap_or_default();
            let place = [
                ("x", Value::Number(i64::from(corner.x - screen.x))),
                ("y", Value::Number(i64::from(corner.y - screen.y))),
            ];
            self.words.say("moving-at", &place)
        };
        lines(&self.words, keyed.resizing(), (&program, detail))
    }

    /// Adds the card, if it is shown, as much of it as there is to see as
    /// it comes.
    pub(crate) fn keyed_elements<R>(
        &self,
        renderer: &mut R,
        view: View,
        drawn: (&mut Vec<Element<R>>, &mut Vec<Pane>),
    ) where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let Some(card) = &self.keyed_card else {
            return;
        };
        let seen = self.animation.keyed_seen;
        Self::sized(view, seen, drawn, |drawn| {
            card.elements(renderer, view, seen.opacity, drawn);
        });
    }
}
