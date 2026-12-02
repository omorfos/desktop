//! The overview: every window of the workspace laid out small side by side,
//! gliding there from where it is, to pick one from.

use std::time::Duration;

use omorfos::Input;
use omorfos_config::{Action, Along, Part, State, States, Theme, WorkspaceNumber};
use omorfos_core::WindowId;
use omorfos_core::geometry::{Point, Rect};
use smithay::input::keyboard::Keycode;

use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use crate::common::{Client, Event, FOUR_WORKSPACES, HEIGHT, Session, WIDTH, key};
use crate::windows::{BLUE, GREEN, RED};

const LEFT_BUTTON: u32 = 0x110;

/// The screen behind the overview dimmed but not blurred, which takes the
/// software renderer a while, for what is not about it.
const UNBLURRED: (&str, &str) = (
    "theme.css",
    "overview::backdrop { backdrop-filter: none; }\n",
);

/// How long the overview takes to glide open or closed, and a little more.
const GLIDE: Duration = Duration::from_millis(260);

fn press(session: &mut Session, code: Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

fn tap(session: &mut Session, code: Keycode) {
    press(session, code, true);
    press(session, code, false);
    session.step();
}

fn click(session: &mut Session, (x, y): (i32, i32)) {
    let compositor = session.compositor_mut();
    let (x, y) = (f64::from(x), f64::from(y));
    compositor.input(Input::Motion { x, y }, 0);
    for pressed in [true, false] {
        let button = LEFT_BUTTON;
        compositor.input(Input::Button { button, pressed }, 0);
    }
    session.step();
}

fn focused(session: &Session) -> Option<String> {
    let desktop = session.compositor().desktop();
    let window = desktop.focused().and_then(|id| desktop.window(id));
    window.map(|window| window.app_id.clone())
}

fn name(session: &Session, id: WindowId) -> String {
    let desktop = session.compositor().desktop();
    let window = desktop.window(id).map(|window| window.app_id.clone());
    window.unwrap_or_default()
}

/// The middle of `rect`.
fn middle(rect: Rect) -> (i32, i32) {
    let x = rect.origin.x + rect.size.width.cast_signed() / 2;
    let y = rect.origin.y + rect.size.height.cast_signed() / 2;
    (x, y)
}

/// Where the overview shows each window, by name, and the one picked.
type Shown = (Vec<(String, Rect)>, Option<String>);

/// Where the overview shows each window, by name, and the one picked.
fn shown(session: &Session) -> Option<Shown> {
    let overviewed = session.compositor().overview_layout()?;
    let places = overviewed.windows.into_iter();
    let places = places
        .map(|(id, place)| (name(session, id), place))
        .collect();
    Some((places, overviewed.picked.map(|id| name(session, id))))
}

/// Where the window called `which` is shown in the overview.
fn place(session: &Session, which: &str) -> Rect {
    let (places, _) = shown(session).unwrap_or_default();
    let found = places.into_iter().find(|(name, _)| name == which);
    found.map_or_default(|(_, place)| place)
}

/// Three windows side by side across the screen, the last with focus,
/// with `files` as the configuration, the clock started.
fn three(files: &[(&str, &str)]) -> (Session, Client) {
    let mut session = Session::with_config(files);
    let mut client = session.connect();
    for (name, colour) in [("one", RED), ("two", BLUE), ("three", GREEN)] {
        session.open(&mut client, name, (180, 120), colour);
    }
    session.step();
    (session, client)
}

/// Opens the overview, and lets it glide open.
fn open(session: &mut Session) {
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    session.advance(GLIDE);
}

/// The colour `0xAARRGGBB` a part's border is drawn in, in `states`.
fn border(part: Part, states: States) -> u32 {
    let line = Theme::default().style(part, states).border.left.color;
    u32::from_be_bytes([line.alpha, line.red, line.green, line.blue])
}

#[test]
fn the_windows_of_the_workspace_are_laid_out_small_side_by_side_and_hidden_where_they_were() {
    let (mut session, _client) = three(&[UNBLURRED]);
    let before = session.draw();
    let corner = (WIDTH - 3, HEIGHT - 3);
    open(&mut session);
    let (places, picked) = shown(&session).unwrap();
    assert_eq!(places.len(), 3);
    assert_eq!(picked.as_deref(), Some("three"), "the one with focus");
    let frame = session.draw();
    for (which, colour) in [("one", RED), ("two", BLUE), ("three", GREEN)] {
        let (x, y) = middle(place(&session, which));
        assert_eq!(frame.at(x, y), colour, "{which}");
    }
    // Round the one picked, the accent, a little way out.
    let three = place(&session, "three");
    let active = States::NONE.with(State::Active);
    let accent = border(Part::OverviewWindow, active);
    let (_, y) = middle(three);
    assert_eq!(frame.at(three.origin.x - 5, y), accent);
    // The screen behind is dimmed, and where no window shows in the
    // overview, none is: not drawn where it was.
    assert_ne!(frame.at(corner.0, corner.1), before.at(corner.0, corner.1));
    for (_, place) in &places {
        assert!(
            place.size.width <= 180 && place.size.height <= 120,
            "{place:?}"
        );
    }
}

#[test]
fn opening_each_window_glides_from_where_it_is_and_closing_back() {
    let (mut session, _client) = three(&[UNBLURRED]);
    let desktop = session.compositor().desktop();
    let where_one = desktop.frame_of(desktop.windows().next().unwrap().window.id);
    let home = where_one.unwrap().geometry;
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    // It sets out from where it is, and is drawn there.
    let now = session.now;
    let due = session.compositor().deadline();
    let frame = Duration::from_millis(20);
    assert!(
        due.is_some_and(|due| due > now && due <= now + frame),
        "{due:?}"
    );
    let (x, y) = (
        home.origin.x + 20,
        home.origin.y + home.size.height.cast_signed() - 20,
    );
    assert_eq!(session.draw().at(x, y), RED, "where it was");
    session.advance(GLIDE);
    assert_ne!(session.draw().at(x, y), RED, "gone to its place");
    // Closed, it glides back, and only then is the window drawn again.
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    session.advance(Duration::from_millis(120));
    assert!(
        session.compositor().overview_layout().is_some(),
        "still closing"
    );
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(session.draw().at(x, y), RED);
}

#[test]
fn the_arrows_walk_the_windows_and_enter_goes_to_the_one_picked_once_closed() {
    let (mut session, _client) = three(&[UNBLURRED]);
    open(&mut session);
    let picked = |session: &Session| shown(session).and_then(|(_, picked)| picked);
    let first = shown(&session).unwrap().0[0].0.clone();
    tap(&mut session, key::RIGHT);
    assert_eq!(picked(&session).as_deref(), Some(first.as_str()), "round");
    tap(&mut session, key::LEFT);
    assert_eq!(picked(&session).as_deref(), Some("three"));
    tap(&mut session, key::LEFT);
    let second = shown(&session).unwrap().0[1].0.clone();
    assert_eq!(picked(&session), Some(second.clone()));
    tap(&mut session, key::RETURN);
    assert_eq!(focused(&session).as_deref(), Some("three"), "not yet");
    // Escape while it closes takes nothing back.
    tap(&mut session, key::ESCAPE);
    session.advance(GLIDE);
    assert_eq!(focused(&session), Some(second));
    assert_eq!(session.compositor().overview_layout(), None);
}

#[test]
fn escape_closes_it_where_it_was_and_other_keys_are_bindings() {
    let (mut session, _client) = three(&[UNBLURRED]);
    open(&mut session);
    // A key that is none of its own leaves it as it is.
    tap(&mut session, key::Q);
    assert!(session.compositor().overview_layout().is_some());
    tap(&mut session, key::LEFT);
    tap(&mut session, key::ESCAPE);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(focused(&session).as_deref(), Some("three"));
    // The action again closes it too.
    open(&mut session);
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    // And so do the keys it is opened by, Super, Ctrl and the arrow up
    // (#155): an arrow with a modifier held is a binding's, not the
    // overview's to walk with.
    open(&mut session);
    press(&mut session, key::SUPER, true);
    press(&mut session, key::CONTROL, true);
    tap(&mut session, key::UP);
    press(&mut session, key::CONTROL, false);
    press(&mut session, key::SUPER, false);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
}

#[test]
fn the_pointer_picks_the_window_under_it_and_a_click_goes_to_it_or_closes_elsewhere() {
    let (mut session, _client) = three(&[UNBLURRED]);
    open(&mut session);
    let one = middle(place(&session, "one"));
    let (x, y) = (f64::from(one.0), f64::from(one.1));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
    let picked = shown(&session).and_then(|(_, picked)| picked);
    assert_eq!(picked.as_deref(), Some("one"));
    click(&mut session, one);
    session.advance(GLIDE);
    assert_eq!(focused(&session).as_deref(), Some("one"));
    // A click on nothing closes it, choosing nothing.
    open(&mut session);
    click(&mut session, (WIDTH - 3, HEIGHT - 3));
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(focused(&session).as_deref(), Some("one"));
}

#[test]
fn with_motion_reduced_the_windows_fade_in_their_places_rather_than_glide() {
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let (mut session, _client) = three(&[UNBLURRED, reduced]);
    let desktop = session.compositor().desktop();
    let first = desktop.windows().next().unwrap().window.id;
    let home = desktop.frame_of(first).unwrap().geometry;
    let (x, y) = (
        home.origin.x + 20,
        home.origin.y + home.size.height.cast_signed() - 20,
    );
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    assert_ne!(session.draw().at(x, y), RED, "not where it was");
    session.advance(GLIDE);
    let (x, y) = middle(place(&session, "one"));
    assert_eq!(session.draw().at(x, y), RED);
}

#[test]
fn an_empty_workspace_opens_an_empty_overview_and_a_minimized_window_is_in_it() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let corner = (WIDTH - 3, HEIGHT - 3);
    let before = session.draw().at(corner.0, corner.1);
    open(&mut session);
    assert_eq!(shown(&session), Some((Vec::new(), None)));
    assert_ne!(session.draw().at(corner.0, corner.1), before, "dimmed");
    session.compositor_mut().perform(&Action::Overview);
    session.advance(GLIDE);
    // A minimized window has nowhere to glide from, and fades in its place.
    let mut client = session.connect();
    session.open(&mut client, "small", (180, 120), BLUE);
    session.compositor_mut().perform(&Action::Minimize);
    session.step();
    open(&mut session);
    let (x, y) = middle(place(&session, "small"));
    assert_eq!(session.draw().at(x, y), BLUE);
}

