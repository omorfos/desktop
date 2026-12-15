//! Moving and resizing frames with the pointer, and dragging tabs.

use omorfos::Input;
use omorfos_core::geometry::{Point, Rect, Size};
use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge;

use crate::common::{Client, Event, Session, key};
use crate::windows::{BACKGROUND, BLUE, RED, shaded};

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
pub(crate) const MIDDLE: u32 = 0x112;
/// The built-in theme's `--surface`, `window`'s `background`.
const SURFACE: u32 = 0xff14_1c38;

fn rect(x: i32, y: i32, width: u32, height: u32) -> Rect {
    Rect::new(Point::new(x, y), Size::new(width, height))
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

fn press(session: &mut Session, button: u32) {
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: true,
        },
        0,
    );
}

fn release(session: &mut Session, button: u32) {
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: false,
        },
        0,
    );
}

/// Presses `button` at `from`, moves to `to` and lets go.
pub(crate) fn drag(session: &mut Session, button: u32, from: (i32, i32), to: (i32, i32)) {
    move_to(session, from.0, from.1);
    press(session, button);
    move_to(session, to.0, to.1);
    release(session, button);
    session.step();
}

/// The geometry of each frame on screen, bottom to top.
fn frames(session: &Session) -> Vec<Rect> {
    session
        .compositor()
        .desktop()
        .frames()
        .map(|frame| frame.geometry)
        .collect()
}

fn tab_counts(session: &Session) -> Vec<usize> {
    session
        .compositor()
        .desktop()
        .frames()
        .map(|frame| frame.tabs.len())
        .collect()
}

fn shown_app(session: &Session) -> String {
    let desktop = session.compositor().desktop();
    desktop
        .frames()
        .last()
        .map(|frame| frame.window().app_id.clone())
        .unwrap_or_default()
}

/// A decorated 200 by 100 window: a 202 by 149 frame at the corner.
fn decorated(session: &mut Session, client: &mut Client, app_id: &str) {
    session.open_decorated(client, app_id, (200, 100), RED);
}

fn buttons(events: &[Event]) -> usize {
    events
        .iter()
        .filter(|event| matches!(event, Event::PointerButton { .. }))
        .count()
}

#[test]
fn dragging_the_titlebar_moves_the_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    client.take_events();

    drag(&mut session, LEFT, (100, 10), (200, 110));
    session.roundtrip(&mut client);

    assert_eq!(frames(&session), [rect(100, 100, 202, 149)]);
    assert_eq!(
        session.draw().at(101, 150),
        RED,
        "the window moved with its frame"
    );
    assert_eq!(
        buttons(&client.take_events()),
        0,
        "the window saw none of it"
    );
}

#[test]
fn dragging_a_border_resizes_the_frame_and_the_window_is_told() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    client.take_events();

    drag(&mut session, LEFT, (201, 60), (301, 60));
    session.roundtrip(&mut client);

    assert_eq!(frames(&session), [rect(0, 0, 302, 149)]);
    assert_eq!(client.last_configure().0, (300, 100));
}

#[test]
fn a_reply_in_whole_cells_keeps_the_edges_opposite_the_drag_until_the_window_resizes_itself() {
    for (grab, origin, answer) in [
        ((100, 180), (145, 100), (155, 100)),
        ((190, 98), (100, 145), (100, 155)),
        ((100, 98), (145, 145), (155, 155)),
    ] {
        let mut session = Session::new();
        let mut client = session.connect();
        let window = session.open_decorated(&mut client, "terminal", (200, 100), RED);
        drag(&mut session, LEFT, (100, 10), (200, 110));
        session.roundtrip(&mut client);
        move_to(&mut session, grab.0, grab.1);
        press(&mut session, LEFT);
        move_to(&mut session, grab.0 + 45, grab.1 + 45);
        session.step();
        release(&mut session, LEFT);
        session.roundtrip(&mut client);
        assert_eq!(frames(&session)[0].origin, Point::new(origin.0, origin.1));
        let (w, h) = client.last_configure().0;
        client.fill(&window.surface, (w - 10, h - 10), BLUE);
        session.roundtrip(&mut client);
        let after = frames(&session)[0];
        assert_eq!(after.origin, Point::new(answer.0, answer.1));
        assert_eq!(
            after.size,
            Size::new((w - 8).cast_unsigned(), (h + 39).cast_unsigned())
        );
        session.roundtrip(&mut client);
        client.fill(&window.surface, (100, 50), RED);
        session.roundtrip(&mut client);
        assert_eq!(frames(&session), [rect(answer.0, answer.1, 102, 99)]);
    }
}

#[test]
fn a_new_grab_does_not_change_which_edges_the_last_resize_keeps_still() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "terminal", (200, 100), RED);
    drag(&mut session, LEFT, (100, 10), (200, 110));
    session.roundtrip(&mut client);
    move_to(&mut session, 100, 180);
    press(&mut session, LEFT);
    move_to(&mut session, 120, 180);
    session.step();
    release(&mut session, LEFT);
    session.roundtrip(&mut client);
    assert_eq!(client.last_configure().0, (180, 100));
    move_to(&mut session, 190, 98);
    press(&mut session, LEFT);
    session.step();
    move_to(&mut session, 195, 98);
    session.step();
    client.fill(&window.surface, (178, 98), BLUE);
    session.roundtrip(&mut client);
    assert_eq!(frames(&session), [rect(122, 100, 180, 147)]);
}

