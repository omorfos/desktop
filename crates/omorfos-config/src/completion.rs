//! What the configuration knows that a shell offers on Tab after
//! `omorfosctl`: the keys of `config.yaml` that `config set` sets, and the
//! words an action takes. Made from the schemas, as the manual pages are,
//! so that what is offered is what is read.

use serde_json::Value;

use crate::manual::Entries;
use crate::schema::root;
use crate::{Action, General};

/// The keys of `config.yaml` that may be given one value written as a
/// word, as `omorfosctl config set` gives it, by the path written to reach
/// each; each with the words it may be given where they are few: the names
/// of its values, and `true` and `false`.
#[must_use]
pub fn settable() -> Vec<(String, Vec<String>)> {
    keys(&root::<General>()).worded()
}

/// The actions given one of a few words, as `tile left`, each with them;
/// what is said of an action, as `spawn` says `run` and `may`, is a list
/// or a mapping, not a word, so it is not among them.
#[must_use]
pub fn worded_actions() -> Vec<(String, Vec<String>)> {
    let actions = keys(&root::<Action>()).worded().into_iter();
    let worded = actions.filter(|(_, words)| !words.is_empty());
    worded.collect()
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

    #[test]
    fn a_key_that_takes_a_word_is_offered_with_its_values_and_one_that_does_not_is_not() {
        let settable = settable();
        let words = |path: &str| {
            settable
                .iter()
                .find(|(key, _)| key == path)
                .map(|(_, words)| words.join(" "))
        };
        assert_eq!(
            words("appearance.reduce_motion").as_deref(),
            Some("true false")
        );
        assert_eq!(
            words("appearance.scheme").as_deref(),
            Some("dark light auto")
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
    fn an_action_that_takes_one_of_a_few_words_is_offered_with_them() {
        let actions = worded_actions();
        let words = |name: &str| {
            actions
                .iter()
                .find(|(action, _)| action == name)
                .map(|(_, words)| words.join(" "))
        };
        assert_eq!(words("tile").as_deref(), Some("left right top bottom"));
        assert_eq!(words("move_workspace").as_deref(), Some("left right"));
        assert_eq!(
            words("open").as_deref(),
            Some("browser files editor terminal settings")
        );
        // A number, a program, and what is said of a program to start.
        for name in ["workspace", "close", "spawn", "spawn.may"] {
            assert_eq!(words(name), None, "{name}");
        }
    }
}
