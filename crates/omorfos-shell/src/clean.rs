//! Cleaning untrusted text from polkit, PAM and GnuPG before it is shown,
//! by the boxes that ask for a secret and by the lock screen.
//!
//! Anything of Unicode's general categories `Cc` (control) and `Cf`
//! (format, such as right-to-left overrides like U+202E) is stripped so
//! that nothing outside the compositor can hide or reorder what is asked
//! (ADR 119).

/// Inclusive code point ranges of Unicode 16.0 General Category `Cf` (Format).
const FORMAT: &[(u32, u32)] = &[
    (0x00AD, 0x00AD),
    (0x0600, 0x0605),
    (0x061C, 0x061C),
    (0x06DD, 0x06DD),
    (0x070F, 0x070F),
    (0x0890, 0x0891),
    (0x08E2, 0x08E2),
    (0x180E, 0x180E),
    (0x200B, 0x200F),
    (0x202A, 0x202E),
    (0x2060, 0x2064),
    (0x2066, 0x206F),
    (0xFEFF, 0xFEFF),
    (0xFFF9, 0xFFFB),
    (0x110BD, 0x110BD),
    (0x110CD, 0x110CD),
    (0x13430, 0x1343F),
    (0x1BCA0, 0x1BCA3),
    (0x1D173, 0x1D17A),
    (0xE0001, 0xE0001),
    (0xE0020, 0xE007F),
];

/// Whether `character` is a Unicode control (`Cc`) or format (`Cf`) character.
fn hidden(character: char) -> bool {
    let code = u32::from(character);
    character.is_control()
        || FORMAT
            .iter()
            .any(|&(start, end)| (start..=end).contains(&code))
}

/// `text` without any Unicode control (`Cc`) or format (`Cf`) character.
#[must_use]
pub fn clean(text: &str) -> String {
    text.chars()
        .filter(|character| !hidden(*character))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_and_format_characters_are_stripped_and_visible_text_kept() {
        assert_eq!(
            clean("Run \u{202E}/usr/bin/\u{200B}true\u{00AD}\x1b[31m\n\t!"),
            "Run /usr/bin/true[31m!"
        );
        assert_eq!(
            clean("Hasło \u{2066}łódź\u{2069}\u{FEFF}\u{E0041}"),
            "Hasło łódź"
        );
    }
}
