//! Sharing the screen through the portal: an application asks, the user
//! is asked, and what it is given is a stream in PipeWire of what the
//! screen shows, which it reads for as long as the session lasts.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::cell::Cell;
use std::collections::HashMap;
use std::ffi::OsString;
use std::io::Cursor;
use std::path::PathBuf;
use std::process::{Child, Command};
use std::rc::Rc;
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use omorfos::Roles;
use pipewire as pw;
use pw::properties::properties;
use pw::spa;
use pw::spa::param::format::{FormatProperties, MediaSubtype, MediaType};
use pw::spa::pod::{Pod, Value as PodValue, serialize::PodSerializer};
use smithay::reexports::wayland_server::ListeningSocket;
use xdg_desktop_portal_omorfos::{NAME, PATH, SCREENCAST, SESSION};
use zbus::blocking::Connection;
use zbus::blocking::connection::Builder;
use zbus::zvariant::{ObjectPath, OwnedValue, Value};

use smithay::backend::allocator::{Format, Fourcc, Modifier};

use crate::common::{Event, HEIGHT, LayerShape, Session, WIDTH, key};
use crate::windows::{BACKGROUND, BLUE, GREEN, RED};
use omorfos::Input;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use wayland_protocols_wlr::layer_shell::v1::client::{
    zwlr_layer_shell_v1::Layer,
    zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity},
};

/// A bus of the test's own, gone when the test is.
struct Daemon {
    child: Child,
    address: String,
    /// The portal, once it has been asked for: one program throughout, as
    /// another taking its name would be a portal started anew, whose
    /// sessions the service forgets.
    portal: std::sync::OnceLock<Connection>,
    _directory: tempfile::TempDir,
}

impl Daemon {
    fn start() -> Self {
        use std::io::{BufRead, BufReader};
        let directory = tempfile::TempDir::new().unwrap();
        let listen = format!("--address=unix:path={}/bus", directory.path().display());
        // Killed by the kernel once the thread that started it ends, so
        // that a test killed before it could stop it leaves none running.
        let mut child = Command::new("setpriv")
            .args(["--pdeathsig", "KILL", "--", "dbus-daemon", "--session"])
            .args(["--nofork", "--print-address=1", &listen])
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut address = String::new();
        let stdout = child.stdout.take().unwrap();
        BufReader::new(stdout).read_line(&mut address).unwrap();
        Self {
            child,
            address: address.trim().to_owned(),
            portal: std::sync::OnceLock::new(),
            _directory: directory,
        }
    }

