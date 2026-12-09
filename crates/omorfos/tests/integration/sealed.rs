//! The sealed prompt: while a program with the `ask` role asks for a
//! secret on the overlay layer, the session is dimmed behind it, and the
//! keyboard and the pointer reach it alone.

use std::time::Duration;

use omorfos::{Input, Roles};
use omorfos_config::Action;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::ZwlrLayerSurfaceV1;

use crate::common::{Client, Event, HEIGHT, LayerShape, Session, WIDTH, key};
use crate::windows::{BACKGROUND, GREEN, RED, shaded};

/// A prompt, `(100, 50)` in the middle of the screen, that wants the
/// keyboard.
fn prompt_shape() -> LayerShape {
    LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::empty(),
        size: (100, 50),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    }
}

/// Where the prompt is: the middle of the screen.
const PROMPT: (i32, i32) = ((WIDTH - 100) / 2 + 50, (HEIGHT - 50) / 2 + 25);

/// The red of a window as it shows through the dim: half as bright, and red
/// still.
fn dimmed(pixel: u32) -> bool {
    let (red, green, blue) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
    (110..140).contains(&red) && green == 0 && blue == 0
}

/// A session with a window that has the keyboard, the pointer over it.
fn busy() -> (Session, Client) {
    busy_with(&[])
}

/// The same, with the configuration `files`.
fn busy_with(files: &[(&str, &str)]) -> (Session, Client) {
    let mut session = Session::with_config(files);
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.roundtrip(&mut app);
    app.take_events();
    (session, app)
}

/// A prompt that is up: its client, its surface, and the role that makes it
/// a panel's.
type Asking = (
    Client,
    wayland_client::protocol::wl_surface::WlSurface,
    ZwlrLayerSurfaceV1,
);

/// Takes the prompt down, as a program does once it has its answer.
fn answered(session: &mut Session, (mut asker, surface, role): Asking) {
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut asker);
    session.step();
}

/// Puts up the prompt, as a program with `roles` would.
fn ask(session: &mut Session, roles: Roles) -> Asking {
    let mut asker = session.connect_as(roles);
    let (surface, role) = session.open_layer(&mut asker, &prompt_shape(), (100, 50), GREEN);
    (asker, surface, role)
}

#[test]
fn a_prompt_that_asks_for_a_secret_dims_the_rest_of_the_screen() {
    let (mut session, _app) = busy();
    assert_eq!(session.draw().at(50, 50), RED);
    let asking = ask(&mut session, Roles::ASK);
    let picture = session.draw();
    assert_eq!(
        picture.at(PROMPT.0, PROMPT.1),
        GREEN,
        "the prompt is not dimmed"
    );
    assert!(dimmed(picture.at(50, 50)), "{:08x}", picture.at(50, 50));
    assert_ne!(
        picture.at(WIDTH - 5, HEIGHT - 5),
        BACKGROUND,
        "nor the desktop"
    );

    // Gone, the screen is as it was.
    answered(&mut session, asking);
    assert_eq!(session.draw().at(50, 50), RED);
}

#[test]
fn the_session_is_blurred_under_the_dim_unless_the_theme_says_not() {
    let cases = [
        ("", true),
        ("sealed { backdrop-filter: none; }\n", false),
        ("sealed { background: #000000; }\n", false),
    ];
    for (theme, blurred) in cases {
        let (mut session, _app) = busy_with(&[("theme.css", theme)]);
        session.blurring();
        drop(session.draw());
        let before = session.compositor().blurs();
        let _asking = ask(&mut session, Roles::ASK);
        let picture = session.draw();
        assert_eq!(session.compositor().blurs() > before, blurred, "{theme}");
        // Beside the window, its red is blurred into the dim.
        let beside = picture.at(205, 50);
        let red = (beside >> 16) & 0xff;
        assert_eq!(red > 0x20, blurred, "{theme}: {beside:08x}");
    }
}

#[test]
fn an_overlay_without_the_role_dims_nothing() {
    let (mut session, _app) = busy();
    let _overlay = ask(&mut session, Roles::OVERLAY);
    let picture = session.draw();
    assert_eq!(picture.at(PROMPT.0, PROMPT.1), GREEN);
    assert_eq!(picture.at(50, 50), RED);
}

#[test]
fn every_screen_is_dimmed_and_the_prompt_is_on_its_own() {
    let (mut session, _app) = busy();
    session.add_output((WIDTH, HEIGHT));
    session.step();
    let _asking = ask(&mut session, Roles::ASK);
    let other = session.draw_on(1);
    let dim = other.at(PROMPT.0, PROMPT.1);
    assert_ne!(dim, GREEN, "the prompt is not here");
    assert_ne!(dim, BACKGROUND, "and this screen is dimmed");
}

