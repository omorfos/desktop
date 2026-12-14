//! An application's window, as `omorfos_shell::window` makes it, against
//! the compositor: framed, sized, closed, and told of the pointer and the
//! keyboard.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::os::unix::net::UnixStream;

use omorfos::{Input, Scale};
use omorfos_config::{Color, Part, State, States, Theme};
use omorfos_shell::typing::Key;
use omorfos_shell::window::{Asked, Event, Frame, Globals, Ground, Kept, Pointer, Ready, Window};
use omorfos_ui::{Canvas, Pointing};
use smithay::input::keyboard::Keycode;
use wayland_client::protocol::{
    wl_buffer, wl_callback, wl_compositor, wl_keyboard, wl_pointer, wl_region, wl_registry,
    wl_seat, wl_shm, wl_shm_pool, wl_surface,
};
use wayland_client::{
    Connection, Dispatch, EventQueue, QueueHandle, WEnum, delegate_dispatch, delegate_noop,
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1, ext_background_effect_surface_v1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1, wp_fractional_scale_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols::xdg::decoration::zv1::client::{
    zxdg_decoration_manager_v1, zxdg_toplevel_decoration_v1,
};
use wayland_protocols::xdg::shell::client::{xdg_surface, xdg_toplevel, xdg_wm_base};

use crate::common::{HEIGHT, Session, WIDTH};
use crate::cursors::{color_at, pointer_at, theme};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED, shaded};

/// The default theme's frame: a 1 unit border and a 48 unit titlebar.
const BORDER: i32 = 1;
const TITLEBAR: i32 = 48;

/// The middle of the close button of a frame whose corner is the screen's.
const CLOSE: (i32, i32) = (20, 24);

const LEFT_BUTTON: u32 = 0x110;
/// The key that is A, as XKB numbers it, and as the compositor tells it.
const A: Keycode = Keycode::new(38);
const A_CODE: u32 = 30;

/// The red the program fills its window with.
const FILL: Color = Color {
    red: 0xff,
    green: 0,
    blue: 0,
    alpha: 0xff,
};

/// What a program offers its window of what the compositor offers: all
/// of it, or all but what frames it or shapes the pointer; and whether it
/// stands on the glass of its titlebar, as omorfos's own windows do, and
/// is offered what blurs what is behind it, or is filled with red.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Offered {
    framed: bool,
    shaped: bool,
    glass: bool,
}

const EVERYTHING: Offered = Offered {
    framed: true,
    shaped: true,
    glass: false,
};

/// All of it, and the window standing on its titlebar's glass.
const GLASS: Offered = Offered {
    glass: true,
    ..EVERYTHING
};

/// A program with one window, which it fills with red each time it is to
/// be drawn.
struct Program {
    connection: Connection,
    queue: EventQueue<App>,
    app: App,
}

/// What the program's connection's events act on.
struct App {
    window: Window,
    offered: Offered,
    /// How the compositor looks, which the window's ground is worked out
    /// from, as an application of omorfos's own reads it.
    theme: Theme,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    shell: Option<xdg_wm_base::XdgWmBase>,
    viewporter: Option<wp_viewporter::WpViewporter>,
    scales: Option<wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1>,
    decorations: Option<zxdg_decoration_manager_v1::ZxdgDecorationManagerV1>,
    shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    effects: Option<ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1>,
    /// Whether the compositor has said everything it offers.
    listed: bool,
    shown: bool,
}

impl AsMut<Window> for App {
    fn as_mut(&mut self) -> &mut Window {
        &mut self.window
    }
}

impl Program {
    /// Connects a program of no role, as an ordinary one is, with a
    /// window 200 by 100.
    fn connect(session: &mut Session, offered: Offered) -> Self {
        let (ours, theirs) = UnixStream::pair().unwrap();
        session
            .compositor_mut()
            .insert_client(ours, omorfos::Roles::NONE)
            .unwrap();
        let connection = Connection::from_socket(theirs).unwrap();
        let queue = connection.new_event_queue();
        connection.display().get_registry(&queue.handle(), ());
        connection.display().sync(&queue.handle(), ());
        let window = Window::new(Asked {
            title: "Tasks".to_owned(),
            app_id: "omorfos-tasks".to_owned(),
            size: (200, 100),
            least: (120, 60),
        });
        let theme = session.compositor().config().theme.clone();
        Self {
            connection,
            queue,
            app: App {
                window,
                offered,
                theme,
                compositor: None,
                shm: None,
                shell: None,
                viewporter: None,
                scales: None,
                decorations: None,
                shapes: None,
                effects: None,
                listed: false,
                shown: false,
            },
        }
    }

