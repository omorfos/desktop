//! The task manager's window, as a client of a real compositor: opened
//! with its rows, holding their order under the pointer, and ending a
//! process only once it has been asked and answered by what was meant for
//! it (ADR 138, ADR 111).
//!
//! What a key or a press does to the window is tested with the window
//! itself. Here it is the program: that it gets onto the screen, that the
//! keys and the pointer reach it, and that what it ends is ended. The
//! readings are made up, so that the rows are known, but for a real
//! `sleep`, which is what is ended.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::ffi::OsString;
use std::os::fd::AsFd;
use std::os::unix::net::UnixStream;
use std::os::unix::process::ExitStatusExt;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

use omorfos::Input;
use omorfos_config::Store;
use omorfos_i18n::{TASKS, Words};
use omorfos_tasks::window::{Setup, TaskWindow};
use omorfos_tasks::{Id, Memory, Process, Reading, Reads, System, Units};
use smithay::input::keyboard::Keycode;
use smithay::reexports::wayland_server::ListeningSocket;

use crate::common::{Picture, Session};
use crate::cursors::{color_at, pointer_at, theme};
use crate::windows::{BLUE, GREEN, RED};

const LEFT_BUTTON: u32 = 0x110;

/// The keys, as XKB numbers them.
const TAB: Keycode = Keycode::new(23);
const DELETE: Keycode = Keycode::new(119);
const RETURN: Keycode = Keycode::new(36);
const ESCAPE: Keycode = Keycode::new(9);
const END: Keycode = Keycode::new(115);
const UP: Keycode = Keycode::new(111);
const S: Keycode = Keycode::new(39);
const L: Keycode = Keycode::new(46);
const E: Keycode = Keycode::new(26);
const P: Keycode = Keycode::new(33);
const W: Keycode = Keycode::new(25);
const CTRL: Keycode = Keycode::new(37);

/// The window's own size, which fits the test's screen.
const SIZE: (u32, u32) = (560, 400);

/// A name long enough to fill its cell, and one as short as can be: told
/// apart in any font by whether there is ink well into the cell.
const LONG: &str = "WWWWWWWWWWWWWWWWWWWWWWWWWWWWWW";
const SHORT: &str = "i";

/// The middle of a close button of a frame whose corner is the screen's.
const CLOSE: (i32, i32) = (20, 24);

/// A process the readings say is running, and how many ticks of the
/// processor it runs from each reading to the next.
struct Running {
    process: Process,
    rate: u64,
}

/// The task manager's window, the processes its readings say are running,
/// what lets the next reading be made, how many have been begun, each
/// handed over before the next is, and the time the window is told it is.
struct Tasks {
    window: TaskWindow,
    running: Arc<Mutex<Vec<Running>>>,
    permit: mpsc::Sender<()>,
    begun: Arc<AtomicUsize>,
    now: Duration,
}

/// A child sleeping, killed and waited for when the test ends, whichever
/// way it does.
struct Sleeping(Child);

impl Sleeping {
    /// Sleeping for ten minutes, longer than any test of it lasts, however
    /// slowly the tests run side by side.
    fn start() -> Self {
        Self(Command::new("sleep").arg("600").spawn().unwrap())
    }

    /// The child, as a reading sees it, running `rate` ticks a reading.
    fn running(&self, rate: u64) -> Running {
        let stat = std::fs::read(format!("/proc/{}/stat", self.0.id())).unwrap();
        let stat = omorfos_tasks::parse::stat(&stat).unwrap();
        let number = i32::try_from(self.0.id()).unwrap();
        Running {
            process: Process {
                id: Id::new(number, stat.start).unwrap(),
                parent: stat.parent,
                name: "sleep".to_owned(),
                command: "sleep 600".to_owned(),
                user: Arc::from("me"),
                ticks: stat.ticks,
                threads: 1,
                resident: 0,
                kernel: false,
            },
            rate,
        }
    }

    /// Whether it is still running.
    fn alive(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }
}

impl Drop for Sleeping {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// A made-up process numbered `number`, called `name`, running `rate`
/// ticks a reading.
fn made_up(number: i32, name: &str, rate: u64) -> Running {
    Running {
        process: Process {
            id: Id::new(number, 1).unwrap(),
            parent: 1,
            name: name.to_owned(),
            command: name.to_owned(),
            user: Arc::from("me"),
            ticks: 0,
            threads: 1,
            resident: 100,
            kernel: false,
        },
        rate,
    }
}

impl Tasks {
    /// The window, opened in `session` as an ordinary program, reading
    /// `running` each time the test lets it, and read twice; told the user
    /// is away after they have done nothing for `away`, if ever, which is
    /// real time, as the compositor counts it.
    fn open(session: &mut Session, running: Vec<Running>, away: Option<Duration>) -> Self {
        Self::open_reading(session, running, away, |_| System::default())
    }

    /// The window, opened as [`Tasks::open`] opens it, following the
    /// configuration of `session` as it changes, as the compositor does.
    fn open_following(session: &mut Session, running: Vec<Running>) -> Self {
        let config = Store::open(session.config.path());
        Self::open_with(
            session,
            running,
            None,
            (|_| System::default(), Some(config)),
        )
    }