/// Where the title of the window picked is written in the overview, in
/// the foot of its `place`: well inside the box it is written in.
fn foot(place: Rect) -> (i32, i32, i32, i32) {
    let theme = Theme::default();
    let style = theme.style(Part::OverviewTitle, States::NONE);
    let font = theme.font(Part::OverviewTitle, States::NONE);
    let tall = (font.size.get() * 5 / 3 + style.inset().down()).cast_signed();
    let (left, right) = (
        place.origin.x + 16,
        place.origin.x + place.size.width.cast_signed() - 16,
    );
    let bottom = place.origin.y + place.size.height.cast_signed() - 8;
    (left, bottom - tall + 4, right, bottom - 4)
}

#[test]
fn a_private_window_is_whole_in_the_overview_on_the_screen_and_blank_untitled_in_a_picture() {
    let rules = "rules:\n  - match: { app_id: three }\n    private: true\n";
    let (mut session, _client) = three(&[UNBLURRED, ("rules.yaml", rules)]);
    open(&mut session);
    let picked = shown(&session).and_then(|(_, picked)| picked);
    assert_eq!(picked.as_deref(), Some("three"));
    let place = place(&session, "three");
    let (x, y) = middle(place);
    let blank = Theme::default().style(Part::Capture, States::NONE).ground();
    let blank = u32::from_be_bytes([blank.alpha, blank.red, blank.green, blank.blue]);
    let screen = session.draw();
    let shot = crate::capture::photographed(&mut session);
    assert_eq!(screen.at(x, y), GREEN, "the user sees it");
    assert!(crate::capture::colours(&screen, foot(place)) > 2, "titled");
    assert_eq!(shot.at(x, y), blank, "a picture does not");
    assert_eq!(crate::capture::colours(&shot, foot(place)), 1, "untitled");
}

#[test]
fn a_window_private_by_blur_is_untitled_in_a_picture_of_the_overview() {
    let rules = "rules:\n  - match: { app_id: three }\n    private: blur\n";
    let (mut session, _client) = three(&[UNBLURRED, ("rules.yaml", rules)]);
    open(&mut session);
    let place = place(&session, "three");
    // Inside the box its title is written in, left of where the title
    // begins: the box's own colour where it is drawn.
    let (left, top, _, bottom) = foot(place);
    let (x, y) = (left - 4, i32::midpoint(top, bottom));
    let surface = Theme::default()
        .style(Part::OverviewTitle, States::NONE)
        .background;
    let surface = u32::from_be_bytes([surface.alpha, surface.red, surface.green, surface.blue]);
    assert_eq!(session.draw().at(x, y), surface, "titled on the screen");
    let shot = crate::capture::photographed(&mut session);
    assert_ne!(shot.at(x, y), surface, "untitled in a picture");
}

#[test]
fn the_switcher_and_the_overview_close_each_other_and_locking_closes_it() {
    let (mut session, _client) = three(&[UNBLURRED, crate::switcher::ALT_TAB]);
    open(&mut session);
    // Alt+Tab over the overview opens the switcher in its stead.
    press(&mut session, key::ALT, true);
    tap(&mut session, key::TAB);
    assert_eq!(session.compositor().overview_layout(), None);
    assert!(session.compositor().switcher_layout().is_some());
    press(&mut session, key::ALT, false);
    session.step();
    open(&mut session);
    assert_eq!(session.compositor().switcher_layout(), None);
    assert!(session.compositor().overview_layout().is_some());
    let _locked = crate::lock::lock(&mut session);
    session.step();
    assert_eq!(session.compositor().overview_layout(), None);
}

#[test]
fn a_swipe_does_not_change_the_workspace_under_the_overview() {
    let mut session = Session::with_workspaces();
    let mut client = session.connect();
    session.open(&mut client, "one", (180, 120), RED);
    open(&mut session);
    let compositor = session.compositor_mut();
    compositor.input(
        Input::Gesture(omorfos::Gesture::SwipeBegin { fingers: 3 }),
        0,
    );
    let swipe = omorfos::Gesture::SwipeUpdate {
        dx: -600.0,
        dy: 0.0,
    };
    compositor.input(Input::Gesture(swipe), 10);
    let end = omorfos::Gesture::SwipeEnd { cancelled: false };
    compositor.input(Input::Gesture(end), 20);
    session.step();
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    assert!(session.compositor().overview_layout().is_some());
}

/// A window on each of the first two workspaces, the second shown, and the
/// overview open.
fn two_workspaces() -> (Session, Client) {
    let mut session = Session::with_workspaces();
    session.write_config(UNBLURRED.0, UNBLURRED.1);
    session.compositor_mut().reload_config();
    let mut client = session.connect();
    session.open(&mut client, "one", (300, 200), RED);
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.settle();
    session.open(&mut client, "two", (300, 200), BLUE);
    session.step();
    open(&mut session);
    (session, client)
}

#[test]
fn the_strip_shows_each_workspace_small_with_its_windows_and_the_one_shown_lit() {
    let (mut session, _client) = two_workspaces();
    let overviewed = session.compositor().overview_layout().unwrap();
    let shown: Vec<bool> = overviewed
        .workspaces
        .iter()
        .map(|(_, shown)| *shown)
        .collect();
    assert_eq!(shown[..2], [false, true], "the second shown");
    assert_eq!(shown.iter().filter(|shown| **shown).count(), 1);
    let (first, _) = overviewed.workspaces[0];
    let (second, _) = overviewed.workspaces[1];
    // Each window where it stands on the screen, made as small as the
    // workspace is: one on the first, two on the second.
    let desktop = session.compositor().desktop();
    let spot = |name: &str, on: Rect| {
        let id = desktop
            .windows()
            .find(|listed| listed.window.app_id == name);
        let frame = desktop.frame_of(id.unwrap().window.id).unwrap().geometry;
        let (x, y) = middle(frame);
        let x = on.origin.x + x * on.size.width.cast_signed() / WIDTH;
        let y = on.origin.y + y * on.size.width.cast_signed() / WIDTH;
        (x, y)
    };
    let (one, two) = (spot("one", first), spot("two", second));
    let frame = session.draw();
    assert_eq!(frame.at(one.0, one.1), RED);
    assert_eq!(frame.at(two.0, two.1), BLUE);
    // The one shown has the accent round it, the others the border.
    let (_, y) = middle(second);
    let active = States::NONE.with(State::Active);
    assert_eq!(
        frame.at(second.origin.x, y),
        border(Part::OverviewWorkspace, active)
    );
    let (_, y) = middle(first);
    let plain = border(Part::OverviewWorkspace, States::NONE);
    assert_eq!(frame.at(first.origin.x, y), plain);
    // Where no window is, the desktop's colour, as no wallpaper runs.
    let ground = Theme::default().style(Part::Desktop, States::NONE).ground();
    let ground = u32::from_be_bytes([ground.alpha, ground.red, ground.green, ground.blue]);
    let right = first.origin.x + first.size.width.cast_signed();
    let bottom = first.origin.y + first.size.height.cast_signed();
    let corner = (right - 10, bottom - 10);
    assert_eq!(frame.at(corner.0, corner.1), ground);
}

#[test]
fn in_the_overview_the_keys_move_the_workspace_lit_in_its_strip_on_its_own_screen() {
    let (mut session, _client) = two_workspaces();
    session.add_output((640, 480));
    // The pointer gone to the other screen, the overview's is still meant.
    let over = Input::Motion {
        x: f64::from(WIDTH + 20),
        y: 20.0,
    };
    session.compositor_mut().input(over, 0);
    session.step();
    session
        .compositor_mut()
        .perform(&Action::MoveWorkspace(Along::Left));
    session.step();
    let overviewed = session.compositor().overview_layout().unwrap();
    let shown: Vec<bool> = overviewed
        .workspaces
        .iter()
        .map(|(_, shown)| *shown)
        .collect();
    assert_eq!(shown[..2], [true, false], "the one shown, first now");
    let desktop = session.compositor().desktop();
    let window = |name: &str| {
        desktop
            .windows()
            .find(|listed| listed.window.app_id == name)
    };
    assert_eq!(window("two").map(|listed| listed.workspace), Some(0));
    assert_eq!(window("one").map(|listed| listed.workspace), Some(1));
    // Drawn so: the first in the strip lit, the second not.
    let (first, _) = overviewed.workspaces[0];
    let (second, _) = overviewed.workspaces[1];
    let frame = session.draw();
    let (_, y) = middle(first);
    let active = border(Part::OverviewWorkspace, States::NONE.with(State::Active));
    assert_eq!(frame.at(first.origin.x, y), active);
    let plain = border(Part::OverviewWorkspace, States::NONE);
    assert_eq!(frame.at(second.origin.x, y), plain);
}

/// Two workspaces in the overview, as [`two_workspaces`] has them, with
/// motion reduced if `reduced`.
fn strip_of_two(reduced: bool) -> (Session, Client) {
    let (mut session, client) = two_workspaces();
    if reduced {
        let config = format!("{FOUR_WORKSPACES}appearance: {{ reduce_motion: true }}\n");
        session.write_config("config.yaml", &config);
        session.compositor_mut().reload_config();
        session.step();
    }
    (session, client)
}

