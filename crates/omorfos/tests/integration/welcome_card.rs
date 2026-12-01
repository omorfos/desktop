//! The welcome card as the compositor shows it (ADR 126): asked for, in the
//! middle of the screen on the cards' glass; driven by the keys and the
//! pointer as "About" is; a choice on it saved to `config.yaml`; and what
//! the review of 1 December 2026 found of it put right.

use omorfos::Input;
use omorfos_config::Action;
use smithay::input::keyboard::Keycode;

use crate::common::{Session, key};
use crate::windows::{BACKGROUND, GREEN};

const LEFT_BUTTON: u32 = 0x110;
/// A screen the whole card stands on.
const SCREEN: (i32, i32) = (1000, 960);
const MAGENTA: u32 = 0xffff_00ff;
/// The card drawn on magenta, with nothing blurred or shadowed round it.
const MARKED: &str = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                      box-shadow: none; }\n";

fn shown(theme: &str) -> Session {
    let mut session = Session::with_config(&[("theme.css", theme)]);
    session.resize_screen(SCREEN);
    point(&mut session, (2, 2));
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    session
}

fn point(session: &mut Session, (x, y): (i32, i32)) {
    let to = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(to, 0);
    session.settle();
}

fn button(session: &mut Session, pressed: bool) {
    let input = Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(input, 0);
    session.settle();
}

fn click(session: &mut Session, at: (i32, i32)) {
    point(session, at);
    button(session, true);
    button(session, false);
}

fn tap(session: &mut Session, code: Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.settle();
}

/// Where the card is on the screen, as its magenta ground says: its left,
/// top, right and foot.
fn card(session: &mut Session) -> (i32, i32, i32, i32) {
    let screen = session.draw();
    let middle = (SCREEN.0 / 2, SCREEN.1 / 2);
    let across: Vec<i32> = (0..SCREEN.0)
        .filter(|&x| screen.at(x, middle.1) == MAGENTA)
        .collect();
    let down: Vec<i32> = (0..SCREEN.1)
        .filter(|&y| screen.at(middle.0, y) == MAGENTA)
        .collect();
    (
        across[0],
        down[0],
        across[across.len() - 1],
        down[down.len() - 1],
    )
}

/// The middle of Next, at the foot's right, inside the card's border and
/// padding of 21: 120 wide and 36 tall.
fn next(card: (i32, i32, i32, i32)) -> (i32, i32) {
    let (_, _, right, foot) = card;
    (right - 21 - 60, foot - 21 - 18)
}

/// The pixels of `area` of the screen.
fn pixels(session: &mut Session, (left, top, right, foot): (i32, i32, i32, i32)) -> Vec<u32> {
    let screen = session.draw();
    let all = (top..foot).flat_map(|y| (left..right).map(move |x| (x, y)));
    all.map(|(x, y)| screen.at(x, y)).collect()
}

/// Next's own pixels.
fn next_button(session: &mut Session, card: (i32, i32, i32, i32)) -> Vec<u32> {
    let (x, y) = next(card);
    pixels(session, (x - 50, y - 14, x + 50, y + 14))
}

#[test]
fn asked_for_the_card_is_shown_in_the_middle_in_the_cards_parts_and_put_away() {
    let mut session = shown(MARKED);
    // Drawn in "About"'s parts: its ground is the magenta of `dialog.about`.
    let (left, top, right, foot) = card(&mut session);
    let middle = (i32::midpoint(left, right), i32::midpoint(top, foot));
    assert!((middle.0 - SCREEN.0 / 2).abs() <= 1, "{middle:?}");
    // Escape puts it away.
    tap(&mut session, key::ESCAPE);
    assert_eq!(
        session.draw().at(left + 4, middle.1),
        BACKGROUND,
        "put away"
    );
    // A press beside it does, and reaches no window under it.
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    session.roundtrip(&mut client);
    client.take_events();
    click(&mut session, (2, 2));
    assert_eq!(
        session.draw().at(left + 4, middle.1),
        BACKGROUND,
        "pressed beside"
    );
    session.roundtrip(&mut client);
    let events = client.take_events();
    let pressed = events
        .iter()
        .any(|event| matches!(event, crate::common::Event::PointerButton { .. }));
    assert!(!pressed, "no window saw the press");
    drop(window);
}

