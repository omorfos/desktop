//! The relay as the holder, the compositor and programs meet it: what it
//! is handed, who it hands on, and what it passes between them.
#![expect(
    clippy::disallowed_methods,
    reason = "a test ends with its threads, and one that cannot be started fails it"
)]
#![expect(
    clippy::unwrap_used,
    reason = "test support code fails the test on any error"
)]

use std::assert_matches;
use std::io::{Read, Write};
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use omorfos_ipc::relay::{self, Hand, Program, Received, Started};
use omorfos_relay::Relay;
use tempfile::TempDir;

/// The longest a step waits.
const STEP: Duration = Duration::from_millis(20);

/// A relay, and what the holder and the compositor would have of it.
struct Held {
    relay: Relay,
    holder: OwnedFd,
    socket: PathBuf,
    said: Vec<u8>,
    _directory: TempDir,
}

impl Held {
    /// A relay the holder has handed the socket to, and no compositor yet.
    fn new() -> Self {
        let (holder, relays) = relay::pair().unwrap();
        let directory = TempDir::new().unwrap();
        let socket = directory.path().join("wayland-1");
        let listener = UnixListener::bind(&socket).unwrap();
        relay::send(holder.as_fd(), &Hand::Socket, &[listener.as_fd()]).unwrap();
        let mut held = Self {
            relay: Relay::new(relays),
            holder,
            socket,
            said: Vec::new(),
            _directory: directory,
        };
        held.step();
        held
    }

    /// Hands the relay a compositor, and returns the compositor's end.
    fn compositor(&mut self) -> OwnedFd {
        let (relays, compositor) = relay::pair().unwrap();
        relay::send(self.holder.as_fd(), &Hand::Compositor, &[relays.as_fd()]).unwrap();
        self.step();
        compositor
    }

    /// Steps the relay once. Returns whether it goes on.
    fn step(&mut self) -> bool {
        self.relay.step(Some(STEP), &mut self.said)
    }

    /// Steps the relay until `done` says so, or a second has gone.
    fn until(&mut self, mut done: impl FnMut(&mut Self) -> bool) {
        let by = Instant::now() + Duration::from_secs(1);
        while !done(self) {
            assert!(Instant::now() < by, "never came about");
            self.step();
        }
    }

    /// The next record the relay hands `compositor` with a connection: not
    /// the words that it has handed every program it kept, and that they
    /// are ready.
    fn handed(&mut self, compositor: &OwnedFd) -> Received {
        let mut handed = None;
        self.until(|_| {
            handed = relay::receive(compositor.as_fd()).unwrap();
            handed
                .as_ref()
                .is_some_and(|handed| !matches!(handed.hand, Some(Hand::Kept | Hand::Ready)))
        });
        handed.unwrap()
    }

    /// A program that connects, and the compositor's end of its connection,
    /// with who the relay said it is.
    fn connect(&mut self, compositor: &OwnedFd) -> (UnixStream, UnixStream, Program) {
        let program = UnixStream::connect(&self.socket).unwrap();
        let handed = self.handed(compositor);
        let who = if let Some(Hand::Program(who)) = handed.hand {
            Some(who)
        } else {
            None
        };
        let connection = UnixStream::from(handed.fds.into_iter().next().unwrap());
        connection.set_nonblocking(true).unwrap();
        (program, connection, who.unwrap())
    }
}

/// How the relay names the programs these tests are: this process.
fn named() -> String {
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_string_lossy().into_owned();
    format!("{name}, process {}", std::process::id())
}

/// `wl_display.get_registry`, as the object 2.
fn get_registry() -> Vec<u8> {
    let mut bytes = 1_u32.to_ne_bytes().to_vec();
    bytes.extend((12_u32 << 16 | 1).to_ne_bytes());
    bytes.extend(2_u32.to_ne_bytes());
    bytes
}

/// What a program sends to fill everything between it and the compositor:
/// a registry, the compositor bound, a surface, and that surface committed
/// again and again, which makes nothing, more than a megabyte of it.
fn flood() -> Vec<u8> {
    let message = |object: u32, opcode: u32, arguments: &[u32]| {
        let size = u32::try_from(8 + 4 * arguments.len()).unwrap();
        let mut bytes = object.to_ne_bytes().to_vec();
        bytes.extend((size << 16 | opcode).to_ne_bytes());
        bytes.extend(arguments.iter().flat_map(|argument| argument.to_ne_bytes()));
        bytes
    };
    let mut bytes = get_registry();
    // wl_registry.bind of wl_compositor, as the object 3: its name, then
    // "wl_compositor" as a string, its version and its number.
    let mut bind = vec![1];
    bind.push(14);
    bind.extend(
        b"wl_compositor\0\0\0"
            .chunks(4)
            .map(|word| u32::from_ne_bytes(word.try_into().unwrap())),
    );
    bind.extend([6, 3]);
    bytes.extend(message(2, 0, &bind));
    bytes.extend(message(3, 0, &[4]));
    for _ in 0..200_000 {
        bytes.extend(message(4, 6, &[]));
    }
    bytes
}

/// Reads from `from` until `wanted` bytes have come, stepping `held` while
/// nothing has.
fn read(held: &mut Held, from: &mut UnixStream, wanted: usize) -> Vec<u8> {
    let mut bytes = Vec::new();
    held.until(|_| {
        let mut chunk = [0; 64];
        if let Ok(read) = from.read(&mut chunk) {
            bytes.extend_from_slice(&chunk[..read]);
        }
        bytes.len() >= wanted
    });
    bytes
}

#[test]
fn a_program_that_connects_is_handed_to_the_compositor_with_who_it_is() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_program, _connection, who) = held.connect(&compositor);
    let expected = Program {
        pid: std::process::id(),
        uid: rustix::process::getuid().as_raw(),
        gid: rustix::process::getgid().as_raw(),
        number: Some(1),
    };
    assert_eq!(who, expected);
    assert_eq!(held.relay.programs(), 1);
}

