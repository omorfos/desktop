//! The small signs drawn beside a field for a secret, the same wherever
//! one is asked for: the eye that shows or hides what is typed, the sign
//! before what went wrong, and the sign before "Caps Lock is on". The box
//! that asks for a password and the lock screen both draw them, so that
//! what a sign means is learnt once (#180, finding 9).

use omorfos_config::Color;

use crate::{Area, Canvas, Scale};

/// How wide and tall a sign beside words is, in units of layout, and the
/// room between it and its words.
pub const SIZE: u32 = 12;
/// The room between a sign and the words it is the sign of, in units of
/// layout.
pub const GAP: u32 = 5;

/// Paints a shape in `area`, in `ink`: what `inside` says is in it, asked
/// of each pixel in four places, counted from the area's corner, so that
/// curves and edges are smooth.
pub fn shape(
    canvas: &mut Canvas,
    (area, scale): (Area, Scale),
    ink: Color,
    inside: impl Fn(f64, f64) -> bool,
) {
    let (left, top, across, down) = area;
    let (left, top) = (scale.pixels(left), scale.pixels(top));
    let (across, down) = (
        scale.pixels(across.cast_signed()),
        scale.pixels(down.cast_signed()),
    );
    for row in 0..down {
        for column in 0..across {
            let (x, y) = (f64::from(column), f64::from(row));
            let quarters = [(0.25, 0.25), (0.75, 0.25), (0.25, 0.75), (0.75, 0.75)];
            let hit = quarters
                .iter()
                .filter(|(dx, dy)| inside(x + dx, y + dy))
                .count();
            let coverage = u8::try_from(hit * 255 / 4).unwrap_or(u8::MAX);
            if hit > 0 {
                canvas.blend(left + column, top + row, ink, coverage);
            }
        }
    }
}

/// Paints an eye in `area`, in `ink`: open, as what is typed is shown; or
/// struck through, as it is hidden.
pub fn eye(canvas: &mut Canvas, (area, scale): (Area, Scale), ink: Color, open: bool) {
    let (across, down) = (
        scale.pixels(area.2.cast_signed()),
        scale.pixels(area.3.cast_signed()),
    );
    let (wide, high) = (f64::from(across), f64::from(down));
    let thick = f64::from(scale.pixels(2).max(1));
    shape(canvas, (area, scale), ink, |x, y| {
        // From the middle, the eye half as wide as the area and its lids
        // meeting at its corners.
        let (u, v) = ((x - wide / 2.0) / (wide * 0.45), y - high / 2.0);
        let lid = wide * 0.45 * 0.55 * (1.0 - u * u);
        let outline = u.abs() <= 1.0 && (v.abs() - lid).abs() <= thick / 2.0;
        let pupil = (x - wide / 2.0).hypot(v) <= wide * 0.16;
        // Hidden, a stroke from one corner to the other.
        let stroke = (x * high - y * wide).abs() / wide.hypot(high) <= thick / 2.0;
        outline || pupil || (!open && stroke)
    });
}

/// Paints the sign of something gone wrong in `area`, in `ink`: an
/// exclamation mark in a ring.
pub fn error(canvas: &mut Canvas, (area, scale): (Area, Scale), ink: Color) {
    let half = f64::from(scale.pixels(area.2.cast_signed())) / 2.0;
    shape(canvas, (area, scale), ink, |x, y| {
        let (u, v) = ((x - half) / half, (y - half) / half);
        let ring = (u.hypot(v) - 0.82).abs() <= 0.14;
        let stem = u.abs() <= 0.13 && (-0.48..=0.14).contains(&v);
        let dot = u.hypot(v - 0.42) <= 0.14;
        ring || stem || dot
    });
}

