use super::*;
use crate::process::Reading;
use crate::system::System;
use omorfos_i18n::TASKS;
use std::io::Write;

/// The words of a Wayland message, as they go over the socket.
fn wire(words: &[u32]) -> Vec<u8> {
    words.iter().flat_map(|word| word.to_ne_bytes()).collect()
}

/// A window reading nothing, but once at the start.
fn setup() -> Setup {
    Setup {
        reads: Reads {
            system: Box::new(System::default),
            processes: Box::new(|| Ok(Reading::default())),
        },
        every: Duration::from_secs(3600),
        warm_up: Duration::from_secs(3600),
        units: Units {
            ticks_per_second: 100,
            page_size: 4096,
        },
        root: PathBuf::from("/"),
        config: None,
        words: Words::in_languages(&TASKS, &[]),
        size: (400, 300),
        away: None,
        still: false,
    }
}

#[test]
fn a_compositor_that_offers_no_window_is_said_to_and_the_window_gives_up() {
    // The compositor here is the other end of the socket, which omorfos,
    // which offers everything, cannot stand in for.
    let (ours, mut theirs) = UnixStream::pair().unwrap();
    let mut window = TaskWindow::new(ours, setup()).unwrap();
    assert!(!window.turn(Duration::ZERO).unwrap(), "nothing said yet");
    assert!(window.places().is_none(), "nor painted");
    // `done`, the event numbered 0, of the callback made third, after the
    // display and the registry, twelve bytes long: nothing was offered
    // before it.
    theirs.write_all(&wire(&[3, 12 << 16, 0])).unwrap();
    let failed = window.turn(Duration::ZERO).unwrap_err();
    assert_eq!(failed.to_string(), MISSING);
}

/// `wl_registry.global`, the event numbered 0 of the registry, the second
/// object: `interface` at `version`, as the global named `name`.
fn global(name: u32, interface: &str, version: u32) -> Vec<u8> {
    let mut text = interface.as_bytes().to_vec();
    text.push(0);
    let length = u32::try_from(text.len()).unwrap();
    text.resize(text.len().next_multiple_of(4), 0);
    // The header, the name, the string's length, the string, the version.
    let size = 8 + 4 + 4 + u32::try_from(text.len()).unwrap() + 4;
    let mut said = wire(&[2, size << 16, name, length]);
    said.extend(text);
    said.extend(wire(&[version]));
    said
}

#[test]
fn a_compositor_that_offers_a_window_is_asked_for_one() {
    // The compositor here is the other end of the socket, as in the test
    // of one that offers none, so that the window is shown, and not, by
    // the same copy of it.
    let (ours, mut theirs) = UnixStream::pair().unwrap();
    let mut window = TaskWindow::new(ours, setup()).unwrap();
    assert!(!window.turn(Duration::ZERO).unwrap());
    // What a window needs, bound as the fourth object to the seventh, and
    // then `done` of the callback made third.
    let mut offered = global(1, "wl_compositor", 4);
    offered.extend(global(2, "wl_shm", 1));
    offered.extend(global(3, "xdg_wm_base", 5));
    offered.extend(global(4, "wp_viewporter", 1));
    offered.extend(wire(&[3, 12 << 16, 0]));
    theirs.write_all(&offered).unwrap();
    assert!(!window.turn(Duration::ZERO).unwrap(), "not given up");
    // Each request is its object, then its size and number, then what it
    // carries: among them, `create_surface`, numbered 0, of the
    // compositor.
    theirs.set_nonblocking(true).unwrap();
    let mut said = Vec::new();
    let mut chunk = vec![0; 1 << 16];
    while let Ok(read) = theirs.read(&mut chunk)
        && read > 0
    {
        said.extend_from_slice(&chunk[..read]);
    }
    let word = |at: usize| u32::from_ne_bytes(said[at..at + 4].try_into().unwrap());
    let mut asked = Vec::new();
    let mut at = 0;
    while at < said.len() {
        asked.push((word(at), word(at + 4) & 0xffff));
        at += usize::try_from(word(at + 4) >> 16).unwrap();
    }
    assert!(asked.contains(&(4, 0)), "a surface asked for: {asked:?}");
}

