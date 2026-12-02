//! "About omorfos": shown in the middle of the screen when asked for, over
//! everything, and put away by Escape, a click beside it, its button that
//! closes, or asking again;
//! no taller than its screen, what it lists scrolled by the wheel and the
//! keys, which no window sees while it is shown; what the computer is,
//! which its button, or Enter, copies for any program to paste.

use std::time::Duration;

use omorfos::Input;
use omorfos_config::Action;
use smithay::input::keyboard::Keycode;

use crate::common::{Event, HEIGHT, Session, WIDTH, key};
use crate::windows::{BACKGROUND, GREEN};

const LEFT_BUTTON: u32 = 0x110;
/// What "About" is drawn on in the dark scheme: its glass, solid in the
/// surface's colour where what is behind is not blurred.
const SURFACE: u32 = 0xff14_1c38;
const UNBLURRED: u32 = 0xff13_1934;
/// And where a theme takes both its blur and its shadow away: the surface
/// at 84% over the background.
const BARE: u32 = 0xff13_1a35;

/// Where "About" has nothing drawn on it but its ground: a little inside
/// its left edge, half way down, the screen being 640 wide and it as wide
/// less 12 each side.
const GROUND: (i32, i32) = (12 + 8, HEIGHT / 2);

/// A session whose "About" is not blurred, which in the software
/// renderer takes seconds a picture: over the plain background it is the
/// same colour.
fn unblurred() -> Session {
    Session::with_config(&[("theme.css", "dialog.about { backdrop-filter: none; }\n")])
}

fn about(session: &mut Session) {
    session.compositor_mut().perform(&Action::About);
    session.settle();
}

fn tap(session: &mut Session, code: Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.settle();
}

fn click(session: &mut Session, (x, y): (i32, i32)) {
    let position = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(position, 0);
    for pressed in [true, false] {
        let input = Input::Button {
            button: LEFT_BUTTON,
            pressed,
        };
        session.compositor_mut().input(input, 0);
    }
    session.settle();
}

/// The rows of the screen down the middle of "About" with something drawn
/// on its ground: its text, and the mark.
fn inked(session: &mut Session) -> usize {
    let screen = session.draw();
    let (left, right) = (GROUND.0 + 12, WIDTH - GROUND.0 - 12);
    (0..HEIGHT)
        .filter(|&y| (left..right).any(|x| ![SURFACE, BACKGROUND].contains(&screen.at(x, y))))
        .count()
}

#[test]
fn about_is_shown_in_the_middle_with_what_it_says_and_escape_puts_it_away() {
    let mut session = Session::new();
    assert_eq!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND);
    about(&mut session);
    let screen = session.draw();
    assert_eq!(screen.at(GROUND.0, GROUND.1), SURFACE, "its ground");
    assert_ne!(screen.at(4, 4), SURFACE, "and not the whole screen");
    // The mark and some twenty lines of words, each some rows of ink.
    let rows = inked(&mut session);
    assert!(rows > 150, "{rows}");
    tap(&mut session, key::ESCAPE);
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        BACKGROUND,
        "put away"
    );
}

#[test]
fn a_click_beside_about_puts_it_away_and_reaches_no_window_and_one_on_it_does_nothing() {
    let mut session = unblurred();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    click(&mut session, GROUND);
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        UNBLURRED,
        "still shown"
    );
    session.roundtrip(&mut client);
    client.take_events();
    // On the window, which is at the top left, and beside "About".
    click(&mut session, (5, 60));
    session.roundtrip(&mut client);
    let events = client.take_events();
    let pressed = events
        .iter()
        .any(|event| matches!(event, Event::PointerButton { .. }));
    assert!(!pressed, "the window under the click is not pressed");
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        BACKGROUND,
        "put away"
    );
    drop(window);
}

#[test]
fn about_asked_for_again_goes_and_is_painted_again_as_the_scheme_changes() {
    let mut session = unblurred();
    about(&mut session);
    session.write_config("config.yaml", "appearance: { scheme: light }\n");
    session.compositor_mut().reload_config();
    session.settle();
    // Cream, glass over cream.
    let light = |pixel: u32| {
        pixel.to_be_bytes()[1..]
            .iter()
            .all(|&channel| channel > 0xe0)
    };
    let ground = session.draw().at(GROUND.0, GROUND.1);
    assert!(light(ground), "{ground:#x}");
    let shown = ground;
    about(&mut session);
    let ground = session.draw().at(GROUND.0, GROUND.1);
    assert!(light(ground) && ground != shown, "gone: {ground:#x}");
}

#[test]
fn about_fades_out_as_it_goes_and_a_theme_may_give_it_no_shadow() {
    let theme = "dialog.about { backdrop-filter: none; }\n\
                 dialog.about:state(closing) { transition: 100ms linear; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    about(&mut session);
    for pressed in [true, false] {
        let escape = Input::Key {
            code: key::ESCAPE,
            pressed,
        };
        session.compositor_mut().input(escape, 0);
    }
    // It begins to go, and is half way through its time to go.
    session.step();
    session.advance(Duration::from_millis(50));
    let fading = session.draw().at(GROUND.0, GROUND.1);
    assert!(
        ![BACKGROUND, UNBLURRED].contains(&fading),
        "fading: {fading:#x}"
    );
    session.settle();
    assert_eq!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND);

    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n";
    session.write_config("theme.css", theme);
    session.compositor_mut().reload_config();
    about(&mut session);
    // Its shadow under it no longer shows through its glass.
    assert_eq!(session.draw().at(GROUND.0, GROUND.1), BARE);
}

/// The colour of the bead that closes "About" in the dark scheme, the
/// colour of closing, and of its cross, the background's.
const DANGER: u32 = 0xfff8_616d;
const CROSS: u32 = 0xff0c_1226;

/// Moves the pointer to `at`, and draws the frame that sees it there.
fn point(session: &mut Session, (x, y): (i32, i32)) {
    let position = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(position, 0);
    session.step();
}

/// Where on the screen `ink` is, inside the top of "About", which is 12
/// units in from the screen's edges.
fn inked_with(session: &mut Session, ink: u32) -> Vec<(i32, i32)> {
    let screen = session.draw();
    (12..12 + 60)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| screen.at(x, y) == ink)
        .collect()
}

/// The span across and down that `points` take, each from the least to
/// the most. No points at all span nothing at 0, which the tests find
/// wanting, as nothing they look for is there.
fn span(points: &[(i32, i32)]) -> ((i32, i32), (i32, i32)) {
    let xs = points.iter().map(|(x, _)| *x);
    let ys = points.iter().map(|(_, y)| *y);
    let most = |of: &mut dyn Iterator<Item = i32>, least: bool| {
        let found = if least { of.min() } else { of.max() };
        found.unwrap_or_default()
    };
    let across = (most(&mut xs.clone(), true), most(&mut xs.clone(), false));
    let down = (most(&mut ys.clone(), true), most(&mut ys.clone(), false));
    (across, down)
}

#[test]
fn the_bead_that_closes_about_is_always_in_its_top_left_corner_cross_and_all() {
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    // The pointer beside "About", in the corner of the screen below it.
    point(&mut session, (4, HEIGHT - 4));
    about(&mut session);
    // A disc 16 across, 12 in from "About"'s top and left (ADR 123), and
    // nothing else of its colour; its cross through its middle.
    let bead = inked_with(&mut session, DANGER);
    let ((left, right), (top, bottom)) = span(&bead);
    assert_eq!((left, top), (12 + 12, 12 + 12), "{bead:?}");
    assert!((right - left).abs_diff(15) <= 1 && (bottom - top).abs_diff(15) <= 1);
    assert_eq!(
        session.draw().at(12 + 12 + 8, 12 + 12 + 8),
        CROSS,
        "the cross"
    );
    // The same under the pointer, and on the card of the keys.
    point(&mut session, (12 + 12 + 4, 12 + 12 + 4));
    session.settle();
    assert_eq!(span(&inked_with(&mut session, DANGER)), span(&bead));
    tap(&mut session, key::ESCAPE);
    session.compositor_mut().perform(&Action::ShowKeys);
    session.settle();
    assert_eq!(
        span(&inked_with(&mut session, DANGER)),
        span(&bead),
        "the keys"
    );
}

#[test]
fn the_bead_that_closes_about_follows_a_titlebars_buttons_and_the_scheme() {
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n";
    let mut session = Session::with_config(&[
        ("theme.css", theme),
        ("config.yaml", "appearance: { buttons: right }\n"),
    ]);
    about(&mut session);
    // At the right, 12 in from "About"'s right edge, 12 in from the
    // screen's.
    let ((_, right), (top, _)) = span(&inked_with(&mut session, DANGER));
    assert_eq!((right, top), (WIDTH - 12 - 12 - 1, 12 + 12));
    // In the light scheme, the colour of danger there, where the colour
    // of closing is not seen on cream (ADR 123).
    let light = "appearance: { buttons: right, scheme: light }\n";
    session.write_config("config.yaml", light);
    session.eventually(|session| {
        session.settle();
        !inked_with(session, 0xffc4_303a).is_empty()
    });
    assert_eq!(inked_with(&mut session, DANGER), []);
    // A click on it there puts "About" away, bead and all.
    click(&mut session, (right - 8, top + 8));
    assert_eq!(inked_with(&mut session, 0xffc4_303a), [], "put away");
}