#[test]
fn asked_for_again_while_it_is_shown_it_keeps_its_step() {
    let mut session = shown(MARKED);
    let place = card(&mut session);
    let first = pixels(&mut session, place);
    tap(&mut session, key::RETURN);
    let second = pixels(&mut session, place);
    assert_ne!(first, second, "on to the next step");
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    assert_eq!(pixels(&mut session, place), second, "still there");
}

#[test]
fn next_lights_under_the_pointer_and_not_once_it_has_left_the_card() {
    let mut session = shown(MARKED);
    let place = card(&mut session);
    let away = next_button(&mut session, place);
    point(&mut session, next(place));
    let under = next_button(&mut session, place);
    // Lit under the pointer (finding 1 of the review of 1 December 2026).
    assert_ne!(under, away, "lit");
    // Gone beside the card, as it was (finding 2).
    point(&mut session, (2, 2));
    assert_eq!(next_button(&mut session, place), away, "not left lit");
}

#[test]
fn a_click_rings_nothing_and_tab_rings_the_bead_first_inside_the_card() {
    let ringed = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                  box-shadow: none; }\n\
                  dialog.about > button.close:focus { outline: 2px solid #00ffff; }\n";
    let mut session = shown(ringed);
    let place = card(&mut session);
    let (left, top, ..) = place;
    let cyan = |session: &mut Session| {
        let screen = session.draw();
        let all = (0..SCREEN.1).flat_map(|y| (0..SCREEN.0).map(move |x| (x, y)));
        all.filter(|&(x, y)| screen.at(x, y) == 0xff00_ffff)
            .collect::<Vec<_>>()
    };
    // Nothing ringed as it opens, the keyboard on Next unringed (finding
    // 7); a click on the card rings nothing.
    assert_eq!(cyan(&mut session), []);
    click(&mut session, (i32::midpoint(left, place.2), top + 100));
    assert_eq!(cyan(&mut session), [], "a click rings nothing");
    // Tab: the bead first, as on "About" (finding 6), its ring inside the
    // card's rounded corner (finding 3).
    tap(&mut session, key::TAB);
    let ring = cyan(&mut session);
    assert!(ring.len() > 20, "{}", ring.len());
    let outside = ring.iter().filter(|&&(x, y)| x < left || y < top).count();
    assert_eq!(outside, 0, "the ring inside the card");
}

