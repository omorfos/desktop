//! The signs the window draws beside its words (DESIGN.md, Icons): Lucide's
//! `search` before what the search says, its `pause` before Hold, its
//! `menu` before View, its `rows-3`, `grid-2x2` and `table` before the View
//! menu's rows and `check` at the end of the one chosen, and its
//! `panel-left-close` or `panel-left-open` alone on the button that folds
//! the sidebar, drawn as `omorfos-icons` draws every sign of the interface,
//! at the size a sign is shown, in the colour of the words beside it.

use omorfos_config::Color;
use omorfos_icons::{Icons, Sign};
use omorfos_ui::{Canvas, Scale};

/// How large a sign is, square, in units of layout (DESIGN.md).
pub(super) const SIGN: u32 = 16;

/// Draws `sign` from `icons` on `canvas` at `scale`, with its top left at
/// `(left, top)`, in `color`.
pub(super) fn draw(
    (icons, canvas): (&mut Icons, &mut Canvas),
    sign: Sign,
    (left, top): (i32, i32),
    (color, scale): (Color, Scale),
) {
    let pixels = scale.pixels(SIGN.cast_signed()).unsigned_abs();
    let drawn = icons.sign(sign, pixels, color).into_iter();
    drawn.for_each(|image| canvas.draw_image((left, top, SIGN, SIGN), image));
}
