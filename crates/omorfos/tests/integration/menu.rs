//! The root menu.

use omorfos::Input;
use omorfos_config::Action;

use std::time::Duration;

use smithay::input::keyboard::Keycode;

use crate::common::{Event, HEIGHT, Session, WIDTH, between, half_way, key};
use crate::windows::{BACKGROUND, RED, shaded};

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;

/// Colours of the default theme, as `0xAARRGGBB`.
/// A row under the pointer, raised.
const RAISED: u32 = 0xff24_3364;
/// The row the keyboard is on: the accent, seen from further off than
/// the pointer's.
const KEYED: u32 = 0xff22_d3ee;
const PANEL: u32 = 0xff14_1c38;

/// Second / ---- / More > (Quit)
const MENU: &str = "
items:
  - { label: Second workspace, action: { workspace: 2 } }
  - separator
  - label: More
    items:
      - { label: Quit, action: quit }
";

/// No bindings, so that no row has keys at its end, where the colour of
/// a row is looked at.
const KEYS: &str = "defaults: false\nbindings: []\n";

fn session() -> Session {
    Session::with_config(&[("menu.yaml", MENU), ("keys.yaml", KEYS)])
}

fn move_to(session: &mut Session, x: i32, y: i32) {
    session.compositor_mut().input(
        Input::Motion {
            x: f64::from(x),
            y: f64::from(y),
        },
        0,
    );
}

fn click(session: &mut Session, button: u32) {
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: true,
        },
        0,
    );
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: false,
        },
        0,
    );
    session.step();
}

/// Opens the menu with its corner at (300, 200). Its rows are then:
/// "Second workspace" at y 201..233, the separator, and "More" at 242..274.
fn open_menu(session: &mut Session) {
    move_to(session, 300, 200);
    click(session, RIGHT);
}

#[test]
fn a_right_click_on_the_desktop_opens_the_menu_at_the_pointer() {
    let mut session = session();
    assert_eq!(session.draw().at(400, 220), BACKGROUND);

    open_menu(&mut session);

    let picture = session.draw();
    assert_eq!(picture.at(554, 220), PANEL, "a panel 264 pixels wide");
    for x in [565, 299] {
        let beside = picture.at(x, 220);
        assert!(shaded(beside, BACKGROUND), "at {x}: {beside:#x}");
    }
}

#[test]
fn a_row_has_at_its_end_the_keys_bound_to_what_it_does() {
    // Where Super+2, which the built-in bindings have show the second
    // workspace, ends the row; and with no bindings, nothing.
    let inked = |session: &mut Session| {
        open_menu(session);
        let picture = session.draw();
        let place = (480..532).flat_map(|x| (205..229).map(move |y| (x, y)));
        place.filter(|&(x, y)| picture.at(x, y) != PANEL).count()
    };
    let mut bound = Session::with_config(&[("menu.yaml", MENU)]);
    assert!(inked(&mut bound) > 20, "the keys");
    assert_eq!(inked(&mut session()), 0, "none bound, none shown");
}

#[test]
fn an_open_menu_says_the_keys_as_they_are_bound_while_it_is_open() {
    let inked = |session: &mut Session| {
        let picture = session.draw();
        let place = (480..532).flat_map(|x| (205..229).map(move |y| (x, y)));
        place.filter(|&(x, y)| picture.at(x, y) != PANEL).count()
    };
    let mut session = session();
    open_menu(&mut session);
    assert_eq!(inked(&mut session), 0, "none bound");
    // Super+2 shows the second workspace, as the built-in bindings have it,
    // bound while the menu is open (#148).
    session.write_config("keys.yaml", "defaults: true\nbindings: []\n");
    session.compositor_mut().reload_config();
    session.step();
    assert!(inked(&mut session) > 20, "the keys, at once");
}

#[test]
fn keys_are_written_in_words_where_the_configuration_asks_for_words() {
    // Super+2 ends the row, after a label short enough to leave room: by
    // Super's sign and the 2, and in words, "Super+2", which reaches
    // further from the row's end (#272).
    let menu = (
        "menu.yaml",
        "items: [{ label: W, action: { workspace: 2 } }]\n",
    );
    let reach = |session: &mut Session| {
        let picture = session.draw();
        let place = (380..532).flat_map(|x| (205..229).map(move |y| (x, y)));
        let inked = place.filter(|&(x, y)| picture.at(x, y) != PANEL);
        inked.map(|(x, _)| x).min()
    };
    let mut session = Session::with_config(&[menu]);
    open_menu(&mut session);
    let signs = reach(&mut session).expect("the keys");
    // As the configuration changes while the menu is open, and as it opens.
    let words = ("config.yaml", "appearance: { key_names: words }\n");
    session.write_config(words.0, words.1);
    session.compositor_mut().reload_config();
    session.step();
    let changed = reach(&mut session).expect("the keys");
    assert!(changed + 20 < signs, "from {signs} to {changed}");
    let mut opened = Session::with_config(&[menu, words]);
    open_menu(&mut opened);
    assert_eq!(reach(&mut opened), Some(changed));
}

