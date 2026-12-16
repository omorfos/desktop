//! A canvas to draw on, and text to draw on it.
//!
//! Everything is drawn on the CPU into a [`Canvas`], which whoever is
//! drawing then hands to its renderer or its compositor. That keeps drawing
//! independent of where the pixels go, so the same code runs in the
//! compositor, in a shell component and in tests, and it only happens when
//! what is drawn changes, not every frame.

use cosmic_text::{
    Attrs, Buffer, Ellipsize, EllipsizeHeightLimit, Family, FontSystem, Metrics, Shaping,
    Style as Slant, SwashCache, Weight, Wrap,
};
use std::borrow::Cow;
use std::collections::HashMap;
use std::ops::Range;

use omorfos_config::{Color, Edges, Font, Style};

use crate::Scale;

/// A rectangle on a canvas: left, top, width, height, in units of layout.
pub type Area = (i32, i32, u32, u32);

/// A rectangle of pixels being drawn, initially transparent.
///
/// What is drawn is described in units of layout, and the canvas has as
/// many pixels to a unit as its scale says, so the same drawing comes out
/// sharp on any screen.
///
/// Pixels are stored as ARGB with premultiplied alpha, in the byte order
/// renderers call `Argb8888`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Canvas {
    /// The size in pixels.
    width: u32,
    height: u32,
    /// The size in units of layout.
    units: (u32, u32),
    scale: Scale,
    pixels: Vec<u8>,
    /// How many pixels each row of `pixels` holds, and which of them is
    /// its pixel `(0, 0)`, counted from the first: its own size and the
    /// first, but while it is painted on as a part of itself
    /// ([`Canvas::painting_at`]).
    stride: u32,
    first: i64,
    /// Where it may be drawn on, while it is kept to part of itself: the
    /// pixels of these rectangles, none of which overlaps another, or
    /// everywhere where there are none.
    clip: Option<Vec<Rect>>,
}

/// A rectangle of a canvas's pixels: its left, top, right and bottom, the
/// last two just past it.
type Rect = (u32, u32, u32, u32);

impl Canvas {
    /// The most pixels a canvas has: more than the largest screen there is
    /// to draw on has, 15360 by 8640. What a canvas is asked to be is
    /// worked out from what is to be drawn, some of which programs say, as
    /// how wide a window is; and memory for more than the machine has is
    /// not refused but ends whoever asks for it (ADR 91).
    pub const MOST_PIXELS: u64 = 1 << 27;

    /// A canvas with one pixel to a unit.
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self::scaled(width, height, Scale::ONE)
    }

    /// A canvas `width` by `height` units, with `scale` pixels to a unit.
    ///
    /// One that would have more than [`Self::MOST_PIXELS`] is a single
    /// pixel, with nothing on it: it is drawn on as any canvas is, to no
    /// effect, and whoever asked for it goes on.
    #[must_use]
    pub fn scaled(width: u32, height: u32, scale: Scale) -> Self {
        let (_, pixels_wide) = span(scale, 0, width);
        let (_, pixels_high) = span(scale, 0, height);
        let fits = u64::from(pixels_wide) * u64::from(pixels_high) <= Self::MOST_PIXELS;
        let ((pixels_wide, pixels_high), units) = if fits {
            ((pixels_wide, pixels_high), (width, height))
        } else {
            ((1, 1), (1, 1))
        };
        let bytes =
            usize::try_from(u64::from(pixels_wide) * u64::from(pixels_high) * 4).unwrap_or(0);
        Self {
            width: pixels_wide,
            height: pixels_high,
            units,
            scale,
            pixels: vec![0; bytes],
            stride: pixels_wide,
            first: 0,
            clip: None,
        }
    }

    /// Keeps what is drawn on it from now on to `areas`, in units of
    /// layout, until [`Canvas::unclip`]: what was drawn elsewhere is left
    /// as it is, and inside them each pixel comes out as drawn without
    /// them (ADR 139). What is drawn only part of, as the window of a
    /// program changed only there, is drawn so, by all that draws it,
    /// without it knowing. Areas that overlap are kept to the rectangle
    /// round them, so that no pixel is drawn twice.
    pub fn clip_to(&mut self, areas: &[Area]) {
        let rects = areas.iter().filter_map(|&(x, y, wide, tall)| {
            let (left, across) = span(self.scale, x, wide);
            let (top, down) = span(self.scale, y, tall);
            self.rect((left, top), (across, down))
        });
        self.clip = Some(apart(rects.collect()));
    }

    /// Keeps it, a canvas to be drawn over `other` at `(x, y)` in units of
    /// layout, to as much of itself as lands where `other` is kept to, or
    /// lets it be drawn on everywhere where `other` may be.
    pub fn clip_as(&mut self, other: &Self, (x, y): (i32, i32)) {
        let (left, top) = (self.scale.pixels(x), self.scale.pixels(y));
        self.clip = other
            .clip
            .as_ref()
            .map(|clip| self.moved(clip, (left, top), (self.width, self.height)));
    }

    /// The pixels of `clip`, rectangles of a canvas this one stands on
    /// with its top left corner at the pixel `(left, top)` of it, that
    /// are on this one, in its first `bounds` columns and rows.
    fn moved(&self, clip: &[Rect], (left, top): (i32, i32), bounds: (u32, u32)) -> Vec<Rect> {
        let moved = clip.iter().filter_map(|&(from, above, to, below)| {
            let start = (
                i64::from(from) - i64::from(left),
                i64::from(above) - i64::from(top),
            );
            let length = (to - from, below - above);
            let start = (
                i32::try_from(start.0).unwrap_or(i32::MIN),
                i32::try_from(start.1).unwrap_or(i32::MIN),
            );
            let (from, above, to, below) = self.rect(start, length)?;
            let (to, below) = (to.min(bounds.0), below.min(bounds.1));
            (from < to && above < below).then_some((from, above, to, below))
        });
        moved.collect()
    }

    /// Paints with `paint` what would be painted on a canvas `size` units
    /// large and then drawn over this one with its top left corner at
    /// `(x, y)` in units of layout, as [`Canvas::draw_over_at`] draws it,
    /// but straight onto this one, which takes neither a canvas made
    /// nor one drawn over, each as large as the part (ADR 139): `paint`
    /// is given this canvas as that one, its own size, counted from its
    /// own corner, and kept to as much of itself as would land on this
    /// one, where this one may be drawn on. Each pixel comes out as
    /// drawn over that way, but for the rounding of what is drawn partly
    /// opaque, which is mixed into what is under it at once rather than
    /// into nothing first. While `paint` paints, what it is kept to is
    /// not to be changed, but by painting at a place again.
    pub fn painting_at<R>(
        &mut self,
        (x, y): (i32, i32),
        size: (u32, u32),
        paint: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let (left, wide) = span(self.scale, x, size.0);
        let (top, high) = span(self.scale, y, size.1);
        let own = (span(self.scale, 0, size.0).1, span(self.scale, 0, size.1).1);
        let all = [(0, 0, self.width, self.height)];
        let kept = self.clip.take();
        let outer = (self.width, self.height, self.units, self.first);
        (self.width, self.height, self.units) = (own.0, own.1, size);
        let bounds = (wide.min(own.0), high.min(own.1));
        let clip = self.moved(kept.as_deref().unwrap_or(&all), (left, top), bounds);
        self.clip = Some(clip);
        self.first += i64::from(top) * i64::from(self.stride) + i64::from(left);
        let painted = paint(self);
        (self.width, self.height, self.units, self.first) = outer;
        self.clip = kept;
        painted
    }

    /// Where in its bytes the pixel `(x, y)` begins, counted from its
    /// own corner.
    fn offset(&self, x: u32, y: u32) -> usize {
        let pixel = self.first + i64::from(y) * i64::from(self.stride) + i64::from(x);
        usize::try_from(pixel.saturating_mul(4)).unwrap_or(usize::MAX)
    }

    /// Lets it be drawn on everywhere again.
    pub fn unclip(&mut self) {
        self.clip = None;
    }

    /// Makes it transparent wherever it may be drawn on: all of it, or as
    /// much as it is kept to.
    pub fn clear(&mut self) {
        self.clear_to(Color::rgba(0, 0, 0, 0));
    }

    /// Makes it `color` wherever it may be drawn on, all of it or as much
    /// as it is kept to, each pixel as clearing it and then filling it
    /// with `color` would: what a window stands on, painted under all of
    /// it. Each pixel is set at once rather than cleared and then mixed,
    /// which at twice the scale took a large window most of a frame.
    pub fn clear_to(&mut self, color: Color) {
        let pixel = premultiplied(color, u8::MAX);
        let Some(clip) = self.clip.take() else {
            self.pixels_mut().fill(pixel);
            return;
        };
        for &(left, top, right, bottom) in &clip {
            for row in top..bottom {
                self.span_mut(row, left..right).fill(pixel);
            }
        }
        self.clip = Some(clip);
    }

    /// The pixels of a canvas just made, row by row, to be set however it
    /// is kept to: what is worked out for each of its pixels at once.
    pub(crate) fn pixels_mut(&mut self) -> &mut [[u8; 4]] {
        self.pixels.as_chunks_mut::<4>().0
    }

    /// The pixels of a rectangle from `start`, `length` across and down,
    /// that are on the canvas, if any are.
    fn rect(&self, (left, top): (i32, i32), (across, down): (u32, u32)) -> Option<Rect> {
        let columns = visible(left, across, self.width);
        let rows = visible(top, down, self.height);
        let rect = (
            columns.start.unsigned_abs(),
            rows.start.unsigned_abs(),
            columns.end.unsigned_abs(),
            rows.end.unsigned_abs(),
        );
        (rect.0 < rect.2 && rect.1 < rect.3).then_some(rect)
    }

    /// Draws with `draw` as much of `columns` and `rows` as it may be
    /// drawn on, a rectangle of them at a time, which `draw` may draw on as
    /// a whole: so that what is worked out a pixel at a time is worked out
    /// for no more of them, and each once.
    pub(crate) fn in_regions(
        &mut self,
        (columns, rows): (Range<i32>, Range<i32>),
        mut draw: impl FnMut(&mut Self, Range<i32>, Range<i32>),
    ) {
        let kept_to = self.clip.take();
        let all = [(0, 0, self.width, self.height)];
        let cut = |seen: &Range<i32>, from: u32, to: u32| {
            let start = seen.start.max(from.cast_signed());
            start..seen.end.min(to.cast_signed()).max(start)
        };
        for &(from_x, from_y, to_x, to_y) in kept_to.as_deref().unwrap_or(&all) {
            draw(self, cut(&columns, from_x, to_x), cut(&rows, from_y, to_y));
        }
        self.clip = kept_to;
    }

    /// Whether anything drawn in the pixels from `start`, `length` across
    /// and down, could be seen: so that what would not is not drawn at
    /// all, as text, which takes setting first.
    fn reaches(&self, start: (i32, i32), length: (u32, u32)) -> bool {
        let Some(clip) = &self.clip else {
            return true;
        };
        self.rect(start, length)
            .is_some_and(|rect| clip.iter().any(|kept| overlap(*kept, rect)))
    }

    /// The canvas the other way up, its last row first.
    pub(crate) fn flipped(&self) -> Self {
        let stride = self.width as usize * 4;
        let rows = self.pixels.chunks_exact(stride.max(1)).rev();
        Self {
            pixels: rows.flatten().copied().collect(),
            clip: None,
            ..*self
        }
    }

    /// Whether anything drawn in the rows from `top`, `height` down, as
    /// far across as it might, could be seen: so that a line of text whose
    /// rows are kept away from is not even measured, where how far across
    /// it would stand is not known until it is.
    fn reaches_rows(&self, top: i32, height: u32) -> bool {
        self.reaches((0, top), (self.width, height))
    }

    /// Whether anything drawn in the rows from `top`, `tall` units of
    /// layout down, could be seen, as [`Canvas::reaches_rows`] says.
    pub(crate) fn shows_rows(&self, top: i32, tall: u32) -> bool {
        let (top, height) = span(self.scale, top, tall);
        self.reaches_rows(top, height)
    }

    /// The size in units of layout.
    #[must_use]
    pub const fn units(&self) -> (u32, u32) {
        self.units
    }

    /// How many pixels it has to a unit.
    #[must_use]
    pub const fn scale(&self) -> Scale {
        self.scale
    }

    /// The width in pixels.
    #[must_use]
    pub const fn width(&self) -> u32 {
        self.width
    }

    /// The height in pixels.
    #[must_use]
    pub const fn height(&self) -> u32 {
        self.height
    }

    /// The pixels, row by row from the top.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.pixels
    }

    /// The four bytes of the pixel at `(x, y)`, if it is on the canvas,
    /// and it may be drawn on there.
    fn pixel_mut(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        if x >= self.width || y >= self.height {
            return None;
        }
        let kept = self.clip.as_ref().is_some_and(|clip| {
            !clip.iter().any(|&(left, top, right, bottom)| {
                (left..right).contains(&x) && (top..bottom).contains(&y)
            })
        });
        if kept {
            return None;
        }
        let offset = self.offset(x, y);
        self.pixels.get_mut(offset..offset.saturating_add(4))
    }

    /// Draws `color` over the pixel at `(x, y)`, counted in pixels, as
    /// opaque as `coverage` says (`255` for fully). Does nothing off the
    /// canvas.
    pub fn blend(&mut self, x: i32, y: i32, color: Color, coverage: u8) {
        let alpha = u32::from(color.alpha) * u32::from(coverage) / 255;
        // Nothing drawn leaves the pixel as it was, as the sum below would.
        if alpha == 0 {
            return;
        }
        if let Some(pixel) = self.pixel_mut(x, y) {
            let source = [color.blue, color.green, color.red, 255];
            for (channel, source) in pixel.iter_mut().zip(source) {
                let mixed =
                    (u32::from(source) * alpha + u32::from(*channel) * (255 - alpha) + 127) / 255;
                *channel = u8::try_from(mixed).unwrap_or(u8::MAX);
            }
        }
    }

    /// Draws `color` over every pixel of `row` in `columns`, wholly, as
    /// [`Canvas::blend`] does one at a time: the middle of a box, where
    /// there is neither border nor corner, all of a piece. Both are on
    /// the canvas, being counted from where it begins and no further than
    /// it goes. Only as much of them as it may be drawn on is.
    pub(crate) fn cover(&mut self, row: u32, columns: Range<u32>, color: Color) {
        let Some(clip) = self.clip.take() else {
            return self.cover_span(row, columns, color);
        };
        for kept in within(&clip, row, columns) {
            self.cover_span(row, kept, color);
        }
        self.clip = Some(clip);
    }

    /// The pixels of `row` in `columns`, whatever it is kept to.
    fn span_mut(&mut self, row: u32, columns: Range<u32>) -> &mut [[u8; 4]] {
        let (start, end) = (
            self.offset(columns.start, row),
            self.offset(columns.end, row),
        );
        let pixels = self.pixels.get_mut(start..end);
        pixels.unwrap_or_default().as_chunks_mut::<4>().0
    }

    /// Draws `color` over every pixel of `row` in `columns`, as
    /// [`Canvas::cover`] does, wherever it is kept to.
    fn cover_span(&mut self, row: u32, columns: Range<u32>, color: Color) {
        let pixels = self.span_mut(row, columns);
        let alpha = u32::from(color.alpha);
        let source = [color.blue, color.green, color.red, 255];
        // Opaque, each pixel comes out the colour, and is set to it; of no
        // colour at all, each comes out as it was: both quicker than mixed.
        match alpha {
            0 => {}
            255 => pixels.fill(source),
            _ => {
                // A pixel like the one before it comes out as it did, as
                // most of a row does, of a box drawn over one colour.
                let mut last = None;
                for pixel in pixels {
                    if let Some((_, over)) = last.filter(|(under, _)| under == pixel) {
                        *pixel = over;
                        continue;
                    }
                    let under = *pixel;
                    for (channel, source) in pixel.iter_mut().zip(source) {
                        let mixed =
                            (u32::from(source) * alpha + u32::from(*channel) * (255 - alpha) + 127)
                                / 255;
                        *channel = u8::try_from(mixed).unwrap_or(u8::MAX);
                    }
                    last = Some((under, *pixel));
                }
            }
        }
    }

    /// Fills a rectangle with `color`, clipped to the canvas.
    pub fn fill(&mut self, (x, y, width, height): Area, color: Color) {
        let (x, width) = span(self.scale, x, width);
        let (y, height) = span(self.scale, y, height);
        let columns = visible(x, width, self.width);
        let columns = columns.start.unsigned_abs()..columns.end.unsigned_abs();
        for row in visible(y, height, self.height) {
            self.cover(row.unsigned_abs(), columns.clone(), color);
        }
    }

    /// Draws a part as a box filling `area`: its border along each side
    /// and its background within, with the corners rounded as far as the
    /// style says. Margin and padding are for whoever lays the box out;
    /// see [`inset`].
    ///
    /// Where two sides with borders meet at a rounded corner, the border
    /// goes round it as thick as the thicker of the two and in its colour.
    ///
    /// Its outline is drawn round it, as far out as the style says and
    /// with nothing between, its corners rounded by as much more as it is
    /// out, unless the box's are square.
    pub fn draw_box(&mut self, area: Area, style: &Style) {
        self.draw_box_within(area, style, (area, 0));
        let reach = style.outline_offset.saturating_add(style.outline.width);
        let out = reach.cast_signed();
        let (left, top, width, height) = area;
        let around = (
            left.saturating_sub(out),
            top.saturating_sub(out),
            width.saturating_add(reach * 2),
            height.saturating_add(reach * 2),
        );
        let radius = if style.radius == 0 {
            0
        } else {
            style.radius.saturating_add(reach)
        };
        // A ring is a box that is all border.
        let ring = Style {
            border: Edges::all(style.outline),
            radius,
            ..Style::NONE
        };
        self.draw_box_within(around, &ring, (around, 0));
    }

    /// Draws a part as a box filling `area`, as [`Canvas::draw_box`] does,
    /// but only within `within`, an area whose corners are rounded by
    /// `radius`: a row of a menu with rounded corners, kept to them, as
    /// CSS keeps what a box holds to its corners where it says `overflow:
    /// hidden`.
    pub fn draw_box_within(&mut self, area: Area, style: &Style, (within, radius): (Area, u32)) {
        let (left, width) = span(self.scale, area.0, area.2);
        let (top, height) = span(self.scale, area.1, area.3);
        let pixels = |units: u32| span(self.scale, 0, units).1;
        let border = style.border;
        let lines = [border.top, border.right, border.bottom, border.left];
        let widths = lines.map(|line| pixels(line.width));
        let nothing = style.background.alpha == 0 && style.gradient.is_none();
        if nothing && widths == [0; 4] && style.inset.color.alpha == 0 {
            return;
        }
        let shape = Shape {
            width,
            height,
            radius: pixels(style.radius).min(width / 2).min(height / 2),
            widths,
        };
        let (from, across) = span(self.scale, within.0, within.2);
        let (above, down) = span(self.scale, within.1, within.3);
        let clip = Shape {
            width: across,
            height: down,
            radius: pixels(radius).min(across / 2).min(down / 2),
            widths: [0; 4],
        };
        // How much of a pixel, counted from the start of a side `length`
        // long, is within it.
        let along = |at: i32, start: i32, length: u32| {
            let at = u32::try_from(i64::from(at) - i64::from(start)).ok();
            at.filter(|at| *at < length)
        };
        // A gradient runs across what is inside the border, as in CSS.
        let [above_in, right_in, below_in, left_in] = widths;
        let inner = (
            width.saturating_sub(left_in + right_in),
            height.saturating_sub(above_in + below_in),
        );
        let start = (left + left_in.cast_signed(), top + above_in.cast_signed());
        #[expect(
            clippy::cast_precision_loss,
            reason = "a box is at most some thousands of pixels across"
        )]
        let room = (inner.0 as f32, inner.1 as f32);
        let over = style
            .gradient
            .map(|gradient| (gradient, gradient.run(room)));
        // The shadow inside: where what is inside the border, moved as far
        // as the shadow falls, does not reach.
        let inset = style.inset;
        let falls = |units: i32| {
            let far = pixels(units.unsigned_abs()).cast_signed();
            if units < 0 { -far } else { far }
        };
        let (across_by, down_by) = (falls(inset.x), falls(inset.y));
        let moved_in = |(x, y): (u32, u32)| {
            let x = u32::try_from(i64::from(x) - i64::from(across_by)).ok();
            let y = u32::try_from(i64::from(y) - i64::from(down_by)).ok();
            let at = x.zip(y).filter(|(x, y)| *x < width && *y < height);
            at.map_or(0, |at| shape.at(at).2)
        };
        // Where a row is wholly the background, within the clip as well,
        // it is covered all at once: most of a large box is, and drawn a
        // pixel at a time it took longer than a frame. A gradient changes
        // from pixel to pixel, so that box has none.
        let plain = style.gradient.is_none();
        // On the canvas, so as small as its columns are.
        let narrow = |column: i64| i32::try_from(column).unwrap_or(0);
        // Only the pixels it may be drawn on are gone through.
        let seen = (
            visible(left, width, self.width),
            visible(top, height, self.height),
        );
        self.in_regions(seen, |canvas, columns, rows| {
            let seen = i64::from(columns.start)..i64::from(columns.end);
            for row in rows {
                // A shadow inside is sharp, so it is only where the box, moved
                // as far as it falls, is not plain as well: a band along the
                // sides it falls from.
                let own = shape.plain_at(row.abs_diff(top), left, (across_by, down_by));
                let kept = along(row, above, down).map_or(0..0, |y| clip.plain_at(y, from, (0, 0)));
                let first = own.start.max(kept.start).clamp(seen.start, seen.end);
                let last = own.end.min(kept.end).clamp(first, seen.end);
                let last = if plain { last } else { first };
                let (first, last) = (narrow(first), narrow(last));
                let covered = first.unsigned_abs()..last.unsigned_abs();
                canvas.cover(row.unsigned_abs(), covered, style.background);
                for column in (columns.start..first).chain(last..columns.end) {
                    let inside = (column.abs_diff(left), row.abs_diff(top));
                    let (side, edge, fill) = shape.at(inside);
                    let at = along(column, from, across).zip(along(row, above, down));
                    let kept = at.map_or(0, |at| clip.covered(at));
                    let line = lines.get(side).map_or(style.background, |line| line.color);
                    canvas.blend(column, row, line, share_of(edge, kept));
                    canvas.blend(column, row, style.background, share_of(fill, kept));
                    if let Some((gradient, run)) = &over {
                        // Each pixel is taken at its middle.
                        #[expect(
                            clippy::cast_precision_loss,
                            reason = "a box is at most some thousands of pixels across"
                        )]
                        let point = (
                            (column - start.0) as f32 + 0.5,
                            (row - start.1) as f32 + 0.5,
                        );
                        let color = gradient.at(run.along(point));
                        canvas.blend(column, row, color, share_of(fill, kept));
                    }
                    if inset.color.alpha > 0 {
                        let left_out = u32::from(u8::MAX - moved_in(inside));
                        let band = u32::from(fill) * left_out / u32::from(u8::MAX);
                        let band = u8::try_from(band).unwrap_or(u8::MAX);
                        canvas.blend(column, row, inset.color, share_of(band, kept));
                    }
                }
            }
        });
    }

    /// Draws a picture in `area`, as large as fits with its shape kept, in
    /// the middle. A picture with more pixels than it is given room for is
    /// smoothed down; one with fewer is drawn blocky.
    pub fn draw_image(&mut self, area: Area, image: &Image) {
        self.draw_image_rounded(area, image, 0);
    }

    /// Draws a picture as [`Canvas::draw_image`] does, its corners rounded
    /// to `radius`, in units, smoothed along their curve as a box's are, so
    /// that a square picture keeps inside a rounded box and the ring round
    /// it (finding 4 of the review of 1 December 2026).
    pub fn draw_image_rounded(&mut self, area: Area, image: &Image, radius: u32) {
        let (left, width) = span(self.scale, area.0, area.2);
        let (top, height) = span(self.scale, area.1, area.3);
        let (wide, tall) = (u64::from(image.width), u64::from(image.height));
        // The largest size of the picture's shape that fits the room.
        let fits_across = u64::from(width) * tall <= u64::from(height) * wide;
        let (across, down) = if fits_across {
            (u64::from(width), u64::from(width) * tall / wide)
        } else {
            (u64::from(height) * wide / tall, u64::from(height))
        };
        let (across, down) = (
            u32::try_from(across).unwrap_or(width),
            u32::try_from(down).unwrap_or(height),
        );
        let left = left.saturating_add_unsigned((width - across) / 2);
        let top = top.saturating_add_unsigned((height - down) / 2);
        let radius = span(self.scale, 0, radius).1.min(across / 2).min(down / 2);
        // How much of a pixel, of the samples of one, is inside the
        // corners: all of it but in a corner's square.
        let kept = |(x, y): (u32, u32)| {
            let (x, y) = (x.min(across - 1 - x), y.min(down - 1 - y));
            if x < radius && y < radius {
                corner_coverage(x, y, radius)
            } else {
                SAMPLES
            }
        };
        let columns = visible(left, across, self.width);
        for row in visible(top, down, self.height) {
            for column in columns.clone() {
                let within = (column.abs_diff(left), row.abs_diff(top));
                let (color, opacity) = image.sample(within, (across, down));
                let opacity = u32::from(opacity) * kept(within) / SAMPLES;
                self.blend(column, row, color, u8::try_from(opacity).unwrap_or(u8::MAX));
            }
        }
    }

    /// Draws a picture made exactly `area` in size, counted in pixels and
    /// not in units, so that it may be any shape and need not be on the
    /// canvas; what is off it is not drawn. It is smoothed both when it is
    /// drawn smaller than it is, each pixel the average of those of the
    /// picture it covers, and when larger, each the blend of the two
    /// nearest along each side.
    pub fn draw_stretched(&mut self, (left, top, across, down): Area, image: &Image) {
        let columns = visible(left, across, self.width);
        let taps = |range: Range<i32>, start: i32, own: u32, drawn: u32| {
            let within = range.map(move |at| at.abs_diff(start));
            within.map(move |at| Taps::new(own, drawn, at))
        };
        let across_taps: Vec<Taps> = taps(columns.clone(), left, image.width, across).collect();
        let rows = visible(top, down, self.height);
        for (row, down_taps) in rows.clone().zip(taps(rows, top, image.height, down)) {
            for (column, across_taps) in columns.clone().zip(&across_taps) {
                let (color, opacity) = image.mixed(across_taps, &down_taps);
                self.blend(column, row, color, opacity);
            }
        }
    }

    /// Draws `other` over this canvas, pixel for pixel from their top left
    /// corners as far as both go, `opacity` as opaque as it is, from 0,
    /// not at all, to 1, wholly: what is drawn on one canvas apart, faded
    /// in over what is under it.
    pub fn draw_over(&mut self, other: &Self, opacity: f32) {
        let share = u32::from(self::opacity(255, f64::from(opacity)));
        let columns = self.width.min(other.width);
        for y in 0..self.height.min(other.height) {
            self.blend_row((0, y), other, (0, y), columns, share);
        }
    }

    /// Draws `other` over this canvas as [`Canvas::draw_over`] does, with
    /// its top left corner at `(x, y)` in units of layout: a part drawn
    /// apart put in its place in what holds it, a list's rows shown in the
    /// window of the box they are in, or a shade over the edge of a list.
    /// What is off this canvas is not drawn.
    pub fn draw_over_at(&mut self, (x, y): (i32, i32), other: &Self, opacity: f32) {
        let share = u32::from(self::opacity(255, f64::from(opacity)));
        // No further than `other`'s units from `(x, y)` reach here, which at
        // a scale of a fraction may be a pixel short of its own size.
        let (left, wide) = span(self.scale, x, other.units.0);
        let (top, high) = span(self.scale, y, other.units.1);
        if !self.reaches((left, top), (wide, high)) {
            return;
        }
        // The pixels of this canvas it lands on, and from where in it.
        let across = visible(left, wide.min(other.width), self.width);
        let columns = across.start.abs_diff(across.end);
        let from = across.start.abs_diff(left);
        for row in visible(top, high.min(other.height), self.height) {
            let at = (across.start.unsigned_abs(), row.unsigned_abs());
            self.blend_row(at, other, (from, row.abs_diff(top)), columns, share);
        }
    }

    /// Draws `columns` pixels of `other` from `from` over as many of this
    /// canvas from `at`, a row of each, `share` of 255 as opaque as it is:
    /// as many of them as it may be drawn on.
    fn blend_row(
        &mut self,
        at: (u32, u32),
        other: &Self,
        from: (u32, u32),
        columns: u32,
        share: u32,
    ) {
        // Drawn not at all, each pixel comes out as it was, as mixing it
        // would leave it: as a shade is where a list is not scrolled.
        if share == 0 {
            return;
        }
        let Some(clip) = self.clip.take() else {
            return self.blend_span(at, other, from, columns, share);
        };
        let (x, y) = at;
        for kept in within(&clip, y, x..x.saturating_add(columns)) {
            let past = kept.start - x;
            let from = (from.0 + past, from.1);
            self.blend_span((kept.start, y), other, from, kept.end - kept.start, share);
        }
        self.clip = Some(clip);
    }

    /// Draws a row of `other` over this canvas as [`Canvas::blend_row`]
    /// does, wherever it is kept to.
    fn blend_span(
        &mut self,
        at: (u32, u32),
        other: &Self,
        from: (u32, u32),
        columns: u32,
        share: u32,
    ) {
        let bytes = u64::from(columns) * 4;
        // The `bytes` of `canvas` from the pixel `(x, y)`.
        let span = |canvas: &Self, (x, y): (u32, u32)| {
            let start = canvas.offset(x, y);
            start..start.saturating_add(usize::try_from(bytes).unwrap_or(0))
        };
        let source = other.pixels.get(span(other, from)).unwrap_or_default();
        let row = span(self, at);
        let under = self.pixels.get_mut(row).unwrap_or_default();
        // Eight pixels at a time where all of them are nothing, as where a
        // canvas drawn over has nothing on it, which is most of a list's:
        // left as they are, as each would be.
        let (unders, under_rest) = under.as_chunks_mut::<32>();
        let (sources, source_rest) = source.as_chunks::<32>();
        for (under, source) in unders.iter_mut().zip(sources) {
            if *source != [0; 32] {
                mix(under, source, share);
            }
        }
        mix(under_rest, source_rest, share);
    }

    /// Draws a picture as it is, one of its pixels to each of the canvas's,
    /// with its top left corner at the pixel `(x, y)`, which may be off the
    /// canvas.
    pub fn draw_unscaled(&mut self, (x, y): (i32, i32), image: &Image) {
        let columns = visible(x, image.width, self.width);
        for row in visible(y, image.height, self.height) {
            for column in columns.clone() {
                let own = (column.abs_diff(x), row.abs_diff(y));
                let [red, green, blue, alpha] = image.pixel(own);
                self.blend(column, row, Color::rgb(red, green, blue), alpha);
            }
        }
    }

    /// Cuts the top two corners to a quarter circle of `radius`, smoothly.
    pub fn round_top_corners(&mut self, radius: u32) {
        let (_, radius) = span(self.scale, 0, radius);
        let radius = radius.min(self.height).min(self.width / 2);
        for y in 0..radius {
            for x in 0..radius {
                let keep = corner_coverage(x, y, radius);
                let mirrored = self.width - 1 - x;
                for column in [x, mirrored] {
                    let pixel = self.pixel_mut(column.cast_signed(), y.cast_signed());
                    for channel in pixel.into_iter().flatten() {
                        let scaled = u32::from(*channel) * keep / SAMPLES;
                        *channel = u8::try_from(scaled).unwrap_or(u8::MAX);
                    }
                }
            }
        }
    }

    /// Draws a quarter ring in `color` that fills the canvas: the border of
    /// a rounded bottom corner, `thickness` units thick and smooth at both
    /// edges. It curves round the bottom-left corner, or the bottom-right
    /// one if `mirrored`. The canvas should be square.
    pub fn quarter_ring(&mut self, color: Color, thickness: u32, mirrored: bool) {
        let (_, thickness) = span(self.scale, 0, thickness);
        let size = self.width.min(self.height);
        for y in 0..size {
            for x in 0..size {
                // The ring's centre is the square's top corner on the inner
                // side, so rows are counted up from the bottom.
                let lit = ring_coverage(x, size - 1 - y, size, size.saturating_sub(thickness));
                let column = if mirrored { size - 1 - x } else { x };
                let coverage = u8::try_from(lit * 255 / SAMPLES).unwrap_or(u8::MAX);
                self.blend(column.cast_signed(), y.cast_signed(), color, coverage);
            }
        }
    }

    /// Draws a stroke `width` units wide along `points`, in units of
    /// layout, with round ends and joins and smoothed edges: as much of it
    /// as `share` of its length, from 0, none of it, to 1, all of it,
    /// starting at its first point. Drawn again with more of it each time,
    /// it is seen being drawn.
    pub fn draw_stroke(&mut self, points: &[(f64, f64)], width: f64, color: Color, share: f64) {
        let factor = self.scale.factor();
        let points: Vec<(f64, f64)> = points
            .iter()
            .map(|&(x, y)| (x * factor, y * factor))
            .collect();
        let lengths: Vec<f64> = points
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .collect();
        let share = share.clamp(0.0, 1.0);
        let mut left = lengths.iter().sum::<f64>() * share;
        // Each line of it, as far along it as is drawn.
        let mut lines = Vec::new();
        for (pair, length) in points.windows(2).zip(&lengths) {
            if left < 0.0 || share <= 0.0 {
                break;
            }
            // Of a line of no length, which divides nothing by nothing, all
            // of it is drawn, as `min` takes it: a dot.
            let along = (left / length).min(1.0);
            let ((x, y), (to_x, to_y)) = (pair[0], pair[1]);
            lines.push(((x, y), (x + (to_x - x) * along, y + (to_y - y) * along)));
            left -= length;
        }
        let radius = width * factor / 2.0;
        // A pixel further from a line than this, across or down, is not
        // covered by it at all; so each line is measured only from the
        // pixels of the canvas this near it, and not from every pixel near
        // any line of the stroke, which for a graph's line, of a hundred
        // lines and more, took longer than a frame.
        let reach = radius + 1.0;
        // Nor from those it may not be drawn on, a rectangle at a time.
        let all = (0..i32::MAX, 0..i32::MAX);
        self.in_regions(all, |canvas, columns, rows| {
            let near_line = |(from, to): ((f64, f64), (f64, f64))| {
                let span = |low: f64, high: f64, limit: &Range<i32>| {
                    let start = whole(low - reach).clamp(limit.start, limit.end);
                    start..whole(high + reach).clamp(start, limit.end)
                };
                let across = span(from.0.min(to.0), from.0.max(to.0), &columns);
                (across, span(from.1.min(to.1), from.1.max(to.1), &rows))
            };
            // The pixels near any line, all of whose nearness is kept at once,
            // so that each is drawn once, however many lines it is near.
            let joined =
                |all: Range<i32>, one: Range<i32>| all.start.min(one.start)..all.end.max(one.end);
            let reached = lines.iter().map(|&line| near_line(line));
            let joined =
                reached.reduce(|(across, down), (x, y)| (joined(across, x), joined(down, y)));
            let (across, down) = joined.unwrap_or((0..0, 0..0));
            // How near each of those pixels is to the nearest line, row by row.
            let wide = across.len().max(1);
            let mut nearest = vec![f64::INFINITY; wide * down.len()];
            for &line in &lines {
                let (columns, rows) = near_line(line);
                let below = rows.start.abs_diff(down.start) as usize;
                let after = columns.start.abs_diff(across.start) as usize;
                for (y, row) in rows.zip(nearest.chunks_mut(wide).skip(below)) {
                    for (x, near) in columns.clone().zip(row.iter_mut().skip(after)) {
                        let middle = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                        *near = near.min(from_line(middle, line));
                    }
                }
            }
            for (y, row) in down.zip(nearest.chunks(wide)) {
                for (x, near) in across.clone().zip(row) {
                    // A pixel half in is half covered.
                    let covered = (radius + 0.5 - near).clamp(0.0, 1.0);
                    canvas.blend(x, y, color, share_byte(covered));
                }
            }
        });
    }

    /// The pixel at `(x, y)`, counted in pixels, as `0xAARRGGBB`, or nothing
    /// (transparent) off the canvas. Meant for tests that check what was
    /// drawn.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> u32 {
        let within = x < self.width && y < self.height;
        let offset = within.then(|| self.offset(x, y));
        let bytes = offset.and_then(|offset| self.pixels.get(offset..offset.saturating_add(4)));
        let bytes = bytes.and_then(|bytes| <[u8; 4]>::try_from(bytes).ok());
        bytes.map_or(0, u32::from_le_bytes)
    }
}

