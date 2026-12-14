use std::path::PathBuf;
use std::sync::Arc;

use omorfos_i18n::TASKS;

use super::*;
use crate::parse::{Processor, Times};
use crate::process::Reading;
use crate::read::Units;
use crate::system::{
    Activity, Battery, Card, Compressed, Core, DiskTimes, Fan, Faults, Files, Heat, Load, Memory,
    Paging, Parts, Pressure, Pressures, System, Traffic, Usage,
};

const SECOND: Duration = Duration::from_secs(1);
const KIB: u64 = 1024;
const MIB: u64 = 1024 * KIB;
const GIB: u64 = 1024 * MIB;

pub(crate) fn words() -> Words {
    Words::in_languages(&TASKS, &[])
}

/// A machine that says every part of itself, as the `step`th reading of
/// it, a second after the one before, sees it.
#[expect(clippy::too_many_lines, reason = "a field for each part of a machine")]
pub(crate) fn machine(step: u64) -> System {
    let times = |busy, idle| Times { busy, idle };
    let traffic = |name: &str, inward, outward| Traffic {
        name: Arc::from(name),
        inward,
        outward,
    };
    let pressure = |some| Some(Pressure { some, full: None });
    System {
        processor: Some(Processor {
            all: times(50 * step, 50 * step),
            cores: vec![
                Core {
                    number: 0,
                    value: times(80 * step, 20 * step),
                },
                Core {
                    number: 1,
                    value: times(20 * step, 80 * step),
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
            swap_free: Some(GIB),
            parts: Parts {
                cached: Some(3 * GIB),
                buffers: Some(MIB),
                dirty: Some(2 * MIB),
                writeback: Some(0),
                shared: Some(512 * MIB),
                reclaimable: Some(256 * MIB),
            },
        },
        pressure: Pressures {
            processor: pressure(0.01),
            memory: pressure(0.05),
            io: pressure(0.25),
        },
        disks: vec![
            traffic("nvme0n1", 0, 0),
            traffic("sda", 2 * MIB * step, MIB * step),
        ],
        interfaces: vec![traffic("wlan0", MIB * step, 512 * KIB * step)],
        heat: vec![
            Heat {
                sensor: Arc::from("coretemp"),
                label: Some("Package id 0".to_owned()),
                celsius: 54.0,
            },
            Heat {
                sensor: Arc::from("nvme"),
                label: None,
                celsius: 61.0,
            },
        ],
        batteries: vec![Battery {
            name: Arc::from("BAT0"),
            charge: Some(0.8),
            status: Some(Status::Discharging),
            rate: Some(-9.5),
            left: Some(Left::ToEmpty(Duration::from_mins(130))),
        }],
        cards: vec![Card {
            name: Arc::from("card0"),
            busy: Some(0.5),
            memory: Some(Usage {
                used: GIB,
                total: 8 * GIB,
            }),
            frequency: None,
        }],
        activity: Activity {
            switches: Some(1000 * step),
            interrupts: Some(500 * step),
            forks: Some(10 * step),
            running: Some(3),
            blocked: Some(1),
        },
        paging: Paging {
            swapped_in: Some(2 * step),
            swapped_out: Some(0),
            major_faults: Some(7 * step),
            oom_kills: Some(2 * step.saturating_sub(1)),
        },
        disk_times: vec![
            DiskTimes {
                name: Arc::from("nvme0n1"),
                completed: 0,
                busy: 100 * step,
                waited: 0,
            },
            DiskTimes {
                name: Arc::from("sda"),
                completed: 100 * step,
                busy: 500 * step,
                waited: 200 * step,
            },
        ],
        faults: vec![Faults {
            name: Arc::from("wlan0"),
            inward_errors: 2 * step,
            outward_errors: 0,
            inward_drops: 3 * step,
            outward_drops: 0,
        }],
        uptime: Some(Duration::from_secs(90_061)),
        files: Some(Files {
            open: 1200,
            most: 9223,
        }),
        fans: vec![Fan {
            sensor: Arc::from("thinkpad"),
            label: Some("fan1".to_owned()),
            rpm: 2400,
        }],
        frequencies: vec![
            Core {
                number: 0,
                value: 3.4e9,
            },
            Core {
                number: 1,
                value: 8e8,
            },
        ],
        compressed: vec![Compressed {
            name: Arc::from("zram0"),
            original: GIB,
            compressed: 256 * MIB,
        }],
    }
}

/// What has watched each of `readings` in turn, a second apart.
pub(crate) fn watched(readings: impl IntoIterator<Item = System>) -> Watch {
    let units = Units {
        ticks_per_second: 100,
        page_size: 4096,
    };
    let mut watch = Watch::new(units, PathBuf::from("/"));
    for system in readings {
        let processes = Ok(Reading {
            processes: Vec::new(),
        });
        watch.take(processes, system, SECOND);
    }
    watch
}

/// Each tile's label, figure and detail.
fn said(head: &Head) -> Vec<(&str, &str, &str)> {
    head.tiles
        .iter()
        .map(|tile| (&*tile.label, &*tile.figure, &*tile.detail))
        .collect()
}

#[test]
fn the_head_says_each_figure_in_words_with_what_goes_with_it() {
    let watch = watched([machine(1), machine(2)]);
    let head = head(&watch, &words());
    // Four tiles: swap is said beside all there is of memory, and what
    // tasks waited for is left to the graphs of the resources.
    assert_eq!(
        said(&head),
        [
            ("Processor", "50%", "load 1.0"),
            ("Memory", "4.0 GiB", "of 16 GiB, swap 1.0 GiB"),
            ("Busiest disk", "50%", "sda"),
            ("Network", "1.5 MiB/s", "in 1.0 MiB/s, out 512 KiB/s"),
        ]
    );
    // Each with its history, up to its own most.
    let tops: Vec<Top> = head.tiles.iter().map(|tile| tile.top).collect();
    let gib = |count: u64| whole(count * GIB);
    assert_eq!(
        tops,
        [
            Top::Fixed(1.0),
            Top::Fixed(gib(16)),
            Top::Fixed(1.0),
            Top::Largest
        ]
    );
    assert_eq!(head.tiles[0].series, [vec![0.5]]);
    assert_eq!(head.tiles[1].series, [vec![whole(4 * GIB); 2]]);
    assert_eq!(head.tiles[2].series, [vec![0.5]]);
    let (mib, half) = (whole(MIB), whole(512 * KIB));
    assert_eq!(head.tiles[3].series, [vec![mib], vec![half]]);
    // And, while the kernel has just ended programs for want of memory,
    // how many.
    assert_eq!(head.notes, ["2 programs ended for want of memory"]);
}

#[test]
fn memory_says_only_all_there_is_where_there_is_no_swap_nor_one_program_ended_twice() {
    let still = |step| {
        let mut system = machine(step);
        system.memory.swap_total = Some(0);
        system.paging.oom_kills = Some(7 + step.min(2) / 2);
        system
    };
    let watch = watched([still(1), still(2), still(3)]);
    let head = head(&watch, &words());
    assert_eq!(head.tiles[1].detail, "of 16 GiB");
    // Swap is no tile, and none is no figure missing from the head.
    assert!(head.notes.is_empty(), "{:?}", head.notes);
    let watch = watched([still(1), still(2)]);
    assert_eq!(
        self::head(&watch, &words()).notes,
        ["1 program ended for want of memory"]
    );
}

#[test]
fn what_the_machine_does_not_say_has_no_tile_and_is_said_not_to_be_said() {
    assert_eq!(head(&watched([]), &words()), Head::default());
    // What is counted between two readings is measured first.
    let once = head(&watched([System::default()]), &words());
    assert_eq!(
        said(&once),
        [
            ("Processor", "measuring...", ""),
            ("Busiest disk", "measuring...", ""),
            ("Network", "measuring...", ""),
        ]
    );
    assert_eq!(once.notes, ["Not reported by this machine: memory"]);
    let twice = head(&watched([System::default(), System::default()]), &words());
    assert_eq!(twice.tiles, []);
    assert_eq!(
        twice.notes,
        ["Not reported by this machine: the processor, memory, disks, network"]
    );
}

/// Each chart's name, whether it is featured, and its lines' labels.
fn named(resources: &Resources) -> Vec<(&str, bool, Vec<&str>)> {
    resources
        .charts
        .iter()
        .map(|chart| {
            let labels = chart.labels.iter().map(String::as_str).collect();
            (&*chart.name, chart.featured, labels)
        })
        .collect()
}

#[test]
fn the_graphs_are_the_featured_first_and_then_those_under_more_and_the_rest_in_words() {
    let watch = watched([machine(1), machine(2)]);
    let resources = resources(&watch, &words());
    assert_eq!(
        named(&resources),
        [
            ("Processor", true, vec!["Processor"]),
            ("Memory", true, vec!["Memory"]),
            ("Swap", true, vec!["Swap"]),
            (
                "Waiting",
                true,
                vec!["processor", "memory", "input and output"]
            ),
            ("Disks", true, vec!["nvme0n1", "sda"]),
            ("Network", true, vec!["received", "sent"]),
            ("Heat", true, vec!["nvme"]),
            ("Battery", true, vec!["BAT0"]),
            ("Graphics", true, vec!["card0"]),
            (
                "Tasks running and blocked",
                true,
                vec!["running", "blocked"]
            ),
            ("Processes started", false, vec!["Processes started"]),
            (
                "Memory to be written",
                false,
                vec!["dirty", "being written"]
            ),
            ("Core speed", false, vec!["core 0", "core 1"]),
        ]
    );
    let newest: Vec<&str> = resources
        .charts
        .iter()
        .map(|chart| &*chart.newest)
        .collect();
    assert_eq!(
        newest,
        [
            "50%",
            "4.0 GiB of 16 GiB",
            "1.0 GiB of 2.0 GiB",
            "25%",
            "50%",
            "1.5 MiB/s",
            "61 °C",
            "BAT0, 80%, discharging, 2 h 10 min left",
            "50%",
            "3 / 1",
            "10/s",
            "2.0 MiB",
            "3.4 GHz",
        ]
    );
    assert_eq!(
        resources.words,
        [
            "1000 switches between tasks and 500 interrupts a second",
            "wlan0: 2.0 errors and 3.0 drops a second",
            "fan1: 2400 turns a minute",
            "1200 files open, of 9223",
            "zram0: 1.0 GiB held in 256 MiB",
            "Up for 1 d 1 h",
        ]
    );
}

#[test]
fn a_graph_the_machine_has_no_figure_for_is_absent_and_said_not_to_be_said() {
    assert_eq!(resources(&watched([]), &words()), Resources::default());
    let once = resources(&watched([System::default()]), &words());
    assert_eq!(once.charts, []);
    // What is counted between two readings, as the processes started, is
    // not missing at the first.
    assert_eq!(
        once.words,
        [
            "Not reported by this machine: memory, swap, waiting, heat, a battery, the graphics \
             card, tasks running and blocked, memory to be written, core speeds"
        ]
    );
    let twice = resources(&watched([System::default(), System::default()]), &words());
    assert_eq!(
        twice.words,
        [
            "Not reported by this machine: the processor, memory, swap, waiting, disks, \
             network, heat, a battery, the graphics card, tasks running and blocked, processes \
             started, memory to be written, core speeds"
        ]
    );
}

/// A machine as [`machine`] says it at `step`, but with 64 cores, the core
/// numbered `n` busy for `n` parts in 64 of the time and running at `n`
/// times 100 MHz.
pub(crate) fn many_cores(step: u64) -> System {
    let mut system = machine(step);
    let numbers = 0..64_u32;
    if let Some(processor) = &mut system.processor {
        processor.cores = numbers
            .clone()
            .map(|number| Core {
                number,
                value: Times {
                    busy: u64::from(number) * step,
                    idle: u64::from(64 - number) * step,
                },
            })
            .collect();
    }
    system.frequencies = numbers
        .map(|number| Core {
            number,
            value: f64::from(number) * 1e8,
        })
        .collect();
    system
}

#[test]
fn of_many_cores_a_reading_says_the_busiest_and_fastest_few_and_how_many_more() {
    let watch = watched([many_cores(1), many_cores(2)]);
    assert_eq!(
        said_of(&watch, Kind::Processor, 0),
        [
            "50%",
            "now",
            "core 63 98%  core 62 97%  core 61 95%  core 60 94%",
            "core 59 92%  core 58 91%  core 57 89%  core 56 88%",
            "56 more",
        ]
    );
    assert_eq!(
        said_of(&watch, Kind::Frequency, 0),
        [
            "core 63 6.3 GHz  core 62 6.2 GHz  core 61 6.1 GHz  core 60 6.0 GHz",
            "core 59 5.9 GHz  core 58 5.8 GHz  core 57 5.7 GHz  core 56 5.6 GHz",
            "56 more",
            "now",
        ]
    );
}

#[test]
fn a_card_that_says_only_how_fast_it_runs_is_graphed_by_that() {
    let fast = |step| {
        let mut system = machine(step);
        system.cards[0].busy = None;
        system.cards[0].frequency = Some(1.2e9);
        system
    };
    let resources = resources(&watched([fast(1), fast(2)]), &words());
    let card = resources
        .charts
        .iter()
        .find(|chart| chart.kind == Kind::Card)
        .unwrap();
    assert_eq!((card.unit, card.top), (Unit::Hertz, Top::Largest));
    assert_eq!(card.newest, "1.2 GHz");
    assert_eq!(card.series, [vec![1.2e9, 1.2e9]]);
}

/// What is said of the newest reading of the chart of `kind`, of `watch`.
fn said_of(watch: &Watch, kind: Kind, back: usize) -> Vec<String> {
    let resources = resources(watch, &words());
    let chart = resources
        .charts
        .iter()
        .find(|chart| chart.kind == kind)
        .unwrap();
    let taken = taken(watch.gauges.history());
    let place = taken.len() - 1 - back;
    super::said(chart, watch, &words(), place, &taken)
}

#[test]
fn what_is_said_of_a_reading_is_its_value_when_and_the_figures_that_go_with_it() {
    let watch = watched([machine(1), machine(2), machine(3)]);
    assert_eq!(
        said_of(&watch, Kind::Processor, 0),
        ["50%", "now", "core 0 80%  core 1 20%"]
    );
    assert_eq!(
        said_of(&watch, Kind::Processor, 1),
        ["50%", "1 s ago", "core 0 80%  core 1 20%"]
    );
    assert_eq!(
        said_of(&watch, Kind::Memory, 0),
        [
            "4.0 GiB",
            "now",
            "cached 3.0 GiB  buffers 1.0 MiB",
            "dirty 2.0 MiB  being written 0 B",
            "shared 512 MiB  kernel, reclaimable 256 MiB",
            "major faults 7.0/s",
        ]
    );
    assert_eq!(
        said_of(&watch, Kind::Swap, 0),
        ["1.0 GiB", "now", "in 8.0 KiB/s, out 0 B/s"]
    );
    assert_eq!(
        said_of(&watch, Kind::Waiting, 0),
        ["processor 1.0%  memory 5.0%  input and output 25%", "now"]
    );
    assert_eq!(
        said_of(&watch, Kind::Disks, 0),
        [
            "nvme0n1 10%  sda 50%",
            "now",
            "nvme0n1: read 0 B/s, wrote 0 B/s",
            "sda: read 2.0 MiB/s, wrote 1.0 MiB/s",
            "sda: 2.0 ms a request",
        ]
    );
    assert_eq!(
        said_of(&watch, Kind::Network, 0),
        [
            "received 1.0 MiB/s  sent 512 KiB/s",
            "now",
            "wlan0: received 1.0 MiB/s, sent 512 KiB/s",
        ]
    );
    assert_eq!(
        said_of(&watch, Kind::Heat, 0),
        ["61 °C", "now", "Package id 0 54 °C"]
    );
    assert_eq!(
        said_of(&watch, Kind::Battery, 0),
        ["80%", "now", "BAT0 9.5 W"]
    );
    assert_eq!(
        said_of(&watch, Kind::Card, 0),
        ["50%", "now", "card0 memory 1.0 GiB of 8.0 GiB"]
    );
    assert_eq!(
        said_of(&watch, Kind::Tasks, 0),
        ["running 3  blocked 1", "now"]
    );
    assert_eq!(said_of(&watch, Kind::Forks, 0), ["10/s", "now"]);
    assert_eq!(
        said_of(&watch, Kind::Dirty, 0),
        ["dirty 2.0 MiB  being written 0 B", "now"]
    );
    assert_eq!(
        said_of(&watch, Kind::Frequency, 0),
        ["core 0 3.4 GHz  core 1 800 MHz", "now"]
    );
}

#[test]
fn a_reading_some_lines_have_nothing_at_says_what_the_others_have() {
    // The swap first read at the second reading: at the first, the
    // memory's graph says nothing of it, nor does the chart of a place
    // past those taken.
    let mut first = machine(1);
    first.memory.swap_total = None;
    let watch = watched([first, machine(2)]);
    let taken = taken(watch.gauges.history());
    let resources = resources(&watch, &words());
    let swap = resources
        .charts
        .iter()
        .find(|chart| chart.kind == Kind::Swap)
        .unwrap();
    assert_eq!(super::said(swap, &watch, &words(), 0, &taken), ["1 s ago"]);
    assert_eq!(
        super::said(swap, &watch, &words(), 5, &taken),
        Vec::<String>::new()
    );
}

#[test]
fn what_goes_with_a_reading_is_said_only_of_what_was_read_then() {
    // At the first reading, one sensor, the battery's power and the card's
    // memory were not read yet.
    let mut first = machine(1);
    first.heat.remove(0);
    first.batteries[0].rate = None;
    first.cards[0].memory = None;
    first.memory.parts.cached = None;
    let watch = watched([first, machine(2)]);
    assert_eq!(
        said_of(&watch, Kind::Memory, 1)[2],
        "buffers 1.0 MiB  dirty 2.0 MiB",
        "nothing of what was cached"
    );
    assert_eq!(said_of(&watch, Kind::Heat, 1), ["61 °C", "1 s ago"]);
    assert_eq!(said_of(&watch, Kind::Battery, 1), ["80%", "1 s ago"]);
    assert_eq!(said_of(&watch, Kind::Card, 1), ["50%", "1 s ago"]);
    assert_eq!(
        said_of(&watch, Kind::Card, 0),
        ["50%", "now", "card0 memory 1.0 GiB of 8.0 GiB"]
    );
}

#[test]
fn a_battery_says_what_it_is_doing_and_how_long_it_has_left_as_far_as_it_says() {
    let words = words();
    let battery = |status, left| Battery {
        name: Arc::from("BAT1"),
        charge: None,
        status,
        rate: None,
        left,
    };
    let hours = Duration::from_secs(3600);
    for (status, left, said) in [
        (
            Some(Status::Charging),
            Some(Left::ToFull(hours)),
            "BAT1, charging, full in 1 h 0 min",
        ),
        (Some(Status::NotCharging), None, "BAT1, not charging"),
        (Some(Status::Full), None, "BAT1, full"),
        (None, None, "BAT1"),
    ] {
        assert_eq!(battery_now(&words, &battery(status, left)), said);
    }
}

#[test]
fn each_figure_is_written_in_its_unit() {
    let words = words();
    for (unit, value, said) in [
        (Unit::Share, 0.125, "12%"),
        (Unit::Bytes, 2048.0, "2.0 KiB"),
        (Unit::Rate, 512.0, "512 B/s"),
        (Unit::Celsius, 45.0, "45 °C"),
        (Unit::Count, 3.0, "3"),
        (Unit::PerSecond, 2.5, "2.5/s"),
        (Unit::Hertz, 2.4e9, "2.4 GHz"),
        (Unit::Hertz, 9.0e8, "900 MHz"),
    ] {
        assert_eq!(write(&words, unit, value), said, "{unit:?}");
    }
    assert_eq!(when(&words, Duration::from_millis(400)), "now");
    assert_eq!(when(&words, Duration::from_millis(40_400)), "40 s ago");
    assert_eq!(
        lasting(&words, Duration::from_mins(3 * 60 + 2)),
        "3 h 2 min"
    );
    assert_eq!(lasting(&words, Duration::from_hours(2 * 24 + 1)), "2 d 1 h");
}
