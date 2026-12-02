//! What the pointer looks like: shapes from the cursor theme, and what
//! applications ask for.

use std::ffi::OsString;

use omorfos::{Input, Scale};
use omorfos_config::Action;
use serde_json::json;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;

use crate::common::{Client, Event, Session, Toplevel};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED};

const LEFT_BUTTON: u32 = 0x110;
const YELLOW: u32 = 0xffff_ff00;
const MAGENTA: u32 = 0xffff_00ff;
const CYAN: u32 = 0xff00_ffff;
const WHITE: u32 = 0xffff_ffff;
const ORANGE: u32 = 0xffff_8000;
const GREY: u32 = 0xff80_8080;
const NAVY: u32 = 0xff0c_1226;
/// The inside of the pointer in the dark scheme.
const NAVY_3: u32 = 0xff24_3364;
const CREAM: u32 = 0xfffc_f7e3;

/// A session that draws its own pointer from a theme of coloured squares,
/// 8 pixels across: a different colour for each shape.
fn themed() -> Session {
    let mut session = Session::new();
    theme(&mut session);
    session
}

/// Has `session` draw its own pointer as [`themed`] says.
pub(crate) fn theme(session: &mut Session) {
    let themes = session.install_cursors(
        "default",
        &[
            ("default", 8, GREEN),
            ("text", 8, BLUE),
            ("ew-resize", 8, YELLOW),
            ("ns-resize", 8, MAGENTA),
            ("nwse-resize", 8, CYAN),
            ("nesw-resize", 8, ORANGE),
            ("grabbing", 8, GREY),
        ],
    );
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
}

/// Moves the pointer and returns the colour it is drawn in there.
pub(crate) fn pointer_at(session: &mut Session, x: i32, y: i32) -> u32 {
    let position = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(position, 0);
    color_at(session, x, y)
}

/// The colour of the pointer drawn at a position: a little inside its
/// picture, whose corner is one pixel up and left of the position.
pub(crate) fn color_at(session: &mut Session, x: i32, y: i32) -> u32 {
    session.step();
    session.draw().at(x + 3, y + 3)
}

fn button(session: &mut Session, pressed: bool) {
    let input = Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(input, 0);
}

/// A window with the pointer over it, so that the client may say what the
/// pointer looks like.
fn hovered(session: &mut Session) -> (Client, Toplevel) {
    let mut client = session.connect();
    let window = session.open(&mut client, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.roundtrip(&mut client);
    (client, window)
}

#[test]
fn the_pointer_is_drawn_from_the_cursor_theme() {
    let mut session = themed();
    assert_eq!(pointer_at(&mut session, 300, 300), GREEN);
    let picture = session.draw();
    assert_eq!(picture.at(299, 299), GREEN, "its hotspot is one pixel in");
    assert_eq!(picture.at(306, 306), GREEN, "it is 8 pixels across");
    assert_eq!(picture.at(307, 307), BACKGROUND);
    assert_eq!(picture.at(298, 298), BACKGROUND);
}

#[test]
fn a_window_that_goes_from_under_a_still_pointer_takes_its_look_with_it() {
    let mut session = themed();
    let mut back = session.connect();
    session.open(&mut back, "back", (300, 200), RED);
    let (mut front, window) = hovered(&mut session);
    front.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut front);
    assert_eq!(color_at(&mut session, 50, 50), BLUE);

    // It closes; the pointer does not move. The window under it is told
    // so, and until it says what the pointer is to look like it is the
    // ordinary one.
    back.take_events();
    window.role.destroy();
    window.xdg_surface.destroy();
    window.surface.destroy();
    session.roundtrip(&mut front);
    session.roundtrip(&mut back);
    let entered = |event: &Event| matches!(event, Event::PointerEnter { .. });
    assert!(back.take_events().iter().any(entered));
    assert_eq!(color_at(&mut session, 50, 50), GREEN);
    back.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut back);
    assert_eq!(color_at(&mut session, 50, 50), BLUE);
}

