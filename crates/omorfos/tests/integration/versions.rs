//! New versions of the programs that come with omorfos, taken up as they
//! are installed, without logging in again.
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::fs;
use std::io::Write;
use std::os::fd::AsFd;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use omorfos::{Input, Roles};
use omorfos_ipc::hold::{Told, Word};
use omorfos_ipc::relay::{self, Hand};
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_shell_v1::Layer;
use wayland_protocols_wlr::layer_shell::v1::client::zwlr_layer_surface_v1::{
    Anchor, KeyboardInteractivity,
};

use crate::common::{LayerShape, Session, runnable};
use crate::hold::hold;
use crate::relayed::{Relayed, relayed};
use crate::windows::{GREEN, RED};

/// Installs at `path`, as installing does, by putting a new file in the
/// place of the old, a program that stands in for one that runs for the
/// whole session. Started, it writes `version` to the file `marks` beside
/// the session's socket; asked to end, it writes `e` and ends; and it ends
/// as the compositor does, when what it was given to speak to it through
/// closes. That is kept apart first, as the shell gives what it runs in
/// the background nothing to read.
fn install(path: &Path, marks: &str, version: &str) {
    let script = format!(
        "#!/bin/sh\n\
         marks=\"$(dirname \"$OMORFOS_SOCKET\")/{marks}\"\n\
         printf '%s' '{version}' >> \"$marks\"\n\
         trap 'kill $!; printf e >> \"$marks\"; exit 0' TERM\n\
         exec 3<&0\n\
         cat <&3 >/dev/null &\n\
         wait\n"
    );
    written(path, &script);
}

/// Puts `script` at `path`, as a new file in the place of any old one,
/// written by a process of its own: one written by this process may not
/// start while another test is starting a program, which holds a copy of
/// every descriptor of this process for a while, the one it was written
/// through among them ("Text file busy").
fn written(path: &Path, script: &str) {
    let mut writer = Command::new("sh")
        .args([
            "-c",
            "cat > \"$1.new\" && chmod 755 \"$1.new\" && mv \"$1.new\" \"$1\"",
            "sh",
        ])
        .arg(path)
        .stdin(Stdio::piped())
        .spawn()
        .unwrap();
    let input = writer.stdin.take();
    input.unwrap().write_all(script.as_bytes()).unwrap();
    assert!(writer.wait().unwrap().success());
}

/// A session listening where the stand-ins leave their marks, and what
/// reads the marks left in `name`.
fn session(config: &[(&str, &str)]) -> (Session, impl Fn(&str) -> String + use<>) {
    let mut session = Session::with_config(config);
    session.listen();
    let directory = session.config.path().to_owned();
    let marks = move |name: &str| fs::read_to_string(directory.join(name)).unwrap_or_default();
    (session, marks)
}

/// The processes running the program at `path`, each with the one that
/// started it: a stand-in's shell names its script in its command line,
/// and so does a copy of it the shell has made and not yet replaced.
fn running(path: &Path) -> Vec<(u32, u32)> {
    let wanted = path.as_os_str().as_bytes();
    let processes = fs::read_dir("/proc").unwrap().filter_map(Result::ok);
    let found = processes.filter_map(|process| {
        let number = process.file_name().to_str()?.parse().ok()?;
        let line = fs::read(process.path().join("cmdline")).ok()?;
        line.split(|byte| *byte == 0)
            .any(|word| word == wanted)
            .then_some(())?;
        // Its parent is the second field past its name, which is in
        // parentheses and may hold spaces.
        let stat = fs::read_to_string(process.path().join("stat")).ok()?;
        let parent = stat
            .rsplit_once(')')?
            .1
            .split_whitespace()
            .nth(1)?
            .parse()
            .ok()?;
        Some((number, parent))
    });
    found.collect()
}

/// A stand-in for a version of the compositor that starts: run, as it is
/// to be checked, it leaves its process's number beside itself, and ends,
/// as a program may, a moment later and as another.
const STARTS: &str = "#!/bin/sh\nprintf '%s\\n' $$ >> \"$0.checked\"\nexec sleep 0.1\n";

