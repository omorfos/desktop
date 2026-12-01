//! Where in a list that scrolls one is: the thin bar that says so, and how
//! much of the shade at each edge with more past it is shown (ADR 123).
//! "About", the card of the keys and the welcome card each work theirs out
//! with it, so that it is the same on the three.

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

#[cfg(test)]
mod tests {
    use super::*;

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