#[test]
fn what_a_program_and_the_compositor_send_each_other_is_passed_on() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, _) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    program.write_all(&get_registry()).unwrap();
    assert_eq!(read(&mut held, &mut connection, 12), get_registry());

    // wl_display.delete_id, back.
    let mut deleted = 1_u32.to_ne_bytes().to_vec();
    deleted.extend((12_u32 << 16 | 1).to_ne_bytes());
    deleted.extend(9_u32.to_ne_bytes());
    connection.write_all(&deleted).unwrap();
    assert_eq!(read(&mut held, &mut program, 12), deleted);
}

#[test]
fn a_step_with_nothing_to_pass_allocates_only_what_it_polls() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_program, _connection, _) = held.connect(&compositor);
    held.relay.step(Some(Duration::ZERO), &mut held.said);

    for step in 0..10 {
        let made = allocation_counter::measure(|| {
            held.relay.step(Some(Duration::ZERO), &mut held.said);
        });
        // What is polled borrows each connection, and is made at each step.
        assert_eq!(made.count_total, 1, "step {step} allocated");
    }
}

#[test]
fn no_program_is_let_in_until_there_is_a_compositor() {
    let mut held = Held::new();
    let _waiting = UnixStream::connect(&held.socket).unwrap();
    held.step();
    assert_eq!(held.relay.programs(), 0);
    let compositor = held.compositor();
    held.until(|held| held.relay.programs() == 1);
    assert!(relay::receive(compositor.as_fd()).unwrap().is_some());
}

/// A message to `object`, the `opcode`th of its, of `words`.
fn message(object: u32, opcode: u32, words: &[u32]) -> Vec<u8> {
    let size = u32::try_from(8 + 4 * words.len()).unwrap();
    let mut bytes = object.to_ne_bytes().to_vec();
    bytes.extend((size << 16 | opcode).to_ne_bytes());
    bytes.extend(words.iter().flat_map(|word| word.to_ne_bytes()));
    bytes
}

/// `wl_registry.bind` of the global named `name`, `interface`, as `number`.
fn bind(name: u32, interface: &str, version: u32, number: u32) -> Vec<u8> {
    let mut words = vec![name, u32::try_from(interface.len() + 1).unwrap()];
    let mut text = interface.as_bytes().to_vec();
    text.push(0);
    text.resize(text.len().next_multiple_of(4), 0);
    words.extend(
        text.chunks(4)
            .map(|word| u32::from_ne_bytes(word.try_into().unwrap())),
    );
    words.extend([version, number]);
    message(2, 0, &words)
}

/// Steps `held` until `from` has had `wanted` bytes, counting what the
/// relay's steps alone allocate.
fn passed(held: &mut Held, from: &mut UnixStream, wanted: usize) -> u64 {
    let (mut got, mut made) = (0, 0);
    let mut chunk = [0; 256];
    let by = Instant::now() + Duration::from_secs(1);
    while got < wanted {
        assert!(Instant::now() < by, "never passed on");
        made += allocation_counter::measure(|| {
            held.relay.step(Some(Duration::ZERO), &mut held.said);
        })
        .count_total;
        if let Ok(read) = from.read(&mut chunk) {
            got += read;
        }
    }
    made
}

/// The most the relay allocates for a frame drawn, as the test below draws
/// it: once for each of the two steps it takes, for what is polled; and
/// what it keeps to make the surface again for the next compositor, the
/// attach, the damage and the frame callback, each its bytes and what it
/// names, and the callback while it lasts. It is to come down, and is
/// lowered as each goes; never raised.
const FRAME: u64 = 9;

#[test]
fn passing_on_a_frame_drawn_allocates_only_what_is_kept_of_it() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, _) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    let mut made = get_registry();
    made.extend(bind(1, "wl_compositor", 6, 3));
    made.extend(message(3, 0, &[4]));
    program.write_all(&made).unwrap();
    passed(&mut held, &mut connection, made.len());

    // Drawn, as a program draws each frame: nothing attached, which may
    // be, the damage, a frame callback, and committed; and the compositor
    // says the frame is done, and that the callback is gone.
    let mut frame = message(4, 1, &[0, 0, 0]);
    frame.extend(message(4, 9, &[0, 0, 10, 10]));
    frame.extend(message(4, 3, &[5]));
    frame.extend(message(4, 6, &[]));
    let mut done = message(5, 0, &[1]);
    done.extend(message(1, 1, &[5]));
    let mut draw = |held: &mut Held| {
        program.write_all(&frame).unwrap();
        let up = passed(held, &mut connection, frame.len());
        connection.write_all(&done).unwrap();
        up + passed(held, &mut program, done.len())
    };
    for _ in 0..10 {
        draw(&mut held);
    }
    let made: u64 = (0..100).map(|_| draw(&mut held)).sum();
    assert!(
        made <= 100 * FRAME,
        "{made} allocations for a hundred frames"
    );
}

#[test]
fn when_the_compositor_goes_a_program_that_can_be_kept_waits_for_the_next() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, _) = held.connect(&compositor);
    program.write_all(&get_registry()).unwrap();
    read(&mut held, &mut connection, 12);
    drop((compositor, connection));
    held.step();
    held.step();
    assert_eq!(held.relay.programs(), 1, "kept");
    program.set_nonblocking(true).unwrap();
    let mut nothing = [0; 8];
    assert!(
        program.read(&mut nothing).is_err(),
        "not closed, and told nothing"
    );
}

#[test]
fn when_the_compositor_goes_a_program_holding_what_cannot_be_made_again_is_let_go_and_said_to_be() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, _) = held.connect(&compositor);
    // Touch, which no compositor offers yet.
    let mut sent = get_registry();
    sent.extend(bind(1, "wl_seat", 7, 3));
    sent.extend(message(3, 2, &[4]));
    program.write_all(&sent).unwrap();
    read(&mut held, &mut connection, sent.len());
    drop((compositor, connection));
    held.until(|held| held.relay.programs() == 0);
    let mut rest = Vec::new();
    assert_eq!(program.read_to_end(&mut rest).unwrap(), 0, "closed");
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was let go, as it held wl_touch, which cannot be made again",
            named()
        )),
        "{said}"
    );
}

