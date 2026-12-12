//! Server-side decorations: negotiation and how windows sit in their frames.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use wayland_protocols::xdg::decoration::zv1::client::zxdg_toplevel_decoration_v1::Mode;
use wayland_protocols::xdg::shell::client::xdg_toplevel::State;

use std::time::Duration;

use crate::common::{
    Client, Event, FOUR_WORKSPACES, HEIGHT, Session, Toplevel, WIDTH, between, half_way,
};
use crate::windows::{BACKGROUND, BLUE, RED, shaded};

/// The default theme's frame: a 1 pixel border and a 48 pixel titlebar.
const BORDER: i32 = 1;
const TITLEBAR: i32 = 48;

/// A theme whose frames have no hairline round them.
const BARE: &str = "window { border: none; }\n";

#[test]
fn a_window_that_asks_is_told_the_compositor_decorates_it() {
    let mut session = Session::new();
    let mut client = session.connect();

    session.open_decorated(&mut client, "foot", (200, 100), RED);

    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: true }),
        "{events:?}"
    );
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert!(frame.decoration.is_some());
    assert_eq!(frame.geometry.size.width, 200 + 2 * BORDER.unsigned_abs());
    assert_eq!(
        frame.geometry.size.height,
        100 + (TITLEBAR + BORDER).unsigned_abs()
    );
}

#[test]
fn a_window_that_does_not_ask_is_left_undecorated() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "gtk", (200, 100), RED);
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert_eq!(frame.decoration, None);
    assert_eq!(session.draw().at(0, 0), RED);
}

#[test]
fn a_decorated_window_is_drawn_inside_its_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);

    let picture = session.draw();
    assert_eq!(
        picture.at(BORDER, TITLEBAR),
        RED,
        "the window starts below the titlebar"
    );
    // Its bottom corners are rounded with the frame's; see `corners`.
    assert_eq!(picture.at(BORDER + 199, TITLEBAR + 80), RED, "its far edge");
    assert_eq!(picture.at(BORDER + 100, TITLEBAR + 99), RED, "its last row");
    let beside = picture.at(BORDER + 210, TITLEBAR + 50);
    assert!(shaded(beside, BACKGROUND), "beside it: {beside:#x}");
}

#[test]
fn a_program_that_says_it_draws_its_own_titlebar_is_left_to() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = client.toplevel_uncommitted("code", "");
    let decoration = client.decoration(&window);
    decoration.set_mode(Mode::ClientSide);
    window.surface.commit();
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: false }),
        "{events:?}"
    );

    client.fill(&window.surface, (200, 100), RED);
    session.roundtrip(&mut client);
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert_eq!(frame.decoration, None, "with no frame of ours round it");
    assert_eq!(session.draw().at(0, 0), RED, "nor a second titlebar");
}

#[test]
fn a_program_that_takes_back_what_it_said_before_it_is_shown_is_decorated() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = client.toplevel_uncommitted("unsure", "");
    let decoration = client.decoration(&window);
    decoration.set_mode(Mode::ClientSide);
    decoration.unset_mode();
    window.surface.commit();
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: true }),
        "{events:?}"
    );
    client.fill(&window.surface, (200, 100), RED);
    session.roundtrip(&mut client);
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert!(frame.decoration.is_some());
}

#[test]
fn a_program_a_rule_frames_is_told_the_compositor_decorates_it_whatever_it_prefers() {
    let rule = "rules:\n  - match: { app_id: code }\n    decorations: true\n";
    let mut session = Session::with_config(&[("rules.yaml", rule)]);
    let mut client = session.connect();
    let window = client.toplevel_uncommitted("code", "");
    let decoration = client.decoration(&window);
    decoration.set_mode(Mode::ClientSide);
    window.surface.commit();
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: true }),
        "{events:?}"
    );
    assert!(
        !events.contains(&Event::Decoration { server_side: false }),
        "and not that it draws its own: {events:?}"
    );
    client.fill(&window.surface, (200, 100), RED);
    session.roundtrip(&mut client);
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert!(frame.decoration.is_some(), "framed, as it was told");
}

#[test]
fn a_program_that_names_itself_after_it_asks_is_framed_as_a_rule_for_its_name_says() {
    let rule = "rules:\n  - match: { app_id: code }\n    decorations: true\n";
    let mut session = Session::with_config(&[("rules.yaml", rule)]);
    let mut client = session.connect();
    // It asks to draw its own titlebar before it has a name, and is named
    // only then, before its first commit.
    let window = client.toplevel_uncommitted("", "");
    let decoration = client.decoration(&window);
    decoration.set_mode(Mode::ClientSide);
    window.role.set_app_id("code".to_owned());
    window.surface.commit();
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: true }),
        "{events:?}"
    );
    client.fill(&window.surface, (200, 100), RED);
    session.roundtrip(&mut client);
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert!(frame.decoration.is_some(), "framed, as the rule says");
}

#[test]
fn a_program_a_rule_leaves_bare_is_told_it_draws_its_own_titlebar() {
    let rule = "rules:\n  - match: { app_id: foot }\n    decorations: false\n";
    let mut session = Session::with_config(&[("rules.yaml", rule)]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: false }),
        "{events:?}"
    );
    assert!(
        !events.contains(&Event::Decoration { server_side: true }),
        "{events:?}"
    );
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert_eq!(frame.decoration, None, "bare, as it was told");
}

#[test]
fn a_window_shown_without_a_frame_that_asks_then_is_told_it_draws_its_own() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "late", (200, 100), RED);
    client.take_events();
    // Asking only once it is up, it is told what it has, which is no frame.
    let _decoration = client.decoration(&window);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::Decoration { server_side: false }),
        "{events:?}"
    );
    assert!(
        !events.contains(&Event::Decoration { server_side: true }),
        "{events:?}"
    );
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert_eq!(frame.decoration, None);
}

#[test]
fn a_window_that_is_shown_keeps_the_frame_it_was_shown_in_whatever_it_asks_then() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = client.toplevel_uncommitted("picky", "");
    let decoration = client.decoration(&window);
    window.surface.commit();
    session.roundtrip(&mut client);
    client.fill(&window.surface, (200, 100), RED);
    session.roundtrip(&mut client);
    client.take_events();

    // Asking once the window is up, or withdrawing the preference, is
    // answered, and with what it has: its frame does not come and go.
    decoration.set_mode(Mode::ClientSide);
    session.roundtrip(&mut client);
    decoration.unset_mode();
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        !events.contains(&Event::Decoration { server_side: false }),
        "{events:?}"
    );
    let frame = session.compositor().desktop().frames().next().unwrap();
    assert!(frame.decoration.is_some());
}

#[test]
fn a_maximized_decorated_window_is_given_the_space_inside_the_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (200, 100), RED);
    client.take_events();

    window.role.set_maximized();
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);

    let inside = (WIDTH - 2 * BORDER, HEIGHT - TITLEBAR - BORDER);
    assert_eq!(
        client.last_configure(),
        (inside, vec![State::Maximized, State::Activated])
    );
}

#[test]
fn a_window_that_resizes_itself_keeps_that_size_when_restored_from_maximized() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "terminal", (200, 100), RED);

    client.fill(&window.surface, (300, 150), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    window.role.set_maximized();
    session.roundtrip(&mut client);
    client.fill(&window.surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    client.take_events();

    window.role.unset_maximized();
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    assert_eq!(
        client.last_configure(),
        ((300, 150), vec![State::Activated])
    );
}

#[test]
fn a_stale_size_still_in_flight_is_not_mistaken_for_a_resize() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (200, 100), RED);
    window.role.set_maximized();
    session.roundtrip(&mut client);
    client.fill(&window.surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    client.take_events();

    // The client asks to be restored and, before it hears back, commits
    // another frame at the maximized size.
    window.role.unset_maximized();
    client.fill(&window.surface, (WIDTH, HEIGHT), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);

    assert_eq!(
        client.last_configure(),
        ((200, 100), vec![State::Activated])
    );
}