#[test]
fn a_corner_released_in_the_same_turn_as_it_moved_keeps_the_opposite_corner() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "terminal", (200, 100), RED);
    drag(&mut session, LEFT, (100, 10), (200, 110));
    session.roundtrip(&mut client);
    drag(&mut session, LEFT, (100, 98), (17, 15));
    session.roundtrip(&mut client);
    assert_eq!(client.last_configure().0, (283, 183));
    client.fill(&window.surface, (278, 178), BLUE);
    session.roundtrip(&mut client);
    assert_eq!(frames(&session), [rect(22, 22, 280, 227)]);
}

#[test]
fn after_a_corner_drag_the_pointer_reaches_only_the_picture_where_it_is_drawn() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "terminal", (200, 100), RED);
    drag(&mut session, LEFT, (100, 10), (200, 110));
    session.roundtrip(&mut client);
    session.advance(std::time::Duration::from_secs(1));
    move_to(&mut session, 100, 98);
    press(&mut session, LEFT);
    move_to(&mut session, 50, 48);
    session.step();
    release(&mut session, LEFT);
    session.roundtrip(&mut client);
    client.take_events();
    move_to(&mut session, 80, 125);
    session.roundtrip(&mut client);
    assert_eq!(session.draw().at(80, 125), SURFACE);
    assert!(
        !client
            .take_events()
            .iter()
            .any(|event| matches!(event, Event::PointerEnter { .. }))
    );
    move_to(&mut session, 280, 220);
    press(&mut session, LEFT);
    release(&mut session, LEFT);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events.contains(&Event::PointerEnter { x: 179.0, y: 72.0 }),
        "{events:?}"
    );
    assert_eq!(buttons(&events), 2);
}

#[test]
fn a_window_dragged_larger_by_its_edge_is_drawn_as_it_was_until_it_draws_and_then_at_once() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (200, 100), RED);
    session.advance(std::time::Duration::from_secs(1));

    // Held, the frame follows the pointer and the picture stays the size
    // it was drawn, rather than being stretched across the frame.
    move_to(&mut session, 201, 60);
    press(&mut session, LEFT);
    move_to(&mut session, 301, 60);
    session.step();
    assert_eq!(frames(&session), [rect(0, 0, 302, 149)]);
    let picture = session.draw();
    assert_eq!(picture.at(150, 60), RED, "where it was drawn");
    assert_eq!(
        picture.at(250, 60),
        SURFACE,
        "not stretched across the frame, which is filled round it"
    );
    let outside = picture.at(301, 148);
    assert!(shaded(outside, BACKGROUND), "outside it: {outside:#x}");

    // Let go before its program has drawn, it is not stretched either.
    release(&mut session, LEFT);
    session.step();
    assert_eq!(session.draw().at(250, 60), SURFACE, "let go");

    // Drawn, its new picture is there at once, with nothing fading over it.
    session.roundtrip(&mut client);
    let size = client.last_configure().0;
    assert_eq!(size, (300, 100));
    client.fill(&window.surface, size, BLUE);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let picture = session.draw();
    assert_eq!((picture.at(150, 60), picture.at(250, 60)), (BLUE, BLUE));
    assert_eq!(picture.at(295, 142), BLUE, "down to its rounded corner");
}

#[test]
fn a_see_through_window_dragged_by_its_left_edge_has_its_blur_kept_with_its_picture() {
    // A red window 320 across, and over it, from 32 across and down, one
    // that cannot be seen at all and asks for all of it to be blurred.
    let theme = format!(
        "{}window {{ transition: 180ms ease-out; }}\n",
        crate::backdrops::BLURRED
    );
    let mut session = Session::with_config(&[("theme.css", theme.as_str())]);
    session.blurring();
    let mut under = session.connect();
    session.open(&mut under, "red", (320, 400), RED);
    let mut client = session.connect();
    let window = session.open(&mut client, "clear", (300, 200), 0);
    let _effect = client.blur_behind(&window.surface, &[(0, 0, 300, 200)]);
    window.surface.commit();
    session.roundtrip(&mut client);
    session.advance(std::time::Duration::from_secs(1));
    let edge = |picture: &crate::common::Picture| picture.at(316, 100);
    assert_ne!(edge(&session.draw()), RED, "blurred over the red edge");

    // It asks to be resized by its left edge, which is dragged left.
    move_to(&mut session, 33, 100);
    press(&mut session, LEFT);
    session.roundtrip(&mut client);
    window
        .role
        .resize(client.seat(), client.state.serial, ResizeEdge::Left);
    session.roundtrip(&mut client);
    move_to(&mut session, 1, 100);
    session.step();
    assert_eq!(frames(&session)[1], rect(0, 32, 332, 200));
    let picture = session.draw();
    assert_ne!(edge(&picture), RED, "still blurred where its picture is");
    assert_eq!(picture.at(16, 100), RED, "and not where it has not drawn");
    release(&mut session, LEFT);
}

#[test]
fn a_window_dragged_larger_in_a_theme_that_gives_it_no_background_shows_what_is_behind() {
    let theme = (
        "theme.css",
        "window { transition: 180ms ease-out; background: rgba(0, 0, 0, 0); }\n",
    );
    let mut session = Session::with_config(&[theme]);
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    session.advance(std::time::Duration::from_secs(1));

    move_to(&mut session, 201, 60);
    press(&mut session, LEFT);
    move_to(&mut session, 301, 60);
    session.step();
    assert_eq!(frames(&session), [rect(0, 0, 302, 149)]);
    let picture = session.draw();
    assert_eq!(picture.at(150, 60), RED, "where it was drawn");
    let beside = picture.at(250, 60);
    assert!(shaded(beside, BACKGROUND), "what is behind: {beside:#x}");
    release(&mut session, LEFT);
}

