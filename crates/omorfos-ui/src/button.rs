//! A button: its words in the middle of a box drawn as the theme says of
//! the part it is, in the states it is in. A question, the boxes that ask,
//! the lock screen, the welcome card and a notification all draw theirs
//! with it, each as its own part, so that a button is laid out alike
//! wherever it is.

use omorfos_config::{Font, Part, States, Style, Theme};

use crate::{Area, Canvas, Text};

/// The shape the pointer takes over a button: the arrow, pressing or not
/// (DESIGN.md, "The pointer").
pub const POINTING: crate::Pointing = crate::Pointing::Arrow;

/// How large a button saying `label` is, drawn as `part`: as wide as its
/// words and the theme's padding either side, held to its `min-width` and
/// `max-width`, and as tall as [`button_tall`] says.
#[must_use]
pub fn button_size(text: &mut Text, (theme, part): (&Theme, Part), label: &str) -> (u32, u32) {
    let style = theme.style(part, States::NONE);
    let font = theme.font(part, States::NONE);
    let wide = text
        .measure(label, font)
        .saturating_add(style.inset().across());
    (style.fit(wide), button_tall(theme, part))
}

/// How tall a button drawn as `part` is: as tall as the theme's `height`,
/// or as a line of its words with its padding and border where that is
/// taller, in whichever of its states, and of those of the part it is on
/// ([`Part::HOLDER_STATES`]), writes them largest; so that larger text
/// makes it taller rather than being cut, and nothing moves as its look
/// changes (ADR 136).
#[must_use]
pub fn button_tall(theme: &Theme, part: Part) -> u32 {
    let holders = 0..1_u8 << Part::HOLDER_STATES.len();
    let holders = holders.map(|bits| {
        let held = Part::HOLDER_STATES.iter().enumerate();
        held.fold(States::NONE, |holder, (bit, state)| {
            holder.when(*state, bits >> bit & 1 != 0)
        })
    });
    let tall_in = |holder: States| {
        theme.most(|states| {
            let style = theme.style_in(part, states, holder);
            let line = theme.font_in(part, states, holder).line();
            style.height.max(line.saturating_add(style.inset().down()))
        })
    };
    holders.map(tall_in).fold(0, u32::max)
}

/// How a button drawn as `part` looks in `states`: the part's style and
/// font in them. Whatever has the keyboard is
/// [`omorfos_config::State::Focused`], which the theme rings; the one that
/// goes on is [`omorfos_config::State::Active`].
#[must_use]
pub fn button_look(theme: &Theme, part: Part, states: States) -> (Style, &Font) {
    (theme.style(part, states), theme.font(part, states))
}

/// Draws a button saying `label` over `area`, as `look` says, its words in
/// the middle.
pub fn button(
    canvas: &mut Canvas,
    text: &mut Text,
    (style, font): (&Style, &Font),
    (label, area): (&str, Area),
) {
    canvas.draw_box(area, style);
    text.draw_centered(canvas, label, area, style.color, font);
}

#[cfg(test)]
mod tests {
    use omorfos_config::State;

    use super::*;
    use crate::Scale;

    #[test]
    fn a_button_is_as_wide_as_its_words_and_padding_and_as_tall_as_the_theme_says_at_least() {
        let theme = Theme::default();
        let mut text = Text::new();
        let style = theme.style(Part::QuestionButton, States::NONE);
        let font = theme.font(Part::QuestionButton, States::NONE);
        let (wide, tall) = button_size(&mut text, (&theme, Part::QuestionButton), "Shut down");
        assert_eq!(
            wide,
            text.measure("Shut down", font) + style.inset().across()
        );
        assert_eq!(tall, style.height);
        assert!(tall > 0 && style.inset().across() > 0, "the theme sizes it");
        let asked = (&theme, Part::QuestionButton);
        let (longer, _) = button_size(&mut text, asked, "Shut down the machine now");
        assert!(longer > wide);
        // A theme can hold it to a narrowest.
        let narrowest = Theme::parse("dialog.question > button { min-width: 300px; }").unwrap();
        let asked = (&narrowest, Part::QuestionButton);
        assert_eq!(button_size(&mut text, asked, "OK").0, 300);
        // Each drawn as its own part: the password box's is not held to
        // the question's.
        let own = (&narrowest, Part::PasswordButton);
        let ok = text.measure("OK", font) + style.inset().across();
        assert_eq!(button_size(&mut text, own, "OK").0, ok);
    }