/// Colours as `0xAARRGGBB`: a hairline some of these tests give a frame,
/// which the default theme's, being seen through, is not told from what
/// is under it by; and the default theme's titlebar, which is glass,
/// solid in its colour where what is behind is not blurred.
const HAIRLINE: u32 = 0xff22_2e57;

/// A theme whose frames have that hairline round them.
const EDGED: &str = "window { border: 1px solid #222e57; }\n";

/// Whether a pixel is lighter than the desktop's ground in red, green and
/// blue, as the default theme's hairline is over it, and over the shadow
/// a window casts on it.
fn lit(pixel: u32) -> bool {
    let channels = pixel.to_be_bytes().into_iter().skip(1);
    let ground = BACKGROUND.to_be_bytes().into_iter().skip(1);
    channels.zip(ground).all(|(pixel, ground)| pixel > ground)
}
const FOCUSED_TITLEBAR: u32 = 0xff14_1c38;
const UNFOCUSED_TITLEBAR: u32 = 0xff10_172f;

#[test]
fn a_theme_may_take_the_hairline_from_a_frame() {
    let mut session = Session::with_config(&[("theme.css", BARE)]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);

    let picture = session.draw();
    // The frame is 200 by 148: a 48 pixel titlebar, then the window, with
    // nothing round it.
    assert_eq!(
        picture.at(190, 24),
        FOCUSED_TITLEBAR,
        "titlebar, clear of the title"
    );
    assert_eq!(picture.at(0, 60), RED, "the window, to the frame's left");
    assert_eq!(picture.at(199, 60), RED, "and to its right");
    assert_eq!(picture.at(100, 147), RED, "and to the foot of it");
    // Beyond the frame there is only its shadow.
    for (x, y, place) in [
        (0, 0, "the top corners are rounded"),
        (200, 60, "nothing beyond the frame"),
        (100, 148, "nothing below it"),
    ] {
        let seen = picture.at(x, y);
        assert!(shaded(seen, BACKGROUND), "{place}: {seen:#x}");
    }
}

#[test]
fn a_decorated_frame_is_drawn_with_a_titlebar_and_a_hairline_round_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);
    let frame = session.compositor().desktop().frames().next().unwrap();
    let size = frame.geometry.size;
    assert_eq!((size.width, size.height), (202, 149), "larger by it");

    // Light, seen through: over the desktop, a little lighter than it.
    let picture = session.draw();
    for (x, y, side) in [
        (100, 0, "along the top"),
        (0, 60, "left border"),
        (201, 60, "right border"),
        (100, 148, "bottom border"),
    ] {
        let seen = picture.at(x, y);
        assert!(lit(seen) && seen != RED, "{side}: {seen:#x}");
    }
    assert_eq!(picture.at(1, 60), RED, "and the window within");
    let beyond = picture.at(202, 60);
    assert!(shaded(beyond, BACKGROUND), "{beyond:#x}");
}

#[test]
fn the_title_is_written_on_the_titlebar() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (300, 100), RED);

    let picture = session.draw();
    // In the middle of it.
    let title_area = (100..200).flat_map(|x| (14..34).map(move |y| (x, y)));
    let inked = title_area
        .filter(|(x, y)| picture.at(*x, *y) != FOCUSED_TITLEBAR)
        .count();
    assert!(
        inked > 30,
        "expected glyphs on the window > titlebar, found {inked} changed pixels"
    );
}

#[test]
fn a_titlebar_is_as_tall_as_its_title_drawn_whole_and_no_less_than_the_theme_says() {
    let solid = "* { transition: none; }\n\
                 window > titlebar { background: #000000; backdrop-filter: none; \
                 box-shadow: none; }\n";
    // At 40pt a line is 66 tall, and the tab shown has a line of 2 under
    // it, so that with the border of 1 above them the titlebar is 69, not
    // the theme's 48 in which the title was cut across (ADR 136).
    let large = format!(
        "{solid}window > titlebar > tab {{ font-size: 40pt; color: #ffffff; }}\n\
         window > titlebar > controls > button.close {{ background: #00ff00; }}\n"
    );
    let mut session = Session::with_config(&[("theme.css", large.as_str())]);
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (300, 100), RED);
    window.role.set_title("Jog".to_owned());
    session.roundtrip(&mut client);
    let tall = 69;
    let picture = session.draw();
    // White ink, where neither the titlebar nor the window has any green.
    let ink = |y: i32| (100..202).any(|x| (picture.at(x, y) >> 8) & 0xff > 0x40);
    assert_eq!(
        picture.at(110, tall - 1),
        0xff00_0000,
        "the titlebar reaches 69"
    );
    assert!((1..tall).any(ink), "the title is written");
    assert!(!ink(1) && !ink(2), "clear of the titlebar's top");
    assert!(!ink(tall - 2) && !ink(tall - 1), "clear of its foot");
    assert_eq!(picture.at(150, tall + 5), RED, "the window under it");
    let large_close = close_rows(&picture, tall);
    client.take_events();
    window.role.set_maximized();
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let inside = (WIDTH - 2 * BORDER, HEIGHT - tall - BORDER);
    assert_eq!(client.last_configure().0, inside, "40pt");

    // Text smaller than the theme's height leaves the titlebar as tall as
    // that.
    let small = format!(
        "{solid}window > titlebar > tab {{ font-size: 6pt; }}\n\
         window > titlebar > controls > button.close {{ background: #00ff00; }}\n"
    );
    let mut session = Session::with_config(&[("theme.css", small.as_str())]);
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (300, 100), RED);
    // The close button keeps the size the theme gives it in its titlebar
    // of 48, in the middle of the taller one, rather than stretched down
    // it.
    let small_close = close_rows(&session.draw(), TITLEBAR);
    assert_eq!(
        large_close.len(),
        small_close.len(),
        "{large_close:?} {small_close:?}"
    );
    let middle = |rows: &[i32]| rows[0] + rows[rows.len() - 1];
    assert!(
        (tall - 2..=tall + 2).contains(&middle(&large_close)),
        "in the middle: {large_close:?}"
    );
    client.take_events();
    window.role.set_maximized();
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let inside = (WIDTH - 2 * BORDER, HEIGHT - TITLEBAR - BORDER);
    assert_eq!(client.last_configure().0, inside, "6pt");
}

/// The rows of a titlebar `tall` at the top left of the screen that its
/// close button, filled with green by the theme, is drawn in.
fn close_rows(picture: &crate::common::Picture, tall: i32) -> Vec<i32> {
    let green = |pixel: u32| (pixel >> 8) & 0xff > 0xc0 && (pixel >> 16) & 0xff < 0x40;
    (1..tall)
        .filter(|y| (1..100).any(|x| green(picture.at(x, *y))))
        .collect()
}

/// The titlebar of a window at the top left of the screen, as far as 300
/// pixels across, as `title` is drawn on it once its program has named the
/// window so.
fn titlebar_titled(
    session: &mut Session,
    client: &mut Client,
    window: &Toplevel,
    title: &str,
) -> Vec<u32> {
    window.role.set_title(title.to_owned());
    session.roundtrip(client);
    let picture = session.draw();
    let titlebar = (1..47).flat_map(|y| (1..299).map(move |x| (x, y)));
    titlebar.map(|(x, y)| picture.at(x, y)).collect()
}

