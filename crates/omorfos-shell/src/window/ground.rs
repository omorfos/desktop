//! What a window of omorfos's own stands on (ADR 138, DESIGN.md, "Glass"):
//! the glass of its titlebar, which the compositor draws, so that the two
//! are one sheet, with focus or without, and what is behind
//! it blurred as far; or that glass solid, where nothing behind it is
//! blurred, as nothing is ever seen through and not blurred.

use omorfos_config::{Color, Part, State, States, Theme};

/// What a window stands on, as it is now: whether it has focus, and
/// whether what is behind it is blurred.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Ground {
    /// Whether the window is the one with focus, as the compositor says it
    /// is (`activated`), as its titlebar is drawn by: its titlebar's glass
    /// with focus, or without. The keyboard may be elsewhere meanwhile, as
    /// in the launcher.
    pub focused: bool,
    /// Whether what is behind the window is blurred: the compositor said a
    /// program may have blur, and was asked for it behind the whole window.
    /// Without, the glass is solid.
    pub blurred: bool,
}

impl Ground {
    /// The colour the window's ground is painted in under `theme`: its
    /// titlebar's, as the theme has it with focus or without, as it is
    /// where blurred, and with nothing of it seen through where not.
    #[must_use]
    pub fn color(self, theme: &Theme) -> Color {
        let states = States::NONE.when(State::Focused, self.focused);
        let glass = theme.style(Part::Titlebar, states).ground();
        if self.blurred {
            glass
        } else {
            Color {
                alpha: u8::MAX,
                ..glass
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omorfos_config::{Accent, Scheme};

    #[test]
    fn a_window_stands_on_its_titlebars_glass_with_focus_or_without() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            let theme = Theme::parse_in("", scheme, Accent::Cyan).unwrap();
            let titlebar = |states| theme.style(Part::Titlebar, states).background;
            let focused = States::NONE.with(State::Focused);
            for (ground, glass) in [(true, titlebar(focused)), (false, titlebar(States::NONE))] {
                let ground = Ground {
                    focused: ground,
                    blurred: true,
                };
                assert_eq!(ground.color(&theme), glass, "{scheme:?}");
                assert!(glass.alpha < u8::MAX, "seen through, {scheme:?}");
            }
        }
    }

    #[test]
    fn where_nothing_behind_it_is_blurred_its_ground_is_its_titlebars_glass_solid() {
        let theme = Theme::default();
        for focused in [true, false] {
            let states = States::NONE.when(State::Focused, focused);
            let glass = theme.style(Part::Titlebar, states).background;
            let ground = Ground {
                focused,
                blurred: false,
            };
            let solid = Color {
                alpha: u8::MAX,
                ..glass
            };
            assert_eq!(ground.color(&theme), solid);
        }
    }

    #[test]
    fn a_theme_that_changes_the_titlebar_changes_the_ground_with_it() {
        let red = "window:focus-within > titlebar { background: rgba(255, 0, 0, 0.5); }";
        let theme = Theme::parse(red).unwrap();
        let ground = Ground {
            focused: true,
            blurred: true,
        };
        assert_eq!(ground.color(&theme), Color::rgba(255, 0, 0, 128));
    }
}
