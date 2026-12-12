//! `omorfos-lock`, the lock screen that comes with omorfos, as a client of
//! a real compositor, with a stand-in for the helpers that ask PAM, which
//! are tested with the lock screen's own crate.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use omorfos::Input;
use omorfos_lock::{Lock, User, Way};
use smithay::input::keyboard::Keycode;
use smithay::reexports::wayland_server::{Client, ListeningSocket};

use crate::common::{HEIGHT, Picture, Session, WIDTH, key};
use crate::windows::{BACKGROUND, GREEN, RED};

/// The stand-in for the helpers.
fn helper() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lock-helper")
}

/// Where on the first screen, once someone is to unlock, the lock screen
/// shows their face and what they are called, and the middle of the field
/// and of the line under the password's: rows, from the top.
const FACE_ROW: i32 = 270;
const NAME_ROW: i32 = 340;
const FIELD_ROW: i32 = 384;
const SECOND_LINE_ROW: i32 = 452;

/// Who the lock screen in a test is for: named `there`, called "Some One",
/// with a face if there is a picture `face.png` in `there`.
fn someone(there: &Path) -> User {
    User {
        name: there.to_string_lossy().into_owned(),
        called: "Some One".to_owned(),
        faces: vec![there.join("nowhere.png"), there.join("face.png")],
    }
}

/// A lock screen in the session, with the role to lock, asking `ways`; the
/// helpers are steered by what is put in `there`, and what the session kept
/// of its configuration is in `last-good` there.
fn joined(session: &mut Session, there: &Path, ways: &[Way]) -> Lock {
    joined_as(session, there, ways).0
}

/// A lock screen joined as [`joined`] has it, and the client it is to the
/// compositor.
fn joined_as(session: &mut Session, there: &Path, ways: &[Way]) -> (Lock, Client) {
    let (ours, theirs) = UnixStream::pair().unwrap();
    let client = session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::LOCK)
        .unwrap();
    let config = session.config.path().to_owned();
    let kept = there.join("last-good");
    let config = (config.as_path(), Some(kept.as_path()));
    let lock = Lock::new(theirs, config, (helper(), someone(there)), ways, None).unwrap();
    (lock, client)
}

/// A row of the first screen.
fn row(session: &mut Session, y: i32) -> Vec<u32> {
    let picture = session.draw();
    (0..WIDTH).map(|x| picture.at(x, y)).collect()
}

/// Whether a row of the first screen has anything on it.
fn inked(session: &mut Session, y: i32) -> bool {
    row(session, y).iter().any(|pixel| *pixel != BACKGROUND)
}

/// A locked session, its lock screen showing who is to unlock: woken by a
/// key, which types nothing.
fn awake(session: &mut Session, there: &Path, ways: &[Way]) -> Lock {
    let mut lock = joined(session, there, ways);
    until(session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(session, &mut lock);
    tap(session, key::SHIFT);
    settle(session, &mut lock);
    lock
}

/// Lets the lock screen and the compositor talk until `done` holds, and
/// returns whether the lock screen said it is done.
#[track_caller]
fn until(session: &mut Session, lock: &mut Lock, mut done: impl FnMut(&Session) -> bool) -> bool {
    for _ in 0..5000 {
        let unlocked = lock.turn(Instant::now()).unwrap();
        session.step();
        session.draw();
        if unlocked || done(session) {
            return unlocked;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the lock screen never got there");
}

/// Lets the lock screen and the compositor talk for a while, so that what
/// is due has been done, and returns whether the session was unlocked.
fn settle(session: &mut Session, lock: &mut Lock) -> bool {
    let mut turns = 0;
    until(session, lock, |_| {
        turns += 1;
        turns > 50
    })
}

fn tap(session: &mut Session, code: Keycode) {
    for pressed in [true, false] {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, 0);
    }
}

fn typed(session: &mut Session, keys: &[Keycode]) {
    for code in keys {
        tap(session, *code);
    }
}

/// Takes out what the tries before left in the field, before the helper
/// asked: three characters at most.
const EMPTIED: [Keycode; 3] = [key::BACKSPACE; 3];

/// Types the password, afresh, until the session is unlocked: until the
/// helper has started and asks, Enter goes nowhere.
#[track_caller]
fn unlock(session: &mut Session, lock: &mut Lock) {
    for _ in 0..500 {
        typed(session, &EMPTIED);
        typed(session, &[key::A, key::T, key::X, key::RETURN]);
        if settle(session, lock) {
            return;
        }
    }
    unreachable!("the session was never unlocked");
}

/// How much of the first screen is not the desktop's colour.
/// The rows something is drawn in, as bands of rows next to each other,
/// from the top: each from its first row to the one after its last.
fn bands(session: &mut Session) -> Vec<(i32, i32)> {
    let picture = session.draw();
    let inked = |y: i32| (0..WIDTH).any(|x| picture.at(x, y) != BACKGROUND);
    let rows: Vec<i32> = (0..HEIGHT).filter(|y| inked(*y)).collect();
    let mut bands: Vec<(i32, i32)> = Vec::new();
    for y in rows {
        match bands.last_mut() {
            Some(band) if band.1 == y => band.1 = y + 1,
            _ => bands.push((y, y + 1)),
        }
    }
    bands
}

fn drawn(session: &mut Session) -> usize {
    let picture = session.draw();
    let places = (0..HEIGHT).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
    places
        .filter(|(x, y)| picture.at(*x, *y) != BACKGROUND)
        .count()
}

#[test]
fn the_password_typed_on_the_lock_screen_unlocks_the_session() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    // The time and the field are drawn.
    until(&mut session, &mut lock, |_| true);
    assert!(drawn(&mut session) > 500);
    // Wrong first, typed until the helper has heard it, and asked again;
    // Escape empties the field too, showing only the time, and keys held
    // with Ctrl type nothing.
    // The screen changes scale meanwhile, and is drawn again for it. What
    // PAM says of the wrong try is said instead of the lock screen's own.
    session.suggest_scale(omorfos::Scale::new(2.0));
    std::fs::write(there.path().join("expired"), "").unwrap();
    let wrong = there.path().join("wrong");
    for _ in 0..500 {
        typed(&mut session, &EMPTIED);
        typed(&mut session, &[key::A, key::RETURN]);
        settle(&mut session, &mut lock);
        if wrong.exists() {
            break;
        }
    }
    assert!(wrong.exists(), "a wrong try was heard");
    until(&mut session, &mut lock, |_| true);
    assert!(session.compositor().is_locked());
    typed(
        &mut session,
        &[key::X, key::BACKSPACE, key::A, key::ESCAPE, key::TAB],
    );
    session.compositor_mut().input(
        Input::Key {
            code: key::CONTROL,
            pressed: true,
        },
        0,
    );
    tap(&mut session, key::Q);
    session.compositor_mut().input(
        Input::Key {
            code: key::CONTROL,
            pressed: false,
        },
        0,
    );
    // Enter with nothing asked yet goes nowhere.
    tap(&mut session, key::RETURN);
    let unlocked = settle(&mut session, &mut lock);
    assert!(!unlocked);
    unlock(&mut session, &mut lock);
    session.step();
    assert!(!session.compositor().is_locked());
}

#[test]
fn a_finger_unlocks_without_a_word_typed() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let ways = [Way::Password, Way::Fingerprint, Way::Key];
    let mut lock = joined(&mut session, there.path(), &ways);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    std::fs::write(there.path().join("finger"), "").unwrap();
    assert!(until(&mut session, &mut lock, |_| false));
}

#[test]
fn a_reader_not_yet_there_as_the_machine_wakes_is_asked_again_and_a_finger_then_unlocks() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    let lock = joined(
        &mut session,
        there.path(),
        &[Way::Password, Way::Fingerprint],
    );
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    // Woken, the finger's helper is asked again before its reader is back.
    std::fs::write(there.path().join("no-reader-once"), "").unwrap();
    slept.store(8000, Ordering::Relaxed);
    for _ in 0..5000 {
        settle(&mut session, &mut lock);
        if !there.path().join("no-reader-once").exists() {
            break;
        }
    }
    assert!(
        !there.path().join("no-reader-once").exists(),
        "asked as it woke"
    );
    std::fs::write(there.path().join("finger"), "").unwrap();
    assert!(
        until(&mut session, &mut lock, |_| false),
        "a reader found missing as the machine woke was not asked again"
    );
}

#[test]
fn a_finger_after_waking_unlocks_as_ever_the_lock_screen_having_heard_it_woke() {
    // An unlock that comes before the locker has acknowledged the
    // configure sent on waking is refused (#375); the lock screen
    // acknowledges it as it is sent, so a finger after unlocks. A locker
    // is named, so that a refused unlock would leave the session locked.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("config.yaml", "locker: ['true']\n")]);
    let mut lock = joined(
        &mut session,
        there.path(),
        &[Way::Password, Way::Fingerprint],
    );
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    for sleeping in [true, false] {
        let told = omorfos_ipc::Request::Sleeping { sleeping };
        assert_eq!(session.ask(&mut peer, &told), omorfos_ipc::Reply::Done);
        session.draw();
        session.send_frames(Duration::from_millis(16));
    }
    std::fs::write(there.path().join("finger"), "").unwrap();
    assert!(
        until(&mut session, &mut lock, |_| false),
        "the lock screen ended"
    );
    assert!(!session.compositor().is_locked(), "unlocked by the finger");
}

#[test]
fn a_key_that_asks_for_its_pin_is_not_asked_here() {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("pin"), "").unwrap();
    let mut session = Session::new();
    let mut lock = joined(&mut session, there.path(), &[Way::Password, Way::Key]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    // What is typed goes to the password, which the key cannot have.
    settle(&mut session, &mut lock);
    unlock(&mut session, &mut lock);
}

#[test]
fn a_key_that_asks_for_its_pin_is_ended_once_and_not_started_again() {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("pin"), "").unwrap();
    let mut session = Session::new();
    let mut lock = joined(&mut session, there.path(), &[Way::Password, Way::Key]);
    let starts = || {
        let starts = std::fs::read_to_string(there.path().join("key-starts"));
        starts.map_or(0, |starts| starts.lines().count())
    };
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    // The key's helper is started, and asks for its PIN.
    until(&mut session, &mut lock, |_| starts() == 1);
    // Each turn two seconds after the last, past any wait for a helper to
    // be started again, the key's helper, ended for asking for its PIN,
    // would be started again; the end of what it said is not a try (#363).
    let start = Instant::now();
    for turn in 0..500 {
        lock.turn(start + Duration::from_secs(2 * turn)).unwrap();
        session.step();
        if starts() > 1 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(starts(), 1, "the key's helper was started again");
}

#[test]
fn a_session_another_locker_holds_is_not_locked_again() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let (_locker, _held, _surface) = crate::lock::lock(&mut session);
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    let refused = (0..200).find_map(|_| {
        session.step();
        lock.turn(Instant::now()).err()
    });
    let refused = refused.unwrap().to_string();
    assert!(refused.contains("another program"), "{refused}");
}

#[test]
fn a_screen_plugged_in_and_out_before_the_lock_screen_looks_is_let_go_of() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let (mut lock, client) = joined_as(&mut session, there.path(), &[Way::Password]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    // Come and gone before the lock screen hears of either: it has made
    // nothing for it yet, and has only the screen itself to let go of.
    let brief = session.add_output((800, 600));
    session.step();
    session.compositor_mut().remove_output(&brief);
    session.step();
    settle(&mut session, &mut lock);
    assert!(session.compositor().is_locked());
    assert_eq!(
        brief.client_outputs(&client).count(),
        0,
        "the screen come and gone is still held"
    );
    unlock(&mut session, &mut lock);
}

#[test]
fn a_screen_unplugged_while_locked_takes_its_lock_surface_with_it() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let second = session.add_output((800, 600));
    session.suggest_scale(omorfos::Scale::new(2.0));
    let (mut lock, client) = joined_as(&mut session, there.path(), &[Way::Password]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    assert_eq!(second.client_outputs(&client).count(), 1);
    session.compositor_mut().remove_output(&second);
    settle(&mut session, &mut lock);
    assert!(session.compositor().is_locked());
    // What the lock screen had of the screen it lets go of, down to the
    // screen itself, and not only what it draws on it: the compositor
    // would otherwise keep its surface and its last picture until the
    // unlock.
    assert_eq!(
        second.client_outputs(&client).count(),
        0,
        "the screen unplugged is still held"
    );
    unlock(&mut session, &mut lock);
}

#[test]
fn a_locker_that_ends_with_the_session_locked_is_started_again_a_few_times() {
    let mut session = Session::with_config(&[("config.yaml", "locker: [\"true\"]\n")]);
    // Locked by another, as by a locker that then crashed: once it has gone,
    // what was drawn of it goes, and the lock is held by nothing.
    let locker = crate::lock::lock(&mut session);
    drop(locker);
    session.eventually(|session| session.draw().at(50, 50) != GREEN);
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Lock);
    let said = "The locker keeps stopping";
    session.eventually(|session| {
        session
            .compositor()
            .problems()
            .iter()
            .any(|p| p.contains(said))
    });
    assert!(
        session.compositor().is_locked(),
        "and the session stays locked"
    );
}

#[test]
fn the_lock_screen_runs_by_itself_in_the_session_it_is_started_in() {
    let mut session = Session::new();
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-lock")).unwrap();
    session.inner().serve(socket, omorfos::Roles::LOCK).unwrap();
    // Only the password, as the configuration it reads has it.
    std::fs::create_dir_all(runtime.join("omorfos")).unwrap();
    let config = "lock: { fingerprint: false, key: false }\n";
    std::fs::write(runtime.join("omorfos/config.yaml"), config).unwrap();
    let there = tempfile::TempDir::new().unwrap();
    let user = omorfos_lock::who("", 0, Some(there.path().as_os_str()), None);
    let running = std::thread::spawn(move || {
        let runtime = Some(runtime.as_os_str());
        let display = Some(std::ffi::OsStr::new("wayland-lock"));
        omorfos_lock::start((runtime, display), (runtime, None), (helper(), user))
            .map_err(|failure| failure.to_string())
    });
    // Said to be locked once the lock is drawn on every screen, and asked
    // once the helper has started, which takes a moment: until then Enter
    // goes nowhere, so the password is typed again, afresh, until it does.
    session.eventually(|session| {
        session.draw();
        session.compositor().is_locked()
    });
    session.eventually(|session| {
        session.draw();
        typed(session, &EMPTIED);
        typed(session, &[key::A, key::T, key::X, key::RETURN]);
        !session.compositor().is_locked()
    });
    session.eventually(|_| running.is_finished());
    assert_eq!(running.join().unwrap(), Ok(()));
}

#[test]
fn the_lock_screen_started_after_the_configuration_went_wrong_honours_what_the_session_kept() {
    let mut session = Session::new();
    let runtime = session.config.path().to_owned();
    let socket = ListeningSocket::bind_absolute(runtime.join("wayland-lock")).unwrap();
    session.inner().serve(socket, omorfos::Roles::LOCK).unwrap();
    // The files went wrong after the compositor last kept them, with only
    // the password to unlock by and the screen behind red. Their defaults
    // would offer a finger as well, and one is on the reader all along.
    let config = runtime.join("omorfos");
    let kept = config.join("last-good");
    std::fs::create_dir_all(&kept).unwrap();
    std::fs::write(config.join("config.yaml"), "lock: [\n").unwrap();
    std::fs::write(config.join("theme.css"), "desktop { color: huge; }\n").unwrap();
    let only = "lock: { fingerprint: false, key: false }\n";
    std::fs::write(kept.join("config.yaml"), only).unwrap();
    std::fs::write(kept.join("theme.css"), "lock { background: #ff0000; }\n").unwrap();
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("finger"), "").unwrap();
    let user = omorfos_lock::who("", 0, Some(there.path().as_os_str()), None);
    let running = std::thread::spawn(move || {
        let runtime = Some(runtime.as_os_str());
        let display = Some(std::ffi::OsStr::new("wayland-lock"));
        omorfos_lock::start((runtime, display), (runtime, None), (helper(), user))
            .map_err(|failure| failure.to_string())
    });
    session.eventually(|session| {
        let picture = session.draw();
        session.compositor().is_locked() && picture.at(2, 2) == RED
    });
    // As long as a finger would take to be read, and longer.
    for _ in 0..100 {
        session.step();
        session.draw();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(session.compositor().is_locked(), "a finger does not unlock");
    session.eventually(|session| {
        session.draw();
        typed(session, &EMPTIED);
        typed(session, &[key::A, key::T, key::X, key::RETURN]);
        !session.compositor().is_locked()
    });
    session.eventually(|_| running.is_finished());
    assert_eq!(running.join().unwrap(), Ok(()));
}

#[test]
fn a_helper_that_cannot_be_started_leaves_the_session_locked() {
    let mut session = Session::new();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::LOCK)
        .unwrap();
    let config = session.config.path().to_owned();
    let nowhere = (
        PathBuf::from("/nowhere/lock-helper"),
        someone(Path::new("/nowhere")),
    );
    // Nor can `omorfos-session`, which offers nothing then.
    let session_nowhere = Some((PathBuf::from("/nowhere/omorfos-session"), Vec::new()));
    let mut lock = Lock::new(
        theirs,
        (&config, None),
        nowhere,
        &[Way::Password],
        session_nowhere,
    )
    .unwrap();
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    // Woken, it asks `omorfos-session` what is offered, which cannot be
    // started either.
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    settle(&mut session, &mut lock);
    assert!(inked(&mut session, NAME_ROW));
    // It is tried again, a moment later.
    assert!(lock.deadline().is_some());
    assert!(!settle(&mut session, &mut lock));
    assert!(session.compositor().is_locked());
}

