//! Finding the panels and the titlebar again on a workspace made for a
//! fullscreen window.

use std::time::Duration;

use omorfos::Input;
use omorfos_config::Action;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use crate::common::{Client, Event, LayerShape, Session, key};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED, shaded};

const LEFT: u32 = 0x110;
/// A titlebar with focus, which is glass: solid in its colour where
/// what is behind is not blurred.
const TITLEBAR: u32 = 0xff14_1c38;
/// How long the pointer rests against an edge before what is there comes
/// back.
const REST: Duration = Duration::from_millis(600);

/// A panel 20 high along one edge of the screen.
fn panel(edge: Anchor) -> LayerShape {
    LayerShape {
        layer: Layer::Top,
        anchor: edge | Anchor::Left | Anchor::Right,
        size: (0, 20),
        exclusive_zone: 20,
        keyboard: KeyboardInteractivity::None,
    }
}

/// A session with a green panel along the top, a blue one along the
/// bottom, and a red window that has been made fullscreen. The window goes
/// on drawing itself 200 by 100, so the rest of the screen says what else
/// is there.
fn fullscreen() -> (Session, Client) {
    fullscreen_with(&[])
}

/// The same, with `files` in its configuration.
fn fullscreen_with(files: &[(&str, &str)]) -> (Session, Client) {
    let mut session = Session::with_config(files);
    let mut client = session.connect();
    session.open_layer(&mut client, &panel(Anchor::Top), (640, 20), GREEN);
    session.open_layer(&mut client, &panel(Anchor::Bottom), (640, 20), BLUE);
    session.open_decorated(&mut client, "player", (200, 100), RED);
    assert_eq!(seen(&mut session), [GREEN, BACKGROUND, BLUE]);
    session.compositor_mut().perform(&Action::Fullscreen);
    session.step();
    (session, client)
}

/// What is towards the right of the screen, clear of a titlebar's buttons,
/// where the top panel is, just under it where a titlebar would be, and
/// where the bottom panel is.
fn seen(session: &mut Session) -> [u32; 3] {
    let picture = session.draw();
    [
        picture.at(400, 10),
        picture.at(400, 34),
        picture.at(400, 470),
    ]
}

/// Across the screen, the middle of the third button of a titlebar at
/// the screen's left.
const THIRD_BUTTON: i32 = 68;

fn point(session: &mut Session, x: i32, y: i32) {
    let position = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(position, 0);
    session.step();
}

fn click(session: &mut Session, x: i32, y: i32) {
    point(session, x, y);
    for pressed in [true, false] {
        let button = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    session.step();
}

fn places(session: &Session) -> usize {
    session.compositor().desktop().workspaces().count()
}

#[test]
fn a_fullscreen_window_has_the_screen_to_itself() {
    let (mut session, mut client) = fullscreen();
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "no panels");

    // A panel that is not shown is not there to be clicked, either.
    client.take_events();
    click(&mut session, 600, 10);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        !events
            .iter()
            .any(|event| matches!(event, Event::PointerButton { .. })),
        "{events:?}"
    );
}

#[test]
fn resting_the_pointer_against_the_top_brings_back_the_panel_and_the_titlebar() {
    let (mut session, _client) = fullscreen();

    point(&mut session, 600, 0);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not at a touch");
    let due = session.compositor().deadline();
    assert_eq!(due, Some(session.now + REST), "it is waited for");

    session.advance(REST);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
    assert_eq!(session.compositor().deadline(), None);

    // The window has not been told to be any other size: it is where it
    // was, under what was laid over it.
    assert_eq!(session.draw().at(100, 80), RED);

    // They stay for as long as the pointer is on them.
    point(&mut session, 600, 40);
    session.advance(Duration::from_secs(5));
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);

    // Off them, they stay while the pointer is on its way somewhere, and
    // go a second after it has stopped.
    point(&mut session, 600, 80);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
    let due = session.compositor().deadline();
    assert_eq!(due, Some(session.now + Duration::from_secs(1)));
    session.advance(Duration::from_millis(900));
    point(&mut session, 600, 200);
    session.advance(Duration::from_millis(900));
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
    session.advance(Duration::from_millis(100));
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
    assert_eq!(session.compositor().deadline(), None);
}

