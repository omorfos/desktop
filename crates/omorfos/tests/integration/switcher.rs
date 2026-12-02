//! The switcher on `Alt+Tab`: the windows in the order they were last
//! used, walked through while Alt is held and chosen when it is let go.

use omorfos::Input;
use omorfos_config::{Action, Part, State, States, Theme};
use omorfos_core::geometry::Rect;
use smithay::input::keyboard::Keycode;

use crate::common::{Client, Event, Session, Toplevel, key};
use crate::windows::{BLUE, GREEN, RED};

const LEFT_BUTTON: u32 = 0x110;

/// The switcher in rows, which most of these are about.
const FLAT: (&str, &str) = ("config.yaml", "switcher: { style: flat }\n");

/// The switcher of windows on Alt+Tab, which these are about, where the
/// built-in bindings have the switcher of programs (ADR 125).
pub(crate) const ALT_TAB: (&str, &str) = (
    "keys.yaml",
    "bindings:\n  - { keys: Alt+Tab, action: switch_windows }\n  \
     - { keys: Alt+Shift+Tab, action: switch_windows_back }\n",
);

/// The screen behind the switcher dimmed but not blurred, which takes the
/// software renderer a while, for what is not about it.
const UNBLURRED: (&str, &str) = (
    "theme.css",
    "switcher::backdrop { backdrop-filter: none; }\n",
);

fn press(session: &mut Session, code: Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

fn tap(session: &mut Session, code: Keycode) {
    press(session, code, true);
    press(session, code, false);
}

/// How long Alt is held after Tab before the switcher is shown, and has
/// faded in, and a little more.
const SHOWN_AFTER: std::time::Duration = std::time::Duration::from_millis(330);

/// Holds Alt, taps Tab `times`, and lets go of Alt if `let_go`; or holds
/// it long enough for the switcher to be shown.
fn alt_tab(session: &mut Session, times: usize, let_go: bool) {
    press(session, key::ALT, true);
    for _ in 0..times {
        tap(session, key::TAB);
    }
    if let_go {
        press(session, key::ALT, false);
    }
    session.step();
    if !let_go {
        session.advance(SHOWN_AFTER);
    }
}

fn focused(session: &Session) -> Option<String> {
    let desktop = session.compositor().desktop();
    let window = desktop.focused().and_then(|id| desktop.window(id));
    window.map(|window| window.app_id.clone())
}

/// The windows the switcher shows, by name, and the one picked.
fn shown(session: &Session) -> Option<(Vec<String>, String)> {
    let layout = session.compositor().switcher_layout()?;
    let desktop = session.compositor().desktop();
    let name = |id| {
        desktop
            .window(id)
            .map(|window| window.app_id.clone())
            .unwrap_or_default()
    };
    let names = layout.items.iter().map(|item| name(item.window)).collect();
    let picked = layout
        .items
        .iter()
        .find(|item| item.picked)
        .map(|item| name(item.window))?;
    Some((names, picked))
}

/// Three windows, opened in turn, the last with focus, the switcher in
/// rows.
fn three() -> (Session, Client) {
    three_with(&[FLAT])
}

/// Three windows, opened in turn, the last with focus, with `files` as
/// the configuration, those on a diagonal larger than their places.
fn three_with(files: &[(&str, &str)]) -> (Session, Client) {
    let mut files = files.to_vec();
    files.push(ALT_TAB);
    let mut session = Session::with_config(&files);
    let mut client = session.connect();
    let size = if files.contains(&FLAT) {
        (200, 100)
    } else {
        (800, 500)
    };
    for (name, colour) in [("one", RED), ("two", BLUE), ("three", GREEN)] {
        session.open(&mut client, name, size, colour);
    }
    session.step();
    (session, client)
}

#[test]
fn one_alt_tab_goes_back_to_the_window_before_and_another_goes_back_again() {
    let (mut session, _client) = three();
    assert_eq!(focused(&session).as_deref(), Some("three"));
    alt_tab(&mut session, 1, true);
    assert_eq!(focused(&session).as_deref(), Some("two"));
    assert_eq!(shown(&session), None, "and the switcher has gone");
    alt_tab(&mut session, 1, true);
    assert_eq!(focused(&session).as_deref(), Some("three"));
}

#[test]
fn while_alt_is_held_tab_walks_every_window_and_the_order_stands_still() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let names = |names: [&str; 3]| names.map(str::to_owned).to_vec();
    assert_eq!(
        shown(&session),
        Some((names(["three", "two", "one"]), "two".to_owned()))
    );
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(
        shown(&session),
        Some((names(["three", "two", "one"]), "one".to_owned()))
    );
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(
        shown(&session).map(|(_, picked)| picked).as_deref(),
        Some("three"),
        "round"
    );
    tap(&mut session, key::TAB);
    press(&mut session, key::ALT, false);
    session.step();
    // "two", passed over, was not used: going back once more is "three".
    assert_eq!(focused(&session).as_deref(), Some("two"));
    alt_tab(&mut session, 2, true);
    assert_eq!(focused(&session).as_deref(), Some("one"));
    alt_tab(&mut session, 1, true);
    assert_eq!(focused(&session).as_deref(), Some("two"));
}

#[test]
fn alt_tab_is_the_switcher_of_programs_and_letting_go_of_alt_chooses() {
    // The built-in bindings: programs on Alt+Tab (ADR 125).
    let mut session = Session::with_config(&[FLAT]);
    let mut client = session.connect();
    for (name, colour) in [("one", RED), ("two", BLUE), ("three", GREEN)] {
        session.open(&mut client, name, (200, 100), colour);
    }
    session.step();
    press(&mut session, key::ALT, true);
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    session.step();
    session.advance(SHOWN_AFTER);
    assert_eq!(
        shown(&session).map(|(_, picked)| picked).as_deref(),
        Some("one"),
        "open while Alt is held"
    );
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("one"));
    assert_eq!(shown(&session), None);
    // Super+Tab is no longer bound.
    press(&mut session, key::SUPER, true);
    tap(&mut session, key::TAB);
    press(&mut session, key::SUPER, false);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("one"));
    drop(client);
}

#[test]
fn with_shift_it_opens_at_the_window_used_longest_ago_and_goes_back() {
    let (mut session, _client) = three();
    press(&mut session, key::ALT, true);
    press(&mut session, key::SHIFT, true);
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(
        shown(&session).map(|(_, picked)| picked).as_deref(),
        Some("one")
    );
    tap(&mut session, key::TAB);
    // Shift let go first leaves it open; Alt chooses.
    press(&mut session, key::SHIFT, false);
    session.step();
    assert_eq!(
        shown(&session).map(|(_, picked)| picked).as_deref(),
        Some("two")
    );
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("two"));
}

#[test]
fn escape_closes_it_as_it_was_and_the_arrows_and_enter_steer_it() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    tap(&mut session, key::ESCAPE);
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(
        focused(&session).as_deref(),
        Some("three"),
        "nothing chosen"
    );
    assert_eq!(shown(&session), None);

    alt_tab(&mut session, 1, false);
    for (code, picked) in [
        (key::RIGHT, "one"),
        (key::DOWN, "three"),
        (key::LEFT, "one"),
        (key::UP, "two"),
    ] {
        tap(&mut session, code);
        session.step();
        assert_eq!(
            shown(&session).map(|(_, picked)| picked).as_deref(),
            Some(picked)
        );
    }
    tap(&mut session, key::RIGHT);
    tap(&mut session, key::RETURN);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("one"), "chosen by Enter");
    // Letting go of Alt afterwards does nothing more.
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("one"));
}

#[test]
fn opened_by_something_other_than_a_key_it_waits_for_enter() {
    let (mut session, _client) = three_with(&[FLAT, UNBLURRED]);
    let corner = (crate::common::WIDTH - 3, crate::common::HEIGHT - 3);
    let open = session.draw().at(corner.0, corner.1);
    session.compositor_mut().perform(&Action::SwitchWindows);
    session.step();
    // Shown at once, with nothing held to let go, and faded in.
    session.advance(std::time::Duration::from_millis(130));
    let seen = session.draw().at(corner.0, corner.1);
    assert_ne!(seen, open, "shown at once");
    tap(&mut session, key::ALT);
    session.step();
    assert_eq!(
        shown(&session).map(|(_, picked)| picked).as_deref(),
        Some("two"),
        "still open"
    );
    session.compositor_mut().perform(&Action::SwitchWindowsBack);
    tap(&mut session, key::RETURN);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("three"));
}

#[test]
fn with_no_windows_there_is_nothing_to_open() {
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    alt_tab(&mut session, 1, false);
    assert_eq!(shown(&session), None);
    press(&mut session, key::ALT, false);
}

/// The middle of where a window's picture goes in its place.
fn picture(place: Rect, theme: &Theme) -> (i32, i32) {
    let style = theme.style(Part::SwitcherItem, States::NONE);
    let inset = style.inset();
    let width = place.size.width - inset.across();
    let tall = width * 10 / 16;
    let x = place.origin.x + (inset.left + width / 2).cast_signed();
    let y = place.origin.y + (inset.top + tall / 2).cast_signed();
    (x, y)
}

