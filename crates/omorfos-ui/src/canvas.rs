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
}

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
        }
    }

    /// The size in units of layout.
    #[must_use]
    pub const fn units(&self) -> (u32, u32) {
        self.units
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

    /// The four bytes of the pixel at `(x, y)`, if it is on the canvas.
    fn pixel_mut(&mut self, x: i32, y: i32) -> Option<&mut [u8]> {
        let (x, y) = (u32::try_from(x).ok()?, u32::try_from(y).ok()?);
        if x >= self.width || y >= self.height {
            return None;
        }
        let offset = (u64::from(y) * u64::from(self.width) + u64::from(x)) * 4;
        let offset = usize::try_from(offset).unwrap_or(usize::MAX);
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
    /// it goes.
    fn cover(&mut self, row: u32, columns: Range<u32>, color: Color) {
        let width = u64::from(self.width);
        let at = |column: u32| {
            let at = (u64::from(row) * width + u64::from(column)) * 4;
            usize::try_from(at).unwrap_or(usize::MAX)
        };
        let alpha = u32::from(color.alpha);
        let source = [color.blue, color.green, color.red, 255];
        let pixels = self.pixels.get_mut(at(columns.start)..at(columns.end));
        for pixel in pixels.unwrap_or_default().as_chunks_mut::<4>().0 {
            for (channel, source) in pixel.iter_mut().zip(source) {
                let mixed =
                    (u32::from(source) * alpha + u32::from(*channel) * (255 - alpha) + 127) / 255;
                *channel = u8::try_from(mixed).unwrap_or(u8::MAX);
            }
        }
    }

    /// Fills a rectangle with `color`, clipped to the canvas.
    pub fn fill(&mut self, (x, y, width, height): Area, color: Color) {
        let (x, width) = span(self.scale, x, width);
        let (y, height) = span(self.scale, y, height);
        let end = |start: i32, length: u32, limit: u32| {
            let end = i64::from(start) + i64::from(length);
            i32::try_from(end.min(i64::from(limit))).unwrap_or(i32::MAX)
        };
        for row in y.max(0)..end(y, height, self.height) {
            for column in x.max(0)..end(x, width, self.width) {
                self.blend(column, row, color, 255);
            }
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
        let columns = visible(left, width, self.width);
        // Where a row is wholly the background, within the clip as well,
        // it is covered all at once: most of a large box is, and drawn a
        // pixel at a time it took longer than a frame. A gradient changes
        // from pixel to pixel, so that box has none.
        let plain = style.gradient.is_none();
        let seen = i64::from(columns.start)..i64::from(columns.end);
        // On the canvas, so as small as its columns are.
        let narrow = |column: i64| i32::try_from(column).unwrap_or(0);
        for row in visible(top, height, self.height) {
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
            self.cover(row.unsigned_abs(), covered, style.background);
            for column in (columns.start..first).chain(last..columns.end) {
                let inside = (column.abs_diff(left), row.abs_diff(top));
                let (side, edge, fill) = shape.at(inside);
                let at = along(column, from, across).zip(along(row, above, down));
                let kept = at.map_or(0, |at| clip.covered(at));
                let line = lines.get(side).map_or(style.background, |line| line.color);
                self.blend(column, row, line, share_of(edge, kept));
                self.blend(column, row, style.background, share_of(fill, kept));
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
                    self.blend(column, row, color, share_of(fill, kept));
                }
                if inset.color.alpha > 0 {
                    let left_out = u32::from(u8::MAX - moved_in(inside));
                    let band = u32::from(fill) * left_out / u32::from(u8::MAX);
                    let band = u8::try_from(band).unwrap_or(u8::MAX);
                    self.blend(column, row, inset.color, share_of(band, kept));
                }
            }
        }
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
        for y in 0..self.height.min(other.height) {
            self.blend_row(y, other, y, share);
        }
    }

    /// Draws `other` with its top `top` units down this canvas, as far as
    /// both go, `opacity` as opaque as it is, from 0, not at all, to 1,
    /// wholly: a list's rows shown in the window of the box they are in, or
    /// a shade over the edge of a list.
    pub fn draw_over_at(&mut self, other: &Self, top: i32, opacity: f32) {
        let share = u32::from(self::opacity(255, f64::from(opacity)));
        // No further than `other`'s units from `top` reach here, which at a
        // scale of a fraction may be a pixel short of its own height.
        let (start, length) = span(self.scale, top, other.units.1);
        for y in visible(start, length.min(other.height), self.height) {
            let from = y.abs_diff(start);
            self.blend_row(y.unsigned_abs(), other, from, share);
        }
    }

    /// Draws row `from` of `other` over row `y` of this canvas, as far as
    /// both go, `share` of 255 as opaque as it is.
    fn blend_row(&mut self, y: u32, other: &Self, from: u32, share: u32) {
        let columns = u64::from(self.width.min(other.width)) * 4;
        // The first `columns` bytes of row `y` of `canvas`.
        let span = |canvas: &Self, y: u32| {
            let start = u64::from(y) * u64::from(canvas.width) * 4;
            let start = usize::try_from(start).unwrap_or(usize::MAX);
            start..start.saturating_add(usize::try_from(columns).unwrap_or(0))
        };
        let source = other.pixels.get(span(other, from)).unwrap_or_default();
        let row = span(self, y);
        let under = self.pixels.get_mut(row);
        let under = under.unwrap_or_default().as_chunks_mut::<4>().0;
        for (under, source) in under.iter_mut().zip(source.as_chunks::<4>().0) {
            // Premultiplied, as the canvas is: the source made fainter,
            // and what is under it showing as much as it lets through.
            let through = 255 - u32::from(source[3]) * share / 255;
            for (channel, source) in under.iter_mut().zip(source) {
                let mixed = u32::from(*source) * share + u32::from(*channel) * through;
                *channel = u8::try_from((mixed + 127) / 255).unwrap_or(u8::MAX);
            }
        }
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
                // A pixel half in is half covered.
                let covered = (radius + 0.5 - near).clamp(0.0, 1.0);
                self.blend(x, y, color, share_byte(covered));
            }
        }
    }

    /// The pixel at `(x, y)`, counted in pixels, as `0xAARRGGBB`, or nothing
    /// (transparent) off the canvas. Meant for tests that check what was
    /// drawn.
    #[must_use]
    pub fn at(&self, x: u32, y: u32) -> u32 {
        let within = x < self.width && y < self.height;
        let offset = (u64::from(y) * u64::from(self.width) + u64::from(x)) * 4;
        let offset = usize::try_from(offset).ok().filter(|_| within);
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
    /// Loads the fonts installed on the system.
    #[must_use]
    pub fn new() -> Self {
        Self {
            fonts: FontSystem::new(),
            glyphs: SwashCache::new(),
            chosen: HashMap::new(),
        }
    }

    /// How wide one line of `text` is when set in `font`, in units of
    /// layout, rounded up. For laying out what is then drawn.
    pub fn measure(&mut self, text: &str, font: &Font) -> u32 {
        self.measured(text, font, 1.0)
    }

    /// How many pixels wide one line of `text` is in `font`, drawn `scale`
    /// pixels to a unit. Glyphs set larger are not always exactly as much
    /// wider, so this is not the width in units multiplied.
    fn measured(&mut self, text: &str, font: &Font, scale: f32) -> u32 {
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
        // nothing of it would be seen.
        if height == 0 {
            return;
        }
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
                    }
                }
            },
        );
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
        let long = "w".repeat(120);
        let lines = text.wrap_whole(&format!("see {long} run"), 300, &font);
        assert!(lines.len() > 2, "{lines:?}");
        assert_eq!(lines[0], "see");
        assert!(lines.iter().all(|line| text.measure(line, &font) <= 300));
        assert_eq!(lines.join("").replace(' ', ""), format!("see{long}run"));
        assert!(lines[lines.len() - 1].ends_with(" run"), "{lines:?}");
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
        under.draw_over_at(&over, 2, 1.0);
        let column: Vec<u32> = (0..5).map(|y| under.at(0, y)).collect();
        assert_eq!(column, [0, 0, argb(RED), argb(RED), 0]);
        // Half as opaque, and running off the foot.
        let mut under = Canvas::new(1, 3);
        under.draw_over_at(&over, 2, 0.5);
        assert_eq!(under.at(0, 2) >> 24, 0x80);
        assert_eq!(under.at(0, 1), 0);
        // At a scale of 1.5, 477 units are 716 pixels, but 477 units from
        // one unit down are 715 (from 2 to 717): no further than that.
        let scale = Scale::new(1.5);
        let mut over = Canvas::scaled(1, 477, scale);
        over.fill((0, 0, 1, 477), RED);
        let mut under = Canvas::scaled(1, 479, scale);
        under.draw_over_at(&over, 1, 1.0);
        assert_eq!(under.at(0, 716), argb(RED), "the last row of the band");
        assert_eq!(under.at(0, 717), 0, "and not past it");
    }
}