/// Where the strip of the overview has each workspace drawn now.
fn strip_now(session: &Session) -> Vec<Rect> {
    let overviewed = session.compositor().overview_layout();
    overviewed.map_or_default(|overviewed| {
        let workspaces = overviewed.workspaces.into_iter();
        workspaces.map(|(rect, _)| rect).collect()
    })
}

/// The pointer moved to `(x, y)`, and its button pressed there or let go
/// if `button` says so.
fn pointer(session: &mut Session, (x, y): (i32, i32), button: Option<bool>) {
    let compositor = session.compositor_mut();
    let (x, y) = (f64::from(x), f64::from(y));
    compositor.input(Input::Motion { x, y }, 0);
    if let Some(pressed) = button {
        compositor.input(
            Input::Button {
                button: LEFT_BUTTON,
                pressed,
            },
            0,
        );
    }
    session.step();
}

/// The names of the windows on each of the first two desktops.
fn on_desktops(session: &Session) -> [Vec<String>; 2] {
    let desktop = session.compositor().desktop();
    let on = |workspace: usize| -> Vec<String> {
        let windows = desktop
            .windows()
            .filter(|listed| listed.workspace == workspace);
        windows.map(|listed| listed.window.app_id.clone()).collect()
    };
    [on(0), on(1)]
}

#[test]
fn a_workspace_carried_along_the_strip_is_put_where_it_is_let_go_the_other_gliding_aside() {
    let (mut session, _client) = strip_of_two(false);
    let slots = strip_now(&session);
    let (first, second) = (slots[0], slots[1]);
    pointer(&mut session, middle(first), Some(true));
    // Not yet carried a little way, nothing moves.
    let (x, y) = middle(first);
    pointer(&mut session, (x + 4, y), None);
    assert_eq!(strip_now(&session)[..2], [first, second]);

    // Over the second's place, it would go there: the second glides to
    // the first's, from where it was.
    pointer(&mut session, middle(second), None);
    assert_eq!(strip_now(&session)[1], second, "on its way");
    let overviewed = session.compositor().overview_layout().unwrap();
    assert_eq!(overviewed.hovered, None, "nothing lit under it");
    // Drawn again a frame on, as it glides.
    let (now, due) = (session.now, session.compositor().deadline());
    let frame = Duration::from_millis(20);
    assert!(
        due.is_some_and(|due| due > now && due <= now + frame),
        "{due:?}"
    );
    session.advance(GLIDE);
    let now = strip_now(&session);
    assert_eq!(now[1], first, "aside");
    // The one carried, a little larger, about the pointer.
    let carried = now[0];
    assert!(carried.size.width > first.size.width, "{carried:?}");
    assert_eq!(middle(carried), middle(second));

    // Over the other where they meet, the one carried is drawn.
    pointer(&mut session, (x + 40, y), None);
    session.advance(GLIDE);
    let carried = strip_now(&session)[0];
    let edge = carried.origin.x + carried.size.width.cast_signed() - 1;
    let lit = strip_now(&session)[1];
    assert!(edge > lit.origin.x, "they meet: {carried:?} {lit:?}");
    let plain = border(Part::OverviewWorkspace, States::NONE);
    assert_eq!(
        session.draw().at(edge, y),
        plain,
        "its edge, over the other"
    );

    // Let go over the second's place, it is second, and what was shown is
    // still shown, first now, lit in the strip.
    pointer(&mut session, middle(second), None);
    pointer(&mut session, middle(second), Some(false));
    assert_eq!(
        on_desktops(&session),
        [vec!["two".to_owned()], vec!["one".to_owned()]]
    );
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    session.advance(GLIDE);
    let overviewed = session.compositor().overview_layout().unwrap();
    let placed: Vec<(Rect, bool)> = overviewed.workspaces[..2].to_vec();
    assert_eq!(placed, [(first, true), (second, false)]);
}

#[test]
fn with_motion_reduced_a_workspace_carried_and_the_others_are_where_they_go_at_once() {
    let (mut session, _client) = strip_of_two(true);
    let slots = strip_now(&session);
    let (first, second) = (slots[0], slots[1]);
    pointer(&mut session, middle(first), Some(true));
    pointer(&mut session, middle(second), None);
    let now = strip_now(&session);
    assert_eq!(now[1], first, "aside at once");
    assert!(now[0].size.width > first.size.width, "and larger at once");
    pointer(&mut session, middle(second), Some(false));
    assert_eq!(
        strip_now(&session)[..2],
        [first, second],
        "in their places at once"
    );
}

#[test]
fn a_workspace_carried_off_the_strip_or_at_escape_goes_back_and_nothing_is_gone_to() {
    let (mut session, _client) = strip_of_two(false);
    let slots = strip_now(&session);
    let (first, second) = (slots[0], slots[1]);
    let before = on_desktops(&session);

    // Let go below the strip.
    pointer(&mut session, middle(first), Some(true));
    pointer(&mut session, middle(second), None);
    let (x, _) = middle(second);
    pointer(&mut session, (x, HEIGHT - 10), None);
    session.advance(GLIDE);
    assert_eq!(strip_now(&session)[1], second, "back while off the strip");
    pointer(&mut session, (x, HEIGHT - 10), Some(false));
    session.advance(GLIDE);
    assert_eq!(on_desktops(&session), before);
    assert_eq!(strip_now(&session)[..2], [first, second]);
    assert_eq!(session.compositor().desktop().active_workspace(), 1);

    // Escape, and then letting go over the second's place.
    pointer(&mut session, middle(first), Some(true));
    pointer(&mut session, middle(second), None);
    tap(&mut session, key::ESCAPE);
    assert!(
        session.compositor().overview_layout().is_some(),
        "still open"
    );
    pointer(&mut session, middle(second), Some(false));
    session.advance(GLIDE);
    assert_eq!(on_desktops(&session), before);
    assert_eq!(strip_now(&session)[..2], [first, second]);
    assert_eq!(
        session.compositor().desktop().active_workspace(),
        1,
        "nor gone to"
    );
}

#[test]
fn a_workspace_carried_over_the_windows_is_drawn_over_them_and_picks_none_of_them() {
    // Two windows on the workspace shown, "three" picked, as it has focus.
    let mut session = Session::with_workspaces();
    session.write_config(UNBLURRED.0, UNBLURRED.1);
    session.compositor_mut().reload_config();
    let mut client = session.connect();
    session.open(&mut client, "one", (300, 200), RED);
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.settle();
    session.open(&mut client, "two", (300, 200), BLUE);
    session.open(&mut client, "three", (300, 200), GREEN);
    session.step();
    open(&mut session);
    let picked = |session: &Session| shown(session).and_then(|(_, picked)| picked);
    assert_eq!(picked(&session).as_deref(), Some("three"));

    // The first workspace carried down the screen, over "two".
    let first = strip_now(&session)[0];
    pointer(&mut session, middle(first), Some(true));
    let (x, y) = middle(first);
    pointer(&mut session, (x + 20, y + 20), None);
    let two = place(&session, "two");
    pointer(&mut session, middle(two), None);
    session.advance(GLIDE);
    let overviewed = session.compositor().overview_layout().unwrap();
    assert_eq!(overviewed.hovered, None, "nothing lit in the strip");
    assert_eq!(
        picked(&session).as_deref(),
        Some("three"),
        "nor a window picked under it"
    );

    // Its border is drawn where it is over "two", and not "two" over it.
    let carried = strip_now(&session)[0];
    assert_eq!(middle(carried), middle(two), "about the pointer");
    let (_, y) = middle(carried);
    let edge = carried.origin.x;
    assert!(
        two.contains(Point::new(edge, y)),
        "its edge over two: {carried:?} {two:?}"
    );
    let frame = session.draw();
    assert_eq!(
        frame.at(edge, y),
        border(Part::OverviewWorkspace, States::NONE),
        "its edge, over the window"
    );

    // Let go there, it goes back, and the window picked is as it was.
    pointer(&mut session, middle(two), Some(false));
    session.advance(GLIDE);
    assert_eq!(strip_now(&session)[0], first);
    assert_eq!(picked(&session).as_deref(), Some("three"));
    // And the pointer picks the window under it again.
    let (x, y) = middle(two);
    pointer(&mut session, (x + 2, y), None);
    assert_eq!(picked(&session).as_deref(), Some("two"));
}

#[test]
fn a_click_on_a_workspace_in_the_strip_goes_to_it_and_shows_its_windows() {
    let (mut session, _client) = two_workspaces();
    let overviewed = session.compositor().overview_layout().unwrap();
    let (first, _) = overviewed.workspaces[0];
    // Over the strip, the workspace under the pointer is lit, and no window
    // is picked for it.
    let (x, y) = middle(first);
    let (fx, fy) = (f64::from(x), f64::from(y));
    session
        .compositor_mut()
        .input(Input::Motion { x: fx, y: fy }, 0);
    session.step();
    let overviewed = session.compositor().overview_layout().unwrap();
    assert_eq!(overviewed.hovered, Some(0));
    assert_eq!(
        overviewed.picked.map(|id| name(&session, id)).as_deref(),
        Some("two")
    );
    let frame = session.draw();
    let hovered = border(Part::OverviewWorkspace, States::NONE.with(State::Hovered));
    assert_eq!(frame.at(first.origin.x, y), hovered);
    click(&mut session, (x, y));
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    let (places, _) = shown(&session).unwrap();
    let names: Vec<&str> = places.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["one"], "still open, on the first");
    // Its window glides in from where it is, and is there a moment on.
    session.advance(GLIDE);
    let (x, y) = middle(place(&session, "one"));
    assert_eq!(session.draw().at(x, y), RED);
    tap(&mut session, key::RETURN);
    session.advance(GLIDE);
    assert_eq!(focused(&session).as_deref(), Some("one"));
}