/// A picture, such as an icon: rows of pixels, each a red, a green, a blue
/// and an opacity that the colours have not been multiplied by.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Image {
    width: u32,
    height: u32,
    pixels: Vec<u8>,
}

impl Image {
    /// A picture `width` by `height` pixels from four bytes for each. It
    /// is nothing if it has no size or the bytes are not that many.
    #[must_use]
    pub fn new(width: u32, height: u32, pixels: Vec<u8>) -> Option<Self> {
        let needed = u64::from(width) * u64::from(height) * 4;
        let sized = width > 0 && height > 0 && u64::try_from(pixels.len()) == Ok(needed);
        sized.then_some(Self {
            width,
            height,
            pixels,
        })
    }

    /// How many pixels wide and tall it is.
    #[must_use]
    pub const fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The same picture all in one colour: every pixel `color`, as opaque
    /// as it was, and no more opaque than the colour. For pictures that
    /// are a shape to be drawn in the colour of the text beside them.
    #[must_use]
    pub fn tinted(&self, color: Color) -> Self {
        let pixels = self.pixels.as_chunks::<4>().0.iter().flat_map(|pixel| {
            let [_, _, _, own] = *pixel;
            let alpha = u16::from(own) * u16::from(color.alpha) / u16::from(u8::MAX);
            let alpha = u8::try_from(alpha).unwrap_or(u8::MAX);
            [color.red, color.green, color.blue, alpha]
        });
        Self {
            width: self.width,
            height: self.height,
            pixels: pixels.collect(),
        }
    }

    /// The square in the middle of the picture, cut to the circle inside
    /// it, with the edge smoothed over a pixel: as a face is shown.
    #[must_use]
    pub fn circled(&self) -> Self {
        let side = self.width.min(self.height);
        let (left, top) = ((self.width - side) / 2, (self.height - side) / 2);
        let radius = f64::from(side) / 2.0;
        let places = (0..side).flat_map(|y| (0..side).map(move |x| (x, y)));
        let pixels = places.flat_map(|(x, y)| {
            let [red, green, blue, alpha] = self.pixel((left + x, top + y));
            // How far the middle of the pixel is inside the edge.
            let across = f64::from(x) + 0.5 - radius;
            let down = f64::from(y) + 0.5 - radius;
            let inside = radius - across.hypot(down) + 0.5;
            [red, green, blue, opacity(alpha, inside)]
        });
        Self {
            width: side,
            height: side,
            pixels: pixels.collect(),
        }
    }

    /// The same picture, `share` as opaque as it is: from 0, not there at
    /// all, to 1, as it is.
    #[must_use]
    pub fn faded(&self, share: f32) -> Self {
        let pixels = self.pixels.as_chunks::<4>().0.iter().flat_map(|pixel| {
            let [red, green, blue, alpha] = *pixel;
            [red, green, blue, opacity(alpha, f64::from(share))]
        });
        Self {
            width: self.width,
            height: self.height,
            pixels: pixels.collect(),
        }
    }

    /// The red, green, blue and opacity of the pixel at `(x, y)`, which is
    /// on the picture.
    fn pixel(&self, (x, y): (u32, u32)) -> [u8; 4] {
        let offset = (u64::from(y) * u64::from(self.width) + u64::from(x)) * 4;
        let offset = usize::try_from(offset).unwrap_or(usize::MAX);
        let pixel = self.pixels.get(offset..offset.saturating_add(4));
        pixel.map_or([0; 4], |pixel| {
            <[u8; 4]>::try_from(pixel).unwrap_or_default()
        })
    }

    /// The colour the pixels `across` and `down` say make, each counting
    /// for as much as both say, and how opaque it is.
    fn mixed(&self, across: &Taps, down: &Taps) -> (Color, u8) {
        let mut sums = [0_u64; 4];
        for (y, high) in down.each() {
            for (x, wide) in across.each() {
                let [red, green, blue, alpha] = self.pixel((x, y));
                let weight = high * wide;
                // Colours count for as much as they are opaque, so that a
                // clear pixel's colour does not tint its neighbours.
                let opaque = weight * u64::from(alpha);
                sums[0] += u64::from(red) * opaque;
                sums[1] += u64::from(green) * opaque;
                sums[2] += u64::from(blue) * opaque;
                sums[3] += opaque;
            }
        }
        let byte = |value: u64| u8::try_from(value).unwrap_or(u8::MAX);
        let channel = |sum: u64| byte(sum.checked_div(sums[3]).unwrap_or(0));
        let color = Color::rgb(channel(sums[0]), channel(sums[1]), channel(sums[2]));
        let whole = across.total * down.total;
        (color, byte(sums[3].checked_div(whole).unwrap_or(0)))
    }

    /// The colour of the picture at one pixel of it drawn `across` by
    /// `down` pixels, and how opaque it is there: the average of the
    /// picture's own pixels that fall on that one.
    fn sample(&self, (x, y): (u32, u32), (across, down): (u32, u32)) -> (Color, u8) {
        let from = |at: u32, of: u32, own: u32| u64::from(at) * u64::from(own) / u64::from(of);
        let run = |at: u32, of: u32, own: u32| {
            let start = from(at, of, own);
            // At least one pixel, where the picture is being drawn larger.
            start..from(at + 1, of, own).max(start + 1)
        };
        let (columns, rows) = (run(x, across, self.width), run(y, down, self.height));
        let places = rows.flat_map(|row| columns.clone().map(move |column| (column, row)));
        let mut sums = [0_u64; 4];
        let mut count = 0_u64;
        for (column, row) in places {
            let offset = (row * u64::from(self.width) + column) * 4;
            let offset = usize::try_from(offset).unwrap_or(usize::MAX);
            let pixel = self.pixels.get(offset..offset.saturating_add(4));
            let [red, green, blue, alpha] = pixel.map_or([0; 4], |pixel| {
                <[u8; 4]>::try_from(pixel).unwrap_or_default()
            });
            // Colours count for as much as they are opaque, so that a
            // clear pixel's colour does not tint its neighbours.
            let weight = u64::from(alpha);
            sums[0] += u64::from(red) * weight;
            sums[1] += u64::from(green) * weight;
            sums[2] += u64::from(blue) * weight;
            sums[3] += weight;
            count += 1;
        }
        let byte = |value: u64| u8::try_from(value).unwrap_or(u8::MAX);
        let channel = |sum: u64| byte(sum.checked_div(sums[3]).unwrap_or(0));
        let color = Color::rgb(channel(sums[0]), channel(sums[1]), channel(sums[2]));
        (color, byte(sums[3].checked_div(count).unwrap_or(0)))
    }
}

/// An opacity, `share` of it kept: from none, at 0 or less, to all of it,
/// at 1 or more.
fn opacity(alpha: u8, share: f64) -> u8 {
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "the value is from 0 to 255"
    )]
    let kept = (f64::from(alpha) * share.clamp(0.0, 1.0)).round() as u8;
    kept
}

/// Which of a picture's pixels along one side make one pixel of it drawn
/// another size, and how much each counts for: as much as `weights` says
/// of `total`.
struct Taps {
    first: u32,
    weights: Vec<u64>,
    total: u64,
}

impl Taps {
    /// The pixels of a side `own` pixels long that make its pixel `at`,
    /// drawn `drawn` long.
    ///
    /// Everything is counted in parts of a pixel too small to need
    /// rounding: smaller, a pixel drawn covers `own` parts of the picture,
    /// each of whose pixels is `drawn` parts; larger, the two nearest are
    /// blended by how near each is, in parts twice as fine, so that the
    /// middle of a pixel falls on one.
    fn new(own: u32, drawn: u32, at: u32) -> Self {
        let (own, drawn, at) = (u64::from(own), u64::from(drawn), u64::from(at));
        if own > drawn {
            let (start, end) = (at * own, (at + 1) * own);
            let (first, last) = (start / drawn, end.div_ceil(drawn).min(own));
            let weights = (first..last).map(|pixel| {
                let (from, to) = (pixel * drawn, (pixel + 1) * drawn);
                to.min(end) - from.max(start)
            });
            Self::from(first, weights.collect(), own)
        } else {
            let part = 2 * drawn;
            // Where the middle of the pixel drawn falls on the picture,
            // from the middle of its first pixel, and no further than the
            // middle of its last.
            let middle = ((2 * at + 1) * own).saturating_sub(drawn);
            let middle = middle.min((own.saturating_sub(1)) * part);
            let (first, along) = (middle / part, middle % part);
            Self::from(first, vec![part - along, along], part)
        }
    }

