//! What the compositor says is wrong, kept within bounds (#388, ADR 135).
//!
//! What the configuration and the screens say is wrong lasts until it is
//! put right, however much else goes wrong meanwhile. What goes wrong while
//! running, as a program that cannot be started, which any program may ask
//! for again and again, is said once each, and only the newest are kept.
//! Each problem is kept no longer than the state can carry many of.

use std::collections::HashSet;

/// The most problems found while running that are kept, the newest.
pub(crate) const MOST_FOUND: usize = 32;

/// The longest a problem is kept, in bytes as JSON writes it, its quotes
/// with it: 32 of them are a quarter of what one message may be.
pub(crate) const LONGEST: usize = 512;

/// What is wrong, as it is told: what lasts until put right, then the
/// newest of what was found while running.
#[derive(Debug, Default)]
pub(crate) struct Problems {
    said: Vec<String>,
    /// How many of [`Problems::said`], at its front, last until taken back.
    lasting: usize,
}

impl Problems {
    /// Each problem, what lasts first.
    pub(crate) fn as_slice(&self) -> &[String] {
        &self.said
    }

    /// What the configuration and the screens say is wrong, in place of
    /// everything said before.
    /// However many the configuration says, it takes as long as they are.
    pub(crate) fn set(&mut self, lasting: Vec<String>) {
        let mut known = HashSet::new();
        let lasting = lasting.into_iter().map(shortened);
        self.said = lasting.filter(|said| known.insert(said.clone())).collect();
        self.lasting = self.said.len();
    }

    /// Says `said` until it is taken back by [`Problems::take_back`], and
    /// gives it as it is kept, which is how it is taken back.
    pub(crate) fn last(&mut self, said: String) -> String {
        let said = shortened(said);
        if let Some(at) = self.said.iter().position(|known| *known == said) {
            if at < self.lasting {
                return said;
            }
            self.said.remove(at);
        }
        self.said.insert(self.lasting, said.clone());
        self.lasting += 1;
        said
    }

    /// No longer says `said`, as [`Problems::last`] gave it.
    pub(crate) fn take_back(&mut self, said: &str) {
        let lasting = &self.said[..self.lasting];
        if let Some(at) = lasting.iter().position(|known| known == said) {
            self.said.remove(at);
            self.lasting -= 1;
        }
    }

    /// Says `said`, found while running: once, as the newest, and the
    /// oldest found goes past [`MOST_FOUND`].
    pub(crate) fn found(&mut self, said: String) {
        let said = shortened(said);
        match self.said.iter().position(|known| *known == said) {
            Some(at) if at < self.lasting => return,
            Some(at) => {
                self.said.remove(at);
            }
            None => {}
        }
        self.said.push(said);
        if self.said.len() - self.lasting > MOST_FOUND {
            self.said.remove(self.lasting);
        }
    }
}

/// `said`, cut where it would be longer than [`LONGEST`] as JSON.
fn shortened(mut said: String) -> String {
    let mut length = 2;
    let end = said.char_indices().find_map(|(at, letter)| {
        length += written(letter);
        (length > LONGEST).then_some(at)
    });
    if let Some(end) = end {
        said.truncate(end);
    }
    said
}

