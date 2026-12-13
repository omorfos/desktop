//! The panel, as a client of a real compositor.
//!
//! What a bar has on it and how it is drawn is tested with the panel
//! itself. Here it is the program: that its bars get onto the screens, keep
//! up with the session and the theme, and that clicks reach the compositor.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::cell::RefCell;
use std::io::{BufRead, BufReader, Write};
use std::os::unix::net::UnixStream;
use std::path::Path;
use std::time::Duration;

use omorfos::{Input, Scale};
use omorfos_config::{Color, Part, States, Theme};
use omorfos_ipc::{Client as Ipc, Reply, Request, State, Workspace, encode};
use omorfos_panel::{Bar, Click, Panel};
use omorfos_ui::Text;
use serde_json::json;
use smithay::reexports::wayland_server::ListeningSocket;

use crate::common::{Event, FOUR_WORKSPACES, HEIGHT, Picture, Session, WIDTH, between, half_way};
use crate::windows::{BACKGROUND, BLUE, RED};

const LEFT: u32 = 0x110;
const RIGHT: u32 = 0x111;
/// What the panel is told the time is.
const TIME: &str = "14:05";
/// How tall the default theme makes a bar.
pub(crate) const BAR: i32 = 28;

fn argb(color: Color) -> u32 {
    u32::from_be_bytes([color.alpha, color.red, color.green, color.blue])
}

/// The colour of a bar where there is nothing on it: its glass, which is
/// solid in its colour where what is behind is not blurred.
pub(crate) fn plain() -> u32 {
    let glass = Theme::default().style(Part::Panel, States::NONE).background;
    argb(Color {
        alpha: u8::MAX,
        ..glass
    })
}

/// The colour of the line under what is lit.
fn accent() -> u32 {
    let active = States::NONE.with(omorfos_config::State::Active);
    argb(
        Theme::default()
            .style(Part::Workspace, active)
            .border
            .bottom
            .color,
    )
}

/// A panel connected to the session over `wayland` and to these two ends
/// of its own socket.
fn panel_on(session: &mut Session, news: Ipc, commands: Ipc, config: &Path) -> Panel {
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::ALL)
        .unwrap();
    Panel::new(theirs, (news, commands), (config, None), None).unwrap()
}

/// A panel in the session, as it runs in use.
fn panel(session: &mut Session) -> Panel {
    let socket = session.listen();
    let news = Ipc::connect(&socket).unwrap();
    let commands = Ipc::connect(&socket).unwrap();
    let config = session.config.path().to_owned();
    panel_on(session, news, commands, &config)
}

/// Lets the panel and the compositor talk until they have nothing more to
/// say to each other.
fn settle(session: &mut Session, panel: &mut Panel) {
    for _ in 0..20 {
        panel.turn(TIME, Duration::ZERO).unwrap();
        session.step();
    }
}

fn move_to(session: &mut Session, x: i32, y: i32) {
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
}

fn click(session: &mut Session, button: u32) {
    for pressed in [true, false] {
        let input = Input::Button { button, pressed };
        session.compositor_mut().input(input, 0);
    }
}

/// What the compositor says of the session.
#[track_caller]
fn state(session: &mut Session) -> State {
    let mut peer = Ipc::connect(&session.config.path().join("ipc.sock")).unwrap();
    let Reply::State(state) = session.ask(&mut peer, &Request::State) else {
        unreachable!("the compositor answers a question about the state with it");
    };
    state
}

/// Where along the first screen's bar a click asks for `request`.
fn button(session: &mut Session, request: &Request) -> i32 {
    let state = state(session);
    let width = u32::try_from(WIDTH).unwrap();
    let bar = Bar::new(
        &state,
        "test-0",
        width,
        (TIME, "", ""),
        &Theme::default(),
        &mut Text::new(),
    );
    let asks = |x: &i32| bar.click(*x) == Some(Click::Ask(request.clone()));
    let found = (0..WIDTH).find(asks);
    // A little way in from its edge.
    found.unwrap() + 3
}

fn workspace(number: u32) -> Request {
    Request::Perform {
        action: json!({ "workspace": number }),
    }
}

/// The numbers of the workspaces the first screen is showing.
fn shown(session: &mut Session) -> Vec<u32> {
    let workspaces = state(session).workspaces.into_iter();
    let active = workspaces.filter(|workspace| workspace.active);
    active.map(|workspace| workspace.number).collect()
}

/// How many rows up from the bottom of a picture are a bar's, going by its
/// right-hand end, where there is never a button.
fn bar_height(picture: &Picture, (width, height): (i32, i32)) -> i32 {
    let rows = (0..height).rev();
    let bar = rows.take_while(|y| picture.at(width - 1, *y) == plain());
    i32::try_from(bar.count()).unwrap()
}

#[test]
fn the_panel_puts_a_bar_along_the_bottom_of_the_screen() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    assert_eq!(bar_height(&session.draw(), (WIDTH, HEIGHT)), 0);

    settle(&mut session, &mut panel);

    let picture = session.draw();
    assert_eq!(bar_height(&picture, (WIDTH, HEIGHT)), BAR);
    assert_eq!(picture.at(WIDTH - 1, HEIGHT - BAR - 1), BACKGROUND);
    // The first workspace is the one shown, and is underlined.
    assert_eq!(picture.at(3, HEIGHT - 1), accent());
    let second = button(&mut session, &workspace(2));
    assert_eq!(picture.at(second, HEIGHT - 1), plain());
}

#[test]
fn windows_are_kept_clear_of_the_bar() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let mut client = session.connect();
    session.open_decorated(&mut client, "app", (200, 100), RED);

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Maximize);
    session.roundtrip(&mut client);

    let ((_, height), _) = client.last_configure();
    assert!(height <= HEIGHT - BAR, "{height}");
    assert!(height > HEIGHT - BAR * 3, "{height}");
}

#[test]
fn clicking_a_workspace_on_the_bar_shows_it() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1]);
    let second = button(&mut session, &workspace(2));

    move_to(&mut session, 3, HEIGHT - 5);
    move_to(&mut session, second, HEIGHT - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);

    assert_eq!(shown(&mut session), [2]);
    // And the bar has it that way.
    let picture = session.draw();
    assert_eq!(picture.at(second, HEIGHT - 1), accent());
    assert_eq!(picture.at(3, HEIGHT - 1), plain());
}