#[test]
fn the_show_menu_action_opens_it_too() {
    let mut session = session();
    move_to(&mut session, 100, 100);
    session.compositor_mut().perform(&Action::ShowMenu);
    session.step();
    assert_eq!(session.draw().at(310, 110), PANEL);
}

#[test]
fn the_row_under_the_pointer_is_highlighted() {
    let mut session = session();
    open_menu(&mut session);

    move_to(&mut session, 400, 218);
    session.step();

    assert_eq!(session.draw().at(510, 218), RAISED);
}

#[test]
fn the_first_and_last_rows_reach_the_menus_border_unless_the_theme_pads_it() {
    // The built-in theme gives the menu a border of 1 and no padding, so
    // "Second workspace" is at 201..233 and "More" at 242..274, in a
    // panel 200..275.
    let mut session = session();
    open_menu(&mut session);
    move_to(&mut session, 400, 201);
    session.step();
    assert_eq!(session.draw().at(510, 201), RAISED, "under the top border");
    move_to(&mut session, 400, 273);
    session.step();
    assert_eq!(session.draw().at(510, 273), RAISED, "over the bottom one");
    assert_ne!(session.draw().at(510, 274), RAISED, "which is not a row");

    // Padded, the rows begin and end that far in, at the sides too.
    let theme = "menu { padding: 6px 8px 10px; }";
    let mut session = Session::with_config(&[("menu.yaml", MENU), ("theme.css", theme)]);
    open_menu(&mut session);
    move_to(&mut session, 400, 206);
    session.step();
    assert_eq!(session.draw().at(510, 206), PANEL, "in the padding");
    move_to(&mut session, 400, 207);
    session.step();
    let picture = session.draw();
    assert_eq!(picture.at(510, 207), RAISED, "the first row");
    assert_eq!(picture.at(304, 207), PANEL, "but for the padding beside it");
    move_to(&mut session, 400, 279);
    session.step();
    let picture = session.draw();
    assert_eq!(picture.at(510, 279), RAISED, "the last row");
    assert_eq!(picture.at(510, 280), PANEL, "and the padding below it");
}

#[test]
fn a_row_gets_to_the_colour_of_being_pointed_at_over_the_time_the_theme_gives() {
    let theme = "menu > item { background: #ff0000; transition: 100ms linear; }\n\
                 menu > item:hover { background: #0000ff; }\n";
    let files = [
        ("menu.yaml", MENU),
        ("keys.yaml", KEYS),
        ("theme.css", theme),
    ];
    let mut session = Session::with_config(&files);
    let (red, blue) = (0xffff_0000, 0xff00_00ff);
    open_menu(&mut session);
    session.step();
    assert_eq!(session.draw().at(510, 218), red);

    let start = session.now;
    move_to(&mut session, 400, 218);
    session.step();
    assert_eq!(session.draw().at(510, 218), red, "setting out");

    session.now = start + Duration::from_millis(50);
    session.step();
    let row = session.draw().at(510, 218);
    assert!(half_way(row), "{row:#x}");
    assert_eq!(
        session.draw().at(510, 255),
        red,
        "the other row is as it was"
    );

    session.now = start + Duration::from_millis(100);
    session.step();
    assert_eq!(session.draw().at(510, 218), blue, "arrived");
    session.step();
    assert!(!session.draw().damaged, "and not drawn again");
}

/// How far round a point of the menu's ground nothing is drawn on it, in
/// pixels, for [`bare_ground`]: as it comes and goes it is drawn at 96%
/// of its size at the least, which moves what is on it by under 6 pixels
/// across a menu 264 wide, and so leaves that point on its bare ground.
const BARE_ROUND: i32 = 8;

