use super::*;
use crate::process::Reading;
use crate::system::System;
use crate::testing::{Pty, Sleeping, signal};
use omorfos_i18n::TASKS;
use rustix::fs::OFlags;
use std::os::fd::{AsFd, OwnedFd};
use std::os::unix::process::ExitStatusExt;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, mpsc};

const UNITS: Units = Units {
    ticks_per_second: 100,
    page_size: 4096,
};

/// Longer than any test takes: a reading at the start, and no other.
const LONG: Duration = Duration::from_secs(3600);

/// A terminal of UTF-8 and blocks, in colour and faint where asked.
const UNICODE: Writing = Writing {
    glyphs: Glyphs::Unicode,
    colour: true,
    faint: true,
};

fn words() -> Words {
    Words::in_languages(&TASKS, &[])
}

/// A face of the system under `root`, and what reads it there.
fn under(root: impl AsRef<Path>) -> (Face, Reads) {
    let face = Face::new(UNITS, root.as_ref().to_owned());
    (face, Reads::under(root.as_ref()))
}

/// What reads the processes with `processes`, of a machine that says
/// nothing of itself.
fn reads(processes: impl FnMut() -> io::Result<Reading> + Send + 'static) -> Reads {
    Reads {
        system: Box::new(System::default),
        processes: Box::new(processes),
    }
}

/// A face, and what reads every time a machine that says nothing.
fn of_nothing() -> (Face, Reads) {
    let face = Face::new(UNITS, PathBuf::from("/"));
    (face, reads(|| Ok(Reading::default())))
}

/// What a reading stuck is held by, as one of a process that holds the
/// lock of its memory is: until `go` says, or is let go. Says on `gone`
/// once the thread it was read on has let go of it.
struct Stuck {
    go: mpsc::Receiver<()>,
    gone: mpsc::Sender<()>,
}

impl Drop for Stuck {
    fn drop(&mut self) {
        // Whoever waited may have stopped.
        let _ = self.gone.send(());
    }
}

/// A face, and what reads nothing until `release`, handed with them, is
/// dropped, and then a machine that says nothing; and a receiver, which is
/// said to once that is let go of. Where a test counts the screens drawn,
/// no reading comes between them.
fn stuck() -> ((Face, Reads), mpsc::Sender<()>, mpsc::Receiver<()>) {
    let (release, go) = mpsc::channel();
    let (gone, went) = mpsc::channel();
    let stuck = Stuck { go, gone };
    let read = reads(move || {
        // Released, it reads.
        let _ = stuck.go.recv();
        Ok(Reading::default())
    });
    let face = Face::new(UNITS, PathBuf::from("/"));
    ((face, read), release, went)
}

/// What is written to it, kept where another thread can look, and each
/// time something is, a word to whoever waits for it.
struct Telling {
    written: Arc<Mutex<Vec<u8>>>,
    tell: mpsc::Sender<()>,
}

impl Write for Telling {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.written.lock().unwrap().extend_from_slice(bytes);
        // Whoever waited may have stopped.
        let _ = self.tell.send(());
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// What `written` says, without what sets the style of its text, so that
/// what it says is found whatever stands out in it.
fn text(written: &str) -> String {
    let mut text = String::new();
    let mut rest = written;
    while let Some(at) = rest.find("\x1b[") {
        text.push_str(&rest[..at]);
        let after = &rest[at + 2..];
        let parameters =
            after.find(|character: char| !character.is_ascii_digit() && character != ';');
        match parameters {
            Some(end) if after[end..].starts_with('m') => rest = &after[end + 1..],
            _ => {
                text.push_str("\x1b[");
                rest = after;
            }
        }
    }
    text.push_str(rest);
    text
}

#[test]
fn the_text_of_what_is_written_is_without_its_styles_but_with_the_rest() {
    assert_eq!(
        text("\x1b[2;1H\x1b[2K\x1b[1mj k\x1b[m choose\x1b[?25h\x1b["),
        "\x1b[2;1H\x1b[2Kj k choose\x1b[?25h\x1b["
    );
}

/// The time as it passes, with the system read every `every`.
fn real(every: Duration) -> Time<'static> {
    Time {
        every,
        warm_up: every,
        now: &Instant::now,
    }
}

/// A clock that stands still but where a test moves it on.
#[derive(Clone)]
struct Clock(Arc<Mutex<Instant>>);

impl Clock {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Instant::now())))
    }

    fn now(&self) -> Instant {
        *self.0.lock().unwrap()
    }

    fn on(&self, by: Duration) {
        *self.0.lock().unwrap() += by;
    }
}

/// Keys typed once what has been written since the keys before holds a
/// text, whatever stands out in it: any screen at all, for an empty one.
type Step = (&'static str, &'static [u8]);

