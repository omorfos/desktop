//! The two schemes the built-in theme comes in, and the accents it picks
//! things out with, as the design language has them (DESIGN.md, "Colour").
//!
//! Each is a few variables laid over the built-in theme's own, so that a
//! theme of the user's, laid over both, still has the last word.

use serde::Deserialize;

use crate::Color;

/// The variables of the light scheme, which replace the dark ones the
/// built-in theme is written with.
const LIGHT: &str = include_str!("light.css");

/// Whether the desktop is dark or light.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum Scheme {
    /// Light writing on navy.
    #[default]
    Dark,
    /// Dark writing on a warm cream.
    Light,
}

/// Whether the desktop is dark or light, as `appearance.scheme` chooses: one
/// of them, or whichever the time of day says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[serde(rename_all = "snake_case")]
pub enum SchemeChoice {
    /// Always dark.
    #[default]
    Dark,
    /// Always light.
    Light,
    /// Light from sunrise to sunset where `appearance.location` says, or
    /// between the hours of `appearance.day`, and dark the rest of the time.
    Auto,
}

/// The one colour that says what has focus and what will happen.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(try_from = "String")]
pub enum Accent {
    /// The brand's own.
    #[default]
    Cyan,
    /// Blue.
    Blue,
    /// Teal.
    Teal,
    /// Purple.
    Purple,
    /// Pink.
    Pink,
    /// Orange.
    Orange,
    /// Any colour, the same in either scheme.
    Own(Color),
}

/// The accents that come with omorfos, by the names they are written as.
pub(crate) const ACCENTS: [(&str, Accent); 6] = [
    ("cyan", Accent::Cyan),
    ("blue", Accent::Blue),
    ("teal", Accent::Teal),
    ("purple", Accent::Purple),
    ("pink", Accent::Pink),
    ("orange", Accent::Orange),
];

impl Accent {
    /// The colour it is in `scheme`. Each that comes with omorfos has one
    /// for each, as a colour that is clear on navy is too pale on cream.
    #[must_use]
    pub const fn color(self, scheme: Scheme) -> Color {
        let (dark, light) = match self {
            Self::Cyan => (Color::rgb(0x22, 0xd3, 0xee), Color::rgb(0x0e, 0x74, 0x90)),
            Self::Blue => (Color::rgb(0x5b, 0x9c, 0xf5), Color::rgb(0x25, 0x63, 0xd9)),
            Self::Teal => (Color::rgb(0x4f, 0xc3, 0xb5), Color::rgb(0x0f, 0x76, 0x6e)),
            Self::Purple => (Color::rgb(0xa7, 0x8b, 0xfa), Color::rgb(0x6d, 0x3f, 0xd4)),
            Self::Pink => (Color::rgb(0xf2, 0x7f, 0xb0), Color::rgb(0xc0, 0x2a, 0x72)),
            Self::Orange => (Color::rgb(0xf2, 0x9b, 0x5c), Color::rgb(0xb8, 0x4a, 0x0e)),
            Self::Own(color) => (color, color),
        };
        match scheme {
            Scheme::Dark => dark,
            Scheme::Light => light,
        }
    }

    /// It, where it is seen in `scheme` against what it is drawn on (the
    /// scheme's background, its surface, and its thick glass at its worst)
    /// at the 3 to 1 the ring round what the keyboard is on, a lit row and
    /// a sign that is on need (WCAG 1.4.11); or what to tell the user of
    /// one that is not, which is used all the same, as it is theirs to
    /// choose. Each that comes with omorfos is seen in both.
    ///
    /// # Errors
    ///
    /// What is wrong, written for the user, where it is not seen.
    pub fn seen_in(self, scheme: Scheme) -> Result<Self, String> {
        let name = match scheme {
            Scheme::Dark => "dark",
            Scheme::Light => "light",
        };
        let color = self.color(scheme);
        let least = grounds(scheme)
            .into_iter()
            .map(|ground| color.contrast(ground))
            .fold(f64::INFINITY, f64::min);
        if least >= 3.0 {
            return Ok(self);
        }
        Err(format!(
            "the accent `#{:02x}{:02x}{:02x}` may be hard to see in the {name} scheme: the \
             ring round what the keyboard is on, and the row lit, may not show; it is used as \
             you asked",
            color.red, color.green, color.blue
        ))
    }

    /// The colour of what is written on it in `scheme`: the scheme's own
    /// for each that comes with omorfos, which is made to be read on them;
    /// and for any other, whichever of that and the scheme's text stands
    /// out from it more, or, where neither is read on it at 4.5 to 1, as
    /// on a middling grey, black or white, one of which always is.
    #[must_use]
    pub fn on(self, scheme: Scheme) -> Color {
        let (on, text) = match scheme {
            Scheme::Dark => (Color::rgb(0x0c, 0x12, 0x26), Color::rgb(0xe6, 0xea, 0xf5)),
            Scheme::Light => (Color::rgb(0xff, 0xfd, 0xf4), Color::rgb(0x0c, 0x12, 0x26)),
        };
        let Self::Own(color) = self else {
            return on;
        };
        let clearer = |one: Color, other: Color| {
            if color.contrast(other) > color.contrast(one) {
                other
            } else {
                one
            }
        };
        let scheme_own = clearer(on, text);
        if color.contrast(scheme_own) >= 4.5 {
            scheme_own
        } else {
            clearer(Color::rgb(0, 0, 0), Color::rgb(255, 255, 255))
        }
    }
}

