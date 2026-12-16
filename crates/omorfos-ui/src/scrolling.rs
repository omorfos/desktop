//! Where in a list that scrolls one is: the thin bar that says so, and how
//! much of the shade at each edge with more past it is shown (ADR 123).
//! "About", the card of the keys and the welcome card each work theirs out
//! with it, so that it is the same on the three, and paint its shades
//! with it.

use omorfos_config::Color;

use crate::canvas::premultiplied;
use crate::{Area, Canvas, Scale};

/// How short the bar that says where in a list one is may be, in units of
/// layout, however long the list.
const SCROLLBAR_LEAST: u32 = 16;

/// Where down a window `window` tall over a list `list` long, scrolled
/// `scrolled` units down, the bar that says where in it one is stands, and
/// how tall it is: as much of the window as is shown of the list, never
/// shorter than 16 nor longer than the window, from its
/// top as far as the list is scrolled from its own; none where all of the
/// list is shown (ADR 123).
#[must_use]
pub fn scrollbar(scrolled: f64, list: u32, window: u32) -> Option<(u32, u32)> {
    let hidden = list.checked_sub(window).filter(|hidden| *hidden > 0)?;
    let shown = u64::from(window) * u64::from(window) / u64::from(list);
    let tall = u32::try_from(shown)
        .unwrap_or(window)
        .max(SCROLLBAR_LEAST)
        .min(window);
    Some((scrollbar_down(scrolled, hidden, window - tall), tall))
}

/// How far down its window the bar over a list `hidden` units longer than
/// the window, scrolled `scrolled` units down, stands, `room` being how
/// much further down than its top the bar may go: as far as the list is
/// scrolled from its own top.
#[must_use]
pub fn scrollbar_down(scrolled: f64, hidden: u32, room: u32) -> u32 {
    let share = (scrolled / f64::from(hidden.max(1))).clamp(0.0, 1.0);
    #[expect(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a share of the room in the window, from 0 to all of it"
    )]
    let down = (share * f64::from(room)).round() as u32;
    down
}

/// How much of the shade at each edge of a list `hidden` units longer than
/// its window, scrolled `scrolled` units down, is shown, from 0 to 1: at its
/// top as far as it is scrolled, at its foot as far as there is yet to
/// scroll, each whole from `depth` on, and none where the shade has no
/// depth (ADR 123).
#[must_use]
pub fn shade_share(scrolled: f64, hidden: f64, depth: f64) -> (f32, f32) {
    let share = |far: f64| {
        let share = if depth > 0.0 {
            (far / depth).clamp(0.0, 1.0)
        } else {
            0.0
        };
        #[expect(clippy::cast_possible_truncation, reason = "a share from 0 to 1")]
        let share = share as f32;
        share
    };
    (share(scrolled), share(hidden - scrolled))
}

/// What part of the bar of a list a point beside it is on (ADR 123's
/// addendum).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnBar {
    /// Above the thumb, where a press goes back a page.
    Before,
    /// On the thumb, which is dragged.
    Thumb,
    /// Below the thumb, where a press goes on a page.
    After,
}

/// What part of the bar of a list `list` long, shown through a window
/// `window` tall and scrolled `scrolled` units down, the point `down` units
/// from the window's top is beside; none where all of the list is shown,
/// or the point is above or below the window.
#[must_use]
pub fn on_bar(down: f64, scrolled: f64, (list, window): (u32, u32)) -> Option<OnBar> {
    let (top, tall) = scrollbar(scrolled, list, window)?;
    let (top, foot) = (f64::from(top), f64::from(top + tall));
    if !(0.0..f64::from(window)).contains(&down) {
        return None;
    }
    Some(if down < top {
        OnBar::Before
    } else if down < foot {
        OnBar::Thumb
    } else {
        OnBar::After
    })
}