/// What a run of `face` and `read` in `pty`, reading every `every` and
/// written as `writing` says, wrote, and how it ended; with the keys of
/// each of `steps` typed from another thread once what was written since
/// the keys before shows its text, so that each is read alone and what it
/// did is shown.
fn run_typing(
    pty: &Pty,
    face: (Face, Reads),
    every: Duration,
    writing: Writing,
    steps: &'static [Step],
) -> (io::Result<()>, String) {
    let steps = steps
        .iter()
        .map(|&(wanted, keys)| (wanted, Duration::ZERO, keys))
        .collect();
    run_stepping(pty, face, real(every), writing, (&Clock::new(), steps))
}

/// As a [`Step`], with the clock moved on by so much before the keys are
/// typed.
type Timed = (&'static str, Duration, &'static [u8]);

/// What [`run_typing`] does, of `face` in `pty`, with the time that `clock`
/// holds, which stands still but where `steps` move it on, and a reading
/// at the start alone.
fn run_timed(
    pty: &Pty,
    face: (Face, Reads),
    clock: &Clock,
    steps: &'static [Timed],
) -> (io::Result<()>, String) {
    let now = {
        let clock = clock.clone();
        move || clock.now()
    };
    let time = Time {
        every: LONG,
        warm_up: LONG,
        now: &now,
    };
    run_stepping(pty, face, time, UNICODE, (clock, steps.to_vec()))
}

/// What [`run_typing`] does, as `time` says, the clock that `clock` holds
/// moved on as each of `steps` says before its keys are typed.
fn run_stepping(
    pty: &Pty,
    (face, read): (Face, Reads),
    time: Time<'_>,
    writing: Writing,
    (clock, steps): (&Clock, Vec<Timed>),
) -> (io::Result<()>, String) {
    let (tell, told) = mpsc::channel();
    let written = Arc::new(Mutex::new(Vec::new()));
    let looked = Arc::clone(&written);
    let controller = pty.controller.try_clone().unwrap();
    let clock = clock.clone();
    let typing = omorfos_ipc::threads::start("typing", move || {
        let mut since = 0;
        for (wanted, by, keys) in steps {
            loop {
                match told.recv_timeout(Duration::from_secs(60)) {
                    Ok(()) => {}
                    // Nothing more where the run has ended.
                    Err(mpsc::RecvTimeoutError::Disconnected) => return Ok(()),
                    // Nothing waits for good (docs/TESTING.md): the run is
                    // quit, and the test fails saying what never came.
                    Err(mpsc::RecvTimeoutError::Timeout) => {
                        rustix::io::write(&controller, b"\x03").unwrap();
                        return Err(format!("{wanted:?} was never written"));
                    }
                }
                let written = looked.lock().unwrap();
                let shown = String::from_utf8_lossy(&written[since..]);
                if written.len() > since && text(&shown).contains(wanted) {
                    // Typed while nothing is written, so that what is
                    // written after is written after them.
                    clock.on(by);
                    rustix::io::write(&controller, keys).unwrap();
                    since = written.len();
                    break;
                }
            }
        }
        Ok(())
    })
    .unwrap();
    let mut telling = Telling {
        written: Arc::clone(&written),
        tell,
    };
    let ended = run(
        pty.terminal(),
        &mut telling,
        face,
        read,
        &words(),
        writing,
        time,
    );
    drop(telling);
    typing.join().unwrap().unwrap();
    let written = written.lock().unwrap().clone();
    (ended, String::from_utf8(written).unwrap())
}

/// What a terminal shows once `written` has been written to it, as only
/// the rows that changed are written each time: each row as it was last
/// written, without its styles, a line each.
fn shown(written: &str) -> String {
    let mut rows: Vec<String> = Vec::new();
    let mut row = None;
    for part in text(written).split("\x1b[") {
        if let Some(erased) = part.strip_prefix("2K") {
            let at: usize = row.unwrap();
            if rows.len() <= at {
                rows.resize(at + 1, String::new());
            }
            rows[at] = erased.to_owned();
        } else {
            row = part
                .strip_suffix(";1H")
                .map(|number| number.parse::<usize>().unwrap() - 1);
        }
    }
    rows.join("\n")
}

#[test]
fn what_a_terminal_shows_is_each_row_as_it_was_last_written() {
    assert_eq!(
        shown(
            "\x1b[?25l\x1b[1;1H\x1b[2Ka\x1b[2;1H\x1b[2K\x1b[1mb\x1b[m\x1b[2;1H\x1b[?25h\x1b[?25l\x1b[1;1H\x1b[2Kc\x1b[1;3H\x1b[?25h"
        ),
        "c\nb"
    );
}

/// How many screens were written of what was `written`: each ends with the
/// cursor put where it stands, and shown.
fn frames(written: &str) -> usize {
    written.matches("H\x1b[?25h").count()
}