/// A row of the first screen through the field.
fn field(session: &mut Session) -> Vec<u32> {
    row(session, FIELD_ROW)
}

/// How many columns of the field's row the cursor's line takes: one, on or off.
const CURSOR: usize = 1;

/// In how many places two rows differ.
fn apart(one: &[u32], other: &[u32]) -> usize {
    one.iter().zip(other).filter(|(a, b)| a != b).count()
}

/// A locked session with the configuration `files`, and `kept` as what the
/// session last kept of it, with a wrong password typed until it has been
/// heard, and the field as it was at rest before.
fn wrong(
    files: &[(&str, &str)],
    kept: &[(&str, &str)],
) -> (Session, Lock, tempfile::TempDir, Vec<u32>) {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::create_dir(there.path().join("last-good")).unwrap();
    for (name, contents) in kept {
        std::fs::write(there.path().join("last-good").join(name), contents).unwrap();
    }
    let mut session = Session::with_config(files);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    // As long as it takes to come into view.
    for shown in 1..30 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle(&mut session, &mut lock);
    }
    let rest = field(&mut session);
    let wrong = there.path().join("wrong");
    for _ in 0..500 {
        typed(&mut session, &EMPTIED);
        typed(&mut session, &[key::A, key::RETURN]);
        settle(&mut session, &mut lock);
        if wrong.exists() {
            break;
        }
    }
    assert!(wrong.exists(), "a wrong try was heard");
    // A helper slow to say it heard leaves what was typed meanwhile.
    typed(&mut session, &EMPTIED);
    (session, lock, there, rest)
}

#[test]
fn the_field_shakes_when_the_password_was_not_right_and_comes_to_rest() {
    // The tests' sessions keep still unless a part says otherwise.
    let theme = "lock > dialog { transition: 120ms; }\n";
    let (mut session, mut lock, _there, rest) = wrong(&[("theme.css", theme)], &[]);
    // Frames are shown a sixtieth of a second apart, by the time the
    // compositor tells them at.
    // The cursor blinks by the wall's clock as the box shakes by the
    // frames', so the field is at rest where it differs from how it was
    // by no more than the cursor's line, on or off.
    let mut shown = 0;
    let mut moved = false;
    for _ in 0..200 {
        shown += 16;
        session.send_frames(Duration::from_millis(shown));
        settle(&mut session, &mut lock);
        let apart = apart(&field(&mut session), &rest);
        moved |= apart > CURSOR;
        if moved && apart <= CURSOR {
            return;
        }
    }
    unreachable!("the field never shook and came to rest, moved: {moved}");
}

#[test]
fn a_theme_that_moves_nothing_or_motion_reduced_has_the_field_keep_still() {
    // The tests' sessions keep still unless a part says otherwise, as the
    // question does here but for the setting.
    let moving = ("theme.css", "lock > dialog { transition: 120ms; }\n");
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let still: [&[(&str, &str)]; 2] = [
        &[("theme.css", "lock > dialog { transition: none; }\n")],
        &[moving, reduced],
    ];
    for files in still {
        let (mut session, mut lock, _there, rest) = wrong(files, &[]);
        for shown in 1..30 {
            session.send_frames(Duration::from_millis(shown * 16));
            settle(&mut session, &mut lock);
            assert!(field(&mut session) == rest, "{files:?}");
        }
    }
}

#[test]
fn with_motion_reduced_the_time_and_who_is_to_unlock_come_into_view_in_their_places() {
    // The question moves for 120 ms, as the built-in theme has it with
    // motion reduced; what moves then only fades (#180, finding 19).
    let moving = ("theme.css", "lock > dialog { transition: 120ms; }\n");
    let reduced = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[moving, reduced]);
    // Different clock digits can put their ink on different rows (#251).
    let mut lock = joined(&mut session, there.path(), &[Way::Password])
        .reading_the_time_by(|| ("09:00".to_owned(), Duration::from_secs(60)));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    settle(&mut session, &mut lock);
    let held = Instant::now();
    let mut tops = Vec::new();
    for shown in 1..30 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle_at(&mut session, &mut lock, held);
        tops.push(bands(&mut session).first().map(|band| band.0));
    }
    let last = *tops.last().unwrap();
    assert!(last.is_some(), "the time");
    assert!(
        tops.iter().all(|top| *top == last),
        "the time moved: {tops:?}"
    );
}

#[test]
fn a_lock_screen_started_after_the_configuration_went_wrong_honours_what_the_session_kept() {
    // Motion was reduced when the session last kept the configuration;
    // the file has gone wrong since, and its defaults would shake the field.
    let moving = ("theme.css", "lock > dialog { transition: 120ms; }\n");
    let broken = ("config.yaml", "appearance: [\n");
    let kept = ("config.yaml", "appearance: { reduce_motion: true }\n");
    let (mut session, mut lock, _there, rest) = wrong(&[moving, broken], &[kept]);
    for shown in 1..30 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle(&mut session, &mut lock);
        assert!(field(&mut session) == rest, "the field shook");
    }
}

#[test]
fn only_the_time_is_shown_until_a_key_or_a_button_is_pressed_and_again_after_a_while() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    assert!(drawn(&mut session) > 0, "the time");
    // In one band, as tall as the time is in whatever font it is in.
    assert_eq!(bands(&mut session).len(), 1, "nothing but the time");
    for y in [NAME_ROW, FIELD_ROW] {
        assert!(!inked(&mut session, y), "nothing else, at {y}");
    }
    // The key that shows the rest types nothing.
    tap(&mut session, key::A);
    settle(&mut session, &mut lock);
    assert!(inked(&mut session, NAME_ROW), "who is to unlock");
    let empty = field(&mut session);
    assert_ne!(empty, row(&mut session, 0), "the field");
    tap(&mut session, key::A);
    settle(&mut session, &mut lock);
    assert_ne!(field(&mut session), empty, "what is typed now is");
    // Escape shows only the time again, and what was typed has gone.
    tap(&mut session, key::ESCAPE);
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, FIELD_ROW), "only the time");
    tap(&mut session, key::A);
    settle(&mut session, &mut lock);
    assert_eq!(field(&mut session), empty, "nothing was typed");
    tap(&mut session, key::A);
    settle(&mut session, &mut lock);
    assert_ne!(field(&mut session), empty, "what is typed now is");
    // Left alone for a while, it shows only the time again, and what was
    // typed has gone.
    let later = Instant::now() + Duration::from_secs(31);
    assert!(lock.deadline().is_some_and(|due| due < later));
    lock.turn(later).unwrap();
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, FIELD_ROW));
    // A button shows it again, empty.
    let input = |session: &mut Session, input| session.compositor_mut().input(input, 0);
    input(&mut session, Input::Motion { x: 20.0, y: 20.0 });
    for pressed in [true, false] {
        input(
            &mut session,
            Input::Button {
                button: 0x110,
                pressed,
            },
        );
    }
    settle(&mut session, &mut lock);
    assert_eq!(field(&mut session), empty);
}

#[test]
fn the_pointer_moving_puts_off_showing_only_the_time_but_does_not_wake_it() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    let moved = |session: &mut Session, at: f64| {
        let motion = Input::Motion { x: at, y: at };
        session.compositor_mut().input(motion, 0);
    };
    // Showing only the time, the pointer moving does not wake it.
    moved(&mut session, 20.0);
    settle(&mut session, &mut lock);
    moved(&mut session, 40.0);
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, FIELD_ROW), "only the time");
    // Awake, it puts off showing only the time, as a key does.
    tap(&mut session, key::A);
    settle(&mut session, &mut lock);
    assert!(inked(&mut session, FIELD_ROW));
    let woken = Instant::now();
    moved(&mut session, 60.0);
    settle_at(&mut session, &mut lock, woken + Duration::from_secs(25));
    settle_at(&mut session, &mut lock, woken + Duration::from_secs(40));
    assert!(inked(&mut session, FIELD_ROW), "put off, at 40 seconds");
    settle_at(&mut session, &mut lock, woken + Duration::from_secs(60));
    assert!(!inked(&mut session, FIELD_ROW), "left alone after");
}

#[test]
fn who_is_to_unlock_is_shown_by_their_face_and_what_they_are_called() {
    let there = tempfile::TempDir::new().unwrap();
    crate::wallpaper::png(&there.path().join("face.png"), (8, 8), |_, _| RED);
    let mut session = Session::new();
    let _lock = awake(&mut session, there.path(), &[Way::Password]);
    let face = row(&mut session, FACE_ROW);
    let middle = usize::try_from(WIDTH / 2).unwrap();
    assert_eq!(face[middle], RED, "the face, in the middle");
    assert_eq!(face[middle - 60], BACKGROUND, "as large as a face is");
    assert!(inked(&mut session, NAME_ROW), "and what they are called");
}

#[test]
fn who_has_no_face_of_their_own_is_shown_a_circle_with_their_initials() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let _lock = awake(&mut session, there.path(), &[Way::Password]);
    let middle = usize::try_from(WIDTH / 2).unwrap();
    let edge = row(&mut session, FACE_ROW - 40);
    assert_ne!(edge[middle], BACKGROUND, "a circle");
    assert_eq!(edge[middle - 40], BACKGROUND, "and not a square");
    // The initials are drawn in it, unlike the circle's own colour.
    let across = row(&mut session, FACE_ROW);
    let circle = across[middle - 40];
    assert_ne!(circle, BACKGROUND);
    assert!(
        across[middle - 30..middle + 30]
            .iter()
            .any(|pixel| *pixel != circle)
    );
}

#[test]
fn the_lock_screen_is_drawn_as_its_own_elements_not_the_desktops_nor_a_questions() {
    // ADR 110: `lock` its ground, and `lock > dialog` the circle of who is
    // to unlock, whatever the desktop and a question are.
    let own = "desktop, dialog.question { background: #ff0000; }\n\
               lock { background: #00ff00; }\n\
               lock > dialog { background: #0000ff; }\n";
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", own)]);
    let _lock = awake(&mut session, there.path(), &[Way::Password]);
    let middle = usize::try_from(WIDTH / 2).unwrap();
    let edge = row(&mut session, FACE_ROW - 40);
    assert_eq!(edge[0], GREEN, "its ground");
    assert_eq!(edge[middle], 0xff00_00ff, "the circle");
}

#[test]
fn who_is_to_unlock_comes_into_view_as_the_theme_has_things_move() {
    let there = tempfile::TempDir::new().unwrap();
    crate::wallpaper::png(&there.path().join("face.png"), (8, 8), |_, _| RED);
    let mut session =
        Session::with_config(&[("theme.css", "lock > dialog { transition: 120ms; }\n")]);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    assert!(!inked(&mut session, NAME_ROW), "not yet");
    let middle = usize::try_from(WIDTH / 2).unwrap();
    let mut seen = Vec::new();
    for shown in 1..30 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle(&mut session, &mut lock);
        seen.push((field(&mut session), row(&mut session, FACE_ROW)[middle]));
    }
    let (all, face) = seen.last().unwrap().clone();
    assert_ne!(all, row(&mut session, 0), "in view at last");
    assert_eq!(face, RED, "the face too");
    // On its way, the field and the face are partly there.
    let on_its_way = seen.iter().any(|(field, face)| {
        *field != all
            && field.iter().any(|pixel| *pixel != BACKGROUND)
            && ![RED, BACKGROUND].contains(face)
    });
    assert!(on_its_way, "on its way");
    // Escape has it go the same way back, until only the time is shown.
    tap(&mut session, key::ESCAPE);
    let mut going = Vec::new();
    for shown in 30..60 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle(&mut session, &mut lock);
        going.push(field(&mut session));
    }
    let partly = |field: &Vec<u32>| *field != all && field.iter().any(|pixel| *pixel != BACKGROUND);
    assert!(going.iter().any(partly), "on its way out");
    assert!(!inked(&mut session, FIELD_ROW), "and gone");
}

#[test]
fn caps_lock_on_is_said_under_the_field_until_it_is_off() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, SECOND_LINE_ROW), "nothing said");
    // A password typed with it on is not the password (#180, finding 9).
    tap(&mut session, key::CAPS_LOCK);
    settle(&mut session, &mut lock);
    assert!(
        inked(&mut session, SECOND_LINE_ROW),
        "Caps Lock is said to be on"
    );
    tap(&mut session, key::CAPS_LOCK);
    settle(&mut session, &mut lock);
    assert!(
        !inked(&mut session, SECOND_LINE_ROW),
        "and no more once off"
    );
}