/// Steps `session` until the compositor has run its new version at `own`,
/// a stand-in that [`STARTS`], to check it, and collected it once it
/// ended: a process that has ended is in `/proc` until then, but with
/// nothing in its command line from as it begins to end.
#[track_caller]
fn checked(session: &mut Session, own: &Path) {
    let mark = own.with_extension("checked");
    let collected = |number: &str| !Path::new("/proc").join(number).exists();
    // Not as `Session::eventually` waits, which moves the clock on: what is
    // tested here counts how long the session has been quiet.
    for _ in 0..5000 {
        session.step();
        let checks = fs::read_to_string(&mark).unwrap_or_default();
        if !checks.is_empty() && checks.lines().all(collected) {
            session.step();
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    unreachable!("the new version was never checked");
}

/// A directory for programs, and where in it the one called `name` is.
fn place(name: &str) -> (tempfile::TempDir, PathBuf) {
    let place = tempfile::TempDir::new().unwrap();
    let path = place.path().join(name);
    (place, path)
}

#[test]
fn a_new_version_of_the_panel_is_started_once_the_one_before_has_ended() {
    let (mut session, marks) = session(&[]);
    let (_place, panel) = place("omorfos-panel");
    install(&panel, "panel", "1");
    session.compositor_mut().set_panel(&panel);
    session.compositor_mut().autostart();
    session.eventually(|_| marks("panel") == "1");
    install(&panel, "panel", "2");
    // The one before is asked to end, and the new one started after it.
    session.eventually(|_| marks("panel") == "1e2");
    session.advance(Duration::from_secs(5));
    assert_eq!(marks("panel"), "1e2", "and that is all");
    assert_eq!(session.compositor().problems(), [] as [&str; 0]);
}

#[test]
fn a_new_keeper_takes_over_before_the_one_before_is_ended() {
    let (mut session, marks) = session(&[]);
    let (_place, keeper) = place("omorfos-clipboard");
    install(&keeper, "keeper", "1");
    session.compositor_mut().set_keeper(&keeper);
    session.compositor_mut().autostart();
    session.eventually(|_| marks("keeper") == "1");
    let before: Vec<u32> = running(&keeper).iter().map(|(number, _)| *number).collect();
    install(&keeper, "keeper", "2");
    // The new one is started, and the one before ended a while later on the
    // compositor's clock, for the new one to have taken what the old keeps.
    // Here that clock runs far faster than the new one takes to start, so
    // it is held once the new one has been started until it has left its
    // mark: what is checked is the order the compositor does things in.
    let new = |(number, parent): &(u32, u32)| !before.contains(number) && !before.contains(parent);
    session.eventually(|_| running(&keeper).iter().any(new));
    let by = Instant::now() + Duration::from_secs(10);
    while marks("keeper") != "12" {
        assert!(Instant::now() < by, "{:?}", marks("keeper"));
        std::thread::sleep(Duration::from_millis(1));
    }
    session.eventually(|_| marks("keeper") == "12e");
}

/// The keepers running the program at `path`: not a copy one of them has
/// made of itself and not yet replaced.
fn keepers(path: &Path) -> Vec<u32> {
    let running = running(path);
    let numbers: Vec<u32> = running.iter().map(|(number, _)| *number).collect();
    let own = running
        .iter()
        .filter(|(_, parent)| !numbers.contains(parent));
    own.map(|(number, _)| *number).collect()
}

#[test]
fn a_compositor_started_anew_as_a_new_keeper_takes_over_leaves_one_keeper_running() {
    let relayed = Relayed::new();
    let (_place, keeper) = place("omorfos-clipboard");
    install(&keeper, "keeper", "1");
    let (mut first, first_holder) =
        relayed.compositor_with(|session| session.compositor_mut().set_keeper(&keeper));
    first.compositor_mut().autostart();
    first.eventually(|_| keepers(&keeper).len() == 1);
    // A new version installed, as with the compositor's own, which starts
    // it anew (#236): the new keeper is started, and the one before left
    // running a while for it to take what that one keeps; the compositor
    // goes in that while. The new version is taken up once it has settled,
    // a second on the compositor's clock, and the one before ended three
    // after: the clock is moved on by a little at a time to between them.
    install(&keeper, "keeper", "2");
    let mut moved = Duration::ZERO;
    for _ in 0..5000 {
        if moved < Duration::from_millis(1500) {
            first.advance(Duration::from_millis(100));
            moved += Duration::from_millis(100);
        }
        first.step();
        if keepers(&keeper).len() == 2 {
            break;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
    assert_eq!(
        keepers(&keeper).len(),
        2,
        "the new one started beside the old"
    );
    drop((first, first_holder));
    relayed.step();
    relayed.step();

    let (mut second, _holder) =
        relayed.compositor_with(|session| session.compositor_mut().set_keeper(&keeper));
    second.compositor_mut().autostart();
    let by = Instant::now() + Duration::from_secs(10);
    while keepers(&keeper).len() != 1 && Instant::now() < by {
        second.advance(Duration::from_millis(100));
        std::thread::sleep(Duration::from_millis(1));
    }
    let left = keepers(&keeper);
    for process in &left {
        let _ = Command::new("kill").arg(process.to_string()).status();
    }
    assert_eq!(
        left.len(),
        1,
        "one keeper, whatever the compositor before was doing"
    );
}

/// Moves `session`'s clock on by `by`, a little at a time, as the keepers
/// it starts and ends come and go.
fn waited(session: &mut Session, by: Duration) {
    let mut moved = Duration::ZERO;
    while moved < by {
        session.advance(Duration::from_millis(100));
        moved += Duration::from_millis(100);
        std::thread::sleep(Duration::from_millis(5));
    }
}

/// Ends each keeper left running at `keeper`, and says which they were.
fn ended(keeper: &Path) -> Vec<u32> {
    let left = keepers(keeper);
    for process in &left {
        let _ = Command::new("kill").arg(process.to_string()).status();
    }
    left
}

/// Starts a compositor through `relayed` with the keeper at `keeper`, and
/// then ends it, leaving the keeper it started with the relay, named.
fn kept_by_one_gone(relayed: &Relayed, keeper: &Path) {
    let (mut first, first_holder) =
        relayed.compositor_with(|session| session.compositor_mut().set_keeper(keeper));
    first.compositor_mut().autostart();
    first.eventually(|_| keepers(keeper).len() == 1);
    drop((first, first_holder));
    relayed.step();
    relayed.step();
}

#[test]
fn a_new_keeper_a_compositor_started_anew_starts_is_kept() {
    let relayed = Relayed::new();
    let (_place, keeper) = place("omorfos-clipboard");
    install(&keeper, "keeper", "1");
    kept_by_one_gone(&relayed, &keeper);
    let before = keepers(&keeper);
    let (mut second, _holder) =
        relayed.compositor_with(|session| session.compositor_mut().set_keeper(&keeper));
    second.compositor_mut().autostart();
    waited(&mut second, Duration::from_secs(1));
    // Taken up by this compositor, which did not start the one before: the
    // new one it starts comes to it as the one before did, by its role.
    install(&keeper, "keeper", "2");
    waited(&mut second, Duration::from_secs(8));
    let problems = second.compositor().problems().len();
    let left = ended(&keeper);
    assert_eq!(left.len(), 1, "one keeper");
    assert!(!before.contains(&left[0]), "the new one");
    assert_eq!(problems, 0, "never ended as a spare");
}

#[test]
fn a_compositor_started_anew_whose_keeper_has_gone_starts_one_and_keeps_it() {
    let relayed = Relayed::new();
    let (_place, keeper) = place("omorfos-clipboard");
    install(&keeper, "keeper", "1");
    kept_by_one_gone(&relayed, &keeper);
    // Ended by hand while there was no compositor, but named still.
    ended(&keeper);
    let by = Instant::now() + Duration::from_secs(10);
    while !keepers(&keeper).is_empty() && Instant::now() < by {
        relayed.step();
        std::thread::sleep(Duration::from_millis(1));
    }
    let (mut second, _holder) =
        relayed.compositor_with(|session| session.compositor_mut().set_keeper(&keeper));
    second.compositor_mut().autostart();
    waited(&mut second, Duration::from_secs(8));
    let problems = second.compositor().problems().len();
    let left = ended(&keeper);
    assert_eq!(left.len(), 1, "one keeper");
    assert_eq!(problems, 0, "never ended as a spare");
}

#[test]
fn what_shares_a_screen_or_asks_for_a_secret_is_left_until_it_no_longer_does() {
    let (mut session, marks) = session(&[]);
    let (_place, portal) = place("xdg-desktop-portal-omorfos");
    let asker = portal.with_file_name("omorfos-ask");
    install(&portal, "portal", "1");
    install(&asker, "asker", "1");
    session.compositor_mut().set_portal(&portal);
    session.compositor_mut().set_asker(&asker);
    session.compositor_mut().autostart();
    session.eventually(|_| marks("portal") == "1" && marks("asker") == "1");

    // A screen shared, and a secret asked for.
    let mut camera = session.connect_as(Roles::CAPTURE);
    let taking = camera.capture(0, false);
    session.roundtrip(&mut camera);
    let mut prompt = session.connect_as(Roles::ASK);
    let shape = LayerShape {
        layer: Layer::Overlay,
        anchor: Anchor::empty(),
        size: (100, 50),
        exclusive_zone: 0,
        keyboard: KeyboardInteractivity::Exclusive,
    };
    let (surface, role) = session.open_layer(&mut prompt, &shape, (100, 50), GREEN);
    install(&portal, "portal", "2");
    install(&asker, "asker", "2");
    session.advance(Duration::from_secs(3));
    session.advance(Duration::from_secs(3));
    assert_eq!((marks("portal"), marks("asker")), ("1".into(), "1".into()));

    // Once the sharing stops, the portal's is taken up; once the prompt
    // goes, the agent's.
    taking.destroy();
    camera.finish_capturing();
    session.roundtrip(&mut camera);
    session.eventually(|_| marks("portal") == "1e2");
    assert_eq!(marks("asker"), "1");
    role.destroy();
    surface.destroy();
    session.roundtrip(&mut prompt);
    session.eventually(|_| marks("asker") == "1e2");
}

#[test]
fn one_given_up_on_is_started_again_by_its_new_version_unless_turned_off() {
    let off = "wallpaper: { enabled: false }\n";
    let (mut session, marks) = session(&[("config.yaml", off)]);
    let (_place, panel) = place("omorfos-panel");
    let wallpaper = panel.with_file_name("omorfos-wallpaper");
    // One that fails as soon as it starts, as long as it is tried.
    let failing = "#!/bin/sh\nprintf f >> \"$(dirname \"$OMORFOS_SOCKET\")/panel\"\nexit 1\n";
    written(&panel, failing);
    install(&wallpaper, "wallpaper", "1");
    session.compositor_mut().set_panel(&panel);
    session.compositor_mut().set_wallpaper(&wallpaper);
    session.compositor_mut().autostart();
    session.eventually(|session| {
        let problems = session.compositor().problems();
        problems
            .iter()
            .any(|problem| problem.contains("keeps stopping"))
    });
    assert_eq!(marks("panel"), "ffff");
    // Its new version is started, though the one before was given up on.
    install(&panel, "panel", "2");
    install(&wallpaper, "wallpaper", "2");
    session.eventually(|_| marks("panel") == "ffff2");
    session.advance(Duration::from_secs(2));
    assert_eq!(marks("wallpaper"), "", "never started, as it is off");
}

#[test]
fn a_new_version_of_the_compositor_itself_is_said_to_need_logging_in_again() {
    let (mut session, _) = session(&[]);
    let (_place, own) = place("omorfos");
    written(&own, "one");
    session.compositor_mut().set_own(&own);
    session.compositor_mut().autostart();
    written(&own, STARTS);
    let said = |session: &Session| {
        let problems = session.compositor().problems();
        let said = problems
            .iter()
            .filter(|problem| problem.contains("log in again"));
        said.count()
    };
    session.eventually(|session| said(session) == 1);
    // Once, however often it is installed.
    written(&own, STARTS);
    session.advance(Duration::from_secs(2));
    assert_eq!(said(&session), 1);
}

/// Has the compositor of `session` hear of its own program, at a place of
/// its own, and then of its new version; returns where it is.
pub(crate) fn updated(session: &mut Session) -> (tempfile::TempDir, PathBuf) {
    let (place, own) = place("omorfos");
    written(&own, "one");
    session.compositor_mut().set_own(&own);
    session.compositor_mut().autostart();
    written(&own, STARTS);
    // Heard of as the compositor next looks, and settled a second on; then
    // checked.
    session.advance(Duration::from_secs(2));
    session.advance(Duration::from_secs(2));
    checked(session, &own);
    (place, own)
}

#[test]
fn a_new_version_of_the_compositor_that_does_not_start_is_said_not_to_and_not_taken_up() {
    let mut session = Session::new();
    let (_holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    let (_place, own) = place("omorfos");
    written(&own, STARTS);
    session.compositor_mut().set_own(&own);
    session.compositor_mut().autostart();
    let said = |session: &Session| {
        let problems = session.compositor().problems();
        let said = problems
            .iter()
            .filter(|problem| problem.contains("does not start"));
        said.count()
    };
    // One that fails as it starts, and one that is no program at all.
    for (broken, times) in [("#!/bin/sh\nexit 1\n", 1), ("not a program", 2)] {
        written(&own, broken);
        session.advance(Duration::from_secs(2));
        session.advance(Duration::from_secs(2));
        session.eventually(|session| said(session) == times);
        session.advance(Duration::from_secs(10));
        assert!(
            !session.compositor().stepping_down(),
            "the one running stays"
        );
    }
    // One whose check has not ended as another is installed is let go of;
    // the other, which starts, is taken up.
    written(
        &own,
        "#!/bin/sh\nprintf x >> \"$0.waiting\"\nexec sleep 30\n",
    );
    session.advance(Duration::from_secs(2));
    session.advance(Duration::from_secs(2));
    let waiting = own.with_extension("waiting");
    session.eventually(|_| waiting.exists());
    written(&own, STARTS);
    session.advance(Duration::from_secs(2));
    session.advance(Duration::from_secs(2));
    checked(&mut session, &own);
    session.eventually(|session| session.compositor().stepping_down());
}

#[test]
fn under_a_relay_the_compositors_new_version_is_taken_up_once_the_user_is_still_a_while() {
    let mut session = Session::new();
    let (mut holder, relays, _, _socket) = relayed(&mut session);
    let _own = updated(&mut session);
    session.advance(Duration::from_secs(10));
    assert!(
        !session.compositor().stepping_down(),
        "not before the relay has handed over all it kept"
    );
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    session.eventually(|session| session.compositor().stepping_down());
    session.step();
    let said = holder.said();
    assert!(said.contains(&Word::SteppingDown), "{said:?}");
    assert!(!said.contains(&Word::Updated), "the session was not in use");
    let problems = session.compositor().problems();
    assert!(
        !problems.iter().any(|problem| problem.contains("log in")),
        "{problems:?}"
    );
}

#[test]
fn a_fullscreen_window_holds_the_compositors_new_version_back_until_it_has_waited_its_time() {
    let (mut session, _) = session(&[("config.yaml", "update:\n  wait: 30\n")]);
    let (mut holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    let mut client = session.connect();
    let window = session.open(&mut client, "player", (200, 100), RED);
    window.role.set_fullscreen(None);
    session.roundtrip(&mut client);
    session.roundtrip(&mut client);
    let _own = updated(&mut session);
    session.advance(Duration::from_secs(20));
    assert!(
        !session.compositor().stepping_down(),
        "a film is being watched"
    );
    session.advance(Duration::from_secs(10));
    assert!(
        session.compositor().stepping_down(),
        "as long as it may wait"
    );
    session.step();
    let said = holder.said();
    let at = |word| said.iter().position(|said| *said == word);
    assert!(
        at(Word::Updated) < at(Word::SteppingDown) && at(Word::Updated).is_some(),
        "the next is to say so, which a holder that does not know the word passes over: {said:?}"
    );
}

#[test]
fn windows_tiled_side_by_side_do_not_hold_the_compositors_new_version_back() {
    let (mut session, _) = session(&[("config.yaml", "update:\n  wait: 30\n")]);
    let (_holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    let mut client = session.connect();
    let _editor = session.open(&mut client, "editor", (200, 100), RED);
    let half = omorfos_config::Half::Left;
    session
        .compositor_mut()
        .perform(&omorfos_config::Action::Tile(half));
    session.roundtrip(&mut client);
    let _terminal = session.open(&mut client, "terminal", (200, 100), GREEN);
    session.roundtrip(&mut client);
    let _own = updated(&mut session);
    // Taken up once the user is still, as with no window, not held back
    // for as long as a film may hold it.
    session.advance(Duration::from_secs(20));
    assert!(
        session.compositor().stepping_down(),
        "two windows side by side are not a film"
    );
}

#[test]
fn sound_playing_holds_the_compositors_new_version_back_until_it_stops() {
    let (mut session, _) = session(&[]);
    let (_holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    // What watches PipeWire says this process plays sound, and then, once
    // told to, that nothing does.
    let folder = session.config.path().to_owned();
    let script = format!(
        "#!/bin/sh\n\
         printf 'playing %s\\n.\\n' $PPID\n\
         : > '{folder}/said'\n\
         while [ -d '{folder}' ] && [ ! -e '{folder}/quiet' ]; do sleep 0.01; done\n\
         printf '.\\n'\n\
         : > '{folder}/said quiet'\n\
         while [ -d '{folder}' ]; do sleep 0.01; done\n",
        folder = folder.display()
    );
    let watcher = folder.join("watcher");
    runnable(&watcher, &script);
    session.compositor_mut().set_recorder(watcher);
    let (_place, own) = place("omorfos");
    written(&own, STARTS);
    session.compositor_mut().set_own(&own);
    session.compositor_mut().autostart();
    // Heard to play before the new version is installed: waiting moves
    // the clock on, and the session is quiet meanwhile.
    session.eventually(|_| folder.join("said").exists());
    session.step();
    written(&own, STARTS);
    session.advance(Duration::from_secs(2));
    session.advance(Duration::from_secs(2));
    checked(&mut session, &own);
    session.advance(Duration::from_secs(10));
    assert!(!session.compositor().stepping_down(), "music is playing");
    fs::write(folder.join("quiet"), "").unwrap();
    session.eventually(|_| folder.join("said quiet").exists());
    session.eventually(|session| session.compositor().stepping_down());
}

#[test]
fn a_compositor_started_for_its_new_version_taken_up_regardless_says_so() {
    let mut session = Session::new();
    let told = Told {
        updated: true,
        ..Told::default()
    };
    let (_holder, _) = hold(&mut session, &told);
    session.step();
    let said = |session: &Session| {
        let events = session.compositor().events();
        events.filter(|event| event.contains("updated")).count()
    };
    assert_eq!(said(&session), 1);
    session.step();
    assert_eq!(said(&session), 1, "once");
}

#[test]
fn the_compositors_new_version_waits_while_the_screens_are_off_for_the_user_to_be_back() {
    let config = "idle: { screen_off: 10 }\nupdate: { wait: 30 }\n";
    let (mut session, _) = session(&[("config.yaml", config)]);
    let (_holder, relays, _, _socket) = relayed(&mut session);
    relay::send(relays.as_fd(), &Hand::Kept, &[]).unwrap();
    // Away, as at night, while it is installed.
    session.step();
    session.advance(Duration::from_secs(11));
    assert!(!session.compositor().screens_on());
    let _own = updated(&mut session);
    session.advance(Duration::from_secs(60));
    assert!(
        !session.compositor().stepping_down(),
        "the next would turn the screens on"
    );
    session
        .compositor_mut()
        .input(Input::Motion { x: 10.0, y: 10.0 }, 0);
    session.step();
    assert!(!session.compositor().stepping_down(), "the user is back");
    session.advance(Duration::from_secs(5));
    assert!(session.compositor().stepping_down());
}