#[test]
fn a_workspace_in_the_strip_has_the_wallpaper_and_its_windows_cut_at_its_edges() {
    let mut session = Session::with_workspaces();
    session.write_config(UNBLURRED.0, UNBLURRED.1);
    session.compositor_mut().reload_config();
    let mut client = session.connect();
    // A wallpaper in the bottom left corner, and a window larger than the
    // screen, which hangs off it.
    let corner = crate::common::LayerShape {
        layer: Layer::Background,
        anchor: Anchor::Bottom | Anchor::Left,
        size: (100, 50),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    session.open_layer(&mut client, &corner, (100, 50), GREEN);
    session.open(&mut client, "big", (800, 600), RED);
    session.step();
    open(&mut session);
    let overviewed = session.compositor().overview_layout().unwrap();
    let (shown, _) = overviewed.workspaces[0];
    let (empty, _) = overviewed.workspaces[1];
    let frame = session.draw();
    // The wallpaper on the empty one, as small as it is.
    let x = empty.origin.x + 50 * empty.size.width.cast_signed() / WIDTH;
    let y = empty.origin.y + 455 * empty.size.width.cast_signed() / WIDTH;
    assert_eq!(frame.at(x, y), GREEN);
    // Nothing of the window beyond the edges of the one it is on.
    let (_, y) = middle(shown);
    let right = shown.origin.x + shown.size.width.cast_signed();
    let inside = frame.at(right - 4, y);
    let beyond = frame.at(right + 3, y);
    assert_eq!(inside, RED);
    assert_ne!(beyond, RED);
    let bottom = shown.origin.y + shown.size.height.cast_signed();
    assert_ne!(frame.at(shown.origin.x + 10, bottom + 3), RED);
}

#[test]
fn the_screen_behind_is_blurred_unless_the_theme_says_not() {
    for (files, blurred) in [(&[][..], true), (&[UNBLURRED][..], false)] {
        let mut session = Session::with_config(files);
        session.blurring();
        drop(session.draw());
        let before = session.compositor().blurs();
        open(&mut session);
        drop(session.draw());
        assert_eq!(session.compositor().blurs() > before, blurred, "{files:?}");
    }
}

#[test]
fn a_private_window_is_whole_on_its_workspace_in_the_strip_on_the_screen_and_blank_in_a_picture() {
    let mut session = Session::with_workspaces();
    let rules = "rules:\n  - match: { app_id: private }\n    private: true\n";
    session.write_config("rules.yaml", rules);
    // A blank of its own colour, which the built-in theme shares with the
    // desktop.
    let theme = format!("{}capture {{ background: #ff00ff; }}\n", UNBLURRED.1);
    session.write_config(UNBLURRED.0, &theme);
    session.compositor_mut().reload_config();
    let mut client = session.connect();
    session.open(&mut client, "private", (300, 200), RED);
    session.step();
    open(&mut session);
    let overviewed = session.compositor().overview_layout().unwrap();
    let (first, _) = overviewed.workspaces[0];
    let desktop = session.compositor().desktop();
    let id = desktop.windows().next().unwrap().window.id;
    let frame = desktop.frame_of(id).unwrap().geometry;
    let (x, y) = middle(frame);
    let x = first.origin.x + x * first.size.width.cast_signed() / WIDTH;
    let y = first.origin.y + y * first.size.width.cast_signed() / WIDTH;
    assert_eq!(session.draw().at(x, y), RED, "whole on the screen");
    let shot = crate::capture::photographed(&mut session);
    assert_eq!(shot.at(x, y), 0xffff_00ff, "blank in a picture");
    // Each window it shows is kept drawing as on the screen.
    session.send_frames(Duration::from_millis(16));
}

/// How far apart in green the two sides of an edge at `x` are, `by` either
/// side of it, on row `y`: much for a sharp edge, little for a blurred one.
fn apart(frame: &crate::common::Picture, (x, y): (i32, i32), by: i32) -> i32 {
    let green = |x: i32| i32::try_from((frame.at(x, y) >> 8) & 0xff).unwrap_or_default();
    (green(x + by) - green(x - by)).abs()
}

/// A session with four workspaces, `rules` and a blank colour of its own,
/// and on the first a window called `private`, red on its left and white on
/// its right, which an edge down its middle that blur softens.
fn private_window(rules: &str) -> (Session, Client) {
    let mut session = Session::with_workspaces();
    session.write_config("rules.yaml", rules);
    let theme = format!("{}capture {{ background: #ff00ff; }}\n", UNBLURRED.1);
    session.write_config(UNBLURRED.0, &theme);
    session.compositor_mut().reload_config();
    let mut client = session.connect();
    let window = session.open(&mut client, "private", (300, 200), RED);
    let _white = client.subsurface(&window.surface, (150, 0), (150, 200), 0xffff_ffff);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    (session, client)
}

/// Where the middle of the window called `private` is drawn in workspace
/// `on` of the strip.
fn private_in(session: &Session, on: Rect) -> (i32, i32) {
    let desktop = session.compositor().desktop();
    let id = desktop
        .windows()
        .find(|listed| listed.window.app_id == "private");
    let id = id.map(|listed| listed.window.id);
    let frame = id.and_then(|id| desktop.frame_of(id));
    let frame = frame.map_or_default(|frame| frame.geometry);
    let (x, y) = middle(frame);
    let x = on.origin.x + x * on.size.width.cast_signed() / WIDTH;
    let y = on.origin.y + y * on.size.width.cast_signed() / WIDTH;
    (x, y)
}

#[test]
fn a_window_private_by_blur_is_blurred_laid_out_and_on_a_workspace_not_shown() {
    let rules = "rules:\n  - match: { app_id: private }\n    private: blur\n";
    let (mut session, _client) = private_window(rules);
    // Laid out, where its edge is, blurred in a picture and sharp on the
    // screen.
    open(&mut session);
    let edge = middle(place(&session, "private"));
    let frame = crate::capture::photographed(&mut session);
    assert!(
        apart(&frame, edge, 2) < 0x20,
        "sharp laid out: {:#x}",
        apart(&frame, edge, 2)
    );
    let screen = session.draw();
    assert!(
        apart(&screen, edge, 2) > 0x80,
        "blurred laid out on the screen: {:#x}",
        apart(&screen, edge, 2)
    );
    session.compositor_mut().perform(&Action::Overview);
    session.advance(GLIDE);
    // On its workspace in the strip, while another is shown.
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.settle();
    open(&mut session);
    let overviewed = session.compositor().overview_layout().unwrap();
    let (first, shown) = overviewed.workspaces[0];
    assert!(!shown);
    let edge = private_in(&session, first);
    let frame = crate::capture::photographed(&mut session);
    assert!(
        apart(&frame, edge, 2) < 0x20,
        "sharp in the strip: {:#x}",
        apart(&frame, edge, 2)
    );
    let screen = session.draw();
    assert!(
        apart(&screen, edge, 2) > 0x80,
        "blurred in the strip on the screen: {:#x}",
        apart(&screen, edge, 2)
    );
}

#[test]
fn a_window_private_by_blank_is_blank_on_a_workspace_not_shown() {
    let rules = "rules:\n  - match: { app_id: private }\n    private: true\n";
    let (mut session, _client) = private_window(rules);
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.settle();
    open(&mut session);
    let overviewed = session.compositor().overview_layout().unwrap();
    let (first, _) = overviewed.workspaces[0];
    let (x, y) = private_in(&session, first);
    let frame = crate::capture::photographed(&mut session);
    let screen = session.draw();
    for x in [x - 3, x, x + 3] {
        assert_eq!(frame.at(x, y), 0xffff_00ff, "at {x}");
        assert_ne!(screen.at(x, y), 0xffff_00ff, "on the screen at {x}");
    }
}

#[test]
fn the_button_after_the_strip_makes_a_new_workspace_and_goes_to_it() {
    // The last desktop with a window on it, for another to be made beside.
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut first = session.connect();
    session.open(&mut first, "one", (300, 200), RED);
    session.step();
    open(&mut session);
    let overviewed = session.compositor().overview_layout().unwrap();
    let before = overviewed.workspaces.len();
    let (last, _) = *overviewed.workspaces.last().unwrap();
    let add = overviewed.add.unwrap();
    assert!(i64::from(add.origin.x) > last.right(), "after the last");
    assert_eq!(add.origin.y, last.origin.y);
    // Under the pointer it is lit, and its plus is in the middle.
    let (x, y) = middle(add);
    let (fx, fy) = (f64::from(x), f64::from(y));
    session
        .compositor_mut()
        .input(Input::Motion { x: fx, y: fy }, 0);
    session.step();
    assert_eq!(
        session.compositor().overview_layout().unwrap().hovered,
        Some(before)
    );
    let frame = session.draw();
    let hovered = border(Part::OverviewAdd, States::NONE.with(State::Hovered));
    assert_eq!(frame.at(add.origin.x, y), hovered);
    let ink = Theme::default()
        .style(Part::OverviewAdd, States::NONE)
        .color;
    let ink = u32::from_be_bytes([ink.alpha, ink.red, ink.green, ink.blue]);
    assert_eq!(frame.at(x, y), ink, "the plus");
    // A click makes one at the end, and shows it, empty.
    click(&mut session, (x, y));
    let overviewed = session.compositor().overview_layout().unwrap();
    assert_eq!(overviewed.workspaces.len(), before + 1);
    let shown: Vec<bool> = overviewed
        .workspaces
        .iter()
        .map(|(_, shown)| *shown)
        .collect();
    assert_eq!(shown.last(), Some(&true));
    assert_eq!(overviewed.windows, []);
    // It empty, none to make another beside it, and no place kept for one:
    // the strip in the middle of the screen without it.
    assert_eq!(overviewed.add, None);
    let (last, _) = *overviewed.workspaces.last().unwrap();
    let (first, _) = overviewed.workspaces[0];
    let across = i64::from(first.origin.x) + last.right();
    assert!((across - i64::from(WIDTH)).abs() <= 2, "{across}");
    click(
        &mut session,
        (last.origin.x + last.size.width.cast_signed() + 20, y),
    );
    let after = session.compositor().overview_layout();
    let after = after.map_or(0, |overviewed| overviewed.workspaces.len());
    assert!(after <= before + 1, "nothing more made");
    // A window on it, and the button is back.
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    session.advance(GLIDE);
    let mut client = session.connect();
    session.open(&mut client, "third", (180, 120), GREEN);
    open(&mut session);
    let overviewed = session.compositor().overview_layout().unwrap();
    assert!(overviewed.add.is_some());
}

/// Puts three fingers on the touchpad, moves them down by each of `steps`
/// in turn, ten milliseconds apart, and, if `lift`, lifts them.
fn swipe(session: &mut Session, steps: &[f64], lift: bool) {
    let compositor = session.compositor_mut();
    let begin = omorfos::Gesture::SwipeBegin { fingers: 3 };
    compositor.input(Input::Gesture(begin), 0);
    let mut time = 0;
    for dy in steps {
        time += 10;
        let update = omorfos::Gesture::SwipeUpdate { dx: 0.0, dy: *dy };
        compositor.input(Input::Gesture(update), time);
    }
    if lift {
        let end = omorfos::Gesture::SwipeEnd { cancelled: false };
        compositor.input(Input::Gesture(end), time + 10);
    }
    session.step();
}

/// Fingers already on the touchpad going on down it by each of `steps`,
/// lifting at the end if they `lift`.
fn swipe_on(session: &mut Session, steps: &[f64], lift: bool) {
    let compositor = session.compositor_mut();
    let mut time = 100;
    for dy in steps {
        time += 10;
        let update = omorfos::Gesture::SwipeUpdate { dx: 0.0, dy: *dy };
        compositor.input(Input::Gesture(update), time);
    }
    if lift {
        let end = omorfos::Gesture::SwipeEnd { cancelled: false };
        compositor.input(Input::Gesture(end), time + 10);
    }
    session.step();
}

/// How dark the dim has made the bottom right corner, which no window
/// covers, against `open`, how it is with nothing over it: none, and more
/// as the overview opens.
fn dimmed(session: &mut Session, open: u32) -> i32 {
    let corner = session.draw().at(WIDTH - 3, HEIGHT - 3);
    let blue = |pixel: u32| i32::try_from(pixel & 0xff).unwrap_or_default();
    blue(open) - blue(corner)
}

/// One small window, the clock started, and the corner as it is.
fn swiping(files: &[(&str, &str)]) -> (Session, Client, u32) {
    let mut session = Session::with_config(files);
    let mut client = session.connect();
    session.open(&mut client, "one", (120, 80), RED);
    session.step();
    let open = session.draw().at(WIDTH - 3, HEIGHT - 3);
    (session, client, open)
}

#[test]
fn three_fingers_up_carry_the_overview_open_with_them_and_past_half_way_it_opens() {
    let (mut session, _client, open) = swiping(&[UNBLURRED]);
    // A quarter of the way up: open a quarter, and no further while they
    // rest.
    swipe(&mut session, &[-25.0, -25.0, -25.0], false);
    assert!(session.compositor().overview_layout().is_some());
    let quarter = dimmed(&mut session, open);
    session.advance(GLIDE);
    assert_eq!(dimmed(&mut session, open), quarter, "they hold it");
    // On to two thirds, and lifted: it goes on open.
    let compositor = session.compositor_mut();
    let more = omorfos::Gesture::SwipeUpdate {
        dx: 0.0,
        dy: -125.0,
    };
    compositor.input(Input::Gesture(more), 1000);
    compositor.input(
        Input::Gesture(omorfos::Gesture::SwipeEnd { cancelled: false }),
        1010,
    );
    session.step();
    let lifted = dimmed(&mut session, open);
    session.advance(GLIDE);
    let whole = dimmed(&mut session, open);
    assert!(
        0 < quarter && quarter < lifted && lifted < whole,
        "{quarter} {lifted} {whole}"
    );
    // Down again, past half way, closes it.
    swipe(&mut session, &[100.0, 100.0], true);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
}

#[test]
fn let_go_short_of_half_way_it_sinks_back_unless_flicked() {
    let (mut session, _client, _open) = swiping(&[UNBLURRED]);
    // Slowly, a third of the way: back it goes.
    let slow = [-10.0; 10];
    let compositor = session.compositor_mut();
    compositor.input(
        Input::Gesture(omorfos::Gesture::SwipeBegin { fingers: 3 }),
        0,
    );
    for (at, dy) in slow.iter().enumerate() {
        let time = 100 * (u32::try_from(at).unwrap_or_default() + 1);
        let update = omorfos::Gesture::SwipeUpdate { dx: 0.0, dy: *dy };
        compositor.input(Input::Gesture(update), time);
    }
    compositor.input(
        Input::Gesture(omorfos::Gesture::SwipeEnd { cancelled: false }),
        1100,
    );
    session.step();
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    // A third of the way, but fast: it opens.
    swipe(&mut session, &[-50.0, -50.0], true);
    session.advance(GLIDE);
    assert!(session.compositor().overview_layout().is_some());
    // Cancelled, it closes from where it is.
    swipe(&mut session, &[50.0], false);
    let end = omorfos::Gesture::SwipeEnd { cancelled: true };
    session.compositor_mut().input(Input::Gesture(end), 100);
    session.step();
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
}

#[test]
fn with_motion_reduced_the_fingers_carry_nothing_but_open_it_as_they_lift() {
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let (mut session, _client, open) = swiping(&[UNBLURRED, reduced]);
    swipe(&mut session, &[-100.0, -100.0], false);
    assert_eq!(dimmed(&mut session, open), 0, "nothing shown yet");
    let end = omorfos::Gesture::SwipeEnd { cancelled: false };
    session.compositor_mut().input(Input::Gesture(end), 100);
    session.step();
    session.advance(GLIDE);
    assert!(dimmed(&mut session, open) > 0);
}

#[test]
fn a_pinch_while_the_overview_is_open_is_no_programs() {
    let (mut session, _client) = three(&[UNBLURRED]);
    open(&mut session);
    let compositor = session.compositor_mut();
    compositor.input(
        Input::Gesture(omorfos::Gesture::PinchBegin { fingers: 2 }),
        0,
    );
    let pinch = omorfos::Gesture::PinchUpdate {
        dx: 0.0,
        dy: 0.0,
        scale: 1.5,
        rotation: 0.0,
    };
    compositor.input(Input::Gesture(pinch), 10);
    compositor.input(
        Input::Gesture(omorfos::Gesture::PinchEnd { cancelled: false }),
        20,
    );
    session.step();
    assert!(
        session.compositor().overview_layout().is_some(),
        "still open"
    );
}

#[test]
fn the_windows_keep_their_stacking_as_they_glide_and_the_one_gone_to_rises_closing() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    session.open(&mut client, "under", (300, 200), RED);
    session.open(&mut client, "over", (300, 200), BLUE);
    session.step();
    let desktop = session.compositor().desktop();
    let frames: Vec<Rect> = desktop
        .windows()
        .filter_map(|listed| desktop.frame_of(listed.window.id))
        .map(|frame| frame.geometry)
        .collect();
    // Where the two overlap, the one over the other is seen.
    let (under, over) = (frames[0], frames[1]);
    let x = i32::try_from(i64::midpoint(i64::from(over.origin.x), under.right())).unwrap();
    let y = i32::try_from(i64::midpoint(i64::from(over.origin.y), under.bottom())).unwrap();
    assert_eq!(session.draw().at(x, y), BLUE, "{under:?} {over:?}");
    // As the overview sets out, nothing has changed places.
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    assert_eq!(session.draw().at(x, y), BLUE, "as it opens");
    session.advance(GLIDE);
    // Gone to, the one under rises as they glide back.
    let under_place = middle(place(&session, "under"));
    click(&mut session, under_place);
    session.advance(Duration::from_millis(200));
    assert_eq!(session.draw().at(x, y), RED, "closing on it");
}