#[test]
fn a_window_dragged_larger_by_its_left_edge_is_kept_to_its_right_until_it_draws() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (200, 100), RED);
    drag(&mut session, LEFT, (100, 10), (200, 110));
    session.roundtrip(&mut client);
    assert_eq!(frames(&session), [rect(100, 100, 202, 149)]);
    session.advance(std::time::Duration::from_secs(1));

    // The edge not held stays where it was, and with it the picture.
    move_to(&mut session, 100, 200);
    press(&mut session, LEFT);
    move_to(&mut session, 0, 200);
    session.step();
    assert_eq!(frames(&session), [rect(0, 100, 302, 149)]);
    let picture = session.draw();
    assert_eq!(picture.at(250, 200), RED, "where it was drawn");
    assert_eq!(picture.at(50, 200), SURFACE, "the frame grown round it");

    // Let go before its program has drawn, it stays so.
    release(&mut session, LEFT);
    session.step();
    let picture = session.draw();
    assert_eq!((picture.at(50, 200), picture.at(250, 200)), (SURFACE, RED));

    // Drawn, it fills the frame from its left.
    session.roundtrip(&mut client);
    let size = client.last_configure().0;
    assert_eq!(size, (300, 100));
    client.fill(&window.surface, size, BLUE);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let picture = session.draw();
    assert_eq!((picture.at(50, 200), picture.at(250, 200)), (BLUE, BLUE));
}

#[test]
fn a_window_dragged_larger_by_its_top_edge_is_kept_to_its_bottom_until_it_draws() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (200, 100), RED);
    drag(&mut session, LEFT, (100, 10), (200, 110));
    session.roundtrip(&mut client);
    assert_eq!(frames(&session), [rect(100, 100, 202, 149)]);
    session.advance(std::time::Duration::from_secs(1));

    // Just above the frame, where its top edge is taken.
    move_to(&mut session, 200, 97);
    press(&mut session, LEFT);
    move_to(&mut session, 200, 47);
    session.step();
    assert_eq!(frames(&session), [rect(100, 50, 202, 199)]);
    let picture = session.draw();
    assert_eq!(picture.at(200, 200), RED, "where it was drawn");
    assert_eq!(picture.at(200, 120), SURFACE, "the frame grown above it");
    release(&mut session, LEFT);
}

#[test]
fn a_window_resized_by_hand_and_then_maximized_before_it_draws_is_stretched_on_its_way() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    session.advance(std::time::Duration::from_secs(1));
    move_to(&mut session, 201, 60);
    press(&mut session, LEFT);
    move_to(&mut session, 301, 60);
    session.step();
    release(&mut session, LEFT);
    session.step();
    assert_ne!(session.draw().at(250, 60), RED, "drawn as it was");

    // Sent somewhere before its program has drawn, it is eased there as
    // any window is, its picture stretched to fill its frame.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Maximize);
    session.roundtrip(&mut client);
    session.advance(crate::windows::SENT);
    let picture = session.draw();
    assert_eq!((picture.at(250, 60), picture.at(600, 400)), (RED, RED));
}

#[test]
fn a_window_dragged_smaller_by_its_edge_is_cut_to_its_frame_until_it_draws() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    session.advance(std::time::Duration::from_secs(1));

    move_to(&mut session, 201, 60);
    press(&mut session, LEFT);
    move_to(&mut session, 101, 60);
    session.step();
    assert_eq!(frames(&session), [rect(0, 0, 102, 149)]);
    let picture = session.draw();
    assert_eq!(picture.at(50, 60), RED, "where it was drawn");
    assert_eq!(picture.at(150, 60), BACKGROUND, "nothing past its frame");
    release(&mut session, LEFT);
    session.roundtrip(&mut client);
    client.take_events();
    move_to(&mut session, 150, 60);
    press(&mut session, LEFT);
    release(&mut session, LEFT);
    session.roundtrip(&mut client);
    assert_eq!(
        buttons(&client.take_events()),
        0,
        "the cut part takes no clicks"
    );
}

#[test]
fn a_window_with_no_frame_resized_by_its_edge_is_cut_to_it_not_stretched_until_it_draws() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    let window = session.open(&mut client, "own-titlebar", (200, 100), RED);
    session.advance(std::time::Duration::from_secs(1));

    // Its program draws its own edges, and asks to be resized by one.
    move_to(&mut session, 199, 50);
    press(&mut session, LEFT);
    session.roundtrip(&mut client);
    window
        .role
        .resize(client.seat(), client.state.serial, ResizeEdge::Right);
    session.roundtrip(&mut client);
    move_to(&mut session, 99, 50);
    session.step();
    assert_eq!(frames(&session), [rect(0, 0, 100, 100)]);
    let picture = session.draw();
    assert_eq!(picture.at(50, 50), RED, "where it was drawn");
    assert_eq!(picture.at(150, 50), BACKGROUND, "nothing past its size");

    // Larger than it was drawn, still held, it is not stretched either.
    move_to(&mut session, 299, 50);
    session.step();
    assert_eq!(frames(&session), [rect(0, 0, 300, 100)]);
    let picture = session.draw();
    assert_eq!(picture.at(150, 50), RED, "where it was drawn");
    assert_ne!(picture.at(250, 50), RED, "not stretched across its size");
    release(&mut session, LEFT);
}