#[test]
fn a_workspace_gets_to_the_colour_of_being_shown_over_the_time_the_theme_gives() {
    let theme = "panel > workspace { background: #ff0000; transition: 100ms linear; }\n\
                 panel > workspace:checked { background: #0000ff; }\n";
    let mut session =
        Session::with_config(&[("theme.css", theme), ("config.yaml", FOUR_WORKSPACES)]);
    let mut panel = panel(&mut session);
    let at = Duration::from_millis;
    let (red, blue) = (0xffff_0000, 0xff00_00ff);
    let mut settle = |session: &mut Session, now: Duration| {
        for _ in 0..20 {
            panel.turn(TIME, now).unwrap();
            session.step();
        }
        panel.deadline()
    };
    assert_eq!(settle(&mut session, at(1000)), None, "nothing to wait for");
    let second = button(&mut session, &workspace(2));
    let buttons = |session: &mut Session| {
        let picture = session.draw();
        (picture.at(3, HEIGHT - 6), picture.at(second, HEIGHT - 6))
    };
    assert_eq!(buttons(&mut session), (blue, red), "as it opens, at once");

    session
        .compositor_mut()
        .perform(&omorfos_config::Action::NextWorkspace);
    assert_eq!(settle(&mut session, at(1000)), Some(at(1016)));
    assert_eq!(buttons(&mut session), (blue, red), "setting out");

    settle(&mut session, at(1050));
    let (first, other) = buttons(&mut session);
    assert!(half_way(first), "{first:#x}");
    assert!(half_way(other), "{other:#x}");

    assert_eq!(settle(&mut session, at(1100)), None, "at rest");
    assert_eq!(buttons(&mut session), (red, blue), "arrived");
}

#[test]
fn the_bar_comes_onto_the_screen_over_the_time_the_theme_gives_the_panel() {
    let theme = "panel { transition: 100ms linear; }\n";
    let mut session =
        Session::with_config(&[("theme.css", theme), ("config.yaml", FOUR_WORKSPACES)]);
    let mut panel = panel(&mut session);
    // Between the workspaces and the time, where the bar is bare.
    let bar = |session: &mut Session| session.draw().at(WIDTH / 2, HEIGHT - 10);

    settle(&mut session, &mut panel);
    assert_eq!(bar(&mut session), BACKGROUND, "not there yet");

    session.advance(Duration::from_millis(50));
    let half = bar(&mut session);
    assert!(between(half, BACKGROUND, plain()), "{half:#x}");

    session.advance(Duration::from_millis(50));
    assert_eq!(bar(&mut session), plain());
}

#[test]
fn only_a_click_with_the_left_button_on_a_button_asks_for_anything() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let second = button(&mut session, &workspace(2));

    // The other button.
    move_to(&mut session, second, HEIGHT - 5);
    click(&mut session, RIGHT);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1]);

    // Where there is no button.
    move_to(&mut session, WIDTH - 3, HEIGHT - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1]);

    // Having been over a button and left the bar.
    move_to(&mut session, second, HEIGHT - 5);
    move_to(&mut session, second, 50);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1]);
}

#[test]
fn clicking_a_window_on_the_bar_brings_it_up() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let mut client = session.connect();
    session.open(&mut client, "first", (200, 100), RED);
    session.open(&mut client, "second", (200, 100), BLUE);
    settle(&mut session, &mut panel);
    let windows = state(&mut session).windows;
    assert!(!windows[0].focused && windows[1].focused);
    let first = button(
        &mut session,
        &Request::Activate {
            window: windows[0].id,
        },
    );
    let second = button(
        &mut session,
        &Request::Activate {
            window: windows[1].id,
        },
    );
    // The one with focus is underlined.
    let picture = session.draw();
    assert_eq!(picture.at(first, HEIGHT - 1), plain());
    assert_eq!(picture.at(second, HEIGHT - 1), accent());

    move_to(&mut session, first, HEIGHT - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);

    let windows = state(&mut session).windows;
    assert!(windows[0].focused && !windows[1].focused);
    let picture = session.draw();
    assert_eq!(picture.at(first, HEIGHT - 1), accent());
    assert_eq!(picture.at(second, HEIGHT - 1), plain());
}

#[test]
fn every_screen_has_a_bar_of_its_own() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);

    let other = session.add_output((800, 600));
    settle(&mut session, &mut panel);
    assert_eq!(bar_height(&session.draw_on(1), (800, 600)), BAR);
    assert_eq!(bar_height(&session.draw(), (WIDTH, HEIGHT)), BAR);

    // A click on the second screen's bar is about the second screen.
    let second = button(&mut session, &workspace(2));
    move_to(&mut session, WIDTH + second, 600 - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1, 2]);
    assert_eq!(session.draw_on(1).at(second, 600 - 1), accent());
    assert_eq!(session.draw().at(second, HEIGHT - 1), plain());

    // The screen goes, and the panel carries on with the one that is left.
    session.compositor_mut().remove_output(&other);
    settle(&mut session, &mut panel);
    move_to(&mut session, second, HEIGHT - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [2]);
    assert_eq!(session.draw().at(second, HEIGHT - 1), accent());
}

#[test]
fn a_bar_is_drawn_with_as_many_pixels_as_its_screen_has() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);

    session.suggest_scale(Scale::new(2.0));
    settle(&mut session, &mut panel);

    let picture = session.draw();
    assert_eq!(bar_height(&picture, (WIDTH, HEIGHT)), BAR * 2);
    // The line under the workspace is twice as thick too, and sharp.
    assert_eq!(picture.at(6, HEIGHT - 4), accent());
    assert_ne!(picture.at(6, HEIGHT - 5), accent());
}

