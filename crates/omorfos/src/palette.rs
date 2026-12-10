//! The arrangements a window can be put in, shown as small pictures under
//! the third button of its titlebar when the pointer rests on it.
//!
//! A click on a part of a picture makes a workspace cut up that way, with
//! the window in that part. A click on the button itself still makes the
//! window fullscreen. See `docs/adr/0039-windows-sharing-a-workspace.md`.

use omorfos_i18n::{Value, Words};
use std::sync::Arc;
use std::time::{Duration, Instant};

use omorfos_config::{Part, State, States, Theme};
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use omorfos_core::{Arrangement, Button, Home, WindowId};

use crate::Scale;
use crate::compositor::{Compositor, Ours, Painted};
use crate::paint::{Canvas, Text};
use crate::shadows::Shadowing;

/// How long the pointer rests on the button before the pictures come.
const REST: Duration = Duration::from_millis(400);
/// The room round the pictures and between one and the next, the size of
/// each, and the room between the parts of one, in units of layout.
const PAD: u32 = 8;
const PICTURE: (u32, u32) = (44, 30);
const GAP: i32 = 2;
/// How far outside the pictures the pointer may stray before they go.
const STRAY: i32 = 8;
/// The height of the line of words under the pictures, which says what
/// the one under the pointer is, at least: as tall as a line of a menu's
/// row's text, where that is taller.
const CAPTION: u32 = 22;
/// How far the arrow that points at the button stands up from the
/// pictures, and so how wide it is at its foot: twice that. The pictures
/// are this far under the titlebar, so that the arrow is seen against the
/// window and not lost in a titlebar of its own colour.
pub(crate) const ARROW: u32 = 6;

/// The names of the messages of what each arrangement is called, and of
/// where in it each of its parts is, in the order of [`Arrangement::ALL`]
/// and of the parts.
const NAMES: [(&str, &[&str]); 7] = [
    ("two-side-by-side", &["on-the-left", "on-the-right"]),
    ("one-above-the-other", &["at-the-top", "at-the-bottom"]),
    (
        "one-beside-two",
        &["on-the-left", "at-the-top-right", "at-the-bottom-right"],
    ),
    (
        "two-beside-one",
        &["at-the-top-left", "at-the-bottom-left", "on-the-right"],
    ),
    (
        "one-above-two",
        &["at-the-top", "at-the-bottom-left", "at-the-bottom-right"],
    ),
    (
        "two-above-one",
        &["at-the-top-left", "at-the-top-right", "at-the-bottom"],
    ),
    (
        "four-quarters",
        &[
            "at-the-top-left",
            "at-the-bottom-left",
            "at-the-top-right",
            "at-the-bottom-right",
        ],
    ),
];

/// What the words under the pictures say, as `words` says it: what the
/// part under the pointer is, or what the pictures are for.
fn caption(words: &Words, picked: Option<(usize, usize)>) -> String {
    let named = picked.map(|(arrangement, part)| {
        let (name, parts) = NAMES[arrangement];
        let (name, part) = (words.say(name, &[]), words.say(parts[part], &[]));
        let given = [
            ("arrangement", Value::Words(&name)),
            ("part", Value::Words(&part)),
        ];
        words.say("placed", &given)
    });
    named.unwrap_or_else(|| words.say("choose-place", &[]))
}

/// The pictures while they are up: whose, where, and which part of which
/// the pointer is on.
#[derive(Debug)]
pub(crate) struct Shown {
    window: WindowId,
    pub(crate) area: Rect,
    picked: Option<(usize, usize)>,
    /// How far along them the arrow that points at the button is.
    arrow: u32,
    /// What they were painted for, to know when to paint them again.
    look: (Theme, Scale),
    pub(crate) pixels: Painted,
    /// The shadow they cast, as a menu does.
    pub(crate) shadow: Option<Shadowing>,
}

/// The pictures as they are wanted: whose, where, how far along them the
/// arrow is, and which part of which the pointer is on.
type Wanted = (WindowId, Rect, u32, Option<(usize, usize)>);

/// The pictures of arrangements, and the pointer resting for them.
#[derive(Debug, Default)]
pub(crate) struct Palette {
    /// The window on whose button the pointer is resting, and since when.
    resting: Option<(WindowId, Instant)>,
    pub(crate) shown: Option<Shown>,
}

impl Palette {
    /// When the pictures the pointer is resting for are due.
    pub(crate) fn deadline(&self) -> Option<Instant> {
        let waiting = self.resting.filter(|_| self.shown.is_none());
        waiting.map(|(_, since)| since + REST)
    }

