//! The words of the omorfos desktop in the user's language (ADR 79).
//!
//! Each program's words are a file of Project Fluent's messages in
//! English, `i18n/en/<program>.ftl` in this crate, and one for each
//! language they are translated into, `i18n/<language>/<program>.ftl`,
//! all built into the
//! program, so that nothing is looked for when it starts. English is loaded
//! under the user's language, so a message a translation does not have yet
//! is said in English, a message at a time; and a message nothing has is
//! said by its name, which a test makes sure never happens.

use std::{env, fmt};

use fluent_bundle::{FluentArgs, FluentBundle, FluentResource, FluentValue};
use unic_langid::LanguageIdentifier;

/// A program's words: in English, and in each language they are
/// translated into.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Program {
    /// Its name, as its files are named, as `panel`.
    pub name: &'static str,
    /// Its words in English.
    pub english: &'static str,
    /// Its words in each other language, by the language's code, as `pl`.
    pub translated: &'static [(&'static str, &'static str)],
}

/// The panel's words.
pub const PANEL: Program = Program {
    name: "panel",
    english: include_str!("../i18n/en/panel.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/panel.ftl"))],
};

/// The lock screen's words.
pub const LOCK: Program = Program {
    name: "lock",
    english: include_str!("../i18n/en/lock.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/lock.ftl"))],
};

/// The words of the boxes that ask for a password or a passphrase.
pub const ASK: Program = Program {
    name: "ask",
    english: include_str!("../i18n/en/ask.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/ask.ftl"))],
};

/// The words of the notices `omorfos-session` shows.
pub const SESSION: Program = Program {
    name: "session",
    english: include_str!("../i18n/en/session.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/session.ftl"))],
};

/// The compositor's own words.
pub const COMPOSITOR: Program = Program {
    name: "compositor",
    english: include_str!("../i18n/en/compositor.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/compositor.ftl"))],
};

/// The launcher's words.
pub const LAUNCHER: Program = Program {
    name: "launcher",
    english: include_str!("../i18n/en/launcher.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/launcher.ftl"))],
};

/// The words of `omorfos-screenshot`, whose picker the portal's
/// pictures are picked with too.
pub const SCREENSHOT: Program = Program {
    name: "screenshot",
    english: include_str!("../i18n/en/screenshot.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/screenshot.ftl"))],
};

/// The words of the question the portal asks for an application, and of
/// what it says while the screen to share is picked.
pub const PORTAL: Program = Program {
    name: "portal",
    english: include_str!("../i18n/en/portal.ftl"),
    translated: &[("pl", include_str!("../i18n/pl/portal.ftl"))],
};

/// The task manager's words.
pub const TASKS: Program = Program {
    name: "tasks",
    english: include_str!("../i18n/en/tasks.ftl"),
    translated: &[],
};

/// Every program whose words are here, which the tests hold every
/// language's files to.
pub const PROGRAMS: &[Program] = &[
    PANEL, LOCK, ASK, SESSION, COMPOSITOR, LAUNCHER, SCREENSHOT, PORTAL, TASKS,
];

/// What a message is given to say: words, or a number, by which a
/// message may choose among forms that differ with how many there are.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Value<'a> {
    /// Words, said as they are.
    Words(&'a str),
    /// A number, said as the language writes it.
    Number(i64),
}

/// A program's words, in the language chosen and in English beneath it.
pub struct Words {
    /// The languages to look a message up in, the one chosen first.
    bundles: Vec<FluentBundle<FluentResource>>,
}

impl Words {
    /// `program`'s words in the language the environment asks for, as the
    /// C library reads it, or in English.
    #[must_use]
    pub fn of(program: &Program) -> Self {
        Self::in_environment(program, |name| env::var(name).ok())
    }

    /// `program`'s words in the language an environment asks for, as the
    /// C library reads it, `variable` looking each of its variables up: for
    /// a program that is given its environment, rather than reading its
    /// own. In English if none is asked for that it is translated into.
    #[must_use]
    pub fn in_environment(program: &Program, variable: impl Fn(&str) -> Option<String>) -> Self {
        Self::in_languages(program, &wanted(variable))
    }

    /// `program`'s words in the language of `locale`, as `pl_PL.UTF-8`, for
    /// a program that has read its locale already, or in English.
    #[must_use]
    pub fn in_locale(program: &Program, locale: &str) -> Self {
        let languages = wanted(|name| (name == "LANG").then(|| locale.to_owned()));
        Self::in_languages(program, &languages)
    }