#[test]
fn the_bar_follows_the_theme_as_it_is_saved() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let panel = RefCell::new(panel);

    session.write_config(
        "theme.css",
        "panel { height: 40px; background: #102030; }\n\
         panel > workspace, panel > task { background: #102030; }\n",
    );

    session.eventually(|session| {
        panel.borrow_mut().turn(TIME, Duration::ZERO).unwrap();
        session.step();
        let picture = session.draw();
        let rows = (HEIGHT - 40..HEIGHT).rev();
        let themed = |y: i32| picture.at(WIDTH - 1, y) == 0xff10_2030;
        rows.clone().all(themed) && !themed(HEIGHT - 41)
    });
}

#[test]
fn a_theme_saved_where_the_panel_could_not_watch_is_taken_all_the_same() {
    let mut session = Session::with_workspaces();
    // Where its configuration is is under a file, so that it cannot be
    // watched, as when the user may have no more watchers (#309).
    let above = session.config.path().join("above");
    std::fs::write(&above, "").unwrap();
    let socket = session.listen();
    let news = Ipc::connect(&socket).unwrap();
    let commands = Ipc::connect(&socket).unwrap();
    let config = above.join("omorfos");
    let mut panel = panel_on(&mut session, news, commands, &config);
    settle(&mut session, &mut panel);

    std::fs::remove_file(&above).unwrap();
    std::fs::create_dir_all(&config).unwrap();
    let theme = "panel { background: #102030; }\n\
                 panel > workspace, panel > task { background: #102030; }\n";
    std::fs::write(config.join("theme.css"), theme).unwrap();
    let panel = RefCell::new(panel);
    session.eventually(|session| {
        panel.borrow_mut().turn(TIME, Duration::ZERO).unwrap();
        session.step();
        session.draw().at(WIDTH - 1, HEIGHT - 1) == 0xff10_2030
    });
}

#[test]
fn the_bar_turns_from_day_to_night_over_a_minute() {
    use crate::decorations::by_the_sun;
    let mut session = Session::with_config(&[("config.yaml", &by_the_sun(true))]);
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let bar = |session: &mut Session| session.draw().at(WIDTH - 1, HEIGHT - 2);
    let day = bar(&mut session);

    session.write_config("config.yaml", &by_the_sun(false));
    // Heard of, as the file changes, and begun as the panel next draws.
    let panel = RefCell::new(panel);
    session.eventually(|session| {
        panel.borrow_mut().turn(TIME, Duration::ZERO).unwrap();
        session.step();
        panel.borrow().deadline().is_some()
    });
    let mut panel = panel.into_inner();
    let turn = |session: &mut Session, panel: &mut Panel, now: Duration| {
        for _ in 0..5 {
            panel.turn(TIME, now).unwrap();
            session.step();
        }
    };
    // The bar, opened anew as its file changed, has come onto the screen
    // in less than a step.
    let step = omorfos_config::STEP;
    turn(&mut session, &mut panel, Duration::from_millis(200));
    assert_eq!(panel.deadline(), Some(step), "a step on");
    assert_eq!(bar(&mut session), day, "from the day");

    turn(&mut session, &mut panel, Duration::from_secs(61));
    let night = bar(&mut session);
    assert_ne!(night, day, "and night");
    assert_eq!(panel.deadline(), None, "at rest");
    // Half way, it was between them: tried on a panel that turns again.
    session.write_config("config.yaml", &by_the_sun(true));
    let panel = RefCell::new(panel);
    session.eventually(|session| {
        panel
            .borrow_mut()
            .turn(TIME, Duration::from_secs(100))
            .unwrap();
        session.step();
        panel.borrow().deadline().is_some()
    });
    let mut panel = panel.into_inner();
    turn(&mut session, &mut panel, Duration::from_secs(130));
    let half = bar(&mut session);
    assert!(between(half, night, day), "{half:#x}");
}

#[test]
fn a_bar_with_a_margin_floats_clear_of_the_edge_and_windows_keep_clear_of_both() {
    let mut session = Session::with_config(&[(
        "theme.css",
        "panel { margin: 0 20px 6px 20px; border-radius: 8px; }\n",
    )]);
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);

    let picture = session.draw();
    // The desktop shows below the bar and at either end of it.
    assert_eq!(picture.at(WIDTH / 2, HEIGHT - 1), BACKGROUND);
    assert_eq!(picture.at(WIDTH / 2, HEIGHT - 6), BACKGROUND);
    assert_eq!(picture.at(WIDTH / 2, HEIGHT - 7), plain());
    assert_eq!(picture.at(WIDTH / 2, HEIGHT - 6 - BAR), plain());
    assert_eq!(picture.at(WIDTH / 2, HEIGHT - 7 - BAR), BACKGROUND);
    assert_eq!(picture.at(19, HEIGHT - 20), BACKGROUND);
    assert_eq!(picture.at(WIDTH - 20, HEIGHT - 20), BACKGROUND);
    // Its corners are rounded, where no button is in them.
    assert_eq!(picture.at(WIDTH - 21, HEIGHT - 7), BACKGROUND);
    assert_eq!(picture.at(WIDTH - 21, HEIGHT - 6 - BAR), BACKGROUND);

    // A maximized window stops above the bar and its margin.
    let mut client = session.connect();
    session.open_decorated(&mut client, "app", (200, 100), RED);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Maximize);
    session.roundtrip(&mut client);
    let ((_, height), _) = client.last_configure();
    assert!(height <= HEIGHT - BAR - 6, "{height}");
}

/// Whether anything is written at the right-hand end of the first screen's
/// bar, where the clock is.
fn clock_shows(picture: &Picture) -> bool {
    let columns = WIDTH - 100..WIDTH;
    let mut places = columns.flat_map(|x| (HEIGHT - BAR..HEIGHT).map(move |y| (x, y)));
    places.any(|(x, y)| picture.at(x, y) != plain())
}

#[test]
fn every_bar_has_a_clock_that_is_drawn_again_only_when_the_time_changes() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let before = session.draw();
    assert!(clock_shows(&before));

    // Time passes within the minute.
    settle(&mut session, &mut panel);
    assert!(!session.draw().damaged);

    // The minute turns.
    for _ in 0..20 {
        panel.turn("14:06", Duration::ZERO).unwrap();
        session.step();
    }
    let after = session.draw();
    assert!(after.damaged && clock_shows(&after));
    let columns = WIDTH - 100..WIDTH;
    let mut places = columns.flat_map(|x| (HEIGHT - BAR..HEIGHT).map(move |y| (x, y)));
    assert!(places.any(|(x, y)| before.at(x, y) != after.at(x, y)));
}