#[test]
fn a_window_that_draws_its_own_shadow_resized_by_its_edge_is_stretched_shadow_and_all() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    // The window proper is the middle of a larger surface, the rest its
    // shadow, which cut to the window would be lost while it is held.
    let window = client.toplevel("shadowed", "shadowed");
    session.roundtrip(&mut client);
    window.xdg_surface.set_window_geometry(30, 20, 200, 100);
    client.fill(&window.surface, (260, 160), RED);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    session.advance(std::time::Duration::from_secs(1));
    assert_eq!(frames(&session), [rect(0, 0, 200, 100)]);
    assert_eq!(session.draw().at(210, 50), RED, "its shadow");

    move_to(&mut session, 199, 50);
    press(&mut session, LEFT);
    session.roundtrip(&mut client);
    window
        .role
        .resize(client.seat(), client.state.serial, ResizeEdge::Right);
    session.roundtrip(&mut client);
    move_to(&mut session, 299, 50);
    session.step();
    assert_eq!(frames(&session), [rect(0, 0, 300, 100)]);
    let picture = session.draw();
    assert_eq!(picture.at(250, 50), RED, "stretched across the frame");
    assert_eq!(picture.at(310, 50), RED, "its shadow past it");
    release(&mut session, LEFT);
}

#[test]
fn a_frame_can_be_grabbed_just_outside_its_corner() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");

    drag(&mut session, LEFT, (204, 151), (254, 201));

    assert_eq!(frames(&session), [rect(0, 0, 252, 199)]);
}

#[test]
fn a_frame_cannot_be_made_smaller_than_a_small_window() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");

    drag(&mut session, LEFT, (201, 148), (-500, -500));

    assert_eq!(
        frames(&session),
        [rect(0, 0, 66, 81)],
        "a 64 by 32 window plus its frame"
    );
}

#[test]
fn a_frame_cannot_be_dragged_smaller_than_its_window_says_it_can_be() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (400, 300), RED);
    window.role.set_min_size(300, 200);
    window.surface.commit();
    session.roundtrip(&mut client);
    client.take_events();

    // From the bottom right corner to where it would be 100 by 100.
    drag(&mut session, LEFT, (401, 348), (101, 148));
    session.roundtrip(&mut client);

    assert_eq!(client.last_configure().0, (300, 200));
    assert_eq!(frames(&session), [rect(0, 0, 302, 249)], "and its frame");
}

#[test]
fn an_undecorated_window_can_be_made_as_small_as_it_says_and_no_smaller() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "plain", (400, 300), RED);
    window.role.set_min_size(300, 200);
    window.surface.commit();
    session.roundtrip(&mut client);
    client.take_events();

    // By the keyboard, as it has no edge to take hold of.
    perform(&mut session, &omorfos_config::Action::Resize);
    for _ in 0..20 {
        tap(&mut session, key::LEFT, true);
        tap(&mut session, key::UP, true);
    }
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(0, 0, 300, 200)]);
}

#[test]
fn alt_and_the_left_button_move_a_window_from_anywhere_on_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "plain", (200, 100), RED);
    client.take_events();

    session.compositor_mut().input(
        Input::Key {
            code: key::ALT,
            pressed: true,
        },
        0,
    );
    drag(&mut session, LEFT, (100, 50), (300, 250));
    session.compositor_mut().input(
        Input::Key {
            code: key::ALT,
            pressed: false,
        },
        0,
    );
    session.roundtrip(&mut client);

    assert_eq!(frames(&session), [rect(200, 200, 200, 100)]);
    assert_eq!(buttons(&client.take_events()), 0);
}

#[test]
fn alt_and_the_right_button_resize_by_the_nearest_corner() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "plain", (200, 100), RED);
    session.compositor_mut().input(
        Input::Key {
            code: key::ALT,
            pressed: true,
        },
        0,
    );

    drag(&mut session, RIGHT, (150, 80), (250, 130));
    assert_eq!(frames(&session), [rect(0, 0, 300, 150)], "bottom right");

    drag(&mut session, RIGHT, (10, 10), (-90, -40));
    assert_eq!(frames(&session), [rect(-100, -50, 400, 200)], "top left");
}

#[test]
fn a_maximized_frame_stays_put() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (200, 100), RED);
    window.role.set_maximized();
    session.roundtrip(&mut client);
    let maximized = frames(&session);

    drag(&mut session, LEFT, (100, 10), (200, 110));
    drag(&mut session, LEFT, (0, 200), (100, 200));

    assert_eq!(frames(&session), maximized);
    assert!(
        session
            .compositor()
            .desktop()
            .frames()
            .next()
            .unwrap()
            .maximized
    );
}

#[test]
fn a_click_on_a_titlebar_focuses_and_raises_its_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "below");
    decorated(&mut session, &mut client, "above");

    // The lower frame's titlebar shows above and left of the upper frame.
    move_to(&mut session, 100, 10);
    press(&mut session, RIGHT);
    release(&mut session, RIGHT);
    session.step();

    assert_eq!(shown_app(&session), "below");
    assert_eq!(
        frames(&session).len(),
        2,
        "a right click does not start a drag"
    );
}

#[test]
fn a_window_can_ask_to_be_moved_or_resized() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = session.open(&mut client, "own-titlebar", (200, 100), RED);

    // The client starts the move when its own titlebar is pressed.
    move_to(&mut session, 50, 10);
    press(&mut session, LEFT);
    session.roundtrip(&mut client);
    window.role._move(client.seat(), client.state.serial);
    session.roundtrip(&mut client);
    move_to(&mut session, 150, 60);
    release(&mut session, LEFT);
    session.step();
    assert_eq!(frames(&session), [rect(100, 50, 200, 100)]);

    move_to(&mut session, 299, 149);
    press(&mut session, LEFT);
    session.roundtrip(&mut client);
    window
        .role
        .resize(client.seat(), client.state.serial, ResizeEdge::BottomRight);
    session.roundtrip(&mut client);
    move_to(&mut session, 349, 179);
    release(&mut session, LEFT);
    session.step();
    assert_eq!(frames(&session), [rect(100, 50, 250, 130)]);

    move_to(&mut session, 101, 51);
    press(&mut session, LEFT);
    session.roundtrip(&mut client);
    window
        .role
        .resize(client.seat(), client.state.serial, ResizeEdge::TopLeft);
    session.roundtrip(&mut client);
    move_to(&mut session, 91, 41);
    release(&mut session, LEFT);
    session.step();
    assert_eq!(frames(&session), [rect(90, 40, 260, 140)]);
}