    /// The portal that passes applications' questions on: a program on the
    /// bus that is not the service, with the portal's name, which the
    /// service answers questions for alone.
    fn peer(&self) -> Connection {
        use zbus::fdo::RequestNameFlags;
        let portal = self.portal.get_or_init(|| {
            let portal = Builder::address(self.address.as_str())
                .unwrap()
                .build()
                .unwrap();
            let flags = RequestNameFlags::ReplaceExisting | RequestNameFlags::AllowReplacement;
            portal
                .request_name_with_flags("org.freedesktop.portal.Desktop", flags)
                .unwrap();
            portal
        });
        portal.clone()
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// A PipeWire of the test's own, gone when the test is. Its socket is in
/// a folder of a short name: one may be no longer than 108 bytes.
struct Pipewire {
    child: Child,
    folder: tempfile::TempDir,
}

impl Pipewire {
    fn start() -> Self {
        let folder = tempfile::Builder::new()
            .prefix("pw")
            .tempdir_in("/tmp")
            .unwrap();
        // Killed by the kernel once the thread that started it ends, so
        // that a test killed before it could stop it leaves none running.
        let child = Command::new("setpriv")
            .args(["--pdeathsig", "KILL", "--", "pipewire"])
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("XDG_RUNTIME_DIR", folder.path())
            .env("PIPEWIRE_RUNTIME_DIR", folder.path())
            .env("HOME", folder.path())
            // Its complaints, of having no session bus above all, are not
            // to go to the journal of whoever runs the tests.
            .env("PIPEWIRE_LOG_SYSTEMD", "false")
            .stderr(std::process::Stdio::null())
            .spawn()
            .unwrap();
        // Its socket is there a moment before it listens on it, and a
        // connection made in that moment is refused: it is ready once one
        // is taken.
        let socket = folder.path().join("pipewire-0");
        for _ in 0..500 {
            if std::os::unix::net::UnixStream::connect(&socket).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        Self { child, folder }
    }

    fn socket(&self) -> PathBuf {
        self.folder.path().join("pipewire-0")
    }
}

impl Drop for Pipewire {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Set for the test that starts a bus and a PipeWire and waits to be
/// killed, which is run by the one after it as a process of its own, and
/// does nothing otherwise.
const KILLED: &str = "OMORFOS_TEST_KILLED";

#[test]
fn a_bus_and_a_pipewire_are_started_and_the_test_waits_to_be_killed() {
    use std::io::Write;
    if std::env::var_os(KILLED).is_none() {
        return;
    }
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut out = std::io::stdout().lock();
    writeln!(out, "started {} {}", daemon.child.id(), pipewire.child.id()).unwrap();
    out.flush().unwrap();
    std::thread::sleep(Duration::from_secs(60));
}

#[test]
fn a_test_killed_midway_leaves_neither_its_bus_nor_its_pipewire_running() {
    use std::io::{BufRead, BufReader};
    // A test is killed so by a timeout, or by Ctrl-C, which run nothing
    // of the test's to stop what it started.
    let mut test = Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "sharing::a_bus_and_a_pipewire_are_started_and_the_test_waits_to_be_killed",
            "--nocapture",
        ])
        .env(KILLED, "1")
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    let said = BufReader::new(test.stdout.take().unwrap()).lines();
    let started = said
        .map(Result::unwrap)
        .find_map(|line| line.strip_prefix("started ").map(str::to_owned))
        .unwrap();
    test.kill().unwrap();
    test.wait().unwrap();
    // Once gone, a process is no longer one, nor one ended and not yet
    // waited on.
    let running = |process: &str| {
        let stat = std::fs::read_to_string(format!("/proc/{process}/stat"));
        // The state follows the name, which is in brackets.
        let state = stat.map(|stat| stat.rsplit(')').next().unwrap().trim_start().to_owned());
        state.is_ok_and(|state| !state.starts_with('Z'))
    };
    let names = ["the bus", "PipeWire"];
    for _ in 0..500 {
        if !started.split(' ').any(running) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let left = started.split(' ').zip(names);
    let left: Vec<_> = left.filter(|(process, _)| running(process)).collect();
    for (process, _) in &left {
        let _ = Command::new("kill").args(["-9", process]).status();
    }
    panic!("left running, and now killed: {left:?}");
}

/// What a call was answered with.
type Answered = (u32, HashMap<String, OwnedValue>);

/// May ask over everything and take pictures, as the compositor starts it.
const ITS_OWN: Roles = Roles::PANEL.with(Roles::OVERLAY).with(Roles::CAPTURE);

/// Starts the program answering the portals in the session, with PipeWire
/// at `remote`, and waits until it answers on the bus.
fn start(session: &mut Session, daemon: &Daemon, roles: Roles, remote: &str) -> JoinHandle<String> {
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-sharing")).unwrap();
    session.inner().serve(socket, roles).unwrap();
    let variables = [
        ("XDG_RUNTIME_DIR", runtime.clone().into_os_string()),
        ("WAYLAND_DISPLAY", OsString::from("wayland-sharing")),
        ("HOME", runtime.clone().into_os_string()),
        ("DBUS_SESSION_BUS_ADDRESS", OsString::from(&daemon.address)),
        ("PIPEWIRE_REMOTE", OsString::from(remote)),
        // Where windows are is asked here, once a test listens.
        ("OMORFOS_SOCKET", runtime.join("ipc.sock").into_os_string()),
    ];
    let running = std::thread::spawn(move || {
        let variable = |name: &str| {
            let found = variables.iter().find(|(known, _)| *known == name);
            found.map(|(_, value)| value.clone())
        };
        xdg_desktop_portal_omorfos::start(&variable).to_string()
    });
    let peer = daemon.peer();
    let bus = "org.freedesktop.DBus";
    session.eventually_within(Duration::from_secs(10), |session| {
        session.step();
        let asked = peer.call_method(Some(bus), "/", Some(bus), "NameHasOwner", &(NAME,));
        asked.unwrap().body().deserialize::<bool>().unwrap() || running.is_finished()
    });
    running
}

/// Calls the backend as the portal does, for sharing the screen.
fn call(
    peer: &Connection,
    method: &str,
    body: &(impl serde::Serialize + zbus::zvariant::DynamicType),
) -> zbus::Result<Answered> {
    let reply = peer.call_method(Some(NAME), PATH, Some(SCREENCAST), method, body)?;
    Ok(reply.body().deserialize().unwrap())
}

fn path(text: &str) -> ObjectPath<'_> {
    ObjectPath::try_from(text).unwrap()
}

/// Makes a session and chooses what to share in it, with the pointer
/// drawn in or not.
/// How a call asks for the pointer to be shown, by the portal's numbers.
const HIDDEN: u32 = 1;
const DRAWN: u32 = 2;
const BESIDE: u32 = 4;

fn make(peer: &Connection, session: &str, cursor: u32) {
    make_of(peer, session, cursor, SCREENS);
}

/// The kinds of thing an application asks may be shared: a screen.
const SCREENS: u32 = 1;
/// A screen or a window.
const SCREENS_AND_WINDOWS: u32 = 1 | 2;

/// Makes a session in which what `types` says may be shared.
fn make_of(peer: &Connection, session: &str, cursor: u32, types: u32) {
    let none: HashMap<&str, Value<'_>> = HashMap::new();
    let request = "/org/freedesktop/portal/desktop/request/1_1/make";
    let made = call(
        peer,
        "CreateSession",
        &(path(request), path(session), "org.example.Call", none),
    );
    assert_eq!(made.unwrap().0, 0);
    let options = HashMap::from([
        ("types", Value::U32(types)),
        ("cursor_mode", Value::U32(cursor)),
    ]);
    let chosen = call(
        peer,
        "SelectSources",
        &(path(request), path(session), "org.example.Call", options),
    );
    assert_eq!(chosen.unwrap().0, 0);
}

/// Asks to start sharing in a session, and waits for the answer on a
/// thread of its own.
fn begin(daemon: &Daemon, session: &'static str) -> JoinHandle<Answered> {
    let peer = daemon.peer();
    std::thread::spawn(move || {
        let none: HashMap<&str, Value<'_>> = HashMap::new();
        let request = "/org/freedesktop/portal/desktop/request/1_1/start";
        let body = (path(request), path(session), "org.example.Call", "", none);
        call(&peer, "Start", &body).unwrap()
    })
}

/// The colour of a question on the screen, where it is.
fn question() -> u32 {
    let looks = omorfos_config::Theme::default();
    let looks = looks
        .style(omorfos_config::Part::Launcher, omorfos_config::States::NONE)
        .background;
    // Glass, which is solid in its colour where nothing is blurred.
    u32::from_be_bytes([u8::MAX, looks.red, looks.green, looks.blue])
}

/// Draws until the question is on the screen, each frame shown as a
/// screen would show it, which the portal counts it seen from, and a moment
/// longer, as its button that gives answers nothing until then (ADR 111).
fn asked(session: &mut Session) {
    session.eventually(question_up);
    // Half a second from when the portal is told it was shown, which on a
    // busy machine is a while after.
    std::thread::sleep(Duration::from_secs(1));
}

/// Says yes, as a user does: the keyboard to the button that gives, from
/// The screen, every fourth pixel across and down: enough to see a ring
/// move.
fn looks(session: &mut Session) -> Vec<u32> {
    let picture = session.draw();
    let at = |y| (0..WIDTH).step_by(4).map(move |x| (x, y));
    let all = (0..HEIGHT).step_by(4).flat_map(at);
    all.map(|(x, y)| picture.at(x, y)).collect()
}

/// Whether the question is on the screen, the frame drawn being shown on
/// it, as a screen would show it: the portal counts the question as seen
/// from when the compositor says so (ADR 111).
fn question_up(session: &mut Session) -> bool {
    let up = drawn_up(session);
    session.present(None, None);
    // And the programs told so.
    session.step();
    up
}

/// Whether the question is in a frame drawn now, nothing that programs
/// asked for meanwhile taken in.
fn drawn_up(session: &mut Session) -> bool {
    session.draw().at(WIDTH / 2, HEIGHT / 2) == question()
}

/// Moves the keyboard from Cancel to the button that gives with Tab, and
/// waits until its ring is seen there. A Tab before the question has been
/// seen for half a second moves nothing (ADR 111), and that half second is
/// the portal's own, from when it takes in that the question was shown,
/// which on a busy machine is any while after: so Tab is pressed until the
/// ring moves, the half second waiting for at most two seconds however
/// many come too soon. Tabs still on their way as the ring moves leave the
/// keyboard where it is, on the last button, but start its wait there
/// again, which [`yes`] waits out.
fn tabbed(session: &mut Session) {
    let before = looks(session);
    let mut turns = 0;
    session.eventually(|session| {
        let moved = looks(session) != before;
        if !moved && tried(&mut turns) {
            press(session, key::TAB);
        }
        moved
    });
}

/// How many turns of a wait go by from one try to the next: enough that a
/// program slow to read what it is sent does not have its socket filled,
/// and few enough that the next try comes soon after one could give.
const RETRIED: u32 = 20;

/// Whether this turn of a wait is one to try again in, the first being.
fn tried(turns: &mut u32) -> bool {
    let now = turns.is_multiple_of(RETRIED);
    *turns += 1;
    now
}

/// Cancel where it starts, and Enter, pressed until the question is taken
/// down: Enter on the button that gives counts only once the keyboard has
/// rested there half a second (ADR 111), by the portal's own clock, which
/// on a busy machine runs on well past anything a test could wait. Each is
/// pressed only while the question is on the screen, so that it reaches
/// the question: one too soon gives nothing, and one after it gave reaches
/// the question taken down, which takes nothing more. Whether it is up is
/// seen with nothing taken in from programs before the press, which would
/// otherwise reach what came up in its place, the picture to pick from.
/// Each frame it is seen in is shown, as a screen would show it: one drawn
/// and not shown is dropped for the next, and the portal told so, which is
/// not the question seen.
fn yes(session: &mut Session) {
    tabbed(session);
    let mut turns = 0;
    session.eventually(|session| {
        let up = drawn_up(session);
        session.present(None, None);
        if up && tried(&mut turns) {
            press(session, key::RETURN);
        }
        !up
    });
}

/// Draws until the question is off the screen. The application is
/// answered before the question is taken away, so a question asked
/// straight after could otherwise be taken to be up while the last still
/// is.
fn unasked(session: &mut Session) {
    session.eventually(|session| session.draw().at(WIDTH / 2, HEIGHT / 2) != question());
}

fn press(session: &mut Session, code: smithay::input::keyboard::Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

/// Clicks at `at` until the call has been answered, as a screen or a
/// window to share is picked once the picture of each screen is up, and
/// returns how.
fn picked_screen(
    session: &mut Session,
    asking: JoinHandle<Answered>,
    (x, y): (i32, i32),
) -> Answered {
    let at = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.eventually(|session| {
        session.compositor_mut().input(at, 0);
        session.step();
        for pressed in [true, false] {
            let button = Input::Button {
                button: 0x110,
                pressed,
            };
            session.compositor_mut().input(button, 0);
        }
        session.draw_all();
        asking.is_finished()
    });
    asking.join().unwrap()
}

/// Draws until a call has been answered, and returns how.
fn answered(session: &mut Session, asking: JoinHandle<Answered>) -> Answered {
    session.eventually_within(Duration::from_secs(10), |session| {
        session.draw();
        asking.is_finished()
    });
    asking.join().unwrap()
}

/// The stream an application is told to read, and how large it is.
fn stream(results: &HashMap<String, OwnedValue>) -> (u32, (i32, i32)) {
    let (node, size, kind, placed) = told(results);
    assert_eq!((kind, placed), (1, true), "a screen, with where it is");
    (node, size)
}

/// The stream an application is told to read of a window, and how large
/// it is.
fn stream_of_window(results: &HashMap<String, OwnedValue>) -> (u32, (i32, i32)) {
    let (node, size, kind, placed) = told(results);
    assert_eq!((kind, placed), (2, false), "a window, which is nowhere");
    (node, size)
}

/// What an application is told of the stream it is to read: which it is,
/// how large, what kind of thing it is of, and whether where that is.
fn told(results: &HashMap<String, OwnedValue>) -> (u32, (i32, i32), u32, bool) {
    let streams = results["streams"].try_clone().unwrap();
    let streams: Vec<(u32, HashMap<String, OwnedValue>)> = streams.try_into().unwrap();
    let (node, about) = &streams[0];
    let size: (i32, i32) = about["size"].try_clone().unwrap().try_into().unwrap();
    let kind = about["source_type"].downcast_ref::<u32>().unwrap();
    (*node, size, kind, about.contains_key("position"))
}

/// An application reading a stream in PipeWire, as one sharing the screen
/// in a call does.
///
/// Its parts are let go of in the order they are written: a listener
/// before what it listens to, which unhooks it from what would otherwise
/// be freed already, and what PipeWire made before the core it came by.
struct Viewer {
    _listener: pw::stream::StreamListener<()>,
    link: Option<pw::link::Link>,
    stream: pw::stream::StreamRc,
    core: pw::core::CoreRc,
    _context: pw::context::ContextRc,
    main: pw::main_loop::MainLoopRc,
    node: Rc<Cell<Option<u32>>>,
    seen: Arc<Mutex<Seen>>,
}

/// What a viewer has been given. PipeWire hands a picture over on the
/// thread that turns the viewer, or, in some versions, on a thread of its
/// own while the viewer is not being turned, so it is behind a lock.
#[derive(Default)]
struct Seen {
    /// The last picture.
    picture: Option<Vec<u8>>,
    /// Where it was last told the pointer is, where its position is in its
    /// picture, and the colour of that picture a little inside it.
    pointer: Option<Pointed>,
    /// Whether the last picture was in memory of the graphics card.
    card: bool,
    /// Whether it was given memory of the card that said it held a picture
    /// and could not be read, as a reader that reads such memory whatever
    /// its size says fails on.
    unreadable: bool,
    /// How many pixels across the pictures were agreed to be.
    across: usize,
    /// Whether the stream it read has ended: its node gone, as one whose
    /// sharer stopped, or in error.
    ended: bool,
}

/// The pictures a viewer wants: blue first, of any size, in memory of the
/// graphics card laid out in `layout` if there is one.
fn wanted(layout: Option<u64>) -> Vec<u8> {
    let mut wants = spa::pod::object!(
        spa::utils::SpaTypes::ObjectParamFormat,
        spa::param::ParamType::EnumFormat,
        spa::pod::property!(FormatProperties::MediaType, Id, MediaType::Video),
        spa::pod::property!(FormatProperties::MediaSubtype, Id, MediaSubtype::Raw),
        spa::pod::property!(
            FormatProperties::VideoFormat,
            Id,
            spa::param::video::VideoFormat::BGRx
        ),
        spa::pod::property!(
            FormatProperties::VideoSize,
            Choice,
            Range,
            Rectangle,
            spa::utils::Rectangle {
                width: 640,
                height: 480
            },
            spa::utils::Rectangle {
                width: 1,
                height: 1
            },
            spa::utils::Rectangle {
                width: 8192,
                height: 8192
            }
        ),
    );
    wants
        .properties
        .extend(layout.map(|layout| spa::pod::Property {
            key: FormatProperties::VideoModifier.as_raw(),
            flags: spa::pod::PropertyFlags::MANDATORY,
            value: PodValue::Long(layout.cast_signed()),
        }));
    let bytes = PodSerializer::serialize(Cursor::new(Vec::new()), &PodValue::Object(wants));
    bytes.unwrap().0.into_inner()
}

/// Where a viewer was told the pointer is, where its position is in its
/// picture, and the colour of that picture a little inside it.
type Pointed = ((i32, i32), (i32, i32), u32);

/// What the viewer asks to be told of the pointer: as much room as a call
/// asks for, beside each picture.
fn told_of_the_pointer() -> Vec<u8> {
    let room = |side: i32| 28 + 20 + side * side * 4;
    let wants = spa::pod::Object {
        type_: spa::utils::SpaTypes::ObjectParamMeta.as_raw(),
        id: spa::param::ParamType::Meta.as_raw(),
        properties: vec![
            spa::pod::Property::new(
                spa::sys::SPA_PARAM_META_type,
                PodValue::Id(spa::utils::Id(spa::sys::SPA_META_Cursor)),
            ),
            spa::pod::Property::new(
                spa::sys::SPA_PARAM_META_size,
                PodValue::Choice(spa::pod::ChoiceValue::Int(spa::utils::Choice(
                    spa::utils::ChoiceFlags::empty(),
                    spa::utils::ChoiceEnum::Range {
                        default: room(64),
                        min: room(1),
                        max: room(384),
                    },
                ))),
            ),
        ],
    };
    let bytes = PodSerializer::serialize(Cursor::new(Vec::new()), &PodValue::Object(wants));
    bytes.unwrap().0.into_inner()
}

impl Viewer {
    fn new(socket: &std::path::Path) -> Self {
        Self::reading(socket, false)
    }

    /// A viewer that would rather take the pictures in memory of the
    /// graphics card laid out a row at a time, if `card`, which it can map
    /// to read.
    fn reading(socket: &std::path::Path, takes_card: bool) -> Self {
        pw::init();
        let main = pw::main_loop::MainLoopRc::new(None).unwrap();
        let context = pw::context::ContextRc::new(&main, None).unwrap();
        let remote = socket.to_str().unwrap();
        let core = context
            .connect_rc(Some(properties! { *pw::keys::REMOTE_NAME => remote }))
            .unwrap();
        let kind = properties! { *pw::keys::MEDIA_TYPE => "Video", *pw::keys::MEDIA_CATEGORY => "Capture" };
        let stream = pw::stream::StreamRc::new(core.clone(), "viewer", kind).unwrap();
        let node = Rc::new(Cell::new(None));
        let seen = Arc::new(Mutex::new(Seen::default()));
        let (named, kept) = (Rc::clone(&node), Arc::clone(&seen));
        let agreed = Arc::clone(&seen);
        let over = Arc::clone(&seen);
        let listener = stream
            .add_local_listener::<()>()
            .state_changed(move |stream, (), was, now| {
                if matches!(now, pw::stream::StreamState::Paused) {
                    named.set(Some(stream.node_id()));
                }
                // Read from and then not, or in error: what it read ended.
                let read = matches!(was, pw::stream::StreamState::Streaming);
                let ended = matches!(now, pw::stream::StreamState::Error(_))
                    || (read && !matches!(now, pw::stream::StreamState::Streaming));
                if ended {
                    over.lock().unwrap().ended = true;
                }
            })
            .param_changed(move |stream, (), id, param| {
                if id == spa::param::ParamType::Format.as_raw()
                    && let Some(param) = param
                {
                    let mut format = spa::param::video::VideoInfoRaw::new();
                    format.parse(param).unwrap();
                    agreed.lock().unwrap().across = usize::try_from(format.size().width).unwrap();
                    let wants = told_of_the_pointer();
                    let wants = Pod::from_bytes(&wants).unwrap();
                    stream.update_params(&mut [wants]).unwrap();
                }
            })
            .process(move |stream, ()| {
                if let Some(mut buffer) = stream.dequeue_buffer() {
                    let mut seen = kept.lock().unwrap();
                    let cursor = buffer.find_meta::<spa::buffer::meta::MetaCursor>();
                    if let Some(cursor) = cursor.filter(|cursor| cursor.is_valid()) {
                        let (at, tip) = (cursor.position(), cursor.hotspot());
                        let bitmap = cursor.bitmap().and_then(|bitmap| bitmap.bitmap_data());
                        let colour = bitmap.map(|bytes| {
                            let at = (4 * 256 + 4) * 4;
                            u32::from_le_bytes(bytes[at..at + 4].try_into().unwrap())
                        });
                        let was = seen.pointer.map(|(_, _, colour)| colour);
                        let colour = colour.or(was).unwrap_or_default();
                        seen.pointer = Some(((at.x, at.y), (tip.x, tip.y), colour));
                    }
                    let data = &mut buffer.datas_mut()[0];
                    let card = data.type_() == spa::buffer::DataType::DmaBuf;
                    seen.card = card;
                    // Memory of the card is read whatever its size says,
                    // unless it is said to be spoilt; read so, it has to say
                    // how far apart its rows are.
                    let chunk = data.chunk();
                    let spoilt = chunk.flags().contains(spa::buffer::ChunkFlags::CORRUPTED);
                    if card && !spoilt && chunk.stride() == 0 {
                        seen.unreadable = true;
                    }
                    let size = usize::try_from(chunk.size()).unwrap();
                    // Each row as far from the last as the chunk says, which
                    // a card may make wider than the picture: what is past
                    // the picture is not part of it.
                    let row = 4 * seen.across;
                    let stride = usize::try_from(chunk.stride()).unwrap_or_default().max(row);
                    let rows = |bytes: &mut [u8]| -> Vec<u8> {
                        let rows = bytes[..size].chunks(stride);
                        rows.flat_map(|line| &line[..row.min(line.len())])
                            .copied()
                            .collect()
                    };
                    let picture = data.data().map(rows);
                    if picture.as_ref().is_some_and(|picture| !picture.is_empty()) {
                        seen.picture = picture;
                    }
                }
            })
            .register()
            .unwrap();
        let wants = [takes_card.then(|| wanted(Some(0))), Some(wanted(None))];
        let wants = wants.iter().flatten();
        let mut wants: Vec<_> = wants.map(|wants| Pod::from_bytes(wants).unwrap()).collect();
        let flags = pw::stream::StreamFlags::MAP_BUFFERS;
        stream
            .connect(spa::utils::Direction::Input, None, flags, &mut wants)
            .unwrap();
        Self {
            _listener: listener,
            link: None,
            stream,
            core,
            _context: context,
            main,
            node,
            seen,
        }
    }

    /// Does what there is to do, and links to `shared` once it can.
    fn turn(&mut self, shared: u32) {
        self.main
            .loop_()
            .iterate(pw::loop_::Timeout::Finite(Duration::ZERO));
        if self.link.is_none()
            && let Some(own) = self.node.get()
        {
            let ends = properties! {
                "link.output.node" => shared.to_string(),
                "link.input.node" => own.to_string(),
                "object.linger" => "false",
            };
            self.link = Some(
                self.core
                    .create_object::<pw::link::Link>("link-factory", &ends)
                    .unwrap(),
            );
        }
    }

    /// The colour at a place in the last picture seen, as `0xAARRGGBB`,
    /// for a picture `width` pixels across.
    /// What it has been given so far.
    fn seen(&self) -> MutexGuard<'_, Seen> {
        self.seen.lock().unwrap()
    }

    /// How many pixels the last picture seen had.
    fn pixels(&self) -> usize {
        let seen = self.seen();
        seen.picture.as_ref().map_or(0, |seen| seen.len() / 4)
    }

    fn at(&self, width: i32, (x, y): (i32, i32)) -> Option<u32> {
        let seen = self.seen();
        let at = usize::try_from((y * width + x) * 4).unwrap();
        seen.picture
            .as_ref()
            .map(|seen| u32::from_be_bytes([0xff, seen[at + 2], seen[at + 1], seen[at]]))
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        let _ = self.stream.disconnect();
        // PipeWire is to have taken the link away before the next viewer
        // links to the stream, which it refuses while the stream's only
        // way out is taken. The socket closing is not enough: a test
        // starting a program meanwhile holds a copy of it for a while.
        let heard = Rc::new(Cell::new(false));
        let hearing = Rc::clone(&heard);
        let asked = self.core.sync(0).unwrap();
        let _listener = self
            .core
            .add_listener_local()
            .done(move |id, said| {
                hearing.set(hearing.get() || (id == pw::core::PW_ID_CORE && said == asked));
            })
            .register();
        // A PipeWire that has gone says nothing, and is not waited on long.
        for _ in 0..500 {
            if heard.get() {
                break;
            }
            self.main
                .loop_()
                .iterate(pw::loop_::Timeout::Finite(Duration::from_millis(10)));
        }
    }
}

#[test]
fn a_call_is_given_the_screen_to_read_once_the_user_says_so() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());

    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/call";
    make(&peer, call_session, HIDDEN);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    let (response, results) = answered(&mut session, starting);
    assert_eq!(response, 0);
    let (node, size) = stream(&results);
    assert_eq!(size, (WIDTH, HEIGHT));