#[test]
fn a_panel_without_a_configuration_directory_uses_the_default_theme() {
    let mut session = Session::with_workspaces();
    let socket = session.listen();
    let news = Ipc::connect(&socket).unwrap();
    let commands = Ipc::connect(&socket).unwrap();
    let nowhere = session.config.path().join("absent");
    let mut panel = panel_on(&mut session, news, commands, &nowhere);

    settle(&mut session, &mut panel);

    assert_eq!(bar_height(&session.draw(), (WIDTH, HEIGHT)), BAR);
}

/// A panel whose connections to the compositor's own socket end here
/// rather than at the compositor.
fn panel_told_by_us(session: &mut Session) -> (Panel, UnixStream, UnixStream) {
    let (news, our_news) = UnixStream::pair().unwrap();
    let (commands, our_commands) = UnixStream::pair().unwrap();
    let config = session.config.path().to_owned();
    let news = Ipc::from_stream(news);
    let commands = Ipc::from_stream(commands);
    let panel = panel_on(session, news, commands, &config);
    (panel, our_news, our_commands)
}

fn said(state: &State) -> String {
    encode(&Reply::State(state.clone()))
}

#[test]
fn the_panel_asks_for_news_and_shows_what_it_is_told() {
    let mut session = Session::with_workspaces();
    let (mut panel, mut news, commands) = panel_told_by_us(&mut session);
    let mut asked = String::new();
    BufReader::new(&news).read_line(&mut asked).unwrap();
    assert_eq!(asked, encode(&Request::Subscribe));

    // Before it has heard anything, the bar is there with nothing on it.
    settle(&mut session, &mut panel);
    let picture = session.draw();
    assert_eq!(bar_height(&picture, (WIDTH, HEIGHT)), BAR);
    assert_eq!(picture.at(3, HEIGHT - 1), plain());

    // Anything that is not news is passed over.
    let state = State {
        workspaces: vec![Workspace {
            output: "test-0".to_owned(),
            number: 7,
            name: "seven".to_owned(),
            active: true,
            id: 0,
            kept: true,
            windows: Vec::new(),
            room: false,
        }],
        ..State::default()
    };
    news.write_all(encode(&Reply::Done).as_bytes()).unwrap();
    news.write_all(said(&state).as_bytes()).unwrap();
    settle(&mut session, &mut panel);
    assert_eq!(session.draw().at(3, HEIGHT - 1), accent());

    // A click asks for what the button stands for, in the protocol's words.
    move_to(&mut session, 3, HEIGHT - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    let mut asked = String::new();
    BufReader::new(&commands).read_line(&mut asked).unwrap();
    assert_eq!(asked, encode(&workspace(7)));

    // News that changes nothing on this screen's bar draws nothing.
    session.draw();
    let mut elsewhere = state.clone();
    elsewhere.workspaces.push(Workspace {
        output: "another".to_owned(),
        ..state.workspaces[0].clone()
    });
    news.write_all(said(&elsewhere).as_bytes()).unwrap();
    settle(&mut session, &mut panel);
    assert!(!session.draw().damaged);
}

#[test]
fn the_panel_gives_up_when_the_compositor_stops_telling_it_anything() {
    let mut session = Session::with_workspaces();
    let (mut panel, news, _commands) = panel_told_by_us(&mut session);
    settle(&mut session, &mut panel);

    drop(news);

    // Seen once the last copy of the stream closes, which another test
    // starting a program may hold for a moment.
    session.eventually(|_| panel.turn(TIME, Duration::ZERO).is_err());
}

#[test]
fn the_panel_gives_up_when_it_cannot_ask_for_what_was_clicked() {
    let mut session = Session::with_workspaces();
    let (mut panel, mut news, commands) = panel_told_by_us(&mut session);
    let state = State {
        workspaces: vec![Workspace {
            output: "test-0".to_owned(),
            number: 1,
            name: "one".to_owned(),
            active: true,
            id: 0,
            kept: true,
            windows: Vec::new(),
            room: false,
        }],
        ..State::default()
    };
    news.write_all(said(&state).as_bytes()).unwrap();
    settle(&mut session, &mut panel);

    drop(commands);
    move_to(&mut session, 3, HEIGHT - 5);

    // Asking fails once the last copy of the stream closes, which another
    // test starting a program may hold for a moment; until then a click is
    // asked for as ever, so it is clicked again. The panel reads all it is
    // sent each turn.
    session.eventually(|session| {
        click(session, LEFT);
        session.step();
        panel.turn(TIME, Duration::ZERO).is_err()
    });
}

#[test]
fn the_panel_hears_the_news_again_once_the_compositors_socket_is_back() {
    use std::os::unix::net::UnixListener;

    let mut session = Session::with_workspaces();
    let directory = tempfile::TempDir::new().unwrap();
    let path = directory.path().join("omorfos.sock");
    let listening = UnixListener::bind(&path).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::ALL)
        .unwrap();
    let both = (Ipc::connect(&path).unwrap(), Ipc::connect(&path).unwrap());
    let config = session.config.path().to_owned();
    let mut panel = Panel::new(theirs, both, (&config, None), Some(&path)).unwrap();
    let turn = |session: &mut Session, panel: &mut Panel, now: Duration| {
        for _ in 0..20 {
            panel.turn(TIME, now).unwrap();
            session.step();
        }
    };
    let (news, _) = listening.accept().unwrap();
    let (commands, _) = listening.accept().unwrap();
    turn(&mut session, &mut panel, Duration::ZERO);

    // The compositor's socket goes, as the compositor is started anew: the
    // panel goes on, and is not told anything meanwhile. A program another
    // test is starting holds a copy of every descriptor for a while, so the
    // panel may see its connections close a while after they were: here a
    // copy is held for some turns, for that to happen every time.
    let held_news = news.try_clone().unwrap();
    let held_commands = commands.try_clone().unwrap();
    drop((news, commands, listening));
    std::fs::remove_file(&path).unwrap();
    turn(&mut session, &mut panel, Duration::ZERO);

    // The two connections can close in either order. Let commands close
    // first, keeping news open until commands are back. Reading the first
    // connection for a subscription then would wait for ever.
    let listening = UnixListener::bind(&path).unwrap();
    turn(&mut session, &mut panel, omorfos_ipc::AGAIN);
    let mut now = omorfos_ipc::AGAIN;
    let mut next = || session.reconnected(&listening, &mut now, |at| panel.turn(TIME, at).unwrap());
    drop(held_commands);
    let commands = next();
    drop(held_news);
    let mut news = next();

    // Once the panel has asked for the news again it shows it.
    let mut asked = String::new();
    BufReader::new(&news).read_line(&mut asked).unwrap();
    assert_eq!(asked, encode(&Request::Subscribe));
    let state = State {
        workspaces: vec![Workspace {
            output: "test-0".to_owned(),
            number: 3,
            name: "three".to_owned(),
            active: true,
            id: 0,
            kept: true,
            windows: Vec::new(),
            room: false,
        }],
        ..State::default()
    };
    news.write_all(said(&state).as_bytes()).unwrap();
    turn(&mut session, &mut panel, now);
    assert_eq!(session.draw().at(3, HEIGHT - 1), accent());

    move_to(&mut session, 3, HEIGHT - 5);
    click(&mut session, LEFT);
    turn(&mut session, &mut panel, now);
    asked.clear();
    BufReader::new(&commands).read_line(&mut asked).unwrap();
    assert_eq!(asked, encode(&workspace(3)));
}

