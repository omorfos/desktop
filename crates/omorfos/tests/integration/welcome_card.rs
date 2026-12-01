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

/// Whether the card is shown, on its magenta ground, in the middle.
fn on_screen(session: &mut Session) -> bool {
    session.draw().at(SCREEN.0 / 2, SCREEN.1 / 2) == MAGENTA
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
