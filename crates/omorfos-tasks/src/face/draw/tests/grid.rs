//! The whole head, as Tab shows it: one grid for every part, lines between
//! its groups of parts where the rows allow, and the cores in as many rows
//! as are left (ADR 137, the maintainer's ask of 8 December 2026).

use super::*;
use crate::screen::{Glyphs, Screen, Writing};
use std::ops::RangeInclusive;

/// The line drawn between groups of parts, and under the head, `columns`
/// wide.
fn rule(columns: usize) -> String {
    "─".repeat(columns)
}

/// A row of the whole head of [`busy_face`] 110 columns wide, as
/// [`grid_row`] has it: its names as wide as `input and output`, its
/// figures as a card's memory, and its graphs across the fifty-four left.
fn busy_row(label: &str, name: &str, figure: &str, steps: Option<&str>) -> String {
    grid_row([16, 25, 54], label, name, figure, steps)
}

#[test]
fn the_whole_head_stands_on_one_grid_each_figure_set_right_and_before_its_graph() {
    let mut face = whole(busy_face());
    let lines = face.draw(size(110, 60), &words(), false);
    assert_eq!(
        texts(&lines[..24]),
        [
            busy_row("Processor", "", "50%", Some("▄")).as_str(),
            &busy_row("", "", "load 1.0, 0.5, 0.2", None),
            &busy_row("Cores", "0", "100%", Some("█")),
            &busy_row("", "1", "0.0%", Some(" ")),
            &rule(110),
            &busy_row("Memory", "", "4.0 GiB of 16 GiB", Some("▂▂")),
            &busy_row("Swap", "", "0 B of 2.0 GiB", Some("  ")),
            &busy_row("Waiting", "processor", "1.0%", Some("  ")),
            &busy_row("", "input and output", "25%", Some("▂▂")),
            &rule(110),
            &busy_row("Disks", "sda", "read 2.0 KiB/s", Some("█")),
            &busy_row("", "", "wrote 1.0 KiB/s", Some("█")),
            &busy_row("Network", "wlan0", "received 1.0 MiB/s", Some("█")),
            &busy_row("", "", "sent 0 B/s", Some(" ")),
            &busy_row("Heat", "nvme", "61 °C", Some("▅▅")),
            &busy_row("", "Package id 0", "54 °C", Some("▄▄")),
            &busy_row("", "acpitz", "48 °C", Some("▄▄")),
            &busy_row("Battery", "BAT0", "80%", Some("▆▆")),
            &busy_row("", "discharging", "9.5 W", Some("██")),
            &busy_row("Graphics", "card0", "busy 50%", Some("▄▄")),
            &busy_row("", "", "memory 1.0 GiB of 8.0 GiB", Some("▁▁")),
            &busy_row("", "card1", "memory 1.0 GiB of 8.0 GiB", Some("▁▁")),
            &rule(110),
            &lines[23].text,
        ]
    );
    assert!(lines[23].text.starts_with(HEAD), "{:?}", lines[23]);
    assert!(lines.iter().all(|line| !line.text.contains("Not said")));
    // Each part's name in bold, and only that; a figure that is nothing
    // faint; and the lines faint, all of each.
    let styled = |wanted: Style| -> Vec<&str> {
        lines[..23]
            .iter()
            .filter(|line| !line.text.starts_with('─'))
            .flat_map(Line::segments)
            .filter(|&(_, style)| style == wanted)
            .map(|(text, _)| text)
            .collect()
    };
    assert_eq!(
        styled(Style::BOLD),
        [
            "Processor",
            "Cores",
            "Memory",
            "Swap",
            "Waiting",
            "Disks",
            "Network",
            "Heat",
            "Battery",
            "Graphics"
        ]
    );
    assert_eq!(styled(Style::DIM), ["0.0%", "0 B of 2.0 GiB", "sent 0 B/s"]);
    for line in lines[..23].iter().filter(|line| line.text.starts_with('─')) {
        assert_eq!(segments(line), [(rule(110).as_str(), Style::DIM)]);
    }
}

#[test]
fn the_columns_of_the_grid_stay_where_they_were_as_figures_narrow_until_tab_is_pressed() {
    let mut face = whole(busy_face());
    // Where the figure of memory ends, set to the right of its column, after
    // the names and the figures.
    let figure_end = |face: &mut Face| {
        let lines = face.draw(size(110, 60), &words(), false);
        let memory = lines.iter().find(|line| line.text.starts_with("Memory"));
        memory.and_then(|line| {
            line.text
                .find("16 GiB")
                .map(|at| width(&line.text[..at]) + 6)
        })
    };
    assert_eq!(figure_end(&mut face), Some(11 + 16 + 2 + 25));
    // The cards, whose figure was the widest, gone, and what waits for input
    // and output, whose name was: the columns are as wide as they were, so
    // that nothing moves.
    let mut later = machine(50, 50, 1024);
    later.cards.clear();
    later.pressure.io = None;
    face.take(Ok(Reading::default()), later, Duration::from_secs(1));
    assert_eq!(
        figure_end(&mut face),
        Some(11 + 16 + 2 + 25),
        "a reading on"
    );
    // Shown again, the head is laid out anew: names as wide as `Package id
    // 0`, and figures as the load.
    face.press(Key::Tab);
    face.press(Key::Tab);
    assert_eq!(figure_end(&mut face), Some(11 + 12 + 2 + 18));
}

#[test]
fn where_the_width_leaves_a_graph_narrower_than_eight_none_is_drawn_on_any_row() {
    // Eleven, sixteen, two, twenty-five, two: 56 before the graphs.
    let lines = |columns| {
        let mut face = whole(busy_face());
        head_of(&mut face, size(columns, 60), false)
    };
    let drawn = lines(64);
    assert_eq!(
        drawn[0].text,
        format!("{}  {:>8}", busy_row("Processor", "", "50%", None), "▄"),
        "a graph of eight"
    );
    let bare = lines(63);
    assert_eq!(bare[0].text, busy_row("Processor", "", "50%", None));
    assert_eq!(
        bare[5].text,
        busy_row("Memory", "", "4.0 GiB of 16 GiB", None)
    );
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    for line in &bare {
        assert!(!line.text.contains(blocks), "{line:?}");
        assert_eq!(line.text, line.text.trim_end(), "nothing after the figures");
    }
}

/// The `count` lines of `head` from the first that starts with `part`.
fn from<'a>(head: &'a [Line], part: &str, count: usize) -> Vec<&'a str> {
    let at = head
        .iter()
        .position(|line| line.text.starts_with(part))
        .unwrap();
    texts(&head[at..at + count])
}

#[test]
fn narrower_than_the_grid_each_part_stands_on_columns_of_its_own_without_graphs() {
    // The grid would take eleven, sixteen, two and twenty-five: 54.
    let mut face = whole(busy_face());
    let head = head_of(&mut face, size(53, 60), false);
    let indent = " ".repeat(11);
    assert_eq!(
        from(&head, "Processor", 2),
        [
            format!("Processor  {:>18}", "50%").as_str(),
            &format!("{indent}load 1.0, 0.5, 0.2"),
        ]
    );
    assert_eq!(
        from(&head, "Waiting", 2),
        [
            format!("Waiting    {:<16}  {:>4}", "processor", "1.0%").as_str(),
            &format!("{indent}input and output  {:>4}", "25%"),
        ]
    );
    assert_eq!(
        from(&head, "Disks", 2),
        [
            format!("Disks      sda  {:>15}", "read 2.0 KiB/s").as_str(),
            &format!("{indent}     wrote 1.0 KiB/s"),
        ]
    );
    assert_eq!(
        from(&head, "Graphics", 3),
        [
            format!("Graphics   card0  {:>25}", "busy 50%").as_str(),
            &format!("{indent}       memory 1.0 GiB of 8.0 GiB"),
            &format!("{indent}card1  memory 1.0 GiB of 8.0 GiB"),
        ]
    );
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    let core = head.iter().position(|line| line.text.starts_with("Cores"));
    let rows = head.iter().enumerate().filter(|(at, _)| Some(*at) != core);
    assert!(
        rows.clone().all(|(_, line)| !line.text.contains(blocks)),
        "{head:#?}"
    );
}