/// A point of the menu `files` give, open, with nothing drawn on it for
/// [`BARE_ROUND`] round it, found in another session as it is drawn, as
/// where the words and signs on its rows are depends on the font: the one
/// nearest three quarters of the way across and down its ground; none
/// where it has no such point, which the tests find wanting.
fn bare_ground(files: &[(&str, &str)]) -> Option<(i32, i32)> {
    let mut session = Session::with_config(files);
    open_menu(&mut session);
    session.settle();
    let picture = session.draw();
    let ground: Vec<(i32, i32)> = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| picture.at(x, y) == PANEL)
        .collect();
    let xs = ground.iter().map(|&(x, _)| x);
    let ys = ground.iter().map(|&(_, y)| y);
    let (left, right) = (xs.clone().min()?, xs.max()?);
    let (top, bottom) = (ys.clone().min()?, ys.max()?);
    let aim = (left + (right - left) * 3 / 4, top + (bottom - top) * 3 / 4);
    let round = |(x, y): (i32, i32)| {
        let mut square = (-BARE_ROUND..=BARE_ROUND)
            .flat_map(|dy| (-BARE_ROUND..=BARE_ROUND).map(move |dx| (dx, dy)));
        square.all(|(dx, dy)| picture.at(x + dx, y + dy) == PANEL)
    };
    ground
        .into_iter()
        .filter(|&point| round(point))
        .min_by_key(|&(x, y)| (x - aim.0).pow(2) + (y - aim.1).pow(2))
}

#[test]
fn the_menu_comes_onto_the_screen_over_the_time_the_theme_gives() {
    let theme = "menu { transition: 100ms linear; }\n";
    let files = [("menu.yaml", MENU), ("theme.css", theme)];
    let (x, y) = bare_ground(&files).unwrap();
    let mut session = Session::with_config(&files);
    open_menu(&mut session);
    session.step();
    assert_eq!(session.draw().at(x, y), BACKGROUND, "not there yet");

    session.advance(Duration::from_millis(50));
    let half = session.draw().at(x, y);
    assert!(between(half, BACKGROUND, PANEL), "{half:#x}");

    session.advance(Duration::from_millis(50));
    assert_eq!(session.draw().at(x, y), PANEL);
    session.step();
    assert!(!session.draw().damaged, "and not drawn again");
}

