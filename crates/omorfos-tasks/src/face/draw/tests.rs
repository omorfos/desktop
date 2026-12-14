use super::*;
use crate::end::Refused;
use crate::face::format::width;
use crate::keys::Key;
use crate::parse::{Processor, Times};
use crate::process::{Id, Process, Reading};
use crate::read::Units;
use crate::screen::Colour;
use crate::system::Usage;
use crate::system::{
    Battery, Card, Core, Heat, Load, Memory, Pressure, Pressures, Status, System, Traffic,
};
use crate::testing::Sleeping;
use crate::watch::{Asked, Named};
use rustix::io::Errno;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

const UNITS: Units = Units {
    ticks_per_second: 100,
    page_size: 4096,
};

const GIB: u64 = 1024 * 1024 * 1024;

const GREEN: Style = Style::coloured(Colour::Green);
const YELLOW: Style = Style::coloured(Colour::Yellow);
const RED: Style = Style::coloured(Colour::Red);

/// The line under the head, and between its groups of parts, 80 columns
/// wide.
fn rule80() -> String {
    "─".repeat(80)
}

/// A row of the whole head's grid of columns `[name, figure, graph]` wide:
/// `label` in its column of eleven, `name` in that of what the row is of,
/// `figure` set to the right of its column, and the latest of its graph,
/// `steps`, at the right of its; nothing after what says nothing.
fn grid_row(
    [name_width, figure_width, graph_width]: [usize; 3],
    label: &str,
    name: &str,
    figure: &str,
    steps: Option<&str>,
) -> String {
    let graph = steps.map_or_else(String::new, |steps| format!("  {steps:>graph_width$}"));
    format!("{label:<11}{name:<name_width$}  {figure:>figure_width$}{graph}")
}

/// The widths of the grid of [`machine`] 200 columns wide: its names as
/// wide as `input and output`, its figures as a card's memory, and its
/// graphs across the rest.
const MACHINE_200: [usize; 3] = [16, 25, 144];

fn words() -> Words {
    Words::in_languages(&omorfos_i18n::TASKS, &[])
}

fn size(columns: u16, rows: u16) -> Size {
    Size { columns, rows }
}

fn process(number: i32, name: &str) -> Process {
    Process {
        id: Id::new(number, 1000).unwrap(),
        parent: 1,
        name: name.to_owned(),
        command: format!("/usr/bin/{name} --flag"),
        user: Arc::from("alice"),
        ticks: 0,
        threads: 1,
        resident: 256,
        kernel: false,
    }
}

/// A face that has read `processes` and `system` once.
fn face(processes: Vec<Process>, system: System) -> Face {
    let mut face = Face::new(UNITS, PathBuf::from("/"));
    face.take(Ok(Reading { processes }), system, Duration::from_secs(1));
    face
}

/// `face`, its head shown whole, as Tab shows it.
fn whole(mut face: Face) -> Face {
    face.press(Key::Tab);
    face
}

/// Each line's text.
fn texts(lines: &[Line]) -> Vec<&str> {
    lines.iter().map(|line| line.text.as_str()).collect()
}

/// A line's parts, each in its style.
fn segments(line: &Line) -> Vec<(&str, Style)> {
    line.segments().collect()
}

/// A bar `inner` wide inside its brackets, filled with `fill`.
fn bar(fill: &str, inner: usize) -> String {
    format!("[{fill}{}]", " ".repeat(inner - fill.chars().count()))
}

fn traffic(name: &str, inward: u64, outward: u64) -> Traffic<u64> {
    Traffic {
        name: Arc::from(name),
        inward,
        outward,
    }
}

/// A machine that says every part of itself, as a reading of it sees it
/// when its processor has been `busy` and `idle` so far, and its disk and
/// interface moved `moved` bytes.
fn machine(busy: u64, idle: u64, moved: u64) -> System {
    let times = |busy, idle| Times { busy, idle };
    let card = |name: &str, busy| Card {
        name: Arc::from(name),
        busy,
        memory: Some(Usage {
            used: GIB,
            total: 8 * GIB,
        }),
        frequency: None,
    };
    let heat = |sensor: &str, label: Option<&str>, celsius| Heat {
        sensor: Arc::from(sensor),
        label: label.map(str::to_owned),
        celsius,
    };
    System {
        processor: Some(Processor {
            all: times(busy, idle),
            cores: vec![
                Core {
                    number: 0,
                    value: times(busy * 2, 0),
                },
                Core {
                    number: 1,
                    value: times(0, idle * 2),
                },
            ],
            booted: None,
        }),
        load: Some(Load {
            one: 1.0,
            five: 0.5,
            fifteen: 0.2,
        }),
        memory: Memory {
            total: Some(16 * GIB),
            available: Some(12 * GIB),
            swap_total: Some(2 * GIB),
            swap_free: Some(2 * GIB),
            ..Memory::default()
        },
        pressure: Pressures {
            processor: Some(Pressure {
                some: 0.01,
                full: None,
            }),
            memory: None,
            io: Some(Pressure {
                some: 0.25,
                full: Some(0.1),
            }),
        },
        disks: vec![traffic("sda", 2 * moved, moved)],
        interfaces: vec![traffic("wlan0", 1024 * moved, 0)],
        heat: vec![
            heat("coretemp", Some("Package id 0"), 54.4),
            heat("acpitz", None, 48.0),
            heat("nvme", None, 61.0),
            heat("cold", None, 30.0),
        ],
        batteries: vec![Battery {
            name: Arc::from("BAT0"),
            charge: Some(0.8),
            status: Some(Status::Discharging),
            rate: Some(-9.54),
            left: None,
        }],
        cards: vec![card("card0", Some(0.5)), card("card1", None)],
        ..System::default()
    }
}

/// A face that has read [`machine`] twice, a second apart.
fn busy_face() -> Face {
    let mut face = face(vec![process(1, "init")], machine(0, 0, 0));
    face.take(
        Ok(Reading {
            processes: vec![process(1, "init")],
        }),
        machine(50, 50, 1024),
        Duration::from_secs(1),
    );
    face
}

/// The lines of the head of `face`, drawn at `size`: those before the head
/// of the table, the one line in bold all of it, but the empty one, or the
/// line, that parts them.
fn head_of(face: &mut Face, size: Size, console: bool) -> Vec<Line> {
    let mut lines = face.draw(size, &words(), console);
    let table = lines
        .iter()
        .position(|line| line.style == Style::BOLD)
        .unwrap();
    lines.truncate(table);
    let parting = |line: &Line| line.text.chars().all(|character| "─-".contains(character));
    if lines.last().is_some_and(parting) {
        lines.pop();
    }
    lines
}

#[test]
fn the_quiet_head_has_a_bar_each_for_the_processor_memory_and_what_waits_its_figure_first() {
    let lines = busy_face().draw(size(80, 30), &words(), false);
    // The figures in a column as wide as the widest, a bar to the width
    // that leaves, and the load and the swap in a column after it.
    let half = bar(&"█".repeat(19), 38);
    let quarter = bar("█████████▌", 38);
    assert_eq!(
        texts(&lines[..6]),
        [
            format!("Processor  {:<17}  {half}  load 1.0", "50%").as_str(),
            &format!("Memory     4.0 GiB of 16 GiB  {quarter}  swap 0 B"),
            &format!("Waiting    {:<17}  {quarter}", "i/o 25%"),
            "Tab shows cores, disks, network, heat, battery, graphics",
            &rule80(),
            &lines[5].text,
        ]
    );
    assert!(lines[5].text.starts_with(HEAD), "{:?}", lines[5]);
    assert_eq!(
        segments(&lines[0]),
        [
            ("Processor", Style::BOLD),
            (format!("  {:<17}  [", "50%").as_str(), Style::PLAIN),
            (&"█".repeat(19), GREEN),
            (&format!("{}]  load 1.0", " ".repeat(19)), Style::PLAIN),
        ]
    );
    assert_eq!(
        segments(&lines[1]),
        [
            ("Memory", Style::BOLD),
            ("     4.0 GiB of 16 GiB  [", Style::PLAIN),
            ("█████████▌", GREEN),
            (&format!("{}]  ", " ".repeat(28)), Style::PLAIN),
            ("swap 0 B", Style::DIM),
        ],
        "a figure that is nothing is faint"
    );
    assert_eq!(
        segments(&lines[2]),
        [
            ("Waiting", Style::BOLD),
            (format!("    {:<17}  [", "i/o 25%").as_str(), Style::PLAIN),
            ("█████████▌", YELLOW),
            (&format!("{}]", " ".repeat(28)), Style::PLAIN),
        ],
        "a quarter of the time waited is much"
    );
    assert_eq!(
        segments(&lines[3]),
        [
            ("Tab", Style::KEY),
            (
                " shows cores, disks, network, heat, battery, graphics",
                Style::PLAIN
            )
        ]
    );
}