#[test]
fn the_panel_gives_up_when_the_compositor_has_gone() {
    let mut session = Session::with_workspaces();
    let (mut panel, _news, _commands) = panel_told_by_us(&mut session);
    settle(&mut session, &mut panel);

    drop(session);

    // The connection closing can take a moment to be seen.
    let gone = (0..5000).any(|_| {
        std::thread::sleep(Duration::from_millis(1));
        panel.turn(TIME, Duration::ZERO).is_err()
    });
    assert!(gone);
}

#[test]
fn the_panel_runs_by_itself_in_the_session_it_is_started_in() {
    let mut session = Session::with_workspaces();
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-test")).unwrap();
    session.inner().serve(socket, omorfos::Roles::ALL).unwrap();
    let ipc = session.listen();
    // The configuration is looked for where the session would have it.
    std::fs::create_dir(runtime.join("omorfos")).unwrap();
    let theme = runtime.join("omorfos/theme.css");

    let panel = std::thread::spawn(move || {
        let runtime = Some(runtime.as_os_str());
        let display = Some(std::ffi::OsStr::new("wayland-test"));
        omorfos_panel::start(runtime, display, Some(ipc.as_os_str()), runtime, None)
    });

    session.eventually(|session| bar_height(&session.draw(), (WIDTH, HEIGHT)) == BAR);
    // It keeps up without being prodded: asleep until there is news.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Workspace(
            omorfos_config::WorkspaceNumber::try_from(2).unwrap(),
        ));
    session.eventually(|session| {
        let picture = session.draw();
        picture.at(3, HEIGHT - 1) == plain() && bar_height(&picture, (WIDTH, HEIGHT)) == BAR
    });

    // And follows the theme.
    std::fs::write(theme, "panel { height: 36px; }\n").unwrap();
    session.eventually(|session| bar_height(&session.draw(), (WIDTH, HEIGHT)) == 36);

    // It ends with the session, saying why.
    drop(session);
    let failure = panel.join().unwrap();
    assert_ne!(failure.to_string(), "");
}

/// Where the clock is, at the right-hand end of the bar.
fn on_the_clock() -> (i32, i32) {
    (WIDTH - 20, HEIGHT - BAR / 2)
}

/// A panel on a session of four workspaces, on 14 November 2026, which
/// has six weeks from Monday; settled.
fn dated() -> (Session, Panel) {
    let files = [("config.yaml", FOUR_WORKSPACES), ("theme.css", UNSHADED)];
    let mut session = Session::with_config(&files);
    let mut panel = panel(&mut session);
    panel.date(omorfos_shell::month::Date::new(2026, 11, 14).unwrap());
    settle(&mut session, &mut panel);
    (session, panel)
}

/// A theme in which the month casts no shadow, which would reach above it
/// and be taken for it where how tall it is is measured.
const UNSHADED: &str = "popover { box-shadow: none; }\n";

/// Whether anything is drawn in the column `x` of the screen, `up` units
/// above the bar.
fn above_the_bar(session: &mut Session, x: i32, up: i32) -> bool {
    session.draw().at(x, HEIGHT - BAR - up) != BACKGROUND
}

#[test]
fn the_month_begins_its_weeks_on_the_day_the_panel_is_told() {
    let (wide, tall) = MONTH;
    let month_from = |first| {
        let (mut session, mut panel) = dated();
        panel.weeks_from(first);
        open_month(&mut session, &mut panel);
        let shot = session.draw();
        let place = |(x, up)| shot.at(WIDTH - wide + x, HEIGHT - BAR - up);
        let places = (1..tall).flat_map(|up| (0..wide).map(move |x| (x, up)));
        places.map(place).collect::<Vec<u32>>()
    };
    let monday = month_from(omorfos_shell::month::Weekday::Monday);
    assert_ne!(month_from(omorfos_shell::month::Weekday::Sunday), monday);
}

#[test]
fn a_click_on_the_clock_opens_the_month_above_it_and_a_click_elsewhere_closes_it() {
    let (mut session, mut panel) = dated();
    assert!(!above_the_bar(&mut session, WIDTH - 100, 20));

    let (x, y) = on_the_clock();
    move_to(&mut session, x, y);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert!(
        above_the_bar(&mut session, WIDTH - 100, 20),
        "hung above the bar"
    );

    move_to(&mut session, 100, 100);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert!(!above_the_bar(&mut session, WIDTH - 100, 20), "taken away");

    // A click on the bar where there is no button opens nothing.
    move_to(&mut session, WIDTH / 2, HEIGHT - BAR / 2);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert!(!above_the_bar(&mut session, WIDTH - 100, 20));
}