#[test]
fn in_a_terminal_it_shows_the_face_on_a_screen_of_its_own_and_quits_on_q_as_it_found_it() {
    let pty = Pty::open(100, 30);
    let found = pty.modes();
    // Typed with no Enter after it: read only where keys are given as
    // they are pressed.
    let steps: &[Step] = &[("Processor  measuring...", b"q")];
    let (ended, written) = run_typing(&pty, under("/"), LONG, UNICODE, steps);
    ended.unwrap();
    assert!(written.starts_with(screen::ENTER), "{written:?}");
    assert!(written.ends_with(screen::LEAVE), "{written:?}");
    // The foot last, after however many rows the machine's processes take;
    // and the cursor shown where it stands, for a screen reader to follow.
    let screen = shown(&written);
    let rows: Vec<&str> = screen.lines().filter(|row| !row.is_empty()).collect();
    assert!(
        rows.iter().any(|row| row.starts_with("↑ ↓ choose")),
        "{screen}"
    );
    assert!(
        rows.last().is_some_and(|row| row.ends_with("q quit")),
        "{screen}"
    );
    assert!(
        written.contains(&format!(";1H\x1b[?25h{}", screen::LEAVE)),
        "{written:?}"
    );
    assert!(!written.contains("\x1b[31;1H"), "{written:?}");
    assert_eq!(pty.modes(), found);
}

#[test]
fn keys_are_answered_while_a_reading_is_stuck_and_q_quits_without_waiting_for_it() {
    let pty = Pty::open(80, 24);
    pty.type_keys(b"q");
    let ((face, read), release, went) = stuck();
    let (tell, told) = mpsc::channel();
    let running = omorfos_ipc::threads::start("running", move || {
        let mut written = Vec::new();
        let ended = run(
            pty.terminal(),
            &mut written,
            face,
            read,
            &words(),
            UNICODE,
            real(LONG),
        );
        // Whoever waited may have stopped.
        let _ = tell.send((ended, written));
    })
    .unwrap();
    let returned = told.recv_timeout(Duration::from_secs(10));
    drop(release);
    let (ended, written) = returned.expect("quit while a reading was stuck");
    ended.unwrap();
    let written = String::from_utf8(written).unwrap();
    assert!(
        written.contains("\x1b[1;1H\x1b[2KReading the system..."),
        "{written:?}"
    );
    assert!(written.ends_with(screen::LEAVE), "{written:?}");
    running.join().unwrap();
    // Once read, the reading has nobody to take it, and its thread ends.
    went.recv_timeout(Duration::from_secs(10)).unwrap();
}

/// A face, and what reads the process `sleeping` alone every time.
fn of_sleeping(sleeping: &Sleeping) -> (Face, Reads) {
    let process = sleeping.process();
    let read = reads(move || {
        let processes = vec![process.clone()];
        Ok(Reading { processes })
    });
    (Face::new(UNITS, PathBuf::from("/")), read)
}