#[test]
fn what_was_brought_back_stays_while_the_pointer_is_on_a_titlebar_as_tall_as_its_title() {
    // At 40pt the titlebar is 69 tall (ADR 136), so that with the panel of
    // 20 above it, what was brought back reaches 89 down, not the 68 of
    // the theme's 48.
    let theme = "window > titlebar > tab { font-size: 40pt; }\n";
    let (mut session, _client) = fullscreen_with(&[("theme.css", theme)]);
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(session.draw().at(400, 10), GREEN, "brought back");
    point(&mut session, 600, 85);
    session.advance(Duration::from_secs(5));
    assert_eq!(
        session.draw().at(400, 10),
        GREEN,
        "kept on the titlebar's foot"
    );
    point(&mut session, 600, 95);
    session.advance(Duration::from_secs(1));
    assert_eq!(session.draw().at(400, 10), BACKGROUND, "gone once off it");
}

#[test]
fn a_press_in_the_window_sends_away_what_was_brought_back() {
    let (mut session, _client) = fullscreen();
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);

    // The window is drawn 200 by 100 in the corner; a press on it is for
    // it, and what was laid over it has served.
    click(&mut session, 100, 80);
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
}

#[test]
fn windows_that_share_a_workspace_keep_their_titlebars_and_only_the_panel_hides() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_layer(&mut client, &panel(Anchor::Top), (640, 20), GREEN);
    session.open_decorated(&mut client, "upper", (200, 100), RED);
    let top = omorfos_config::Half::Top;
    session.compositor_mut().perform(&Action::Tile(top));
    let mut other = session.connect();
    session.open_decorated(&mut other, "lower", (200, 100), BLUE);
    session.roundtrip(&mut other);

    // Each has its titlebar across the top of its own half, without
    // being asked, and is told the room under it; the panel is not shown.
    let titlebars = |session: &mut Session| {
        let picture = session.draw();
        [picture.at(400, 14), picture.at(400, 254)]
    };
    let shown = titlebars(&mut session);
    assert_ne!(shown[0], BACKGROUND, "the upper window's");
    assert_eq!(shown[1], TITLEBAR, "and the lower's, which has focus");
    assert_ne!(shown[0], shown[1], "which is how the two are told apart");
    assert_eq!(other.last_configure().0, (640, 192));
    assert_eq!(session.draw().at(300, 120), BACKGROUND, "no panel");

    // The panel comes back at the top edge, over the upper titlebar, and
    // goes a second after the pointer has stopped anywhere else, a
    // titlebar included: those were not brought back, and do not keep it.
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(session.draw().at(400, 10), GREEN);
    point(&mut session, 600, 254);
    session.advance(Duration::from_secs(1));
    assert_eq!(session.draw().at(400, 10), shown[0]);
    assert_eq!(
        titlebars(&mut session),
        shown,
        "and the titlebars are as they were"
    );

    // The third button of the lower one takes it back to the desktop,
    // and the view with it.
    click(&mut session, THIRD_BUTTON, 254);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    assert_eq!(session.compositor().desktop().frames().count(), 1);
}

#[test]
fn the_titlebar_that_is_brought_back_is_square_at_the_top_as_at_the_bottom() {
    let (mut session, _client) = fullscreen();
    point(&mut session, 600, 0);
    session.advance(REST);
    let picture = session.draw();
    // Its top right corner, under the panel 20 high: two units inside its
    // edge, where a corner rounded by the theme's twelve would have left
    // the background showing.
    let corner = picture.at(637, 22);
    assert!(
        !shaded(corner, BACKGROUND),
        "square at the top: {corner:#x}"
    );
    assert_eq!(picture.at(400, 34), TITLEBAR, "and the titlebar is there");
}