    // What the screen shows is what is read, the question not in it.
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(RED)
    });
    assert_eq!(viewer.at(WIDTH, (WIDTH / 2, HEIGHT / 2)), Some(BACKGROUND));
    // A line round the screen says it is shared, and is not in what is.
    let line = omorfos_config::Theme::default()
        .style(
            omorfos_config::Part::CaptureBorder,
            omorfos_config::States::NONE,
        )
        .border
        .top
        .color;
    let line = u32::from_be_bytes([line.alpha, line.red, line.green, line.blue]);
    // Once the next picture has been asked for: the first could be a
    // screenshot's.
    session.eventually(|session| {
        viewer.turn(node);
        session.draw().at(0, HEIGHT / 2) == line
    });
    let picture = session.draw();
    for (x, y) in [
        (0, HEIGHT / 2),
        (WIDTH - 1, HEIGHT / 2),
        (WIDTH / 2, HEIGHT - 1),
    ] {
        assert_eq!(picture.at(x, y), line, "the line, at {x}, {y}");
    }
    assert_eq!(picture.at(2, HEIGHT / 2), BACKGROUND, "two wide");
    assert_eq!(viewer.at(WIDTH, (0, HEIGHT / 2)), Some(BACKGROUND));
    // What changes on the screen is what is read next, each time, as the
    // memory it is put in goes round: a change in one place and then in
    // another, so that memory that missed the first while it was being read
    // is brought up to date too.
    let corner = LayerShape {
        layer: Layer::Top,
        anchor: Anchor::Bottom | Anchor::Right,
        size: (40, 40),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::None,
    };
    let (square, _layer) = session.open_layer(&mut app, &corner, (40, 40), RED);
    let mut shown = (RED, RED);
    for step in 0..8 {
        let colour = if step % 4 < 2 { GREEN } else { RED };
        if step % 2 == 0 {
            app.fill(&window.surface, (200, 100), colour);
            shown.0 = colour;
        } else {
            app.fill(&square, (40, 40), colour);
            shown.1 = colour;
        }
        session.roundtrip(&mut app);
        session.eventually(|session| {
            session.draw();
            viewer.turn(node);
            let read = (
                viewer.at(WIDTH, (10, 10)),
                viewer.at(WIDTH, (WIDTH - 20, HEIGHT - 20)),
            );
            read == (Some(shown.0), Some(shown.1))
        });
    }
    let output = session.output();
    assert!(
        session.compositor().captured(&output),
        "the screen is marked as shared"
    );
    // A screen that comes and goes meanwhile, not the one shared, leaves
    // it shared.
    let other = session.add_output((320, 240));
    session.step();
    session.compositor_mut().remove_output(&other);
    session.advance(Duration::from_millis(50));
    session.draw();
    assert!(session.compositor().captured(&output));

    // The portal ends the session, and the screen is no longer shared.
    peer.call_method(Some(NAME), call_session, Some(SESSION), "Close", &())
        .unwrap();
    session.eventually(|session| {
        session.draw();
        !session.compositor().captured(&output)
    });
    assert_eq!(
        session.draw().at(0, HEIGHT / 2),
        BACKGROUND,
        "and the line has gone"
    );
}