#[test]
fn the_menu_goes_from_the_screen_over_the_time_the_theme_gives() {
    let theme = "menu { transition: 100ms linear; }\n";
    let files = [("menu.yaml", MENU), ("theme.css", theme)];
    let (x, y) = bare_ground(&files).unwrap();
    let mut session = Session::with_config(&files);
    open_menu(&mut session);
    session.step();
    session.advance(Duration::from_millis(100));
    assert_eq!(session.draw().at(x, y), PANEL);

    for pressed in [true, false] {
        let code = key::ESCAPE;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    assert_eq!(session.draw().at(x, y), PANEL, "still all there");

    session.advance(Duration::from_millis(50));
    let half = session.draw().at(x, y);
    assert!(between(half, BACKGROUND, PANEL), "{half:#x}");

    session.advance(Duration::from_millis(50));
    assert_eq!(session.draw().at(x, y), BACKGROUND, "gone");
    session.step();
    assert!(!session.draw().damaged, "and not drawn again");
}

#[test]
fn the_menu_grows_into_its_place_as_it_comes_and_shrinks_as_it_goes() {
    // Seen whole as it comes and goes, so that only its size changes, and
    // with no shadow, so that its edge is its own.
    let theme = "menu { transition: 100ms linear; box-shadow: none; }\n\
                 menu:state(closing) { opacity: 1; scale: 50%; }\n\
                 @starting-style { menu { opacity: 1; } }\n";
    let mut session = Session::with_config(&[("menu.yaml", MENU), ("theme.css", theme)]);
    open_menu(&mut session);
    session.step();
    session.advance(Duration::from_millis(100));
    // The last column of the menu, once it is there, along the separator.
    let picture = session.draw();
    let edge = (300..WIDTH)
        .take_while(|x| picture.at(*x, 233) != BACKGROUND)
        .last()
        .unwrap();
    let middle = i32::midpoint(300, edge);
    assert!(edge > 400, "{edge}");

    let mut session = Session::with_config(&[("menu.yaml", MENU), ("theme.css", theme)]);
    open_menu(&mut session);
    session.step();
    let picture = session.draw();
    assert_eq!(picture.at(edge - 2, 233), BACKGROUND, "96% of its size");
    assert_ne!(picture.at(middle, 233), BACKGROUND);
    session.advance(Duration::from_millis(100));
    assert_ne!(session.draw().at(edge - 2, 233), BACKGROUND, "all of it");

    for pressed in [true, false] {
        let code = key::ESCAPE;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    session.advance(Duration::from_millis(50));
    let picture = session.draw();
    // Three quarters as far from its middle.
    let shrunk = edge - (edge - middle) / 4;
    assert_eq!(picture.at(shrunk + 3, 233), BACKGROUND, "75% of it");
    assert_ne!(picture.at(shrunk - 3, 233), BACKGROUND);
    assert_ne!(picture.at(middle, 233), BACKGROUND);
    session.advance(Duration::from_millis(50));
    assert_eq!(session.draw().at(middle, 233), BACKGROUND, "gone");
}

#[test]
fn choosing_an_entry_performs_its_action_and_closes_the_menu() {
    let mut session = session();
    open_menu(&mut session);

    move_to(&mut session, 400, 218);
    click(&mut session, LEFT);

    assert_eq!(session.compositor().desktop().active_workspace(), 1);
    assert_eq!(session.draw().at(510, 218), BACKGROUND, "the menu is gone");
}

#[test]
fn a_submenu_opens_beside_its_row_and_its_entries_can_be_chosen() {
    let mut session = session();
    open_menu(&mut session);

    // The screen is 640 wide and the menu ends at 564, so there is no room
    // for another 264 pixel panel on the right; it opens on the left, from
    // 40 to 304.
    move_to(&mut session, 400, 255);
    session.step();
    assert_eq!(
        session.draw().at(290, 255),
        PANEL,
        "a second panel beside the row"
    );
    let beside = session.draw().at(30, 255);
    assert!(shaded(beside, BACKGROUND), "{beside:#x}");

    move_to(&mut session, 150, 255);
    click(&mut session, LEFT);
    assert!(!session.compositor().is_running(), "Quit was chosen");
}

#[test]
fn a_click_elsewhere_dismisses_the_menu_without_reaching_a_window() {
    let mut session = session();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    open_menu(&mut session);
    client.take_events();

    move_to(&mut session, 50, 50);
    click(&mut session, LEFT);
    session.roundtrip(&mut client);

    assert_eq!(session.draw().at(510, 220), BACKGROUND);
    let events = client.take_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::PointerButton { .. })),
        "{events:?}"
    );
}

#[test]
fn clicking_a_separator_keeps_the_menu_open() {
    let mut session = session();
    open_menu(&mut session);
    move_to(&mut session, 400, 236);
    click(&mut session, LEFT);
    assert_eq!(session.draw().at(510, 220), PANEL);
}

#[test]
fn escape_closes_the_menu_and_is_kept_from_the_focused_window() {
    let mut session = session();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    open_menu(&mut session);
    client.take_events();

    session.compositor_mut().input(
        Input::Key {
            code: key::ESCAPE,
            pressed: true,
        },
        0,
    );
    session.compositor_mut().input(
        Input::Key {
            code: key::ESCAPE,
            pressed: false,
        },
        0,
    );
    session.roundtrip(&mut client);

    assert_eq!(session.draw().at(510, 220), BACKGROUND);
    let events = client.take_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Key { .. })),
        "{events:?}"
    );
}