#[test]
fn a_compositor_started_anew_is_handed_the_programs_kept_and_their_registries_first() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, who) = held.connect(&compositor);
    program.write_all(&get_registry()).unwrap();
    read(&mut held, &mut connection, 12);
    drop((compositor, connection));
    held.step();
    let next = held.compositor();
    let handed = held.handed(&next);
    assert_eq!(
        handed.hand,
        Some(Hand::Program(who)),
        "under the same number"
    );
    let mut again = UnixStream::from(handed.fds.into_iter().next().unwrap());
    again.set_nonblocking(true).unwrap();
    // The relay's sync takes the next number the compositor would take.
    let mut expected = get_registry();
    expected.extend(message(1, 0, &[3]));
    assert_eq!(
        read(&mut held, &mut again, expected.len()),
        expected,
        "then the relay's sync"
    );
}

#[test]
fn a_program_that_sends_what_cannot_be_read_is_let_go_and_said_to_be() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, _connection, _) = held.connect(&compositor);
    // A request to an object it has not made.
    let mut stray = 9_u32.to_ne_bytes().to_vec();
    stray.extend((8_u32 << 16).to_ne_bytes());
    program.write_all(&stray).unwrap();
    held.until(|held| held.relay.programs() == 0);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was let go, for a request to no object",
            named()
        )),
        "{said}"
    );
    // Told why first, as the compositor would have told it: on the display,
    // that it named an object that is not there.
    let why = b"a request to no object\0\0";
    let mut error = 1_u32.to_ne_bytes().to_vec();
    error.extend((u32::try_from(20 + why.len()).unwrap() << 16).to_ne_bytes());
    error.extend([1_u32, 0, 23].iter().flat_map(|word| word.to_ne_bytes()));
    error.extend(why);
    assert_eq!(read(&mut held, &mut program, error.len()), error);
}

#[test]
fn a_program_that_closes_is_let_go_quietly() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, _connection, _) = held.connect(&compositor);
    drop(program);
    held.until(|held| held.relay.programs() == 0);
    assert_eq!(held.said, b"");
}

#[test]
fn a_program_that_cannot_be_handed_to_the_compositor_is_said_not_to_be_let_in() {
    let mut held = Held::new();
    let compositor = held.compositor();
    // The compositor takes nothing more, but has not gone.
    rustix::net::shutdown(&compositor, rustix::net::Shutdown::Read).unwrap();
    let _program = UnixStream::connect(&held.socket).unwrap();
    held.until(|held| !held.said.is_empty());
    let said = String::from_utf8_lossy(&held.said);
    assert!(said.contains("a program could not be let in"), "{said}");
    assert_eq!(held.relay.programs(), 0);
}

#[test]
fn a_program_gone_while_the_compositor_does_not_read_is_let_go() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, _connection, _) = held.connect(&compositor);
    // More than everything between can hold, while the compositor's end
    // takes none of it.
    let syncs = flood();
    program.set_nonblocking(true).unwrap();
    // Until nothing more goes for a few steps: everything between is full.
    let mut sent = 0;
    let mut still = 0;
    while still < 5 {
        let more = program.write(&syncs[sent..]).unwrap_or_default();
        sent += more;
        still = if more == 0 { still + 1 } else { 0 };
        held.step();
    }
    assert!(sent < syncs.len(), "it all went");
    drop(program);
    held.until(|held| held.relay.programs() == 0);
}

#[test]
fn what_waits_to_be_written_is_written_once_there_is_room() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, _) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    let flood = flood();
    // First everything between is filled, while the compositor's end takes
    // nothing; then it takes all it has each time, and the rest goes on.
    let mut sent = 0;
    let mut still = 0;
    while still < 5 {
        let more = program.write(&flood[sent..]).unwrap_or_default();
        sent += more;
        still = if more == 0 { still + 1 } else { 0 };
        held.step();
    }
    // All of it comes through, however long that takes the machine the
    // test runs on, so long as something does each second: nothing waits
    // for ever.
    let mut read = 0;
    let mut moved = Instant::now();
    let mut chunk = vec![0; 65536];
    while read < flood.len() {
        let before = read;
        while let Ok(more @ 1..) = connection.read(&mut chunk) {
            read += more;
        }
        sent += program.write(&flood[sent..]).unwrap_or_default();
        held.step();
        if read > before {
            moved = Instant::now();
        }
        let waited = moved.elapsed();
        assert!(
            waited < Duration::from_secs(1),
            "stuck at {read} of {}",
            flood.len()
        );
    }
}

#[test]
fn a_hand_the_relay_does_not_know_or_without_what_it_says_is_passed_over() {
    let mut held = Held::new();
    relay::send(held.holder.as_fd(), &Hand::Compositor, &[]).unwrap();
    let anyone = Hand::Program(Program {
        pid: 1,
        uid: 0,
        gid: 0,
        number: None,
    });
    relay::send(held.holder.as_fd(), &anyone, &[]).unwrap();
    assert!(held.step());
    let _waiting = UnixStream::connect(&held.socket).unwrap();
    held.step();
    assert_eq!(held.relay.programs(), 0, "no compositor");
}

#[test]
fn a_compositor_handed_before_the_socket_waits_for_it() {
    let (holder, relays) = relay::pair().unwrap();
    let mut relay = Relay::new(relays);
    let (towards, _compositor) = relay::pair().unwrap();
    relay::send(holder.as_fd(), &Hand::Compositor, &[towards.as_fd()]).unwrap();
    let mut said = Vec::new();
    assert!(relay.step(Some(STEP), &mut said));
    assert!(relay.step(Some(STEP), &mut said), "with no socket to serve");
    assert_eq!(relay.programs(), 0);
}

#[test]
fn the_relay_ends_when_the_holder_has_gone() {
    let mut held = Held::new();
    let (holder, _) = relay::pair().unwrap();
    drop(std::mem::replace(&mut held.holder, holder));
    assert!(!held.step());
}