#[test]
fn a_window_that_asks_for_blur_behind_it_has_it_in_the_overview_too() {
    // Programs may have blur, but the overview's own backdrop is not.
    let theme = format!(
        "{}window, window:focus-within {{ backdrop-filter: blur(16px); }}\n",
        UNBLURRED.1
    );
    let mut session = Session::with_config(&[(UNBLURRED.0, &theme)]);
    session.blurring();
    let mut client = session.connect();
    let window = session.open(&mut client, "clear", (200, 150), 0);
    let _effect = client.blur_behind(&window.surface, &[(0, 0, 200, 150)]);
    window.surface.commit();
    session.roundtrip(&mut client);
    open(&mut session);
    drop(session.draw());
    let before = session.compositor().blurs();
    // Its picture moves, and what is behind it is blurred again.
    session.compositor_mut().perform(&Action::Overview);
    session.step();
    session.advance(Duration::from_millis(100));
    drop(session.draw());
    assert!(session.compositor().blurs() > before);
}

#[test]
fn the_program_windows_are_shown_alone_and_super_ctrl_down_closes_any_overview() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    for (name, colour) in [("files", RED), ("other", BLUE), ("files", GREEN)] {
        session.open(&mut client, name, (180, 120), colour);
    }
    session.step();
    // Only the windows of the program in front, the one in front picked.
    session
        .compositor_mut()
        .perform(&Action::ShowProgramWindows);
    session.step();
    session.advance(GLIDE);
    let (places, picked) = shown(&session).unwrap();
    let names: Vec<&str> = places.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["files", "files"]);
    assert_eq!(picked.as_deref(), Some("files"));
    let frame = session.draw();
    for (_, place) in &places {
        let (x, y) = middle(*place);
        assert_ne!(frame.at(x, y), BLUE, "{place:?}");
    }
    // Its keys close it, as they close the whole overview too.
    let down = |session: &mut Session| {
        press(session, key::SUPER, true);
        press(session, key::CONTROL, true);
        tap(session, key::DOWN);
        press(session, key::CONTROL, false);
        press(session, key::SUPER, false);
        session.advance(GLIDE);
    };
    down(&mut session);
    assert_eq!(session.compositor().overview_layout(), None);
    open(&mut session);
    assert_eq!(shown(&session).unwrap().0.len(), 3, "the whole overview");
    down(&mut session);
    assert_eq!(session.compositor().overview_layout(), None);
    // And they open it.
    down(&mut session);
    assert_eq!(shown(&session).unwrap().0.len(), 2);
}

