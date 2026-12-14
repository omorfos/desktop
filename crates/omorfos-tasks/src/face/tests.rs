use super::*;
use crate::end::{Ending, Refused};
use crate::model::LONGEST;
use crate::process::{Id, Process};
use crate::screen::Size;
use crate::testing::{Sleeping, signal};
use crate::watch::{Asked, Named, Said};
use omorfos_i18n::Words;
use std::os::unix::process::ExitStatusExt;
use std::sync::Arc;
use std::time::Duration;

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

/// A face that has read `processes`, under the real root, where a
/// process is checked before it is ended.
fn face(processes: Vec<Process>) -> Face {
    let mut face = Face::new(UNITS, PathBuf::from("/"));
    face.take(Ok(Reading { processes }), System::default(), SECOND);
    face
}

/// Five processes, `a` to `e`, in that order.
fn five() -> Face {
    face(
        ["a", "b", "c", "d", "e"]
            .into_iter()
            .zip(1..)
            .map(|(name, number)| process(number, name))
            .collect(),
    )
}

fn chosen(face: &Face) -> Option<&str> {
    face.watch
        .tasks
        .chosen()
        .map(|row| row.process.name.as_str())
}

fn names(face: &Face) -> Vec<&str> {
    face.watch
        .tasks
        .rows()
        .map(|row| row.process.name.as_str())
        .collect()
}

/// What `keys` do, the last of them.
fn press(face: &mut Face, keys: &[Key]) -> Did {
    keys.iter().fold(Did::Go, |_, &key| face.press(key))
}

fn typed(face: &mut Face, text: &str) {
    for character in text.chars() {
        face.press(Key::Char(character));
    }
}

#[test]
fn the_arrows_and_j_and_k_move_the_choice_a_row_and_the_pages_home_and_end_further() {
    let mut face = five();
    face.page = 2;
    assert_eq!(chosen(&face), None);
    for (key, expected) in [
        (Key::Down, "a"),
        (Key::Char('j'), "b"),
        (Key::PageDown, "d"),
        (Key::End, "e"),
        (Key::Char('k'), "d"),
        (Key::Up, "c"),
        (Key::PageUp, "a"),
        (Key::End, "e"),
        (Key::Home, "a"),
    ] {
        assert_eq!(face.press(key), Did::Go);
        assert_eq!(chosen(&face), Some(expected), "{key:?}");
    }
}

#[test]
fn q_and_ctrl_c_quit_and_ctrl_c_even_while_a_search_is_typed() {
    let mut face = five();
    assert_eq!(face.press(Key::Char('q')), Did::Quit);
    assert_eq!(face.press(Key::Interrupt), Did::Quit);
    assert_eq!(press(&mut face, &[Key::Char('/'), Key::Char('q')]), Did::Go);
    assert_eq!(face.typed, "q");
    assert_eq!(face.press(Key::Interrupt), Did::Quit);
}

#[test]
fn with_caps_lock_on_a_capital_letter_is_taken_as_its_small_one_but_in_a_search() {
    let mut face = five();
    assert_eq!(face.press(Key::Char('J')), Did::Go);
    assert_eq!(chosen(&face), Some("a"));
    face.press(Key::Char('N'));
    assert_eq!(face.watch.tasks.order().by, Column::Name);
    face.press(Key::Char('/'));
    typed(&mut face, "QA");
    assert_eq!(face.typed, "QA", "typed as it is");
    face.press(Key::Escape);
    assert_eq!(face.press(Key::Char('Q')), Did::Quit);
}

#[test]
fn a_question_is_answered_yes_by_y_typed_alone_and_no_by_n_enter_and_escape() {
    assert_eq!(said(Key::Char('y')), Some(Answer::Yes));
    assert_eq!(said(Key::Char('Y')), Some(Answer::Yes), "with Caps Lock on");
    assert_eq!(said(Key::Pasted('y')), None, "pasted, it is no key");
    for no in [Key::Char('n'), Key::Char('N'), Key::Enter, Key::Escape] {
        assert_eq!(said(no), Some(Answer::No), "{no:?}");
    }
    for nothing in [Key::Char('e'), Key::Delete, Key::Interrupt, Key::Paste] {
        assert_eq!(said(nothing), None, "{nothing:?}");
    }
}