/// Shares the screen with a call in a new session, as the user says yes,
/// and returns the session and what the call is to read.
fn sharing(
    session: &mut Session,
    daemon: &Daemon,
    call_session: &'static str,
) -> (Connection, u32) {
    sharing_with(session, daemon, call_session, HIDDEN)
}

/// The same, with the pointer shown as `cursor` asks.
fn sharing_with(
    session: &mut Session,
    daemon: &Daemon,
    call_session: &'static str,
    cursor: u32,
) -> (Connection, u32) {
    let peer = daemon.peer();
    make(&peer, call_session, cursor);
    let (response, results) = shared(session, daemon, call_session, key::RETURN);
    assert_eq!(response, 0);
    (peer, stream(&results).0)
}

/// Has the session go on for a while, doing `also` meanwhile, as the
/// backend paces itself by the clock, so that what it does in that time is
/// done.
#[track_caller]
fn wait(session: &mut Session, long: Duration, mut also: impl FnMut()) {
    let until = Instant::now() + long;
    while Instant::now() < until {
        session.step();
        also();
        std::thread::sleep(Duration::from_millis(2));
    }
}

#[test]
fn a_call_that_begins_reading_again_is_shown_the_screen_at_once() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let (_peer, node) = sharing(
        &mut session,
        &daemon,
        "/org/freedesktop/portal/desktop/session/1_1/again",
    );

    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(RED)
    });
    // The next picture has been asked for, and waits on the screen to
    // change, when what reads the stream goes; a call does so to show a
    // preview, and then reads it again to share it.
    wait(&mut session, Duration::from_millis(200), || {
        viewer.turn(node);
    });
    drop(viewer);
    // What the screen shows meanwhile goes to nobody.
    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    session.draw();
    wait(&mut session, Duration::from_millis(100), || {});

    // What reads it next is shown the screen as it is, though nothing on
    // it changes any more.
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(GREEN)
    });
}

#[test]
fn a_call_that_asks_is_told_where_the_pointer_is_and_what_it_looks_like_beside_the_pictures() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE), ("text", 8, GREEN)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let over = |x: f64, y: f64| Input::Motion { x, y };
    session.compositor_mut().input(over(300.0, 200.0), 0);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let called = "/org/freedesktop/portal/desktop/session/1_1/beside";
    let (_peer, node) = sharing_with(&mut session, &daemon, called, BESIDE);
    // It was over the question, which has gone.
    session.compositor_mut().input(over(300.0, 200.0), 0);

    // The pointer is not in the pictures; what reads them is told where it
    // is and what it looks like.
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen().pointer == Some(((300, 200), (1, 1), BLUE))
    });
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)).is_some()
    });
    assert_eq!(viewer.at(WIDTH, (303, 203)), Some(BACKGROUND));

    // It moving is told, with nothing on the screen changing.
    session.compositor_mut().input(over(310.0, 205.0), 0);
    session.eventually(|session| {
        session.step();
        viewer.turn(node);
        viewer.seen().pointer == Some(((310, 205), (1, 1), BLUE))
    });
    // And so is it looking different.
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    session.compositor_mut().input(over(50.0, 50.0), 0);
    session.roundtrip(&mut app);
    app.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut app);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen().pointer == Some(((50, 50), (1, 1), GREEN))
    });

    // Away from the screen shared, it is not to be seen, and back over it
    // it is again.
    session.add_output((WIDTH, HEIGHT));
    session
        .compositor_mut()
        .input(over(f64::from(WIDTH + 10), 10.0), 0);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer
            .seen()
            .pointer
            .is_some_and(|(_, _, colour)| colour == 0)
    });
    session.compositor_mut().input(over(320.0, 240.0), 0);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen().pointer == Some(((320, 240), (1, 1), BLUE))
    });

    // What reads it anew is told at once, though the pointer does not move.
    drop(viewer);
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen().pointer == Some(((320, 240), (1, 1), BLUE))
    });
}

