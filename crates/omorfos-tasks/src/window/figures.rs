//! What the window says of the machine (ADR 138), in words and as the
//! series its graphs draw: the head of figures over the processes, the
//! graphs of the Resources view, featured first and then those under More,
//! what is said of a reading pointed at in each, and what has no history
//! to draw, in words. Nothing here draws; the pane does, with
//! `omorfos_ui`'s charts.
//!
//! A figure the machine does not say is absent, and named as not said
//! (ADR 137); one counted between two readings is not yet there at the
//! first, and is not missing.

use std::time::Duration;

use omorfos_i18n::{Value, Words};
use omorfos_ui::chart::Top;

use crate::face::format::{amount, bytes, figure, percent, rate, used_of};
use crate::gauges::{HISTORY, History, Ring, Track};
use crate::system::{Left, Status};
use crate::watch::Watch;

/// How far back a graph reaches: the history the gauges keep at a reading a
/// second, and part of it at a slower pace.
pub(crate) const SPAN: Duration = Duration::from_secs(120);

/// The heat a graph of heat is drawn up to, in degrees Celsius: about where
/// a processor holds itself back, as in the terminal.
const HOT: f64 = 100.0;

/// How many sensors besides the hottest are said of a reading of heat.
const SENSORS: usize = 6;

/// How many lines' values are said on one line of what is said of a
/// reading, where a graph has more lines than that, as of each core.
const ON_A_LINE: usize = 4;

/// How many lines' values, or cores' figures, are said of a reading at the
/// most: two lines of them.
const MOST: usize = 2 * ON_A_LINE;

/// What a figure is a number of, which says how it is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Unit {
    /// A share of the whole, in hundredths.
    Share,
    /// Bytes.
    Bytes,
    /// Bytes a second.
    Rate,
    /// Degrees Celsius.
    Celsius,
    /// A count, whole.
    Count,
    /// A count each second.
    PerSecond,
    /// Hertz.
    Hertz,
}

/// `value`, a number of `unit`, in `words`.
pub(crate) fn write(words: &Words, unit: Unit, value: f64) -> String {
    match unit {
        Unit::Share => percent(words, value),
        Unit::Bytes => bytes(words, value),
        Unit::Rate => rate(words, value),
        Unit::Celsius => amount(words, "celsius", value),
        Unit::Count => format!("{value:.0}"),
        Unit::PerSecond => {
            let count = figure(value);
            words.say("each-second", &[("count", Value::Words(&count))])
        }
        Unit::Hertz if value >= 1e9 => amount(words, "gigahertz", value / 1e9),
        Unit::Hertz => amount(words, "megahertz", value / 1e6),
    }
}

/// When each reading kept was taken, as how long before the newest, oldest
/// first: one for each place a reading is in, which every series lines up
/// with from its newest end.
pub(crate) fn taken(history: &History) -> Vec<Duration> {
    let mut ago: Vec<Duration> = (0..HISTORY).map_while(|back| history.ago(back)).collect();
    ago.reverse();
    ago
}

/// Where in values `len` long, ending at the newest of `count` readings,
/// the one at `place` among those readings is, where it is in them.
fn index(len: usize, place: usize, count: usize) -> Option<usize> {
    let back = count.checked_sub(place.saturating_add(1))?;
    len.checked_sub(back.saturating_add(1))
}

/// The value of `ring` at `place` among `count` readings, the newest last,
/// where it has one there: it ends at the newest, however long it is.
fn at(ring: &Ring, place: usize, count: usize) -> Option<f64> {
    let index = index(ring.values().len(), place, count)?;
    ring.values().nth(index)
}

/// When the reading taken `ago` before the newest was, in words: now, in
/// seconds under a minute, and in minutes and seconds from a minute.
pub(crate) fn when(words: &Words, ago: Duration) -> String {
    let seconds = ago.as_secs_f64().round();
    #[expect(
        clippy::cast_possible_truncation,
        reason = "seconds of a graph's two minutes, whole"
    )]
    let seconds = seconds as i64;
    match (seconds / 60, seconds % 60) {
        (0, 0) => words.say("readout-now", &[]),
        (0, seconds) => words.say("readout-ago", &[("seconds", Value::Number(seconds))]),
        (minutes, 0) => words.say(
            "readout-ago-minutes",
            &[("minutes", Value::Number(minutes))],
        ),
        (minutes, seconds) => words.say(
            "readout-ago-minutes-seconds",
            &[
                ("minutes", Value::Number(minutes)),
                ("seconds", Value::Number(seconds)),
            ],
        ),
    }
}