    /// The window, opened as [`Tasks::open`] opens it, reading the machine
    /// as `machine` says it at the reading it is given the number of, from
    /// the first, one.
    fn open_reading(
        session: &mut Session,
        running: Vec<Running>,
        away: Option<Duration>,
        machine: fn(usize) -> System,
    ) -> Self {
        Self::open_with(session, running, away, (machine, None))
    }

    /// The window, opened as [`Tasks::open_reading`] opens it, following
    /// `config` where it is given one, and looking as omorfos does
    /// otherwise.
    fn open_with(
        session: &mut Session,
        running: Vec<Running>,
        away: Option<Duration>,
        (machine, config): (fn(usize) -> System, Option<Store>),
    ) -> Self {
        let (ours, theirs) = UnixStream::pair().unwrap();
        session
            .compositor_mut()
            .insert_client(ours, omorfos::Roles::NONE)
            .unwrap();
        let running = Arc::new(Mutex::new(running));
        let begun = Arc::new(AtomicUsize::new(0));
        let (shared, count) = (Arc::clone(&running), Arc::clone(&begun));
        let (permit, permits) = mpsc::channel();
        // Each reading waits to be let be made, but for those once the
        // test has ended, which end the thread: as the machine is read,
        // first, so that the wait is not taken for a reading of the
        // processes held up.
        let system = Box::new(move || {
            let reading = count.fetch_add(1, Ordering::SeqCst) + 1;
            let _ = permits.recv();
            machine(reading)
        });
        let processes = Box::new(move || {
            let mut running = shared.lock().unwrap();
            for each in running.iter_mut() {
                each.process.ticks += each.rate;
            }
            let processes = running.iter().map(|each| each.process.clone()).collect();
            Ok(Reading { processes })
        });
        let setup = Setup {
            reads: Reads { system, processes },
            every: Duration::ZERO,
            warm_up: Duration::ZERO,
            units: Units {
                ticks_per_second: 100,
                page_size: 4096,
            },
            root: PathBuf::from("/"),
            config,
            words: Words::in_languages(&TASKS, &[]),
            size: SIZE,
            away,
            still: false,
        };
        let mut tasks = Self {
            window: TaskWindow::new(theirs, setup).unwrap(),
            running,
            permit,
            begun,
            now: Duration::ZERO,
        };
        // Shown, and read twice, so that each process has its figure.
        session.eventually(|session| {
            tasks.settle(session);
            tasks.window.places().is_some()
        });
        tasks.read_again(session);
        tasks.read_again(session);
        tasks
    }

    /// Lets the window and the compositor talk until they have nothing
    /// more to say to each other, each picture shown as a screen would.
    fn settle(&mut self, session: &mut Session) {
        for _ in 0..20 {
            assert!(!self.window.turn(self.now).unwrap(), "closed");
            session.step();
            session.send_frames(Duration::ZERO);
        }
    }