/// The styles of the fill of the bars of the processor, memory and what
/// waits, of a machine whose processor was `busy` hundredths of the time,
/// whose memory has `available` GiB of 16 left, and whose input and output
/// was waited for `waited` of the time.
fn colours(busy: u64, available: u64, waited: f64) -> Vec<Style> {
    let mut later = machine(busy, 100 - busy, 0);
    later.memory.available = Some(available * GIB);
    later.pressure.io = Some(Pressure {
        some: waited,
        full: None,
    });
    let mut face = face(vec![], machine(0, 0, 0));
    face.take(Ok(Reading::default()), later, Duration::from_secs(1));
    let lines = face.draw(size(80, 30), &words(), false);
    lines[..3]
        .iter()
        .map(|line| {
            let fill = line.segments().find(|(text, _)| text.starts_with('█'));
            fill.map_or(Style::PLAIN, |(_, style)| style)
        })
        .collect()
}

#[test]
fn a_bar_is_green_then_yellow_from_three_fifths_and_red_from_most_and_sooner_for_waiting() {
    assert_eq!(colours(59, 7, 0.09), [GREEN, GREEN, GREEN]);
    assert_eq!(colours(60, 6, 0.10), [YELLOW, YELLOW, YELLOW]);
    assert_eq!(colours(84, 3, 0.29), [YELLOW, YELLOW, YELLOW]);
    assert_eq!(colours(85, 2, 0.30), [RED, RED, RED]);
}

#[test]
fn where_the_quiet_head_is_narrow_its_bars_go_first_and_then_what_is_beside_them() {
    let draw =
        |columns| texts(&head_of(&mut busy_face(), size(columns, 30), false)[..3]).join("\n");
    assert_eq!(
        draw(50),
        format!(
            "Processor  {:<17}  {}  load 1.0\n\
             Memory     4.0 GiB of 16 GiB  {}  swap 0 B\n\
             Waiting    {:<17}  {}",
            "50%",
            bar("████", 8),
            bar("██", 8),
            "i/o 25%",
            bar("██", 8),
        ),
        "a bar of eight at the least"
    );
    assert_eq!(
        draw(49),
        format!(
            "Processor  {:<17}  load 1.0\n\
             Memory     4.0 GiB of 16 GiB  swap 0 B\n\
             Waiting    i/o 25%",
            "50%"
        )
    );
    assert_eq!(
        draw(38),
        format!(
            "Processor  {:<17}  load 1.0\n\
             Memory     4.0 GiB of 16 GiB  swap 0 B\n\
             Waiting    i/o 25%",
            "50%"
        ),
        "just fitting"
    );
    assert_eq!(
        draw(37),
        "Processor  50%\nMemory     4.0 GiB of 16 GiB\nWaiting    i/o 25%"
    );
}

#[test]
fn with_nothing_beside_them_the_bars_reach_the_right_edge() {
    let alone = |busy, idle| System {
        load: None,
        memory: Memory {
            swap_total: None,
            swap_free: None,
            ..machine(0, 0, 0).memory
        },
        ..machine(busy, idle, 0)
    };
    let mut face = face(vec![], alone(0, 0));
    face.take(
        Ok(Reading::default()),
        alone(50, 50),
        Duration::from_secs(1),
    );
    let head = head_of(&mut face, size(80, 30), false);
    assert_eq!(
        head[0].text,
        format!("Processor  {:<17}  {}", "50%", bar(&"█".repeat(24), 48))
    );
}

#[test]
fn a_figure_is_faint_where_it_is_nothing_and_not_where_it_is_only_said_as_nothing() {
    let mut later = machine(0, 0, 0);
    later.pressure.processor = Some(Pressure {
        some: 0.0004,
        full: None,
    });
    later.pressure.memory = Some(Pressure {
        some: 0.0,
        full: None,
    });
    let mut face = whole(face(vec![], machine(0, 0, 0)));
    face.take(Ok(Reading::default()), later, Duration::from_secs(1));
    let head = head_of(&mut face, size(200, 60), false);
    let waiting = head
        .iter()
        .position(|line| line.text.starts_with("Waiting"))
        .unwrap();
    let faint = |line: &Line| -> Vec<String> {
        line.segments()
            .filter(|&(_, style)| style == Style::DIM)
            .map(|(text, _)| text.to_owned())
            .collect()
    };
    assert!(head[waiting].text.contains(" 0.0% "), "{:?}", head[waiting]);
    assert_eq!(faint(&head[waiting]), Vec::<String>::new(), "processor");
    assert_eq!(faint(&head[waiting + 1]), ["0.0%"], "memory");
}

#[test]
fn the_line_under_the_quiet_head_names_what_else_this_machine_says_as_much_as_fits() {
    let mut system = machine(0, 0, 0);
    system.batteries.clear();
    system.cards.clear();
    system.heat.clear();
    let mut face = face(vec![], system.clone());
    face.take(Ok(Reading::default()), system, Duration::from_secs(1));
    let line = |face: &mut Face, columns| head_of(face, size(columns, 30), false)[3].text.clone();
    assert_eq!(line(&mut face, 80), "Tab shows cores, disks");
    let line = |columns| {
        busy_face().draw(size(columns, 30), &words(), false)[3]
            .text
            .clone()
    };
    assert_eq!(
        line(56),
        "Tab shows cores, disks, network, heat, battery, graphics"
    );
    // Those that do not fit are counted, so that nothing is left out
    // unsaid.
    assert_eq!(
        line(55),
        "Tab shows cores, disks, network, heat, battery, 1 more"
    );
    assert_eq!(line(39), "Tab shows cores, disks, network, 3 more");
    assert_eq!(line(38), "Tab shows cores, disks, 4 more");
    assert_eq!(line(14), "Tab shows core", "the first at least, cut");
}

#[test]
fn a_card_whose_driver_says_only_its_frequency_is_shown_as_one_that_says_nothing() {
    let mut system = machine(0, 0, 0);
    system.cards = vec![Card {
        name: Arc::from("card0"),
        busy: None,
        memory: None,
        frequency: Some(1.1e9),
    }];
    let mut quiet = face(vec![], system.clone());
    quiet.take(
        Ok(Reading::default()),
        system.clone(),
        Duration::from_secs(1),
    );
    assert_eq!(
        head_of(&mut quiet, size(80, 30), false)[3].text,
        "Tab shows cores, disks, heat, battery"
    );
    let lines = whole(face(vec![], system)).draw(size(200, 30), &words(), false);
    let texts = texts(&lines);
    assert!(
        !texts.iter().any(|text| text.starts_with("Graphics")),
        "{texts:?}"
    );
    assert!(
        texts
            .iter()
            .any(|text| text.starts_with("Not said here") && text.ends_with("the graphics card")),
        "{texts:?}"
    );
}

#[test]
fn g_leaves_out_every_bar_and_graph_and_keeps_every_figure() {
    let mut face = busy_face();
    face.press(Key::Char('g'));
    assert_eq!(
        texts(&head_of(&mut face, size(80, 30), false)[..3]),
        [
            format!("Processor  {:<17}  load 1.0", "50%").as_str(),
            "Memory     4.0 GiB of 16 GiB  swap 0 B",
            "Waiting    i/o 25%",
        ]
    );
    face.press(Key::Tab);
    let head = head_of(&mut face, size(200, 60), false);
    let row = |label, name, figure| grid_row(MACHINE_200, label, name, figure, None);
    assert_eq!(
        texts(&head[..4]),
        [
            row("Processor", "", "50%").as_str(),
            &row("", "", "load 1.0, 0.5, 0.2"),
            &row("Cores", "0", "100%"),
            &row("", "1", "0.0%"),
        ]
    );
    let blocks = ['▁', '▂', '▃', '▄', '▅', '▆', '▇', '█'];
    for line in &head {
        assert!(!line.text.contains(blocks), "{line:?}");
    }
    face.press(Key::Char('g'));
    let head = head_of(&mut face, size(200, 60), false);
    assert!(head[0].text.contains('▄'), "and back: {:?}", head[0]);
}