#[test]
fn requests_about_a_window_that_is_not_shown_yet_are_ignored() {
    let mut session = Session::new();
    let mut client = session.connect();
    let window = client.toplevel("early", "");
    session.roundtrip(&mut client);

    window.role._move(client.seat(), 0);
    window.role.resize(client.seat(), 0, ResizeEdge::Right);
    window.role.set_maximized();
    session.roundtrip(&mut client);
    move_to(&mut session, 100, 100);

    assert_eq!(frames(&session), []);
}

#[test]
fn a_tab_dropped_on_another_titlebar_joins_that_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "editor");
    session.open_decorated(&mut client, "terminal", (200, 100), BLUE);
    assert_eq!(tab_counts(&session), [1, 1]);

    // Carry the upper frame's tab, at (32, 32) and clear of its buttons,
    // to the lower one's titlebar.
    drag(&mut session, MIDDLE, (150, 40), (100, 10));
    session.roundtrip(&mut client);

    assert_eq!(tab_counts(&session), [2]);
    assert_eq!(shown_app(&session), "terminal", "the dropped tab is shown");
    assert_eq!(
        frames(&session),
        [rect(0, 0, 202, 149)],
        "in the frame it was dropped on"
    );
    assert_eq!(session.draw().at(100, 60), BLUE);
}

#[test]
fn clicking_a_tab_shows_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "editor");
    session.open_decorated(&mut client, "terminal", (200, 100), BLUE);
    drag(&mut session, MIDDLE, (150, 40), (100, 10));
    session.roundtrip(&mut client);

    // Two tabs share what the buttons leave of the 202 pixel titlebar,
    // the 122 at its right: the editor's is the left half of that.
    move_to(&mut session, 100, 10);
    press(&mut session, LEFT);
    release(&mut session, LEFT);
    session.roundtrip(&mut client);

    assert_eq!(shown_app(&session), "editor");
    assert_eq!(session.draw().at(100, 60), RED);
}

#[test]
fn a_tab_dropped_away_from_any_titlebar_gets_its_own_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "editor");
    session.open_decorated(&mut client, "terminal", (200, 100), BLUE);
    drag(&mut session, MIDDLE, (150, 40), (100, 10));
    session.roundtrip(&mut client);
    assert_eq!(tab_counts(&session), [2]);

    // The terminal's tab is the right half of what the buttons leave.
    drag(&mut session, MIDDLE, (170, 10), (500, 400));
    session.roundtrip(&mut client);

    assert_eq!(tab_counts(&session), [1, 1]);
    assert_eq!(shown_app(&session), "terminal");
}

#[test]
fn a_tab_dropped_back_on_its_own_titlebar_stays_where_it_was() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "editor");

    drag(&mut session, MIDDLE, (100, 10), (130, 10));

    assert_eq!(tab_counts(&session), [1]);
    assert_eq!(frames(&session), [rect(0, 0, 202, 149)]);
}

#[test]
fn other_buttons_are_swallowed_while_a_drag_is_in_progress() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    client.take_events();

    move_to(&mut session, 100, 10);
    press(&mut session, LEFT);
    press(&mut session, RIGHT);
    move_to(&mut session, 200, 110);
    release(&mut session, RIGHT);
    session.roundtrip(&mut client);

    assert_eq!(frames(&session), [rect(100, 100, 202, 149)]);
    assert_eq!(buttons(&client.take_events()), 0);

    // The release ended the drag, so further motion moves nothing.
    move_to(&mut session, 400, 400);
    session.step();
    assert_eq!(frames(&session), [rect(100, 100, 202, 149)]);
}

/// Presses and lets go of `code`, as a key alone, or with Shift held.
fn tap(session: &mut Session, code: smithay::input::keyboard::Keycode, shift: bool) {
    let shift_key = smithay::input::keyboard::Keycode::new(50);
    let mut keys = vec![(code, true), (code, false)];
    if shift {
        keys.insert(0, (shift_key, true));
        keys.push((shift_key, false));
    }
    for (code, pressed) in keys {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
}

fn perform(session: &mut Session, action: &omorfos_config::Action) {
    session.compositor_mut().perform(action);
    session.step();
}

#[test]
fn a_window_is_moved_by_the_keyboard_with_no_pointer_event() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    client.take_events();
    perform(&mut session, &omorfos_config::Action::Move);
    for _ in 0..4 {
        tap(&mut session, key::RIGHT, false);
    }
    tap(&mut session, key::DOWN, true);
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(40, 50, 202, 149)]);
    // The window saw none of it, and the arrows are its own again.
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert_eq!(buttons(&events), 0);
    // Shift, a modifier, is the window's still, so that it is not left
    // held; the arrows and Enter are not.
    let shift = 50 - 8;
    let keys = |events: &[Event]| {
        let pressed = events
            .iter()
            .filter(|event| matches!(event, Event::Key { pressed: true, code } if *code != shift));
        pressed.count()
    };
    assert_eq!(keys(&events), 0, "{events:?}");
    tap(&mut session, key::RIGHT, false);
    session.roundtrip(&mut client);
    assert_eq!(keys(&client.take_events()), 1, "the window's");
    assert_eq!(frames(&session), [rect(40, 50, 202, 149)]);
}