    /// Lets one more reading be made, and has the window take it, without
    /// the compositor reading anything meanwhile.
    fn read_unread(&mut self) {
        let from = self.window.readings();
        self.permit.send(()).unwrap();
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        while self.window.readings() == from {
            assert!(std::time::Instant::now() < deadline, "never taken");
            assert!(!self.window.turn(self.now).unwrap(), "closed");
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Lets one more reading be made, and waits until the window has taken
    /// it: as it counts what it has taken, as what made it counts it before
    /// it has been handed over.
    fn read_again(&mut self, session: &mut Session) {
        let from = self.window.readings();
        self.permit.send(()).unwrap();
        session.eventually(|session| {
            self.settle(session);
            self.window.readings() > from
        });
        self.settle(session);
    }

    /// Where the window's `(x, y)` is on the screen, whatever other windows
    /// there are.
    fn on_screen(session: &Session, (x, y): (i32, i32)) -> (i32, i32) {
        let desktop = session.compositor().desktop();
        let mut frames = desktop.frames();
        let frame = frames
            .find(|frame| frame.window().app_id == "omorfos-tasks")
            .unwrap();
        let origin = frame.client().origin;
        (origin.x + x, origin.y + y)
    }

    /// The middle of the window's `area`, on the screen.
    fn middle(session: &Session, (left, top, width, height): omorfos_ui::Area) -> (i32, i32) {
        let x = left + width.cast_signed() / 2;
        let y = top + height.cast_signed() / 2;
        Self::on_screen(session, (x, y))
    }

    /// The middle of the `row`th row's name, on the screen.
    fn row(&self, session: &Session, row: i32) -> (i32, i32) {
        let places = self.window.places().unwrap();
        let (top, tall) = places.rows;
        let left = places.table.0 + 24;
        Self::on_screen(session, (left, top + tall.cast_signed() * row + 14))
    }

    /// Whether the name in the `row`th row has ink well into its cell, as
    /// [`LONG`] has and [`SHORT`] has not.
    fn long_name_in(&self, session: &mut Session, row: i32) -> bool {
        let places = self.window.places().unwrap();
        let (top, tall) = places.rows;
        let top = top + tall.cast_signed() * row;
        let picture = session.draw();
        // The row's own ground, inside the table; and ink as far into the
        // name's cell as when the table began at the window's edge.
        let left = places.table.0;
        let (x, y) = Self::on_screen(session, (left + 4, top + 14));
        let ground = picture.at(x, y);
        (top + 6..top + tall.cast_signed() - 6).any(|down| {
            (left + 60..left + 150).any(|across| {
                let (x, y) = Self::on_screen(session, (across, down));
                picture.at(x, y) != ground
            })
        })
    }
}

fn point(session: &mut Session, (x, y): (i32, i32)) {
    let (x, y) = (f64::from(x), f64::from(y));
    session.compositor_mut().input(Input::Motion { x, y }, 0);
}

fn button(session: &mut Session, pressed: bool) {
    let input = Input::Button {
        button: LEFT_BUTTON,
        pressed,
    };
    session.compositor_mut().input(input, 0);
}

fn click(session: &mut Session, at: (i32, i32)) {
    point(session, at);
    button(session, true);
    button(session, false);
}

/// Presses and lets go of each of `keys` in turn, without letting the
/// window see any of them meanwhile.
fn type_keys(session: &mut Session, keys: &[Keycode]) {
    for &code in keys {
        for pressed in [true, false] {
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, 0);
        }
    }
}

/// The window opened over a long name, busiest, a short one, and `sleep`:
/// never told the user is away, as a test that takes its time on a busy
/// machine would be.
fn opened(session: &mut Session, sleeping: &Sleeping) -> Tasks {
    opened_away(session, sleeping, None)
}

/// The window opened over them, told the user is away after they have
/// done nothing for `away`, if ever.
fn opened_away(session: &mut Session, sleeping: &Sleeping, away: Option<Duration>) -> Tasks {
    let running = vec![
        made_up(4_000_001, LONG, 50),
        made_up(4_000_002, SHORT, 5),
        sleeping.running(0),
    ];
    Tasks::open(session, running, away)
}

/// Whether two colours are the same but for what rounding makes of them.
fn alike(one: u32, other: u32) -> bool {
    (0..4).all(|byte| {
        let channel = |pixel: u32| i32::try_from((pixel >> (byte * 8)) & 0xff).unwrap();
        (channel(one) - channel(other)).abs() <= 3
    })
}

/// The window's titlebar just over its body, and its body just under it,
/// `across` from its left, as drawn.
fn sheet_at(session: &mut Session, across: i32) -> (u32, u32) {
    let bar = Tasks::on_screen(session, (across, -4));
    let body = Tasks::on_screen(session, (across, 4));
    let picture = session.draw();
    (picture.at(bar.0, bar.1), picture.at(body.0, body.1))
}

/// Where the right edge of a window as wide as `wide` in the top left
/// corner of the screen is, from the task window's left.
fn edge_of(session: &Session, wide: i32) -> i32 {
    let (left, _) = Tasks::on_screen(session, (0, 0));
    wide - left
}

#[test]
fn the_window_stands_on_its_titlebars_glass_one_sheet_with_it() {
    let mut session = Session::new();
    session.blurring();
    // A red window behind, whose right edge the task window is over: what
    // is behind the titlebar and the window under it blurred alike.
    let mut red = session.connect();
    session.open(&mut red, "red", (200, 400), RED);
    let _tasks = Tasks::open(&mut session, vec![made_up(10, "busy", 5)], None);
    let edge = edge_of(&session, 200);
    let far = SIZE.0.cast_signed() - 40;
    assert!(
        edge > 8 && edge + 120 < far,
        "the red edge under the window: {edge}"
    );
    // Either side of the line between the titlebar and the window, where
    // nothing is drawn on either: the same glass, red bleeding under both
    // past the red window's edge, where neither is red.
    let (bar, body) = sheet_at(&mut session, edge + 4);
    assert!(alike(bar, body), "{bar:#x} and {body:#x}");
    let (_, beyond) = sheet_at(&mut session, far);
    assert!(
        crate::backdrops::red(body) > crate::backdrops::red(beyond) + 4,
        "blurred and seen through: {body:#x} by {beyond:#x}"
    );
}

#[test]
fn the_window_opens_with_a_row_for_each_process_the_busiest_first() {
    let mut session = Session::new();
    let sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let named = |session: &Session| {
        let desktop = session.compositor().desktop();
        let window = desktop.focused().and_then(|id| desktop.window(id)).unwrap();
        (window.app_id.clone(), window.title.clone())
    };
    assert_eq!(
        named(&session),
        ("omorfos-tasks".to_owned(), "Task manager".to_owned())
    );
    assert!(tasks.long_name_in(&mut session, 0), "the busiest first");
    assert!(!tasks.long_name_in(&mut session, 1));
    // Ink where the three rows are, and none under them down to the
    // table's foot.
    let places = tasks.window.places().unwrap().clone();
    let (top, tall) = places.rows;
    let (left, table_top, _, table_tall) = places.table;
    let foot = table_top + table_tall.cast_signed();
    let picture = session.draw();
    let ink = |downs: std::ops::Range<i32>| {
        let (x, y) = Tasks::on_screen(&session, (left + 4, downs.start));
        let ground = picture.at(x, y);
        downs.into_iter().any(|down| {
            (left + 4..left + 40).any(|across| {
                let (x, y) = Tasks::on_screen(&session, (across, down));
                picture.at(x, y) != ground
            })
        })
    };
    let row = |row: i32| {
        let top = top + tall.cast_signed() * row;
        top + 4..top + tall.cast_signed() - 4
    };
    assert!(ink(row(0)) && ink(row(1)) && ink(row(2)));
    let under = top + tall.cast_signed() * 3;
    assert!(foot > under, "room under the rows");
    // Down to the table's foot, where the foot's hairline begins.
    assert!(!ink(under..foot));
    tasks.settle(&mut session);
}

#[test]
fn a_screen_unplugged_while_it_is_open_leaves_the_window_as_it_was() {
    let mut session = Session::new();
    let sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let other = session.add_output((640, 480));
    tasks.settle(&mut session);
    session.compositor_mut().remove_output(&other);
    tasks.settle(&mut session);
    tasks.read_again(&mut session);
    assert!(tasks.long_name_in(&mut session, 0));
    assert!(!tasks.long_name_in(&mut session, 1));
}

#[test]
fn the_pointer_over_the_list_holds_its_order_through_a_reading_and_leaving_sorts_it() {
    let mut session = Session::new();
    let sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let row = tasks.row(&session, 1);
    point(&mut session, row);
    tasks.settle(&mut session);
    // The short one is now by far the busiest.
    for each in tasks.running.lock().unwrap().iter_mut() {
        if each.process.name == SHORT {
            each.rate = 500;
        }
    }
    tasks.read_again(&mut session);
    assert!(
        tasks.long_name_in(&mut session, 0),
        "held under the pointer"
    );
    assert!(!tasks.long_name_in(&mut session, 1));

    // Onto the search, off the list, they are sorted again.
    let search = Tasks::middle(&session, tasks.window.places().unwrap().search);
    point(&mut session, search);
    tasks.settle(&mut session);
    assert!(!tasks.long_name_in(&mut session, 0), "sorted again");
    assert!(tasks.long_name_in(&mut session, 1));
}

#[test]
fn a_reading_handed_over_as_the_pointer_comes_onto_the_list_is_held_under_it() {
    let mut session = Session::new();
    let sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    // The short one is now by far the busiest, at the next reading, made
    // and handed over, which it is once the one after it is begun.
    for each in tasks.running.lock().unwrap().iter_mut() {
        if each.process.name == SHORT {
            each.rate = 500;
        }
    }
    let begun = tasks.begun.load(Ordering::SeqCst);
    tasks.permit.send(()).unwrap();
    session.eventually(|_| tasks.begun.load(Ordering::SeqCst) > begun);
    // And the pointer comes onto the list: both are taken in one turn.
    let row = tasks.row(&session, 1);
    point(&mut session, row);
    session.step();
    let taken = tasks.window.readings();
    assert!(!tasks.window.turn(tasks.now).unwrap());
    assert_eq!(tasks.window.readings(), taken + 1, "in that turn");
    tasks.settle(&mut session);
    assert!(
        tasks.long_name_in(&mut session, 0),
        "held as the pointer came"
    );
}

#[test]
fn readings_while_the_compositor_reads_nothing_are_drawn_once_it_is_ready_for_them() {
    let mut session = Session::new();
    let sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    // A reading drawn at once, as the last picture has been shown; and
    // its picture not yet shown, as the compositor reads nothing.
    tasks.read_unread();
    for each in tasks.running.lock().unwrap().iter_mut() {
        if each.process.name == SHORT {
            each.rate = 500;
        }
    }
    // Many more readings, meanwhile.
    for _ in 0..30 {
        tasks.read_unread();
    }
    // It reads, and has shown nothing since: no picture was drawn for any
    // of them, as none was to be before the last was shown.
    for _ in 0..5 {
        session.step();
        assert!(!tasks.window.turn(tasks.now).unwrap());
    }
    assert!(tasks.long_name_in(&mut session, 0), "as it was");
    // Shown, the newest is drawn.
    tasks.settle(&mut session);
    assert!(!tasks.long_name_in(&mut session, 0), "the newest");
    assert!(tasks.long_name_in(&mut session, 1));
}

#[test]
fn a_double_click_on_end_task_leaves_the_process_running() {
    let mut session = Session::new();
    let mut sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let row = tasks.row(&session, 2);
    click(&mut session, row);
    tasks.settle(&mut session);
    let end = Tasks::middle(&session, tasks.window.places().unwrap().end);
    click(&mut session, end);
    click(&mut session, end);
    tasks.settle(&mut session);
    tasks.now += Duration::from_secs(2);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some(), "asked");
    assert!(sleeping.alive());
}

#[test]
fn from_the_keyboard_alone_a_process_is_found_and_ended() {
    let mut session = Session::new();
    let mut sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    // Opened on the list, what is typed there searches; and Tab round the
    // row of controls, View last, and the sidebar back to it chooses the
    // first row found.
    type_keys(&mut session, &[S, L, E, E, P, TAB, TAB, TAB, TAB, TAB, TAB]);
    tasks.settle(&mut session);
    type_keys(&mut session, &[DELETE]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some());
    // Past the half second, to End, and past it again there.
    tasks.now += Duration::from_millis(600);
    type_keys(&mut session, &[TAB]);
    tasks.settle(&mut session);
    tasks.now += Duration::from_millis(600);
    type_keys(&mut session, &[RETURN]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_none());
    session.eventually(|_| !sleeping.alive());
    assert_eq!(sleeping.0.wait().unwrap().signal(), Some(15));
}

#[test]
fn escape_on_the_question_answers_no() {
    let mut session = Session::new();
    let mut sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let row = tasks.row(&session, 2);
    click(&mut session, row);
    tasks.settle(&mut session);
    let end = Tasks::middle(&session, tasks.window.places().unwrap().end);
    click(&mut session, end);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some());
    type_keys(&mut session, &[ESCAPE]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_none());
    tasks.read_again(&mut session);
    assert!(sleeping.alive());
}