    /// `program`'s words in the first of `languages`, by their codes, that
    /// it is translated into, or in English.
    #[must_use]
    pub fn in_languages(program: &Program, languages: &[String]) -> Self {
        let translated = languages.iter().find_map(|language| {
            let mut translated = program.translated.iter();
            translated.find(|(code, _)| code == language)
        });
        let english = ("en", program.english);
        let bundles = translated.into_iter().copied().chain([english]);
        Self {
            bundles: bundles.map(|(code, text)| bundle(code, text)).collect(),
        }
    }

    /// What the message `name` says, given `values`: in the language
    /// chosen, or in English if it has no such message yet, or `name`
    /// itself if neither has.
    #[must_use]
    pub fn say(&self, name: &str, values: &[(&str, Value<'_>)]) -> String {
        let mut given = FluentArgs::new();
        for (value_name, value) in values {
            let value = match value {
                Value::Words(words) => FluentValue::from(*words),
                Value::Number(number) => FluentValue::from(*number),
            };
            given.set(*value_name, value);
        }
        for bundle in &self.bundles {
            let pattern = bundle.get_message(name).and_then(|message| message.value());
            if let Some(pattern) = pattern {
                // What could not be filled in is said by its name, as
                // `{$at}`, which the tests make sure never happens.
                let mut unfilled = Vec::new();
                return bundle
                    .format_pattern(pattern, Some(&given), &mut unfilled)
                    .into_owned();
            }
        }
        name.to_owned()
    }

    /// What the message `name` says around a key drawn as a key, which it
    /// is given as `$key`: its words before the key, and after it, where
    /// the language puts it. A message that leaves the key out is said
    /// whole, before it.
    #[must_use]
    pub fn say_around_key(&self, name: &str) -> (String, String) {
        let said = self.say(name, &[("key", Value::Words(KEY_HERE))]);
        match said.split_once(KEY_HERE) {
            Some((before, after)) => (before.to_owned(), after.to_owned()),
            None => (said, String::new()),
        }
    }
}

/// What stands for a key drawn as a key while a message is said around
/// it: a character no message has.
const KEY_HERE: &str = "\u{fffc}";

/// Which languages it has, as what holds it is shown when looking into it.
impl fmt::Debug for Words {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let languages = self.bundles.iter().map(|bundle| {
            let language = bundle.locales.first().map(ToString::to_string);
            language.unwrap_or_default()
        });
        formatter
            .debug_struct("Words")
            .field("languages", &languages.collect::<Vec<_>>())
            .finish()
    }
}

/// A bundle of `text`'s messages in the language `code`.
fn bundle(code: &str, text: &str) -> FluentBundle<FluentResource> {
    let language: LanguageIdentifier = code.parse().unwrap_or_default();
    let mut bundle = FluentBundle::new(vec![language]);
    // The words are drawn as they are, by text that would show the marks
    // Fluent puts round what it is given, for text that runs both ways.
    bundle.set_use_isolating(false);
    // What of a file could be read is kept; a test makes sure all can be.
    let resource = FluentResource::try_new(text.to_owned()).unwrap_or_else(|(read, _)| read);
    bundle.add_resource_overriding(resource);
    bundle
}

/// The locale the environment asks for what is of `category`, as
/// `LC_TIME`, whole, as `pl_PL.UTF-8`: the first of `LC_ALL`, `category`
/// and `LANG` that is set to something, as the C library reads them; one
/// set to nothing is as not set. `get` looks a variable up. Every program
/// of the session looks a locale up so, here.
pub fn locale(category: &str, get: &dyn Fn(&str) -> Option<String>) -> Option<String> {
    let set = |name: &str| get(name).filter(|value| !value.is_empty());
    ["LC_ALL", category, "LANG"].into_iter().find_map(set)
}

/// The locales the environment asks for, whole, as `pl_PL.UTF-8`, in
/// order: `LANGUAGE`'s, then the first of `LC_ALL`, `LC_MESSAGES` and
/// `LANG` that is set, as the C library reads them; `get` looks a variable
/// up. `C` and `POSIX`, which are English, are left out. For what is
/// matched by more than a language, as a desktop entry's `Name[pl_PL]`.
pub fn asked(get: &dyn Fn(&str) -> Option<String>) -> Vec<String> {
    let set = |name: &str| get(name).filter(|value| !value.is_empty());
    let locale = locale("LC_MESSAGES", get);
    let listed = set("LANGUAGE").unwrap_or_default();
    let named = listed.split(':').map(str::to_owned).chain(locale);
    named
        .filter(|named| {
            let code = code(named);
            !code.is_empty() && code != "c" && code != "posix"
        })
        .collect()
}

/// The languages the environment asks for, by their codes, in order, as
/// [`asked`] finds them.
fn wanted(get: impl Fn(&str) -> Option<String>) -> Vec<String> {
    asked(&get).iter().map(|named| code(named)).collect()
}

/// The code of the language of the locale `named`, as `pl` of `pl_PL.UTF-8`.
fn code(named: &str) -> String {
    let language = named.split(['_', '.', '@', '-']).next().unwrap_or_default();
    language.to_lowercase()
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    const TOOL: Program = Program {
        name: "tool",
        english: "hello = Hello, { $name }\nfiles = { $count ->\n    [one] One file\n   *[other] { $count } files\n}\nonly = Only in English\naway = { $key }, or a click outside, puts it away\nkeyless = Nothing to press\n",
        translated: &[
            (
                "pl",
                "hello = Cześć, { $name }\nfiles = { $count ->\n    [one] Jeden plik\n    [few] { $count } pliki\n    [many] { $count } plików\n   *[other] { $count } pliku\n}\naway = Klawisz { $key } albo klik obok to schowa\n",
            ),
            // What can be read of a file that is wrong in part is kept.
            ("de", "hello = Hallo, { $name }\nbroken = {\n"),
        ],
    };

    fn languages(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|code| (*code).to_owned()).collect()
    }