#[test]
fn an_application_names_the_shape_of_the_pointer_over_it() {
    let mut session = themed();
    let (mut client, _window) = hovered(&mut session);
    assert_eq!(color_at(&mut session, 50, 50), GREEN, "until it says");

    client.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut client);
    assert_eq!(color_at(&mut session, 50, 50), BLUE);

    // Off the window the shape is not the application's to choose.
    assert_eq!(pointer_at(&mut session, 400, 300), GREEN);
}

#[test]
fn a_shape_the_theme_lacks_is_shown_as_the_ordinary_pointer() {
    let mut session = themed();
    let (mut client, _window) = hovered(&mut session);
    client.set_cursor_shape(Shape::Help);
    session.roundtrip(&mut client);
    assert_eq!(color_at(&mut session, 50, 50), GREEN);
}

#[test]
fn an_application_draws_the_pointer_itself_or_hides_it() {
    let mut session = themed();
    let (mut client, _window) = hovered(&mut session);

    let picture = client.surface();
    client.set_cursor(Some(&picture), (2, 2));
    client.fill(&picture, (6, 6), WHITE);
    client.request_frame(&picture);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let screen = session.draw();
    assert_eq!(screen.at(48, 48), WHITE, "its hotspot is at the position");
    assert_eq!(screen.at(53, 53), WHITE);
    assert_eq!(screen.at(54, 54), RED, "it is 6 pixels across");
    assert_eq!(screen.at(47, 47), RED);
    assert_eq!(
        client.state.told.entered, 2,
        "the picture is on the output too"
    );

    // The picture can be animated, so it is told when a frame is shown.
    client.take_events();
    session.send_frames(std::time::Duration::from_millis(16));
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::FrameDone));

    client.set_cursor(None, (0, 0));
    session.roundtrip(&mut client);
    assert_eq!(
        color_at(&mut session, 50, 50),
        RED,
        "nothing is drawn over the window"
    );
    assert_eq!(
        pointer_at(&mut session, 400, 300),
        GREEN,
        "but it is back off it"
    );
}

#[test]
fn a_picture_that_is_destroyed_gives_way_to_the_ordinary_pointer() {
    let mut session = themed();
    let (mut client, _window) = hovered(&mut session);
    let picture = client.surface();
    client.set_cursor(Some(&picture), (0, 0));
    client.fill(&picture, (6, 6), WHITE);
    session.roundtrip(&mut client);
    assert_eq!(color_at(&mut session, 50, 50), WHITE);

    picture.destroy();
    session.roundtrip(&mut client);
    assert_eq!(color_at(&mut session, 50, 50), GREEN);
}

#[test]
fn the_pointer_shows_which_way_a_border_resizes() {
    // With a hairline round its frames, for there to be a border at the
    // screen's own edge.
    let edged = ("theme.css", "window { border-width: 1px; }\n");
    let mut session = Session::with_config(&[edged]);
    theme(&mut session);
    let mut client = session.connect();
    session.open_decorated(&mut client, "app", (200, 100), RED);
    // The frame is 202 by 149: a border of one and a titlebar of 48.
    assert_eq!(pointer_at(&mut session, 0, 70), YELLOW, "the left border");
    assert_eq!(
        pointer_at(&mut session, 201, 70),
        YELLOW,
        "the right border"
    );
    assert_eq!(pointer_at(&mut session, 100, 148), MAGENTA, "the bottom");
    assert_eq!(pointer_at(&mut session, 0, 148), ORANGE, "bottom left");
    assert_eq!(pointer_at(&mut session, 201, 148), CYAN, "bottom right");
    assert_eq!(pointer_at(&mut session, 100, 14), GREEN, "the titlebar");
    assert_eq!(pointer_at(&mut session, 100, 70), GREEN, "the window");
}

#[test]
fn the_pointer_shows_a_drag_for_as_long_as_it_lasts() {
    let mut session = themed();
    let mut client = session.connect();
    session.open_decorated(&mut client, "app", (200, 100), RED);

    // Moving by the titlebar.
    pointer_at(&mut session, 100, 14);
    button(&mut session, true);
    assert_eq!(
        pointer_at(&mut session, 300, 200),
        GREY,
        "holding the frame"
    );
    button(&mut session, false);
    assert_eq!(color_at(&mut session, 300, 200), GREEN, "let go");

    // Resizing by its foot, just under it, wherever the pointer then
    // goes. The frame was moved by 200 and 186, and is 148 tall.
    assert_eq!(pointer_at(&mut session, 300, 335), MAGENTA);
    button(&mut session, true);
    assert_eq!(
        pointer_at(&mut session, 500, 400),
        MAGENTA,
        "still resizing"
    );
    button(&mut session, false);
    assert_eq!(color_at(&mut session, 500, 400), GREEN);
}