#[test]
fn ctrl_w_closes_the_window_with_a_question_up_and_ends_nothing() {
    let mut session = Session::new();
    let mut sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let row = tasks.row(&session, 2);
    click(&mut session, row);
    tasks.settle(&mut session);
    type_keys(&mut session, &[DELETE]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some());
    tasks.now += Duration::from_secs(5);
    for (code, pressed) in [(CTRL, true), (W, true), (W, false), (CTRL, false)] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
    session.eventually(|session| {
        session.step();
        tasks.window.turn(tasks.now).unwrap()
    });
    assert!(sleeping.alive());
}

/// A session whose screens go off after five seconds without input, the
/// window opened in it asking whether `sleep` is to be ended, its question
/// shown long since.
fn asked_dozing(sleeping: &Sleeping) -> (Session, Tasks) {
    let mut session = Session::with_config(&[("config.yaml", "idle: { screen_off: 5 }\n")]);
    session.step();
    // Real time, as the compositor counts it: far longer than the test
    // takes between one input and the next, which would each else be the
    // first the user comes back with; and waited for once, below.
    let mut tasks = opened_away(&mut session, sleeping, Some(Duration::from_secs(3)));
    let row = tasks.row(&session, 2);
    click(&mut session, row);
    tasks.settle(&mut session);
    let end = Tasks::middle(&session, tasks.window.places().unwrap().end);
    click(&mut session, end);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some());
    tasks.now += Duration::from_secs(10);
    tasks.settle(&mut session);
    (session, tasks)
}

