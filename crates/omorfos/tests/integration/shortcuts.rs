//! The card of the keys that matter (ADR 120): "About"'s card with the
//! keys in it, as they are bound, painted again as they change; put away
//! as "About" is, and in its place, or it in this one's, when asked for.

use omorfos::Input;
use omorfos_config::Action;

use crate::common::{HEIGHT, Session, WIDTH, key};
use crate::windows::BACKGROUND;

/// What the card is drawn on with neither blur nor shadow: the surface
/// at 84% over the background, as "About"'s.
const BARE: u32 = 0xff13_1a35;

/// Where it has nothing drawn on it but its ground: a little inside its
/// left edge, near its top, inside its border and padding of 21 units,
/// its top being lower on the screen the shorter it is.
const GROUND: (i32, i32) = (12 + 4, HEIGHT / 2);

/// The theme that takes the card's blur and shadow away, for its ground
/// to be one colour.
const BARE_THEME: (&str, &str) = (
    "theme.css",
    "dialog.about { backdrop-filter: none; box-shadow: none; }\n",
);

fn session(more: &[(&str, &str)]) -> Session {
    let mut files = vec![BARE_THEME];
    files.extend_from_slice(more);
    Session::with_config(&files)
}

fn keys(session: &mut Session) {
    session.compositor_mut().perform(&Action::ShowKeys);
    session.settle();
}

fn tap(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.settle();
}

/// Each row of the screen, from the top.
fn seen(session: &mut Session) -> Vec<Vec<u32>> {
    let screen = session.draw();
    let row = |y| (0..WIDTH).map(|x| screen.at(x, y)).collect();
    (0..HEIGHT).map(row).collect()
}

/// The pixel of `rows` at [`GROUND`].
fn ground(rows: &[Vec<u32>]) -> u32 {
    rows[GROUND.1.unsigned_abs() as usize][GROUND.0.unsigned_abs() as usize]
}

/// The rows of the screen with something drawn on the card's ground, down
/// its middle: its words.
fn inked(rows: &[Vec<u32>]) -> usize {
    let (left, right): (i32, i32) = (12 + 21, WIDTH - 12 - 21);
    let inside = |row: &&Vec<u32>| {
        let inside = left.unsigned_abs() as usize..right.unsigned_abs() as usize;
        row[GROUND.0.unsigned_abs() as usize] == BARE && row[inside].iter().any(|x| *x != BARE)
    };
    rows.iter().filter(inside).count()
}

#[test]
fn the_keys_are_shown_in_the_middle_and_escape_puts_them_away() {
    let mut session = session(&[]);
    assert_eq!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND);
    keys(&mut session);
    let rows = seen(&mut session);
    assert_eq!(ground(&rows), BARE, "its ground");
    // A heading, four of a group, and some twenty keys, each some rows of
    // ink.
    let inked = inked(&rows);
    assert!(inked > 200, "{inked}");
    tap(&mut session, key::ESCAPE);
    assert_eq!(
        session.draw().at(GROUND.0, GROUND.1),
        BACKGROUND,
        "put away"
    );
}

#[test]
fn the_keys_asked_for_again_go() {
    let mut session = session(&[]);
    keys(&mut session);
    keys(&mut session);
    assert_eq!(session.draw().at(GROUND.0, GROUND.1), BACKGROUND);
}

#[test]
fn the_keys_and_about_take_each_others_place() {
    let mut session = session(&[]);
    keys(&mut session);
    let shown = seen(&mut session);
    session.compositor_mut().perform(&Action::About);
    session.settle();
    let about = seen(&mut session);
    assert_ne!(about, shown, "about in its place");
    assert_eq!(ground(&about), BARE, "shown");
    keys(&mut session);
    assert_eq!(seen(&mut session), shown, "and the keys again in about's");
}

#[test]
fn only_what_is_bound_is_shown_and_it_follows_the_bindings_while_shown() {
    // Two of the keys that matter, and nothing else bound.
    let two = "defaults: false\nbindings:\n  \
               - { keys: Super+Return, action: { open: terminal } }\n  \
               - { keys: Super+l, action: lock }\n";
    let mut session = session(&[("keys.yaml", two)]);
    keys(&mut session);
    let few = inked(&seen(&mut session));
    assert!(few > 0, "the two");
    // Every key built in.
    session.write_config("keys.yaml", "bindings: []\n");
    session.compositor_mut().reload_config();
    session.settle();
    let many = inked(&seen(&mut session));
    assert!(many > few * 2, "{few} rows of ink, then {many}");
}

