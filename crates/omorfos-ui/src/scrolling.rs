//! Where in a list that scrolls one is: the thin bar that says so, and how
//! much of the shade at each edge with more past it is shown (ADR 123).
//! "About", the card of the keys and the welcome card each work theirs out
//! with it, so that it is the same on the three, and paint its shades
//! with it.

use omorfos_config::Color;

use crate::{Canvas, Scale};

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

#[cfg(test)]
mod tests {
    use omorfos_config::Color;

    use super::*;
    use crate::Scale;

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
