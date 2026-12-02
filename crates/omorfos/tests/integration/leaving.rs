//! Starting the machine again or turning it off, asked first, and sleep.
//!
//! What watches over the session is a stand-in here, which notes what it
//! is asked: nothing is ever started again or turned off.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::path::PathBuf;
use std::time::Duration;

use omorfos::Input;
use omorfos_config::Action;
use smithay::input::keyboard::Keycode;

use crate::common::{HEIGHT, Session, WIDTH, key, runnable};
use crate::idle::a_moment;
use crate::windows::{BACKGROUND, GREEN};

const LEFT: u32 = 0x110;

/// A session with `config` as its config.yaml, whose stand-in for what
/// watches over it writes what it is asked to the file returned.
fn session(config: &str) -> (Session, tempfile::TempDir, PathBuf) {
    let directory = tempfile::TempDir::new().unwrap();
    let asked = directory.path().join("asked");
    let program = directory.path().join("omorfos-session");
    let script = format!("#!/bin/sh\necho \"$@\" >> '{}'\n", asked.display());
    runnable(&program, &script);
    let mut session = Session::with_config(&[("config.yaml", config)]);
    session.compositor_mut().set_session(&program);
    session.step();
    (session, directory, asked)
}

fn said(asked: &PathBuf) -> String {
    std::fs::read_to_string(asked).unwrap_or_default()
}

fn press(session: &mut Session, code: Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
        session.step();
    }
}

fn click_at(session: &mut Session, (x, y): (i32, i32)) {
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    for pressed in [true, false] {
        let input = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(input, 0);
        session.step();
    }
}

/// The middle of a button, as the question says where it is.
fn middle((x, y, width, height): (i32, i32, u32, u32)) -> (i32, i32) {
    (
        x + i32::try_from(width / 2).unwrap(),
        y + i32::try_from(height / 2).unwrap(),
    )
}

/// Whether the question is on the screen, in its middle.
fn asked_on_screen(session: &mut Session) -> bool {
    session.draw().at(WIDTH / 2, HEIGHT / 2) != BACKGROUND
}

#[test]
fn shutting_down_asks_first_and_escape_or_cancel_or_a_click_elsewhere_say_no() {
    let (mut session, _directory, asked) = session("");
    assert!(!asked_on_screen(&mut session));
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    assert!(asked_on_screen(&mut session), "the question");
    assert!(session.compositor().leaving_buttons().is_some());

    press(&mut session, key::ESCAPE);
    assert!(!asked_on_screen(&mut session), "gone at Escape");
    assert_eq!(session.compositor().leaving_buttons(), None);

    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    let (cancel, _) = session.compositor().leaving_buttons().unwrap();
    click_at(&mut session, middle(cancel));
    assert!(!asked_on_screen(&mut session), "gone at Cancel");

    session.compositor_mut().perform(&Action::Restart);
    session.step();
    click_at(&mut session, (5, 5));
    assert!(!asked_on_screen(&mut session), "gone at a click elsewhere");
    a_moment();
    assert_eq!(said(&asked), "", "nothing asked of the machine");
}

#[test]
fn enter_or_the_button_says_yes_and_the_machine_is_asked_to_do_it() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    // A click on the card, not on a button, changes nothing.
    let (cancel, go_on) = session.compositor().leaving_buttons().unwrap();
    click_at(&mut session, (cancel.0 - 30, cancel.1 - 30));
    assert!(asked_on_screen(&mut session), "still asked");
    // Half a second after it is up, the keyboard moved from Cancel, and a
    // moment after, Enter.
    session.advance(Duration::from_millis(500));
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(500));
    press(&mut session, key::RETURN);
    assert!(!asked_on_screen(&mut session), "gone on at Enter");
    session.eventually(|_| said(&asked) == "shut-down\n");

    session.compositor_mut().perform(&Action::Restart);
    session.step();
    let (_, go_on_again) = session.compositor().leaving_buttons().unwrap();
    assert_ne!(go_on_again, go_on, "restart's button says otherwise");
    session.advance(Duration::from_millis(500));
    click_at(&mut session, middle(go_on_again));
    session.eventually(|_| said(&asked) == "shut-down\nrestart\n");
    assert!(!asked_on_screen(&mut session));
}