/// `time`, in days and hours, or in hours and minutes below a day.
fn lasting(words: &Words, time: Duration) -> String {
    let minutes = time.as_secs() / 60;
    let (days, hours, minutes) = (minutes / 1440, minutes / 60 % 24, minutes % 60);
    if days > 0 {
        let (days, hours) = (days.to_string(), hours.to_string());
        let named = [
            ("days", Value::Words(&days)),
            ("hours", Value::Words(&hours)),
        ];
        words.say("days-hours", &named)
    } else {
        let (hours, minutes) = (hours.to_string(), minutes.to_string());
        let named = [
            ("hours", Value::Words(&hours)),
            ("minutes", Value::Words(&minutes)),
        ];
        words.say("hours-minutes", &named)
    }
}

/// A tile of the head of figures: what it is of, its figure, what goes with
/// it, and the series of its spark line.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Tile {
    /// What it is of, as "Memory".
    pub(crate) label: String,
    /// Its figure, in words.
    pub(crate) figure: String,
    /// What goes with its figure, in words; nothing where nothing does.
    pub(crate) detail: String,
    /// The series of its spark line, oldest first.
    pub(crate) series: Vec<Vec<f64>>,
    /// What the top of its spark line stands for.
    pub(crate) top: Top,
}

/// The head of figures over the processes: its tiles, in their order, and
/// what is said under them: the programs the kernel has just ended for want
/// of memory, and what the machine does not say.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Head {
    pub(crate) tiles: Vec<Tile>,
    pub(crate) notes: Vec<String>,
}

/// What `watch` has read of the machine, as the head of figures says it in
/// `words`: nothing before the first reading.
#[expect(
    clippy::too_many_lines,
    reason = "a tile after another, each a few lines"
)]
pub(crate) fn head(watch: &Watch, words: &Words) -> Head {
    if watch.readings == 0 {
        return Head::default();
    }
    let figures = watch.gauges.figures();
    let history = watch.gauges.history();
    let counted = watch.readings > 1;
    let measuring = || words.say("measuring", &[]);
    let mut tiles = Vec::new();
    let mut absent = Vec::new();
    let tile = |label: &str, figure: String, detail: String, series: Vec<Vec<f64>>, top| Tile {
        label: words.say(label, &[]),
        figure,
        detail,
        series,
        top,
    };
    match &figures.processor {
        Some(busy) => {
            let load = figures.load.map_or_else(String::new, |load| {
                let one = figure(load.one);
                words.say("load-now", &[("one", Value::Words(&one))])
            });
            let series = vec![history.processor.values().collect()];
            let said = percent(words, busy.all);
            tiles.push(tile("processor", said, load, series, Top::Fixed(1.0)));
        }
        None if counted => absent.push("absent-processor"),
        None => tiles.push(tile(
            "processor",
            measuring(),
            String::new(),
            Vec::new(),
            Top::Fixed(1.0),
        )),
    }
    match figures.memory {
        Some(memory) => {
            let series = vec![history.memory.values().collect()];
            let (said, of) = tile_used(words, memory, figures.swap);
            tiles.push(tile(
                "memory",
                said,
                of,
                series,
                Top::Fixed(whole(memory.total)),
            ));
        }
        None => absent.push("absent-memory"),
    }
    let busiest = figures
        .disk_work
        .iter()
        .max_by(|one, other| one.busy.total_cmp(&other.busy));
    match busiest {
        Some(disk) => {
            let series = ring_of(&history.disk_busy, &disk.name)
                .map(|ring| vec![ring.values().collect()])
                .unwrap_or_default();
            let said = percent(words, disk.busy);
            tiles.push(tile(
                "tile-disk",
                said,
                disk.name.to_string(),
                series,
                Top::Fixed(1.0),
            ));
        }
        None if counted => absent.push("absent-disks"),
        None => tiles.push(tile(
            "tile-disk",
            measuring(),
            String::new(),
            Vec::new(),
            Top::Fixed(1.0),
        )),
    }
    if figures.interfaces.is_empty() {
        if counted {
            absent.push("absent-network");
        } else {
            tiles.push(tile(
                "network",
                measuring(),
                String::new(),
                Vec::new(),
                Top::Largest,
            ));
        }
    } else {
        let (into, out) = figures
            .interfaces
            .iter()
            .fold((0.0, 0.0), |(into, out), each| {
                (into + each.inward, out + each.outward)
            });
        // All it moved, as the graph of the network says it, so that the
        // tile is no wider than four in a window 900 wide allow; and what
        // it received and sent under it.
        let (received, sent) = (rate(words, into), rate(words, out));
        let named = [
            ("received", Value::Words(&received)),
            ("sent", Value::Words(&sent)),
        ];
        let detail = words.say("tile-moved", &named);
        tiles.push(tile(
            "network",
            rate(words, into + out),
            detail,
            network(history).into(),
            Top::Largest,
        ));
    }
    let mut notes = Vec::new();
    if let Some(count) = figures.oom_killed.filter(|count| *count > 0) {
        let count = i64::try_from(count).unwrap_or(i64::MAX);
        notes.push(words.say("window-oom", &[("count", Value::Number(count))]));
    }
    notes.extend(not_said(words, &absent));
    Head { tiles, notes }
}