#[test]
fn the_menu_and_the_notice_have_the_ordinary_pointer() {
    let mut session = Session::with_config(&[("theme.css", ":root { --accent: nope; }\n")]);
    let themes = session.install_cursors("default", &[("default", 8, GREEN), ("text", 8, BLUE)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let (mut client, _window) = hovered(&mut session);
    client.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut client);
    assert_eq!(color_at(&mut session, 50, 50), BLUE);

    // The notice of the broken theme covers the right of the window.
    assert_eq!(pointer_at(&mut session, 150, 30), GREEN, "on the notice");

    // An application says what it wants each time the pointer arrives.
    pointer_at(&mut session, 50, 90);
    session.roundtrip(&mut client);
    client.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut client);
    assert_eq!(color_at(&mut session, 50, 90), BLUE, "on the window again");
    session.compositor_mut().perform(&Action::ShowMenu);
    assert_eq!(color_at(&mut session, 50, 90), GREEN, "with a menu open");
}

#[test]
fn the_theme_and_size_come_from_the_configuration_and_the_scale() {
    let mut session = Session::new();
    session.install_cursors("big", &[("default", 48, BLUE)]);
    session.install_cursors("fine", &[("default", 12, YELLOW)]);
    let themes = session.install_cursors("default", &[("default", 24, GREEN)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    assert_eq!(pointer_at(&mut session, 300, 300), GREEN);
    assert_eq!(session.draw().at(321, 321), GREEN, "24 pixels across");

    session.write_config("config.yaml", "cursor: { theme: fine }\n");
    session.compositor_mut().reload_config();
    assert_eq!(color_at(&mut session, 300, 300), YELLOW);
    assert_eq!(session.draw().at(312, 312), BACKGROUND, "12 pixels across");

    // At twice the scale the picture is the same size in pixels, since it
    // is the only one the theme has, and is drawn pixel for pixel.
    session.suggest_scale(Scale::new(2.0));
    pointer_at(&mut session, 150, 150);
    let screen = session.draw();
    assert_eq!(screen.at(300, 300), YELLOW);
    assert_eq!(screen.at(309, 309), YELLOW);
    assert_eq!(screen.at(312, 312), BACKGROUND, "still 12 pixels across");
}

/// Inside omorfos's own arrow, and on its rim, when the pointer is at
/// `(300, 300)`: 24 pixels large, its tip is 2 across and 2 down, 9
/// across and down is inside it, and 4 across and 9 down the rim of its
/// left side.
fn own_arrow(session: &mut Session) -> (u32, u32) {
    pointer_at(session, 300, 300);
    let screen = session.draw();
    (screen.at(307, 307), screen.at(302, 307))
}

#[test]
fn the_pointer_is_omorfoss_own_navy_rimmed_with_cream_and_cream_rimmed_with_navy_when_light() {
    let mut session = Session::new();
    session.compositor_mut().show_pointer();
    assert_eq!(own_arrow(&mut session), (NAVY_3, CREAM));
    session.write_config("config.yaml", "appearance: { scheme: light }\n");
    session.compositor_mut().reload_config();
    assert_eq!(own_arrow(&mut session), (CREAM, NAVY));
}

#[test]
fn a_shape_no_theme_has_nor_their_ordinary_pointer_is_omorfoss_own() {
    let mut session = Session::new();
    let themes = session.install_cursors("sparse", &[("text", 8, BLUE)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    assert_eq!(own_arrow(&mut session), (NAVY_3, CREAM));
}

#[test]
fn programs_started_are_told_the_cursor_theme_and_size() {
    let mut session =
        Session::with_config(&[("config.yaml", "cursor: { theme: Fancy, size: 32 }\n")]);
    let marker = session.config.path().join("spawned");
    let script = format!(
        "printf '%s %s' \"$XCURSOR_THEME\" \"$XCURSOR_SIZE\" > '{}'",
        marker.display()
    );
    let spawn: Action = serde_json::from_value(json!({ "spawn": ["sh", "-c", script] })).unwrap();
    session.compositor_mut().perform(&spawn);
    session.eventually(|_| std::fs::read_to_string(&marker).unwrap_or_default() == "Fancy 32");
}

#[test]
fn d_bus_and_systemd_are_told_the_pointer_first_and_again_only_when_it_changes() {
    let mut session = Session::new();
    let told_theme = |session: &mut Session| {
        let told = session.compositor_mut().environment_to_tell();
        told.map(|told| told.into_iter().find(|(name, _)| *name == "XCURSOR_THEME"))
    };
    let theme = |name: &str| Some(Some(("XCURSOR_THEME", OsString::from(name))));
    assert_eq!(told_theme(&mut session), theme("omorfos-dark"));
    assert_eq!(told_theme(&mut session), None, "told already");
    session.compositor_mut().reload_config();
    assert_eq!(told_theme(&mut session), None, "as it was");
    session.write_config("config.yaml", "appearance: { scheme: light }\n");
    session.compositor_mut().reload_config();
    assert_eq!(told_theme(&mut session), theme("omorfos-light"));
}

#[test]
fn programs_started_look_for_cursor_themes_where_the_compositor_found_them() {
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, GREEN)]);
    session.compositor_mut().set_cursor_themes(themes);
    let icons = session.config.path().join("icons");
    let marker = session.config.path().join("spawned");
    let script = format!("printf '%s' \"$XCURSOR_PATH\" > '{}'", marker.display());
    let spawn: Action = serde_json::from_value(json!({ "spawn": ["sh", "-c", script] })).unwrap();
    session.compositor_mut().perform(&spawn);
    let told = icons.to_str().unwrap();
    session.eventually(|_| std::fs::read_to_string(&marker).unwrap_or_default() == told);
}

#[test]
fn a_programs_picture_of_the_pointer_is_cut_to_256_pixels_across_and_down() {
    let mut session = themed();
    let (mut client, _window) = hovered(&mut session);
    // A picture as large as the screen, its corner at the screen's.
    let picture = client.surface();
    client.set_cursor(Some(&picture), (50, 50));
    client.fill(
        &picture,
        (crate::common::WIDTH, crate::common::HEIGHT),
        WHITE,
    );
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let screen = session.draw();
    assert_eq!(screen.at(255, 255), WHITE, "within 256 pixels");
    assert_ne!(screen.at(256, 10), WHITE, "and not beyond, across");
    assert_ne!(screen.at(10, 256), WHITE, "nor down");
}

/// A layer on `layer`, anchored as `anchor` says, asking to be `size`
/// and drawn `drawn` large in `color`, that takes no keyboard.
fn layered(
    session: &mut Session,
    client: &mut Client,
    (layer, anchor): (
        wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer,
        wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor,
    ),
    (size, drawn): ((u32, u32), (i32, i32)),
    color: u32,
) -> wayland_client::protocol::wl_surface::WlSurface {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::KeyboardInteractivity;
    let shape = crate::common::LayerShape {
        layer,
        anchor,
        size,
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    let (surface, role) = session.open_layer(client, &shape, drawn, color);
    std::mem::forget(role);
    surface
}

#[test]
fn a_programs_picture_of_the_pointer_is_over_panels_and_windows_but_under_overlays() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
    let mut session = themed();
    let mut shell = session.connect();
    // A panel along the bottom, and an overlay in the middle, 100 by 50.
    let bottom = (Layer::Top, Anchor::Bottom | Anchor::Left | Anchor::Right);
    let width = crate::common::WIDTH;
    layered(
        &mut session,
        &mut shell,
        bottom,
        ((0, 200), (width, 200)),
        BLUE,
    );
    let middle = (Layer::Overlay, Anchor::empty());
    layered(
        &mut session,
        &mut shell,
        middle,
        ((100, 50), (100, 50)),
        GREEN,
    );
    // An ordinary program's window, the pointer over it, which draws the
    // pointer itself, 256 across from where it is.
    let mut app = session.connect_plain();
    session.open(&mut app, "app", (200, 100), RED);
    session
        .compositor_mut()
        .input(Input::Motion { x: 50.0, y: 50.0 }, 0);
    session.roundtrip(&mut app);
    let picture = app.surface();
    app.set_cursor(Some(&picture), (0, 0));
    app.fill(&picture, (256, 256), WHITE);
    session.roundtrip(&mut app);
    session.roundtrip(&mut app);
    let screen = session.draw();
    assert_eq!(screen.at(60, 60), WHITE, "over its window");
    assert_eq!(screen.at(100, 290), WHITE, "over a panel");
    assert_eq!(
        screen.at(280, 230),
        GREEN,
        "and under what is over everything"
    );
}

#[test]
fn an_overlays_own_picture_of_the_pointer_is_over_it() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
    let mut session = themed();
    let mut shell = session.connect();
    let middle = (Layer::Overlay, Anchor::empty());
    layered(
        &mut session,
        &mut shell,
        middle,
        ((100, 50), (100, 50)),
        GREEN,
    );
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 230.0 }, 0);
    session.roundtrip(&mut shell);
    let picture = shell.surface();
    shell.set_cursor(Some(&picture), (0, 0));
    shell.fill(&picture, (6, 6), WHITE);
    session.roundtrip(&mut shell);
    session.roundtrip(&mut shell);
    assert_eq!(session.draw().at(302, 232), WHITE);
}