impl TryFrom<String> for Accent {
    type Error = String;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        let named = ACCENTS.iter().find(|(name, _)| *name == text);
        if let Some((_, accent)) = named {
            return Ok(*accent);
        }
        let color = text.parse::<Color>().ok();
        let color = color.filter(|color| color.alpha == u8::MAX);
        color.map(Self::Own).ok_or_else(|| {
            format!(
                "invalid accent `{text}`: expected cyan, blue, teal, purple, pink or orange, \
                 or a colour that cannot be seen through, such as `#3584e4`"
            )
        })
    }
}

/// What an accent is drawn on in `scheme`: its background, its surface,
/// and its thick glass over the worst that can be behind it, a white window
/// in the dark scheme and a black one in the light. The theme's tests hold
/// these to the theme's own variables.
pub(crate) const fn grounds(scheme: Scheme) -> [Color; 3] {
    match scheme {
        Scheme::Dark => [
            Color::rgb(0x0c, 0x12, 0x26),
            Color::rgb(0x14, 0x1c, 0x38),
            Color::rgb(0x39, 0x40, 0x57),
        ],
        Scheme::Light => [
            Color::rgb(0xfc, 0xf7, 0xe3),
            Color::rgb(0xff, 0xfd, 0xf4),
            Color::rgb(0xe3, 0xe1, 0xd9),
        ],
    }
}

