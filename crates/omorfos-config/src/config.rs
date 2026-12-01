//! Loading the configuration directory.

use std::fs::File;
use std::io::{self, Read};
use std::path::Path;
use std::time::SystemTime;

use jiff::ZonedDateTime;
use serde::de::DeserializeOwned;

use crate::{Accent, Appearance, Diagnostic, General, Keys, Menu, Rules, Scheme, Severity, Theme};

/// The files that make up the configuration, relative to its directory.
///
/// Every file is optional; an absent or empty file means built-in defaults.
pub const FILES: [&str; 5] = [GENERAL, KEYS, RULES, THEME, MENU];

pub(crate) const GENERAL: &str = "config.yaml";
const KEYS: &str = "keys.yaml";
const RULES: &str = "rules.yaml";
const THEME: &str = "theme.css";

/// Where themes were written before they were stylesheets.
const OLD_THEME: &str = "theme.yaml";
const MENU: &str = "menu.yaml";

/// The largest configuration file that will be read, in bytes.
///
/// Real configuration is a few kilobytes. The limit stops a stray or hostile
/// file from being read into memory whole.
pub const MAX_FILE_SIZE: u64 = 1024 * 1024;

/// The complete, validated configuration.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Config {
    /// General behaviour, from `config.yaml`.
    pub general: General,
    /// Key bindings, from `keys.yaml`.
    pub keys: Keys,
    /// Per-application rules, from `rules.yaml`.
    pub rules: Rules,
    /// Appearance, from `theme.css`.
    pub theme: Theme,
    /// The root menu, from `menu.yaml`.
    pub menu: Menu,
    /// The scheme the theme was built in, which `appearance.scheme` says
    /// or the time of day does.
    pub scheme: Scheme,
    /// When the scheme may next change, if it goes by the time of day: the
    /// configuration is to be loaded again then.
    pub changes: Option<SystemTime>,
}

impl Config {
    /// Loads the configuration in `directory`.
    ///
    /// Each file is handled independently:
    ///
    /// - absent or empty: built-in defaults;
    /// - valid: its contents;
    /// - unreadable or invalid: the matching part of `fallback`, plus a
    ///   [`Diagnostic`] explaining why.
    ///
    /// Loading therefore always produces a usable configuration. Pass
    /// [`Config::default`] as the fallback at startup and the configuration
    /// in effect when reloading.
    #[must_use]
    pub fn load(directory: &Path, fallback: &Self) -> (Self, Vec<Diagnostic>) {
        Self::load_at(directory, fallback, &ZonedDateTime::now())
    }

    /// Loads the configuration in `directory` as [`Config::load`] does, as
    /// it is at `now`: the scheme goes by the time of day if
    /// `appearance.scheme` is `auto`.
    #[must_use]
    pub fn load_at(
        directory: &Path,
        fallback: &Self,
        now: &ZonedDateTime,
    ) -> (Self, Vec<Diagnostic>) {
        let (config, loaded) = Self::loaded(directory, fallback, now);
        (config, loaded.diagnostics)
    }

    /// Loads the configuration in `directory` as [`Config::load_at`] does,
    /// with the text of each file that loaded, as it was parsed.
    #[must_use]
    pub(crate) fn loaded(directory: &Path, fallback: &Self, now: &ZonedDateTime) -> (Self, Loaded) {
        let mut loaded = Loaded::default();
        let general: General = section(directory, GENERAL, &fallback.general, &mut loaded);
        // The theme is built in the scheme and with the accent `config.yaml`
        // says, so it is read after it.
        let appearance = general.appearance;
        let (scheme, changes) = appearance.scheme_at(now);
        let config = Self {
            keys: section(directory, KEYS, &fallback.keys, &mut loaded),
            rules: section(directory, RULES, &fallback.rules, &mut loaded),
            theme: theme(directory, (scheme, appearance), fallback, &mut loaded),
            menu: section(directory, MENU, &fallback.menu, &mut loaded),
            general,
            scheme,
            changes,
        };
        (config, loaded)
    }