    /// Takes in what the compositor said, shows the window once it has
    /// said what it offers, draws it if it is to be, and says what
    /// happened to it.
    fn turn(&mut self) -> Vec<Event> {
        if let Some(guard) = self.queue.prepare_read() {
            guard.read().unwrap();
        }
        self.queue.dispatch_pending(&mut self.app).unwrap();
        let app = &mut self.app;
        if app.listed && !app.shown {
            let globals = Globals {
                compositor: app.compositor.as_ref().unwrap(),
                shell: app.shell.as_ref().unwrap(),
                viewporter: app.viewporter.as_ref().unwrap(),
                scales: app.scales.as_ref(),
                decorations: app.decorations.as_ref().filter(|_| app.offered.framed),
                shapes: app.shapes.as_ref().filter(|_| app.offered.shaped),
                effects: app.effects.as_ref().filter(|_| app.offered.glass),
            };
            app.window.show(globals, &self.queue.handle());
            app.shown = true;
        }
        let events: Vec<Event> = app.window.events().collect();
        if events.contains(&Event::Draw) {
            let (width, height) = app.window.size();
            let mut canvas = Canvas::scaled(width, height, app.window.scale());
            let fill = if app.offered.glass {
                app.window.ground().color(&app.theme)
            } else {
                FILL
            };
            canvas.fill((0, 0, width, height), fill);
            let shm = app.shm.as_ref().unwrap();
            app.window
                .draw(shm, &canvas, &[], &self.queue.handle())
                .unwrap();
        }
        self.connection.flush().unwrap();
        events
    }

    /// Lets the program and the compositor talk until they have nothing
    /// more to say to each other, and says what happened to the window.
    fn settle(&mut self, session: &mut Session) -> Vec<Event> {
        let mut events = Vec::new();
        for _ in 0..20 {
            events.extend(self.turn());
            session.step();
        }
        events
    }
}

/// The program's window, opened and drawn in `session`, with what is
/// `offered` of what the compositor offers.
fn opened(session: &mut Session, offered: Offered) -> (Program, Vec<Event>) {
    let mut program = Program::connect(session, offered);
    let events = program.settle(session);
    (program, events)
}

fn input(session: &mut Session, input: Input) {
    session.compositor_mut().input(input, 0);
}

fn point(session: &mut Session, (x, y): (i32, i32)) {
    let (x, y) = (f64::from(x), f64::from(y));
    input(session, Input::Motion { x, y });
}

fn click(session: &mut Session, at: (i32, i32)) {
    point(session, at);
    for pressed in [true, false] {
        input(
            session,
            Input::Button {
                button: LEFT_BUTTON,
                pressed,
            },
        );
    }
    session.step();
}

fn frame(session: &Session) -> omorfos_core::Frame<'_> {
    session.compositor().desktop().frames().next().unwrap()
}

#[test]
fn a_window_is_framed_by_the_compositor_with_its_own_picture_under_the_titlebar() {
    let mut session = Session::new();
    let (program, events) = opened(&mut session, EVERYTHING);

    assert_eq!(events.first(), Some(&Event::Draw), "{events:?}");
    assert_eq!(program.app.window.frame(), Frame::Compositor);
    // Told nothing of its size at first, it is its own.
    assert_eq!(program.app.window.size(), (200, 100));
    let frame = frame(&session);
    assert!(frame.decoration.is_some());
    let client = frame.client();
    assert_eq!((client.size.width, client.size.height), (200, 100));
    let desktop = session.compositor().desktop();
    let named = desktop.focused().and_then(|id| desktop.window(id)).unwrap();
    assert_eq!(
        (named.app_id.as_str(), named.title.as_str()),
        ("omorfos-tasks", "Tasks")
    );
    assert_eq!((named.least.width, named.least.height), (120, 60));

    let picture = session.draw();
    let bar = picture.at(150, TITLEBAR / 2);
    assert_ne!(bar, RED, "the titlebar is the compositor's");
    assert_ne!(bar, BACKGROUND);
    assert_eq!(picture.at(BORDER, TITLEBAR), RED, "the window under it");
    assert_eq!(picture.at(BORDER + 199, TITLEBAR + 50), RED, "to its edge");
    assert_eq!(picture.at(BORDER + 100, TITLEBAR + 99), RED, "its last row");
}