#[test]
fn where_a_part_is_too_wide_for_its_own_columns_its_rows_are_broken_into_words_not_cut() {
    // Nineteen after the names of the parts.
    let mut face = whole(busy_face());
    let head = head_of(&mut face, size(30, 60), false);
    let indent = |text: &str| format!("{:11}{text}", "");
    assert_eq!(
        from(&head, "Waiting", 3),
        [
            "Waiting    processor 1.0%",
            &indent("input and output"),
            &indent("25%"),
        ]
    );
    assert_eq!(
        from(&head, "Network", 3),
        [
            "Network    wlan0",
            &indent("received 1.0 MiB/s"),
            &indent("sent 0 B/s"),
        ]
    );
    assert_eq!(
        from(&head, "Graphics", 6),
        [
            "Graphics   card0 busy 50%",
            &indent("memory 1.0 GiB of"),
            &indent("8.0 GiB"),
            &indent("card1"),
            &indent("memory 1.0 GiB of"),
            &indent("8.0 GiB"),
        ]
    );
}

#[test]
fn on_a_narrow_terminal_every_figure_of_the_head_is_shown_whole() {
    let figures = [
        "50%",
        "load 1.0, 0.5, 0.2",
        "100%",
        "0.0%",
        "4.0 GiB of 16 GiB",
        "0 B of 2.0 GiB",
        "1.0%",
        "25%",
        "read 2.0 KiB/s",
        "wrote 1.0 KiB/s",
        "received 1.0 MiB/s",
        "sent 0 B/s",
        "61 °C",
        "54 °C",
        "48 °C",
        "80%",
        "9.5 W",
        "busy 50%",
        "memory 1.0 GiB of 8.0 GiB",
    ];
    let names = [
        "processor",
        "input and output",
        "sda",
        "wlan0",
        "nvme",
        "Package id 0",
        "acpitz",
        "BAT0",
        "discharging",
        "card0",
        "card1",
    ];
    for columns in [30, 38, 40] {
        let mut face = whole(busy_face());
        let head = head_of(&mut face, size(columns, 60), false);
        assert!(
            head.iter()
                .all(|line| width(&line.text) <= usize::from(columns)),
            "{head:#?}"
        );
        // Each in words, though it be broken over lines.
        let said = texts(&head).join(" ");
        let said = said.split_whitespace().collect::<Vec<_>>().join(" ");
        for wanted in figures.iter().chain(&names) {
            assert!(said.contains(wanted), "{columns}: {wanted:?} in {head:#?}");
        }
    }
}

#[test]
fn on_a_narrow_terminal_the_cores_stand_alone_each_number_and_figure_whole() {
    assert_eq!(
        cores_drawn(2, 11 + 6, 60),
        ["Cores      0 100%", "           1 100%"]
    );
    let cell = |number: u32| format!("{number} 100% {:>12}", "█");
    assert_eq!(
        cores_drawn(2, 30, 60),
        [
            format!("Cores      {}", cell(0)),
            format!("           {}", cell(1))
        ]
    );
}

/// The lines of the whole head of [`busy_face`], 110 columns wide, on a
/// terminal of `rows`.
fn busy_head(rows: u16) -> Vec<String> {
    let mut face = whole(busy_face());
    let lines = head_of(&mut face, size(110, rows), false);
    lines.into_iter().map(|line| line.text).collect()
}

#[test]
fn the_lines_between_groups_of_parts_are_drawn_both_or_neither_after_every_part_has_its_rows() {
    // Twenty-one rows for the head: a row for every device, the two lines
    // between the three groups, and the two cores side by side on one row.
    let head = busy_head(44);
    assert_eq!(head.len(), 21, "{head:#?}");
    let lines: Vec<usize> = (0..head.len())
        .filter(|&at| head[at] == rule(110))
        .collect();
    assert_eq!(
        lines,
        [3, 8],
        "after the cores and after what waits: {head:#?}"
    );
    let cell =
        |number: &str, figure: &str, steps: &str| format!("{number} {figure:>4} {steps:>41}");
    assert_eq!(
        head[2],
        format!(
            "Cores      {}   {}",
            cell("0", "100%", "█"),
            cell("1", "0.0%", " ")
        )
    );
    assert!(head[4].starts_with("Memory") && head[9].starts_with("Disks"));
    // A row fewer: not both lines fit, so neither is drawn, and the cores
    // have a row each.
    let head = busy_head(42);
    assert_eq!(head.len(), 20, "{head:#?}");
    assert!(head.iter().all(|line| !line.contains('─')), "{head:#?}");
    assert_eq!(head[2], busy_row("Cores", "0", "100%", Some("█")));
    assert_eq!(head[3], busy_row("", "1", "0.0%", Some(" ")));
    assert!(head[4].starts_with("Memory"), "{head:#?}");
}

#[test]
fn a_device_never_gives_its_row_to_a_line_between_parts() {
    // Rows enough for every device, and one more, of the two the lines
    // would take: no line, and the cores a row each.
    let head = busy_head(42);
    assert_eq!(head.len(), 20, "{head:#?}");
    assert!(head.iter().all(|line| !line.contains('─')), "{head:#?}");
    assert_eq!(
        head[17..],
        [
            busy_row("Graphics", "card0", "busy 50%", Some("▄▄")),
            busy_row("", "", "memory 1.0 GiB of 8.0 GiB", Some("▁▁")),
            busy_row("", "card1", "memory 1.0 GiB of 8.0 GiB", Some("▁▁")),
        ]
    );
    assert_eq!(head[3], busy_row("", "1", "0.0%", Some(" ")));
}

#[test]
fn the_line_under_the_head_stands_where_an_empty_one_did_and_on_the_console_is_of_dashes() {
    for (whole, at) in [(false, 4), (true, 22)] {
        let mut face = busy_face();
        if whole {
            face.press(Key::Tab);
        }
        let lines = face.draw(size(110, 60), &words(), false);
        assert_eq!(lines[at].text, rule(110), "whole: {whole}");
        assert_eq!(segments(&lines[at]), [(rule(110).as_str(), Style::DIM)]);
        assert!(lines[at + 1].text.starts_with(HEAD), "{lines:#?}");
        let lines = face.draw(size(110, 60), &words(), true);
        assert_eq!(lines[at].text, "-".repeat(110), "whole: {whole}");
        let between = lines[..at].iter().filter(|line| line.text.starts_with('-'));
        assert_eq!(between.count(), if whole { 2 } else { 0 });
    }
}

#[test]
fn with_g_there_is_no_line_to_be_read_aloud_and_an_empty_one_parts_the_head() {
    for whole in [false, true] {
        let mut face = busy_face();
        if whole {
            face.press(Key::Tab);
        }
        face.press(Key::Char('g'));
        let lines = face.draw(size(110, 60), &words(), false);
        let table = lines
            .iter()
            .position(|line| line.text.starts_with(HEAD))
            .unwrap();
        assert_eq!(lines[table - 1].text, "", "whole: {whole}");
        assert!(
            lines[..table]
                .iter()
                .all(|line| !line.text.contains(['─', '-'])),
            "{lines:#?}"
        );
    }
}

#[test]
fn a_line_that_stays_where_it_was_is_not_written_again() {
    let writing = Writing {
        glyphs: Glyphs::Unicode,
        colour: true,
        faint: true,
    };
    let size = size(110, 60);
    let mut face = whole(busy_face());
    let mut screen = Screen::default();
    let mut written = String::new();
    screen.frame(
        face.draw(size, &words(), false),
        size,
        writing,
        &mut written,
    );
    assert_eq!(written.matches('─').count(), 3 * 110, "{written:?}");
    written.clear();
    face.take(
        Ok(Reading {
            processes: vec![process(1, "init")],
        }),
        machine(100, 100, 2048),
        Duration::from_secs(1),
    );
    screen.frame(
        face.draw(size, &words(), false),
        size,
        writing,
        &mut written,
    );
    assert!(written.contains("Processor"), "what changed: {written:?}");
    assert!(!written.contains('─'), "{written:?}");
}