/// What the machine does not say, of `absent`, each by the message that
/// names it: nothing where it says all.
fn not_said(words: &Words, absent: &[&str]) -> Option<String> {
    (!absent.is_empty()).then(|| {
        let parts: Vec<String> = absent.iter().map(|part| words.say(part, &[])).collect();
        let parts = parts.join(", ");
        words.say("window-not-reported", &[("parts", Value::Words(&parts))])
    })
}

/// What is used of memory, `usage`, in words, and under it all there is
/// of it, and the swap in use beside that, where there is `swap`.
fn tile_used(
    words: &Words,
    usage: crate::system::Usage,
    swap: Option<crate::system::Usage>,
) -> (String, String) {
    let total = bytes(words, whole(usage.total));
    let of = match swap {
        Some(swap) => {
            let used = bytes(words, whole(swap.used));
            let named = [
                ("total", Value::Words(&total)),
                ("swap", Value::Words(&used)),
            ];
            words.say("tile-of-swap", &named)
        }
        None => words.say("tile-of", &[("total", Value::Words(&total))]),
    };
    (bytes(words, whole(usage.used)), of)
}

/// What went into swap and out of it a second, `into` and `out`, in words.
fn swap_moved(words: &Words, into: f64, out: f64) -> String {
    let (into, out) = (rate(words, into), rate(words, out));
    words.say(
        "swap-moved",
        &[("in", Value::Words(&into)), ("out", Value::Words(&out))],
    )
}

/// Bytes, or a count, as a float.
fn whole(count: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a machine's bytes of memory are far fewer than a float holds exactly"
    )]
    let count = count as f64;
    count
}

/// The ring among `tracks` of the device called `name`, where it has one.
fn ring_of<'a>(tracks: &'a [Track], name: &str) -> Option<&'a Ring> {
    tracks
        .iter()
        .find(|track| &*track.name == name)
        .map(|track| &track.ring)
}

/// What every interface received, and sent, a second, together, at each
/// reading: of those that were read then, lined up from the newest.
fn network(history: &History) -> [Vec<f64>; 2] {
    let longest = history
        .interfaces
        .iter()
        .map(|track| track.inward.values().len())
        .max()
        .unwrap_or(0);
    let mut sums = [vec![0.0; longest], vec![0.0; longest]];
    for track in &history.interfaces {
        for (sum, ring) in sums.iter_mut().zip([&track.inward, &track.outward]) {
            let skipped = longest - ring.values().len();
            for (place, value) in ring.values().enumerate() {
                sum[skipped + place] += value;
            }
        }
    }
    sums
}

/// What a graph is of, which says what is said of a reading of it besides
/// its lines' values.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Processor,
    Memory,
    Swap,
    Waiting,
    Disks,
    Network,
    Heat,
    Battery,
    Card,
    Tasks,
    Forks,
    Dirty,
    Frequency,
}