#[test]
fn at_a_scale_of_two_a_window_is_drawn_at_it_under_a_titlebar_twice_as_tall() {
    let mut session = Session::new();
    session.suggest_scale(Scale::new(2.0));
    session.step();
    let (program, _) = opened(&mut session, EVERYTHING);

    assert_eq!(program.app.window.scale(), Scale::new(2.0));
    assert_eq!(program.app.window.size(), (200, 100), "in units");
    let picture = session.draw();
    let bar = picture.at(300, 93);
    assert_ne!(bar, RED);
    assert_ne!(bar, BACKGROUND);
    assert_eq!(picture.at(300, 96), RED, "the window under 96 pixels");
    assert_eq!(picture.at(2 + 399, 96 + 100), RED, "400 pixels across");
    assert_eq!(picture.at(2 + 200, 96 + 199), RED, "200 down");
    let under = picture.at(2 + 200, 96 + 206);
    assert!(shaded(under, BACKGROUND), "and no further: {under:#x}");
}

#[test]
fn a_size_the_compositor_gives_is_the_size_drawn_at_and_given_back_it_is_its_own() {
    let mut session = Session::new();
    let (mut program, _) = opened(&mut session, EVERYTHING);

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Maximize);
    let events = program.settle(&mut session);
    assert!(events.contains(&Event::Draw), "{events:?}");
    let told = program.app.window.size();
    assert!(
        told.0 > 600 && told.1 > 400,
        "the screen's, less the frame: {told:?}"
    );
    let client = frame(&session).client();
    assert_eq!((client.size.width, client.size.height), told);
    assert_eq!(session.draw().at(WIDTH - 20, HEIGHT - 20), RED);

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Maximize);
    program.settle(&mut session);
    assert_eq!(program.app.window.size(), (200, 100));
    let client = frame(&session).client();
    assert_eq!((client.size.width, client.size.height), (200, 100));
}

#[test]
fn the_titlebars_close_button_asks_the_program_to_close_and_closing_takes_the_window_away() {
    let mut session = Session::new();
    let (mut program, _) = opened(&mut session, EVERYTHING);

    click(&mut session, CLOSE);
    let events = program.settle(&mut session);
    assert!(events.contains(&Event::Closed), "{events:?}");
    assert_eq!(
        session.compositor().desktop().frames().count(),
        1,
        "until it does"
    );

    program.app.window.close();
    program.settle(&mut session);
    assert_eq!(session.compositor().desktop().frames().count(), 0);
}

#[test]
fn the_pointer_over_the_window_reaches_the_program_in_its_own_units() {
    let mut session = Session::new();
    let (mut program, _) = opened(&mut session, EVERYTHING);

    point(&mut session, (50, 80));
    point(&mut session, (60, 90));
    input(
        &mut session,
        Input::Button {
            button: LEFT_BUTTON,
            pressed: true,
        },
    );
    input(
        &mut session,
        Input::Button {
            button: LEFT_BUTTON,
            pressed: false,
        },
    );
    input(
        &mut session,
        Input::Scroll {
            horizontal: 0.0,
            vertical: 15.0,
        },
    );
    input(
        &mut session,
        Input::Scroll {
            horizontal: -10.0,
            vertical: 0.0,
        },
    );
    point(&mut session, (50, 20));
    let pointed: Vec<Pointer> = program
        .settle(&mut session)
        .into_iter()
        .filter_map(|event| match event {
            Event::Pointer(pointer) => Some(pointer),
            _ => None,
        })
        .collect();

    let (x, y) = (f64::from(50 - BORDER), f64::from(80 - TITLEBAR));
    assert_eq!(
        pointed,
        [
            Pointer::Entered(x, y),
            Pointer::Moved(x + 10.0, y + 10.0),
            Pointer::Button {
                button: LEFT_BUTTON,
                pressed: true
            },
            Pointer::Button {
                button: LEFT_BUTTON,
                pressed: false
            },
            Pointer::Scrolled {
                across: 0.0,
                down: 15.0
            },
            Pointer::Scrolled {
                across: -10.0,
                down: 0.0
            },
            Pointer::Left,
        ]
    );
}

