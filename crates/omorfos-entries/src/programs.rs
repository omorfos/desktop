//! What a running program is called to people: the name of the desktop
//! entry it was installed with, as the launcher and the menus call it,
//! where its process can be matched to one; for the notices and menus
//! that say who is sharing the screen (#229).

use std::ffi::OsStr;
use std::path::PathBuf;

use crate::{arguments, fields, fit, read};

/// The most entries of one directory that are read.
const MOST: usize = 4096;

/// What an entry says that a program is matched to it by, and what it
/// calls the program.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Known {
    /// What it is called, in the best of the locales it was read for.
    pub name: String,
    /// The name of the file its `Exec` runs, without where it is.
    runs: Option<String>,
    /// Its `StartupWMClass`, in lower case.
    class: Option<String>,
    /// The name of its file, without `.desktop`, which is its identifier.
    id: String,
}

impl Known {
    /// Reads the entry `text` of the file named `id`, without `.desktop`,
    /// named in the first of `locales` it has a name in. Nothing for one
    /// that is not an application, is hidden, or has no name.
    #[must_use]
    pub fn parse(id: &str, text: &str, locales: &[String]) -> Option<Self> {
        let mut name: Option<(usize, &str)> = None;
        let (mut application, mut hidden) = (false, false);
        let (mut runs, mut class) = (None, None);
        for (key, value) in fields(text) {
            if let Some(fit) = fit(key, "Name", locales) {
                if !value.is_empty() && name.is_none_or(|(kept, _)| fit <= kept) {
                    name = Some((fit, value));
                }
                continue;
            }
            match key {
                "Type" => application = value == "Application",
                "Hidden" => hidden = value == "true",
                "Exec" => runs = ran(value),
                "StartupWMClass" => class = Some(value.to_lowercase()),
                _ => {}
            }
        }
        let name = name.filter(|_| application && !hidden);
        name.map(|(_, name)| Self {
            name: name.to_owned(),
            runs,
            class,
            id: id.to_owned(),
        })
    }
}

/// The name of the file a command runs, past `env` and the variables it
/// is given.
fn ran(exec: &str) -> Option<String> {
    let words = arguments(exec);
    let mut words = words.iter().map(String::as_str).peekable();
    if words.peek().is_some_and(|word| named(word) == "env") {
        words.next();
    }
    let program = words.find(|word| !word.contains('='))?;
    Some(named(program).to_owned())
}

/// The name of a file, without where it is.
fn named(path: &str) -> &str {
    path.rsplit('/').next().unwrap_or(path)
}

/// The applications installed in `directories`, each named in the first
/// of `locales` its entry has a name in. Where two directories have an
/// entry of the same file name, the one in the earlier counts, as it does
/// for the launcher.
#[must_use]
pub fn known(directories: &[PathBuf], locales: &[String]) -> Vec<Known> {
    let mut seen: Vec<std::ffi::OsString> = Vec::new();
    let mut known = Vec::new();
    for directory in directories {
        let entries = std::fs::read_dir(directory).into_iter().flatten().flatten();
        let entries = entries.map(|entry| entry.path());
        let entries = entries.filter(|path| path.extension() == Some(OsStr::new("desktop")));
        let mut entries: Vec<PathBuf> = entries.take(MOST).collect();
        // The order a directory lists its files in is not one to rely on.
        entries.sort();
        for path in entries {
            let file = path.file_name().unwrap_or_default().to_owned();
            if seen.contains(&file) {
                continue;
            }
            seen.push(file);
            let id = path.file_stem().unwrap_or_default().to_string_lossy();
            let text = read(&path);
            known.extend(text.and_then(|text| Known::parse(&id, &text, locales)));
        }
    }
    known
}

