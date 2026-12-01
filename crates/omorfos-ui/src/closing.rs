//! The button that closes a card: a titlebar's bead, its cross always
//! shown, in the card's top corner on the side a titlebar's buttons stand
//! (ADR 123). "About", the card of the keys and the welcome card each
//! place and draw theirs with it, so that it is the same on the three.

use omorfos_config::{ButtonSide, Color, Style};

use crate::{Area, Canvas};

/// Where the button that closes a card `width` across stands on it, as
/// `style` places it from its top corner on `side`: the box a press takes,
/// the bead and its margin round it, from the very corner; and the bead in
/// it. Its margin is mirrored at the right, as a titlebar's is, so that
/// what is towards the corner at the left is towards it there too.
#[must_use]
pub fn place(style: &Style, width: u32, side: ButtonSide) -> (Area, Area) {
    let mut margin = style.margin;
    if side == ButtonSide::Right {
        (margin.left, margin.right) = (margin.right, margin.left);
    }
    let bead = style.min_width;
    let wide = margin
        .left
        .saturating_add(bead)
        .saturating_add(margin.right);
    let tall = margin
        .top
        .saturating_add(bead)
        .saturating_add(margin.bottom);
    let left = match side {
        ButtonSide::Left => 0,
        ButtonSide::Right => width.saturating_sub(wide),
    };
    let pressed = (left.cast_signed(), 0, wide, tall);
    let at = left.saturating_add(margin.left).cast_signed();
    (pressed, (at, margin.top.cast_signed(), bead, bead))
}

/// Draws the bead on `canvas` at `bead` as `style` has it: its box, with
/// its outline where the keyboard is on it, and its cross in its colour.
pub fn paint(canvas: &mut Canvas, style: &Style, bead: Area) {
    canvas.draw_box(bead, style);
    cross(canvas, bead, style.color);
}

/// Draws a cross in the middle of `area`, in `ink`, as a titlebar's button
/// that closes has it: three eighths as large as the area, so that even
/// its ends keep clear of a round button's edge, drawn as Lucide draws its
/// `x`, in lines a twelfth as thick as the area is wide, with round ends,
/// smooth at any scale.
pub fn cross(canvas: &mut Canvas, (left, top, width, height): Area, ink: Color) {
    let whole = f64::from(width.min(height));
    let size = whole * 3.0 / 8.0;
    let x = f64::from(left) + (f64::from(width) - size) / 2.0;
    let y = f64::from(top) + (f64::from(height) - size) / 2.0;
    let thick = whole / 12.0;
    canvas.draw_stroke(&[(x, y), (x + size, y + size)], thick, ink, 1.0);
    canvas.draw_stroke(&[(x + size, y), (x, y + size)], thick, ink, 1.0);
}

#[cfg(test)]
mod tests {
    use omorfos_config::{Edges, Part, States, Theme};

    use super::*;

    /// The bead of the built-in theme.
    fn built_in() -> Style {
        Theme::default().style(Part::AboutClose, States::NONE)
    }

    #[test]
    fn the_bead_stands_twelve_in_from_the_corner_in_a_box_of_thirty_two_to_press() {
        let (pressed, bead) = place(&built_in(), 400, ButtonSide::Left);
        assert_eq!(pressed, (0, 0, 32, 32));
        assert_eq!(bead, (12, 12, 16, 16));
        // At the right, mirrored: the box in the very corner, and the bead
        // 12 in from it there too.
        let (pressed, bead) = place(&built_in(), 400, ButtonSide::Right);
        assert_eq!(pressed, (400 - 32, 0, 32, 32));
        assert_eq!(bead, (400 - 12 - 16, 12, 16, 16));
    }

    #[test]
    fn a_margin_of_its_own_places_it_and_sizes_the_box_a_press_takes() {
        let style = Style {
            min_width: 20,
            margin: Edges {
                top: 3,
                right: 5,
                bottom: 7,
                left: 9,
            },
            ..built_in()
        };
        let (pressed, bead) = place(&style, 100, ButtonSide::Left);
        assert_eq!((pressed, bead), ((0, 0, 34, 30), (9, 3, 20, 20)));
        let (pressed, bead) = place(&style, 100, ButtonSide::Right);
        assert_eq!((pressed, bead), ((66, 0, 34, 30), (71, 3, 20, 20)));
    }

    #[test]
    fn the_bead_is_drawn_in_its_colour_with_its_cross_through_the_middle() {
        let style = built_in();
        let mut canvas = Canvas::new(32, 32);
        let (_, at) = place(&style, 32, ButtonSide::Left);
        paint(&mut canvas, &style, at);
        let argb =
            |color: Color| u32::from_be_bytes([color.alpha, color.red, color.green, color.blue]);
        // The cross in the middle, the bead beside it, nothing outside it.
        assert_eq!(canvas.at(20, 20), argb(style.color), "the cross");
        assert_eq!(canvas.at(20, 14), argb(style.background), "the bead");
        assert_eq!(canvas.at(4, 4), 0, "beside it");
    }
}