#[test]
fn keys_reach_the_window_with_the_keyboard_as_every_field_of_the_shell_reads_them() {
    let mut session = Session::new();
    let (mut program, events) = opened(&mut session, EVERYTHING);
    assert!(events.contains(&Event::Focused(true)), "{events:?}");

    for pressed in [true, false] {
        input(&mut session, Input::Key { code: A, pressed });
    }
    let events = program.settle(&mut session);
    assert!(
        events.contains(&Event::Key {
            key: Key::Typed("a".to_owned()),
            code: A_CODE
        }),
        "{events:?}"
    );
    assert!(events.contains(&Event::Released(A_CODE)), "{events:?}");

    // With Shift held, as the compositor says it is, it types A.
    input(
        &mut session,
        Input::Key {
            code: crate::common::key::SHIFT,
            pressed: true,
        },
    );
    input(
        &mut session,
        Input::Key {
            code: A,
            pressed: true,
        },
    );
    let events = program.settle(&mut session);
    assert!(
        events.contains(&Event::Key {
            key: Key::Typed("A".to_owned()),
            code: A_CODE
        }),
        "{events:?}"
    );

    for code in [A, crate::common::key::SHIFT] {
        input(
            &mut session,
            Input::Key {
                code,
                pressed: false,
            },
        );
    }
    program.settle(&mut session);

    // Another window opened takes the keyboard from it.
    let mut other = session.connect();
    session.open(&mut other, "other", (100, 100), BLUE);
    let events = program.settle(&mut session);
    assert!(events.contains(&Event::Focused(false)), "{events:?}");
}

#[test]
fn where_the_compositor_is_not_asked_for_a_frame_the_window_has_none() {
    let mut session = Session::new();
    let offered = Offered {
        framed: false,
        ..EVERYTHING
    };
    let (program, _) = opened(&mut session, offered);

    assert_eq!(program.app.window.frame(), Frame::Own);
    assert_eq!(frame(&session).decoration, None);
    let picture = session.draw();
    assert_eq!(picture.at(0, 0), RED);
    assert_eq!(picture.at(199, 99), RED);
}

#[test]
fn a_window_the_compositor_says_is_to_draw_its_own_frame_is_left_without_one() {
    let rules = "rules:\n  - match: { app_id: omorfos-tasks }\n    decorations: false\n";
    let mut session = Session::with_config(&[("rules.yaml", rules)]);
    let (program, _) = opened(&mut session, EVERYTHING);

    assert_eq!(program.app.window.frame(), Frame::Own);
    assert_eq!(frame(&session).decoration, None);
    assert_eq!(session.draw().at(0, 0), RED);
}

#[test]
fn nothing_is_put_on_the_window_before_the_compositor_has_said_it_may_be() {
    let mut session = Session::new();
    let mut program = Program::connect(&mut session, EVERYTHING);
    // Shown, and not yet told anything.
    program.turn();
    session.step();
    program.turn();
    assert!(program.app.shown);
    let canvas = Canvas::new(200, 100);
    let shm = program.app.shm.clone().unwrap();
    let handle = program.queue.handle();
    let window = &mut program.app.window;
    window.draw(&shm, &canvas, &[], &handle).unwrap();
    program.connection.flush().unwrap();
    session.step();
    assert_eq!(session.compositor().desktop().frames().count(), 0);

    program.settle(&mut session);
    // A picture that cannot be handed over leaves the one there.
    let empty = Canvas::new(0, 0);
    let drawn = program.app.window.draw(&shm, &empty, &[], &handle);
    assert_eq!(drawn.unwrap_err().kind(), std::io::ErrorKind::InvalidInput);
    assert_eq!(session.draw().at(BORDER + 10, TITLEBAR + 10), RED);
}