#[test]
fn keys_typed_ahead_of_a_question_do_not_answer_it() {
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let number = sleeping.process().id.number();
    // In one read, as keys piled up while the machine was slow: chosen,
    // asked, and answered before the question was shown.
    let steps: &[Step] = &[("sleep 30", b"jey"), ("", b"\x03")];
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    let asked = format!("End sleep ({number})? y ends it");
    assert!(shown(&written).contains(&asked), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

/// `e` asking, then Ctrl+Z, which is no key, to the end of a read, and `y`
/// after it: still waiting in the terminal once the read that asked is
/// done.
const AHEAD: [u8; KEYS + 1] = {
    let mut ahead = [0x1a; KEYS + 1];
    ahead[0] = b'j';
    ahead[1] = b'e';
    ahead[KEYS] = b'y';
    ahead
};

#[test]
fn keys_typed_ahead_of_a_question_and_not_yet_read_do_not_answer_it() {
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let number = sleeping.process().id.number();
    let steps: &[Step] = &[("sleep 30", &AHEAD), ("", b"\x03")];
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    let asked = format!("End sleep ({number})? y ends it");
    assert!(shown(&written).contains(&asked), "{written:?}");
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

/// Asked by what a paste says once it has ended itself early: `x` pasted,
/// the paste ended by what it holds, and then, as keys, `j` to choose the
/// sleeping process and Delete to ask whether to end it.
const ENDS_ITSELF: &[u8] = b"\x1b[200~x\x1b[201~j\x1b[3~";

/// Ctrl+C, typed once anything is written.
const QUIT: Timed = ("", Duration::ZERO, b"\x03");

#[test]
fn y_typed_as_soon_as_the_question_is_shown_does_not_answer_it() {
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let number = sleeping.process().id.number();
    let steps: &[Timed] = &[
        ("sleep 30", Duration::ZERO, ENDS_ITSELF),
        ("End sleep", Duration::ZERO, b"y"),
        QUIT,
    ];
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_timed(&pty, face, &Clock::new(), steps);
    ended.unwrap();
    let asked = format!("End sleep ({number})? y ends it");
    assert!(text(&written).contains(&asked), "{written:?}");
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

/// How many bytes of keys that do nothing the paste of [`PASTED`] holds
/// after the question: more than a terminal keeps of what is typed and
/// not yet read, in its line and in the buffers before it, which are let
/// go of as the question is asked.
const IGNORED: usize = 128 * 1024;

/// A paste that ends itself early, asks, and goes on with Ctrl+Z, which
/// is no key, and `y`; ended as a terminal ends a paste.
static PASTED: [u8; ENDS_ITSELF.len() + IGNORED + 7] = {
    let mut pasted = [0x1a; ENDS_ITSELF.len() + IGNORED + 7];
    let mut at = 0;
    while at < ENDS_ITSELF.len() {
        pasted[at] = ENDS_ITSELF[at];
        at += 1;
    }
    let end = b"y\x1b[201~";
    let mut from = 0;
    while from < end.len() {
        pasted[ENDS_ITSELF.len() + IGNORED + from] = end[from];
        from += 1;
    }
    pasted
};

/// What a run of `face` in `pty` wrote, and how it ended, with `pasted`
/// and then Ctrl+C typed from another thread once `wanted` is shown: all
/// of it, however many reads it takes, and while the run writes on, as a
/// terminal goes on giving a paste larger than it holds as it is read. The
/// clock stands still.
fn run_pasting(
    pty: &Pty,
    (face, read): (Face, Reads),
    wanted: &'static str,
    pasted: &'static [u8],
) -> (io::Result<()>, String) {
    let (tell, told) = mpsc::channel();
    let written = Arc::new(Mutex::new(Vec::new()));
    let looked = Arc::clone(&written);
    let mut controller = std::fs::File::from(pty.controller.try_clone().unwrap());
    let typing = omorfos_ipc::threads::start("pasting", move || {
        loop {
            // Nothing more where the run has ended.
            if told.recv().is_err() {
                return;
            }
            let shown = text(&String::from_utf8_lossy(&looked.lock().unwrap()));
            if shown.contains(wanted) {
                break;
            }
        }
        controller.write_all(pasted).unwrap();
        controller.write_all(b"\x03").unwrap();
    })
    .unwrap();
    let mut telling = Telling {
        written: Arc::clone(&written),
        tell,
    };
    let now = Instant::now();
    let time = Time {
        every: LONG,
        warm_up: LONG,
        now: &move || now,
    };
    let ended = run(
        pty.terminal(),
        &mut telling,
        face,
        read,
        &words(),
        UNICODE,
        time,
    );
    drop(telling);
    typing.join().unwrap();
    let written = written.lock().unwrap().clone();
    (ended, String::from_utf8(written).unwrap())
}

#[test]
fn a_paste_that_ends_itself_and_asks_does_not_answer_with_what_follows_in_it() {
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let number = sleeping.process().id.number();
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_pasting(&pty, face, "sleep 30", &PASTED);
    ended.unwrap();
    let asked = format!("End sleep ({number})? y ends it");
    assert!(text(&written).contains(&asked), "{written:?}");
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn y_typed_once_the_question_has_been_shown_half_a_second_with_nothing_typed_answers_it() {
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    // In the time as it passes, as the end of the half second is waited
    // for, and shown, before `y`.
    let steps: &[Step] = &[
        ("sleep 30", b"je"),
        ("End sleep", b""),
        ("", b"y"),
        ("", b"\x03"),
    ];
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    assert!(written.contains("was asked to end"), "{written:?}");
    assert_eq!(sleeping.ended().signal(), Some(signal::TERM));
}

#[test]
fn a_key_typed_while_the_question_cannot_be_answered_yes_starts_the_half_second_again() {
    // `x` 400 ms after it is shown; and `y` 600 ms after, once the wait
    // has been let run as long as it would: half a second after it is
    // shown, but not after `x`.
    const STEPS: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::from_millis(400), b"x"),
        ("", Duration::from_millis(200), b""),
        ("", Duration::ZERO, b"y"),
        QUIT,
    ];
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_timed(&pty, face, &Clock::new(), STEPS);
    ended.unwrap();
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn y_read_as_the_half_second_ends_before_it_is_seen_to_end_with_nothing_typed_does_not_answer() {
    // As where the program was held up while the half second passed, and
    // keys piled up: the clock past it, and `y` read before the wait for
    // it has seen it out.
    const STEPS: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::from_millis(500), b"y"),
        QUIT,
    ];
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_timed(&pty, face, &Clock::new(), STEPS);
    ended.unwrap();
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn y_answers_only_half_a_second_after_the_last_key_however_long_keys_kept_the_question_waiting() {
    // Keys every 400 ms from when it is shown, to 1950 ms: as long as a
    // box that asks is kept from answering, at most, which ends at 2 s;
    // then 50 ms with nothing typed, and `y`.
    const STEPS: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::from_millis(400), b"x"),
        ("", Duration::from_millis(400), b"x"),
        ("", Duration::from_millis(400), b"x"),
        ("", Duration::from_millis(400), b"x"),
        ("", Duration::from_millis(300), b"x"),
        ("", Duration::from_millis(50), b"x"),
        ("", Duration::from_millis(50), b""),
        ("", Duration::ZERO, b"y"),
        QUIT,
    ];
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_timed(&pty, face, &Clock::new(), STEPS);
    ended.unwrap();
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn a_paste_once_the_question_can_be_answered_yes_starts_the_wait_again() {
    // Seen out with nothing typed, and then a paste that ends itself at
    // once and goes on with `y`, as a terminal sends it.
    const STEPS: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::from_millis(500), b""),
        ("", Duration::ZERO, b"\x1b[200~\x1b[201~y\x1b[201~"),
        QUIT,
    ];
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_timed(&pty, face, &Clock::new(), STEPS);
    ended.unwrap();
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn a_question_asked_again_waits_again_though_the_last_was_seen_out() {
    // The first seen out with nothing typed and kept with `n`; the second
    // asked, and `y` half a second after, before its wait is seen out.
    const STEPS: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::from_millis(500), b""),
        ("", Duration::ZERO, b"n"),
        ("", Duration::ZERO, b"e"),
        ("End sleep", Duration::from_millis(500), b"y"),
        QUIT,
    ];
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_timed(&pty, face, &Clock::new(), STEPS);
    ended.unwrap();
    assert!(!written.contains("was asked to end"), "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn n_and_escape_keep_the_process_at_once() {
    const N: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::ZERO, b"n"),
        QUIT,
    ];
    const ESCAPE: &[Timed] = &[
        ("sleep 30", Duration::ZERO, b"je"),
        ("End sleep", Duration::ZERO, b"\x1b"),
        QUIT,
    ];
    for steps in [N, ESCAPE] {
        let pty = Pty::open(120, 30);
        let mut sleeping = Sleeping::start();
        let face = of_sleeping(&sleeping);
        // The clock held still: the half second never passes.
        let (ended, written) = run_timed(&pty, face, &Clock::new(), steps);
        ended.unwrap();
        let last = shown(&written);
        assert!(!last.contains("End sleep"), "{:?}: {last}", steps[1]);
        assert!(sleeping.running());
    }
}