#[test]
fn a_title_of_paragraphs_in_two_directions_is_written_on_the_titlebar_as_one_line() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (300, 100), RED);
    let first = titlebar_titled(&mut session, &mut client, &window, "foot window");

    // Each character that ends a paragraph, between left to right and
    // right to left, and with nothing before it: written as the same
    // title with a space for it is, which is not the title before.
    for end in [
        '\u{2029}', '\n', '\r', '\u{1c}', '\u{1d}', '\u{1e}', '\u{85}',
    ] {
        for (title, spaced) in [
            (
                "a window{end}\u{5d0}\u{5d1} and its title",
                "a window \u{5d0}\u{5d1} and its title",
            ),
            (
                "{end}\u{5d0}\u{5d1} a window and its title",
                " \u{5d0}\u{5d1} a window and its title",
            ),
        ] {
            let title = title.replace("{end}", &end.to_string());
            let seen = titlebar_titled(&mut session, &mut client, &window, &title);
            assert!(seen != first, "{title:?} is written, not the title before");
            let expected = titlebar_titled(&mut session, &mut client, &window, spaced);
            assert!(seen == expected, "{title:?} is written as {spaced:?}");
        }
    }
}

#[test]
fn a_title_embedded_too_deep_to_be_reordered_is_written_on_a_titlebar_too_narrow_for_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (200, 100), RED);
    let first = titlebar_titled(&mut session, &mut client, &window, "foot window");

    // Right to left 62 deep, as deep as levels go, then a number that
    // runs on past the titlebar's end, where its ellipsis is.
    let title = format!("1{}{}\u{5d0}", "\u{202b}".repeat(62), "1".repeat(300));
    let seen = titlebar_titled(&mut session, &mut client, &window, &title);
    assert!(seen != first, "it is written, not the title before");
    let plain = title.replace('\u{202b}', "");
    let expected = titlebar_titled(&mut session, &mut client, &window, &plain);
    assert!(seen == expected, "as it is without its embeddings");
}

#[test]
fn the_desktop_and_its_frames_are_drawn_light_when_the_configuration_asks() {
    let light = "appearance: { scheme: light }\n";
    // With no shadow, which would darken the cream by itself.
    let unshaded = "window { box-shadow: none; }\n";
    let mut session = Session::with_config(&[("config.yaml", light), ("theme.css", unshaded)]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);

    let picture = session.draw();
    let cream = 0xfffc_f7e3;
    assert_eq!(picture.at(600, 400), cream, "a warm cream behind");
    assert_eq!(picture.at(190, 14), 0xffff_fdf4, "the titlebar with focus");
    // Darker than the cream in red, green and blue, as navy seen through
    // it is, and not the window's red.
    let hairline = picture.at(0, 60);
    let channels = hairline.to_be_bytes().into_iter().skip(1);
    let under = u32::to_be_bytes(cream).into_iter().skip(1);
    let darker = channels.zip(under).all(|(pixel, cream)| pixel < cream);
    assert!(darker, "its hairline, navy seen through: {hairline:#x}");
}

/// `config.yaml` going by the sun on the equator, as far round as it is
/// noon now, or as far round again as it is midnight.
pub(crate) fn by_the_sun(noon: bool) -> String {
    let now = std::time::SystemTime::now();
    let seconds = now.duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
    #[expect(clippy::cast_precision_loss, reason = "the seconds of a day")]
    let hours = (seconds % 86_400) as f64 / 3600.0;
    let noon_here = (12.0 - hours) * 15.0;
    // Half way round from noon, within the same 360 degrees.
    let longitude = if noon {
        noon_here
    } else {
        (noon_here + 360.0) % 360.0 - 180.0
    };
    format!(
        "appearance: {{ scheme: auto, location: {{ latitude: 0, longitude: {longitude:.3} }} }}\n"
    )
}

/// The desktop's cream by day and navy by night.
const DAY: u32 = 0xfffc_f7e3;
const NIGHT: u32 = 0xff0c_1226;

#[test]
fn a_scheme_that_goes_by_the_sun_is_light_where_it_is_noon_and_dark_where_it_is_midnight() {
    for (noon, behind) in [(true, DAY), (false, NIGHT)] {
        let mut session = Session::with_config(&[("config.yaml", &by_the_sun(noon))]);
        assert_eq!(session.draw().at(600, 400), behind, "at noon: {noon}");
    }
}

#[test]
fn day_turns_into_night_over_a_minute_and_a_scheme_changed_by_hand_at_once() {
    let mut session = Session::with_config(&[("config.yaml", &by_the_sun(true))]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);
    let seen = |session: &mut Session| {
        let picture = session.draw();
        (picture.at(600, 400), picture.at(190, 14))
    };
    let (desktop, titlebar) = seen(&mut session);
    assert_eq!(desktop, DAY);

    session.write_config("config.yaml", &by_the_sun(false));
    session.compositor_mut().reload_config();
    session.step();
    assert_eq!(seen(&mut session), (DAY, titlebar), "drawn from the day");
    // A step on, and no sooner.
    let now = session.now;
    let due = session.compositor().deadline();
    let step = omorfos_config::STEP;
    assert!(
        due.is_some_and(|due| due > now && due <= now + step),
        "{due:?}"
    );

    session.advance(Duration::from_secs(30));
    let (half, half_titlebar) = seen(&mut session);
    assert!(between(half, DAY, NIGHT), "{half:#x}");
    assert!(
        between(half_titlebar, titlebar, FOCUSED_TITLEBAR),
        "{half_titlebar:#x}"
    );
    session.advance(Duration::from_secs(31));
    assert_eq!(seen(&mut session), (NIGHT, FOCUSED_TITLEBAR), "and night");
    assert_eq!(session.compositor().deadline(), None, "and no more to draw");

    // A scheme asked for by hand is there at once.
    session.write_config("config.yaml", "appearance: { scheme: light }\n");
    session.compositor_mut().reload_config();
    session.step();
    assert_eq!(seen(&mut session), (DAY, titlebar));
}

#[test]
fn a_frame_that_loses_focus_is_redrawn_in_the_unfocused_colours() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    session.open(&mut client, "second", (50, 50), RED);
    session
        .compositor_mut()
        .input(omorfos::Input::Motion { x: 600.0, y: 400.0 }, 0);

    let picture = session.draw();
    assert_eq!(picture.at(190, 14), UNFOCUSED_TITLEBAR);
}

#[test]
fn a_frame_gets_to_the_colours_of_its_focus_over_the_time_the_theme_gives() {
    let theme = "window, window > titlebar { transition: 100ms linear; }\n\
                 window { border: 1px solid #ff0000; }\n\
                 window:focus-within { border-color: #0000ff; }\n\
                 window > titlebar { background: #ff0000; }\n\
                 window:focus-within > titlebar { background: #0000ff; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    let (red, blue) = (0xffff_0000, 0xff00_00ff);
    let frame = |session: &mut Session| {
        let picture = session.draw();
        (picture.at(190, 14), picture.at(0, 100))
    };
    session.open_decorated(&mut client, "first", (200, 100), RED);
    // A window comes in over the same time, which is another test's.
    session.advance(Duration::from_millis(100));
    assert_eq!(frame(&mut session), (blue, blue), "in the colours of focus");
    assert_eq!(session.compositor_mut().deadline(), None);

    let start = session.now;
    session.open(&mut client, "second", (50, 50), RED);
    session
        .compositor_mut()
        .input(omorfos::Input::Motion { x: 600.0, y: 400.0 }, 0);
    session.step();
    assert_eq!(frame(&mut session), (blue, blue), "setting out");
    let again = session.compositor_mut().deadline();
    assert_eq!(again, Some(start + Duration::from_millis(16)));

    session.now = start + Duration::from_millis(50);
    session.step();
    let (titlebar, border) = frame(&mut session);
    assert!(half_way(titlebar), "{titlebar:#x}");
    assert!(half_way(border), "{border:#x}");

    session.now = start + Duration::from_millis(100);
    session.step();
    assert_eq!(frame(&mut session), (red, red), "arrived");
    assert_eq!(session.compositor_mut().deadline(), None, "and at rest");
    assert!(!session.draw().damaged, "and not drawn again");
}