    fn from(first: u64, weights: Vec<u64>, total: u64) -> Self {
        Self {
            first: u32::try_from(first).unwrap_or(u32::MAX),
            weights,
            total,
        }
    }

    /// Each pixel that counts, with how much it does. One that counts for
    /// nothing may be past the end, and is left out.
    fn each(&self) -> impl Iterator<Item = (u32, u64)> {
        let weights = self.weights.iter().copied().zip(self.first..);
        weights
            .filter(|(weight, _)| *weight > 0)
            .map(|(weight, pixel)| (pixel, weight))
    }
}

/// The outline of a box in pixels: its size, how far its corners are
/// rounded, and how thick its border is on the top, right, bottom and left.
pub(crate) struct Shape {
    width: u32,
    height: u32,
    radius: u32,
    widths: [u32; 4],
}

impl Shape {
    /// The columns of row `y` of the box that are wholly its background,
    /// in neither its border nor a corner: none in the border along the
    /// top or the bottom.
    fn plain_columns(&self, y: u32) -> Range<u32> {
        let [top, right, bottom, left] = self.widths;
        let from_bottom = self.height.saturating_sub(1).saturating_sub(y);
        if y < top || from_bottom < bottom {
            return 0..0;
        }
        let cornered = y < self.radius || from_bottom < self.radius;
        let (start, end) = if cornered {
            (left.max(self.radius), right.max(self.radius))
        } else {
            (left, right)
        };
        start..self.width.saturating_sub(end).max(start)
    }

    /// The columns of row `y` that are plain, as [`Shape::plain_columns`]
    /// says, both in the box and in the box moved `by` pixels across and
    /// down, counted on a canvas where the box begins at column `origin`.
    fn plain_at(&self, y: u32, origin: i32, (across, down): (i32, i32)) -> Range<i64> {
        let placed = |plain: Range<u32>, by: i32| {
            let at = |column: u32| i64::from(origin) + i64::from(by) + i64::from(column);
            at(plain.start)..at(plain.end)
        };
        let own = placed(self.plain_columns(y), 0);
        let moved = u32::try_from(i64::from(y) - i64::from(down)).ok();
        let moved = moved.filter(|y| *y < self.height);
        let moved = placed(moved.map_or(0..0, |y| self.plain_columns(y)), across);
        own.start.max(moved.start)..own.end.min(moved.end)
    }

    /// A square box `side` pixels across, its corners rounded by `radius`,
    /// with no border.
    pub(crate) const fn plain(side: u32, radius: u32) -> Self {
        Self {
            width: side,
            height: side,
            radius,
            widths: [0; 4],
        }
    }

    /// How much of the pixel at `(x, y)` the box covers, out of 255.
    pub(crate) fn covered(&self, at: (u32, u32)) -> u8 {
        self.at(at).2
    }

    /// What is at a pixel of the box, counted from its top-left corner:
    /// which side's border, how much of the pixel that border covers, and
    /// how much the background does, each out of 255.
    fn at(&self, (x, y): (u32, u32)) -> (usize, u8, u8) {
        let [top, right, bottom, left] = self.widths;
        // How far in from each side the pixel is.
        let (from_right, from_bottom) = (self.width - 1 - x, self.height - 1 - y);
        // The corner it is in, if it is in one: how far in from the two
        // sides that meet there, and which sides they are.
        let (across, level) = if x < self.radius {
            (x, 3)
        } else {
            (from_right, 1)
        };
        let (down, upright) = if y < self.radius {
            (y, 0)
        } else {
            (from_bottom, 2)
        };
        let cornered = across < self.radius && down < self.radius;
        let outer = if cornered {
            corner_coverage(across, down, self.radius)
        } else {
            SAMPLES
        };
        let share = |samples: u32| u8::try_from(samples * 255 / SAMPLES).unwrap_or(u8::MAX);

        let banded = [y < top, from_right < right, from_bottom < bottom, x < left];
        // The top and bottom borders run the whole width.
        let band = [0, 2, 3, 1].into_iter().find(|side| banded[*side]);
        if let Some(side) = band {
            return (side, share(outer), 0);
        }
        let (beside, above) = (self.widths[level], self.widths[upright]);
        if !cornered || beside == 0 || above == 0 {
            return (upright, 0, share(outer));
        }
        // Round a corner where two borders meet, the border is a ring.
        let thick = beside.max(above);
        let side = if above >= beside { upright } else { level };
        let inner = self.radius.saturating_sub(thick);
        let (inward, downward) = (across - beside, down - above);
        let hollow = if inward < inner && downward < inner {
            corner_coverage(inward, downward, inner)
        } else {
            SAMPLES
        };
        let hollow = hollow.min(outer);
        (side, share(outer - hollow), share(hollow))
    }
}

/// `coverage` of a pixel, out of 255, as much again as `kept` says.
fn share_of(coverage: u8, kept: u8) -> u8 {
    let share = u32::from(coverage) * u32::from(kept) / 255;
    u8::try_from(share).unwrap_or(u8::MAX)
}

/// The part of `area` left inside `edges`: a box less its border and
/// padding, or the room for a box less its margin.
#[must_use]
pub fn inset((x, y, width, height): Area, edges: Edges<u32>) -> Area {
    (
        x.saturating_add_unsigned(edges.left),
        y.saturating_add_unsigned(edges.top),
        width.saturating_sub(edges.across()),
        height.saturating_sub(edges.down()),
    )
}

/// Where a length of `length` units starting at `start` falls in pixels:
/// its first pixel and how many it covers.
///
/// Both ends are rounded, not the length, so that two lengths that meet in
/// units still meet in pixels.
pub(crate) fn span(scale: Scale, start: i32, length: u32) -> (i32, u32) {
    let end = i64::from(start) + i64::from(length);
    let end = scale.pixels(i32::try_from(end).unwrap_or(i32::MAX));
    let start = scale.pixels(start);
    (start, end.abs_diff(start))
}

/// Sub-pixel samples taken per pixel when smoothing a corner: a 4 by 4 grid.
const SAMPLES: u32 = 16;

/// How many of a corner pixel's samples lie inside the rounded corner.
///
/// `(x, y)` is the pixel's position from the corner of a square of side
/// `radius`; the circle is centred on the square's opposite corner.
fn corner_coverage(x: u32, y: u32, radius: u32) -> u32 {
    // Work in eighths of a pixel so sample centres are whole numbers.
    let centre = u64::from(radius) * 8;
    let inside = |x: u32, y: u32| {
        let (dx, dy) = (centre.abs_diff(u64::from(x)), centre.abs_diff(u64::from(y)));
        dx * dx + dy * dy <= centre * centre
    };
    let samples = (0..4).flat_map(|row| (0..4).map(move |column| (column, row)));
    let count = samples
        .filter(|(column, row)| inside(x * 8 + column * 2 + 1, y * 8 + row * 2 + 1))
        .count();
    u32::try_from(count).unwrap_or(SAMPLES)
}

/// How many of a pixel's samples lie in a ring: within `outer` of the
/// centre and not within `inner`.
///
/// `(x, y)` is the pixel's position from the corner of a square of side
/// `outer`; the ring is centred on the square's opposite corner.
fn ring_coverage(x: u32, y: u32, outer: u32, inner: u32) -> u32 {
    // In eighths of a pixel, as in `corner_coverage`.
    let centre = u64::from(outer) * 8;
    let (far, near) = (centre * centre, (u64::from(inner) * 8).pow(2));
    let inside = |x: u32, y: u32| {
        let (dx, dy) = (centre.abs_diff(u64::from(x)), centre.abs_diff(u64::from(y)));
        let distance = dx * dx + dy * dy;
        distance <= far && distance > near
    };
    let samples = (0..4).flat_map(|row| (0..4).map(move |column| (column, row)));
    let count = samples
        .filter(|(column, row)| inside(x * 8 + column * 2 + 1, y * 8 + row * 2 + 1))
        .count();
    u32::try_from(count).unwrap_or(SAMPLES)
}

/// The most pictures of glyphs [`Text`] keeps to draw again once a line is
/// drawn: those of a few thousand characters at a size or two, some
/// megabytes. Beyond it what is kept is let go of, the room for it too,
/// and drawn anew as it is next needed, as what is drawn may be any of the
/// hundred thousand characters there are, at any size. While a line is
/// drawn, as many more are kept as it has glyphs not kept before it, and
/// let go of after: the most at once is this and one line's glyphs.
const MOST_GLYPHS: usize = 2048;

/// The most widths of lines a [`Text`] that keeps them keeps, so as not to
/// set a line again each time it is measured, as a layout measures the
/// same words each time it is painted: enough for a list of processes in
/// sight and what is round it. Beyond it, or beyond [`MOST_MEASURED`]
/// bytes of the lines, all of them are let go of and measured anew, as
/// what is measured may be anything.
const MOST_MEASURES: usize = 4096;

/// The most bytes of the lines whose widths a [`Text`] keeps: a few
/// hundred kilobytes.
const MOST_MEASURED: usize = 256 * 1024;

/// The longest line whose width is kept, in bytes: one longer is measured
/// anew each time, as few are measured again. Nor is one longer kept as it
/// was drawn.
const LONGEST_MEASURED: usize = 512;

/// The most a [`Text`] that keeps lines as they were drawn keeps of those
/// drawn since it last let go of the older: each pixel each blended, each
/// byte of their words and of their font's name, and [`KEEPING_A_LINE`]
/// for each. As much again of those drawn before it may
/// be kept, until they are drawn again or let go of: some 8 MB in all,
/// enough for every line a window of the task manager shows at a scale of
/// 2, so that each it shows again is drawn as it was.
const MOST_INKED: usize = 1 << 19;

/// What keeping a line takes besides its pixels and its words, as
/// [`MOST_INKED`] counts them: its place in the table, and the rest of
/// what it was drawn from, some 256 bytes.
const KEEPING_A_LINE: usize = 32;

/// Lays out and rasterises text. Holds the system's fonts, so it is created
/// once and kept. Text is set as one line whatever is in it: a line feed,
/// or anything else that ends a paragraph, is set as a space, and what
/// embeds or overrides a direction is left out.
pub struct Text {
    fonts: FontSystem,
    glyphs: SwashCache,
    /// What each list of families came to, the first of them installed,
    /// so that the fonts are looked through once for each.
    chosen: HashMap<String, Chosen>,
    /// How wide lines were measured to be, where it keeps them: never for
    /// one that may draw what is secret, as a password the eye shows,
    /// which would stay in memory as long as it does (ADR 48).
    measures: Option<Measures>,
    /// How lines were drawn, where it keeps them, as it keeps their widths.
    lines: Option<Lines>,
}

/// What a line was drawn from: its words, the family, size, weight and
/// slant of its font, the bits of the scale, the pixels across and down it
/// was drawn in, those across it shown, if only some were, and its colour.
type Drawing = (
    String,
    (String, u32, u16, bool),
    u32,
    (u32, u32),
    Option<Range<u32>>,
    Color,
);

/// What drawing a line did: each pixel it blended, across and down from
/// the line's top left, in what colour and how strongly, in order.
type Inked = Box<[(u16, u16, [u8; 4])]>;

/// Lines as they were drawn, kept to be drawn again as they were: those
/// drawn since the older were let go of, and the older, each moved to the
/// newer as it is drawn again; no more of the newer than [`MOST_INKED`].
#[derive(Default)]
struct Lines {
    newer: HashMap<Drawing, Inked>,
    older: HashMap<Drawing, Inked>,
    /// How much the newer hold, as [`MOST_INKED`] counts it.
    held: usize,
}

impl Lines {
    /// How the line was drawn from `drawing`, if it is kept.
    fn find(&mut self, drawing: &Drawing) -> Option<&Inked> {
        if !self.newer.contains_key(drawing) {
            let (drawing, inked) = self.older.remove_entry(drawing)?;
            self.keep(drawing, inked);
        }
        self.newer.get(drawing)
    }

    /// Keeps how the line was drawn from `drawing`; the older let go of,
    /// and the newer made the older, where the newer would hold too much;
    /// nothing kept of a line too long, or too much of itself.
    fn keep(&mut self, drawing: Drawing, inked: Inked) {
        let size = inked.len() + drawing.0.len() + drawing.1.0.len() + KEEPING_A_LINE;
        if drawing.0.len() > LONGEST_MEASURED || size > MOST_INKED {
            return;
        }
        if self.held + size > MOST_INKED {
            self.older = std::mem::take(&mut self.newer);
            self.held = 0;
        }
        self.held += size;
        self.newer.insert(drawing, inked);
    }
}

/// How wide lines were measured to be, in pixels, kept: no more than
/// [`MOST_MEASURES`], of no more than [`MOST_MEASURED`] bytes.
#[derive(Default)]
struct Measures {
    /// In each font at each scale, by the bits of the scale.
    widths: Vec<(Font, u32, HashMap<String, u32>)>,
    /// How many are kept, and how many bytes of lines.
    count: usize,
    bytes: usize,
}

impl Measures {
    /// How wide `text` was measured to be in `font` at the scale whose bits
    /// are `bits`, if it is kept.
    fn width(&self, text: &str, (font, bits): (&Font, u32)) -> Option<u32> {
        let mut kept = self.widths.iter();
        let widths = kept.find(|(kept, kept_bits, _)| kept == font && *kept_bits == bits);
        widths.and_then(|(.., widths)| widths.get(text)).copied()
    }

    /// Keeps that `text` is `width` wide in `font` at the scale whose bits
    /// are `bits`; all kept let go of first where there would be too many,
    /// and nothing kept of a line too long.
    fn keep(&mut self, text: &str, (font, bits): (&Font, u32), width: u32) {
        if text.len() > LONGEST_MEASURED {
            return;
        }
        if self.count >= MOST_MEASURES || self.bytes + text.len() > MOST_MEASURED {
            *self = Self::default();
        }
        self.count += 1;
        self.bytes += text.len();
        let mut kept = self.widths.iter_mut();
        let widths = kept.find(|(kept, kept_bits, _)| kept == font && *kept_bits == bits);
        if let Some((.., widths)) = widths {
            widths.insert(text.to_owned(), width);
        } else {
            let widths = HashMap::from([(text.to_owned(), width)]);
            self.widths.push((font.clone(), bits, widths));
        }
    }
}

/// The family text is set in, of those a font names.
enum Chosen {
    /// `sans-serif`, `serif` or `monospace`, which there always is.
    Generic(Family<'static>),
    /// One installed, by its name.
    Named(String),
}

impl Chosen {
    fn family(&self) -> Family<'_> {
        match self {
            Self::Generic(family) => *family,
            Self::Named(name) => Family::Name(name),
        }
    }
}

/// The monospaced families `monospace` is, the first of them installed, as
/// fontconfig's own defaults have them. The font library's own is a family
/// seldom installed on Linux, and without it each glyph is looked for in
/// whatever font has it, as one that draws a box with the glyph's number
/// in it.
const MONOSPACED: [&str; 8] = [
    "DejaVu Sans Mono",
    "Noto Sans Mono",
    "Liberation Mono",
    "Cascadia Mono",
    "Source Code Pro",
    "Fira Mono",
    "Ubuntu Mono",
    "Nimbus Mono PS",
];

/// The family `list` comes to, as CSS has it: the first it names that is a
/// generic one or is installed in `fonts`, and `sans-serif` if none is;
/// `monospace` the first of [`MONOSPACED`] that is installed, where one is.
fn choose(fonts: &FontSystem, list: &str) -> Chosen {
    let installed = |name: &str| {
        let mut faces = fonts.db().faces();
        faces.any(|face| {
            face.families
                .iter()
                .any(|(family, _)| family.eq_ignore_ascii_case(name))
        })
    };
    let monospace = || {
        let usual = MONOSPACED.into_iter().find(|name| installed(name));
        usual.map_or(Chosen::Generic(Family::Monospace), |name| {
            Chosen::Named(name.to_owned())
        })
    };
    let mut found = list
        .split(',')
        .map(str::trim)
        .filter_map(|name| match name {
            "sans-serif" => Some(Chosen::Generic(Family::SansSerif)),
            "serif" => Some(Chosen::Generic(Family::Serif)),
            "monospace" => Some(monospace()),
            name => installed(name).then(|| Chosen::Named(name.to_owned())),
        });
    found.next().unwrap_or(Chosen::Generic(Family::SansSerif))
}

/// The family `list` comes to, from what it was found to come to before,
/// or found now and kept.
fn chosen<'a>(
    chosen: &'a mut HashMap<String, Chosen>,
    fonts: &FontSystem,
    list: &str,
) -> Family<'a> {
    if !chosen.contains_key(list) {
        chosen.insert(list.to_owned(), choose(fonts, list));
    }
    chosen.get(list).map_or(Family::SansSerif, Chosen::family)
}

impl std::fmt::Debug for Text {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Text").finish_non_exhaustive()
    }
}

impl Default for Text {
    fn default() -> Self {
        Self::new()
    }
}