fn press(session: &mut Session, codes: &[Keycode]) {
    for code in codes {
        for pressed in [true, false] {
            let code = *code;
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
    }
    session.step();
}

#[test]
fn the_arrows_go_through_the_rows_and_enter_chooses_one() {
    let mut session = session();
    open_menu(&mut session);
    assert_eq!(session.draw().at(510, 218), PANEL, "nothing is highlighted");

    press(&mut session, &[key::DOWN]);
    assert_eq!(session.draw().at(510, 218), KEYED, "the first row");

    press(&mut session, &[key::DOWN]);
    let picture = session.draw();
    assert_eq!(picture.at(510, 218), PANEL);
    assert_eq!(picture.at(510, 255), KEYED, "past the separator");

    press(&mut session, &[key::UP, key::RETURN]);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
    assert_eq!(session.draw().at(510, 218), BACKGROUND, "the menu is gone");
}

/// Twenty entries, more than a screen 480 tall has room for: the last
/// goes to the second workspace, the others to the third.
fn long_menu() -> Session {
    let rows =
        (1..20).map(|row| format!("  - {{ label: Row {row}, action: {{ workspace: 3 }} }}\n"));
    let menu = format!(
        "items:\n{}  - {{ label: Last, action: {{ workspace: 2 }} }}\n",
        rows.collect::<String>()
    );
    Session::with_config(&[("menu.yaml", &menu), ("keys.yaml", KEYS)])
}

#[test]
fn a_menu_taller_than_its_screen_scrolls_to_the_row_the_keyboard_is_on() {
    let mut session = long_menu();
    open_menu(&mut session);
    let foot = HEIGHT - 12;
    assert_eq!(
        session.draw().at(534, foot),
        PANEL,
        "nothing is highlighted"
    );
    // Up goes to the last row, which is brought onto the screen at its foot.
    press(&mut session, &[key::UP]);
    assert_eq!(session.draw().at(534, foot), KEYED, "the last row");
    press(&mut session, &[key::RETURN]);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
}

#[test]
fn a_menu_that_scrolls_shades_the_edge_past_which_there_is_more_and_has_a_bar_that_says_where() {
    let mut session = long_menu();
    open_menu(&mut session);
    // The panel, 264 wide from 300, as tall as the screen; its bar at its
    // right, inside its border.
    let (bar, middle) = (559, 432);
    let picture = session.draw();
    // At its top, nothing above: no shade there; the bar at its top.
    assert_eq!(picture.at(middle, 3), PANEL, "no shade at the top");
    assert_ne!(picture.at(bar, 60), PANEL, "the bar at the top");
    assert_eq!(picture.at(bar, 440), PANEL, "and not at the foot");
    // Scrolled to its last row, the shade at its top and the bar at its
    // foot.
    press(&mut session, &[key::UP]);
    let picture = session.draw();
    assert_ne!(picture.at(middle, 3), PANEL, "a shade at the top");
    assert_eq!(picture.at(bar, 60), PANEL, "no bar at the top");
    assert_ne!(picture.at(bar, 440), PANEL, "the bar at the foot");
}

#[test]
fn a_row_pressed_and_scrolled_from_under_the_pointer_is_pressed_no_longer() {
    let mut session = long_menu();
    open_menu(&mut session);
    let foot = HEIGHT - 12;
    move_to(&mut session, 534, foot);
    session.compositor_mut().input(
        Input::Button {
            button: LEFT,
            pressed: true,
        },
        0,
    );
    session.step();
    let pressed = session.draw().at(534, foot);
    assert_ne!(pressed, RAISED, "pressed, it looks so");
    // Two rows on, the row pressed is two rows up, and looks as any row.
    session.compositor_mut().input(
        Input::Scroll {
            horizontal: 0.0,
            vertical: 64.0,
        },
        0,
    );
    session.step();
    let picture = session.draw();
    assert_eq!(picture.at(534, foot - 64), PANEL, "pressed no longer");
    assert_eq!(picture.at(534, foot), RAISED, "the row under the pointer");
}

#[test]
fn the_wheel_scrolls_a_menu_taller_than_its_screen_and_a_click_chooses_what_it_brought() {
    let mut session = long_menu();
    open_menu(&mut session);
    let foot = HEIGHT - 12;
    move_to(&mut session, 510, foot);
    // The wheel, as far as it goes and in small turns as a touchpad's.
    for _ in 0..400 {
        session.compositor_mut().input(
            Input::Scroll {
                horizontal: 0.0,
                vertical: 0.5,
            },
            0,
        );
    }
    session.step();
    assert_eq!(
        session.draw().at(510, foot),
        RAISED,
        "the last row, under the pointer"
    );
    click(&mut session, LEFT);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
}

#[test]
fn right_goes_into_a_submenu_and_left_comes_back_out() {
    let mut session = session();
    open_menu(&mut session);

    press(&mut session, &[key::UP, key::RIGHT]);
    let picture = session.draw();
    assert_eq!(picture.at(290, 255), KEYED, "its first row is highlighted");
    assert_eq!(picture.at(510, 255), KEYED, "and the row it belongs to");

    press(&mut session, &[key::LEFT]);
    let picture = session.draw();
    let gone = picture.at(290, 255);
    assert!(shaded(gone, BACKGROUND), "the submenu is gone: {gone:#x}");
    assert_eq!(picture.at(510, 255), KEYED);

    press(&mut session, &[key::RETURN, key::RETURN]);
    assert!(!session.compositor().is_running(), "Quit was chosen");
}

#[test]
fn the_keys_that_steer_the_menu_are_kept_from_the_focused_window() {
    let mut session = session();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    open_menu(&mut session);
    client.take_events();

    press(&mut session, &[key::DOWN, key::RETURN]);
    session.roundtrip(&mut client);

    let events = client.take_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Key { .. })),
        "{events:?}"
    );
}