#[test]
fn a_window_and_its_frame_come_onto_the_screen_over_the_time_the_theme_gives() {
    // As large as it is all the while, for its edges to be where they are.
    let theme = format!(
        "{EDGED}window {{ transition: 100ms linear; }}\n\
         @starting-style {{ window {{ scale: 1 }} }}\n"
    );
    let theme = theme.as_str();
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    // The titlebar, the border down the left and the window itself.
    let seen = |session: &mut Session| {
        let picture = session.draw();
        [picture.at(190, 14), picture.at(0, 100), picture.at(100, 80)]
    };
    session.open_decorated(&mut client, "first", (200, 100), RED);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not there yet");
    let start = session.now;
    let again = session.compositor_mut().deadline();
    assert_eq!(again, Some(start + Duration::from_millis(16)));

    session.advance(Duration::from_millis(50));
    let [titlebar, border, window] = seen(&mut session);
    assert!(
        between(titlebar, BACKGROUND, FOCUSED_TITLEBAR),
        "{titlebar:#x}"
    );
    assert!(between(border, BACKGROUND, HAIRLINE), "{border:#x}");
    assert!(between(window, BACKGROUND, RED), "{window:#x}");

    session.advance(Duration::from_millis(50));
    assert_eq!(seen(&mut session), [FOCUSED_TITLEBAR, HAIRLINE, RED]);
    assert_eq!(session.compositor_mut().deadline(), None, "and at rest");
    session.step();
    assert!(!session.draw().damaged, "and not drawn again");
}

#[test]
fn a_window_and_its_frame_grow_into_their_place_as_they_come() {
    // Seen whole as it comes, so that only its size changes.
    let theme = "window { transition: 100ms linear; box-shadow: none; }\n\
                 @starting-style { window { opacity: 1; scale: 50% } }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    // Near the right of the titlebar, and the middle of the window.
    let seen = |session: &mut Session| {
        let picture = session.draw();
        [picture.at(190, 14), picture.at(100, 80)]
    };
    session.open_decorated(&mut client, "first", (200, 100), RED);
    assert_eq!(seen(&mut session), [BACKGROUND, RED], "half as large");
    session.advance(Duration::from_millis(100));
    assert_eq!(seen(&mut session), [FOCUSED_TITLEBAR, RED], "all of it");
}

#[test]
fn a_window_and_its_frame_go_from_the_screen_over_the_time_the_theme_gives() {
    use omorfos_config::Action;

    // As large as it is all the while, for its edges to be where they are.
    let theme = format!(
        "{EDGED}window {{ transition: 100ms linear; }}\n\
         window:state(closing) {{ scale: 1 }}\n"
    );
    let theme = theme.as_str();
    let mut session =
        Session::with_config(&[("theme.css", theme), ("config.yaml", FOUR_WORKSPACES)]);
    let mut client = session.connect();
    // The titlebar, the border down the left and the window itself.
    let seen = |session: &mut Session| {
        let picture = session.draw();
        [picture.at(190, 14), picture.at(0, 100), picture.at(100, 80)]
    };
    let whole = [FOCUSED_TITLEBAR, HAIRLINE, RED];
    session.open_decorated(&mut client, "first", (200, 100), RED);
    session.advance(Duration::from_millis(100));
    assert_eq!(seen(&mut session), whole);

    // Minimized, it goes from the screen.
    session.compositor_mut().perform(&Action::Minimize);
    session.step();
    assert_eq!(seen(&mut session), whole, "still all there");
    let start = session.now;
    let again = session.compositor_mut().deadline();
    assert_eq!(again, Some(start + Duration::from_millis(16)));

    session.advance(Duration::from_millis(50));
    let [titlebar, border, window] = seen(&mut session);
    assert!(
        between(titlebar, BACKGROUND, FOCUSED_TITLEBAR),
        "{titlebar:#x}"
    );
    assert!(between(border, BACKGROUND, HAIRLINE), "{border:#x}");
    assert!(between(window, BACKGROUND, RED), "{window:#x}");

    session.advance(Duration::from_millis(50));
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "gone");
    assert_eq!(session.compositor_mut().deadline(), None, "and at rest");
    session.step();
    assert!(!session.draw().damaged, "and not drawn again");
}

#[test]
fn a_window_that_closes_fades_out_as_it_last_was() {
    let theme = "window { transition: 100ms linear; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "first", (200, 100), RED);
    session.advance(Duration::from_millis(100));
    assert_eq!(session.draw().at(100, 80), RED);

    // The program takes its window away, and keeps what it drew it from.
    window.role.destroy();
    window.xdg_surface.destroy();
    window.surface.destroy();
    session.roundtrip(&mut client);
    assert_eq!(session.draw().at(100, 80), RED, "still all there");

    session.advance(Duration::from_millis(50));
    let picture = session.draw();
    let (titlebar, inside) = (picture.at(190, 14), picture.at(100, 80));
    assert!(
        between(titlebar, BACKGROUND, UNFOCUSED_TITLEBAR)
            || between(titlebar, BACKGROUND, FOCUSED_TITLEBAR),
        "{titlebar:#x}"
    );
    assert!(between(inside, BACKGROUND, RED), "{inside:#x}");

    session.advance(Duration::from_millis(50));
    let picture = session.draw();
    assert_eq!(
        (picture.at(190, 14), picture.at(100, 80)),
        (BACKGROUND, BACKGROUND)
    );
}

#[test]
fn a_titlebar_the_theme_fills_with_a_gradient_runs_from_one_colour_to_the_other() {
    let theme = "* { transition: none; }\n\
                 window > titlebar, window:focus-within > titlebar { background: linear-gradient(to right, #f00, #00f); }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    let _window = session.open_decorated(&mut client, "first", (200, 100), RED);
    let picture = session.draw();
    // Along its top, above the title.
    let (left, right) = (picture.at(8, 4), picture.at(150, 4));
    let channel = |pixel: u32, shift: u32| (pixel >> shift) & 0xff;
    assert!(
        channel(left, 16) > 0xe0 && channel(left, 0) < 0x20,
        "{left:#x}"
    );
    assert!(channel(right, 16) < channel(right, 0), "bluer: {right:#x}");
    assert!(channel(right, 16) > 0x10, "but not yet blue: {right:#x}");
}

#[test]
fn a_window_that_closes_waits_as_long_as_its_theme_says_before_it_fades() {
    for (theme, half_way) in [
        ("window { transition: 100ms linear 100ms; }\n", 150),
        // One that only waits goes all at once once it has.
        ("window { transition: 0s 100ms; }\n", 100),
    ] {
        let mut session = Session::with_config(&[("theme.css", theme)]);
        let mut client = session.connect();
        let window = session.open_decorated(&mut client, "first", (200, 100), RED);
        session.advance(Duration::from_millis(200));
        assert_eq!(session.draw().at(100, 80), RED, "{theme}");

        window.role.destroy();
        window.xdg_surface.destroy();
        window.surface.destroy();
        session.roundtrip(&mut client);
        let start = session.now;
        session.now = start + Duration::from_millis(50);
        session.step();
        assert_eq!(session.draw().at(100, 80), RED, "waiting: {theme}");

        session.now = start + Duration::from_millis(half_way);
        session.step();
        let inside = session.draw().at(100, 80);
        if half_way == 150 {
            assert!(between(inside, BACKGROUND, RED), "{theme}: {inside:#x}");
        } else {
            assert_eq!(inside, BACKGROUND, "{theme}");
        }
        session.now = start + Duration::from_millis(200);
        session.step();
        assert_eq!(session.draw().at(100, 80), BACKGROUND, "gone: {theme}");
    }
}