#[test]
fn the_quiet_head_says_what_the_machine_does_not_say_of_it_and_measures_first() {
    let mut face = face(vec![], System::default());
    let lines = face.draw(size(200, 30), &words(), false);
    assert_eq!(
        texts(&lines[..3]),
        [
            "Processor  measuring...",
            "Not said here: load, memory, swap, waiting",
            &"─".repeat(200)
        ]
    );
    face.take(Ok(Reading::default()), System::default(), Duration::ZERO);
    let lines = face.draw(size(200, 30), &words(), false);
    assert_eq!(
        texts(&lines[..2]),
        [
            "Not said here: the processor, load, memory, swap, waiting",
            &"─".repeat(200)
        ]
    );
    // The load is beside where the processor's figure and bar would be.
    let unread = || System {
        processor: None,
        ..machine(0, 0, 0)
    };
    let mut unreadable = self::face(vec![], unread());
    unreadable.take(Ok(Reading::default()), unread(), Duration::ZERO);
    let lines = unreadable.draw(size(80, 30), &words(), false);
    assert_eq!(
        lines[0].text,
        format!(
            "Processor  {}  {}  load 1.0",
            " ".repeat(17),
            " ".repeat(40)
        )
    );
    assert!(
        texts(&lines).contains(&"Not said here: the processor"),
        "{lines:?}"
    );
}

#[test]
fn a_part_of_many_rows_is_on_one_line_where_the_head_has_no_rows_for_them() {
    let graph = |steps: &str| format!("{steps:>8}");
    let processor = format!("Processor  50% {}   load 1.0, 0.5, 0.2", graph("▄"));
    let waiting = format!(
        "Waiting    processor 1.0% {}   input and output 25% {}",
        graph("  "),
        graph("▂▂")
    );
    let disks = format!(
        "Disks      sda read 2.0 KiB/s {}   wrote 1.0 KiB/s {}",
        graph("█"),
        graph("█")
    );
    let sensors = format!(
        "Heat       nvme 61 °C {}   Package id 0 54 °C {}   acpitz 48 °C {}",
        graph("▅▅"),
        graph("▄▄"),
        graph("▄▄")
    );
    let battery = format!(
        "Battery    BAT0 80% {}   discharging 9.5 W {}",
        graph("▆▆"),
        graph("██")
    );
    let cards = format!(
        "Graphics   card0 busy 50% {}   memory 1.0 GiB of 8.0 GiB {}   card1 memory 1.0 GiB of \
         8.0 GiB {}",
        graph("▄▄"),
        graph("▁▁"),
        graph("▁▁")
    );
    // Ten lines, and the one that parts them from the table: no row to
    // spare. The cores side by side, each with a graph as wide as half of
    // what is after the names of the parts leaves it.
    let head = head_of(&mut whole(busy_face()), size(200, 22), false);
    let core = |number, figure, steps| format!("{number} {figure} {steps:>86}");
    assert_eq!(
        texts(&head),
        [
            processor.as_str(),
            &format!(
                "Cores      {}   {}",
                core("0", "100%", "█"),
                core("1", "0.0%", " ")
            ),
            &grid_row(MACHINE_200, "Memory", "", "4.0 GiB of 16 GiB", Some("▂▂")),
            &grid_row(MACHINE_200, "Swap", "", "0 B of 2.0 GiB", Some(" ")),
            &waiting,
            &disks,
            &format!(
                "Network    wlan0 received 1.0 MiB/s {}   sent 0 B/s {}",
                graph("█"),
                graph(" ")
            ),
            &sensors,
            &battery,
            &cards,
        ]
    );
    // Two rows to spare: the processor's load takes one, and what is
    // waited for the other; the rest are each on one line.
    let head = head_of(&mut whole(busy_face()), size(200, 26), false);
    assert_eq!(head.len(), 12);
    assert_eq!(
        head[1].text,
        grid_row(MACHINE_200, "", "", "load 1.0, 0.5, 0.2", None)
    );
    assert_eq!(
        texts(&head[5..7]),
        [
            grid_row(MACHINE_200, "Waiting", "processor", "1.0%", Some(" ")).as_str(),
            &grid_row(MACHINE_200, "", "input and output", "25%", Some("▂▂")),
        ]
    );
    assert_eq!(head[7].text, disks);
    assert_eq!(head[9].text, sensors);
    assert_eq!(head[11].text, cards);
}

#[test]
fn readings_of_nothing_are_drawn_empty_on_every_scale() {
    let idle = || {
        let mut system = machine(0, 0, 0);
        system.batteries[0].rate = Some(0.0);
        system.cards = vec![Card {
            name: Arc::from("card0"),
            busy: Some(0.0),
            memory: Some(Usage { used: 0, total: 0 }),
            frequency: None,
        }];
        system
    };
    let mut face = whole(face(vec![], idle()));
    face.take(Ok(Reading::default()), idle(), Duration::from_secs(1));
    let lines = face.draw(size(200, 40), &words(), false);
    let rows = |part: &str| {
        let at = lines.iter().position(|line| line.text.starts_with(part));
        at.map(|at| [lines[at].text.as_str(), lines[at + 1].text.as_str()])
    };
    // Each graph is as wide as the rest, and nothing of it is drawn: a
    // rate, power and a card's memory, of which the most shown is none, as
    // a share of the time. The names as wide as `input and output`, and the
    // figures as the load.
    let row = |label, name, figure| grid_row([16, 18, 151], label, name, figure, Some(" "));
    assert_eq!(
        rows("Disks"),
        Some([
            row("Disks", "sda", "read 0 B/s").as_str(),
            &row("", "", "wrote 0 B/s")
        ])
    );
    assert_eq!(
        rows("Battery").map(|rows| rows[1]),
        Some(row("", "discharging", "0.0 W").as_str())
    );
    assert_eq!(
        rows("Graphics"),
        Some([
            row("Graphics", "card0", "busy 0.0%").as_str(),
            &row("", "", "memory 0 B of 0 B")
        ])
    );
}

/// The head of a machine whose only part of many devices is its
/// interfaces, called `names`, each having received a MiB a second, shown
/// whole on a terminal of `columns` and `rows`.
fn networked(names: &[&str], columns: u16, rows: u16) -> Vec<String> {
    let reading = |moved: u64| {
        let mut system = System {
            interfaces: names
                .iter()
                .map(|name| traffic(name, 1024 * 1024 * moved, 0))
                .collect(),
            ..machine(0, 0, 0)
        };
        system.pressure.processor = None;
        system.heat.truncate(1);
        system.cards.truncate(1);
        system
    };
    let mut face = whole(face(vec![], reading(0)));
    face.take(Ok(Reading::default()), reading(1), Duration::from_secs(1));
    let head = head_of(&mut face, size(columns, rows), false);
    head.into_iter().map(|line| line.text).collect()
}

/// The lines of the head from the one starting with `from` to the one
/// before that starting with `to`, but a line between groups of parts.
fn between<'a>(head: &'a [String], from: &str, to: &str) -> Vec<&'a str> {
    let start = head.iter().position(|line| line.starts_with(from)).unwrap();
    let end = head.iter().position(|line| line.starts_with(to)).unwrap();
    let lines = head[start..end].iter().map(String::as_str);
    lines.filter(|line| !line.starts_with('─')).collect()
}

/// An interface, as it is said on the grid of [`networked`] with names as
/// wide as `names`, figures as wide as `figures`, and graphs as wide as
/// `graphs`, the first of its rows after `label`.
fn on_grid(label: &str, name: &str, [names, figures, graphs]: [usize; 3]) -> [String; 2] {
    let graph = |steps| (graphs > 0).then_some(steps);
    let widths = [names, figures, graphs];
    [
        grid_row(widths, label, name, "received 1.0 MiB/s", graph("█")),
        grid_row(widths, "", "", "sent 0 B/s", graph(" ")),
    ]
}