#[test]
fn a_window_drawn_in_part_shows_each_change_where_it_was_made_as_its_pictures_are_used_again() {
    let mut session = Session::new();
    let (mut program, _) = opened(&mut session, EVERYTHING);
    let shm = program.app.shm.clone().unwrap();
    let handle = program.queue.handle();
    let mut canvas = Canvas::new(200, 100);
    canvas.fill((0, 0, 200, 100), FILL);
    // A square more each time, and only it said to have changed: more
    // pictures than the window keeps, each written again where it is
    // behind, as each is put on the window in turn.
    let shades = [BLUE, GREEN, 0xff00_ffff, 0xffff_00ff, 0xffff_ff00, BLUE];
    let colour = |argb: u32| {
        let [blue, green, red, _] = argb.to_le_bytes();
        Color::rgb(red, green, blue)
    };
    for (step, shade) in (0..).zip(shades) {
        let square = (step * 30 + 10, 20, 20, 20);
        canvas.fill(square, colour(shade));
        let window = &mut program.app.window;
        window.draw(&shm, &canvas, &[square], &handle).unwrap();
        program.connection.flush().unwrap();
        let events = program.settle(&mut session);
        assert!(!events.contains(&Event::Draw), "drawn by the test alone");
        let picture = session.draw();
        let at = |x: i32| picture.at(BORDER + x, TITLEBAR + 30);
        for (made, shade) in (0..=step).zip(shades) {
            assert_eq!(at(made * 30 + 20), shade, "square {made} after {step}");
            assert_eq!(at(made * 30 + 35), RED, "beside square {made} after {step}");
        }
        assert_eq!(picture.at(BORDER + 100, TITLEBAR + 80), RED, "under them");
    }
}

#[test]
fn a_window_drawn_before_its_pictures_come_back_or_at_another_size_shows_what_it_drew_last() {
    let mut session = Session::new();
    let (mut program, _) = opened(&mut session, EVERYTHING);
    let shm = program.app.shm.clone().unwrap();
    let handle = program.queue.handle();
    let mut canvas = Canvas::new(200, 100);
    canvas.fill((0, 0, 200, 100), FILL);
    let squares = [Color::rgb(0, 0, 255), Color::rgb(0, 255, 0)];
    // Four drawn before the compositor has taken any: more than the window
    // keeps, the one over goes once it is given back.
    for step in 0..4 {
        let square = (step * 30 + 10, 20, 20, 20);
        canvas.fill(square, squares[0]);
        let window = &mut program.app.window;
        window.draw(&shm, &canvas, &[square], &handle).unwrap();
    }
    program.connection.flush().unwrap();
    program.settle(&mut session);
    let picture = session.draw();
    for step in 0..4 {
        assert_eq!(
            picture.at(BORDER + step * 30 + 20, TITLEBAR + 30),
            BLUE,
            "{step}"
        );
    }
    // Drawn again in part, into one given back, behind all four.
    let square = (130, 60, 20, 20);
    canvas.fill(square, squares[1]);
    let window = &mut program.app.window;
    window.draw(&shm, &canvas, &[square], &handle).unwrap();
    program.settle(&mut session);
    let picture = session.draw();
    assert_eq!(picture.at(BORDER + 140, TITLEBAR + 70), GREEN);
    for step in 0..4 {
        assert_eq!(
            picture.at(BORDER + step * 30 + 20, TITLEBAR + 30),
            BLUE,
            "{step}"
        );
    }
    // At another size, those kept are of no use: let go of, and the new
    // picture shown whole, fitted to the window.
    let mut wide = Canvas::new(240, 100);
    wide.fill((0, 0, 240, 100), squares[1]);
    let window = &mut program.app.window;
    window.draw(&shm, &wide, &[], &handle).unwrap();
    program.settle(&mut session);
    let picture = session.draw();
    assert_eq!(picture.at(BORDER + 20, TITLEBAR + 30), GREEN);
    assert_eq!(picture.at(BORDER + 190, TITLEBAR + 90), GREEN);
}