/// A graph of the Resources view.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Chart {
    pub(crate) kind: Kind,
    /// What it is called.
    pub(crate) name: String,
    /// What its newest reading says, in words.
    pub(crate) newest: String,
    /// What each of its lines is of, as a heading of its table.
    pub(crate) labels: Vec<String>,
    /// Its lines, each oldest first, ending at the newest reading.
    pub(crate) series: Vec<Vec<f64>>,
    /// What its figures are numbers of.
    pub(crate) unit: Unit,
    /// What the top of its axis of the figure stands for.
    pub(crate) top: Top,
    /// Whether the room under its first line is filled.
    pub(crate) filled: bool,
    /// Whether it is among the featured, before More.
    pub(crate) featured: bool,
}

/// The Resources view: its graphs, featured first, and what is said in
/// words under More, where there is no history to draw, with what the
/// machine does not say last.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Resources {
    pub(crate) charts: Vec<Chart>,
    pub(crate) words: Vec<String>,
}

/// What the Resources view shows of what `watch` has read, in `words`.
#[expect(
    clippy::too_many_lines,
    reason = "a graph after another, each a few lines"
)]
pub(crate) fn resources(watch: &Watch, words: &Words) -> Resources {
    if watch.readings == 0 {
        return Resources::default();
    }
    let figures = watch.gauges.figures();
    let history = watch.gauges.history();
    let counted = watch.readings > 1;
    let say = |message: &str| words.say(message, &[]);
    let mut charts = Vec::new();
    let mut absent = Vec::new();
    let mut chart =
        |kind, name: String, newest: String, lines: Vec<(String, Vec<f64>)>, (unit, top)| {
            let (labels, series) = lines.into_iter().unzip();
            let featured = !matches!(kind, Kind::Forks | Kind::Dirty | Kind::Frequency);
            charts.push(Chart {
                kind,
                name,
                newest,
                labels,
                series,
                unit,
                top,
                filled: true,
                featured,
            });
        };
    let line = |label: &str, ring: &Ring| (label.to_owned(), ring.values().collect::<Vec<f64>>());
    match &figures.processor {
        Some(busy) => chart(
            Kind::Processor,
            say("processor"),
            percent(words, busy.all),
            vec![line(&say("processor"), &history.processor)],
            (Unit::Share, Top::Fixed(1.0)),
        ),
        None if counted => absent.push("absent-processor"),
        None => {}
    }
    for (kind, message, usage, ring, absence) in [
        (
            Kind::Memory,
            "memory",
            figures.memory,
            &history.memory,
            "absent-memory",
        ),
        (
            Kind::Swap,
            "swap",
            figures.swap,
            &history.swap,
            "absent-swap",
        ),
    ] {
        match usage {
            Some(usage) => chart(
                kind,
                say(message),
                used_of(words, "used-of", usage),
                vec![line(&say(message), ring)],
                (Unit::Bytes, Top::Fixed(whole(usage.total))),
            ),
            None => absent.push(absence),
        }
    }
    let pressure = &figures.pressure;
    let stalls = &history.pressure;
    let waits: Vec<(String, Vec<f64>)> = [
        (
            "waiting-processor",
            pressure.processor,
            &stalls.processor.some,
        ),
        ("waiting-memory", pressure.memory, &stalls.memory.some),
        ("waiting-io", pressure.io, &stalls.io.some),
    ]
    .into_iter()
    .filter(|(_, pressure, _)| pressure.is_some())
    .map(|(message, _, ring)| line(&say(message), ring))
    .collect();
    if waits.is_empty() {
        absent.push("absent-pressure");
    } else {
        let most = [pressure.processor, pressure.memory, pressure.io]
            .into_iter()
            .flatten()
            .map(|pressure| pressure.some)
            .fold(0.0, f64::max);
        chart(
            Kind::Waiting,
            say("waiting"),
            percent(words, most),
            waits,
            (Unit::Share, Top::Largest),
        );
    }
    let disks: Vec<(String, Vec<f64>)> = history
        .disk_busy
        .iter()
        .map(|track| line(&track.name, &track.ring))
        .collect();
    if disks.is_empty() {
        if counted {
            absent.push("absent-disks");
        }
    } else {
        let busiest = figures
            .disk_work
            .iter()
            .map(|disk| disk.busy)
            .fold(0.0, f64::max);
        chart(
            Kind::Disks,
            say("disks"),
            percent(words, busiest),
            disks,
            (Unit::Share, Top::Fixed(1.0)),
        );
    }
    if figures.interfaces.is_empty() {
        if counted {
            absent.push("absent-network");
        }
    } else {
        let [into, out] = network(history);
        let newest = into.last().copied().unwrap_or(0.0) + out.last().copied().unwrap_or(0.0);
        chart(
            Kind::Network,
            say("network"),
            rate(words, newest),
            vec![(say("series-received"), into), (say("series-sent"), out)],
            (Unit::Rate, Top::Largest),
        );
    }
    let hottest = figures
        .heat
        .iter()
        .zip(&history.heat)
        .max_by(|(one, _), (other, _)| one.celsius.total_cmp(&other.celsius));
    match hottest {
        Some((heat, track)) => {
            let sensor = heat.label.as_deref().unwrap_or(&heat.sensor);
            chart(
                Kind::Heat,
                say("heat"),
                amount(words, "celsius", heat.celsius),
                vec![line(sensor, &track.celsius)],
                (Unit::Celsius, Top::Fixed(HOT)),
            );
        }
        None => absent.push("absent-heat"),
    }
    if figures.batteries.is_empty() {
        absent.push("absent-battery");
    } else {
        let lines = history
            .battery_charge
            .iter()
            .map(|track| line(&track.name, &track.ring))
            .collect();
        let newest: Vec<String> = figures
            .batteries
            .iter()
            .map(|battery| battery_now(words, battery))
            .collect();
        chart(
            Kind::Battery,
            say("battery"),
            newest.join("; "),
            lines,
            (Unit::Share, Top::Fixed(1.0)),
        );
    }
    let loads: Vec<(String, Vec<f64>)> = history
        .cards
        .iter()
        .map(|track| line(&track.name, &track.ring))
        .collect();
    let speeds: Vec<(String, Vec<f64>)> = history
        .card_frequency
        .iter()
        .map(|track| line(&track.name, &track.ring))
        .collect();
    if !loads.is_empty() {
        let busiest = figures
            .cards
            .iter()
            .filter_map(|card| card.busy)
            .fold(0.0, f64::max);
        chart(
            Kind::Card,
            say("graphics"),
            percent(words, busiest),
            loads,
            (Unit::Share, Top::Fixed(1.0)),
        );
    } else if !speeds.is_empty() {
        let fastest = figures
            .cards
            .iter()
            .filter_map(|card| card.frequency)
            .fold(0.0, f64::max);
        chart(
            Kind::Card,
            say("graphics"),
            write(words, Unit::Hertz, fastest),
            speeds,
            (Unit::Hertz, Top::Largest),
        );
    } else {
        absent.push("absent-graphics");
    }
    match figures.running.zip(figures.blocked) {
        Some((running, blocked)) => chart(
            Kind::Tasks,
            say("chart-tasks"),
            format!("{running} / {blocked}"),
            vec![
                line(&say("series-running"), &history.running),
                line(&say("series-blocked"), &history.blocked),
            ],
            (Unit::Count, Top::Largest),
        ),
        None => absent.push("absent-tasks"),
    }
    match figures.forks {
        Some(forks) => chart(
            Kind::Forks,
            say("chart-forks"),
            write(words, Unit::PerSecond, forks),
            vec![line(&say("chart-forks"), &history.forks)],
            (Unit::PerSecond, Top::Largest),
        ),
        None if counted => absent.push("absent-forks"),
        None => {}
    }
    let parts = figures.parts;
    match parts.dirty.zip(parts.writeback) {
        Some((dirty, writeback)) => chart(
            Kind::Dirty,
            say("chart-dirty"),
            bytes(words, whole(dirty.saturating_add(writeback))),
            vec![
                line(&say("series-dirty"), &history.parts.dirty),
                line(&say("series-writeback"), &history.parts.writeback),
            ],
            (Unit::Bytes, Top::Largest),
        ),
        None => absent.push("absent-dirty"),
    }
    if history.frequencies.is_empty() {
        absent.push("absent-frequency");
    } else {
        let fastest = figures
            .frequencies
            .iter()
            .map(|core| core.value)
            .fold(0.0, f64::max);
        let lines = history
            .frequencies
            .iter()
            .map(|core| {
                let number = core.number.to_string();
                let label = words.say("series-core", &[("number", Value::Words(&number))]);
                line(&label, &core.value)
            })
            .collect();
        chart(
            Kind::Frequency,
            say("chart-frequency"),
            write(words, Unit::Hertz, fastest),
            lines,
            (Unit::Hertz, Top::Largest),
        );
    }
    let mut said = more(watch, words);
    said.extend(not_said(words, &absent));
    Resources {
        charts,
        words: said,
    }
}