    /// Takes the pictures away, as a key does.
    pub(crate) fn dismiss(&mut self) {
        self.shown = None;
        self.resting = None;
    }
}

/// Where each part of each arrangement is drawn, for pictures whose corner
/// is at `corner`: which arrangement, which of its parts, and where.
fn parts(corner: DomainPoint) -> impl Iterator<Item = (usize, usize, Rect)> {
    let pictures = Arrangement::ALL.into_iter().enumerate();
    pictures.flat_map(move |(index, arrangement)| {
        let along = u32::try_from(index).unwrap_or(0) * (PICTURE.0 + PAD) + PAD;
        let at = corner.offset(along.cast_signed(), PAD.cast_signed());
        let whole = Rect::new(at, DomainSize::new(PICTURE.0, PICTURE.1));
        let parts = arrangement.parts(whole).into_iter().enumerate();
        parts.map(move |(part, at)| (index, part, at))
    })
}

/// How tall the line of words under the pictures is under `theme`.
fn caption_tall(theme: &Theme) -> u32 {
    theme.font(Part::MenuItem, States::NONE).line().max(CAPTION)
}

/// How large the pictures are altogether under `theme`, with the words
/// under them.
fn size(theme: &Theme) -> DomainSize {
    let count = u32::try_from(Arrangement::ALL.len()).unwrap_or(1);
    let height = PICTURE.1 + 2 * PAD + caption_tall(theme);
    DomainSize::new(count * (PICTURE.0 + PAD) + PAD, height)
}

/// Paints the pictures: each part a block, and the one the pointer is on
/// picked out as a menu's row is; under them, in words, what that one is;
/// and over them an arrow, `arrow` along, that points up at the button
/// they belong to. The arrow stands [`ARROW`] above the rest, in the room
/// left between them and the titlebar.
fn paint(
    (text, said): (&mut Text, &Words),
    theme: &Theme,
    scale: Scale,
    (picked, arrow): (Option<(usize, usize)>, u32),
) -> Canvas {
    let size = size(theme);
    let ground = theme.style(Part::Menu, States::NONE);
    let mut canvas = Canvas::scaled(size.width, size.height + ARROW, scale);
    let down = ARROW.cast_signed();
    canvas.draw_box((0, down, size.width, size.height), &ground);
    // The arrow: a row for each step down from its point, each wider than
    // the last, edged as the pictures are and open at its foot onto them.
    let edge = ground.border.top.color;
    for row in 0..=ARROW {
        let outer = row + 1;
        let left = arrow.saturating_sub(outer).cast_signed();
        if row < ARROW {
            canvas.fill((left, row.cast_signed(), 2 * outer, 1), edge);
        }
        canvas.fill((left + 1, row.cast_signed(), 2 * row, 1), ground.ground());
    }
    let plain = theme.style(Part::MenuSeparator, States::NONE).color;
    let chosen = States::NONE.with(State::Hovered);
    let chosen = theme.style(Part::MenuItem, chosen).ground();
    for (arrangement, part, at) in parts(DomainPoint::new(0, down)) {
        let ink = if picked == Some((arrangement, part)) {
            chosen
        } else {
            plain
        };
        // A little apart, so that the parts of a picture can be told.
        let width = at.size.width.saturating_sub(GAP.unsigned_abs());
        let height = at.size.height.saturating_sub(GAP.unsigned_abs());
        canvas.fill((at.origin.x, at.origin.y, width, height), ink);
    }
    let words = theme.style(Part::MenuItem, States::NONE).color;
    let font = theme.font(Part::MenuItem, States::NONE);
    let under = (PICTURE.1 + 2 * PAD).cast_signed() + down;
    let room = size.width.saturating_sub(2 * PAD);
    let line = (PAD.cast_signed(), under - 4, room, caption_tall(theme));
    text.draw(&mut canvas, &caption(said, picked), line, words, font);
    canvas
}

impl Compositor {
    /// Whether the pointer is on the pictures, which then have it and
    /// nothing under them does.
    pub(crate) fn over_palette(&self) -> bool {
        let shown = self.hover.palette.shown.as_ref();
        shown.is_some_and(|shown| shown.area.contains(self.pointer_position()))
    }

    /// Puts the window the pictures are of in the part the pointer is on,
    /// if it is on one, and takes the pictures away.
    /// What of the pictures the pointer is on, while they are up: a part
    /// of an arrangement, for a window, or nothing, between them.
    pub(crate) fn arrangement_pointed(&self) -> Option<Ours> {
        let shown = self.hover.palette.shown.as_ref();
        shown.map(|shown| Ours::Picture(shown.picked.map(|picked| (shown.window, picked))))
    }

