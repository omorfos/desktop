//! The compositor's own tooltips: what the mark of a screen being captured
//! says, and all of a row of a card cut short (ADR 117, ADR 123's
//! addendum). Each is a `Tip`, painted once in the theme's `tooltip`, with
//! its glass and its shadow, so that every one of them looks and stays
//! alike.

use omorfos_config::{Part, States, Theme};
use omorfos_core::geometry::{Point as DomainPoint, Rect, Size as DomainSize};
use smithay::backend::renderer::{ImportAll, ImportMem, Renderer, Texture};
use smithay::utils::{Logical, Point, Rectangle, Size};

use crate::Scale;
use crate::compositor::{Element, Painted, View};
use crate::glass::{self, Pane};
use crate::paint::Text;
use crate::shadows::{Shades, Shadowing};

/// A tooltip of the compositor's own, as it is shown.
#[derive(Debug)]
pub(crate) struct Tip {
    /// What it says, a line each.
    pub(crate) says: Vec<String>,
    scale: Scale,
    theme: Theme,
    /// Where it is shown.
    pub(crate) area: Rect,
    /// What it is about and it, and what is between them, where the
    /// pointer keeps it (ADR 117).
    pub(crate) reach: Rectangle<i32, Logical>,
    pixels: Painted,
    shadow: Option<Shadowing>,
}

impl Tip {
    /// What `says` says, a line each, painted at `scale` as `theme` has a
    /// tooltip, where `place` puts it, given how large it is; kept while
    /// the pointer is on it, on `about`, or between them.
    pub(crate) fn new(
        (text, shades): (&mut Text, &mut Shades),
        (theme, scale): (&Theme, Scale),
        says: Vec<String>,
        (about, place): (
            Rectangle<i32, Logical>,
            impl FnOnce((u32, u32)) -> (i32, i32),
        ),
    ) -> Self {
        let canvas = omorfos_ui::tooltip(text, theme, &says, scale);
        let (width, height) = canvas.units();
        let (left, top) = place((width, height));
        let style = theme.style(Part::Tooltip, States::NONE);
        let area = (left, top, width, height);
        let shadow = shades.cast(&style, scale, area, None);
        let size = (width.cast_signed(), height.cast_signed());
        Self {
            says,
            scale,
            theme: theme.clone(),
            area: Rect::new(DomainPoint::new(left, top), DomainSize::new(width, height)),
            reach: about.merge(Rectangle::new((left, top).into(), size.into())),
            pixels: Painted::new(&canvas),
            shadow,
        }
    }

    /// Whether it says `says` at `scale` as `theme` has it, and so need not
    /// be painted again.
    pub(crate) fn same(&self, says: &[String], scale: Scale, theme: &Theme) -> bool {
        self.says == says && self.scale == scale && self.theme == *theme
    }

    /// Whether `point` keeps it: on it, on what it is about, or between.
    pub(crate) fn keeps(&self, point: Point<f64, Logical>) -> bool {
        self.reach.to_f64().contains(point)
    }

    /// It, and its glass, if the theme makes it glass, under what is in
    /// `elements` from `under` on, `key` telling its glass from others'.
    pub(crate) fn element<R>(
        &self,
        renderer: &mut R,
        view: View,
        key: &str,
        elements: &mut Vec<Element<R>>,
    ) -> Option<Pane>
    where
        R: Renderer + ImportAll + ImportMem,
        R::TextureId: Clone + Texture + Send + 'static,
    {
        let at = Point::<i32, Logical>::from((self.area.origin.x, self.area.origin.y));
        elements.extend(self.pixels.element(renderer, at.to_f64(), view, 1.0));
        let style = self.theme.style(Part::Tooltip, States::NONE);
        let size = Size::from((
            self.area.size.width.cast_signed(),
            self.area.size.height.cast_signed(),
        ));
        let place = (Rectangle::new(at, size), view);
        Pane::of(&style, place, (glass::key(&key), elements.len(), 0), 1.0)
    }

    /// Its shadow, if the theme gives it one.
    pub(crate) const fn shadow(&self) -> Option<&Shadowing> {
        self.shadow.as_ref()
    }
}

/// Where a tooltip `size` large about `row` stands, on the screen `within`:
/// under it, at its left, as far in as keeps it on the screen; over it
/// where there is no room under it.
pub(crate) fn beside(
    row: Rectangle<i32, Logical>,
    within: Rectangle<i32, Logical>,
    (width, height): (u32, u32),
) -> (i32, i32) {
    let (width, height) = (width.cast_signed(), height.cast_signed());
    let right = within.loc.x + within.size.w - width;
    let left = row.loc.x.min(right).max(within.loc.x);
    let under = row.loc.y + row.size.h + 4;
    let foot = within.loc.y + within.size.h;
    let top = if under + height <= foot {
        under
    } else {
        row.loc.y - 4 - height
    };
    (left, top)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tooltip_stands_under_its_row_at_its_left_and_keeps_on_the_screen() {
        let screen = Rectangle::new((100, 0).into(), (640, 480).into());
        let row = |x, y| Rectangle::new((x, y).into(), (300, 20).into());
        // Under it, 4 down, at its left.
        assert_eq!(beside(row(150, 100), screen, (200, 40)), (150, 124));
        // As far in as keeps it on the screen, at either side.
        assert_eq!(beside(row(600, 100), screen, (200, 40)), (540, 124));
        assert_eq!(beside(row(50, 100), screen, (200, 40)), (100, 124));
        // Over it where there is no room under it; just room, under.
        assert_eq!(beside(row(150, 450), screen, (200, 40)), (150, 406));
        assert_eq!(beside(row(150, 416), screen, (200, 40)), (150, 440));
    }
}