/// An interface, as it is said on a line with others, with its graphs, and
/// without.
fn interface(name: &str, graphs: bool) -> String {
    if graphs {
        let (full, none) = (format!("{}█", " ".repeat(7)), " ".repeat(8));
        format!("{name} received 1.0 MiB/s {full}   sent 0 B/s {none}")
    } else {
        format!("{name} received 1.0 MiB/s   sent 0 B/s")
    }
}

#[test]
fn an_interface_that_has_moved_nothing_is_left_out_and_is_not_missing() {
    let reading = |moved: u64| System {
        interfaces: vec![
            traffic("wwan0", 0, 0),
            traffic("wlan0", 1024 * moved, 0),
            traffic("eth0", 5 * 1024, 0),
        ],
        ..machine(0, 0, 0)
    };
    let mut drawn = whole(face(vec![], reading(0)));
    drawn.take(Ok(Reading::default()), reading(1), Duration::from_secs(1));
    let network = |face: &mut Face| {
        let lines = face.draw(size(200, 40), &words(), false);
        let at = lines
            .iter()
            .position(|line| line.text.starts_with("Network"));
        at.map(|at| [lines[at].text.clone(), lines[at + 1].text.clone()])
    };
    let rows = |received, steps| {
        [
            grid_row(MACHINE_200, "Network", "wlan0", received, Some(steps)),
            grid_row(MACHINE_200, "", "", "sent 0 B/s", Some(" ")),
        ]
    };
    assert_eq!(
        network(&mut drawn),
        Some(rows("received 1.0 KiB/s", "█")),
        "eth0 has moved nothing since it was first read, nor has wwan0"
    );
    // What moved once is shown while its history holds it.
    drawn.take(Ok(Reading::default()), reading(1), Duration::from_secs(1));
    assert_eq!(network(&mut drawn), Some(rows("received 0 B/s", "█ ")));
    // Where none has moved anything, there is no line, and nothing missing.
    let quiet = || System {
        interfaces: vec![traffic("wwan0", 0, 0)],
        ..machine(0, 0, 0)
    };
    let mut face = whole(face(vec![], quiet()));
    face.take(Ok(Reading::default()), quiet(), Duration::from_secs(1));
    let lines = face.draw(size(200, 40), &words(), false);
    let texts = texts(&lines);
    assert!(
        texts
            .iter()
            .all(|text| !text.starts_with("Network") && !text.starts_with("Not said")),
        "{texts:?}"
    );
}

#[test]
fn devices_are_each_on_a_row_of_their_own_where_the_head_has_rows_for_them() {
    let names = ["eth0", "eth1", "eth2"];
    let rows = |widths| {
        let rows = names
            .iter()
            .enumerate()
            .flat_map(|(at, name)| on_grid(if at == 0 { "Network" } else { "" }, name, widths));
        rows.collect::<Vec<_>>()
    };
    // The names as wide as `input and output`.
    let head = networked(&names, 100, 60);
    assert_eq!(between(&head, "Network", "Heat"), rows([16, 25, 44]));
    // Where the width cannot hold the grid, the part stands on columns of
    // its own, as wide as its names and its figures, without graphs.
    let head = networked(&names, 11 + 40, 60);
    assert_eq!(between(&head, "Network", "Heat"), rows([4, 18, 0]));
    // Where there are no rows for them, they are on one line, as they fit.
    let head = networked(&names[..2], 100, 20);
    assert_eq!(
        between(&head, "Network", "Heat"),
        [format!(
            "Network    {}   {}",
            interface("eth0", false),
            interface("eth1", false)
        )]
    );
}

#[test]
fn figures_beyond_the_rows_of_the_head_are_counted_and_what_follows_is_kept() {
    let names = ["eth0", "eth1", "eth2", "eth3"];
    let two = |first: &str, second: &str| {
        format!("{}   {}", interface(first, false), interface(second, false))
    };
    // Two rows of the fourteen the head may have, as the figures of the
    // four take side by side: all of them, on two lines.
    let head = networked(&names, 100, 30);
    assert_eq!(
        between(&head, "Network", "Heat"),
        [
            format!("Network    {}", two("eth0", "eth1")),
            format!("           {}", two("eth2", "eth3")),
        ]
    );
    assert!(head[head.len() - 1].starts_with("Graphics"), "{head:?}");
    // With no row to spare, as many as fit on the one line, and how many
    // more figures there are, said short where that is what fits.
    let head = networked(&names, 100, 22);
    assert_eq!(
        between(&head, "Network", "Heat"),
        [format!("Network    {}   4 more", two("eth0", "eth1"))]
    );
    assert_eq!(head.len(), 10, "{head:?}");
    // Where not even the first figure fits beside a count, the first is
    // kept, broken over lines, and the count is on the line after it, as
    // many figures before it as fit there.
    let head = networked(&names, 11 + 20, 22);
    assert_eq!(
        between(&head, "Network", "Heat"),
        [
            "Network    eth0",
            "           received 1.0 MiB/s",
            "           sent 0 B/s   6 more",
        ]
    );
}

#[test]
fn every_figure_is_written_with_a_decimal_below_ten_and_none_from_ten() {
    let mut face = whole(face(vec![], machine(0, 0, 0)));
    let mut later = machine(0, 0, 0);
    // A core busy for 9.96% of the time, which rounds to 10.
    later.processor.as_mut().unwrap().cores[0].value = Times {
        busy: 996,
        idle: 9004,
    };
    later.load = Some(Load {
        one: 1.04,
        five: 9.96,
        fifteen: 12.4,
    });
    later.heat = vec![Heat {
        sensor: Arc::from("cold"),
        label: None,
        celsius: 9.54,
    }];
    face.take(Ok(Reading::default()), later, Duration::from_secs(1));
    let lines = face.draw(size(200, 40), &words(), false);
    let texts = texts(&lines);
    assert!(texts[1].ends_with("load 1.0, 10, 12"), "{texts:?}");
    let core = |label, number, figure| grid_row(MACHINE_200, label, number, figure, None);
    assert!(
        texts[2].starts_with(&core("Cores", "0", "10%")),
        "{texts:?}"
    );
    assert!(texts[3].starts_with(&core("", "1", "0.0%")), "{texts:?}");
    let heat = grid_row(MACHINE_200, "Heat", "cold", "9.5 °C", None);
    assert!(
        texts.iter().any(|text| text.starts_with(&heat)),
        "{texts:?}"
    );
}

#[test]
fn on_the_console_the_bars_graphs_and_sign_of_the_order_are_in_ascii() {
    let mut face = busy_face();
    let lines = face.draw(size(80, 30), &words(), true);
    assert!(
        lines[0].text.contains(&bar(&"|".repeat(19), 38)),
        "{:?}",
        lines[0]
    );
    // The sign a space after its head, every column wide enough for it, so
    // that a column sorted by is as wide as any other and nothing moves.
    assert_eq!(
        lines[5].text,
        "    Number  User       Processor v     Memory  Name             Command"
    );
    let row = &lines[6].text;
    assert!(row.starts_with("         1  alice  "), "{row:?}");
    assert_eq!(
        row.find("0.0%").map(|at| at + "0.0%".len()),
        lines[5].text.find(" v").map(|at| at + " v".len()),
        "the figures end where the head does: {row:?}"
    );
    let foot = &lines[lines.len() - 2].text;
    assert!(foot.starts_with("j k choose"), "{foot}");
    face.press(Key::Tab);
    let lines = face.draw(size(200, 60), &words(), true);
    let graph = |steps: &str| format!("  {steps:>144}");
    assert!(lines[0].text.ends_with(&format!("50%{}", graph("="))));
    assert!(lines[2].text.ends_with(&format!("100%{}", graph("@"))));
    let mut face = busy_face();
    let lines = face.draw(size(200, 60), &words(), false);
    assert!(lines[5].text.contains("Processor▼"), "{:?}", lines[5]);
    assert!(lines.last().unwrap().text.starts_with("↑ ↓ choose"));
    face.press(Key::Char('n'));
    let head = |face: &mut Face, console| face.draw(size(200, 60), &words(), console)[5].clone();
    assert!(head(&mut face, false).text.contains("  Name▲ "));
    assert!(head(&mut face, true).text.contains("  Name ^ "));
    face.press(Key::Char('p'));
    assert!(
        head(&mut face, true).text.starts_with("  Number ^  User "),
        "as wide sorted by as not"
    );
}