/// What the software renderer the tests draw with can draw into in the
/// memory of a card: pictures laid out a row at a time.
fn drawable() -> [Format; 1] {
    [Format {
        code: Fourcc::Xrgb8888,
        modifier: Modifier::Linear,
    }]
}

/// Shares the first screen, a window on it red, with a viewer that would
/// rather take memory of the graphics card, the compositor saying the card
/// it draws with is the one numbered `card`, and returns the viewer once it
/// has seen the window.
fn shared_from_card(card: u64) -> Viewer {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    session
        .compositor_mut()
        .offer_gpu_buffers(card, drawable())
        .unwrap();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let called = "/org/freedesktop/portal/desktop/session/1_1/card";
    let (_peer, node) = sharing_with(&mut session, &daemon, called, BESIDE);
    let mut viewer = Viewer::reading(&remote, true);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(RED)
    });
    assert_eq!(viewer.at(WIDTH, (400, 400)), Some(BACKGROUND));
    // The pointer moving alone is told with nothing to read but where it
    // is.
    let over = |x: f64, y: f64| Input::Motion { x, y };
    for (x, y) in [(300, 200), (310, 210)] {
        session
            .compositor_mut()
            .input(over(f64::from(x), f64::from(y)), 0);
        session.eventually(|session| {
            session.step();
            viewer.turn(node);
            viewer.seen().pointer.is_some_and(|(at, ..)| at == (x, y))
        });
    }
    assert_eq!(
        viewer.at(WIDTH, (10, 10)),
        Some(RED),
        "the picture is as it was"
    );
    assert!(!viewer.seen().unreadable, "a buffer no reader could read");
    viewer
}

#[test]
fn a_call_that_would_take_memory_of_the_card_is_given_shared_memory_where_it_cannot_be_had() {
    // No card has this number.
    let viewer = shared_from_card(0);
    assert!(!viewer.seen().card, "shared memory");
}

#[test]
#[ignore = "needs a graphics card this user may use: run with --include-ignored"]
fn a_screen_is_shared_in_the_memory_of_the_card_where_there_is_one() {
    let card = render_node();
    let viewer = shared_from_card(card);
    assert!(viewer.seen().card, "memory of the card");
}

/// The device number of the graphics card to try with.
fn render_node() -> u64 {
    crate::common::graphics_card().1
}

#[test]
fn a_screen_shared_while_the_session_is_locked_is_shown_again_once_it_is_not() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let (_peer, node) = sharing(
        &mut session,
        &daemon,
        "/org/freedesktop/portal/desktop/session/1_1/locked",
    );
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(RED)
    });

    // Nothing is shown of the session while it is locked.
    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    wait(&mut session, Duration::from_millis(100), || {
        viewer.turn(node);
    });
    assert_eq!(viewer.at(WIDTH, (10, 10)), Some(RED));

    // Once it is not, what changes is shown, the call none the wiser.
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);
    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(GREEN)
    });
    assert!(session.compositor().captured(&session.output()));
}

#[test]
fn the_pointer_beside_a_screen_shared_while_the_session_is_locked_looks_as_it_does_after() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE), ("text", 8, GREEN)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let over = |x: f64, y: f64| Input::Motion { x, y };
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let called = "/org/freedesktop/portal/desktop/session/1_1/unlocked";
    let (_peer, node) = sharing_with(&mut session, &daemon, called, BESIDE);
    session.compositor_mut().input(over(300.0, 200.0), 0);
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen().pointer == Some(((300, 200), (1, 1), BLUE))
    });

    // The picture of the pointer asked for while it is locked fails.
    let mut locker = session.connect();
    let lock = locker.lock();
    let surface = locker.lock_surface(&lock);
    session.roundtrip(&mut locker);
    locker.fill(&surface, (WIDTH, HEIGHT), GREEN);
    session.roundtrip(&mut locker);
    session.draw();
    session.send_frames(Duration::from_millis(16));
    session.roundtrip(&mut locker);
    assert!(locker.take_events().contains(&Event::Locked));
    wait(&mut session, Duration::from_millis(100), || {
        viewer.turn(node);
    });
    lock.unlock_and_destroy();
    session.roundtrip(&mut locker);

    // Once it is not, the pointer looking different is told.
    session.compositor_mut().input(over(50.0, 50.0), 0);
    session.roundtrip(&mut app);
    app.set_cursor_shape(Shape::Text);
    session.roundtrip(&mut app);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen().pointer == Some(((50, 50), (1, 1), GREEN))
    });
}

/// Starts sharing in a session already made, has the user answer with a
/// key, and returns the answer.
fn shared(
    session: &mut Session,
    daemon: &Daemon,
    call_session: &'static str,
    answer: smithay::input::keyboard::Keycode,
) -> Answered {
    let starting = begin(daemon, call_session);
    asked(session);
    if answer == key::RETURN {
        yes(session);
    } else {
        press(session, answer);
    }
    answered(session, starting)
}

#[test]
fn a_call_is_refused_the_screen_when_the_user_says_no() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/no";
    make(&peer, call_session, HIDDEN);
    let refused = shared(&mut session, &daemon, call_session, key::ESCAPE);
    assert_eq!(refused, (1, HashMap::new()));
    assert!(
        !session.compositor().captured(&session.output()),
        "nothing was shared"
    );
    unasked(&mut session);

    // The session ends with nothing shared, and the next is asked about
    // as the first was.
    peer.call_method(Some(NAME), call_session, Some(SESSION), "Close", &())
        .unwrap();
    let again = "/org/freedesktop/portal/desktop/session/1_1/again";
    make(&peer, again, HIDDEN);
    let starting = begin(&daemon, again);
    asked(&mut session);
    // Another asked while that question is up fails at once.
    let other = "/org/freedesktop/portal/desktop/session/1_1/other";
    make(&peer, other, HIDDEN);
    assert_eq!(answered(&mut session, begin(&daemon, other)).0, 2);
    // And the portal withdraws what it asked, which is a no.
    let request = "/org/freedesktop/portal/desktop/request/1_1/start";
    let withdraw = Some("org.freedesktop.impl.portal.Request");
    peer.call_method(Some(NAME), request, withdraw, "Close", &())
        .unwrap();
    assert_eq!(answered(&mut session, starting).0, 1);
}

#[test]
fn a_session_closed_while_its_question_is_up_takes_it_down_and_shares_nothing() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/gone";
    make(&peer, call_session, HIDDEN);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    // The application goes while the user is still being asked.
    peer.call_method(Some(NAME), call_session, Some(SESSION), "Close", &())
        .unwrap();
    // Its question is taken down, and the call refused, as a question
    // withdrawn is: there is no session left to share a screen for.
    assert_eq!(answered(&mut session, starting), (1, HashMap::new()));
    unasked(&mut session);
    assert!(
        !session.compositor().captured(&session.output()),
        "nothing was shared"
    );
}

#[test]
fn another_session_closed_while_one_is_asked_about_leaves_the_question_to_the_user() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let asked_about = "/org/freedesktop/portal/desktop/session/1_1/asked";
    let other = "/org/freedesktop/portal/desktop/session/1_2/other";
    make(&peer, asked_about, HIDDEN);
    make(&peer, other, HIDDEN);
    let starting = begin(&daemon, asked_about);
    asked(&mut session);
    // Another application's session goes while this one is asked about. Its
    // end is with the portal before the call returns, and taken in at once.
    peer.call_method(Some(NAME), other, Some(SESSION), "Close", &())
        .unwrap();
    wait(&mut session, Duration::from_millis(300), || {});
    assert!(drawn_up(&mut session), "the question is still up");
    assert!(!starting.is_finished(), "and its call is not answered");
    // The yes is still the user's to give, and shares for the session asked
    // about.
    yes(&mut session);
    assert_eq!(answered(&mut session, starting).0, 0);
    assert!(session.compositor().captured(&session.output()));
}