/// The user goes away: the window is told so, and the screens go off.
fn away(session: &mut Session, tasks: &mut Tasks) {
    session.eventually(|session| {
        tasks.settle(session);
        tasks.window.away()
    });
    crate::idle::screens_off(session);
    tasks.settle(session);
}

#[test]
fn the_click_that_wakes_the_screens_does_not_end_the_process_asked_of() {
    let mut sleeping = Sleeping::start();
    let (mut session, mut tasks) = asked_dozing(&sleeping);
    let give = tasks.window.places().unwrap().question.unwrap().1[1];
    let give = Tasks::middle(&session, give);
    away(&mut session, &mut tasks);
    // The click that wakes them, on End, which could not be seen.
    click(&mut session, give);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some(), "asked");
    assert!(sleeping.alive());
    // Half a second on, seen, End ends it.
    tasks.now += Duration::from_millis(600);
    click(&mut session, give);
    tasks.settle(&mut session);
    session.eventually(|_| !sleeping.alive());
}

#[test]
fn the_key_that_wakes_the_screens_does_not_end_the_process_asked_of() {
    let mut sleeping = Sleeping::start();
    let (mut session, mut tasks) = asked_dozing(&sleeping);
    // The keyboard on End, rested there.
    type_keys(&mut session, &[TAB]);
    tasks.settle(&mut session);
    tasks.now += Duration::from_secs(1);
    tasks.settle(&mut session);
    away(&mut session, &mut tasks);
    // Enter, which wakes them.
    type_keys(&mut session, &[RETURN]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some(), "asked");
    assert!(sleeping.alive());
    tasks.now += Duration::from_millis(600);
    type_keys(&mut session, &[RETURN]);
    tasks.settle(&mut session);
    session.eventually(|_| !sleeping.alive());
}

#[test]
fn keys_typed_before_the_question_shows_do_not_answer_it() {
    let mut session = Session::new();
    let mut sleeping = Sleeping::start();
    let mut tasks = opened(&mut session, &sleeping);
    let row = tasks.row(&session, 2);
    click(&mut session, row);
    tasks.settle(&mut session);
    // Delete, and before the window has drawn what it asks, Tab to End,
    // typed ahead as by a slow machine, long after it was opened.
    tasks.now += Duration::from_secs(5);
    type_keys(&mut session, &[DELETE, TAB]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_some());
    // The Tab moved nothing: Enter, long after, is on Keep running.
    tasks.now += Duration::from_secs(5);
    type_keys(&mut session, &[RETURN]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().question.is_none());
    tasks.read_again(&mut session);
    assert!(sleeping.alive());
}