/// Lets the lock screen and the compositor talk until `seen` holds of the
/// session, which it may draw to see.
#[track_caller]
fn eventually(session: &mut Session, lock: &mut Lock, mut seen: impl FnMut(&mut Session) -> bool) {
    for _ in 0..5000 {
        lock.turn(Instant::now()).unwrap();
        session.step();
        if seen(session) {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the lock screen never showed it");
}

/// A theme in which what went wrong and what to be wary of are in colours
/// nothing else on the lock screen is in.
const SIGNS: &str = ":root { --danger: #ff0000; --warning: #00ff00; }\n";

/// Where on the first screen the line under the field begins, which the
/// password's helper is said on, and the line under that: rows, from the
/// top; and how many rows each takes.
const FIRST_LINE: i32 = 410;
const SECOND_LINE: i32 = 438;
const LINE: i32 = 28;

/// The line of the first screen that begins at the row `top`, row by row.
fn line(session: &mut Session, top: i32) -> Vec<Vec<u32>> {
    let picture = session.draw();
    let rows = top..top + LINE;
    rows.map(|y| (0..WIDTH).map(|x| picture.at(x, y)).collect())
        .collect()
}

/// Whether anything of `line` is exactly `colour`.
fn coloured(line: &[Vec<u32>], colour: u32) -> bool {
    line.iter().flatten().any(|pixel| *pixel == colour)
}

/// What `line` begins with, from the left: how many columns and rows the
/// first thing drawn on it takes, how many columns are left clear after
/// it before the next, and how many columns have something drawn in them
/// from there on: its words, of which there are none if that is none.
fn begins(line: &[Vec<u32>]) -> (usize, usize, usize, usize) {
    let inked = |column: usize| line.iter().any(|row| row[column] != BACKGROUND);
    let columns = line[0].len();
    let first = (0..columns).find(|column| inked(*column)).unwrap();
    let across = (first..columns).take_while(|column| inked(*column)).count();
    let after = first + across;
    let clear = (after..columns)
        .take_while(|column| !inked(*column))
        .count();
    let rows = line
        .iter()
        .filter(|row| row[first..after].iter().any(|pixel| *pixel != BACKGROUND));
    let words = (after + clear..columns).filter(|column| inked(*column));
    (across, rows.count(), clear, words.count())
}

/// What is drawn on `line` after the first thing on it, its sign, from
/// where that ends: its words, wherever on the line the two are.
fn words_of(line: &[Vec<u32>]) -> Vec<Vec<u32>> {
    let inked = |column: usize| line.iter().any(|row| row[column] != BACKGROUND);
    let columns = line[0].len();
    let first = (0..columns).find(|column| inked(*column)).unwrap();
    let after = (first..columns).find(|column| !inked(*column)).unwrap();
    let last = (after..columns).rfind(|column| inked(*column));
    // With no words after the sign, there is nothing to tell apart.
    let last = last.unwrap();
    line.iter().map(|row| row[after..=last].to_vec()).collect()
}

/// Whether the field shows a line where the next character goes, at its
/// start, as it does while the password's helper asks and it is empty.
fn caret(session: &mut Session) -> bool {
    let row = field(session);
    row[169] != row[200]
}

/// Types a wrong password until it has been heard, and waits until the
/// helper asks again: by then all it said of the try has been taken in.
#[track_caller]
fn tried_wrong(session: &mut Session, lock: &mut Lock, there: &Path) {
    let wrong = there.join("wrong");
    std::fs::remove_file(&wrong).unwrap();
    for _ in 0..500 {
        typed(session, &EMPTIED);
        typed(session, &[key::A, key::RETURN]);
        settle(session, lock);
        if wrong.exists() {
            break;
        }
    }
    assert!(wrong.exists(), "a wrong try was heard");
    // A helper slow to say it heard leaves what was typed meanwhile.
    typed(session, &EMPTIED);
    eventually(session, lock, caret);
}

#[test]
fn what_went_wrong_is_said_in_the_colour_of_danger_after_its_sign_and_caps_lock_with_it() {
    let (mut session, mut lock, _there, _) = wrong(&[("theme.css", SIGNS)], &[]);
    eventually(&mut session, &mut lock, |session| {
        coloured(&line(session, FIRST_LINE), RED)
    });
    // The sign first: a ring twelve units across, and clear of its words.
    let said = line(&mut session, FIRST_LINE);
    let (across, down, clear, words) = begins(&said);
    assert!((11..=12).contains(&across), "a sign, {across} across");
    assert!((11..=12).contains(&down), "as tall, {down}");
    assert!((5..=12).contains(&clear), "clear of its words, {clear} on");
    assert!(words >= 40, "which are drawn after it, {words} across");
    assert!(!coloured(&said, GREEN));
    assert!(!inked(&mut session, SECOND_LINE + LINE / 2), "nothing more");
    // Caps Lock is said as well, not in its place: in the colour of what
    // to be wary of, after a sign of its own (#180, finding 9).
    tap(&mut session, key::CAPS_LOCK);
    eventually(&mut session, &mut lock, |session| {
        coloured(&line(session, SECOND_LINE), GREEN)
    });
    let caps = line(&mut session, SECOND_LINE);
    let (across, down, clear, words) = begins(&caps);
    // An arrow over a bar: not as wide as it is tall.
    assert!((8..=9).contains(&across), "a sign, {across} across");
    assert!((10..=12).contains(&down), "{down} tall");
    assert!((5..=12).contains(&clear), "clear of its words, {clear} on");
    assert!(words >= 40, "which are drawn after it, {words} across");
    assert_ne!(words_of(&caps), words_of(&said), "its own words");
    assert!(!coloured(&caps, RED));
    assert_eq!(
        line(&mut session, FIRST_LINE),
        said,
        "what went wrong stays"
    );
    tap(&mut session, key::CAPS_LOCK);
    eventually(&mut session, &mut lock, |session| {
        !inked(session, SECOND_LINE + LINE / 2)
    });
    assert_eq!(line(&mut session, FIRST_LINE), said);
    // The next try takes it away: it was of the last.
    typed(&mut session, &[key::A, key::T, key::X]);
    settle(&mut session, &mut lock);
    assert_eq!(line(&mut session, FIRST_LINE), said, "until it is tried");
    entered(&mut session, &mut lock);
}

#[test]
fn what_pam_said_went_wrong_is_kept_and_what_it_only_told_gives_way_to_what_went_wrong() {
    let (mut session, mut lock, there, _) = wrong(&[("theme.css", SIGNS)], &[]);
    let there = there.path();
    tried_wrong(&mut session, &mut lock, there);
    let plain = line(&mut session, FIRST_LINE);
    assert!(coloured(&plain, RED), "that it was not right");
    // Something PAM told that is no error is not what went wrong.
    std::fs::write(there.join("told"), "").unwrap();
    tried_wrong(&mut session, &mut lock, there);
    assert_eq!(line(&mut session, FIRST_LINE), plain, "told, not wrong");
    // What PAM said went wrong is, and is not written over: not by what
    // the lock screen says of any wrong try, nor by what PAM tells after.
    std::fs::write(there.join("expired"), "").unwrap();
    tried_wrong(&mut session, &mut lock, there);
    let expired = line(&mut session, FIRST_LINE);
    assert!(coloured(&expired, RED), "what PAM said went wrong");
    // In PAM's words, which are not the lock screen's, wherever the sign
    // before them is.
    assert_ne!(words_of(&expired), words_of(&plain), "in PAM's words");
    std::fs::remove_file(there.join("told")).unwrap();
    tried_wrong(&mut session, &mut lock, there);
    assert_eq!(line(&mut session, FIRST_LINE), expired, "the same alone");
    // Nor by an error with no words to it.
    std::fs::write(there.join("blank"), "").unwrap();
    tried_wrong(&mut session, &mut lock, there);
    assert_eq!(line(&mut session, FIRST_LINE), expired, "nor by nothing");
}

#[test]
fn what_pam_tells_in_lines_as_the_first_conversation_begins_is_said_as_one() {
    // Nothing gone wrong yet, an account locked from the start is told
    // in its two lines as one, as it is after a wrong try.
    let there = tempfile::TempDir::new().unwrap();
    let there = there.path();
    std::fs::write(there.join("faillock"), "").unwrap();
    let mut session = Session::with_config(&[("theme.css", SIGNS)]);
    let mut lock = awake(&mut session, there, &[Way::Password]);
    for shown in 1..30 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle(&mut session, &mut lock);
    }
    eventually(&mut session, &mut lock, caret);
    settle(&mut session, &mut lock);
    let first = line(&mut session, FIRST_LINE);
    assert!(!coloured(&first, RED), "told, as PAM tells it");
    std::fs::write(there.join("wrong"), "").unwrap();
    tried_wrong(&mut session, &mut lock, there);
    eventually(&mut session, &mut lock, |session| {
        line(session, FIRST_LINE) == first
    });
}

#[test]
fn an_account_locked_is_said_as_pam_tells_it_before_it_asks_again_or_fails_without_asking() {
    // As pam_faillock tells it: in lines that are no error, as the next
    // conversation begins (#180, finding 9).
    let (mut session, mut lock, there, _) = wrong(&[("theme.css", SIGNS)], &[]);
    let there = there.path();
    tried_wrong(&mut session, &mut lock, there);
    let plain = line(&mut session, FIRST_LINE);
    assert!(coloured(&plain, RED), "that it was not right");
    // Where it is `required`, it tells and asks all the same: what it
    // tells is said, over that the last try was not right.
    std::fs::write(there.join("faillock"), "").unwrap();
    tried_wrong(&mut session, &mut lock, there);
    let told = line(&mut session, FIRST_LINE);
    assert!(!coloured(&told, RED), "told, as PAM tells it");
    assert!(inked(&mut session, FIRST_LINE + LINE / 2), "in its words");
    let across = |line: &[Vec<u32>]| {
        let inked = |column: &usize| line.iter().any(|row| row[*column] != BACKGROUND);
        (0..line[0].len()).filter(inked).count()
    };
    // More than the lock screen's few words; that its two lines are said
    // as one is tested with the ways themselves.
    assert!(across(&told) > across(&plain), "PAM's account of it");
    // Where it is `requisite`, it tells and fails, asking nothing: what
    // it told is why, and is said as what went wrong.
    std::fs::write(there.join("requisite"), "").unwrap();
    typed(&mut session, &[key::A, key::RETURN]);
    eventually(&mut session, &mut lock, |session| {
        let line = line(session, FIRST_LINE);
        coloured(&line, RED) && words_of(&line) != words_of(&plain)
    });
    settle(&mut session, &mut lock);
    let why = line(&mut session, FIRST_LINE);
    assert_ne!(words_of(&why), words_of(&plain), "PAM's words, not ours");
    assert!(across(&why) > across(&plain), "its account of it");
    // And stays said while it is asked again, a moment later each time.
    let start = Instant::now();
    eventually(&mut session, &mut lock, |session| {
        assert_eq!(line(session, FIRST_LINE), why, "still said");
        start.elapsed() > Duration::from_millis(1500)
    });
    // No longer locked, the password unlocks.
    std::fs::remove_file(there.join("faillock")).unwrap();
    unlock(&mut session, &mut lock);
}

#[test]
fn a_security_key_is_shown_only_once_one_is_plugged_in() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password, Way::Key]);
    let woken = Instant::now();
    let under = under_the_first_line;
    let awake_then = inked(&mut session, FIELD_ROW);
    // Tried, and failing, for a while.
    for _ in 0..3 {
        settle(&mut session, &mut lock);
        assert!(!under(&mut session));
    }
    // What the key's helper found each time it was started: `plugged` or
    // `absent`, none until the first.
    let tries = || match std::fs::read_to_string(there.path().join("key-tries")) {
        Ok(log) => log.lines().map(str::to_owned).collect::<Vec<_>>(),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(error) => unreachable!("{error}"),
    };
    let before = tries().len();
    let plugged = woken.elapsed();
    let awake_at_plug = inked(&mut session, FIELD_ROW);
    std::fs::write(there.path().join("key"), "").unwrap();
    let shown = by_the_clock(&mut session, &mut lock, |session, unlocked| {
        !unlocked && under(session)
    });
    // Which way it failed, if it did (#385): the screen showing only the
    // time, which shows nothing a key tells, before the key was plugged in
    // (its field is not shown); or its helper not started again, or what
    // it told not drawn. Read before the half minute after which the
    // screen shows only the time however it failed.
    let since = tries().split_off(before);
    assert!(
        shown,
        "the key says to touch it; the field shown as the lock screen was woken: {awake_then}, \
         and as the key was plugged in {plugged:?} after: {awake_at_plug}; its helper found, \
         each time it was started since: {since:?}"
    );
    std::fs::write(there.path().join("touched"), "").unwrap();
    let unlocked = by_the_clock(&mut session, &mut lock, |_, unlocked| unlocked);
    assert!(unlocked, "touched, the key unlocks");
}

/// Lets the lock screen and the compositor talk until `seen` holds of the
/// session and of whether the lock screen was unlocked, for up to a minute
/// by the clock, and returns whether it held. What waits on a helper, which
/// is started again a second after it last failed, waits so: on a machine
/// as busy as the whole suite makes it, that may take longer than any
/// count of turns lasts (#385).
#[track_caller]
fn by_the_clock(
    session: &mut Session,
    lock: &mut Lock,
    mut seen: impl FnMut(&mut Session, bool) -> bool,
) -> bool {
    let deadline = Instant::now() + Duration::from_secs(60);
    loop {
        let unlocked = lock.turn(Instant::now()).unwrap();
        session.step();
        if seen(session, unlocked) {
            return true;
        }
        if Instant::now() > deadline {
            return false;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_reader_that_is_not_there_is_not_offered() {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("no-reader"), "").unwrap();
    let mut session = Session::new();
    let ways = [Way::Password, Way::Fingerprint];
    let mut lock = awake(&mut session, there.path(), &ways);
    settle(&mut session, &mut lock);
    assert!(!under_the_first_line(&mut session));
    unlock(&mut session, &mut lock);
}

/// Whether anything is drawn on the first screen under the password's
/// line, which moves up a little as another way's comes under it, to
/// leave room for Caps Lock under that.
fn under_the_first_line(session: &mut Session) -> bool {
    let picture = session.draw();
    rows(&picture, (FIRST_LINE + LINE, HEIGHT - 1))
        .iter()
        .flatten()
        .any(|pixel| *pixel != BACKGROUND)
}

/// Where on the first screen the power buttons are, just inside their top
/// edge, above what they say, and the line just above them: rows, from the
/// top.
const BUTTONS_ROW: i32 = 428;
const ABOVE_BUTTONS_ROW: i32 = 402;

/// The middle of the field, which is higher with the power buttons below.
const FIELD_ABOVE_BUTTONS_ROW: i32 = 282;

/// The stand-in for `omorfos-session`.
fn power_helper() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/power-helper")
}

/// A locked session whose lock screen offers what `offered` says, as
/// `omorfos-session offered` would, steered by what is put in `there`.
fn powered(session: &mut Session, there: &Path, offered: &str) -> Lock {
    powered_with(session, there, offered, None)
}

fn powered_with(
    session: &mut Session,
    there: &Path,
    offered: &str,
    asleep: Option<Arc<AtomicU64>>,
) -> Lock {
    std::fs::write(there.join("offered"), offered).unwrap();
    let (ours, theirs) = UnixStream::pair().unwrap();
    session
        .compositor_mut()
        .insert_client(ours, omorfos::Roles::LOCK)
        .unwrap();
    let config = session.config.path().to_owned();
    let power = Some((power_helper(), vec![there.as_os_str().to_owned()]));
    let user = (helper(), someone(there));
    let mut lock = Lock::new(theirs, (&config, None), user, &[Way::Password], power).unwrap();
    if let Some(asleep) = asleep {
        lock = lock.time_asleep_by(asleep);
    }
    until(session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    // Once its helper asks, and it has heard so: what the field shows is
    // then what it shows as it is typed into, its cursor and all. Every
    // screen is drawn meanwhile, as the lock screen waits for each.
    let prompted = there.join("prompted");
    for _ in 0..5000 {
        lock.turn(Instant::now()).unwrap();
        session.step();
        session.draw_all();
        if prompted.exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(prompted.exists(), "the password's helper never asked");
    settle(session, &mut lock);
    lock
}

/// The middle of each power button on the first screen, from the left. The
/// ring round the one the keyboard is on, a little way out from it, is
/// taken to be part of it.
fn buttons(session: &mut Session) -> Vec<f64> {
    let row = row(session, BUTTONS_ROW);
    let mut runs: Vec<(usize, usize)> = Vec::new();
    let mut start = None;
    for (x, pixel) in row.iter().chain([&BACKGROUND]).enumerate() {
        match (start, *pixel == BACKGROUND) {
            (None, false) => start = Some(x),
            (Some(from), true) => {
                match runs.last_mut() {
                    Some((_, end)) if from - *end <= 2 => *end = x,
                    _ => runs.push((from, x)),
                }
                start = None;
            }
            _ => {}
        }
    }
    let middle = |(from, to): (usize, usize)| f64::from(u32::try_from(from + to).unwrap()) / 2.0;
    runs.into_iter().map(middle).collect()
}

/// Lets the lock screen and the compositor talk until `count` buttons are
/// shown, and returns where. Every screen is drawn meanwhile, as the
/// session is said to be locked only once each has been.
#[track_caller]
fn shown(session: &mut Session, lock: &mut Lock, count: usize) -> Vec<f64> {
    for _ in 0..5000 {
        lock.turn(Instant::now()).unwrap();
        session.step();
        session.draw_all();
        let middles = buttons(session);
        if middles.len() == count {
            return middles;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("never {count} buttons, but {:?}", buttons(session));
}

/// Moves the pointer to `x` across on the row of buttons.
fn point(session: &mut Session, x: f64) {
    let y = f64::from(BUTTONS_ROW);
    session.compositor_mut().input(Input::Motion { x, y }, 0);
}

/// Presses the left button where the pointer is, and lets it go.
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

/// What the stand-in for `omorfos-session` was asked to do, once it has
/// been asked `count` things.
fn asked(session: &mut Session, lock: &mut Lock, there: &Path, count: usize) -> Vec<String> {
    let file = there.join("asked");
    let read = |file: &Path| std::fs::read_to_string(file).unwrap_or_default();
    for _ in 0..5000 {
        lock.turn(Instant::now()).unwrap();
        session.step();
        if read(&file).lines().count() >= count {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    read(&file).lines().map(str::to_owned).collect()
}

#[test]
fn the_power_buttons_offered_are_shown_once_awake_and_sleep_is_done_at_once() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let offered = "can sleep\ncan restart\ncan shut-down\ncan log-out\n";
    let mut lock = powered(&mut session, there.path(), offered);
    // Only the time, until woken; and a click that wakes it presses
    // nothing.
    assert_eq!(buttons(&mut session), Vec::<f64>::new());
    point(&mut session, f64::from(WIDTH / 2));
    click(&mut session);
    let middles = shown(&mut session, &mut lock, 4);
    assert!(!there.path().join("asked").exists());
    point(&mut session, middles[0]);
    // Nor does a press of another button than the pointer's first.
    for pressed in [true, false] {
        let button = 0x111;
        let input = Input::Button { button, pressed };
        session.compositor_mut().input(input, 0);
    }
    settle(&mut session, &mut lock);
    assert!(!there.path().join("asked").exists(), "the right button");
    click(&mut session);
    assert_eq!(
        asked(&mut session, &mut lock, there.path(), 1),
        ["sleep --locked"]
    );
    // Done, and heard to have been.
    settle(&mut session, &mut lock);
    assert!(session.compositor().is_locked(), "and it stays locked");
    assert!(
        !inked(&mut session, ABOVE_BUTTONS_ROW),
        "nothing went wrong"
    );
}

#[test]
fn what_loses_what_is_not_saved_is_asked_about_first_and_may_be_said_no_to() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can shut-down\ncan log-out\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    assert!(!inked(&mut session, ABOVE_BUTTONS_ROW));
    // Asked about: yes, or no.
    point(&mut session, middles[1]);
    click(&mut session);
    settle(&mut session, &mut lock);
    assert!(inked(&mut session, ABOVE_BUTTONS_ROW), "what it loses");
    let asking = shown(&mut session, &mut lock, 2);
    point(&mut session, asking[1]);
    click(&mut session);
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, ABOVE_BUTTONS_ROW), "no");
    // Escape says no too, and a while left alone forgets it was asked.
    point(&mut session, middles[1]);
    click(&mut session);
    settle(&mut session, &mut lock);
    tap(&mut session, key::ESCAPE);
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, ABOVE_BUTTONS_ROW));
    point(&mut session, middles[0]);
    click(&mut session);
    settle(&mut session, &mut lock);
    lock.turn(Instant::now() + Duration::from_secs(31)).unwrap();
    tap(&mut session, key::SHIFT);
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, ABOVE_BUTTONS_ROW));
    assert!(!there.path().join("asked").exists(), "nothing was done");
    // Yes.
    let middles = shown(&mut session, &mut lock, 2);
    point(&mut session, middles[1]);
    click(&mut session);
    settle(&mut session, &mut lock);
    let asking = shown(&mut session, &mut lock, 2);
    point(&mut session, asking[0]);
    click(&mut session);
    assert_eq!(asked(&mut session, &mut lock, there.path(), 1), ["log-out"]);
}