#[test]
fn a_compositor_slow_to_read_is_waited_for_and_not_taken_for_gone() {
    // The compositor here is the other end of the socket, which omorfos,
    // which reads what it is sent, cannot stand in for.
    let (ours, mut theirs) = UnixStream::pair().unwrap();
    let mut window = TaskWindow::new(ours, setup()).unwrap();
    assert!(!window.turn(Duration::ZERO).unwrap());
    // `xdg_wm_base` offered, which the window binds as its fourth object,
    // after the display, the registry and the callback of its sync.
    theirs.write_all(&global(1, "xdg_wm_base", 1)).unwrap();
    assert!(!window.turn(Duration::ZERO).unwrap());
    assert_eq!(window.out, PollFlags::empty());
    // Pinged and pinged, it answers each, as it is to; and what it answers
    // is not read, until the socket takes no more.
    let pings = wire(&[4, 12 << 16, 7]).repeat(64);
    let mut turns = 0;
    while window.out.is_empty() {
        assert!(turns < 10_000, "the socket never filled");
        theirs.write_all(&pings).unwrap();
        assert!(!window.turn(Duration::ZERO).unwrap(), "not given up");
        turns += 1;
    }
    assert_eq!(window.out, PollFlags::OUT, "to be woken when it can write");
    assert!(!window.turn(Duration::ZERO).unwrap(), "still waiting");
    // Read at last, what was left is written, and it waits for that no
    // more.
    theirs.set_nonblocking(true).unwrap();
    let mut said = vec![0; 1 << 16];
    while theirs.read(&mut said).is_ok_and(|read| read > 0) {}
    assert!(!window.turn(Duration::ZERO).unwrap());
    assert_eq!(window.out, PollFlags::empty());
}

#[test]
fn the_look_when_the_screens_go_off_and_reduced_motion_are_the_users_configuration_or_omorfos_own()
{
    let directory = tempfile::tempdir().unwrap();
    let config = directory.path().join("omorfos");
    std::fs::create_dir_all(&config).unwrap();
    std::fs::write(config.join("theme.css"), "table { background: #ff0000; }\n").unwrap();
    let yaml = "idle: { screen_off: 30 }\nappearance: { reduce_motion: true }\n";
    std::fs::write(config.join("config.yaml"), yaml).unwrap();
    let home = directory.path().to_str().unwrap().to_owned();
    let variable = |name: &str| (name == "XDG_CONFIG_HOME").then(|| home.clone());
    let ground = |theme: &Theme| {
        let style = theme.style(omorfos_config::Part::Table, omorfos_config::States::NONE);
        style.background
    };
    let (config, idle, still) = configured(&variable);
    let store = config.unwrap();
    assert_eq!(
        ground(&store.current().theme),
        omorfos_config::Color::rgb(0xff, 0, 0)
    );
    assert_eq!(idle.screen_off, 30);
    assert!(still, "motion reduced");
    let (config, idle, still) = configured(&|_| None);
    assert!(config.is_none(), "nothing to follow");
    assert_eq!(idle, Idle::default());
    assert!(!still);
}

#[test]
fn a_configuration_that_cannot_be_watched_is_said_to_be_looked_at_each_second_once() {
    // Under a file, so that it cannot be watched, as where the user may
    // have no more watchers.
    let directory = tempfile::tempdir().unwrap();
    let above = directory.path().join("above");
    std::fs::write(&above, "").unwrap();
    let (ours, _theirs) = UnixStream::pair().unwrap();
    let config = Some(Store::open_in_session(above.join("omorfos"), None));
    let mut window = TaskWindow::new(ours, Setup { config, ..setup() }).unwrap();
    let why = window.unwatched();
    assert!(why.is_some());
    assert!(window.unwatched().is_none(), "said once");
    let mut said = Vec::new();
    say_unwatched(&mut said, why);
    let said = String::from_utf8(said).unwrap();
    assert!(said.starts_with("omorfos-tasks: "), "{said}");
    assert!(said.contains("looked at each second"), "{said}");
    let mut nothing = Vec::new();
    say_unwatched(&mut nothing, None);
    assert!(nothing.is_empty(), "where it is watched");
}