/// What a battery says now: its charge, what it is doing, and how long it
/// has left, as much of that as it says.
fn battery_now(words: &Words, battery: &crate::system::Battery) -> String {
    let mut said = vec![battery.name.to_string()];
    said.extend(battery.charge.map(|charge| percent(words, charge)));
    said.extend(battery.status.map(|status| {
        words.say(
            match status {
                Status::Charging => "charging",
                Status::Discharging => "discharging",
                Status::NotCharging => "not-charging",
                Status::Full => "full",
            },
            &[],
        )
    }));
    said.extend(battery.left.map(|left| {
        let (message, time) = match left {
            Left::ToEmpty(time) => ("left-empty", time),
            Left::ToFull(time) => ("left-full", time),
        };
        let time = lasting(words, time);
        words.say(message, &[("time", Value::Words(&time))])
    }));
    said.join(", ")
}

/// What is said under More in words, where there is no history to draw:
/// the switches between tasks and the interrupts, each interface's errors
/// and drops, each fan, the files open, each compressed RAM disk, and the
/// time since the machine started; each where the machine says it.
fn more(watch: &Watch, words: &Words) -> Vec<String> {
    let figures = watch.gauges.figures();
    let mut said = Vec::new();
    if let Some((switches, interrupts)) = figures.switches.zip(figures.interrupts) {
        let (switches, interrupts) = (figure(switches), figure(interrupts));
        said.push(words.say(
            "switches",
            &[
                ("switches", Value::Words(&switches)),
                ("interrupts", Value::Words(&interrupts)),
            ],
        ));
    }
    for faults in &figures.faults {
        let errors = figure(faults.inward_errors + faults.outward_errors);
        let drops = figure(faults.inward_drops + faults.outward_drops);
        said.push(words.say(
            "interface-faults",
            &[
                ("interface", Value::Words(&faults.name)),
                ("errors", Value::Words(&errors)),
                ("drops", Value::Words(&drops)),
            ],
        ));
    }
    for fan in &figures.fans {
        let name = fan.label.as_deref().unwrap_or(&fan.sensor);
        let rpm = fan.rpm.to_string();
        said.push(words.say(
            "fan",
            &[("fan", Value::Words(name)), ("rpm", Value::Words(&rpm))],
        ));
    }
    if let Some(files) = figures.files {
        let (open, most) = (files.open.to_string(), files.most.to_string());
        said.push(words.say(
            "files-open",
            &[("open", Value::Words(&open)), ("most", Value::Words(&most))],
        ));
    }
    for disk in &figures.compressed {
        let original = bytes(words, whole(disk.original));
        let compressed = bytes(words, whole(disk.compressed));
        said.push(words.say(
            "compressed",
            &[
                ("name", Value::Words(&disk.name)),
                ("original", Value::Words(&original)),
                ("compressed", Value::Words(&compressed)),
            ],
        ));
    }
    if let Some(uptime) = figures.uptime {
        let time = lasting(words, uptime);
        said.push(words.say("uptime", &[("time", Value::Words(&time))]));
    }
    said
}