/// The lines of the cores, of a processor of `count` cores each busy all of
/// the time, on a machine that says its load, memory and swap and nothing
/// else, shown whole on a terminal of `columns` and `rows`: from the first
/// of the cores, up to the first that is not of them.
fn cores_drawn(count: u32, columns: u16, rows: u16) -> Vec<String> {
    cores_drawn_with(count, columns, rows, true)
}

/// As [`cores_drawn`], with graphs where `graphs`, and without them, as
/// `g` leaves them out, where not.
fn cores_drawn_with(count: u32, columns: u16, rows: u16, graphs: bool) -> Vec<String> {
    let reading = |busy| {
        let cores = (0..count)
            .map(|number| Core {
                number,
                value: Times { busy, idle: 0 },
            })
            .collect();
        let machine = machine(busy, 0, 0);
        System {
            processor: Some(Processor {
                all: Times { busy, idle: 0 },
                cores,
                booted: None,
            }),
            load: machine.load,
            memory: machine.memory,
            ..System::default()
        }
    };
    let mut face = whole(face(vec![], reading(0)));
    face.take(Ok(Reading::default()), reading(10), Duration::from_secs(1));
    if !graphs {
        face.press(Key::Char('g'));
    }
    let head = head_of(&mut face, size(columns, rows), false);
    let cores = head
        .iter()
        .skip_while(|line| !line.text.starts_with("Cores"));
    cores
        .map(|line| line.text.clone())
        .take_while(|text| text.starts_with("Cores") || text.starts_with(' '))
        .collect()
}

#[test]
fn the_cores_have_a_row_each_on_the_grid_where_the_head_has_rows_left_for_them() {
    // Eleven, the number, two, the widest figure of eighteen, two, and the
    // graph across the rest.
    let core =
        |label: &str, number: u32| format!("{label:<11}{number}  {:>18}  {:>76}", "100%", "█");
    let drawn = cores_drawn(8, 110, 60);
    let wanted: Vec<String> = (0..8)
        .map(|number| core(if number == 0 { "Cores" } else { "" }, number))
        .collect();
    assert_eq!(drawn, wanted);
}

#[test]
fn the_cores_are_in_as_few_columns_as_the_rows_left_allow_each_graph_as_wide_as_they_leave() {
    let cell = |number: u32, steps: usize| format!("{number} 100% {:>steps$}", "█");
    let row = |label: &str, numbers: &[u32], steps: usize| {
        let cells: Vec<String> = numbers.iter().map(|&number| cell(number, steps)).collect();
        format!("{label:<11}{}", cells.join("   "))
    };
    // Four rows for eight: two columns, each half of what is after the
    // names of the parts.
    assert_eq!(
        cores_drawn(8, 110, 22),
        [
            row("Cores", &[0, 1], 41),
            row("", &[2, 3], 41),
            row("", &[4, 5], 41),
            row("", &[6, 7], 41),
        ]
    );
    // Two rows, the fewest that give each a graph of eight readings at the
    // least: four columns.
    let two = [row("Cores", &[0, 1, 2, 3], 15), row("", &[4, 5, 6, 7], 15)];
    assert_eq!(cores_drawn(8, 110, 18), two);
    // A row fewer, which the load is given first: one, as many to it as
    // fit, without graphs.
    assert_eq!(
        cores_drawn(8, 110, 14),
        [format!(
            "Cores      {}",
            (0..8)
                .map(|number| format!("{number} 100%"))
                .collect::<Vec<_>>()
                .join("   ")
        )]
    );
}

#[test]
fn cores_numbered_in_two_figures_keep_their_columns_in_line() {
    let drawn = cores_drawn(11, 110, 60);
    assert_eq!(drawn.len(), 11);
    assert!(drawn[0].starts_with("Cores       0  "), "{drawn:#?}");
    assert!(drawn[10].starts_with("           10  "), "{drawn:#?}");
    let ends: Vec<Option<usize>> = drawn.iter().map(|row| row.find('%')).collect();
    assert!(ends.iter().all(|end| *end == ends[0]), "{drawn:#?}");
    // Side by side, each number as wide as the widest.
    let drawn = cores_drawn(11, 110, 18);
    assert!(drawn[0].starts_with("Cores       0 100% "), "{drawn:#?}");
    assert!(drawn[2].contains("   10 100% "), "{drawn:#?}");
}

#[test]
fn a_battery_is_its_charge_and_then_what_it_is_doing_with_the_power_through_it() {
    let mut system = machine(0, 0, 0);
    system.batteries.push(Battery {
        name: Arc::from("BAT1"),
        charge: None,
        status: Some(Status::NotCharging),
        rate: None,
        left: None,
    });
    let head = busy_head_of(system);
    let battery = head
        .iter()
        .position(|line| line.starts_with("Battery"))
        .unwrap();
    assert_eq!(
        head[battery..battery + 3],
        [
            busy_row("Battery", "BAT0", "80%", Some("▆")),
            busy_row("", "discharging", "9.5 W", Some("█")),
            busy_row("", "BAT1", "", None).trim_end().to_owned(),
        ]
    );
    assert_eq!(
        head[battery + 3],
        busy_row("", "not charging", "", None).trim_end()
    );
}

/// The whole head of a face that has read `system` once, 110 columns wide
/// on a terminal of sixty rows.
fn busy_head_of(system: System) -> Vec<String> {
    let mut face = whole(face(vec![], system));
    let lines = head_of(&mut face, size(110, 60), false);
    lines.into_iter().map(|line| line.text).collect()
}

#[test]
fn a_battery_that_says_less_has_fewer_rows_and_on_one_line_says_what_it_can() {
    let mut system = machine(0, 0, 0);
    system.batteries[0].status = None;
    system.batteries.push(Battery {
        name: Arc::from("BAT1"),
        charge: None,
        status: None,
        rate: None,
        left: None,
    });
    let head = busy_head_of(system.clone());
    let battery = head
        .iter()
        .position(|line| line.starts_with("Battery"))
        .unwrap();
    assert_eq!(
        head[battery..battery + 3],
        [
            busy_row("Battery", "BAT0", "80%", Some("▆")),
            busy_row("", "", "9.5 W", Some("█")),
            "           BAT1".to_owned(),
        ]
    );
    // Without the rows for them, on one line.
    let mut face = whole(face(vec![], system));
    let head = head_of(&mut face, size(110, 22), false);
    let battery = head.iter().find(|line| line.text.starts_with("Battery"));
    assert_eq!(
        battery.map(|line| line.text.as_str()),
        Some(format!("Battery    BAT0 80% {:>8}   9.5 W {:>8}   BAT1", "▆", "█").as_str())
    );
}

#[test]
fn without_graphs_the_cores_take_the_rows_left_as_with_them() {
    // Five rows left for eight: two to a row, in four rows.
    let row = |label: &str, numbers: [u32; 2]| {
        format!("{label:<11}{} 100%   {} 100%", numbers[0], numbers[1])
    };
    assert_eq!(
        cores_drawn_with(8, 110, 22, false),
        [
            row("Cores", [0, 1]),
            row("", [2, 3]),
            row("", [4, 5]),
            row("", [6, 7]),
        ]
    );
    // A row each where there are the rows, on the grid.
    let drawn = cores_drawn_with(8, 110, 60, false);
    assert_eq!(drawn.len(), 8);
    assert_eq!(drawn[7], format!("{:<11}7  {:>18}", "", "100%"));
}