#[test]
fn escape_puts_a_window_moved_or_resized_by_the_keyboard_back() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Move);
    tap(&mut session, key::RIGHT, false);
    tap(&mut session, key::DOWN, false);
    assert_eq!(
        frames(&session),
        [rect(10, 10, 202, 149)],
        "it moves as it goes"
    );
    tap(&mut session, key::ESCAPE, false);
    assert_eq!(frames(&session), [rect(0, 0, 202, 149)], "put back");
    perform(&mut session, &omorfos_config::Action::Resize);
    tap(&mut session, key::RIGHT, false);
    tap(&mut session, key::ESCAPE, false);
    assert_eq!(
        frames(&session),
        [rect(0, 0, 202, 149)],
        "its size put back"
    );
}

#[test]
fn a_window_is_resized_by_the_keyboard_from_its_corner_and_no_smaller_than_a_drag_lets_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Resize);
    for _ in 0..3 {
        tap(&mut session, key::RIGHT, false);
    }
    tap(&mut session, key::DOWN, true);
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(0, 0, 232, 199)]);
    // Made smaller and smaller, it stops where a drag would.
    perform(&mut session, &omorfos_config::Action::Resize);
    for _ in 0..20 {
        tap(&mut session, key::LEFT, true);
        tap(&mut session, key::UP, true);
    }
    tap(&mut session, key::RETURN, false);
    let smallest = frames(&session)[0];
    assert_eq!(smallest.origin, Point::new(0, 0), "the corner stays");
    assert!(
        smallest.size.width > 0 && smallest.size.height > 0,
        "{smallest:?}"
    );
    // By its right edge, just outside the frame, as far left as it goes.
    let edge = i32::try_from(smallest.size.width).unwrap() + 2;
    drag(&mut session, LEFT, (edge, 60), (0, 60));
    assert_eq!(frames(&session)[0], smallest, "as small as a drag makes it");
    // And it is small: far smaller than it was.
    assert!(
        smallest.size.width < 202 && smallest.size.height < 149,
        "{smallest:?}"
    );
}

#[test]
fn while_a_window_is_moved_by_the_keyboard_other_keys_reach_nothing_and_a_click_keeps_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    session.roundtrip(&mut client);
    client.take_events();
    perform(&mut session, &omorfos_config::Action::Move);
    tap(&mut session, key::RIGHT, false);
    tap(
        &mut session,
        smithay::input::keyboard::Keycode::new(38),
        false,
    );
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::Key { .. })),
        "{events:?}"
    );
    move_to(&mut session, 500, 400);
    press(&mut session, LEFT);
    release(&mut session, LEFT);
    session.step();
    tap(&mut session, key::RIGHT, false);
    assert_eq!(
        frames(&session),
        [rect(10, 0, 202, 149)],
        "kept at the click"
    );
}

#[test]
fn a_maximized_window_is_not_moved_or_resized_by_the_keyboard() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Maximize);
    let maximized = frames(&session);
    session.roundtrip(&mut client);
    client.take_events();
    for action in [omorfos_config::Action::Move, omorfos_config::Action::Resize] {
        perform(&mut session, &action);
        tap(&mut session, key::RIGHT, false);
    }
    assert_eq!(frames(&session), maximized);
    session.roundtrip(&mut client);
    let events = client.take_events();
    let keys = events
        .iter()
        .filter(|event| matches!(event, Event::Key { pressed: true, .. }));
    assert_eq!(keys.count(), 2, "the window's: {events:?}");
}

#[test]
fn the_window_menu_opens_by_its_action_and_begins_a_move() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    move_to(&mut session, 600, 400);
    perform(&mut session, &omorfos_config::Action::WindowMenu);
    assert!(session.compositor().menu_open());
    // Its last row but one, Move.
    tap(&mut session, key::UP, false);
    tap(&mut session, key::UP, false);
    tap(&mut session, key::RETURN, false);
    assert!(!session.compositor().menu_open());
    tap(&mut session, key::RIGHT, false);
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(10, 0, 202, 149)]);
}

#[test]
fn a_window_that_closes_while_moved_by_the_keyboard_leaves_the_keys_to_the_next() {
    let mut session = Session::new();
    let mut other = session.connect();
    decorated(&mut session, &mut other, "other");
    let mut client = session.connect();
    let window = session.open_decorated(&mut client, "foot", (200, 100), RED);
    perform(&mut session, &omorfos_config::Action::Move);
    window.role.destroy();
    window.xdg_surface.destroy();
    window.surface.destroy();
    session.roundtrip(&mut client);
    session.step();
    session.roundtrip(&mut other);
    other.take_events();
    tap(&mut session, key::RIGHT, false);
    session.roundtrip(&mut other);
    let events = other.take_events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Key { pressed: true, .. })),
        "{events:?}"
    );
}

#[test]
fn a_window_that_loses_the_keyboard_while_moved_by_it_is_left_where_it_is() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Move);
    tap(&mut session, key::RIGHT, false);
    // Another window comes and takes the keyboard: the arrows are its.
    let mut other = session.connect();
    session.open(&mut other, "other", (100, 100), BLUE);
    session.step();
    session.roundtrip(&mut other);
    other.take_events();
    tap(&mut session, key::RIGHT, false);
    session.roundtrip(&mut other);
    let events = other.take_events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::Key { pressed: true, .. })),
        "{events:?}"
    );
    assert_eq!(
        frames(&session)[0],
        rect(10, 0, 202, 149),
        "left where it was moved to"
    );
}