#[test]
fn what_is_asked_of_a_session_that_was_never_made_fails() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN, "");
    let peer = daemon.peer();
    let none: HashMap<&str, Value<'_>> = HashMap::new();
    let request = "/org/freedesktop/portal/desktop/request/1_1/r";
    let nowhere = "/org/freedesktop/portal/desktop/session/1_1/nowhere";
    let chosen = call(
        &peer,
        "SelectSources",
        &(
            path(request),
            path(nowhere),
            "org.example.Call",
            none.clone(),
        ),
    );
    assert_eq!(chosen.unwrap().0, 2);
    let started = call(
        &peer,
        "Start",
        &(path(request), path(nowhere), "org.example.Call", "", none),
    );
    assert_eq!(started.unwrap().0, 2);
    // Ending it is nothing either, and what is not understood is said so.
    peer.call_method(Some(NAME), nowhere, Some(SESSION), "Close", &())
        .unwrap();
    for method in ["CreateSession", "SelectSources", "Start"] {
        let said = call(&peer, method, &("not a request",))
            .unwrap_err()
            .to_string();
        assert!(said.contains("InvalidArgs"), "{said}");
    }
    // It says what it can share, and how the pointer can be shown.
    let properties = Some("org.freedesktop.DBus.Properties");
    let reply = peer
        .call_method(
            Some(NAME),
            PATH,
            properties,
            "Get",
            &(SCREENCAST, "AvailableSourceTypes"),
        )
        .unwrap();
    let types: OwnedValue = reply.body().deserialize().unwrap();
    assert_eq!(
        types.downcast_ref::<u32>().unwrap(),
        SCREENS_AND_WINDOWS,
        "screens and windows"
    );
}

#[test]
fn without_pipewire_or_leave_to_take_pictures_the_call_is_told_it_failed() {
    let daemon = Daemon::start();
    let mut session = Session::new();
    let _running = start(&mut session, &daemon, ITS_OWN, "/nowhere/pipewire-0");
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/pw";
    make(&daemon.peer(), call_session, HIDDEN);
    assert_eq!(
        shared(&mut session, &daemon, call_session, key::RETURN).0,
        2,
        "no PipeWire"
    );

    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let not_let = Roles::PANEL.with(Roles::OVERLAY);
    let _running = start(&mut session, &daemon, not_let, remote.to_str().unwrap());
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/role";
    make(&daemon.peer(), call_session, HIDDEN);
    assert_eq!(
        shared(&mut session, &daemon, call_session, key::RETURN).0,
        2,
        "no pictures"
    );
}

#[test]
fn a_screen_that_goes_ends_its_sharing_and_the_session_is_closed() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    // A second screen, which is not the one shared.
    session.add_output((320, 240));
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let rule = format!("type='signal',interface='{SESSION}'");
    let bus = "org.freedesktop.DBus";
    peer.call_method(
        Some(bus),
        "/org/freedesktop/DBus",
        Some(bus),
        "AddMatch",
        &(rule,),
    )
    .unwrap();
    let mut heard = zbus::blocking::MessageIterator::from(&peer);

    let call_session = "/org/freedesktop/portal/desktop/session/1_1/gone";
    // With the pointer in it, as a call that shows where one points asks.
    make(&peer, call_session, DRAWN);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    // With two screens, the one to share is picked.
    assert_eq!(picked_screen(&mut session, starting, (10, 10)).0, 0);
    let output = session.output();
    session.compositor_mut().remove_output(&output);
    session.eventually(|session| {
        session.draw();
        session.step();
        !session.compositor().captured(&session.output())
    });
    let closed = heard.by_ref().map_while(Result::ok).find(|message| {
        let member = message.header().member().map(ToString::to_string);
        member.as_deref() == Some("Closed")
    });
    let path = closed.unwrap().header().path().map(ToString::to_string);
    assert_eq!(path.as_deref(), Some(call_session));
}

#[test]
fn a_portal_started_again_leaves_nothing_shared_that_the_one_before_shared() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/before";
    let (_before, node) = sharing(&mut session, &daemon, call_session);
    let output = session.output();
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        session.compositor().captured(&output)
    });

    // Another program takes the portal's name, as the portal does when it
    // is started again: it knows nothing of the session, and could not end
    // it, so the screen is no longer shared.
    let portal = Builder::address(daemon.address.as_str())
        .unwrap()
        .build()
        .unwrap();
    let flags = zbus::fdo::RequestNameFlags::ReplaceExisting
        | zbus::fdo::RequestNameFlags::AllowReplacement;
    portal
        .request_name_with_flags("org.freedesktop.portal.Desktop", flags)
        .unwrap();
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        !session.compositor().captured(&output)
    });
    assert_eq!(
        session.draw().at(0, HEIGHT / 2),
        BACKGROUND,
        "and the line has gone"
    );
}

/// Starts the portal with two screens, the second 320 by 240, asks to
/// share in a new session, says yes, and returns the session's path, the
/// call and what it waits for.
fn picking_a_screen(
    session: &mut Session,
    daemon: &Daemon,
    roles: Roles,
    remote: &str,
    call_session: &'static str,
) -> (Connection, JoinHandle<Answered>) {
    session.add_output((320, 240));
    // It runs until the session ends, and is not waited for.
    drop(start(session, daemon, roles, remote));
    let peer = daemon.peer();
    make(&peer, call_session, HIDDEN);
    let starting = begin(daemon, call_session);
    asked(session);
    yes(session);
    (peer, starting)
}

/// Moves the pointer to a place.
fn point(session: &mut Session, (x, y): (i32, i32)) {
    let at = Input::Motion {
        x: f64::from(x),
        y: f64::from(y),
    };
    session.compositor_mut().input(at, 0);
    session.step();
}

#[test]
fn with_two_screens_the_one_the_user_picks_is_shared() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/picked";
    let (_peer, starting) = picking_a_screen(
        &mut session,
        &daemon,
        ITS_OWN,
        remote.to_str().unwrap(),
        call_session,
    );
    // The screen under the pointer is bright, and the other dimmed.
    session.eventually(|session| {
        point(session, (WIDTH + 100, 100));
        let other = session.draw().at(5, 5);
        let under = session.draw_on(1).at(100, 100);
        other != BACKGROUND && under == BACKGROUND
    });
    let (response, results) = picked_screen(&mut session, starting, (WIDTH + 100, 100));
    assert_eq!(response, 0);
    assert_eq!(stream(&results).1, (320, 240), "the second screen");
}

#[test]
fn enter_shares_the_screen_the_pointer_is_on() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/entered";
    let (_peer, starting) = picking_a_screen(
        &mut session,
        &daemon,
        ITS_OWN,
        remote.to_str().unwrap(),
        call_session,
    );
    session.eventually(|session| {
        point(session, (WIDTH + 100, 100));
        press(session, key::RETURN);
        drop(session.draw_on(1));
        session.draw();
        starting.is_finished()
    });
    let (response, results) = starting.join().unwrap();
    assert_eq!(response, 0);
    assert_eq!(stream(&results).1, (320, 240));
}

#[test]
fn escape_while_a_screen_is_picked_shares_nothing() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/escaped";
    let (_peer, starting) = picking_a_screen(
        &mut session,
        &daemon,
        ITS_OWN,
        remote.to_str().unwrap(),
        call_session,
    );
    session.eventually(|session| {
        press(session, key::ESCAPE);
        drop(session.draw_on(1));
        session.draw();
        starting.is_finished()
    });
    assert_eq!(starting.join().unwrap(), (1, HashMap::new()));
    assert!(!session.compositor().captured(&session.output()));
}

#[test]
fn a_session_that_ends_while_its_screen_is_picked_is_told_no_at_once() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/ended";
    let (peer, starting) = picking_a_screen(
        &mut session,
        &daemon,
        ITS_OWN,
        remote.to_str().unwrap(),
        call_session,
    );
    // Up: the first screen is dimmed.
    session.eventually(|session| {
        drop(session.draw_on(1));
        session.draw().at(5, 5) != BACKGROUND
    });
    peer.call_method(Some(NAME), call_session, Some(SESSION), "Close", &())
        .unwrap();
    assert_eq!(answered(&mut session, starting), (1, HashMap::new()));
    // The picker stays until the user is done, and nothing comes of it.
    let screen = (WIDTH + 100, 100);
    session.eventually(|session| {
        point(session, screen);
        press(session, key::RETURN);
        drop(session.draw_on(1));
        session.draw().at(5, 5) == BACKGROUND
    });
    // Once the portal has heard what was picked, which it says on its own
    // time, the next is asked about as the first was, and not refused as
    // asked while another is.
    wait(&mut session, Duration::from_millis(300), || {});
    let next = "/org/freedesktop/portal/desktop/session/1_1/next";
    make(&peer, next, HIDDEN);
    let starting = begin(&daemon, next);
    session.eventually(|session| {
        let looks = omorfos_config::Theme::default();
        let looks = looks.style(omorfos_config::Part::Launcher, omorfos_config::States::NONE);
        let shown = looks.background;
        let shown = u32::from_be_bytes([u8::MAX, shown.red, shown.green, shown.blue]);
        // On the screen the pointer is on.
        let up = session.draw_on(1).at(160, 120) == shown;
        up || session.draw().at(WIDTH / 2, HEIGHT / 2) == shown || starting.is_finished()
    });
    assert!(!starting.is_finished(), "asked about, not refused");
    assert!(!session.compositor().captured(&session.output()));
}