#[test]
fn what_could_not_be_done_says_why_and_a_press_meanwhile_does_nothing() {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("refuse"), "").unwrap();
    std::fs::write(there.path().join("hold"), "").unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can sleep\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 1);
    point(&mut session, middles[0]);
    click(&mut session);
    assert_eq!(asked(&mut session, &mut lock, there.path(), 1).len(), 1);
    // Only the time is shown since, as the machine is to be woken to.
    // Still being done: woken and pressed again, it is not asked again.
    eventually(&mut session, &mut lock, |session| {
        buttons(session).is_empty()
    });
    click(&mut session);
    shown(&mut session, &mut lock, 1);
    click(&mut session);
    settle(&mut session, &mut lock);
    assert_eq!(buttons(&mut session).len(), 1, "nor does it hide again");
    // Why it did not happen is shown though only the time was by then.
    tap(&mut session, key::ESCAPE);
    eventually(&mut session, &mut lock, |session| {
        buttons(session).is_empty()
    });
    std::fs::remove_file(there.path().join("hold")).unwrap();
    let said = (0..5000).any(|_| {
        lock.turn(Instant::now()).unwrap();
        session.step();
        std::thread::sleep(Duration::from_millis(1));
        inked(&mut session, ABOVE_BUTTONS_ROW)
    });
    assert!(said, "why it did not happen");
    assert_eq!(
        asked(&mut session, &mut lock, there.path(), 2),
        ["sleep --locked"]
    );
}

#[test]
fn who_keeps_the_machine_from_turning_off_is_said() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let offered = "can sleep\nheld shut-down Firefox: Downloading\n";
    let mut lock = powered(&mut session, there.path(), offered);
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 1);
    settle(&mut session, &mut lock);
    assert!(inked(&mut session, ABOVE_BUTTONS_ROW));
}

#[test]
fn who_keeps_the_machine_awake_is_said_though_no_button_is_offered() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let offered = "held shut-down Firefox: Downloading\n";
    let mut lock = powered(&mut session, there.path(), offered);
    tap(&mut session, key::SHIFT);
    // Said under the field and the room for its lines, apart from it.
    eventually(&mut session, &mut lock, |session| {
        let runs = inked_runs(&session.draw());
        let last = runs.windows(2).last();
        last.is_some_and(|pair| pair[1].0 - pair[0].1 > 2 * LINE)
    });
}

/// The runs of rows on the first screen with anything drawn in them: the
/// first of each, and the first after it with nothing.
fn inked_runs(picture: &Picture) -> Vec<(i32, i32)> {
    let inked = |y: &i32| (0..WIDTH).any(|x| picture.at(x, *y) != BACKGROUND);
    let mut runs = Vec::new();
    let mut y = 0;
    while let Some(start) = (y..HEIGHT).find(inked) {
        y = (start..HEIGHT).find(|y| !inked(y)).unwrap_or(HEIGHT);
        runs.push((start, y));
    }
    runs
}

#[test]
fn a_button_under_the_pointer_looks_so_on_each_screen() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let _second = session.add_output((800, 600));
    let mut lock = powered(&mut session, there.path(), "can sleep\ncan restart\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    point(&mut session, 4.0);
    settle(&mut session, &mut lock);
    let away = row(&mut session, BUTTONS_ROW);
    point(&mut session, middles[0]);
    settle(&mut session, &mut lock);
    assert_ne!(row(&mut session, BUTTONS_ROW), away, "under the pointer");
    point(&mut session, middles[0] + 4.0);
    settle(&mut session, &mut lock);
    // Onto the next screen, and off this one.
    let x = f64::from(WIDTH) + 10.0;
    session
        .compositor_mut()
        .input(Input::Motion { x, y: 10.0 }, 0);
    settle(&mut session, &mut lock);
    assert_eq!(
        row(&mut session, BUTTONS_ROW),
        away,
        "and not once it has gone"
    );
}

/// Presses Tab with Shift held.
fn back_tab(session: &mut Session) {
    let shift = |session: &mut Session, pressed| {
        session.compositor_mut().input(
            Input::Key {
                code: key::SHIFT,
                pressed,
            },
            0,
        );
    };
    shift(session, true);
    tap(session, key::TAB);
    shift(session, false);
}

#[test]
fn the_buttons_are_reached_with_tab_and_pressed_with_enter() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can sleep\ncan restart\n");
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 2);
    settle(&mut session, &mut lock);
    let field = row(&mut session, FIELD_ABOVE_BUTTONS_ROW);
    let nowhere = row(&mut session, BUTTONS_ROW);
    let tabbed = |session: &mut Session, lock: &mut Lock, back: bool| {
        if back {
            back_tab(session);
        } else {
            tap(session, key::TAB);
        }
        settle(session, lock);
        row(session, BUTTONS_ROW)
    };
    // The eye at the end of the field comes first, as it is drawn.
    let on_eye = tabbed(&mut session, &mut lock, false);
    assert_eq!(on_eye, nowhere, "on the eye, not on a button yet");
    assert_ne!(
        row(&mut session, FIELD_ABOVE_BUTTONS_ROW),
        field,
        "and off the field"
    );
    // It is ringed while the keyboard is on it, and no longer once it has
    // gone on: the field looks the same both times, not typed into.
    let end_of_field = |session: &mut Session| {
        let (top, bottom) = (FIELD_ABOVE_BUTTONS_ROW - 18, FIELD_ABOVE_BUTTONS_ROW + 18);
        part(session, (444, top), (480, bottom))
    };
    let ringed = end_of_field(&mut session);
    let on_sleep = tabbed(&mut session, &mut lock, false);
    assert_ne!(on_sleep, nowhere, "on Sleep");
    assert!(end_of_field(&mut session) != ringed, "the eye was ringed");
    let on_restart = tabbed(&mut session, &mut lock, false);
    assert_ne!(on_restart, on_sleep, "on Restart");
    assert_eq!(tabbed(&mut session, &mut lock, false), nowhere, "round");
    assert_eq!(
        row(&mut session, FIELD_ABOVE_BUTTONS_ROW),
        field,
        "to the field"
    );
    assert_eq!(tabbed(&mut session, &mut lock, true), on_restart, "back");
    assert_eq!(tabbed(&mut session, &mut lock, true), on_sleep);
    tap(&mut session, key::A);
    settle(&mut session, &mut lock);
    assert_eq!(
        row(&mut session, BUTTONS_ROW),
        nowhere,
        "typing goes back to the field"
    );
    tabbed(&mut session, &mut lock, false);
    assert_eq!(tabbed(&mut session, &mut lock, false), on_sleep);
    tap(&mut session, key::RETURN);
    assert_eq!(
        asked(&mut session, &mut lock, there.path(), 1),
        ["sleep --locked"]
    );
    // Done at once; and only the time is shown, for whoever wakes the
    // machine, who finds the keyboard in an empty field.
    eventually(&mut session, &mut lock, |session| {
        buttons(session).is_empty()
    });
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 2);
    settle(&mut session, &mut lock);
    assert_eq!(row(&mut session, BUTTONS_ROW), nowhere, "in the field");
    assert_eq!(row(&mut session, FIELD_ABOVE_BUTTONS_ROW), field, "empty");
}

#[test]
fn asked_from_the_keyboard_whether_to_go_ahead_enter_says_no_until_moved_to_yes() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can sleep\ncan log-out\n");
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 2);
    // Past the eye and Sleep.
    for _ in 0..3 {
        tap(&mut session, key::TAB);
    }
    settle(&mut session, &mut lock);
    let on_log_out = row(&mut session, BUTTONS_ROW);
    // Enter on Cancel, and Escape, say no, and leave the keyboard on what
    // was asked about.
    for no in [key::RETURN, key::ESCAPE] {
        tap(&mut session, key::RETURN);
        settle(&mut session, &mut lock);
        assert!(inked(&mut session, ABOVE_BUTTONS_ROW), "asked");
        tap(&mut session, no);
        settle(&mut session, &mut lock);
        assert!(!inked(&mut session, ABOVE_BUTTONS_ROW), "said no");
        assert_eq!(row(&mut session, BUTTONS_ROW), on_log_out);
    }
    assert!(!there.path().join("asked").exists(), "nothing was done");
    tap(&mut session, key::RETURN);
    settle(&mut session, &mut lock);
    back_tab(&mut session);
    tap(&mut session, key::RETURN);
    assert_eq!(asked(&mut session, &mut lock, there.path(), 1), ["log-out"]);
}

/// Presses `code` down, or lets it go.
fn key_down(session: &mut Session, code: Keycode, pressed: bool) {
    session
        .compositor_mut()
        .input(Input::Key { code, pressed }, 0);
}

/// Lets the lock screen and the compositor talk as [`settle`] does, with
/// the lock screen's clock at `at` throughout.
fn settle_at(session: &mut Session, lock: &mut Lock, at: Instant) {
    for _ in 0..20 {
        lock.turn(at).unwrap();
        session.step();
    }
}

/// Presses Enter until the lock screen has unlocked: once its helper is
/// asking, it is handed what is in the field.
#[track_caller]
fn entered(session: &mut Session, lock: &mut Lock) {
    for _ in 0..500 {
        tap(session, key::RETURN);
        if settle(session, lock) {
            return;
        }
    }
    unreachable!("the session was never unlocked");
}

#[test]
fn backspace_held_takes_out_one_character_after_another_as_keys_repeat() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    typed(
        &mut session,
        &[key::A, key::T, key::X, key::X, key::X, key::X],
    );
    settle(&mut session, &mut lock);
    // Held: once at once, again 400 ms later, and then thirty times a
    // second, as the compositor says keys repeat; and no more once let go.
    let start = Instant::now();
    let at = |millis| start + Duration::from_millis(millis);
    key_down(&mut session, key::BACKSPACE, true);
    settle_at(&mut session, &mut lock, start);
    // Due again by then; the clock may be due to change first.
    assert!(
        lock.deadline().is_some_and(|due| due <= at(400)),
        "due again"
    );
    settle_at(&mut session, &mut lock, at(400));
    settle_at(&mut session, &mut lock, at(434));
    key_down(&mut session, key::BACKSPACE, false);
    settle_at(&mut session, &mut lock, at(434));
    settle_at(&mut session, &mut lock, at(1000));
    entered(&mut session, &mut lock);
    assert!(!session.compositor().is_locked(), "with what was left: atx");
}

#[test]
fn a_key_held_stops_repeating_as_the_keyboard_goes_to_another_screen() {
    // Its letting go is told to nobody then, and it would repeat for ever.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    session.add_output((WIDTH, HEIGHT));
    point_at(&mut session, (20.0, 20.0));
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    typed(&mut session, &[key::A, key::T, key::X, key::X]);
    settle(&mut session, &mut lock);
    let start = Instant::now();
    let at = |millis| start + Duration::from_millis(millis);
    key_down(&mut session, key::BACKSPACE, true);
    settle_at(&mut session, &mut lock, start);
    // The pointer goes to the second screen, and the keyboard with it.
    point_at(&mut session, (f64::from(WIDTH) + 20.0, 20.0));
    settle_at(&mut session, &mut lock, start);
    settle_at(&mut session, &mut lock, at(400));
    settle_at(&mut session, &mut lock, at(434));
    key_down(&mut session, key::BACKSPACE, false);
    settle_at(&mut session, &mut lock, at(1000));
    // Enter, now and then until the helper asks, with both screens drawn:
    // what was left is the password, atx.
    let mut turns = 0;
    eventually(&mut session, &mut lock, |session| {
        session.draw_all();
        turns += 1;
        if turns % 50 == 0 {
            tap(session, key::RETURN);
        }
        !session.compositor().is_locked()
    });
}

#[test]
fn ctrl_and_a_chooses_all_that_is_typed_to_type_over_or_take_out_and_super_and_a_does_not() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    // Once the helper asks, the field has a line where the next character
    // goes, at its start.
    let (start, plain) = (169, 200);
    let caret = |session: &mut Session| {
        let row = field(session);
        row[start] != row[plain]
    };
    for _ in 0..500 {
        settle(&mut session, &mut lock);
        if caret(&mut session) {
            break;
        }
    }
    assert!(caret(&mut session), "a line at the start");
    let chosen = |session: &mut Session, lock: &mut Lock, held: Keycode| {
        key_down(session, held, true);
        tap(session, key::A);
        key_down(session, held, false);
        settle(session, lock);
    };
    // Taken out at once.
    typed(&mut session, &[key::X, key::X]);
    settle(&mut session, &mut lock);
    let two = field(&mut session);
    // Ctrl, as in every program; Super is the desktop's (ADR 125).
    chosen(&mut session, &mut lock, key::SUPER);
    assert_eq!(field(&mut session), two, "not with Super");
    chosen(&mut session, &mut lock, key::CONTROL);
    assert_ne!(field(&mut session), two, "marked as chosen");
    tap(&mut session, key::BACKSPACE);
    settle(&mut session, &mut lock);
    assert!(caret(&mut session), "empty again, the line at the start");
    // Typed over.
    typed(&mut session, &[key::Q]);
    chosen(&mut session, &mut lock, key::CONTROL);
    typed(&mut session, &[key::A, key::T, key::X]);
    entered(&mut session, &mut lock);
    assert!(!session.compositor().is_locked(), "with atx alone");
}

#[test]
fn the_cursor_blinks_from_the_last_key_unless_nothing_is_to_move() {
    // The tests' sessions keep still unless a part says otherwise, as the
    // box does here.
    let moving = ("theme.css", "lock > dialog { transition: 120ms; }\n");
    for (files, blinks) in [(&[moving][..], true), (&[], false)] {
        let there = tempfile::TempDir::new().unwrap();
        let mut session = Session::with_config(files);
        let mut lock = awake(&mut session, there.path(), &[Way::Password]);
        for shown in 1..30 {
            session.send_frames(Duration::from_millis(shown * 16));
            settle(&mut session, &mut lock);
        }
        // Once the helper asks, a line where the next character goes, at
        // the start of the field.
        let (start, plain) = (169, 200);
        let caret = |session: &mut Session| {
            let row = field(session);
            row[start] != row[plain]
        };
        for _ in 0..500 {
            settle(&mut session, &mut lock);
            if caret(&mut session) {
                break;
            }
        }
        tap(&mut session, key::SHIFT);
        let pressed = Instant::now();
        settle_at(&mut session, &mut lock, pressed);
        assert!(caret(&mut session), "shown as a key goes down");
        settle_at(
            &mut session,
            &mut lock,
            pressed + Duration::from_millis(700),
        );
        assert_eq!(caret(&mut session), !blinks, "{files:?}");
        settle_at(
            &mut session,
            &mut lock,
            pressed + Duration::from_millis(1100),
        );
        assert!(caret(&mut session), "{files:?}");
        // Blinking from the key, not from when the lock screen started,
        // which by then is long enough ago for it to have stopped.
        let late = pressed + Duration::from_millis(9700);
        settle_at(&mut session, &mut lock, late);
        assert_eq!(caret(&mut session), !blinks, "{files:?}");
    }
}

#[test]
fn a_power_button_pressed_acts_as_it_is_let_go_and_not_if_let_go_off_it() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let offered = "can sleep\ncan restart\ncan shut-down\ncan log-out\n";
    let mut lock = powered(&mut session, there.path(), offered);
    point(&mut session, f64::from(WIDTH / 2));
    click(&mut session);
    let middles = shown(&mut session, &mut lock, 4);
    let held = |session: &mut Session, pressed| {
        let input = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(input, 0);
    };
    // Down on Sleep, slid onto Restart and let go: nothing.
    point(&mut session, middles[0]);
    settle(&mut session, &mut lock);
    held(&mut session, true);
    settle(&mut session, &mut lock);
    point(&mut session, middles[1]);
    settle(&mut session, &mut lock);
    held(&mut session, false);
    settle(&mut session, &mut lock);
    assert!(!there.path().join("asked").exists(), "let go off it");
    assert!(
        !inked(&mut session, ABOVE_BUTTONS_ROW),
        "nor Restart asked about"
    );
    // Pressed and let go on Sleep, it is done.
    point(&mut session, middles[0]);
    click(&mut session);
    assert_eq!(
        asked(&mut session, &mut lock, there.path(), 1),
        ["sleep --locked"]
    );
}

/// The minute the held clock reads, which the test below sets.
static MINUTE: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);

/// A clock held at nine and the minute in [`MINUTE`], which says it reads
/// differently soon, by the clock on the wall.
fn held_clock() -> (String, Duration) {
    let minute = MINUTE.load(Ordering::Relaxed);
    (format!("09:{minute:02}"), Duration::from_millis(40))
}

/// Everything the first screen shows.
fn picture(session: &mut Session) -> Vec<Vec<u32>> {
    (0..HEIGHT).map(|y| row(session, y)).collect()
}

#[test]
fn the_time_is_read_again_by_the_clock_on_the_wall_though_no_time_passed_for_the_lock_screen() {
    // As after the machine slept: what the lock screen waits for by how
    // long has passed has not come, but the clock on the wall has.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.reading_the_time_by(held_clock);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    let held = Instant::now();
    settle_at(&mut session, &mut lock, held);
    let nine = picture(&mut session);

    MINUTE.store(1, Ordering::Relaxed);
    std::thread::sleep(Duration::from_millis(100));
    settle_at(&mut session, &mut lock, held);
    assert_ne!(picture(&mut session), nine, "09:01 is drawn");
}

/// The rows the time takes while it is all there is: in the middle of the
/// first screen, twice as tall as it is drawn.
const TIME_ROWS: std::ops::Range<i32> = 176..304;