#[test]
fn the_pointer_takes_the_shape_the_window_asks_for_each_time_it_comes_onto_it() {
    let mut session = Session::new();
    theme(&mut session);
    let (mut program, _) = opened(&mut session, EVERYTHING);
    assert_eq!(pointer_at(&mut session, 50, 80), GREEN, "the ordinary one");
    program.settle(&mut session);

    program.app.window.point_as(Pointing::Text);
    program.settle(&mut session);
    assert_eq!(color_at(&mut session, 50, 80), BLUE);

    // Over the titlebar it is the compositor's, whatever the window asks
    // meanwhile, and back over the window the window's again, though it
    // has not asked again.
    assert_eq!(pointer_at(&mut session, 150, 20), GREEN);
    program.settle(&mut session);
    program.app.window.point_as(Pointing::Arrow);
    program.app.window.point_as(Pointing::Text);
    program.settle(&mut session);
    assert_eq!(color_at(&mut session, 150, 20), GREEN);
    assert_eq!(
        pointer_at(&mut session, 50, 80),
        GREEN,
        "until it has heard"
    );
    program.settle(&mut session);
    assert_eq!(color_at(&mut session, 50, 80), BLUE);
}

#[test]
fn where_the_compositor_does_not_shape_the_pointer_the_window_asks_nothing() {
    let mut session = Session::new();
    theme(&mut session);
    let offered = Offered {
        shaped: false,
        ..EVERYTHING
    };
    let (mut program, _) = opened(&mut session, offered);
    pointer_at(&mut session, 50, 80);
    program.settle(&mut session);

    program.app.window.point_as(Pointing::Text);
    program.settle(&mut session);
    assert_eq!(color_at(&mut session, 50, 80), GREEN);
}

/// Whether two colours are the same but for what rounding makes of them.
fn alike(one: u32, other: u32) -> bool {
    (0..4).all(|byte| {
        let channel = |pixel: u32| i32::try_from((pixel >> (byte * 8)) & 0xff).unwrap();
        (channel(one) - channel(other)).abs() <= 3
    })
}

/// The pixels of the focused window's titlebar just over its body, and of
/// its body just under it, `across` from the window's left, as drawn.
fn sheet_at(session: &mut Session, across: i32) -> (u32, u32) {
    let desktop = session.compositor().desktop();
    let frame = desktop.frames().find(|frame| frame.focused).unwrap();
    let (left, top) = (frame.geometry.origin.x, frame.geometry.origin.y);
    let x = left + BORDER + across;
    let picture = session.draw();
    (
        picture.at(x, top + TITLEBAR - 4),
        picture.at(x, top + TITLEBAR + 4),
    )
}

#[test]
fn a_window_of_omorfos_own_stands_on_its_titlebars_glass_one_sheet_with_it() {
    let mut session = Session::new();
    session.blurring();
    let mut red = session.connect();
    session.open(&mut red, "red", (200, 400), RED);
    let (mut program, _) = opened(&mut session, GLASS);
    let ground = Ground {
        focused: true,
        blurred: true,
    };
    assert_eq!(program.app.window.ground(), ground);
    let glass = program
        .app
        .theme
        .style(Part::Titlebar, States::NONE.with(State::Focused));
    assert_eq!(ground.color(&program.app.theme), glass.background);
    // Over the red window's right edge, the titlebar and the body under it
    // the same, and what is behind each blurred alike: red bleeds past
    // the edge, under both, where neither is red.
    let desktop = session.compositor().desktop();
    let ours = desktop.frames().find(|frame| frame.focused).unwrap();
    let edge = 200 - ours.geometry.origin.x;
    let (bar, body) = sheet_at(&mut session, edge + 4);
    assert!(alike(bar, body), "{bar:#x} and {body:#x}");
    let (_, far) = sheet_at(&mut session, edge + 120);
    assert!(
        crate::backdrops::red(body) > crate::backdrops::red(far) + 4,
        "blurred: {body:#x} by {far:#x}"
    );
    assert!(session.compositor().blurs() > 0);

    // Focus gone to another window, it is the glass without focus, still
    // one sheet with its titlebar.
    let mut other = session.connect();
    session.open(&mut other, "other", (100, 100), BLUE);
    let events = program.settle(&mut session);
    assert!(events.contains(&Event::Focused(false)), "{events:?}");
    let ground = Ground {
        focused: false,
        blurred: true,
    };
    assert_eq!(program.app.window.ground(), ground);
    let dim = program
        .app
        .theme
        .style(Part::Titlebar, States::NONE)
        .background;
    assert_eq!(ground.color(&program.app.theme), dim);
    let (bar, body) = sheet_of(&mut session, "omorfos-tasks", edge + 4);
    assert!(alike(bar, body), "without focus: {bar:#x} and {body:#x}");
}