#[test]
fn before_the_first_reading_the_head_says_only_that_it_is_reading() {
    let mut face = Face::new(UNITS, PathBuf::from("/"));
    let lines = face.draw(size(200, 30), &words(), false);
    assert_eq!(
        texts(&lines[..2]),
        ["Reading the system...", &"─".repeat(200)]
    );
    assert!(lines[2].text.starts_with(HEAD), "{lines:?}");
    assert_eq!(
        lines.len(),
        4,
        "the head of the table and the foot: {lines:?}"
    );
    face.press(Key::Tab);
    let lines = face.draw(size(200, 30), &words(), false);
    assert_eq!(lines[0].text, "Reading the system...", "as whole");
}

#[test]
fn what_the_machine_does_not_say_is_said_whole_and_what_takes_two_readings_is_measured_first() {
    let mut face = whole(face(vec![], System::default()));
    let lines = face.draw(size(200, 30), &words(), false);
    assert_eq!(
        texts(&lines[..2]),
        [
            "Processor  measuring...",
            "Not said here: load, memory, swap, waiting, heat, a battery, the graphics card"
        ]
    );
    face.take(Ok(Reading::default()), System::default(), Duration::ZERO);
    let lines = face.draw(size(200, 30), &words(), false);
    assert_eq!(
        lines[0].text,
        "Not said here: the processor, load, memory, swap, waiting, disks, network, heat, a \
         battery, the graphics card"
    );
}

#[test]
fn a_part_said_in_part_says_what_it_can() {
    let mut system = machine(0, 0, 0);
    system.batteries[0] = Battery {
        name: Arc::from("BAT1"),
        charge: None,
        status: Some(Status::Charging),
        rate: None,
        left: None,
    };
    system.cards = vec![Card {
        name: Arc::from("card0"),
        busy: Some(0.25),
        memory: None,
        frequency: None,
    }];
    system.heat.truncate(1);
    let lines = whole(face(vec![], system)).draw(size(200, 30), &words(), false);
    let texts = texts(&lines);
    // The names as wide as `input and output`, and the figures as the load.
    let row = |label, name, figure, steps| grid_row([16, 18, 151], label, name, figure, steps);
    let battery = texts.iter().position(|text| text.starts_with("Battery"));
    assert_eq!(
        battery.map(|at| &texts[at..at + 2]),
        Some(&["Battery    BAT1", "           charging"][..]),
        "{texts:?}"
    );
    assert!(
        texts.contains(&row("Graphics", "card0", "busy 25%", Some("▂")).as_str()),
        "{texts:?}"
    );
    assert!(
        texts.contains(&row("Heat", "Package id 0", "54 °C", Some("▄")).as_str()),
        "{texts:?}"
    );
    for (status, said) in [
        (Status::NotCharging, "not charging"),
        (Status::Full, "full"),
    ] {
        let mut system = machine(0, 0, 0);
        system.batteries[0].status = Some(status);
        let lines = whole(face(vec![], system)).draw(size(200, 30), &words(), false);
        let battery = lines
            .iter()
            .position(|line| line.text.starts_with("Battery"));
        assert_eq!(
            battery.map(|at| lines[at + 1].text.as_str()),
            Some(grid_row(MACHINE_200, "", said, "9.5 W", Some("█")).as_str())
        );
    }
}

#[test]
fn the_head_takes_half_of_the_rows_or_what_its_parts_need_leaving_the_table_a_row() {
    let mut face = busy_face();
    let lines = face.draw(size(200, 9), &words(), false);
    // Four of the head, the head of the table, the one row and the foot.
    assert_eq!(lines.len(), 7);
    assert!(lines[3].text.starts_with("Tab shows"), "{lines:?}");
    assert!(lines[4].text.starts_with(HEAD));
    assert!(lines[5].text.contains("init"));
    // Whole, ten parts would take ten lines: the head takes six, all that
    // leaves the table its head and a row, and the foot its line.
    face.press(Key::Tab);
    let lines = face.draw(size(200, 9), &words(), false);
    assert_eq!(lines.len(), 9);
    assert_eq!(
        lines[3].text,
        grid_row(MACHINE_200, "Swap", "", "0 B of 2.0 GiB", Some(" "))
    );
    assert!(lines[5].text.starts_with("Disks"), "{lines:#?}");
    assert!(lines[6].text.starts_with(HEAD));
    assert!(lines[7].text.contains("init"));
}

/// How the head of the table starts.
const HEAD: &str = "   Number  User";

/// The name in a row of the table.
fn name(row: &Line) -> Option<&str> {
    let cells = row.text.trim_start_matches('>');
    // The number, the user, the share, the memory in two words, the name.
    cells.split_whitespace().nth(5)
}

/// The rows of the table drawn, by the names of their processes.
fn rows_drawn(lines: &[Line]) -> Vec<&str> {
    let start = lines
        .iter()
        .position(|line| line.style == Style::BOLD)
        .unwrap();
    lines[start + 1..lines.len() - 2]
        .iter()
        .filter_map(name)
        .collect()
}

#[test]
fn the_table_has_a_row_of_cells_for_each_process_under_the_heads_of_its_columns() {
    let mut face = face(
        vec![
            Process {
                user: Arc::from("łukasz-with-a-long-name"),
                command: String::new(),
                ..process(4_194_304, "kworker/u16:2-events_unbound")
            },
            process(1, "init"),
        ],
        System::default(),
    );
    let lines = face.draw(size(120, 10), &words(), false);
    let head = lines
        .iter()
        .position(|line| line.text.starts_with(HEAD))
        .unwrap();
    // On a grid, two spaces apart, the figures to the right.
    assert_eq!(
        texts(&lines[head..head + 3]),
        [
            "   Number  User       Processor▼     Memory  Name                  Command",
            "        1  alice            0.0%    1.0 MiB  init                  /usr/bin/init --flag",
            "  4194304  łukasz-wi        0.0%    1.0 MiB  kworker/u16:2-events  ",
        ]
    );
    assert_eq!(lines[head].style, Style::BOLD);
    assert!(
        lines[head].spans.is_empty(),
        "bold, the column sorted by too"
    );
    assert_eq!(
        segments(&lines[head + 1]),
        [(lines[head + 1].text.as_str(), Style::PLAIN)]
    );
}

#[test]
fn a_terminal_of_a_hundred_columns_or_more_has_a_wider_column_of_names() {
    let mut face = face(
        vec![process(1, "omorfos-recording-and-more")],
        System::default(),
    );
    let row = |face: &mut Face, columns| {
        let lines = face.draw(size(columns, 10), &words(), false);
        let head = lines
            .iter()
            .position(|line| line.text.starts_with(HEAD))
            .unwrap();
        (lines[head].text.clone(), lines[head + 1].text.clone())
    };
    let (head, wide) = row(&mut face, 100);
    assert!(
        head.ends_with(&format!("Name{}Command", " ".repeat(18))),
        "{head}"
    );
    assert!(wide.contains(" omorfos-recording-an  /usr/bin/"), "{wide}");
    let (head, narrow) = row(&mut face, 99);
    assert!(
        head.ends_with(&format!("Name{}Command", " ".repeat(13))),
        "{head}"
    );
    assert!(narrow.contains(" omorfos-recordi  /usr/bin/"), "{narrow}");
}

/// The head of the table and its one row, chosen, of a process called
/// `name`, drawn `columns` wide, in what the Linux console has where
/// `console`.
fn narrow(name: &str, columns: u16, console: bool) -> (String, String) {
    let mut face = face(vec![process(1, name)], System::default());
    face.press(Key::Down);
    let lines = face.draw(size(columns, 20), &words(), console);
    let chosen = lines
        .iter()
        .position(|line| line.style == Style::REVERSE)
        .unwrap();
    for line in &lines {
        assert!(width(&line.text) <= usize::from(columns), "{line:?}");
    }
    (lines[chosen - 1].text.clone(), lines[chosen].text.clone())
}