#[test]
fn a_window_whose_program_has_gone_does_not_stop_the_screen_being_drawn() {
    let theme = "window { transition: 100ms linear; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    session.advance(Duration::from_millis(100));
    assert_eq!(session.draw().at(100, 80), RED);

    // Everything the program had goes with it, the memory its window was
    // drawn from included. Its frame is the compositor's and still fades.
    drop(client);
    session.eventually(|session| session.compositor().desktop().frames().count() == 0);
    let start = session.now;
    session.now = start + Duration::from_millis(50);
    session.step();
    let titlebar = session.draw().at(190, 14);
    assert_ne!(titlebar, BACKGROUND, "{titlebar:#x}");

    session.now = start + Duration::from_millis(200);
    session.step();
    assert_eq!(session.draw().at(190, 14), BACKGROUND);
}

#[test]
fn a_window_of_one_colour_fades_out_too() {
    let theme = "window { transition: 100ms linear; }\n";
    let mut session =
        Session::with_config(&[("theme.css", theme), ("config.yaml", FOUR_WORKSPACES)]);
    let mut client = session.connect();
    let window = client.toplevel("plain", "plain window");
    session.roundtrip(&mut client);
    client.fill_plain(&window.surface, (200, 100), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    session.advance(Duration::from_millis(100));
    let inside = |session: &mut Session| session.draw().at(20, 20);
    assert_eq!(inside(&mut session), RED);

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Minimize);
    session.step();
    session.advance(Duration::from_millis(50));
    let half = inside(&mut session);
    assert!(between(half, BACKGROUND, RED), "{half:#x}");
    session.advance(Duration::from_millis(50));
    assert_eq!(inside(&mut session), BACKGROUND);
}

/// The colours of a titlebar's buttons under the default theme: close,
/// minimize and maximize when their frame has focus, and all of them when
/// it has not.
const BUTTONS: [u32; 3] = [0xfff8_616d, 0xfffd_e047, 0xffa3_e635];
const PLAIN_BUTTON: u32 = 0xff2b_3a6b;

/// The middle of each button of a frame whose corner is at the screen's.
const CLOSE: (i32, i32) = (20, 24);
const MINIMIZE: (i32, i32) = (44, 24);
const MAXIMIZE: (i32, i32) = (68, 24);

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;

fn point(session: &mut Session, (x, y): (i32, i32)) {
    let (x, y) = (f64::from(x), f64::from(y));
    session
        .compositor_mut()
        .input(omorfos::Input::Motion { x, y }, 0);
}

/// Presses or lets go of a mouse button, at a time in thousandths of a
/// second.
fn button(session: &mut Session, button: u32, pressed: bool, time: u32) {
    let event = omorfos::Input::Button { button, pressed };
    session.compositor_mut().input(event, time);
}

fn click(session: &mut Session, at: (i32, i32)) {
    point(session, at);
    button(session, LEFT, true, 0);
    button(session, LEFT, false, 0);
    session.step();
}

/// Whether the first frame is maximized, and how many frames are showing.
fn frames(session: &Session) -> (bool, usize) {
    let mut frames = session.compositor().desktop().frames();
    let maximized = frames.next().is_some_and(|frame| frame.maximized);
    (maximized, session.compositor().desktop().frames().count())
}

#[test]
fn a_titlebar_has_buttons_that_close_make_fullscreen_and_minimize() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    client.take_events();
    let picture = session.draw();
    let shown = [CLOSE, MINIMIZE, MAXIMIZE].map(|(x, y)| picture.at(x, y));
    assert_eq!(shown, BUTTONS);

    // The third is for fullscreen: the window goes to a workspace of
    // its own, and comes back from it where it was.
    let places = |session: &Session| session.compositor().desktop().workspaces().count();
    click(&mut session, MAXIMIZE);
    assert!(first_frame(&session).fullscreen);
    assert_eq!(first_frame(&session).home, omorfos_core::Home::Solo);
    assert_eq!(places(&session), 2);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Fullscreen);
    session.step();
    assert!(!first_frame(&session).fullscreen, "and back again");
    assert_eq!(places(&session), 1);
    assert_eq!(frames(&session), (false, 1));

    click(&mut session, CLOSE);
    session.roundtrip(&mut client);
    assert!(
        client.take_events().contains(&Event::Close),
        "it is asked to"
    );
    assert_eq!(frames(&session).1, 1, "and is there until it does");

    click(&mut session, MINIMIZE);
    assert_eq!(frames(&session).1, 0, "put away");
}

#[test]
fn with_the_buttons_on_the_right_they_read_minimize_maximize_close_and_do_the_same() {
    let config = ("config.yaml", "appearance: { buttons: right }\n");
    let mut session = Session::with_config(&[config]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    client.take_events();
    // As at the left, mirrored, with close at the outer end: its middle
    // as far in from the frame's right edge as at the left from its left.
    let right = first_frame(&session).geometry.right();
    let right = i32::try_from(right).unwrap();
    let from_right = |(x, y): (i32, i32)| (right - x, y);
    let (close, maximize, minimize) = (
        from_right(CLOSE),
        from_right(MINIMIZE),
        from_right(MAXIMIZE),
    );
    let picture = session.draw();
    let shown = [close, minimize, maximize].map(|(x, y)| picture.at(x, y));
    assert_eq!(shown, BUTTONS);
    assert!(
        !BUTTONS.contains(&picture.at(CLOSE.0, CLOSE.1)),
        "nothing of them at the left"
    );

    click(&mut session, close);
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Close), "close closes");
    click(&mut session, maximize);
    assert!(
        first_frame(&session).fullscreen,
        "maximize makes it fullscreen"
    );
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Fullscreen);
    session.step();
    click(&mut session, minimize);
    assert_eq!(frames(&session).1, 0, "and minimize puts it away");
}

#[test]
fn the_buttons_go_to_the_other_side_at_once_when_the_setting_changes() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    let right = i32::try_from(first_frame(&session).geometry.right()).unwrap();
    let at_right = (right - CLOSE.0, CLOSE.1);
    let close = |session: &mut Session| {
        let picture = session.draw();
        (
            picture.at(CLOSE.0, CLOSE.1),
            picture.at(at_right.0, at_right.1),
        )
    };
    assert_eq!(close(&mut session).0, BUTTONS[0], "at the left first");
    // The window draws nothing meanwhile: its frame is the compositor's.
    session.write_config("config.yaml", "appearance: { buttons: right }\n");
    session.compositor_mut().reload_config();
    session.step();
    let (left, right) = close(&mut session);
    assert_eq!(right, BUTTONS[0], "at the right");
    assert_ne!(left, BUTTONS[0], "and gone from the left");
}

#[test]
fn a_button_does_nothing_unless_the_pointer_is_let_go_on_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    client.take_events();
    let before = session
        .compositor()
        .desktop()
        .frames()
        .next()
        .unwrap()
        .geometry;

    // Pressed on one and let go on another, or off them altogether.
    for elsewhere in [MAXIMIZE, (120, 14), (100, 80)] {
        point(&mut session, CLOSE);
        button(&mut session, LEFT, true, 0);
        point(&mut session, elsewhere);
        button(&mut session, LEFT, false, 0);
        session.step();
    }
    // Nor with another button of the mouse.
    point(&mut session, CLOSE);
    button(&mut session, RIGHT, true, 0);
    button(&mut session, RIGHT, false, 0);
    // Nor by being let go on one that was not pressed.
    point(&mut session, (100, 80));
    button(&mut session, LEFT, true, 0);
    point(&mut session, MINIMIZE);
    button(&mut session, LEFT, false, 0);
    session.roundtrip(&mut client);

    assert!(!client.take_events().contains(&Event::Close));
    assert_eq!(frames(&session), (false, 1));
    let after = session
        .compositor()
        .desktop()
        .frames()
        .next()
        .unwrap()
        .geometry;
    assert_eq!(after, before, "and the frame was not dragged about");
}

