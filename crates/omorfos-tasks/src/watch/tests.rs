use super::*;
use crate::end::Answer;
use crate::system::Traffic;
use crate::testing::{Sleeping, signal, stubborn};
use std::os::unix::process::ExitStatusExt;
use std::sync::Arc;

const UNITS: Units = Units {
    ticks_per_second: 100,
    page_size: 4096,
};

const SECOND: Duration = Duration::from_secs(1);

fn process(number: i32, name: &str) -> Process {
    Process {
        id: Id::new(number, 1000).unwrap(),
        parent: 1,
        name: name.to_owned(),
        command: format!("/usr/bin/{name}"),
        user: Arc::from("u"),
        ticks: 0,
        threads: 1,
        resident: 1,
        kernel: false,
    }
}

/// A watch that has read `processes`, under the real root, where a
/// process is checked before it is ended.
fn watch(processes: Vec<Process>) -> Watch {
    let mut watch = Watch::new(UNITS, PathBuf::from("/"));
    watch.take(Ok(Reading { processes }), System::default(), SECOND);
    watch
}

#[test]
fn a_process_that_lasted_a_reading_after_sigterm_is_offered_sigkill_and_killed_by_it() {
    let mut sleeping = stubborn();
    let process = sleeping.process();
    let named = Named::of(&process);
    let mut watch = watch(vec![process.clone()]);
    watch.tasks.choose(0);
    let question = watch.ask().unwrap();
    assert_eq!(question.ending(), Ending::Term);
    watch.answer(question, Answer::Yes);
    assert_eq!(watch.said, Some(Said::Asked(named.clone())));
    // Asked again before a reading has shown it to last, it is asked to
    // end again.
    let again = watch.ask().unwrap();
    assert_eq!(again.ending(), Ending::Term, "no reading since");
    watch.answer(again, Answer::No);
    let reading = || Reading {
        processes: vec![process.clone()],
    };
    watch.take(Ok(reading()), System::default(), SECOND);
    assert_eq!(watch.said, Some(Said::StillRunning(named.clone())));
    assert!(sleeping.running(), "SIGTERM ignored");
    let question = watch.ask().unwrap();
    assert_eq!(question.ending(), Ending::Kill);
    watch.answer(question, Answer::Yes);
    assert_eq!(watch.said, Some(Said::Killed(named)));
    assert_eq!(sleeping.ended().signal(), Some(signal::KILL));
}