#[test]
fn the_button_under_the_pointer_is_lit() {
    let (mut session, _directory, _asked) = session("");
    session.compositor_mut().perform(&Action::Restart);
    session.step();
    let (cancel, _) = session.compositor().leaving_buttons().unwrap();
    let (x, y) = middle(cancel);
    let before = session.draw().at(cancel.0 + 2, y);
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    session.step();
    assert_ne!(session.draw().at(cancel.0 + 2, middle(cancel).1), before);
}

#[test]
fn told_not_to_ask_it_does_it_at_once_and_sleep_never_asks() {
    let (mut session, _directory, asked) = session("power: { ask: false }\n");
    session.compositor_mut().perform(&Action::Restart);
    session.step();
    assert_eq!(session.compositor().leaving_buttons(), None, "not asked");
    session.eventually(|_| said(&asked) == "restart\n");
    session.compositor_mut().perform(&Action::Sleep);
    session.eventually(|_| said(&asked) == "restart\nsleep\n");
}

#[test]
fn the_buttons_of_the_question_are_pointed_at_with_a_hand() {
    const YELLOW: u32 = 0xffff_ff00;
    let (mut session, _directory, _asked) = session("");
    let themes =
        session.install_cursors("default", &[("default", 8, GREEN), ("pointer", 8, YELLOW)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    let (cancel, go_on) = session.compositor().leaving_buttons().unwrap();
    for button in [cancel, go_on] {
        let (x, y) = middle(button);
        assert_eq!(crate::cursors::pointer_at(&mut session, x, y), YELLOW);
    }
    let (x, y) = middle(cancel);
    assert_eq!(
        crate::cursors::pointer_at(&mut session, x, y - 40),
        GREEN,
        "elsewhere on it"
    );
}

#[test]
fn the_session_is_dimmed_round_the_question_as_round_a_prompt_for_a_secret() {
    let (mut session, _directory, _asked) = session("");
    assert_eq!(session.draw().at(5, 5), BACKGROUND);
    session.compositor_mut().perform(&Action::Restart);
    session.step();
    let dimmed = session.draw().at(5, 5);
    assert_ne!(dimmed, BACKGROUND, "dimmed");
    let [_, red, green, blue] = dimmed.to_be_bytes();
    let [_, was_red, was_green, was_blue] = BACKGROUND.to_be_bytes();
    assert!(
        red <= was_red && green <= was_green && blue <= was_blue,
        "darker"
    );
    press(&mut session, key::ESCAPE);
    assert_eq!(session.draw().at(5, 5), BACKGROUND, "and bright again");
}

#[test]
fn left_alone_the_question_counts_down_a_minute_and_then_it_is_done() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    let (cancel, _) = session.compositor().leaving_buttons().unwrap();
    // The lines above the buttons, where the seconds left are said.
    let said_above = |session: &mut Session| {
        let picture = session.draw();
        let rows = cancel.1 - 70..cancel.1;
        let columns = cancel.0 - 100..cancel.0 + 100;
        let place = columns.flat_map(|x| rows.clone().map(move |y| (x, y)));
        place.map(|(x, y)| picture.at(x, y)).collect::<Vec<u32>>()
    };
    let at_first = said_above(&mut session);
    assert!(
        session.compositor().deadline().is_some(),
        "woken as a second goes"
    );
    session.advance(Duration::from_secs(30));
    assert_ne!(said_above(&mut session), at_first, "fewer seconds said");
    a_moment();
    assert_eq!(said(&asked), "", "not yet");
    assert!(asked_on_screen(&mut session));

    session.advance(Duration::from_secs(31));
    session.eventually(|_| said(&asked) == "shut-down\n");
    assert!(!asked_on_screen(&mut session), "done, and gone");
}

#[test]
fn the_question_is_over_the_dim_not_under_it() {
    // A dim that hides all under it: the card is to be seen through it.
    let mut session = Session::with_config(&[("theme.css", "sealed { background: #000000; }\n")]);
    session.compositor_mut().perform(&Action::Restart);
    session.step();
    let (cancel, go_on) = session.compositor().leaving_buttons().unwrap();
    let picture = session.draw();
    assert_eq!(picture.at(5, 5), 0xff00_0000, "the dim");
    let (x, y) = middle(go_on);
    assert_ne!(
        picture.at(x, y),
        0xff00_0000,
        "the button that goes on, over it"
    );
    let (x, y) = middle(cancel);
    assert_ne!(picture.at(x, y - 50), 0xff00_0000, "and the card's words");
}

#[test]
fn the_question_before_leaving_casts_the_shadow_of_a_question_not_of_the_password_box() {
    // The compositor's own question is `dialog.question`, which the box
    // that asks for a password no longer is (ADR 110).
    let shaded = |theme: &str| {
        let mut session = Session::with_config(&[("theme.css", theme)]);
        session.compositor_mut().perform(&Action::Restart);
        session.step();
        let picture = session.draw();
        let every = (0..HEIGHT)
            .step_by(2)
            .flat_map(|y| (0..WIDTH).step_by(2).map(move |x| (x, y)));
        every.filter(|(x, y)| blue(picture.at(*x, *y))).count()
    };
    let cast = "box-shadow: 0 0 0 16px #0000ff;";
    assert!(
        shaded(&format!("dialog.question {{ {cast} }}\n")) > 0,
        "its own"
    );
    assert_eq!(shaded(&format!("dialog.password {{ {cast} }}\n")), 0);
}

/// Whether `pixel` is blue, as a hard blue shadow is over the dim.
fn blue(pixel: u32) -> bool {
    let (red, green, blue) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
    blue > red + 0x40 && blue > green + 0x40
}

#[test]
fn logging_out_asks_first_and_ends_the_session_once_told_to() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::LogOut);
    session.step();
    assert!(asked_on_screen(&mut session), "asked");
    press(&mut session, key::ESCAPE);
    assert!(session.compositor().is_running(), "not at Escape");
    session.compositor_mut().perform(&Action::LogOut);
    session.step();
    session.advance(Duration::from_millis(500));
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(500));
    press(&mut session, key::RETURN);
    assert!(!session.compositor().is_running(), "ended at Enter");
    assert_eq!(said(&asked), "", "nothing asked of the machine");
}