#[test]
fn the_buttons_are_coloured_with_the_pointer_on_any_whether_or_not_their_frame_has_focus() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    // Another window takes the focus, clear of the first one's titlebar.
    session.open(&mut client, "second", (50, 50), RED);
    point(&mut session, (600, 400));
    session.step();
    let buttons = |session: &mut Session| {
        let picture = session.draw();
        // Each beside its middle, clear of the sign on it.
        [CLOSE, MINIMIZE, MAXIMIZE].map(|(x, y)| picture.at(x - 6, y))
    };
    assert_eq!(buttons(&mut session), [PLAIN_BUTTON; 3]);

    // On one of them, all three are, each with a sign of what it does.
    point(&mut session, MAXIMIZE);
    session.step();
    assert_eq!(buttons(&mut session), BUTTONS);
    let picture = session.draw();
    for ((x, y), plain) in [CLOSE, MINIMIZE, MAXIMIZE].into_iter().zip(BUTTONS) {
        assert_ne!(picture.at(x, y), plain, "a sign on the one at {x}");
    }

    point(&mut session, (120, 14));
    session.step();
    assert_eq!(
        buttons(&mut session),
        [PLAIN_BUTTON; 3],
        "and not once left"
    );
}

#[test]
fn a_theme_can_style_the_button_under_the_pointer_apart_from_the_other_two() {
    let white = 0xffff_ffff;
    let theme = "window > titlebar > controls > button.close:hover { background: #fff; }";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    let buttons = |session: &mut Session| {
        let picture = session.draw();
        [CLOSE, MINIMIZE, MAXIMIZE].map(|(x, y)| picture.at(x - 6, y))
    };

    // On another of the three, the close button is as the built-in theme
    // has it with the pointer among them, and not as under the pointer.
    point(&mut session, MINIMIZE);
    session.step();
    assert_eq!(buttons(&mut session), BUTTONS);

    point(&mut session, CLOSE);
    session.step();
    let [close, minimize, maximize] = buttons(&mut session);
    assert_eq!(close, white, "the one under the pointer");
    assert_eq!([minimize, maximize], [BUTTONS[1], BUTTONS[2]]);
}

#[test]
fn two_presses_count_as_one_within_the_time_that_is_set() {
    let mut session = Session::with_config(&[("config.yaml", "mouse: { double_click: 600 }\n")]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    let title = (120, 14);
    let press = |session: &mut Session, time: u32| {
        point(session, title);
        button(session, LEFT, true, time);
        button(session, LEFT, false, time);
        session.step();
    };
    press(&mut session, 1000);
    press(&mut session, 1550);
    assert_eq!(frames(&session), (true, 1), "550 ms apart, within 600");
    press(&mut session, 5000);
    press(&mut session, 5700);
    assert_eq!(frames(&session), (true, 1), "700 ms apart are two");
}

#[test]
fn a_double_click_on_a_titlebar_maximizes_the_frame_and_another_puts_it_back() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    let title = (120, 14);
    let press = |session: &mut Session, at: (i32, i32), time: u32| {
        point(session, at);
        button(session, LEFT, true, time);
        button(session, LEFT, false, time);
        session.step();
    };

    press(&mut session, title, 1000);
    assert_eq!(frames(&session), (false, 1), "one click is not two");
    press(&mut session, title, 1300);
    assert_eq!(frames(&session), (true, 1));

    // Two clicks far apart in time are two clicks.
    press(&mut session, title, 5000);
    assert_eq!(frames(&session), (true, 1));
    // As are two that are far apart on the titlebar.
    press(&mut session, (300, 14), 5100);
    assert_eq!(frames(&session), (true, 1));
    // And two on different frames, if another is put in the way.
    press(&mut session, (300, 14), 5200);
    assert_eq!(frames(&session), (false, 1), "back as it was");

    let mut other = session.connect();
    session.open_decorated(&mut other, "second", (200, 100), RED);
    let second = session
        .compositor()
        .desktop()
        .frames()
        .last()
        .unwrap()
        .geometry;
    let on_second = (second.origin.x + 120, second.origin.y + 14);
    press(&mut session, on_second, 9000);
    press(&mut session, title, 9100);
    assert_eq!(
        frames(&session),
        (false, 2),
        "a click on each is not two on one"
    );
}

/// Where the pointer is put to open the menu of the first window: on its
/// title, clear of the buttons.
const TITLE: (i32, i32) = (120, 14);

/// Opens the menu of the window whose titlebar is at `at`, with a click of
/// the right button there.
fn open_window_menu(session: &mut Session, at: (i32, i32)) {
    point(session, at);
    button(session, RIGHT, true, 0);
    button(session, RIGHT, false, 0);
    session.step();
}

/// How tall a row of a menu is in the default theme.
const MENU_ROW: i32 = 32;

/// A point on a row of a menu opened at `at`. The rows are: close,
/// maximize, minimize, fullscreen, tile; then shade, keep above, show on
/// every workspace; then send to a workspace. Each is `MENU_ROW` tall,
/// inside the menu's border of 1, and the lines between the three groups
/// take 9 each.
fn row(at: (i32, i32), which: i32) -> (i32, i32) {
    (at.0 + 60, row_top(at, which) + MENU_ROW / 2)
}

/// A point `down` below `from`, a point on a row of the menu opened at
/// [`TITLE`], on the submenu that row opens: a screen 640 wide has no room
/// on the right for two panels 264 wide from 120, nor on the left, so it
/// is put at the screen's left edge, from 0 to 264, over the menu's left.
fn beside(from: (i32, i32), down: i32) -> (i32, i32) {
    (from.0 - 160, from.1 + down)
}

/// Chooses a row of the menu of the first window.
fn choose(session: &mut Session, which: i32) {
    open_window_menu(session, TITLE);
    click(session, row(TITLE, which));
}

fn first_frame(session: &Session) -> omorfos_core::Frame<'_> {
    session.compositor().desktop().frames().next().unwrap()
}

#[test]
fn a_right_click_on_a_titlebar_opens_a_menu_of_what_can_be_done_with_the_window() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    client.take_events();

    open_window_menu(&mut session, TITLE);
    let menu = session.draw().at(TITLE.0 + 200, TITLE.1 + 100);
    assert_ne!(menu, BACKGROUND, "a menu, where the pointer is");
    // A click beside it puts it away and does nothing else.
    click(&mut session, (600, 400));
    assert_eq!(session.draw().at(TITLE.0 + 200, TITLE.1 + 100), BACKGROUND);

    choose(&mut session, 1);
    assert!(first_frame(&session).maximized);
    // Its titlebar is now along the top of the screen, and the same row
    // puts the window back.
    choose(&mut session, 1);
    assert!(!first_frame(&session).maximized);

    choose(&mut session, 0);
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Close));

    choose(&mut session, 2);
    assert_eq!(frames(&session).1, 0, "minimized");
}

#[test]
fn a_window_can_be_rolled_up_into_its_titlebar_and_let_down_again() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    client.take_events();
    assert_eq!(first_frame(&session).geometry.size.height, 149);

    choose(&mut session, 5);
    assert!(first_frame(&session).standing.shaded);
    assert_eq!(first_frame(&session).geometry.size.height, 48);
    let picture = session.draw();
    assert_eq!(
        picture.at(190, 14),
        FOCUSED_TITLEBAR,
        "its titlebar is there"
    );
    assert_eq!(picture.at(100, 80), BACKGROUND, "and none of the window");

    // Nothing of the window is there to be clicked on, and it is not told
    // to be any other size.
    click(&mut session, (100, 80));
    session.roundtrip(&mut client);
    let told = client.take_events();
    let clicked = |event: &Event| matches!(event, Event::PointerButton { .. });
    assert!(!told.iter().any(clicked), "{told:?}");
    let resized =
        |event: &Event| matches!(event, Event::Configure { size, .. } if *size != (200, 100));
    assert!(!told.iter().any(resized), "{told:?}");

    // The same row lets it down.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Shade);
    session.step();
    assert!(!first_frame(&session).standing.shaded);
    assert_eq!(session.draw().at(100, 80), RED);
}