#[test]
fn a_machine_that_slept_wakes_to_only_the_time_and_takes_nothing_waiting_behind_the_sleep() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    // Once the helper asks, the field has a line where the next character
    // goes, at its start: Enter now would hand it what is typed.
    let (start, plain) = (169, 200);
    let caret = |session: &mut Session| {
        let row = field(session);
        row[start] != row[plain]
    };
    for _ in 0..500 {
        settle(&mut session, &mut lock);
        if caret(&mut session) {
            break;
        }
    }
    assert!(caret(&mut session), "the helper asks");
    assert!(inked(&mut session, FIELD_ROW), "the field, empty");
    let empty = field(&mut session);
    typed(&mut session, &[key::A]);
    settle(&mut session, &mut lock);
    let half = field(&mut session);
    assert!(inked(&mut session, FIELD_ROW), "the field");
    assert_ne!(half, empty, "what is typed");
    // The two clocks read a moment apart differ by a few milliseconds at
    // most, awake: no sleep.
    slept.store(7005, Ordering::Relaxed);
    settle(&mut session, &mut lock);
    assert!(inked(&mut session, FIELD_ROW), "the field, still");
    assert_eq!(field(&mut session), half, "what is typed, still");
    // The lid shut on what was typed, Enter with it, and opened by whoever
    // it was; a click waits behind the sleep as well. All are there to be
    // read at the lock screen's first turn after.
    slept.store(8999, Ordering::Relaxed);
    tap(&mut session, key::RETURN);
    let input = |session: &mut Session, input| session.compositor_mut().input(input, 0);
    input(&mut session, Input::Motion { x: 20.0, y: 20.0 });
    for pressed in [true, false] {
        let button = 0x110;
        input(&mut session, Input::Button { button, pressed });
    }
    session.step();
    lock.turn(Instant::now()).unwrap();
    session.step();
    let bands = bands(&mut session);
    assert_eq!(bands.len(), 1, "only the time: {bands:?}");
    assert!(
        TIME_ROWS.contains(&bands[0].0) && TIME_ROWS.contains(&(bands[0].1 - 1)),
        "where the time is: {bands:?}"
    );
    assert!(!inked(&mut session, NAME_ROW), "nobody to unlock");
    assert!(!inked(&mut session, FIELD_ROW), "no field");
    // Woken, the field is empty, and the password unlocks at its first
    // try: the helper was handed nothing, so no wrong try was heard.
    tap(&mut session, key::SHIFT);
    for _ in 0..500 {
        settle(&mut session, &mut lock);
        if caret(&mut session) {
            break;
        }
    }
    assert!(caret(&mut session), "the restarted helper asks");
    assert!(inked(&mut session, FIELD_ROW), "the field again");
    assert_eq!(field(&mut session), empty, "nothing typed is left");
    typed(&mut session, &[key::A, key::T, key::X, key::RETURN]);
    until(&mut session, &mut lock, |session| {
        !session.compositor().is_locked()
    });
    assert!(!session.compositor().is_locked(), "unlocked at first try");
    assert!(
        !there.path().join("wrong").exists(),
        "the helper was handed what was typed before the sleep"
    );
}

#[test]
fn a_password_handed_to_pam_before_a_sleep_does_not_unlock_after_it() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    let (start, plain) = (169, 200);
    let caret = |session: &mut Session| {
        let row = field(session);
        row[start] != row[plain]
    };
    for _ in 0..500 {
        settle(&mut session, &mut lock);
        if caret(&mut session) {
            break;
        }
    }
    assert!(caret(&mut session), "the helper asks");
    // Hold the helper while PAM checks so SUCCESS cannot arrive in the
    // same turn as Enter; once it is checking, release it so SUCCESS
    // queues in the channel, then the machine sleeps before the next turn.
    std::fs::write(there.path().join("hold"), "").unwrap();
    typed(&mut session, &[key::A, key::T, key::X, key::RETURN]);
    session.step();
    assert!(
        !lock.turn(Instant::now()).unwrap(),
        "helper is still checking"
    );
    for _ in 0..5000 {
        if there.path().join("checking").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        there.path().join("checking").exists(),
        "helper received password"
    );
    std::fs::remove_file(there.path().join("hold")).unwrap();
    for _ in 0..5000 {
        if there.path().join("answered").exists() {
            break;
        }
        std::thread::sleep(Duration::from_millis(2));
    }
    assert!(
        there.path().join("answered").exists(),
        "helper wrote SUCCESS before sleep"
    );
    // A moment for the reader to take SUCCESS in, as it usually has by
    // then; where it has not, the answer goes to the channel the sleep
    // throws away, and the test shows less, never wrongly.
    std::thread::sleep(Duration::from_millis(10));
    slept.store(8000, Ordering::Relaxed);
    for _ in 0..20 {
        assert!(
            !settle(&mut session, &mut lock),
            "pre-sleep answer unlocked"
        );
    }
    assert!(session.compositor().is_locked(), "still locked after sleep");
    assert!(!inked(&mut session, FIELD_ROW), "back to only the time");
    // Waking and entering the password into the fresh helper unlocks.
    tap(&mut session, key::SHIFT);
    for _ in 0..500 {
        settle(&mut session, &mut lock);
        if caret(&mut session) {
            break;
        }
    }
    assert!(caret(&mut session), "fresh helper asks");
    typed(&mut session, &[key::A, key::T, key::X, key::RETURN]);
    until(&mut session, &mut lock, |session| {
        !session.compositor().is_locked()
    });
    assert!(!session.compositor().is_locked(), "unlocked after wake");
}

#[test]
fn a_password_checked_as_the_machine_slept_is_no_wrong_try_for_a_helper_that_fails_after() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    // The clock's text held, so that the next thing the lock screen waits
    // for is asking the helper again.
    let lock = lock.reading_the_time_by(|| ("09:00".to_owned(), Duration::from_secs(60)));
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    wait_caret(&mut session, &mut lock);
    // Handed to PAM, which is still checking as the machine sleeps.
    std::fs::write(there.path().join("hold"), "").unwrap();
    typed(&mut session, &[key::A, key::T, key::X, key::RETURN]);
    for _ in 0..500 {
        settle(&mut session, &mut lock);
        if there.path().join("checking").exists() {
            break;
        }
    }
    assert!(there.path().join("checking").exists(), "PAM checks");
    // Woken, the helper asked again fails before it asks, as one for an
    // account locked out does.
    std::fs::write(there.path().join("locked-out"), "").unwrap();
    slept.store(8000, Ordering::Relaxed);
    // The lock screen's clock held still, so that the second it waits
    // before asking a helper that failed again cannot pass under load.
    let now = Instant::now();
    let step_at = |session: &mut Session, lock: &mut Lock| {
        lock.turn(now).unwrap();
        session.step();
        session.draw();
    };
    let mut failed = false;
    for _ in 0..5000 {
        step_at(&mut session, &mut lock);
        // Heard to have failed: asked again a second after, not at once.
        if lock.deadline() == Some(now + Duration::from_secs(1)) {
            failed = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(failed, "asked again, and failed before asking");
    for shown in 1..20 {
        session.send_frames(Duration::from_millis(shown * 16));
        step_at(&mut session, &mut lock);
    }
    assert!(
        !inked(&mut session, FIELD_ROW),
        "a try nobody made after the sleep brought the field back"
    );
    let starts = std::fs::read_to_string(there.path().join("starts")).unwrap();
    assert_eq!(
        starts.lines().count(),
        1,
        "asked again at once, as after a wrong try"
    );
}

/// Low 32 bits of a monotonic millisecond timestamp, matching Wayland's
/// `u32` input event stamps.
fn low32(ms: u64) -> u32 {
    let [a, b, c, d, ..] = ms.to_le_bytes();
    u32::from_le_bytes([a, b, c, d])
}

/// Waits until the password helper is asking (the caret shows in the field).
#[track_caller]
fn wait_caret(session: &mut Session, lock: &mut Lock) {
    let (start, plain) = (169, 200);
    let caret = |session: &mut Session| {
        let row = field(session);
        row[start] != row[plain]
    };
    for _ in 0..500 {
        settle(session, lock);
        if caret(session) {
            return;
        }
    }
    unreachable!("the helper never asked");
}

#[test]
fn keys_and_buttons_stamped_before_a_sleep_are_dropped_by_the_compositor() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    session.compositor_mut().time_asleep_by(Arc::clone(&slept));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    wait_caret(&mut session, &mut lock);

    let send_key = |session: &mut Session, code: Keycode, time: u32| {
        for pressed in [true, false] {
            session
                .compositor_mut()
                .input(Input::Key { code, pressed }, time);
        }
    };
    let send_button = |session: &mut Session, time: u32| {
        session
            .compositor_mut()
            .input(Input::Motion { x: 20.0, y: 20.0 }, time);
        for pressed in [true, false] {
            session.compositor_mut().input(
                Input::Button {
                    button: 0x110,
                    pressed,
                },
                time,
            );
        }
    };

    // Case 1: sleep noticed on a turn, then pre-sleep keys and a pre-sleep
    // pointer click arrive in a later turn (after the lock screen's own
    // detection turn has already ended).
    let before = low32(omorfos_config::monotonic_ms().saturating_sub(50));
    slept.store(8000, Ordering::Relaxed);
    session.step();
    lock.turn(Instant::now()).unwrap();
    session.step();
    for code in [key::SHIFT, key::A, key::T, key::X, key::RETURN] {
        send_key(&mut session, code, before);
    }
    send_button(&mut session, before);
    settle(&mut session, &mut lock);
    assert!(session.compositor().is_locked(), "pre-sleep keys dropped");
    assert!(!there.path().join("wrong").exists(), "nothing tried");
    assert!(!inked(&mut session, FIELD_ROW), "still resting");

    // Case 2: a second sleep whose pre-sleep key arrives inside guarded_key
    // before any separate session.step() runs check_sleep(), and a third
    // sleep whose pre-sleep button arrives first inside Placed::Button.
    let before2 = low32(omorfos_config::monotonic_ms().saturating_sub(50));
    slept.store(9000, Ordering::Relaxed);
    send_key(&mut session, key::SHIFT, before2);
    settle(&mut session, &mut lock);
    assert!(
        !inked(&mut session, FIELD_ROW),
        "key dropped inside input path"
    );
    let before3 = low32(omorfos_config::monotonic_ms().saturating_sub(50));
    slept.store(10_000, Ordering::Relaxed);
    send_button(&mut session, before3);
    settle(&mut session, &mut lock);
    assert!(
        !inked(&mut session, FIELD_ROW),
        "button dropped inside input path"
    );

    // Case 3: a pre-sleep press with no matching release (e.g. USB reset or
    // second device) does not swallow a subsequent post-sleep press+release
    // of the same key or button (a swallowed Shift release would leave Shift
    // stuck and turn "atx" into "ATX").
    session.compositor_mut().input(
        Input::Key {
            code: key::SHIFT,
            pressed: true,
        },
        before3,
    );
    session.compositor_mut().input(
        Input::Button {
            button: 0x110,
            pressed: true,
        },
        before3,
    );
    settle(&mut session, &mut lock);
    assert!(
        !inked(&mut session, FIELD_ROW),
        "stale pre-sleep presses dropped"
    );
    let after = low32(omorfos_config::monotonic_ms().saturating_add(50));
    send_button(&mut session, after);
    send_key(&mut session, key::SHIFT, after);
    wait_caret(&mut session, &mut lock);
    let after_keys = low32(omorfos_config::monotonic_ms().saturating_add(100));
    for code in [key::A, key::T, key::X, key::RETURN] {
        send_key(&mut session, code, after_keys);
    }
    until(&mut session, &mut lock, |session| {
        !session.compositor().is_locked()
    });
    assert!(
        !session.compositor().is_locked(),
        "unlocked by post-sleep keys"
    );
}

#[test]
fn a_pre_sleep_dropped_input_does_not_leak_or_corrupt_state_after_unlock() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (WIDTH, HEIGHT), RED);
    let slept = Arc::new(AtomicU64::new(7000));
    session.compositor_mut().time_asleep_by(Arc::clone(&slept));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);

    let before = low32(omorfos_config::monotonic_ms().saturating_sub(50));
    slept.store(8000, Ordering::Relaxed);
    session.step();
    lock.turn(Instant::now()).unwrap();
    session.step();
    // Pre-sleep presses dropped while locked: unmatched Shift, Q, and button
    // (no release yet), plus paired CapsLock (must not toggle XKB LED/lock).
    let press_key = |session: &mut Session, code: Keycode, pressed: bool, time: u32| {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, time);
    };
    press_key(&mut session, key::SHIFT, true, before);
    press_key(&mut session, key::Q, true, before);
    press_key(&mut session, key::CAPS_LOCK, true, before);
    press_key(&mut session, key::CAPS_LOCK, false, before);
    session.compositor_mut().input(
        Input::Button {
            button: 0x110,
            pressed: true,
        },
        before,
    );
    // Unlock with post-sleep keys (none of SHIFT, Q, or 0x110): if pre-sleep
    // SHIFT or CAPS_LOCK mutated XKB, "atx" would arrive uppercase and fail.
    let after = low32(omorfos_config::monotonic_ms().saturating_add(50));
    press_key(&mut session, key::SPACE, true, after);
    press_key(&mut session, key::SPACE, false, after);
    wait_caret(&mut session, &mut lock);
    let after_keys = low32(omorfos_config::monotonic_ms().saturating_add(100));
    for code in [key::A, key::T, key::X, key::RETURN] {
        press_key(&mut session, code, true, after_keys);
        press_key(&mut session, code, false, after_keys);
    }
    until(&mut session, &mut lock, |session| {
        !session.compositor().is_locked()
    });
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    // Releasing the pre-sleep button after unlock must not leak to the app.
    session
        .compositor_mut()
        .input(Input::Motion { x: 100.0, y: 100.0 }, after_keys);
    session.compositor_mut().input(
        Input::Button {
            button: 0x110,
            pressed: false,
        },
        after_keys,
    );
    session.step();
    session.roundtrip(&mut app);
    let leaked = app
        .take_events()
        .into_iter()
        .any(|event| matches!(event, crate::common::Event::PointerButton { .. }));
    assert!(!leaked, "unmatched pre-sleep button release reached client");
    // Advancing only 600 ms (past the 500 ms hold, far below the 5 s stuck-key
    // bound) must restore the keyboard immediately with no stuck modifiers,
    // and fresh Q, SHIFT+Q, and A must reach the app with clean releases.
    session.advance(Duration::from_millis(600));
    session.step();
    session.roundtrip(&mut app);
    app.state.chords.clear();
    press_key(&mut session, key::Q, true, after_keys);
    press_key(&mut session, key::Q, false, after_keys);
    press_key(&mut session, key::SHIFT, true, after_keys);
    press_key(&mut session, key::Q, true, after_keys);
    press_key(&mut session, key::Q, false, after_keys);
    press_key(&mut session, key::SHIFT, false, after_keys);
    press_key(&mut session, key::A, true, after_keys);
    press_key(&mut session, key::A, false, after_keys);
    session.step();
    session.roundtrip(&mut app);
    let q_evdev = key::Q.raw() - 8;
    let a_evdev = key::A.raw() - 8;
    let chords = &app.state.chords;
    assert!(
        chords.contains(&(q_evdev, true, 0)) && chords.contains(&(q_evdev, false, 0)),
        "unshifted Q press and release reached app with no stuck shift: {chords:?}"
    );
    assert!(
        chords
            .iter()
            .any(|&(code, pressed, mods)| code == q_evdev && pressed && mods != 0),
        "post-unlock Shift modifier sent with Q: {chords:?}"
    );
    assert!(
        chords.contains(&(a_evdev, true, 0)),
        "post-unlock Shift release cleared modifier before A: {chords:?}"
    );
}

#[test]
fn a_key_and_a_button_pressed_on_two_devices_before_a_sleep_have_both_their_releases_held_back() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut app = session.connect();
    session.open(&mut app, "app", (WIDTH, HEIGHT), RED);
    let slept = Arc::new(AtomicU64::new(7000));
    session.compositor_mut().time_asleep_by(Arc::clone(&slept));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);

    let before = low32(omorfos_config::monotonic_ms().saturating_sub(50));
    slept.store(8000, Ordering::Relaxed);
    session.step();
    lock.turn(Instant::now()).unwrap();
    session.step();
    let key = |session: &mut Session, code: Keycode, pressed: bool, time: u32| {
        session
            .compositor_mut()
            .input(Input::Key { code, pressed }, time);
    };
    let button = |session: &mut Session, pressed: bool, time: u32| {
        let button = Input::Button {
            button: 0x110,
            pressed,
        };
        session.compositor_mut().input(button, time);
    };
    // Two keyboards with Q held, and two mice with the left button held,
    // as the machine went to sleep: the compositor does not tell devices
    // apart, so it sees each pressed twice.
    for _ in 0..2 {
        key(&mut session, key::Q, true, before);
        button(&mut session, true, before);
    }
    let after = low32(omorfos_config::monotonic_ms().saturating_add(50));
    key(&mut session, key::SPACE, true, after);
    key(&mut session, key::SPACE, false, after);
    wait_caret(&mut session, &mut lock);
    for code in [key::A, key::T, key::X, key::RETURN] {
        key(&mut session, code, true, after);
        key(&mut session, code, false, after);
    }
    until(&mut session, &mut lock, |session| {
        !session.compositor().is_locked()
    });
    session.step();
    session.roundtrip(&mut app);
    // Past the half second an unlock holds the keyboard back for, so that
    // a release let through would reach the window.
    session.advance(Duration::from_millis(600));
    session.step();
    session.roundtrip(&mut app);
    app.take_events();
    app.state.chords.clear();

    // Each device lets go, one after the other.
    session
        .compositor_mut()
        .input(Input::Motion { x: 100.0, y: 100.0 }, after);
    for _ in 0..2 {
        key(&mut session, key::Q, false, after);
        button(&mut session, false, after);
    }
    session.step();
    session.roundtrip(&mut app);
    let clicked = app
        .take_events()
        .into_iter()
        .any(|event| matches!(event, crate::common::Event::PointerButton { .. }));
    assert!(
        !clicked,
        "a release of a button pressed before the sleep reached the window"
    );
    let q = key::Q.raw() - 8;
    let chords = &app.state.chords;
    assert!(
        !chords.iter().any(|&(code, ..)| code == q),
        "a release of a key pressed before the sleep reached the window: {chords:?}"
    );
}