#[test]
fn the_keyboard_is_the_prompts_alone_and_no_binding_is_acted_on() {
    let keys = "bindings:\n  - { keys: a, action: close }\n";
    let mut session = Session::with_config(&[("keys.yaml", keys)]);
    let mut app = session.connect_plain();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let (mut asker, _surface, _role) = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut asker);
    assert!(asker.take_events().contains(&Event::KeyboardEnter));
    session.roundtrip(&mut app);
    assert!(app.take_events().contains(&Event::KeyboardLeave));

    for pressed in [true, false] {
        let key = Input::Key {
            code: key::A,
            pressed,
        };
        session.compositor_mut().input(key, 0);
    }
    session.roundtrip(&mut asker);
    session.roundtrip(&mut app);
    let a = key::A.raw() - 8;
    assert!(asker.take_events().contains(&Event::Key {
        code: a,
        pressed: true
    }));
    let told = app.take_events();
    assert!(
        !told.contains(&Event::Close),
        "the binding was not acted on"
    );
    assert!(!told.iter().any(|event| matches!(event, Event::Key { .. })));
    drop(window);
}

#[test]
fn the_key_for_the_next_layout_does_nothing_under_a_prompt_as_nothing_with_super_does() {
    // Behind the lock it changes the layout (#180, finding 9). Under a
    // prompt it does not: that Super does nothing there is how the box is
    // told from a fake (ADR 119).
    let layouts = ("config.yaml", "keyboard: { layout: 'us,de' }\n");
    let bound = "bindings:\n  - { keys: Super+space, action: next_layout }\n";
    let mut session = Session::with_config(&[layouts, ("keys.yaml", bound)]);
    let (mut asker, _surface, _role) = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut asker);
    asker.take_events();
    for (code, pressed) in [
        (key::SUPER, true),
        (key::SPACE, true),
        (key::SPACE, false),
        (key::SUPER, false),
    ] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.roundtrip(&mut asker);
    assert_eq!(asker.state.layout, 0, "the layout is as it was");
    let typed = asker.take_events();
    let keys = typed
        .iter()
        .filter(|event| matches!(event, Event::Key { .. }));
    assert_eq!(keys.count(), 4, "and the keys were the prompt's");
}

#[test]
fn the_pointer_reaches_the_prompt_and_nothing_else() {
    let (mut session, mut app) = busy();
    let (mut asker, _surface, _role) = ask(&mut session, Roles::ASK);
    let motion = |session: &mut Session, (x, y): (i32, i32)| {
        let at = Input::Motion {
            x: f64::from(x),
            y: f64::from(y),
        };
        session.compositor_mut().input(at, 0);
    };
    motion(&mut session, (60, 60));
    for pressed in [true, false] {
        let click = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(click, 0);
    }
    session.roundtrip(&mut app);
    let told = app.take_events();
    assert!(
        !told
            .iter()
            .any(|event| matches!(event, Event::PointerButton { .. })),
        "{told:?}"
    );

    motion(&mut session, PROMPT);
    session.roundtrip(&mut asker);
    let told = asker.take_events();
    assert!(
        told.iter()
            .any(|event| matches!(event, Event::PointerEnter { .. })),
        "{told:?}"
    );
}

#[test]
fn the_switcher_and_the_menu_are_closed_under_a_prompt() {
    let (mut session, _app) = busy();
    session.compositor_mut().perform(&Action::ShowMenu);
    session.step();
    let asking = ask(&mut session, Roles::ASK);
    session.step();
    answered(&mut session, asking);
    // Nothing of the menu came back with the prompt gone.
    let picture = session.draw();
    assert_eq!(picture.at(50, 50), RED);
}

/// Where the prompt's bottom edge is.
const BOTTOM: i32 = (HEIGHT - 50) / 2 + 50;

#[test]
fn the_prompt_casts_the_shadow_of_a_question_on_the_dim() {
    let (mut session, _app) = busy();
    let _asking = ask(&mut session, Roles::ASK);
    let picture = session.draw();
    let open = picture.at(PROMPT.0, HEIGHT - 5);
    let under = picture.at(PROMPT.0, BOTTOM + 8);
    assert_ne!(under, open, "a dialog is on the second level");
    assert!(shaded(under, open), "{under:08x} over {open:08x}");

    // A theme may cast none.
    let theme = "dialog.password { box-shadow: none; }\n";
    let (mut session, _app) = busy_with(&[("theme.css", theme)]);
    let _asking = ask(&mut session, Roles::ASK);
    let picture = session.draw();
    assert_eq!(
        picture.at(PROMPT.0, BOTTOM + 8),
        picture.at(PROMPT.0, HEIGHT - 5)
    );
}