/// Lets the panel and the compositor talk, as `settle` does, with the panel
/// told it has been running for `now`.
fn settle_at(session: &mut Session, panel: &mut Panel, now: Duration) {
    for _ in 0..20 {
        panel.turn(TIME, now).unwrap();
        session.step();
    }
}

/// Whether anything is drawn just above the clock, where its tooltip goes:
/// at the bar's right-hand end, as far in as a tooltip is slid to stay on
/// the screen.
fn tooltip_over_the_clock(session: &mut Session) -> bool {
    above_the_bar(session, WIDTH - 20, 6)
}

#[test]
fn the_pointer_resting_on_the_clock_shows_a_tooltip_until_it_leaves() {
    let (mut session, mut panel) = dated();
    let (x, y) = on_the_clock();
    move_to(&mut session, x, y);
    settle_at(&mut session, &mut panel, Duration::from_millis(100));
    assert!(!tooltip_over_the_clock(&mut session), "not at once");

    settle_at(&mut session, &mut panel, Duration::from_millis(700));
    assert!(tooltip_over_the_clock(&mut session), "once it has rested");

    move_to(&mut session, 100, 100);
    settle_at(&mut session, &mut panel, Duration::from_millis(800));
    assert!(!tooltip_over_the_clock(&mut session), "gone as it leaves");
}

#[test]
fn a_window_whose_title_is_cut_short_on_the_bar_has_it_whole_in_a_tooltip() {
    let (mut session, mut panel) = dated();
    let mut client = session.connect();
    let long = "A title far longer than the room a window's button has on the bar, by a lot";
    session.open(&mut client, long, (200, 100), RED);
    session.open(&mut client, "short", (200, 100), BLUE);
    settle(&mut session, &mut panel);
    let windows = state(&mut session).windows;
    let activate = |window: &omorfos_ipc::Window| Request::Activate { window: window.id };
    let cut = button(&mut session, &activate(&windows[0]));
    let whole = button(&mut session, &activate(&windows[1]));

    move_to(&mut session, whole, HEIGHT - BAR / 2);
    settle_at(&mut session, &mut panel, Duration::from_secs(1));
    settle_at(&mut session, &mut panel, Duration::from_secs(2));
    assert!(
        !above_the_bar(&mut session, whole, 6),
        "a title that fits has none"
    );

    move_to(&mut session, cut, HEIGHT - BAR / 2);
    settle_at(&mut session, &mut panel, Duration::from_secs(3));
    assert!(!above_the_bar(&mut session, cut, 6));
    settle_at(&mut session, &mut panel, Duration::from_secs(4));
    assert!(
        above_the_bar(&mut session, cut, 6),
        "the whole title over it"
    );

    // From one tooltip to the next, the next shows at once.
    let (x, y) = on_the_clock();
    move_to(&mut session, x, y);
    settle_at(&mut session, &mut panel, Duration::from_millis(4010));
    assert!(tooltip_over_the_clock(&mut session), "at once");
    assert!(!above_the_bar(&mut session, cut, 6), "the one before gone");

    // A click takes it away, and it stays away while the pointer is there.
    move_to(&mut session, cut, HEIGHT - BAR / 2);
    settle_at(&mut session, &mut panel, Duration::from_millis(4020));
    assert!(above_the_bar(&mut session, cut, 6));
    click(&mut session, LEFT);
    settle_at(&mut session, &mut panel, Duration::from_secs(5));
    settle_at(&mut session, &mut panel, Duration::from_secs(6));
    assert!(!above_the_bar(&mut session, cut, 6), "gone at the click");
}

#[test]
fn no_tooltip_shows_while_the_month_is_open() {
    let (mut session, mut panel) = dated();
    let mut client = session.connect();
    let long = "A title far longer than the room a window's button has on the bar, by a lot";
    session.open(&mut client, long, (200, 100), RED);
    settle(&mut session, &mut panel);
    let window = state(&mut session).windows[0].id;
    let cut = button(&mut session, &Request::Activate { window });
    open_month(&mut session, &mut panel);

    // Its tooltip would hang well to the left of the month.
    move_to(&mut session, cut, HEIGHT - BAR / 2);
    settle_at(&mut session, &mut panel, Duration::from_secs(1));
    settle_at(&mut session, &mut panel, Duration::from_secs(2));
    assert!(
        above_the_bar(&mut session, WIDTH - 100, 20),
        "the month open"
    );
    assert!(!above_the_bar(&mut session, cut, 6), "and no tooltip");
}

/// Opens the month, by a click on the clock.
fn open_month(session: &mut Session, panel: &mut Panel) {
    let (x, y) = on_the_clock();
    move_to(session, x, y);
    click(session, LEFT);
    settle(session, panel);
}

/// Presses and lets go of `code`.
fn press(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

#[test]
fn escape_or_the_clock_again_closes_the_month() {
    let (mut session, mut panel) = dated();
    open_month(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, WIDTH - 100, 20));
    press(&mut session, crate::common::key::ESCAPE);
    settle(&mut session, &mut panel);
    assert!(!above_the_bar(&mut session, WIDTH - 100, 20), "by Escape");

    open_month(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, WIDTH - 100, 20));
    open_month(&mut session, &mut panel);
    assert!(
        !above_the_bar(&mut session, WIDTH - 100, 20),
        "by the clock again"
    );
}

/// How large the month is in the default theme: six weeks under the
/// heading and the days of the week, each row a day of 32 and the room of
/// 2 round it, inside a padding and border of 9; and seven days across.
const MONTH: (i32, i32) = (7 * 36 + 18, 8 * 36 + 18);