/// The pixels of the titlebar of the window of `app_id` just over its
/// body, and of its body just under it, `across` from the window's left,
/// as drawn, whether or not it has focus.
fn sheet_of(session: &mut Session, app_id: &str, across: i32) -> (u32, u32) {
    let desktop = session.compositor().desktop();
    let frame = desktop
        .frames()
        .find(|frame| frame.window().app_id == app_id)
        .unwrap();
    let (left, top) = (frame.geometry.origin.x, frame.geometry.origin.y);
    let x = left + BORDER + across;
    let picture = session.draw();
    (
        picture.at(x, top + TITLEBAR - 4),
        picture.at(x, top + TITLEBAR + 4),
    )
}

#[test]
fn a_part_of_the_desktop_taking_the_keyboard_leaves_the_window_one_sheet_with_its_titlebar() {
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
    use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
        Anchor, KeyboardInteractivity,
    };
    let mut session = Session::new();
    session.blurring();
    let mut red = session.connect();
    session.open(&mut red, "red", (200, 400), RED);
    let (mut program, _) = opened(&mut session, GLASS);
    // What takes the keyboard while it is up and leaves the windows as they
    // are, as the launcher does: in a corner, away from what is looked at.
    let mut launcher = session.connect_as(omorfos::Roles::OVERLAY);
    let shape = crate::common::LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::Bottom | Anchor::Right,
        size: (40, 40),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    };
    let (_surface, _role) = session.open_layer(&mut launcher, &shape, (40, 40), GREEN);
    let events = program.settle(&mut session);
    assert!(events.contains(&Event::Focused(false)), "{events:?}");
    // The window keeps the desktop's focus, its titlebar says so, and so
    // does its ground: the two one sheet still, the titlebar's glass with
    // focus.
    let desktop = session.compositor().desktop();
    let ours = desktop
        .frames()
        .find(|frame| frame.window().app_id == "omorfos-tasks")
        .unwrap();
    assert!(ours.focused, "the titlebar has focus");
    let edge = 200 - ours.geometry.origin.x;
    assert!(program.app.window.ground().focused, "the ground has it too");
    let (bar, body) = sheet_of(&mut session, "omorfos-tasks", edge + 4);
    assert!(alike(bar, body), "{bar:#x} and {body:#x}");
}

#[test]
fn where_the_compositor_blurs_nothing_behind_a_program_its_ground_is_solid() {
    let reduced = [("config.yaml", "appearance: { reduce_transparency: true }")];
    for files in [&reduced[..], &[("theme.css", crate::backdrops::UNBLURRED)]] {
        let mut session = Session::with_config(files);
        session.blurring();
        // A red window behind, whose right edge it is over, which glass
        // would let be seen.
        let mut red = session.connect();
        session.open(&mut red, "red", (200, 400), RED);
        let (program, _) = opened(&mut session, GLASS);
        let window = &program.app.window;
        assert!(!window.ground().blurred, "{files:?}");
        let theme = &program.app.theme;
        let glass = theme.style(Part::Titlebar, States::NONE.with(State::Focused));
        let solid = Color {
            alpha: u8::MAX,
            ..glass.background
        };
        assert_eq!(window.ground().color(theme), solid, "{files:?}");
        let desktop = session.compositor().desktop();
        let ours = desktop.frames().find(|frame| frame.focused).unwrap();
        let edge = 200 - ours.geometry.origin.x;
        let (bar, body) = sheet_at(&mut session, edge + 4);
        let argb =
            |color: Color| u32::from_be_bytes([color.alpha, color.red, color.green, color.blue]);
        assert_eq!(body, argb(solid), "{files:?}");
        if files == reduced {
            // Transparency reduced, the titlebar is solid too: one sheet.
            assert!(alike(bar, body), "{bar:#x} and {body:#x}");
        } else {
            // Programs given no blur by the theme, the titlebar keeps its
            // own, as the theme does not take that: red is seen through it
            // over the red window's edge, and not through the window.
            assert!(
                crate::backdrops::red(bar) > crate::backdrops::red(body) + 4,
                "the titlebar still glass: {bar:#x} over {body:#x}"
            );
        }
    }
}