#[test]
fn the_prompt_casts_its_shadow_round_where_it_takes_the_pointer() {
    // A hard shadow, four pixels round the box, and blue to be told from
    // the window and the dim.
    let theme = "dialog.password { box-shadow: 0 0 0 4px #0000ff; }\n";
    let (mut session, _app) = busy_with(&[("theme.css", theme)]);
    let (mut asker, surface, _role) = ask(&mut session, Roles::ASK);
    // The prompt's box is its right half; the rest is room it keeps.
    asker.input_region(&surface, (50, 0, 50, 50));
    session.roundtrip(&mut asker);
    let picture = session.draw();
    let left = (WIDTH - 100) / 2;
    let under = picture.at(left + 75, BOTTOM + 2);
    assert!(blue(under), "under the box: {under:08x}");
    assert_eq!(
        picture.at(left + 48, BOTTOM - 25),
        GREEN,
        "the room is drawn"
    );
    assert!(
        dimmed_background(picture.at(left + 25, BOTTOM + 2)),
        "and casts nothing: {:08x}",
        picture.at(left + 25, BOTTOM + 2)
    );
    // It is the box that asks for a password, and casts its shadow, not a
    // question's (ADR 110).
    let theme = "dialog.question { box-shadow: 0 0 0 4px #0000ff; }\n";
    let (mut session, _app) = busy_with(&[("theme.css", theme)]);
    let (mut asker, surface, _role) = ask(&mut session, Roles::ASK);
    asker.input_region(&surface, (50, 0, 50, 50));
    session.roundtrip(&mut asker);
    let under = session.draw().at(left + 75, BOTTOM + 2);
    assert!(!blue(under), "a question's: {under:08x}");
}

/// Whether `pixel` is blue, as a hard blue shadow is over the dim, however
/// much of it shows.
fn blue(pixel: u32) -> bool {
    let (red, green, blue) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
    blue > red + 0x40 && blue > green + 0x40
}

/// The background as it shows through the dim, blurred and so a little
/// more saturated: darker in every channel, and not blue as the shadow is.
fn dimmed_background(pixel: u32) -> bool {
    let channels = |of: u32| [of >> 16, of >> 8, of].map(|channel| channel & 0xff);
    let darker = channels(pixel)
        .iter()
        .zip(channels(BACKGROUND))
        .all(|(seen, open)| *seen <= open);
    pixel != BACKGROUND && darker && !blue(pixel)
}

/// Presses and lets go of `code`.
fn tap(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

/// Whether `app` was told of any key, or of having the keyboard again.
fn keyed(session: &mut Session, app: &mut Client) -> (bool, bool) {
    session.roundtrip(app);
    let told = app.take_events();
    let key = told.iter().any(|event| matches!(event, Event::Key { .. }));
    let entered = told
        .iter()
        .any(|event| matches!(event, Event::KeyboardEnter));
    (key, entered)
}

#[test]
fn what_is_typed_as_a_prompt_is_withdrawn_does_not_reach_the_window_under_it() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut app);
    app.take_events();
    // Some of a secret is typed into the prompt.
    tap(&mut session, key::A);
    // What asked gives up, as polkit does when the program that wanted
    // leave ends its request, and the prompt is taken down.
    answered(&mut session, asking);
    // The compositor wakes to give it back in half a second at most.
    let due = session.compositor().deadline();
    let half = session.now + Duration::from_millis(500);
    assert!(
        due.is_some_and(|due| due > session.now && due <= half),
        "{due:?}"
    );
    // The pointer moved is the pointer's as ever, and the window's no less.
    session
        .compositor_mut()
        .input(Input::Motion { x: 60.0, y: 60.0 }, 0);
    // The rest is typed before whoever types has seen it go.
    tap(&mut session, key::RETURN);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "the rest of the secret was typed into the window"
    );
    // Once every key is up and half a second has gone by with none, the
    // window has the keyboard again, and what is typed then is its.
    session.advance(Duration::from_millis(499));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not yet");
    session.advance(Duration::from_millis(1));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    tap(&mut session, key::A);
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn a_key_typed_while_the_keyboard_is_held_back_holds_it_back_longer() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    answered(&mut session, asking);
    session.advance(Duration::from_millis(400));
    tap(&mut session, key::A);
    session.advance(Duration::from_millis(400));
    assert_eq!(keyed(&mut session, &mut app), (false, false));
    // A key still down holds it back however long.
    session.compositor_mut().input(
        Input::Key {
            code: key::A,
            pressed: true,
        },
        0,
    );
    session.advance(Duration::from_secs(2));
    assert_eq!(keyed(&mut session, &mut app), (false, false));
    session.compositor_mut().input(
        Input::Key {
            code: key::A,
            pressed: false,
        },
        0,
    );
    // The compositor takes its turn after the key, as after any.
    session.step();
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
}

#[test]
fn enter_on_a_prompt_with_nothing_on_it_yet_answers_nothing() {
    let (mut session, mut app) = busy();
    // A prompt that has the keyboard and nothing on the screen: what is
    // typed into it is meant for the window, which it is not seen to cover.
    let mut asker = session.connect_as(Roles::ASK);
    let (surface, role) = asker.layer(&prompt_shape());
    session.roundtrip(&mut asker);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    // It is taken down within the moment an answer lasts.
    answered(&mut session, (asker, surface, role));
    session.compositor_mut().input(
        Input::Key {
            code: key::A,
            pressed: true,
        },
        0,
    );
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "Enter on a prompt nobody could see was taken for its answer"
    );
    session.compositor_mut().input(
        Input::Key {
            code: key::A,
            pressed: false,
        },
        0,
    );
    session.step();
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
}