#[test]
fn the_arrows_turn_the_month_and_it_stays_as_large_with_the_arrows_where_they_are() {
    let (wide, tall) = MONTH;
    let (mut session, mut panel) = dated();
    open_month(&mut session, &mut panel);
    let x = WIDTH - 100;
    assert!(above_the_bar(&mut session, x, tall - 4));
    assert!(!above_the_bar(&mut session, x, tall + 4));

    press(&mut session, crate::common::key::RIGHT);
    settle(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, x, tall - 4), "December");
    assert!(!above_the_bar(&mut session, x, tall + 4), "as tall");

    press(&mut session, crate::common::key::LEFT);
    settle(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, x, tall - 4), "November again");

    // The arrow on the month, at its top left: the month is slid onto the
    // screen, its right edge on the screen's.
    let (left, top) = (WIDTH - wide, HEIGHT - BAR - tall);
    let arrow = (left + 9 + 18, top + 9 + 18);
    let before = session.draw().at(arrow.0 - 12, arrow.1);
    move_to(&mut session, arrow.0 - 1, arrow.1);
    move_to(&mut session, arrow.0, arrow.1);
    settle(&mut session, &mut panel);
    let lit = session.draw().at(arrow.0 - 12, arrow.1);
    assert_ne!(lit, before, "lit under the pointer");
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, x, tall - 4), "October");
    assert!(!above_the_bar(&mut session, x, tall + 4));
    assert_eq!(
        session.draw().at(arrow.0 - 12, arrow.1),
        lit,
        "the arrow still under the pointer"
    );
    move_to(&mut session, 100, 100);
    settle(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, x, tall - 4), "still open");
    assert_eq!(
        session.draw().at(arrow.0 - 12, arrow.1),
        before,
        "not lit once the pointer has left the month"
    );
}

#[test]
fn the_month_open_follows_its_clock_when_the_screen_narrows() {
    let (wide, tall) = MONTH;
    let (mut session, mut panel) = dated();
    open_month(&mut session, &mut panel);
    // Its right edge on the screen's, under the clock at the end of the bar.
    let narrower = WIDTH - 200;
    assert!(!above_the_bar(&mut session, narrower - wide + 10, tall / 2));
    session.resize_screen((narrower, HEIGHT));
    settle(&mut session, &mut panel);
    assert!(
        above_the_bar(&mut session, narrower - wide + 10, tall / 2),
        "slid along with the clock"
    );
    assert!(!above_the_bar(&mut session, narrower - wide - 10, tall / 2));
}

#[test]
fn a_theme_saved_while_the_month_is_open_closes_it_and_it_opens_again_as_the_theme_says() {
    let (wide, tall) = MONTH;
    let (mut session, mut panel) = dated();
    open_month(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, WIDTH - 100, tall - 4));
    assert!(!above_the_bar(&mut session, WIDTH - wide - 10, 20));
    let theme = format!(
        "{UNSHADED}popover > calendar > day, popover > calendar > day.outside {{ height: 40px; min-width: 40px; }}\n"
    );
    session.write_config("theme.css", &theme);
    let panel = RefCell::new(panel);
    session.eventually(|session| {
        settle(session, &mut panel.borrow_mut());
        !above_the_bar(session, WIDTH - 100, 20)
    });
    // Days of 40, 44 apart with the room round them: eight more a row.
    let mut panel = panel.into_inner();
    open_month(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, WIDTH - wide - 10, 20));
    assert!(above_the_bar(&mut session, WIDTH - 100, tall + 8 * 8 - 4));
    assert!(!above_the_bar(&mut session, WIDTH - 100, tall + 8 * 8 + 4));
}

#[test]
fn a_press_on_a_workspace_shows_it_as_it_is_let_go_and_not_if_let_go_off_it() {
    let mut session = Session::with_workspaces();
    let mut panel = panel(&mut session);
    settle(&mut session, &mut panel);
    let (second, third) = (
        button(&mut session, &workspace(2)),
        button(&mut session, &workspace(3)),
    );
    let held = |session: &mut Session, pressed| {
        let input = Input::Button {
            button: LEFT,
            pressed,
        };
        session.compositor_mut().input(input, 0);
    };
    move_to(&mut session, 3, HEIGHT - 5);
    move_to(&mut session, second, HEIGHT - 5);
    held(&mut session, true);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1], "not as it goes down");
    // Slid onto the third and let go: nothing.
    move_to(&mut session, third, HEIGHT - 5);
    held(&mut session, false);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [1], "let go off it");
    // Pressed and let go on it, it is shown.
    move_to(&mut session, second, HEIGHT - 5);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert_eq!(shown(&mut session), [2]);
}

#[test]
fn a_tooltip_stays_while_the_pointer_is_on_it() {
    let (mut session, mut panel) = dated();
    let (x, y) = on_the_clock();
    move_to(&mut session, x, y);
    settle_at(&mut session, &mut panel, Duration::from_millis(100));
    settle_at(&mut session, &mut panel, Duration::from_millis(700));
    assert!(tooltip_over_the_clock(&mut session));
    // Onto it, as someone reading through a magnifier brings the pointer
    // to its words.
    move_to(&mut session, WIDTH - 20, HEIGHT - BAR - 6);
    settle_at(&mut session, &mut panel, Duration::from_millis(800));
    settle_at(&mut session, &mut panel, Duration::from_secs(3));
    assert!(tooltip_over_the_clock(&mut session), "it stays");
    // And off it, onto the window under it, and it goes.
    move_to(&mut session, 100, 100);
    settle_at(&mut session, &mut panel, Duration::from_secs(4));
    assert!(!tooltip_over_the_clock(&mut session), "gone");
}

#[test]
fn escape_puts_a_tooltip_away_and_the_next_escape_is_the_windows() {
    let (mut session, mut panel) = dated();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    settle(&mut session, &mut panel);
    let (x, y) = on_the_clock();
    move_to(&mut session, x, y);
    settle_at(&mut session, &mut panel, Duration::from_millis(100));
    settle_at(&mut session, &mut panel, Duration::from_millis(700));
    assert!(tooltip_over_the_clock(&mut session));
    session.roundtrip(&mut client);
    client.take_events();
    let escape = |events: &[Event]| {
        let code = crate::common::key::ESCAPE.raw() - 8;
        events.contains(&Event::Key {
            code,
            pressed: true,
        })
    };

    press(&mut session, crate::common::key::ESCAPE);
    settle_at(&mut session, &mut panel, Duration::from_millis(800));
    assert!(!tooltip_over_the_clock(&mut session), "put away");
    session.roundtrip(&mut client);
    assert!(!escape(&client.take_events()), "and not the window's");
    // It stays away while the pointer rests there.
    settle_at(&mut session, &mut panel, Duration::from_secs(3));
    assert!(!tooltip_over_the_clock(&mut session), "it stays away");

    press(&mut session, crate::common::key::ESCAPE);
    session.step();
    session.roundtrip(&mut client);
    assert!(escape(&client.take_events()), "the window's");
}