/// How far down a list `list` long, shown through a window `window` tall,
/// is scrolled once its thumb, taken where the list was scrolled `from`
/// units down, is dragged `by` units: as far as the thumb went, in the room
/// it has to go, of all there is to scroll; no further than its end, nor
/// back past its top.
#[must_use]
pub fn dragged(from: f64, by: f64, (list, window): (u32, u32)) -> f64 {
    let hidden = f64::from(list.saturating_sub(window));
    let tall = scrollbar(0.0, list, window).map_or(window, |(_, tall)| tall);
    let room = f64::from(window.saturating_sub(tall)).max(1.0);
    (from + by * hidden / room).clamp(0.0, hidden)
}

/// The shades at the top and the foot of a list's window `width` across,
/// as deep as `depth`, at `scale`: each a glow of `color` round the middle
/// of its edge, whole there and fading to nothing at the ends of the edge
/// and at its depth, as the sky glows over the horizon at sunrise, so that
/// it reads as more past that edge and not as a band across it (ADR 123's
/// addendum). The foot's is the top's upside down.
#[must_use]
pub fn shade(width: u32, depth: u32, color: Color, scale: Scale) -> (Canvas, Canvas) {
    let mut top = Canvas::scaled(width, depth.max(1), scale);
    let (wide, deep) = (top.width(), top.height());
    let (half, deep_f) = (f64::from(wide) / 2.0, f64::from(deep));
    // Each row is the same either side of its middle, the distance from it
    // being the same: worked out for the left half, and the right the same
    // the other way round.
    let mut coverages = vec![0; usize::try_from(wide).unwrap_or(0)];
    // What each of the 256 coverages comes to, worked out once rather than
    // for each pixel: a shade as wide as a large window is made again each
    // time the window is a unit wider, and drawn a pixel at a time making
    // it took a few milliseconds of each frame.
    let inks: [[u8; 4]; 256] = std::array::from_fn(|coverage| {
        premultiplied(color, u8::try_from(coverage).unwrap_or(u8::MAX))
    });
    let rows = top.pixels_mut().chunks_exact_mut(coverages.len().max(1));
    for (y, row) in (0..deep).zip(rows) {
        let down = (f64::from(y) + 0.5) / deep_f;
        let middle = coverages.len().div_ceil(2);
        let (left, right) = coverages.split_at_mut(middle);
        for (x, coverage) in (0..).zip(left.iter_mut()) {
            let across = (f64::from(x) + 0.5 - half) / half;
            let share = (1.0 - across.hypot(down)).max(0.0);
            #[expect(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "a share from 0 to 1 of 255"
            )]
            let rounded = (share * 255.0).round() as u8;
            *coverage = rounded;
        }
        let mirrored = left.iter().rev().skip(left.len() - right.len());
        for (to, from) in right.iter_mut().zip(mirrored) {
            *to = *from;
        }
        for (pixel, coverage) in row.iter_mut().zip(&coverages) {
            *pixel = inks[usize::from(*coverage)];
        }
    }
    // The foot is the top the other way up.
    let foot = top.flipped();
    (top, foot)
}

/// The most shades [`Shades`] keeps: one for each list in sight of a
/// window, and the lists of a few sizes in it.
const MOST_SHADES: usize = 4;

/// The shades made for lists, kept to be drawn again as they are painted
/// again, as making one works out each of its pixels; no more than
/// `MOST_SHADES` of them.
#[derive(Debug, Default)]
pub struct Shades {
    made: Vec<(Looks, (Canvas, Canvas))>,
}

/// How wide and deep shades are, in units of layout, their colour and the
/// scale they are made at.
type Looks = (u32, u32, Color, Scale);

impl Shades {
    /// The shades [`shade`] makes `width` wide, `depth` deep, of `color`,
    /// at `scale`: made, unless they are kept.
    fn of(&mut self, width: u32, depth: u32, color: Color, scale: Scale) -> &(Canvas, Canvas) {
        let looks = (width, depth, color, scale);
        let at = self.made.iter().position(|(made, _)| *made == looks);
        let at = at.unwrap_or_else(|| {
            if self.made.len() >= MOST_SHADES {
                self.made.clear();
            }
            self.made.push((looks, shade(width, depth, color, scale)));
            self.made.len() - 1
        });
        &self.made[at].1
    }
}