/// The colour the key in the line at "About"'s foot is given here, and a
/// theme that gives it that, on glass with nothing behind it.
const KEY: u32 = 0xffff_00ff;
const KEYED: &str = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                     dialog.about > legend > kbd { background: #ff00ff; }\n";

/// Where in the line at "About"'s foot its key is drawn, across, if it is:
/// "About" is as tall as the screen lets it be, 12 units from its foot,
/// and the line is 20 tall inside its border and padding of 21.
fn keyed(session: &mut Session) -> Vec<i32> {
    let screen = session.draw();
    let foot = HEIGHT - 12 - 21 - 20..HEIGHT - 12 - 21;
    let keyed = (0..WIDTH).filter(|&x| foot.clone().any(|y| screen.at(x, y) == KEY));
    keyed.collect()
}

#[test]
fn the_line_at_abouts_foot_draws_escape_as_a_key_or_names_it_as_keys_are_named() {
    let mut session = Session::with_config(&[("theme.css", KEYED)]);
    about(&mut session);
    // By its sign, as keys are by default: Escape in a box, at the start
    // of the line, which is in the middle.
    let key = keyed(&mut session);
    assert!(key.len() > 10, "a box: {key:?}");
    let screen = session.draw();
    let foot = HEIGHT - 12 - 21 - 10;
    let ground = screen.at(12 + 21 + 2, foot);
    let line: Vec<i32> = (12 + 21..WIDTH - 12 - 21)
        .filter(|&x| screen.at(x, foot) != ground)
        .collect();
    let middle = line[0].midpoint(line[line.len() - 1]);
    assert!(middle.abs_diff(WIDTH / 2) <= 4, "{middle}");
    assert!(
        key[0].abs_diff(line[0]) <= 1,
        "the key first: {key:?} {line:?}"
    );
    // Keys named, it is written in the words, with no box: as soon as the
    // setting changes, while it is shown.
    session.write_config("config.yaml", "appearance: { key_names: words }\n");
    session.eventually(|session| {
        session.settle();
        keyed(session).is_empty()
    });
}

#[test]
fn in_polish_the_key_in_the_line_at_abouts_foot_stands_where_polish_puts_it() {
    let mut session = Session::with_config(&[("theme.css", KEYED)]);
    session.compositor_mut().set_languages(&["pl".to_owned()]);
    about(&mut session);
    // "Naciśnij", before it.
    let key = keyed(&mut session);
    assert!(key.len() > 10, "a box: {key:?}");
    let screen = session.draw();
    let foot = HEIGHT - 12 - 21 - 10;
    let ground = screen.at(12 + 21 + 2, foot);
    let first = (12 + 21..WIDTH - 12 - 21).find(|&x| screen.at(x, foot) != ground);
    assert!(
        first.is_some_and(|first| first + 20 < key[0]),
        "{first:?} {key:?}"
    );
}

/// A theme that rings the button that closes in red, Copy in yellow and
/// what is listed in blue while the keyboard is on each, on glass with
/// nothing behind it: colours no window of the tests is.
const RINGED: &str = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                      dialog.about > button:focus { outline: 2px solid #ffff00; }\n\
                      dialog.about > button.close:focus { outline: 2px solid #ff0000; }\n\
                      dialog.about > list:focus { outline: 2px solid #0000ff; }\n\
                      dialog.about > item:focus { outline: 2px solid #ff00ff; }\n";

/// Which of the four rings `RINGED` draws are on the screen: the button
/// that closes', Copy's, a row's cut short and the list's.
fn rings(session: &mut Session) -> [bool; 4] {
    let screen = session.draw();
    let ring = |ink: u32| {
        let rows = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
        rows.filter(|&(x, y)| screen.at(x, y) == ink).count() > 20
    };
    [
        ring(0xffff_0000),
        ring(0xffff_ff00),
        ring(0xffff_00ff),
        ring(0xff00_00ff),
    ]
}

/// "About" on a computer of nothing but its screens, so that its rows are
/// the same, and as long, on whichever computer the tests run: of what it
/// lists, only credits are cut short, as those of the time zones and of
/// the icons, whose name and whose licence are long.
fn made_up(session: &mut Session, root: &tempfile::TempDir) {
    session.compositor_mut().set_root(root.path().to_owned());
}

/// What the made-up computer of [`long_named`] is called: longer than any
/// row of "About" holds, so that its row is cut short on any screen.
const LONG_NAME: &str = "A system named at such length that no row of About holds it whole";

/// A made-up computer in `root` for `session` to show, its name
/// [`LONG_NAME`].
fn long_named(session: &mut Session, root: &tempfile::TempDir) -> std::io::Result<()> {
    std::fs::create_dir_all(root.path().join("etc"))?;
    let release = format!("PRETTY_NAME=\"{LONG_NAME}\"\n");
    std::fs::write(root.path().join("etc/os-release"), release)?;
    made_up(session, root);
    Ok(())
}

fn shift_tab(session: &mut Session) {
    let shift = Keycode::new(50);
    session.compositor_mut().input(
        Input::Key {
            code: shift,
            pressed: true,
        },
        0,
    );
    tap(session, key::TAB);
    session.compositor_mut().input(
        Input::Key {
            code: shift,
            pressed: false,
        },
        0,
    );
    session.settle();
}

#[test]
fn tab_walks_the_bead_copy_a_row_cut_short_and_the_list_round_and_shift_tab_back() {
    let mut session = Session::with_config(&[("theme.css", RINGED)]);
    let root = tempfile::TempDir::new().unwrap();
    long_named(&mut session, &root).unwrap();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    session.roundtrip(&mut client);
    client.take_events();
    // The keyboard on nothing as it opens: no ring.
    assert_eq!(rings(&mut session), [false; 4]);
    // Tab: the bead, Copy, each row cut short, ringed and showing all of
    // itself (ADR 123's addendum), then the list, which scrolls.
    for ringed in [[true, false, false, false], [false, true, false, false]] {
        tap(&mut session, key::TAB);
        assert_eq!(rings(&mut session), ringed);
    }
    assert_eq!(session.compositor().about_tooltip(), NONE, "on Copy, none");
    let mut said = Vec::new();
    tap(&mut session, key::TAB);
    while rings(&mut session) == [false, false, true, false] {
        let shown = session.compositor().about_tooltip();
        said.push(shown.first().cloned().unwrap_or_default());
        tap(&mut session, key::TAB);
    }
    assert_eq!(rings(&mut session), [false, false, false, true], "the list");
    assert_eq!(
        session.compositor().about_tooltip(),
        NONE,
        "on the list, none"
    );
    let starts = |start: &str| said.iter().any(|said| said.starts_with(start));
    assert!(starts(LONG_NAME), "{said:?}");
    tap(&mut session, key::TAB);
    assert_eq!(rings(&mut session), [true, false, false, false], "round");
    // Shift+Tab, back round.
    shift_tab(&mut session);
    assert_eq!(rings(&mut session), [false, false, false, true], "back");
    // Scrolled to its top, Tab back onto the last row, far down it, brings
    // that into sight, and on back onto Copy brings that back into sight.
    tap(&mut session, key::HOME);
    shift_tab(&mut session);
    assert_eq!(
        rings(&mut session),
        [false, false, true, false],
        "the row in sight"
    );
    for _ in 0..said.len() {
        shift_tab(&mut session);
    }
    assert_eq!(
        rings(&mut session),
        [false, true, false, false],
        "Copy in sight"
    );
    // A press of the pointer takes the ring away.
    click(&mut session, GROUND);
    assert_eq!(rings(&mut session), [false; 4]);
    // No window saw Tab.
    session.roundtrip(&mut client);
    let keyed = client.take_events();
    let keyed = keyed.iter().any(|event| matches!(event, Event::Key { .. }));
    assert!(!keyed, "no window sees a key");
    drop(window);
}

/// A terminal, the first of the keys that matter, bound to a chain of
/// chords wider than any row of the card of the keys holds, whatever the
/// font: each key a sign, drawn as wide in any, so that what the row says
/// is cut short on any screen, as [`LONG_NAME`] is on "About". Its built-in
/// key, with Super, is unbound, as the card would show that instead.
const LONG_KEYS: (&str, &str) = (
    "keys.yaml",
    "unbind: [Super+Return]\n\
     bindings:\n  \
     - keys: Super+Shift+Ctrl+Alt+Up Super+Shift+Ctrl+Alt+Down \
     Super+Shift+Ctrl+Alt+Left Super+Shift+Ctrl+Alt+Right \
     Super+Shift+Ctrl+Alt+Up Super+Shift+Ctrl+Alt+Down \
     Super+Shift+Ctrl+Alt+Left Super+Shift+Ctrl+Alt+Right\n    \
     action: { open: terminal }\n",
);

#[test]
fn space_and_enter_press_what_tab_is_on_and_the_keys_card_has_no_copy() {
    // Space on Copy copies, where space would scroll.
    let mut session = unblurred();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    tap(&mut session, key::SPACE);
    session.roundtrip(&mut client);
    assert!(pasted(&mut session, &mut client).starts_with("omorfos "));
    drop(window);
    // Enter on the bead puts it away.
    let mut session = unblurred();
    about(&mut session);
    tap(&mut session, key::TAB);
    tap(&mut session, key::RETURN);
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        BACKGROUND,
        "put away"
    );
    // On the card of the keys, the bead, then a row cut short, as its first
    // is, its keys being wider than any row, then its list, and round: there
    // is nothing to copy. From nothing, Shift+Tab goes back to the last.
    let mut session = Session::with_config(&[("theme.css", RINGED), LONG_KEYS]);
    session.compositor_mut().perform(&Action::ShowKeys);
    session.settle();
    shift_tab(&mut session);
    assert_eq!(
        rings(&mut session),
        [false, false, false, true],
        "the list, last"
    );
    tap(&mut session, key::TAB);
    assert_eq!(rings(&mut session), [true, false, false, false], "round");
    tap(&mut session, key::TAB);
    assert_eq!(rings(&mut session), [false, false, true, false], "a row");
}

#[test]
fn a_press_on_the_bead_puts_about_away_as_it_is_let_go_there_and_not_off_it() {
    let mut session = unblurred();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    session.roundtrip(&mut client);
    client.take_events();
    // In the box of 32 that a press takes, in the very corner of "About",
    // though off the bead.
    let corner = (12 + 2, 12 + 2);
    let button = |session: &mut Session, pressed| {
        let input = Input::Button {
            button: LEFT_BUTTON,
            pressed,
        };
        session.compositor_mut().input(input, 0);
        session.settle();
    };
    point(&mut session, corner);
    button(&mut session, true);
    assert_ne!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND, "pressed");
    // Let go off it, it stays.
    point(&mut session, GROUND);
    button(&mut session, false);
    assert_ne!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND, "stays");
    // Pressed and let go on it, it goes.
    point(&mut session, (12 + 12 + 8 + 10, 12 + 12 + 8 + 10));
    button(&mut session, true);
    button(&mut session, false);
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        BACKGROUND,
        "put away"
    );
    // None of it reached the window under it.
    session.roundtrip(&mut client);
    let events = client.take_events();
    let pressed = events
        .iter()
        .any(|event| matches!(event, Event::PointerButton { .. }));
    assert!(!pressed, "the window under it is not pressed");
    drop(window);
}

#[test]
fn a_press_on_the_button_that_closes_about_puts_it_away_and_reaches_no_window() {
    let mut session = unblurred();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    session.roundtrip(&mut client);
    client.take_events();
    // Inside "About", where only the button can take the press, over the
    // window.
    click(&mut session, (12 + 6, 12 + 6));
    session.roundtrip(&mut client);
    let events = client.take_events();
    let pressed = events
        .iter()
        .any(|event| matches!(event, Event::PointerButton { .. }));
    assert!(!pressed, "the window under it is not pressed");
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        BACKGROUND,
        "put away"
    );
    drop(window);
}