#[test]
fn without_leave_to_take_pictures_two_screens_cannot_be_picked_from() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/unseen";
    let roles = Roles::PANEL.with(Roles::OVERLAY);
    let (_peer, starting) = picking_a_screen(
        &mut session,
        &daemon,
        roles,
        remote.to_str().unwrap(),
        call_session,
    );
    assert_eq!(answered(&mut session, starting).0, 2);
}

#[test]
fn a_screen_that_changes_size_goes_on_being_shared_at_its_new_size() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/resized";
    let (_peer, node) = sharing(&mut session, &daemon, call_session);
    let mut viewer = Viewer::new(&remote);
    let patience = Duration::from_secs(10);
    // Agree the size and start streaming before drawing. Drawing the
    // whole screen in software on every turn can take all ten seconds
    // while PipeWire is still agreeing the size (#386).
    let picture = |session: &mut Session, viewer: &mut Viewer, width, height| {
        let mut drawn = false;
        session.eventually_within(patience, |session| {
            viewer.turn(node);
            if !drawn
                && viewer.seen().across == width
                && matches!(viewer.stream.state(), pw::stream::StreamState::Streaming)
                && session.compositor().pictures_asked() == 1
            {
                session.draw();
                drawn = true;
            }
            drawn && viewer.pixels() == width * height
        });
    };
    picture(&mut session, &mut viewer, 640, 480);
    assert_eq!(viewer.at(WIDTH, (10, 10)), Some(RED));

    session.resize_output((320, 240));
    picture(&mut session, &mut viewer, 320, 240);
    assert_eq!(viewer.at(320, (10, 10)), Some(RED));
    assert_eq!(viewer.at(320, (300, 200)), Some(BACKGROUND));

    // And larger again. The next picture is asked for a sixtieth of a
    // second later, and waits, in memory made to the smaller size, for the
    // screen to be drawn again. Before it is, the portal hears of the new
    // size and has PipeWire make memory to it, which takes back what the
    // picture was to go in: the portal gives the picture up, and nothing is
    // asked of the compositor any more, though it has drawn nothing (#191).
    // No more is asked for in memory too small to hold one.
    session.eventually_within(patience, |session| {
        viewer.turn(node);
        session.compositor().pictures_asked() == 1
    });
    session.resize_output((WIDTH, HEIGHT));
    session.eventually_within(patience, |session| {
        viewer.turn(node);
        session.compositor().pictures_asked() == 0
    });
    picture(&mut session, &mut viewer, 640, 480);
    assert_eq!(viewer.at(WIDTH, (300, 200)), Some(BACKGROUND));
    assert!(
        session.compositor().captured(&session.output()),
        "and it is still shared"
    );
}

#[test]
#[ignore = "needs a graphics card this user may use: run with --include-ignored"]
fn a_screen_shared_in_the_memory_of_the_card_goes_on_at_its_new_size() {
    let card = render_node();
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    session
        .compositor_mut()
        .offer_gpu_buffers(card, drawable())
        .unwrap();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let called = "/org/freedesktop/portal/desktop/session/1_1/card_resized";
    let (_peer, node) = sharing(&mut session, &daemon, called);
    let mut viewer = Viewer::reading(&remote, true);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.at(WIDTH, (10, 10)) == Some(RED)
    });
    session.resize_output((320, 240));
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.pixels() == 320 * 240 && viewer.at(320, (10, 10)) == Some(RED)
    });
    assert_eq!(viewer.at(320, (300, 200)), Some(BACKGROUND));
    assert!(viewer.seen().card, "memory of the card still");
    assert!(!viewer.seen().unreadable, "a buffer no reader could read");
}

#[test]
fn a_window_the_user_picks_is_shared_by_itself_at_its_size_as_that_changes() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/window";
    make_of(&peer, call_session, HIDDEN, SCREENS_AND_WINDOWS);
    // With one screen, what to share is picked still, as a window may be.
    // The window is clicked on until the picture to pick from is up, and
    // hears of each click: what it is told is read meanwhile.
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    let on = Input::Motion { x: 50.0, y: 50.0 };
    session.eventually(|session| {
        session.compositor_mut().input(on, 0);
        session.step();
        for pressed in [true, false] {
            let button = Input::Button {
                button: 0x110,
                pressed,
            };
            session.compositor_mut().input(button, 0);
        }
        session.draw();
        app.receive().unwrap();
        starting.is_finished()
    });
    let (response, results) = starting.join().unwrap();
    assert_eq!(response, 0);
    let (node, size) = stream_of_window(&results);
    assert_eq!(size, (200, 100), "as large as the window");

    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.pixels() == 200 * 100 && viewer.at(200, (10, 10)) == Some(RED)
    });
    // Larger, it is shared at its new size.
    app.fill(&window.surface, (300, 150), GREEN);
    session.roundtrip(&mut app);
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.pixels() == 300 * 150 && viewer.at(300, (250, 120)) == Some(GREEN)
    });
}

#[test]
fn a_shared_window_that_says_an_empty_part_of_it_is_opaque_goes_on_being_shared() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    // Firefox says so of a line between its toolbars and the page.
    let opaque = app.region((0, 0, 200, 40));
    opaque.add(0, 40, 200, 0);
    opaque.add(0, 41, 200, 59);
    window.surface.set_opaque_region(Some(&opaque));
    app.fill(&window.surface, (200, 100), BLUE);
    session.roundtrip(&mut app);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let node = shared_window(
        &mut session,
        &daemon,
        &mut app,
        "/org/freedesktop/portal/desktop/session/1_1/opaque",
    );
    // Only a corner of it changes, and more often than the stream has
    // buffers, so that each is told what changed in the others.
    let mut viewer = Viewer::new(&remote);
    for colour in [GREEN, BLUE, GREEN, BLUE, GREEN, BLUE] {
        let buffer = app.buffer((200, 100), colour);
        window.surface.attach(Some(&buffer), 0, 0);
        window.surface.damage_buffer(150, 60, 50, 40);
        window.surface.commit();
        session.roundtrip(&mut app);
        session.eventually(|session| {
            session.draw();
            app.receive().unwrap();
            viewer.turn(node);
            viewer.pixels() == 200 * 100 && viewer.at(200, (175, 80)) == Some(colour)
        });
    }
}

#[test]
fn where_a_window_may_be_shared_the_screen_is_shared_from_beside_the_windows() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/beside";
    make_of(&peer, call_session, HIDDEN, SCREENS_AND_WINDOWS);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    // Enter, with the pointer beside every window, picks the screen.
    let beside = Input::Motion {
        x: f64::from(WIDTH - 20),
        y: f64::from(HEIGHT - 20),
    };
    session.eventually(|session| {
        session.compositor_mut().input(beside, 0);
        session.step();
        press(session, key::RETURN);
        session.draw();
        starting.is_finished()
    });
    let (response, results) = starting.join().unwrap();
    assert_eq!(response, 0);
    assert_eq!(stream(&results).1, (WIDTH, HEIGHT), "the screen");
}

#[test]
fn a_window_behind_another_is_reached_by_tab_and_shared() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "behind", (200, 100), RED);
    // Over it, wherever it is, as large as the screen.
    let mut cover = session.connect();
    session.open(&mut cover, "cover", (WIDTH, HEIGHT), GREEN);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/behind";
    make_of(&peer, call_session, HIDDEN, SCREENS_AND_WINDOWS);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    // Once the picture to pick from is up, which outlines the window on
    // top, Tab goes to the one behind it, and a click picks that.
    // The outline goes round the edge of the screen, which the window on
    // top fills, and changes what is there.
    let on = Input::Motion { x: 50.0, y: 50.0 };
    let edge = (0, HEIGHT / 2);
    let before = session.draw().at(edge.0, edge.1);
    session.eventually(|session| {
        session.compositor_mut().input(on, 0);
        session.step();
        app.receive().unwrap();
        cover.receive().unwrap();
        session.draw().at(edge.0, edge.1) != before
    });
    // The window reached is shown as it is, where it is, over the one
    // that covers it, red over green; and Tab again goes round to the one
    // on top, which shows as it was.
    let inside = |session: &mut Session| session.draw().at(50, 50);
    let red = |colour: u32| (colour >> 16) & 0xff > (colour >> 8) & 0xff;
    let top = inside(&mut session);
    assert!(!red(top), "the window on top, {top:#x}");
    for (step, behind) in [(1, true), (2, false), (3, true)] {
        press(&mut session, key::TAB);
        let shows = |colour: u32| red(colour) == behind;
        session.eventually(|session| {
            session.step();
            shows(inside(session))
        });
        assert!(shows(inside(&mut session)), "after Tab {step} times");
    }
    for pressed in [true, false] {
        let button = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(button, 0);
    }
    let (response, results) = answered(&mut session, starting);
    assert_eq!(response, 0);
    let (_, size) = stream_of_window(&results);
    assert_eq!(size, (200, 100), "the window behind");
}