#[test]
fn fingers_down_carry_the_program_windows_open_and_up_close_them() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    for (name, colour) in [("files", RED), ("other", BLUE), ("files", GREEN)] {
        session.open(&mut client, name, (180, 120), colour);
    }
    session.step();
    // Down, with nothing open: the program in front's windows alone.
    swipe(&mut session, &[100.0, 100.0, 100.0], true);
    session.advance(GLIDE);
    let (places, _) = shown(&session).unwrap();
    let names: Vec<&str> = places.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["files", "files"]);
    // Down again does nothing more; up closes them.
    swipe(&mut session, &[100.0, 100.0, 100.0], true);
    session.advance(GLIDE);
    assert_eq!(shown(&session).unwrap().0.len(), 2);
    swipe(&mut session, &[-100.0, -100.0, -100.0], true);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    // Short of half way, slowly, they sink back.
    swipe(&mut session, &[60.0], true);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
}

#[test]
fn fingers_closing_the_overview_go_to_the_window_under_the_pointer() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    for (name, colour) in [("first", RED), ("second", BLUE)] {
        session.open(&mut client, name, (180, 120), colour);
    }
    session.step();
    let front = |session: &Session| {
        let focused = session.compositor().desktop().focused();
        focused.map(|id| name(session, id))
    };
    // Up, the pointer over the window behind, and down: it is in front.
    swipe(&mut session, &[-100.0, -100.0, -100.0], true);
    session.advance(GLIDE);
    let (x, y) = middle(place(&session, "first"));
    let at = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at, 0);
    // In front as soon as the fingers begin to close it.
    swipe(&mut session, &[100.0], false);
    assert_eq!(front(&session).as_deref(), Some("first"));
    swipe_on(&mut session, &[100.0, 100.0], true);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(front(&session).as_deref(), Some("first"));
    // Up, over the other, and down but cancelled: closed, the other left
    // in front, where it was brought as the fingers began.
    swipe(&mut session, &[-100.0, -100.0, -100.0], true);
    session.advance(GLIDE);
    let (x, y) = middle(place(&session, "second"));
    let at = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at, 0);
    swipe(&mut session, &[100.0, 100.0, 100.0], false);
    let end = omorfos::Gesture::SwipeEnd { cancelled: true };
    session.compositor_mut().input(Input::Gesture(end), 100);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(front(&session).as_deref(), Some("second"));
}

#[test]
fn the_other_programs_windows_fade_where_they_are_as_the_programs_windows_open() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    session.open(&mut client, "other", (600, 440), BLUE);
    session.open(&mut client, "more", (300, 200), GREEN);
    session.open(&mut client, "files", (100, 80), RED);
    session.advance(GLIDE);
    let corner = (590, 430);
    assert_eq!(session.draw().at(corner.0, corner.1), BLUE);
    // Where the one opened second stands over the first, by its own corner.
    let over = {
        let desktop = session.compositor().desktop();
        let mut windows = desktop.windows();
        let found = windows.find(|listed| listed.window.app_id == "more");
        let id = found.unwrap().window.id;
        desktop.frame_of(id).unwrap().geometry
    };
    let over = (
        over.origin.x + over.size.width.cast_signed() - 5,
        over.origin.y + over.size.height.cast_signed() - 5,
    );
    assert_eq!(session.draw().at(over.0, over.1), GREEN);
    // Half way down, the other program's window half gone where it is.
    swipe(&mut session, &[75.0, 75.0], false);
    let half = session.draw().at(corner.0, corner.1);
    let blue = half & 0xff;
    assert!(blue > 0x40 && blue < 0xe0, "half faded: {half:#x}");
    // Still the one over the other.
    let stacked = session.draw().at(over.0, over.1);
    assert!((stacked >> 8) & 0xff > stacked & 0xff, "{stacked:#x}");
    // Let go short of half way, slowly: back as it was.
    swipe_on(&mut session, &[-75.0, -40.0], true);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(session.draw().at(corner.0, corner.1), BLUE);
}

#[test]
fn with_no_window_in_front_fingers_down_open_nothing() {
    let mut session = Session::with_config(&[UNBLURRED]);
    swipe(&mut session, &[100.0, 100.0, 100.0], true);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
}

#[test]
fn with_no_window_in_front_the_program_windows_show_nothing() {
    let mut session = Session::with_config(&[UNBLURRED]);
    session
        .compositor_mut()
        .perform(&Action::ShowProgramWindows);
    session.step();
    assert_eq!(session.compositor().overview_layout(), None);
}

/// The middle of the button that closes what is at `place`, on its top
/// left corner, where a titlebar's buttons stand.
fn corner(place: Rect) -> (i32, i32) {
    (place.origin.x, place.origin.y)
}

/// Moves the pointer to `at`.
fn point(session: &mut Session, (x, y): (i32, i32)) {
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
    session.step();
}

#[test]
fn the_window_picked_has_a_button_to_close_it_which_asks_its_program() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.step();
    open(&mut session);
    client.take_events();
    let (first, second) = (place(&session, "first"), place(&session, "second"));
    let ink = Theme::default().style_in(
        Part::ButtonClose,
        States::NONE.with(State::Focused),
        States::NONE.with(State::Hovered),
    );
    let ink = ink.background;
    let ink = u32::from_be_bytes([ink.alpha, ink.red, ink.green, ink.blue]);
    // A ring in the close button's colour, on its left edge.
    let ringed = |session: &mut Session, place: Rect| {
        let (x, y) = corner(place);
        session.draw().at(x - 12, y) == ink
    };
    // On the one picked as it opened, the one in front; not on the other.
    assert!(ringed(&mut session, second));
    assert!(!ringed(&mut session, first));
    // Pointed at, picked, and it has the button; still with the pointer
    // off it where nothing is, and on the button, half past the window.
    point(&mut session, middle(first));
    assert!(ringed(&mut session, first));
    assert!(!ringed(&mut session, second));
    point(&mut session, (WIDTH - 2, HEIGHT - 2));
    assert!(ringed(&mut session, first));
    let (x, y) = corner(first);
    point(&mut session, (x - 6, y - 6));
    assert!(ringed(&mut session, first));
    // Pressed: the program is asked to close the window, and the overview
    // stays.
    click(&mut session, (x - 6, y - 6));
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Close));
    assert!(session.compositor().overview_layout().is_some());
}

#[test]
fn the_button_that_closes_the_window_picked_is_drawn_as_a_button_on_what_is_checked() {
    let theme = "overview::backdrop { backdrop-filter: none; }\n\
                 overview > thumbnail:checked > button.close { background: #00ff00; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.step();
    open(&mut session);
    session.settle();
    // Inside its ring, clear of its cross.
    let (x, y) = corner(place(&session, "first"));
    let pixel = session.draw().at(x - 9, y);
    let channel = |shift: u32| pixel >> shift & 0xff;
    assert!(
        channel(8) > 200 && channel(16) < 60 && channel(0) < 60,
        "{pixel:#x}"
    );
}