#[test]
fn resting_clears_a_power_button_chosen_in_the_same_batch() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can sleep\ncan log-out\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    point(&mut session, middles[0]);
    session.compositor_mut().input(
        Input::Button {
            button: 0x110,
            pressed: true,
        },
        0,
    );
    settle(&mut session, &mut lock);
    // Releasing the button queues `chosen = Some(Sleep)`, and Escape in the
    // same batch calls `rest(false)`: the rest must clear `chosen` so
    // `omorfos-session` is never invoked.
    session.compositor_mut().input(
        Input::Button {
            button: 0x110,
            pressed: false,
        },
        0,
    );
    tap(&mut session, key::ESCAPE);
    session.step();
    settle(&mut session, &mut lock);
    assert!(!inked(&mut session, BUTTONS_ROW), "resting");
    assert!(
        !there.path().join("asked").exists(),
        "rest did not clear chosen power action"
    );
}

#[test]
fn waking_from_sleep_with_transitions_shows_only_the_time_on_the_first_frame() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session =
        Session::with_config(&[("theme.css", "lock > dialog { transition: 120ms; }\n")]);
    let slept = Arc::new(AtomicU64::new(7000));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    for shown in 1..30 {
        session.send_frames(Duration::from_millis(shown * 16));
        settle(&mut session, &mut lock);
    }
    assert!(inked(&mut session, FIELD_ROW), "field fully in view");
    typed(&mut session, &[key::A]);
    settle(&mut session, &mut lock);

    // After a sleep, the very first frame shows only the time, with no
    // fade-out of the name or field.
    slept.store(8000, Ordering::Relaxed);
    lock.turn(Instant::now()).unwrap();
    session.step();
    let bands = bands(&mut session);
    assert_eq!(bands.len(), 1, "only the time on first frame: {bands:?}");
    assert!(!inked(&mut session, NAME_ROW), "no fading name");
    assert!(!inked(&mut session, FIELD_ROW), "no fading field");
}

#[test]
fn a_power_button_held_as_the_machine_slept_and_let_go_behind_the_sleep_presses_nothing() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    let mut lock = powered_with(
        &mut session,
        there.path(),
        "can sleep\ncan log-out\n",
        Some(Arc::clone(&slept)),
    );
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    // The pointer's button down on Sleep, which is pressed as it is let go
    // there; let go only behind the sleep.
    point(&mut session, middles[0]);
    let button = |session: &mut Session, pressed| {
        let button = 0x110;
        let pressed = Input::Button { button, pressed };
        session.compositor_mut().input(pressed, 0);
    };
    button(&mut session, true);
    settle(&mut session, &mut lock);
    slept.store(8000, Ordering::Relaxed);
    button(&mut session, false);
    session.step();
    lock.turn(Instant::now()).unwrap();
    session.step();
    assert!(!inked(&mut session, BUTTONS_ROW), "only the time");
    // Woken, Log Out, asked about, and said yes to, is the first thing
    // `omorfos-session` is asked to do: Sleep never was.
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    point(&mut session, middles[1]);
    click(&mut session);
    settle(&mut session, &mut lock);
    let asking = shown(&mut session, &mut lock, 2);
    point(&mut session, asking[0]);
    click(&mut session);
    assert_eq!(asked(&mut session, &mut lock, there.path(), 1), ["log-out"]);
}

#[test]
fn the_first_line_on_the_clipboard_is_pasted_into_the_lock_screen_and_nothing_copied_out() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut editor = session.connect();
    session.open(&mut editor, "editor", (200, 100), RED);
    editor.copy("atx\nand a second line, which is left out");
    session.roundtrip(&mut editor);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    let chord = |session: &mut Session, lock: &mut Lock, code: Keycode| {
        session.compositor_mut().input(
            Input::Key {
                code: key::CONTROL,
                pressed: true,
            },
            0,
        );
        tap(session, code);
        session.compositor_mut().input(
            Input::Key {
                code: key::CONTROL,
                pressed: false,
            },
            0,
        );
        settle(session, lock);
    };
    // "q" typed and chosen, for what is pasted to take its place.
    typed(&mut session, &[key::Q]);
    chord(&mut session, &mut lock, key::A);
    let marked = field(&mut session);
    chord(&mut session, &mut lock, key::V);
    for _ in 0..20 {
        lock.turn(Instant::now()).unwrap();
        session.step();
        session.roundtrip(&mut editor);
        if editor.state.asked > 0 && field(&mut session) != marked {
            break;
        }
    }
    assert_eq!(
        editor.state.asked, 1,
        "the lock screen asked for the clipboard"
    );
    assert_ne!(
        field(&mut session),
        marked,
        "the pasted text took its place"
    );
    // Copying or cutting out of a secret field does nothing: what was
    // pasted stays in the field, and the clipboard stays as it was.
    chord(&mut session, &mut lock, key::A);
    chord(&mut session, &mut lock, key::C);
    chord(&mut session, &mut lock, key::X);
    entered(&mut session, &mut lock);
    assert!(
        !session.compositor().is_locked(),
        "unlocked with the first line"
    );
    // Once the keyboard is handed back after unlocking, the editor sees
    // the clipboard still holds what it copied.
    session.advance(Duration::from_millis(600));
    session.eventually(|session| {
        session.roundtrip(&mut editor);
        editor.state.selection.is_some()
    });
    let pipe = editor.paste();
    session.roundtrip(&mut editor);
    let text = pipe.map_or_default(crate::common::read_text);
    assert_eq!(text, "atx\nand a second line, which is left out");
}

#[test]
fn what_pam_says_of_a_password_handed_to_it_wakes_a_lock_screen_put_to_rest_meanwhile() {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("locked"), "").unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    // A wrong password handed over, and Escape at once, before PAM has
    // said anything of it: until the helper asks, Enter goes nowhere and
    // the next key only shows the field again.
    let wrong = there.path().join("wrong");
    for _ in 0..500 {
        typed(&mut session, &EMPTIED);
        typed(&mut session, &[key::A, key::RETURN, key::ESCAPE]);
        settle(&mut session, &mut lock);
        if wrong.exists() {
            break;
        }
    }
    assert!(wrong.exists(), "a wrong try was heard");
    // The helper marks the try before it says what PAM said of it.
    let mut shown = false;
    for _ in 0..100 {
        settle(&mut session, &mut lock);
        shown = inked(&mut session, FIELD_ROW);
        if shown {
            break;
        }
    }
    assert!(shown, "what PAM said of the try is shown");
}

/// Once the wait is over at `retry`, the helper is started again and
/// refuses again with the field in view: the frames straight after that
/// refusal show the field as it was at `rest`, for longer than a shake
/// would last.
#[track_caller]
fn refused_again_in_view(
    (session, lock): (&mut Session, &mut Lock),
    there: &Path,
    retry: Instant,
    rest: &[u32],
) {
    let step_at = |session: &mut Session, lock: &mut Lock| {
        lock.turn(retry).unwrap();
        session.step();
        session.draw();
    };
    let starts = || std::fs::read_to_string(there.join("starts")).unwrap();
    let mut refused = false;
    for _ in 0..5000 {
        step_at(session, lock);
        if starts().lines().count() == 2 && lock.deadline() == Some(retry + Duration::from_secs(1))
        {
            refused = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(refused, "the helper was started again and refused again");
    for shown in 70..95 {
        session.send_frames(Duration::from_millis(shown * 16));
        step_at(session, lock);
        assert!(
            apart(&field(session), rest) <= CURSOR,
            "field shook on a conversation that never asked"
        );
    }
}

#[test]
fn a_password_helper_that_fails_without_asking_waits_a_second_and_does_not_shake_the_field() {
    let there = tempfile::TempDir::new().unwrap();
    std::fs::write(there.path().join("locked-out"), "").unwrap();
    let mut session =
        Session::with_config(&[("theme.css", "lock > dialog { transition: 120ms; }\n")]);
    let mut lock = joined(&mut session, there.path(), &[Way::Password])
        .reading_the_time_by(|| ("09:00".to_owned(), Duration::from_secs(60)));
    // Past the 10 s steady-cursor mark so the cursor stays visible and
    // `lock.deadline()` reflects only the 1 s helper retry wait.
    let now = Instant::now() + Duration::from_secs(11);
    let wait_deadline = Some(now + Duration::from_secs(1));
    let step_at = |session: &mut Session, lock: &mut Lock, at: Instant| {
        lock.turn(at).unwrap();
        session.step();
        session.draw();
    };
    let mut settled = false;
    for _ in 0..5000 {
        step_at(&mut session, &mut lock, now);
        if session.compositor().is_locked()
            && there.path().join("starts").exists()
            && lock.deadline() == wait_deadline
        {
            settled = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(settled, "locked and refusing helper scheduled 1 s backoff");
    // Advance frames while still resting so a spurious wake() would finish
    // its 120 ms entrance transition and paint the field.
    for shown in 1..20 {
        session.send_frames(Duration::from_millis(shown * 16));
        step_at(&mut session, &mut lock, now);
    }
    assert!(
        !inked(&mut session, FIELD_ROW),
        "refusing password error did not wake the resting lock screen"
    );
    // Wake the lock screen and finish its 120 ms entrance transition while
    // holding `now` fixed so the 1 s retry wait cannot elapse under load.
    tap(&mut session, key::SHIFT);
    for shown in 20..40 {
        session.send_frames(Duration::from_millis(shown * 16));
        step_at(&mut session, &mut lock, now);
    }
    let picture = session.draw();
    let has_message = (410..445)
        .flat_map(|y| (0..WIDTH).map(move |x| (x, y)))
        .any(|(x, y)| picture.at(x, y) != BACKGROUND);
    assert!(has_message, "lockout message shown");
    let rest = field(&mut session);
    // Within the 1 s wait the helper is not restarted.
    let half_second = now + Duration::from_millis(500);
    for shown in 40..70 {
        session.send_frames(Duration::from_millis(shown * 16));
        step_at(&mut session, &mut lock, half_second);
    }
    let starts = || std::fs::read_to_string(there.path().join("starts")).unwrap();
    assert_eq!(
        starts().lines().count(),
        1,
        "helper restarted before the one-second wait: {:?}",
        starts()
    );
    refused_again_in_view(
        (&mut session, &mut lock),
        there.path(),
        now + Duration::from_secs(1),
        &rest,
    );
    // Once the refusal clears and the one-second wait passes, the helper
    // starts again, shows the caret, and accepts the password.
    std::fs::remove_file(there.path().join("locked-out")).unwrap();
    let later = now + Duration::from_secs(3);
    let (start, plain) = (169, 200);
    let mut asked = false;
    for _ in 0..5000 {
        step_at(&mut session, &mut lock, later);
        let row = field(&mut session);
        if row[start] != row[plain] {
            asked = true;
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(asked, "restarted helper asked after the one-second wait");
    typed(&mut session, &[key::A, key::T, key::X, key::RETURN]);
    for _ in 0..5000 {
        step_at(&mut session, &mut lock, later);
        if !session.compositor().is_locked() {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        !session.compositor().is_locked(),
        "unlocked after the one-second wait"
    );
}

#[test]
fn omorfos_lock_acknowledges_the_post_wake_configure_and_lifts_the_veil() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    // No way to unlock, and the clock held still: nothing of its own, no
    // cursor and no minute, has it draw again but the configure.
    let mut lock = joined(&mut session, there.path(), &[])
        .reading_the_time_by(|| ("09:00".to_owned(), Duration::from_secs(60)));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    assert!(
        drawn(&mut session) > 500,
        "lock screen visible before sleep"
    );

    let mut peer = omorfos_ipc::Client::connect(&session.listen()).unwrap();
    assert_eq!(
        session.ask(
            &mut peer,
            &omorfos_ipc::Request::Sleeping { sleeping: true },
        ),
        omorfos_ipc::Reply::Done,
    );
    let veiled = session.draw();
    assert!(session.compositor().is_veiled());
    assert_eq!(veiled.at(10, 10), 0xff00_0000, "veiled black before sleep");
    session.send_frames(Duration::from_millis(16));

    // Wake with the same screen size and unchanged wall clock: the compositor
    // sends a fresh post-wake configure, `omorfos-lock` acknowledges it and
    // redraws despite the unchanged size, and the veil lifts (#353).
    assert_eq!(
        session.ask(
            &mut peer,
            &omorfos_ipc::Request::Sleeping { sleeping: false },
        ),
        omorfos_ipc::Reply::Done,
    );
    assert!(
        session.compositor().is_veiled(),
        "still veiled until omorfos-lock acknowledges and redraws"
    );
    assert_eq!(session.draw().at(10, 10), 0xff00_0000);
    let mut uncovered = false;
    let now = Instant::now();
    for _ in 0..5000 * crate::common::time_scale() {
        lock.turn(now).unwrap();
        session.step();
        if !session.compositor().is_veiled() {
            let picture = session.draw();
            if picture.at(10, 10) == BACKGROUND && drawn(&mut session) > 500 {
                uncovered = true;
                break;
            }
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(
        uncovered,
        "veil lifted after omorfos-lock acknowledged the post-wake configure"
    );
}

/// The middle of the eye at the end of the field, on the first screen.
const EYE: (f64, f64) = (462.0, 384.0);

/// Moves the pointer to `at` on the first screen.
fn point_at(session: &mut Session, (x, y): (f64, f64)) {
    session.compositor_mut().input(Input::Motion { x, y }, 0);
}

/// Presses the pointer's left button, or lets it go.
fn button(session: &mut Session, pressed: bool) {
    let input = Input::Button {
        button: 0x110,
        pressed,
    };
    session.compositor_mut().input(input, 0);
}

/// A part of the first screen, row by row.
fn part(session: &mut Session, (left, top): (i32, i32), (right, bottom): (i32, i32)) -> Vec<u32> {
    let picture = session.draw();
    let places = (top..bottom).flat_map(|y| (left..right).map(move |x| (x, y)));
    places.map(|(x, y)| picture.at(x, y)).collect()
}

/// The field as far as what is typed in it goes, short of the eye.
fn written(session: &mut Session) -> Vec<u32> {
    part(session, (160, 366), (446, 402))
}

/// The eye, and the ring round it while the keyboard is on it.
fn eye(session: &mut Session) -> Vec<u32> {
    part(session, (448, 368), (478, 400))
}

/// Whether what the eye does is said, under the end of the field.
fn eye_said(session: &mut Session) -> Vec<u32> {
    part(session, (330, 408), (482, 432))
}

/// Takes out the two characters in the field and types `keys` in their
/// place, and returns the field as it then is.
fn retyped(session: &mut Session, lock: &mut Lock, keys: [Keycode; 2]) -> Vec<u32> {
    typed(session, &[key::BACKSPACE, key::BACKSPACE]);
    typed(session, &keys);
    settle(session, lock);
    written(session)
}

#[test]
fn the_eye_shows_what_is_typed_and_hides_it_again_at_a_press_let_go_on_it() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let hidden = retyped(&mut session, &mut lock, [key::A, key::T]);
    let other = retyped(&mut session, &mut lock, [key::X, key::Q]);
    assert!(other == hidden, "a dot for each, whatever is typed");
    let closed = eye(&mut session);
    assert!(
        closed.iter().any(|pixel| *pixel != closed[0]),
        "an eye at the end of the field"
    );
    // Pressed, it shows what is typed, itself.
    point_at(&mut session, EYE);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written(session) != hidden
    });
    let shown_other = written(&mut session);
    assert!(eye(&mut session) != closed, "open, not struck through");
    let shown = retyped(&mut session, &mut lock, [key::A, key::T]);
    assert!(shown != shown_other, "what is typed, not that it is");
    assert!(shown != hidden, "and not its dots");
    // Down on it and let go off it, or down off it and let go on it, it
    // is not pressed (ADR 113).
    for (down, up) in [(EYE, (20.0, 20.0)), ((20.0, 20.0), EYE)] {
        point_at(&mut session, down);
        button(&mut session, true);
        point_at(&mut session, up);
        button(&mut session, false);
        settle(&mut session, &mut lock);
        assert!(written(&mut session) == shown, "{down:?} to {up:?}");
    }
    // Pressed again, it hides it.
    point_at(&mut session, EYE);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written(session) == hidden
    });
    assert!(eye(&mut session) == closed, "struck through again");
    // A press that wakes the screen presses nothing, where the eye will
    // be either.
    tap(&mut session, key::ESCAPE);
    eventually(&mut session, &mut lock, |session| {
        !inked(session, FIELD_ROW)
    });
    click(&mut session);
    eventually(&mut session, &mut lock, caret);
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "woken, not opened");
    // What is shown is what unlocks.
    click(&mut session);
    eventually(&mut session, &mut lock, |session| written(session) == shown);
    tap(&mut session, key::X);
    entered(&mut session, &mut lock);
    assert!(!session.compositor().is_locked());
}

#[test]
fn what_is_typed_stops_short_of_the_eye_however_much_it_is() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let closed = eye(&mut session);
    point_at(&mut session, EYE);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| eye(session) != closed);
    let open = eye(&mut session);
    // More than the field is wide, shown and as dots.
    typed(&mut session, &[key::X; 80]);
    settle(&mut session, &mut lock);
    assert!(eye(&mut session) == open, "shown, it is not under the eye");
    click(&mut session);
    eventually(&mut session, &mut lock, |session| eye(session) != open);
    assert!(eye(&mut session) == closed, "nor are its dots");
}