#[test]
fn told_not_to_ask_logging_out_ends_the_session_at_once() {
    let (mut session, _directory, _asked) = session("power: { ask: false }\n");
    session.compositor_mut().perform(&Action::LogOut);
    assert!(!session.compositor().is_running());
}

#[test]
fn enter_as_the_question_before_leaving_comes_up_cancels_it() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    // The keyboard is on Cancel, which Enter presses.
    press(&mut session, key::RETURN);
    assert!(!asked_on_screen(&mut session), "cancelled");
    a_moment();
    assert_eq!(said(&asked), "", "nothing asked of the machine");
}

#[test]
fn the_question_before_leaving_goes_on_by_tab_and_enter_after_half_a_second() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    // A Tab only once it has been up half a second, as one before moves
    // nothing.
    session.advance(Duration::from_millis(500));
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(400));
    press(&mut session, key::RETURN);
    assert!(asked_on_screen(&mut session), "too soon: still asked");
    session.advance(Duration::from_millis(500));
    press(&mut session, key::RETURN);
    session.eventually(|_| said(&asked) == "shut-down\n");
}

#[test]
fn a_press_on_go_on_counts_as_it_is_let_go_on_it() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_millis(500));
    let (cancel, go_on) = session.compositor().leaving_buttons().unwrap();
    // Down on it, let go beside it, on the card: nothing.
    let (x, y) = middle(go_on);
    let at = |x: i32, y: i32| Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at(x, y), 0);
    let button = |pressed| Input::Button {
        button: 0x110,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    session
        .compositor_mut()
        .input(at(cancel.0 - 30, cancel.1 - 30), 0);
    session.compositor_mut().input(button(false), 0);
    session.step();
    assert!(asked_on_screen(&mut session), "still asked");
    click_at(&mut session, middle(go_on));
    session.eventually(|_| said(&asked) == "shut-down\n");
}