#[test]
fn the_titlebar_that_is_brought_back_works_as_a_titlebar_does() {
    let (mut session, _client) = fullscreen();
    assert_eq!(places(&session), 2);
    point(&mut session, 600, 0);
    session.advance(REST);

    // Its third button is the way out of fullscreen.
    click(&mut session, THIRD_BUTTON, 34);
    assert_eq!(places(&session), 1);
    let mut frames = session.compositor().desktop().frames();
    assert!(!frames.next().unwrap().fullscreen);
}

#[test]
fn a_panel_that_is_brought_back_can_be_used() {
    let (mut session, mut client) = fullscreen();
    point(&mut session, 600, 0);
    session.advance(REST);
    client.take_events();

    click(&mut session, 600, 10);
    session.roundtrip(&mut client);
    let events = client.take_events();
    assert!(
        events
            .iter()
            .any(|event| matches!(event, Event::PointerButton { .. })),
        "{events:?}"
    );
}

#[test]
fn resting_the_pointer_against_the_bottom_brings_back_the_panel_there() {
    let (mut session, _client) = fullscreen();

    point(&mut session, 600, 479);
    session.advance(REST);
    assert_eq!(seen(&mut session), [BACKGROUND, BACKGROUND, BLUE]);

    point(&mut session, 600, 465);
    session.advance(Duration::from_secs(5));
    assert_eq!(seen(&mut session), [BACKGROUND, BACKGROUND, BLUE]);
    point(&mut session, 600, 300);
    session.advance(Duration::from_secs(1));
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
}

#[test]
fn a_pointer_that_does_not_rest_brings_nothing_back() {
    let (mut session, _client) = fullscreen();

    // Against the top and away again, then against the bottom: neither
    // for long enough, and the time at the one does not count for the
    // other.
    point(&mut session, 600, 0);
    session.advance(Duration::from_millis(400));
    point(&mut session, 600, 479);
    session.advance(Duration::from_millis(400));
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);

    session.advance(Duration::from_millis(200));
    assert_eq!(seen(&mut session), [BACKGROUND, BACKGROUND, BLUE]);
}

/// Moves the pointer by a distance, as a mouse or touchpad does, at a
/// time in thousandths of a second.
fn push(session: &mut Session, dy: f64, time: u32) {
    session.compositor_mut().input(
        Input::MotionBy {
            dx: 0.0,
            dy,
            raw_dx: 0.0,
            raw_dy: dy,
        },
        time,
    );
    session.step();
}

#[test]
fn pushing_the_pointer_on_against_an_edge_brings_back_what_is_there_without_the_rest() {
    let (mut session, _client) = fullscreen();

    // Reaching the top brings nothing, however fast and far the move
    // that reaches it, and nor does what is pushed in the first moments
    // there; pushing on past it a good way after that does, long before
    // a rest would have.
    point(&mut session, 600, 200);
    push(&mut session, -400.0, 0);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "only reached");
    push(&mut session, -150.0, 10);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not held there yet");
    push(&mut session, -60.0, 160);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not pushed far enough");
    push(&mut session, -60.0, 170);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);

    // The same at the bottom, once what the top brought back has gone.
    point(&mut session, 600, 240);
    session.advance(Duration::from_secs(1));
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
    point(&mut session, 600, 479);
    push(&mut session, 120.0, 200);
    push(&mut session, 120.0, 350);
    assert_eq!(seen(&mut session), [BACKGROUND, BACKGROUND, BLUE]);
}

#[test]
fn a_pointer_thrown_at_an_edge_and_back_brings_nothing() {
    let (mut session, _client) = fullscreen();

    // What a touchpad sends for a flick at the top and away: the move
    // that reaches it, then a quarter of the screen's height more past
    // it within a few hundredths of a second, then back down.
    point(&mut session, 600, 200);
    push(&mut session, -241.0, 0);
    for (dy, time) in [
        (-82.0, 7),
        (-93.0, 14),
        (-31.0, 21),
        (-25.0, 28),
        (-16.0, 35),
    ] {
        push(&mut session, dy, time);
    }
    push(&mut session, 100.0, 80);
    session.advance(Duration::from_secs(1));
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
}