#[test]
fn what_is_pasted_whole_is_typed_into_a_search_and_answers_nothing() {
    let pty = Pty::open(120, 30);
    let mut sleeping = Sleeping::start();
    let steps: &[Step] = &[
        ("sleep 30", b"j"),
        ("", b"\x1b[200~eyq\x1b[201~"),
        ("", b"\x03"),
    ];
    let face = of_sleeping(&sleeping);
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    assert!(!written.contains("End sleep"), "{written:?}");
    assert_eq!(frames(&written), 4, "{written:?}");
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn ctrl_c_quits_and_ctrl_z_is_a_key_that_does_nothing() {
    let pty = Pty::open(80, 24);
    let (face, _release, _) = stuck();
    // Typed once the terminal is held, as until then they are signals.
    let steps: &[Step] = &[("", b"\x1a"), ("", b"\x03")];
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    assert_eq!(frames(&written), 2, "drawn after each");
}

#[test]
fn only_what_changed_is_written_but_all_of_it_where_what_the_keys_do_changes() {
    let pty = Pty::open(80, 24);
    let (face, _release, _) = stuck();
    // `j` with no rows changes nothing; `/` starts a search.
    let steps: &[Step] = &[("", b"j"), ("", b"/"), ("", b"\x03")];
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    assert_eq!(frames(&written), 3, "{written:?}");
    let screens: Vec<&str> = written.split_inclusive("H\x1b[?25h").collect();
    let erased: Vec<usize> = screens[..3]
        .iter()
        .map(|screen| screen.matches("\x1b[2K").count())
        .collect();
    assert_eq!(erased, [24, 0, 24], "{screens:?}");
}

#[test]
fn each_key_read_is_shown_done() {
    let pty = Pty::open(120, 30);
    let (face, _release, _) = stuck();
    let steps: &[Step] = &[
        ("", b"/zz-no-such-process"),
        ("", b"\x1b[B"),
        ("", b"\r"),
        ("", b"q"),
    ];
    let (ended, written) = run_typing(&pty, face, LONG, UNICODE, steps);
    ended.unwrap();
    let ever = text(&written);
    assert!(
        ever.contains("Search: zz-no-such-process  Enter keeps it"),
        "{written:?}"
    );
    assert!(
        ever.contains("Nothing matches \"zz-no-such-process\""),
        "{written:?}"
    );
    assert!(
        shown(&written).contains("Search: \"zz-no-such-process\"  Escape clears it"),
        "{written:?}"
    );
}

#[test]
fn it_reads_the_system_again_each_time_and_shows_the_processor_once_counted() {
    let pty = Pty::open(120, 40);
    // Counted between two readings: drawn after the second, in the head
    // shown whole.
    let steps: &[Step] = &[("Tab", b"\t"), ("Cores", b"q")];
    let every = Duration::from_millis(40);
    let (ended, written) = run_typing(&pty, under("/"), every, UNICODE, steps);
    ended.unwrap();
    assert!(frames(&written) >= 3, "{written:?}");
    let last = shown(&written);
    assert!(!last.contains("measuring"), "{last:?}");
    assert!(last.contains("Cores"), "{last:?}");
}

#[test]
fn the_bars_and_the_keys_are_written_in_colour_but_where_none_is_wanted() {
    let coloured = |written: &str| {
        ["\x1b[31m", "\x1b[32m", "\x1b[33m"]
            .iter()
            .any(|colour| written.contains(colour))
    };
    for colour in [true, false] {
        let pty = Pty::open(120, 30);
        // Memory, read at once, has a bar filled to what is in use, after
        // its figure, the only place a size is said of all there is.
        let steps: &[Step] = &[("iB of ", b"q")];
        let writing = Writing { colour, ..UNICODE };
        let (ended, written) = run_typing(&pty, under("/"), LONG, writing, steps);
        ended.unwrap();
        assert!(shown(&written).contains("iB  ["), "{written:?}");
        assert_eq!(coloured(&written), colour, "{written:?}");
        // The keys at the foot in bold and cyan, and in bold alone where
        // no colour is wanted.
        let keys = ["\x1b[1mq\x1b[m quit", "\x1b[1;36mq\x1b[m quit"];
        assert!(written.contains(keys[usize::from(colour)]), "{written:?}");
        assert!(!written.contains(keys[usize::from(!colour)]), "{written:?}");
    }
}

#[test]
fn processes_that_cannot_be_read_are_said_so() {
    let pty = Pty::open(120, 30);
    let empty = tempfile::tempdir().unwrap();
    let steps: &[Step] = &[("The processes cannot be read", b"q")];
    let console = Writing {
        glyphs: Glyphs::Console,
        ..UNICODE
    };
    let (ended, written) = run_typing(&pty, under(empty.path()), LONG, console, steps);
    ended.unwrap();
    assert!(
        written.contains("The processes cannot be read: No such file or directory"),
        "{written:?}"
    );
    assert!(
        text(&written).contains("j k choose"),
        "on the console: {written:?}"
    );
}

#[test]
fn a_terminal_closed_ends_it() {
    let pty = Pty::open(80, 24);
    let Pty {
        controller,
        terminal,
    } = pty;
    let (tell, told) = mpsc::channel();
    // Closed once it is shown, as a terminal emulator's window is, so that
    // the wait sees it: closed while it is drawn, the drawing does instead.
    let closing = omorfos_ipc::threads::start("closing", move || {
        told.recv().unwrap();
        drop(controller);
    })
    .unwrap();
    let written = Arc::new(Mutex::new(Vec::new()));
    let mut telling = Telling {
        written: Arc::clone(&written),
        tell,
    };
    let ((face, read), _release, _) = stuck();
    let ended = run(
        terminal.as_fd(),
        &mut telling,
        face,
        read,
        &words(),
        UNICODE,
        real(LONG),
    );
    closing.join().unwrap();
    ended.unwrap();
    let written = String::from_utf8(written.lock().unwrap().clone()).unwrap();
    assert_eq!(frames(&written), 1, "{written:?}");
    assert!(written.ends_with(screen::LEAVE), "{written:?}");
}

#[test]
fn what_is_not_a_terminal_is_refused_and_nothing_written() {
    let (reading, _writing) = io::pipe().unwrap();
    let mut written = Vec::new();
    let (face, read) = of_nothing();
    let refused = run(
        reading.as_fd(),
        &mut written,
        face,
        read,
        &words(),
        UNICODE,
        real(EVERY),
    )
    .unwrap_err();
    assert_eq!(
        refused.raw_os_error(),
        Some(rustix::io::Errno::NOTTY.raw_os_error())
    );
    assert_eq!(written, b"");
}

#[test]
fn a_reading_that_cannot_be_started_fails_and_leaves_the_terminal_alone() {
    // Set in the test run by itself as a process of its own, whose limit
    // on memory is its own to lower.
    const STARVED: &str = "OMORFOS_TEST_NO_THREADS";
    let name =
        "terminal::tests::a_reading_that_cannot_be_started_fails_and_leaves_the_terminal_alone";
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
        assert!(err.contains("reading: no thread could be started"), "{err}");
        return;
    }
    let pty = Pty::open(80, 24);
    let found = pty.modes();
    let mut written = Vec::new();
    let (face, read) = of_nothing();
    let words = words();
    // Room for a little more memory than is in use now, and not for the
    // stack of a thread: a limit that holds for root as for anyone, where
    // one on the number of processes does not.
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let kibibytes: u64 = status
        .lines()
        .find_map(|line| line.strip_prefix("VmSize:"))
        .and_then(|size| size.trim().strip_suffix("kB"))
        .map(|size| size.trim().parse().unwrap())
        .unwrap();
    let memory = rustix::process::Resource::As;
    let limit = rustix::process::getrlimit(memory);
    let lowered = rustix::process::Rlimit {
        current: Some((kibibytes + 512) * 1024),
        maximum: limit.maximum,
    };
    rustix::process::setrlimit(memory, lowered).unwrap();
    let failed = run(
        pty.terminal(),
        &mut written,
        face,
        read,
        &words,
        UNICODE,
        real(EVERY),
    );
    // Given back, as what is recorded of the run at its end needs room.
    rustix::process::setrlimit(memory, limit).unwrap();
    assert!(failed.is_err(), "a thread was started");
    assert_eq!(written, b"");
    assert_eq!(pty.modes(), found);
}