/// Paints on `canvas` the shades of a list shown in `window`, `scrolled`
/// units down and `hidden` units longer than the window, each as deep as
/// `depth` and of `color`, at `scale`: at the top of the window as far as
/// it is scrolled, and at its foot as far as there is yet to scroll, as
/// [`shade_share`] says; nothing where neither is (ADR 123). An
/// application's list painted whole each time is shaded so, as a card's
/// list is by the compositor; with the shades `shades` keeps, made only
/// if it keeps none of the size.
pub fn paint_shades(
    canvas: &mut Canvas,
    shades: &mut Shades,
    window: Area,
    (scrolled, hidden): (f64, f64),
    (color, depth): (Color, u32),
    scale: Scale,
) {
    let (left, top, width, height) = window;
    let (above, below) = shade_share(scrolled, hidden, f64::from(depth));
    if above <= 0.0 && below <= 0.0 {
        return;
    }
    let foot = top.saturating_add_unsigned(height.saturating_sub(depth));
    // Not even made where neither can be seen, the canvas being kept to
    // what is not under them.
    if !canvas.shows_rows(top, depth) && !canvas.shows_rows(foot, depth) {
        return;
    }
    let (over, under) = shades.of(width, depth, color, scale);
    canvas.draw_over_at((left, top), over, above);
    canvas.draw_over_at((left, foot), under, below);
}

#[cfg(test)]
mod tests {
    use omorfos_config::Color;

    use super::*;
    use crate::Scale;