/// Where a row of a menu opened at `at` begins, down the screen.
fn row_top(at: (i32, i32), which: i32) -> i32 {
    let lines = (i32::from(which >= 5) + i32::from(which >= 8)) * 9;
    at.1 + 1 + which * MENU_ROW + lines
}

#[test]
fn the_menu_of_a_window_writes_its_keys_in_words_where_the_configuration_asks_for_words() {
    // The first row, close, is bound to Super+Shift+Q: its end drawn with
    // nothing bound, by signs, and in words, which reach further (#272).
    let close = "defaults: false\nbindings: [{ keys: Super+Shift+q, action: close }]\n";
    let row = |files: &[(&str, &str)]| {
        let mut session = Session::with_config(files);
        let mut client = session.connect();
        session.open_decorated(&mut client, "first", (200, 100), RED);
        open_window_menu(&mut session, TITLE);
        let picture = session.draw();
        let top = row_top(TITLE, 0);
        let place =
            (TITLE.0..TITLE.0 + 400).flat_map(|x| (top..top + MENU_ROW).map(move |y| (x, y)));
        place.map(|(x, y)| picture.at(x, y)).collect::<Vec<_>>()
    };
    let bare = row(&[("keys.yaml", "defaults: false\nbindings: []\n")]);
    // Where the row first differs from the one with nothing bound, from
    // the left: where its keys begin.
    let begun = |seen: Vec<u32>| {
        let tall = usize::try_from(MENU_ROW).unwrap();
        let differ = seen.iter().zip(&bare).position(|(seen, bare)| seen != bare);
        differ.map(|at| at / tall)
    };
    let signs = begun(row(&[("keys.yaml", close)])).expect("the keys");
    let words = ("config.yaml", "appearance: { key_names: words }\n");
    let words = begun(row(&[("keys.yaml", close), words])).expect("the keys");
    assert!(words + 30 < signs, "from {signs} to {words}");
}

/// The colour of a row of a menu opened at `at` at its far end, clear of
/// any label.
fn row_colour(picture: &crate::common::Picture, at: (i32, i32), which: i32) -> u32 {
    picture.at(at.0 + 230, row_top(at, which) + MENU_ROW / 2)
}

/// How many pixels of where the sign of a row of a menu opened at `at`
/// goes are not the colour of the row: the 16 across after the menu's
/// border of 1 and the row's padding of 8 at its start, and the whole of
/// the row.
fn signed(picture: &crate::common::Picture, at: (i32, i32), which: i32) -> usize {
    let (top, plain) = (row_top(at, which), row_colour(picture, at, which));
    let left = at.0 + 9;
    let place = (left..left + 16).flat_map(|x| (top..top + MENU_ROW).map(move |y| (x, y)));
    place.filter(|&(x, y)| picture.at(x, y) != plain).count()
}

/// Whether the sign of a row of a menu opened at `at` is on: in the
/// accent, cyan, green well over red, where the text's colour and the
/// menu's glass have them nearly alike.
fn sign_on(picture: &crate::common::Picture, at: (i32, i32), which: i32) -> bool {
    let top = row_top(at, which);
    let left = at.0 + 9;
    let place = (left..left + 16).flat_map(|x| (top..top + MENU_ROW).map(move |y| (x, y)));
    place.map(|(x, y)| picture.at(x, y)).any(|pixel| {
        let (red, green) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff);
        green > red + 0x40
    })
}

#[test]
fn the_menu_of_a_window_signs_what_each_row_does_and_lights_what_is_on() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);

    open_window_menu(&mut session, TITLE);
    let picture = session.draw();
    for which in 0..9 {
        assert!(signed(&picture, TITLE, which) > 10, "a sign on row {which}");
    }
    let toggles = [
        (1, "maximized"),
        (5, "shaded"),
        (6, "kept above"),
        (7, "on every"),
    ];
    for (which, what) in toggles {
        assert!(!sign_on(&picture, TITLE, which), "not {what}, so not lit");
    }
    click(&mut session, (600, 400));

    choose(&mut session, 6);
    choose(&mut session, 7);
    open_window_menu(&mut session, TITLE);
    let picture = session.draw();
    assert!(sign_on(&picture, TITLE, 6), "kept above, and lit");
    assert!(sign_on(&picture, TITLE, 7), "on every workspace, and lit");
    assert!(!sign_on(&picture, TITLE, 5), "but not shaded");
}

#[test]
fn a_window_kept_above_stays_over_the_one_that_is_clicked() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    choose(&mut session, 6);
    assert!(first_frame(&session).standing.above);

    // A second window opens over part of the first, and has focus.
    let mut other = session.connect();
    session.open_decorated(&mut other, "second", (200, 100), 0xff00_ff00);
    let frames: Vec<_> = session.compositor().desktop().frames().collect();
    let on_top = frames.last().unwrap().window().app_id.clone();
    assert_eq!(on_top, "first", "kept above the newer one");
    let second = frames[0].geometry;
    drop(frames);
    // Where the two overlap, the first is what shows.
    let shared = (second.origin.x + 60, second.origin.y + 60);
    assert_eq!(session.draw().at(shared.0, shared.1), RED);

    // Asked again, it is where any other window would be.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusNext);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::KeepAbove);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusNext);
    session.step();
    assert_eq!(session.draw().at(shared.0, shared.1), 0xff00_ff00);
}

#[test]
fn a_window_still_has_the_pointer_after_the_menu_of_another_was_used() {
    let mut session = Session::new();
    let mut terminal = session.connect();
    session.open_decorated(&mut terminal, "terminal", (200, 100), RED);
    // A browser, which draws its own titlebar, over part of the terminal.
    let mut browser = session.connect();
    session.open(&mut browser, "browser", (300, 200), 0xff00_ff00);
    let clear = (250, 180);
    let clicked = |browser: &mut Client, session: &mut Session| {
        click(session, clear);
        session.roundtrip(browser);
        let told = browser.take_events();
        told.iter()
            .any(|event| matches!(event, Event::PointerButton { .. }))
    };
    assert!(clicked(&mut browser, &mut session), "before");

    // The terminal is kept above, from its titlebar, and then not.
    choose(&mut session, 6);
    assert!(clicked(&mut browser, &mut session), "beside one kept above");
    choose(&mut session, 6);
    assert!(clicked(&mut browser, &mut session), "once it is not");
}

#[test]
fn a_window_can_be_shown_on_every_workspace_or_sent_to_one() {
    use omorfos_config::Action;

    let mut session = Session::with_workspaces();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);

    choose(&mut session, 7);
    assert!(first_frame(&session).standing.sticky);
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.step();
    assert_eq!(session.draw().at(100, 80), RED, "there too");
    session.compositor_mut().perform(&Action::Stick);
    session.compositor_mut().perform(&Action::PreviousWorkspace);
    session.step();
    assert_eq!(session.draw().at(100, 80), BACKGROUND, "left where it was");
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.settle();

    // The last row opens a list of the workspaces beside it, and the
    // third of those is where the window is sent.
    open_window_menu(&mut session, TITLE);
    let send = row(TITLE, 8);
    point(&mut session, send);
    session.step();
    click(&mut session, beside(send, 2 * MENU_ROW));
    assert_eq!(session.draw().at(100, 80), BACKGROUND, "gone from this one");
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.settle();
    assert_eq!(session.draw().at(100, 80), RED, "and on the third");
}

#[test]
fn a_window_is_made_fullscreen_from_the_menu_of_its_titlebar() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);

    choose(&mut session, 3);
    assert!(first_frame(&session).fullscreen);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
}