#[test]
fn a_press_on_a_prompt_with_nothing_on_it_yet_answers_nothing() {
    let (mut session, mut app) = busy();
    let mut asker = session.connect_as(Roles::ASK);
    let (surface, role) = asker.layer(&prompt_shape());
    session.roundtrip(&mut asker);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    for pressed in [true, false] {
        session.compositor_mut().input(
            Input::Button {
                button: 0x110,
                pressed,
            },
            0,
        );
    }
    answered(&mut session, (asker, surface, role));
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "a press on a prompt nobody could see was taken for its answer"
    );
}

#[test]
fn a_prompt_answered_with_enter_hands_the_keyboard_back_at_once() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    // The user's own answer: they know the prompt has gone.
    tap(&mut session, key::RETURN);
    answered(&mut session, asking);
    assert!(keyed(&mut session, &mut app).1, "the window has it");
    tap(&mut session, key::A);
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn a_click_hands_the_keyboard_back_held_back_after_a_withdrawn_prompt() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    answered(&mut session, asking);
    assert_eq!(keyed(&mut session, &mut app), (false, false));
    // Where the user clicks is where they mean to type next.
    for pressed in [true, false] {
        session.compositor_mut().input(
            Input::Button {
                button: 0x110,
                pressed,
            },
            0,
        );
    }
    session.step();
    assert!(keyed(&mut session, &mut app).1);
}

#[test]
fn a_prompt_put_up_while_the_keyboard_is_held_back_has_it_and_answered_gives_it_back() {
    let (mut session, mut app) = busy();
    let first = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    answered(&mut session, first);
    // Asked again at once: the new prompt has the keyboard.
    let again = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    answered(&mut session, again);
    assert!(
        keyed(&mut session, &mut app).1,
        "answered, it is given back"
    );
}

/// Presses and lets go of the pointer's first button.
fn click(session: &mut Session) {
    for pressed in [true, false] {
        session.compositor_mut().input(
            Input::Button {
                button: 0x110,
                pressed,
            },
            0,
        );
    }
}

/// A prompt into which a secret is typed and Enter pressed, the compositor
/// taking its turn after it as it does after any key, which is then taken
/// down `after` that: whether the window under it was told of a key typed
/// at once, or of having the keyboard again.
fn answered_and_gone(after: Duration) -> (bool, bool) {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    session.advance(after);
    answered(&mut session, asking);
    tap(&mut session, key::A);
    keyed(&mut session, &mut app)
}

#[test]
fn an_enter_long_before_a_prompt_is_withdrawn_does_not_hand_the_keyboard_back() {
    // The password was wrong, and the prompt asks again; the user has not
    // typed the next one when what asked gives up.
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    session.advance(Duration::from_secs(2));
    answered(&mut session, asking);
    tap(&mut session, key::A);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "the next password was typed into the window"
    );
    // Held back as after any withdrawal.
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
}

#[test]
fn a_click_long_before_a_prompt_is_withdrawn_does_not_hand_the_keyboard_back() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    session
        .compositor_mut()
        .input(Input::Motion { x: 60.0, y: 60.0 }, 0);
    click(&mut session);
    session.step();
    session.advance(Duration::from_secs(2));
    answered(&mut session, asking);
    tap(&mut session, key::A);
    assert_eq!(keyed(&mut session, &mut app), (false, false));
}

#[test]
fn an_answer_hands_the_keyboard_back_for_a_second_and_no_longer() {
    assert!(
        answered_and_gone(Duration::from_secs(1)).1,
        "a second after Enter, the prompt going is its answer"
    );
    assert_eq!(
        answered_and_gone(Duration::from_millis(1001)),
        (false, false),
        "and after that it is withdrawn"
    );
}

#[test]
fn an_answer_after_a_pause_counts_from_when_it_was_typed() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    session.step();
    // The user stops to think, and nothing happens meanwhile: the
    // compositor takes no turn until Enter.
    session.now += Duration::from_secs(2);
    tap(&mut session, key::RETURN);
    session.step();
    answered(&mut session, asking);
    assert!(keyed(&mut session, &mut app).1, "the window has it");
}

#[test]
fn enter_at_the_lock_screen_does_not_answer_a_prompt_under_it() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    // The session locks over the prompt, and is unlocked with a password
    // and Enter, which were the lock screen's.
    let (mut locker, lock, _surface) = crate::lock::lock(&mut session);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    session.step();
    // The prompt was not answered, and goes.
    answered(&mut session, asking);
    tap(&mut session, key::A);
    assert_eq!(keyed(&mut session, &mut app), (false, false));
}

/// One key going down or up.
fn key_going(session: &mut Session, code: smithay::input::keyboard::Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

#[test]
fn a_turn_taken_late_does_not_end_the_hold_on_keys_typed_before_it() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut app);
    app.take_events();
    tap(&mut session, key::A);
    answered(&mut session, asking);
    // The compositor is busy for 600 ms and takes no turn; the user goes
    // on typing the secret meanwhile. Then one turn takes in what was typed.
    session.now += Duration::from_millis(600);
    tap(&mut session, key::A);
    tap(&mut session, key::A);
    session.step();
    // The very next key, typed straight after.
    tap(&mut session, key::A);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(
        !key && !entered,
        "keys were typed until the turn before, and the next reached the window: \
         key={key} entered={entered}"
    );
}