#[test]
fn where_the_width_cannot_hold_every_column_the_user_goes_first_then_the_number_so_the_name_shows()
{
    let (head, row) = narrow("firefox", 40, false);
    assert_eq!(head, "  Processor▼     Memory  Name           ");
    assert_eq!(row, ">       0.0%    1.0 MiB  firefox        ");
    // Every column, and the command line in what is left.
    let (head, row) = narrow("Isolated Web Co", 60, false);
    assert_eq!(
        head,
        "   Number  User       Processor▼     Memory  Name           "
    );
    assert!(row.ends_with("  Isolated Web Co"), "{row:?}");
    let (head, row) = narrow("Isolated Web Co", 59, false);
    assert_eq!(
        head,
        "   Number  Processor▼     Memory  Name             Command"
    );
    assert!(row.starts_with(">       1        0.0%  "), "{row:?}");
    let (head, _) = narrow("Isolated Web Co", 49, false);
    assert!(head.starts_with("   Number  Processor▼"), "{head:?}");
    let (head, row) = narrow("Isolated Web Co", 48, false);
    assert!(
        head.starts_with("  Processor▼     Memory  Name"),
        "{head:?}"
    );
    assert!(row.ends_with("  Isolated Web Co  /usr/b"), "{row:?}");
    // From here the name is cut, and the figures kept whole.
    let (_, row) = narrow("Isolated Web Co", 39, false);
    assert_eq!(row, ">       0.0%    1.0 MiB  Isolated Web C");
    // A figure that does not fit whole is left out, head and all.
    let (head, row) = narrow("Isolated Web Co", 22, false);
    assert_eq!(
        (head.as_str(), row.as_str()),
        ("  Processor▼  Name    ", ">       0.0%  Isolated")
    );
    let (head, row) = narrow("Isolated Web Co", 10, false);
    assert_eq!((head.as_str(), row.as_str()), ("  Name    ", "> Isolated"));
    // On the console the sign of the order is a column wider.
    let (head, row) = narrow("Isolated Web Co", 40, true);
    assert_eq!(head, "  Processor v     Memory  Name          ");
    assert_eq!(row, ">        0.0%    1.0 MiB  Isolated Web C");
}

#[test]
fn a_figure_too_wide_for_its_column_is_left_out_not_cut() {
    // A share no process has, as of ticks the kernel never counts so many
    // of: cut, it would read as another figure.
    let mut face = face(vec![process(1, "init")], System::default());
    face.take(
        Ok(Reading {
            processes: vec![Process {
                ticks: 100_000_000_000,
                ..process(1, "init")
            }],
        }),
        System::default(),
        Duration::from_secs(1),
    );
    let lines = face.draw(size(120, 10), &words(), false);
    let head = lines
        .iter()
        .position(|line| line.text.starts_with(HEAD))
        .unwrap();
    assert_eq!(
        lines[head + 1].text,
        format!(
            "        1  alice{}1.0 MiB  init{}/usr/bin/init --flag",
            " ".repeat(20),
            " ".repeat(18)
        )
    );
}

#[test]
fn the_chosen_row_is_shown_in_reverse_and_marked_and_scrolled_into_view() {
    let processes = (1..=20).map(|number| process(number, &format!("p{number}")));
    let mut face = face(processes.collect(), System::default());
    face.press(Key::Char('p'));
    // A head of two lines and the one that parts it from the table, the
    // head of the table, four rows and the foot, of two lines.
    let draw = |face: &mut Face| face.draw(size(80, 10), &words(), false);
    let lines = draw(&mut face);
    assert_eq!(rows_drawn(&lines), ["p1", "p2", "p3", "p4"]);
    assert_eq!(face.page, 4);
    assert!(lines.iter().all(|line| line.style != Style::REVERSE));
    face.press(Key::PageDown);
    face.press(Key::PageDown);
    let lines = draw(&mut face);
    assert_eq!(rows_drawn(&lines), ["p2", "p3", "p4", "p5"]);
    let chosen: Vec<_> = lines
        .iter()
        .filter(|line| line.style == Style::REVERSE)
        .collect();
    assert_eq!(chosen.len(), 1);
    assert!(
        chosen[0].text.starts_with(&format!("> {:>7}  alice", 5)),
        "{chosen:?}"
    );
    assert_eq!(name(chosen[0]), Some("p5"));
    face.press(Key::Up);
    assert_eq!(rows_drawn(&draw(&mut face)), ["p2", "p3", "p4", "p5"]);
    face.press(Key::Home);
    assert_eq!(rows_drawn(&draw(&mut face)), ["p1", "p2", "p3", "p4"]);
    face.press(Key::End);
    assert_eq!(rows_drawn(&draw(&mut face)), ["p17", "p18", "p19", "p20"]);
    face.take(
        Ok(Reading {
            processes: (1..=7)
                .map(|number| process(number, &format!("p{number}")))
                .collect(),
        }),
        System::default(),
        Duration::from_secs(1),
    );
    assert_eq!(
        rows_drawn(&draw(&mut face)),
        ["p4", "p5", "p6", "p7"],
        "fewer rows fill the table to its foot"
    );
}

/// Where the cursor stands in `lines`: its row, its place in the line, and
/// the line; and that no other line holds it.
fn cursor(lines: &[Line]) -> (usize, usize, &str) {
    let held: Vec<_> = lines
        .iter()
        .enumerate()
        .filter_map(|(row, line)| Some((row, line.cursor?, line.text.as_str())))
        .collect();
    assert_eq!(held.len(), 1, "{held:?}");
    held[0]
}

#[test]
fn the_cursor_stands_at_the_start_of_the_chosen_row_or_of_the_question_or_after_what_is_typed() {
    let sleeping = Sleeping::start();
    let mut face = face(vec![sleeping.process()], System::default());
    let draw = |face: &mut Face| face.draw(size(200, 20), &words(), false);
    let lines = draw(&mut face);
    let (_, at, text) = cursor(&lines);
    assert!(text.starts_with(HEAD), "nothing chosen: {text}");
    assert_eq!(at, 0);
    face.press(Key::Down);
    let lines = draw(&mut face);
    let (_, at, text) = cursor(&lines);
    assert!(text.starts_with("> "), "{text}");
    assert_eq!(at, 0);
    face.press(Key::Char('/'));
    face.press(Key::Char('中'));
    let lines = draw(&mut face);
    let (row, at, text) = cursor(&lines);
    assert_eq!(row, lines.len() - 1);
    assert_eq!(text, "Search: 中  Enter keeps it  Escape clears it");
    assert_eq!(at, "Search: 中".len());
    // Where something happens meanwhile, it stays after what is typed.
    face.watch.said = Some(Said::Ended(Named {
        name: "init".to_owned(),
        number: 1,
    }));
    let lines = draw(&mut face);
    let (_, at, text) = cursor(&lines);
    assert!(text.starts_with("Search: 中"), "{text}");
    assert_eq!(at, "Search: 中".len());
    face.press(Key::Escape);
    face.press(Key::Down);
    face.press(Key::Char('e'));
    let lines = draw(&mut face);
    let (row, at, text) = cursor(&lines);
    assert_eq!(row, lines.len() - 1);
    assert!(text.starts_with("End sleep"), "{text}");
    assert_eq!(at, 0);
    // What has just happened, at the start of the line that says it, until
    // the next key; then the chosen row again.
    face.press(Key::Char('y'));
    let lines = draw(&mut face);
    let (row, at, text) = cursor(&lines);
    assert!(text.ends_with("was asked to end"), "{text}");
    assert_eq!((row, at), (lines.len() - 2, 0));
    face.press(Key::Down);
    let lines = draw(&mut face);
    let (_, at, text) = cursor(&lines);
    assert!(text.starts_with("> "), "{text}");
    assert_eq!(at, 0);
    // And where it is said of a reading, as of a process that ended.
    face.take(
        Ok(Reading::default()),
        System::default(),
        Duration::from_secs(1),
    );
    let lines = draw(&mut face);
    let (_, at, text) = cursor(&lines);
    assert!(text.ends_with("has ended"), "{text}");
    assert_eq!(at, 0);
}