/// What the head of the graph of `chart` says of its reading at `place`
/// among `count`, in the form it writes its newest in, where it read
/// anything then: all its lines together, as the network's received and
/// sent, or memory to be written, are; the running and the blocked, as
/// the tasks' are; each battery's charge; and otherwise the largest of its
/// lines, as the busiest disk or the fastest core. Memory and swap say
/// what was in use alone, all there is being the top of the graph's axis,
/// so that when it was fits beside it in a graph's head.
pub(crate) fn head_at(chart: &Chart, words: &Words, place: usize, count: usize) -> Option<String> {
    let value_at = |values: &[f64]| values.get(index(values.len(), place, count)?).copied();
    let values: Vec<Option<f64>> = chart.series.iter().map(|series| value_at(series)).collect();
    let read: Vec<f64> = values.iter().flatten().copied().collect();
    let most = read.iter().copied().reduce(f64::max)?;
    let all: f64 = read.iter().sum();
    Some(match chart.kind {
        Kind::Network | Kind::Dirty => write(words, chart.unit, all),
        Kind::Tasks => {
            let counts: Vec<String> = read.iter().map(|count| format!("{count:.0}")).collect();
            counts.join(" / ")
        }
        Kind::Battery => {
            let charges = chart.labels.iter().zip(&values);
            let charges = charges.filter_map(|(name, charge)| {
                Some(labelled(words, name, &percent(words, (*charge)?)))
            });
            charges.collect::<Vec<String>>().join("; ")
        }
        Kind::Processor
        | Kind::Memory
        | Kind::Swap
        | Kind::Waiting
        | Kind::Disks
        | Kind::Heat
        | Kind::Card
        | Kind::Forks
        | Kind::Frequency => write(words, chart.unit, most),
    })
}

