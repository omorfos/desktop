//! The head of figures over the processes (ADR 138): a tile each for the
//! processor, memory, with the swap in use beside all there is of it, the
//! busiest disk and the network, each a card of its name, small and dim,
//! its figure, large, and
//! what goes with it, and a spark line of its history across it under
//! them; and under them, at their right, a footnote of what the machine
//! has just done that matters, as programs ended for want of memory, and
//! of what it does not say.
//!
//! The tiles share the width. Where it is too little for every figure to
//! be drawn whole, the last tiles go, as many as it takes, and none is ever
//! cut; where not even the first fits, there are none. The head is as tall
//! whether or not anything has been read, so that the table under it
//! never moves.

use omorfos_config::{Part, States};
use omorfos_ui::chart::{self, Readings};
use omorfos_ui::{Area, Canvas, Scale, inset};

use super::figures::{SPAN, Tile};
use super::{GAP, Pane, Places};

/// How tall a tile's spark line is, in units of layout.
const SPARK: u32 = 24;

impl Pane {
    /// How tall a tile is: its padding, what it is of and what goes with
    /// its figure in its small type, its figure in its large, and its spark
    /// line under them.
    fn tile_height(&self) -> u32 {
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        let small = self.theme.font(Part::TasksTile, States::NONE).line();
        let figure = self.theme.font(Part::TasksFigure, States::NONE).line();
        pad.down() + 2 * small + figure + GAP + SPARK
    }

    /// How tall the head of figures is: its tiles, and the line under them.
    pub(super) fn head_height(&self) -> u32 {
        let small = self.theme.font(Part::TasksTile, States::NONE).line();
        self.tile_height() + GAP / 2 + small + GAP
    }

    /// How wide `tile` is to be for its words to be drawn whole.
    fn tile_needs(&mut self, tile: &Tile) -> u32 {
        let pad = self.theme.style(Part::TasksTile, States::NONE).inset();
        let small = self.theme.font(Part::TasksTile, States::NONE);
        let figure = self.theme.font(Part::TasksFigure, States::NONE);
        let words = self
            .text
            .measure(&tile.label, small)
            .max(self.text.measure(&tile.figure, figure))
            .max(self.text.measure(&tile.detail, small));
        words + pad.across()
    }

    /// Where each tile shown stands in a window `width` wide, from `top`,
    /// where the line under them is, and how tall the head is: as many
    /// tiles as the width holds each whole, sharing it.
    pub(super) fn lay_out_head(&mut self, width: u32, top: u32) -> (Vec<Area>, Area, u32) {
        let tall = self.tile_height();
        let small = self.theme.font(Part::TasksTile, States::NONE).line();
        let gutter = self.room();
        let room = width.saturating_sub(gutter.left + gutter.right);
        let tiles = std::mem::take(&mut self.head.tiles);
        let needs: Vec<u32> = tiles.iter().map(|tile| self.tile_needs(tile)).collect();
        self.head.tiles = tiles;
        let wide = |count: u32| room.saturating_sub(GAP * (count - 1)) / count;
        let shown = (1..=needs.len())
            .rev()
            .find(|&count| {
                let count = u32::try_from(count).unwrap_or(u32::MAX);
                let wide = wide(count);
                needs.iter().take(count as usize).all(|need| *need <= wide)
            })
            .unwrap_or(0);
        let count = u32::try_from(shown).unwrap_or(u32::MAX);
        let areas = (0..count)
            .map(|place| {
                let wide = wide(count);
                let left = gutter.left + place * (wide + GAP);
                (left.cast_signed(), top.cast_signed(), wide, tall)
            })
            .collect();
        let under = (top + tall + GAP / 2).cast_signed();
        let notes = (gutter.left.cast_signed(), under, room, small);
        (areas, notes, self.head_height())
    }

    /// Paints the head of figures where `places` says its tiles are, each
    /// a card, and the footnote under them, at its right, at `scale`.
    pub(super) fn paint_head(&mut self, canvas: &mut Canvas, places: &Places, scale: Scale) {
        let style = self.theme.style(Part::TasksTile, States::NONE);
        let small = self.theme.font(Part::TasksTile, States::NONE).clone();
        let figure = self.theme.font(Part::TasksFigure, States::NONE).clone();
        let ink = self.theme.style(Part::TasksFigure, States::NONE).color;
        for (tile, area) in self.head.tiles.iter().zip(&places.tiles) {
            canvas.draw_box(*area, &style);
            let (left, top, wide, tall) = inset(*area, style.inset());
            let mut down = top;
            for (said, font, color) in [
                (&tile.label, &small, style.color),
                (&tile.figure, &figure, ink),
                (&tile.detail, &small, style.color),
            ] {
                self.text
                    .draw(canvas, said, (left, down, wide, font.line()), color, font);
                down = down.saturating_add_unsigned(font.line());
            }
            let series: Vec<&[f64]> = tile.series.iter().map(Vec::as_slice).collect();
            let readings = Readings {
                series: &series,
                ago: &self.taken,
                span: SPAN,
                top: tile.top,
            };
            let spark = chart::spark(&self.theme, &readings, (wide, SPARK), true, scale);
            let from = top.saturating_add_unsigned(tall.saturating_sub(SPARK));
            canvas.draw_over_at((left, from), &spark, 1.0);
        }
        let notes = self.head.notes.join("   ");
        let (left, top, room, tall) = places.notes;
        let wide = self.text.measure(&notes, &small).min(room);
        let from = left.saturating_add_unsigned(room - wide);
        self.text
            .draw(canvas, &notes, (from, top, wide, tall), style.color, &small);
    }
}