#[test]
fn the_user_is_away_a_second_before_the_screens_go_off_and_never_where_they_never_do() {
    assert_eq!(away(600), Some(Duration::from_secs(599)));
    assert_eq!(away(2), Some(Duration::from_secs(1)));
    assert_eq!(
        away(1),
        Some(Duration::from_secs(1)),
        "never less than a second"
    );
    assert_eq!(away(0), None);
}

#[test]
fn the_window_waits_as_long_as_its_configuration_lets_it_and_without_end_where_it_says_none() {
    assert_eq!(waiting(None), None);
    let told = waiting(Some(Duration::from_millis(1250))).unwrap();
    assert_eq!((told.tv_sec, told.tv_nsec), (1, 250_000_000));
    let longest = waiting(Some(Duration::MAX)).unwrap();
    assert_eq!(longest.tv_sec, i64::MAX, "as long as it can be told");
}

#[test]
fn the_window_sleeps_on_its_configuration_while_it_is_watched_and_on_its_readings_while_not() {
    use std::os::fd::AsRawFd;
    let (reader, _writer) = io::pipe().unwrap();
    let readings = reader.as_fd();
    let fallen_back = |theming: Option<&Theming>| awaited(theming, readings).as_raw_fd();
    assert_eq!(fallen_back(None), readings.as_raw_fd(), "nothing followed");
    let directory = tempfile::tempdir().unwrap();
    let (watched, _) = Theming::follow(Store::open_in_session(directory.path(), None));
    let watching = watched.as_fd().unwrap().as_raw_fd();
    assert_ne!(watching, readings.as_raw_fd());
    assert_eq!(fallen_back(Some(&watched)), watching, "its watcher");
    // Not made yet, and so not watched, but looked at each second.
    let (unwatched, _) = Theming::follow(Store::open_in_session(
        directory.path().join("nowhere"),
        None,
    ));
    assert!(unwatched.as_fd().is_none());
    assert_eq!(fallen_back(Some(&unwatched)), readings.as_raw_fd());
}

#[test]
fn a_wait_the_kernel_refuses_is_a_failure_and_not_taken_for_a_wake_up() {
    let (reader, _writer) = io::pipe().unwrap();
    let mut sources = [PollFd::new(&reader, PollFlags::IN)];
    // More nanoseconds than there are in a second, which the kernel refuses.
    let wrong = Timespec {
        tv_sec: 0,
        tv_nsec: 1_000_000_000,
    };
    let refused = sleep(&mut sources, Some(&wrong)).unwrap_err();
    assert_eq!(refused.kind(), io::ErrorKind::InvalidInput, "{refused}");
    let said = refused.to_string();
    assert!(said.starts_with("waiting for something to do: "), "{said}");
    let at_once = Timespec::default();
    assert!(
        sleep(&mut sources, Some(&at_once)).is_ok(),
        "nothing to wait for"
    );
}

#[test]
fn a_pace_chosen_in_the_window_is_read_at_from_then_on() {
    let (ours, _theirs) = UnixStream::pair().unwrap();
    let mut window = TaskWindow::new(ours, setup()).unwrap();
    // Read once at the start, and then not for an hour; until every two
    // seconds is chosen, as every second is at first, when the next is
    // read two seconds after the first.
    let read = |window: &mut TaskWindow, count: u64| {
        let started = Instant::now();
        while window.readings() < count && started.elapsed() < Duration::from_secs(30) {
            window.turn(Duration::ZERO).unwrap();
            std::thread::sleep(Duration::from_millis(10));
        }
        window.readings()
    };
    assert_eq!(read(&mut window, 1), 1);
    window.app.pane.pace_at(1);
    assert_eq!(read(&mut window, 2), 2);
}