/// What `scheme` and `accent` lay over the built-in theme: the variables
/// of the scheme, and the accent, what is written on it, and an eighth of
/// it, a little less, to stand behind what is written in it: faint enough
/// that a ring of the accent round it stands at 3 to 1 against it with
/// every accent that comes with omorfos, in both schemes (ADR 123); and the
/// accent raised, as a button filled with it is under the pointer: a fifth
/// of the way to white, or to black where what is written on it is light,
/// so that what is written on it reads the better for it. The tint laid on
/// the surface, solid, `--accent-tint-solid`, is worked out from these
/// and the theme's surface as the theme is read (ADR 138).
pub(crate) fn sheet(scheme: Scheme, accent: Accent) -> String {
    let hex = |color: Color| format!("#{:02x}{:02x}{:02x}", color.red, color.green, color.blue);
    let colors = match scheme {
        Scheme::Dark => "",
        Scheme::Light => LIGHT,
    };
    let color = accent.color(scheme);
    let tint = format!("rgba({}, {}, {}, 0.12)", color.red, color.green, color.blue);
    let on = accent.on(scheme);
    let (white, black) = (Color::rgb(255, 255, 255), Color::rgb(0, 0, 0));
    let away = if on.contrast(white) > on.contrast(black) {
        white
    } else {
        black
    };
    let mix = |one: u8, other: u8| {
        let mixed = (u16::from(one) * 4 + u16::from(other)) / 5;
        u8::try_from(mixed).unwrap_or(u8::MAX)
    };
    let raised = Color::rgb(
        mix(color.red, away.red),
        mix(color.green, away.green),
        mix(color.blue, away.blue),
    );
    format!(
        "{colors}\n:root {{ --accent: {}; --on-accent: {}; --accent-tint: {tint}; \
         --accent-raised: {}; }}\n",
        hex(color),
        hex(on),
        hex(raised),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn accent(text: &str) -> Result<Accent, String> {
        Accent::try_from(text.to_owned())
    }

    #[test]
    fn an_accent_is_one_that_comes_with_omorfos_or_any_solid_colour() {
        assert_eq!(accent("cyan"), Ok(Accent::Cyan));
        assert_eq!(accent("orange"), Ok(Accent::Orange));
        assert_eq!(
            accent("#3584e4"),
            Ok(Accent::Own(Color::rgb(0x35, 0x84, 0xe4)))
        );
        for wrong in ["Cyan", "green", "#3584e480", "3584e4", ""] {
            let message = accent(wrong).unwrap_err();
            assert!(message.contains(&format!("`{wrong}`")), "{message}");
            assert!(message.contains("purple"), "{message}");
        }
    }

    #[test]
    fn each_accent_is_deeper_in_the_light_scheme_and_a_colour_of_ones_own_is_not() {
        for (name, accent) in ACCENTS {
            let (dark, light) = (accent.color(Scheme::Dark), accent.color(Scheme::Light));
            let navy = Color::rgb(0x0c, 0x12, 0x26);
            assert!(
                dark.contrast(navy) > light.contrast(navy),
                "{name} is paler on navy than on cream"
            );
        }
        let own = Accent::Own(Color::rgb(1, 2, 3));
        assert_eq!(own.color(Scheme::Dark), Color::rgb(1, 2, 3));
        assert_eq!(own.color(Scheme::Light), Color::rgb(1, 2, 3));
    }

    #[test]
    fn what_is_written_on_an_accent_of_ones_own_is_whichever_stands_out_more() {
        let (navy, cream) = (Color::rgb(0x0c, 0x12, 0x26), Color::rgb(0xff, 0xfd, 0xf4));
        let pale = Accent::Own(Color::rgb(0xf0, 0xe0, 0x90));
        let deep = Accent::Own(Color::rgb(0x40, 0x10, 0x60));
        assert_eq!(pale.on(Scheme::Dark), navy);
        assert_eq!(pale.on(Scheme::Light), navy);
        assert_eq!(deep.on(Scheme::Dark), Color::rgb(0xe6, 0xea, 0xf5));
        assert_eq!(deep.on(Scheme::Light), cream);
        // The ones that come with omorfos have the scheme's own.
        assert_eq!(Accent::Blue.on(Scheme::Dark), navy);
        assert_eq!(Accent::Blue.on(Scheme::Light), cream);
    }

    #[test]
    fn an_accent_is_said_to_be_hard_to_see_where_it_is_not_seen_against_what_it_is_on() {
        for scheme in [Scheme::Dark, Scheme::Light] {
            for (name, accent) in ACCENTS {
                assert_eq!(accent.seen_in(scheme), Ok(accent), "{name} in {scheme:?}");
            }
        }
        // A middling grey is seen on cream, and on navy's solid colours, but
        // not over the dark scheme's glass with a white window behind it,
        // where a sign that is on is drawn in it.
        let grey = Accent::Own(Color::rgb(0x77, 0x77, 0x77));
        assert_eq!(grey.seen_in(Scheme::Light), Ok(grey));
        let message = grey.seen_in(Scheme::Dark).unwrap_err();
        assert!(message.contains("dark scheme"), "{message}");
        // The scheme's own surface, and the brand's yellow on cream: not
        // seen, and said so (finding 2 of the review of 26 November).
        let unseen = [
            (Scheme::Dark, "#141c38", Color::rgb(0x14, 0x1c, 0x38)),
            (Scheme::Light, "#fffdf4", Color::rgb(0xff, 0xfd, 0xf4)),
            (Scheme::Light, "#fde047", Color::rgb(0xfd, 0xe0, 0x47)),
        ];
        for (scheme, hex, color) in unseen {
            let message = Accent::Own(color).seen_in(scheme).unwrap_err();
            assert!(message.contains(&format!("`{hex}`")), "{message}");
            // In words a person reads, without the measure (ADR 118).
            assert!(!message.contains(" to 1"), "{message}");
            assert!(message.contains("used as you asked"), "{message}");
        }
        let yellow = Accent::Own(Color::rgb(0xfd, 0xe0, 0x47));
        assert_eq!(yellow.seen_in(Scheme::Dark), Ok(yellow));
        let light = Accent::Own(Color::rgb(0xff, 0xfd, 0xf4)).seen_in(Scheme::Light);
        assert!(light.unwrap_err().contains("light scheme"));
        let dark = Accent::Own(Color::rgb(0x14, 0x1c, 0x38)).seen_in(Scheme::Dark);
        assert!(dark.unwrap_err().contains("dark scheme"));
    }

    #[test]
    fn what_is_written_on_an_accent_where_neither_of_the_schemes_reaches_it_is_black_or_white() {
        // Grey: the scheme's light text and its navy are both under 4.5
        // to 1 on it (finding 2 of the review of 26 November 2026).
        let grey = Accent::Own(Color::rgb(0x77, 0x77, 0x77));
        for scheme in [Scheme::Dark, Scheme::Light] {
            let on = grey.on(scheme);
            assert_eq!(on, Color::rgb(0, 0, 0), "{scheme:?}");
            assert!(on.contrast(grey.color(scheme)) >= 4.5, "{scheme:?}");
        }
        // A blue a little darker, on which white is the one that reads.
        let blue = Accent::Own(Color::rgb(0x50, 0x70, 0xa0));
        assert_eq!(blue.on(Scheme::Dark), Color::rgb(255, 255, 255));
        assert!(Color::rgb(255, 255, 255).contrast(Color::rgb(0x50, 0x70, 0xa0)) >= 4.5);
    }

    #[test]
    fn the_light_scheme_lays_its_colours_and_the_accent_over_the_theme() {
        let dark = sheet(Scheme::Dark, Accent::Cyan);
        assert!(!dark.contains("--background"), "{dark}");
        assert!(
            dark.contains(
                "--accent: #22d3ee; --on-accent: #0c1226; --accent-tint: rgba(34, 211, 238, 0.12);"
            ),
            "{dark}"
        );
        let light = sheet(Scheme::Light, Accent::Own(Color::rgb(0xab, 0xcd, 0xef)));
        assert!(light.contains("--background: #fcf7e3;"), "{light}");
        assert!(light.contains("--accent: #abcdef;"), "{light}");
        assert!(
            light.contains("--accent-tint: rgba(171, 205, 239, 0.12);"),
            "{light}"
        );
    }
}