    #[test]
    fn a_message_is_said_in_the_language_chosen_with_the_values_given() {
        let polish = Words::in_languages(&TOOL, &languages(&["pl"]));
        let name = [("name", Value::Words("Ala"))];
        assert_eq!(polish.say("hello", &name), "Cześć, Ala");
        let count = |count| [("count", Value::Number(count))];
        assert_eq!(polish.say("files", &count(1)), "Jeden plik");
        assert_eq!(polish.say("files", &count(3)), "3 pliki");
        assert_eq!(polish.say("files", &count(5)), "5 plików");
        assert_eq!(polish.say("files", &count(22)), "22 pliki");
        let english = Words::in_languages(&TOOL, &[]);
        assert_eq!(english.say("files", &count(2)), "2 files");
        assert_eq!(
            english.say("hello", &name),
            "Hello, Ala",
            "no marks round Ala"
        );
        let shown = format!("{polish:?}");
        assert_eq!(shown, r#"Words { languages: ["pl", "en"] }"#);
    }

    #[test]
    fn a_message_with_a_key_drawn_as_a_key_is_parted_where_the_language_puts_it() {
        let english = Words::in_languages(&TOOL, &[]);
        let (before, after) = english.say_around_key("away");
        assert_eq!(
            (before.as_str(), after.as_str()),
            ("", ", or a click outside, puts it away")
        );
        let polish = Words::in_languages(&TOOL, &languages(&["pl"]));
        let (before, after) = polish.say_around_key("away");
        assert_eq!(
            (before.as_str(), after.as_str()),
            ("Klawisz ", " albo klik obok to schowa")
        );
        // A message that leaves the key out is said whole, before it.
        let (before, after) = english.say_around_key("keyless");
        assert_eq!((before.as_str(), after.as_str()), ("Nothing to press", ""));
    }

    #[test]
    fn what_a_language_has_not_got_is_said_in_english_and_what_none_has_by_its_name() {
        let polish = Words::in_languages(&TOOL, &languages(&["pl"]));
        assert_eq!(polish.say("only", &[]), "Only in English");
        assert_eq!(polish.say("nowhere", &[]), "nowhere");
        // The first language wanted that is there is chosen.
        let words = Words::in_languages(&TOOL, &languages(&["fr", "de", "pl"]));
        assert_eq!(
            words.say("hello", &[("name", Value::Words("Ala"))]),
            "Hallo, Ala"
        );
        assert_eq!(words.say("broken", &[]), "broken");
    }

    #[test]
    fn the_locale_of_a_category_is_the_first_of_lc_all_it_and_lang_set_to_something() {
        let of = |set: &[(&str, &str)], category| {
            let set: HashMap<String, String> = set
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            locale(category, &|name| set.get(name).cloned())
        };
        let time = [("LANG", "pl_PL.UTF-8"), ("LC_TIME", "en_US.UTF-8")];
        assert_eq!(of(&time, "LC_TIME").as_deref(), Some("en_US.UTF-8"));
        assert_eq!(of(&time, "LC_NUMERIC").as_deref(), Some("pl_PL.UTF-8"));
        let all = [("LC_ALL", "de_DE"), ("LC_TIME", "en_US")];
        assert_eq!(of(&all, "LC_TIME").as_deref(), Some("de_DE"));
        let empty = [("LC_ALL", ""), ("LC_TIME", ""), ("LANG", "en_CA.UTF-8")];
        assert_eq!(of(&empty, "LC_TIME").as_deref(), Some("en_CA.UTF-8"));
        assert_eq!(of(&[("LANG", "")], "LC_TIME"), None);
        assert_eq!(of(&[("LANGUAGE", "pl")], "LC_MESSAGES"), None);
    }

    #[test]
    fn the_language_is_the_one_the_environment_asks_for_as_the_c_library_reads_it() {
        let wanted_of = |set: &[(&str, &str)]| {
            let set: HashMap<String, String> = set
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            wanted(|name| set.get(name).cloned())
        };
        assert_eq!(wanted_of(&[]), languages(&[]));
        assert_eq!(wanted_of(&[("LANG", "pl_PL.UTF-8")]), languages(&["pl"]));
        assert_eq!(wanted_of(&[("LANG", "C.UTF-8")]), languages(&[]));
        assert_eq!(wanted_of(&[("LANG", "POSIX")]), languages(&[]));
        assert_eq!(
            wanted_of(&[
                ("LANG", "pl_PL.UTF-8"),
                ("LC_MESSAGES", "de_DE@euro"),
                ("LC_ALL", "")
            ]),
            languages(&["de"]),
            "LC_MESSAGES before LANG, and one empty is not set"
        );
        assert_eq!(
            wanted_of(&[("LANGUAGE", "fr:pt-BR"), ("LC_ALL", "en_GB.UTF-8")]),
            languages(&["fr", "pt", "en"]),
            "LANGUAGE's list first"
        );
    }

    #[test]
    fn the_locales_the_environment_asks_for_are_given_whole_and_in_order() {
        let asked_of = |set: &[(&str, &str)]| {
            let set: HashMap<String, String> = set
                .iter()
                .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                .collect();
            asked(&|name| set.get(name).cloned())
        };
        assert_eq!(
            asked_of(&[("LANGUAGE", "pl:C:en_GB"), ("LANG", "sr_RS.UTF-8@latin")]),
            languages(&["pl", "en_GB", "sr_RS.UTF-8@latin"])
        );
        assert_eq!(asked_of(&[("LC_ALL", "POSIX")]), languages(&[]));
    }

    #[test]
    fn a_program_that_has_read_its_locale_is_in_its_language() {
        let polish = Words::in_locale(&TOOL, "pl_PL.UTF-8");
        assert_eq!(
            polish.say("hello", &[("name", Value::Words("Ala"))]),
            "Cześć, Ala"
        );
        let english = Words::in_locale(&TOOL, "C");
        assert_eq!(
            english.say("hello", &[("name", Value::Words("Ala"))]),
            "Hello, Ala"
        );
    }

    #[test]
    fn a_program_given_its_environment_is_in_the_language_it_asks_for() {
        let polish = |name: &str| (name == "LANG").then(|| "pl_PL.UTF-8".to_owned());
        let words = Words::in_environment(&TOOL, polish);
        assert_eq!(words.say("only", &[]), "Only in English");
        let hello = [("name", Value::Words("Ola"))];
        assert_eq!(words.say("hello", &hello), "Cześć, Ola");
        let english = Words::in_environment(&TOOL, |_| None);
        assert_eq!(english.say("hello", &hello), "Hello, Ola");
    }

    #[test]
    fn a_program_is_in_the_language_of_its_environment() {
        // Whatever this machine's language is, the panel has words in it,
        // or in English.
        let words = Words::of(&PANEL);
        assert_ne!(words.say("aeroplane-mode", &[]), "");
        assert!(PROGRAMS.contains(&PANEL));
    }
}