/// The task manager started as a program is, on a thread of its own, by
/// `omorfos_tasks::start` in `session`, which it reaches by the display's
/// name: its exit status, and what it said on its errors, once it ends.
fn started(session: &mut Session) -> std::thread::JoinHandle<(u8, String)> {
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-tasks")).unwrap();
    session.inner().serve(socket, omorfos::Roles::NONE).unwrap();
    let variables: Vec<(&str, OsString)> = vec![
        ("XDG_RUNTIME_DIR", runtime.clone().into_os_string()),
        ("WAYLAND_DISPLAY", OsString::from("wayland-tasks")),
        ("HOME", runtime.into_os_string()),
    ];
    std::thread::spawn(move || {
        let variable = |name: &str| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.and_then(|(_, value)| value.to_str().map(str::to_owned))
        };
        // Not a terminal, as from the launcher.
        let nothing = std::fs::File::open("/dev/null").unwrap();
        let (mut written, mut errors) = (Vec::new(), Vec::new());
        let status = omorfos_tasks::start(
            nothing.as_fd(),
            nothing.as_fd(),
            (&mut written, &mut errors),
            &variable,
            false,
        );
        (status, String::from_utf8(errors).unwrap())
    })
}

#[test]
fn started_outside_a_terminal_it_opens_its_window_and_closing_the_window_ends_it() {
    let mut session = Session::new();
    let tasks = started(&mut session);
    session.eventually(|session| {
        tasks.is_finished() || session.compositor().desktop().frames().count() == 1
    });
    if tasks.is_finished() {
        // Ended before its window opened: what it said is why.
        let ended = tasks.join().unwrap();
        assert_eq!(ended, (0, "its window opened".to_owned()), "it ended early");
        return;
    }
    // Drawn, as its frame is only once it is, and asked to close, as the
    // window the keyboard is on: the frame is the screen's size or more,
    // so its close button is not where a smaller window's is.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Close);
    session.eventually(|session| {
        session.step();
        tasks.is_finished()
    });
    assert_eq!(tasks.join().unwrap(), (0, String::new()));
}

/// The window served on a thread of its own, as a program serves it, in
/// `session`: what serving it came to, once it ends.
fn served(session: &mut Session) -> std::thread::JoinHandle<Result<(), String>> {
    served_following(session, None)
}

/// The window served as [`served`] serves it, following the configuration
/// in `config` as it changes, where it is given one.
fn served_following(
    session: &mut Session,
    config: Option<PathBuf>,
) -> std::thread::JoinHandle<Result<(), String>> {
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::NONE)
        .unwrap();
    std::thread::spawn(move || {
        let setup = Setup {
            reads: Reads {
                system: Box::new(System::default),
                processes: Box::new(|| Ok(Reading::default())),
            },
            // Read once, as it starts, and not again while the test lasts.
            every: Duration::from_secs(3600),
            warm_up: Duration::from_secs(3600),
            units: Units {
                ticks_per_second: 100,
                page_size: 4096,
            },
            root: PathBuf::from("/"),
            config: config.map(Store::open),
            words: Words::in_languages(&TASKS, &[]),
            size: SIZE,
            away: None,
            still: false,
        };
        let window = TaskWindow::new(theirs, setup);
        window
            .and_then(|mut window| window.serve(&mut std::io::sink()))
            .map_err(|failure| failure.to_string())
    })
}

/// A theme whose windows' glass is red, with focus and without, and not
/// to be seen through, so that the window's ground is red under any
/// compositor.
const RED_GLASS: &str = ":root { --glass-window: #c82828; --glass-window-dim: #c82828; }\n";

#[test]
fn the_window_follows_a_theme_changed_while_it_is_open_one_sheet_with_its_titlebar() {
    let mut session = Session::new();
    let mut tasks = Tasks::open_following(&mut session, vec![made_up(10, "busy", 5)]);
    let far = SIZE.0.cast_signed() - 40;
    let (bar, body) = sheet_at(&mut session, far);
    assert!(alike(bar, body), "{bar:#x} and {body:#x}");
    assert!(crate::backdrops::red(body) < 0x80, "not red yet: {body:#x}");
    // Edited while it is open, as by hand or by the sun, the theme is
    // followed by the titlebar and the window under it alike.
    session.write_config("theme.css", RED_GLASS);
    session.eventually(|session| {
        tasks.settle(session);
        let (bar, body) = sheet_at(session, far);
        body == 0xffc8_2828 && bar == body
    });
}