#[test]
fn a_key_let_go_after_a_quiet_while_holds_the_keyboard_back_from_then() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    // A key of the secret goes down just before the prompt is withdrawn.
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    // Nothing happens for 450 ms: the compositor takes no turn. Then the
    // key is let go, and a turn is taken.
    session.now += Duration::from_millis(450);
    key_going(&mut session, key::A, false);
    session.step();
    assert_eq!(keyed(&mut session, &mut app), (false, false));
    // 60 ms after the key was let go, not half a second.
    session.advance(Duration::from_millis(60));
    let (_, entered) = keyed(&mut session, &mut app);
    assert!(!entered, "handed back 60 ms after the last key, not 500 ms");
}

#[test]
fn a_key_held_down_while_the_keyboard_is_held_back_leaves_nothing_due_in_the_past() {
    let (mut session, _app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    // Held for two seconds more.
    session.advance(Duration::from_secs(2));
    let due = session.compositor().deadline();
    assert!(
        due.is_none_or(|due| due > session.now),
        "the deadline is not after now while a key is held: {due:?} vs {:?}",
        session.now
    );
}

/// The evdev code of A, as a client is told it.
const A: u32 = key::A.raw() - 8;

#[test]
fn a_key_down_as_a_prompt_is_withdrawn_is_not_said_to_be_held_to_the_window_after() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    // A key of the secret goes down in the prompt, and is still down as
    // what asked gives up.
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    // It is let go while the keyboard is held back.
    key_going(&mut session, key::A, false);
    session.step();
    assert_eq!(keyed(&mut session, &mut app), (false, false), "held back");
    session.advance(Duration::from_millis(500));
    session.roundtrip(&mut app);
    let told = app.take_events();
    assert!(
        told.contains(&Event::KeyboardEnter),
        "handed back: {told:?}"
    );
    assert!(
        app.state
            .held_on_enter
            .iter()
            .all(|held| !held.contains(&A)),
        "the window is told the secret's key is held: {:?}",
        app.state.held_on_enter
    );
    // Nor is a program that has the keyboard later.
    session.advance(Duration::from_secs(30));
    let mut other = session.connect_plain();
    session.open(&mut other, "other", (200, 100), GREEN);
    session.roundtrip(&mut other);
    assert!(!other.state.held_on_enter.is_empty(), "it has the keyboard");
    assert!(
        other
            .state
            .held_on_enter
            .iter()
            .all(|held| !held.contains(&A)),
        "a program that had the keyboard 30 s later is told the key too: {:?}",
        other.state.held_on_enter
    );
}

#[test]
fn the_last_key_of_a_secret_still_down_at_enter_reaches_nothing_after() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    // Rolled over: the last character is still down as Enter goes down,
    // and the prompt goes at once, as a passphrase's does.
    key_going(&mut session, key::A, true);
    key_going(&mut session, key::RETURN, true);
    session.step();
    answered(&mut session, asking);
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "nothing has the keyboard while a key of the secret is down"
    );
    // Both let go: the window has it at once, answered, and is told of
    // neither.
    key_going(&mut session, key::A, false);
    key_going(&mut session, key::RETURN, false);
    session.step();
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    assert!(
        app.state.held_on_enter.iter().all(Vec::is_empty),
        "the window is told the last key of the secret: {:?}",
        app.state.held_on_enter
    );
}

#[test]
fn a_key_let_go_while_the_keyboard_is_held_back_reaches_no_input_method() {
    let (mut session, _app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    // An input method takes the keyboard meanwhile.
    let mut typist = session.connect_as(Roles::INPUT);
    let method = typist.input_method();
    session.roundtrip(&mut typist);
    let _grab = typist.grab_keyboard(&method);
    session.roundtrip(&mut typist);
    typist.take_events();
    key_going(&mut session, key::A, false);
    session.step();
    session.roundtrip(&mut typist);
    let seen = typist.take_events();
    assert!(
        !seen
            .iter()
            .any(|event| matches!(event, Event::GrabbedKey { .. })),
        "{seen:?}"
    );
}

#[test]
fn switching_virtual_terminal_still_works_while_the_keyboard_is_held_back() {
    let (mut session, _app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    answered(&mut session, asking);
    for (code, pressed) in [
        (key::CONTROL, true),
        (key::ALT, true),
        (key::F2, true),
        (key::F2, false),
        (key::ALT, false),
        (key::CONTROL, false),
    ] {
        key_going(&mut session, code, pressed);
    }
    assert_eq!(session.compositor_mut().take_terminal_switch(), Some(2));
}

#[test]
fn an_answer_counts_for_the_prompt_it_was_given_to_and_not_the_next() {
    let (mut session, mut app) = busy();
    let first = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    // The next request's prompt is put up in the turn the first goes.
    let (mut asker, surface, role) = first;
    role.destroy();
    surface.destroy();
    let second = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut asker);
    session.step();
    // Nothing is typed into the second, which is withdrawn half a second on.
    session.advance(Duration::from_millis(500));
    answered(&mut session, second);
    tap(&mut session, key::A);
    let (key, entered) = keyed(&mut session, &mut app);
    assert!(
        !key && !entered,
        "the second prompt, never answered, handed the keyboard back at once: \
         key={key} entered={entered}"
    );
}

#[test]
fn a_press_of_the_pointer_with_a_key_of_the_secret_still_down_does_not_say_it_is_held() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    // A key of the secret is down as the prompt is withdrawn, and the
    // pointer is pressed, as a click gives the keyboard back at once.
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    click(&mut session);
    session.step();
    session.roundtrip(&mut app);
    assert!(
        app.state
            .held_on_enter
            .iter()
            .all(|held| !held.contains(&A)),
        "a click handed the keyboard back with the secret's key said to be held: {:?}",
        app.state.held_on_enter
    );
    // Let go, the window has the keyboard at once, the press having ended
    // the half second, and is told of no key.
    key_going(&mut session, key::A, false);
    session.step();
    let (key, entered) = keyed(&mut session, &mut app);
    assert_eq!((key, entered), (false, true));
    assert!(app.state.held_on_enter.iter().all(Vec::is_empty));
}