#[test]
fn where_the_head_has_not_the_rows_the_cores_take_they_are_on_one_line_and_counted() {
    // Three rows they would take, as three fit to a row of 29; and six the
    // head has, for the processor, memory, swap and what is not said, on
    // two lines: as many as fit beside how many more, said short.
    assert_eq!(
        cores_drawn(8, 40, 14),
        ["Cores      0 100%   1 100%   6 more"]
    );
    let mut face = whole(face(vec![], machine(0, 0, 0)));
    let mut cores = machine(0, 0, 0);
    let processor = cores.processor.as_mut().unwrap();
    processor.cores = (0..8)
        .map(|number| Core {
            number,
            value: Times { busy: 0, idle: 0 },
        })
        .collect();
    face.take(Ok(Reading::default()), cores, Duration::from_secs(1));
    let head = head_of(&mut face, size(40, 20), false);
    // Every part has its line.
    let parts = [
        "Processor",
        "Cores",
        "Memory",
        "Swap",
        "Waiting",
        "Disks",
        "Heat",
        "Battery",
        "Graphics",
    ];
    for part in parts {
        assert!(
            head.iter().any(|line| line.text.starts_with(part)),
            "{part}: {head:#?}"
        );
    }
}

#[test]
fn where_the_head_is_short_cores_that_fit_one_line_are_all_on_it_and_none_counted() {
    // Ten parts and three rows: the head is cut at its foot, but the two
    // cores, which fit one line, are both on it.
    let mut face = whole(busy_face());
    let lines = face.draw(size(110, 9), &words(), false);
    let cell = |number: &str, figure: &str, steps: &str| format!("{number} {figure} {steps:>41}");
    assert_eq!(
        lines[1].text,
        format!(
            "Cores      {}   {}",
            cell("0", "100%", "█"),
            cell("1", "0.0%", " ")
        )
    );
}

/// A machine as the head was first drawn on, read `read` times a second
/// apart: eight cores each busy a tenth of the time, the processor 16% of
/// it, the load, memory and swap, what waits for each of the three, one
/// disk, three sensors and a full battery; no interface that moved, and no
/// graphics card.
fn laptop(read: u64) -> System {
    let mut system = machine(16 * read, 84 * read, 0);
    let cores = (0..8)
        .map(|number| Core {
            number,
            value: Times {
                busy: 10 * read,
                idle: 90 * read,
            },
        })
        .collect();
    system.processor.as_mut().unwrap().cores = cores;
    system.pressure.memory = Some(Pressure {
        some: 0.0,
        full: None,
    });
    system.disks = vec![traffic("nvme0n1", 0, 0)];
    system.interfaces.clear();
    let heat = |sensor: &str, label: Option<&str>, celsius| Heat {
        sensor: Arc::from(sensor),
        label: label.map(str::to_owned),
        celsius,
    };
    system.heat = vec![
        heat("acpitz", None, 63.0),
        heat("coretemp", Some("CPU"), 63.0),
        heat("coretemp", Some("Package id 0"), 60.0),
    ];
    system.batteries = vec![Battery {
        name: Arc::from("BAT0"),
        charge: Some(1.0),
        status: Some(Status::Full),
        rate: Some(0.0),
        left: None,
    }];
    system.cards.clear();
    system
}

/// A face showing the whole head of [`laptop`], read twice.
fn laptop_face() -> Face {
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    face.take(
        Ok(Reading {
            processes: vec![process(1, "init")],
        }),
        laptop(1),
        Duration::from_secs(1),
    );
    face
}

