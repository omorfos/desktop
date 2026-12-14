//! The shape the pointer takes over a part, by the desktop's rules
//! (DESIGN.md, "The pointer"): the text beam over a field that takes
//! typing; the arrow over everything that is pressed or pointed at, as a
//! button, a chip, a row, a heading, an entry of a sidebar or a menu and a
//! graph; the hand only over a link; the arrows of resizing where
//! something is dragged to change its size; and the closed hand while
//! something is dragged. Pressing does not change it.
//!
//! Each widget says the shape over it, beside what a point falls on, so
//! that a program built on them has the rule without remembering it: it
//! asks the widget the pointer is over, and its window has the pointer take
//! that shape whenever it changes.

/// The shape the pointer takes over a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pointing {
    /// The arrow: over what is pressed or pointed at, and over nothing.
    #[default]
    Arrow,
    /// The text beam: over a field that takes typing.
    Text,
    /// The hand: over a link, and nothing else.
    Hand,
    /// The arrows left and right: where something is dragged to change its
    /// width, as a column's edge.
    ResizeAcross,
    /// The arrows up and down: where something is dragged to change its
    /// height.
    ResizeDown,
    /// The closed hand: while something is dragged.
    Grabbing,
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{chart, chips, field, menu, sidebar, table};

    #[test]
    fn a_field_takes_the_text_beam_and_what_is_pressed_or_pointed_at_the_arrow() {
        assert_eq!(field::POINTING, Pointing::Text);
        for (widget, pointing) in [
            ("a button", crate::button::POINTING),
            ("a chip", chips::POINTING),
            ("a table's row or heading", table::POINTING),
            ("a graph", chart::POINTING),
            ("an entry of a sidebar", sidebar::POINTING),
            ("a row of a menu", menu::POINTING),
        ] {
            assert_eq!(pointing, Pointing::Arrow, "{widget}");
        }
        assert_eq!(Pointing::default(), Pointing::Arrow, "over nothing");
    }
}