#[test]
fn the_button_that_closes_comes_and_goes_as_a_menu_does_as_another_window_is_picked() {
    let theme = "overview::backdrop { backdrop-filter: none; }\n\
                 menu { transition: 100ms linear; }\n\
                 menu:state(closing) { transition: 100ms linear; }\n";
    let mut session = Session::with_config(&[("theme.css", theme)]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.step();
    open(&mut session);
    session.settle();
    let (first, second) = (place(&session, "first"), place(&session, "second"));
    // A pixel of each button's ring, on its left edge, as it is there and
    // as it is once gone.
    let ring = |place: Rect| {
        let (x, y) = corner(place);
        (x - 12, y)
    };
    let pixel = |session: &mut Session, (x, y): (i32, i32)| session.draw().at(x, y);
    let second_there = pixel(&mut session, ring(second));
    let first_none = pixel(&mut session, ring(first));
    point(&mut session, middle(first));
    session.advance(Duration::from_millis(50));
    let first_coming = pixel(&mut session, ring(first));
    let second_going = pixel(&mut session, ring(second));
    session.settle();
    let first_there = pixel(&mut session, ring(first));
    let second_none = pixel(&mut session, ring(second));
    assert_ne!(first_there, first_none, "the first's button came");
    assert_ne!(second_there, second_none, "the second's went");
    assert!(
        ![first_none, first_there].contains(&first_coming),
        "coming: {first_coming:#x}"
    );
    assert!(
        ![second_none, second_there].contains(&second_going),
        "going: {second_going:#x}"
    );
}

#[test]
fn with_a_titlebars_buttons_on_the_right_the_button_that_closes_is_on_the_top_right() {
    let config = ("config.yaml", "appearance: { buttons: right }\n");
    let mut session = Session::with_config(&[UNBLURRED, config]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.step();
    open(&mut session);
    client.take_events();
    let first = place(&session, "first");
    point(&mut session, middle(first));
    let ink = Theme::default().style_in(
        Part::ButtonClose,
        States::NONE.with(State::Focused),
        States::NONE.with(State::Hovered),
    );
    let ink = ink.background;
    let ink = u32::from_be_bytes([ink.alpha, ink.red, ink.green, ink.blue]);
    let (x, y) = corner(first);
    let right = x + i32::try_from(first.size.width).unwrap();
    let frame = session.draw();
    // A ring on its right edge, past the window's right, and none where
    // it stands at the left.
    assert_eq!(frame.at(right + 12, y), ink, "at the top right");
    assert_ne!(frame.at(x - 12, y), ink, "not at the top left");
    click(&mut session, (right + 6, y - 6));
    session.roundtrip(&mut client);
    assert!(client.take_events().contains(&Event::Close));
}

/// Presses the pointer's button at `from`, goes a little way, on to `to`,
/// and lets go there, a frame drawn at each step.
fn drag(session: &mut Session, from: (i32, i32), to: (i32, i32)) {
    let step = |session: &mut Session, (x, y): (i32, i32)| {
        let (x, y) = (f64::from(x), f64::from(y));
        session.compositor_mut().input(Input::Motion { x, y }, 0);
        session.step();
    };
    let button = |session: &mut Session, pressed| {
        let button = LEFT_BUTTON;
        session
            .compositor_mut()
            .input(Input::Button { button, pressed }, 0);
        session.step();
    };
    step(session, from);
    button(session, true);
    step(session, (from.0 + 12, from.1 + 12));
    step(session, to);
    button(session, false);
}

/// Which workspace the window called `title` is on.
fn workspace_of(session: &Session, title: &str) -> usize {
    let desktop = session.compositor().desktop();
    let listed = desktop
        .windows()
        .find(|listed| name(session, listed.window.id) == title);
    listed.map_or(usize::MAX, |listed| listed.workspace)
}

#[test]
fn a_window_dragged_onto_a_workspace_in_the_strip_goes_there_and_the_overview_stays() {
    let mut session = Session::with_config(&[UNBLURRED, ("config.yaml", FOUR_WORKSPACES)]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.advance(Duration::from_secs(1));
    open(&mut session);
    let first = place(&session, "first");
    let strip = session.compositor().overview_layout().unwrap().workspaces;

    // Carried, the window goes with the pointer.
    let from = middle(first);
    point(&mut session, from);
    let press = |session: &mut Session, pressed| {
        let button = LEFT_BUTTON;
        session
            .compositor_mut()
            .input(Input::Button { button, pressed }, 0);
        session.step();
    };
    press(&mut session, true);
    point(&mut session, (from.0 + 30, from.1 + 20));
    let carried = place(&session, "first");
    assert_eq!(
        (
            carried.origin.x - first.origin.x,
            carried.origin.y - first.origin.y
        ),
        (30, 20),
        "with the pointer"
    );
    // Let go on the third workspace: it is there, the second where it was,
    // and the overview still open on the first.
    point(&mut session, middle(strip[2].0));
    press(&mut session, false);
    assert_eq!(workspace_of(&session, "first"), 2);
    assert_eq!(workspace_of(&session, "second"), 0);
    let desktop = session.compositor().desktop();
    assert_eq!(desktop.active_workspace(), 0);
    assert!(
        session.compositor().overview_layout().is_some(),
        "still open"
    );
    assert_eq!(place(&session, "first"), Rect::default(), "gone from it");
}

#[test]
fn a_window_dragged_onto_the_plus_goes_to_a_new_workspace_of_its_own() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.advance(Duration::from_secs(1));
    open(&mut session);
    let add = session.compositor().overview_layout().unwrap().add.unwrap();
    let count = session.compositor().desktop().workspace_count();
    let first = middle(place(&session, "first"));
    drag(&mut session, first, middle(add));
    assert_eq!(session.compositor().desktop().workspace_count(), count + 1);
    assert_eq!(workspace_of(&session, "first"), count, "on the new one");
    assert_eq!(session.compositor().desktop().active_workspace(), 0);
    let layout = session.compositor().overview_layout().unwrap();
    assert!(
        layout.add.is_some(),
        "and the plus stays, as the new one is not empty"
    );
}

#[test]
fn a_window_dropped_on_nothing_goes_back_and_a_press_that_hardly_moves_goes_to_it() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.advance(Duration::from_secs(1));
    open(&mut session);
    let first = place(&session, "first");
    // Dropped where there is nothing: nothing changes, and the overview
    // stays open, the window back where it was.
    drag(&mut session, middle(first), (WIDTH - 4, HEIGHT / 2));
    assert!(
        session.compositor().overview_layout().is_some(),
        "still open"
    );
    assert_eq!(workspace_of(&session, "first"), 0);
    assert_eq!(place(&session, "first"), first, "back where it was");
    // Pressed on a desktop in the strip and let go off it, on a window:
    // nothing, the window not gone to.
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    drag(&mut session, middle(strip[0].0), middle(first));
    session.advance(GLIDE);
    assert!(session.compositor().overview_layout().is_some(), "nothing");
    // Pressed and let go a few units off: it is a click, and goes to it.
    let (x, y) = middle(first);
    point(&mut session, (x, y));
    let button = LEFT_BUTTON;
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: true,
        },
        0,
    );
    point(&mut session, (x + 3, y + 2));
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: false,
        },
        0,
    );
    session.step();
    session.advance(GLIDE);
    assert!(session.compositor().overview_layout().is_none(), "gone to");
}

#[test]
fn a_window_carried_shows_no_button_to_close_it_and_escape_forgets_it() {
    let mut session = Session::with_config(&[UNBLURRED]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.advance(Duration::from_secs(1));
    open(&mut session);
    let ink = Theme::default().style_in(
        Part::ButtonClose,
        States::NONE.with(State::Focused),
        States::NONE.with(State::Hovered),
    );
    let ink = ink.background;
    let ink = u32::from_be_bytes([ink.alpha, ink.red, ink.green, ink.blue]);
    let ringed = |session: &mut Session, place: Rect| {
        let (x, y) = corner(place);
        session.draw().at(x - 12, y) == ink
    };
    let first = place(&session, "first");
    point(&mut session, middle(first));
    assert!(ringed(&mut session, first), "picked, it has one");
    let button = LEFT_BUTTON;
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: true,
        },
        0,
    );
    let (x, y) = middle(first);
    point(&mut session, (x + 30, y + 20));
    let carried = place(&session, "first");
    assert!(!ringed(&mut session, carried), "carried, it has none");
    // Escape while it is carried: the overview closes, and opened again
    // a click goes to the window clicked, carrying nothing.
    tap(&mut session, key::ESCAPE);
    session.advance(GLIDE);
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: false,
        },
        0,
    );
    open(&mut session);
    let second = middle(place(&session, "second"));
    click(&mut session, second);
    session.advance(GLIDE);
    assert!(session.compositor().overview_layout().is_none(), "gone to");
    assert_eq!(workspace_of(&session, "first"), 0);
}

/// How much of the screen is the red of the window `first`, seen through
/// as it may be: red well over green and blue.
fn reddened(session: &mut Session) -> usize {
    let frame = session.draw();
    (0..HEIGHT)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let pixel = frame.at(x, y);
            let (red, green, blue) = ((pixel >> 16) & 0xff, (pixel >> 8) & 0xff, pixel & 0xff);
            red > green + 0x40 && red > blue + 0x40
        })
        .count()
}

/// A session with `first` and `second`, the overview open on them, and
/// the pointer's button down on `first` and carried a little way.
fn carrying(files: &[(&str, &str)]) -> (Session, Client, usize) {
    let mut session = Session::with_config(files);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.advance(Duration::from_secs(1));
    open(&mut session);
    let whole = reddened(&mut session);
    let (x, y) = middle(place(&session, "first"));
    point(&mut session, (x, y));
    let button = LEFT_BUTTON;
    session.compositor_mut().input(
        Input::Button {
            button,
            pressed: true,
        },
        0,
    );
    point(&mut session, (x + 20, y + 10));
    (session, client, whole)
}

#[test]
fn a_window_carried_shrinks_about_the_pointer_and_fades_and_let_go_on_nothing_glides_back() {
    let (mut session, _client, whole) = carrying(&[UNBLURRED]);
    // Drawn again a frame on while it shrinks and while it glides back,
    // the pointer still; and nothing more once each is done.
    let soon = |session: &Session| {
        let due = session.compositor().deadline();
        due.is_some_and(|due| due <= session.now + Duration::from_millis(20))
    };
    let red = reddened(&mut session);
    assert!(red > whole * 3 / 4, "setting out at its size");
    assert!(soon(&session), "drawn again as it shrinks");
    session.advance(GLIDE);
    session.advance(GLIDE);
    let small = reddened(&mut session);
    assert!(
        small < whole / 3,
        "smaller than a strip's: {small} of {whole}"
    );
    assert!(!soon(&session), "and not once it has");
    // Let go where nothing is: still small as it sets out, then back.
    point(&mut session, (WIDTH - 4, HEIGHT / 2));
    let button = LEFT_BUTTON;
    let release = Input::Button {
        button,
        pressed: false,
    };
    session.compositor_mut().input(release, 0);
    session.step();
    assert!(reddened(&mut session) < whole / 2, "gliding back");
    assert!(soon(&session), "drawn again as it glides back");
    session.advance(GLIDE);
    session.advance(GLIDE);
    assert!(reddened(&mut session) > whole * 3 / 4, "back, at its size");
    assert!(!soon(&session), "and not once it is");
}

#[test]
fn with_motion_reduced_a_window_carried_is_small_at_once() {
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let (mut session, _client, whole) = carrying(&[UNBLURRED, reduced]);
    assert!(reddened(&mut session) < whole / 3, "small at once");
}