#[test]
fn a_shell_programs_picture_of_the_pointer_over_its_panel_is_under_an_overlay() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::Anchor;
    let mut session = themed();
    // An overlay in the middle, 100 by 50, of one program.
    let mut over = session.connect();
    let middle = (Layer::Overlay, Anchor::empty());
    layered(
        &mut session,
        &mut over,
        middle,
        ((100, 50), (100, 50)),
        GREEN,
    );
    // Another, with the role to be over everything too, whose panel along
    // the bottom the pointer is over, and which draws the pointer itself,
    // up over the overlay from far below.
    let mut shell = session.connect();
    let width = crate::common::WIDTH;
    let bottom = (Layer::Top, Anchor::Bottom | Anchor::Left | Anchor::Right);
    layered(
        &mut session,
        &mut shell,
        bottom,
        ((0, 200), (width, 200)),
        BLUE,
    );
    session
        .compositor_mut()
        .input(Input::Motion { x: 300.0, y: 400.0 }, 0);
    session.roundtrip(&mut shell);
    let picture = shell.surface();
    shell.set_cursor(Some(&picture), (40, 190));
    shell.fill(&picture, (256, 256), WHITE);
    session.roundtrip(&mut shell);
    session.roundtrip(&mut shell);
    let screen = session.draw();
    assert_eq!(screen.at(300, 400), WHITE, "over its panel");
    assert_eq!(
        screen.at(280, 230),
        GREEN,
        "but under the overlay, its own surface under the pointer not being one"
    );
}

#[test]
fn a_prompt_for_a_secrets_own_picture_of_the_pointer_is_seen_over_it() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };
    let mut session = themed();
    // A prompt for a secret, of a program with that role alone, in the
    // middle of the screen, 100 by 50.
    let mut asker = session.connect_as(omorfos::Roles::ASK);
    let shape = crate::common::LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::empty(),
        size: (100, 50),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    };
    let (_surface, _role) = session.open_layer(&mut asker, &shape, (100, 50), GREEN);
    // The pointer on the prompt, which draws it itself.
    session
        .compositor_mut()
        .input(Input::Motion { x: 320.0, y: 240.0 }, 0);
    session.step();
    session.roundtrip(&mut asker);
    let picture = asker.surface();
    asker.set_cursor(Some(&picture), (0, 0));
    asker.fill(&picture, (16, 16), WHITE);
    session.roundtrip(&mut asker);
    session.roundtrip(&mut asker);
    assert_eq!(
        session.draw().at(324, 244),
        WHITE,
        "the prompt's own pointer is over the prompt"
    );
}