#[test]
fn a_question_is_asked_from_e_until_it_is_answered() {
    let sleeping = Sleeping::start();
    let mut face = sleeping_face(&sleeping);
    assert!(!face.asking());
    face.press(Key::Char('e'));
    assert!(face.asking());
    face.press(Key::Char('x'));
    assert!(face.asking(), "x answers nothing");
    face.press(Key::Char('n'));
    assert!(!face.asking());
}

#[test]
fn with_caps_lock_on_y_ends_the_process_and_e_again_answers_nothing() {
    let mut sleeping = Sleeping::start();
    let mut face = sleeping_face(&sleeping);
    assert_eq!(face.press(Key::Char('E')), Did::Asked);
    assert_eq!(face.press(Key::Char('E')), Did::Go);
    assert!(matches!(face.mode, Mode::Asking(_)), "E answers nothing");
    face.press(Key::Char('Y'));
    assert!(
        matches!(face.watch.said, Some(Said::Asked(_))),
        "{:?}",
        face.watch.said
    );
    assert_eq!(sleeping.ended().signal(), Some(signal::TERM));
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
        disks: vec![crate::system::Traffic {
            name: Arc::from("sda"),
            inward: read,
            outward: 0,
        }],
        ..System::default()
    }
}

/// The share of the processor of each row, by its name.
fn shares(face: &Face) -> Vec<(&str, f64)> {
    face.watch
        .tasks
        .rows()
        .map(|row| (row.process.name.as_str(), row.processor))
        .collect()
}

#[test]
fn space_holds_the_screen_still_while_readings_go_on_and_space_again_shows_the_newest() {
    let mut face = face(vec![process(1, "a"), process(2, "b")]);
    face.take(Ok(ticked(100, 0)), disk(0), SECOND);
    assert_eq!(names(&face), ["a", "b"]);
    assert_eq!(face.press(Key::Char(' ')), Did::Go);
    let readings = face.watch.readings;
    face.take(Ok(ticked(100, 100)), disk(1024), SECOND);
    face.take(Ok(ticked(100, 300)), disk(4096), SECOND);
    assert_eq!(shares(&face), [("a", 1.0), ("b", 0.0)], "held");
    assert_eq!(face.watch.readings, readings, "nothing shown of them");
    assert!(
        face.watch.gauges.figures().disks.is_empty(),
        "nor of the machine"
    );
    // The keys act on what is held.
    face.press(Key::Char('c'));
    assert_eq!(names(&face), ["b", "a"]);
    face.press(Key::Char('c'));
    face.press(Key::Down);
    assert_eq!(chosen(&face), Some("a"));
    face.press(Key::Char(' '));
    // The newest, counted over the two seconds since what was shown.
    assert_eq!(shares(&face), [("b", 1.5), ("a", 0.0)]);
    assert_eq!(chosen(&face), Some("a"), "followed");
    assert_eq!(face.watch.gauges.figures().disks[0].inward, 2048.0);
    assert_eq!(face.watch.readings, readings + 1);
    // And from then on as before.
    face.take(Ok(ticked(100, 400)), disk(4096), SECOND);
    assert_eq!(shares(&face), [("b", 1.0), ("a", 0.0)]);
}

#[test]
fn space_is_typed_into_a_search_and_answers_nothing_and_held_with_nothing_read_shows_nothing_new() {
    let mut face = five();
    face.press(Key::Char(' '));
    face.press(Key::Char(' '));
    assert_eq!(face.watch.readings, 1, "nothing was read meanwhile");
    assert!(face.watch.held.is_none());
    face.press(Key::Char('/'));
    face.press(Key::Char(' '));
    assert_eq!(face.typed, " ");
    assert!(face.watch.held.is_none());
}