#[test]
fn a_program_whose_connection_closes_a_moment_before_the_compositor_has_gone_is_kept() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_program, connection, _) = held.connect(&compositor);
    // A compositor ending closes its connections one at a time, and another
    // process may hold a copy of the last for a moment.
    drop(connection);
    let closing = std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        drop(compositor);
    });
    held.step();
    held.step();
    closing.join().unwrap();
    // Past the time it is given to be seen gone, too.
    let past = Instant::now() + Duration::from_millis(600);
    while Instant::now() < past {
        held.step();
    }
    let said = String::from_utf8_lossy(&held.said);
    assert_eq!(held.relay.programs(), 1, "kept: {said}");
    assert!(!said.contains("was let go"), "{said}");
}

/// Has the compositor of `held` say it is going, and close the program's
/// connection, `connection`, then or a step later, as `then` says, its own
/// connection to the relay still open well after; checks that the program
/// is kept, and handed to the next.
fn going(then: bool) {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_program, connection, who) = held.connect(&compositor);
    relay::send(compositor.as_fd(), &Hand::Going, &[]).unwrap();
    if !then {
        held.step();
    }
    drop(connection);
    for _ in 0..4 {
        held.step();
    }
    let said = String::from_utf8_lossy(&held.said).into_owned();
    assert_eq!(held.relay.programs(), 1, "kept: {said}");
    assert!(!said.contains("was let go"), "{said}");
    let next = held.compositor();
    let handed = held.handed(&next);
    assert_eq!(handed.hand, Some(Hand::Program(who)), "handed to the next");
    drop(compositor);
}

#[test]
fn a_program_let_go_by_a_compositor_that_said_it_is_going_is_kept_for_the_next() {
    going(false);
}

#[test]
fn a_program_let_go_as_the_compositor_says_it_is_going_is_kept_for_the_next() {
    going(true);
}

#[test]
fn a_program_the_compositor_lets_go_while_it_goes_on_is_let_go() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, connection, _) = held.connect(&compositor);
    // Its connection closed, with no error said and the compositor there.
    drop(connection);
    held.until(|held| held.relay.programs() == 0);
    let mut rest = Vec::new();
    assert_eq!(program.read_to_end(&mut rest).unwrap(), 0, "closed");
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was let go, as the compositor closed its connection and went on, while passing \
             on what each said, having last sent it ",
            named()
        )),
        "{said}"
    );
    drop(compositor);
}

#[test]
fn a_program_kept_for_a_compositor_that_has_gone_already_is_let_go_and_said_to_be() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_program, connection, _) = held.connect(&compositor);
    drop((compositor, connection));
    held.until(|held| held.relay.programs() == 1);
    held.step();
    // Handed one whose end is closed, the program cannot be handed to it.
    let (relays, gone) = relay::pair().unwrap();
    drop(gone);
    relay::send(held.holder.as_fd(), &Hand::Compositor, &[relays.as_fd()]).unwrap();
    held.until(|held| held.relay.programs() == 0);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} could not be kept for the next compositor",
            named()
        )),
        "{said}"
    );
}

#[test]
fn a_compositor_is_told_once_every_program_kept_has_been_handed_to_it() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let first = relay::receive(compositor.as_fd()).unwrap().unwrap();
    assert_eq!(first.hand, Some(Hand::Kept), "none, at first");
    let ready = relay::receive(compositor.as_fd()).unwrap().unwrap();
    assert_eq!(ready.hand, Some(Hand::Ready), "and none to wait for");
    let (_program, connection, who) = held.connect(&compositor);
    drop((compositor, connection));
    held.step();
    let next = held.compositor();
    let handed = relay::receive(next.as_fd()).unwrap().unwrap();
    assert_eq!(handed.hand, Some(Hand::Program(who)));
    let then = relay::receive(next.as_fd()).unwrap().unwrap();
    assert_eq!(then.hand, Some(Hand::Kept), "then that it is all");
    // Not ready while what the program had is still being made again, which
    // waits on this compositor answering.
    held.step();
    assert!(relay::receive(next.as_fd()).unwrap().is_none());
}

#[test]
fn a_part_the_compositor_started_is_kept_as_programs_are_with_its_roles() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (relays, mut part) = UnixStream::pair().unwrap();
    let started = Started {
        pid: std::process::id(),
        roles: 16,
    };
    relay::send(
        compositor.as_fd(),
        &Hand::Started(started),
        &[relays.as_fd()],
    )
    .unwrap();
    drop(relays);
    let handed = held.handed(&compositor);
    let Some(Hand::Part(who, roles)) = handed.hand else {
        panic!("{:?}", handed.hand);
    };
    assert_eq!((who.pid, roles), (started.pid, 16));
    assert!(who.number.is_some(), "numbered as programs are");
    // What it says is passed on as a program's is.
    let mut connection = UnixStream::from(handed.fds.into_iter().next().unwrap());
    connection.set_nonblocking(true).unwrap();
    part.write_all(&get_registry()).unwrap();
    assert_eq!(read(&mut held, &mut connection, 12), get_registry());

    // Kept for the next compositor, which is told its roles again.
    drop((compositor, connection));
    held.step();
    let next = held.compositor();
    let again = held.handed(&next);
    assert_eq!(again.hand, Some(Hand::Part(who, 16)));
}

#[test]
fn a_part_handed_without_a_connection_or_with_one_that_is_not_is_not_let_in() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let started = Hand::Started(Started { pid: 1, roles: 16 });
    relay::send(compositor.as_fd(), &started, &[]).unwrap();
    let file = std::fs::File::open("/dev/null").unwrap();
    relay::send(compositor.as_fd(), &started, &[file.as_fd()]).unwrap();
    held.until(|held| !held.said.is_empty());
    let said = String::from_utf8(held.said.clone()).unwrap();
    assert!(
        said.starts_with("omorfos-relay: a part of the session could not be let in:"),
        "{said}"
    );
    assert_eq!(held.relay.programs(), 0);
}

/// `wl_registry.global`, the global named `name` offered as `interface`.
fn global(name: u32, interface: &str, version: u32) -> Vec<u8> {
    let mut bound = bind(name, interface, version, 0);
    // A bind is the global as offered, and the number it is bound as.
    bound.truncate(bound.len() - 4);
    let size = u32::try_from(bound.len()).unwrap();
    bound[4..8].copy_from_slice(&(size << 16).to_ne_bytes());
    bound
}