impl Text {
    /// Loads the fonts installed on the system. It keeps nothing of what it
    /// measures and draws but the glyphs, so that a password drawn through
    /// it is not kept.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fonts: FontSystem::new(),
            glyphs: SwashCache::new(),
            chosen: HashMap::new(),
            measures: None,
            lines: None,
        }
    }

    /// Loads the fonts installed on the system, as [`Text::new`] does, and
    /// keeps how wide each line measured is, and how each line drawn was,
    /// so as not to set it again each time: for a program that draws
    /// nothing secret, and the same words often, as the task manager does
    /// each time it is painted.
    #[must_use]
    pub fn keeping() -> Self {
        Self {
            measures: Some(Measures::default()),
            lines: Some(Lines::default()),
            ..Self::new()
        }
    }

    /// How wide one line of `text` is when set in `font`, in units of
    /// layout, rounded up. For laying out what is then drawn.
    pub fn measure(&mut self, text: &str, font: &Font) -> u32 {
        self.measured(text, font, 1.0)
    }

    /// How many pixels wide one line of `text` is in `font`, drawn `scale`
    /// pixels to a unit. Glyphs set larger are not always exactly as much
    /// wider, so this is not the width in units multiplied. Each is set
    /// once, and its width kept.
    fn measured(&mut self, text: &str, font: &Font, scale: f32) -> u32 {
        let kept = (font, scale.to_bits());
        let width = self
            .measures
            .as_ref()
            .and_then(|measures| measures.width(text, kept));
        if let Some(width) = width {
            return width;
        }
        let width = self.set_width(text, font, scale);
        if let Some(measures) = self.measures.as_mut() {
            measures.keep(text, kept, width);
        }
        width
    }

    /// How many pixels wide one line of `text` is in `font` at `scale`, set
    /// anew.
    fn set_width(&mut self, text: &str, font: &Font, scale: f32) -> u32 {
        // Font sizes are in points, at the conventional 96 units per inch.
        let points = f32::from(u16::try_from(font.size.get()).unwrap_or(u16::MAX));
        let size = points * 96.0 / 72.0 * scale;
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, size));
        buffer.set_wrap(Wrap::None);
        let text = shapeable(text);
        let family = chosen(&mut self.chosen, &self.fonts, &font.family);
        buffer.set_text(&text, &attributes(font, family), Shaping::Advanced, None);
        buffer.shape_until_scroll(&mut self.fonts, false);
        let widest = buffer.layout_runs().map(|run| run.line_w);
        #[expect(
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss,
            reason = "a line of text is a small, positive number of units wide"
        )]
        let width = widest.fold(0.0, f32::max).ceil() as u32;
        width
    }

    /// Breaks `text` into lines no wider than `width` units of layout when
    /// set in `font`, at the spaces between its words. There are at most
    /// `most` lines, and at least one: what is left over stays on the last,
    /// to be cut short when it is drawn. A word wider than a line has a
    /// line to itself. The words are those of the text as it is set, so
    /// that what ends a paragraph parts words here as it does when drawn.
    pub fn wrap(&mut self, text: &str, width: u32, font: &Font, most: usize) -> Vec<String> {
        let mut lines: Vec<String> = Vec::new();
        let mut line = String::new();
        for word in shapeable(text).split_whitespace() {
            let longer = format!("{line} {word}");
            let last = lines.len() + 1 >= most;
            if line.is_empty() {
                word.clone_into(&mut line);
            } else if last || self.measure(&longer, font) <= width {
                line = longer;
            } else {
                lines.push(std::mem::replace(&mut line, word.to_owned()));
            }
        }
        lines.extend((!line.is_empty()).then_some(line));
        lines
    }

    /// Breaks `said` into lines no wider than `room` units of layout when
    /// set in `font`, at the spaces between its words where it can, and
    /// across the characters of any word wider than `room`, so that nothing
    /// of it is ever cut (ADR 119).
    pub fn wrap_whole(&mut self, said: &str, room: u32, font: &Font) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for word in said.split_whitespace() {
            if !line.is_empty() {
                let longer = format!("{line} {word}");
                if self.measure(&longer, font) <= room {
                    line = longer;
                    continue;
                }
                lines.push(std::mem::take(&mut line));
            }
            // A word wider than the room goes on as many lines as it takes,
            // the last of them going on with the words after it.
            let mut broken = self.break_across(word, room, font);
            line = broken.pop().unwrap_or_default();
            lines.extend(broken);
        }
        lines.extend((!line.is_empty()).then_some(line));
        lines
    }

    /// Breaks `token` across its characters so that every line fits in
    /// `room` when set in `font`, taking at least one character on each
    /// line, so that nothing is ever cut.
    pub fn break_across(&mut self, token: &str, room: u32, font: &Font) -> Vec<String> {
        let mut lines = Vec::new();
        let mut line = String::new();
        for ch in token.chars() {
            let mut next = line.clone();
            next.push(ch);
            if !line.is_empty() && self.measure(&next, font) > room {
                lines.push(std::mem::replace(&mut line, ch.to_string()));
            } else {
                line = next;
            }
        }
        lines.extend((!line.is_empty()).then_some(line));
        lines
    }

    /// Draws one line of `text` in `area`, vertically centred and cut short
    /// with an ellipsis if it does not fit.
    pub fn draw(&mut self, canvas: &mut Canvas, text: &str, area: Area, color: Color, font: &Font) {
        let (left, width) = span(canvas.scale, area.0, area.2);
        let (top, height) = span(canvas.scale, area.1, area.3);
        if !canvas.reaches_rows(top, height) {
            return;
        }
        let (_, wide) = self.room(canvas, text, font, (area.2, width));
        self.draw_pixels(canvas, text, ((left, top, wide, height), None), color, font);
    }

    /// Draws one line of `text` from the left of `area`, vertically centred
    /// and cut at the area's edge where it does not fit, with no ellipsis,
    /// as what is typed in a field is, which scrolls; and of that only
    /// what lies as far across the area as `shown`, in units of layout,
    /// for a part of it to be drawn again in another colour with every
    /// letter where it was.
    pub fn draw_cut(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        area: Area,
        shown: Range<u32>,
        color: Color,
        font: &Font,
    ) {
        let (left, width) = span(canvas.scale, area.0, area.2);
        let (top, height) = span(canvas.scale, area.1, area.3);
        let across = |units: u32| span(canvas.scale, area.0, units.min(area.2)).1;
        let shown = across(shown.start)..across(shown.end);
        let area = (left, top, width, height);
        self.draw_pixels(canvas, text, (area, Some(shown)), color, font);
    }

    /// Draws one line of `text` in the middle of `area`, across and down,
    /// whole if it fits, measured at the scale it is drawn at; and cut short
    /// with an ellipsis if it does not.
    pub fn draw_centered(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        area: Area,
        color: Color,
        font: &Font,
    ) {
        let (left, width) = span(canvas.scale, area.0, area.2);
        let (top, height) = span(canvas.scale, area.1, area.3);
        if !canvas.reaches_rows(top, height) {
            return;
        }
        let (needs, room) = self.room(canvas, text, font, (area.2, width));
        let wide = needs.min(room);
        // Half of whatever it is over by, a pixel or two, before it too.
        let shift = (i64::from(width) - i64::from(wide)) / 2;
        let left = left.saturating_add(i32::try_from(shift).unwrap_or(0));
        self.draw_pixels(canvas, text, ((left, top, wide, height), None), color, font);
    }

    /// How many pixels `text` takes, drawn on `canvas` in `font`, and how
    /// many it may, given `units` of layout that come to `pixels`: as many
    /// as it takes, if it fits in the units, as a layout measured it to.
    /// The pixels the units are rounded to at a scale of a few quarters,
    /// and glyphs set larger not being exactly as much wider, are no reason
    /// to cut short what fits; it may stand a pixel or two over instead.
    fn room(
        &mut self,
        canvas: &Canvas,
        text: &str,
        font: &Font,
        (units, pixels): (u32, u32),
    ) -> (u32, u32) {
        let needs = self.measured(text, font, scale_of(canvas));
        let fits = self.measure(text, font) <= units;
        (needs, if fits { pixels.max(needs) } else { pixels })
    }

    /// Draws one line of `text` in an area counted in pixels, vertically
    /// centred and cut short with an ellipsis if it does not fit; or, with
    /// `cut`, cut at the area's edge, and only the pixels that far across
    /// it drawn.
    fn draw_pixels(
        &mut self,
        canvas: &mut Canvas,
        text: &str,
        ((left, top, width, height), cut): (Area, Option<Range<u32>>),
        color: Color,
        font: &Font,
    ) {
        // A line has to be some pixels tall to be set at all, and in none
        // nothing of it would be seen; nor in a canvas kept away from it,
        // and so it is not set.
        if height == 0 || !canvas.reaches((left, top), (width, height)) {
            return;
        }
        // Drawn as it was, where it is kept, and each pixel of it can be.
        let fits = u16::try_from(width).and(u16::try_from(height)).is_ok();
        let drawing = self.lines.as_ref().filter(|_| fits).map(|_| {
            let looks = (
                font.family.clone(),
                font.size.get(),
                font.weight,
                font.italic,
            );
            let (bits, size) = (scale_of(canvas).to_bits(), (width, height));
            (text.to_owned(), looks, bits, size, cut.clone(), color)
        });
        let kept = self.lines.as_mut().zip(drawing.as_ref());
        if let Some(inked) = kept.and_then(|(lines, drawing)| lines.find(drawing)) {
            for &(column, row, [red, green, blue, alpha]) in inked {
                let (x, y) = (left + i32::from(column), top + i32::from(row));
                canvas.blend(x, y, Color::rgba(red, green, blue, 255), alpha);
            }
            return;
        }
        let (keeping, mut inked) = (drawing.is_some(), Vec::new());
        let float = |length: u32| f32::from(u16::try_from(length).unwrap_or(u16::MAX));
        // Font sizes are in points, at the conventional 96 units per inch.
        let scale = scale_of(canvas);
        let size = float(font.size.get()) * 96.0 / 72.0 * scale;
        let mut buffer = Buffer::new(&mut self.fonts, Metrics::new(size, float(height)));
        buffer.set_wrap(Wrap::None);
        if cut.is_none() {
            buffer.set_ellipsize(Ellipsize::End(EllipsizeHeightLimit::Lines(1)));
            buffer.set_size(Some(float(width)), Some(float(height)));
        } else {
            buffer.set_size(None, Some(float(height)));
        }
        let shown = cut.unwrap_or(0..width);
        let shown = i64::from(shown.start)..i64::from(shown.end);
        let text = shapeable(text);
        let family = chosen(&mut self.chosen, &self.fonts, &font.family);
        buffer.set_text(&text, &attributes(font, family), Shaping::Advanced, None);
        let ink = cosmic_text::Color::rgba(color.red, color.green, color.blue, color.alpha);
        buffer.draw(
            &mut self.fonts,
            &mut self.glyphs,
            ink,
            |x, y, glyph_width, glyph_height, ink| {
                let ink_color = Color::rgba(ink.r(), ink.g(), ink.b(), 255);
                // Glyphs may overhang the line they are set on, by a pixel
                // of side bearing or more for an ellipsis in a tiny area.
                // Only the part inside the area is drawn.
                let columns = visible(x, glyph_width, width);
                let columns = columns.filter(|column| shown.contains(&i64::from(*column)));
                for row in visible(y, glyph_height, height) {
                    for column in columns.clone() {
                        canvas.blend(left + column, top + row, ink_color, ink.a());
                        // Each of them is in the area, which is no wider
                        // nor taller than can be counted where it is kept.
                        let at = (u16::try_from(column), u16::try_from(row));
                        if keeping
                            && let (Ok(column), Ok(row)) = at
                            && ink.a() > 0
                        {
                            inked.push((column, row, [ink.r(), ink.g(), ink.b(), ink.a()]));
                        }
                    }
                }
            },
        );
        if let Some((lines, drawing)) = self.lines.as_mut().zip(drawing) {
            lines.keep(drawing, inked.into_boxed_slice());
        }
        if self.glyphs.image_cache.len() > MOST_GLYPHS {
            // A new table, as one emptied keeps its room for as many again.
            self.glyphs.image_cache = HashMap::default();
        }
    }
}

/// `text` as the font library can set it, as one line: each character that
/// ends a paragraph, to the rules text of two directions is set by (class
/// B of UAX #9, a line feed and a carriage return among them), a space;
/// and each that embeds or overrides a direction (U+202A to U+202E) left
/// out.
///
/// Text is whatever a program chose to call its window or to say, and the
/// font library ends the process over paragraphs of two directions in one
/// line, and over embeddings as deep as levels go. An isolate (U+2066 to
/// U+2069) is kept, which leaves the text around it at the level outside
/// it, whatever is inside. Nearly
/// no text has any of these, and that text is handed on as it is, with
/// nothing allocated.
fn shapeable(text: &str) -> Cow<'_, str> {
    if text.contains(|character| set_as(character) != Some(character)) {
        Cow::Owned(text.chars().filter_map(set_as).collect())
    } else {
        Cow::Borrowed(text)
    }
}

/// What `character` is set as, if as anything: see [`shapeable`].
fn set_as(character: char) -> Option<char> {
    const ENDS: [char; 7] = [
        '\n', '\r', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2029}',
    ];
    if ENDS.contains(&character) {
        Some(' ')
    } else if ('\u{202a}'..='\u{202e}').contains(&character) {
        None
    } else {
        Some(character)
    }
}

/// How many pixels a canvas has to a unit, as text is set by. A scale is a
/// few quarters, which an `f32` holds exactly.
fn scale_of(canvas: &Canvas) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "a scale is at most four")]
    let scale = canvas.scale.factor() as f32;
    scale
}

/// How text in a font is to be set, in the `family` chosen of those it
/// names: its weight and whether it slants.
fn attributes<'a>(font: &Font, family: Family<'a>) -> Attrs<'a> {
    let slant = if font.italic {
        Slant::Italic
    } else {
        Slant::Normal
    };
    let attributes = Attrs::new().family(family);
    attributes.weight(Weight(font.weight)).style(slant)
}

/// The part of the span `start..start + length` that lies within
/// `0..limit`, which is empty if none of it does.
fn visible(start: i32, length: u32, limit: u32) -> Range<i32> {
    let clamp = |position: i64| i32::try_from(position.clamp(0, i64::from(limit))).unwrap_or(0);
    let start = i64::from(start);
    clamp(start)..clamp(start + i64::from(length))
}

/// The pixel `color` comes out as, drawn as opaque as `coverage` says over
/// one that is transparent, as [`Canvas::blend`] draws it.
pub(crate) fn premultiplied(color: Color, coverage: u8) -> [u8; 4] {
    let alpha = u32::from(color.alpha) * u32::from(coverage) / 255;
    [color.blue, color.green, color.red, 255]
        .map(|channel| u8::try_from((u32::from(channel) * alpha + 127) / 255).unwrap_or(u8::MAX))
}

/// Draws the pixels of `source` over those of `under`, as many as both
/// have, a `share` of 255 as strongly: as [`Canvas::blend_row`] does.
fn mix(under: &mut [u8], source: &[u8], share: u32) {
    let wholly = share == 255;
    let under = under.as_chunks_mut::<4>().0;
    for (under, source) in under.iter_mut().zip(source.as_chunks::<4>().0) {
        // An opaque pixel drawn wholly comes out as itself, and one of
        // nothing leaves what is under it as it was: both quicker set,
        // or left, than mixed. Most of a window's are one or the other.
        if wholly && source[3] == 255 {
            *under = *source;
            continue;
        }
        if *source == [0; 4] {
            continue;
        }
        // Premultiplied, as the canvas is: the source made fainter,
        // and what is under it showing as much as it lets through.
        let through = 255 - u32::from(source[3]) * share / 255;
        for (channel, source) in under.iter_mut().zip(source) {
            let mixed = u32::from(*source) * share + u32::from(*channel) * through;
            *channel = u8::try_from((mixed + 127) / 255).unwrap_or(u8::MAX);
        }
    }
}

/// The parts of `columns` of `row` inside the rectangles of `clip`.
fn within(clip: &[Rect], row: u32, columns: Range<u32>) -> impl Iterator<Item = Range<u32>> + '_ {
    let rows = clip
        .iter()
        .filter(move |&&(_, top, _, bottom)| (top..bottom).contains(&row));
    let parts =
        rows.map(move |&(left, _, right, _)| columns.start.max(left)..columns.end.min(right));
    parts.filter(|part| part.start < part.end)
}

/// Whether two rectangles share a pixel.
const fn overlap(one: Rect, other: Rect) -> bool {
    one.0 < other.2 && other.0 < one.2 && one.1 < other.3 && other.1 < one.3
}

/// `rects` with each two that overlap made the one round them, until none
/// do.
fn apart(mut rects: Vec<Rect>) -> Vec<Rect> {
    let mut joined = true;
    while joined {
        joined = false;
        for at in 1..rects.len() {
            let (before, after) = rects.split_at_mut(at);
            let one = after[0];
            if let Some(other) = before.iter_mut().find(|other| overlap(**other, one)) {
                *other = (
                    other.0.min(one.0),
                    other.1.min(one.1),
                    other.2.max(one.2),
                    other.3.max(one.3),
                );
                rects.swap_remove(at);
                joined = true;
                break;
            }
        }
    }
    rects
}

/// How far apart two points are.
fn distance((x, y): (f64, f64), (to_x, to_y): (f64, f64)) -> f64 {
    (to_x - x).hypot(to_y - y)
}

/// How far `point` is from the nearest point of the line from `from` to
/// `to`.
fn from_line(point: (f64, f64), (from, to): ((f64, f64), (f64, f64))) -> f64 {
    let (across, down) = (to.0 - from.0, to.1 - from.1);
    let along = (point.0 - from.0) * across + (point.1 - from.1) * down;
    // How far along the line the nearest point is, from 0 to 1: its start,
    // for a line of no length.
    let square = across * across + down * down;
    let along = if square > 0.0 {
        (along / square).clamp(0.0, 1.0)
    } else {
        0.0
    };
    distance(point, (from.0 + across * along, from.1 + down * along))
}

/// The whole number of pixels `value` is, or the nearest there can be.
#[expect(
    clippy::cast_possible_truncation,
    reason = "clamped to what an i32 holds first"
)]
fn whole(value: f64) -> i32 {
    value
        .floor()
        .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
}