#[test]
fn the_window_menu_opens_on_the_windows_screen_though_the_pointer_is_on_another() {
    let mut session = Session::new();
    let second = session.add_output((800, 600));
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    // Moved onto the second screen, by the keyboard.
    perform(&mut session, &omorfos_config::Action::Move);
    for _ in 0..14 {
        tap(&mut session, key::RIGHT, true);
    }
    tap(&mut session, key::RETURN, false);
    let corner = frames(&session)[0].origin;
    let second_left = session.compositor().area_of(&second).loc.x;
    assert!(corner.x >= second_left, "{corner:?}");
    // The pointer is on the first screen still, the window's the current.
    assert_eq!(session.compositor().menu_area(), None, "none yet");
    perform(&mut session, &omorfos_config::Action::WindowMenu);
    let menu = session.compositor().menu_area().unwrap();
    assert!(
        menu.origin.x >= second_left,
        "on the window's screen: {menu:?}"
    );
}

/// Presses and lets go of `code` with Ctrl held.
fn tap_with_ctrl(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    let ctrl = smithay::input::keyboard::Keycode::new(37);
    for (code, pressed) in [(ctrl, true), (code, true), (code, false), (ctrl, false)] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
}

#[test]
fn ctrl_moves_or_resizes_a_window_by_the_keyboard_a_unit_at_a_time() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Move);
    tap_with_ctrl(&mut session, key::RIGHT);
    tap_with_ctrl(&mut session, key::DOWN);
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(1, 1, 202, 149)]);
    perform(&mut session, &omorfos_config::Action::Resize);
    tap_with_ctrl(&mut session, key::RIGHT);
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(1, 1, 203, 149)]);
}

#[test]
fn a_window_moved_or_resized_by_the_keyboard_glides_there() {
    let mut session = Session::with_config(&[crate::windows::MOVING]);
    let mut client = session.connect();
    // Large enough that what says it is moved leaves room beside it.
    session.open_decorated(&mut client, "foot", (400, 300), RED);
    session.advance(std::time::Duration::from_secs(1));
    // Past its right edge now, low down, and within it once it is moved 50
    // along.
    let beyond = (430, 320);
    assert_eq!(session.draw().at(beyond.0, beyond.1), BACKGROUND);
    for action in [omorfos_config::Action::Move, omorfos_config::Action::Resize] {
        perform(&mut session, &action);
        tap(&mut session, key::RIGHT, true);
        assert_eq!(
            session.draw().at(beyond.0, beyond.1),
            BACKGROUND,
            "{action:?}: on its way"
        );
        session.advance(crate::windows::SENT);
        assert_eq!(
            session.draw().at(beyond.0, beyond.1),
            RED,
            "{action:?}: there"
        );
        // Put back, it glides back too.
        tap(&mut session, key::ESCAPE, false);
        let way_back = session.draw().at(beyond.0, beyond.1);
        assert_eq!(way_back, RED, "{action:?}: on its way back");
        session.advance(crate::windows::SENT);
        let back = session.draw().at(beyond.0, beyond.1);
        assert_eq!(back, BACKGROUND, "{action:?}: back");
    }
}

#[test]
fn a_window_moved_by_the_keyboard_says_so_in_its_middle_where_it_is_and_with_which_keys() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    let middle = (101, 80);
    assert_eq!(session.draw().at(middle.0, middle.1), RED);
    assert_eq!(session.compositor().keyed_card(), &[] as &[String]);
    perform(&mut session, &omorfos_config::Action::Move);
    let card = session.compositor().keyed_card().to_vec();
    assert_eq!(&card[..2], ["Moving foot", "0px, 0px"], "{card:?}");
    let keys = card[2..].join(" ");
    for key in ["Shift", "Ctrl", "Enter", "Esc"] {
        assert!(keys.contains(key), "{card:?}");
    }
    assert_ne!(
        session.draw().at(middle.0, middle.1),
        RED,
        "over its middle"
    );
    tap(&mut session, key::RIGHT, false);
    assert_eq!(session.compositor().keyed_card()[1], "10px, 0px");
    tap(&mut session, key::RETURN, false);
    assert_eq!(session.compositor().keyed_card(), &[] as &[String]);
    assert_eq!(
        session.draw().at(middle.0 + 10, middle.1),
        RED,
        "gone with the mode"
    );
}

#[test]
fn a_window_resized_by_the_keyboard_says_how_large_it_is_to_be() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Resize);
    let card = session.compositor().keyed_card().to_vec();
    assert_eq!(&card[..2], ["Resizing foot", "200px × 100px"], "{card:?}");
    tap(&mut session, key::RIGHT, false);
    assert_eq!(session.compositor().keyed_card()[1], "210px × 100px");
    tap(&mut session, key::ESCAPE, false);
}

#[test]
fn what_says_a_window_is_moved_goes_with_it() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Move);
    for _ in 0..4 {
        tap(&mut session, key::RIGHT, true);
    }
    let picture = session.draw();
    let (here, was) = (picture.at(301, 80), picture.at(101, 80));
    assert!(
        here != RED && here != BACKGROUND,
        "over its middle now: {here:#x}"
    );
    assert_eq!(was, BACKGROUND, "and not where it was");
    tap(&mut session, key::RETURN, false);
}

#[test]
fn an_undecorated_window_resized_by_the_keyboard_is_as_large_as_its_frame() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "plain", (200, 100), RED);
    perform(&mut session, &omorfos_config::Action::Resize);
    assert_eq!(session.compositor().keyed_card()[1], "200px × 100px");
    tap(&mut session, key::ESCAPE, false);
}

#[test]
fn what_says_a_window_is_moved_is_shown_in_a_theme_that_gives_it_no_shadow() {
    let unshaded = ("theme.css", "dialog.move { box-shadow: none; }\n");
    let mut session = Session::with_config(&[unshaded]);
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Move);
    assert_ne!(session.draw().at(101, 80), RED, "over its middle");
    tap(&mut session, key::RETURN, false);
}