#[test]
fn a_share_is_counted_over_the_time_since_the_reading_it_is_counted_from() {
    let mut face = face(vec![process(1, "a"), process(2, "b")]);
    face.take(Err(io::Error::other("no proc")), System::default(), SECOND);
    face.take(Ok(ticked(0, 200)), System::default(), SECOND);
    // Over the two seconds since the processes were last read, not over
    // the one since the reading that failed.
    assert_eq!(shares(&face), [("b", 1.0), ("a", 0.0)]);
}

#[test]
fn keys_without_a_use_do_nothing() {
    let mut face = five();
    face.watch.tasks.choose(1);
    assert_eq!(
        press(&mut face, &[Key::Char('x'), Key::Backspace, Key::Enter]),
        Did::Go
    );
    assert_eq!(chosen(&face), Some("b"));
    assert!(matches!(face.mode, Mode::Browsing));
}

#[test]
fn each_column_is_sorted_by_its_key_and_the_same_key_again_turns_it_round() {
    let mut face = face(vec![
        process(2, "b"),
        Process {
            user: Arc::from("z"),
            resident: 9,
            ..process(3, "a")
        },
        process(1, "c"),
    ]);
    let order = |face: &Face| {
        let order = face.watch.tasks.order();
        (order.by, order.descending)
    };
    assert_eq!(order(&face), (Column::Processor, true));
    for (key, expected, rows) in [
        ('c', (Column::Processor, false), ["c", "b", "a"]),
        ('n', (Column::Name, false), ["a", "b", "c"]),
        ('n', (Column::Name, true), ["c", "b", "a"]),
        ('p', (Column::Number, false), ["c", "b", "a"]),
        ('m', (Column::Memory, true), ["a", "c", "b"]),
        ('u', (Column::User, false), ["c", "b", "a"]),
        ('u', (Column::User, true), ["a", "c", "b"]),
        ('c', (Column::Processor, true), ["c", "b", "a"]),
    ] {
        face.press(Key::Char(key));
        assert_eq!(order(&face), expected, "{key}");
        assert_eq!(names(&face), rows, "{key}");
    }
}

#[test]
fn t_shows_the_kernels_threads_and_hides_them_again() {
    let thread = Process {
        kernel: true,
        command: String::new(),
        ..process(2, "kthreadd")
    };
    let mut face = face(vec![process(1, "init"), thread]);
    assert_eq!(names(&face), ["init"]);
    face.press(Key::Char('t'));
    assert_eq!(names(&face), ["init", "kthreadd"]);
    face.press(Key::Char('t'));
    assert_eq!(names(&face), ["init"]);
}

#[test]
fn tab_shows_the_whole_head_and_puts_it_away_again_even_while_a_search_is_typed() {
    let mut face = five();
    assert!(!face.whole, "the quiet head first");
    assert_eq!(face.press(Key::Tab), Did::Go);
    assert!(face.whole);
    face.press(Key::Tab);
    assert!(!face.whole);
    face.press(Key::Char('/'));
    typed(&mut face, "a");
    face.press(Key::Tab);
    assert!(face.whole);
    assert!(matches!(face.mode, Mode::Searching));
    assert_eq!(face.typed, "a", "Tab is not typed");
}

#[test]
fn g_leaves_out_every_bar_and_graph_and_brings_them_back_and_is_typed_into_a_search() {
    let mut face = five();
    assert!(face.graphs);
    assert_eq!(face.press(Key::Char('g')), Did::Go);
    assert!(!face.graphs);
    face.press(Key::Char('g'));
    assert!(face.graphs);
    face.press(Key::Char('/'));
    face.press(Key::Char('g'));
    assert!(face.graphs);
    assert_eq!(face.typed, "g");
}