#[test]
fn a_push_that_takes_more_than_a_second_begins_again() {
    let (mut session, _client) = fullscreen();
    point(&mut session, 600, 0);
    push(&mut session, -60.0, 0);
    push(&mut session, -60.0, 200);
    push(&mut session, -60.0, 1500);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "too slow to count");
    push(&mut session, -60.0, 1600);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
}

#[test]
fn a_push_that_leaves_the_edge_begins_again_and_one_after_a_key_brings_nothing() {
    let (mut session, _client) = fullscreen();
    point(&mut session, 600, 0);
    push(&mut session, -60.0, 0);
    push(&mut session, -60.0, 200);
    // Away from the edge and back: what was pushed before does not
    // count, and the pointer has to be held there again first.
    push(&mut session, 50.0, 210);
    point(&mut session, 600, 0);
    push(&mut session, -60.0, 220);
    push(&mut session, -60.0, 300);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not held there again");
    push(&mut session, -60.0, 400);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not pushed far enough");
    push(&mut session, -60.0, 410);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);

    // Sent away by a key, it does not come back for pushing, until the
    // pointer has left the edge and come again.
    for pressed in [true, false] {
        let code = key::A;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    push(&mut session, -150.0, 600);
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "not after a key");
    push(&mut session, 50.0, 610);
    point(&mut session, 600, 0);
    push(&mut session, -150.0, 620);
    push(&mut session, -150.0, 800);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
}

#[test]
fn a_key_sends_away_what_was_brought_back_until_the_pointer_comes_again() {
    let (mut session, _client) = fullscreen();
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);

    for pressed in [true, false] {
        let code = key::A;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.step();
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
    session.advance(Duration::from_secs(1));
    assert_eq!(seen(&mut session), [BACKGROUND; 3], "it does not come back");
    assert_eq!(
        session.compositor().deadline(),
        None,
        "nor is it waited for"
    );

    point(&mut session, 600, 100);
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
}

#[test]
fn on_a_desktop_the_edges_do_nothing_and_the_panels_are_always_there() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open_layer(&mut client, &panel(Anchor::Top), (640, 20), GREEN);
    session.open_decorated(&mut client, "app", (200, 100), RED);

    point(&mut session, 600, 0);
    assert_eq!(session.compositor().deadline(), None);
    session.advance(REST);
    let picture = session.draw();
    assert_eq!(picture.at(600, 10), GREEN);
    assert_eq!(picture.at(600, 34), BACKGROUND, "no titlebar over anything");
}

#[test]
fn leaving_fullscreen_puts_the_panels_back_where_they_are() {
    let (mut session, _client) = fullscreen();
    point(&mut session, 600, 0);
    session.advance(REST);

    session.compositor_mut().perform(&Action::Fullscreen);
    session.step();
    let picture = session.draw();
    assert_eq!(picture.at(600, 10), GREEN);
    assert_eq!(picture.at(600, 470), BLUE);
}

/// A theme in which panels come in and go as the built-in theme has them.
const SLIDING: (&str, &str) = (
    "theme.css",
    "panel { transition: 180ms ease-out; }\npanel:state(closing) { transition: 120ms ease-in; }\n",
);

/// How far down from the top of the screen, and up from the bottom, what
/// was brought back reaches, towards the right of the screen where the
/// window does not.
fn reached(session: &mut Session) -> (usize, usize) {
    let picture = session.draw();
    let there = |y: &i32| picture.at(400, *y) != BACKGROUND;
    let down = (0..480).take_while(there).count();
    let up = (0..480).rev().take_while(there).count();
    (down, up)
}