#[test]
fn a_window_is_put_in_a_half_of_the_screen_from_the_menu_of_its_titlebar() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);

    // The fifth row opens the halves beside it, and the second of those
    // is the right.
    open_window_menu(&mut session, TITLE);
    let tile = row(TITLE, 4);
    point(&mut session, tile);
    session.step();
    click(&mut session, beside(tile, MENU_ROW));

    let frame = first_frame(&session);
    assert_eq!(frame.home, omorfos_core::Home::Shared);
    assert_eq!(frame.geometry.origin.x, 320);
}

#[test]
fn a_window_is_put_beside_a_fullscreen_one_from_the_menu_of_its_titlebar() {
    use omorfos_config::{Action, WorkspaceNumber};

    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    session.open_decorated(&mut client, "second", (200, 100), RED);
    session.compositor_mut().perform(&Action::Fullscreen);
    let desk = Action::Workspace(WorkspaceNumber::clamped(1));
    session.compositor_mut().perform(&desk);
    session.settle();

    // Beside the last row are the one desktop, then the workspace the
    // second window has to itself, which has room for another.
    open_window_menu(&mut session, TITLE);
    let send = row(TITLE, 8);
    point(&mut session, send);
    session.step();
    click(&mut session, beside(send, MENU_ROW));

    let desktop = session.compositor().desktop();
    assert_eq!(desktop.active_workspace(), 1, "shown, with both on it");
    let halves: Vec<(i32, u32)> = desktop
        .frames()
        .map(|frame| (frame.geometry.origin.x, frame.geometry.size.width))
        .collect();
    assert_eq!(halves, [(0, 320), (320, 320)]);
}

#[test]
fn a_window_can_be_sent_to_a_new_workspace_from_its_titlebar() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "first", (200, 100), RED);
    assert_eq!(session.compositor().desktop().workspace_count(), 1);

    // Beside the last row: the one workspace there is, a line, and a new
    // one.
    open_window_menu(&mut session, TITLE);
    let send = row(TITLE, 8);
    point(&mut session, send);
    session.step();
    click(&mut session, beside(send, MENU_ROW + 9));

    assert_eq!(session.draw().at(100, 80), BACKGROUND, "gone from this one");
    assert_eq!(session.compositor().desktop().workspace_count(), 2);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::NextWorkspace);
    session.settle();
    assert_eq!(
        session.draw().at(100, 80),
        RED,
        "and on the one made for it"
    );
}

#[test]
fn decorations_are_repainted_only_when_something_about_them_changes() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "editor", (200, 100), RED);
    assert!(session.draw().damaged);

    session.step();
    assert!(!session.draw().damaged, "an unchanged frame is not redrawn");

    window.role.set_title("a different title".to_owned());
    session.roundtrip(&mut client);
    assert!(session.draw().damaged, "a new title repaints the titlebar");
}

#[test]
fn a_theme_change_restyles_existing_frames() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);

    session.write_config(
        "theme.css",
        "window { border-width: 4px; border-radius: 0; }\n\
         window:focus-within { border-color: #00ff00; }\n\
         window:focus-within > titlebar { background: #0000ff; color: #ffffff; }\n",
    );
    session.compositor_mut().reload_config();
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);

    let picture = session.draw();
    assert_eq!(
        picture.at(0, 0),
        0xff00_ff00,
        "square corners in the new border colour"
    );
    assert_eq!(picture.at(2, 60), 0xff00_ff00, "a wider border");
    assert_eq!(picture.at(190, 14), 0xff00_00ff);
}

/// As large as a program can say a window of four pixels is.
const ENORMOUS: (i32, i32) = (2_000_000_000, 2_000_000_000);

/// Opens a window that has four pixels to show and says they are `size`
/// units large, in a frame of ours if it is `decorated`.
fn open_said_to_be(session: &mut Session, client: &mut Client, size: (i32, i32), decorated: bool) {
    let window = client.toplevel_uncommitted("big", "big window");
    if decorated {
        client.decoration(&window);
    }
    window.surface.commit();
    session.roundtrip(client);
    client.fill_scaled(&window.surface, (4, 4), size, RED);
    session.roundtrip(client);
    session.roundtrip(client);
}

#[test]
fn a_window_said_to_be_enormous_is_kept_in_a_frame_that_can_be_drawn() {
    // What is behind the overview not blurred, which takes a while.
    let theme = "overview::backdrop { backdrop-filter: none; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    open_said_to_be(&mut session, &mut client, ENORMOUS, true);
    // Its frame is as large as one may be, and its program is told what
    // that leaves it.
    let most = omorfos_core::Desktop::MOST_SIDE;
    let frame = first_frame(&session).geometry.size;
    assert_eq!((frame.width, frame.height), (most, most));
    let most = most.cast_signed();
    let (told, _) = client.last_configure();
    assert_eq!(told, (most - 2 * BORDER, most - TITLEBAR - BORDER));
    // Its titlebar is painted as wide as that and no wider, where one as
    // wide as was said took more memory than there is.
    let picture = session.draw();
    assert_eq!(picture.at(190, 14), FOCUSED_TITLEBAR);
    // Nothing that large is drawn, so in its frame there is nothing.
    let within = picture.at(100, 100);
    assert!(shaded(within, BACKGROUND), "{within:#x}");
    // And it is pictured small among the others, where it is as little.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Overview);
    session.step();
    drop(session.draw());
}

#[test]
fn a_window_with_no_frame_of_ours_said_to_be_enormous_does_not_stop_the_screen_being_drawn() {
    // What is behind the switcher not blurred, which takes a while.
    let theme = "switcher::backdrop { backdrop-filter: none; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    open_said_to_be(&mut session, &mut client, ENORMOUS, false);
    let most = omorfos_core::Desktop::MOST_SIDE;
    let frame = first_frame(&session).geometry.size;
    assert_eq!((frame.width, frame.height), (most, most));
    // The screen is drawn, with nothing of it: all of it would be red.
    assert_eq!(session.draw().at(100, 100), BACKGROUND);
    // Another window is drawn over it as over any other.
    let mut other = session.connect();
    session.open(&mut other, "small", (200, 100), BLUE);
    let frames = session.compositor().desktop().frames();
    let small = frames
        .map(|frame| (frame.window().app_id.clone(), frame.geometry.origin))
        .find(|(name, _)| name == "small");
    let (_, inside) = small.unwrap();
    let picture = session.draw();
    assert_eq!(picture.at(inside.x + 10, inside.y + 10), BLUE);
    // And both are pictured small while one is chosen.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::SwitchWindows);
    session.step();
    drop(session.draw());
}

#[test]
fn a_surface_said_to_be_enormous_is_left_out_of_what_its_window_shows() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (200, 100), RED);
    // Two parts of the window, each one pixel of blue, which any renderer
    // can draw however large it is said to be: over its left, one said to
    // be taller than anything is; and beside that, one as tall as a frame
    // may be and no taller.
    let most = omorfos_core::Desktop::MOST_SIDE.cast_signed();
    let enormous = client.surface();
    let _over_the_left = client.part_of(&enormous, &window.surface);
    client.fill_plain(&enormous, (50, ENORMOUS.1), BLUE);
    let tall = client.surface();
    let beside = client.part_of(&tall, &window.surface);
    beside.set_position(100, 0);
    client.fill_plain(&tall, (50, most), BLUE);
    window.surface.commit();
    session.roundtrip(&mut client);

    let picture = session.draw();
    assert_eq!(picture.at(10, 50), RED, "the enormous part is left out");
    let below = picture.at(10, 300);
    assert!(shaded(below, BACKGROUND), "below the window: {below:#x}");
    // The rest of what the window shows is drawn, the other part as far
    // as it reaches.
    assert_eq!(picture.at(110, 50), BLUE);
    assert_eq!(picture.at(110, 300), BLUE);
    assert_eq!(picture.at(160, 50), RED, "beside the parts");
}