/// The whole head of [`laptop`], read twice, on a terminal of `columns` and
/// `rows`: the lines before the head of the table.
fn laptop_head(columns: u16, rows: u16) -> Vec<String> {
    let mut face = laptop_face();
    let lines = face.draw(size(columns, rows), &words(), false);
    let table = lines.iter().position(|line| line.style == Style::BOLD);
    let table = table.unwrap_or_else(|| panic!("{lines:#?}"));
    lines[..table]
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

/// [`laptop`] read `read` times, its disk having read `bytes` so far: a disk
/// that moves, as the laptop's does when a program is started.
fn laptop_reading(read: u64, bytes: u64) -> System {
    let mut system = laptop(read);
    system.disks = vec![traffic("nvme0n1", bytes, 0)];
    system
}

/// The lines before the head of the table of `face`, drawn at `columns` and
/// `rows`, after it has taken `reading`, a second after the one before.
fn after(face: &mut Face, reading: System, columns: u16, rows: u16) -> Vec<String> {
    face.take(
        Ok(Reading {
            processes: vec![process(1, "init")],
        }),
        reading,
        Duration::from_secs(1),
    );
    let lines = face.draw(size(columns, rows), &words(), false);
    let table = lines.iter().position(|line| line.style == Style::BOLD);
    let table = table.unwrap_or_else(|| panic!("{lines:#?}"));
    lines[..table]
        .iter()
        .map(|line| line.text.clone())
        .collect()
}

#[test]
fn a_row_once_broken_over_two_lines_stays_so_as_its_figure_narrows_and_the_head_does_not_jump() {
    // At thirty by seventeen, nineteen columns after the names of the parts:
    // the disk's `nvme0n1 read 0 B/s` fits them, and `nvme0n1 read 4.0
    // KiB/s` does not, which breaks it over two lines. Once broken, it stays
    // so, read after read, whatever the disk does: every line stays where it
    // was. The head then has eleven lines where the table and the foot leave
    // it ten, and is cut at its foot, the note's last line with it, for as
    // long as it stays. Nothing stands beside the last line of a row over
    // lines, so the count of the disk's figure not shown, which would need
    // a line more, is left out, read after read.
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    let idle = after(&mut face, laptop_reading(1, 0), 30, 17);
    assert_eq!(idle[5], "Disks      nvme0n1 read 0 B/s", "{idle:#?}");
    assert_eq!(idle.last().map(String::as_str), Some("graphics card"));
    let broken = |read: &str| {
        [
            "Processor  16%   1 more".to_owned(),
            "Cores      0  10%   7 more".to_owned(),
            "Memory     4.0 GiB of 16 GiB".to_owned(),
            "Swap       0 B of 2.0 GiB".to_owned(),
            "Waiting    processor 1.0%".to_owned(),
            "Disks      nvme0n1".to_owned(),
            format!("           read {read}"),
            "Heat       acpitz 63 °C".to_owned(),
            "Battery    BAT0 100%   1 more".to_owned(),
            "Not said here: network, the".to_owned(),
        ]
    };
    let readings = [
        (2, 4096, "4.0 KiB/s"),
        (3, 4096, "0 B/s"),
        (4, 8192, "4.0 KiB/s"),
        (5, 8192, "0 B/s"),
    ];
    for (read, bytes, said) in readings {
        let head = after(&mut face, laptop_reading(read, bytes), 30, 17);
        assert_eq!(head, broken(said), "reading {read}");
    }
}

#[test]
fn a_row_broken_goes_back_to_one_line_where_the_terminal_is_resized_or_tab_pressed() {
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    after(&mut face, laptop_reading(1, 0), 30, 17);
    let busy = after(&mut face, laptop_reading(2, 4096), 30, 17);
    assert_eq!(busy[5], "Disks      nvme0n1", "{busy:#?}");
    // A column wider, where `nvme0n1 read 0 B/s` fits as it did before.
    let wider = after(&mut face, laptop_reading(3, 4096), 31, 17);
    assert_eq!(wider[5], "Disks      nvme0n1 read 0 B/s", "{wider:#?}");
    // And back: what is broken at a width is broken again only where it
    // does not fit.
    let back = after(&mut face, laptop_reading(4, 4096), 30, 17);
    assert_eq!(back[5], "Disks      nvme0n1 read 0 B/s", "{back:#?}");
    assert_eq!(back.last().map(String::as_str), Some("graphics card"));
    let busy = after(&mut face, laptop_reading(5, 8192), 30, 17);
    assert_eq!(busy[5], "Disks      nvme0n1", "{busy:#?}");
    // Rows fewer change nothing of it: it is the width it was broken in.
    let shorter = after(&mut face, laptop_reading(6, 8192), 30, 16);
    assert_eq!(shorter[5], "Disks      nvme0n1", "{shorter:#?}");
    face.press(Key::Tab);
    face.press(Key::Tab);
    let shown = after(&mut face, laptop_reading(7, 8192), 30, 17);
    assert_eq!(shown[5], "Disks      nvme0n1 read 0 B/s", "{shown:#?}");
}

/// [`laptop`] read `read` times a second apart, busy at each even reading
/// and still at each odd one. Busy, its disk reads and writes 4 KiB a
/// second, an interface, `wlan0`, receives 1 MiB a second, 4 MiB of swap
/// is in use and the load is `1.0, 0.5, 0.2`; still, every rate is
/// nothing, no swap is in use and the load is `12, 10, 10`. The interface
/// is shown from the first busy reading on, once it has moved.
fn swinging(read: u64) -> System {
    let busy = read.is_multiple_of(2);
    let moved = read / 2;
    let mut system = laptop(read);
    system.disks = vec![traffic("nvme0n1", 4096 * moved, 4096 * moved)];
    system.interfaces = vec![traffic("wlan0", 1024 * 1024 * moved, 0)];
    let swap = if busy { 4 * 1024 * 1024 } else { 0 };
    system.memory.swap_free = Some(2 * GIB - swap);
    let [one, five, fifteen] = if busy {
        [1.0, 0.5, 0.2]
    } else {
        [12.0, 10.0, 10.0]
    };
    system.load = Some(Load { one, five, fifteen });
    system
}

/// The heads of [`swinging`] read from the first reading to the `last`,
/// drawn `columns` wide and so tall that every row of the head is shown.
fn swung(columns: u16, last: u64) -> Vec<Vec<String>> {
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    (1..=last)
        .map(|read| after(&mut face, swinging(read), columns, 200))
        .collect()
}

/// Where each part's name stands among the lines of `head`, and how many
/// lines it has.
fn places(head: &[String]) -> (Vec<usize>, usize) {
    let named = head.iter().enumerate();
    let named = named.filter(|(_, line)| line.starts_with(|first: char| first.is_alphabetic()));
    (named.map(|(at, _)| at).collect(), head.len())
}

/// Whether `head` has `lines` one after the other.
fn has(head: &[String], lines: &[&str]) -> bool {
    head.windows(lines.len()).any(|window| window == lines)
}

#[test]
fn a_row_without_a_name_keeps_the_most_lines_it_has_taken_and_no_line_of_the_head_moves() {
    // At twenty-five columns, fourteen after the names of the parts: `4.0
    // MiB of 2.0 GiB` of swap and `wrote 4.0 KiB/s` are broken over two
    // lines, `0 B of 2.0 GiB` and `wrote 0 B/s` fit one. Once a row has
    // taken two, it keeps them, the second empty, reading after reading.
    let heads = swung(25, 7);
    let swap = ["Swap       4.0 MiB of 2.0", "           GiB"];
    let wrote = ["           wrote 4.0", "           KiB/s"];
    assert!(has(&heads[1], &swap), "{:#?}", heads[1]);
    assert!(has(&heads[1], &wrote), "{:#?}", heads[1]);
    // Before the swap was used, its one line, and the head a line shorter
    // for it.
    let still = ["Swap       0 B of 2.0 GiB", "Waiting    processor 1.0%"];
    assert!(has(&heads[0], &still), "{:#?}", heads[0]);
    for (at, head) in heads.iter().enumerate().skip(1) {
        let read = at + 1;
        assert_eq!(places(head), places(&heads[1]), "reading {read}: {head:#?}");
        if !read.is_multiple_of(2) {
            let swap = ["Swap       0 B of 2.0 GiB", ""];
            let wrote = ["           wrote 0 B/s", ""];
            assert!(has(head, &swap), "reading {read}: {head:#?}");
            assert!(has(head, &wrote), "reading {read}: {head:#?}");
        }
    }
}

#[test]
fn the_load_once_broken_over_two_lines_keeps_them_while_it_fits_one() {
    // At twenty-six columns, fifteen after the names of the parts: `load
    // 12, 10, 10` fits them and `load 1.0, 0.5, 0.2` does not.
    let heads = swung(26, 7);
    // Before it was broken, the processor stands on columns of its own.
    let first = ["Processor              16%", "           load 12, 10, 10"];
    assert_eq!(heads[0][..2], first, "{:#?}", heads[0]);
    let busy = [
        "Processor  16%",
        "           load 1.0, 0.5,",
        "           0.2",
    ];
    let still = ["Processor  16%", "           load 12, 10, 10", ""];
    for (at, head) in heads.iter().enumerate().skip(1) {
        let read = at + 1;
        assert_eq!(places(head), places(&heads[1]), "reading {read}: {head:#?}");
        let wanted = if read.is_multiple_of(2) { busy } else { still };
        assert_eq!(head[..3], wanted, "reading {read}: {head:#?}");
    }
}

#[test]
fn a_named_row_keeps_the_most_lines_its_figure_has_been_broken_into() {
    // At twenty-five columns: `received 1.0 MiB/s` is broken over two
    // lines under the interface's name, `received 0 B/s` fits one.
    let heads = swung(25, 7);
    let busy = [
        "Network    wlan0",
        "           received 1.0",
        "           MiB/s",
        "           sent 0 B/s",
    ];
    let still = [
        "Network    wlan0",
        "           received 0 B/s",
        "",
        "           sent 0 B/s",
    ];
    for (at, head) in heads.iter().enumerate().skip(1) {
        let read = at + 1;
        let wanted = if read.is_multiple_of(2) { busy } else { still };
        assert!(has(head, &wanted), "reading {read}: {head:#?}");
    }
}

#[test]
fn a_row_kept_at_a_place_its_part_no_longer_has_keeps_nothing_off_its_own_columns() {
    // At thirty-six columns, twenty-five after the names of the parts, too
    // few for the grid of the whole head: a disk named so long that its
    // part's own columns do not fit has its row broken; once it is gone,
    // the disk left stands on its part's own columns again.
    let long = "a-very-long-disk-name";
    let reading = |read: u64, disks: &[&str]| {
        let mut system = laptop(read);
        system.disks = disks.iter().map(|name| traffic(name, 0, 0)).collect();
        system
    };
    let mut face = whole(face(
        vec![process(1, "init")],
        reading(0, &["nvme0n1", long]),
    ));
    let both = after(&mut face, reading(1, &["nvme0n1", long]), 36, 200);
    let broken = [
        "Disks      nvme0n1 read 0 B/s",
        "           wrote 0 B/s",
        "           a-very-long-disk-name",
        "           read 0 B/s",
    ];
    assert!(has(&both, &broken), "{both:#?}");
    let one = after(&mut face, reading(2, &["nvme0n1"]), 36, 200);
    let own = [
        "Disks      nvme0n1   read 0 B/s".to_owned(),
        format!("{:20}wrote 0 B/s", ""),
    ];
    let own = own.each_ref().map(String::as_str);
    assert!(has(&one, &own), "{one:#?}");
}

/// [`laptop`] read `read` times, `used` bytes of its swap in use.
fn swapping(read: u64, used: u64) -> System {
    let mut system = laptop(read);
    system.memory.swap_free = Some(2 * GIB - used);
    system
}

#[test]
fn a_row_kept_at_its_most_lines_is_let_go_where_the_terminal_is_resized_or_tab_pressed() {
    const MIB: u64 = 1024 * 1024;
    let one = ["Swap       0 B of 2.0 GiB", "Waiting    processor 1.0%"];
    let kept = ["Swap       0 B of 2.0 GiB", ""];
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    after(&mut face, swapping(1, 0), 25, 200);
    after(&mut face, swapping(2, 4 * MIB), 25, 200);
    let still = after(&mut face, swapping(3, 0), 25, 200);
    assert!(has(&still, &kept), "{still:#?}");
    // Rows fewer change nothing of it.
    let shorter = after(&mut face, swapping(4, 0), 25, 100);
    assert!(has(&shorter, &kept), "{shorter:#?}");
    // A column wider, where it fits as it did, and back.
    let wider = after(&mut face, swapping(5, 0), 26, 200);
    assert!(has(&wider, &one), "{wider:#?}");
    let back = after(&mut face, swapping(6, 0), 25, 200);
    assert!(has(&back, &one), "{back:#?}");
    after(&mut face, swapping(7, 4 * MIB), 25, 200);
    let still = after(&mut face, swapping(8, 0), 25, 200);
    assert!(has(&still, &kept), "{still:#?}");
    face.press(Key::Tab);
    face.press(Key::Tab);
    let shown = after(&mut face, swapping(9, 0), 25, 200);
    assert!(has(&shown, &one), "{shown:#?}");
}

/// [`laptop`] read `read` times, its sensors sorted by their heat into
/// other places at each reading: `Package id 0`, a name twice as long as
/// `acpitz`, at 70 °C the hottest at each even reading, and at 61 °C
/// between `acpitz`, at 63 °C, and `CPU`, at 58 °C, at each odd one.
fn sensors_swapping(read: u64) -> System {
    let mut system = laptop(read);
    system.heat[1].celsius = 58.0;
    system.heat[2].celsius = if read.is_multiple_of(2) { 70.0 } else { 61.0 };
    system
}

/// [`laptop`] read `read` times, with two disks, `sda` and `sdb`, in place
/// of its one, each reading and writing 4 MiB a second at each even reading
/// and still at each odd one.
fn disks_swinging(read: u64) -> System {
    let mut system = laptop(read);
    let moved = 4 * 1024 * 1024 * (read / 2);
    let disk = |name| traffic(name, moved, moved);
    system.disks = vec![disk("sda"), disk("sdb")];
    system
}

/// Where each part's name stands in the head of a face reading `reading`,
/// from the first reading to the fifth, and how many lines the head has, at
/// every width of `widths` and every height from 10 rows to 40, and given no
/// rows at all, with graphs where `graphs`: the same at each reading as at
/// the second, once each row and each part has taken the most lines it
/// takes.
fn holds_its_length(reading: fn(u64) -> System, widths: RangeInclusive<u16>, graphs: bool) {
    let words = words();
    // No rows at all, where each part has its first figure, and then
    // every height from 10 to 40.
    let heights: Vec<u16> = std::iter::once(0).chain(10..=40).collect();
    for columns in widths.clone() {
        let mut face = whole(face(vec![process(1, "init")], laptop(0)));
        if !graphs {
            face.press(Key::Char('g'));
        }
        let mut second: Vec<(Vec<usize>, usize)> = Vec::new();
        for read in 1..=5 {
            face.take(
                Ok(Reading {
                    processes: vec![process(1, "init")],
                }),
                reading(read),
                Duration::from_secs(1),
            );
            let drawn: Vec<Vec<String>> = heights
                .iter()
                .map(|&rows| {
                    // Every line before the head of the table, the line
                    // under the head with them.
                    let head: Vec<Line> = if rows == 0 {
                        face.head(usize::from(columns), 0, 0, &words, false)
                    } else {
                        let mut lines = face.draw(size(columns, rows), &words, false);
                        let table = lines.iter().position(|line| line.style == Style::BOLD);
                        lines.truncate(table.unwrap_or(0));
                        lines
                    };
                    head.into_iter().map(|line| line.text).collect()
                })
                .collect();
            let now: Vec<_> = drawn.iter().map(|head| places(head)).collect();
            match read {
                1 => {}
                2 => second = now,
                _ => {
                    let then = second.iter().zip(&drawn);
                    for ((rows, now), (then, head)) in heights.iter().zip(now).zip(then) {
                        let at = format!("{columns}x{rows}, reading {read}: {head:#?}");
                        assert_eq!(&now, then, "{at}");
                    }
                }
            }
        }
    }
}

#[test]
fn at_every_size_the_head_neither_gains_nor_loses_a_line_as_counts_fit_beside_figures_and_do_not() {
    // [`swinging`]: busy, a disk's and an interface's figures are wider,
    // and the count of what is not shown fits beside the first of them at
    // one reading and not at the next, between 38 and 43 columns. Each part
    // keeps the most lines it has needed, its count's line with them, as
    // each row keeps the most it has taken: from the first busy reading on,
    // the head is as long as it was then, and each part's name stands where
    // it stood, reading after reading, busy or still.
    holds_its_length(swinging, 20..=120, true);
}

#[test]
fn at_every_size_the_head_neither_gains_nor_loses_a_line_as_sensors_change_places() {
    // [`sensors_swapping`]: the sensors' figures side by side fit two lines
    // in one order and three in the other, from 35 to 40 columns, and a
    // count fits beside the first of them, or does not, by which it is.
    // Each part keeps the most lines its devices' first rows have taken.
    holds_its_length(sensors_swapping, 20..=120, true);
}

#[test]
fn without_graphs_a_part_given_more_lines_than_its_figures_fill_leaves_them_empty() {
    // [`disks_swinging`] without graphs, from 70 to 85 columns: still, the
    // two disks' four figures fit one line side by side, and busy, two;
    // and the disks keep the two lines their first rows took. Given two,
    // and still, they fill one, and the other is left empty, so that the
    // head does not lose it.
    holds_its_length(disks_swinging, 60..=100, false);
}

#[test]
fn a_part_keeps_the_line_its_count_took_until_the_terminal_is_resized_or_tab_pressed() {
    // At forty by twenty, the disk's `nvme0n1 read 0 B/s` has its count
    // beside it, and `read 4.0 KiB/s` has not room for it: busy, the disk
    // is given a line more, which it keeps as it goes still, showing both
    // its rows in them; and the interface, shown from then on, as well.
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    let still = after(&mut face, swinging(1), 40, 20);
    assert_eq!(still.len(), 10, "{still:#?}");
    let busy = after(&mut face, swinging(2), 40, 20);
    assert_eq!(busy.len(), 12, "{busy:#?}");
    let kept = after(&mut face, swinging(3), 40, 20);
    assert_eq!(kept.len(), 12, "{kept:#?}");
    let both = [
        "Disks      nvme0n1   read 0 B/s",
        "                    wrote 0 B/s",
    ];
    assert!(has(&kept, &both), "{kept:#?}");
    // A column wider, where the disk is busy, and back, where it is still:
    // laid out anew, it takes the line its count takes now.
    after(&mut face, swinging(4), 41, 20);
    let back = after(&mut face, swinging(5), 40, 20);
    assert_eq!(back.len(), 10, "{back:#?}");
    let counted = ["Disks      nvme0n1 read 0 B/s   1 more"];
    assert!(has(&back, &counted), "{back:#?}");
    after(&mut face, swinging(6), 40, 20);
    let kept = after(&mut face, swinging(7), 40, 20);
    assert_eq!(kept.len(), 12, "{kept:#?}");
    face.press(Key::Tab);
    face.press(Key::Tab);
    face.take(
        Ok(Reading {
            processes: vec![process(1, "init")],
        }),
        swinging(8),
        Duration::from_secs(1),
    );
    let shown = after(&mut face, swinging(9), 40, 20);
    assert_eq!(shown.len(), 10, "{shown:#?}");
    assert!(has(&shown, &counted), "{shown:#?}");
}

#[test]
fn on_a_small_terminal_each_part_keeps_its_first_figure_and_counts_only_what_is_left_out() {
    // Nineteen columns after the names of the parts, and too few rows for
    // a line each and what is not said: the head takes more than half, as
    // much as leaves the table its head and a row. What does not fit
    // beside a part's first figure is counted, on the line after it where
    // not even that fits beside it, which holds a figure more where it can.
    let indent = |text: &str| format!("{:11}{text}", "");
    assert_eq!(
        laptop_head(30, 20),
        [
            "Processor  16%   1 more".to_owned(),
            "Cores      0  10%   7 more".to_owned(),
            "Memory     4.0 GiB of 16 GiB".to_owned(),
            "Swap       0 B of 2.0 GiB".to_owned(),
            "Waiting    processor 1.0%".to_owned(),
            indent("2 more not shown"),
            "Disks      nvme0n1 read 0 B/s".to_owned(),
            indent("wrote 0 B/s"),
            "Heat       acpitz 63 °C".to_owned(),
            indent("CPU 63 °C   1 more"),
            "Battery    BAT0 100%   1 more".to_owned(),
            "Not said here: network, the".to_owned(),
            "graphics card".to_owned(),
        ]
    );
}

#[test]
fn a_count_on_a_line_of_its_own_is_said_short_where_it_would_not_fit_whole() {
    // At twenty-five columns, fourteen after the names of the parts: `2
    // more not shown` is sixteen wide, and on a line of its own is said as
    // `2 more`, never cut, at every height that gives it a line.
    let mut short = 0;
    for rows in 17..=45 {
        let head = laptop_head(25, rows);
        for line in head.iter().filter(|line| line.contains(" more")) {
            let whole = line.ends_with(" more") || line.ends_with(" more not shown");
            assert!(whole, "25x{rows}: {line:?} in {head:#?}");
        }
        short += head.iter().filter(|line| line.trim() == "2 more").count();
    }
    assert!(short > 0, "no count on a line of its own");
    // At sixteen columns, five after the names of the parts, where even `2
    // more` is wider: it is cut at the edge, as nothing else can be done
    // with it, not left out.
    let narrow = laptop_head(16, 60);
    // ` more` with its last letter cut.
    let more = " more";
    let cut = &more[..more.len() - 1];
    let cut = narrow.iter().any(|line| line.trim_start().ends_with(cut));
    assert!(cut, "{narrow:#?}");
}

#[test]
fn where_the_rows_hold_a_line_for_each_part_and_no_more_each_keeps_its_first_figure_and_the_note() {
    // A line for each of the eight parts and two for what is not said take
    // every row the table and the foot leave: the counts that would take a
    // line of their own are left out, and nothing is cut at the foot.
    let one = [
        "Processor  16%   1 more",
        "Cores      0  10%   7 more",
        "Memory     4.0 GiB of 16 GiB",
        "Swap       0 B of 2.0 GiB",
        "Waiting    processor 1.0%",
        "Disks      nvme0n1 read 0 B/s",
        "Heat       acpitz 63 °C",
        "Battery    BAT0 100%   1 more",
        "Not said here: network, the",
        "graphics card",
    ];
    assert_eq!(laptop_head(30, 17), one);
}

#[test]
fn each_row_more_than_a_line_for_each_part_goes_to_the_next_part_with_a_count_to_say() {
    let line = |text: &str| text.to_owned();
    let indent = |text: &str| format!("{:11}{text}", "");
    // A row more: what is waiting says how many more it has.
    let mut wanted: Vec<String> = [
        "Processor  16%   1 more",
        "Cores      0  10%   7 more",
        "Memory     4.0 GiB of 16 GiB",
        "Swap       0 B of 2.0 GiB",
        "Waiting    processor 1.0%",
        "Disks      nvme0n1 read 0 B/s",
        "Heat       acpitz 63 °C",
        "Battery    BAT0 100%   1 more",
        "Not said here: network, the",
        "graphics card",
    ]
    .map(line)
    .to_vec();
    wanted.insert(5, indent("2 more not shown"));
    assert_eq!(laptop_head(30, 18), wanted);
    // Two: the disks have theirs, in which what would be counted is shown.
    wanted.insert(7, indent("wrote 0 B/s"));
    assert_eq!(laptop_head(30, 19), wanted);
}

/// The whole head of `face` on a terminal `columns` wide and so tall that
/// every row of it is shown: the name of each part, and the lines of what
/// is not said.
fn parts_and_note(face: &mut Face, columns: u16) -> (Vec<String>, Vec<String>) {
    let tall = head_of(face, size(columns, 200), false);
    let at = tall
        .iter()
        .position(|line| line.text.starts_with("Not said"))
        .unwrap_or(tall.len());
    let parts = tall[..at]
        .iter()
        .filter(|line| !line.text.starts_with([' ', '─']))
        .filter_map(|line| line.text.split(' ').next())
        .map(str::to_owned)
        .collect();
    let note = tall[at..].iter().map(|line| line.text.clone()).collect();
    (parts, note)
}

#[test]
fn the_rows_of_a_part_from_its_last_kept_place_on_keep_the_most_lines_of_any_of_them() {
    // A hundred and thirty disks, two hundred and sixty rows, each disk's
    // first broken while it reads: each row before the two hundred and
    // fifty-sixth keeps its own lines, and that row and those after it
    // keep the most of any of them together, a disk's second row the two of
    // its first, the second empty. The first of them is laid before those
    // after it have taken two, so it takes its second line a reading later,
    // and from then on the head holds.
    let reading = |read: u64, bytes: u64| {
        let mut system = laptop(read);
        let disks = (0..130).map(|number| traffic(&format!("disk{number:03}"), bytes, 0));
        system.disks = disks.collect();
        system
    };
    let alone = |head: &[String]| {
        let names = head
            .iter()
            .map(|line| line.trim_start_matches("Disks").trim());
        names
            .filter(|name| name.starts_with("disk") && !name.contains(' '))
            .count()
    };
    let mut face = whole(face(vec![process(1, "init")], reading(0, 0)));
    let busy = after(&mut face, reading(1, 4096), 30, 1000);
    assert_eq!(alone(&busy), 130, "{busy:#?}");
    let idle = after(&mut face, reading(2, 4096), 30, 1000);
    assert_eq!(alone(&idle), 130, "{idle:#?}");
    assert_eq!(idle.len(), busy.len() + 1);
    let busy = after(&mut face, reading(3, 8192), 30, 1000);
    assert_eq!(busy.len(), idle.len(), "{busy:#?}");
    let idle = after(&mut face, reading(4, 8192), 30, 1000);
    assert_eq!(idle.len(), busy.len(), "{idle:#?}");
    let second = |disk: &str| {
        let named = |line: &String| line.trim_start_matches("Disks").trim() == disk;
        let at = idle.iter().position(named);
        at.map(|at| idle[at + 2..at + 4].to_vec())
    };
    let wrote = "           wrote 0 B/s".to_owned();
    let next = "           disk001".to_owned();
    assert_eq!(second("disk000"), Some(vec![wrote.clone(), next]));
    assert_eq!(second("disk129"), Some(vec![wrote, String::new()]));
}

/// A face showing the whole head of [`laptop`] whose disk has read 4 KiB in
/// a second, drawn `columns` wide, and then has been still for a second.
fn settled(columns: u16) -> Face {
    let mut face = whole(face(vec![process(1, "init")], laptop(0)));
    after(&mut face, laptop_reading(1, 4096), columns, 200);
    face.take(
        Ok(Reading {
            processes: vec![process(1, "init")],
        }),
        laptop_reading(2, 4096),
        Duration::from_secs(1),
    );
    face
}

/// What makes a face for a terminal so many columns wide.
type Made = fn(u16) -> Face;

#[test]
fn the_head_is_cut_at_its_foot_only_where_the_terminal_has_not_a_line_for_each_part() {
    let words = words();
    // From where the first figure of every part fits a line: the busy
    // machine's network says one wider than nineteen columns. And of the
    // laptop whose disk has read, its first row is broken over two lines
    // below thirty-three columns, where `nvme0n1 read 4.0 KiB/s` does not
    // fit, and stays so though the disk is still.
    let faces: [(Made, u16, u16); 3] = [
        (|_| laptop_face(), 30, 0),
        (|_| whole(busy_face()), 36, 0),
        (settled, 30, 33),
    ];
    for (made, narrowest, broken_below) in faces {
        for columns in narrowest..=120_u16 {
            let mut face = made(columns);
            let (parts, note) = parts_and_note(&mut face, columns);
            let wide = usize::from(columns);
            let foot = face.foot(wide, &words, false).len();
            // Given no rows, the head takes the fewest it can: a line for
            // each part, a line more for a row broken, and what is not said.
            let broken = usize::from(columns < broken_below);
            let least = parts.len() + broken + note.len();
            let fewest = face.head(wide, 0, 0, &words, false);
            assert_eq!(fewest.len(), least, "{columns}: {:#?}", texts(&fewest));
            for rows in 10..=40_u16 {
                let [most, longest] = room_of_head(usize::from(rows), 0, foot, false);
                if least > longest {
                    continue;
                }
                // What the head makes of the rows it is given is drawn,
                // every line of it.
                let planned = face.head(wide, most - 1, longest, &words, false);
                let drawn = head_of(&mut face, size(columns, rows), false);
                let at = format!("{columns}x{rows}: {:#?}", texts(&drawn));
                assert_eq!(texts(&drawn), texts(&planned), "{at}");
                for part in &parts {
                    let named = drawn
                        .iter()
                        .any(|line| line.text.starts_with(part.as_str()));
                    assert!(named, "{part} at {at}");
                }
                let end = drawn.len() - note.len();
                assert_eq!(texts(&drawn[end..]), note, "{at}");
                let disk = drawn.iter().find(|line| line.text.starts_with("Disks"));
                let alone = disk.is_some_and(|line| line.text == "Disks      nvme0n1");
                assert_eq!(alone, broken > 0, "{at}");
            }
        }
    }
}

#[test]
fn rows_the_cores_cannot_stand_side_by_side_in_are_given_to_them_counted() {
    // Eight rows of the head, at forty columns without graphs: the
    // processor's two, memory, swap and two lines of what is not said have
    // six, and the cores, which would take three side by side, the two
    // left, as many in them as fit and how many more.
    assert_eq!(
        cores_drawn_with(8, 40, 18, false),
        [
            "Cores      0 100%   1 100%   2 100%",
            "           3 100%   4 100%   3 more",
        ]
    );
}

#[test]
fn on_a_terminal_of_forty_by_twenty_four_the_devices_have_their_rows_before_the_cores() {
    // The maintainer's choice of 8 December 2026: each device its first
    // row before the cores more than a line, as many as fit and how many
    // more.
    assert_eq!(
        laptop_head(40, 24),
        [
            "Processor  16%   load 1.0, 0.5, 0.2".to_owned(),
            "Cores      0  10%   1  10%   6 more".to_owned(),
            "Memory     4.0 GiB of 16 GiB".to_owned(),
            "Swap       0 B of 2.0 GiB".to_owned(),
            "Waiting    processor 1.0%   memory 0.0%".to_owned(),
            "           input and output 25%".to_owned(),
            "Disks      nvme0n1 read 0 B/s   1 more".to_owned(),
            "Heat       acpitz 63 °C   2 more".to_owned(),
            "Battery    BAT0 100%   full 0.0 W".to_owned(),
            "Not said here: network, the graphics".to_owned(),
            "card".to_owned(),
            "─".repeat(40),
        ]
    );
}

#[test]
fn the_cores_count_on_a_line_of_their_own_only_after_each_device_has_its_first_row() {
    // The maintainer's choice of 8 December 2026: the devices' first rows
    // before the cores more than a line, the line that counts them among
    // it. At twenty-five columns, fourteen after the names of the parts,
    // `7 more` does not fit beside the first core, `0  10%`, and would take
    // a line of its own.
    let counted = |head: &[String]| {
        let cores = head.iter().position(|line| line.starts_with("Cores"));
        let next = cores.and_then(|cores| head.get(cores + 1));
        next.is_some_and(|line| line.starts_with("           7 more"))
    };
    // Eighteen rows of the head, half of thirty-nine but the line under it,
    // a row short of it: every other part has its count and each device its
    // first row, as the second of what is waited for and of the sensors, but
    // the cores have not their count.
    let short = laptop_head(25, 39);
    for wanted in [
        "Cores      0  10%",
        "           memory 0.0%",
        "           wrote 0 B/s",
        "           CPU 63 °C",
        "           full  0.0 W",
    ] {
        assert!(short.contains(&wanted.to_owned()), "{wanted}: {short:#?}");
    }
    assert!(!counted(&short), "{short:#?}");
    // A row more, and the cores have theirs.
    let tall = laptop_head(25, 40);
    assert!(counted(&tall), "{tall:#?}");
}

#[test]
fn at_thirty_by_twenty_the_whole_head_leaves_the_table_its_head_and_a_single_row() {
    let processes: Vec<Process> = (1..=6).map(|number| process(number, "zzq")).collect();
    let mut face = whole(face(processes.clone(), laptop(0)));
    face.take(Ok(Reading { processes }), laptop(1), Duration::from_secs(1));
    let lines = face.draw(size(30, 20), &words(), false);
    assert_eq!(lines.len(), 20, "{lines:#?}");
    let rows: Vec<&str> = texts(&lines)
        .into_iter()
        .filter(|text| text.contains("zzq"))
        .collect();
    assert_eq!(rows.len(), 1, "{lines:#?}");
    let foot = face.foot(30, &words(), false).len();
    // The head of the table, and under it the one row.
    assert_eq!(lines[20 - foot - 2].style, Style::BOLD, "{lines:#?}");
    assert_eq!(lines[20 - foot - 1].text, rows[0], "{lines:#?}");
}

#[test]
fn what_the_machine_does_not_say_is_broken_into_words_over_lines_in_either_head() {
    let mut face = face(vec![], System::default());
    let lines = face.draw(size(30, 30), &words(), false);
    assert_eq!(
        texts(&lines[1..3]),
        ["Not said here: load, memory,", "swap, waiting"]
    );
}

#[test]
fn a_figure_once_too_wide_for_the_grid_keeps_the_head_off_it_until_tab_is_pressed() {
    // With the cards, the grid would take eleven, sixteen, two and
    // twenty-five; without them, eleven, sixteen, two and eighteen.
    let memory = |face: &mut Face| {
        let lines = face.draw(size(50, 60), &words(), false);
        let memory = lines.iter().find(|line| line.text.starts_with("Memory"));
        memory.map(|line| line.text.clone())
    };
    let mut face = whole(busy_face());
    let own = Some("Memory     4.0 GiB of 16 GiB".to_owned());
    assert_eq!(memory(&mut face), own);
    let mut later = machine(50, 50, 1024);
    later.cards.clear();
    face.take(Ok(Reading::default()), later, Duration::from_secs(1));
    assert_eq!(memory(&mut face), own, "the card's memory once seen");
    face.press(Key::Tab);
    face.press(Key::Tab);
    assert_eq!(
        memory(&mut face),
        Some(grid_row(
            [16, 18, 0],
            "Memory",
            "",
            "4.0 GiB of 16 GiB",
            None
        ))
    );
}

#[test]
fn a_figure_once_too_wide_for_the_grid_is_let_go_where_the_terminal_is_resized() {
    // As above: the card's memory once seen keeps the head off the grid at
    // fifty columns, until the terminal is resized, which lays it out anew.
    let memory = |face: &mut Face, columns| {
        let lines = face.draw(size(columns, 60), &words(), false);
        let memory = lines.iter().find(|line| line.text.starts_with("Memory"));
        memory.map(|line| line.text.clone())
    };
    let mut face = whole(busy_face());
    let own = Some("Memory     4.0 GiB of 16 GiB".to_owned());
    assert_eq!(memory(&mut face, 50), own);
    let mut later = machine(50, 50, 1024);
    later.cards.clear();
    face.take(Ok(Reading::default()), later, Duration::from_secs(1));
    assert_eq!(memory(&mut face, 50), own, "the card's memory once seen");
    let grid = grid_row([16, 18, 0], "Memory", "", "4.0 GiB of 16 GiB", None);
    assert_eq!(memory(&mut face, 49), Some(grid.clone()), "resized");
    assert_eq!(memory(&mut face, 50), Some(grid), "and back");
}