#[test]
fn the_eye_is_reached_with_tab_says_what_it_does_and_is_pressed_with_enter() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let hidden = retyped(&mut session, &mut lock, [key::A, key::T]);
    let closed = eye(&mut session);
    let unsaid = eye_said(&mut session);
    assert!(unsaid.iter().all(|pixel| *pixel == BACKGROUND));
    // The pointer on it says what a press does; off it, no more.
    point_at(&mut session, EYE);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) != unsaid
    });
    let shows = eye_said(&mut session);
    assert!(eye(&mut session) == closed, "and does nothing by itself");
    point_at(&mut session, (20.0, 20.0));
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == unsaid
    });
    // The keyboard on it, by Tab, rings it, and says the same.
    tap(&mut session, key::TAB);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == shows
    });
    let ringed = eye(&mut session);
    assert!(ringed != closed, "ringed");
    assert!(!caret(&mut session), "and the field is not typed into");
    // The field looks as one not typed into does, its dots as they were.
    let left = written(&mut session);
    // Enter presses it: what is typed is shown, and it says it would hide.
    tap(&mut session, key::RETURN);
    eventually(&mut session, &mut lock, |session| written(session) != left);
    assert!(session.compositor().is_locked(), "Enter was the eye's");
    let hides = eye_said(&mut session);
    assert!(hides != shows && hides != unsaid, "what it does now");
    assert!(eye(&mut session) != ringed, "open");
    // Tab again is back in the field, shown still; and back again by
    // Shift and Tab, where Enter hides it.
    tap(&mut session, key::TAB);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == unsaid
    });
    assert!(written(&mut session) != hidden, "shown still");
    back_tab(&mut session);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == hides
    });
    tap(&mut session, key::RETURN);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == shows
    });
    assert!(eye(&mut session) == ringed, "struck through again");
    assert!(written(&mut session) == left, "dots again");
    // What is typed goes to the field, and the keyboard with it.
    tap(&mut session, key::BACKSPACE);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == unsaid
    });
    assert!(eye(&mut session) == closed, "no longer ringed");
    tap(&mut session, key::T);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "typed into the field");
}

#[test]
fn what_is_typed_is_hidden_again_after_a_try_escape_or_being_left_alone() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let hidden = retyped(&mut session, &mut lock, [key::A, key::T]);
    point_at(&mut session, EYE);
    // Opens the eye, which shows what is typed.
    let open = |session: &mut Session, lock: &mut Lock| {
        click(session);
        eventually(session, lock, |session| written(session) != hidden);
    };
    // Types the same again, once the helper asks, and returns the field.
    let again = |session: &mut Session, lock: &mut Lock| {
        eventually(session, lock, caret);
        typed(session, &[key::A, key::T]);
        settle(session, lock);
        written(session)
    };
    // A try that was not right: whoever comes next does not find it open.
    open(&mut session, &mut lock);
    std::fs::write(there.path().join("wrong"), "").unwrap();
    tried_wrong(&mut session, &mut lock, there.path());
    assert!(again(&mut session, &mut lock) == hidden, "after a try");
    // Escape.
    open(&mut session, &mut lock);
    tap(&mut session, key::ESCAPE);
    eventually(&mut session, &mut lock, |session| {
        !inked(session, FIELD_ROW)
    });
    tap(&mut session, key::SHIFT);
    assert!(again(&mut session, &mut lock) == hidden, "after Escape");
    // Left alone for a while.
    open(&mut session, &mut lock);
    lock.turn(Instant::now() + Duration::from_secs(31)).unwrap();
    eventually(&mut session, &mut lock, |session| {
        !inked(session, FIELD_ROW)
    });
    tap(&mut session, key::SHIFT);
    assert!(again(&mut session, &mut lock) == hidden, "after a while");
}

/// The field on each of two screens alike, the first and the one to its
/// right, as far as what is typed in it goes.
fn written_on_both(session: &mut Session) -> [Vec<u32>; 2] {
    let second = session.draw_on(1);
    let places = (366..402).flat_map(|y| (160..446).map(move |x| (x, y)));
    let second = places.map(|(x, y)| second.at(x, y)).collect();
    [written(session), second]
}

#[test]
fn the_eye_shows_what_is_typed_only_on_the_screen_it_was_opened_on() {
    // Another screen may be a projector's, or turned to someone else.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    session.add_output((WIDTH, HEIGHT));
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    let on_first = EYE;
    let on_second = (EYE.0 + f64::from(WIDTH), EYE.1);
    point_at(&mut session, (20.0, 20.0));
    eventually(&mut session, &mut lock, |session| {
        session.draw_all();
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, caret);
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    let dots = written_on_both(&mut session);
    // Pressed on the second, it is shown there and not on the first.
    point_at(&mut session, on_second);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written_on_both(session)[1] != dots[1]
    });
    let [first, shown_on_second] = written_on_both(&mut session);
    assert!(first == dots[0], "the first has its dots still");
    // Pressed on the first, it is shown there instead, not as well.
    point_at(&mut session, on_first);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written_on_both(session)[0] != dots[0]
    });
    let [shown_on_first, second] = written_on_both(&mut session);
    assert!(second == dots[1], "the second has its dots again");
    // Pressed there again, it is hidden on both.
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written_on_both(session) == dots
    });
    assert!(shown_on_first != dots[0], "which were not its dots");
    assert!(shown_on_second != dots[1], "nor the second's");
    // With more screens than one, the keyboard does not reach the eye:
    // the screen that has the keyboard is the one the pointer was left
    // on, which may be the projector's, and nothing says which it is.
    // Tab stays in the field, and Enter is the field's.
    point_at(&mut session, on_second);
    tap(&mut session, key::TAB);
    settle(&mut session, &mut lock);
    assert!(
        written_on_both(&mut session) == dots,
        "the keyboard is in the field still"
    );
    let wrong = there.path().join("wrong");
    tap(&mut session, key::RETURN);
    eventually(&mut session, &mut lock, |_| wrong.exists());
    settle(&mut session, &mut lock);
    let [first, second] = written_on_both(&mut session);
    assert!(first != shown_on_first, "handed over, not shown");
    assert!(second != shown_on_second, "on neither");
}

#[test]
fn a_press_held_on_the_eye_as_the_screen_goes_to_rest_leaves_it_closed_for_whoever_comes_next() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let hidden = retyped(&mut session, &mut lock, [key::A, key::T]);
    point_at(&mut session, EYE);
    button(&mut session, true);
    settle(&mut session, &mut lock);
    tap(&mut session, key::ESCAPE);
    button(&mut session, false);
    eventually(&mut session, &mut lock, |session| {
        !inked(session, FIELD_ROW)
    });
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, caret);
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    assert!(
        written(&mut session) == hidden,
        "dots, for whoever comes next"
    );
}

#[test]
fn only_the_pointers_first_button_presses_the_eye() {
    // As in the boxes that ask: a press of another is no wish to see it.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let hidden = retyped(&mut session, &mut lock, [key::A, key::T]);
    point_at(&mut session, EYE);
    let press = |session: &mut Session, button: u32, pressed: bool| {
        let input = Input::Button { button, pressed };
        session.compositor_mut().input(input, 0);
    };
    // The right button, the middle one; and the first held while another
    // is let go, which is not the first let go.
    for other in [0x111, 0x112] {
        press(&mut session, other, true);
        press(&mut session, other, false);
        settle(&mut session, &mut lock);
        assert!(written(&mut session) == hidden, "button {other:#x}");
    }
    // Nor does another going down on it make of the first, down off it
    // and let go on it, a press of it.
    point_at(&mut session, (20.0, 20.0));
    press(&mut session, 0x110, true);
    point_at(&mut session, EYE);
    press(&mut session, 0x111, true);
    press(&mut session, 0x110, false);
    press(&mut session, 0x111, false);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "down off it");
    press(&mut session, 0x110, true);
    press(&mut session, 0x111, true);
    press(&mut session, 0x111, false);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "the first not let go yet");
    press(&mut session, 0x110, false);
    eventually(&mut session, &mut lock, |session| {
        written(session) != hidden
    });
}

#[test]
fn escape_that_says_no_to_what_is_asked_about_hides_what_is_typed_as_any_escape_does() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can shut-down\ncan log-out\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    // The field is higher with the buttons below it.
    let up = f64::from(FIELD_ROW - FIELD_ABOVE_BUTTONS_ROW);
    let rise = FIELD_ROW - FIELD_ABOVE_BUTTONS_ROW;
    let written = |session: &mut Session| part(session, (160, 366 - rise), (446, 402 - rise));
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    let hidden = written(&mut session);
    point_at(&mut session, (EYE.0, EYE.1 - up));
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written(session) != hidden
    });
    // Asked whether to shut down, and Escape: no, and the eye closed.
    point(&mut session, middles[1]);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        inked(session, ABOVE_BUTTONS_ROW)
    });
    assert!(written(&mut session) != hidden, "shown while it is asked");
    tap(&mut session, key::ESCAPE);
    eventually(&mut session, &mut lock, |session| {
        !inked(session, ABOVE_BUTTONS_ROW)
    });
    // The keyboard was on Cancel, and is back in the field at a key: a
    // third character typed, and taken out again.
    typed(&mut session, &[key::X, key::BACKSPACE]);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "its dots, still typed");
}

#[test]
fn what_the_eye_does_is_said_clear_of_what_went_wrong_and_of_caps_lock() {
    let (mut session, mut lock, _there, _) = wrong(&[("theme.css", SIGNS)], &[]);
    eventually(&mut session, &mut lock, |session| {
        coloured(&line(session, FIRST_LINE), RED)
    });
    let said = line(&mut session, FIRST_LINE);
    let under = |session: &mut Session| part(session, (330, SECOND_LINE), (482, 466));
    let nothing = under(&mut session);
    // Under what went wrong, not over it.
    point_at(&mut session, EYE);
    eventually(&mut session, &mut lock, |session| under(session) != nothing);
    assert_eq!(line(&mut session, FIRST_LINE), said, "still to be read");
    // With Caps Lock said as well there is no room under on a screen this
    // low, and it is said above the end of the field.
    let above = |session: &mut Session| part(session, (330, 334), (482, 364));
    let name = above(&mut session);
    tap(&mut session, key::CAPS_LOCK);
    eventually(&mut session, &mut lock, |session| above(session) != name);
    let caps = line(&mut session, SECOND_LINE);
    assert!(coloured(&caps, GREEN), "Caps Lock is on");
    assert_eq!(line(&mut session, FIRST_LINE), said, "and what went wrong");
    // Off the eye, both are as they were with it on.
    point_at(&mut session, (20.0, 20.0));
    eventually(&mut session, &mut lock, |session| above(session) == name);
    assert_eq!(line(&mut session, SECOND_LINE), caps);
    assert_eq!(line(&mut session, FIRST_LINE), said);
}

#[test]
fn the_eye_open_on_a_screen_unplugged_is_closed_on_one_plugged_in_after() {
    // What the compositor numbers the new screen by may be the number of
    // the one that went.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let second = session.add_output((WIDTH, HEIGHT));
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    point_at(&mut session, (20.0, 20.0));
    eventually(&mut session, &mut lock, |session| {
        session.draw_all();
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, caret);
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    let dots = written_on_both(&mut session);
    point_at(&mut session, (EYE.0 + f64::from(WIDTH), EYE.1));
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written_on_both(session)[1] != dots[1]
    });
    // Unplugged, and gone for good a while later; then one plugged in.
    session.compositor_mut().remove_output(&second);
    settle(&mut session, &mut lock);
    // With one screen left, the keyboard reaches the eye again. The
    // pointer, moved onto the screen left, is taken off the eye first.
    point_at(&mut session, (20.0, 20.0));
    settle(&mut session, &mut lock);
    let unsaid = eye_said(&mut session);
    tap(&mut session, key::TAB);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) != unsaid
    });
    tap(&mut session, key::TAB);
    eventually(&mut session, &mut lock, |session| {
        eye_said(session) == unsaid
    });
    session.advance(Duration::from_secs(6));
    settle(&mut session, &mut lock);
    session.advance(Duration::from_secs(6));
    settle(&mut session, &mut lock);
    session.add_output((WIDTH, HEIGHT));
    eventually(&mut session, &mut lock, |session| {
        let third = session.draw_on(2);
        session.draw();
        third.at(300, FACE_ROW) != BACKGROUND
    });
    settle(&mut session, &mut lock);
    let third = session.draw_on(2);
    let places = (366..402).flat_map(|y| (160..446).map(move |x| (x, y)));
    let third: Vec<u32> = places.map(|(x, y)| third.at(x, y)).collect();
    assert!(third == dots[1], "dots on the screen plugged in");
    assert!(written(&mut session) == dots[0], "and on the first");
}

#[test]
fn a_machine_that_slept_wakes_to_only_the_time_with_nothing_typed_and_the_eye_closed() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let slept = Arc::new(AtomicU64::new(7000));
    let lock = joined(&mut session, there.path(), &[Way::Password]);
    let mut lock = lock.time_asleep_by(Arc::clone(&slept));
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, caret);
    let hidden = retyped(&mut session, &mut lock, [key::A, key::T]);
    point_at(&mut session, EYE);
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written(session) != hidden
    });
    let shown = written(&mut session);
    // The two clocks read a moment apart is no sleep.
    slept.store(7900, Ordering::Relaxed);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == shown, "not for less than a second");
    // The lid shut, and opened: by whom is not known.
    slept.store(9000, Ordering::Relaxed);
    eventually(&mut session, &mut lock, |session| {
        !inked(session, FIELD_ROW)
    });
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, caret);
    assert!(written(&mut session) != hidden, "nothing typed is left");
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "and what is typed is dots");
}

#[test]
fn sleep_pressed_on_the_lock_screen_leaves_only_the_time_and_the_eye_closed() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::new();
    let mut lock = powered(&mut session, there.path(), "can sleep\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 1);
    let up = f64::from(FIELD_ROW - FIELD_ABOVE_BUTTONS_ROW);
    let rise = FIELD_ROW - FIELD_ABOVE_BUTTONS_ROW;
    let written = |session: &mut Session| part(session, (160, 366 - rise), (446, 402 - rise));
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    let hidden = written(&mut session);
    point_at(&mut session, (EYE.0, EYE.1 - up));
    click(&mut session);
    eventually(&mut session, &mut lock, |session| {
        written(session) != hidden
    });
    point(&mut session, middles[0]);
    click(&mut session);
    assert_eq!(
        asked(&mut session, &mut lock, there.path(), 1),
        ["sleep --locked"]
    );
    eventually(&mut session, &mut lock, |session| {
        !inked(session, FIELD_ABOVE_BUTTONS_ROW)
    });
    // Whoever wakes it finds an empty field, and dots for what they type.
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 1);
    let empty = written(&mut session);
    typed(&mut session, &[key::A, key::T]);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == hidden, "dots");
    assert!(empty != hidden, "typed afresh");
}

/// What is beside the field, after its end, on the first screen.
fn beside(session: &mut Session) -> Vec<u32> {
    part(session, (484, 366), (WIDTH, 402))
}

/// The key that types with the next layout, as the tests bind it.
const NEXT_LAYOUT: &str = "bindings:\n  - { keys: Super+space, action: next_layout }\n";