#[test]
fn a_call_sharing_a_window_is_told_where_the_pointer_is_over_it() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let mut app = session.connect();
    session.open(&mut app, "app", (200, 100), RED);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/pointed";
    make_of(&peer, call_session, BESIDE, SCREENS_AND_WINDOWS);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    let on = Input::Motion { x: 50.0, y: 40.0 };
    session.eventually(|session| {
        session.compositor_mut().input(on, 0);
        session.step();
        for pressed in [true, false] {
            let button = Input::Button {
                button: 0x110,
                pressed,
            };
            session.compositor_mut().input(button, 0);
        }
        session.draw();
        app.receive().unwrap();
        starting.is_finished()
    });
    let (response, results) = starting.join().unwrap();
    assert_eq!(response, 0);
    let (node, _) = stream_of_window(&results);

    // Where it is in the window, from the window's corner, as it moves.
    let mut viewer = Viewer::new(&remote);
    session.compositor_mut().input(on, 0);
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.seen().pointer.is_some_and(|(at, ..)| at == (50, 40))
    });
    let moved = Input::Motion { x: 60.0, y: 45.0 };
    session.compositor_mut().input(moved, 0);
    session.eventually(|session| {
        session.step();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.seen().pointer.is_some_and(|(at, ..)| at == (60, 45))
    });
}

#[test]
fn a_region_dragged_over_a_screen_is_shared_by_itself() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let themes = session.install_cursors("default", &[("default", 8, BLUE)]);
    session.compositor_mut().set_cursor_themes(themes);
    session.compositor_mut().show_pointer();
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let peer = daemon.peer();
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/region";
    make_of(&peer, call_session, BESIDE, SCREENS_AND_WINDOWS);
    let starting = begin(&daemon, call_session);
    asked(&mut session);
    yes(&mut session);
    // Once the picture to pick from is up, a drag from half way along the
    // window to beyond it draws a region of the screen.
    let to = |x: f64, y: f64| Input::Motion { x, y };
    let edge = (0, HEIGHT / 2);
    let before = session.draw().at(edge.0, edge.1);
    session.eventually(|session| {
        session.compositor_mut().input(to(150.0, 50.0), 0);
        session.step();
        app.receive().unwrap();
        session.draw().at(edge.0, edge.1) != before
    });
    let button = |pressed| Input::Button {
        button: 0x110,
        pressed,
    };
    session.compositor_mut().input(button(true), 0);
    session.compositor_mut().input(to(250.0, 150.0), 0);
    session.compositor_mut().input(button(false), 0);
    let (response, results) = answered(&mut session, starting);
    assert_eq!(response, 0);
    let (node, size, kind, placed) = told(&results);
    assert_eq!(
        (kind, placed, size),
        (1, true, (100, 100)),
        "a part of a screen"
    );
    let streams = results["streams"].try_clone().unwrap();
    let streams: Vec<(u32, HashMap<String, OwnedValue>)> = streams.try_into().unwrap();
    let at: (i32, i32) = streams[0].1["position"]
        .try_clone()
        .unwrap()
        .try_into()
        .unwrap();
    assert_eq!(at, (150, 50), "where it is on the screen");

    // It shows the part of the screen it is of: the window, and beside it
    // what is behind.
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.pixels() == 100 * 100 && viewer.at(100, (10, 10)) == Some(RED)
    });
    assert_eq!(viewer.at(100, (90, 90)), Some(BACKGROUND));
    // What changes in it is seen.
    app.fill(&window.surface, (200, 100), GREEN);
    session.roundtrip(&mut app);
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.at(100, (10, 10)) == Some(GREEN)
    });
    // The pointer is told of from the region's corner.
    session.compositor_mut().input(to(170.0, 80.0), 0);
    session.eventually(|session| {
        session.step();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.seen().pointer.is_some_and(|(at, ..)| at == (20, 30))
    });

    // The screen changing size ends it: the region was of the screen as
    // it was.
    session.resize_output((320, 240));
    let output = session.output();
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        !session.compositor().captured(&output)
    });
}

/// Shares the window of `app`, picked by a click, and returns the stream.
fn shared_window(
    session: &mut Session,
    daemon: &Daemon,
    app: &mut crate::common::Client,
    called: &'static str,
) -> u32 {
    make_of(&daemon.peer(), called, HIDDEN, SCREENS_AND_WINDOWS);
    let starting = begin(daemon, called);
    asked(session);
    yes(session);
    let on = Input::Motion { x: 50.0, y: 50.0 };
    session.eventually(|session| {
        session.compositor_mut().input(on, 0);
        session.step();
        for pressed in [true, false] {
            let button = Input::Button {
                button: 0x110,
                pressed,
            };
            session.compositor_mut().input(button, 0);
        }
        session.draw();
        app.receive().unwrap();
        starting.is_finished()
    });
    let (response, results) = starting.join().unwrap();
    assert_eq!(response, 0);
    stream_of_window(&results).0
}

/// A shared window that grows as it is maximised and shrinks back, in
/// the memory of the card if `card` is one, while a picture is asked for.
fn a_shared_window_grows_and_shrinks(card: Option<u64>) {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    if let Some(card) = card {
        session
            .compositor_mut()
            .offer_gpu_buffers(card, drawable())
            .unwrap();
    }
    let mut app = session.connect();
    let window = session.open(&mut app, "app", (200, 100), RED);
    let _ipc = session.listen();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let node = shared_window(
        &mut session,
        &daemon,
        &mut app,
        "/org/freedesktop/portal/desktop/session/1_1/sized",
    );
    let mut viewer = Viewer::reading(&remote, card.is_some());
    session.eventually(|session| {
        session.draw();
        app.receive().unwrap();
        viewer.turn(node);
        viewer.pixels() == 200 * 100
    });
    // The screen is drawn only once something on it changes, and until
    // then the picture asked for after the last waits: the window changes
    // size while it does, and what reads the stream agrees on the new size
    // before the screen is drawn again. The picture is not asked for twice.
    // The picture is waited for, not a while: a portal slower to ask, as
    // in the build the coverage gate measures, would otherwise ask only
    // once the window had changed size, and what lets go of a picture
    // whose memory PipeWire takes away would go untried.
    for (size, colour) in [((600, 400), GREEN), ((200, 100), BLUE)] {
        session.eventually(|session| {
            app.receive().unwrap();
            viewer.turn(node);
            session.compositor().pictures_asked() > 0
        });
        app.fill(&window.surface, size, colour);
        session.roundtrip(&mut app);
        for _ in 0..50 {
            session.step();
            app.receive().unwrap();
            viewer.turn(node);
            std::thread::sleep(Duration::from_millis(10));
        }
        let (width, height) = size;
        let pixels = usize::try_from(width * height).unwrap();
        session.eventually(|session| {
            session.draw();
            app.receive().unwrap();
            viewer.turn(node);
            viewer.pixels() == pixels && viewer.at(width, (10, 10)) == Some(colour)
        });
    }
    assert_eq!(viewer.seen().card, card.is_some());
}

#[test]
fn a_shared_window_goes_on_being_shared_as_it_grows_and_shrinks_back() {
    a_shared_window_grows_and_shrinks(None);
}

#[test]
#[ignore = "needs a graphics card this user may use: run with --include-ignored"]
fn a_shared_window_in_the_memory_of_the_card_goes_on_as_it_grows_and_shrinks_back() {
    let card = render_node();
    a_shared_window_grows_and_shrinks(Some(card));
}

#[test]
fn a_share_stopped_from_the_desktop_ends_the_stream_its_reader_reads() {
    let daemon = Daemon::start();
    let pipewire = Pipewire::start();
    let mut session = Session::new();
    let remote = pipewire.socket();
    let _running = start(&mut session, &daemon, ITS_OWN, remote.to_str().unwrap());
    let call_session = "/org/freedesktop/portal/desktop/session/1_1/stopped";
    let (_shared, node) = sharing(&mut session, &daemon, call_session);
    let output = session.output();
    let mut viewer = Viewer::new(&remote);
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        session.compositor().captured(&output) && viewer.seen.lock().unwrap().picture.is_some()
    });
    // The portal is this process, as the compositor sees it: Stop on it
    // ends its share, and what reads the share is to be told so.
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::StopCapturing(std::process::id()));
    session.eventually(|session| {
        session.draw();
        viewer.turn(node);
        viewer.seen.lock().unwrap().ended
    });
}