#[test]
fn a_search_finds_rows_as_it_is_typed_enter_keeps_it_and_escape_lets_it_go() {
    let mut face = face(vec![
        process(1, "bash"),
        process(2, "zsh"),
        process(3, "fish"),
    ]);
    face.press(Key::Char('/'));
    assert!(matches!(face.mode, Mode::Searching));
    typed(&mut face, "shx");
    assert_eq!(names(&face), Vec::<&str>::new());
    face.press(Key::Backspace);
    assert_eq!(names(&face), ["bash", "zsh", "fish"]);
    typed(&mut face, "k");
    face.press(Key::Backspace);
    assert_eq!(face.typed, "sh");
    face.press(Key::Down);
    face.press(Key::Down);
    assert_eq!(chosen(&face), Some("zsh"), "the arrows move the choice");
    assert!(matches!(face.mode, Mode::Searching));
    typed(&mut face, "jk");
    assert_eq!(face.typed, "shjk", "j and k are typed");
    face.press(Key::Backspace);
    face.press(Key::Backspace);
    face.press(Key::Enter);
    assert!(matches!(face.mode, Mode::Browsing));
    face.press(Key::Char('n'));
    assert_eq!(names(&face), ["bash", "fish", "zsh"], "kept, and sorted");
    face.press(Key::Escape);
    assert_eq!(face.typed, "");
    assert_eq!(names(&face).len(), 3);
    face.press(Key::Char('/'));
    typed(&mut face, "fi");
    face.press(Key::Escape);
    assert!(matches!(face.mode, Mode::Browsing));
    assert_eq!((face.typed.as_str(), names(&face).len()), ("", 3));
}

#[test]
fn escape_from_a_search_that_found_nothing_chooses_again_what_was_chosen() {
    let mut face = five();
    press(&mut face, &[Key::Down, Key::Down]);
    assert_eq!(chosen(&face), Some("b"));
    face.press(Key::Char('/'));
    typed(&mut face, "zz");
    assert_eq!(chosen(&face), None);
    face.press(Key::Escape);
    assert_eq!(chosen(&face), Some("b"));
}

#[test]
fn a_process_chosen_before_a_search_that_found_nothing_ending_is_said_to_have() {
    let mut face = five();
    press(&mut face, &[Key::Down, Key::Down]);
    face.press(Key::Char('/'));
    typed(&mut face, "zz");
    let without_b = ["a", "c", "d", "e"]
        .into_iter()
        .zip([1, 3, 4, 5])
        .map(|(name, number)| process(number, name))
        .collect();
    face.take(
        Ok(Reading {
            processes: without_b,
        }),
        System::default(),
        SECOND,
    );
    assert_eq!(
        face.watch.said,
        Some(Said::Ended(Named::of(&process(2, "b"))))
    );
    face.press(Key::Escape);
    assert_eq!(chosen(&face), Some("c"), "the row now in its place");
}

#[test]
fn ending_with_nothing_chosen_says_to_choose_first() {
    let mut face = five();
    face.press(Key::Char('e'));
    assert_eq!(face.watch.said, Some(Said::NothingChosen));
    assert!(matches!(face.mode, Mode::Browsing));
}

/// A face that has read the process `sleeping` alone, chosen.
fn sleeping_face(sleeping: &Sleeping) -> Face {
    let mut face = face(vec![sleeping.process()]);
    face.press(Key::Down);
    face
}

#[test]
fn what_is_pasted_is_typed_into_a_search_and_is_nothing_otherwise() {
    let mut face = five();
    face.watch.tasks.choose(1);
    for key in ['q', 'e', '/', 'j', 'c', 'g'].map(Key::Pasted) {
        assert_eq!(face.press(key), Did::Go, "{key:?}");
    }
    assert_eq!(chosen(&face), Some("b"));
    assert!(matches!(face.mode, Mode::Browsing));
    assert_eq!(face.watch.tasks.order().by, Column::Processor);
    assert!(face.graphs);
    face.press(Key::Char('/'));
    face.press(Key::Pasted('c'));
    assert_eq!(face.typed, "c");
    // Found once the paste is in.
    face.found();
    assert_eq!(names(&face), ["c"]);
    assert!(matches!(face.mode, Mode::Searching));
}