#[test]
fn each_window_is_shown_small_in_its_place_and_the_one_picked_is_set_apart() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let frame = session.draw();
    let theme = Theme::default();
    for (item, colour) in layout.items.iter().zip([GREEN, BLUE, RED]) {
        let place = item.place;
        let (x, y) = picture(place, &theme);
        assert_eq!(frame.at(x, y), colour, "{place:?}");
    }
    let picked = layout.items.iter().find(|item| item.picked).unwrap().place;
    let accent = theme
        .style(Part::SwitcherItem, States::NONE.with(State::Active))
        .border
        .left
        .color;
    let edge = frame.at(
        picked.origin.x,
        picked.origin.y + picked.size.height.cast_signed() / 2,
    );
    let argb = u32::from_be_bytes([accent.alpha, accent.red, accent.green, accent.blue]);
    assert_eq!(edge, argb, "the one picked has the accent round it");
    // Its picture is kept up to date while it is shown.
    session.send_frames(std::time::Duration::from_millis(16));
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_in_a_frame_of_ours_is_pictured_in_it_its_titlebar_above_what_it_draws() {
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open_decorated(&mut client, "two", (300, 200), BLUE);
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    // The frame, titlebar and all, made as small as fits the picture's room.
    let desktop = session.compositor().desktop();
    let framed = desktop.windows().find(|each| each.window.app_id == "two");
    let outer = desktop
        .frame_of(framed.unwrap().window.id)
        .unwrap()
        .geometry;
    let place = layout.items[0].place;
    let inset = theme.style(Part::SwitcherItem, States::NONE).inset();
    let across = f64::from(place.size.width - inset.across());
    let room = (
        f64::from(place.origin.x) + f64::from(inset.left),
        across * 10.0 / 16.0,
    );
    let factor = (across / f64::from(outer.size.width))
        .min(room.1 / f64::from(outer.size.height))
        .min(1.0);
    let shown = (
        f64::from(outer.size.width) * factor,
        f64::from(outer.size.height) * factor,
    );
    let left = room.0 + (across - shown.0) / 2.0;
    let top = f64::from(place.origin.y) + f64::from(inset.top) + (room.1 - shown.1) / 2.0;
    #[expect(clippy::cast_possible_truncation, reason = "on the screen")]
    let at = |x: f64, y: f64| (x.round() as i32, y.round() as i32);
    let frame = session.draw();
    // Its titlebar across the top, of glass over what is behind the
    // switcher, with its buttons and its title on it: not what the window
    // draws, which is one colour.
    let (from, upper) = at(left, top);
    let (to, lower) = at(left + shown.0, top + 40.0 * factor);
    let strip = (from, upper, to, lower);
    assert!(
        crate::capture::colours(&frame, strip) > 2,
        "its titlebar at the top"
    );
    let (x, y) = at(left + shown.0 / 2.0, top + 4.0);
    assert_ne!(frame.at(x, y), BLUE, "not what it draws");
    let (x, y) = at(left + shown.0 / 2.0, top + shown.1 * 3.0 / 4.0);
    assert_eq!(frame.at(x, y), BLUE, "what it draws under it");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_pictured_in_its_frame_while_its_frame_is_shown_blurs_nothing_again_when_nothing_changes()
 {
    use omorfos_ipc::{Client, Reply, Request};
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    session.blurring();
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open_decorated(&mut client, "two", (300, 200), BLUE);
    alt_tab(&mut session, 1, false);
    session.advance(std::time::Duration::from_millis(400));
    let mut peer = Client::connect(&session.listen()).unwrap();
    let mut drawn = |session: &mut Session| match session.ask(&mut peer, &Request::Frames) {
        Reply::Frames(frames) => frames[0].frames,
        other => unreachable!("{other:?}"),
    };
    // Its titlebar's glass is on the screen and in its picture at once.
    drop(session.draw());
    drop(session.draw());
    let settled = drawn(&mut session);
    drop(session.draw());
    assert_eq!(drawn(&mut session), settled, "a frame with nothing changed");
    press(&mut session, key::ALT, false);
}

#[test]
fn in_the_queue_a_window_in_a_frame_of_ours_is_pictured_in_it() {
    let mut session = Session::with_config(&[ALT_TAB, UNBLURRED]);
    let mut client = session.connect();
    // The one in front, picked by the first Tab, is the one before.
    session.open_decorated(&mut client, "one", (300, 200), BLUE);
    session.open(&mut client, "two", (200, 100), RED);
    alt_tab(&mut session, 1, false);
    session.advance(std::time::Duration::from_millis(300));
    let layout = session.compositor().switcher_layout().unwrap();
    let card = layout.items[0].place;
    let frame = session.draw();
    // Down the middle of the window in front, where its picture begins,
    // below the card's top: its titlebar first, then what it draws.
    let (x, y) = middle(card);
    let above = frame.at(x, card.origin.y);
    let begins = (card.origin.y..y).find(|row| frame.at(x, *row) != above);
    let begins = begins.expect("a picture in the card");
    let drawn = (begins..=y).find(|row| frame.at(x, *row) == BLUE);
    let titlebar = drawn.expect("what it draws, in the middle") - begins;
    assert!(titlebar > 10, "its titlebar first, {titlebar} rows of it");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_private_window_in_a_frame_of_ours_is_pictured_blank_without_its_frame_or_title() {
    let rules = "rules:\n  - match: { app_id: two }\n    private: true\n";
    let mut session = Session::with_config(&[ALT_TAB, FLAT, ("rules.yaml", rules)]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open_decorated(&mut client, "two", (300, 200), BLUE);
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    let place = layout.items[0].place;
    let style = theme.style(Part::SwitcherItem, States::NONE);
    let inset = style.inset();
    let room = (
        place.origin.x + inset.left.cast_signed(),
        place.origin.y + inset.top.cast_signed(),
        place.origin.x + (place.size.width - inset.right).cast_signed(),
        place.origin.y + (inset.top + (place.size.width - inset.across()) * 10 / 16).cast_signed(),
    );
    // The user sees it in its frame; a picture of the screen, nothing of
    // it but the blank, and no title on a titlebar.
    let screen = session.draw();
    assert!(
        crate::capture::colours(&screen, room) > 2,
        "framed on the screen"
    );
    let shot = crate::capture::photographed(&mut session);
    let (x, y) = picture(place, &theme);
    assert_eq!(shot.at(x, y), blank(&theme), "blank in a picture");
    let ground = style.ground();
    let around = u32::from_be_bytes([ground.alpha, ground.red, ground.green, ground.blue]);
    let seen = (room.1..room.3).flat_map(|y| (room.0..room.2).map(move |x| (x, y)));
    let mut seen: Vec<u32> = seen.map(|(x, y)| shot.at(x, y)).collect();
    seen.sort_unstable();
    seen.dedup();
    seen.retain(|colour| ![blank(&theme), around].contains(colour));
    assert!(
        seen.is_empty(),
        "nothing of its frame in a picture: {seen:08x?}"
    );
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_blurred_by_a_rule_in_a_frame_of_ours_is_pictured_without_its_frame() {
    let rules = "rules:\n  - match: { app_id: two }\n    private: blur\n";
    let mut session = Session::with_config(&[ALT_TAB, FLAT, ("rules.yaml", rules)]);
    session.blurring();
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open_decorated(&mut client, "two", (300, 200), BLUE);
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    let place = layout.items[0].place;
    let inset = theme.style(Part::SwitcherItem, States::NONE).inset();
    let across = place.size.width - inset.across();
    let room = (
        place.origin.x + inset.left.cast_signed(),
        place.origin.y + inset.top.cast_signed(),
        place.origin.x + (inset.left + across).cast_signed(),
        place.origin.y + (inset.top + across * 10 / 16).cast_signed(),
    );
    let shot = crate::capture::photographed(&mut session);
    // Blurred, it is shades of what it draws and of the switcher round it;
    // a titlebar would bring its title, written light.
    let light = |colour: u32| {
        colour.to_be_bytes()[1..]
            .iter()
            .all(|channel| *channel > 0xa0)
    };
    let seen = (room.1..room.3).flat_map(|y| (room.0..room.2).map(move |x| (x, y)));
    let titled = seen.filter(|(x, y)| light(shot.at(*x, *y))).count();
    assert_eq!(titled, 0, "no title of a titlebar in a picture");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_rolled_up_into_its_titlebar_is_pictured_as_its_titlebar_alone() {
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open_decorated(&mut client, "two", (300, 200), BLUE);
    session.compositor_mut().perform(&Action::Shade);
    session.roundtrip(&mut client);
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    let place = layout.items[0].place;
    let inset = theme.style(Part::SwitcherItem, States::NONE).inset();
    let across = place.size.width - inset.across();
    let room = (
        place.origin.x + inset.left.cast_signed(),
        place.origin.y + inset.top.cast_signed(),
        place.origin.x + (inset.left + across).cast_signed(),
        place.origin.y + (inset.top + across * 10 / 16).cast_signed(),
    );
    let frame = session.draw();
    // Its titlebar, with its buttons and title, and nothing of what it draws.
    assert!(crate::capture::colours(&frame, room) > 2, "its titlebar");
    let seen = (room.1..room.3).flat_map(|y| (room.0..room.2).map(move |x| (x, y)));
    let drawn = seen.filter(|(x, y)| frame.at(*x, *y) == BLUE).count();
    assert_eq!(drawn, 0, "nothing of what it draws");
    press(&mut session, key::ALT, false);
}

#[test]
fn in_the_queue_the_highlight_is_round_a_framed_windows_picture_with_no_gap() {
    let mut session = Session::with_config(&[ALT_TAB, UNBLURRED]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "one", (300, 200), BLUE);
    session.open(&mut client, "two", (200, 100), RED);
    alt_tab(&mut session, 1, false);
    session.advance(std::time::Duration::from_millis(300));
    let layout = session.compositor().switcher_layout().unwrap();
    let card = layout.items[0].place;
    let frame = session.draw();
    let theme = Theme::default();
    let accent = theme
        .style(Part::SwitcherItem, States::NONE.with(State::Active))
        .border
        .left
        .color;
    let accent = u32::from_be_bytes([accent.alpha, accent.red, accent.green, accent.blue]);
    // Across its middle, from the highlight's edge: its picture at once,
    // the card cut to the frame's shape, not the window's within it.
    let (_, y) = middle(card);
    let right = card.origin.x + card.size.width.cast_signed();
    let edge = (card.origin.x..right).find(|x| frame.at(*x, y) == accent);
    let edge = edge.expect("the highlight");
    let past = (edge..right).find(|x| frame.at(*x, y) != accent).unwrap();
    let inside = frame.at(past, y);
    let gap = (past..right)
        .take_while(|x| frame.at(*x, y) == inside)
        .count();
    // The card's own room round any picture, and no more.
    let room = theme.style(Part::SwitcherWindow, States::NONE).padding.left;
    assert!(
        gap <= usize::try_from(room).unwrap(),
        "{gap} columns between the highlight and the picture, beyond its {room}"
    );
    press(&mut session, key::ALT, false);
}

/// The colour a private window is blank in, in a picture of the screen.
fn blank(theme: &Theme) -> u32 {
    let blank = theme.style(Part::Capture, States::NONE).ground();
    u32::from_be_bytes([blank.alpha, blank.red, blank.green, blank.blue])
}

/// Where the title of the window in a row's `place` is written, after its
/// icon.
fn title_in(place: Rect, theme: &Theme) -> (i32, i32, i32, i32) {
    let inset = theme.style(Part::SwitcherItem, States::NONE).inset();
    let tall = theme.font(Part::SwitcherTitle, States::NONE).size.get() * 5 / 3;
    let left = place.origin.x + (inset.left + tall + 8).cast_signed();
    let right = place.origin.x + (place.size.width - inset.right).cast_signed();
    let bottom = place.origin.y + (place.size.height - inset.bottom).cast_signed();
    (left, bottom - tall.cast_signed(), right, bottom)
}

#[test]
fn a_private_window_is_whole_on_the_screen_and_in_a_picture_neither_shown_nor_named() {
    let rules = "rules:\n  - match: { app_id: two }\n    private: true\n";
    let mut session = Session::with_config(&[ALT_TAB, FLAT, ("rules.yaml", rules)]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open(&mut client, "two", (200, 100), BLUE);
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    let (two, one) = (layout.items[0].place, layout.items[1].place);
    let screen = session.draw();
    let shot = crate::capture::photographed(&mut session);
    let at = |frame: &crate::common::Picture, place| {
        let (x, y) = picture(place, &theme);
        frame.at(x, y)
    };
    let written = |frame, place| crate::capture::colours(frame, title_in(place, &theme)) > 1;
    assert_eq!(at(&screen, two), BLUE, "the user sees the private one");
    assert!(written(&screen, two), "and its title");
    assert_eq!(at(&shot, two), blank(&theme), "a picture does not");
    assert!(!written(&shot, two), "nor its title");
    assert_eq!(at(&shot, one), RED, "but the other");
    assert!(written(&shot, one), "and its title");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_whose_title_comes_to_make_it_private_is_hidden_in_the_next_picture() {
    let rules = "rules:\n  - match: { title: '*Bank*' }\n    private: true\n";
    let mut session = Session::with_config(&[ALT_TAB, FLAT, ("rules.yaml", rules)]);
    let mut client = session.connect();
    let browser = session.open(&mut client, "browser", (200, 100), BLUE);
    session.open(&mut client, "notes", (200, 100), RED);
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    // Second, the notes having been used since.
    let place = layout.items[1].place;
    let shown = |session: &mut Session| {
        let shot = crate::capture::photographed(session);
        let (x, y) = picture(place, &theme);
        (
            shot.at(x, y),
            crate::capture::colours(&shot, title_in(place, &theme)) > 1,
        )
    };
    assert_eq!(shown(&mut session), (BLUE, true), "not private yet");
    browser.role.set_title("My Bank".to_owned());
    session.roundtrip(&mut client);
    assert_eq!(shown(&mut session), (blank(&theme), false), "private now");
    browser.role.set_title("News".to_owned());
    session.roundtrip(&mut client);
    assert_eq!(shown(&mut session), (BLUE, true), "and no longer");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_click_on_a_window_chooses_it_and_anywhere_else_closes_the_switcher() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let last = layout.items[2].place;
    let click = |session: &mut Session, (x, y): (i32, i32)| {
        let compositor = session.compositor_mut();
        compositor.input(
            Input::Motion {
                x: f64::from(x),
                y: f64::from(y),
            },
            0,
        );
        compositor.input(
            Input::Button {
                button: LEFT_BUTTON,
                pressed: true,
            },
            0,
        );
        compositor.input(
            Input::Button {
                button: LEFT_BUTTON,
                pressed: false,
            },
            0,
        );
        session.step();
    };
    click(&mut session, (last.origin.x + 20, last.origin.y + 20));
    assert_eq!(focused(&session).as_deref(), Some("one"));
    press(&mut session, key::ALT, false);

    alt_tab(&mut session, 1, false);
    click(&mut session, (2, 2));
    assert_eq!(shown(&session), None);
    assert_eq!(focused(&session).as_deref(), Some("one"), "nothing chosen");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_that_closes_while_it_is_open_is_taken_out() {
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    let mut client = session.connect();
    let one = session.open(&mut client, "one", (200, 100), RED);
    let two = session.open(&mut client, "two", (200, 100), BLUE);
    alt_tab(&mut session, 1, false);
    let close = |session: &mut Session, client: &mut Client, window: Toplevel| {
        window.role.destroy();
        window.xdg_surface.destroy();
        window.surface.destroy();
        session.roundtrip(client);
        session.step();
    };
    close(&mut session, &mut client, one);
    assert_eq!(
        shown(&session),
        Some((vec!["two".to_owned()], "two".to_owned()))
    );
    close(&mut session, &mut client, two);
    assert_eq!(shown(&session), None, "none left");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_minimized_window_chosen_comes_back_with_focus() {
    let (mut session, _client) = three();
    session.compositor_mut().perform(&Action::Minimize);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("two"));
    // "three" was used before "two" took over.
    alt_tab(&mut session, 1, true);
    assert_eq!(focused(&session).as_deref(), Some("three"));
}

#[test]
fn locking_the_session_closes_the_switcher() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let _locked = crate::lock::lock(&mut session);
    session.step();
    assert_eq!(shown(&session), None);
}

#[test]
fn a_button_let_go_while_it_is_open_is_its_and_leaves_it_open() {
    let (mut session, _client) = three();
    let button = |pressed| Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    alt_tab(&mut session, 1, false);
    session.compositor_mut().input(button(false), 0);
    session.step();
    let picked = shown(&session).map(|(_, picked)| picked);
    assert_eq!(picked.as_deref(), Some("two"));
    press(&mut session, key::ALT, false);
}

#[test]
fn shift_pressed_and_let_go_while_alt_is_held_turns_it_round_each_time() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let picked = |session: &Session| shown(session).map(|(_, picked)| picked);
    assert_eq!(picked(&session).as_deref(), Some("two"));
    press(&mut session, key::SHIFT, true);
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(picked(&session).as_deref(), Some("three"), "back");
    press(&mut session, key::SHIFT, false);
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(picked(&session).as_deref(), Some("one"), "on again");
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("one"));
}

#[test]
fn while_it_is_open_no_window_has_the_keyboard_so_none_sees_alt_let_go() {
    let (mut session, mut client) = three();
    session.roundtrip(&mut client);
    client.take_events();
    alt_tab(&mut session, 1, false);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(events.contains(&Event::KeyboardLeave), "{events:?}");
    press(&mut session, key::ALT, false);
    session.roundtrip(&mut client);
    let events = client.take_events();
    // Alt went down for the window that had focus, and only the window
    // chosen hears of the keyboard again, with nothing held.
    let alt = key::ALT.raw() - 8;
    assert!(
        !events.contains(&Event::Key {
            code: alt,
            pressed: false
        }),
        "{events:?}"
    );
    assert!(events.contains(&Event::KeyboardEnter), "{events:?}");
    assert_eq!(focused(&session).as_deref(), Some("two"));
}

const YELLOW: u32 = 0xffff_ff00;
const CYAN: u32 = 0xff00_ffff;
const MAGENTA: u32 = 0xffff_00ff;

/// Where programs install what they share, with an icon of each of
/// `icons`, by name and colour, and a desktop entry for each of `entries`,
/// by identifier and the icon it names.
#[expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]
pub(crate) fn installed(icons: &[(&str, u32)], entries: &[(&str, &str)]) -> tempfile::TempDir {
    let data = tempfile::tempdir().unwrap();
    let apps = data.path().join("icons/hicolor/scalable/apps");
    std::fs::create_dir_all(&apps).unwrap();
    for (name, colour) in icons {
        let fill = format!("#{:06x}", colour & 0x00ff_ffff);
        let drawing = format!(
            "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"16\" height=\"16\">\
             <rect width=\"16\" height=\"16\" fill=\"{fill}\"/></svg>"
        );
        std::fs::write(apps.join(format!("{name}.svg")), drawing).unwrap();
    }
    let applications = data.path().join("applications");
    std::fs::create_dir_all(&applications).unwrap();
    for (app_id, icon) in entries {
        let entry = format!("[Desktop Entry]\nName={app_id}\nIcon={icon}\n");
        std::fs::write(applications.join(format!("{app_id}.desktop")), entry).unwrap();
    }
    data
}

/// The middle of where a window's icon goes beside its title.
fn beside_title(place: Rect, theme: &Theme) -> (i32, i32) {
    let style = theme.style(Part::SwitcherItem, States::NONE);
    let inset = style.inset();
    let tall = theme.font(Part::SwitcherTitle, States::NONE).size.get() * 5 / 3;
    let x = place.origin.x + (inset.left + tall / 2).cast_signed();
    let bottom = place.origin.y + (place.size.height - inset.bottom).cast_signed();
    (x, bottom - (tall / 2).cast_signed())
}

/// The colours where each window's icon goes beside its title, and where
/// its picture goes, in the order the switcher shows them.
fn icons_shown(session: &mut Session) -> Vec<(u32, u32)> {
    let frame = session.draw();
    icons_in(session, &frame)
}

/// The colours where each window's icon goes beside its title, and where
/// its picture goes, in `frame`, in the order the switcher shows them.
#[expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]
fn icons_in(session: &Session, frame: &crate::common::Picture) -> Vec<(u32, u32)> {
    let layout = session.compositor().switcher_layout().unwrap();
    let theme = Theme::default();
    let at = |(x, y)| frame.at(x, y);
    let places = layout.items.iter().map(|item| item.place);
    places
        .map(|place| (at(beside_title(place, &theme)), at(picture(place, &theme))))
        .collect()
}

#[test]
fn a_window_has_its_applications_icon_from_its_desktop_entry_or_by_its_name() {
    let data = installed(
        &[("org.example.One", YELLOW), ("two", CYAN)],
        &[("one", "org.example.One")],
    );
    let (mut session, _client) = three();
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    alt_tab(&mut session, 1, false);
    // In the order of use: three, two, one. Three has none.
    let shown = icons_shown(&mut session);
    assert_eq!(shown[1], (CYAN, BLUE), "by its own name");
    assert_eq!(shown[2], (YELLOW, RED), "named by its desktop entry");
    assert_ne!(shown[0].0, YELLOW);
    assert_ne!(shown[0].0, CYAN);
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_whose_application_is_named_by_a_path_is_not_shown_with_that_file() {
    let data = installed(&[("org.example.Given", YELLOW)], &[]);
    let path = data
        .path()
        .join("icons/hicolor/scalable/apps/org.example.Given.svg");
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    session.open(&mut client, path.to_str().unwrap(), (200, 100), BLUE);
    alt_tab(&mut session, 1, false);
    let shown = icons_shown(&mut session);
    assert_eq!(shown[0].1, BLUE, "the window named by the path");
    assert_ne!(shown[0].0, YELLOW, "without the file");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_program_gives_its_window_an_icon_by_name_or_as_pixels_but_not_as_a_path() {
    let data = installed(&[("org.example.Given", YELLOW), ("one", CYAN)], &[]);
    let path = data
        .path()
        .join("icons/hicolor/scalable/apps/org.example.Given.svg");
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    let mut client = session.connect();
    session.roundtrip(&mut client);
    assert_eq!(
        client.state.icon_sizes,
        [64],
        "the size it is drawn largest"
    );
    let one = session.open(&mut client, "one", (200, 100), RED);
    let two = session.open(&mut client, "two", (200, 100), BLUE);
    let three = session.open(&mut client, "three", (200, 100), GREEN);
    // A name a theme has is used before the pixels; a name it has not, or
    // a path, is passed over for them.
    client.set_icon(&one, Some("org.example.Given"), Some((32, MAGENTA)));
    client.set_icon(&two, Some("org.example.Missing"), Some((32, MAGENTA)));
    client.set_icon(&three, path.to_str(), Some((48, CYAN)));
    session.roundtrip(&mut client);
    alt_tab(&mut session, 1, false);
    let shown = icons_shown(&mut session);
    assert_eq!(
        shown[0],
        (CYAN, GREEN),
        "three, its pixels and not the file"
    );
    assert_eq!(shown[1], (MAGENTA, BLUE), "two");
    assert_eq!(shown[2], (YELLOW, RED), "one, by name");
    // An icon taken back leaves the application's.
    client.set_icon(&one, None, None);
    session.roundtrip(&mut client);
    session.step();
    assert_eq!(icons_shown(&mut session)[2], (CYAN, RED));
    press(&mut session, key::ALT, false);
}

#[test]
fn a_program_that_destroys_its_icons_pixels_keeps_its_window_with_its_applications_icon() {
    let data = installed(&[("one", CYAN)], &[]);
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    let mut client = session.connect();
    let one = session.open(&mut client, "one", (200, 100), RED);
    let two = session.open(&mut client, "two", (200, 100), BLUE);
    // As programs built on Chromium do: the buffer destroyed before the
    // icon, which is kept. The second of a size takes the first's place.
    let (manager, icon) = client.icon();
    let (first, second) = (
        client.buffer((32, 32), MAGENTA),
        client.buffer((32, 32), YELLOW),
    );
    icon.add_buffer(&first, 1);
    icon.add_buffer(&second, 1);
    manager.set_icon(&one.role, Some(&icon));
    one.surface.commit();
    session.roundtrip(&mut client);
    alt_tab(&mut session, 1, false);
    assert_eq!(icons_shown(&mut session)[1], (YELLOW, RED), "the second");
    // Drawn again, it is drawn from what the renderer made of it at first.
    assert_eq!(icons_shown(&mut session)[1], (YELLOW, RED));
    assert_eq!(session.compositor().icon_textures(), 1, "read once");
    press(&mut session, key::ALT, false);
    first.destroy();
    second.destroy();
    session.roundtrip(&mut client);
    alt_tab(&mut session, 1, false);
    assert_eq!(
        icons_shown(&mut session)[0],
        (CYAN, RED),
        "its application's"
    );
    assert_eq!(
        session.compositor().icon_textures(),
        0,
        "and what was kept of its pixels let go of"
    );
    press(&mut session, key::ALT, false);
    // An icon taken back with none, and the protocol let go of.
    manager.set_icon(&two.role, None);
    two.surface.commit();
    manager.destroy();
    session.roundtrip(&mut client);
    assert!(
        session.compositor().desktop().frames().count() == 2,
        "still there"
    );
}

#[test]
fn an_icon_changed_once_set_or_given_pixels_not_shared_or_not_square_is_refused() {
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    let changed = session.connect();
    let window = changed.toplevel("one", "One");
    let (manager, icon) = changed.icon();
    manager.set_icon(&window.role, Some(&icon));
    icon.set_name("later".to_owned());
    let skewed = session.connect();
    let (_, icon) = skewed.icon();
    icon.add_buffer(&skewed.buffer((32, 16), RED), 1);
    let elsewhere = session.connect();
    let (_, icon) = elsewhere.icon();
    icon.add_buffer(&elsewhere.single_pixel(), 1);
    let mut logged = Vec::new();
    for client in [&changed, &skewed, &elsewhere] {
        client.flush();
    }
    session.eventually(|session| {
        logged.extend(session.compositor_mut().take_logged());
        logged.len() == 3
    });
    assert!(
        logged.iter().any(|said| said.contains("already been set")),
        "{logged:?}"
    );
    assert!(
        logged.iter().any(|said| said.contains("square")),
        "{logged:?}"
    );
}

#[test]
fn in_a_picture_a_private_window_is_shown_by_its_icon_large_where_its_picture_would_be() {
    let data = installed(&[("one", YELLOW)], &[]);
    let rules = "rules:\n  - match: { app_id: one }\n    private: true\n  - match: { app_id: two }\n    private: true\n";
    let mut session = Session::with_config(&[ALT_TAB, FLAT, ("rules.yaml", rules)]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    let two = session.open(&mut client, "two", (200, 100), BLUE);
    client.set_icon(&two, None, Some((32, MAGENTA)));
    session.roundtrip(&mut client);
    alt_tab(&mut session, 1, false);
    let shown = icons_shown(&mut session);
    assert_eq!(
        shown,
        [(MAGENTA, BLUE), (YELLOW, RED)],
        "whole on the screen"
    );
    let shot = crate::capture::photographed(&mut session);
    let shown = icons_in(&session, &shot);
    assert_eq!(shown, [(MAGENTA, MAGENTA), (YELLOW, YELLOW)]);
    press(&mut session, key::ALT, false);
}

/// Where each window the switcher shows is, front first, and how much of
/// it is seen, but not which is picked.
#[track_caller]
fn standing(session: &Session) -> Vec<(u64, Rect, u16)> {
    let layout = session.compositor().switcher_layout().unwrap_or_else(|| {
        unreachable!("the switcher is open");
    });
    let items = layout.items.iter();
    items
        .map(|item| (item.window.raw(), item.place, item.opacity))
        .collect()
}

/// The middle of `rect`.
fn middle(rect: Rect) -> (i32, i32) {
    let x = rect.origin.x + rect.size.width.cast_signed() / 2;
    let y = rect.origin.y + rect.size.height.cast_signed() / 2;
    (x, y)
}

/// Whether `pixel` is mostly `colour`, of red, green and blue each all or
/// nothing, as one seen partly through is.
fn mostly(pixel: u32, colour: u32) -> bool {
    let [_, red, green, blue] = pixel.to_be_bytes();
    let [_, want_red, want_green, want_blue] = colour.to_be_bytes();
    [(red, want_red), (green, want_green), (blue, want_blue)]
        .into_iter()
        .all(|(got, want)| if want == 0 { got < 0x40 } else { got > 0xc0 })
}

#[test]
fn unless_set_the_windows_stand_one_behind_another_the_one_picked_in_front() {
    let (mut session, _client) = three_with(&[UNBLURRED]);
    alt_tab(&mut session, 1, false);
    let names = |names: [&str; 3]| names.map(str::to_owned).to_vec();
    assert_eq!(
        shown(&session),
        Some((names(["two", "one", "three"]), "two".to_owned()))
    );
    let layout = session.compositor().switcher_layout().unwrap();
    let frame = session.draw();
    let front = layout.items[0].place;
    let (x, y) = middle(front);
    assert_eq!(frame.at(x, y), BLUE, "the one picked whole, in front");
    // Each behind is seen to the right of those in front of it, fainter:
    // the first over the desktop, where nothing red is.
    let mut seen = Vec::new();
    for (pair, colour) in layout.items.windows(2).zip([RED, GREEN]) {
        let (before, behind) = (pair[0].place, pair[1].place);
        let x = i32::try_from(i64::midpoint(before.right(), behind.right())).unwrap();
        let (_, y) = middle(behind);
        seen.push(frame.at(x, y));
        assert!(
            mostly(frame.at(x, y), colour),
            "{:#x} at {x}, {y}",
            frame.at(x, y)
        );
    }
    assert_ne!(seen[0], RED, "seen through");
    // Its title is under it, in the switcher's box.
    assert!(
        i64::from(layout.area.origin.y) > front.bottom(),
        "{:?}",
        layout.area
    );
    // A click where two stand chooses the one in front.
    let (x, y) = (front.right() - 2, front.origin.y + 2);
    let compositor = session.compositor_mut();
    compositor.input(
        Input::Motion {
            x: f64::from(i32::try_from(x).unwrap()),
            y: f64::from(y),
        },
        0,
    );
    for pressed in [true, false] {
        let button = LEFT_BUTTON;
        compositor.input(Input::Button { button, pressed }, 0);
    }
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("two"));
    press(&mut session, key::ALT, false);
}

#[test]
fn going_on_turns_the_queue_from_where_it_stood_and_the_next_comes_to_the_front() {
    let (mut session, _client) = three_with(&[UNBLURRED]);
    alt_tab(&mut session, 1, false);
    let before = standing(&session);
    tap(&mut session, key::TAB);
    assert_eq!(
        standing(&session),
        before,
        "it sets out from where it stood"
    );
    let now = session.now;
    let due = session.compositor().deadline();
    let frame = std::time::Duration::from_millis(20);
    assert!(
        due.is_some_and(|due| due > now && due <= now + frame),
        "{due:?}"
    );
    session.advance(std::time::Duration::from_millis(120));
    let halfway = standing(&session);
    assert_ne!(halfway, before);
    session.advance(std::time::Duration::from_millis(200));
    let names = |names: [&str; 3]| names.map(str::to_owned).to_vec();
    assert_eq!(
        shown(&session),
        Some((names(["one", "three", "two"]), "one".to_owned()))
    );
    assert_ne!(standing(&session), halfway, "and stands there");
    // The one now in front is set apart, its place painted again; the
    // one that was is not.
    let accent = Theme::default()
        .style(Part::SwitcherItem, States::NONE.with(State::Active))
        .border
        .left
        .color;
    let accent = u32::from_be_bytes([accent.alpha, accent.red, accent.green, accent.blue]);
    // Its border is round its picture, which fills its place, 4 away
    // and 2 wide.
    let edge = |place: Rect| (place.origin.x - 5, middle(place).1);
    let layout = session.compositor().switcher_layout().unwrap();
    let frame = session.draw();
    let (x, y) = edge(layout.items[0].place);
    assert_eq!(frame.at(x, y), accent);
    let (x, y) = edge(layout.items[2].place);
    assert_ne!(frame.at(x, y), accent, "{:?}", layout.items[2]);
    // Back again, the other way round, and the arrows go as Tab does.
    tap(&mut session, key::LEFT);
    session.advance(std::time::Duration::from_millis(300));
    assert_eq!(standing(&session), before);
    press(&mut session, key::ALT, false);
    assert_eq!(focused(&session).as_deref(), Some("two"));
}

#[test]
fn with_motion_reduced_the_queue_does_not_turn_but_stands_at_once() {
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let (mut session, _client) = three_with(&[reduced, UNBLURRED]);
    alt_tab(&mut session, 2, false);
    let names = |names: [&str; 3]| names.map(str::to_owned).to_vec();
    assert_eq!(
        shown(&session),
        Some((names(["one", "three", "two"]), "one".to_owned()))
    );
    press(&mut session, key::ALT, false);
}

/// The middle of where the icon goes beside the title in the box under the
/// queue, `area`.
fn beside_queued_title(area: Rect, theme: &Theme) -> (i32, i32) {
    let inset = theme.style(Part::Switcher, States::NONE).inset();
    let font = theme.font(Part::SwitcherTitle, States::NONE.with(State::Active));
    let tall = font.size.get() * 5 / 3;
    let x = area.origin.x + (inset.left + tall / 2).cast_signed();
    let y = area.origin.y + (inset.top + tall / 2).cast_signed();
    (x, y)
}

/// Where the title of the window picked is written in the box under the
/// queue, `area`, after its icon.
fn queued_title(area: Rect, theme: &Theme) -> (i32, i32, i32, i32) {
    let inset = theme.style(Part::Switcher, States::NONE).inset();
    let font = theme.font(Part::SwitcherTitle, States::NONE.with(State::Active));
    let tall = font.size.get() * 5 / 3;
    let left = area.origin.x + (inset.left + tall + 8).cast_signed();
    let right = area.origin.x + (area.size.width - inset.right).cast_signed();
    let top = area.origin.y + inset.top.cast_signed();
    (left, top, right, top + tall.cast_signed())
}

#[test]
fn in_the_queue_a_private_window_is_whole_on_the_screen_and_in_a_picture_an_icon_untitled() {
    let data = installed(&[("one", YELLOW)], &[]);
    let rules = "rules:\n  - match: { app_id: one }\n    private: true\n  - match: { app_id: two }\n    private: true\n";
    let mut session = Session::with_config(&[ALT_TAB, ("rules.yaml", rules), UNBLURRED]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    let mut client = session.connect();
    session.open(&mut client, "one", (200, 100), RED);
    let two = session.open(&mut client, "two", (200, 100), BLUE);
    client.set_icon(&two, None, Some((32, MAGENTA)));
    session.roundtrip(&mut client);
    let theme = Theme::default();
    // The colour in the middle of the window in front, beside the title,
    // and whether the title is written, on the screen and in a picture.
    let seen = |session: &mut Session| {
        let layout = session.compositor().switcher_layout().unwrap();
        let (x, y) = middle(layout.items[0].place);
        let (beside_x, beside_y) = beside_queued_title(layout.area, &theme);
        let title = queued_title(layout.area, &theme);
        let screen = session.draw();
        let shot = crate::capture::photographed(session);
        let seen = |frame: &crate::common::Picture| {
            let written = crate::capture::colours(frame, title) > 1;
            (frame.at(x, y), frame.at(beside_x, beside_y), written)
        };
        (seen(&screen), seen(&shot))
    };
    // The icon of its application, painted, and the one its program gave,
    // drawn by the renderer.
    alt_tab(&mut session, 1, false);
    assert_eq!(
        seen(&mut session),
        ((RED, YELLOW, true), (YELLOW, YELLOW, false))
    );
    tap(&mut session, key::TAB);
    session.advance(std::time::Duration::from_millis(300));
    assert_eq!(
        seen(&mut session),
        ((BLUE, MAGENTA, true), (MAGENTA, MAGENTA, false))
    );
    press(&mut session, key::ALT, false);
}

#[test]
fn the_one_that_leaves_the_front_is_drawn_on_its_way_though_six_others_are_shown() {
    let workspaces = ("config.yaml", crate::common::FOUR_WORKSPACES);
    let mut session = Session::with_config(&[ALT_TAB, workspaces]);
    session.write_config(UNBLURRED.0, UNBLURRED.1);
    session.compositor_mut().reload_config();
    let mut client = session.connect();
    for number in 1..=7 {
        let colour = if number == 6 { BLUE } else { RED };
        session.open(&mut client, &format!("w{number}"), (800, 500), colour);
        // The blue one elsewhere, so that blue on this workspace is the
        // switcher's.
        if number == 6 {
            let elsewhere = Action::MoveToWorkspace(omorfos_config::WorkspaceNumber::clamped(2));
            session.compositor_mut().perform(&elsewhere);
            session.step();
        }
    }
    alt_tab(&mut session, 2, false);
    session.advance(std::time::Duration::from_millis(300));
    let front = session.compositor().switcher_layout().unwrap().items[0];
    assert_eq!(focused(&session).as_deref(), Some("w7"));
    // Once it has turned, the one in front is seventh, behind the six
    // shown; as it sets out, it is still in front.
    let (x, y) = middle(front.place);
    assert_eq!(session.draw().at(x, y), BLUE);
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(session.draw().at(x, y), BLUE, "on its way");
    press(&mut session, key::ALT, false);
}

#[test]
fn behind_the_switcher_its_screen_is_dimmed_and_blurred_unless_the_theme_says_not() {
    let diagonal = ("config.yaml", "");
    let cases = [
        ("", true, true, diagonal),
        (
            "switcher::backdrop { backdrop-filter: none; }\n\
             switcher { backdrop-filter: none; }\n",
            true,
            false,
            FLAT,
        ),
        (
            "switcher::backdrop { background: transparent; backdrop-filter: none; }\n\
             switcher { backdrop-filter: none; }\n",
            false,
            false,
            diagonal,
        ),
    ];
    for (theme, dimmed, blurred, style) in cases {
        let (mut session, _client) = three_with(&[style, ("theme.css", theme)]);
        session.blurring();
        let corner = (crate::common::WIDTH - 3, crate::common::HEIGHT - 3);
        let open = session.draw().at(corner.0, corner.1);
        let before = session.compositor().blurs();
        alt_tab(&mut session, 1, false);
        let seen = session.draw().at(corner.0, corner.1);
        let blurs = session.compositor().blurs();
        assert_eq!(blurs > before, blurred, "{theme} {style:?}");
        assert_eq!(seen != open, dimmed, "{theme} {style:?}: {seen:#x}");
        if dimmed {
            let channels = |of: u32| [of >> 16, of >> 8, of].map(|channel| channel & 0xff);
            let darker = channels(seen).into_iter().zip(channels(open));
            assert!(darker.into_iter().all(|(seen, open)| seen <= open));
        }
        // Gone with it.
        tap(&mut session, key::ESCAPE);
        press(&mut session, key::ALT, false);
        session.step();
        assert_eq!(session.draw().at(corner.0, corner.1), open, "{theme}");
    }
}

#[test]
fn a_quick_alt_tab_goes_to_the_window_before_without_showing_the_switcher() {
    let (mut session, _client) = three_with(&[UNBLURRED]);
    let corner = (crate::common::WIDTH - 3, crate::common::HEIGHT - 3);
    let open = session.draw().at(corner.0, corner.1);
    press(&mut session, key::ALT, true);
    tap(&mut session, key::TAB);
    session.step();
    assert!(session.compositor().switcher_layout().is_some(), "open");
    assert_eq!(session.draw().at(corner.0, corner.1), open, "but not shown");
    let now = session.now;
    let due = session.compositor().deadline();
    let shown = now + std::time::Duration::from_millis(200);
    assert!(due.is_some_and(|due| due > now && due <= shown), "{due:?}");
    session.advance(std::time::Duration::from_millis(180));
    assert_eq!(session.draw().at(corner.0, corner.1), open, "nor yet");
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("two"));
}

#[test]
fn held_a_moment_the_switcher_is_shown_and_a_click_before_closes_it_choosing_nothing() {
    let (mut session, _client) = three_with(&[UNBLURRED]);
    let corner = (crate::common::WIDTH - 3, crate::common::HEIGHT - 3);
    let open = session.draw().at(corner.0, corner.1);
    press(&mut session, key::ALT, true);
    tap(&mut session, key::TAB);
    session.step();
    // A click on where the window picked will be, before it is shown.
    let front = session.compositor().switcher_layout().unwrap().items[0].place;
    let (x, y) = middle(front);
    let compositor = session.compositor_mut();
    let (x, y) = (f64::from(x), f64::from(y));
    compositor.input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = LEFT_BUTTON;
        compositor.input(Input::Button { button, pressed }, 0);
    }
    session.step();
    assert_eq!(shown(&session), None, "closed");
    assert_eq!(
        focused(&session).as_deref(),
        Some("three"),
        "nothing chosen"
    );
    press(&mut session, key::ALT, false);
    // Held a moment, it is shown.
    alt_tab(&mut session, 1, false);
    assert_ne!(session.draw().at(corner.0, corner.1), open, "shown");
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_private_by_blur_is_blurred_in_the_switcher_and_one_private_by_blank_is_blank() {
    let rules = "rules:\n  - match: { app_id: one }\n    private: blur\n  - match: { app_id: two }\n    private: true\n";
    for style in [("config.yaml", ""), FLAT] {
        let mut session = Session::with_config(&[ALT_TAB, style, ("rules.yaml", rules), UNBLURRED]);
        session.blurring();
        let mut client = session.connect();
        let size = if style == FLAT {
            (200, 100)
        } else {
            (800, 500)
        };
        session.open(&mut client, "one", size, RED);
        session.open(&mut client, "two", size, BLUE);
        session.open(&mut client, "three", size, GREEN);
        session.step();
        drop(session.draw());
        let before = session.compositor().blurs();
        // Two is picked, and blank; one is blurred: in a picture of the
        // screen. On the screen, two is as it is.
        alt_tab(&mut session, 1, false);
        let layout = session.compositor().switcher_layout().unwrap();
        let screen = session.draw();
        let frame = crate::capture::photographed(&mut session);
        assert!(session.compositor().blurs() > before, "{style:?}");
        let theme = Theme::default();
        let place = |name: &str| {
            let desktop = session.compositor().desktop();
            let item = layout.items.iter().find(|item| {
                desktop
                    .window(item.window)
                    .is_some_and(|window| window.app_id == name)
            });
            item.unwrap().place
        };
        let (x, y) = if style == FLAT {
            picture(place("one"), &theme)
        } else {
            // One is behind; seen to the right of two, in front.
            let (one, two) = (place("one"), place("two"));
            let x = i32::try_from(i64::midpoint(one.right(), two.right())).unwrap();
            (x, middle(one).1)
        };
        let blurred = frame.at(x, y);
        assert!(mostly(blurred, RED), "{style:?}: {blurred:#x}");
        let blank = theme.style(Part::Capture, States::NONE).ground();
        let blank = u32::from_be_bytes([blank.alpha, blank.red, blank.green, blank.blue]);
        let (x, y) = if style == FLAT {
            picture(place("two"), &theme)
        } else {
            middle(place("two"))
        };
        assert_eq!(frame.at(x, y), blank, "the blank of two, {style:?}");
        assert_eq!(screen.at(x, y), BLUE, "two on the screen, {style:?}");
        if style == FLAT {
            // One blurred, but its title left out of the picture all the
            // same.
            let title = title_in(place("one"), &theme);
            assert!(
                crate::capture::colours(&screen, title) > 1,
                "titled on the screen"
            );
            assert_eq!(
                crate::capture::colours(&frame, title),
                1,
                "untitled in a picture"
            );
        }
        press(&mut session, key::ALT, false);
    }
}

#[test]
fn once_shown_the_switcher_and_its_dim_fade_in_quickly() {
    let (mut session, _client) = three_with(&[UNBLURRED]);
    let corner = (crate::common::WIDTH - 3, crate::common::HEIGHT - 3);
    let open = session.draw().at(corner.0, corner.1);
    press(&mut session, key::ALT, true);
    tap(&mut session, key::TAB);
    session.step();
    session.advance(std::time::Duration::from_millis(200));
    assert_eq!(
        session.draw().at(corner.0, corner.1),
        open,
        "only just shown"
    );
    let now = session.now;
    let due = session.compositor().deadline();
    let frame = std::time::Duration::from_millis(20);
    assert!(
        due.is_some_and(|due| due > now && due <= now + frame),
        "{due:?}"
    );
    session.advance(std::time::Duration::from_millis(40));
    let fading = session.draw().at(corner.0, corner.1);
    session.advance(std::time::Duration::from_millis(200));
    let dimmed = session.draw().at(corner.0, corner.1);
    let green = |pixel: u32| (pixel >> 8) & 0xff;
    assert!(
        green(dimmed) < green(fading) && green(fading) < green(open),
        "{open:#x} {fading:#x} {dimmed:#x}"
    );
    press(&mut session, key::ALT, false);
}

#[test]
fn a_window_private_by_blur_is_as_blurred_at_the_back_of_the_queue_as_in_front() {
    let rules = "rules:\n  - match: { app_id: private }\n    private: blur\n";
    let mut session = Session::with_config(&[ALT_TAB, ("rules.yaml", rules), UNBLURRED]);
    let mut client = session.connect();
    for number in 1..=5 {
        session.open(&mut client, &format!("w{number}"), (800, 500), GREEN);
    }
    // Red on the left and white on the right: an edge the blur softens.
    let private = session.open(&mut client, "private", (800, 500), RED);
    let _white = client.subsurface(&private.surface, (400, 0), (400, 500), 0xffff_ffff);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    // In use last, it is sixth, at the back, faintest, once the switcher
    // opens at the one before.
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let back = layout.items.last().unwrap();
    assert_eq!(layout.items.len(), 6);
    let desktop = session.compositor().desktop();
    let name = desktop
        .window(back.window)
        .map(|window| window.app_id.clone());
    assert_eq!(name.as_deref(), Some("private"));
    // Either side of the edge, along its top, which those in front leave
    // in sight.
    let place = back.place;
    let edge = place.origin.x + place.size.width.cast_signed() / 2;
    let y = place.origin.y + 6;
    let apart = |frame: &crate::common::Picture| {
        let green = |x: i32| i32::try_from((frame.at(x, y) >> 8) & 0xff).unwrap_or_default();
        (green(edge + 6) - green(edge - 6)).abs()
    };
    // Seen through as much as it is, unblurred it is 0x3e apart, as it is
    // on the screen.
    let screen = apart(&session.draw());
    assert!(screen > 0x30, "the edge is soft on the screen: {screen:#x}");
    let shot = apart(&crate::capture::photographed(&mut session));
    assert!(shot < 0x10, "the edge is sharp in a picture: {shot:#x}");
    press(&mut session, key::ALT, false);
}

/// Windows of two programs, `term` and `web`, opened term, web, term, the
/// last with focus, the switcher in rows.
fn two_programs() -> (Session, Client) {
    let mut session = Session::with_config(&[ALT_TAB, FLAT]);
    let mut client = session.connect();
    for (name, colour) in [("term", RED), ("web", BLUE), ("term", GREEN)] {
        session.open(&mut client, name, (200, 100), colour);
    }
    session.step();
    (session, client)
}

#[test]
fn switching_programs_shows_each_once_and_brings_the_one_chosen_forward_whole() {
    let (mut session, _client) = two_programs();
    session.compositor_mut().perform(&Action::SwitchPrograms);
    session.step();
    let (names, picked) = shown(&session).unwrap();
    assert_eq!(
        names,
        ["term", "web"],
        "each program once, by its window used last"
    );
    assert_eq!(picked, "web", "the program used before the one in use");
    tap(&mut session, key::RETURN);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("web"));

    // Back to the terminal: both its windows over the browser.
    session
        .compositor_mut()
        .perform(&Action::SwitchProgramsBack);
    session.step();
    assert_eq!(
        shown(&session).unwrap().1,
        "term",
        "back, the one used longest ago"
    );
    tap(&mut session, key::RETURN);
    let desktop = session.compositor().desktop();
    let stack: Vec<String> = desktop
        .frames()
        .map(|frame| frame.window().app_id.clone())
        .collect();
    assert_eq!(stack, ["web", "term", "term"], "bottom to top");
}

#[test]
fn the_next_window_of_the_program_is_focused_going_round_and_back() {
    let (mut session, _client) = two_programs();
    let first = session.compositor().desktop().focused();
    session.compositor_mut().perform(&Action::NextWindow);
    let second = session.compositor().desktop().focused();
    assert_ne!(second, first);
    assert_eq!(
        focused(&session).as_deref(),
        Some("term"),
        "of the same program"
    );
    session.compositor_mut().perform(&Action::PreviousWindow);
    assert_eq!(session.compositor().desktop().focused(), first, "and back");
    // A program with one window stays where it is.
    session.compositor_mut().perform(&Action::SwitchPrograms);
    tap(&mut session, key::RETURN);
    session.step();
    let web = session.compositor().desktop().focused();
    session.compositor_mut().perform(&Action::NextWindow);
    assert_eq!(session.compositor().desktop().focused(), web);
}

/// The key above Tab, `` ` ``.
const GRAVE: Keycode = Keycode::new(49);

/// A program of two windows, red and then green, and another, blue, opened
/// after with focus; the switcher as `files` has it.
fn a_program_of_two(files: &[(&str, &str)]) -> (Session, Client) {
    let mut session = Session::with_config(files);
    let mut client = session.connect();
    for (name, colour) in [("files", RED), ("files", GREEN), ("other", BLUE)] {
        session.open(&mut client, name, (400, 250), colour);
    }
    session.step();
    (session, client)
}

/// Holds Alt and taps Tab, for the switcher of programs, shown.
fn programs_tab(session: &mut Session) {
    press(session, key::ALT, true);
    tap(session, key::TAB);
    session.step();
    session.advance(SHOWN_AFTER);
}

#[test]
fn with_the_programs_switcher_open_alt_grave_goes_through_the_program_s_windows_in_it() {
    let (mut session, _client) = a_program_of_two(&[]);
    let red = session
        .compositor()
        .desktop()
        .windows()
        .next()
        .unwrap()
        .window
        .id;
    let front = session.compositor().desktop().focused();
    programs_tab(&mut session);
    let layout = session.compositor().switcher_layout().unwrap();
    assert_eq!(layout.program.len(), 2, "the program's windows, below");
    // Alt+`: the other window of the program picked, in the switcher,
    // and nothing on the desktop behind it.
    tap(&mut session, GRAVE);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    assert_eq!(layout.items[0].window, red, "in front");
    // The ring round it at once, in its place in the row.
    assert_eq!(layout.focus, Some(layout.program[1].place));
    assert_eq!(
        session.compositor().desktop().focused(),
        front,
        "nothing turned behind"
    );
    // Its row raised, the green one in it, to be seen.
    session.advance(std::time::Duration::from_millis(300));
    let layout = session.compositor().switcher_layout().unwrap();
    let place = layout.program[0].place;
    let (x, y) = (
        place.origin.x + place.size.width.cast_signed() / 2,
        place.origin.y + place.size.height.cast_signed() / 2,
    );
    // Green, fainter than the one gone to, and a little in the shadow of
    // the one in front on so small a screen.
    let pixel = session.draw().at(x, y);
    let channel = |shift: u32| (pixel >> shift) & 0xff;
    assert!(
        channel(8) > 0x70 && channel(8) < 0xc0 && channel(16) < 0x40 && channel(0) < 0x40,
        "{pixel:#x}"
    );
    // The ring round the red one in the row, now it is there, just
    // outside its picture, in the colour of the one picked.
    assert_eq!(layout.focus, Some(layout.program[1].place));
    assert_eq!(layout.program[1].window, red);
    let ring = layout.program[1].place;
    let style = Theme::default().style(Part::SwitcherWindow, States::NONE.with(State::Active));
    let line = style.border.left.color;
    let line = u32::from_be_bytes([line.alpha, line.red, line.green, line.blue]);
    // Its border outside its padding, as the theme has it round the one
    // picked in front.
    let out = style.inset().left.cast_signed();
    let middle = ring.origin.y + ring.size.height.cast_signed() / 2;
    let beside = (ring.origin.x - out + 1, middle);
    let ringed = |session: &mut Session| {
        let pixel = session.draw().at(beside.0, beside.1);
        let near = |shift: u32| ((pixel >> shift) & 0xff).abs_diff((line >> shift) & 0xff) < 0x20;
        near(0) && near(8) && near(16)
    };
    assert!(ringed(&mut session), "ringed in {line:#x}");
    // Again, once the row is up: the ring round the green one, and the
    // red one's fading, drawn as it goes, and gone once it has.
    tap(&mut session, GRAVE);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    assert_eq!(layout.focus, Some(layout.program[0].place));
    assert!(ringed(&mut session), "fading from all of it");
    assert!(
        session.compositor().deadline().is_some(),
        "drawn as it fades"
    );
    session.advance(std::time::Duration::from_millis(300));
    assert!(!ringed(&mut session), "gone");
    tap(&mut session, GRAVE);
    session.step();
    // Let go of Alt: the one gone to.
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(session.compositor().desktop().focused(), Some(red));
}

#[test]
fn in_rows_the_program_s_other_windows_are_stacked_behind_it() {
    let (mut session, _client) = a_program_of_two(&[FLAT]);
    programs_tab(&mut session);
    let layout = session.compositor().switcher_layout().unwrap();
    let front = layout.items.iter().find(|item| item.picked).unwrap().place;
    let behind = layout.program[0].place;
    // Above the front one's top, a little of the red one behind.
    let x = behind.origin.x + behind.size.width.cast_signed() / 2;
    let picture = session.draw();
    let peeks = (behind.origin.y..front.origin.y).any(|y| (picture.at(x, y) >> 16) & 0xff > 0x80);
    assert!(peeks);
    // Alt+`: the red one in front, and the green behind it.
    tap(&mut session, GRAVE);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    let front = layout.items.iter().find(|item| item.picked).unwrap();
    assert_eq!(
        Some(front.window),
        session
            .compositor()
            .desktop()
            .windows()
            .next()
            .map(|listed| listed.window.id)
    );
    assert_ne!(layout.program[0].window, front.window);
}

#[test]
fn the_switcher_of_every_window_takes_the_key_to_the_next_of_a_program_and_does_nothing() {
    let (mut session, _client) = a_program_of_two(&[ALT_TAB]);
    alt_tab(&mut session, 1, false);
    let before = (
        session.compositor().switcher_layout(),
        session.compositor().desktop().focused(),
    );
    session.compositor_mut().perform(&Action::NextWindow);
    session.compositor_mut().perform(&Action::PreviousWindow);
    session.step();
    let after = (
        session.compositor().switcher_layout(),
        session.compositor().desktop().focused(),
    );
    assert_eq!(after, before);
}

#[test]
fn a_window_of_the_program_in_a_frame_of_ours_is_pictured_in_it_behind() {
    let mut session = Session::with_config(&[FLAT]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "files", (400, 250), RED);
    session.open_decorated(&mut client, "files", (400, 250), GREEN);
    session.open(&mut client, "other", (400, 250), BLUE);
    session.step();
    programs_tab(&mut session);
    let layout = session.compositor().switcher_layout().unwrap();
    let front = layout.items.iter().find(|item| item.picked).unwrap().place;
    let behind = layout.program[0].place;
    let x = behind.origin.x + behind.size.width.cast_signed() / 2;
    // What peeks above the green one in front is the red one's titlebar,
    // not what it draws.
    let picture = session.draw();
    let red = (behind.origin.y..front.origin.y).filter(|y| (picture.at(x, *y) >> 16) & 0xff > 0x80);
    assert_eq!(red.count(), 0);
    press(&mut session, key::ALT, false);
}

#[test]
fn the_program_s_row_comes_up_as_it_is_picked_and_goes_down_as_another_is() {
    let (mut session, _client) = a_program_of_two(&[]);
    programs_tab(&mut session);
    session.advance(std::time::Duration::from_millis(300));
    let layout = session.compositor().switcher_layout().unwrap();
    let peeking = layout.program[0].place;
    let x = peeking.origin.x + peeking.size.width.cast_signed() / 2;
    let green = |session: &mut Session| (session.draw().at(x, 477) >> 8) & 0xff > 0x80;
    assert!(green(&mut session), "a little of the green one seen");
    // Another program, of one window: the row goes down, not at once.
    tap(&mut session, key::TAB);
    session.step();
    assert_eq!(session.compositor().switcher_layout().unwrap().program, []);
    assert!(green(&mut session), "setting out");
    session.advance(std::time::Duration::from_millis(300));
    assert!(!green(&mut session), "gone");
    // Back to it: from below the screen, up to where it is seen.
    press(&mut session, key::SHIFT, true);
    tap(&mut session, key::TAB);
    press(&mut session, key::SHIFT, false);
    session.step();
    let coming = session.compositor().switcher_layout().unwrap().program[0].place;
    assert_eq!(coming.origin.y, 480, "below the bottom edge");
    session.advance(std::time::Duration::from_millis(300));
    let up = session.compositor().switcher_layout().unwrap().program[0].place;
    assert_eq!(up, peeking);
    press(&mut session, key::ALT, false);
}

#[test]
fn alt_grave_goes_back_to_the_program_s_window_used_before_and_held_shows_them() {
    let mut session = Session::with_config(&[]);
    let mut client = session.connect();
    for (name, colour) in [("other", BLUE), ("files", RED), ("files", GREEN)] {
        session.open(&mut client, name, (400, 250), colour);
    }
    session.step();
    let windows: Vec<_> = session
        .compositor()
        .desktop()
        .windows()
        .map(|listed| listed.window.id)
        .collect();
    let (red, green) = (windows[1], windows[2]);
    let focused = |session: &Session| session.compositor().desktop().focused();
    assert_eq!(focused(&session), Some(green));
    let quick = |session: &mut Session| {
        press(session, key::ALT, true);
        tap(session, GRAVE);
        press(session, key::ALT, false);
        session.step();
    };
    // A quick press: the program's window used before, and back again.
    quick(&mut session);
    assert_eq!(focused(&session), Some(red));
    assert_eq!(session.compositor().switcher_layout(), None);
    quick(&mut session);
    assert_eq!(focused(&session), Some(green));

    // Held: the switcher, of the program's windows alone, gone through.
    press(&mut session, key::ALT, true);
    tap(&mut session, GRAVE);
    session.step();
    session.advance(SHOWN_AFTER);
    let layout = session.compositor().switcher_layout().unwrap();
    let shown: Vec<_> = layout.items.iter().map(|item| item.window).collect();
    assert!(
        shown.contains(&red) && shown.contains(&green) && shown.len() == 2,
        "{shown:?}"
    );
    assert_eq!(
        layout
            .items
            .iter()
            .find(|item| item.picked)
            .map(|item| item.window),
        Some(red)
    );
    tap(&mut session, GRAVE);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    assert_eq!(
        layout
            .items
            .iter()
            .find(|item| item.picked)
            .map(|item| item.window),
        Some(green)
    );
    tap(&mut session, GRAVE);
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(focused(&session), Some(red));
}

#[test]
fn each_window_s_ring_in_the_row_is_as_large_as_its_own_picture() {
    let mut session = Session::with_config(&[]);
    let mut client = session.connect();
    // A wide one and a narrow one of a program, the narrow one used last,
    // and another program in front.
    session.open(&mut client, "files", (400, 250), RED);
    session.open(&mut client, "files", (200, 250), GREEN);
    session.open(&mut client, "other", (400, 250), BLUE);
    session.step();
    programs_tab(&mut session);
    session.advance(std::time::Duration::from_millis(300));
    // Alt+`, the wide one gone to, the row risen; and again, the narrow
    // one gone to, the wide one's ring fading, just set out, round its own
    // picture, which fills its place.
    tap(&mut session, GRAVE);
    session.step();
    session.advance(std::time::Duration::from_millis(300));
    tap(&mut session, GRAVE);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    let wide = layout.program[1].place;
    let style = Theme::default().style(Part::SwitcherWindow, States::NONE.with(State::Active));
    let line = style.border.left.color;
    let line = u32::from_be_bytes([line.alpha, line.red, line.green, line.blue]);
    let x = wide.origin.x - style.inset().left.cast_signed() + 1;
    let y = wide.origin.y + wide.size.height.cast_signed() / 2;
    let pixel = session.draw().at(x, y);
    let near = |shift: u32| ((pixel >> shift) & 0xff).abs_diff((line >> shift) & 0xff) < 0x20;
    assert!(near(0) && near(8) && near(16), "{pixel:#x} for {line:#x}");
    press(&mut session, key::ALT, false);
}

#[test]
fn the_window_gone_to_within_a_program_is_kept_while_another_is_picked_and_back() {
    let (mut session, _client) = a_program_of_two(&[]);
    let red = session
        .compositor()
        .desktop()
        .windows()
        .next()
        .unwrap()
        .window
        .id;
    programs_tab(&mut session);
    // The red one gone to, another program picked, and back: the red one.
    tap(&mut session, GRAVE);
    tap(&mut session, key::TAB);
    press(&mut session, key::SHIFT, true);
    tap(&mut session, key::TAB);
    press(&mut session, key::SHIFT, false);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    assert_eq!(layout.items[0].window, red, "in front again");
    press(&mut session, key::ALT, false);
    session.step();
    assert_eq!(session.compositor().desktop().focused(), Some(red));
}

#[test]
fn a_window_gone_to_within_a_program_alone_comes_forward_and_shows_on_its_card() {
    let (mut session, _client) = a_program_of_two(&[]);
    let windows: Vec<_> = session
        .compositor()
        .desktop()
        .windows()
        .map(|listed| listed.window.id)
        .collect();
    let (red, green, blue) = (windows[0], windows[1], windows[2]);
    programs_tab(&mut session);
    // The red one gone to, another program picked: the program's card in
    // the queue shows the red one.
    tap(&mut session, GRAVE);
    tap(&mut session, key::TAB);
    session.step();
    let layout = session.compositor().switcher_layout().unwrap();
    let shown: Vec<_> = layout.items.iter().map(|item| item.window).collect();
    assert!(shown.contains(&red) && !shown.contains(&green), "{shown:?}");
    // Back to it, and let go: the red one alone in front, the green one
    // still under the blue.
    press(&mut session, key::SHIFT, true);
    tap(&mut session, key::TAB);
    press(&mut session, key::SHIFT, false);
    press(&mut session, key::ALT, false);
    session.step();
    let stack: Vec<_> = session
        .compositor()
        .desktop()
        .frames()
        .map(|frame| frame.window().id)
        .collect();
    assert_eq!(stack, [green, blue, red]);
}

#[test]
fn a_press_on_a_window_chooses_it_as_it_is_let_go_and_not_if_let_go_off_it() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let layout = session.compositor().switcher_layout().unwrap();
    let (first, last) = (layout.items[0].place, layout.items[2].place);
    let at = |rect: Rect| Input::Motion {
        x: f64::from(rect.origin.x + 20),
        y: f64::from(rect.origin.y + 20),
    };
    let button = |pressed| Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(at(last), 0);
    session.compositor_mut().input(button(true), 0);
    session.step();
    assert!(
        session.compositor().switcher_layout().is_some(),
        "open while held"
    );
    // Slid onto another and let go: nothing, and still open.
    session.compositor_mut().input(at(first), 0);
    session.compositor_mut().input(button(false), 0);
    session.step();
    assert!(
        session.compositor().switcher_layout().is_some(),
        "let go off it"
    );
    // Pressed and let go on it, it is chosen.
    session.compositor_mut().input(at(last), 0);
    session.compositor_mut().input(button(true), 0);
    session.compositor_mut().input(button(false), 0);
    session.step();
    assert_eq!(focused(&session).as_deref(), Some("one"));
    press(&mut session, key::ALT, false);
}

#[test]
fn a_press_held_as_the_switcher_closes_chooses_nothing_when_it_is_next_open() {
    let (mut session, _client) = three();
    alt_tab(&mut session, 1, false);
    let last = session.compositor().switcher_layout().unwrap().items[2].place;
    let (x, y) = (f64::from(last.origin.x + 20), f64::from(last.origin.y + 20));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    let button = |pressed| Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    // Closed by letting Alt go, the button still held.
    press(&mut session, key::ALT, false);
    alt_tab(&mut session, 1, false);
    session.compositor_mut().input(button(false), 0);
    session.step();
    assert!(
        session.compositor().switcher_layout().is_some(),
        "still open"
    );
    press(&mut session, key::ALT, false);
}