#[test]
fn ctrl_held_with_shift_moves_a_window_a_unit_at_a_time() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Move);
    let (ctrl, shift) = (
        smithay::input::keyboard::Keycode::new(37),
        smithay::input::keyboard::Keycode::new(50),
    );
    let keys = [
        (ctrl, true),
        (shift, true),
        (key::RIGHT, true),
        (key::RIGHT, false),
        (shift, false),
        (ctrl, false),
    ];
    for (code, pressed) in keys {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    tap(&mut session, key::RETURN, false);
    assert_eq!(frames(&session), [rect(1, 0, 202, 149)]);
}

#[test]
fn a_window_rolled_up_into_its_titlebar_is_not_moved_or_resized_by_the_keyboard() {
    let mut session = Session::new();
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    perform(&mut session, &omorfos_config::Action::Shade);
    perform(&mut session, &omorfos_config::Action::Move);
    assert_eq!(session.compositor().keyed_card(), &[] as &[String]);
    perform(&mut session, &omorfos_config::Action::Resize);
    assert_eq!(session.compositor().keyed_card(), &[] as &[String]);
}

#[test]
fn a_program_with_a_very_long_name_is_named_short_on_the_card() {
    let mut session = Session::new();
    let mut client = session.connect();
    let long = "a".repeat(200);
    session.open_decorated(&mut client, &long, (200, 100), RED);
    perform(&mut session, &omorfos_config::Action::Move);
    let heading = &session.compositor().keyed_card()[0];
    assert!(heading.ends_with('…'), "{heading}");
    assert!(heading.chars().count() < 60, "{heading}");
    tap(&mut session, key::ESCAPE, false);
}

#[test]
fn what_says_a_window_is_moved_fades_in_and_out_as_the_theme_says() {
    let fading = (
        "theme.css",
        "dialog.move { transition: 180ms ease-out; }\n\
         dialog.move:state(closing) { transition: 120ms ease-in; opacity: 0; }\n\
         @starting-style { dialog.move { opacity: 0; } }\n",
    );
    let mut session = Session::with_config(&[fading]);
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    let middle = (101, 80);
    perform(&mut session, &omorfos_config::Action::Move);
    assert_eq!(session.draw().at(middle.0, middle.1), RED, "not there yet");
    session.advance(std::time::Duration::from_millis(400));
    let shown = session.draw().at(middle.0, middle.1);
    assert_ne!(shown, RED, "faded in");
    tap(&mut session, key::RETURN, false);
    assert_ne!(session.draw().at(middle.0, middle.1), RED, "fading out");
    session.advance(std::time::Duration::from_millis(400));
    assert_eq!(session.draw().at(middle.0, middle.1), RED, "faded out");
}

/// Presses and lets go of the key `code` with Alt held.
fn tap_with_alt(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    let alt = smithay::input::keyboard::Keycode::new(64);
    for (code, pressed) in [(alt, true), (code, true), (code, false), (alt, false)] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
}

#[test]
fn the_key_of_move_or_resize_switches_between_them_and_escape_undoes_both() {
    let keys = (
        "keys.yaml",
        "bindings:\n  - keys: Alt+F7\n    action: move\n  - keys: Alt+F8\n    action: resize\n",
    );
    let mut session = Session::with_config(&[keys]);
    let mut client = session.connect();
    decorated(&mut session, &mut client, "foot");
    let (f7, f8) = (
        smithay::input::keyboard::Keycode::new(73),
        smithay::input::keyboard::Keycode::new(74),
    );
    tap_with_alt(&mut session, f7);
    tap(&mut session, key::RIGHT, false);
    assert_eq!(frames(&session), [rect(10, 0, 202, 149)]);
    // Resize's key, meant all along: resized from where it is.
    tap_with_alt(&mut session, f8);
    assert_eq!(session.compositor().keyed_card()[0], "Resizing foot");
    tap(&mut session, key::RIGHT, false);
    assert_eq!(frames(&session), [rect(10, 0, 212, 149)]);
    // And back; the same key again changes nothing.
    tap_with_alt(&mut session, f7);
    tap_with_alt(&mut session, f7);
    assert_eq!(session.compositor().keyed_card()[0], "Moving foot");
    tap(&mut session, key::DOWN, false);
    assert_eq!(frames(&session), [rect(10, 10, 212, 149)]);
    // Escape puts it back where it was before either.
    tap(&mut session, key::ESCAPE, false);
    assert_eq!(frames(&session), [rect(0, 0, 202, 149)]);
}

/// Where the left edge of what says a window is moved is, along the row
/// `y` of a window drawn in red under it.
fn card_left(session: &mut Session, y: i32) -> Option<i32> {
    let picture = session.draw();
    (0..640).find(|x| picture.at(*x, y) != RED && picture.at(*x, y) != BACKGROUND && *x > 10)
}

#[test]
fn what_says_a_window_is_moved_is_as_wide_as_what_says_it_is_resized() {
    let keys = (
        "keys.yaml",
        "bindings:\n  - keys: Alt+F7\n    action: move\n  - keys: Alt+F8\n    action: resize\n",
    );
    let mut session = Session::with_config(&[keys]);
    let mut client = session.connect();
    session.open_decorated(&mut client, "foot", (500, 360), RED);
    let row = 25 + 180;
    tap_with_alt(&mut session, smithay::input::keyboard::Keycode::new(73));
    let moving = card_left(&mut session, row);
    tap_with_alt(&mut session, smithay::input::keyboard::Keycode::new(74));
    let resizing = card_left(&mut session, row);
    assert!(moving.is_some());
    assert_eq!(moving, resizing, "no jump as it changes");
    tap(&mut session, key::ESCAPE, false);
}