/// What notes, as each screen is written, whether the terminal it is
/// written to would wait to write it.
struct Watching {
    terminal: OwnedFd,
    waits: Vec<bool>,
}

impl Write for Watching {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let flags = rustix::fs::fcntl_getfl(&self.terminal)?;
        self.waits.push(!flags.contains(OFlags::NONBLOCK));
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_terminal_found_not_waiting_to_write_waits_while_it_is_held_and_is_given_back_so() {
    let pty = Pty::open(80, 24);
    // Shared by every descriptor of the terminal opened with it, as the
    // standard input and output a shell gives a program are.
    let terminal = pty.terminal.try_clone().unwrap();
    let found = rustix::fs::fcntl_getfl(&terminal).unwrap();
    rustix::fs::fcntl_setfl(&terminal, found | OFlags::NONBLOCK).unwrap();
    pty.type_keys(b"q");
    let mut watching = Watching {
        terminal,
        waits: Vec::new(),
    };
    let (face, read) = of_nothing();
    let ended = run(
        pty.terminal(),
        &mut watching,
        face,
        read,
        &words(),
        UNICODE,
        real(LONG),
    );
    ended.unwrap();
    assert_eq!(watching.waits.first(), Some(&true), "{:?}", watching.waits);
    let given = rustix::fs::fcntl_getfl(&watching.terminal).unwrap();
    assert!(given.contains(OFlags::NONBLOCK), "{given:?}");
}

#[test]
fn a_terminal_had_wait_gives_its_flags_back_when_let_go_whatever_else_is_held() {
    // As where it is had wait and then cannot be held raw.
    let pty = Pty::open(80, 24);
    let found = rustix::fs::fcntl_getfl(pty.terminal()).unwrap();
    rustix::fs::fcntl_setfl(pty.terminal(), found | OFlags::NONBLOCK).unwrap();
    let waiting = Waiting::have(pty.terminal()).unwrap();
    let held = rustix::fs::fcntl_getfl(pty.terminal()).unwrap();
    assert!(!held.contains(OFlags::NONBLOCK), "{held:?}");
    drop(waiting);
    let given = rustix::fs::fcntl_getfl(pty.terminal()).unwrap();
    assert!(given.contains(OFlags::NONBLOCK), "{given:?}");
}

/// What cannot be written to.
struct Broken;

impl Write for Broken {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::other("broken"))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

#[test]
fn a_screen_that_cannot_be_written_ends_it_and_the_terminal_is_given_back() {
    let pty = Pty::open(80, 24);
    let found = pty.modes();
    let (face, read) = of_nothing();
    let failed = run(
        pty.terminal(),
        &mut Broken,
        face,
        read,
        &words(),
        UNICODE,
        real(EVERY),
    )
    .unwrap_err();
    assert_eq!(failed.to_string(), "broken");
    assert_eq!(pty.modes(), found);
}

/// What says, as a terminal that has gone does, `errno` to each write.
struct Gone(rustix::io::Errno);

impl Write for Gone {
    fn write(&mut self, _: &[u8]) -> io::Result<usize> {
        Err(io::Error::from(self.0))
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// How writing to a terminal that has gone fails: hung up, as a terminal
/// is once whoever showed it closes it; and the two said where what it
/// was written through has gone too.
const GONE: [rustix::io::Errno; 3] = [
    rustix::io::Errno::IO,
    rustix::io::Errno::PIPE,
    rustix::io::Errno::NXIO,
];

#[test]
fn a_terminal_gone_while_it_is_drawn_ends_it_and_what_can_be_given_back_is() {
    for errno in GONE {
        let pty = Pty::open(80, 24);
        let found = pty.modes();
        let (face, read) = of_nothing();
        let ended = run(
            pty.terminal(),
            &mut Gone(errno),
            face,
            read,
            &words(),
            UNICODE,
            real(EVERY),
        );
        assert!(ended.is_ok(), "{errno:?}: {ended:?}");
        assert_eq!(pty.modes(), found, "{errno:?}");
    }
}

#[test]
fn started_in_a_terminal_that_goes_away_it_exits_quietly() {
    for errno in GONE {
        let pty = Pty::open(80, 24);
        let (status, said) = started(pty.terminal(), pty.terminal(), &mut Gone(errno), &[]);
        assert_eq!((status, said.as_str()), (0, ""), "{errno:?}");
    }
}

/// What `start` says of a run with `input` and `output`, writing through
/// `writer`, in an environment of `environment` alone: its exit status,
/// and what it said on its errors.
fn started(
    input: BorrowedFd<'_>,
    output: BorrowedFd<'_>,
    writer: &mut dyn Write,
    environment: &[(&str, &str)],
) -> (u8, String) {
    let mut errors = Vec::new();
    let variable = environment_of(environment);
    let status = crate::start(input, output, (writer, &mut errors), &variable, false);
    (status, String::from_utf8(errors).unwrap())
}

/// What looks a variable up in `environment`.
fn environment_of(environment: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
    let environment: Vec<(String, String)> = environment
        .iter()
        .map(|&(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    move |wanted: &str| {
        environment
            .iter()
            .find(|(name, _)| name == wanted)
            .map(|(_, value)| value.clone())
    }
}

#[test]
fn colours_are_written_but_where_no_color_is_set_to_anything() {
    let colour = |environment: &[(&str, &str)]| writing(&environment_of(environment)).colour;
    assert!(colour(&[("LANG", "C.UTF-8")]));
    assert!(colour(&[("NO_COLOR", "")]), "set to nothing, it is not set");
    assert!(!colour(&[("NO_COLOR", "1")]));
    assert!(
        !colour(&[("NO_COLOR", "0"), ("TERM", "linux")]),
        "whatever it says"
    );
}

#[test]
fn on_the_linux_console_nothing_is_faint_whatever_its_characters() {
    let faint = |environment: &[(&str, &str)]| writing(&environment_of(environment)).faint;
    assert!(!faint(&[("TERM", "linux"), ("LANG", "C.UTF-8")]));
    assert!(!faint(&[("TERM", "linux")]), "in ASCII on the console");
    assert!(faint(&[("TERM", "xterm")]), "in ASCII elsewhere");
    assert!(faint(&[("TERM", "xterm-256color"), ("LANG", "C.UTF-8")]));
    assert!(faint(&[]));
}

#[test]
fn a_terminal_is_written_in_utf_8_only_where_the_locale_of_its_characters_says_so() {
    let glyphs = |environment: &[(&str, &str)]| writing(&environment_of(environment)).glyphs;
    assert_eq!(glyphs(&[("LANG", "pl_PL.UTF-8")]), Glyphs::Unicode);
    assert_eq!(glyphs(&[("LC_CTYPE", "en_GB.utf8")]), Glyphs::Unicode);
    assert_eq!(
        glyphs(&[("LANG", "C.UTF-8"), ("TERM", "linux")]),
        Glyphs::Console
    );
    assert_eq!(glyphs(&[]), Glyphs::Ascii, "the C locale's is ASCII");
    assert_eq!(glyphs(&[("TERM", "linux")]), Glyphs::Ascii);
    assert_eq!(glyphs(&[("LANG", "pl_PL.ISO-8859-2")]), Glyphs::Ascii);
    assert_eq!(
        glyphs(&[("LANG", "pl_PL.UTF-8"), ("LC_ALL", "C")]),
        Glyphs::Ascii,
        "LC_ALL before the rest"
    );
    assert_eq!(
        glyphs(&[
            ("LC_ALL", ""),
            ("LC_CTYPE", "POSIX"),
            ("LANG", "en_US.UTF-8")
        ]),
        Glyphs::Ascii,
        "LC_CTYPE before LANG, and one empty is not set"
    );
}

#[test]
fn started_where_characters_are_not_utf_8_it_writes_ascii_alone() {
    let pty = Pty::open(80, 24);
    pty.type_keys(b"q");
    let mut written = Vec::new();
    let environment = [("TERM", "xterm"), ("LANG", "pl_PL.UTF-8"), ("LC_ALL", "C")];
    let (status, _) = started(pty.terminal(), pty.terminal(), &mut written, &environment);
    assert_eq!(status, 0);
    assert!(written.iter().all(u8::is_ascii), "{written:?}");
    let written = String::from_utf8(written).unwrap();
    assert!(written.contains("Processor v"), "{written:?}");
    assert!(text(&written).contains("j k choose"), "{written:?}");
}

#[test]
fn started_where_either_side_is_not_a_terminal_it_says_it_needs_one_and_fails() {
    let pty = Pty::open(80, 24);
    let (reading, writing) = io::pipe().unwrap();
    let needs = "omorfos-tasks: it needs a terminal, or a Wayland display to open its window on, \
                 as WAYLAND_DISPLAY names one\n";
    for (input, output) in [
        (reading.as_fd(), pty.terminal()),
        (pty.terminal(), writing.as_fd()),
    ] {
        let mut written = Vec::new();
        let (status, said) = started(input, output, &mut written, &[("TERM", "xterm")]);
        assert_eq!((status, said.as_str()), (1, needs));
        assert_eq!(written, b"");
    }
}

#[test]
fn started_in_a_terminal_it_runs_there_until_it_is_quit() {
    let pty = Pty::open(80, 24);
    pty.type_keys(b"q");
    let mut written = Vec::new();
    let environment = [("TERM", "linux"), ("LANG", "C.UTF-8")];
    let (status, said) = started(pty.terminal(), pty.terminal(), &mut written, &environment);
    assert_eq!((status, said.as_str()), (0, ""));
    let written = String::from_utf8(written).unwrap();
    assert!(
        written.contains("Processor v"),
        "ASCII on the console: {written:?}"
    );
    assert!(written.ends_with(screen::LEAVE), "{written:?}");
}

#[test]
fn started_in_a_terminal_that_fails_it_says_why() {
    let pty = Pty::open(80, 24);
    let (status, said) = started(pty.terminal(), pty.terminal(), &mut Broken, &[]);
    assert_eq!((status, said.as_str()), (1, "omorfos-tasks: broken\n"));
}