#[test]
fn a_press_in_the_top_right_corner_of_about_where_a_button_once_was_does_nothing() {
    let mut session = unblurred();
    about(&mut session);
    // The middle of where it was: 16 across, in the top right corner
    // inside the border and padding of 21, "About" being 12 from the
    // screen's edges, as `COPY` has it.
    click(&mut session, (WIDTH - 12 - 21 - 8, 12 + 21 + 8));
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        UNBLURRED,
        "still shown: a press on it is not one beside it"
    );
}

/// A session whose screen is half as large in units of layout, its scale
/// being 2: too short for all that "About" lists. Its "About" has neither
/// blur nor shadow, so that its ground is one colour all over.
fn short(more: &[(&str, &str)]) -> Session {
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n";
    let mut files = vec![
        ("theme.css", theme),
        ("config.yaml", "output: { scale: 2 }\n"),
    ];
    files.extend_from_slice(more);
    Session::with_config(&files)
}

fn scroll(session: &mut Session, by: f64) {
    let input = Input::Scroll {
        horizontal: 0.0,
        vertical: by,
    };
    session.compositor_mut().input(input, 0);
    session.settle();
}

/// Each row of the screen, from the top.
fn seen(session: &mut Session) -> Vec<Vec<u32>> {
    let screen = session.draw();
    let row = |y| (0..WIDTH).map(|x| screen.at(x, y)).collect();
    (0..HEIGHT).map(row).collect()
}

/// Where "About" on a short screen has nothing drawn on its ground, in
/// pixels: inside its left edge, which is 12 units in from the screen's,
/// in its padding, and right of the button that closes it, which is 13
/// units either side of that edge.
const LEFT_SIDE: i32 = 60;

/// The rows of "About" that do not scroll, in pixels: from its top, 12
/// units down, past its border and padding of 21 and its two lines of 20,
/// as on a screen this short it goes without its mark (ADR 123).
const HEAD: std::ops::Range<usize> = 24..146;

/// The last row of pixels of what "About" lists on a short screen, just
/// over the hairline over the line at its foot, as it is drawn: how tall
/// that line is depends on the font, as on a card 296 units wide it takes
/// two lines with some and one with others (finding 2 of the review of the
/// three cards). Found up the padding at "About"'s left, 8 units in from
/// its edge, which is 12 from the screen's, where nothing is drawn but the
/// hairline, from the foot of that line, inside its border and padding of
/// 21: past the ground, then past the hairline. None if it is not there,
/// which the tests find wanting.
fn above_the_foot(session: &mut Session) -> Option<i32> {
    let screen = session.draw();
    let x = 2 * (12 + 8);
    let mut up = (0..2 * (HEIGHT / 2 - 12 - 21)).rev();
    up.find(|&y| screen.at(x, y) != BARE)?;
    up.find(|&y| screen.at(x, y) == BARE)
}

#[test]
fn what_about_lists_is_set_apart_from_its_head_and_runs_to_its_foot_as_it_scrolls() {
    let mut session = short(&[]);
    about(&mut session);
    scroll(&mut session, 15.0);
    let screen = session.draw();
    // In pixels, at twice the scale: under the head, which is its two lines
    // on a screen this short, 12 + 21 + 40 units down, 16 units with nothing
    // in them but the ground (ADR 123). What it lists runs down to the
    // hairline over its foot, with nothing kept bare there, as the
    // maintainer asked; the shade there is shown by the test of the shades.
    let under = 2 * (12 + 21 + 40)..2 * (12 + 21 + 40 + 16);
    let across = 2 * (12 + 21)..WIDTH - 2 * (12 + 21);
    let rows = under.flat_map(|y| across.clone().map(move |x| (x, y)));
    let drawn: Vec<(i32, i32)> = rows.filter(|&(x, y)| screen.at(x, y) != BARE).collect();
    assert_eq!(drawn.first(), None, "under its head");
}

#[test]
fn what_about_lists_is_shaded_at_an_edge_past_which_there_is_more() {
    // The shade magenta, and nothing of what it lists to be seen but it.
    let shade = "dialog.about > list > shade { color: #ff00ff; }\n\
                 dialog.about, dialog.about > heading, dialog.about > detail,\n\
                 dialog.about > value { color: transparent; }\n\
                 dialog.about > item { border-top: none; }\n";
    let mut session = short(&[]);
    session.write_config(
        "theme.css",
        &format!("dialog.about {{ backdrop-filter: none; box-shadow: none; }}\n{shade}"),
    );
    session.settle();
    about(&mut session);
    // In pixels, at twice the scale: the window of what it lists from 12 +
    // 21 + 40 + 16 units down to the hairline over the line at its foot,
    // which it runs down to (as the maintainer asked), its first row and
    // its last, in the middle across, where the shade is whole, a glow
    // round the middle of its edge.
    let x = WIDTH / 2;
    let (top, foot) = (
        2 * (12 + 21 + 40 + 16),
        above_the_foot(&mut session).unwrap(),
    );
    let red = |session: &mut Session, y| (session.draw().at(x, y) >> 16) & 0xff;
    let bare = (BARE >> 16) & 0xff;
    // At its top, nothing above it: no shade there; more below: shade.
    assert_eq!(red(&mut session, top), bare, "none at the top");
    let whole = red(&mut session, foot);
    assert!(whole > bare, "at the foot, more below");
    // Though there is more below, nothing at the end of its edge, where the
    // glow has faded (ADR 123's addendum).
    let end = WIDTH - 2 * (12 + 21) - 1;
    let red_at = |session: &mut Session, (x, y)| (session.draw().at(x, y) >> 16) & 0xff;
    assert_eq!(red_at(&mut session, (end, foot)), bare, "none at its end");
    // Scrolled 12, half of it at the top; 24, all of it (ADR 123).
    scroll(&mut session, 12.0);
    let half = red(&mut session, top);
    scroll(&mut session, 12.0);
    let all = red(&mut session, top);
    assert!(bare < half && half < all, "{bare} {half} {all}");
    assert_eq!(all, whole, "as the foot's");
    // Scrolled to its end, none at its foot.
    scroll(&mut session, 100_000.0);
    assert_eq!(red(&mut session, foot), bare, "none at the end");
}