#[test]
fn in_the_ordinary_way_copying_with_super_is_not_said() {
    // In the ordinary way Super with C reaches the program as it is (ADR
    // 78), as it does with Super as Ctrl turned off: the card is the same.
    let ordinary = ("keys.yaml", "defaults: ordinary\n");
    let mut session = session(&[ordinary]);
    keys(&mut session);
    let said = inked(&seen(&mut session));
    let off = ("config.yaml", "keyboard: { super_as_ctrl: false }\n");
    let mut without = self::session(&[ordinary, off]);
    keys(&mut without);
    assert_eq!(said, inked(&seen(&mut without)));
}

/// How many pixels of `rows` are `colour`.
fn counted(rows: &[Vec<u32>], colour: u32) -> usize {
    rows.iter()
        .flatten()
        .filter(|pixel| **pixel == colour)
        .count()
}

/// Keys named in words, and Super kept from being Ctrl, so that nothing is
/// said of copying.
const WORDS: &str = "keyboard: { super_as_ctrl: false }\nappearance: { key_names: words }\n";

#[test]
fn each_key_is_drawn_as_a_key_in_a_box_the_theme_gives_its_own_look() {
    const RED: u32 = 0xffff_0000;
    const GREEN: u32 = 0xff00_ff00;
    let mut plain = session(&[]);
    keys(&mut plain);
    let seen = seen(&mut plain);
    assert_eq!(counted(&seen, RED) + counted(&seen, GREEN), 0);
    // Each key's box is the theme's `dialog.about > kbd`, and so is the
    // colour its sign or its name is drawn in.
    let theme = format!(
        "{}dialog.about > kbd {{ background: #ff0000; color: #00ff00; }}\n",
        BARE_THEME.1
    );
    let mut themed = Session::with_config(&[("theme.css", &theme)]);
    keys(&mut themed);
    let seen = self::seen(&mut themed);
    assert!(counted(&seen, RED) > 1000, "the boxes");
    assert!(counted(&seen, GREEN) > 100, "and what is on them");
    // With one key bound that is all signs, Super and Up, and nothing said
    // of copying, what is on the keys is signs alone.
    let signed_config = [
        ("theme.css", theme.as_str()),
        (
            "keys.yaml",
            "defaults: false\nbindings:\n  - { keys: Super+Up, action: maximize }\n",
        ),
        ("config.yaml", "keyboard: { super_as_ctrl: false }\n"),
    ];
    let mut signed = Session::with_config(&signed_config);
    keys(&mut signed);
    let seen = self::seen(&mut signed);
    assert!(counted(&seen, RED) > 100, "two boxes");
    assert!(counted(&seen, GREEN) > 20, "each with its sign");
    // Where words are asked for, the same keys are named, "Super" and "Up",
    // each in a box wider than its sign's (#272).
    let named = [signed_config[0], signed_config[1], ("config.yaml", WORDS)];
    let mut named = Session::with_config(&named);
    keys(&mut named);
    let boxes = (counted(&seen, RED), counted(&self::seen(&mut named), RED));
    assert!(boxes.1 > boxes.0 * 5 / 4, "{boxes:?}");
    // And so does the card shown as the configuration asks for words.
    signed.write_config("config.yaml", WORDS);
    signed.compositor_mut().reload_config();
    signed.settle();
    assert_eq!(counted(&self::seen(&mut signed), RED), boxes.1);
}

#[test]
fn the_keys_are_not_shown_on_a_locked_session() {
    let mut session = session(&[]);
    let (_locker, _lock, _surface) = crate::lock::lock(&mut session);
    keys(&mut session);
    assert_ne!(session.draw().at(GROUND.0, GROUND.1), BARE);
}

#[test]
fn the_keys_on_a_screen_too_short_for_them_scroll() {
    let mut session = session(&[("config.yaml", "output: { scale: 2 }\n")]);
    keys(&mut session);
    let top = seen(&mut session);
    let input = Input::Scroll {
        horizontal: 0.0,
        vertical: 100_000.0,
    };
    session.compositor_mut().input(input, 0);
    session.settle();
    assert_ne!(seen(&mut session), top, "what it lists moves up");
}

#[test]
fn enter_on_the_keys_copies_nothing() {
    let mut session = session(&[]);
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (100, 50), crate::windows::GREEN);
    keys(&mut session);
    tap(&mut session, key::RETURN);
    assert_eq!(ground(&seen(&mut session)), BARE, "still shown");
    session.roundtrip(&mut client);
    let text = crate::about::pasted(&mut session, &mut client);
    assert_eq!(text, "", "what About would have copied is not");
    drop(window);
}