#[test]
fn what_is_brought_back_slides_in_from_its_edge_and_out_again() {
    let (mut session, _client) = fullscreen_with(&[SLIDING]);
    let step = Duration::from_millis(60);

    // In from above the screen, the panel with the titlebar under it,
    // fast at first, over the time the theme brings a panel in.
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(reached(&mut session), (0, 0), "setting out from above");
    let due = session.compositor().deadline();
    assert!(due.is_some_and(|due| due <= session.now + step), "{due:?}");
    session.advance(step);
    let (early, _) = reached(&mut session);
    session.advance(step);
    let (later, _) = reached(&mut session);
    session.advance(step);
    let (whole, _) = reached(&mut session);
    assert!(
        0 < early && early < later && later < whole,
        "{early} {later} {whole}"
    );
    assert!(
        early > whole - later,
        "fast at first: {early} {later} {whole}"
    );
    assert!(whole > 20, "the panel and the titlebar under it: {whole}");
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
    assert_eq!(session.compositor().deadline(), None, "and there it stays");

    // Out again the way it came, over the time the theme takes one out.
    point(&mut session, 600, 200);
    session.advance(Duration::from_secs(1));
    assert_eq!(reached(&mut session), (whole, 0), "setting out from there");
    session.advance(step);
    let (going, _) = reached(&mut session);
    assert!(0 < going && going < whole, "{going} {whole}");
    session.advance(step);
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
    assert_eq!(session.compositor().deadline(), None);

    // The bottom's, up from below the screen.
    point(&mut session, 600, 479);
    session.advance(REST);
    assert_eq!(reached(&mut session), (0, 0));
    session.advance(step);
    let (_, rising) = reached(&mut session);
    assert!(0 < rising && rising < 20, "{rising}");
    session.advance(step * 2);
    assert_eq!(reached(&mut session), (0, 20));

    // Sent away halfway out, it goes back from where it had got to.
    point(&mut session, 600, 300);
    session.advance(Duration::from_secs(1));
    session.advance(step);
    let (_, sinking) = reached(&mut session);
    point(&mut session, 600, 479);
    session.advance(REST);
    let (_, back) = reached(&mut session);
    assert!(0 < back && back < 20, "{sinking} {back}");
}

#[test]
fn a_panel_on_its_way_out_is_not_there_to_be_clicked() {
    let (mut session, mut client) = fullscreen_with(&[SLIDING]);
    point(&mut session, 600, 0);
    session.advance(REST);
    session.advance(Duration::from_millis(180));
    point(&mut session, 600, 10);
    for pressed in [true, false] {
        let code = key::A;
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.advance(Duration::from_millis(30));
    assert_eq!(seen(&mut session)[0], GREEN, "still on its way");

    client.take_events();
    click(&mut session, 600, 10);
    session.roundtrip(&mut client);
    let events = client.take_events();
    let clicked = events
        .iter()
        .any(|event| matches!(event, Event::PointerButton { .. }));
    assert!(!clicked, "{events:?}");
}

#[test]
fn leaving_fullscreen_while_they_slide_puts_the_panels_back_where_they_are() {
    let (mut session, _client) = fullscreen_with(&[SLIDING]);
    point(&mut session, 600, 0);
    session.advance(REST);
    session.advance(Duration::from_millis(60));
    assert_ne!(session.draw().at(600, 0), BACKGROUND, "on its way");

    session.compositor_mut().perform(&Action::Fullscreen);
    session.step();
    let picture = session.draw();
    assert_eq!((picture.at(600, 0), picture.at(600, 19)), (GREEN, GREEN));
    assert_eq!(picture.at(600, 470), BLUE);
}

#[test]
fn with_motion_reduced_what_is_brought_back_is_there_at_once() {
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let (mut session, _client) = fullscreen_with(&[SLIDING, reduced]);
    point(&mut session, 600, 0);
    session.advance(REST);
    assert_eq!(seen(&mut session), [GREEN, TITLEBAR, BACKGROUND]);
    point(&mut session, 600, 200);
    session.advance(Duration::from_secs(1));
    assert_eq!(seen(&mut session), [BACKGROUND; 3]);
}