#[test]
fn the_shade_and_the_bar_of_what_about_lists_are_drawn_as_it_has_the_keyboard_or_not() {
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                 dialog.about > list > shade { color: #ff00ff; }\n\
                 dialog.about > list:focus > shade { color: #00ffff; }\n\
                 dialog.about > list > scrollbar { background: #ff00ff; }\n\
                 dialog.about > list:focus > scrollbar { background: #00ffff; }\n\
                 dialog.about, dialog.about > heading, dialog.about > detail,\n\
                 dialog.about > value { color: transparent; }\n\
                 dialog.about > item { border-top: none; }\n";
    let mut session = short(&[]);
    session.write_config("theme.css", theme);
    session.settle();
    about(&mut session);
    // The shade at the foot of what it lists, in the middle across, as in
    // the test of the shades.
    let (x, foot) = (WIDTH / 2, above_the_foot(&mut session).unwrap());
    let channel = |pixel: u32, shift: u32| pixel >> shift & 0xff;
    let shade = session.draw().at(x, foot);
    assert!(
        channel(shade, 16) > channel(BARE, 16),
        "magenta: {shade:#x}"
    );
    assert!(channel(shade, 8) <= channel(BARE, 8), "magenta: {shade:#x}");
    // The keyboard on it, back round from where it is on nothing.
    shift_tab(&mut session);
    let shade = session.draw().at(x, foot);
    assert!(channel(shade, 16) <= channel(BARE, 16), "cyan: {shade:#x}");
    assert!(channel(shade, 8) > channel(BARE, 8), "cyan: {shade:#x}");
    // Scrolled by a key, the bar shown for a moment, cyan: a step on and
    // no further, as settling would go on to when it goes.
    for pressed in [true, false] {
        let code = key::DOWN;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    let screen = session.draw();
    let cyan = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let cyan = cyan
        .filter(|&(x, y)| screen.at(x, y) == 0xff00_ffff)
        .count();
    assert!(cyan > 20, "the bar");
}

/// Where on the screen the bar that says where in what "About" lists one
/// is, drawn magenta, is: the rows it is on.
fn barred(session: &mut Session) -> Vec<i32> {
    let screen = session.draw();
    let on = |y: &i32| (0..WIDTH).any(|x| screen.at(x, *y) == 0xffff_00ff);
    (0..HEIGHT).filter(on).collect()
}

fn point_at(session: &mut Session, (x, y): (i32, i32)) {
    let to = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(to, 0);
    session.settle();
}

#[test]
fn a_thin_bar_says_where_in_about_one_is_a_moment_once_scrolled_and_while_pointed_at() {
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                 dialog.about > list > scrollbar { background: #ff00ff; }\n\
                 dialog.about > list > shade { color: transparent; }\n";
    let mut session = Session::with_config(&[
        ("theme.css", theme),
        ("config.yaml", "output: { scale: 2 }\n"),
    ]);
    // The pointer beside it, in a corner.
    point_at(&mut session, (2, 2));
    about(&mut session);
    assert_eq!(barred(&mut session), Vec::<i32>::new(), "none as it opens");
    // Scrolled by the wheel: shown, at the list's right, inside the card
    // and its padding, 12 + 21 units in, at twice the scale. A step on and
    // no further, as settling would go on to when it goes.
    let wheel = |session: &mut Session, by| {
        let input = Input::Scroll {
            horizontal: 0.0,
            vertical: by,
        };
        session.compositor_mut().input(input, 0);
        session.step();
    };
    wheel(&mut session, 15.0);
    let screen = session.draw();
    let at = barred(&mut session);
    assert!(!at.is_empty(), "shown once scrolled");
    // In its middle, clear of its round ends.
    let middle = at[at.len() / 2];
    let right = (0..WIDTH)
        .rev()
        .find(|&x| screen.at(x, middle) == 0xffff_00ff);
    // Clear of what it lists, in the padding at its right: 8 units out,
    // and 4 wide.
    assert_eq!(
        right,
        Some(WIDTH - 2 * (12 + 21) + 2 * (8 + 4) - 1),
        "at the right"
    );
    // For a moment: due to go a second on, and gone then.
    let due = session.compositor().deadline();
    let soon = session.now + Duration::from_secs(1);
    assert!(due.is_some_and(|due| due <= soon), "{due:?}");
    session.advance(Duration::from_millis(1100));
    assert_eq!(
        barred(&mut session),
        Vec::<i32>::new(),
        "gone a moment later"
    );
    assert_eq!(session.compositor().deadline(), None, "and nothing to draw");
    // While the pointer is over what it lists, and lower as it scrolls.
    // The middle of the screen, in units, half its pixels.
    point_at(&mut session, (WIDTH / 4, HEIGHT / 4));
    let first = barred(&mut session);
    assert!(!first.is_empty(), "shown while pointed at");
    wheel(&mut session, 60.0);
    session.advance(Duration::from_millis(1100));
    let lower = barred(&mut session);
    assert!(lower[0] > first[0], "{lower:?} under {first:?}");
    // Scrolled by the keys as well.
    point_at(&mut session, (2, 2));
    assert_eq!(
        barred(&mut session),
        Vec::<i32>::new(),
        "none once the pointer goes"
    );
    for pressed in [true, false] {
        let code = key::UP;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    assert!(
        !barred(&mut session).is_empty(),
        "shown once scrolled by a key"
    );
}

/// "About" with the bar of its list magenta in every state, and no shade,
/// nor tooltip of a row cut short, which the pointer on such a row shows.
const BARRED: &str = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                      tooltip { background: transparent; color: transparent;\n\
                      border: none; box-shadow: none; backdrop-filter: none; }\n\
                      dialog.about > list > scrollbar,\n\
                      dialog.about > list > scrollbar:hover,\n\
                      dialog.about > list > scrollbar:active { background: #ff00ff; }\n\
                      dialog.about > list > shade { color: transparent; }\n";

/// "About" shown with the pointer over what it lists, so that its bar is:
/// the session, the column the bar is in, and the rows of its thumb.
fn barred_about() -> (Session, i32, std::ops::Range<i32>) {
    let mut session = Session::with_config(&[("theme.css", BARRED)]);
    about(&mut session);
    point_at(&mut session, (WIDTH / 2, HEIGHT / 2));
    let screen = session.draw();
    let magenta = |x, y| screen.at(x, y) == 0xffff_00ff;
    let at: Vec<(i32, i32)> = (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| magenta(x, y))
        .collect();
    let mut xs: Vec<i32> = at.iter().map(|&(x, _)| x).collect();
    let mut ys: Vec<i32> = at.iter().map(|&(_, y)| y).collect();
    xs.sort_unstable();
    ys.sort_unstable();
    let column = i32::midpoint(xs[0], xs[xs.len() - 1]);
    let thumb = ys[0]..ys[ys.len() - 1] + 1;
    (session, column, thumb)
}

/// What "About" shows left of its bar, with the pointer away from it, so
/// that no row it rested on shows all of itself; not while the thumb is
/// held, as the pointer would drag it.
fn at_rest(session: &mut Session, column: i32) -> Vec<u32> {
    point_at(session, (2, 2));
    left_of_the_bar(session, column)
}

/// What "About" shows left of its bar, as it is now.
fn left_of_the_bar(session: &mut Session, column: i32) -> Vec<u32> {
    let screen = session.draw();
    let all = (0..HEIGHT).flat_map(|y| (0..column - 14).map(move |x| (x, y)));
    all.map(|(x, y)| screen.at(x, y)).collect()
}

fn button(session: &mut Session, pressed: bool) {
    let input = Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(input, 0);
    session.settle();
}

#[test]
fn a_press_beside_the_thumb_pages_as_it_is_let_go_there_and_not_if_slid_off() {
    let (mut session, column, thumb) = barred_about();
    let before = at_rest(&mut session, column);
    // As the key of a page does, in another "About".
    let (mut keyed, ..) = barred_about();
    tap(&mut keyed, key::PAGE_DOWN);
    let paged = at_rest(&mut keyed, column);
    assert_ne!(before, paged);
    // Below the thumb, let go there: a page on (ADR 113).
    let below = (column, thumb.end + 12);
    click(&mut session, below);
    // Where its thumb has gone, while the pointer on the bar shows it.
    let screen = session.draw();
    let moved: Vec<i32> = (0..HEIGHT)
        .filter(|&y| screen.at(column, y) == 0xffff_00ff)
        .collect();
    assert!(at_rest(&mut session, column) == paged, "a page on");
    // Above it, now that it has moved down: a page back.
    click(&mut session, (column, moved[0] - 2));
    assert!(at_rest(&mut session, column) == before, "a page back");
    // Pressed below it and slid off onto the list before it is let go:
    // nothing.
    point_at(&mut session, below);
    button(&mut session, true);
    point_at(&mut session, (WIDTH / 2, HEIGHT / 2));
    button(&mut session, false);
    assert!(at_rest(&mut session, column) == before, "slid off");
    // Ten units left of where it is drawn, still on it, as it is pressed
    // across 24 however thin it is drawn.
    click(&mut session, (column - 10, thumb.end + 12));
    assert!(at_rest(&mut session, column) == paged, "beside it");
}

#[test]
fn the_thumb_dragged_scrolls_as_far_and_stops_at_either_end() {
    let (mut session, column, thumb) = barred_about();
    let top = at_rest(&mut session, column);
    let (mut ended, ..) = barred_about();
    tap(&mut ended, key::END);
    let end = at_rest(&mut ended, column);
    // Taken, and moved down a little: scrolled, not to the end.
    point_at(&mut session, (column, thumb.start + 2));
    button(&mut session, true);
    point_at(&mut session, (column, thumb.start + 12));
    let some = left_of_the_bar(&mut session, column);
    assert!(some != top && some != end, "a little");
    // Far down, even off the bar: at its end and no further.
    point_at(&mut session, (WIDTH / 2, HEIGHT + 400));
    assert!(left_of_the_bar(&mut session, column) == end, "at the end");
    // Far up: at its top.
    point_at(&mut session, (column, -400));
    assert!(left_of_the_bar(&mut session, column) == top, "at the top");
    button(&mut session, false);
    // Let go, the pointer moving does not scroll it.
    point_at(&mut session, (column, thumb.start + 40));
    assert!(left_of_the_bar(&mut session, column) == top, "let go");
}

#[test]
fn the_thumb_is_grabbed_by_a_hand_that_closes_as_it_is_held() {
    const YELLOW: u32 = 0xffff_ff00;
    const BLUE: u32 = 0xff00_00ff;
    let (mut session, column, thumb) = barred_about();
    let cursors = [
        ("default", 8, GREEN),
        ("grab", 8, YELLOW),
        ("grabbing", 8, BLUE),
    ];
    let themes = session.install_cursors("default", &cursors);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    // The cursor is drawn over what it points at, so it is read a little
    // below and right of it, where the thumb is not. Beside the thumb, as
    // it is before it is dragged down: what it always is.
    assert_eq!(
        crate::cursors::pointer_at(&mut session, column, thumb.end + 20),
        GREEN,
        "beside the thumb"
    );
    let middle = i32::midpoint(thumb.start, thumb.end);
    assert_eq!(
        crate::cursors::pointer_at(&mut session, column, middle),
        YELLOW
    );
    button(&mut session, true);
    assert_eq!(
        crate::cursors::pointer_at(&mut session, WIDTH / 2, HEIGHT / 2),
        BLUE,
        "held, wherever it goes"
    );
    button(&mut session, false);
    assert_eq!(
        crate::cursors::pointer_at(&mut session, WIDTH / 2, HEIGHT / 2),
        GREEN,
        "let go"
    );
}

#[test]
fn escape_while_the_thumb_is_held_leaves_nothing_dragging() {
    let (mut session, column, thumb) = barred_about();
    point_at(&mut session, (column, thumb.start + 2));
    button(&mut session, true);
    tap(&mut session, key::ESCAPE);
    point_at(&mut session, (column, thumb.start + 30));
    button(&mut session, false);
    // Shown again, the pointer moving over its bar does not scroll it.
    about(&mut session);
    point_at(&mut session, (WIDTH / 2, HEIGHT / 2));
    let shown = at_rest(&mut session, column);
    point_at(&mut session, (column, thumb.start + 40));
    assert_eq!(at_rest(&mut session, column), shown);
}

#[test]
fn about_on_a_screen_too_short_for_it_keeps_inside_it_and_scrolls_what_it_lists() {
    let mut session = short(&[]);
    about(&mut session);
    let screen = session.draw();
    // From 12 units below the top of the screen to 12 above its foot.
    let side = |y| screen.at(LEFT_SIDE, y);
    assert_eq!(side(20), BACKGROUND, "above it");
    assert_eq!(side(28), BARE, "its top");
    assert_eq!(side(HEIGHT - 30), BARE, "its foot");
    assert_eq!(side(HEIGHT - 20), BACKGROUND, "below it");

    let top = seen(&mut session);
    scroll(&mut session, 15.0);
    let on = seen(&mut session);
    assert_ne!(on, top, "what it lists moves up");
    assert_eq!(on[HEAD], top[HEAD], "and the head stays where it is");
    assert_eq!(on[..24], top[..24], "as does what is above it");

    scroll(&mut session, 100_000.0);
    let end = seen(&mut session);
    assert_ne!(end, on);
    scroll(&mut session, 15.0);
    assert_eq!(seen(&mut session), end, "no further than its end");
    scroll(&mut session, -100_000.0);
    assert_eq!(seen(&mut session), top, "nor back past its top");
}

/// The rows of the screen that say how "About" is put away, its scale
/// being `scale`: a line 20 units tall at its foot, inside its border and
/// padding of 21, it being as tall as the screen less 12 units each side,
/// as what it lists is too long for even the larger screen.
fn foot(scale: i32) -> std::ops::Range<usize> {
    let row = |units: i32| (HEIGHT - scale * units).unsigned_abs() as usize;
    row(12 + 21 + 20)..row(12 + 21)
}

/// The columns of `rows` with something drawn on "About"'s ground `ground`
/// inside its border and padding, 12 + 21 units from each side of the
/// screen, its scale being `scale`.
fn inked_across(rows: &[Vec<u32>], ground: u32, scale: i32) -> Vec<usize> {
    let inside = (scale * (12 + 21)).unsigned_abs() as usize;
    let width = WIDTH.unsigned_abs() as usize;
    (inside..width - inside)
        .filter(|&x| rows.iter().any(|row| row[x] != ground))
        .collect()
}

#[test]
fn about_says_at_its_foot_how_it_is_put_away_and_that_line_does_not_scroll() {
    let mut session = short(&[]);
    about(&mut session);
    let top = seen(&mut session);
    let foot = foot(2);
    assert!(
        !inked_across(&top[foot.clone()], BARE, 2).is_empty(),
        "something is said at its foot"
    );
    scroll(&mut session, 100_000.0);
    let end = seen(&mut session);
    assert!(
        end[..foot.start] != top[..foot.start],
        "what it lists scrolls"
    );
    assert!(
        end[foot.clone()] == top[foot],
        "but not what is said at its foot"
    );
}

#[test]
fn what_about_says_at_its_foot_is_at_its_left_under_a_hairline_from_edge_to_edge() {
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    about(&mut session);
    let rows = seen(&mut session);
    let columns = inked_across(&rows[foot(1)], BARE, 1);
    let Some(first) = columns.first() else {
        panic!("nothing is said at its foot");
    };
    // From its left, where what it lists begins, inside its border and
    // padding of 21 (ADR 123).
    let left = usize::try_from(12 + 21).unwrap();
    assert!((left..left + 3).contains(first), "{first}: from its left");
    // Over it, the hairline, from its border on one side to its border on
    // the other: the row over its padding of 20, as much as under it, the
    // same at either edge as in the middle, and not the ground.
    let hairline = &rows[foot(1).start - 20 - 1];
    let edges = [
        13,
        usize::try_from(WIDTH / 2).unwrap(),
        usize::try_from(WIDTH - 14).unwrap(),
    ];
    let ink = edges.map(|x| hairline[x]);
    assert_ne!(ink[1], BARE, "a hairline");
    assert_eq!(ink, [ink[1]; 3], "from edge to edge");
}

#[test]
fn an_arrow_scrolls_about_by_a_line_as_tall_as_its_words_make_it() {
    // A line is 20 units at the built-in size, and 38 at 22pt (ADR 123),
    // the version's pill, which takes the card's size (ADR 110), being 36
    // with its hairline over and under: on a screen 240 units tall, and at
    // 22pt on one 480 tall, as on one 240 tall the line at its foot, held
    // whole, leaves no room to list.
    for (font, line, scale) in [("", 20.0, 2), ("font-size: 22pt;", 38.0, 1)] {
        let theme = format!("dialog.about {{ backdrop-filter: none; box-shadow: none; {font} }}\n");
        let config = format!("output: {{ scale: {scale} }}\n");
        let files = [
            ("theme.css", theme.as_str()),
            ("config.yaml", config.as_str()),
        ];
        let mut session = Session::with_config(&files);
        about(&mut session);
        let top = seen(&mut session);
        tap(&mut session, key::DOWN);
        let arrow = seen(&mut session);
        assert_ne!(arrow, top, "{font}");
        // A wheel's scroll of a line moves it as far as the arrow did, and
        // one of a little less does not.
        tap(&mut session, key::HOME);
        scroll(&mut session, line);
        assert_eq!(seen(&mut session), arrow, "a line of {line}: {font}");
        tap(&mut session, key::HOME);
        scroll(&mut session, line - 4.0);
        assert_ne!(seen(&mut session), arrow, "less than a line: {font}");
    }
}

#[test]
fn about_has_the_keyboard_its_keys_scroll_it_and_a_window_sees_none_but_bindings_work() {
    let keys = (
        "keys.yaml",
        "bindings:\n  - { keys: Super+F2, action: about }\n",
    );
    let mut session = short(&[keys]);
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    session.roundtrip(&mut client);
    client.take_events();
    about(&mut session);
    let top = seen(&mut session);

    tap(&mut session, key::A);
    assert_eq!(seen(&mut session), top, "a letter does nothing");
    tap(&mut session, key::DOWN);
    let down = seen(&mut session);
    assert_ne!(down, top, "an arrow scrolls a line");
    tap(&mut session, key::PAGE_DOWN);
    let page = seen(&mut session);
    assert!(page != down && page != top, "a page further");
    tap(&mut session, key::END);
    let end = seen(&mut session);
    scroll(&mut session, 15.0);
    assert_eq!(seen(&mut session), end, "the end");
    tap(&mut session, key::UP);
    assert_ne!(seen(&mut session), end);
    tap(&mut session, key::SPACE);
    assert_eq!(seen(&mut session), end, "space is a page down too");
    tap(&mut session, key::PAGE_UP);
    assert_ne!(seen(&mut session), end, "a page back");
    tap(&mut session, key::HOME);
    assert_eq!(seen(&mut session), top, "and home its top");

    session.roundtrip(&mut client);
    let typed = |events: Vec<Event>| {
        events
            .iter()
            .any(|event| matches!(event, Event::Key { .. }))
    };
    assert!(!typed(client.take_events()), "nothing reached the window");

    // A binding still does what it is bound to: here, puts "About" away.
    for pressed in [true, false] {
        let codes = if pressed {
            [key::SUPER, key::F2]
        } else {
            [key::F2, key::SUPER]
        };
        for code in codes {
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
    }
    session.settle();
    let screen = session.draw();
    assert_eq!(screen.at(LEFT_SIDE, HEIGHT - 30), BACKGROUND, "put away");
    session.roundtrip(&mut client);
    client.take_events();
    tap(&mut session, key::A);
    session.roundtrip(&mut client);
    assert!(
        typed(client.take_events()),
        "and the window has the keys again"
    );
    drop(window);
}

#[test]
fn a_binding_on_a_key_about_takes_does_what_it_is_bound_to_while_about_is_shown() {
    let keys = (
        "keys.yaml",
        concat!(
            "bindings:\n",
            "  - { keys: Super+Return, action: about }\n",
            "  - { keys: Super+space, action: about }\n",
        ),
    );
    for chord in [key::RETURN, key::SPACE] {
        let mut session = short(&[keys]);
        about(&mut session);
        for (code, pressed) in [
            (key::SUPER, true),
            (chord, true),
            (chord, false),
            (key::SUPER, false),
        ] {
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
        session.settle();
        let screen = session.draw();
        assert_eq!(
            screen.at(LEFT_SIDE, HEIGHT - 30),
            BACKGROUND,
            "put away by the binding, not taken by \"About\""
        );
    }
}

#[test]
fn about_does_not_outlast_the_session_being_locked() {
    let mut session = unblurred();
    about(&mut session);
    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.settle();
    assert_eq!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND);
}

/// The middle of the button that copies, on a screen 640 by 480. "About"
/// is as tall as that screen lets it be, its top 12 units down; inside its
/// border and padding of 21, under its head, its mark of 56, 8, and its
/// two lines of 20, and the room of 16 under that, the button is at the
/// right of the first heading, inside its padding of 4 (ADR 123); and it
/// is 19 tall, and wider than this is in.
pub(crate) const COPY: (i32, i32) = (WIDTH - 12 - 21 - 6, 12 + 21 + 104 + 16 + 4 + 9);

/// What a program pasting gets, once it has asked.
pub(crate) fn pasted(session: &mut Session, client: &mut crate::common::Client) -> String {
    let pipe = client.paste();
    session.roundtrip(client);
    // Nothing on offer is nothing pasted, which the test finds wanting.
    pipe.map_or_default(crate::common::read_text)
}

#[test]
fn about_says_what_the_computer_is_and_its_button_copies_it_for_a_window_to_paste() {
    let mut session = unblurred();
    // A second screen, beside the first, for there to be two of a kind.
    session.add_output((WIDTH, HEIGHT));
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    let plain = session.draw().at(COPY.0, COPY.1);
    assert_ne!(plain, UNBLURRED, "a button");
    let position = Input::Motion {
        x: f64::from(COPY.0),
        y: f64::from(COPY.1),
    };
    session.compositor_mut().input(position, 0);
    session.settle();
    assert_ne!(
        session.draw().at(COPY.0, COPY.1),
        plain,
        "raised under the pointer"
    );

    click(&mut session, COPY);
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        UNBLURRED,
        "still shown"
    );
    session.roundtrip(&mut client);
    let text = pasted(&mut session, &mut client);
    assert!(text.starts_with("omorfos "), "{text}");
    // What every computer has, and the screen of the tests, as it is.
    for kind in ["Processor", "Memory", "System"] {
        assert!(text.contains(&format!("\n{kind}: ")), "{kind} in {text}");
    }
    for name in ["test-0", "test-1"] {
        let screen = format!("\nScreens: {name} \u{b7} 640\u{d7}480 at 60 Hz \u{b7} scale 1\n");
        assert!(text.contains(&screen), "{text}");
    }
    drop(window);
}

/// A screen tall enough for "About" to keep what the computer is still and
/// list what is someone else's in a box of its own that scrolls, and short
/// enough that the box does not show all of it (ADR 123).
const TALL: (i32, i32) = (WIDTH, 600);
/// "About" with that box in magenta, and no shade or bar over what it lists,
/// which would change as it scrolls though what it lists did not.
const BOXED: &str = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                     dialog.about > box { background: #ff00ff; }\n\
                     dialog.about > list > shade { color: transparent; }\n\
                     dialog.about > list > scrollbar { background: transparent; }\n";
const MAGENTA: u32 = 0xffff_00ff;

#[test]
fn on_a_tall_screen_about_keeps_what_the_computer_is_still_and_its_credits_scroll_in_a_box() {
    let mut session = Session::with_config(&[("theme.css", BOXED)]);
    session.resize_screen(TALL);
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    // Down the card a little inside its left edge, 12 units in, and its
    // border and padding of 21: in the box's own padding of 12, past its
    // rounded corner of 10.
    let x = 12 + 21 + 11;
    let column = |session: &mut Session| {
        let screen = session.draw();
        (0..TALL.1).map(|y| screen.at(x, y)).collect::<Vec<u32>>()
    };
    let down = column(&mut session);
    // Its top, in the middle across, clear of the window in the corner.
    let screen = session.draw();
    let top = (0..TALL.1).position(|y| screen.at(WIDTH / 2, y) != BACKGROUND);
    let top = top.unwrap();
    let boxed: Vec<usize> = (0..down.len()).filter(|&y| down[y] == MAGENTA).collect();
    let (first, last) = (boxed[0], boxed[boxed.len() - 1]);
    assert_eq!(last + 1 - first, boxed.len(), "one box");
    // Under what the computer is, and its button that copies, where it is
    // on a short screen, from the card's top.
    let copy = (COPY.0, i32::try_from(top).unwrap() + COPY.1 - 12);
    assert!(
        first > usize::try_from(copy.1).unwrap() + 40,
        "{first} under {copy:?}"
    );
    // Scrolled, what is over the box is as it was, and what is in it not.
    let rows = |session: &mut Session, from: usize, to: usize| {
        let screen = session.draw();
        let row = |y: usize| {
            let y = i32::try_from(y).unwrap();
            (0..WIDTH).map(|x| screen.at(x, y)).collect::<Vec<u32>>()
        };
        (from..to).map(row).collect::<Vec<_>>()
    };
    let (over, inside) = (
        rows(&mut session, top, first),
        rows(&mut session, first, last),
    );
    scroll(&mut session, 60.0);
    assert!(
        over == rows(&mut session, top, first),
        "what the computer is, still"
    );
    assert!(
        inside != rows(&mut session, first, last),
        "the credits scrolled"
    );
    // Its button that copies, still where it was, copies.
    click(&mut session, copy);
    session.roundtrip(&mut client);
    let text = pasted(&mut session, &mut client);
    assert!(text.starts_with("omorfos "), "{text}");
    drop(window);
}

/// Where down the screen the pointer, moved down the right of "About" on a
/// tall screen, shows all of the row of a computer's name too long for it,
/// made up in `root`; and the session.
fn a_cut_row(root: &tempfile::TempDir) -> std::io::Result<(Session, (i32, i32))> {
    let mut session = Session::with_config(&[("theme.css", BOXED)]);
    session.resize_screen((WIDTH, 1400));
    long_named(&mut session, root)?;
    about(&mut session);
    // At the right of the box, where a value or a licence stands.
    let x = WIDTH - 12 - 21 - 12 - 20;
    // Away between each, so that none is kept by the pointer coming onto
    // it from the row above, under which it is shown.
    let found = (0..1400).step_by(4).find(|&y| {
        point_at(&mut session, (WIDTH / 2, 40));
        point_at(&mut session, (x, y));
        let said = session.compositor().about_tooltip();
        said.first().is_some_and(|said| said.starts_with(LONG_NAME))
    });
    Ok((session, (x, found.unwrap_or_default())))
}

/// What "About" shows of a row cut short where it shows none.
const NONE: &[String] = &[];

#[test]
fn a_row_cut_short_shows_all_of_itself_while_the_pointer_is_on_it() {
    let root = tempfile::TempDir::new().unwrap();
    let (mut session, (x, y)) = a_cut_row(&root).unwrap();
    // The computer's name, longer than three fifths of its row, whole.
    let said = session.compositor().about_tooltip().to_vec();
    assert_eq!(said, [LONG_NAME]);
    // Brought down onto it, under the row, it stays.
    point_at(&mut session, (x, y + 30));
    assert_eq!(session.compositor().about_tooltip(), said, "kept");
    // Off both, on the card's head, it goes.
    point_at(&mut session, (WIDTH / 2, 40));
    assert_eq!(session.compositor().about_tooltip(), NONE, "gone");
    // Escape takes it, and leaves the card; again, the card goes.
    point_at(&mut session, (x, y));
    assert_eq!(session.compositor().about_tooltip(), said);
    tap(&mut session, key::ESCAPE);
    assert_eq!(session.compositor().about_tooltip(), NONE, "taken");
    // Inside the card's left edge, half way down the screen.
    let card = session.draw().at(12 + 8, 700);
    assert_ne!(card, BACKGROUND, "the card stays");
    // Put away, it stays away while the pointer is on the row.
    point_at(&mut session, (x, y + 1));
    assert_eq!(session.compositor().about_tooltip(), NONE, "away");
    tap(&mut session, key::ESCAPE);
    assert_eq!(
        session.draw().at(WIDTH / 2, 40),
        BACKGROUND,
        "the card goes"
    );
}

#[test]
fn tab_onto_a_row_cut_short_out_of_sight_brings_it_into_sight() {
    // A short screen, where what it lists is seen a little at a time.
    let mut session = Session::with_config(&[
        ("theme.css", RINGED),
        ("config.yaml", "output: { scale: 2 }\n"),
    ]);
    let root = tempfile::TempDir::new().unwrap();
    made_up(&mut session, &root);
    about(&mut session);
    // On Copy, and what it lists scrolled to its end, past the first row
    // cut short, near its top.
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    tap(&mut session, key::END);
    assert_eq!(rings(&mut session), [false; 4], "nothing ringed in sight");
    tap(&mut session, key::TAB);
    assert_eq!(rings(&mut session), [false, false, true, false], "in sight");
    // The first of them, which shows all of itself.
    assert_ne!(session.compositor().about_tooltip(), NONE);
}

#[test]
fn tab_onto_a_row_cut_short_shown_still_over_the_box_shows_all_of_it() {
    // A tall screen, where what the computer is is shown still over the
    // credits' box, on a computer whose processor's name is long.
    let mut session = Session::with_config(&[("theme.css", RINGED)]);
    session.resize_screen((WIDTH, 1400));
    let root = tempfile::TempDir::new().unwrap();
    let named = "processor : 0\nmodel name : A Processor With A Name As Long As Names Get, \
                 And Then Some More Words, For Good Measure\n";
    std::fs::create_dir_all(root.path().join("proc")).unwrap();
    std::fs::write(root.path().join("proc/cpuinfo"), named).unwrap();
    made_up(&mut session, &root);
    about(&mut session);
    point_at(&mut session, (2, 2));
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    let screen = session.draw();
    let ringed = (0..1400).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let ringed = ringed
        .filter(|&(x, y)| screen.at(x, y) == 0xffff_00ff)
        .count();
    assert!(ringed > 20, "{ringed}");
    let said = session.compositor().about_tooltip().to_vec();
    assert!(said[0].starts_with("A Processor With A Name"), "{said:?}");
}

#[test]
fn a_press_takes_all_of_a_row_cut_short_away() {
    let root = tempfile::TempDir::new().unwrap();
    let (mut session, (x, y)) = a_cut_row(&root).unwrap();
    assert_ne!(session.compositor().about_tooltip(), NONE);
    click(&mut session, (x, y));
    assert_eq!(session.compositor().about_tooltip(), NONE);
    // Off the row and back, it is shown again.
    point_at(&mut session, (WIDTH / 2, 40));
    point_at(&mut session, (x, y));
    assert_ne!(session.compositor().about_tooltip(), NONE, "again");
}

#[test]
fn on_a_screen_too_short_for_the_box_about_lists_all_it_lists_as_one() {
    let mut session = Session::with_config(&[("theme.css", BOXED)]);
    about(&mut session);
    let screen = session.draw();
    let all = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    let boxed = all.filter(|&(x, y)| screen.at(x, y) == MAGENTA).count();
    assert_eq!(boxed, 0);
}

#[test]
fn copy_scrolls_with_its_heading_and_copies_only_where_it_is_in_sight() {
    // Pressed at `at`, after the list is scrolled `by`: what a window
    // pastes then.
    let pressed = |by: f64, at: (i32, i32)| {
        let mut session = unblurred();
        let mut client = session.connect();
        let window = session.open(&mut client, "app", (100, 50), GREEN);
        about(&mut session);
        scroll(&mut session, by);
        click(&mut session, at);
        session.roundtrip(&mut client);
        let text = pasted(&mut session, &mut client);
        drop(window);
        text
    };
    // 19 tall, it takes a press 11 over its middle, as a press needs 24;
    // one 14 over is beside it.
    assert!(pressed(0.0, (COPY.0, COPY.1 - 11)).starts_with("omorfos "));
    assert_eq!(pressed(0.0, (COPY.0, COPY.1 - 14)), "");
    // Scrolled away with its heading, a press where it was copies nothing;
    // nor, scrolled just out of sight, one at the list's top, which the
    // room round it a press takes would reach.
    assert_eq!(pressed(200.0, COPY), "");
    assert_eq!(pressed(24.0, (COPY.0, COPY.1 - 9 - 4)), "");

    // Scrolled a little, it is cut where the list is: the room of 12
    // between the head and the list, which ends 4 over its top, is as it
    // was. With no shade over the list's top, which would be over it.
    let theme = "dialog.about { backdrop-filter: none; }\n\
                 dialog.about > list > shade { color: transparent; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    about(&mut session);
    let room = (COPY.0, COPY.1 - 9 - 4 - 2);
    let before = session.draw().at(room.0, room.1);
    let button = session.draw().at(COPY.0, COPY.1);
    scroll(&mut session, 10.0);
    let picture = session.draw();
    assert_eq!(picture.at(room.0, room.1), before, "not over the room");
    assert_eq!(picture.at(COPY.0, COPY.1 - 10), button, "moved up with it");
}

#[test]
fn enter_presses_the_button_of_about_and_copies_what_it_says_with_no_window_seeing_it() {
    // The Enter of the keypad as well as the one beside the letters.
    for enter in [key::RETURN, key::KP_ENTER] {
        let mut session = unblurred();
        let mut client = session.connect();
        let window = session.open(&mut client, "app", (100, 50), GREEN);
        session.roundtrip(&mut client);
        client.take_events();
        about(&mut session);

        tap(&mut session, enter);
        assert_eq!(
            session.draw().at(GROUND.0, GROUND.1),
            UNBLURRED,
            "still shown"
        );
        session.roundtrip(&mut client);
        let typed = client
            .take_events()
            .iter()
            .any(|event| matches!(event, Event::Key { .. }));
        assert!(!typed, "the window did not see Enter");
        let text = pasted(&mut session, &mut client);
        assert!(text.starts_with("omorfos "), "{text}");
        drop(window);
    }
}

/// The colour of what is done, the background of the button that copies
/// once it has, in the dark scheme.
const DONE: u32 = 0xffa3_e635;

/// Inside the button that copies, at its right, where nothing is written.
const COPY_SIDE: (i32, i32) = (WIDTH - 12 - 21 - 3, COPY.1);

/// The pixels of the button that copies and a little round it, row by row.
fn copy_button(session: &mut Session) -> Vec<u32> {
    let screen = session.draw();
    let (rows, columns) = (
        COPY.1 - 16..COPY.1 + 16,
        WIDTH - 12 - 21 - 80..WIDTH - 12 - 21,
    );
    let rows: Vec<Vec<u32>> = rows
        .map(|y| columns.clone().map(|x| screen.at(x, y)).collect())
        .collect();
    rows.concat()
}

/// How many pixels of two pictures differ.
fn differ(one: &[u32], other: &[u32]) -> usize {
    one.iter()
        .zip(other)
        .filter(|(one, other)| one != other)
        .count()
}

#[test]
fn what_about_copies_is_kept_though_a_program_had_copied_in_too_many_kinds_before() {
    let mut session = unblurred();
    let mut client = session.connect();
    session.open(&mut client, "app", (100, 50), GREEN);
    let source = client.copy_as("too much", &[]);
    for kind in 0..300 {
        source.offer(format!("flood/{kind}"));
    }
    session.roundtrip(&mut client);

    // What "About" copies takes its place, and is what the program is
    // offered when the keyboard is its own again.
    about(&mut session);
    click(&mut session, COPY);
    tap(&mut session, key::ESCAPE);
    session.roundtrip(&mut client);
    let text = pasted(&mut session, &mut client);
    assert!(text.starts_with("omorfos "), "{text}");
}

#[test]
fn the_button_that_copies_turns_green_draws_a_tick_and_is_as_it_was_a_moment_later() {
    let mut session = unblurred();
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), GREEN);
    about(&mut session);
    let plain = copy_button(&mut session);
    // Pressed, then the pointer moves off it, so that it is not raised.
    let (x, y) = (f64::from(COPY.0), f64::from(COPY.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let click = Input::Button {
            button: LEFT_BUTTON,
            pressed,
        };
        session.compositor_mut().input(click, 0);
    }
    let (x, y) = (f64::from(GROUND.0), f64::from(GROUND.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    let copied = copy_button(&mut session);
    assert_eq!(session.draw().at(COPY_SIDE.0, COPY_SIDE.1), DONE, "green");
    // Drawn again a frame on, while its tick is being drawn.
    let now = session.now;
    let due = session.compositor().deadline();
    assert!(
        due.is_some_and(|due| due <= now + Duration::from_millis(20)),
        "{due:?}"
    );

    session.advance(Duration::from_millis(150));
    let part = copy_button(&mut session);
    session.advance(Duration::from_millis(200));
    let whole = copy_button(&mut session);
    let (some, all) = (differ(&copied, &part), differ(&copied, &whole));
    assert!(
        some > 0 && all > some,
        "the tick drawn bit by bit: {some}, then {all}"
    );
    // Then nothing moves until it is to be as it was.
    let due = session.compositor().deadline();
    let later = session.now + Duration::from_secs(1);
    assert!(due.is_some_and(|due| due > later), "{due:?}");

    session.advance(Duration::from_millis(1200));
    assert_eq!(copy_button(&mut session), plain, "as it was");
    assert_eq!(
        session.compositor().deadline(),
        None,
        "and nothing more to draw"
    );
    drop(window);
}

#[test]
fn a_button_of_about_is_drawn_pressed_while_held_on_it() {
    let mut session = unblurred();
    about(&mut session);
    point_at(&mut session, (GROUND.0, GROUND.1));
    let rest = copy_button(&mut session);
    // Held on it: pressed (ADR 113).
    point_at(&mut session, COPY);
    let raised = copy_button(&mut session);
    button(&mut session, true);
    let held = copy_button(&mut session);
    assert_ne!(differ(&held, &raised), 0, "pressed");
    // Slid off, as it was; back on, pressed again.
    point_at(&mut session, (GROUND.0, GROUND.1));
    assert_eq!(differ(&copy_button(&mut session), &rest), 0, "slid off");
    point_at(&mut session, COPY);
    assert_eq!(differ(&copy_button(&mut session), &held), 0, "back on");
    point_at(&mut session, (GROUND.0, GROUND.1));
    button(&mut session, false);
    // The one that closes, held, is drawn otherwise too.
    let bead = |session: &mut Session| {
        let screen = session.draw();
        (12..12 + 32)
            .flat_map(|y| (12..12 + 32).map(move |x| (x, y)))
            .map(|(x, y)| screen.at(x, y))
            .collect::<Vec<u32>>()
    };
    point_at(&mut session, (12 + 6, 12 + 6));
    let pointed = bead(&mut session);
    button(&mut session, true);
    assert_ne!(differ(&bead(&mut session), &pointed), 0, "the bead pressed");
}

#[test]
fn the_buttons_of_about_are_pointed_at_with_a_hand() {
    const YELLOW: u32 = 0xffff_ff00;
    let mut session = unblurred();
    let themes =
        session.install_cursors("default", &[("default", 8, GREEN), ("pointer", 8, YELLOW)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    about(&mut session);
    assert_eq!(
        crate::cursors::pointer_at(&mut session, COPY.0, COPY.1),
        YELLOW
    );
    assert_eq!(
        crate::cursors::pointer_at(&mut session, 12 + 6, 12 + 6),
        YELLOW,
        "the one that closes it too"
    );
    assert_eq!(
        crate::cursors::pointer_at(&mut session, GROUND.0, GROUND.1),
        GREEN
    );
}

#[test]
fn the_button_that_closes_about_puts_it_away_as_it_is_let_go_and_not_if_let_go_off_it() {
    let mut session = unblurred();
    about(&mut session);
    point(&mut session, GROUND);
    session.settle();
    let button = |session: &mut Session, pressed| {
        let input = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(input, 0);
        session.settle();
    };
    let shown = |session: &mut Session| session.draw().at(GROUND.0, GROUND.1) != BACKGROUND;
    // Down on the button, slid off it onto "About" and let go: still shown.
    point(&mut session, (12 + 6, 12 + 6));
    button(&mut session, true);
    assert!(shown(&mut session), "not as it goes down");
    point(&mut session, GROUND);
    button(&mut session, false);
    assert!(shown(&mut session), "let go off it");
    // Pressed and let go on it, it is put away.
    click(&mut session, (12 + 6, 12 + 6));
    assert!(!shown(&mut session), "put away");
}

#[test]
fn a_row_of_the_card_of_the_keys_cut_short_shows_all_of_itself_as_about_does() {
    // Finding 1 of the review of the three cards: at twice the size, what
    // a key does is cut short, and nothing showed the rest.
    let large = "dialog.about { backdrop-filter: none; box-shadow: none; font-size: 22pt; }\n";
    let mut session = Session::with_config(&[("theme.css", large)]);
    session.resize_screen((WIDTH, 1400));
    session.compositor_mut().perform(&Action::ShowKeys);
    session.settle();
    // Down the left of the card, a row that shows all of itself.
    let found = (0..1400).step_by(4).find_map(|y| {
        point_at(&mut session, (WIDTH / 2, 20));
        point_at(&mut session, (12 + 21 + 20, y));
        let said = session.compositor().about_tooltip().to_vec();
        (!said.is_empty()).then_some(said)
    });
    let said = found.unwrap_or_default();
    assert_eq!(said.len(), 2, "{said:?}");
    // What it does, and its keys as keys.yaml writes them.
    assert!(said[1].contains('+'), "{said:?}");
    // Tab onto it too: the bead, then the row.
    point_at(&mut session, (WIDTH / 2, 20));
    tap(&mut session, key::TAB);
    tap(&mut session, key::TAB);
    assert_eq!(session.compositor().about_tooltip(), said, "by Tab");
}

#[test]
fn the_bar_of_the_credits_box_stands_clear_of_what_it_lists_and_inside_the_box() {
    // The box magenta, its bar cyan: the bar 8 or more clear of the
    // nearest of the credits' words, which reach its right, and inside the
    // box's right edge, as it covered or touched the words.
    let theme = "dialog.about { backdrop-filter: none; box-shadow: none; }\n\
                 dialog.about > box { background: #ff00ff; }\n\
                 dialog.about > list > shade { color: transparent; }\n\
                 dialog.about > list > scrollbar,\n\
                 dialog.about > list > scrollbar:hover,\n\
                 dialog.about > list > scrollbar:active { background: #00ffff; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    session.resize_screen((WIDTH, 700));
    about(&mut session);
    let screen = session.draw();
    let boxed: Vec<(i32, i32)> = (0..700)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| screen.at(x, y) == MAGENTA)
        .collect();
    let middle = boxed[boxed.len() / 2].1;
    point_at(&mut session, (WIDTH / 2, middle));
    // A step on and no further, as settling would go on to when it goes.
    let input = Input::Scroll {
        horizontal: 0.0,
        vertical: 15.0,
    };
    session.compositor_mut().input(input, 0);
    session.step();
    let screen = session.draw();
    let cyan: Vec<(i32, i32)> = (0..700)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| screen.at(x, y) == 0xff00_ffff)
        .collect();
    let bar_left = cyan.iter().map(|&(x, _)| x).min().unwrap();
    let bar_right = cyan.iter().map(|&(x, _)| x).max().unwrap();
    let (top, foot) = (cyan[0].1, cyan[cyan.len() - 1].1);
    // The box's right, and the words' right, over the rows the bar is on.
    let box_right = (0..WIDTH)
        .rev()
        .find(|&x| screen.at(x, top) == MAGENTA)
        .unwrap();
    let words = (top..=foot).flat_map(|y| (0..bar_left).map(move |x| (x, y)));
    let inked = words.filter(|&(x, y)| {
        let pixel = screen.at(x, y);
        x > WIDTH / 2 && pixel != MAGENTA && x < box_right
    });
    let words_right = inked.map(|(x, _)| x).max().unwrap();
    assert!(bar_left - words_right > 8, "{words_right} then {bar_left}");
    assert!(box_right - bar_right >= 3, "{bar_right} in {box_right}");
}