#[test]
fn where_a_programs_windows_were_is_handed_back_with_it_and_the_session_first() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, mut connection, who) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    program.write_all(&get_registry()).unwrap();
    read(&mut held, &mut connection, 12);
    let mut offered = global(1, "xdg_wm_base", 6);
    offered.extend(global(2, "wl_compositor", 6));
    connection.write_all(&offered).unwrap();
    read(&mut held, &mut program, offered.len());
    // A window: the shell and compositor bound as 3 and 4, its surface 5,
    // made a window's, 6, and a toplevel, 7.
    let mut made = bind(1, "xdg_wm_base", 6, 3);
    made.extend(bind(2, "wl_compositor", 6, 4));
    made.extend(message(4, 0, &[5]));
    made.extend(message(3, 2, &[6, 5]));
    made.extend(message(6, 1, &[7]));
    program.write_all(&made).unwrap();
    read(&mut held, &mut connection, made.len());

    let number = who.number.unwrap();
    let placed = |toplevel: u32, place: &str| Hand::Placed {
        number,
        toplevel,
        place: place.to_owned(),
    };
    let desk = Hand::Desk("the session".to_owned());
    for hand in [
        placed(7, "before"),
        placed(7, "here"),
        placed(5, "no window"),
        desk.clone(),
    ] {
        relay::send(compositor.as_fd(), &hand, &[]).unwrap();
    }
    // Of another program than any there is, it is kept by none.
    let other = Hand::Placed {
        number: number + 1,
        toplevel: 7,
        place: "nowhere".to_owned(),
    };
    relay::send(compositor.as_fd(), &other, &[]).unwrap();
    held.step();
    drop((compositor, connection));
    held.step();

    let next = held.compositor();
    let mut hands = Vec::new();
    held.until(|_| {
        let received = relay::receive(next.as_fd()).unwrap();
        hands.extend(received.map(|received| received.hand));
        hands.last() == Some(&Some(Hand::Kept))
    });
    assert_eq!(
        hands,
        [
            Some(desk),
            Some(Hand::Program(who)),
            Some(placed(7, "here")),
            Some(Hand::Kept)
        ]
    );
}

/// `wl_registry.bind` of `wl_shm`, as the object 3.
fn bind_shm() -> Vec<u8> {
    let mut words = vec![1, 7];
    words.extend(
        b"wl_shm\0\0"
            .chunks(4)
            .map(|word| u32::from_ne_bytes(word.try_into().unwrap())),
    );
    words.extend([1, 3]);
    message(2, 0, &words)
}

/// Sends `bytes` over `to`, with `fd` handed over beside them.
fn send_with(to: &UnixStream, bytes: &[u8], fd: &std::fs::File) {
    send_fds(to, bytes, &[fd.as_fd()]);
}

/// Sends `bytes` over `to`, with `fds` handed over beside them.
fn send_fds(to: &UnixStream, bytes: &[u8], fds: &[std::os::fd::BorrowedFd<'_>]) {
    use rustix::net::{SendAncillaryBuffer, SendAncillaryMessage, SendFlags, sendmsg};
    let mut space = vec![std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(2))];
    let mut ancillary = SendAncillaryBuffer::new(&mut space);
    assert!(ancillary.push(SendAncillaryMessage::ScmRights(fds)));
    let sent = sendmsg(
        to,
        &[std::io::IoSlice::new(bytes)],
        &mut ancillary,
        SendFlags::empty(),
    );
    assert_eq!(sent.unwrap(), bytes.len());
}

/// Reads and lets go of everything waiting on `from`, descriptors too.
fn drain(from: &UnixStream) {
    use rustix::net::{RecvAncillaryBuffer, RecvFlags, recvmsg};
    let mut bytes = [0; 4096];
    loop {
        let mut space = vec![std::mem::MaybeUninit::uninit(); rustix::cmsg_space!(ScmRights(28))];
        let mut ancillary = RecvAncillaryBuffer::new(&mut space);
        let read = recvmsg(
            from,
            &mut [std::io::IoSliceMut::new(&mut bytes)],
            &mut ancillary,
            RecvFlags::DONTWAIT,
        );
        if !read.is_ok_and(|read| read.bytes > 0) {
            return;
        }
    }
}

#[test]
fn a_program_that_hands_over_more_descriptors_than_any_holds_is_let_go_and_said_to_be() {
    // More than a login allows at first, as the relay itself has.
    omorfos_ipc::limits::raise();
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, connection, _) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    let mut setup = get_registry();
    setup.extend(bind_shm());
    (&program).write_all(&setup).unwrap();
    // A pool of memory after another, each a descriptor, as the relay
    // keeps each for the next compositor; the compositor reads them all.
    let memory = std::fs::File::open("/dev/null").unwrap();
    let most = u32::try_from(omorfos_relay::link::MOST_DESCRIPTORS).unwrap();
    for pool in 0..=most {
        send_with(&program, &message(3, 0, &[4 + pool, 4096]), &memory);
        held.step();
        drain(&connection);
    }
    held.until(|held| held.relay.programs() == 0);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was let go, for more descriptors than any program holds",
            named()
        )),
        "{said}"
    );
}

#[test]
fn a_program_that_holds_fewer_descriptors_than_the_most_is_let_be() {
    omorfos_ipc::limits::raise();
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, connection, _) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    let mut setup = get_registry();
    setup.extend(bind_shm());
    (&program).write_all(&setup).unwrap();
    let memory = std::fs::File::open("/dev/null").unwrap();
    let most = u32::try_from(omorfos_relay::link::MOST_DESCRIPTORS).unwrap();
    // Each pool let go of as the next is made: never more than one held.
    for pool in 0..=most {
        send_with(&program, &message(3, 0, &[4 + pool, 4096]), &memory);
        (&program).write_all(&message(4 + pool, 1, &[])).unwrap();
        held.step();
        drain(&connection);
    }
    held.step();
    assert_eq!(
        held.relay.programs(),
        1,
        "{}",
        String::from_utf8_lossy(&held.said)
    );
}