/// Paints the sign of Caps Lock in `area`, in `ink`: an arrow pointing up
/// over a bar, as the key has it.
pub fn caps(canvas: &mut Canvas, (area, scale): (Area, Scale), ink: Color) {
    let half = f64::from(scale.pixels(area.2.cast_signed())) / 2.0;
    shape(canvas, (area, scale), ink, |x, y| {
        let (u, v) = ((x - half) / half, (y - half) / half);
        let head = (-0.82..=-0.05).contains(&v) && u.abs() <= (v + 0.82) * 0.95;
        let shaft = u.abs() <= 0.28 && (-0.05..=0.42).contains(&v);
        let bar = u.abs() <= 0.46 && (0.62..=0.84).contains(&v);
        head || shaft || bar
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    const INK: Color = Color::rgba(255, 0, 0, 255);
    const SOLID: u32 = 0xffff_0000;

    /// A sign drawn by `paint` at `scale`, 24 units a side, 4 units in
    /// from the corner of a canvas with room round it.
    fn drawn(scale: Scale, paint: impl Fn(&mut Canvas, (Area, Scale))) -> Canvas {
        let mut canvas = Canvas::scaled(32, 32, scale);
        paint(&mut canvas, ((4, 4, 24, 24), scale));
        canvas
    }

    /// How many pixels of `canvas` have anything on them.
    fn inked(canvas: &Canvas) -> usize {
        let places = (0..canvas.height()).flat_map(|y| (0..canvas.width()).map(move |x| (x, y)));
        places.filter(|(x, y)| canvas.at(*x, *y) != 0).count()
    }

    #[test]
    fn a_shape_is_drawn_where_it_is_said_to_be_smooth_at_its_edge_and_nowhere_else() {
        // The left half, to the middle of a pixel: all of the pixels before
        // it, half of the one it crosses, and none after.
        let half = drawn(Scale::ONE, |canvas, place| {
            shape(canvas, place, INK, |x, _| x < 11.5);
        });
        assert_eq!(half.at(4, 4), SOLID, "from the area's own corner");
        assert_eq!(half.at(14, 10), SOLID);
        let edge = half.at(15, 10);
        assert!(edge != 0 && edge != SOLID, "partly, at the edge: {edge:x}");
        assert_eq!(half.at(16, 10), 0, "and not beyond");
        assert_eq!(half.at(3, 10), 0, "nor outside the area");
        assert_eq!(inked(&half), 12 * 24);
    }

    #[test]
    fn the_eye_is_struck_through_while_what_is_typed_is_hidden_and_not_while_it_is_shown() {
        let hidden = drawn(Scale::ONE, |canvas, place| eye(canvas, place, INK, false));
        let open = drawn(Scale::ONE, |canvas, place| eye(canvas, place, INK, true));
        // The pupil, in the middle of both.
        assert_eq!(hidden.at(16, 16), SOLID);
        assert_eq!(open.at(16, 16), SOLID);
        // The stroke runs from corner to corner, where no eye is.
        assert_ne!(hidden.at(5, 5), 0, "struck through");
        assert_eq!(open.at(5, 5), 0, "and not, open");
        assert!(inked(&hidden) > inked(&open));
        // The lids: above the pupil, with room between.
        assert_eq!(open.at(16, 10), SOLID, "the upper lid");
        assert_eq!(open.at(16, 21), SOLID, "the lower lid");
        assert_eq!(open.at(16, 7), 0, "nothing above it");
    }

    #[test]
    fn what_went_wrong_has_an_exclamation_mark_in_a_ring_for_its_sign() {
        let sign = drawn(Scale::ONE, |canvas, place| error(canvas, place, INK));
        assert_eq!(sign.at(16, 6), SOLID, "the ring, at the top");
        assert_eq!(sign.at(6, 16), SOLID, "and at the side");
        assert_eq!(sign.at(16, 13), SOLID, "the stem");
        assert_eq!(sign.at(16, 21), SOLID, "the dot under it");
        assert_eq!(sign.at(16, 18), 0, "apart from the stem");
        assert_eq!(sign.at(11, 13), 0, "nothing else in the ring");
        assert_eq!(sign.at(5, 5), 0, "round, not square");
    }

    #[test]
    fn caps_lock_has_an_arrow_pointing_up_over_a_bar_for_its_sign() {
        let sign = drawn(Scale::ONE, |canvas, place| caps(canvas, place, INK));
        assert_eq!(sign.at(16, 8), SOLID, "the arrow's head");
        assert_eq!(sign.at(9, 8), 0, "narrow at its point");
        assert_eq!(sign.at(9, 14), SOLID, "and wide at its foot");
        assert_eq!(sign.at(16, 18), SOLID, "its shaft");
        assert_eq!(sign.at(11, 18), 0, "narrower than the head");
        assert_eq!(sign.at(16, 22), 0, "a gap");
        assert_eq!(sign.at(16, 24), SOLID, "and the bar");
    }

    #[test]
    fn a_sign_is_as_sharp_at_a_larger_scale() {
        let two = Scale::new(2.0);
        for paint in [error, caps] {
            let small = drawn(Scale::ONE, |canvas, place| paint(canvas, place, INK));
            let large = drawn(two, |canvas, place| paint(canvas, place, INK));
            let (small, large) = (inked(&small), inked(&large));
            // Four pixels for each, give or take its edge.
            assert!(large > small * 3 && large < small * 5, "{small} {large}");
        }
        let small = drawn(Scale::ONE, |canvas, place| eye(canvas, place, INK, false));
        let large = drawn(two, |canvas, place| eye(canvas, place, INK, false));
        // Its lines are as thick in units, so four times the pixels too.
        let (small, large) = (inked(&small), inked(&large));
        assert!(large > small * 3 && large < small * 5, "{small} {large}");
    }
}