#[test]
fn enter_just_after_the_keyboard_comes_to_go_on_does_not_go_on() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    // Long after it is up, Tab and Enter at once, as a form is gone
    // through in the program meant: nothing.
    session.advance(Duration::from_secs(5));
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(100));
    press(&mut session, key::RETURN);
    assert!(asked_on_screen(&mut session), "too soon after the move");
    // Back to Cancel, which is first: Left again does not go round to Go
    // on, nor does Down move it, the buttons being side by side.
    press(&mut session, key::LEFT);
    press(&mut session, key::LEFT);
    press(&mut session, key::DOWN);
    session.advance(Duration::from_secs(1));
    press(&mut session, key::RETURN);
    assert!(!asked_on_screen(&mut session), "cancelled");
    a_moment();
    assert_eq!(said(&asked), "", "nothing asked of the machine");
}

#[test]
fn a_key_at_59_seconds_puts_off_leaving_by_a_minute() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(59));
    press(&mut session, key::A);
    session.advance(Duration::from_secs(2));
    a_moment();
    assert_eq!(said(&asked), "", "still there, at 61 seconds");
    assert!(asked_on_screen(&mut session));
    session.advance(Duration::from_secs(55));
    a_moment();
    assert_eq!(said(&asked), "", "a minute from the key");
    session.advance(Duration::from_secs(5));
    session.eventually(|_| said(&asked) == "shut-down\n");
}

#[test]
fn the_pointer_moving_puts_off_leaving_too() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::Restart);
    session.step();
    session.advance(Duration::from_secs(59));
    session
        .compositor_mut()
        .input(Input::Motion { x: 3.0, y: 4.0 }, 0);
    session.advance(Duration::from_secs(2));
    a_moment();
    assert_eq!(said(&asked), "", "still there, at 61 seconds");
    assert!(asked_on_screen(&mut session));
}

#[test]
fn the_question_before_leaving_waits_as_long_as_is_set() {
    let (mut session, _directory, asked) = session("power: { wait: 10 }\n");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(9));
    a_moment();
    assert_eq!(said(&asked), "", "not yet");
    session.advance(Duration::from_secs(2));
    assert!(!asked_on_screen(&mut session), "gone on at 11 seconds");
    session.eventually(|_| said(&asked) == "shut-down\n");
}

#[test]
fn with_no_wait_set_the_question_is_asked_until_it_is_answered() {
    let (mut session, _directory, asked) = session("power: { wait: 0 }\n");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    let (cancel, _) = session.compositor().leaving_buttons().unwrap();
    // The lines above the buttons, where seconds left would be said.
    let said_above = |session: &mut Session| {
        let picture = session.draw();
        let rows = cancel.1 - 70..cancel.1;
        let columns = cancel.0 - 100..cancel.0 + 100;
        let place = columns.flat_map(|x| rows.clone().map(move |y| (x, y)));
        place.map(|(x, y)| picture.at(x, y)).collect::<Vec<u32>>()
    };
    let at_first = said_above(&mut session);
    session.advance(Duration::from_secs(600));
    a_moment();
    assert_eq!(said(&asked), "", "ten minutes on");
    assert!(asked_on_screen(&mut session));
    assert_eq!(said_above(&mut session), at_first, "no seconds counted");
    press(&mut session, key::ESCAPE);
    assert!(!asked_on_screen(&mut session), "answered");
}