#[test]
fn a_workspace_closed_from_the_strip_gives_its_windows_to_the_one_before_but_not_the_last() {
    let mut session = Session::with_config(&[UNBLURRED, ("config.yaml", FOUR_WORKSPACES)]);
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.compositor_mut().perform(&Action::NextWorkspace);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.advance(Duration::from_secs(1));
    open(&mut session);
    let count = session.compositor().desktop().workspace_count();
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    // The second, which is shown: its button, and pressed, gone, its
    // window on the first, which is shown, and the overview still open.
    point(&mut session, middle(strip[1].0));
    let (x, y) = corner(strip[1].0);
    click(&mut session, (x - 6, y - 6));
    let desktop = session.compositor().desktop();
    assert_eq!(desktop.workspace_count(), count - 1);
    assert_eq!(desktop.active_workspace(), 0);
    assert!(desktop.windows().all(|listed| listed.workspace == 0));
    assert!(session.compositor().overview_layout().is_some());
    // Down to the last: none to close it with, the press goes to it.
    for _ in 0..count {
        let strip = session.compositor().overview_layout().unwrap().workspaces;
        if strip.len() < 2 {
            break;
        }
        point(&mut session, middle(strip[1].0));
        let (x, y) = corner(strip[1].0);
        click(&mut session, (x - 6, y - 6));
    }
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    assert_eq!(strip.len(), 1);
    point(&mut session, middle(strip[0].0));
    let (x, y) = corner(strip[0].0);
    click(&mut session, (x + 2, y + 2));
    assert_eq!(session.compositor().desktop().workspace_count(), 1);
}

#[test]
fn the_close_button_is_glass_with_a_small_cross_in_the_middle_of_it() {
    let mut session = Session::with_config(&[UNBLURRED]);
    session.blurring();
    let mut client = session.connect();
    session.open(&mut client, "first", (180, 120), RED);
    session.open(&mut client, "second", (180, 120), BLUE);
    session.step();
    open(&mut session);
    drop(session.draw());
    // The second picked as it opened; the first pointed at, its button,
    // and its glass.
    let first = place(&session, "first");
    let before = session.compositor().blurs();
    point(&mut session, middle(first));
    let frame = session.draw();
    assert!(
        session.compositor().blurs() > before,
        "what is behind it blurred"
    );
    let ink = Theme::default().style_in(
        Part::ButtonClose,
        States::NONE.with(State::Focused),
        States::NONE.with(State::Hovered),
    );
    let ink = ink.background;
    let red = |pixel: u32| (pixel >> 16) & 0xff;
    let (x, y) = corner(first);
    // Its cross through the middle, and not reaching far from it.
    assert!(red(frame.at(x, y)).abs_diff(u32::from(ink.red)) < 0x30);
    assert!(red(frame.at(x - 6, y - 6)).abs_diff(u32::from(ink.red)) > 0x30);
}

#[test]
fn a_press_on_a_window_goes_to_it_as_it_is_let_go_and_not_if_let_go_off_it() {
    let (mut session, _client) = three(&[UNBLURRED]);
    open(&mut session);
    let (one, two) = (
        middle(place(&session, "one")),
        middle(place(&session, "two")),
    );
    let at = |(x, y): (i32, i32)| Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    let button = |pressed| Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(at(one), 0);
    session.compositor_mut().input(button(true), 0);
    session.advance(GLIDE);
    assert!(
        session.compositor().overview_layout().is_some(),
        "open while held"
    );
    // Slid onto another and let go: nothing, and still open.
    session.compositor_mut().input(at(two), 0);
    session.compositor_mut().input(button(false), 0);
    session.advance(GLIDE);
    assert!(
        session.compositor().overview_layout().is_some(),
        "let go off it"
    );
    // Pressed and let go on it, it is gone to.
    click(&mut session, one);
    session.advance(GLIDE);
    assert_eq!(session.compositor().overview_layout(), None);
    assert_eq!(focused(&session).as_deref(), Some("one"));
}

/// Four desktops, `one` and `two` on the first and `video` full screen on
/// a workspace of its own after it, the first shown, and the overview
/// open on it.
fn beside_a_fullscreen_window() -> (Session, Client) {
    let mut session = Session::with_config(&[UNBLURRED, ("config.yaml", FOUR_WORKSPACES)]);
    let mut client = session.connect();
    session.open(&mut client, "one", (180, 120), RED);
    session.open(&mut client, "two", (180, 120), GREEN);
    session.open(&mut client, "video", (180, 120), BLUE);
    session.compositor_mut().perform(&Action::Fullscreen);
    session.settle();
    let first = WorkspaceNumber::clamped(1);
    session.compositor_mut().perform(&Action::Workspace(first));
    session.advance(Duration::from_secs(1));
    open(&mut session);
    (session, client)
}

/// The workspace of the overview's screen at `at` in the strip: whether
/// it is a desktop, and the windows it was made for.
fn strip_entry(session: &Session, at: usize) -> (bool, Vec<String>) {
    let desktop = session.compositor().desktop();
    let place = desktop
        .workspaces()
        .filter(|place| place.output == 0)
        .nth(at);
    place.map_or_default(|place| {
        let tiles = place.tiles.iter().map(|id| name(session, *id));
        (place.desktop.is_some(), tiles.collect())
    })
}

#[test]
fn a_fullscreen_windows_workspace_is_in_the_strip_after_the_one_it_came_from_and_gone_to_by_a_click()
 {
    let (mut session, _client) = beside_a_fullscreen_window();
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    assert_eq!(strip.len(), 5, "four desktops and the video's");
    assert_eq!(strip_entry(&session, 1), (false, vec!["video".to_owned()]));
    // Drawn with its window filling it.
    let (x, y) = middle(strip[1].0);
    assert_eq!(session.draw().at(x, y), BLUE);

    click(&mut session, (x, y));
    assert_eq!(session.compositor().desktop().active_workspace(), 1);
    let (places, _) = shown(&session).unwrap();
    let names: Vec<&str> = places.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names, ["video"], "still open, on the video's");
    // The desktop after it is the second still.
    click(&mut session, middle(strip[2].0));
    let desktop = session.compositor().desktop();
    assert_eq!(desktop.active_workspace(), 2);
    assert_eq!(strip_entry(&session, 2), (true, vec![]));
}

#[test]
fn a_fullscreen_windows_workspace_has_no_button_to_close_it_and_a_press_there_goes_to_it() {
    let (mut session, _client) = beside_a_fullscreen_window();
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    // Where a desktop's would be, past its corner, what was there before.
    let (x, y) = corner(strip[1].0);
    let before = session.draw().at(x - 6, y - 6);
    point(&mut session, middle(strip[1].0));
    session.advance(GLIDE);
    assert_eq!(session.draw().at(x - 6, y - 6), before, "no button drawn");
    click(&mut session, (x + 2, y + 2));
    let desktop = session.compositor().desktop();
    assert_eq!(desktop.active_workspace(), 1, "gone to, not closed");
    assert_eq!(strip_entry(&session, 1), (false, vec!["video".to_owned()]));
}

#[test]
fn a_fullscreen_windows_workspace_is_not_carried_along_the_strip_but_goes_with_its_desktop() {
    let (mut session, _client) = beside_a_fullscreen_window();
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    // Pressed and carried to the last desktop's place, nothing moves.
    pointer(&mut session, middle(strip[1].0), Some(true));
    pointer(&mut session, middle(strip[4].0), None);
    session.advance(GLIDE);
    assert_eq!(
        strip_now(&session),
        strip.iter().map(|(rect, _)| *rect).collect::<Vec<_>>()
    );
    pointer(&mut session, middle(strip[4].0), Some(false));
    assert_eq!(strip_entry(&session, 1), (false, vec!["video".to_owned()]));
    // Nor is it gone to, carried away and back, as a desktop is not.
    pointer(&mut session, middle(strip[1].0), Some(true));
    pointer(&mut session, middle(strip[4].0), None);
    pointer(&mut session, middle(strip[1].0), Some(false));
    assert_eq!(session.compositor().desktop().active_workspace(), 0);

    // The first carried to the third's place: the video's goes with it,
    // drawn beside it as it would be, and after it once let go.
    pointer(&mut session, middle(strip[0].0), Some(true));
    pointer(&mut session, middle(strip[3].0), None);
    session.advance(GLIDE);
    let now = strip_now(&session);
    assert_eq!(
        now[1], strip[3].0,
        "the video's after the place it would go"
    );
    assert_eq!(now[2], strip[0].0, "the second aside");
    pointer(&mut session, middle(strip[3].0), Some(false));
    let desktop = session.compositor().desktop();
    let kinds: Vec<bool> = (0..5).map(|at| strip_entry(&session, at).0).collect();
    assert_eq!(kinds, [true, true, true, false, true]);
    assert_eq!(strip_entry(&session, 3).1, ["video"]);
    assert_eq!(
        desktop
            .windows()
            .filter(|listed| listed.workspace == 2)
            .count(),
        2
    );
}

#[test]
fn a_window_dropped_on_a_fullscreen_windows_workspace_takes_half_while_there_is_room() {
    let (mut session, _client) = beside_a_fullscreen_window();
    let strip = session.compositor().overview_layout().unwrap().workspaces;
    // On the desktop it is on, it goes back there, gliding.
    let one = place(&session, "one");
    drag(&mut session, middle(one), middle(strip[0].0));
    let (x, y) = middle(one);
    assert_ne!(
        session.draw().at(x, y),
        RED,
        "gliding back from where it was let go"
    );
    session.advance(GLIDE);
    assert_eq!(session.draw().at(x, y), RED, "back where it was");

    let one = middle(one);
    drag(&mut session, one, middle(strip[1].0));
    assert_eq!(strip_entry(&session, 1).1, ["video", "one"]);
    let desktop = session.compositor().desktop();
    assert_eq!(desktop.active_workspace(), 0, "what is shown stays");
    assert!(
        session.compositor().overview_layout().is_some(),
        "still open"
    );

    // Both halves taken: the next goes back where it was.
    session.advance(GLIDE);
    let two = place(&session, "two");
    drag(&mut session, middle(two), middle(strip[1].0));
    assert_eq!(workspace_of(&session, "two"), 0);
    let (x, y) = middle(two);
    assert_ne!(
        session.draw().at(x, y),
        GREEN,
        "gliding back from where it was let go"
    );
    session.advance(GLIDE);
    assert_eq!(place(&session, "two"), two);
    assert_eq!(session.draw().at(x, y), GREEN, "back where it was");
}