#[test]
fn the_layout_typed_with_is_named_beside_the_field_and_changed_by_its_key() {
    let layouts = ("config.yaml", "keyboard: { layout: 'us,de' }\n");
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[layouts, ("keys.yaml", NEXT_LAYOUT)]);
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    until(&mut session, &mut lock, |session| {
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    assert_eq!(bands(&mut session).len(), 1, "asleep, only the time");
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, caret);
    let first = beside(&mut session);
    assert!(
        first.iter().any(|pixel| *pixel != BACKGROUND),
        "the layout is named"
    );
    let empty = written(&mut session);
    let next = |session: &mut Session| {
        key_down(session, key::SUPER, true);
        tap(session, key::SPACE);
        key_down(session, key::SUPER, false);
    };
    // Its key names the next, and types nothing; again, the first.
    next(&mut session);
    eventually(&mut session, &mut lock, |session| beside(session) != first);
    let second = beside(&mut session);
    assert!(
        second.iter().any(|pixel| *pixel != BACKGROUND),
        "the next is named"
    );
    assert!(written(&mut session) == empty, "and nothing was typed");
    next(&mut session);
    eventually(&mut session, &mut lock, |session| beside(session) == first);
    // Changed with no key pressed here, as by XKB's own options or from
    // another terminal, it is named all the same.
    for named in [&second, &first] {
        session
            .compositor_mut()
            .perform(&omorfos_config::Action::NextLayout);
        eventually(&mut session, &mut lock, |session| beside(session) == *named);
    }
    // What is typed is typed with the one named: with the eye open, the
    // key that is Y in English shows in German what the key that is Z
    // does in English.
    let (z, y) = (Keycode::new(52), Keycode::new(29));
    point_at(&mut session, EYE);
    click(&mut session);
    tap(&mut session, z);
    eventually(&mut session, &mut lock, |session| written(session) != empty);
    let english_z = written(&mut session);
    tap(&mut session, key::BACKSPACE);
    tap(&mut session, y);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) != english_z, "Y, in English");
    tap(&mut session, key::BACKSPACE);
    next(&mut session);
    eventually(&mut session, &mut lock, |session| beside(session) == second);
    tap(&mut session, y);
    settle(&mut session, &mut lock);
    assert!(written(&mut session) == english_z, "Z, in German");
    tap(&mut session, key::BACKSPACE);
    typed(&mut session, &[key::A, key::T, key::X]);
    entered(&mut session, &mut lock);
    assert!(!session.compositor().is_locked());
}

#[test]
fn a_keyboard_with_one_layout_has_nothing_named_beside_the_field() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("keys.yaml", NEXT_LAYOUT)]);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    eventually(&mut session, &mut lock, caret);
    let none = beside(&mut session);
    assert!(
        none.iter().all(|pixel| *pixel == BACKGROUND),
        "nothing to tell apart"
    );
    // Its key changes nothing, and is not typed either.
    let empty = written(&mut session);
    key_down(&mut session, key::SUPER, true);
    tap(&mut session, key::SPACE);
    key_down(&mut session, key::SUPER, false);
    settle(&mut session, &mut lock);
    assert!(beside(&mut session) == none, "still nothing");
    assert!(written(&mut session) == empty, "and nothing typed");
}

/// The rows of the first screen from `top` to `bottom`, both counted.
fn rows(picture: &Picture, (top, bottom): (i32, i32)) -> Vec<Vec<u32>> {
    (top..=bottom)
        .map(|y| (0..WIDTH).map(|x| picture.at(x, y)).collect())
        .collect()
}

/// Where the power buttons are on the first screen, from the top: the
/// lowest rows with anything drawn in them, and their first and last.
fn power_rows(picture: &Picture) -> (i32, i32) {
    let inked = |y: &i32| (0..WIDTH).any(|x| picture.at(x, *y) != BACKGROUND);
    let bottom = (0..HEIGHT).rev().find(inked).unwrap();
    let top = (0..bottom).rev().find(|y| !inked(y)).unwrap() + 1;
    (top, bottom)
}

#[test]
fn what_is_said_under_the_field_is_clear_of_the_power_buttons() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", SIGNS)]);
    let mut lock = powered(&mut session, there.path(), "can shut-down\ncan restart\n");
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 2);
    let before = session.draw();
    let power = power_rows(&before);
    // What went wrong and Caps Lock, each on a line of its own under the
    // field, on a screen 480 units tall: with the buttons, there is room
    // for both only if what is above them moves up, or is made smaller.
    let wrong = there.path().join("wrong");
    for _ in 0..500 {
        typed(&mut session, &EMPTIED);
        typed(&mut session, &[key::A, key::RETURN]);
        settle(&mut session, &mut lock);
        if wrong.exists() {
            break;
        }
    }
    typed(&mut session, &EMPTIED);
    tap(&mut session, key::CAPS_LOCK);
    eventually(&mut session, &mut lock, |session| {
        let said = rows(&session.draw(), (0, HEIGHT - 1));
        coloured(&said, RED) && coloured(&said, GREEN)
    });
    settle(&mut session, &mut lock);
    assert_eq!(
        rows(&session.draw(), power),
        rows(&before, power),
        "what is said is drawn over the power buttons"
    );
}

#[test]
fn on_a_short_screen_what_is_above_the_field_gives_way_and_nothing_is_drawn_on_the_buttons() {
    // As narrow as 1366 pixels at a scale of four, so that the layout's
    // name is on a line of its own under the field; and from 384 units
    // tall, as 768 pixels at two, to too short for all under the field.
    let wide = 341;
    // How tall the first two things from the top are on each.
    let mut runs = Vec::new();
    for (tall, said) in [(440, true), (360, true), (240, true), (120, false)] {
        let there = tempfile::TempDir::new().unwrap();
        let layouts = ("config.yaml", "keyboard: { layout: 'us,de' }\n");
        let mut session = Session::with_config(&[("theme.css", SIGNS), layouts]);
        session.add_output((wide, tall));
        let mut lock = powered(&mut session, there.path(), "can shut-down\ncan log-out\n");
        let short = |session: &mut Session| {
            session.draw();
            let picture = session.draw_on(1);
            (0..tall)
                .map(|y| (0..wide).map(|x| picture.at(x, y)).collect::<Vec<u32>>())
                .collect::<Vec<_>>()
        };
        tap(&mut session, key::SHIFT);
        shown(&mut session, &mut lock, 2);
        settle(&mut session, &mut lock);
        let before = short(&mut session);
        let inked = |row: &Vec<u32>| row.iter().any(|pixel| *pixel != BACKGROUND);
        let bottom = (0..before.len())
            .rev()
            .find(|y| inked(&before[*y]))
            .unwrap();
        let top = (0..bottom).rev().find(|y| !inked(&before[*y])).unwrap() + 1;
        let wrong = there.path().join("wrong");
        for _ in 0..500 {
            typed(&mut session, &EMPTIED);
            typed(&mut session, &[key::A, key::RETURN]);
            settle(&mut session, &mut lock);
            if wrong.exists() {
                break;
            }
        }
        typed(&mut session, &EMPTIED);
        tap(&mut session, key::CAPS_LOCK);
        eventually(&mut session, &mut lock, |session| {
            let said = rows(&session.draw(), (0, HEIGHT - 1));
            coloured(&said, RED) && coloured(&said, GREEN)
        });
        settle(&mut session, &mut lock);
        let after = short(&mut session);
        assert_eq!(
            after[top..=bottom],
            before[top..=bottom],
            "drawn on the power buttons on a screen {tall} tall"
        );
        assert_eq!(
            coloured(&after[..top], RED) && coloured(&after[..top], GREEN),
            said,
            "what went wrong and Caps Lock said above them, {tall} tall"
        );
        let mut inks = (0..top).map(|y| inked(&after[y]));
        let mut run = || {
            let gap = inks.by_ref().take_while(|ink| !ink).count();
            let ink = inks.by_ref().take_while(|ink| *ink).count();
            (gap, ink)
        };
        runs.push((run().1, run().1));
    }
    // First the face goes, the time and the name kept: under the time,
    // the name, not a face 96 units tall; and then the time is half as
    // large.
    let ((time, name), (half, _)) = (runs[0], runs[1]);
    assert!(name < 48, "a face is drawn on a screen 440 tall: {runs:?}");
    assert!(
        half * 3 < time * 2,
        "the time is as large at 360 as at 440: {runs:?}"
    );
    assert!(half > 0, "or gone: {runs:?}");
}

#[test]
fn programs_keeping_the_machine_awake_cannot_crowd_out_what_went_wrong_or_caps_lock() {
    // Any program may keep the machine from sleeping, and each it says is
    // a line above the buttons: a dozen of them are more than there is
    // room for over the field and what is said under it.
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", SIGNS)]);
    let offered = format!("can shut-down\n{}", "held sleep Hog: Holding\n".repeat(12));
    let mut lock = powered(&mut session, there.path(), &offered);
    tap(&mut session, key::SHIFT);
    shown(&mut session, &mut lock, 1);
    let wrong = there.path().join("wrong");
    for _ in 0..500 {
        typed(&mut session, &EMPTIED);
        typed(&mut session, &[key::A, key::RETURN]);
        settle(&mut session, &mut lock);
        if wrong.exists() {
            break;
        }
    }
    typed(&mut session, &EMPTIED);
    tap(&mut session, key::CAPS_LOCK);
    eventually(&mut session, &mut lock, |session| {
        let said = rows(&session.draw(), (0, HEIGHT - 1));
        coloured(&said, RED) && coloured(&said, GREEN)
    });
    // And as many of them as there is room for are said, between Caps
    // Lock's line and the buttons.
    let picture = session.draw();
    let said = rows(&picture, (0, HEIGHT - 1));
    let caps = (0..HEIGHT).rev().find(|y| {
        let y = usize::try_from(*y).unwrap();
        coloured(&said[y..=y], GREEN)
    });
    let (buttons, _) = power_rows(&picture);
    let runs = inked_runs(&picture);
    let between = runs
        .iter()
        .filter(|(top, bottom)| *top > caps.unwrap() && *bottom < buttons)
        .count();
    assert!(between > 0, "no program keeping the machine awake is said");
}

#[test]
fn what_a_power_button_asks_is_clear_of_what_is_said_under_the_field() {
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", SIGNS)]);
    let mut lock = powered(&mut session, there.path(), "can shut-down\ncan log-out\n");
    tap(&mut session, key::SHIFT);
    let middles = shown(&mut session, &mut lock, 2);
    let wrong = there.path().join("wrong");
    for _ in 0..500 {
        typed(&mut session, &EMPTIED);
        typed(&mut session, &[key::A, key::RETURN]);
        settle(&mut session, &mut lock);
        if wrong.exists() {
            break;
        }
    }
    typed(&mut session, &EMPTIED);
    tap(&mut session, key::CAPS_LOCK);
    // Asked whether to shut down, above the buttons.
    point(&mut session, middles[1]);
    click(&mut session);
    let signed = |row: &[u32]| row.iter().any(|pixel| *pixel == RED || *pixel == GREEN);
    let blank = |row: &[u32]| row.iter().all(|pixel| *pixel == BACKGROUND);
    eventually(&mut session, &mut lock, |session| {
        let picture = session.draw();
        let all = rows(&picture, (0, HEIGHT - 1));
        all.iter().any(|row| signed(row)) && inked(session, ABOVE_BUTTONS_ROW)
    });
    settle(&mut session, &mut lock);
    let picture = session.draw();
    let (buttons, _) = power_rows(&picture);
    // Up from the buttons: room, the question, and room again before
    // anything in the colours of what went wrong and of Caps Lock.
    let up = rows(&picture, (0, buttons - 1)).into_iter().rev();
    let up: Vec<Vec<u32>> = up.skip_while(|row| blank(row)).collect();
    let question = up.iter().take_while(|row| !blank(row)).count();
    assert!(question > 0, "the question is asked");
    assert!(
        !up[..question].iter().any(|row| signed(row)),
        "what is asked is drawn on what is said under the field"
    );
}

#[test]
fn on_a_screen_with_no_room_beside_the_field_the_layout_is_named_under_it() {
    // The field is 320 units wide, and a screen of 352 leaves none beside
    // it within its margins.
    let narrow = 352;
    let layouts = ("config.yaml", "keyboard: { layout: 'us,de' }\n");
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[layouts, ("keys.yaml", NEXT_LAYOUT)]);
    session.add_output((narrow, HEIGHT));
    let mut lock = joined(&mut session, there.path(), &[Way::Password]);
    point_at(&mut session, (20.0, 20.0));
    eventually(&mut session, &mut lock, |session| {
        session.draw_all();
        session.compositor().is_locked()
    });
    settle(&mut session, &mut lock);
    tap(&mut session, key::SHIFT);
    eventually(&mut session, &mut lock, |session| {
        session.draw_all();
        caret(session)
    });
    // The line under the field of the narrow screen, and what is right
    // of its field.
    let on_narrow = |session: &mut Session, rows: std::ops::Range<i32>, from: i32| {
        let picture = session.draw_on(1);
        session.draw();
        let places = rows.flat_map(|y| (from..narrow).map(move |x| (x, y)));
        places.map(|(x, y)| picture.at(x, y)).collect::<Vec<u32>>()
    };
    let under = |session: &mut Session| on_narrow(session, FIRST_LINE..FIRST_LINE + LINE, 0);
    let first = under(&mut session);
    assert!(
        first.iter().any(|pixel| *pixel != BACKGROUND),
        "named under the field"
    );
    // Clear of the ring round the field, which ends at 336.
    let right = on_narrow(&mut session, 366..402, 342);
    assert!(
        right.iter().all(|pixel| *pixel == BACKGROUND),
        "and not cut off beside it"
    );
    // On the wide one it is beside the field, and not under it as well.
    assert!(
        beside(&mut session)
            .iter()
            .any(|pixel| *pixel != BACKGROUND),
        "beside, where there is room"
    );
    assert!(!inked(&mut session, FIRST_LINE + LINE / 2), "only there");
    // Its key names the next, there too.
    key_down(&mut session, key::SUPER, true);
    tap(&mut session, key::SPACE);
    key_down(&mut session, key::SUPER, false);
    eventually(&mut session, &mut lock, |session| under(session) != first);
    let second = under(&mut session);
    assert!(
        second.iter().any(|pixel| *pixel != BACKGROUND),
        "the next is named"
    );
}

/// How many rows of the first screen are `colour` at the column `x`.
fn rows_coloured(session: &mut Session, x: i32, colour: u32) -> i32 {
    let picture = session.draw();
    let rows = (0..HEIGHT).filter(|y| picture.at(x, *y) == colour);
    i32::try_from(rows.count()).unwrap()
}

#[test]
fn the_field_is_as_tall_as_the_text_typed_into_it_needs() {
    // At 30pt a line is 50 units, and the field, with its padding and
    // border, 68: inside its border, 66, where it was 34.
    let css = "lock > dialog > input { background: #ff0000; font-size: 30pt; }\n";
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", css)]);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    settle(&mut session, &mut lock);
    let tall = rows_coloured(&mut session, WIDTH / 2 + 40, RED);
    assert!(tall > 60, "the field is {tall} tall");
}

#[test]
fn what_is_said_under_the_field_is_on_lines_as_tall_as_its_text() {
    let css = "lock > dialog { font-size: 30pt; }\n";
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", css)]);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    settle(&mut session, &mut lock);
    let off: Vec<Vec<u32>> = (0..HEIGHT).map(|y| row(&mut session, y)).collect();
    tap(&mut session, key::CAPS_LOCK);
    settle(&mut session, &mut lock);
    let on: Vec<Vec<u32>> = (0..HEIGHT).map(|y| row(&mut session, y)).collect();
    // Only Caps Lock's line changes, as a line is kept for it; drawn
    // whole, it is taller than a line of the built-in size.
    let changed: Vec<usize> = (0..on.len()).filter(|y| on[*y] != off[*y]).collect();
    let (first, last) = (changed[0], changed[changed.len() - 1]);
    let tall = i32::try_from(last - first + 1).unwrap();
    assert!(tall > LINE + 4, "Caps Lock's line is {tall} tall");
}

#[test]
fn what_the_eye_says_is_as_tall_as_its_text() {
    let css = "tooltip { background: #00ff00; font-size: 30pt; }\n";
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", css)]);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    settle(&mut session, &mut lock);
    // The keyboard on the eye has it say what it does, ending where the
    // field does.
    tap(&mut session, key::TAB);
    let at = WIDTH / 2 + 160 - 4;
    eventually(&mut session, &mut lock, |session| {
        rows_coloured(session, at, GREEN) > 0
    });
    settle(&mut session, &mut lock);
    let tall = rows_coloured(&mut session, at, GREEN);
    assert!(tall > 40, "what it says is {tall} tall");
}

#[test]
fn who_keeps_the_machine_awake_is_said_on_lines_as_tall_as_their_text() {
    let there = tempfile::TempDir::new().unwrap();
    let css = "lock > dialog { font-size: 30pt; }\n";
    let mut session = Session::with_config(&[("theme.css", css)]);
    let offered = "held shut-down Firefox: Downloading\nheld shut-down Steam: Updating\n";
    let mut lock = powered(&mut session, there.path(), offered);
    tap(&mut session, key::SHIFT);
    // The last two things drawn, with no buttons offered, are those lines:
    // each whole, taller than a line of the built-in size, and clear of
    // the other.
    eventually(&mut session, &mut lock, |session| {
        let runs = inked_runs(&session.draw());
        let tall = |(top, end): &(i32, i32)| (LINE + 4..2 * LINE).contains(&(end - top));
        runs.len() > 2 && runs[runs.len() - 2..].iter().all(tall)
    });
}

#[test]
fn the_field_is_as_tall_as_its_text_needs_with_the_keyboard_on_it() {
    // Larger only while it is typed into, as it is drawn while it asks.
    let css = "lock > dialog > input { background: #ff0000; }\n\
               lock > dialog > input:focus { font-size: 30pt; }\n";
    let there = tempfile::TempDir::new().unwrap();
    let mut session = Session::with_config(&[("theme.css", css)]);
    let mut lock = awake(&mut session, there.path(), &[Way::Password]);
    settle(&mut session, &mut lock);
    let tall = rows_coloured(&mut session, WIDTH / 2 + 40, RED);
    assert!(tall > 60, "the field is {tall} tall");
}