    #[test]
    fn a_button_is_as_tall_as_its_words_in_whichever_state_writes_them_largest() {
        // At 30pt a line is 50 units, over the 36 the built-in theme says:
        // the button grows to its words, and its padding, rather than cut
        // them (ADR 136).
        let mut text = Text::new();
        let tall = |css: &str, part: Part| {
            let theme = Theme::parse(css).unwrap();
            let (_, sized) = button_size(&mut Text::new(), (&theme, part), "Shut down");
            assert_eq!(sized, button_tall(&theme, part), "{css}");
            sized
        };
        let built_in = Theme::default()
            .style(Part::QuestionButton, States::NONE)
            .height;
        assert_eq!(tall("", Part::QuestionButton), built_in);
        let large = "dialog.question > button { font-size: 30pt }";
        assert_eq!(tall(large, Part::QuestionButton), 50);
        let padded = "dialog.question > button { font-size: 30pt; padding: 4px 12px; border: 1px solid #fff }";
        assert_eq!(tall(padded, Part::QuestionButton), 50 + 8 + 2);
        // Larger only with the keyboard on it, or under the pointer: as tall
        // in every state, so that nothing moves as it changes.
        let focused = "lock > dialog > button:focus { font-size: 30pt }";
        assert_eq!(tall(focused, Part::LockButton), 50);
        let hovered = "notification > button:hover { font-size: 30pt }";
        assert_eq!(tall(hovered, Part::NotificationButton), 50);
        // Or only while the notification it is on is under the pointer.
        let held = "notification:hover > button { font-size: 30pt }";
        assert_eq!(tall(held, Part::NotificationButton), 50);
        // A theme's taller height still holds.
        let theme = Theme::parse("dialog.question > button { height: 64px }").unwrap();
        let asked = (&theme, Part::QuestionButton);
        assert_eq!(button_size(&mut text, asked, "OK").1, 64);
    }

    #[test]
    fn a_button_is_its_box_with_its_words_in_the_middle_and_the_ring_where_it_has_the_keyboard() {
        let theme = Theme::default();
        let mut text = Text::new();
        let draw = |states: States, text: &mut Text| {
            let mut canvas = Canvas::scaled(160, 60, Scale::ONE);
            let (style, font) = button_look(&theme, Part::QuestionButton, states);
            button(
                &mut canvas,
                text,
                (&style, font),
                ("Cancel", (20, 12, 120, 36)),
            );
            canvas
        };
        let plain = draw(States::NONE, &mut text);
        let focused = draw(States::NONE.with(State::Focused), &mut text);
        let background = plain.at(25, 30);
        assert_ne!(background, 0, "its box");
        // Its words in the middle, none at its ends.
        let inked = |canvas: &Canvas, columns: std::ops::Range<u32>| {
            columns
                .flat_map(|x| (14..46).map(move |y| (x, y)))
                .filter(|(x, y)| canvas.at(*x, *y) != background)
                .count()
        };
        assert!(inked(&plain, 60..100) > 20, "words in the middle");
        assert_eq!(inked(&plain, 24..34), 0, "room at its start");
        // The ring, outside the box, only where it has the keyboard.
        assert_eq!(plain.at(17, 30), 0);
        assert_ne!(focused.at(17, 30), 0, "ringed");
        // As the part it is drawn as looks.
        let theme = Theme::parse("notification > button { background: #f00 }").unwrap();
        let (style, _) = button_look(&theme, Part::NotificationButton, States::NONE);
        assert_eq!(style.background, omorfos_config::Color::rgb(255, 0, 0));
        let (question, _) = button_look(&theme, Part::QuestionButton, States::NONE);
        assert_ne!(question.background, style.background);
    }
}