#[test]
fn a_question_answered_no_ends_nothing_and_leaves_what_was_said() {
    let mut sleeping = Sleeping::start();
    let mut watch = watch(vec![sleeping.process()]);
    watch.tasks.choose(0);
    let question = watch.ask().unwrap();
    watch.said = Some(Said::NothingChosen);
    watch.answer(question, Answer::No);
    assert_eq!(watch.said, Some(Said::NothingChosen));
    assert!(watch.asked.is_empty());
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn asking_with_nothing_chosen_or_of_a_process_gone_asks_nothing_and_says_why() {
    let mut watch = watch(vec![process(1, "a")]);
    assert!(watch.ask().is_none());
    assert_eq!(watch.said, Some(Said::NothingChosen));
    let mut sleeping = Sleeping::start();
    let gone = sleeping.process();
    sleeping.0.kill().unwrap();
    sleeping.0.wait().unwrap();
    let mut watch = self::watch(vec![gone.clone()]);
    watch.tasks.choose(0);
    assert!(watch.ask().is_none());
    assert_eq!(
        watch.said,
        Some(Said::Refused(Refused::Gone, Named::of(&gone)))
    );
}

#[test]
fn the_chosen_process_ending_is_said_to_have_and_another_ending_is_not() {
    let mut watch = watch(vec![process(1, "a"), process(2, "b"), process(3, "c")]);
    watch.tasks.choose(0);
    let without = |numbers: &[i32]| Reading {
        processes: [(1, "a"), (2, "b"), (3, "c")]
            .into_iter()
            .filter(|(number, _)| !numbers.contains(number))
            .map(|(number, name)| process(number, name))
            .collect(),
    };
    watch.take(Ok(without(&[3])), System::default(), SECOND);
    assert_eq!(watch.said, None, "c was not chosen");
    watch.take(Ok(without(&[1, 3])), System::default(), SECOND);
    assert_eq!(watch.said, Some(Said::Ended(Named::of(&process(1, "a")))));
}

#[test]
fn processes_that_cannot_be_read_are_said_so_and_what_was_read_last_is_kept() {
    let mut watch = watch(vec![process(1, "a")]);
    watch.take(Err(io::Error::other("no proc")), System::default(), SECOND);
    assert_eq!(watch.said, Some(Said::Unreadable("no proc".to_owned())));
    assert_eq!(watch.tasks.rows().len(), 1);
    assert_eq!(watch.readings, 2);
}

/// A reading of `a` and `b`, which have run `a` and `b` ticks so far.
fn ticked(a: u64, b: u64) -> Reading {
    Reading {
        processes: vec![
            Process {
                ticks: a,
                ..process(1, "a")
            },
            Process {
                ticks: b,
                ..process(2, "b")
            },
        ],
    }
}

/// A machine whose one disk has read `read` bytes so far.
fn disk(read: u64) -> System {
    System {
        disks: vec![Traffic {
            name: Arc::from("sda"),
            inward: read,
            outward: 0,
        }],
        ..System::default()
    }
}

/// The share of the processor of each process, by its name.
fn shares(watch: &Watch) -> Vec<(&str, f64)> {
    watch
        .tasks
        .rows()
        .map(|row| (row.process.name.as_str(), row.processor))
        .collect()
}

#[test]
fn held_it_keeps_the_newest_reading_and_shows_it_let_go_counted_over_the_time_since_the_last() {
    let mut watch = watch(vec![process(1, "a"), process(2, "b")]);
    watch.take(Ok(ticked(100, 0)), disk(0), SECOND);
    watch.hold();
    assert!(watch.held.is_some());
    let readings = watch.readings;
    watch.take(Ok(ticked(100, 100)), disk(1024), SECOND);
    watch.take(Ok(ticked(100, 300)), disk(4096), SECOND);
    assert_eq!(shares(&watch), [("a", 1.0), ("b", 0.0)], "held");
    assert_eq!(watch.readings, readings, "nothing shown of them");
    assert!(
        watch.gauges.figures().disks.is_empty(),
        "nor of the machine"
    );
    watch.hold();
    assert!(watch.held.is_none());
    // The newest, over the two seconds since the one shown before.
    assert_eq!(shares(&watch), [("b", 1.5), ("a", 0.0)]);
    assert_eq!(watch.gauges.figures().disks[0].inward, 2048.0);
    assert_eq!(watch.readings, readings + 1);
    watch.take(Ok(ticked(100, 400)), disk(4096), SECOND);
    assert_eq!(shares(&watch), [("b", 1.0), ("a", 0.0)], "then as before");
}

#[test]
fn a_reading_of_the_processes_that_took_longer_than_the_time_since_the_last_gives_no_shares() {
    let mut watch = watch(vec![process(1, "a"), process(2, "b")]);
    watch.take(Ok(ticked(100, 0)), disk(0), SECOND);
    // Held up by a process stuck in the kernel: begun two seconds after
    // the one before, it took sixty, and its counters moved sixty
    // seconds' worth. The machine's figures were read as it began.
    let late = Elapsed {
        system: SECOND,
        processes: 2 * SECOND,
        late: true,
    };
    watch.take(Ok(ticked(6100, 0)), disk(1024), late);
    assert_eq!(
        shares(&watch),
        [("a", 0.0), ("b", 0.0)],
        "none, as at the first, not thirty cores' worth"
    );
    assert_eq!(
        watch.gauges.figures().disks[0].inward,
        1024.0,
        "the machine's over its own second"
    );
    // The next, on time, has its shares again.
    watch.take(Ok(ticked(6200, 0)), disk(1024), SECOND);
    assert_eq!(shares(&watch), [("a", 1.0), ("b", 0.0)]);
    // Held, the newest late, and let go: none either.
    watch.hold();
    watch.take(Ok(ticked(6300, 0)), disk(1024), SECOND);
    watch.take(Ok(ticked(9000, 0)), disk(1024), late);
    watch.hold();
    assert_eq!(shares(&watch), [("a", 0.0), ("b", 0.0)]);
}

#[test]
fn held_and_let_go_with_nothing_read_meanwhile_it_shows_nothing_new() {
    let mut watch = watch(vec![process(1, "a")]);
    watch.hold();
    watch.hold();
    assert_eq!(watch.readings, 1);
    assert!(watch.held.is_none());
}