#[test]
fn served_the_window_is_woken_by_its_theme_changing_while_nothing_else_happens() {
    let mut session = Session::new();
    // A configuration of its own, which the compositor does not read, so
    // that nothing the compositor says wakes it as the theme changes.
    let own = tempfile::tempdir().unwrap();
    let served = served_following(&mut session, Some(own.path().to_owned()));
    session.eventually(|session| {
        assert!(!served.is_finished(), "it ended early");
        session.compositor().desktop().frames().count() == 1
    });
    // Every picture it put on the window shown, and let go of, until it
    // has put none on it for two seconds, longer than painting one takes
    // it: it has nothing to do, and sleeps, with nothing asked of the
    // compositor that is not answered.
    let still = crate::common::patience(Duration::from_secs(2));
    let mut since = std::time::Instant::now();
    session.eventually(|session| {
        let drawn = session.draw();
        session.send_frames(Duration::ZERO);
        std::thread::sleep(Duration::from_millis(20));
        if drawn.damaged {
            since = std::time::Instant::now();
        }
        since.elapsed() >= still
    });
    // Told nothing more, with time to take in what it was told last, so
    // that it is asleep as the theme changes.
    std::thread::sleep(Duration::from_millis(250));
    let far = SIZE.0.cast_signed() - 40;
    std::fs::write(own.path().join("theme.css"), RED_GLASS).unwrap();
    // The compositor only takes in what it sends, with no time passing
    // and no frame shown, so that it tells it nothing that would wake it:
    // what wakes it is the theme changing, or nothing does. Woken, it puts
    // the first picture of its change on the window.
    let patience = crate::common::patience(Duration::from_secs(10));
    let deadline = std::time::Instant::now() + patience;
    loop {
        session.step();
        if session.draw().damaged {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "never woken by its theme changing within {patience:?}"
        );
        std::thread::sleep(Duration::from_millis(5));
    }
    // The rest of the change drawn a frame at a time, as a screen shows it.
    session.eventually(|session| {
        session.send_frames(Duration::ZERO);
        sheet_at(session, far).1 == 0xffc8_2828
    });
    click(&mut session, CLOSE);
    session.eventually(|session| {
        session.step();
        served.is_finished()
    });
    assert_eq!(served.join().unwrap(), Ok(()));
}

#[test]
fn served_the_window_wakes_to_show_a_tooltip_the_pointer_rests_on_while_nothing_else_happens() {
    let mut session = Session::new();
    let served = served(&mut session);
    session.eventually(|session| {
        assert!(!served.is_finished(), "it ended early");
        session.compositor().desktop().frames().count() == 1
    });
    // The button that folds the sidebar, at the start of the row of
    // controls, as the theme lays it out; and the room under it, where its
    // tooltip hangs.
    let theme = omorfos_config::Theme::default();
    let room = theme
        .style(omorfos_config::Part::Tasks, omorfos_config::States::NONE)
        .padding;
    let tall = theme
        .style(
            omorfos_config::Part::TasksButton,
            omorfos_config::States::NONE,
        )
        .height;
    let (left, top) = (room.left.cast_signed(), room.top.cast_signed());
    let fold = (left + 8, top + tall.cast_signed() / 2);
    let under = (left, top + tall.cast_signed() + 2, 40, 16);
    // Every picture it put on the window shown, until it has put none on
    // it for two seconds: it has nothing to do, and sleeps.
    let still = crate::common::patience(Duration::from_secs(2));
    let mut since = std::time::Instant::now();
    session.eventually(|session| {
        let drawn = session.draw();
        session.send_frames(Duration::ZERO);
        std::thread::sleep(Duration::from_millis(20));
        if drawn.damaged {
            since = std::time::Instant::now();
        }
        since.elapsed() >= still
    });
    let before = session.draw();
    // The pointer comes to rest on it, and nothing else happens: what is
    // shown there half a second later is shown only where that wakes it.
    let at = Tasks::on_screen(&session, fold);
    point(&mut session, at);
    session.eventually(|session| {
        session.step();
        session.send_frames(Duration::ZERO);
        std::thread::sleep(Duration::from_millis(5));
        let now = session.draw();
        changed(session, (&now, &before), under) > 20
    });
    click(&mut session, CLOSE);
    session.eventually(|session| {
        session.step();
        served.is_finished()
    });
    assert_eq!(served.join().unwrap(), Ok(()));
}

#[test]
fn served_the_window_runs_until_its_close_button_is_pressed() {
    let mut session = Session::new();
    let served = served(&mut session);
    session.eventually(|session| {
        assert!(!served.is_finished(), "it ended early");
        session.compositor().desktop().frames().count() == 1
    });
    click(&mut session, CLOSE);
    session.eventually(|session| {
        session.step();
        served.is_finished()
    });
    assert_eq!(served.join().unwrap(), Ok(()));
}

/// A machine that says only its memory, in use from 5 GiB to 8 GiB of 16
/// as `reading` goes on, so that its graph has a line, and the rest is
/// not said.
fn memory_only(reading: usize) -> System {
    const GIB: u64 = 1 << 30;
    let more = u64::try_from(reading % 4).unwrap();
    System {
        memory: Memory {
            total: Some(16 * GIB),
            available: Some((8 + more) * GIB),
            ..Memory::default()
        },
        ..System::default()
    }
}

/// How many pixels of `picture` differ from `before` in the window's
/// `(left, top, width, height)`, on the screen.
fn changed(
    session: &Session,
    (picture, before): (&Picture, &Picture),
    area: omorfos_ui::Area,
) -> usize {
    let (left, top, width, height) = area;
    let mut count = 0;
    for down in top..top + height.cast_signed() {
        for across in left..left + width.cast_signed() {
            let (x, y) = Tasks::on_screen(session, (across, down));
            count += usize::from(picture.at(x, y) != before.at(x, y));
        }
    }
    count
}