    pub(crate) fn choose_arrangement(&mut self) {
        let shown = self.hover.palette.shown.take();
        let chosen = shown.and_then(|shown| Some((shown.window, shown.picked?)));
        if let Some((window, (arrangement, part))) = chosen {
            self.desktop
                .arrange(window, Arrangement::ALL[arrangement], part);
        }
    }

    /// Brings the pictures up when the pointer has rested on the third
    /// button of the titlebar of a window on a desktop, keeps them while
    /// it is on them or the button, and paints them as the pointer moves
    /// over them.
    pub(crate) fn offer_arrangements(&mut self, now: Instant) {
        let was = self.hover.palette.shown.take();
        let rested = self.hover.palette.resting;
        let (wanted, resting) = self.arrangements(was.as_ref(), rested, now);
        let scale = self.pointer_scale();
        let config = Arc::clone(self.store.current());
        let theme = &config.theme;
        let (text, shades, said) = (&mut self.text, &mut self.animation.shades, &self.words);
        self.hover.palette.shown = wanted.map(|(window, area, arrow, picked)| {
            // Painted again only if something about them has changed.
            let same = |shown: &Shown| {
                let placed = (shown.window, shown.area, shown.arrow, shown.picked);
                placed == (window, area, arrow, picked)
                    && shown.look.0 == *theme
                    && shown.look.1 == scale
            };
            let (kept, had) = match was {
                Some(shown) if same(&shown) => (Some(shown), None),
                was => (None, was.and_then(|was| was.shadow)),
            };
            kept.unwrap_or_else(|| {
                // The shadow falls from the pictures, not from the arrow.
                let ground = theme.style(Part::Menu, States::NONE);
                let under = (
                    area.origin.x,
                    area.origin.y,
                    area.size.width,
                    area.size.height,
                );
                Shown {
                    window,
                    area,
                    picked,
                    arrow,
                    look: (theme.clone(), scale),
                    pixels: Painted::new(&paint((text, said), theme, scale, (picked, arrow))),
                    shadow: shades.cast(&ground, scale, under, had),
                }
            })
        });
        self.hover.palette.resting = resting;
    }

    /// What pictures are wanted now and what the pointer is resting for,
    /// given what `was` shown and how long it had `rested`.
    fn arrangements(
        &self,
        was: Option<&Shown>,
        rested: Option<(WindowId, Instant)>,
        now: Instant,
    ) -> (Option<Wanted>, Option<(WindowId, Instant)>) {
        let point = self.pointer_position();
        let theme = &self.store.current().theme;
        let button = self.hover.button;
        let button = button.filter(|(_, which)| *which == Button::Maximize);
        let on = button.map(|(window, _)| window);
        // Where the pictures of a window would go, if it is on a desktop:
        // a little under its button, with the arrow reaching up to the
        // middle of the button across the room between.
        let under = |window: WindowId| {
            let mut frames = self.desktop.frames();
            let frame = frames.find(|frame| frame.window().id == window)?;
            let button = frame.decoration?.button(Button::Maximize);
            let down = (button.size.height + ARROW).cast_signed();
            let corner = button.origin.offset(0, down);
            let placed = (Rect::new(corner, size(theme)), button.size.width / 2);
            (frame.home == Home::Desktop).then_some(placed)
        };
        let since = |window: WindowId| {
            let already = rested.filter(|(on, _)| *on == window);
            (window, already.map_or(now, |(_, since)| since))
        };
        let resting = on.filter(|_| self.drag.is_none()).map(since);
        let due = resting.filter(|(_, since)| now.saturating_duration_since(*since) >= REST);
        let kept = was.filter(|shown| {
            let grown = Rect::new(
                shown.area.origin.offset(-STRAY, -STRAY),
                DomainSize::new(
                    shown.area.size.width + 2 * STRAY.unsigned_abs(),
                    shown.area.size.height + 2 * STRAY.unsigned_abs(),
                ),
            );
            let near = grown.contains(point) || on == Some(shown.window);
            near && under(shown.window) == Some((shown.area, shown.arrow))
        });
        let wanted = kept.map(|shown| (shown.window, shown.area, shown.arrow));
        let wanted = wanted.or_else(|| {
            let (window, _) = due?;
            let (area, arrow) = under(window)?;
            Some((window, area, arrow))
        });
        let wanted = wanted.map(|(window, area, arrow)| {
            let picked = parts(area.origin).find(|(.., at)| at.contains(point));
            let picked = picked.map(|(arrangement, part, _)| (arrangement, part));
            (window, area, arrow, picked)
        });
        (wanted, resting)
    }
}