/// Set in the test of a relay with no descriptors left, run by itself as a
/// process of its own: the limit on descriptors is the process's.
const STARVED: &str = "OMORFOS_TEST_STARVED";

/// Whether this is the test `name` run by itself, as a process of its own
/// that may take every descriptor it has; if it is not, runs it so, and
/// sees that it passed.
fn starved(name: &str) -> bool {
    use rustix::process::{Resource, getrlimit, setrlimit};
    if std::env::var_os(STARVED).is_none() {
        let ran = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture"])
            .env(STARVED, "1")
            .output()
            .unwrap();
        let said = String::from_utf8_lossy(&ran.stdout);
        let err = String::from_utf8_lossy(&ran.stderr);
        assert!(ran.status.success(), "{said}{err}");
        assert!(said.contains("1 passed"), "{said}");
        return false;
    }
    let mut limit = getrlimit(Resource::Nofile);
    limit.current = Some(256);
    setrlimit(Resource::Nofile, limit).unwrap();
    true
}

#[test]
fn a_program_that_connects_when_no_descriptor_is_left_is_let_in_once_one_is() {
    if !starved("a_program_that_connects_when_no_descriptor_is_left_is_let_in_once_one_is") {
        return;
    }
    let mut held = Held::new();
    let compositor = held.compositor();
    // Every descriptor taken but one, for the program's end.
    let mut taken = Vec::new();
    while let Ok(file) = std::fs::File::open("/dev/null") {
        taken.push(file);
    }
    drop(taken.pop());
    let _waiting = UnixStream::connect(&held.socket).unwrap();
    // It is said, once, and the relay waits rather than spins: a step with
    // nothing it can do waits as long as it was told to.
    held.step();
    held.step();
    // Each step waits for as long as is left, or for something to happen:
    // a few in a while for a relay that waits, hundreds for one that spins.
    let until = Instant::now() + Duration::from_millis(300);
    let mut steps = 0;
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        held.relay.step(Some(left), &mut held.said);
        steps += 1;
    }
    assert!(steps < 20, "it spun, {steps} steps");
    let said = String::from_utf8_lossy(&held.said);
    assert_eq!(said.matches("no descriptor is left").count(), 1, "{said}");
    // Once there are descriptors again, it is let in.
    drop(taken);
    held.until(|held| held.relay.programs() == 1);
    let handed = held.handed(&compositor);
    assert_matches!(handed.hand, Some(Hand::Program(_)));
}

#[test]
fn a_program_that_adds_more_to_an_object_than_any_adds_is_let_go_and_said_to_be() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (mut program, connection, _) = held.connect(&compositor);
    program.set_nonblocking(true).unwrap();
    // A region, as the object 4, added to as many times as may be, which
    // is kept, the compositor reading it all.
    let mut setup = get_registry();
    setup.extend(bind(1, "wl_compositor", 6, 3));
    setup.extend(message(3, 1, &[4]));
    program.write_all(&setup).unwrap();
    let most = omorfos_relay::journal::MOST_ADDED;
    for _ in 0..most {
        program.write_all(&message(4, 1, &[0, 0, 1, 1])).unwrap();
        held.step();
        drain(&connection);
    }
    held.step();
    assert_eq!(
        held.relay.programs(),
        1,
        "{}",
        String::from_utf8_lossy(&held.said)
    );
    // And once more.
    program.write_all(&message(4, 1, &[0, 0, 1, 1])).unwrap();
    held.until(|held| held.relay.programs() == 0);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was let go, for more added to one object than any program adds",
            named()
        )),
        "{said}"
    );
}

/// Has `program` make a sandbox whose programs connect at `listening`, and
/// which ends once `closing` closes: the manager bound as the object 3, the
/// sandbox made as the object 4 and committed.
fn make_sandbox(program: &UnixStream, listening: &impl AsFd, closing: &UnixStream) {
    let mut setup = get_registry();
    setup.extend(bind(1, "wp_security_context_manager_v1", 1, 3));
    (&*program).write_all(&setup).unwrap();
    let fds = [listening.as_fd(), closing.as_fd()];
    send_fds(program, &message(3, 1, &[4]), &fds);
    (&*program).write_all(&message(4, 4, &[])).unwrap();
}

#[test]
fn a_sandbox_whose_socket_is_not_one_lets_no_one_in_and_holds_no_one_up() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, _connection, _) = held.connect(&compositor);
    // Readable at all times, as a socket with a program waiting is.
    let not_a_socket = std::fs::File::open("/dev/null").unwrap();
    let (_open, closing) = UnixStream::pair().unwrap();
    make_sandbox(&program, &not_a_socket, &closing);
    // For longer than the relay waits before it tries again after a
    // failure, as it did before it was told this one would not pass, so
    // that one said only then is heard: steps of the relay's are short.
    let until = Instant::now() + 3 * omorfos_ipc::AGAIN;
    while Instant::now() < until {
        held.step();
    }
    // Programs come in as they did, and nothing is said of descriptors
    // running out, which they are not.
    let (_another, _, _) = held.connect(&compositor);
    for _ in 0..5 {
        held.step();
    }
    let said = String::from_utf8_lossy(&held.said);
    assert!(said.is_empty(), "{said}");
    assert_eq!(held.relay.programs(), 2);
}

#[test]
fn a_program_that_has_the_socket_of_its_sandbox_wait_stops_nothing() {
    // The relay is run on a thread of its own, so that one that waits for
    // good fails the test rather than holding it up.
    let (done, finished) = std::sync::mpsc::channel();
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("sandbox");
    std::thread::spawn(move || {
        let mut held = Held::new();
        let compositor = held.compositor();
        let (program, _connection, _) = held.connect(&compositor);
        let listening = UnixListener::bind(&path).unwrap();
        let (_open, closing) = UnixStream::pair().unwrap();
        make_sandbox(&program, &listening, &closing);
        for _ in 0..3 {
            held.step();
        }
        // Whether the socket waits is the program's to say as much as the
        // relay's: it has it wait, and connects once.
        listening.set_nonblocking(false).unwrap();
        let _inside = UnixStream::connect(&path).unwrap();
        let handed = held.handed(&compositor);
        let _ = done.send(handed.hand);
    });
    let handed = finished.recv_timeout(Duration::from_secs(5));
    assert_matches!(handed, Ok(Some(Hand::Sandboxed(_))));
}