/// How many bytes JSON writes `letter` in, within a string.
const fn written(letter: char) -> usize {
    match letter {
        '"' | '\\' | '\u{8}' | '\t' | '\n' | '\u{c}' | '\r' => 2,
        '\0'..='\u{1f}' => 6,
        _ => letter.len_utf8(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use omorfos_ipc::encode;

    fn said(problems: &Problems) -> Vec<&str> {
        problems.as_slice().iter().map(String::as_str).collect()
    }

    #[test]
    fn each_letter_is_counted_as_json_writes_it() {
        let letters = ('\0'..='\u{7f}').chain(['ż', '€', '\u{2028}', '😀']);
        for letter in letters {
            let alone = encode(&letter.to_string()).len() - 1;
            assert_eq!(written(letter) + 2, alone, "{letter:?}");
        }
    }

    #[test]
    fn a_problem_is_cut_where_it_would_be_too_long_as_json() {
        for letter in ["p", "ż", "\u{1}", "😀"] {
            let mut problems = Problems::default();
            problems.found(letter.repeat(3000));
            let kept = &problems.as_slice()[0];
            let length = encode(kept).len() - 1;
            assert!(length <= LONGEST, "{letter:?}: {length}");
            assert!(length + letter.len() * 6 > LONGEST, "{letter:?}: {length}");
        }
        let mut problems = Problems::default();
        problems.found("short".to_owned());
        assert_eq!(said(&problems), ["short"]);
    }

    #[test]
    fn what_is_found_is_said_once_as_the_newest_and_only_the_newest_are_kept() {
        let mut problems = Problems::default();
        problems.found("first".to_owned());
        problems.found("second".to_owned());
        problems.found("first".to_owned());
        assert_eq!(said(&problems), ["second", "first"]);
        problems = Problems::default();
        for at in 0..MOST_FOUND {
            problems.found(format!("found {at}"));
        }
        problems.found("found 0".to_owned());
        assert_eq!(problems.as_slice().len(), MOST_FOUND, "once");
        assert_eq!(
            problems.as_slice()[MOST_FOUND - 1],
            "found 0",
            "as the newest"
        );
        problems.found("more".to_owned());
        assert_eq!(problems.as_slice().len(), MOST_FOUND);
        assert_eq!(problems.as_slice()[0], "found 2", "the oldest go");
    }

    #[test]
    fn what_lasts_outlasts_whatever_is_found_and_is_said_first() {
        let mut problems = Problems::default();
        problems.found("found first".to_owned());
        problems.set(vec!["config".to_owned(), "config".to_owned()]);
        assert_eq!(said(&problems), ["config"], "once, and in place of all");
        for at in 0..=MOST_FOUND {
            problems.found(format!("found {at}"));
        }
        problems.found("config".to_owned());
        let screen = problems.last("screen".to_owned());
        assert_eq!(problems.as_slice().len(), 2 + MOST_FOUND);
        assert_eq!(said(&problems)[..3], ["config", "screen", "found 1"]);

        // Found and then lasting, it is said once, where what lasts is.
        problems.last("found 5".to_owned());
        assert_eq!(said(&problems)[..3], ["config", "screen", "found 5"]);
        assert_eq!(problems.as_slice().len(), 2 + MOST_FOUND);
        assert_eq!(problems.last("config".to_owned()), "config");
        assert_eq!(problems.as_slice().len(), 2 + MOST_FOUND, "once");

        problems.take_back(&screen);
        problems.take_back("found 6");
        assert_eq!(said(&problems)[..3], ["config", "found 5", "found 1"]);
        assert!(said(&problems).contains(&"found 6"), "what was found stays");
    }

    #[test]
    fn however_many_the_configuration_says_each_is_said_once_in_order() {
        let mut said: Vec<String> = (0..20_000).map(|at| format!("p{at}")).collect();
        said.extend(said.clone());
        let mut problems = Problems::default();
        problems.set(said);
        assert_eq!(problems.as_slice().len(), 20_000);
        assert_eq!(problems.as_slice()[0], "p0");
        assert_eq!(problems.as_slice()[19_999], "p19999");
        problems.found("found".to_owned());
        problems.found("p5".to_owned());
        assert_eq!(
            problems.as_slice().len(),
            20_001,
            "what lasts is not found again"
        );
    }

    #[test]
    fn what_lasts_is_taken_back_as_it_was_kept() {
        let mut problems = Problems::default();
        let kept = problems.last("ż".repeat(1000));
        assert!(kept.len() < 1000 * 2);
        problems.take_back(&kept);
        assert_eq!(problems.as_slice(), [""; 0]);
    }
}
