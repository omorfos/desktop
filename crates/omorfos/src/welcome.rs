//! What the welcome card offers and says, found as the compositor shows it
//! (ADR 126): the keys that matter as they are bound, light or dark drawn
//! small, the wallpapers that come with omorfos, and the applications that
//! open each kind of thing; and how a choice on it is saved to
//! `config.yaml`, through `omorfos_config::edit` alone (ADR 81).

use std::fs;
use std::path::{Path, PathBuf};

use omorfos_brand::{DESIGNS, Design, Scheme as Brand};
use omorfos_config::edit::{self, Value as Edited};
use omorfos_config::{
    Accent, Config, Part, Picture, Scheme as Colours, SchemeChoice, States, Theme, matter,
};
use omorfos_entries::defaults;
use omorfos_i18n::{Value, Words};
use omorfos_ui::Image;

use crate::card::welcome::{Choice, Opener, Said, Shown};

/// The wallpapers that come with omorfos, offered on the card: each by its
/// design, with where it is dark and light.
pub(crate) type Offered = Vec<(Design, PathBuf, PathBuf)>;

/// How large each wallpaper and each scheme is drawn to be chosen by, in
/// pixels: about as large as it is shown, at twice the scale.
const MINIATURE: (u32, u32) = (192, 108);

/// How large the mark is drawn, in pixels: twice as large as it is shown,
/// for a dense screen.
const MARK: u32 = 192;

/// What the card says, in `words`.
pub(crate) fn said(words: &Words) -> Said {
    let say = |name: &str| words.say(&format!("welcome-{name}"), &[]);
    Said {
        title: say("title"),
        greeting: say("greeting"),
        keys: say("keys"),
        scheme: say("scheme"),
        wallpaper: say("wallpaper"),
        applications: say("applications"),
        chosen_elsewhere: say("chosen-elsewhere"),
        none: say("none-set"),
        schemes: [say("dark"), say("light"), say("auto")],
        back: say("back"),
        next: say("next"),
        finish: say("finish"),
        put_away: words.say_around_key("put-away"),
        put_away_named: words.say(
            "put-away",
            &[("key", Value::Words(omorfos_ui::legend::ESCAPE.1))],
        ),
    }
}

/// The keys that matter the card shows, as `config` binds them, each said
/// in `words` as the card of the keys says it (finding 9 of the review of
/// 1 December 2026).
pub(crate) fn rows(config: &Config, words: &Words) -> Vec<(String, String)> {
    let rows = matter::welcomed(config).into_iter();
    rows.map(|(keys, said)| (keys, words.say(said, &[])))
        .collect()
}

/// What the card shows, besides its words, under `config` in `words`:
/// what is offered from the places of configuration and of data in
/// `places`, the applications named in `locales`; and the wallpapers it
/// offers, with where each is dark and light, by which a choice of one is
/// saved.
pub(crate) fn shown(
    config: &Config,
    words: &Words,
    (places, locales): ((&[PathBuf], &[PathBuf]), &[String]),
) -> (Shown, Offered) {
    let (_, data) = places;
    let offered = offered(data);
    let wallpapers = offered.iter().filter_map(|(design, ..)| miniature(*design));
    let names = offered
        .iter()
        .map(|(design, ..)| words.say(&format!("welcome-{}", design.name()), &[]));
    let mut icons = omorfos_icons::Icons::new(omorfos_icons::icon_directories(data));
    let shown = Shown {
        marks: (the_mark(Brand::Dark), the_mark(Brand::Light)),
        rows: rows(config, words),
        schemes: schemes(config.general.appearance.accent),
        wallpapers: wallpapers.collect(),
        wallpaper_names: names.collect(),
        openers: openers(places, locales, words, &mut icons),
    };
    (shown, offered)
}

/// The mark of omorfos in `scheme`, for the first step.
fn the_mark(scheme: Brand) -> Option<Image> {
    let png = omorfos_brand::draw(&omorfos_brand::mark(scheme), (MARK, MARK));
    png.and_then(|png| omorfos_icons::decode_png(&png))
}