#[test]
fn a_sandbox_made_when_no_descriptor_is_left_to_listen_on_it_is_let_go_and_said_to_be() {
    if !starved(
        "a_sandbox_made_when_no_descriptor_is_left_to_listen_on_it_is_let_go_and_said_to_be",
    ) {
        return;
    }
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, _connection, _) = held.connect(&compositor);
    let directory = TempDir::new().unwrap();
    let listening = UnixListener::bind(directory.path().join("sandbox")).unwrap();
    let (_open, closing) = UnixStream::pair().unwrap();
    make_sandbox(&program, &listening, &closing);
    // Every descriptor taken but the two the relay takes the sandbox's in.
    let mut taken = Vec::new();
    while let Ok(file) = std::fs::File::open("/dev/null") {
        taken.push(file);
    }
    drop(taken.drain(..2));
    held.until(|held| !held.said.is_empty());
    drop(taken);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains("a sandbox was let go, as it could not be listened on"),
        "{said}"
    );
    assert_eq!(
        held.relay.programs(),
        1,
        "and the program that made it is not"
    );
}

#[test]
fn a_program_in_a_sandbox_that_makes_one_is_let_go_and_said_to_be() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, _connection, _) = held.connect(&compositor);
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("sandbox");
    let listening = UnixListener::bind(&path).unwrap();
    let (_open, closing) = UnixStream::pair().unwrap();
    make_sandbox(&program, &listening, &closing);
    held.step();
    let inside = UnixStream::connect(&path).unwrap();
    let handed = held.handed(&compositor);
    assert_matches!(handed.hand, Some(Hand::Sandboxed(_)));

    let another = UnixListener::bind(directory.path().join("another")).unwrap();
    make_sandbox(&inside, &another, &closing);
    held.until(|held| held.relay.programs() == 1);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains("was let go, for a sandbox made from inside one"),
        "{said}"
    );
}

#[test]
fn a_program_the_compositor_lets_go_holds_up_no_other() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_let_go, connection, _) = held.connect(&compositor);
    let (mut other, mut others, _) = held.connect(&compositor);
    drop(connection);
    let started = Instant::now();
    held.step();
    other.write_all(&get_registry()).unwrap();
    assert_eq!(read(&mut held, &mut others, 12), get_registry());
    let took = started.elapsed();
    assert!(took < Duration::from_millis(200), "held up for {took:?}");
    drop(compositor);
}

#[test]
fn a_program_whose_connection_closes_before_the_next_compositor_is_handed_is_kept_for_it() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (_program, connection, who) = held.connect(&compositor);
    // The compositor has gone, its connection to the relay not yet seen
    // closed when the holder hands the next, as it does only then.
    drop(connection);
    held.step();
    let next = held.compositor();
    let handed = held.handed(&next);
    assert_eq!(handed.hand, Some(Hand::Program(who)), "handed to the next");
    let past = Instant::now() + Duration::from_millis(600);
    while Instant::now() < past {
        held.step();
    }
    let said = String::from_utf8_lossy(&held.said);
    assert_eq!(held.relay.programs(), 1, "kept: {said}");
    drop(compositor);
}

#[test]
fn a_program_that_hands_over_more_descriptors_than_any_holds_over_several_connections_is_let_go() {
    omorfos_ipc::limits::raise();
    let mut held = Held::new();
    let compositor = held.compositor();
    let memory = std::fs::File::open("/dev/null").unwrap();
    let mut connected = Vec::new();
    for _ in 0..3 {
        let (program, connection, _) = held.connect(&compositor);
        program.set_nonblocking(true).unwrap();
        let mut setup = get_registry();
        setup.extend(bind_shm());
        (&program).write_all(&setup).unwrap();
        connected.push((program, connection));
    }
    // Fewer pools on each than any program holds, more on all three.
    let each = u32::try_from(omorfos_relay::link::MOST_DESCRIPTORS / 2).unwrap();
    for (program, connection) in &connected {
        // Until one is let go, which is then sent nothing more.
        for pool in 0..each {
            if held.relay.programs() < 3 {
                break;
            }
            send_with(program, &message(3, 0, &[4 + pool, 4096]), &memory);
            held.step();
            drain(connection);
        }
    }
    held.until(|held| held.relay.programs() == 2);
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was let go, for more descriptors than any program holds",
            named()
        )),
        "{said}"
    );
}

#[test]
fn a_program_with_as_many_connections_as_any_has_is_let_in_on_no_more() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let most = omorfos_relay::MOST_CONNECTIONS;
    let _connected: Vec<_> = (0..most).map(|_| held.connect(&compositor)).collect();
    let _one_more = UnixStream::connect(&held.socket).unwrap();
    held.until(|held| !held.said.is_empty());
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was not let in, as it has {most} connections already",
            named()
        )),
        "{said}"
    );
    assert_eq!(held.relay.programs(), most);
}

/// Has `program`, which has bound nothing yet, make `sandboxes`, each of
/// which programs connect to at its listener and which ends once its
/// `closing` closes: the manager bound as the object 3, and each sandbox
/// made as the objects from 4 on and committed.
fn make_sandboxes(program: &UnixStream, sandboxes: &[(UnixListener, UnixStream)]) {
    let mut setup = get_registry();
    setup.extend(bind(1, "wp_security_context_manager_v1", 1, 3));
    (&*program).write_all(&setup).unwrap();
    for ((listening, closing), number) in sandboxes.iter().zip(4..) {
        let fds = [listening.as_fd(), closing.as_fd()];
        send_fds(program, &message(3, 1, &[number]), &fds);
        (&*program).write_all(&message(number, 4, &[])).unwrap();
    }
}