    /// Whether a chord with Super that nothing binds reaches a program as
    /// Ctrl (ADR 78): unless `keyboard.super_as_ctrl` says not, or the
    /// bindings are the ordinary way's, where it is the program's as it is
    /// (ADR 101).
    #[must_use]
    pub const fn super_as_ctrl(&self) -> bool {
        self.general.keyboard.super_as_ctrl && !self.keys.ordinary()
    }

    /// How a program is copied, cut, pasted and undone in, as `keys.yaml`
    /// writes keys, to be said where the keys that matter are: with Super
    /// where it is Ctrl to programs, with Ctrl in the ordinary way, and not
    /// said where neither holds, as a Mac's way with Super left alone.
    #[must_use]
    pub const fn copying(&self) -> Option<&'static str> {
        if self.super_as_ctrl() {
            Some("Super+c, x, v, z")
        } else if self.keys.ordinary() {
            Some("Ctrl+c, x, v, z")
        } else {
            None
        }
    }
}

/// What a load found besides the configuration: what was wrong, and the
/// text of each file that loaded, by its name, as it was read and parsed,
/// which is what is kept of it, as the file may have changed since.
#[derive(Debug, Default)]
pub(crate) struct Loaded {
    pub(crate) diagnostics: Vec<Diagnostic>,
    pub(crate) texts: Vec<(&'static str, String)>,
}

fn section<T>(directory: &Path, name: &'static str, fallback: &T, loaded: &mut Loaded) -> T
where
    T: DeserializeOwned + Default + Clone,
{
    let path = directory.join(name);
    let parsed = read(&path).and_then(|text| parse(&path, &text).map(|value| (value, text)));
    match parsed {
        Ok((value, text)) => {
            loaded.texts.push((name, text));
            value
        }
        Err(diagnostic) => {
            loaded.diagnostics.push(diagnostic);
            fallback.clone()
        }
    }
}

/// Loads the theme, which is a stylesheet and not YAML like the rest, laid
/// over the built-in one in the scheme and with the accent `appearance`
/// says, and still if it says motion is to be reduced.
///
/// One that is wrong is the theme of `fallback`, in the scheme it was built
/// in, until it is mended; but where that is the built-in theme alone, as
/// it is at startup, there is nothing of the user's to keep, and it is the
/// built-in theme in the scheme chosen now.
fn theme(
    directory: &Path,
    (scheme, appearance): (Scheme, Appearance),
    fallback: &Config,
    loaded: &mut Loaded,
) -> Theme {
    // One that cannot be seen against what it is drawn on would leave no
    // ring round what the keyboard is on (finding 2 of the review of 26
    // November 2026): it is used as asked, as the choice is the user's,
    // and they are advised, not told off (ADR 118).
    let accent = appearance.accent;
    if let Err(message) = accent.seen_in(scheme) {
        let file = directory.join(GENERAL);
        loaded.diagnostics.push(Diagnostic::advice(&file, message));
    }
    let laid = laid(directory, (scheme, accent), fallback, loaded);
    as_moving(laid, appearance)
}

/// `theme` as `appearance` has it move: still, if it says motion is to be
/// reduced.
fn as_moving(theme: Theme, appearance: Appearance) -> Theme {
    if appearance.reduce_motion {
        theme.still()
    } else {
        theme
    }
}

/// The theme laid over the built-in one in `scheme` with `accent`, or what
/// stands for it while it is wrong.
fn laid(
    directory: &Path,
    (scheme, accent): (Scheme, Accent),
    fallback: &Config,
    loaded: &mut Loaded,
) -> Theme {
    let old = directory.join(OLD_THEME);
    if old.exists() {
        // Left where it is, it would look as though it were in use.
        let message = format!("this file is no longer read: themes are written in `{THEME}` now");
        loaded.diagnostics.push(Diagnostic::new(&old, message));
    }
    let path = directory.join(THEME);
    let parsed = read(&path).and_then(|text| {
        let parsed = Theme::parse_in(&text, scheme, accent);
        let parsed = parsed.map_err(|error| Diagnostic {
            file: path.clone(),
            position: error.position,
            message: error.message,
            severity: Severity::Error,
        });
        parsed.map(|theme| (theme, text))
    });
    match parsed {
        Ok((theme, text)) => {
            loaded.texts.push((THEME, text));
            theme
        }
        Err(diagnostic) => {
            loaded.diagnostics.push(diagnostic);
            let kept = fallback.general.appearance;
            let built_in = Theme::built_in(fallback.scheme, kept.accent);
            if fallback.theme == as_moving(built_in, kept) {
                Theme::built_in(scheme, accent)
            } else {
                fallback.theme.clone()
            }
        }
    }
}

/// Reads a file, treating one that does not exist as empty.
pub(crate) fn read(path: &Path) -> Result<String, Diagnostic> {
    read_raw(path).map_err(|unread| match unread {
        Unread::Io(error) => Diagnostic::io(path, &error),
        Unread::TooLarge => Diagnostic::new(
            path,
            format!("file is larger than the {} KiB limit", MAX_FILE_SIZE / 1024),
        ),
    })
}

/// Why a file could not be read.
#[derive(Debug)]
pub(crate) enum Unread {
    /// As the system says.
    Io(io::Error),
    /// It is larger than [`MAX_FILE_SIZE`].
    TooLarge,
}

/// Reads a file of the configuration, or says why it could not; a missing
/// file is an empty one.
pub(crate) fn read_raw(path: &Path) -> Result<String, Unread> {
    let mut text = String::new();
    match File::open(path) {
        Ok(file) => {
            // Read one byte past the limit so an oversized file is detected
            // without reading all of it.
            file.take(MAX_FILE_SIZE + 1)
                .read_to_string(&mut text)
                .map_err(Unread::Io)?;
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(Unread::Io(error)),
    }
    if text.len() as u64 > MAX_FILE_SIZE {
        return Err(Unread::TooLarge);
    }
    Ok(text)
}

/// Parses a file. A document with no content yields the defaults.
pub(crate) fn parse<T: DeserializeOwned + Default>(
    path: &Path,
    text: &str,
) -> Result<T, Diagnostic> {
    let mut options = serde_saphyr::Options::default();
    options.strict_booleans = true;
    serde_saphyr::from_str_with_options::<Option<T>>(text, options)
        .map(Option::unwrap_or_default)
        .map_err(|error| Diagnostic::yaml(path, &error))
}

#[cfg(test)]
mod tests {
    use std::fs;

    use tempfile::TempDir;

    use super::*;
    use crate::{Accent, Color, FocusModel, Part, Position, Scheme, States};

    fn directory(files: &[(&str, &str)]) -> TempDir {
        let directory = TempDir::new().unwrap();
        for (name, contents) in files {
            fs::write(directory.path().join(name), contents).unwrap();
        }
        directory
    }

    fn load(files: &[(&str, &str)]) -> (Config, Vec<String>) {
        let directory = directory(files);
        let (config, diagnostics) = Config::load(directory.path(), &Config::default());
        let prefix = format!("{}/", directory.path().display());
        let messages = diagnostics
            .iter()
            .map(|d| d.to_string().replace(&prefix, ""))
            .collect();
        (config, messages)
    }

    #[test]
    fn a_missing_directory_means_built_in_defaults() {
        let directory = TempDir::new().unwrap();
        let missing = directory.path().join("does-not-exist");
        assert_eq!(
            Config::load(&missing, &Config::default()),
            (Config::default(), vec![])
        );
    }

    #[test]
    fn empty_and_comment_only_files_mean_built_in_defaults() {
        let (config, diagnostics) = load(&[("config.yaml", ""), ("keys.yaml", "# nothing yet\n")]);
        assert_eq!(config, Config::default());
        assert_eq!(diagnostics, [""; 0]);
    }

    #[test]
    fn each_file_configures_its_own_section() {
        let (config, diagnostics) = load(&[
            ("config.yaml", "focus: { model: sloppy }\n"),
            ("keys.yaml", "defaults: false\n"),
            (
                "rules.yaml",
                "rules:\n  - match: { app_id: mpv }\n    fullscreen: true\n",
            ),
            ("theme.css", "panel > clock { color: #ff0000; }\n"),
            ("menu.yaml", "items: [separator]\n"),
        ]);
        assert_eq!(diagnostics, [""; 0]);
        assert_eq!(config.general.focus.model, FocusModel::Sloppy);
        assert_eq!(config.keys.bindings(), []);
        assert_eq!(config.rules.rules.len(), 1);
        let clock = config.theme.style(Part::Clock, States::NONE);
        assert_eq!(clock.color, Color::rgb(255, 0, 0));
        assert_eq!(config.menu.items.len(), 1);
    }

    #[test]
    fn the_theme_is_in_the_scheme_and_accent_the_configuration_names() {
        let light = "appearance: { scheme: light, accent: orange }\n";
        let (config, diagnostics) = load(&[("config.yaml", light)]);
        assert_eq!(diagnostics, [""; 0]);
        assert!(!config.theme.dark());
        let desktop = config.theme.style(Part::Desktop, States::NONE);
        assert_eq!(desktop.background, Color::rgb(0xfc, 0xf7, 0xe3), "cream");
        let picker = config.theme.style(Part::Picker, States::NONE);
        assert_eq!(picker.border.top.color, Color::rgb(0xb8, 0x4a, 0x0e));

        // The user's own theme is laid over both, and has the last word.
        let (config, _) = load(&[
            ("config.yaml", light),
            ("theme.css", ":root { --background: #102030; }\n"),
        ]);
        let desktop = config.theme.style(Part::Desktop, States::NONE);
        assert_eq!(desktop.background, Color::rgb(0x10, 0x20, 0x30));
        let picker = config.theme.style(Part::Picker, States::NONE);
        assert_eq!(picker.border.top.color, Color::rgb(0xb8, 0x4a, 0x0e));
    }

    #[test]
    fn an_accent_that_is_hard_to_see_is_used_as_asked_and_the_user_is_told() {
        // The dark scheme's own surface, as an accent: no ring would be
        // seen round what the keyboard is on. It is the user's choice to
        // make, and they are told what it costs.
        let unseen = "appearance: { accent: '#141c38' }\n";
        let (config, diagnostics) = load(&[("config.yaml", unseen)]);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(
            diagnostics[0].starts_with("config.yaml: "),
            "{diagnostics:?}"
        );
        assert!(
            diagnostics[0].contains("`#141c38` may be hard to see"),
            "{diagnostics:?}"
        );
        // Advice, not an error: what was written is used.
        let (_, loaded) = Config::loaded(
            directory(&[("config.yaml", unseen)]).path(),
            &Config::default(),
            &ZonedDateTime::now(),
        );
        let severities: Vec<Severity> = loaded.diagnostics.iter().map(|d| d.severity).collect();
        assert_eq!(severities, [Severity::Advice]);
        let own = Accent::Own(Color::rgb(0x14, 0x1c, 0x38));
        assert_eq!(config.theme, Theme::built_in(Scheme::Dark, own));
        // Seen in the light scheme, nothing is said of it there.
        let light = "appearance: { scheme: light, accent: '#141c38' }\n";
        let (config, diagnostics) = load(&[("config.yaml", light)]);
        assert_eq!(diagnostics, [""; 0]);
        let picker = config.theme.style(Part::Picker, States::NONE);
        assert_eq!(picker.border.top.color, Color::rgb(0x14, 0x1c, 0x38));
    }

    /// A moment of 10 March 2026 an hour east of UTC.
    fn at(hour: i8) -> ZonedDateTime {
        let zone = jiff::tz::TimeZone::fixed(jiff::tz::offset(1));
        let moment = jiff::civil::date(2026, 3, 10).at(hour, 0, 0, 0);
        moment.to_zoned_datetime(zone).unwrap()
    }

    #[test]
    fn a_scheme_that_goes_by_the_time_of_day_is_light_by_day_and_says_when_it_changes() {
        let directory = directory(&[("config.yaml", "appearance: { scheme: auto }\n")]);
        let fallback = Config::default();
        let (noon, diagnostics) = Config::load_at(directory.path(), &fallback, &at(12));
        assert_eq!(diagnostics, []);
        assert_eq!(noon.scheme, Scheme::Light);
        assert!(!noon.theme.dark());
        let evening = at(19).timestamp();
        assert_eq!(noon.changes, SystemTime::try_from(evening).ok());
        let (night, _) = Config::load_at(directory.path(), &noon, &at(22));
        assert_eq!(night.scheme, Scheme::Dark);
        assert!(night.theme.dark());
        // Loaded again before it changes, it is as it was.
        let (later, _) = Config::load_at(directory.path(), &noon, &at(13));
        assert_eq!(later, noon);
        // One that does not, never changes by itself.
        let (fixed, _) = load(&[("config.yaml", "appearance: { scheme: light }\n")]);
        assert_eq!((fixed.scheme, fixed.changes), (Scheme::Light, None));
        assert_eq!(
            (Config::default().scheme, Config::default().changes),
            (Scheme::Dark, None)
        );
    }

    #[test]
    fn with_motion_reduced_the_theme_is_still_and_the_users_own_too() {
        let reduced = "appearance: { reduce_motion: true }\n";
        let (config, diagnostics) = load(&[("config.yaml", reduced)]);
        assert_eq!(diagnostics, [""; 0]);
        assert!(config.theme == Theme::default().still(), "still");
        let own = "menu { transition: 1s; }\n";
        let (config, _) = load(&[("config.yaml", reduced), ("theme.css", own)]);
        let menu = config.theme.style(Part::Menu, States::NONE);
        assert_eq!(menu.transition.duration, crate::STILL);

        // A theme that is wrong is still too: the built-in one, where there
        // was nothing of the user's to keep, in the scheme chosen now.
        let light = "appearance: { scheme: light, reduce_motion: true }\n";
        let broken = "panel > clock { color: huge; }\n";
        let (started, _) = load(&[("config.yaml", reduced)]);
        let fresh = directory(&[("config.yaml", light), ("theme.css", broken)]);
        let (after, diagnostics) = Config::load(fresh.path(), &started);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let light = Theme::built_in(Scheme::Light, Accent::Cyan).still();
        assert!(after.theme == light, "the built-in theme, still and light");
    }

    #[test]
    fn a_wrong_theme_keeps_the_scheme_it_was_built_in_until_it_is_mended() {
        let own = "panel > clock { color: #ff0000; }\n";
        let broken = "panel > clock { color: huge; }\n";
        let light = "appearance: { scheme: light, accent: orange }\n";
        // A scheme chosen while the theme is wrong waits for it.
        let kept = directory(&[("theme.css", own)]);
        let (dark, _) = Config::load(kept.path(), &Config::default());
        fs::write(kept.path().join("config.yaml"), light).unwrap();
        fs::write(kept.path().join("theme.css"), broken).unwrap();
        let (waiting, diagnostics) = Config::load(kept.path(), &dark);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert_eq!(waiting.theme, dark.theme);
        // Mended, it is in the scheme chosen.
        fs::write(kept.path().join("theme.css"), own).unwrap();
        let (mended, diagnostics) = Config::load(kept.path(), &waiting);
        assert_eq!(diagnostics, []);
        assert!(!mended.theme.dark());
        let clock = mended.theme.style(Part::Clock, States::NONE);
        assert_eq!(clock.color, Color::rgb(255, 0, 0));

        // Where there was nothing of the user's, there is nothing to keep:
        // wrong from the start, or after there was no theme, it is the
        // built-in theme in the scheme chosen.
        let (started, diagnostics) = load(&[("config.yaml", light), ("theme.css", broken)]);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        assert!(!started.theme.dark());
        let orange = Theme::built_in(Scheme::Light, Accent::Orange);
        assert_eq!(started.theme, orange);
        let (built_in, _) = load(&[]);
        let fresh = directory(&[("config.yaml", light), ("theme.css", broken)]);
        let (after, _) = Config::load(fresh.path(), &built_in);
        assert_eq!(after.theme, orange);
    }

    #[test]
    fn an_invalid_file_falls_back_while_the_valid_ones_still_apply() {
        let directory = directory(&[
            ("config.yaml", "focus: { model: sloppy }\n"),
            ("theme.css", "* {\n  font-size: huge;\n}\n"),
        ]);
        let fallback = Config {
            theme: Theme::parse("panel > clock { color: #ff0000; }").unwrap(),
            ..Config::default()
        };

        let (config, diagnostics) = Config::load(directory.path(), &fallback);

        assert_eq!(config.general.focus.model, FocusModel::Sloppy);
        assert_eq!(config.theme, fallback.theme);
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].file, directory.path().join("theme.css"));
        assert_eq!(
            diagnostics[0].position,
            Some(Position {
                line: 2,
                column: 14
            })
        );
        assert!(diagnostics[0].message.contains("`huge` is not a size"));
    }

    #[test]
    fn a_theme_left_over_from_before_stylesheets_is_pointed_out() {
        let (config, diagnostics) = load(&[
            ("theme.yaml", "colors: { accent: '#ff0000' }\n"),
            ("theme.css", "panel > clock { color: #00ff00; }\n"),
        ]);
        assert_eq!(
            diagnostics,
            ["theme.yaml: this file is no longer read: themes are written in `theme.css` now"]
        );
        // The stylesheet beside it is in use all the same.
        let clock = config.theme.style(Part::Clock, States::NONE);
        assert_eq!(clock.color, Color::rgb(0, 255, 0));
    }

    #[test]
    fn every_invalid_file_is_reported() {
        let (config, diagnostics) = load(&[
            ("config.yaml", "placement: everywhere\n"),
            (
                "keys.yaml",
                "bindings:\n  - { keys: Hyper+x, action: close }\n",
            ),
            ("menu.yaml", "items: [\n"),
        ]);
        assert_eq!(config, Config::default());
        assert_eq!(diagnostics.len(), 3, "{diagnostics:?}");
        assert!(diagnostics[0].starts_with("config.yaml:1:12: unknown variant `everywhere`"));
        assert!(diagnostics[1].starts_with("keys.yaml:2:13: unknown modifier `Hyper`"));
        assert!(diagnostics[2].starts_with("menu.yaml:"));
    }

    #[test]
    fn a_setting_named_as_the_guide_names_it_is_said_how_to_write() {
        let (_, diagnostics) = load(&[("config.yaml", "lock.power: false\nplacement: no\n")]);
        assert_eq!(diagnostics.len(), 1, "{diagnostics:?}");
        let said = &diagnostics[0];
        assert!(said.contains("unknown field `lock.power`"), "{said}");
        let how = "under it: `lock:`, and below it, indented, `power: ...`";
        assert!(said.contains(how), "{said}");
        // Anything else is said as it was.
        let (_, diagnostics) = load(&[("config.yaml", "placement: everywhere\n")]);
        assert!(!diagnostics[0].contains("indented"), "{diagnostics:?}");
    }

    #[test]
    fn only_true_and_false_are_booleans() {
        let (_, diagnostics) = load(&[("config.yaml", "touchpad: { natural_scroll: yes }\n")]);
        assert_eq!(diagnostics.len(), 1);
        assert!(
            diagnostics[0].contains("invalid boolean"),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn a_repeated_setting_is_rejected() {
        let (_, diagnostics) = load(&[("config.yaml", "placement: center\nplacement: pointer\n")]);
        assert!(diagnostics[0].starts_with("config.yaml:2:1: duplicate mapping key"));
    }

    #[test]
    fn an_alias_bomb_is_rejected_instead_of_exhausting_memory() {
        let levels: Vec<String> = (1..=24)
            .map(|level| {
                let alias = format!("{{label: x, items: *l{}}}", level - 1);
                let aliases = vec![alias; 8].join(", ");
                format!("  - label: bomb\n    items: &l{level} [{aliases}]\n")
            })
            .collect();
        let yaml = format!(
            "items:\n  - label: bomb\n    items: &l0 [separator]\n{}",
            levels.concat()
        );
        let (config, diagnostics) = load(&[("menu.yaml", &yaml)]);
        assert_eq!(config.menu, Menu::default());
        assert_eq!(diagnostics.len(), 1);
        assert!(
            diagnostics[0].contains("too large or too complex"),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn a_file_over_the_size_limit_is_rejected_without_being_parsed() {
        let size = usize::try_from(MAX_FILE_SIZE).unwrap();
        let (config, diagnostics) = load(&[("rules.yaml", &"#".repeat(size + 1))]);
        assert_eq!(config, Config::default());
        assert_eq!(
            diagnostics,
            ["rules.yaml: file is larger than the 1024 KiB limit"]
        );
    }

    #[test]
    fn a_file_exactly_at_the_size_limit_is_accepted() {
        let size = usize::try_from(MAX_FILE_SIZE).unwrap();
        let (_, diagnostics) = load(&[("rules.yaml", &"#".repeat(size))]);
        assert_eq!(diagnostics, [""; 0]);
    }

    #[test]
    fn a_file_that_is_not_text_is_reported() {
        let directory = TempDir::new().unwrap();
        fs::write(directory.path().join("theme.css"), [0xff, 0xfe, 0x00]).unwrap();
        let (config, diagnostics) = Config::load(directory.path(), &Config::default());
        assert_eq!(config, Config::default());
        assert!(
            diagnostics[0].message.starts_with("cannot read file: "),
            "{diagnostics:?}"
        );
    }

    #[test]
    fn copying_is_said_with_super_where_it_is_ctrl_and_with_ctrl_in_the_ordinary_way() {
        let (mac, _) = load(&[]);
        assert!(mac.super_as_ctrl());
        assert_eq!(mac.copying(), Some("Super+c, x, v, z"));
        let off = [("config.yaml", "keyboard: { super_as_ctrl: false }\n")];
        let (left_alone, _) = load(&off);
        assert!(!left_alone.super_as_ctrl());
        assert_eq!(left_alone.copying(), None);
        // The ordinary way's Super is the program's, whatever the setting.
        for config in ["", "keyboard: { super_as_ctrl: false }\n"] {
            let files = [
                ("config.yaml", config),
                ("keys.yaml", "defaults: ordinary\n"),
            ];
            let (ordinary, diagnostics) = load(&files);
            assert_eq!(diagnostics, [""; 0]);
            assert!(!ordinary.super_as_ctrl(), "{config}");
            assert_eq!(ordinary.copying(), Some("Ctrl+c, x, v, z"), "{config}");
        }
    }

    #[test]
    fn a_path_that_cannot_be_opened_is_reported_for_every_file() {
        let directory = directory(&[("not-a-directory", "")]);
        let path = directory.path().join("not-a-directory");
        let (config, diagnostics) = Config::load(&path, &Config::default());
        assert_eq!(config, Config::default());
        assert_eq!(diagnostics.len(), FILES.len());
        assert!(
            diagnostics[0].message.starts_with("cannot read file: "),
            "{diagnostics:?}"
        );
    }
}