#[test]
fn a_click_on_a_tooltip_puts_it_away() {
    let (mut session, mut panel) = dated();
    let (x, y) = on_the_clock();
    move_to(&mut session, x, y);
    settle_at(&mut session, &mut panel, Duration::from_millis(100));
    settle_at(&mut session, &mut panel, Duration::from_millis(700));
    move_to(&mut session, WIDTH - 20, HEIGHT - BAR - 6);
    settle_at(&mut session, &mut panel, Duration::from_millis(800));
    assert!(tooltip_over_the_clock(&mut session));
    click(&mut session, LEFT);
    settle_at(&mut session, &mut panel, Duration::from_secs(2));
    assert!(!tooltip_over_the_clock(&mut session), "put away");
    assert!(
        !above_the_bar(&mut session, WIDTH - 100, 20),
        "and no month"
    );
}

/// A panel, as `dated`, and a window with the keyboard.
fn with_a_window() -> (Session, Panel, crate::common::Client) {
    let (mut session, mut panel) = dated();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    settle(&mut session, &mut panel);
    session.roundtrip(&mut client);
    client.take_events();
    (session, panel, client)
}

/// Whether the window was given the keyboard, or had it taken away, since
/// it was last asked.
fn keyboard_moved(session: &mut Session, client: &mut crate::common::Client) -> (bool, bool) {
    session.roundtrip(client);
    let events = client.take_events();
    (
        events.contains(&Event::KeyboardEnter),
        events.contains(&Event::KeyboardLeave),
    )
}

#[test]
fn a_click_on_the_bar_leaves_the_keyboard_with_the_window() {
    let (mut session, mut panel, mut client) = with_a_window();
    move_to(&mut session, WIDTH / 2, HEIGHT - BAR / 2);
    click(&mut session, LEFT);
    settle(&mut session, &mut panel);
    assert_eq!(keyboard_moved(&mut session, &mut client), (false, false));
}

#[test]
fn the_bar_given_the_keyboard_rings_what_can_be_pressed_and_shows_its_tooltip() {
    let (mut session, mut panel, mut client) = with_a_window();
    let before = session.draw();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusPanel);
    settle(&mut session, &mut panel);
    assert_eq!(
        keyboard_moved(&mut session, &mut client),
        (false, true),
        "the bar's"
    );
    let ringed = session.draw();
    assert_ne!(
        ringed.at(4, HEIGHT - BAR + 1),
        before.at(4, HEIGHT - BAR + 1),
        "the first workspace ringed"
    );
    // Back from the first, the clock at the end, with its tooltip at once.
    press(&mut session, crate::common::key::LEFT);
    settle(&mut session, &mut panel);
    assert!(tooltip_over_the_clock(&mut session), "the date");
    // Shift and Tab go back, to the window, whose title fits: no tooltip.
    let shift = smithay::input::keyboard::Keycode::new(50);
    let key = |session: &mut Session, code, pressed| {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    };
    key(&mut session, shift, true);
    press(&mut session, crate::common::key::TAB);
    key(&mut session, shift, false);
    settle(&mut session, &mut panel);
    assert!(!tooltip_over_the_clock(&mut session), "on the window");
    // A key the bar has no use for does nothing; Tab goes on to the clock.
    press(&mut session, smithay::input::keyboard::Keycode::new(38));
    press(&mut session, crate::common::key::TAB);
    settle(&mut session, &mut panel);
    assert!(tooltip_over_the_clock(&mut session), "the clock again");
    // Enter opens the month, which has the keyboard until Escape.
    press(&mut session, crate::common::key::RETURN);
    settle(&mut session, &mut panel);
    assert!(above_the_bar(&mut session, WIDTH - 100, 20), "the month");
    press(&mut session, crate::common::key::ESCAPE);
    settle(&mut session, &mut panel);
    assert!(!above_the_bar(&mut session, WIDTH - 100, 20), "closed");
    assert_eq!(
        keyboard_moved(&mut session, &mut client),
        (false, false),
        "the bar's still"
    );
    // Escape gives the keyboard back.
    press(&mut session, crate::common::key::ESCAPE);
    settle(&mut session, &mut panel);
    settle(&mut session, &mut panel);
    assert_eq!(
        keyboard_moved(&mut session, &mut client),
        (true, false),
        "the window's"
    );
    assert!(!tooltip_over_the_clock(&mut session));
}

#[test]
fn enter_on_a_window_of_the_bar_brings_it_up_with_the_keyboard() {
    let (mut session, mut panel, mut client) = with_a_window();
    let mut other = session.connect();
    session.open(&mut other, "other", (200, 100), BLUE);
    settle(&mut session, &mut panel);
    session.roundtrip(&mut client);
    client.take_events();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusPanel);
    settle(&mut session, &mut panel);
    // Past the four workspaces, to the first window, "app".
    for _ in 0..4 {
        press(&mut session, crate::common::key::TAB);
    }
    press(&mut session, crate::common::key::RETURN);
    settle(&mut session, &mut panel);
    settle(&mut session, &mut panel);
    assert_eq!(keyboard_moved(&mut session, &mut client), (true, false));
    let windows = state(&mut session).windows;
    let app = windows
        .iter()
        .find(|window| window.app_id == "app")
        .unwrap();
    assert!(app.focused, "{windows:?}");
}

#[test]
fn focus_panel_with_no_bar_leaves_the_keyboard_where_it_is() {
    let mut session = Session::new();
    let mut client = session.connect();
    session.open(&mut client, "app", (200, 100), RED);
    session.roundtrip(&mut client);
    client.take_events();
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::FocusPanel);
    session.step();
    assert_eq!(keyboard_moved(&mut session, &mut client), (false, false));
}