#[test]
fn every_line_is_cut_to_the_width_by_columns_and_there_are_no_more_than_the_rows() {
    let mut face = face(
        vec![Process {
            command: "中".repeat(100),
            ..process(1, "init")
        }],
        System::default(),
    );
    for columns in [0, 1, 30, 69, 70, 71] {
        let lines = face.draw(size(columns, 14), &words(), false);
        assert!(lines.len() <= 14, "{columns}: {lines:?}");
        for line in &lines {
            assert!(width(&line.text) <= usize::from(columns), "{line:?}");
        }
        // Two of the head and the one after it, and the head of the table.
        let row = &lines[4].text;
        assert!(row.contains("init") || columns < 49, "{columns}: {row}");
        assert!(
            width(row) >= usize::from(columns).saturating_sub(1),
            "{columns}: {row}"
        );
    }
    let lines = face.draw(size(80, 2), &words(), false);
    assert_eq!(lines.len(), 2);
    assert_eq!(lines[0].text, "Processor  measuring...");
    assert!(lines[1].text.starts_with(HEAD), "{lines:?}");
    assert_eq!(face.page, 1, "a page is a row at least");
}

#[test]
fn the_foot_names_each_key_highlighted_then_what_it_does_plain_in_as_many_lines_as_it_takes() {
    let mut face = face(vec![process(1, "init")], System::default());
    let foot = |face: &mut Face, columns: u16, count: usize| {
        let lines = face.draw(size(columns, 20), &words(), false);
        lines[lines.len() - count..].to_vec()
    };
    // On one line of 110 columns, just.
    let keys = foot(&mut face, 110, 2);
    assert!(keys[0].text.contains("init"), "the row before: {keys:?}");
    assert_eq!(
        segments(&keys[1]),
        [
            ("↑ ↓", Style::KEY),
            (" choose  ", Style::PLAIN),
            ("/", Style::KEY),
            (" search  ", Style::PLAIN),
            ("e", Style::KEY),
            (" end  ", Style::PLAIN),
            ("c m n p u", Style::KEY),
            (" sort  ", Style::PLAIN),
            ("t", Style::KEY),
            (" kernel threads  ", Style::PLAIN),
            ("Tab", Style::KEY),
            (" details  ", Style::PLAIN),
            ("g", Style::KEY),
            (" graphs  ", Style::PLAIN),
            ("Space", Style::KEY),
            (" hold still  ", Style::PLAIN),
            ("q", Style::KEY),
            (" quit", Style::PLAIN),
        ]
    );
    // Each key and what it does kept together, on the next line where they
    // do not fit.
    let keys = foot(&mut face, 109, 3);
    assert!(keys[0].text.contains("init"), "the row before: {keys:?}");
    assert_eq!(
        texts(&keys[1..]),
        [
            "↑ ↓ choose  / search  e end  c m n p u sort  t kernel threads  Tab details  g graphs  \
             Space hold still",
            "q quit"
        ]
    );
    for columns in [80, 79] {
        let keys = foot(&mut face, columns, 3);
        assert_eq!(
            texts(&keys[1..]),
            [
                "↑ ↓ choose  / search  e end  c m n p u sort  t kernel threads  Tab details",
                "g graphs  Space hold still  q quit"
            ],
            "{columns}"
        );
    }
    face.press(Key::Char('/'));
    face.press(Key::Char('x'));
    let keys = foot(&mut face, 200, 1);
    assert_eq!(
        segments(&keys[0]),
        [
            ("Search: x  ", Style::PLAIN),
            ("Enter", Style::KEY),
            (" keeps it  ", Style::PLAIN),
            ("Escape", Style::KEY),
            (" clears it", Style::PLAIN),
        ]
    );
    let lines = face.draw(size(200, 12), &words(), false);
    assert!(texts(&lines).contains(&"Nothing matches \"x\""));
    face.press(Key::Enter);
    let keys = foot(&mut face, 200, 1);
    assert!(
        keys[0]
            .text
            .starts_with("Search: \"x\"  Escape clears it  ↑ ↓ choose"),
        "{keys:?}"
    );
}

#[test]
fn while_the_screen_is_held_a_line_above_the_foot_says_so_and_what_goes_on() {
    let mut face = face(vec![process(1, "init")], System::default());
    let drawn = |face: &mut Face, columns| face.draw(size(columns, 20), &words(), false);
    let lines = drawn(&mut face, 200);
    assert!(
        lines[lines.len() - 1].text.contains("  Space hold still  "),
        "{lines:?}"
    );
    assert!(texts(&lines).iter().all(|text| !text.contains("Held")));
    face.press(Key::Char(' '));
    let lines = drawn(&mut face, 200);
    assert_eq!(
        texts(&lines[lines.len() - 2..])[0],
        "Held still: Space goes on"
    );
    let lines = drawn(&mut face, 12);
    let held = lines
        .iter()
        .position(|line| line.text.starts_with("Held"))
        .unwrap();
    assert_eq!(
        texts(&lines[held..held + 2]),
        ["Held still:", "Space goes"],
        "in words, as many lines as it takes"
    );
    assert_eq!(lines[held + 2].text, "on");
    face.press(Key::Char(' '));
    let lines = drawn(&mut face, 200);
    assert!(texts(&lines).iter().all(|text| !text.contains("Held")));
}

#[test]
fn the_question_is_asked_at_the_foot_naming_the_process() {
    let sleeping = Sleeping::start();
    let process = sleeping.process();
    let number = process.id.number();
    let mut face = face(vec![process.clone()], System::default());
    face.press(Key::Down);
    face.press(Key::Char('e'));
    let foot = |face: &mut Face| {
        face.draw(size(200, 12), &words(), false)
            .pop()
            .unwrap()
            .text
    };
    assert_eq!(
        foot(&mut face),
        format!("End sleep ({number})? y ends it; n, Enter or Escape keeps it running")
    );
    face.press(Key::Escape);
    face.watch.asked.push(Asked {
        id: process.id,
        lasted: true,
    });
    face.press(Key::Char('e'));
    assert_eq!(
        foot(&mut face),
        format!(
            "sleep ({number}) has not ended. Kill it, which it cannot refuse? y kills it; n, \
             Enter or Escape keeps it running"
        )
    );
}

/// The lines after the table of `lines`: after its last row, the one
/// chosen.
fn after_table(lines: &[Line]) -> &[Line] {
    let chosen = lines
        .iter()
        .position(|line| line.style == Style::REVERSE)
        .unwrap();
    &lines[chosen + 1..]
}

/// `lines` as one text, each line's words parted by a space, as a screen
/// reader would read them on.
fn read_on(lines: &[Line]) -> String {
    let words: Vec<&str> = lines.iter().flat_map(|line| line.text.split(' ')).collect();
    let words: Vec<&str> = words.into_iter().filter(|word| !word.is_empty()).collect();
    words.join(" ")
}

#[test]
fn a_question_is_broken_into_words_over_as_many_lines_as_it_takes_the_answer_always_shown() {
    let sleeping = Sleeping::start();
    let process = Process {
        name: "Isolated Web Co".to_owned(),
        ..sleeping.process()
    };
    let number = process.id.number();
    let mut face = face(vec![process.clone()], System::default());
    face.press(Key::Down);
    for (lasted, asked) in [
        (
            false,
            format!(
                "End Isolated Web Co ({number})? y ends it; n, Enter or Escape keeps it running"
            ),
        ),
        (
            true,
            format!(
                "Isolated Web Co ({number}) has not ended. Kill it, which it cannot refuse? y \
                 kills it; n, Enter or Escape keeps it running"
            ),
        ),
    ] {
        face.watch.asked = vec![Asked {
            id: process.id,
            lasted,
        }];
        face.press(Key::Char('e'));
        let lines = face.draw(size(40, 24), &words(), false);
        assert!(lines.len() <= 24, "{lines:?}");
        let question = after_table(&lines);
        assert_eq!(read_on(question), asked, "{question:?}");
        assert!(question.len() > 1, "{question:?}");
        for line in question {
            assert!(width(&line.text) <= 40, "{line:?}");
        }
        let (row, at, _) = cursor(&lines);
        assert_eq!(
            (row, at),
            (lines.len() - question.len(), 0),
            "its first line"
        );
        face.press(Key::Escape);
    }
}