#[test]
fn a_graph_of_the_resources_marks_the_moment_under_the_pointer_says_it_in_its_head_and_shows_a_table()
 {
    let mut session = Session::new();
    let sleeping = Sleeping::start();
    let running = vec![sleeping.running(0)];
    let mut tasks = Tasks::open_reading(&mut session, running, None, memory_only);
    // Resources, from the sidebar, folded to its strip in a window this
    // narrow: a press on its sign, the strip staying as it is.
    assert!(tasks.window.told().folded);
    let entry = Tasks::middle(&session, tasks.window.places().unwrap().views[1]);
    click(&mut session, entry);
    tasks.settle(&mut session);
    tasks.now += Duration::from_secs(1);
    tasks.settle(&mut session);
    let places = tasks.window.places().unwrap().clone();
    assert_eq!(places.views.len(), 2, "still its strip");
    assert!(places.list.2 > 0, "the view of the resources");
    let told = tasks.window.told();
    assert_eq!(told.views[1], ("Resources".to_owned(), true));
    assert!(told.folded);
    let (_, graph) = places.charts[0];
    let still = session.draw();
    // The pointer half way across it, and a third of the way down, which
    // is above its line.
    let (x, y) = (
        graph.0 + graph.2.cast_signed() / 2,
        graph.1 + graph.3.cast_signed() / 3,
    );
    let under = Tasks::on_screen(&session, (x, y));
    point(&mut session, under);
    tasks.settle(&mut session);
    let pointed = session.draw();
    // A fine line down the graph at the moment nearest the pointer, a pixel
    // wide, and nothing else over the graph: no box beside it.
    let tall = graph.3;
    let columns: Vec<i32> = (graph.0..graph.0 + graph.2.cast_signed())
        .filter(|across| changed(&session, (&pointed, &still), (*across, graph.1, 1, tall)) > 0)
        .collect();
    assert!((1..=2).contains(&columns.len()), "{columns:?}");
    let down = changed(&session, (&pointed, &still), (columns[0], graph.1, 1, tall));
    assert!(
        down > usize::try_from(tall / 2).unwrap(),
        "{down} of {tall}"
    );
    // Its head says the figure then, and when, in place of the newest.
    let tile = places.tiles[0];
    let head = (tile.0, tile.1, tile.2, (graph.1 - tile.1).unsigned_abs());
    assert!(changed(&session, (&pointed, &still), head) > 20);
    // Moved off, onto the View button, both are gone.
    let view = Tasks::middle(&session, places.view);
    point(&mut session, view);
    tasks.settle(&mut session);
    let off = session.draw();
    assert_eq!(changed(&session, (&off, &still), graph), 0);
    assert_eq!(changed(&session, (&off, &still), head), 0, "the newest");
    // Show as tables, the last row of the View menu its button opens,
    // chosen from the keyboard: a table in the graph's place, its headings
    // across its top, where the graph had nothing at its top.
    click(&mut session, view);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().menu.is_some(), "opened");
    // From its last row, the slowest pace, up past the other two.
    type_keys(&mut session, &[END, UP, UP, UP, RETURN]);
    tasks.settle(&mut session);
    assert!(tasks.window.places().unwrap().menu.is_none(), "closed");
    let table = session.draw();
    let top = (graph.0 + 100, graph.1, graph.2 - 100, 28);
    let ground = |picture: &Picture| {
        let (x, y) = Tasks::on_screen(&session, (graph.0 + 4, graph.1 + 4));
        picture.at(x, y)
    };
    let inked = |picture: &Picture| {
        let base = ground(picture);
        (top.1..top.1 + 28).any(|down| {
            (top.0..top.0 + top.2.cast_signed()).any(|across| {
                let (x, y) = Tasks::on_screen(&session, (across, down));
                picture.at(x, y) != base
            })
        })
    };
    assert!(!inked(&off), "a graph has nothing at its top");
    assert!(inked(&table), "a table has its headings there");
}

#[test]
fn served_the_window_gives_up_when_the_session_ends() {
    let mut session = Session::new();
    let served = served(&mut session);
    session.eventually(|session| session.compositor().desktop().frames().count() == 1);
    drop(session);
    assert!(served.join().unwrap().is_err());
}

#[test]
fn the_pointer_is_a_text_beam_over_the_search_and_an_arrow_over_the_rows() {
    let sleeping = Sleeping::start();
    let mut session = Session::new();
    theme(&mut session);
    let mut tasks = opened(&mut session, &sleeping);
    let (x, y) = Tasks::middle(&session, tasks.window.places().unwrap().search);
    pointer_at(&mut session, x, y);
    tasks.settle(&mut session);
    assert_eq!(color_at(&mut session, x, y), BLUE, "the text beam");
    let (x, y) = tasks.row(&session, 0);
    pointer_at(&mut session, x, y);
    tasks.settle(&mut session);
    assert_eq!(color_at(&mut session, x, y), GREEN, "the arrow");
}