#[test]
fn a_prompt_put_up_in_place_of_another_is_not_told_of_a_key_typed_into_that_one() {
    let (mut session, _app) = busy();
    let (mut first, surface, role) = ask(&mut session, Roles::ASK);
    // A key of the first's secret is down as the next is put up in its
    // place, in the same turn.
    key_going(&mut session, key::A, true);
    session.step();
    role.destroy();
    surface.destroy();
    let (mut second, _surface, _role) = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut first);
    session.step();
    session.roundtrip(&mut second);
    second.state.held_on_enter.clear();
    second.take_events();
    key_going(&mut session, key::A, false);
    session.step();
    session.roundtrip(&mut second);
    let told = second.take_events();
    assert!(
        !told.iter().any(|event| matches!(event, Event::Key { .. })),
        "the first's key let go reached the second: {told:?}"
    );
    assert!(
        told.contains(&Event::KeyboardEnter),
        "it has the keyboard: {told:?}"
    );
    assert!(
        second.state.held_on_enter.iter().all(Vec::is_empty),
        "the second is told the first's key is held: {:?}",
        second.state.held_on_enter
    );
}

#[test]
fn a_prompt_put_up_in_place_of_another_and_gone_before_the_keys_are_up_still_holds_half_a_second() {
    let (mut session, mut app) = busy();
    let first = ask(&mut session, Roles::ASK);
    // A key of the secret is down as what asked gives up, and another
    // prompt is put up in its place; it goes too, before the key is up and
    // so before it has had the keyboard (#354).
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, first);
    let second = ask(&mut session, Roles::ASK);
    session.step();
    answered(&mut session, second);
    session.roundtrip(&mut app);
    app.take_events();
    key_going(&mut session, key::A, false);
    session.step();
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "handed back at the last key up"
    );
    session.advance(Duration::from_millis(499));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not yet");
    session.advance(Duration::from_millis(1));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
    tap(&mut session, key::A);
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn keys_held_down_five_seconds_after_a_prompt_are_let_go_and_the_keyboard_handed_back() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    session.roundtrip(&mut app);
    app.take_events();
    app.state.held_on_enter.clear();
    // Something lies on the key.
    session.advance(Duration::from_millis(4999));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not yet");
    assert_eq!(
        session.compositor().deadline(),
        Some(session.now + Duration::from_millis(1)),
        "it wakes to let it go"
    );
    session.advance(Duration::from_millis(1));
    assert_eq!(keyed(&mut session, &mut app), (false, true), "handed back");
    assert!(
        app.state.held_on_enter.iter().all(Vec::is_empty),
        "told the key is held: {:?}",
        app.state.held_on_enter
    );
    // It repeats, as a nested backend may say it does, and is let go at
    // last: nothing is told of either, so no key is left down in the
    // window; typed again, it is the window's.
    key_going(&mut session, key::A, true);
    session.step();
    assert_eq!(keyed(&mut session, &mut app), (false, false), "its repeat");
    key_going(&mut session, key::A, false);
    session.step();
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "its going up"
    );
    tap(&mut session, key::A);
    assert!(keyed(&mut session, &mut app).0);
}

#[test]
fn a_key_repeating_while_held_down_does_not_put_off_letting_it_go_but_another_key_does() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    session.roundtrip(&mut app);
    app.take_events();
    // The key repeats, as a nested backend may say it does, every quarter
    // of a second: it is the same key down, and changes nothing.
    for _ in 0..19 {
        session.advance(Duration::from_millis(250));
        key_going(&mut session, key::A, true);
        session.step();
    }
    session.advance(Duration::from_millis(249));
    assert_eq!(keyed(&mut session, &mut app), (false, false), "not yet");
    session.advance(Duration::from_millis(1));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, true),
        "handed back five seconds after the hold began, repeats or not"
    );

    // Another key going down is a change, and counts from then.
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    key_going(&mut session, key::A, true);
    session.step();
    answered(&mut session, asking);
    session.advance(Duration::from_secs(2));
    key_going(&mut session, key::X, true);
    session.step();
    session.advance(Duration::from_millis(4999));
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "from the new key"
    );
    session.advance(Duration::from_millis(1));
    assert_eq!(keyed(&mut session, &mut app), (false, true));
}