#[test]
fn a_key_that_asks_says_so_and_what_is_pasted_answers_nothing() {
    let mut sleeping = Sleeping::start();
    let mut face = face(vec![sleeping.process()]);
    assert_eq!(
        face.press(Key::Char('e')),
        Did::Go,
        "nothing chosen to ask of"
    );
    face.press(Key::Down);
    for asks in [Key::Char('e'), Key::Delete] {
        assert_eq!(face.press(asks), Did::Asked, "{asks:?}");
        assert_eq!(face.press(Key::Pasted('y')), Did::Go);
        assert!(matches!(face.mode, Mode::Asking(_)), "{asks:?}");
        face.press(Key::Escape);
    }
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
}

#[test]
fn ending_asks_and_enter_escape_n_or_e_again_leave_the_process_running() {
    let mut sleeping = Sleeping::start();
    let mut face = sleeping_face(&sleeping);
    for no in [Key::Enter, Key::Escape, Key::Char('n')] {
        face.press(Key::Char('e'));
        assert!(matches!(&face.mode, Mode::Asking(question) if question.ending() == Ending::Term));
        face.press(no);
        assert!(matches!(face.mode, Mode::Browsing), "{no:?}");
    }
    face.press(Key::Delete);
    for pressed in [
        Key::Char('e'),
        Key::Delete,
        Key::Down,
        Key::Char('q'),
        Key::Tab,
        Key::Char('g'),
        Key::Char(' '),
    ] {
        assert_eq!(face.press(pressed), Did::Go);
        assert!(
            matches!(face.mode, Mode::Asking(_)),
            "{pressed:?} answers nothing"
        );
    }
    assert!(
        !face.whole && face.graphs && face.watch.held.is_none(),
        "nor does anything else"
    );
    face.press(Key::Escape);
    std::thread::sleep(Duration::from_millis(50));
    assert!(sleeping.running());
    assert_eq!(face.watch.said, None);
}

#[test]
fn y_ends_the_process_and_one_still_there_at_the_next_reading_is_offered_sigkill() {
    let mut sleeping = Sleeping::start();
    let process = sleeping.process();
    let named = Named::of(&process);
    let mut face = sleeping_face(&sleeping);
    // A process that ignores SIGTERM stands in for one that would not
    // end: this one does, but is read once more as though it had not.
    face.press(Key::Char('e'));
    face.press(Key::Char('y'));
    assert_eq!(face.watch.said, Some(Said::Asked(named.clone())));
    assert_eq!(sleeping.ended().signal(), Some(signal::TERM));
    face.take(
        Ok(Reading {
            processes: vec![process.clone()],
        }),
        System::default(),
        SECOND,
    );
    assert_eq!(face.watch.said, Some(Said::StillRunning(named.clone())));
    face.press(Key::Down);
    face.take(
        Ok(Reading {
            processes: vec![process],
        }),
        System::default(),
        SECOND,
    );
    assert_eq!(face.watch.said, None, "it is said once");
    face.press(Key::Char('e'));
    let ending = match &face.mode {
        Mode::Asking(question) => Some(question.ending()),
        _ => None,
    };
    // It has ended, and been waited for, so it cannot be asked of.
    assert_eq!(ending, None);
    assert_eq!(face.watch.said, Some(Said::Refused(Refused::Gone, named)));
}

#[test]
fn a_process_asked_again_after_it_lasted_a_reading_is_killed() {
    let mut sleeping = Sleeping::start();
    let process = sleeping.process();
    let mut face = sleeping_face(&sleeping);
    // As though SIGTERM had been sent, and no reading made since.
    face.watch.asked.push(Asked {
        id: process.id,
        lasted: false,
    });
    face.press(Key::Char('e'));
    assert!(matches!(&face.mode, Mode::Asking(question) if question.ending() == Ending::Term));
    face.press(Key::Escape);
    // And had it not ended at the reading after.
    face.watch.asked[0].lasted = true;
    face.press(Key::Char('e'));
    assert!(matches!(&face.mode, Mode::Asking(question) if question.ending() == Ending::Kill));
    face.press(Key::Char('y'));
    assert_eq!(face.watch.said, Some(Said::Killed(Named::of(&process))));
    assert_eq!(sleeping.ended().signal(), Some(signal::KILL));
}