#[test]
fn a_window_not_offered_blur_stands_on_solid_ground() {
    let mut session = Session::new();
    let (program, _) = opened(&mut session, EVERYTHING);
    let ground = program.app.window.ground();
    assert_eq!(
        ground,
        Ground {
            focused: true,
            blurred: false
        }
    );
}

impl Dispatch<wl_registry::WlRegistry, ()> for App {
    fn event(
        app: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    app.compositor = Some(registry.bind(name, version.min(4), handle, ()));
                }
                "wl_shm" => app.shm = Some(registry.bind(name, 1, handle, ())),
                "xdg_wm_base" => app.shell = Some(registry.bind(name, version.min(5), handle, ())),
                "wp_viewporter" => app.viewporter = Some(registry.bind(name, 1, handle, ())),
                "wp_fractional_scale_manager_v1" => {
                    app.scales = Some(registry.bind(name, 1, handle, ()));
                }
                "zxdg_decoration_manager_v1" => {
                    app.decorations = Some(registry.bind(name, 1, handle, ()));
                }
                "wp_cursor_shape_manager_v1" => {
                    app.shapes = Some(registry.bind(name, 1, handle, ()));
                }
                "ext_background_effect_manager_v1" => {
                    app.effects = Some(registry.bind(name, 1, handle, ()));
                }
                // From 7 the layout of the keyboard comes in sealed memory,
                // which needs no file of the compositor's anywhere.
                "wl_seat" => {
                    let _: wl_seat::WlSeat = registry.bind(name, version.min(7), handle, ());
                }
                _ => {}
            }
        }
    }
}

impl Dispatch<wl_seat::WlSeat, ()> for App {
    fn event(
        _: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        (): &(),
        _: &Connection,
        handle: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(capabilities),
        } = event
        {
            let both = wl_seat::Capability::Pointer | wl_seat::Capability::Keyboard;
            assert!(capabilities.contains(both));
            let _: wl_pointer::WlPointer = seat.get_pointer(handle, ());
            let _: wl_keyboard::WlKeyboard = seat.get_keyboard(handle, ());
        }
    }
}

impl Dispatch<wl_callback::WlCallback, ()> for App {
    fn event(
        app: &mut Self,
        _: &wl_callback::WlCallback,
        _: wl_callback::Event,
        (): &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        // All the compositor offers was said before this.
        app.listed = true;
    }
}

delegate_dispatch!(App: [xdg_wm_base::XdgWmBase: ()] => Window);
delegate_dispatch!(App: [wl_callback::WlCallback: Ready] => Window);
delegate_dispatch!(App: [wl_buffer::WlBuffer: Kept] => Window);
delegate_dispatch!(App: [xdg_surface::XdgSurface: ()] => Window);
delegate_dispatch!(App: [xdg_toplevel::XdgToplevel: ()] => Window);
delegate_dispatch!(App: [zxdg_toplevel_decoration_v1::ZxdgToplevelDecorationV1: ()] => Window);
delegate_dispatch!(App: [wp_fractional_scale_v1::WpFractionalScaleV1: ()] => Window);
delegate_dispatch!(App: [wl_pointer::WlPointer: ()] => Window);
delegate_dispatch!(App: [wl_keyboard::WlKeyboard: ()] => Window);
delegate_dispatch!(App: [ext_background_effect_manager_v1::ExtBackgroundEffectManagerV1: ()] => Window);
delegate_noop!(App: ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1);
delegate_noop!(App: wl_region::WlRegion);
delegate_noop!(App: wl_compositor::WlCompositor);
delegate_noop!(App: ignore wl_surface::WlSurface);
delegate_noop!(App: ignore wl_shm::WlShm);
delegate_noop!(App: wl_shm_pool::WlShmPool);
delegate_noop!(App: wp_viewporter::WpViewporter);
delegate_noop!(App: wp_viewport::WpViewport);
delegate_noop!(App: wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1);
delegate_noop!(App: zxdg_decoration_manager_v1::ZxdgDecorationManagerV1);
delegate_noop!(App: wp_cursor_shape_manager_v1::WpCursorShapeManagerV1);
delegate_noop!(App: wp_cursor_shape_device_v1::WpCursorShapeDeviceV1);