#[test]
fn shift_held_at_the_lock_screen_is_not_let_go_of_for_a_prompt_withdrawn_under_it() {
    let (mut session, _app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    tap(&mut session, key::A);
    let (mut locker, _lock, _surface) = crate::lock::lock(&mut session);
    // The prompt is withdrawn behind the lock; Shift goes down at the lock
    // screen and is held, as one may be while thinking of a password.
    answered(&mut session, asking);
    key_going(&mut session, key::SHIFT, true);
    session.step();
    session.advance(Duration::from_secs(5));
    let due = session.compositor().deadline();
    assert!(
        due.is_none_or(|due| due > session.now),
        "nothing is due in the past while the lock screen has the keyboard: {due:?}"
    );
    session.roundtrip(&mut locker);
    locker.take_events();
    locker.state.chords.clear();
    // Shift still down, a letter is typed: a capital.
    key_going(&mut session, key::A, true);
    key_going(&mut session, key::A, false);
    session.roundtrip(&mut locker);
    let capital = locker
        .state
        .chords
        .iter()
        .any(|(code, pressed, held)| *code == A && *pressed && held & 1 != 0);
    assert!(
        capital,
        "Shift, held at the lock screen, was let go of for it, and the letter came without it"
    );
}

#[test]
fn shift_held_in_a_prompt_as_the_session_locks_over_it_is_not_let_go_of_at_the_lock_screen() {
    let (mut session, _app) = busy();
    let _asking = ask(&mut session, Roles::ASK);
    // Shift goes down in the prompt, and is still held as the session
    // locks over it: the keys are the lock screen's from then on.
    key_going(&mut session, key::SHIFT, true);
    session.step();
    let (mut locker, _lock, _surface) = crate::lock::lock(&mut session);
    session.advance(Duration::from_secs(5));
    let due = session.compositor().deadline();
    assert!(
        due.is_none_or(|due| due > session.now),
        "nothing is due in the past while the lock screen has the keyboard: {due:?}"
    );
    session.roundtrip(&mut locker);
    locker.take_events();
    locker.state.chords.clear();
    key_going(&mut session, key::A, true);
    key_going(&mut session, key::A, false);
    session.roundtrip(&mut locker);
    let capital = locker
        .state
        .chords
        .iter()
        .any(|(code, pressed, held)| *code == A && *pressed && held & 1 != 0);
    assert!(
        capital,
        "Shift, held as the session locked, was let go of, and the letter came without it"
    );
}

#[test]
fn the_last_key_up_and_another_down_in_the_same_turn_reach_the_window() {
    let (mut session, mut app) = busy();
    let asking = ask(&mut session, Roles::ASK);
    // Answered with a key of the secret still down: the keyboard is held
    // back until every key is up.
    key_going(&mut session, key::A, true);
    key_going(&mut session, key::RETURN, true);
    session.step();
    answered(&mut session, asking);
    session.roundtrip(&mut app);
    app.take_events();
    // The last up, and the next key down, before the compositor takes a
    // turn.
    key_going(&mut session, key::A, false);
    key_going(&mut session, key::RETURN, false);
    tap(&mut session, key::T);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "the next key went nowhere, the keyboard given back only at the next turn"
    );
}

/// A prompt put up on a second screen, which is plugged in, the pointer
/// left on the first; the screen.
fn asked_on_a_second_screen(session: &mut Session) -> (Asking, smithay::output::Output) {
    let second = session.add_output((WIDTH, HEIGHT));
    session.step();
    let area = session.compositor().area_of(&second);
    let there = Input::Motion {
        x: f64::from(area.loc.x + 50),
        y: f64::from(area.loc.y + 50),
    };
    session.compositor_mut().input(there, 0);
    let asking = ask(session, Roles::ASK);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    (asking, second)
}

#[test]
fn a_key_after_the_screen_of_a_prompt_is_unplugged_before_a_turn_reaches_nothing() {
    let (mut session, mut app) = busy();
    let (_asking, second) = asked_on_a_second_screen(&mut session);
    // Some of a secret is typed into it.
    tap(&mut session, key::A);
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    // Its screen is unplugged, and keys come before the compositor takes
    // its turn, as libinput may hand them in the same pass of the loop.
    session.compositor_mut().remove_output(&second);
    key_going(&mut session, key::SUPER, true);
    tap(&mut session, key::TWO);
    key_going(&mut session, key::SUPER, false);
    assert_eq!(
        session.compositor().desktop().active_workspace(),
        0,
        "BOUND: the rest of the secret was taken for a binding"
    );
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "TYPED: the rest of the secret reached the window"
    );
}