#[test]
fn on_a_short_terminal_the_head_and_the_table_give_way_to_the_question_and_what_was_said() {
    let sleeping = Sleeping::start();
    let process = sleeping.process();
    let number = process.id.number();
    let mut face = face(vec![process], machine(0, 0, 0));
    face.press(Key::Down);
    face.press(Key::Char('e'));
    let asked = format!("End sleep ({number})? y ends it; n, Enter or Escape keeps it running");
    // Three lines at 30 columns, the cursor at the first.
    for rows in [12, 6, 4, 3] {
        let lines = face.draw(size(30, rows), &words(), false);
        assert!(lines.len() <= usize::from(rows), "{rows}: {lines:?}");
        let question = &lines[lines.len() - 3..];
        assert_eq!(read_on(question), asked, "{rows}: {lines:?}");
        let (row, at, _) = cursor(&lines);
        assert_eq!((row, at), (lines.len() - 3, 0), "{rows}");
    }
    // The head gives way from its end, its first line kept the longest.
    let lines = face.draw(size(30, 6), &words(), false);
    assert!(lines[0].text.starts_with("Processor"), "{lines:?}");
    assert_eq!(
        lines[2].style,
        Style::BOLD,
        "the head of the table: {lines:?}"
    );
    // And what was said meanwhile above it, while there is room for both.
    face.watch.said = Some(Said::Ended(Named {
        name: "init".to_owned(),
        number: 1,
    }));
    for rows in [6, 4] {
        let lines = face.draw(size(30, rows), &words(), false);
        assert!(lines.len() <= usize::from(rows), "{rows}: {lines:?}");
        assert_eq!(lines[lines.len() - 4].text, "init (1) has ended", "{rows}");
        assert_eq!(read_on(&lines[lines.len() - 3..]), asked, "{rows}");
    }
    let lines = face.draw(size(30, 3), &words(), false);
    assert_eq!(read_on(&lines), asked, "the question before it");
    // While a row is chosen, what was said stays too, over the keys.
    face.press(Key::Escape);
    face.watch.said = Some(Said::StillRunning(Named {
        name: "Isolated Web Co".to_owned(),
        number: 4_194_304,
    }));
    let lines = face.draw(size(30, 4), &words(), false);
    assert_eq!(lines.len(), 4, "{lines:?}");
    assert_eq!(
        read_on(&lines[2..]),
        "Isolated Web Co (4194304) has not ended: e asks to kill it"
    );
}

#[test]
fn what_has_just_happened_is_broken_into_words_over_as_many_lines_as_it_takes() {
    let mut face = face(vec![process(1, "init")], System::default());
    face.press(Key::Down);
    face.watch.said = Some(Said::StillRunning(Named {
        name: "Isolated Web Co".to_owned(),
        number: 4_194_304,
    }));
    let lines = face.draw(size(40, 24), &words(), false);
    assert!(lines.len() <= 24, "{lines:?}");
    let after = after_table(&lines);
    let foot = after
        .iter()
        .position(|line| line.text.starts_with("↑ ↓ choose"))
        .unwrap();
    let said = &after[..foot];
    assert_eq!(
        read_on(said),
        "Isolated Web Co (4194304) has not ended: e asks to kill it"
    );
    assert_eq!(said.len(), 2, "{said:?}");
    for line in said {
        assert!(width(&line.text) <= 40, "{line:?}");
    }
    assert!(
        after.last().unwrap().text.ends_with("q quit"),
        "the foot whole after it: {after:?}"
    );
}

#[test]
fn a_word_wider_than_a_line_alone_is_cut_and_what_follows_goes_on() {
    let mut face = face(vec![process(1, "init")], System::default());
    face.press(Key::Down);
    face.watch.said = Some(Said::Ended(Named {
        name: "kworker/u16:2-events_unbound".to_owned(),
        number: 7,
    }));
    let lines = face.draw(size(12, 30), &words(), false);
    let after = after_table(&lines);
    let said: Vec<&str> = after[..4].iter().map(|line| line.text.as_str()).collect();
    assert_eq!(said, ["kworker/u16:", "(7) has", "ended", "↑ ↓ choose"]);
}

#[test]
fn the_keys_a_question_or_a_line_names_are_put_into_its_words_not_written_in_them() {
    // The key each names is what is given it: a translation names the keys
    // the program takes, whatever they are.
    let words = words();
    let named = [
        ("name", Value::Words("sleep")),
        ("number", Value::Words("42")),
    ];
    let keys = |yes, no, enter, escape| {
        let mut values = named.to_vec();
        values.extend([
            ("yes", Value::Words(yes)),
            ("no", Value::Words(no)),
            ("enter", Value::Words(enter)),
            ("escape", Value::Words(escape)),
        ]);
        values
    };
    assert_eq!(
        words.say("ask-end", &keys("Y", "N", "Return", "Esc")),
        "End sleep (42)? Y ends it; N, Return or Esc keeps it running"
    );
    assert!(
        words
            .say("ask-kill", &keys("Y", "N", "Return", "Esc"))
            .ends_with("? Y kills it; N, Return or Esc keeps it running")
    );
    let mut values = named.to_vec();
    values.push(("end", Value::Words("Delete")));
    assert_eq!(
        words.say("still-running", &values),
        "sleep (42) has not ended: Delete asks to kill it"
    );
}

#[test]
fn every_word_in_english_is_of_what_the_linux_consoles_font_has() {
    // Its fonts have ASCII and, of the Latin-1 ones, the degree, but not
    // an ellipsis nor curly quotes.
    let english = include_str!("../../../../omorfos-i18n/i18n/en/tasks.ftl");
    let strange: Vec<char> = english
        .lines()
        .filter(|line| !line.starts_with('#'))
        .flat_map(str::chars)
        .filter(|&character| !character.is_ascii() && character != '°')
        .collect();
    assert_eq!(strange, []);
}

#[test]
fn what_has_just_happened_is_said_above_the_foot() {
    let named = Named {
        name: "sleep".to_owned(),
        number: 42,
    };
    for (said, expected, console) in [
        (
            Said::NothingChosen,
            "Choose a process first, with ↑ ↓",
            false,
        ),
        (
            Said::NothingChosen,
            "Choose a process first, with j k",
            true,
        ),
        (
            Said::Asked(named.clone()),
            "sleep (42) was asked to end",
            false,
        ),
        (Said::Killed(named.clone()), "sleep (42) was killed", false),
        (
            Said::StillRunning(named.clone()),
            "sleep (42) has not ended: e asks to kill it",
            false,
        ),
        (Said::Ended(named.clone()), "sleep (42) has ended", false),
        (
            Said::Refused(Refused::Replaced, named.clone()),
            "42 is no longer sleep: nothing was ended",
            false,
        ),
        (
            Said::Refused(Refused::Gone, named.clone()),
            "sleep (42) had ended already",
            false,
        ),
        (
            Said::Refused(Refused::Zombie, named.clone()),
            "sleep (42) has ended; its parent has not yet collected it",
            false,
        ),
        (
            Said::Refused(Refused::NotAllowed, named.clone()),
            "sleep (42) is not yours to end",
            false,
        ),
        (
            Said::Refused(Refused::Itself, named.clone()),
            "sleep (42) is this task manager: quit it instead",
            false,
        ),
        (
            Said::Refused(Refused::Failed(Errno::MFILE), named.clone()),
            "sleep (42) could not be ended: Too many open files (os error 24)",
            false,
        ),
        (
            Said::Unreadable("no proc".to_owned()),
            "The processes cannot be read: no proc",
            false,
        ),
    ] {
        let mut face = face(vec![], System::default());
        face.watch.said = Some(said);
        let lines = face.draw(size(200, 12), &words(), console);
        assert_eq!(lines[lines.len() - 2].text, expected);
        // Two of the head and the one after it, the head of the table,
        // what was said and the foot.
        assert_eq!(lines.len(), 6);
    }
}

mod grid;