#[test]
fn the_buttons_of_the_welcome_card_are_pointed_at_with_a_hand() {
    const YELLOW: u32 = 0xffff_ff00;
    let mut session = shown(MARKED);
    let place = card(&mut session);
    let themes =
        session.install_cursors("default", &[("default", 8, GREEN), ("pointer", 8, YELLOW)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let (x, y) = next(place);
    assert_eq!(
        crate::cursors::pointer_at(&mut session, x, y),
        YELLOW,
        "finding 8"
    );
    let (left, top, ..) = place;
    assert_eq!(
        crate::cursors::pointer_at(&mut session, left + 30, top + 120),
        GREEN,
        "on the card, on nothing pressed"
    );
}

#[test]
fn the_keys_that_matter_are_drawn_as_keys() {
    let keyed = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; }\n\
                 dialog.about > kbd { background: #00ff00; }\n";
    let mut session = shown(keyed);
    let place = card(&mut session);
    let green = |session: &mut Session| {
        pixels(session, place)
            .iter()
            .filter(|&&pixel| pixel == 0xff00_ff00)
            .count()
    };
    let welcome = green(&mut session);
    // On to the keys, each drawn in a box of `dialog.about > kbd`.
    tap(&mut session, key::RETURN);
    assert!(green(&mut session) > welcome + 200, "keys drawn as keys");
}

#[test]
fn a_scheme_chosen_is_saved_to_config_yaml_keeping_what_else_it_says() {
    let mut session = shown(MARKED);
    std::fs::write(
        session.config.path().join("config.yaml"),
        "# Mine.\noutput: { scale: 1 }\n",
    )
    .unwrap();
    session.settle();
    // On to the schemes, then right to Light, and Enter.
    tap(&mut session, key::RETURN);
    tap(&mut session, key::RETURN);
    tap(&mut session, key::UP);
    tap(&mut session, key::RIGHT);
    tap(&mut session, key::RETURN);
    let written = std::fs::read_to_string(session.config.path().join("config.yaml")).unwrap();
    assert!(written.starts_with("# Mine.\n"), "{written}");
    assert!(written.contains("scheme: light"), "{written}");
}

/// Whether the card is shown, on its magenta ground: in its padding at its
/// left, half way down, where no words of it reach, the card 740 wide in
/// the middle.
fn on_screen(session: &mut Session) -> bool {
    session.draw().at(SCREEN.0 / 2 - 740 / 2 + 8, SCREEN.1 / 2) == MAGENTA
}

#[test]
fn a_login_is_greeted_once_and_not_again_once_it_is_closed() {
    let mut session = Session::with_config(&[("theme.css", MARKED)]);
    session.resize_screen(SCREEN);
    point(&mut session, (2, 2));
    let state = tempfile::TempDir::new().unwrap();
    session.compositor_mut().set_state_directory(state.path());
    session.compositor_mut().greet();
    session.settle();
    assert!(on_screen(&mut session), "greeted");
    // Closed, it is marked so in the session's state directory.
    tap(&mut session, key::ESCAPE);
    assert!(state.path().join("welcomed").exists());
    session.compositor_mut().greet();
    session.settle();
    assert!(!on_screen(&mut session), "not again");
    // Asked for, it is shown all the same.
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    assert!(on_screen(&mut session), "asked for");
}

#[test]
fn with_no_state_directory_a_login_is_greeted_and_nothing_is_marked() {
    let mut session = shown(MARKED);
    let config = session.config.path().to_owned();
    tap(&mut session, key::ESCAPE);
    assert!(!on_screen(&mut session));
    let marked = std::fs::read_dir(&config).unwrap();
    let marked = marked
        .filter_map(Result::ok)
        .any(|entry| entry.file_name() == "welcomed");
    assert!(!marked, "nothing marked");
    session.compositor_mut().greet();
    session.settle();
    assert!(on_screen(&mut session), "greeted again");
}

#[test]
fn a_card_that_cannot_be_marked_closed_says_so() {
    let mut session = Session::with_config(&[("theme.css", MARKED)]);
    session.resize_screen(SCREEN);
    // A state directory that is a file, under which nothing can be written.
    let state = tempfile::NamedTempFile::new().unwrap();
    session.compositor_mut().set_state_directory(state.path());
    session.compositor_mut().greet();
    session.settle();
    tap(&mut session, key::ESCAPE);
    assert!(!on_screen(&mut session), "put away all the same");
    let said: Vec<&str> = session.compositor().events().collect();
    let told = said
        .iter()
        .any(|said| said.contains("could not be marked as closed"));
    assert!(told, "{said:?}");
}

/// Taps `code` with `held` held down.
fn chord(session: &mut Session, held: Keycode, code: Keycode) {
    let input = |code, pressed| Input::Key { code, pressed };
    session.compositor_mut().input(input(held, true), 0);
    tap(session, code);
    session.compositor_mut().input(input(held, false), 0);
    session.settle();
}

/// The cyan pixels of the card, where its rings are drawn.
fn ringed(session: &mut Session, place: (i32, i32, i32, i32)) -> Vec<usize> {
    let all = pixels(session, place);
    let cyan = all
        .iter()
        .enumerate()
        .filter(|(_, pixel)| **pixel == 0xff00_ffff);
    cyan.map(|(at, _)| at).collect()
}

#[test]
fn the_arrows_move_the_ring_and_a_key_held_with_ctrl_is_not_the_cards() {
    let rings = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; }\n\
                 dialog.welcome > thumbnail:focus, dialog.question > button:focus \
                 { outline: 2px solid #00ffff; }\n";
    let mut session = shown(rings);
    let place = card(&mut session);
    // On to the schemes, the ring on the one in use as Up goes to them.
    tap(&mut session, key::RETURN);
    tap(&mut session, key::RETURN);
    tap(&mut session, key::UP);
    let first = ringed(&mut session, place);
    assert!(!first.is_empty(), "ringed");
    tap(&mut session, key::RIGHT);
    let second = ringed(&mut session, place);
    assert_ne!(second, first, "right");
    // Ctrl held, the arrow is not the card's.
    chord(&mut session, key::CONTROL, key::LEFT);
    assert_eq!(ringed(&mut session, place), second, "not with Ctrl");
    tap(&mut session, key::LEFT);
    assert_eq!(ringed(&mut session, place), first, "left");
    // Nor is a key the card does nothing with.
    tap(&mut session, key::A);
    assert_eq!(ringed(&mut session, place), first, "a letter");
    // Down to Next, and Shift with Tab back round to Back.
    tap(&mut session, key::DOWN);
    let next = ringed(&mut session, place);
    assert_ne!(next, first, "down");
    chord(&mut session, key::SHIFT, key::TAB);
    let back = ringed(&mut session, place);
    assert!(!back.is_empty(), "ringed");
    assert_ne!(back, next, "back round");
}

#[test]
fn under_the_default_theme_it_is_drawn_with_the_cards_shadow() {
    let screen = |theme: &str| {
        let mut session = Session::with_config(&[("theme.css", theme)]);
        session.resize_screen(SCREEN);
        point(&mut session, (2, 2));
        let before = session.draw();
        session.compositor_mut().perform(&Action::ShowWelcome);
        session.settle();
        let after = session.draw();
        let all = (0..SCREEN.1).flat_map(|y| (0..SCREEN.0).map(move |x| (x, y)));
        let changed = all.filter(|&(x, y)| after.at(x, y) != before.at(x, y));
        changed.count()
    };
    let shadowed = screen("");
    let bare = screen("dialog.about { box-shadow: none; }\n");
    assert!(shadowed > bare, "{shadowed} {bare}");
}

#[test]
fn a_wallpaper_chosen_is_saved_by_where_its_pictures_are() {
    // A place of data with the wallpapers Prism and Spill in it.
    let data = tempfile::TempDir::new().unwrap();
    let there = data.path().join("backgrounds/omorfos");
    std::fs::create_dir_all(&there).unwrap();
    for design in ["prism", "spill"] {
        for scheme in ["dark", "light"] {
            std::fs::write(there.join(format!("{design}-{scheme}.png")), "").unwrap();
        }
    }
    let mut session = Session::with_config(&[("theme.css", MARKED)]);
    session.resize_screen(SCREEN);
    session
        .compositor_mut()
        .set_data_directories(vec![data.path().to_owned()]);
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    // On to the wallpapers, Up to Prism, in use, and right to Spill.
    for code in [
        key::RETURN,
        key::RETURN,
        key::RETURN,
        key::UP,
        key::RIGHT,
        key::RETURN,
    ] {
        tap(&mut session, code);
    }
    let written = std::fs::read_to_string(session.config.path().join("config.yaml")).unwrap();
    let spill = data.path().join("backgrounds/omorfos/spill-dark.png");
    assert!(written.contains(&spill.display().to_string()), "{written}");
}

#[test]
fn a_choice_config_yaml_cannot_take_leaves_it_as_it_was_and_is_said_on_the_card() {
    let mut session = shown(MARKED);
    let place = card(&mut session);
    let at = session.config.path().join("config.yaml");
    let written = "appearance: { accent: teal }\n";
    std::fs::write(&at, written).unwrap();
    session.settle();
    tap(&mut session, key::RETURN);
    tap(&mut session, key::RETURN);
    tap(&mut session, key::UP);
    tap(&mut session, key::RIGHT);
    let chosen = pixels(&mut session, place);
    tap(&mut session, key::RETURN);
    assert_eq!(std::fs::read_to_string(&at).unwrap(), written);
    assert_ne!(pixels(&mut session, place), chosen, "why, said on the card");
}

#[test]
fn under_the_card_of_the_keys_the_welcome_card_takes_neither_keys_nor_the_pointer() {
    const YELLOW: u32 = 0xffff_ff00;
    let rings = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; }\n\
                 dialog.welcome > thumbnail:focus, dialog.question > button:focus \
                 { outline: 2px solid #00ffff; }\n";
    let mut session = shown(rings);
    let place = card(&mut session);
    // On to the schemes, the ring on one of them.
    for code in [key::RETURN, key::RETURN, key::UP] {
        tap(&mut session, code);
    }
    let ring = ringed(&mut session, place);
    // The card of the keys over it, by its binding.
    session.compositor_mut().perform(&Action::ShowKeys);
    session.settle();
    tap(&mut session, key::RIGHT);
    // Over the card of the keys, above where Next is under it: the arrow.
    let themes =
        session.install_cursors("default", &[("default", 8, GREEN), ("pointer", 8, YELLOW)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let (x, y) = next(place);
    let over = crate::cursors::pointer_at(&mut session, x - 40, y);
    tap(&mut session, key::ESCAPE);
    assert_eq!(ringed(&mut session, place), ring, "the ring stayed");
    assert_eq!(over, GREEN, "no hand over the card of the keys");
}

#[test]
fn on_a_screen_narrower_than_it_the_card_is_as_wide_as_the_screen_allows() {
    // Finding 9 of the review of the three cards: on a screen 640 wide, its
    // right with Next was off the screen.
    let mut session = Session::with_config(&[("theme.css", MARKED)]);
    session.resize_screen((640, 960));
    point(&mut session, (2, 2));
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    let screen = session.draw();
    let across: Vec<i32> = (0..640).filter(|&x| screen.at(x, 480) == MAGENTA).collect();
    let (left, right) = (across[0], across[across.len() - 1]);
    // Its ground inside its border of 1, the card within margins of 12.
    assert_eq!(
        (left - 1, right + 1),
        (12, 640 - 12 - 1),
        "within the margins"
    );
    // Next, whole, inside it: a button's ground, not the card's, at its
    // middle.
    let down: Vec<i32> = (0..960).filter(|&y| screen.at(320, y) == MAGENTA).collect();
    let foot = down[down.len() - 1];
    let (x, y) = next((left, down[0], right, foot));
    assert_ne!(screen.at(x, y), MAGENTA, "Next drawn");
    assert_ne!(screen.at(x + 50, y), MAGENTA, "Next whole");
}

#[test]
fn a_row_of_its_keys_cut_short_shows_all_of_itself_by_the_pointer_or_tab() {
    // Finding 1 of the review of the three cards: at twice the size what a
    // key does was cut short on the welcome card, and nothing showed it.
    let large = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; font-size: 22pt; }\n";
    let mut session = shown(large);
    tap(&mut session, key::RETURN);
    let place = card(&mut session);
    let (left, top, _, foot) = place;
    // Down its left, a row that shows all of itself.
    let found = (top..foot).step_by(4).find_map(|y| {
        point(&mut session, (2, 2));
        point(&mut session, (left + 30, y));
        let said = session.compositor().welcome_tooltip().to_vec();
        (!said.is_empty()).then_some(said)
    });
    let said = found.unwrap_or_default();
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[1].contains('+'), "its keys: {said:?}");
    // Drawn beside the row, over the card and what is under it.
    let with = session.draw();
    // Off it, none; by Tab, the bead first, then the row.
    point(&mut session, (2, 2));
    assert_eq!(session.compositor().welcome_tooltip(), [] as [&str; 0]);
    let without = session.draw();
    let all = (0..SCREEN.1).flat_map(|y| (0..SCREEN.0).map(move |x| (x, y)));
    let shown = all
        .filter(|&(x, y)| with.at(x, y) != without.at(x, y))
        .count();
    assert!(shown > 500, "drawn: {shown}");
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    assert_eq!(session.compositor().welcome_tooltip(), said, "by Tab");
    // Enter on the row does nothing to it.
    tap(&mut session, key::RETURN);
    assert_eq!(session.compositor().welcome_tooltip(), said, "Enter");
    // Escape takes it, and leaves the card; again, the card goes.
    tap(&mut session, key::ESCAPE);
    assert_eq!(session.compositor().welcome_tooltip(), [] as [&str; 0]);
    assert_eq!(
        session.draw().at(left + 4, top + 4),
        MAGENTA,
        "the card stays"
    );
    tap(&mut session, key::ESCAPE);
    assert_ne!(
        session.draw().at(left + 4, top + 4),
        MAGENTA,
        "the card goes"
    );
}

#[test]
fn a_name_of_a_picture_cut_short_is_shown_whole_while_the_picture_is_ringed() {
    let large = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; }\n\
                 dialog.about > detail { font-size: 40pt; }\n";
    let mut session = shown(large);
    for code in [key::RETURN, key::RETURN, key::UP, key::RIGHT, key::RIGHT] {
        tap(&mut session, code);
    }
    let said = session.compositor().welcome_tooltip().to_vec();
    assert_eq!(said.len(), 1, "{said:?}");
    // Moved off it, to Next, none.
    tap(&mut session, key::DOWN);
    assert_eq!(session.compositor().welcome_tooltip(), [] as [&str; 0]);
}

/// Whether `client` was given a key since it was last asked.
fn keyed(session: &mut Session, client: &mut crate::common::Client) -> bool {
    session.roundtrip(client);
    let events = client.take_events();
    events
        .iter()
        .any(|event| matches!(event, crate::common::Event::Key { pressed: true, .. }))
}

#[test]
fn a_binding_that_opens_something_has_the_card_step_aside_until_it_is_taken_back() {
    // Finding 4 of the review of the three cards: the keys the card
    // teaches opened what could then not be typed into.
    let mut session = Session::with_config(&[("theme.css", MARKED)]);
    session.resize_screen(SCREEN);
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    point(&mut session, (2, 2));
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    session.roundtrip(&mut client);
    client.take_events();
    tap(&mut session, key::A);
    assert!(!keyed(&mut session, &mut client), "the card has the keys");
    // Something opened by a binding: the card steps aside, at its step,
    // and what has the keyboard has the keys.
    let command = omorfos_config::Command::new("true", Vec::<String>::new()).unwrap();
    session
        .compositor_mut()
        .perform(&Action::Spawn(command.into()));
    session.settle();
    tap(&mut session, key::A);
    assert!(keyed(&mut session, &mut client), "the window has them");
    // Still seen, behind the windows, and taken back by a press on it.
    assert!(on_screen(&mut session), "still there");
    click(&mut session, (SCREEN.0 / 2, SCREEN.1 / 2));
    session.roundtrip(&mut client);
    client.take_events();
    tap(&mut session, key::A);
    assert!(!keyed(&mut session, &mut client), "taken back");
    // Aside again, show_welcome takes it back too.
    session.compositor_mut().perform(&Action::ShowLauncher);
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    tap(&mut session, key::A);
    assert!(!keyed(&mut session, &mut client), "shown again");
    drop(window);
}

#[test]
fn on_a_screen_shorter_than_it_the_card_moves_to_keep_what_the_keyboard_is_on_in_sight() {
    // Finding 9 of the review of the three cards: on a screen shorter than
    // it, its foot, with Next, was off the screen.
    let large = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; }\n\
                 dialog.question > button:focus { outline: 2px solid #00ffff; }\n\
                 * { font-size: 22pt; }\n";
    let mut session = Session::with_config(&[("theme.css", large)]);
    session.resize_screen((1000, 400));
    point(&mut session, (2, 2));
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    let column = |session: &mut Session| {
        let screen = session.draw();
        (0..400)
            .filter(|&y| screen.at(500, y) == MAGENTA)
            .collect::<Vec<i32>>()
    };
    let ring = |session: &mut Session| {
        let screen = session.draw();
        let all = (0..400).flat_map(|y| (0..1000).map(move |x| (x, y)));
        all.filter(|&(x, y)| screen.at(x, y) == 0xff00_ffff).count()
    };
    // Its top in sight, within the margin, its foot below the screen.
    let first = column(&mut session);
    assert!(first[0] <= 14, "{first:?}");
    assert_eq!(first[first.len() - 1], 399, "its foot below");
    // Shift and Tab rings Next, the last, under the screen: the card moves
    // up, its ring whole in sight.
    chord(&mut session, key::SHIFT, key::TAB);
    let moved = column(&mut session);
    assert!(moved[0] > first[0], "moved up");
    let whole = ring(&mut session);
    assert!(whole > 300, "Next's ring in sight: {whole}");
    // Tab, to the bead at its top: back down, its top in sight.
    tap(&mut session, key::TAB);
    let back = column(&mut session);
    assert!(back[0] <= first[0], "back: {back:?}");
    // The wheel scrolls it as well, as far as its foot.
    let input = Input::Scroll {
        horizontal: 0.0,
        vertical: 5000.0,
    };
    session.compositor_mut().input(input, 0);
    session.settle();
    let foot = column(&mut session);
    assert!(
        foot[foot.len() - 1] < 400 - 10,
        "its foot in sight: {foot:?}"
    );
}

#[test]
fn asked_for_while_the_session_is_locked_the_card_is_not_shown() {
    // On the screen of 640 by 480 the locker fills.
    let mut session = Session::with_config(&[("theme.css", MARKED)]);
    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    session.compositor_mut().perform(&Action::ShowWelcome);
    session.settle();
    // Nor once it is unlocked: asked for while locked, it was not shown.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.settle();
    // In its padding at its left, inside the margin and its border.
    assert_ne!(session.draw().at(16, 240), MAGENTA, "not shown");
}

#[test]
fn enter_goes_through_the_steps_and_finish_on_the_last_puts_it_away() {
    let mut session = shown(MARKED);
    let place = card(&mut session);
    let (left, top, ..) = place;
    // Each step drawn otherwise than the one before, until Finish.
    let mut steps = 1;
    let mut before = pixels(&mut session, place);
    while session.draw().at(left + 4, top + 4) == MAGENTA && steps < 10 {
        tap(&mut session, key::RETURN);
        let now = pixels(&mut session, place);
        assert_ne!(now, before, "step {steps}");
        before = now;
        steps += 1;
    }
    // A welcome, the keys and the schemes at least, then put away.
    assert!((4..10).contains(&steps), "{steps}");
}

#[test]
fn its_bead_follows_appearance_buttons_as_config_yaml_changes() {
    let green = "dialog.about { background: #ff00ff; backdrop-filter: none; \
                 box-shadow: none; }\n\
                 dialog.about > button.close { background: #00ff00; }\n";
    let mut session = shown(green);
    let (left, top, right, _) = card(&mut session);
    let corner = |session: &mut Session, from: i32| {
        let screen = session.draw();
        let all = (top..top + 40).flat_map(|y| (from..from + 40).map(move |x| (x, y)));
        all.filter(|&(x, y)| screen.at(x, y) == 0xff00_ff00).count()
    };
    assert!(corner(&mut session, left) > 50, "at the left");
    assert_eq!(corner(&mut session, right - 40), 0);
    session.write_config("config.yaml", "appearance: { buttons: right }\n");
    session.settle();
    assert_eq!(corner(&mut session, left), 0, "gone from the left");
    assert!(corner(&mut session, right - 40) > 50, "at the right");
}

#[test]
fn its_keys_follow_keys_yaml_as_it_changes() {
    let mut session = shown(MARKED);
    tap(&mut session, key::RETURN);
    let place = card(&mut session);
    let before = pixels(&mut session, place);
    session.write_config(
        "keys.yaml",
        "bindings:\n  - { keys: Super+t, action: { open: terminal } }\nunbind: [Super+Return]\n",
    );
    session.settle();
    assert_ne!(pixels(&mut session, place), before, "the terminal's keys");
}

#[test]
fn its_dots_slide_to_the_next_step_over_a_moment_and_at_once_where_motion_is_reduced() {
    for (config, moves) in [("", true), ("appearance: { reduce_motion: true }\n", false)] {
        let mut session = Session::with_config(&[("theme.css", MARKED), ("config.yaml", config)]);
        session.resize_screen(SCREEN);
        point(&mut session, (2, 2));
        session.compositor_mut().perform(&Action::ShowWelcome);
        session.settle();
        let place = card(&mut session);
        // Enter, and a frame on: the dots on their way, a frame asked for
        // after it; or, motion reduced, where they go, and none.
        for pressed in [true, false] {
            let input = Input::Key {
                code: key::RETURN,
                pressed,
            };
            session.compositor_mut().input(input, 0);
        }
        session.step();
        let first = pixels(&mut session, place);
        assert_eq!(session.compositor().deadline().is_some(), moves, "{config}");
        // Half way through, the dots between where they were and where
        // they go; then at rest.
        session.advance(std::time::Duration::from_millis(120));
        let between = pixels(&mut session, place);
        session.settle();
        assert_eq!(session.compositor().deadline(), None, "at rest: {config}");
        let rest = pixels(&mut session, place);
        assert_eq!(between != first, moves, "on their way: {config}");
        assert_eq!(between != rest, moves, "not there yet: {config}");
    }
}