/// A small picture of the desktop in each scheme the card offers, in its
/// colours with `accent`: with the day as dark and light, split from corner
/// to corner, light above.
fn schemes(accent: Accent) -> Vec<Image> {
    let (width, height) = MINIATURE;
    let pixels = scheme_pixels(accent).into_iter();
    pixels
        .filter_map(|pixels| Image::new(width, height, pixels))
        .collect()
}

/// The pixels of [`schemes`]' pictures, as red, green, blue and opacity,
/// row by row.
fn scheme_pixels(accent: Accent) -> [Vec<u8>; 3] {
    let dark = desktop(&Theme::built_in(Colours::Dark, accent));
    let light = desktop(&Theme::built_in(Colours::Light, accent));
    let (width, height) = MINIATURE;
    let split = (0..height).flat_map(|y| (0..width).map(move |x| (x, y)));
    let both = split.zip(dark.chunks(4).zip(light.chunks(4)));
    let auto: Vec<u8> = both
        .flat_map(|((x, y), (dark, light))| {
            // Above the line from the bottom left corner to the top right.
            let above = u64::from(x) * u64::from(height) + u64::from(y) * u64::from(width)
                < u64::from(width) * u64::from(height);
            if above { light } else { dark }.to_vec()
        })
        .collect();
    [dark, light, auto]
}

/// The desktop in `theme`'s colours, drawn small: its background, a window
/// with its titlebar and lines of text, and a bar along the bottom with a
/// dot of the accent on it; as red, green, blue and opacity, row by row.
fn desktop(theme: &Theme) -> Vec<u8> {
    let (width, height) = MINIATURE;
    let colour = |part: Part| theme.style(part, States::NONE).ground();
    let text = theme.style(Part::AboutDetail, States::NONE).color;
    let accent = theme.style(
        Part::AboutList,
        States::NONE.with(omorfos_config::State::Focused),
    );
    let accent = accent.outline.color;
    // Each part, by where it is in hundredths across and down, the last
    // over the rest.
    let parts = [
        ((0, 0, 100, 100), colour(Part::Desktop)),
        ((14, 12, 72, 66), colour(Part::Menu)),
        ((14, 12, 72, 12), colour(Part::Titlebar)),
        ((20, 34, 50, 4), text),
        ((20, 44, 40, 4), text),
        ((20, 54, 45, 4), text),
        ((0, 88, 100, 12), colour(Part::Panel)),
        ((3, 91, 4, 6), accent),
    ];
    let mut pixels = Vec::with_capacity(usize::try_from(width * height * 4).unwrap_or(0));
    for y in 0..height {
        for x in 0..width {
            let (across, down) = (x * 100 / width, y * 100 / height);
            let on = parts.iter().rev().find(|((left, top, wide, tall), _)| {
                (*left..left + wide).contains(&across) && (*top..top + tall).contains(&down)
            });
            let colour = on.map_or(colour(Part::Desktop), |(_, colour)| *colour);
            pixels.extend([colour.red, colour.green, colour.blue, 255]);
        }
    }
    pixels
}

/// What opens each kind of thing [`defaults::KINDS`] names, by default, as
/// the `mimeapps.list` files in the places of configuration and of data
/// say: the kind as `words` call it, and the application's name in
/// `locales` and its icon from `icons`, or none set.
fn openers(
    (config, data): (&[PathBuf], &[PathBuf]),
    locales: &[String],
    words: &Words,
    icons: &mut omorfos_icons::Icons,
) -> Vec<Opener> {
    let lists = defaults::lists(config, data);
    let texts: Vec<String> = lists
        .iter()
        .filter_map(|path| fs::read_to_string(path).ok())
        .collect();
    let ink = omorfos_config::Color::rgba(0, 0, 0, 255);
    defaults::KINDS
        .iter()
        .map(|(kind, types)| {
            let entry = defaults::default_for(types, &texts);
            let path = entry.and_then(|entry| defaults::entry(&entry, data));
            let text = path.and_then(|path| fs::read_to_string(path).ok());
            let named = text.and_then(|text| defaults::named(&text, locales));
            let icon = named
                .as_ref()
                .and_then(|(_, icon)| icon.as_deref())
                .and_then(|icon| icons.get(icon, 64, ink).cloned());
            Opener {
                kind: words.say(&format!("welcome-{kind}"), &[]),
                name: named.map(|(name, _)| name),
                icon,
            }
        })
        .collect()
}