#[test]
fn a_program_that_makes_more_sandboxes_than_any_needs_has_the_rest_let_go_and_no_other() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, _connection, _) = held.connect(&compositor);
    let directory = TempDir::new().unwrap();
    // Each ended once the second of its pair closes, which is kept open.
    let mut open = Vec::new();
    let mut sandbox = |name: String| {
        let listening = UnixListener::bind(directory.path().join(name)).unwrap();
        let (closing, kept) = UnixStream::pair().unwrap();
        open.push(kept);
        (listening, closing)
    };
    let most = omorfos_relay::SANDBOXES_EACH;
    let made: Vec<_> = (0..=most).map(|each| sandbox(format!("{each}"))).collect();
    make_sandboxes(&program, &made);
    held.until(|held| !held.said.is_empty());
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "a sandbox was let go, as {} has {most} listened on already",
            named()
        )),
        "{said}"
    );

    // Another program's is listened on: a part of the session, which the
    // compositor says is another process.
    let (relays, part) = UnixStream::pair().unwrap();
    let started = Started { pid: 1, roles: 0 };
    relay::send(
        compositor.as_fd(),
        &Hand::Started(started),
        &[relays.as_fd()],
    )
    .unwrap();
    drop(relays);
    let _handed = held.handed(&compositor);
    let others = [sandbox("other".to_owned())];
    make_sandboxes(&part, &others);
    for _ in 0..5 {
        held.step();
    }
    let _inside = UnixStream::connect(directory.path().join("other")).unwrap();
    let handed = held.handed(&compositor);
    assert!(
        matches!(handed.hand, Some(Hand::Sandboxed(_))),
        "{:?}",
        handed.hand
    );
}

#[test]
fn a_sandbox_with_as_many_connections_as_any_program_has_lets_in_no_more() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let (program, _connection, _) = held.connect(&compositor);
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("sandbox");
    let listening = UnixListener::bind(&path).unwrap();
    let (_open, closing) = UnixStream::pair().unwrap();
    make_sandbox(&program, &listening, &closing);
    held.step();
    let most = omorfos_relay::MOST_CONNECTIONS;
    let mut inside = Vec::new();
    let mut handed = Vec::new();
    for _ in 0..most {
        inside.push(UnixStream::connect(&path).unwrap());
        handed.push(held.handed(&compositor));
    }
    let sandboxed = |handed: &Received| matches!(handed.hand, Some(Hand::Sandboxed(_)));
    assert!(handed.iter().all(sandboxed));
    // Each of its own process, as a program in a sandbox may start as many
    // as it likes: the sandbox is what is counted.
    inside.push(UnixStream::connect(&path).unwrap());
    held.until(|held| !held.said.is_empty());
    let said = String::from_utf8_lossy(&held.said);
    assert!(
        said.contains(&format!(
            "{} was not let in, as its sandbox has {most} connections already",
            named()
        )),
        "{said}"
    );
    assert_eq!(held.relay.programs(), most + 1);
}

#[test]
fn a_sandbox_made_when_as_many_are_listened_on_as_the_session_has_room_for_is_let_go() {
    let mut held = Held::new();
    let compositor = held.compositor();
    let directory = TempDir::new().unwrap();
    let mut open = Vec::new();
    let mut parts = Vec::new();
    // Parts of the session, each of a process of its own as the compositor
    // says, each making as many as one may: sixteen fill every place, and
    // the seventeenth's one is let go.
    for process in 0..17 {
        let (relays, part) = UnixStream::pair().unwrap();
        let started = Started {
            pid: 1000 + process,
            roles: 0,
        };
        relay::send(
            compositor.as_fd(),
            &Hand::Started(started),
            &[relays.as_fd()],
        )
        .unwrap();
        drop(relays);
        let handed = held.handed(&compositor);
        let many = if process == 16 {
            1
        } else {
            omorfos_relay::SANDBOXES_EACH
        };
        let made: Vec<_> = (0..many)
            .map(|each| {
                let path = directory.path().join(format!("{process}-{each}"));
                let (closing, kept) = UnixStream::pair().unwrap();
                open.push(kept);
                (UnixListener::bind(path).unwrap(), closing)
            })
            .collect();
        make_sandboxes(&part, &made);
        parts.push((part, handed, made));
        for _ in 0..3 {
            held.step();
        }
    }
    held.until(|held| !held.said.is_empty());
    let said = String::from_utf8_lossy(&held.said);
    assert_eq!(
        said,
        "omorfos-relay: a sandbox was let go, as 64 are listened on already\n"
    );
}

#[test]
fn a_program_come_into_a_sandbox_while_no_compositor_is_there_is_handed_to_the_next() {
    // On a thread of its own, so that a relay that waits for good fails
    // the test rather than holding it up.
    let (done, finished) = std::sync::mpsc::channel();
    let directory = TempDir::new().unwrap();
    let path = directory.path().join("sandbox");
    std::thread::spawn(move || {
        let mut held = Held::new();
        let compositor = held.compositor();
        let (program, connection, _) = held.connect(&compositor);
        let listening = UnixListener::bind(&path).unwrap();
        let (_open, closing) = UnixStream::pair().unwrap();
        make_sandbox(&program, &listening, &closing);
        for _ in 0..3 {
            held.step();
        }
        // The compositor goes, and a program comes into the sandbox while
        // none is there: the relay waits on the sandbox, not on what
        // comes into it, until there is one to hand it to.
        drop((compositor, connection));
        held.step();
        let _inside = UnixStream::connect(&path).unwrap();
        for _ in 0..3 {
            held.step();
        }
        let next = held.compositor();
        let mut hands = Vec::new();
        for _ in 0..2 {
            hands.push(held.handed(&next).hand);
        }
        let _ = done.send((hands, program));
    });
    let handed = finished.recv_timeout(Duration::from_secs(10));
    let (hands, _program) = handed.unwrap();
    assert!(
        hands
            .iter()
            .any(|hand| matches!(hand, Some(Hand::Sandboxed(_)))),
        "{hands:?}"
    );
}