#[test]
fn an_arrow_with_a_modifier_held_is_not_the_menus() {
    let mut session = session();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    open_menu(&mut session);
    client.take_events();

    session.compositor_mut().input(
        Input::Key {
            code: key::SHIFT,
            pressed: true,
        },
        0,
    );
    press(&mut session, &[key::DOWN]);
    session.roundtrip(&mut client);

    assert_eq!(session.draw().at(510, 218), PANEL, "nothing is highlighted");
    assert!(client.take_events().contains(&Event::Key {
        code: 108,
        pressed: true
    }));
}

#[test]
fn other_keys_still_reach_the_focused_window_while_the_menu_is_open() {
    let mut session = session();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    open_menu(&mut session);
    client.take_events();

    session.compositor_mut().input(
        Input::Key {
            code: key::A,
            pressed: true,
        },
        0,
    );
    session.roundtrip(&mut client);

    assert!(client.take_events().contains(&Event::Key {
        code: 30,
        pressed: true
    }));
}

#[test]
fn a_right_click_on_a_window_goes_to_the_window_not_the_menu() {
    let mut session = session();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    client.take_events();

    move_to(&mut session, 50, 50);
    click(&mut session, RIGHT);
    session.roundtrip(&mut client);

    assert!(client.take_events().contains(&Event::PointerButton {
        button: RIGHT,
        pressed: true
    }));
    assert_eq!(session.draw().at(260, 60), BACKGROUND, "no menu opened");
}

#[test]
fn the_menu_follows_a_theme_change_while_open() {
    let mut session = session();
    open_menu(&mut session);
    session.write_config(
        "theme.css",
        "menu { background: #00ff00; color: #ffffff; }\n",
    );
    session.compositor_mut().reload_config();
    session.step();
    assert_eq!(session.draw().at(510, 220), 0xff00_ff00);
}

#[test]
fn an_action_from_a_key_closes_the_menu_and_does_not_carry_it_along() {
    let mut session = session();
    open_menu(&mut session);
    assert_eq!(session.draw().at(510, 218), PANEL);

    // Going to another workspace, by its key say, leaves the menu behind.
    session.compositor_mut().perform(&Action::NewWorkspace);
    session.step();
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
    assert_eq!(session.draw().at(510, 218), BACKGROUND, "the menu is gone");

    // Asked for again there, it opens as it does anywhere.
    session.compositor_mut().perform(&Action::ShowMenu);
    session.step();
    assert_ne!(session.draw().at(510, 218), BACKGROUND);
}

#[test]
fn moving_from_row_to_row_draws_the_menu_again_and_not_its_shadow() {
    // The built-in theme's menu casts a shadow 32 pixels soft, round the
    // panel, which is from 300 to 564 across; its rows are 32 high.
    let plain = "items:\n  - { label: One, action: quit }\n  - { label: Two, action: quit }\n";
    let mut session = Session::with_config(&[("menu.yaml", plain)]);
    open_menu(&mut session);
    move_to(&mut session, 400, 218);
    session.step();
    drop(session.draw());

    move_to(&mut session, 400, 246);
    session.step();
    let picture = session.draw();
    assert!(picture.damaged, "the rows are drawn again");
    for damage in &picture.damage {
        let (left, right) = (damage.loc.x, damage.loc.x + damage.size.w);
        assert!(left >= 300 && right <= 564, "{damage:?}");
    }
}

/// An entry for each kind of thing that can stand before a label.
const MARKED: &str = "
items:
  - { label: Terminal, action: { spawn: [/usr/bin/foot] } }
  - { label: Files, action: { spawn: [nautilus] }, icon: org.example.Files }
  - { label: Run, action: show_launcher }
  - { label: Stay awake, action: stay_awake }
  - { label: Second workspace, action: { workspace: 2 } }
";

/// How many pixels of where a sign goes, before the label of the row
/// `which`, are not the menu's own colour. The menu opened by `open_menu`
/// has a border of 1 and its rows, 32 tall, a padding of 8 at their start,
/// so the sign is drawn at 309 to 325 across, and 8 below the top of its
/// row.
fn signed(picture: &crate::common::Picture, which: i32) -> usize {
    let top = 201 + which * 32 + 8;
    let place = (309..325).flat_map(|x| (top..top + 16).map(move |y| (x, y)));
    place.filter(|&(x, y)| picture.at(x, y) != PANEL).count()
}