/// The wallpapers that come with omorfos, by design, with where each is
/// dark and light: those of the first of `places` that has any, in the
/// order omorfos offers them.
fn offered(places: &[PathBuf]) -> Offered {
    let each = places.iter().map(|place| {
        let there = place.join("backgrounds/omorfos");
        let found = DESIGNS.into_iter().filter_map(|design| {
            let (dark, light) = (file(&there, design, "dark"), file(&there, design, "light"));
            (dark.is_file() && light.is_file()).then_some((design, dark, light))
        });
        found.collect::<Vec<_>>()
    });
    let mut each = each.filter(|found| !found.is_empty());
    each.next().unwrap_or_default()
}

/// Where the picture of `design` in the scheme `named` is in `there`.
fn file(there: &Path, design: Design, named: &str) -> PathBuf {
    there.join(format!("{}-{named}.png", design.name()))
}

/// Which of `offered` is in use, when `config.yaml` names `picture`: the
/// first, Prism, when it names none, as the wallpaper then shows it; the
/// one whose pictures it names; or none.
pub(crate) fn in_use(
    picture: Option<&Picture>,
    offered: &[(Design, PathBuf, PathBuf)],
    home: Option<&Path>,
) -> Option<usize> {
    let Some(picture) = picture else {
        return offered
            .iter()
            .position(|(design, ..)| *design == Design::Prism);
    };
    let named = |dark: bool| picture.path(home, dark);
    let (dark, light) = (named(true), named(false));
    offered.iter().position(|(_, offered_dark, offered_light)| {
        dark.as_ref() == Some(offered_dark) && light.as_ref() == Some(offered_light)
    })
}

/// `design` drawn small, dark, to be chosen by.
fn miniature(design: Design) -> Option<Image> {
    let (width, height) = MINIATURE;
    let pixels = omorfos_brand::miniature(design, omorfos_brand::Scheme::Dark, MINIATURE);
    pixels.and_then(|pixels| Image::new(width, height, pixels))
}

/// Saves `choice` among `offered` to the `config.yaml` in `config`, said
/// in `words` where it could not be: why the file was left as it was.
pub(crate) fn save(
    config: &Path,
    choice: Choice,
    (offered, words): (&[(Design, PathBuf, PathBuf)], &Words),
) -> Result<(), String> {
    let saved = match choice {
        Choice::Scheme(scheme) => {
            let key: &[&str] = &["appearance", "scheme"];
            edit::change(config, &[(key, Edited::Scalar(word(scheme)))])
        }
        Choice::Wallpaper(place) => {
            offered
                .iter()
                .skip(place)
                .take(1)
                .try_for_each(|(_, dark, light)| {
                    let (dark, light) = (dark.to_string_lossy(), light.to_string_lossy());
                    let pairs = [("dark", &*dark), ("light", &*light)];
                    let key: &[&str] = &["wallpaper", "picture"];
                    edit::change(config, &[(key, Edited::Pairs(&pairs))])
                })
        }
    };
    saved.map_err(|why| {
        let why = refusal(&why, words);
        words.say("welcome-refused", &[("why", Value::Words(&why))])
    })
}