    /// A shade made as it was before each row was worked out once for
    /// both halves, and the foot once for the top: every pixel measured.
    fn shade_as_before(width: u32, depth: u32, color: Color, scale: Scale) -> (Canvas, Canvas) {
        let mut top = Canvas::scaled(width, depth.max(1), scale);
        let mut foot = Canvas::scaled(width, depth.max(1), scale);
        let (wide, deep) = (top.width(), top.height());
        let (half, deep_f) = (f64::from(wide) / 2.0, f64::from(deep));
        for y in 0..deep {
            let down = (f64::from(y) + 0.5) / deep_f;
            for x in 0..wide {
                let across = (f64::from(x) + 0.5 - half) / half;
                let share = (1.0 - across.hypot(down)).max(0.0);
                #[expect(
                    clippy::cast_possible_truncation,
                    clippy::cast_sign_loss,
                    reason = "a share from 0 to 1 of 255"
                )]
                let coverage = (share * 255.0).round() as u8;
                let (x, y_top) = (x.cast_signed(), y.cast_signed());
                top.blend(x, y_top, color, coverage);
                foot.blend(x, (deep - 1 - y).cast_signed(), color, coverage);
            }
        }
        (top, foot)
    }

    #[test]
    fn a_shade_is_made_to_the_byte_as_it_was_when_every_pixel_was_measured() {
        let colors = [
            Color::rgba(0, 0, 0, 41),
            Color::rgba(30, 200, 90, 140),
            Color::rgb(255, 128, 1),
        ];
        for color in colors {
            for scale in [1.0, 1.25, 1.5, 2.0].map(Scale::new) {
                for (width, depth) in [(0, 4), (1, 1), (2, 3), (7, 5), (40, 24), (301, 24)] {
                    let made = shade(width, depth, color, scale);
                    let before = shade_as_before(width, depth, color, scale);
                    assert!(made == before, "{color:?}, {width} by {depth} at {scale:?}");
                }
            }
        }
    }

    #[test]
    fn shades_are_kept_once_made_for_each_look_and_for_no_more_than_a_few() {
        let mut shades = Shades::default();
        let (grey, red) = (Color::rgba(0, 0, 0, 41), Color::rgba(255, 0, 0, 41));
        for _ in 0..2 {
            let kept = shades.of(40, 24, grey, Scale::ONE);
            assert!(*kept == shade(40, 24, grey, Scale::ONE), "as made anew");
        }
        assert_eq!(shades.made.len(), 1, "made once");
        // Each thing they are made by is another look.
        let twice = Scale::new(2.0);
        for (width, depth, color, scale) in [
            (41, 24, grey, Scale::ONE),
            (40, 25, grey, Scale::ONE),
            (40, 24, red, Scale::ONE),
            (40, 24, grey, twice),
        ] {
            let kept = shades.of(width, depth, color, scale);
            assert!(
                *kept == shade(width, depth, color, scale),
                "{width} by {depth}"
            );
        }
        // The fifth let go of the rest.
        assert_eq!(shades.made.len(), 1, "kept");
        let kept = shades.of(40, 24, grey, twice);
        assert!(*kept == shade(40, 24, grey, twice), "made again");
    }

    #[test]
    fn shades_on_a_canvas_kept_to_either_edge_alone_are_painted_there_as_on_all_of_it_and_to_neither_are_not_made()
     {
        let looks = (Color::rgba(0, 0, 0, 41), 24);
        let window = (0, 0, 40, 100);
        let mut whole = Canvas::new(40, 100);
        paint_shades(
            &mut whole,
            &mut Shades::default(),
            window,
            (50.0, 100.0),
            looks,
            Scale::ONE,
        );
        for kept_to in [(10, 2, 20, 4), (10, 94, 20, 4)] {
            let mut kept = Canvas::new(40, 100);
            kept.clip_to(&[kept_to]);
            paint_shades(
                &mut kept,
                &mut Shades::default(),
                window,
                (50.0, 100.0),
                looks,
                Scale::ONE,
            );
            let (left, top, wide, tall) = kept_to;
            let (left, top) = (left.unsigned_abs(), top.unsigned_abs());
            let inside =
                |x: u32, y: u32| (left..left + wide).contains(&x) && (top..top + tall).contains(&y);
            for (y, x) in (0..100).flat_map(|y| (0..40).map(move |x| (y, x))) {
                let shaded = if inside(x, y) { whole.at(x, y) } else { 0 };
                assert_eq!(kept.at(x, y), shaded, "{x}, {y} kept to {kept_to:?}");
            }
            assert_ne!(kept.at(left + 5, top + 1), 0, "shaded there");
        }
        let (mut kept, mut shades) = (Canvas::new(40, 100), Shades::default());
        kept.clip_to(&[(10, 40, 20, 10)]);
        let scrolled = (50.0, 100.0);
        paint_shades(&mut kept, &mut shades, window, scrolled, looks, Scale::ONE);
        assert!(shades.made.is_empty(), "made");
    }

    #[test]
    fn a_point_beside_the_bar_is_before_its_thumb_on_it_or_after_it() {
        // A list 400 long in a window of 100, scrolled 150: its thumb from
        // 38 to 63.
        let looks = (400, 100);
        assert_eq!(on_bar(0.0, 150.0, looks), Some(OnBar::Before));
        assert_eq!(on_bar(37.9, 150.0, looks), Some(OnBar::Before));
        assert_eq!(on_bar(38.0, 150.0, looks), Some(OnBar::Thumb));
        assert_eq!(on_bar(62.9, 150.0, looks), Some(OnBar::Thumb));
        assert_eq!(on_bar(63.0, 150.0, looks), Some(OnBar::After));
        assert_eq!(on_bar(99.9, 150.0, looks), Some(OnBar::After));
        // Above or below the window, nothing; all of it shown, no bar.
        assert_eq!(on_bar(-0.1, 150.0, looks), None);
        assert_eq!(on_bar(100.0, 150.0, looks), None);
        assert_eq!(on_bar(50.0, 0.0, (100, 100)), None);
    }

    #[test]
    fn the_thumb_dragged_scrolls_the_list_as_far_and_no_further_than_its_ends() {
        // A list 400 long in a window of 100: its thumb 25 tall has 75 to
        // go, for 300 to scroll; a unit of the thumb is four of the list.
        let looks = (400, 100);
        assert!((dragged(0.0, 10.0, looks) - 40.0).abs() < 1e-9);
        assert!((dragged(100.0, -10.0, looks) - 60.0).abs() < 1e-9);
        assert!((dragged(0.0, 75.0, looks) - 300.0).abs() < 1e-9);
        // No further than its end, nor back past its top.
        assert!((dragged(0.0, 1000.0, looks) - 300.0).abs() < 1e-9);
        assert!(dragged(10.0, -1000.0, looks).abs() < 1e-9);
        // All of it shown: nowhere to go.
        assert!(dragged(0.0, 50.0, (50, 100)).abs() < 1e-9);
    }

    #[test]
    fn a_shade_is_a_glow_whole_at_the_middle_of_its_edge_and_gone_at_its_ends() {
        // 200 across and 24 deep, of half black (ADR 123's addendum).
        let color = Color::rgba(0, 0, 0, 128);
        for scale in [Scale::ONE, Scale::new(2.0)] {
            let (top, foot) = shade(200, 24, color, scale);
            let (wide, deep) = (top.width(), top.height());
            let alpha = |canvas: &Canvas, x: u32, y: u32| canvas.at(x, y) >> 24;
            // At the middle of its edge nearly all of the colour's own.
            let middle = alpha(&top, wide / 2, 0);
            assert!(middle >= 120, "{middle}");
            // At either end of its edge, nothing to speak of.
            let ends = (alpha(&top, 0, 0), alpha(&top, wide - 1, 0));
            assert!(ends.0 <= 16 && ends.1 <= 16, "{ends:?}");
            // Less with each row from the edge, down its middle, and with
            // each column from the middle, along its edge.
            let down: Vec<u32> = (0..deep).map(|y| alpha(&top, wide / 2, y)).collect();
            assert!(down.windows(2).all(|two| two[0] >= two[1]), "{down:?}");
            assert!(down[0] > down[down.len() - 1], "{down:?}");
            let along: Vec<u32> = (wide / 2..wide).map(|x| alpha(&top, x, 0)).collect();
            assert!(along.windows(2).all(|two| two[0] >= two[1]), "{along:?}");
            // The same at its left as at its right, and at the foot the top
            // upside down.
            for (x, y) in [(3, 0), (wide / 4, 2), (wide / 3, deep / 2)] {
                assert_eq!(top.at(x, y), top.at(wide - 1 - x, y), "{x},{y}");
                assert_eq!(foot.at(x, deep - 1 - y), top.at(x, y), "{x},{y}");
            }
        }
    }

    #[test]
    fn a_lists_bar_is_as_tall_as_what_is_shown_of_it_and_goes_down_as_it_scrolls() {
        // A list 400 long in a window of 100: a bar of a quarter of it, at
        // the top, half way, and at the foot as it is scrolled (ADR 123).
        assert_eq!(scrollbar(0.0, 400, 100), Some((0, 25)));
        assert_eq!(scrollbar(150.0, 400, 100), Some((38, 25)));
        assert_eq!(scrollbar(300.0, 400, 100), Some((75, 25)));
        // Never shorter than a press can take, nor longer than its window.
        assert_eq!(scrollbar(0.0, 10_000, 100), Some((0, 16)));
        assert_eq!(scrollbar(9_900.0, 10_000, 100), Some((84, 16)));
        assert_eq!(scrollbar(0.0, 101, 10), Some((0, 10)));
        // None where all of it is shown.
        assert_eq!(scrollbar(0.0, 100, 100), None);
        assert_eq!(scrollbar(0.0, 50, 100), None);
    }

    #[test]
    fn a_lists_shade_grows_with_how_far_it_is_scrolled_from_each_edge() {
        // A list 100 longer than its window, its shade 24 deep: none at the
        // top until it is scrolled, half at 12, whole from 24 (ADR 123).
        let (hidden, depth) = (100.0, 24.0);
        assert_eq!(shade_share(0.0, hidden, depth), (0.0, 1.0));
        assert_eq!(shade_share(12.0, hidden, depth), (0.5, 1.0));
        assert_eq!(shade_share(24.0, hidden, depth), (1.0, 1.0));
        assert_eq!(shade_share(50.0, hidden, depth), (1.0, 1.0));
        // At its foot the same, over the last 24.
        assert_eq!(shade_share(88.0, hidden, depth), (1.0, 0.5));
        assert_eq!(shade_share(100.0, hidden, depth), (1.0, 0.0));
        // Nothing hidden, none; a shade with no depth, none.
        assert_eq!(shade_share(0.0, 0.0, depth), (0.0, 0.0));
        assert_eq!(shade_share(12.0, hidden, 0.0), (0.0, 0.0));
    }
}