#[test]
fn no_wait_set_while_it_is_asked_leaves_nothing_due_in_the_past() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.write_config("config.yaml", "power: { wait: 0 }\n");
    session.compositor_mut().reload_config();
    session.step();
    session.advance(Duration::from_secs(61));
    let now = session.now;
    assert!(
        session.compositor().deadline().is_none_or(|due| due > now),
        "nothing is waited for that has passed"
    );
    a_moment();
    assert_eq!(said(&asked), "", "asked still");
    assert!(asked_on_screen(&mut session));
}

#[test]
fn another_key_takes_the_keyboard_back_to_cancel_but_a_modifier_does_not() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(1));
    // Tab, a letter, and Enter, as a form is filled in the program under
    // it: cancelled.
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(300));
    press(&mut session, key::A);
    session.advance(Duration::from_millis(600));
    press(&mut session, key::RETURN);
    assert!(!asked_on_screen(&mut session), "cancelled");
    a_moment();
    assert_eq!(said(&asked), "", "nothing asked of the machine");
    // Asked again, Shift and Control on Go on leave it there.
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(1));
    press(&mut session, key::TAB);
    press(&mut session, key::SHIFT);
    press(&mut session, key::CONTROL);
    session.advance(Duration::from_millis(600));
    press(&mut session, key::RETURN);
    session.eventually(|_| said(&asked) == "shut-down\n");
}

/// One key going down or up.
fn key_going(session: &mut Session, code: Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
    session.step();
}

#[test]
fn shift_and_tab_go_back_to_cancel_in_the_question_before_leaving() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(1));
    // Tab to "Shut down", then Shift+Tab to go back to Cancel, Shift let
    // go before Tab.
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(600));
    key_going(&mut session, key::SHIFT, true);
    key_going(&mut session, key::TAB, true);
    key_going(&mut session, key::SHIFT, false);
    key_going(&mut session, key::TAB, false);
    session.advance(Duration::from_millis(600));
    press(&mut session, key::RETURN);
    assert!(!asked_on_screen(&mut session), "answered");
    a_moment();
    session.step();
    assert_eq!(said(&asked), "", "Enter shut the machine down");
}

#[test]
fn tabs_through_a_form_and_enter_do_not_say_yes_to_leaving() {
    let (mut session, _directory, asked) = session("");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(1));
    // Four Tabs, 170 ms apart, as a form is gone through, and Enter.
    for _ in 0..4 {
        press(&mut session, key::TAB);
        session.advance(Duration::from_millis(170));
    }
    press(&mut session, key::RETURN);
    a_moment();
    session.step();
    assert_eq!(said(&asked), "", "Enter shut the machine down");
}

/// Asks whether to shut down in a session whose screens go off after five
/// seconds without input, has the keyboard moved to Shut down, the pointer
/// left where `pointing` puts it, if anywhere, and lets the screens go off.
fn asked_and_dozed_off(
    pointing: impl FnOnce(&mut Session),
) -> (Session, tempfile::TempDir, PathBuf) {
    let (mut session, directory, asked) = session("idle: { screen_off: 5 }\n");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(1));
    press(&mut session, key::TAB);
    session.advance(Duration::from_millis(600));
    pointing(&mut session);
    crate::idle::screens_off(&mut session);
    assert!(asked_on_screen(&mut session), "still asked");
    (session, directory, asked)
}

#[test]
fn the_key_that_wakes_the_screens_does_not_answer_the_question_before_leaving() {
    let (mut session, _directory, asked) = asked_and_dozed_off(|_| ());
    press(&mut session, key::RETURN);
    assert!(session.compositor().screens_on(), "awake");
    assert!(
        asked_on_screen(&mut session),
        "not answered by the key that woke them"
    );
    session.advance(Duration::from_millis(600));
    press(&mut session, key::RETURN);
    session.eventually(|_| said(&asked) == "shut-down\n");
}