/// A share from 0 to 1 as the byte a coverage is, from 0 to 255.
#[expect(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a share is from 0 to 1, so the byte is from 0 to 255"
)]
fn share_byte(share: f64) -> u8 {
    (share.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use omorfos_config::Shadow;

    use super::*;

    const RED: Color = Color::rgb(255, 0, 0);
    const BLUE: Color = Color::rgb(0, 0, 255);

    fn argb(color: Color) -> u32 {
        u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
    }

    /// The number of pixels in a row range that are not exactly `background`.
    fn inked(canvas: &Canvas, columns: Range<u32>, background: u32) -> usize {
        (0..canvas.height())
            .flat_map(|y| columns.clone().map(move |x| (x, y)))
            .filter(|(x, y)| canvas.at(*x, *y) != background)
            .count()
    }

    fn font(family: &str) -> Font {
        Font {
            family: family.to_owned(),
            ..Font::default()
        }
    }

    #[test]
    fn a_picture_drawn_in_rounded_corners_leaves_them_and_smooths_their_curve() {
        let red = [0xff, 0, 0, 0xff].repeat(40 * 40);
        let picture = Image::new(40, 40, red).unwrap();
        for scale in [Scale::ONE, Scale::new(2.0)] {
            let mut canvas = Canvas::scaled(40, 40, scale);
            canvas.draw_image_rounded((0, 0, 40, 40), &picture, 10);
            let (wide, tall) = (canvas.width(), canvas.height());
            let alpha = |x: u32, y: u32| canvas.at(x, y) >> 24;
            // Each corner left as it was, the middle drawn.
            for (x, y) in [(0, 0), (wide - 1, 0), (0, tall - 1), (wide - 1, tall - 1)] {
                assert_eq!(alpha(x, y), 0, "{x},{y} at {scale:?}");
            }
            assert_eq!(alpha(wide / 2, tall / 2), 255);
            assert_eq!(alpha(wide / 2, 0), 255, "along an edge, between corners");
            // Along the curve, partly.
            let partly = (0..wide / 4).flat_map(|x| (0..tall / 4).map(move |y| (x, y)));
            let partly = partly
                .filter(|&(x, y)| (1..255).contains(&alpha(x, y)))
                .count();
            assert!(partly >= 3, "{partly} at {scale:?}");
        }
        // With no radius, as a picture is drawn square.
        let mut square = Canvas::new(40, 40);
        square.draw_image_rounded((0, 0, 40, 40), &picture, 0);
        assert_eq!(square.at(0, 0) >> 24, 255);
    }

    #[test]
    fn a_canvas_asked_to_be_larger_than_any_may_be_is_a_single_pixel_with_nothing_on_it() {
        // As wide as a window can be said to be, and as tall as a titlebar:
        // 224 GB, were it made.
        let mut canvas = Canvas::new(2_000_000_000, 28);
        assert_eq!((canvas.width(), canvas.height()), (1, 1));
        assert_eq!(canvas.units(), (1, 1));
        assert_eq!(canvas.bytes(), [0; 4]);
        // It is drawn on as any canvas is, and what is drawn stays on it.
        canvas.fill((0, 0, 2_000_000_000, 28), RED);
        assert_eq!(canvas.at(0, 0), argb(RED));
        // At twice the pixels to a unit, half as many units are too many.
        let most = u32::try_from(Canvas::MOST_PIXELS).unwrap();
        let scaled = Canvas::scaled(most / 2 + 1, 1, Scale::new(2.0));
        assert_eq!((scaled.width(), scaled.height()), (1, 1));
        // The most there may be is a canvas still, and one more is not.
        assert_eq!(Canvas::new(most, 1).width(), most);
        assert_eq!(Canvas::new(most + 1, 1).width(), 1);
    }

    #[test]
    fn a_scaled_canvas_has_as_many_pixels_to_a_unit_as_its_scale_says() {
        let mut canvas = Canvas::scaled(10, 4, Scale::new(1.5));
        assert_eq!(canvas.units(), (10, 4));
        assert_eq!((canvas.width(), canvas.height()), (15, 6));

        // Two halves that meet in units meet in pixels, with no gap and no
        // overlap, although five units is seven and a half pixels.
        canvas.fill((0, 0, 5, 4), RED);
        canvas.fill((5, 0, 5, 4), BLUE);
        let row: Vec<u32> = (0..15).map(|x| canvas.at(x, 5)).collect();
        assert_eq!(row[..8], [0xffff_0000; 8]);
        assert_eq!(row[8..], [0xff00_00ff; 7]);
    }

    #[test]
    fn a_pixel_off_the_canvas_reads_as_nothing() {
        let mut canvas = Canvas::new(4, 3);
        canvas.fill((0, 0, 4, 3), RED);
        assert_eq!(canvas.at(3, 2), 0xffff_0000);
        assert_eq!(canvas.at(4, 2), 0, "past the right");
        assert_eq!(canvas.at(0, 3), 0, "past the bottom");
    }

    #[test]
    fn text_can_be_measured_before_it_is_drawn() {
        let mut text = Text::new();
        let font = Font::default();
        let short = text.measure("web", &font);
        let long = text.measure("web and more", &font);
        assert!(short > 0);
        assert!(long > short * 2, "{long} against {short}");
        assert_eq!(text.measure("", &font), 0, "nothing has no width");

        // Drawn in an area that wide, it fits: nothing is cut off, so the
        // last column or two hold ink that an ellipsis would not put there.
        let mut canvas = Canvas::new(long + 10, 24);
        text.draw(&mut canvas, "web and more", (0, 0, long, 24), RED, &font);
        let ink = |columns: Range<u32>| inked(&canvas, columns, 0);
        assert!(ink(0..long) > 0);
        assert_eq!(ink(long..long + 10), 0, "and none of it lies beyond");
    }

    #[test]
    fn a_line_measured_again_is_as_wide_in_its_own_font_and_scale_and_what_is_kept_has_a_bound() {
        let mut text = Text::keeping();
        let small = Font::default();
        let large = Font {
            size: 30.try_into().unwrap(),
            ..Font::default()
        };
        // Measured once by another, as each line is set before it is kept.
        let mut fresh = Text::new();
        let words = "web and more";
        let once = [
            fresh.measure(words, &small),
            fresh.measure(words, &large),
            fresh.measured(words, &small, 2.0),
        ];
        for _ in 0..2 {
            let again = [
                text.measure(words, &small),
                text.measure(words, &large),
                text.measured(words, &small, 2.0),
            ];
            assert_eq!(again, once);
        }
        assert!(text.measure(words, &large) > text.measure(words, &small));
        assert!(text.measured(words, &small, 2.0) > text.measure(words, &small));
        let measures = |text: &Text| {
            let measures = text.measures.as_ref().unwrap();
            let kept = measures.widths.iter().map(|(.., widths)| widths.len());
            let bytes = measures
                .widths
                .iter()
                .flat_map(|(.., widths)| widths.keys());
            (
                measures.widths.len(),
                kept.sum::<usize>(),
                bytes.map(String::len).sum::<usize>(),
            )
        };
        assert_eq!(
            measures(&text),
            (3, 3, 3 * words.len()),
            "one for each font and scale"
        );
        for number in 0..MOST_MEASURES {
            text.measure(&number.to_string(), &small);
        }
        let (_, kept, _) = measures(&text);
        assert!(kept <= MOST_MEASURES, "{kept}");
        assert_eq!(text.measure("8", &small), fresh.measure("8", &small));
        // Long lines, fewer of them, to as many bytes and no more.
        let long = |number: usize| format!("{number:0>500}");
        for number in 0..MOST_MEASURED / 400 {
            text.measure(&long(number), &small);
        }
        let (_, _, bytes) = measures(&text);
        assert!(bytes <= MOST_MEASURED, "{bytes}");
        assert_eq!(
            text.measure(&long(7), &small),
            fresh.measure(&long(7), &small)
        );
        // A line longer still is not kept at all.
        let longer = "w".repeat(LONGEST_MEASURED + 1);
        let before = measures(&text);
        assert_eq!(
            text.measure(&longer, &small),
            fresh.measure(&longer, &small)
        );
        assert_eq!(measures(&text), before);
    }

    #[test]
    fn text_that_keeps_nothing_keeps_nothing_of_what_it_measured_or_drew() {
        let font = Font::default();
        let secret = "s3cret";
        let mut canvas = Canvas::scaled(80, 20, Scale::new(2.0));
        let mut text = Text::new();
        let wide = text.measure(secret, &font);
        text.draw(&mut canvas, secret, (0, 0, 80, 20), BLUE, &font);
        assert!(text.measures.is_none());
        assert!(text.lines.is_none());
        // One that keeps them has it, measured as wide, and as drawn.
        let mut keeping = Text::keeping();
        assert_eq!(keeping.measure(secret, &font), wide);
        keeping.draw(
            &mut Canvas::scaled(80, 20, Scale::new(2.0)),
            secret,
            (0, 0, 80, 20),
            BLUE,
            &font,
        );
        let kept = keeping.measures.as_ref().unwrap().widths.iter();
        assert!(
            kept.flat_map(|(.., widths)| widths.keys())
                .any(|line| line == secret)
        );
        let lines = keeping.lines.as_ref().unwrap();
        assert!(lines.newer.keys().any(|(line, ..)| line == secret));
    }

    /// Draws on a canvas `size` large at `scale` over a ground seen through,
    /// with `text`, a line in each way there is of drawing one, each twice
    /// as far down as `step`: whole, cut short, cut at an edge and centred.
    fn lines_drawn(text: &mut Text, scale: Scale, step: i32) -> Canvas {
        let font = Font::default();
        let mut canvas = Canvas::scaled(120, 90, scale);
        canvas.fill((0, 0, 120, 90), Color::rgba(40, 80, 120, 140));
        let said = "Web and more 42%";
        let green = Color::rgba(0, 160, 0, 200);
        text.draw(&mut canvas, said, (3, step, 110, 16), BLUE, &font);
        text.draw(&mut canvas, said, (5, step + 18, 40, 16), green, &font);
        text.draw_cut(
            &mut canvas,
            said,
            (1, step + 36, 60, 16),
            10..50,
            BLUE,
            &font,
        );
        text.draw_centered(&mut canvas, said, (0, step + 54, 120, 16), BLUE, &font);
        // The same as another but for its colour, or for being cut at its
        // edge and not short.
        text.draw(&mut canvas, said, (3, step + 72, 110, 16), green, &font);
        text.draw(&mut canvas, said, (1, step + 72, 60, 16), BLUE, &font);
        let shown = 0..60;
        text.draw_cut(
            &mut canvas,
            said,
            (1, step + 72, 60, 16),
            shown,
            BLUE,
            &font,
        );
        canvas
    }

    #[test]
    fn a_line_kept_as_it_was_drawn_is_drawn_again_to_the_byte_as_by_one_that_keeps_none() {
        // One that keeps them, at each scale in turn.
        let (mut keeping, mut fresh) = (Text::keeping(), Text::new());
        for scale in [1.0, 1.5, 2.0].map(Scale::new) {
            for step in [0, 1, 0] {
                let again = lines_drawn(&mut keeping, scale, step);
                assert!(
                    again == lines_drawn(&mut fresh, scale, step),
                    "{scale:?}, {step}"
                );
            }
        }
        // Each kept once at each scale, and drawn again from what was kept.
        let lines = keeping.lines.as_ref().unwrap();
        assert_eq!(lines.newer.len() + lines.older.len(), 7 * 3);
    }

    #[test]
    fn lines_as_many_pixels_large_at_another_scale_or_as_wide_and_not_as_tall_are_kept_apart() {
        let font = Font::default();
        let (mut keeping, mut fresh) = (Text::keeping(), Text::new());
        // 120 pixels by 20 at a scale of 1 and of 2, and then 30 tall.
        let drawn = [
            (1.0, 120, 20),
            (2.0, 60, 10),
            (1.0, 120, 30),
            (1.0, 120, 20),
        ];
        for (scale, wide, tall) in drawn {
            let draw = |text: &mut Text| {
                let mut canvas = Canvas::scaled(130, 40, Scale::new(scale));
                text.draw(&mut canvas, "Web 42%", (0, 0, wide, tall), BLUE, &font);
                canvas
            };
            assert!(
                draw(&mut keeping) == draw(&mut fresh),
                "{scale}, {wide} by {tall}"
            );
        }
        // Nor are those in another family, size, weight or slant.
        let fonts = [
            Font::default(),
            Font {
                family: "monospace".to_owned(),
                ..Font::default()
            },
            Font {
                size: 14.try_into().unwrap(),
                ..Font::default()
            },
            Font {
                weight: 700,
                ..Font::default()
            },
            Font {
                italic: true,
                ..Font::default()
            },
        ];
        for font in &fonts {
            let draw = |text: &mut Text| {
                let mut canvas = Canvas::new(130, 40);
                text.draw(&mut canvas, "Web 42%", (0, 0, 120, 20), BLUE, font);
                canvas
            };
            assert!(draw(&mut keeping) == draw(&mut fresh), "{font:?}");
        }
    }

    #[test]
    fn lines_kept_as_drawn_are_no_more_than_a_few_megabytes_and_those_drawn_again_stay() {
        let font = Font::default();
        let mut text = Text::keeping();
        let mut canvas = Canvas::scaled(200, 20, Scale::new(2.0));
        let mut draw = |text: &mut Text, said: &str| {
            text.draw(&mut canvas, said, (0, 0, 200, 20), BLUE, &font);
        };
        draw(&mut text, "kept");
        let mut number = 0;
        // Drawn again as others are, it is kept however many there are.
        while text.lines.as_ref().unwrap().older.is_empty() || number < 3000 {
            draw(&mut text, &format!("line {number}"));
            draw(&mut text, "kept");
            number += 1;
            let lines = text.lines.as_ref().unwrap();
            assert!(lines.held <= MOST_INKED, "{}", lines.held);
            assert!(lines.newer.keys().any(|(line, ..)| line == "kept"));
        }
        let lines = text.lines.as_ref().unwrap();
        let first = |(line, ..): &Drawing| line == "line 0";
        assert!(
            !lines.newer.keys().chain(lines.older.keys()).any(first),
            "let go of"
        );
        // Nor are lines too long, or too wide to count, kept at all.
        let long = "w".repeat(LONGEST_MEASURED + 1);
        let before = text.lines.as_ref().unwrap().newer.len();
        text.draw(&mut canvas, &long, (0, 0, 200, 20), BLUE, &font);
        text.draw(&mut canvas, "wide", (0, 0, 40_000, 20), BLUE, &font);
        assert_eq!(text.lines.as_ref().unwrap().newer.len(), before);
    }

    #[test]
    fn lines_that_drew_nothing_are_kept_as_what_keeping_them_takes_and_a_font_as_long_as_all_never()
    {
        let drawing = |line: String, family: String| {
            let looks = (family, 11, 400, false);
            (line, looks, 1.0_f32.to_bits(), (100, 20), None, BLUE)
        };
        let mut lines = Lines::default();
        for number in 0..300_000 {
            lines.keep(drawing(number.to_string(), "sans".into()), Box::new([]));
        }
        let kept = lines.newer.len() + lines.older.len();
        assert!(kept <= 2 * MOST_INKED / KEEPING_A_LINE, "{kept}");
        let long = drawing("x".into(), "x".repeat(MOST_INKED));
        lines.keep(long.clone(), Box::new([]));
        assert!(lines.find(&long).is_none(), "kept");
    }

    #[test]
    fn text_cut_at_an_edge_is_as_it_is_whole_as_far_as_it_is_shown() {
        let mut text = Text::new();
        let font = Font::default();
        let said = "web and more, and more again";
        let long = text.measure(said, &font);
        let (half, quarter) = (long / 2, long / 4);
        for factor in [1.0, 1.5, 2.0] {
            let scale = Scale::new(factor);
            let canvas = || Canvas::scaled(long + 10, 24, scale);
            let mut whole = canvas();
            text.draw(&mut whole, said, (0, 0, long, 24), RED, &font);
            // In half the room, the half that fits, and no ellipsis.
            let mut cut = canvas();
            text.draw_cut(&mut cut, said, (0, 0, half, 24), 0..half, RED, &font);
            // And of that, only as far across as is asked for.
            let mut part = canvas();
            text.draw_cut(&mut part, said, (0, 0, half, 24), quarter..half, RED, &font);
            let (_, edge) = span(scale, 0, half);
            let (_, from) = span(scale, 0, quarter);
            for y in 0..whole.height() {
                for x in 0..whole.width() {
                    let shown = if x < edge { whole.at(x, y) } else { 0 };
                    assert_eq!(cut.at(x, y), shown, "at {x}, {y}, scale {factor}");
                    let shown = if x >= from { shown } else { 0 };
                    assert_eq!(part.at(x, y), shown, "at {x}, {y}, scale {factor}");
                }
            }
            let beyond = inked(&whole, edge..whole.width(), 0);
            assert!(beyond > 0, "there is more of it than is shown");
        }
    }

    #[test]
    fn text_drawn_in_the_middle_is_whole_and_in_the_middle_at_any_scale() {
        let mut text = Text::new();
        let font = Font {
            size: omorfos_config::Bounded::clamped(20),
            ..Font::default()
        };
        // The columns of a canvas with ink in them.
        let columns = |canvas: &Canvas| -> Vec<u32> {
            let mut inked =
                (0..canvas.width).filter(|x| (0..canvas.height).any(|y| canvas.at(*x, y) != 0));
            let first = inked.next().unwrap();
            let last = inked.next_back().unwrap_or(first);
            vec![first, last]
        };
        // Drawn at a scale, text is a little wider than measured in units
        // and then multiplied, and would be cut short at some scales.
        let name = "Rafal Proszowski";
        for factor in [1.0, 1.25, 1.5, 2.0, 2.25] {
            let scale = Scale::new(factor);
            let mut roomy = Canvas::scaled(400, 40, scale);
            text.draw(&mut roomy, name, (0, 0, 400, 40), RED, &font);
            let mut middle = Canvas::scaled(400, 40, scale);
            text.draw_centered(&mut middle, name, (0, 0, 400, 40), RED, &font);
            let (whole, centred) = (columns(&roomy), columns(&middle));
            let wide = |ends: &[u32]| ends[1] - ends[0];
            assert_eq!(wide(&centred), wide(&whole), "all of it, at {factor}");
            let before = centred[0];
            let after = middle.width - 1 - centred[1];
            assert!(
                before.abs_diff(after) <= 2,
                "{before} and {after}, at {factor}"
            );
        }
        // Wider than its area, it is cut short within it.
        let mut narrow = Canvas::new(400, 40);
        text.draw_centered(&mut narrow, name, (100, 0, 60, 40), RED, &font);
        let ends = columns(&narrow);
        assert!(ends[0] >= 100 && ends[1] < 160, "{ends:?}");
    }

    #[test]
    fn text_given_the_room_it_was_measured_to_take_is_drawn_whole_at_any_scale() {
        // A layout gives text as many units as it measures; drawn at a
        // scale of a few quarters, those are rounded to pixels, and glyphs
        // set larger are not exactly as much wider. Neither is a reason to
        // cut short what fits, as days of a month and buttons once were.
        let mut text = Text::new();
        // DejaVu, as CI has, is a little wider drawn at these scales at
        // this size; so is Inter at the theme's.
        let font = Font {
            size: omorfos_config::Bounded::clamped(10),
            ..Font::default()
        };
        let words = (1..=31).map(|day: u32| day.to_string());
        let words: Vec<String> = words.chain(["Śr".to_owned()]).collect();
        let ink = |canvas: &Canvas| -> u64 {
            let (width, height) = (canvas.width(), canvas.height());
            let all = (0..width).flat_map(|x| (0..height).map(move |y| (x, y)));
            all.map(|(x, y)| u64::from(canvas.at(x, y) >> 16 & 0xff))
                .sum()
        };
        for factor in [1.25, 1.75, 2.25] {
            let scale = Scale::new(factor);
            for words in &words {
                let wide = text.measure(words, &font);
                let mut drawn = |area: Area, centred: bool| {
                    let mut canvas = Canvas::scaled(60, 20, scale);
                    if centred {
                        text.draw_centered(&mut canvas, words, area, RED, &font);
                    } else {
                        text.draw(&mut canvas, words, area, RED, &font);
                    }
                    ink(&canvas)
                };
                let whole = drawn((0, 0, 60, 20), false);
                assert_eq!(drawn((0, 0, wide, 20), false), whole, "{words} at {factor}");
                let centred = drawn((20, 0, wide, 20), true);
                assert_eq!(centred, whole, "{words} centred at {factor}");
            }
        }
    }

    #[test]
    fn text_is_broken_into_lines_at_spaces_to_fit_a_width() {
        let mut text = Text::new();
        let font = Font::default();
        let words = "one two three four five six seven eight nine ten eleven twelve";
        let width = text.measure("one two three four", &font);
        let lines = text.wrap(words, width, &font, 10);
        assert!(lines.len() >= 3, "{lines:?}");
        for line in &lines {
            assert!(text.measure(line, &font) <= width, "{line:?} in {width}");
        }
        assert_eq!(lines.join(" "), words, "nothing is lost or reordered");
        // Room for it all on one line leaves it on one.
        assert_eq!(text.wrap("  one   two ", 10_000, &font, 10), ["one two"]);
        assert_eq!(text.wrap("", 100, &font, 10), [""; 0]);
        assert_eq!(text.wrap("   ", 100, &font, 10), [""; 0]);
    }

    #[test]
    fn what_does_not_fit_the_lines_allowed_stays_on_the_last() {
        let mut text = Text::new();
        let font = Font::default();
        let words = "one two three four five six seven eight nine ten eleven twelve";
        let width = text.measure("one two three", &font);
        let lines = text.wrap(words, width, &font, 2);
        assert_eq!(lines.len(), 2);
        assert!(text.measure(&lines[0], &font) <= width);
        assert!(
            text.measure(&lines[1], &font) > width,
            "the rest is all there"
        );
        assert_eq!(lines.join(" "), words);
        assert_eq!(text.wrap(words, width, &font, 1), [words]);
        assert_eq!(
            text.wrap(words, width, &font, 0),
            [words],
            "never fewer than one"
        );
        // A word too wide for a line is not broken.
        let long = "supercalifragilisticexpialidocious";
        let lines = text.wrap(&format!("a {long} b"), 30, &font, 10);
        assert_eq!(lines, ["a", long, "b"]);
    }

    #[test]
    fn text_can_be_made_by_default() {
        let mut canvas = Canvas::new(60, 20);
        let mut text = Text::default();
        text.draw(&mut canvas, "Abc", (0, 0, 60, 20), RED, &Font::default());
        assert!((0..60).any(|x| (0..20).any(|y| canvas.at(x, y) != 0)));
    }

    const GREEN: Color = Color::rgb(0, 255, 0);
    const WHITE: Color = Color::rgb(255, 255, 255);

    fn line(color: Color, width: u32) -> omorfos_config::Line {
        omorfos_config::Line { color, width }
    }

    /// A style with a background and the same border on every side.
    fn boxed(background: Color, border: Color, width: u32, radius: u32) -> Style {
        Style {
            background,
            border: Edges::all(line(border, width)),
            radius,
            ..Style::NONE
        }
    }

    #[test]
    fn a_box_is_its_background_inside_a_border_on_each_side() {
        let style = Style {
            background: WHITE,
            border: Edges {
                top: line(RED, 1),
                right: line(GREEN, 2),
                bottom: line(BLUE, 3),
                left: line(Color::rgb(9, 9, 9), 4),
            },
            ..Style::NONE
        };
        let mut canvas = Canvas::new(40, 30);
        canvas.draw_box((5, 5, 30, 20), &style);

        assert_eq!(canvas.at(4, 15), 0, "nothing outside it");
        assert_eq!(canvas.at(35, 15), 0);
        assert_eq!(canvas.at(20, 4), 0);
        assert_eq!(canvas.at(20, 25), 0);
        assert_eq!(canvas.at(20, 5), argb(RED));
        assert_eq!(canvas.at(20, 6), argb(WHITE));
        assert_eq!(canvas.at(33, 15), argb(GREEN));
        assert_eq!(canvas.at(32, 15), argb(WHITE));
        assert_eq!(canvas.at(20, 22), argb(BLUE));
        assert_eq!(canvas.at(20, 21), argb(WHITE));
        assert_eq!(canvas.at(8, 15), argb(Color::rgb(9, 9, 9)));
        assert_eq!(canvas.at(9, 15), argb(WHITE));
        // The top and bottom run the whole width.
        assert_eq!(canvas.at(5, 5), argb(RED));
        assert_eq!(canvas.at(34, 5), argb(RED));
        assert_eq!(canvas.at(5, 24), argb(BLUE));
        assert_eq!(canvas.at(34, 24), argb(BLUE));
    }

    #[test]
    fn a_box_with_a_gradient_has_it_over_its_background_from_side_to_side() {
        use omorfos_config::{Direction, Gradient, Stop};
        let stop = |color, at| Stop { color, at };
        let red_to_blue = Gradient::new(Direction::Angle(90), &[stop(RED, 0), stop(BLUE, 1000)]);
        let style = Style {
            gradient: red_to_blue,
            border: Edges::all(line(GREEN, 1)),
            ..Style::NONE
        };
        let mut canvas = Canvas::new(110, 10);
        canvas.draw_box((5, 0, 102, 10), &style);
        assert_eq!(canvas.at(5, 5), argb(GREEN), "the border over it");
        let near = |pixel: u32, color: Color| {
            let channel =
                |shift: u32, of: u8| ((pixel >> shift) & 0xff).abs_diff(u32::from(of)) <= 3;
            channel(16, color.red) && channel(8, color.green) && channel(0, color.blue)
        };
        let [left, middle, right] = [6, 56, 105].map(|x| canvas.at(x, 5));
        assert!(near(left, RED), "{left:#x}");
        assert!(near(middle, Color::rgb(128, 0, 128)), "{middle:#x}");
        assert!(near(right, BLUE), "{right:#x}");
        // A gradient that can be seen through shows the colour under it.
        let half = Color::rgba(0, 0, 255, 128);
        let over_white = Style {
            background: WHITE,
            gradient: Gradient::new(Direction::Angle(90), &[stop(half, 0), stop(half, 1000)]),
            ..Style::NONE
        };
        canvas.draw_box((0, 0, 10, 10), &over_white);
        let mixed = canvas.at(5, 5);
        assert!(near(mixed, Color::rgb(127, 127, 255)), "{mixed:#x}");
        // A gradient alone is something to show.
        let alone = Style {
            gradient: red_to_blue,
            ..Style::NONE
        };
        let mut canvas = Canvas::new(10, 10);
        canvas.draw_box((0, 0, 10, 10), &alone);
        assert_ne!(canvas.at(5, 5), 0);
    }

    #[test]
    fn an_outline_is_drawn_round_a_box_as_far_out_as_it_is_offset() {
        let style = Style {
            background: WHITE,
            outline: line(RED, 2),
            outline_offset: 2,
            ..Style::NONE
        };
        let mut canvas = Canvas::new(40, 30);
        canvas.draw_box((10, 10, 20, 10), &style);
        assert_eq!(canvas.at(20, 10), argb(WHITE), "the box");
        assert_eq!(canvas.at(20, 9), 0, "nothing between");
        assert_eq!(canvas.at(20, 8), 0);
        assert_eq!(canvas.at(20, 7), argb(RED), "the outline");
        assert_eq!(canvas.at(20, 6), argb(RED));
        assert_eq!(canvas.at(20, 5), 0, "nothing beyond it");
        assert_eq!(canvas.at(33, 15), argb(RED), "round every side");
        assert_eq!(canvas.at(20, 23), argb(RED));
        assert_eq!(canvas.at(6, 15), argb(RED));
        assert_eq!(canvas.at(6, 6), argb(RED), "square, as the box is");

        // Round a round box, rounder by as far as it is out.
        let round = Style { radius: 4, ..style };
        let mut canvas = Canvas::new(40, 30);
        canvas.draw_box((10, 10, 20, 10), &round);
        assert_eq!(canvas.at(20, 6), argb(RED));
        assert_eq!(canvas.at(6, 6), 0, "outside its curve");
        assert_ne!(canvas.at(8, 8), 0, "along it");
    }

    #[test]
    fn a_shadow_inside_a_box_is_a_line_inside_its_border_along_the_side_it_falls_from() {
        let shadow = |x, y| Shadow {
            x,
            y,
            color: GREEN,
            ..Shadow::NONE
        };
        let style = Style {
            background: WHITE,
            border: Edges::all(line(RED, 1)),
            inset: shadow(0, 1),
            ..Style::NONE
        };
        let mut canvas = Canvas::new(40, 30);
        canvas.draw_box((10, 10, 20, 10), &style);
        assert_eq!(canvas.at(20, 10), argb(RED), "the border");
        assert_eq!(canvas.at(20, 11), argb(GREEN), "the line, inside it");
        assert_eq!(canvas.at(20, 12), argb(WHITE), "a pixel wide");
        assert_eq!(canvas.at(20, 18), argb(WHITE), "and along the top only");
        assert_eq!(canvas.at(11, 15), argb(WHITE));

        // Falling to the left, it is along the right.
        let style = Style {
            inset: shadow(-2, 0),
            ..style
        };
        let mut canvas = Canvas::new(40, 30);
        canvas.draw_box((10, 10, 20, 10), &style);
        assert_eq!(
            (canvas.at(28, 15), canvas.at(27, 15)),
            (argb(GREEN), argb(GREEN))
        );
        assert_eq!(canvas.at(26, 15), argb(WHITE));
        assert_eq!(canvas.at(11, 15), argb(WHITE));

        // On a box with nothing else, it is all there is.
        let alone = Style {
            inset: shadow(0, 1),
            ..Style::NONE
        };
        let mut canvas = Canvas::new(40, 30);
        canvas.draw_box((10, 10, 20, 10), &alone);
        assert_eq!(canvas.at(20, 10), argb(GREEN));
        assert_eq!(canvas.at(20, 11), 0);
    }

    #[test]
    fn a_box_with_a_shadow_inside_is_drawn_as_it_is_a_pixel_at_a_time() {
        use omorfos_config::{Direction, Gradient, Stop};
        // A gradient that cannot be seen changes nothing, but has the box
        // drawn a pixel at a time, as one that can be is.
        let stop = |at| Stop {
            color: Color::rgba(0, 0, 0, 0),
            at,
        };
        let flat = Gradient::new(Direction::Angle(90), &[stop(0), stop(1000)]);
        let falls = [(0, 1), (0, -2), (3, 0), (-1, 1), (2, -3), (30, 0)];
        for factor in [1.0, 1.25, 2.5] {
            for (radius, width, (x, y)) in [0, 3, 8]
                .into_iter()
                .flat_map(|radius| [0, 1, 2].map(|width| (radius, width)))
                .flat_map(|(radius, width)| falls.map(|fall| (radius, width, fall)))
            {
                let style = Style {
                    background: WHITE,
                    border: Edges::all(line(RED, width)),
                    radius,
                    inset: Shadow {
                        x,
                        y,
                        color: GREEN,
                        ..Shadow::NONE
                    },
                    ..Style::NONE
                };
                let slow = Style {
                    gradient: flat,
                    ..style
                };
                let draw = |style: &Style, within| {
                    let mut canvas = Canvas::scaled(40, 30, Scale::new(factor));
                    canvas.draw_box_within((3, 2, 30, 20), style, within);
                    canvas
                };
                for within in [((3, 2, 30, 20), 0), ((5, 4, 24, 14), 4)] {
                    assert!(
                        draw(&style, within) == draw(&slow, within),
                        "at {factor} with {style:?} within {within:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_box_with_nothing_to_show_draws_nothing() {
        let mut canvas = Canvas::new(20, 20);
        canvas.fill((0, 0, 20, 20), RED);
        let before = canvas.clone();
        canvas.draw_box((2, 2, 10, 10), &Style::NONE);
        assert_eq!(canvas, before);
        // A border of no thickness is not one, whatever its colour.
        canvas.draw_box((2, 2, 10, 10), &boxed(Color::rgba(0, 0, 0, 0), BLUE, 0, 4));
        assert_eq!(canvas, before);
    }

    #[test]
    fn a_box_is_clipped_to_the_canvas() {
        let mut canvas = Canvas::new(10, 10);
        canvas.draw_box((-5, -5, 100, 100), &boxed(WHITE, RED, 2, 0));
        assert_eq!(canvas.at(0, 0), argb(WHITE), "its border is off the canvas");
        assert_eq!(canvas.at(9, 9), argb(WHITE));
        canvas.draw_box((50, 50, 5, 5), &boxed(BLUE, RED, 1, 0));
        assert_eq!(canvas.at(9, 9), argb(WHITE));
    }

    #[test]
    fn a_box_has_as_many_pixels_to_a_unit_as_the_canvas() {
        let mut canvas = Canvas::scaled(20, 20, Scale::new(2.0));
        canvas.draw_box((5, 5, 10, 10), &boxed(WHITE, RED, 1, 0));
        assert_eq!(canvas.at(9, 20), 0);
        assert_eq!(canvas.at(10, 20), argb(RED));
        assert_eq!(canvas.at(11, 20), argb(RED));
        assert_eq!(canvas.at(12, 20), argb(WHITE));
        assert_eq!(canvas.at(29, 20), argb(RED));
        assert_eq!(canvas.at(30, 20), 0);
    }

    #[test]
    fn a_rounded_box_has_smooth_corners_and_shows_what_is_under_them() {
        let mut canvas = Canvas::new(40, 40);
        canvas.fill((0, 0, 40, 40), BLUE);
        canvas.draw_box((0, 0, 40, 40), &boxed(WHITE, WHITE, 0, 10));

        for (x, y) in [(0, 0), (39, 0), (0, 39), (39, 39)] {
            assert_eq!(canvas.at(x, y), argb(BLUE), "the corner is left alone");
        }
        for (x, y) in [
            (20, 0),
            (0, 20),
            (39, 20),
            (20, 39),
            (20, 20),
            (4, 4),
            (35, 35),
        ] {
            assert_eq!(canvas.at(x, y), argb(WHITE), "({x}, {y})");
        }
        // Along the curve the two are mixed, the same in every corner.
        let mixed = canvas.at(1, 4);
        assert!(mixed != argb(BLUE) && mixed != argb(WHITE), "{mixed:#x}");
        assert_eq!(canvas.at(38, 4), mixed);
        assert_eq!(canvas.at(1, 35), mixed);
        assert_eq!(canvas.at(38, 35), mixed);
    }

    #[test]
    fn the_border_of_a_rounded_box_goes_round_its_corners() {
        let mut canvas = Canvas::new(40, 40);
        canvas.draw_box((0, 0, 40, 40), &boxed(WHITE, RED, 2, 12));

        assert_eq!(canvas.at(0, 0), 0, "outside the corner");
        assert_eq!(canvas.at(20, 0), argb(RED));
        assert_eq!(canvas.at(20, 1), argb(RED));
        assert_eq!(canvas.at(20, 2), argb(WHITE));
        assert_eq!(canvas.at(0, 20), argb(RED));
        // On the diagonal of the corner: nothing, then border, then
        // background, with no gap and no background reaching the outside.
        let diagonal: Vec<u32> = (0..12).map(|step| canvas.at(step, step)).collect();
        let red = diagonal
            .iter()
            .position(|pixel| *pixel == argb(RED))
            .unwrap();
        let white = diagonal.iter().position(|pixel| *pixel == argb(WHITE));
        let white = white.unwrap();
        assert!(red >= 2 && white > red, "{diagonal:x?}");
        assert!(
            white - red <= 3,
            "about as thick as the border: {diagonal:x?}"
        );
        assert!(diagonal[..red].iter().all(|pixel| *pixel != argb(WHITE)));
        // The same in the opposite corner.
        let opposite: Vec<u32> = (0..12)
            .map(|step| canvas.at(39 - step, 39 - step))
            .collect();
        assert_eq!(opposite, diagonal);
    }

    #[test]
    fn where_borders_of_two_thicknesses_meet_the_corner_takes_the_thicker() {
        let style = Style {
            background: WHITE,
            border: Edges {
                top: line(RED, 1),
                right: line(RED, 1),
                bottom: line(BLUE, 4),
                left: line(GREEN, 6),
            },
            radius: 12,
            ..Style::NONE
        };
        let mut canvas = Canvas::new(40, 40);
        canvas.draw_box((0, 0, 40, 40), &style);
        // Top left: the left is thicker. Bottom left: the left still.
        // Bottom right: the bottom.
        let found = |x: u32, y: u32, color: Color| {
            let around = (0..3).flat_map(|dx| (0..3).map(move |dy| (x + dx, y + dy)));
            around
                .into_iter()
                .any(|(x, y)| canvas.at(x, y) == argb(color))
        };
        assert!(found(6, 1, GREEN));
        assert!(found(3, 33, GREEN));
        assert!(found(33, 35, BLUE));
        assert_eq!(canvas.at(20, 20), argb(WHITE));
    }

    #[test]
    fn a_rounded_box_with_a_line_only_along_the_bottom_keeps_it_straight() {
        let style = Style {
            background: WHITE,
            border: Edges {
                bottom: line(RED, 3),
                ..Edges::all(line(RED, 0))
            },
            radius: 10,
            ..Style::NONE
        };
        let mut canvas = Canvas::new(40, 40);
        canvas.draw_box((0, 0, 40, 40), &style);
        assert_eq!(canvas.at(20, 38), argb(RED));
        assert_eq!(canvas.at(20, 36), argb(WHITE));
        // No ring up the sides of the corner.
        assert_eq!(canvas.at(1, 32), argb(WHITE));
        assert_eq!(canvas.at(0, 39), 0, "and the corner is still cut");
        assert_ne!(canvas.at(5, 38), 0, "with the line clipped to it");
    }

    #[test]
    fn a_box_drawn_within_a_rounded_area_keeps_to_its_corners() {
        // A square box with rounded corners, and a row across its top
        // drawn within it: the row is cut to the curve, as the box is.
        let mut canvas = Canvas::new(40, 40);
        let within = ((0, 0, 40, 40), 10);
        canvas.draw_box_within((0, 0, 40, 12), &boxed(RED, RED, 0, 0), within);
        assert_eq!(canvas.at(20, 5), argb(RED), "inside");
        assert_eq!(canvas.at(0, 0), 0, "beyond the curve, nothing");
        assert_eq!(canvas.at(39, 0), 0, "on either side");
        let mixed = canvas.at(1, 4);
        assert!(mixed != 0 && mixed != argb(RED), "{mixed:#x}: on it, some");
        // And nothing at all outside the area it is drawn within.
        let mut canvas = Canvas::new(40, 40);
        canvas.draw_box_within(
            (0, 0, 40, 40),
            &boxed(RED, RED, 0, 0),
            ((10, 10, 20, 20), 0),
        );
        assert_eq!((canvas.at(5, 20), canvas.at(35, 20)), (0, 0), "beside");
        assert_eq!(
            (canvas.at(20, 5), canvas.at(20, 35)),
            (0, 0),
            "above, below"
        );
        assert_eq!(canvas.at(20, 20), argb(RED));
    }

    #[test]
    fn rounding_is_limited_by_the_size_of_the_box() {
        let mut canvas = Canvas::new(40, 10);
        canvas.draw_box((0, 0, 40, 10), &boxed(WHITE, RED, 0, 30));
        // A pill: rounded as far as half its height and no further.
        assert_eq!(canvas.at(0, 0), 0);
        assert_eq!(canvas.at(5, 0), argb(WHITE));
        assert_eq!(canvas.at(0, 5), argb(WHITE));
        assert_eq!(canvas.at(20, 5), argb(WHITE));
    }

    /// A picture of one colour.
    fn plain(width: u32, height: u32, color: Color) -> Image {
        let pixel = [color.red, color.green, color.blue, color.alpha];
        let count = usize::try_from(width * height).unwrap();
        Image::new(width, height, pixel.repeat(count)).unwrap()
    }

    #[test]
    fn a_picture_needs_a_size_and_four_bytes_for_each_pixel() {
        assert_eq!(plain(3, 2, RED).size(), (3, 2));
        assert_eq!(Image::new(2, 2, vec![0; 15]), None);
        assert_eq!(Image::new(2, 2, vec![0; 17]), None);
        assert_eq!(Image::new(0, 2, Vec::new()), None);
        assert_eq!(Image::new(2, 0, Vec::new()), None);
    }

    #[test]
    fn a_picture_can_be_made_all_one_colour_keeping_its_shape() {
        let pixels = [
            [0, 0, 0, 255],
            [9, 9, 9, 128],
            [200, 0, 0, 0],
            [1, 2, 3, 255],
        ];
        let shape = Image::new(2, 2, pixels.concat()).unwrap();
        let red = shape.tinted(RED);
        assert_eq!(red.size(), (2, 2));
        let expected = [
            [255, 0, 0, 255],
            [255, 0, 0, 128],
            [255, 0, 0, 0],
            [255, 0, 0, 255],
        ];
        assert_eq!(red, Image::new(2, 2, expected.concat()).unwrap());
        // A colour that is itself see-through makes it more so.
        let faint = shape.tinted(Color::rgba(0, 0, 255, 128));
        let expected = [
            [0, 0, 255, 128],
            [0, 0, 255, 64],
            [0, 0, 255, 0],
            [0, 0, 255, 128],
        ];
        assert_eq!(faint, Image::new(2, 2, expected.concat()).unwrap());
    }

    #[test]
    fn a_picture_circled_is_its_middle_square_clear_outside_the_circle() {
        let wide = plain(40, 20, RED);
        let face = wide.circled();
        assert_eq!(face.size(), (20, 20));
        let opacity = |x, y| face.pixel((x, y))[3];
        assert_eq!(opacity(10, 10), 255, "the middle");
        assert_eq!(opacity(0, 0), 0, "a corner");
        assert_eq!(opacity(19, 19), 0);
        let edge = opacity(0, 10);
        assert!(edge > 0 && edge < 255, "the edge smoothed: {edge}");
        assert_eq!(face.pixel((10, 10))[..3], [255, 0, 0]);
        // What was see-through stays so.
        let clear = plain(4, 4, Color::rgba(0, 0, 255, 0)).circled();
        assert_eq!(clear.pixel((2, 2))[3], 0);
    }

    #[test]
    fn a_picture_faded_is_as_much_less_opaque_as_it_says() {
        let pixels = [[1, 2, 3, 255], [4, 5, 6, 100]];
        let picture = Image::new(2, 1, pixels.concat()).unwrap();
        let half = [[1, 2, 3, 128], [4, 5, 6, 50]];
        assert_eq!(picture.faded(0.5), Image::new(2, 1, half.concat()).unwrap());
        assert_eq!(picture.faded(1.0), picture);
        assert_eq!(picture.faded(7.0), picture, "no more than it was");
        let gone = picture.faded(-1.0);
        assert_eq!(gone.pixel((0, 0)), [1, 2, 3, 0]);
    }

    #[test]
    fn a_picture_is_drawn_in_the_middle_of_its_room_with_its_shape_kept() {
        let mut canvas = Canvas::new(40, 40);
        // Twice as wide as tall, in a square: it fills the width.
        canvas.draw_image((10, 10, 20, 20), &plain(8, 4, RED));
        assert_eq!(canvas.at(10, 20), argb(RED));
        assert_eq!(canvas.at(29, 20), argb(RED));
        assert_eq!(canvas.at(20, 15), argb(RED));
        assert_eq!(canvas.at(20, 24), argb(RED));
        assert_eq!(canvas.at(20, 14), 0, "above it");
        assert_eq!(canvas.at(20, 25), 0, "below it");
        assert_eq!(canvas.at(9, 20), 0);
        assert_eq!(canvas.at(30, 20), 0);
        // Twice as tall as wide: it fills the height.
        let mut canvas = Canvas::new(40, 40);
        canvas.draw_image((10, 10, 20, 20), &plain(4, 8, BLUE));
        assert_eq!(canvas.at(20, 10), argb(BLUE));
        assert_eq!(canvas.at(20, 29), argb(BLUE));
        assert_eq!(canvas.at(14, 20), 0);
        assert_eq!(canvas.at(15, 20), argb(BLUE));
        assert_eq!(canvas.at(24, 20), argb(BLUE));
        assert_eq!(canvas.at(25, 20), 0);
    }

    #[test]
    fn a_picture_drawn_smaller_is_smoothed_and_one_drawn_larger_is_not() {
        // A chequerboard of red and blue.
        let mut pixels = Vec::new();
        for y in 0..8_u32 {
            for x in 0..8_u32 {
                let color = if (x + y) % 2 == 0 { RED } else { BLUE };
                pixels.extend([color.red, color.green, color.blue, 255]);
            }
        }
        let board = Image::new(8, 8, pixels).unwrap();
        let mut small = Canvas::new(4, 4);
        small.draw_image((0, 0, 4, 4), &board);
        assert_eq!(small.at(1, 1), 0xff7f_007f, "half of each");
        let mut large = Canvas::new(32, 32);
        large.draw_image((0, 0, 32, 32), &board);
        assert_eq!(large.at(0, 0), argb(RED));
        assert_eq!(large.at(3, 3), argb(RED));
        assert_eq!(large.at(4, 0), argb(BLUE));
    }

    #[test]
    fn a_picture_is_as_see_through_as_its_pixels_and_clear_ones_do_not_tint() {
        let mut canvas = Canvas::new(10, 10);
        canvas.fill((0, 0, 10, 10), BLUE);
        canvas.draw_image((0, 0, 10, 10), &plain(2, 2, Color::rgba(255, 0, 0, 0)));
        assert_eq!(canvas.at(5, 5), argb(BLUE), "a clear picture shows nothing");
        // One opaque red pixel and three clear green ones, drawn as one.
        let pixels = [
            [255, 0, 0, 255],
            [0, 255, 0, 0],
            [0, 255, 0, 0],
            [0, 255, 0, 0],
        ];
        let mixed = Image::new(2, 2, pixels.concat()).unwrap();
        let mut canvas = Canvas::new(1, 1);
        canvas.draw_image((0, 0, 1, 1), &mixed);
        // A quarter red, and no green at all.
        assert_eq!(canvas.at(0, 0), 0x3f3f_0000);
    }

    #[test]
    fn a_picture_is_clipped_to_the_canvas_and_scaled_with_it() {
        let mut canvas = Canvas::scaled(10, 10, Scale::new(2.0));
        canvas.draw_image((5, 5, 10, 10), &plain(4, 4, RED));
        assert_eq!(canvas.at(9, 9), 0);
        assert_eq!(canvas.at(10, 10), argb(RED));
        assert_eq!(canvas.at(19, 19), argb(RED));
        canvas.draw_image((-50, -50, 10, 10), &plain(4, 4, BLUE));
        assert_eq!(canvas.at(0, 0), 0);
    }

    /// A picture of a row of pixels, each of a colour.
    fn row(colors: &[Color]) -> Image {
        let pixels = colors
            .iter()
            .flat_map(|c| [c.red, c.green, c.blue, c.alpha]);
        let width = u32::try_from(colors.len()).unwrap();
        Image::new(width, 1, pixels.collect()).unwrap()
    }

    /// The red and blue of the pixels along the top of a canvas.
    fn reds_and_blues(canvas: &Canvas) -> Vec<(u32, u32)> {
        let pixels = (0..canvas.width()).map(|x| canvas.at(x, 0));
        pixels.map(|p| ((p >> 16) & 0xff, p & 0xff)).collect()
    }

    #[test]
    fn a_picture_drawn_larger_is_blended_between_its_pixels() {
        let mut canvas = Canvas::new(4, 1);
        canvas.draw_stretched((0, 0, 4, 1), &row(&[RED, BLUE]));
        // The middle of each pixel drawn is a quarter or three quarters of
        // the way between the middles of the two; the outer two are each
        // past the middle of one, and are that one alone.
        assert_eq!(
            reds_and_blues(&canvas),
            [(255, 0), (191, 63), (63, 191), (0, 255)]
        );
        // Drawn its own size, it is as it is.
        let mut same = Canvas::new(2, 1);
        same.draw_stretched((0, 0, 2, 1), &row(&[RED, BLUE]));
        assert_eq!(reds_and_blues(&same), [(255, 0), (0, 255)]);
    }

    #[test]
    fn a_picture_drawn_smaller_is_the_average_of_what_each_pixel_covers() {
        let mut canvas = Canvas::new(2, 1);
        canvas.draw_stretched((0, 0, 2, 1), &row(&[RED, RED, BLUE, BLUE]));
        assert_eq!(reds_and_blues(&canvas), [(255, 0), (0, 255)]);
        // Three to two: the first covers one and a half of the picture's
        // pixels, a whole red one and half a blue one.
        let mut canvas = Canvas::new(2, 1);
        canvas.draw_stretched((0, 0, 2, 1), &row(&[RED, BLUE, BLUE]));
        assert_eq!(reds_and_blues(&canvas), [(170, 85), (0, 255)]);
        // Down the other side as along this one.
        let column = Image::new(1, 2, [[255, 0, 0, 255], [0, 0, 255, 255]].concat()).unwrap();
        let mut canvas = Canvas::new(1, 1);
        canvas.draw_stretched((0, 0, 1, 1), &column);
        assert_eq!(canvas.at(0, 0), 0xff7f_007f);
    }

    #[test]
    fn a_picture_stretched_beyond_the_canvas_is_drawn_where_it_is_on_it() {
        let picture = row(&[RED, BLUE, RED, BLUE]);
        let mut whole = Canvas::new(8, 1);
        whole.draw_stretched((0, 0, 8, 1), &picture);
        // The same picture as large, half of it off to the left.
        let mut half = Canvas::new(4, 1);
        half.draw_stretched((-4, 0, 8, 1), &picture);
        assert_eq!(reds_and_blues(&half), reds_and_blues(&whole)[4..]);
        // Nothing of it on the canvas, nothing drawn.
        let mut none = Canvas::new(4, 4);
        none.draw_stretched((4, 0, 8, 1), &picture);
        none.draw_stretched((0, -2, 4, 2), &picture);
        assert!(none.bytes().iter().all(|byte| *byte == 0));
    }

    #[test]
    fn a_clear_pixel_of_a_stretched_picture_does_not_tint_its_neighbours() {
        let clear_green = Color::rgba(0, 255, 0, 0);
        let mut canvas = Canvas::new(1, 1);
        canvas.draw_stretched((0, 0, 1, 1), &row(&[RED, clear_green]));
        // Half as opaque, and red.
        assert_eq!(canvas.at(0, 0), 0x7f7f_0000);
        let mut canvas = Canvas::new(3, 1);
        canvas.draw_stretched((0, 0, 3, 1), &row(&[clear_green]));
        assert_eq!(canvas.at(1, 0), 0);
    }

    #[test]
    fn a_picture_drawn_as_it_is_has_a_pixel_to_each_and_goes_over_the_edge() {
        let pixels = [
            [255, 0, 0, 255],
            [0, 0, 255, 255],
            [0, 255, 0, 0],
            [0, 0, 255, 128],
        ];
        let square = Image::new(2, 2, pixels.concat()).unwrap();
        let mut canvas = Canvas::new(2, 2);
        canvas.fill((0, 0, 2, 2), Color::rgb(0, 0, 0));
        canvas.draw_unscaled((0, 0), &square);
        assert_eq!(canvas.at(0, 0), argb(RED));
        assert_eq!(canvas.at(1, 0), argb(BLUE));
        assert_eq!(
            canvas.at(0, 1),
            0xff00_0000,
            "a clear pixel leaves what was there"
        );
        assert_eq!(canvas.at(1, 1), 0xff00_0080, "half clear, half drawn");
        // Its top left corner off the canvas: only its last pixel is on.
        let mut canvas = Canvas::new(2, 2);
        canvas.draw_unscaled((-1, -1), &square);
        assert_eq!(canvas.at(0, 0), 0x8000_0080);
        assert_eq!(canvas.at(1, 1), 0);
    }

    #[test]
    fn what_a_box_holds_starts_inside_its_edges() {
        let edges = Edges {
            top: 1,
            right: 2,
            bottom: 3,
            left: 4,
        };
        assert_eq!(inset((10, 20, 100, 50), edges), (14, 21, 94, 46));
        assert_eq!(inset((10, 20, 100, 50), Edges::NONE), (10, 20, 100, 50));
        assert_eq!(
            inset((0, 0, 5, 3), Edges::all(4)),
            (4, 4, 0, 0),
            "never less than nothing"
        );
    }

    #[test]
    fn text_can_be_bold_or_slanted() {
        let mut text = Text::new();
        for (weight, italic) in [(700, false), (400, true), (900, true)] {
            let font = Font {
                weight,
                italic,
                ..Font::default()
            };
            assert!(text.measure("heavy", &font) > 0);
            let mut canvas = Canvas::new(120, 24);
            text.draw(&mut canvas, "heavy", (0, 0, 120, 24), RED, &font);
            assert!(inked(&canvas, 0..120, 0) > 0);
        }
    }

    #[test]
    fn a_new_canvas_is_transparent() {
        let canvas = Canvas::new(4, 3);
        assert_eq!((canvas.width(), canvas.height()), (4, 3));
        assert_eq!(canvas.bytes().len(), 48);
        assert_eq!(canvas.at(3, 2), 0);
    }

    #[test]
    fn fill_colours_a_rectangle_and_nothing_else() {
        let mut canvas = Canvas::new(8, 8);
        canvas.fill((2, 3, 4, 2), RED);
        assert_eq!(canvas.at(2, 3), 0xffff_0000);
        assert_eq!(canvas.at(5, 4), 0xffff_0000);
        assert_eq!(canvas.at(1, 3), 0);
        assert_eq!(canvas.at(6, 3), 0);
        assert_eq!(canvas.at(2, 5), 0);
    }

    #[test]
    fn fill_is_clipped_to_the_canvas() {
        let mut canvas = Canvas::new(4, 4);
        canvas.fill((-10, -10, 12, 12), RED);
        canvas.fill((3, 3, 100, 100), BLUE);
        assert_eq!(canvas.at(0, 0), 0xffff_0000);
        assert_eq!(canvas.at(1, 1), 0xffff_0000);
        assert_eq!(canvas.at(2, 2), 0);
        assert_eq!(canvas.at(3, 3), 0xff00_00ff);
    }

    #[test]
    fn blending_mixes_by_coverage_and_alpha() {
        let mut canvas = Canvas::new(2, 1);
        canvas.fill((0, 0, 2, 1), BLUE);
        canvas.blend(0, 0, RED, 128);
        assert_eq!(canvas.at(0, 0), 0xff80_007f, "half red over blue");
        canvas.blend(1, 0, Color::rgba(255, 0, 0, 0), 255);
        assert_eq!(
            canvas.at(1, 0),
            0xff00_00ff,
            "a transparent colour changes nothing"
        );
    }

    #[test]
    fn a_translucent_colour_on_nothing_is_stored_premultiplied() {
        let mut canvas = Canvas::new(1, 1);
        canvas.blend(0, 0, Color::rgba(255, 255, 255, 128), 255);
        assert_eq!(canvas.at(0, 0), 0x8080_8080);
    }

    #[test]
    fn blending_off_the_canvas_does_nothing() {
        let mut canvas = Canvas::new(2, 2);
        for (x, y) in [(-1, 0), (0, -1), (2, 0), (0, 2)] {
            canvas.blend(x, y, RED, 255);
        }
        assert_eq!(canvas, Canvas::new(2, 2));
    }

    #[test]
    fn rounding_clears_the_top_corners_smoothly_and_leaves_the_bottom_square() {
        let mut canvas = Canvas::new(40, 20);
        canvas.fill((0, 0, 40, 20), RED);
        canvas.round_top_corners(8);

        assert_eq!(canvas.at(0, 0), 0, "the very corner is cut away");
        assert_eq!(canvas.at(39, 0), 0);
        assert_eq!(
            canvas.at(8, 0),
            0xffff_0000,
            "past the radius the edge is intact"
        );
        assert_eq!(canvas.at(0, 8), 0xffff_0000);
        assert_eq!(canvas.at(20, 10), 0xffff_0000);
        assert_eq!(
            canvas.at(0, 19),
            0xffff_0000,
            "the bottom corners stay square"
        );
        assert_eq!(canvas.at(39, 19), 0xffff_0000);
        let partly = (1..255).contains(&(canvas.at(2, 2) >> 24));
        assert!(partly, "the curve's edge is anti-aliased");
        assert_eq!(
            canvas.at(2, 2),
            canvas.at(37, 2),
            "the corners mirror each other"
        );
    }

    #[test]
    fn rounding_is_limited_by_the_size_of_the_canvas() {
        let mut canvas = Canvas::new(6, 2);
        canvas.fill((0, 0, 6, 2), RED);
        canvas.round_top_corners(100);
        assert!(
            canvas.at(0, 0) >> 24 < 255,
            "the corner is cut, with a radius of 2"
        );
        assert_eq!(canvas.at(2, 1), 0xffff_0000);

        let mut square = Canvas::new(4, 4);
        square.fill((0, 0, 4, 4), RED);
        let before = square.clone();
        square.round_top_corners(0);
        assert_eq!(square, before, "a radius of zero changes nothing");
    }

    /// Every character that ends a paragraph, to the rules text of two
    /// directions is set by (class B of UAX #9).
    const ENDS: [char; 7] = [
        '\n', '\r', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}', '\u{2029}',
    ];

    #[test]
    fn text_with_a_paragraph_separator_between_two_directions_is_measured_and_drawn() {
        let mut text = Text::new();
        let font = font("sans-serif");
        let said = "a\u{2029}\u{5d0}";
        assert!(text.measure(said, &font) >= text.measure("a", &font));
        let mut canvas = Canvas::new(120, 24);
        let black = Color::rgba(0, 0, 0, 255);
        text.draw(&mut canvas, said, (0, 0, 120, 24), black, &font);
        assert!(inked(&canvas, 0..120, 0) > 0);
    }

    #[test]
    fn text_is_one_line_whatever_ends_a_paragraph_in_it_and_wherever() {
        let mut text = Text::new();
        let font = font("sans-serif");
        let black = Color::rgba(0, 0, 0, 255);
        // Left to right and then right to left, the other way about, a
        // first paragraph with nothing in it, one of neither direction,
        // and several ends together and at the end.
        let around = [
            ("ab", "\u{5d0}"),
            ("\u{5d0}", "ab"),
            ("", "\u{5d0}ab"),
            ("12 ", "\u{627}b"),
            ("ab\u{2029}", "\n\u{5d0}\r\n"),
            ("\u{5d0}\u{85}ab", ""),
        ];
        for (end, (before, after)) in ENDS.into_iter().flat_map(|end| around.map(|by| (end, by))) {
            let said = format!("{before}{end}{after}");
            let spaced = format!("{before} {after}").replace(ENDS, " ");
            let wide = text.measure(&said, &font);
            assert_eq!(wide, text.measure(&spaced, &font), "{said:?} as {spaced:?}");

            // Drawn each way, where the same with a space is and nowhere
            // else: on one line, and not one under another.
            let (mut drawn, mut expected) = (Canvas::new(120, 72), Canvas::new(120, 72));
            for (canvas, said) in [(&mut drawn, &said), (&mut expected, &spaced)] {
                text.draw(canvas, said, (0, 0, 120, 24), black, &font);
                text.draw_centered(canvas, said, (0, 24, 120, 24), black, &font);
                text.draw_cut(canvas, said, (0, 48, 120, 24), 0..120, black, &font);
            }
            assert!(inked(&drawn, 0..120, 0) > 0, "{said:?} is drawn");
            assert!(drawn.bytes() == expected.bytes(), "{said:?} as {spaced:?}");
        }
    }

    /// The characters that embed or override a direction, which push a
    /// level each (U+202A to U+202E: LRE, RLE, PDF, LRO and RLO).
    const EMBEDDINGS: [char; 5] = ['\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}'];

    /// Text embedded right to left 62 deep, or left and right by turns,
    /// before a long number: as deep as levels go, so that the number and
    /// an ellipsis after it cannot be reordered.
    fn embedded_too_deep() -> [String; 3] {
        let deep = "\u{202b}".repeat(62);
        let by_turns: String = (0..123)
            .map(|at| if at % 2 == 0 { '\u{202a}' } else { '\u{202b}' })
            .collect();
        [
            format!("1{deep}{}\u{5d0}", "1".repeat(300)),
            format!("1{by_turns}{}\u{5d0}", "\u{660}".repeat(300)),
            format!("1{deep}{}\u{5d0}", "1".repeat(12)),
        ]
    }

    #[test]
    fn text_embedded_too_deep_to_be_reordered_is_drawn_as_it_is_without_its_embeddings() {
        let mut text = Text::new();
        let font = font("sans-serif");
        let black = Color::rgba(0, 0, 0, 255);
        for said in embedded_too_deep() {
            let plain = said.replace(EMBEDDINGS, "");
            for wide in [200, 60] {
                let (mut drawn, mut expected) = (Canvas::new(wide, 48), Canvas::new(wide, 48));
                for (canvas, said) in [(&mut drawn, &said), (&mut expected, &plain)] {
                    text.draw(canvas, said, (0, 0, wide, 24), black, &font);
                    text.draw_centered(canvas, said, (0, 24, wide, 24), black, &font);
                }
                assert!(inked(&drawn, 0..wide, 0) > 0, "{said:?} is drawn");
                assert!(drawn.bytes() == expected.bytes(), "{said:?} in {wide}");
            }
        }
    }

    #[test]
    fn the_glyphs_kept_to_be_drawn_again_are_bounded() {
        let mut text = Text::new();
        let black = Color::rgba(0, 0, 0, 255);
        let printable: String = (' '..='~').collect();
        let mut canvas = Canvas::new(8000, 100);
        let mut emptied = 0;
        for size in 6..=72 {
            let font = Font {
                size: omorfos_config::Bounded::clamped(size),
                ..font("sans-serif")
            };
            let before = text.glyphs.image_cache.len();
            text.draw(&mut canvas, &printable, (0, 0, 8000, 100), black, &font);
            let kept = text.glyphs.image_cache.len();
            assert!(kept <= MOST_GLYPHS, "{kept} kept at {size}");
            if kept < before {
                // Let go of, room and all.
                let room = text.glyphs.image_cache.capacity();
                assert!(room < MOST_GLYPHS, "room for {room} kept at {size}");
                emptied += 1;
            }
        }
        assert!(emptied > 0, "what was kept was let go of");
        // What is drawn after is drawn as before.
        let font = font("sans-serif");
        let (mut again, mut fresh) = (Canvas::new(120, 24), Canvas::new(120, 24));
        text.draw(&mut again, "Terminal", (0, 0, 120, 24), black, &font);
        Text::new().draw(&mut fresh, "Terminal", (0, 0, 120, 24), black, &font);
        assert!(again.bytes() == fresh.bytes(), "drawn after as before");
    }

    #[test]
    fn text_drawn_where_there_is_no_room_draws_nothing() {
        let mut text = Text::new();
        let font = font("sans-serif");
        let black = Color::rgba(0, 0, 0, 255);
        for scale in [Scale::ONE, Scale::new(1.5)] {
            for area in [(0, 0, 120, 0), (0, 0, 0, 24), (0, 0, 0, 0)] {
                let mut canvas = Canvas::scaled(120, 24, scale);
                text.draw(&mut canvas, "Terminal", area, black, &font);
                text.draw_centered(&mut canvas, "Terminal", area, black, &font);
                text.draw_cut(&mut canvas, "Terminal", area, 0..120, black, &font);
                let wide = canvas.width();
                assert_eq!(inked(&canvas, 0..wide, 0), 0, "{area:?} at {scale:?}");
            }
        }
    }

    #[test]
    fn text_wrapped_whole_keeps_every_character_breaking_a_word_wider_than_a_line_across_lines() {
        // A word wider than the room goes on as many lines as it takes, and
        // the words after it go on from its last.
        let mut text = Text::new();
        let font = font("sans-serif");
        let full = "wwwwwwwwwwww";
        let room = text.measure(full, &font);
        let lines = text.wrap_whole(&format!("see {full}{full}w run"), room, &font);
        assert_eq!(lines, ["see", full, full, "w run"]);
        assert!(lines.iter().all(|line| text.measure(line, &font) <= room));
        // Words that fit go on one line, and nothing gives no line.
        assert_eq!(text.wrap_whole("see it run", 300, &font), ["see it run"]);
        assert_eq!(text.wrap_whole(" ", 300, &font), Vec::<String>::new());
    }

    #[test]
    fn text_with_nothing_the_font_library_cannot_set_is_handed_to_it_with_nothing_allocated() {
        // A tab, a line separator and what is ignored where no font has it
        // (joiners, a selector of a variant, a mark and isolates of
        // direction, a tag), which are set as they are; and characters no
        // font has, which the library falls back over as it would.
        for said in [
            "",
            "Terminal",
            "a b\tc\u{2028}",
            "\u{5d0} a \u{200d}\u{fe0f}\u{200f}\u{2066}b\u{2069}\u{e0041}",
            "\u{50000}\u{10ffff}\u{e000}",
        ] {
            let made = allocation_counter::measure(|| {
                assert!(matches!(shapeable(said), Cow::Borrowed(same) if same == said));
            });
            assert_eq!(made.count_total, 0, "{said:?}");
        }
    }

    #[test]
    fn what_ends_a_paragraph_is_set_as_a_space_and_what_embeds_a_direction_left_out() {
        for end in ENDS {
            let said = format!("a{end}{end}\u{5d0}{end}");
            assert_eq!(shapeable(&said), "a  \u{5d0} ", "{said:?}");
        }
        for embedding in EMBEDDINGS {
            let said = format!("{embedding}a{embedding}\u{5d0}{embedding}");
            assert_eq!(shapeable(&said), "a\u{5d0}", "{said:?}");
        }
    }

    #[test]
    fn text_is_wrapped_as_it_is_set_whatever_ends_a_paragraph_or_embeds_a_direction_in_it() {
        let mut text = Text::new();
        let font = font("sans-serif");
        let spaced = "one two three four five six";
        let narrow = text.measure("one two three", &font);
        let lines = text.wrap(spaced, narrow, &font, 3);
        assert!(lines.len() > 1, "{lines:?} is wrapped");
        for end in ENDS {
            let said = spaced.replace(' ', &end.to_string());
            assert_eq!(text.wrap(&said, narrow, &font, 3), lines, "{said:?}");
        }
        let embedded = spaced.replace(' ', " \u{202b}");
        assert_eq!(text.wrap(&embedded, narrow, &font, 3), lines);
    }

    #[test]
    fn text_is_drawn_in_its_area_in_the_requested_colour() {
        let mut text = Text::new();
        let mut canvas = Canvas::new(200, 28);
        canvas.fill((0, 0, 200, 28), BLUE);
        text.draw(
            &mut canvas,
            "Terminal",
            (50, 0, 150, 28),
            RED,
            &Font::default(),
        );

        assert!(
            inked(&canvas, 50..200, argb(BLUE)) > 20,
            "glyphs were drawn"
        );
        assert_eq!(
            inked(&canvas, 0..50, argb(BLUE)),
            0,
            "nothing left of the area"
        );
        let reddest = (50..200).flat_map(|x| (0..28).map(move |y| (x, y)));
        assert!(
            reddest
                .map(|(x, y)| canvas.at(x, y))
                .any(|pixel| pixel == argb(RED))
        );
        assert_eq!(format!("{text:?}"), "Text { .. }");
    }

    #[test]
    fn only_the_part_of_a_span_inside_the_limit_is_visible() {
        assert_eq!(visible(3, 4, 10), 3..7, "wholly inside");
        assert_eq!(visible(-2, 5, 10), 0..3, "overhanging the start");
        assert_eq!(visible(8, 5, 10), 8..10, "overhanging the end");
        assert!(visible(-9, 4, 10).is_empty(), "wholly before");
        assert!(visible(12, 4, 10).is_empty(), "wholly after");
        assert!(visible(i32::MAX, u32::MAX, 10).is_empty(), "no overflow");
    }

    #[test]
    fn text_never_leaves_its_area_even_when_the_area_is_tiny() {
        let mut text = Text::new();
        let mut canvas = Canvas::new(100, 40);
        // Three pixels cannot hold even an ellipsis, in any font.
        text.draw(
            &mut canvas,
            "Wide title",
            (50, 10, 3, 12),
            RED,
            &Font::default(),
        );
        assert_eq!(inked(&canvas, 0..50, 0), 0, "left of the area");
        assert_eq!(inked(&canvas, 53..100, 0), 0, "right of the area");
        let above_or_below = (0..100).flat_map(|x| (0..10).chain(22..40).map(move |y| (x, y)));
        assert_eq!(
            above_or_below
                .filter(|(x, y)| canvas.at(*x, *y) != 0)
                .count(),
            0
        );
    }

    #[test]
    fn text_that_does_not_fit_is_cut_short_rather_than_spilling_over() {
        let mut text = Text::new();
        let mut canvas = Canvas::new(300, 28);
        let long = "A very long window title that cannot possibly fit in a narrow tab";
        text.draw(&mut canvas, long, (0, 0, 80, 28), RED, &Font::default());
        assert!(inked(&canvas, 0..80, 0) > 20);
        assert_eq!(inked(&canvas, 90..300, 0), 0);
    }

    #[test]
    fn text_in_a_list_of_families_is_set_in_the_first_that_is_installed() {
        let mut text = Text::new();
        let mut drawn = |family: &str| {
            let mut canvas = Canvas::new(100, 28);
            text.draw(&mut canvas, "Abc", (0, 0, 100, 28), RED, &font(family));
            canvas
        };
        let sans = drawn("sans-serif");
        let missing = "A Font That Is Not Installed, sans-serif";
        assert!(drawn(missing) == sans, "past one not installed");
        assert!(
            drawn("Not This, Nor This, serif") == drawn("serif"),
            "past two"
        );
        assert!(
            drawn("Not This,monospace") == drawn("monospace"),
            "without a space"
        );
        // With none of them, what the system has for `sans-serif`.
        assert!(drawn("Not This, Nor This") == sans, "none of them");
        // Asked again, it is as it was.
        assert!(drawn(missing) == sans, "again");
        // A family that is installed is used, wherever it is in the list.
        let installed = text.fonts.db().faces().next().unwrap().families[0]
            .0
            .clone();
        let mut drawn = |family: &str| {
            let mut canvas = Canvas::new(100, 28);
            text.draw(&mut canvas, "Abc", (0, 0, 100, 28), RED, &font(family));
            canvas
        };
        let alone = drawn(&installed);
        assert!(
            drawn(&format!("Not This, {installed}, serif")) == alone,
            "{installed}"
        );
    }

    #[test]
    fn monospace_is_the_first_of_the_usual_monospaced_families_that_is_installed() {
        // As fontconfig would have it, and not a font found glyph by glyph,
        // which may draw each as a box with its number in it.
        let mut text = Text::new();
        let installed = |text: &Text, name: &str| {
            let mut faces = text.fonts.db().faces();
            faces.any(|face| face.families.iter().any(|(family, _)| family == name))
        };
        // DejaVu Sans Mono, which the tests have, or another of them.
        let usual = MONOSPACED.iter().find(|name| installed(&text, name));
        let usual = usual.unwrap();
        let mut drawn = |family: &str| {
            let mut canvas = Canvas::new(100, 28);
            text.draw(&mut canvas, "Esc 5", (0, 0, 100, 28), RED, &font(family));
            drawn(&canvas)
        };
        let generic = drawn("monospace");
        assert_ne!(generic, Vec::<(u32, u32)>::new());
        assert!(generic == drawn(usual), "monospace is {usual}");
    }

    #[test]
    fn generic_and_named_font_families_all_draw() {
        let mut text = Text::new();
        for family in [
            "sans-serif",
            "serif",
            "monospace",
            "A Font That Is Not Installed",
        ] {
            let mut canvas = Canvas::new(100, 28);
            text.draw(&mut canvas, "Abc", (0, 0, 100, 28), RED, &font(family));
            assert!(inked(&canvas, 0..100, 0) > 5, "{family} drew nothing");
        }
    }

    /// The rows and columns of a canvas where anything is drawn.
    fn drawn(canvas: &Canvas) -> Vec<(u32, u32)> {
        let all = (0..canvas.height()).flat_map(|y| (0..canvas.width()).map(move |x| (x, y)));
        all.filter(|&(x, y)| canvas.at(x, y) != 0).collect()
    }

    #[test]
    fn a_stroke_is_as_wide_as_it_is_said_with_round_ends_and_smoothed_edges() {
        let mut canvas = Canvas::new(12, 12);
        canvas.draw_stroke(&[(2.0, 6.0), (10.0, 6.0)], 2.0, RED, 1.0);
        // Its middle, and a pixel either side of it, a pixel being half
        // in on each side of the line through the middle of the stroke.
        assert_eq!(canvas.at(6, 5), argb(RED));
        assert_eq!(canvas.at(6, 6), argb(RED));
        assert_eq!(canvas.at(6, 4), 0, "and no further");
        assert_eq!(canvas.at(6, 7), 0);
        // Its ends are round: a pixel past its end, and one at its corner,
        // are partly covered, or not at all.
        let past = canvas.at(10, 6);
        assert!(past != 0 && past != argb(RED), "{past:#x}");
        assert_eq!(canvas.at(11, 4), 0, "the corner");
        assert_eq!(canvas.at(0, 6), 0);
    }

    #[test]
    fn a_share_of_a_stroke_is_drawn_from_its_start_round_its_corners() {
        let path = [(2.0, 2.0), (10.0, 2.0), (10.0, 10.0)];
        let share = |share| {
            let mut canvas = Canvas::new(14, 14);
            canvas.draw_stroke(&path, 2.0, BLUE, share);
            canvas
        };
        assert!(drawn(&share(0.0)).is_empty(), "none of it");
        let half = share(0.5);
        assert_eq!(half.at(9, 2), argb(BLUE), "the first line, all of it");
        assert_eq!(half.at(10, 6), 0, "and none of the second");
        let most = share(0.75);
        assert_eq!(most.at(10, 5), argb(BLUE), "half of the second");
        assert_eq!(most.at(10, 9), 0);
        let all = share(1.0);
        assert_eq!(all.at(10, 9), argb(BLUE));
        assert_eq!(drawn(&share(2.0)), drawn(&all), "and no more than all");
    }

    #[test]
    fn a_stroke_is_drawn_with_as_many_pixels_as_the_scale_gives_a_unit() {
        let mut canvas = Canvas::scaled(6, 6, Scale::new(2.0));
        canvas.draw_stroke(&[(1.0, 3.0), (5.0, 3.0)], 1.0, RED, 1.0);
        assert_eq!(canvas.at(5, 5), argb(RED));
        assert_eq!(canvas.at(5, 6), argb(RED));
        assert_eq!(canvas.at(5, 4), 0, "a unit wide, two pixels");
        assert_eq!(canvas.at(5, 7), 0);
    }

    #[test]
    fn a_stroke_of_no_length_is_a_dot() {
        let mut canvas = Canvas::new(8, 8);
        canvas.draw_stroke(&[(4.0, 4.0), (4.0, 4.0)], 4.0, RED, 1.0);
        assert_eq!(canvas.at(4, 4), argb(RED));
        assert_eq!(canvas.at(0, 4), 0);
    }

    /// A stroke drawn as [`Canvas::draw_stroke`] drew it before each pixel
    /// was measured only against the lines near it: from every line of it,
    /// over the rectangle round all of them.
    fn stroke_as_before(
        canvas: &mut Canvas,
        points: &[(f64, f64)],
        (width, color): (f64, Color),
        share: f64,
    ) {
        let factor = canvas.scale.factor();
        let points: Vec<(f64, f64)> = points
            .iter()
            .map(|&(x, y)| (x * factor, y * factor))
            .collect();
        let lengths: Vec<f64> = points
            .windows(2)
            .map(|pair| distance(pair[0], pair[1]))
            .collect();
        let share = share.clamp(0.0, 1.0);
        let mut left = lengths.iter().sum::<f64>() * share;
        let mut lines = Vec::new();
        for (pair, length) in points.windows(2).zip(&lengths) {
            if left < 0.0 || share <= 0.0 {
                break;
            }
            let along = (left / length).min(1.0);
            let ((x, y), (to_x, to_y)) = (pair[0], pair[1]);
            lines.push(((x, y), (x + (to_x - x) * along, y + (to_y - y) * along)));
            left -= length;
        }
        let radius = width * factor / 2.0;
        let ends = lines.iter().flat_map(|&(from, to)| [from, to]);
        let (low, high) = ends.fold(
            (
                (f64::INFINITY, f64::INFINITY),
                (f64::NEG_INFINITY, f64::NEG_INFINITY),
            ),
            |((low_x, low_y), (high_x, high_y)), (x, y)| {
                ((low_x.min(x), low_y.min(y)), (high_x.max(x), high_y.max(y)))
            },
        );
        let reach = radius + 1.0;
        for y in whole(low.1 - reach)..whole(high.1 + reach) {
            for x in whole(low.0 - reach)..whole(high.0 + reach) {
                let middle = (f64::from(x) + 0.5, f64::from(y) + 0.5);
                let near = lines
                    .iter()
                    .map(|&(from, to)| from_line(middle, (from, to)));
                let near = near.fold(f64::INFINITY, f64::min);
                let covered = (radius + 0.5 - near).clamp(0.0, 1.0);
                canvas.blend(x, y, color, share_byte(covered));
            }
        }
    }

    #[test]
    fn a_stroke_is_drawn_to_the_byte_as_it_was_when_every_pixel_was_measured_against_every_line() {
        // A graph's line, zigzagging over sixty readings; a
        // dash; a dot; a corner; and lines partly and wholly off the
        // canvas; each thin and wide, wholly and in part, at three scales,
        // and in a colour that lets what is under it through, over a ground,
        // so that a pixel blended twice would show.
        let graph: Vec<(f64, f64)> = (0..60)
            .map(|at| {
                let at = f64::from(at);
                (
                    2.0 + at * 6.6,
                    60.0 + 50.0 * (at * 0.7).sin() * (at * 0.13).cos(),
                )
            })
            .collect();
        let paths: [&[(f64, f64)]; 6] = [
            &graph,
            &[(10.0, 10.0), (14.5, 11.25)],
            &[(30.0, 30.0), (30.0, 30.0)],
            &[(50.0, 20.0), (90.0, 20.0), (60.0, 90.0)],
            &[(-40.0, -10.0), (30.0, 70.0), (500.0, 40.0)],
            &[(-90.0, -90.0), (-20.0, -40.0)],
        ];
        let faint = Color {
            alpha: 140,
            ..Color::rgb(30, 200, 90)
        };
        let mut compared = 0;
        for scale in [Scale::ONE, Scale::new(1.5), Scale::new(2.0)] {
            for path in paths {
                for width in [1.5, 6.0] {
                    for share in [1.0, 0.4] {
                        let mut before = Canvas::scaled(400, 124, scale);
                        before.fill((0, 0, 400, 124), BLUE);
                        let mut now = before.clone();
                        stroke_as_before(&mut before, path, (width, faint), share);
                        now.draw_stroke(path, width, faint, share);
                        assert!(now == before, "{scale:?} {width} {share} {path:?}");
                        compared += 1;
                    }
                }
            }
        }
        assert_eq!(compared, 72);
    }

    /// Colours wholly opaque, of nothing at all, and between.
    const SHADES: [Color; 3] = [
        RED,
        Color {
            alpha: 0,
            ..Color::rgb(9, 99, 199)
        },
        Color {
            alpha: 140,
            ..Color::rgb(30, 200, 90)
        },
    ];

    /// A canvas with something of each kind of pixel on it: opaque,
    /// partly so and nothing.
    fn patchwork(scale: Scale) -> Canvas {
        let mut canvas = Canvas::scaled(20, 12, scale);
        canvas.fill((0, 0, 8, 12), BLUE);
        canvas.draw_stroke(&[(2.0, 2.0), (17.0, 9.0)], 3.0, SHADES[2], 1.0);
        canvas
    }

    #[test]
    fn a_rectangle_is_filled_to_the_byte_as_each_of_its_pixels_was_blended_one_at_a_time() {
        let areas = [(3, 2, 9, 7), (-4, -2, 9, 7), (15, 8, 40, 40), (30, 0, 2, 2)];
        for scale in [Scale::ONE, Scale::new(1.5)] {
            for color in SHADES {
                for area in areas {
                    let mut before = patchwork(scale);
                    let (x, width) = span(scale, area.0, area.2);
                    let (y, height) = span(scale, area.1, area.3);
                    for row in y..y.saturating_add_unsigned(height) {
                        for column in x..x.saturating_add_unsigned(width) {
                            before.blend(column, row, color, 255);
                        }
                    }
                    let mut now = patchwork(scale);
                    now.fill(area, color);
                    assert!(now == before, "{scale:?} {color:?} {area:?}");
                }
            }
        }
    }

    #[test]
    fn a_canvas_is_drawn_over_another_to_the_byte_as_each_pixel_was_mixed_with_what_is_under_it() {
        let over = patchwork(Scale::ONE);
        for (x, y) in [(0, 0), (-3, 5), (6, -2)] {
            for opacity in [1.0_f32, 0.5] {
                let mut before = Canvas::new(16, 16);
                before.fill((0, 0, 16, 16), SHADES[2]);
                let mut now = before.clone();
                let share = u32::from(super::opacity(255, f64::from(opacity)));
                for row in 0..16_i32 {
                    for column in 0..16_i32 {
                        let at = |x: i32, y: i32| u32::try_from(x).ok().zip(u32::try_from(y).ok());
                        let Some((across, down)) = at(column - x, row - y) else {
                            continue;
                        };
                        if across >= over.width() || down >= over.height() {
                            continue;
                        }
                        let source = over.at(across, down).to_le_bytes();
                        let mut under = before
                            .at(column.unsigned_abs(), row.unsigned_abs())
                            .to_le_bytes();
                        let through = 255 - u32::from(source[3]) * share / 255;
                        for (channel, source) in under.iter_mut().zip(source) {
                            let mixed = u32::from(source) * share + u32::from(*channel) * through;
                            *channel = u8::try_from((mixed + 127) / 255).unwrap();
                        }
                        let offset =
                            (row.unsigned_abs() as usize * 16 + column.unsigned_abs() as usize) * 4;
                        before.pixels[offset..offset + 4].copy_from_slice(&under);
                    }
                }
                now.draw_over_at((x, y), &over, opacity);
                assert!(now == before, "at {x}, {y}, {opacity}");
            }
        }
    }

    #[test]
    fn one_canvas_is_drawn_over_another_as_opaque_as_asked() {
        let mut under = Canvas::new(2, 1);
        under.fill((0, 0, 2, 1), Color::rgb(0, 0, 255));
        let mut over = Canvas::new(2, 1);
        over.fill((0, 0, 1, 1), RED);
        // Half as opaque: half of each where it has something, and what is
        // under it as it was where it has nothing.
        let mut half = Canvas::new(2, 1);
        half.fill((0, 0, 2, 1), Color::rgb(0, 0, 255));
        half.draw_over(&over, 0.5);
        assert_eq!(half.at(0, 0), 0xff80_007f);
        assert_eq!(half.at(1, 0), under.at(1, 0));
        // Wholly, and not at all.
        let mut whole = under.clone();
        whole.draw_over(&over, 1.0);
        assert_eq!(whole.at(0, 0), argb(RED));
        let mut none = under.clone();
        none.draw_over(&over, 0.0);
        assert_eq!(none, under);
        // Over nothing, it is as see-through as asked.
        let mut empty = Canvas::new(2, 1);
        empty.draw_over(&over, 0.5);
        assert_eq!(empty.at(0, 0) >> 24, 0x80);
        // One of another size is drawn as far as both go.
        let mut small = Canvas::new(1, 1);
        small.draw_over(&under, 1.0);
        assert_eq!(small.at(0, 0), under.at(0, 0));
    }

    #[test]
    fn a_canvas_is_drawn_over_another_from_a_place_down_it_as_opaque_as_asked() {
        let mut over = Canvas::new(1, 2);
        over.fill((0, 0, 1, 2), RED);
        let mut under = Canvas::new(1, 5);
        under.draw_over_at((0, 2), &over, 1.0);
        let column: Vec<u32> = (0..5).map(|y| under.at(0, y)).collect();
        assert_eq!(column, [0, 0, argb(RED), argb(RED), 0]);
        // Half as opaque, and running off the foot.
        let mut under = Canvas::new(1, 3);
        under.draw_over_at((0, 2), &over, 0.5);
        assert_eq!(under.at(0, 2) >> 24, 0x80);
        assert_eq!(under.at(0, 1), 0);
        // At a scale of 1.5, 477 units are 716 pixels, but 477 units from
        // one unit down are 715 (from 2 to 717): no further than that.
        let scale = Scale::new(1.5);
        let mut over = Canvas::scaled(1, 477, scale);
        over.fill((0, 0, 1, 477), RED);
        let mut under = Canvas::scaled(1, 479, scale);
        under.draw_over_at((0, 1), &over, 1.0);
        assert_eq!(under.at(0, 716), argb(RED), "the last row of the band");
        assert_eq!(under.at(0, 717), 0, "and not past it");
        // And as far across, at the same scale.
        let mut over = Canvas::scaled(477, 1, scale);
        over.fill((0, 0, 477, 1), RED);
        let mut under = Canvas::scaled(479, 1, scale);
        under.draw_over_at((1, 0), &over, 1.0);
        assert_eq!(under.at(716, 0), argb(RED), "the last column of the band");
        assert_eq!(under.at(717, 0), 0, "and not past it");
    }

    #[test]
    fn a_canvas_drawn_at_a_place_lands_there_at_the_scale_and_is_cut_at_the_edges() {
        let blue = Color::rgb(0, 0, 255);
        let mut over = Canvas::scaled(2, 1, Scale::new(2.0));
        over.fill((0, 0, 2, 1), RED);
        let mut under = Canvas::scaled(4, 3, Scale::new(2.0));
        under.fill((0, 0, 4, 3), blue);
        under.draw_over_at((1, 1), &over, 1.0);
        // From the unit (1, 1), two pixels to a unit: the pixels 2 to 5
        // across and 2 and 3 down.
        for (x, y) in [(2, 2), (5, 2), (2, 3), (5, 3)] {
            assert_eq!(under.at(x, y), argb(RED), "({x}, {y})");
        }
        for (x, y) in [(1, 2), (6, 2), (2, 1), (2, 4)] {
            assert_eq!(under.at(x, y), argb(blue), "({x}, {y})");
        }
        // Half off the canvas, on every side, only what is on it is drawn.
        let mut cut = Canvas::new(2, 2);
        cut.draw_over_at((-1, -1), &Canvas::from_fill(2, 2, RED), 1.0);
        assert_eq!(cut.at(0, 0), argb(RED));
        assert_eq!((cut.at(1, 0), cut.at(0, 1), cut.at(1, 1)), (0, 0, 0));
        let mut cut = Canvas::new(2, 2);
        cut.draw_over_at((1, 1), &Canvas::from_fill(2, 2, RED), 1.0);
        assert_eq!(cut.at(1, 1), argb(RED));
        assert_eq!((cut.at(0, 0), cut.at(1, 0), cut.at(0, 1)), (0, 0, 0));
        // Wholly off it, nothing is.
        let mut off = Canvas::new(2, 2);
        off.draw_over_at((5, 0), &Canvas::from_fill(2, 2, RED), 1.0);
        off.draw_over_at((0, -5), &Canvas::from_fill(2, 2, RED), 1.0);
        assert_eq!(off, Canvas::new(2, 2));
    }

    impl Canvas {
        /// A canvas `width` by `height` filled with `color`.
        fn from_fill(width: u32, height: u32, color: Color) -> Self {
            let mut canvas = Self::new(width, height);
            canvas.fill((0, 0, width, height), color);
            canvas
        }
    }

    /// Draws on `canvas` something of each way it is drawn on: a fill, a
    /// picture over it, a stroke, a ring, a pixel and words; and a picture
    /// and words where no area of `kept_to_areas` reaches.
    fn drawn_on(canvas: &mut Canvas, text: &mut Text) {
        use omorfos_config::{Direction, Gradient, Stop};
        let scale = canvas.scale();
        canvas.fill((2, 1, 30, 10), SHADES[1]);
        // A box of every kind of pixel a box has: border, corner, shadow
        // inside and background; and one of a gradient.
        let framed = Style {
            inset: Shadow {
                x: 2,
                y: 1,
                color: GREEN,
                ..Shadow::NONE
            },
            ..boxed(SHADES[2], RED, 1, 4)
        };
        canvas.draw_box((3, 2, 30, 18), &framed);
        let stop = |color, at| Stop { color, at };
        let red_to_blue = Gradient::new(Direction::Angle(90), &[stop(RED, 0), stop(BLUE, 1000)]);
        let fading = Style {
            gradient: red_to_blue,
            ..boxed(SHADES[1], BLUE, 1, 3)
        };
        canvas.draw_box((8, 12, 30, 10), &fading);
        canvas.draw_over_at((10, 6), &patchwork(scale), 0.8);
        canvas.draw_stroke(&[(1.0, 20.0), (38.0, 3.0)], 2.0, SHADES[2], 1.0);
        canvas.quarter_ring(BLUE, 2, false);
        canvas.blend(5, 22, BLUE, 200);
        let font = Font::default();
        text.draw(canvas, "Hi", (20, 14, 20, 12), BLUE, &font);
        text.draw(canvas, "Hi", (24, 0, 6, 6), BLUE, &font);
        text.draw_centered(canvas, "Hi", (0, 14, 20, 10), RED, &font);
        canvas.draw_over_at((34, 0), &patchwork(scale), 1.0);
    }

    /// The areas a canvas 40 by 24 is kept to in the tests: two that
    /// overlap, one partly off it and one wholly.
    const KEPT_TO: [Area; 4] = [
        (4, 3, 10, 6),
        (10, 5, 12, 12),
        (30, 20, 30, 30),
        (-9, -9, 3, 3),
    ];

    #[test]
    fn a_canvas_kept_to_areas_is_drawn_only_there_each_pixel_as_drawn_without_them() {
        for scale in [Scale::ONE, Scale::new(1.5)] {
            let mut text = Text::new();
            let mut whole = Canvas::scaled(40, 24, scale);
            drawn_on(&mut whole, &mut text);
            let mut before = Canvas::scaled(40, 24, scale);
            before.fill((0, 0, 40, 24), SHADES[0]);
            let mut kept = before.clone();
            kept.clip_to(&KEPT_TO);
            kept.clear();
            drawn_on(&mut kept, &mut text);
            kept.unclip();
            // The two that overlap as the rectangle round them, so that no
            // pixel is drawn twice; and of the others what is on it.
            let drawn = [(4, 3, 18, 14), (30, 20, 10, 4)];
            let within = |x: u32, y: u32| {
                drawn.iter().any(|&(left, top, wide, tall)| {
                    let (left, wide) = span(scale, left, wide);
                    let (top, tall) = span(scale, top, tall);
                    let (x, y) = (x.cast_signed(), y.cast_signed());
                    (left..left + wide.cast_signed()).contains(&x)
                        && (top..top + tall.cast_signed()).contains(&y)
                })
            };
            let (width, height) = (whole.width(), whole.height());
            for (x, y) in (0..height).flat_map(|y| (0..width).map(move |x| (x, y))) {
                let wanted = if within(x, y) { &whole } else { &before };
                assert_eq!(kept.at(x, y), wanted.at(x, y), "{scale:?} at {x}, {y}");
            }
            assert!(
                kept.at(0, 0) != whole.at(0, 0),
                "the ring outside the areas"
            );
        }
    }

    #[test]
    fn a_canvas_kept_to_nothing_is_drawn_on_nowhere() {
        let mut text = Text::new();
        let mut kept = patchwork(Scale::ONE);
        let before = kept.clone();
        kept.clip_to(&[]);
        kept.clear();
        let mut on = Canvas::scaled(40, 24, Scale::ONE);
        on.clip_to(&[]);
        drawn_on(&mut on, &mut text);
        kept.draw_over_at((0, 0), &on, 1.0);
        kept.unclip();
        assert_eq!(kept, before);
        assert_eq!(on.bytes().iter().max(), Some(&0));
    }

    #[test]
    fn a_canvas_cleared_to_a_colour_is_to_the_byte_as_one_cleared_and_filled_with_it() {
        let odd = Color {
            alpha: 3,
            ..Color::rgb(255, 128, 1)
        };
        for scale in [Scale::ONE, Scale::new(1.5), Scale::new(2.0)] {
            let mut before = Canvas::scaled(40, 24, scale);
            before.draw_over_at((3, 2), &patchwork(scale), 1.0);
            for color in SHADES.into_iter().chain([odd]) {
                for kept_to in [None, Some(&KEPT_TO[..])] {
                    let (mut set, mut filled) = (before.clone(), before.clone());
                    for canvas in [&mut set, &mut filled] {
                        if let Some(areas) = kept_to {
                            canvas.clip_to(areas);
                        }
                    }
                    set.clear_to(color);
                    filled.clear();
                    filled.fill((0, 0, 40, 24), color);
                    assert!(set == filled, "{color:?} at {scale:?}, kept to {kept_to:?}");
                    set.unclip();
                    assert!(set != before, "{color:?} at {scale:?}: painted");
                }
            }
        }
    }

    #[test]
    fn a_canvas_drawn_over_at_no_opacity_is_left_as_it_was() {
        let scale = Scale::new(1.5);
        let mut canvas = patchwork(scale);
        let before = canvas.clone();
        let over = Canvas::from_fill(20, 12, SHADES[2]);
        canvas.draw_over(&over, 0.0);
        canvas.draw_over_at((-3, 2), &over, 0.0);
        canvas.clip_to(&[(0, 0, 10, 10)]);
        canvas.draw_over_at((1, 1), &over, 0.0);
        canvas.unclip();
        assert_eq!(canvas, before);
        // Any opacity at all is drawn, though only just.
        canvas.draw_over_at((0, 0), &Canvas::from_fill(20, 12, RED), 0.01);
        assert!(canvas != before, "faintly drawn");
    }

    #[test]
    fn a_canvas_to_be_drawn_over_one_kept_to_areas_is_kept_to_as_much_of_them_as_it_lands_on() {
        for scale in [Scale::ONE, Scale::new(1.5)] {
            let mut under = Canvas::scaled(40, 24, scale);
            under.clip_to(&KEPT_TO);
            let mut over = Canvas::scaled(20, 12, scale);
            over.clip_as(&under, (10, 5));
            over.fill((0, 0, 20, 12), BLUE);
            // Where the first two land on it, from its corner, and nowhere
            // the others are.
            let (right, bottom) = (scale.pixels(12), scale.pixels(12));
            for (x, y) in (0..over.height()).flat_map(|y| (0..over.width()).map(move |x| (x, y))) {
                let inside = x.cast_signed() < right && y.cast_signed() < bottom;
                let wanted = if inside { argb(BLUE) } else { 0 };
                assert_eq!(over.at(x, y), wanted, "{scale:?} at {x}, {y}");
            }
            // Over one drawn on anywhere, anywhere.
            let mut over = Canvas::scaled(20, 12, scale);
            over.clip_as(&Canvas::scaled(40, 24, scale), (10, 5));
            over.fill((0, 0, 20, 12), BLUE);
            assert_eq!(over.at(over.width() - 1, over.height() - 1), argb(BLUE));
        }
    }

    #[test]
    fn painting_at_a_place_paints_to_the_byte_what_a_canvas_drawn_over_there_would_kept_as_it_is() {
        // What is painted on the part, and on a part of it in turn, over
        // what the first drew, and so opaque, as what is partly opaque is
        // rounded otherwise over something; and past its edges, which at a
        // scale of 1½ are a pixel further than as much of it as lands.
        let opaque = |inner: &mut Canvas| {
            inner.fill((1, 1, 20, 10), BLUE);
            inner.fill((-3, 8, 10, 20), GREEN);
        };
        let paint = |canvas: &mut Canvas, text: &mut Text| {
            drawn_on(canvas, text);
            canvas.painting_at((1, 5), (15, 15), opaque);
        };
        let apart = |canvas: &mut Canvas, text: &mut Text| {
            drawn_on(canvas, text);
            let mut inner = Canvas::scaled(15, 15, canvas.scale());
            inner.clip_as(canvas, (1, 5));
            opaque(&mut inner);
            canvas.draw_over_at((1, 5), &inner, 1.0);
        };
        for scale in [Scale::ONE, Scale::new(1.5)] {
            for kept in [None, Some(KEPT_TO)] {
                for at in [(0, 0), (7, 3), (-5, -2), (25, 15)] {
                    let mut text = Text::new();
                    let mut painted = Canvas::scaled(40, 24, scale);
                    let mut drawn = Canvas::scaled(40, 24, scale);
                    if let Some(areas) = kept {
                        painted.clip_to(&areas);
                        drawn.clip_to(&areas);
                    }
                    painted.painting_at(at, (40, 24), |part| paint(part, &mut text));
                    let mut part = Canvas::scaled(40, 24, scale);
                    part.clip_as(&drawn, at);
                    apart(&mut part, &mut text);
                    drawn.draw_over_at(at, &part, 1.0);
                    assert!(painted == drawn, "{scale:?}, {kept:?}, at {at:?}");
                    assert!(painted.bytes().iter().any(|byte| *byte != 0));
                }
            }
        }
    }

    #[test]
    fn a_part_kept_to_no_more_than_the_pixel_past_where_it_lands_is_painted_nowhere() {
        // At 1½, 15 units from 1 land on 22 pixels, from the third to
        // the 24th, though the part is 23 of its own; the canvas kept to
        // the 25th and 26th alone.
        let scale = Scale::new(1.5);
        let mut canvas = Canvas::scaled(40, 24, scale);
        canvas.fill((0, 0, 40, 24), RED);
        let before = canvas.clone();
        canvas.clip_to(&[(16, 0, 1, 24)]);
        canvas.painting_at((1, 5), (15, 15), |part| {
            assert_eq!(part.width(), 23);
            part.fill((0, 0, 15, 15), BLUE);
        });
        canvas.unclip();
        assert!(canvas == before, "painted nowhere");
    }
}