/// What is said of the reading of `chart` at `place` among those `taken`,
/// a line at a time: the value of each of its lines there, several to a
/// line where it has many; when it was taken; and the figures that go with
/// it, as read then.
#[expect(clippy::too_many_lines, reason = "an arm for each kind of graph")]
pub(crate) fn said(
    chart: &Chart,
    watch: &Watch,
    words: &Words,
    place: usize,
    taken: &[Duration],
) -> Vec<String> {
    let count = taken.len();
    let history = watch.gauges.history();
    let value_at = |values: &[f64]| values.get(index(values.len(), place, count)?).copied();
    let values: Vec<(f64, String)> = chart
        .labels
        .iter()
        .zip(&chart.series)
        .filter_map(|(label, series)| {
            let read = value_at(series)?;
            let value = write(words, chart.unit, read);
            Some(if chart.series.len() == 1 {
                (read, value)
            } else {
                (read, labelled(words, label, &value))
            })
        })
        .collect();
    let mut lines = packed(&most_of(words, values), ON_A_LINE);
    lines.extend(taken.get(place).map(|ago| when(words, *ago)));
    let ring_at = |ring: &Ring| at(ring, place, count);
    match chart.kind {
        Kind::Processor => {
            let cores: Vec<(f64, String)> = history
                .cores
                .iter()
                .filter_map(|core| {
                    let busy = ring_at(&core.value)?;
                    let number = core.number.to_string();
                    let label = words.say("series-core", &[("number", Value::Words(&number))]);
                    Some((busy, labelled(words, &label, &percent(words, busy))))
                })
                .collect();
            lines.extend(packed(&most_of(words, cores), ON_A_LINE));
        }
        Kind::Memory => {
            let rings = &history.parts;
            let parts: Vec<String> = [
                ("part-cached", &rings.cached),
                ("part-buffers", &rings.buffers),
                ("part-dirty", &rings.dirty),
                ("part-writeback", &rings.writeback),
                ("part-shared", &rings.shared),
                ("part-reclaimable", &rings.reclaimable),
            ]
            .into_iter()
            .filter_map(|(message, ring)| {
                let read = bytes(words, ring_at(ring)?);
                Some(words.say(message, &[("bytes", Value::Words(&read))]))
            })
            .collect();
            lines.extend(packed(&parts, 2));
            lines.extend(ring_at(&history.major_faults).map(|faults| {
                let rate = write(words, Unit::PerSecond, faults);
                words.say("major-faults", &[("rate", Value::Words(&rate))])
            }));
        }
        Kind::Swap => {
            let moved = ring_at(&history.swapped_in).zip(ring_at(&history.swapped_out));
            lines.extend(moved.map(|(into, out)| swap_moved(words, into, out)));
        }
        Kind::Disks => {
            for track in &history.disks {
                let moved = ring_at(&track.inward).zip(ring_at(&track.outward));
                lines.extend(moved.map(|(read, written)| {
                    let (read, written) = (rate(words, read), rate(words, written));
                    words.say(
                        "disk-moved",
                        &[
                            ("disk", Value::Words(&track.name)),
                            ("read", Value::Words(&read)),
                            ("written", Value::Words(&written)),
                        ],
                    )
                }));
            }
            for track in &history.disk_latency {
                lines.extend(ring_at(&track.ring).map(|seconds| {
                    let latency = amount(words, "milliseconds", seconds * 1e3);
                    words.say(
                        "disk-took",
                        &[
                            ("disk", Value::Words(&track.name)),
                            ("latency", Value::Words(&latency)),
                        ],
                    )
                }));
            }
        }
        Kind::Network => {
            for track in &history.interfaces {
                let moved = ring_at(&track.inward).zip(ring_at(&track.outward));
                lines.extend(moved.map(|(into, out)| {
                    let (into, out) = (rate(words, into), rate(words, out));
                    words.say(
                        "interface-moved",
                        &[
                            ("interface", Value::Words(&track.name)),
                            ("in", Value::Words(&into)),
                            ("out", Value::Words(&out)),
                        ],
                    )
                }));
            }
        }
        Kind::Heat => {
            let named = chart.labels.first().map(String::as_str);
            let others = history.heat.iter().filter_map(|track| {
                let name = track.label.as_deref().unwrap_or(&track.sensor);
                let heat = amount(words, "celsius", ring_at(&track.celsius)?);
                (Some(name) != named).then(|| labelled(words, name, &heat))
            });
            lines.extend(others.take(SENSORS));
        }
        Kind::Battery => {
            lines.extend(history.batteries.iter().filter_map(|track| {
                let power = amount(words, "watts", ring_at(&track.ring)?.abs());
                Some(labelled(words, &track.name, &power))
            }));
        }
        Kind::Card => {
            // Each card's memory has a history in the order of the cards
            // whose driver says it, as they are now.
            let totals = watch
                .gauges
                .figures()
                .cards
                .iter()
                .filter_map(|card| card.memory);
            lines.extend(
                history
                    .card_memory
                    .iter()
                    .zip(totals)
                    .filter_map(|(track, memory)| {
                        let used = ring_at(&track.ring)?;
                        let total = memory.total;
                        let used = crate::system::Usage {
                            #[expect(
                                clippy::cast_possible_truncation,
                                clippy::cast_sign_loss,
                                reason = "bytes of a card's memory, read as a whole number"
                            )]
                            used: used as u64,
                            total,
                        };
                        let said = used_of(words, "card-memory", used);
                        Some(labelled(words, &track.name, &said))
                    }),
            );
        }
        Kind::Waiting | Kind::Tasks | Kind::Forks | Kind::Dirty | Kind::Frequency => {}
    }
    lines
}