#[test]
fn a_key_after_the_screen_of_a_prompt_answered_is_unplugged_reaches_the_window_at_once() {
    let (mut session, mut app) = busy();
    let (_asking, second) = asked_on_a_second_screen(&mut session);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    // Answered; its screen is unplugged, and a key comes before a turn.
    session.compositor_mut().remove_output(&second);
    tap(&mut session, key::T);
    assert_eq!(
        keyed(&mut session, &mut app),
        (true, true),
        "LOST: the key went to the prompt gone"
    );
}

#[test]
fn a_key_after_the_screen_of_a_prompt_typed_into_is_unplugged_reaches_no_other_prompt_up() {
    let (mut session, mut app) = busy();
    // A prompt typed into on a second screen, and another up on a third:
    // the first is the one that has the keyboard.
    let (typed_into, second) = asked_on_a_second_screen(&mut session);
    let third = session.add_output((WIDTH, HEIGHT));
    session.step();
    let area = session.compositor().area_of(&third);
    let there = Input::Motion {
        x: f64::from(area.loc.x + 50),
        y: f64::from(area.loc.y + 50),
    };
    session.compositor_mut().input(there, 0);
    let (mut other, _surface, _role) = ask(&mut session, Roles::ASK);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    tap(&mut session, key::A);
    session.step();
    session.roundtrip(&mut other);
    other.take_events();
    other.state.held_on_enter.clear();
    session.roundtrip(&mut app);
    app.take_events();
    // The screen of the one typed into is unplugged, and the rest of the
    // secret comes before the compositor takes its turn.
    session.compositor_mut().remove_output(&second);
    tap(&mut session, key::A);
    tap(&mut session, key::RETURN);
    assert_eq!(
        keyed(&mut session, &mut other),
        (false, false),
        "TYPED: the rest of the secret went to the other prompt"
    );
    assert_eq!(
        keyed(&mut session, &mut app),
        (false, false),
        "nor the window"
    );
    // Half a second on with no key, the other prompt has the keyboard,
    // told of no key held.
    session.advance(Duration::from_millis(500));
    assert_eq!(keyed(&mut session, &mut other), (false, true));
    assert!(other.state.held_on_enter.iter().all(Vec::is_empty));
    drop(typed_into);
}

#[test]
fn a_prompt_put_up_in_place_of_one_typed_into_beside_another_since_gone_has_the_keyboard() {
    let (mut session, _app) = busy();
    // A prompt typed into, while another is up on a second screen.
    let (mut first, surface, role) = ask(&mut session, Roles::ASK);
    let ((mut other, other_surface, other_role), _second) = asked_on_a_second_screen(&mut session);
    tap(&mut session, key::A);
    session.step();
    // The other goes, then the first is put up again in its own place,
    // every key up.
    other_role.destroy();
    other_surface.destroy();
    session.roundtrip(&mut other);
    session.step();
    role.destroy();
    surface.destroy();
    let (mut again, _surface, _role) = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut first);
    session.step();
    session.roundtrip(&mut again);
    again.take_events();
    tap(&mut session, key::A);
    session.step();
    assert_eq!(
        keyed(&mut session, &mut again),
        (true, false),
        "the prompt put up in its place had to wait"
    );
}

#[test]
fn a_prompt_put_up_in_place_of_another_as_a_second_closes_in_the_same_step_has_the_keyboard() {
    let (mut session, _app) = busy();
    // A prompt typed into, while another is up on a second screen.
    let (mut first, surface, role) = ask(&mut session, Roles::ASK);
    let ((mut other, other_surface, other_role), _second) = asked_on_a_second_screen(&mut session);
    tap(&mut session, key::A);
    session.step();
    // The other closes in the same step as the first is replaced by a new prompt (#333).
    other_role.destroy();
    other_surface.destroy();
    role.destroy();
    surface.destroy();
    let (mut again, _surface, _role) = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut other);
    session.roundtrip(&mut first);
    session.step();
    session.roundtrip(&mut again);
    again.take_events();
    tap(&mut session, key::A);
    session.step();
    assert_eq!(
        keyed(&mut session, &mut again),
        (true, false),
        "the replacement prompt had to wait though the bystander closed with the first"
    );
}

#[test]
fn a_prompt_put_up_in_place_of_another_while_a_third_stays_up_has_the_keyboard() {
    let (mut session, _app) = busy();
    // A prompt typed into, while another is up on a second screen.
    let (mut first, surface, role) = ask(&mut session, Roles::ASK);
    let ((_other, _other_surface, _other_role), _second) = asked_on_a_second_screen(&mut session);
    tap(&mut session, key::A);
    session.step();
    // The first is replaced by a new prompt while the bystander stays up (#333).
    role.destroy();
    surface.destroy();
    let (mut again, _surface, _role) = ask(&mut session, Roles::ASK);
    session.roundtrip(&mut first);
    session.step();
    session.roundtrip(&mut again);
    again.take_events();
    tap(&mut session, key::A);
    session.step();
    assert_eq!(
        keyed(&mut session, &mut again),
        (true, false),
        "the replacement prompt had to wait though it was not up when the first was typed into"
    );
}