/// Whether the sign of the row `which` is in the accent, cyan, as one is
/// that is on: green well over red, where the text's colour and the
/// menu's glass have them nearly alike.
fn pressed(picture: &crate::common::Picture, which: i32) -> bool {
    let top = 201 + which * 32 + 8;
    let place = (309..325).flat_map(|x| (top..top + 16).map(move |y| (x, y)));
    place.map(|(x, y)| picture.at(x, y)).any(|pixel| {
        let (red, green) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff);
        green > red + 0x40
    })
}

#[test]
fn each_entry_has_a_sign_of_what_it_does_or_the_icon_of_the_program_it_starts() {
    let (yellow, cyan) = (0xffff_ff00, 0xff00_ffff);
    let icons = [("org.example.Foot", yellow), ("org.example.Files", cyan)];
    let data = crate::switcher::installed(&icons, &[("foot", "org.example.Foot")]);
    let mut session = Session::with_config(&[("menu.yaml", MARKED)]);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    open_menu(&mut session);

    let picture = session.draw();
    assert_eq!(
        picture.at(317, 217),
        yellow,
        "the icon the terminal's desktop entry names, found by the program's name"
    );
    assert_eq!(picture.at(317, 249), cyan, "the icon the menu names");
    assert!(signed(&picture, 2) > 10, "a sign for the launcher");
    assert!(signed(&picture, 3) > 10, "and for staying awake");
    assert!(!pressed(&picture, 3), "not on while it may sleep");
    assert_eq!(signed(&picture, 4), 0, "and nothing where there is no sign");
    // Under the light along the menu's top.
    let gap = (325..333).flat_map(|x| (202..361).map(move |y| (x, y)));
    let gap: Vec<u32> = gap.map(|(x, y)| picture.at(x, y)).collect();
    assert!(
        gap.iter().all(|&pixel| pixel == PANEL),
        "room before labels"
    );

    // Kept awake, the entry that lets it sleep again is on: its sign in
    // the accent.
    press(&mut session, &[key::ESCAPE]);
    session.compositor_mut().perform(&Action::StayAwake);
    open_menu(&mut session);
    assert!(pressed(&session.draw(), 3), "on");
}

#[test]
fn an_entry_starting_a_program_with_no_icon_anywhere_has_nothing_before_its_label() {
    let menu = "items:\n  - { label: Iconless, action: { spawn: [omorfos-test-iconless] } }\n";
    let mut session = Session::with_config(&[("menu.yaml", menu)]);
    let data = tempfile::TempDir::new().unwrap();
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    open_menu(&mut session);
    assert_eq!(signed(&session.draw(), 0), 0);
}

fn button(session: &mut Session, button: u32, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Button { button, pressed }, 0);
    session.step();
}

