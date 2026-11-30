//! What the configuration knows that a shell offers on Tab after
//! `omorfosctl`: the keys of `config.yaml` that `config set` sets, and the
//! words an action takes. Made from the schemas, as the manual pages are,
//! so that what is offered is what is read.

use serde_json::Value;

use crate::manual::Entries;
use crate::schema::root;
use crate::{Action, General};

/// A key, or an action, that may be given one value written as a word.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Worded {
    /// The path written to reach it, as `appearance.scheme`, or its name.
    pub name: String,
    /// What it is; nothing where nothing is said.
    pub what: String,
    /// The words it may be given where they are few, each with what it
    /// means, or nothing where that is not said.
    pub words: Vec<(String, String)>,
}

/// The keys of `config.yaml` that may be given one value written as a
/// word, as `omorfosctl config set` gives it, by the path written to reach
/// each; each with what it is, and the words it may be given where they are
/// few: the names of its values, and `true` and `false`. What each is, and
/// what each value means, is said in the first sentence the schema says it
/// in, as a shell shows it on a line.
#[must_use]
pub fn settable() -> Vec<Worded> {
    keys(&root::<General>())
        .worded()
        .into_iter()
        .map(said)
        .collect()
}

/// The actions given one of a few words, as `tile left`, each with them;
/// what is said of an action, as `spawn` says `run` and `may`, is a list
/// or a mapping, not a word, so it is not among them. What each word means
/// is said as it is of a key's.
#[must_use]
pub fn worded_actions() -> Vec<Worded> {
    let actions = keys(&root::<Action>()).worded().into_iter();
    let worded = actions.filter(|action| !action.words.is_empty());
    worded.map(said).collect()
}

/// `worded`, with what it is and what each of its words means in a
/// sentence.
fn said(worded: Worded) -> Worded {
    let words = worded.words.into_iter();
    Worded {
        what: sentence(&worded.what),
        words: words
            .map(|(word, means)| (word, sentence(&means)))
            .collect(),
        name: worded.name,
    }
}

/// The first sentence of `text`, on one line, without its full stop.
fn sentence(text: &str) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = line
        .split_once(". ")
        .map_or(line.as_str(), |(first, _)| first);
    first.trim_end_matches('.').to_owned()
}

/// Every key `schema` says there is.
fn keys(schema: &Value) -> Entries {
    let mut entries = Entries::default();
    entries.walk(schema, &schema["$defs"], "", &mut Vec::new());
    entries
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What `worded` says of `name`: what it is, and its words, each with
    /// what it means after a colon where that is said.
    fn told(worded: &[Worded], name: &str) -> Option<(String, String)> {
        let found = worded.iter().find(|worded| worded.name == name)?;
        let words = found.words.iter().map(|(word, means)| {
            if means.is_empty() {
                word.clone()
            } else {
                format!("{word}: {means}")
            }
        });
        Some((found.what.clone(), words.collect::<Vec<_>>().join(", ")))
    }

    #[test]
    fn a_key_that_takes_a_word_is_offered_with_what_it_is_and_its_values() {
        let settable = settable();
        let words = |path: &str| told(&settable, path).map(|(_, words)| words);
        let what = |path: &str| told(&settable, path).map(|(what, _)| what);
        assert_eq!(
            words("appearance.reduce_motion").as_deref(),
            Some("true, false")
        );
        assert_eq!(
            words("appearance.scheme").as_deref(),
            Some(
                "dark: Always dark, light: Always light, auto: Light from sunrise to sunset where `appearance.location` says, or between the hours of `appearance.day`, and dark the rest of the time"
            )
        );
        assert_eq!(
            words("screenshots.destination").as_deref(),
            Some(
                "file: Saved as a file among the user's pictures, clipboard: Copied, to be pasted, and not saved, both: Saved and copied"
            )
        );
        // What it is, in the first of the sentences that say it, on a line.
        assert_eq!(
            what("appearance.reduce_motion").as_deref(),
            Some(
                "Whether nothing moves: what comes and goes only fades, over 120 ms at most, workspaces change without sliding, and nothing shakes"
            )
        );
        assert_eq!(
            what("screenshots.destination").as_deref(),
            Some("Where a picture goes when the program is not told otherwise")
        );
        // A number, a name and a picture or a mapping of them: no words.
        assert_eq!(words("keyboard.repeat_rate").as_deref(), Some(""));
        assert_eq!(words("keyboard.layout").as_deref(), Some(""));
        assert_eq!(words("wallpaper.picture").as_deref(), Some(""));
        assert_eq!(words("wallpaper.picture.dark").as_deref(), Some(""));
        // A section, a list, what is in a list, and what is under a name of
        // the user's own.
        for path in [
            "appearance",
            "lock.forget",
            "outputs",
            "outputs[].scale",
            "screens.*.name",
        ] {
            assert_eq!(words(path), None, "{path}");
        }
    }

    #[test]
    fn a_sentence_is_the_first_on_one_line_without_its_full_stop() {
        assert_eq!(
            sentence("Where it goes.\nAnd more.  Even more."),
            "Where it goes"
        );
        assert_eq!(
            sentence("One, with no\nfull stop"),
            "One, with no full stop"
        );
        assert_eq!(sentence(""), "");
    }

    #[test]
    fn an_action_that_takes_one_of_a_few_words_is_offered_with_them() {
        let actions = worded_actions();
        let words = |name: &str| told(&actions, name).map(|(_, words)| words);
        assert_eq!(
            words("tile").as_deref(),
            Some(
                "left: The left half, right: The right half, top: The top half, or upwards, bottom: The bottom half, or downwards"
            )
        );
        assert_eq!(
            words("open").as_deref(),
            Some(
                "browser: What opens web links (`x-scheme-handler/https`), files: What opens folders (`inode/directory`), editor: What opens plain text (`text/plain`), terminal: The terminal: the first that `xdg-terminals.list` names, as `xdg-terminal-exec` reads it, or `foot` where none is named, settings: omorfos's settings, which are not there yet"
            )
        );
        // A number, a program, and what is said of a program to start.
        for name in ["workspace", "close", "spawn", "spawn.may"] {
            assert_eq!(words(name), None, "{name}");
        }
    }
}