#[test]
fn a_process_asked_to_end_that_has_is_let_go_without_a_word() {
    let mut face = five();
    face.watch.asked.push(Asked {
        id: Id::new(9, 1000).unwrap(),
        lasted: false,
    });
    face.take(
        Ok(Reading {
            processes: vec![process(1, "a")],
        }),
        System::default(),
        SECOND,
    );
    assert!(face.watch.asked.is_empty());
    assert_eq!(face.watch.said, None);
}

#[test]
fn a_process_that_cannot_be_asked_of_or_ends_before_the_answer_is_said_to_have_ended() {
    let mut sleeping = Sleeping::start();
    let process = sleeping.process();
    let mut face = sleeping_face(&sleeping);
    face.press(Key::Char('e'));
    sleeping.0.kill().unwrap();
    sleeping.0.wait().unwrap();
    face.press(Key::Char('y'));
    let gone = Some(Said::Refused(Refused::Gone, Named::of(&process)));
    assert_eq!(face.watch.said, gone);
    face.press(Key::Char('e'));
    assert_eq!(face.watch.said, gone);
    assert!(matches!(face.mode, Mode::Browsing));
}

#[test]
fn the_chosen_process_ending_is_said_and_a_reading_that_failed_too() {
    let mut face = five();
    face.press(Key::Down);
    face.take(
        Ok(Reading {
            processes: vec![process(2, "b")],
        }),
        System::default(),
        SECOND,
    );
    assert_eq!(
        face.watch.said,
        Some(Said::Ended(Named::of(&process(1, "a"))))
    );
    assert_eq!(chosen(&face), Some("b"));
    face.take(Err(io::Error::other("no proc")), System::default(), SECOND);
    assert_eq!(
        face.watch.said,
        Some(Said::Unreadable("no proc".to_owned()))
    );
    assert_eq!(names(&face), ["b"], "what was read last is kept");
    assert_eq!(face.watch.readings, 3);
}

#[test]
fn a_key_lets_go_of_what_was_said() {
    let mut face = five();
    face.watch.said = Some(Said::NothingChosen);
    face.press(Key::Down);
    assert_eq!(face.watch.said, None);
}

#[test]
fn a_paste_is_searched_for_as_it_is_drawn_or_a_key_comes_and_no_further_than_a_search_takes() {
    let mut face = face(vec![process(1, "bash"), process(2, "zsh")]);
    let paste = |text: &str| {
        let mut keys = vec![Key::Paste];
        keys.extend(text.chars().map(Key::Pasted));
        keys
    };
    face.press(Key::Char('/'));
    press(&mut face, &paste("zs"));
    let words = Words::in_languages(&omorfos_i18n::TASKS, &[]);
    face.draw(
        Size {
            columns: 80,
            rows: 24,
        },
        &words,
        false,
    );
    assert_eq!(names(&face), ["zsh"], "found as it is drawn");
    press(&mut face, &paste("h"));
    face.press(Key::Enter);
    assert_eq!((face.typed.as_str(), names(&face)), ("zsh", vec!["zsh"]));
    // A whole log pasted by mistake is let go of past what a search takes.
    face.press(Key::Escape);
    face.press(Key::Char('/'));
    press(&mut face, &paste(&"b".repeat(LONGEST + 100)));
    face.press(Key::Enter);
    assert_eq!(face.typed.chars().count(), LONGEST);
    assert_eq!(names(&face), Vec::<&str>::new());
    typed(&mut face, "/x");
    assert_eq!(face.typed.chars().count(), LONGEST, "nor typed");
}