#[test]
fn a_row_pressed_acts_as_it_is_let_go_and_not_if_let_go_off_it() {
    let mut session = session();
    open_menu(&mut session);
    move_to(&mut session, 400, 217);
    session.step();
    button(&mut session, LEFT, true);
    let held = session.draw().at(400, 217);
    assert_ne!(held, RAISED, "drawn pressed, not only under the pointer");
    assert_eq!(
        session.compositor().desktop().active_workspace(),
        0,
        "not yet"
    );
    // Slid off and let go: nothing, and the menu stays.
    move_to(&mut session, 400, 258);
    session.step();
    assert_ne!(session.draw().at(400, 217), held, "not pressed off it");
    move_to(&mut session, 400, 217);
    session.step();
    assert_eq!(session.draw().at(400, 217), held, "pressed again on it");
    move_to(&mut session, 400, 258);
    session.step();
    button(&mut session, LEFT, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    assert_eq!(session.draw().at(530, 220), PANEL, "still open");
    // Pressed and let go on it, it is chosen.
    move_to(&mut session, 400, 217);
    session.step();
    click(&mut session, LEFT);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
}

#[test]
fn a_menu_is_chosen_from_by_pressing_dragging_and_letting_go() {
    let mut session = session();
    move_to(&mut session, 300, 200);
    session.step();
    button(&mut session, RIGHT, true);
    assert_eq!(session.draw().at(530, 220), PANEL, "open as it goes down");
    move_to(&mut session, 400, 217);
    session.step();
    assert_ne!(
        session.draw().at(400, 217),
        RAISED,
        "drawn pressed as it is held"
    );
    button(&mut session, RIGHT, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
}

#[test]
fn let_go_where_it_opened_the_menu_stays_open_to_be_clicked_in() {
    let mut session = session();
    open_menu(&mut session);
    assert_eq!(session.draw().at(530, 220), PANEL);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    // Dragged onto a separator and let go: nothing, and still open.
    move_to(&mut session, 300, 400);
    session.step();
    button(&mut session, RIGHT, true);
    button(&mut session, RIGHT, false);
    open_menu(&mut session);
    move_to(&mut session, 400, 237);
    session.step();
    button(&mut session, RIGHT, true);
    button(&mut session, RIGHT, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
}

#[test]
fn let_go_unmoved_on_a_row_the_menu_opened_under_it_chooses_nothing() {
    // Opened near the foot of the screen, the menu is moved up to fit,
    // and its first row is under the pointer as the button is let go.
    let mut session = session();
    move_to(&mut session, 300, 420);
    button(&mut session, RIGHT, true);
    button(&mut session, RIGHT, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    assert_ne!(session.draw().at(400, 420), BACKGROUND, "still open");
}

#[test]
fn a_right_click_let_go_a_few_pixels_off_where_it_went_down_chooses_nothing() {
    // A hand that shakes: let go five pixels lower, on the first row.
    let mut session = session();
    move_to(&mut session, 300, 200);
    button(&mut session, RIGHT, true);
    move_to(&mut session, 300, 205);
    session.step();
    button(&mut session, RIGHT, false);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    // Still open: the row after the separator is the panel's.
    assert_eq!(session.draw().at(530, 260), PANEL, "still open");
}

#[test]
fn a_row_is_as_tall_as_its_words_drawn_whole_and_no_less_than_the_theme_says() {
    // At 40pt a line is 66 units, over the 32 the built-in theme makes a
    // row: "Second workspace" is as tall as its words, from 201 to 266,
    // which are drawn whole, clear of its top and its foot (ADR 136).
    // With the built-in bindings, Super+2 is at the end of the row.
    let lit_at = |keys: &str, theme: &str, y: i32| {
        let files = [
            ("menu.yaml", MENU),
            ("keys.yaml", keys),
            ("theme.css", theme),
        ];
        let mut session = Session::with_config(&files);
        open_menu(&mut session);
        move_to(&mut session, 400, y);
        session.step();
        session.draw()
    };
    let first = |picture: &crate::common::Picture| picture.at(556, 230) == RAISED;
    let reaches = |keys: &str, theme: &str, foot: i32| {
        assert!(
            first(&lit_at(keys, theme, foot)),
            "{theme}: the first row reaches {foot}"
        );
        assert!(
            !first(&lit_at(keys, theme, foot + 1)),
            "{theme}: and no further"
        );
    };
    // Whatever is written on the first row, and where.
    let inked = |picture: &crate::common::Picture, across: std::ops::Range<i32>| {
        let rows = (201..=266).filter(|y| across.clone().any(|x| picture.at(x, *y) != RAISED));
        let rows: Vec<i32> = rows.collect();
        assert!(!rows.is_empty(), "nothing written in {across:?}");
        (rows[0], rows[rows.len() - 1])
    };
    // Its label large, its keys small: as tall as the label.
    let label = "menu { font-size: 40pt; } menu > item > kbd { font-size: 8pt; }";
    reaches(KEYS, label, 266);
    let (top, foot) = inked(&lit_at(KEYS, label, 230), 310..540);
    assert!(top > 201 && foot < 266, "{top}..={foot}, cut");
    // Its keys large, its label small: as tall as the keys, drawn whole at
    // the row's end.
    let keys = "menu > item > kbd { font-size: 40pt; }";
    let bound = "defaults: true\n";
    reaches(bound, keys, 266);
    let (top, foot) = inked(&lit_at(bound, keys, 230), 500..552);
    assert!(top > 201 && foot < 266, "{top}..={foot}, cut");
    let unbound = lit_at(KEYS, keys, 230);
    let blank = (201..=266).all(|y| (500..552).all(|x| unbound.at(x, y) == RAISED));
    assert!(blank, "where the keys are, and nothing else");
    // Small text keeps the theme's 32.
    reaches(KEYS, "menu { font-size: 6pt; }", 232);
}