/// Why `config.yaml` was left as it was, said in `words`, the words of a
/// parser or of the system in it as they are (finding 8 of the review of
/// the three cards).
fn refusal(why: &edit::Refused, words: &Words) -> String {
    use edit::Refused;
    let said = |name: &str, values: &[(&str, &str)]| {
        let values: Vec<(&str, Value<'_>)> = values
            .iter()
            .map(|(name, value)| (*name, Value::Words(value)))
            .collect();
        words.say(name, &values)
    };
    match why {
        Refused::Unread(why) => said("refused-unread", &[("why", why)]),
        Refused::TooLarge(most) => said("refused-too-large", &[("most", &most.to_string())]),
        Refused::Unwritten(why) => why.clone(),
        Refused::Mistaken(why) => said("refused-mistaken", &[("why", why)]),
        Refused::Unreadable(why) => said("refused-unreadable", &[("why", why)]),
        Refused::Unsafe => said("refused-unsafe", &[]),
        Refused::Unparsed(why) => said("refused-unparsed", &[("why", why)]),
        Refused::Documents => said("refused-documents", &[]),
        Refused::NoRoom => said("refused-no-room", &[]),
        Refused::NoKey => said("refused-no-key", &[]),
        Refused::Twice(key) => said("refused-twice", &[("key", key)]),
        Refused::Written(key) => said("refused-written", &[("key", key)]),
    }
}

/// How `config.yaml` writes `scheme`.
const fn word(scheme: SchemeChoice) -> &'static str {
    match scheme {
        SchemeChoice::Dark => "dark",
        SchemeChoice::Light => "light",
        SchemeChoice::Auto => "auto",
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::*;
    use crate::card::welcome::SCHEMES;

    fn english() -> Words {
        Words::in_languages(&omorfos_i18n::COMPOSITOR, &[])
    }

    fn polish() -> Words {
        Words::in_languages(&omorfos_i18n::COMPOSITOR, &["pl".to_owned()])
    }

    fn folder() -> tempfile::TempDir {
        tempfile::TempDir::new().unwrap()
    }

    /// A place of data with `designs`' pictures, dark and light, in it.
    fn installed(designs: &[&str]) -> tempfile::TempDir {
        let place = folder();
        let there = place.path().join("backgrounds/omorfos");
        fs::create_dir_all(&there).unwrap();
        for design in designs {
            for scheme in ["dark", "light"] {
                fs::write(there.join(format!("{design}-{scheme}.png")), "").unwrap();
            }
        }
        place
    }

    #[test]
    fn the_wallpapers_offered_are_those_of_the_first_place_that_has_any_in_order() {
        let empty = folder();
        let half = installed(&[]);
        fs::write(half.path().join("backgrounds/omorfos/spill-dark.png"), "").unwrap();
        let some = installed(&["ground", "prism", "horizon"]);
        let all = installed(&["prism", "spill", "horizon", "facets", "ground"]);
        let places = [empty.path(), half.path(), some.path(), all.path()].map(Path::to_owned);
        let offered = offered(&places);
        let named: Vec<&str> = offered.iter().map(|(design, ..)| design.name()).collect();
        assert_eq!(named, ["prism", "horizon", "ground"]);
        let there = some.path().join("backgrounds/omorfos");
        assert_eq!(offered[1].1, there.join("horizon-dark.png"));
        assert_eq!(offered[1].2, there.join("horizon-light.png"));
        assert_eq!(super::offered(&[empty.path().to_owned()]), []);
    }

    #[test]
    fn each_wallpaper_offered_is_shown_small_with_its_name_in_the_users_language() {
        let all = installed(&["prism", "spill"]);
        let none = folder();
        let places = ([none.path().to_owned()], [all.path().to_owned()]);
        let places = ((&places.0[..], &places.1[..]), &[][..]);
        let (shown, offered) = shown(&Config::default(), &polish(), places);
        assert_eq!(offered.len(), 2);
        assert_eq!(shown.wallpapers.len(), 2);
        assert_eq!(shown.wallpaper_names[0], polish().say("welcome-prism", &[]));
        assert_ne!(shown.wallpaper_names[0], shown.wallpaper_names[1]);
        assert_eq!(shown.schemes.len(), 3);
        assert!(shown.marks.0.is_some() && shown.marks.1.is_some());
    }

    #[test]
    fn the_wallpaper_in_use_is_prism_until_one_is_named_and_then_the_one_named() {
        let all = installed(&["prism", "spill", "horizon"]);
        let offered = offered(&[all.path().to_owned()]);
        assert_eq!(in_use(None, &offered, None), Some(0));
        let (_, dark, light) = &offered[2];
        let named = Picture::paired(dark.clone(), light.clone());
        assert_eq!(in_use(Some(&named), &offered, None), Some(2));
        let own = Picture::paired(dark.clone(), PathBuf::from("/elsewhere.png"));
        assert_eq!(in_use(Some(&own), &offered, None), None);
        let without_prism = &offered[1..];
        assert_eq!(in_use(None, without_prism, None), None);
    }

    fn config_yaml(there: &Path) -> String {
        fs::read_to_string(there.join("config.yaml")).unwrap()
    }

    #[test]
    fn a_choice_is_saved_to_config_yaml_as_a_person_would_write_it() {
        let all = installed(&["prism", "spill"]);
        let offered = offered(&[all.path().to_owned()]);
        let words = english();
        let config = folder();
        fs::write(
            config.path().join("config.yaml"),
            "# mine\nappearance:\n  accent: teal\n",
        )
        .unwrap();
        for (scheme, word) in SCHEMES.iter().zip(["dark", "light", "auto"]) {
            save(config.path(), Choice::Scheme(*scheme), (&offered, &words)).unwrap();
            assert_eq!(
                config_yaml(config.path()),
                format!("# mine\nappearance:\n  accent: teal\n  scheme: {word}\n")
            );
        }
        save(config.path(), Choice::Wallpaper(1), (&offered, &words)).unwrap();
        let there = all.path().join("backgrounds/omorfos");
        assert!(config_yaml(config.path()).ends_with(&format!(
            "wallpaper:\n  picture: {{ dark: {}, light: {} }}\n",
            there.join("spill-dark.png").display(),
            there.join("spill-light.png").display()
        )));
        let (loaded, problems) = Config::load(config.path(), &Config::default());
        assert_eq!(problems, []);
        assert_eq!(
            in_use(loaded.general.wallpaper.picture.as_ref(), &offered, None),
            Some(1)
        );
        // One not offered is nothing to save.
        let before = config_yaml(config.path());
        save(config.path(), Choice::Wallpaper(7), (&offered, &words)).unwrap();
        assert_eq!(config_yaml(config.path()), before);
    }

    #[test]
    fn why_a_choice_was_not_saved_is_said_in_the_users_language() {
        let config = folder();
        let written = "appearance: { accent: teal }\n";
        fs::write(config.path().join("config.yaml"), written).unwrap();
        let light = Choice::Scheme(SchemeChoice::Light);
        let said = save(config.path(), light, (&[], &polish())).unwrap_err();
        assert!(
            said.starts_with("config.yaml pozostał bez zmian: `appearance`"),
            "{said}"
        );
        assert_eq!(config_yaml(config.path()), written, "left as it was");
        // A wallpaper is refused as a scheme is.
        let all = installed(&["prism"]);
        let offered = offered(&[all.path().to_owned()]);
        fs::write(config.path().join("config.yaml"), "wallpaper: [1]\n").unwrap();
        let refused = save(config.path(), Choice::Wallpaper(0), (&offered, &english()));
        assert!(refused.is_err(), "{refused:?}");
    }

    #[test]
    fn the_schemes_are_shown_as_the_desktop_in_their_colours_with_the_day_split_from_corner_to_corner()
     {
        assert_eq!(schemes(Accent::default()).len(), 3);
        let pictures = scheme_pixels(Accent::default());
        let (dark, light) = (
            Theme::built_in(Colours::Dark, Accent::default()),
            Theme::built_in(Colours::Light, Accent::default()),
        );
        let ground = |theme: &Theme| {
            let colour = theme.style(Part::Desktop, States::NONE).ground();
            [colour.red, colour.green, colour.blue, 255]
        };
        let pixel = |pixels: &[u8], (x, y): (u32, u32)| {
            let at = usize::try_from((y * MINIATURE.0 + x) * 4).unwrap();
            [pixels[at], pixels[at + 1], pixels[at + 2], pixels[at + 3]]
        };
        // A corner of the background, clear of the window and the bar.
        let (top_left, bottom_right) = ((1, 1), (MINIATURE.0 - 2, MINIATURE.1 * 80 / 100));
        assert_eq!(pixel(&pictures[0], top_left), ground(&dark));
        assert_eq!(pixel(&pictures[1], top_left), ground(&light));
        assert_eq!(pixel(&pictures[2], top_left), ground(&light), "light above");
        assert_eq!(
            pixel(&pictures[2], bottom_right),
            ground(&dark),
            "dark below"
        );
        assert_ne!(ground(&dark), ground(&light));
    }

    #[test]
    fn the_applications_are_those_the_system_sets_named_in_the_users_language() {
        let config = folder();
        let data = folder();
        let applications = data.path().join("applications");
        fs::create_dir_all(&applications).unwrap();
        fs::write(
            config.path().join("mimeapps.list"),
            "[Default Applications]
x-scheme-handler/https=browser.desktop
inode/directory=missing.desktop
",
        )
        .unwrap();
        fs::write(
            applications.join("browser.desktop"),
            "[Desktop Entry]
Name=Browser
Name[pl]=Przeglądarka
Icon=browser
",
        )
        .unwrap();
        let places = ([config.path().to_owned()], [data.path().to_owned()]);
        let mut icons = omorfos_icons::Icons::new(Vec::new());
        let openers = openers(
            (&places.0, &places.1),
            &["pl".to_owned()],
            &polish(),
            &mut icons,
        );
        assert_eq!(openers.len(), defaults::KINDS.len());
        assert_eq!(openers[0].kind, "Internet");
        assert_eq!(openers[0].name.as_deref(), Some("Przeglądarka"));
        assert_eq!(openers[0].icon, None, "no icon of that name installed");
        assert_eq!(openers[1].name, None, "an entry that is not there");
        assert_eq!(openers[2].name, None, "none set");
    }

    #[test]
    fn why_a_choice_was_refused_is_said_whole_in_the_users_language() {
        use omorfos_config::edit::Refused;
        // Each in Polish, and in English as omorfosctl says it, the key or
        // the parser's words in it as they are.
        let all = [
            Refused::Unread("x".to_owned()),
            Refused::TooLarge(1024),
            Refused::Mistaken("x".to_owned()),
            Refused::Unreadable("x".to_owned()),
            Refused::Unsafe,
            Refused::Unparsed("x".to_owned()),
            Refused::Documents,
            Refused::NoRoom,
            Refused::NoKey,
            Refused::Twice("appearance".to_owned()),
            Refused::Written("appearance".to_owned()),
        ];
        for why in &all {
            let (polish, english) = (refusal(why, &polish()), refusal(why, &english()));
            assert_eq!(english, why.to_string());
            assert_ne!(polish, english, "{why:?}");
        }
        let written = refusal(&Refused::Written("appearance".to_owned()), &polish());
        assert!(written.starts_with("`appearance`"), "{written}");
        // The system's own words, as they are.
        let why = Refused::Unwritten("full".to_owned());
        assert_eq!(refusal(&why, &polish()), why.to_string());
    }

    #[test]
    fn a_config_yaml_that_cannot_be_read_is_said_so_in_the_users_language() {
        // A directory where config.yaml would be, and one too large to read:
        // why, in Polish, the system's own words alone after it (the review
        // of the three cards, as its verifier found).
        let config = folder();
        fs::create_dir(config.path().join("config.yaml")).unwrap();
        let light = Choice::Scheme(SchemeChoice::Light);
        let said = save(config.path(), light, (&[], &polish())).unwrap_err();
        assert!(
            said.starts_with("config.yaml pozostał bez zmian: nie da się odczytać pliku: "),
            "{said}"
        );
        let large = folder();
        let text = "#".repeat(2 * 1024 * 1024);
        fs::write(large.path().join("config.yaml"), text).unwrap();
        let said = save(large.path(), light, (&[], &polish())).unwrap_err();
        assert!(!said.contains("file is larger"), "{said}");
        assert!(said.contains("KiB"), "{said}");
    }

    #[test]
    fn what_the_card_says_is_said_in_the_users_language() {
        let said = said(&polish());
        assert_eq!(said.finish, "Gotowe");
        assert_eq!(said.schemes[2], "Wraz z porą dnia");
        assert_eq!(super::said(&english()).title, "Welcome to omorfos");
        // Its greeting names no button it has not: Skip is gone.
        let greeting = (super::said(&english()).greeting, said.greeting);
        assert!(!greeting.0.contains("Skip"), "{}", greeting.0);
        assert!(!greeting.1.contains("Pomiń"), "{}", greeting.1);
    }
}