/// What the program whose file is named `file` is called, by the first
/// of `known` that runs a file of that name; or else by the first whose
/// `StartupWMClass` or identifier is that name. Nothing if none is.
#[must_use]
pub fn called<'a>(known: &'a [Known], file: &str) -> Option<&'a str> {
    let lower = file.to_lowercase();
    let by = |matches: &dyn Fn(&Known) -> bool| known.iter().find(|entry| matches(entry));
    let found = by(&|entry| entry.runs.as_deref() == Some(file))
        .or_else(|| by(&|entry| entry.class.as_deref() == Some(&lower) || entry.id == file));
    found.map(|entry| entry.name.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(lines: &[&str]) -> String {
        format!("[Desktop Entry]\n{}\n", lines.join("\n"))
    }

    fn parsed(id: &str, lines: &[&str]) -> Known {
        Known::parse(id, &entry(lines), &["pl_PL".to_owned(), "pl".to_owned()]).unwrap()
    }

    #[test]
    fn a_program_is_called_by_the_entry_whose_command_runs_its_file() {
        let known = [
            parsed("other", &["Type=Application", "Name=Other", "Exec=other"]),
            parsed(
                "firefox-esr",
                &[
                    "Type=Application",
                    "Name=Firefox ESR",
                    "Name[pl]=Firefox ESR po polsku",
                    "Exec=/usr/lib/firefox-esr/firefox-esr %u",
                ],
            ),
        ];
        assert_eq!(called(&known, "firefox-esr"), Some("Firefox ESR po polsku"));
        assert_eq!(called(&known, "chromium"), None);
    }

    #[test]
    fn a_command_run_through_env_is_the_program_env_runs() {
        let known = [parsed(
            "editor",
            &[
                "Type=Application",
                "Name=Editor",
                "Exec=env GDK_BACKEND=wayland /opt/edit --new",
            ],
        )];
        assert_eq!(called(&known, "edit"), Some("Editor"));
        assert_eq!(called(&known, "env"), None);
        let nothing = [parsed(
            "bare",
            &["Type=Application", "Name=Bare", "Exec=env A=1"],
        )];
        // `env` given nothing to run runs nothing a program is.
        assert_eq!(called(&nothing, "env"), None);
    }

    #[test]
    fn an_entry_matched_by_its_class_or_identifier_counts_after_one_that_runs_the_file() {
        let launched = parsed(
            "launcher",
            &[
                "Type=Application",
                "Name=By its class",
                "Exec=start-it",
                "StartupWMClass=Chromium",
            ],
        );
        let own = parsed(
            "chromium",
            &["Type=Application", "Name=By its own name", "Exec=other"],
        );
        let runs = parsed(
            "browser",
            &["Type=Application", "Name=By what it runs", "Exec=chromium"],
        );
        assert_eq!(
            called(&[launched.clone(), runs.clone()], "chromium"),
            Some("By what it runs")
        );
        assert_eq!(called(&[launched], "chromium"), Some("By its class"));
        assert_eq!(called(&[own], "chromium"), Some("By its own name"));
    }

    #[test]
    fn what_is_not_an_application_shown_with_a_name_names_nothing() {
        let parse = |lines: &[&str]| Known::parse("it", &entry(lines), &[]);
        assert!(parse(&["Type=Link", "Name=A link", "Exec=it"]).is_none());
        assert!(parse(&["Type=Application", "Name=Gone", "Hidden=true", "Exec=it"]).is_none());
        assert!(parse(&["Type=Application", "Name=", "Exec=it"]).is_none());
        // Kept from the launcher, but still what the program is called.
        let unlisted = parse(&[
            "Type=Application",
            "Name=Unlisted",
            "NoDisplay=true",
            "Exec=it",
        ]);
        assert_eq!(
            unlisted.map(|known| known.name).as_deref(),
            Some("Unlisted")
        );
        // No command: matched by its identifier only.
        let idle = parse(&["Type=Application", "Name=Idle", "Exec="]).unwrap();
        assert_eq!(called(&[idle], "it"), Some("Idle"));
    }

    #[test]
    fn the_users_own_entry_counts_over_the_systems_of_the_same_file() {
        let (own, system) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let write = |directory: &tempfile::TempDir, file: &str, name: &str| {
            let text = entry(&["Type=Application", &format!("Name={name}"), "Exec=it"]);
            std::fs::write(directory.path().join(file), text).unwrap();
        };
        write(&own, "it.desktop", "Mine");
        write(&system, "it.desktop", "The system's");
        write(&system, "notes.txt", "Not an entry");
        std::fs::create_dir(system.path().join("unreadable.desktop")).unwrap();
        let missing = own.path().join("missing");
        let directories = [missing, own.path().to_owned(), system.path().to_owned()];
        let known = known(&directories, &[]);
        assert_eq!(known.len(), 1);
        assert_eq!(called(&known, "it"), Some("Mine"));
    }
}