#[test]
fn the_click_that_wakes_the_screens_does_not_answer_the_question_before_leaving() {
    // The pointer was left on Shut down as the screens went off.
    let (mut session, _directory, asked) = asked_and_dozed_off(|session| {
        let (_, go_on) = session.compositor().leaving_buttons().unwrap();
        let (x, y) = middle(go_on);
        let at = Input::Motion {
            x: f64::from(x),
            y: f64::from(y),
        };
        session.compositor_mut().input(at, 0);
        session.step();
    });
    let click = |session: &mut Session| {
        for pressed in [true, false] {
            let button = Input::Button {
                button: LEFT,
                pressed,
            };
            session.compositor_mut().input(button, 0);
        }
        session.step();
    };
    click(&mut session);
    assert!(session.compositor().screens_on(), "awake");
    assert!(
        asked_on_screen(&mut session),
        "not answered by the click that woke them"
    );
    session.advance(Duration::from_millis(600));
    click(&mut session);
    session.eventually(|_| said(&asked) == "shut-down\n");
}

#[test]
fn a_second_press_just_after_the_one_that_wakes_the_screens_does_not_go_on() {
    let config = "power: { wait: 0 }\nidle: { screen_off: 5 }\n";
    let (mut session, _directory, asked) = session(config);
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(1));
    // The pointer is left on the button that goes on.
    let (_, go_on) = session.compositor().leaving_buttons().unwrap();
    let (x, y) = middle(go_on);
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    crate::idle::screens_off(&mut session);
    // Away a minute more, in which nothing happens: no turn is taken.
    session.now += Duration::from_secs(60);
    // Back, a press to wake the screens, and another 150 ms on, as nothing
    // is lit yet.
    let click = |session: &mut Session| {
        for pressed in [true, false] {
            let input = Input::Button {
                button: LEFT,
                pressed,
            };
            session.compositor_mut().input(input, 0);
            session.step();
        }
    };
    click(&mut session);
    a_moment();
    assert_eq!(said(&asked), "", "the press that woke them");
    session.advance(Duration::from_millis(150));
    click(&mut session);
    a_moment();
    session.step();
    assert_eq!(
        said(&asked),
        "",
        "a second press 150 ms after the one that woke the screens shut the machine down"
    );
}

#[test]
fn enter_three_seconds_after_tab_goes_on_though_no_turn_was_taken_between() {
    let (mut session, _directory, _asked) = session("power: { wait: 0 }\n");
    session.compositor_mut().perform(&Action::ShutDown);
    session.step();
    session.advance(Duration::from_secs(2));
    assert!(asked_on_screen(&mut session));
    // Tab, each of its going down and up a turn.
    press(&mut session, key::TAB);
    // Three seconds in which nothing happens: no turn is taken.
    session.now += Duration::from_secs(3);
    press(&mut session, key::RETURN);
    assert!(
        !asked_on_screen(&mut session),
        "Enter three seconds after Tab did nothing, the question still up"
    );
}

#[test]
fn a_press_held_as_the_screens_go_off_and_let_go_to_wake_them_does_not_go_on() {
    // Down on Shut down, waited for, and held as the screens go off.
    let (mut session, _directory, asked) = asked_and_dozed_off(|session| {
        let (_, go_on) = session.compositor().leaving_buttons().unwrap();
        let (x, y) = middle(go_on);
        let at = Input::Motion {
            x: f64::from(x),
            y: f64::from(y),
        };
        session.compositor_mut().input(at, 0);
        let down = Input::Button {
            button: LEFT,
            pressed: true,
        };
        session.compositor_mut().input(down, 0);
        session.step();
    });
    // Let go, which wakes them.
    let up = Input::Button {
        button: LEFT,
        pressed: false,
    };
    session.compositor_mut().input(up, 0);
    session.step();
    assert!(session.compositor().screens_on(), "awake");
    assert!(
        asked_on_screen(&mut session),
        "the press let go as the screens woke went on"
    );
    a_moment();
    assert_eq!(said(&asked), "");
}