/// `value` after `label`, in words.
fn labelled(words: &Words, label: &str, value: &str) -> String {
    words.say(
        "series-value",
        &[
            ("label", Value::Words(label)),
            ("value", Value::Words(value)),
        ],
    )
}

/// What is said of each of `said`, a line's or a core's value, each beside
/// that value: as they are, where there are no more than [`MOST`] of them;
/// else the [`MOST`] largest, the largest first, and how many more there
/// are, in words, so that what is said of a reading of a machine of many
/// cores fits beside it.
fn most_of(words: &Words, mut said: Vec<(f64, String)>) -> Vec<String> {
    let more = said.len().saturating_sub(MOST);
    if more > 0 {
        said.sort_by(|(one, _), (other, _)| other.total_cmp(one));
        said.truncate(MOST);
    }
    let mut said: Vec<String> = said.into_iter().map(|(_, said)| said).collect();
    if more > 0 {
        let count = i64::try_from(more).unwrap_or(i64::MAX);
        said.push(words.say("readout-more", &[("count", Value::Number(count))]));
    }
    said
}

/// `said`, `many` to a line, two spaces between each two on a line.
fn packed(said: &[String], many: usize) -> Vec<String> {
    said.chunks(many.max(1))
        .map(|line| line.join("  "))
        .collect()
}

#[cfg(test)]
pub(crate) mod tests;
