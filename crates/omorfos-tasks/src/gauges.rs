//! The model of the system's figures over successive readings: each figure
//! as it is now, and the history of those a graph draws (ADR 137).
//!
//! It knows nothing of files or of the clock: it is handed each reading,
//! and how long it was since the last.

use std::collections::VecDeque;
use std::sync::Arc;
use std::time::Duration;

use crate::parse::Times;
use crate::system::{
    Battery, Card, Compressed, Core, DiskTimes, Fan, Faults, Files, Heat, Load, Parts, Pressure,
    Pressures, System, Traffic, Usage,
};

/// How many readings a history keeps: two minutes of them at one a second,
/// and more of time at a slower pace, of which a graph shows the last two
/// minutes.
pub const HISTORY: usize = 120;

/// The last [`HISTORY`] values of one figure, made once at its full size.
#[derive(Debug, Clone, PartialEq)]
pub struct Ring {
    values: VecDeque<f64>,
}

impl Ring {
    /// No values yet, with room for [`HISTORY`] of them.
    fn new() -> Self {
        Self {
            values: VecDeque::with_capacity(HISTORY),
        }
    }

    /// Takes `value` as the latest, letting go of the oldest once full.
    fn push(&mut self, value: f64) {
        if self.values.len() == HISTORY {
            self.values.pop_front();
        }
        self.values.push_back(value);
    }

    /// Takes `value` as the latest where there is one, and where there is
    /// none, lets go of every value: a history has no gaps.
    fn record(&mut self, value: Option<f64>) {
        match value {
            Some(value) => self.push(value),
            None => self.values.clear(),
        }
    }

    /// Its values, oldest first.
    pub fn values(&self) -> impl ExactSizeIterator<Item = f64> + Clone + '_ {
        self.values.iter().copied()
    }
}

/// How busy the processor was between the last two readings, where one is
/// all of the time.
#[derive(Debug, Clone, PartialEq)]
pub struct Busy {
    /// Every core together.
    pub all: f64,
    /// Each core online at both readings, by its number, in the order of
    /// the last: one taken offline, or back online, has none.
    pub cores: Vec<Core<f64>>,
}

/// The system's figures, as the last reading had them.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Figures {
    /// How busy the processor was since the reading before; absent at the
    /// first.
    pub processor: Option<Busy>,
    /// The load averages.
    pub load: Option<Load>,
    /// The memory in use: what is not available to programs.
    pub memory: Option<Usage>,
    /// The swap in use; absent with no swap at all.
    pub swap: Option<Usage>,
    /// The pressure on the processor, memory and input and output.
    pub pressure: Pressures<Option<Pressure>>,
    /// The bytes each disk read and wrote a second since the reading
    /// before, for each disk at both.
    pub disks: Vec<Traffic<f64>>,
    /// The bytes each interface received and sent a second since the
    /// reading before, for each interface at both.
    pub interfaces: Vec<Traffic<f64>>,
    /// The heat of each sensor.
    pub heat: Vec<Heat>,
    /// Each battery of the machine.
    pub batteries: Vec<Battery>,
    /// Each graphics card whose driver says its load or its memory.
    pub cards: Vec<Card>,
    /// The times a core went from one task to another a second, since the
    /// reading before; absent at the first.
    pub switches: Option<f64>,
    /// The interrupts answered a second, since the reading before.
    pub interrupts: Option<f64>,
    /// The processes and threads started a second, since the reading
    /// before.
    pub forks: Option<f64>,
    /// The tasks running, or ready to run, as read.
    pub running: Option<u64>,
    /// The tasks blocked waiting for input or output, as read.
    pub blocked: Option<u64>,
    /// The bytes read in from swap a second, since the reading before.
    pub swapped_in: Option<f64>,
    /// The bytes written out to swap a second, since the reading before.
    pub swapped_out: Option<f64>,
    /// The faults of a page that had to be read from a disk a second, since
    /// the reading before.
    pub major_faults: Option<f64>,
    /// The programs the kernel has ended for want of memory since the
    /// machine started.
    pub oom_kills: Option<u64>,
    /// Of those, the ones ended since the reading before: a face says so
    /// while it is more than none.
    pub oom_killed: Option<u64>,
    /// What some of memory is in use for, in bytes, as read.
    pub parts: Parts<Option<u64>>,
    /// How busy each disk was since the reading before, and how long what
    /// it completed took, for each disk at both, in the order of their
    /// names.
    pub disk_work: Vec<DiskWork>,
    /// The packets each interface had go wrong a second since the reading
    /// before, for each interface at both, in the order of their names.
    pub faults: Vec<Faults<f64>>,
    /// How long it is since the machine started, as read.
    pub uptime: Option<Duration>,
    /// The files open, as read.
    pub files: Option<Files>,
    /// The speed of each fan, as read.
    pub fans: Vec<Fan>,
    /// How fast each core runs, in hertz, as read.
    pub frequencies: Vec<Core<f64>>,
    /// What each compressed RAM disk holds, as read.
    pub compressed: Vec<Compressed>,
}

/// How busy a disk was between two readings.
#[derive(Debug, Clone, PartialEq)]
pub struct DiskWork {
    /// The disk's name.
    pub name: Arc<str>,
    /// The share of the time it was busy, where one is all of it.
    pub busy: f64,
    /// How long, in seconds, a read or a write it completed took on
    /// average, from being asked for to being done; absent where it
    /// completed none.
    pub latency: Option<f64>,
}

/// The history of the pressure on one thing.
#[derive(Debug, Clone, PartialEq)]
pub struct Stall {
    /// Of the share of the time some task was held up.
    pub some: Ring,
    /// Of the share of the time every task was.
    pub full: Ring,
}

/// The history of a figure of one device.
#[derive(Debug, Clone, PartialEq)]
pub struct Track {
    /// The device's name.
    pub name: Arc<str>,
    /// Its figure's history.
    pub ring: Ring,
}

/// The history of each figure a graph draws, each over the readings at
/// which it has been there without a break: a figure that is absent at a
/// reading has its history let go, and starts it again when it is back. A
/// device that is gone has its history dropped.
///
/// Every ring ends at the newest reading, so rings of different lengths
/// line up from their newest ends, as does when each reading was taken
/// ([`History::ago`]): the value `back` places before the newest end of
/// any ring is of the reading taken `ago(back)` before the newest.
#[derive(Debug, Clone, PartialEq)]
pub struct History {
    /// When each of the last [`HISTORY`] readings was taken, oldest first,
    /// as the time since the first reading: kept at every reading, as
    /// nothing is ever absent of it.
    taken: VecDeque<Duration>,
    /// Of how busy the processor was, all of it together.
    pub processor: Ring,
    /// Of how busy each core was, by its number.
    pub cores: Vec<Core<Ring>>,
    /// Of the bytes of memory in use.
    pub memory: Ring,
    /// Of the bytes of swap in use.
    pub swap: Ring,
    /// Of the pressure on each thing.
    pub pressure: Pressures<Stall>,
    /// Of the bytes each disk read and wrote a second.
    pub disks: Vec<Traffic<Ring>>,
    /// Of the bytes each interface received and sent a second.
    pub interfaces: Vec<Traffic<Ring>>,
    /// Of the heat of each sensor, by the device it is on and its label,
    /// in the order of the figures.
    pub heat: Vec<Heat<Ring>>,
    /// Of the watts going into each battery, or out of it below zero.
    pub batteries: Vec<Track>,
    /// Of the charge of each battery, where one is full.
    pub battery_charge: Vec<Track>,
    /// Of the share of the time each graphics card was busy.
    pub cards: Vec<Track>,
    /// Of the bytes of its own memory each graphics card has in use.
    pub card_memory: Vec<Track>,
    /// Of the processes and threads started a second.
    pub forks: Ring,
    /// Of the tasks running, or ready to run.
    pub running: Ring,
    /// Of the tasks blocked waiting for input or output.
    pub blocked: Ring,
    /// Of the bytes read in from swap a second.
    pub swapped_in: Ring,
    /// Of the bytes written out to swap a second.
    pub swapped_out: Ring,
    /// Of the faults of a page that had to be read from a disk a second.
    pub major_faults: Ring,
    /// Of the bytes of memory in use for each of what is said of it.
    pub parts: Parts<Ring>,
    /// Of the share of the time each disk was busy.
    pub disk_busy: Vec<Track>,
    /// Of how long, in seconds, what each disk completed took on average:
    /// let go at a reading at which it completed nothing.
    pub disk_latency: Vec<Track>,
    /// Of how fast each core ran, in hertz, by its number.
    pub frequencies: Vec<Core<Ring>>,
    /// Of how fast each graphics card ran, in hertz.
    pub card_frequency: Vec<Track>,
}

impl Default for History {
    fn default() -> Self {
        let stall = || Stall {
            some: Ring::new(),
            full: Ring::new(),
        };
        Self {
            taken: VecDeque::with_capacity(HISTORY),
            processor: Ring::new(),
            cores: Vec::new(),
            memory: Ring::new(),
            swap: Ring::new(),
            pressure: Pressures {
                processor: stall(),
                memory: stall(),
                io: stall(),
            },
            disks: Vec::new(),
            interfaces: Vec::new(),
            heat: Vec::new(),
            batteries: Vec::new(),
            battery_charge: Vec::new(),
            cards: Vec::new(),
            card_memory: Vec::new(),
            forks: Ring::new(),
            running: Ring::new(),
            blocked: Ring::new(),
            swapped_in: Ring::new(),
            swapped_out: Ring::new(),
            major_faults: Ring::new(),
            parts: Parts {
                cached: Ring::new(),
                buffers: Ring::new(),
                dirty: Ring::new(),
                writeback: Ring::new(),
                shared: Ring::new(),
                reclaimable: Ring::new(),
            },
            disk_busy: Vec::new(),
            disk_latency: Vec::new(),
            frequencies: Vec::new(),
            card_frequency: Vec::new(),
        }
    }
}

impl Traffic<Ring> {
    /// Whether anything went either way through the device at a reading
    /// its history holds: one that has moved nothing in that time, as an
    /// interface that is down, has nothing to show.
    #[must_use]
    pub fn moved(&self) -> bool {
        self.inward
            .values()
            .chain(self.outward.values())
            .any(|value| value > 0.0)
    }
}

/// The model of the system's figures: the last reading's, and their
/// history.
#[derive(Debug)]
pub struct Gauges {
    /// The bytes of a page of memory, as the kernel counts what is paged.
    page_size: u64,
    /// The last reading, for what it counts so far.
    last: System,
    figures: Figures,
    history: History,
    /// The time since the first reading, as the time between readings has
    /// been given.
    clock: Duration,
}

impl Gauges {
    /// No figures yet, and no history, of a machine whose pages of memory
    /// are of `page_size` bytes.
    #[must_use]
    pub fn new(page_size: u64) -> Self {
        Self {
            page_size,
            last: System::default(),
            figures: Figures::default(),
            history: History::default(),
            clock: Duration::ZERO,
        }
    }

    /// Takes `reading`, made `elapsed` after the last: what it counts is
    /// compared with what the last counted, over that time, and each figure
    /// a graph draws added to its history.
    pub fn take(&mut self, mut reading: System, elapsed: Duration) {
        let seconds = elapsed.as_secs_f64();
        let last = &self.last;
        let figures = &mut self.figures;
        // The cores' figures are made where the last were, so that once the
        // processor is busy at every reading none are made anew.
        let mut cores = figures
            .processor
            .take()
            .map(|busy| busy.cores)
            .unwrap_or_default();
        cores.clear();
        figures.processor =
            last.processor
                .as_ref()
                .zip(reading.processor.as_ref())
                .map(|(before, now)| {
                    // Each core by its number: one taken offline leaves no
                    // place among the rest to shift them.
                    cores.extend(now.cores.iter().filter_map(|now| {
                        let before = before.cores.iter().find(|core| core.number == now.number)?;
                        Some(Core {
                            number: now.number,
                            value: busy(before.value, now.value),
                        })
                    }));
                    Busy {
                        all: busy(before.all, now.all),
                        cores,
                    }
                });
        figures.load = reading.load;
        let memory = reading.memory;
        figures.memory = memory
            .total
            .zip(memory.available)
            .map(|(total, available)| Usage {
                used: total.saturating_sub(available),
                total,
            });
        figures.swap = memory
            .swap_total
            .zip(memory.swap_free)
            .filter(|&(total, _)| total > 0)
            .map(|(total, free)| Usage {
                used: total.saturating_sub(free),
                total,
            });
        figures.pressure = reading.pressure;
        rates(&last.disks, &reading.disks, seconds, &mut figures.disks);
        rates(
            &last.interfaces,
            &reading.interfaces,
            seconds,
            &mut figures.interfaces,
        );
        figures.heat = std::mem::take(&mut reading.heat);
        figures.batteries = std::mem::take(&mut reading.batteries);
        figures.cards = std::mem::take(&mut reading.cards);
        let (before, now) = (&last.activity, &reading.activity);
        figures.switches = rate(before.switches, now.switches, seconds);
        figures.interrupts = rate(before.interrupts, now.interrupts, seconds);
        figures.forks = rate(before.forks, now.forks, seconds);
        figures.running = now.running;
        figures.blocked = now.blocked;
        let (before, now) = (&last.paging, &reading.paging);
        let page_size = float(self.page_size);
        let bytes = |pages: Option<f64>| pages.map(|pages| pages * page_size);
        figures.swapped_in = bytes(rate(before.swapped_in, now.swapped_in, seconds));
        figures.swapped_out = bytes(rate(before.swapped_out, now.swapped_out, seconds));
        figures.major_faults = rate(before.major_faults, now.major_faults, seconds);
        figures.oom_kills = now.oom_kills;
        figures.oom_killed = before
            .oom_kills
            .zip(now.oom_kills)
            .map(|(before, now)| now.saturating_sub(before));
        figures.parts = memory.parts;
        work(
            &last.disk_times,
            &reading.disk_times,
            seconds,
            &mut figures.disk_work,
        );
        faults(&last.faults, &reading.faults, seconds, &mut figures.faults);
        figures.uptime = reading.uptime;
        figures.files = reading.files;
        figures.fans = std::mem::take(&mut reading.fans);
        figures.frequencies = std::mem::take(&mut reading.frequencies);
        figures.compressed = std::mem::take(&mut reading.compressed);
        // The first reading's time is counted too, from whenever before it:
        // what is kept is only ever told apart from another.
        self.clock = self.clock.saturating_add(elapsed);
        self.history.record(&self.figures, self.clock);
        self.last = reading;
    }

    /// The figures, as the last reading had them.
    #[must_use]
    pub fn figures(&self) -> &Figures {
        &self.figures
    }

    /// The history of each figure a graph draws.
    #[must_use]
    pub fn history(&self) -> &History {
        &self.history
    }
}

impl History {
    /// How long before the newest reading the one `back` readings before it
    /// was taken: none for the newest itself, and `None` for one no longer
    /// kept, or never taken. Every ring lines up with it from its newest
    /// end, as [`History`] says.
    #[must_use]
    pub fn ago(&self, back: usize) -> Option<Duration> {
        let newest = self.taken.back()?;
        let then = self.taken.iter().rev().nth(back)?;
        Some(newest.saturating_sub(*then))
    }

    /// Adds each figure of `figures` that a graph draws to its history, and
    /// when they were taken, `when`.
    fn record(&mut self, figures: &Figures, when: Duration) {
        if self.taken.len() == HISTORY {
            self.taken.pop_front();
        }
        self.taken.push_back(when);
        let busy = figures.processor.as_ref();
        self.processor.record(busy.map(|busy| busy.all));
        follow_cores(&mut self.cores, busy.map_or(&[][..], |busy| &busy.cores));
        self.memory.record(figures.memory.map(bytes));
        self.swap.record(figures.swap.map(bytes));
        for (stall, pressure) in [
            (&mut self.pressure.processor, figures.pressure.processor),
            (&mut self.pressure.memory, figures.pressure.memory),
            (&mut self.pressure.io, figures.pressure.io),
        ] {
            stall.some.record(pressure.map(|pressure| pressure.some));
            stall
                .full
                .record(pressure.and_then(|pressure| pressure.full));
        }
        follow_traffic(&mut self.disks, &figures.disks);
        follow_traffic(&mut self.interfaces, &figures.interfaces);
        arrange(
            &mut self.heat,
            figures.heat.iter(),
            |track, heat| track.sensor == heat.sensor && track.label == heat.label,
            |heat| Heat {
                sensor: Arc::clone(&heat.sensor),
                label: heat.label.clone(),
                celsius: Ring::new(),
            },
        );
        for (track, heat) in self.heat.iter_mut().zip(&figures.heat) {
            track.celsius.push(heat.celsius);
        }
        follow(
            &mut self.batteries,
            figures
                .batteries
                .iter()
                .filter_map(|battery| battery.rate.map(|rate| (&battery.name, rate))),
        );
        follow(
            &mut self.battery_charge,
            figures
                .batteries
                .iter()
                .filter_map(|battery| battery.charge.map(|charge| (&battery.name, charge))),
        );
        follow(
            &mut self.cards,
            figures
                .cards
                .iter()
                .filter_map(|card| card.busy.map(|busy| (&card.name, busy))),
        );
        follow(
            &mut self.card_memory,
            figures
                .cards
                .iter()
                .filter_map(|card| card.memory.map(|memory| (&card.name, bytes(memory)))),
        );
        follow(
            &mut self.card_frequency,
            figures
                .cards
                .iter()
                .filter_map(|card| card.frequency.map(|frequency| (&card.name, frequency))),
        );
        follow_cores(&mut self.frequencies, &figures.frequencies);
        self.record_work(figures);
    }

    /// Adds to their history the figures of `figures` of what the kernel,
    /// memory and the disks do.
    fn record_work(&mut self, figures: &Figures) {
        self.forks.record(figures.forks);
        self.running.record(figures.running.map(float));
        self.blocked.record(figures.blocked.map(float));
        self.swapped_in.record(figures.swapped_in);
        self.swapped_out.record(figures.swapped_out);
        self.major_faults.record(figures.major_faults);
        let (rings, parts) = (&mut self.parts, figures.parts);
        for (ring, part) in [
            (&mut rings.cached, parts.cached),
            (&mut rings.buffers, parts.buffers),
            (&mut rings.dirty, parts.dirty),
            (&mut rings.writeback, parts.writeback),
            (&mut rings.shared, parts.shared),
            (&mut rings.reclaimable, parts.reclaimable),
        ] {
            ring.record(part.map(float));
        }
        let disks = &figures.disk_work;
        follow(
            &mut self.disk_busy,
            disks.iter().map(|disk| (&disk.name, disk.busy)),
        );
        follow(
            &mut self.disk_latency,
            disks
                .iter()
                .filter_map(|disk| disk.latency.map(|latency| (&disk.name, latency))),
        );
    }
}

/// Adds the figure of each of `cores` to the history of that core, by its
/// number, in `tracks`.
fn follow_cores(tracks: &mut Vec<Core<Ring>>, cores: &[Core<f64>]) {
    arrange(
        tracks,
        cores.iter(),
        |track, core| track.number == core.number,
        |core| Core {
            number: core.number,
            value: Ring::new(),
        },
    );
    for (track, core) in tracks.iter_mut().zip(cores) {
        track.value.push(core.value);
    }
}

/// Adds the figure of each of `devices` to the history of that device in
/// `tracks`.
fn follow<'a>(tracks: &mut Vec<Track>, devices: impl Iterator<Item = (&'a Arc<str>, f64)> + Clone) {
    arrange(
        tracks,
        devices.clone().map(|(name, _)| name),
        |track, name| track.name == *name,
        |name| Track {
            name: Arc::clone(name),
            ring: Ring::new(),
        },
    );
    for (track, (_, value)) in tracks.iter_mut().zip(devices) {
        track.ring.push(value);
    }
}

/// Adds what went each way through each of `devices` to the history of
/// that device in `tracks`.
fn follow_traffic(tracks: &mut Vec<Traffic<Ring>>, devices: &[Traffic<f64>]) {
    arrange(
        tracks,
        devices.iter(),
        |track, device| track.name == device.name,
        |device| Traffic {
            name: Arc::clone(&device.name),
            inward: Ring::new(),
            outward: Ring::new(),
        },
    );
    for (track, device) in tracks.iter_mut().zip(devices) {
        track.inward.push(device.inward);
        track.outward.push(device.outward);
    }
}

/// Has `tracks` hold one for each of `wanted`, a device by its name, a
/// core by its number or a sensor by its device and label, in their order,
/// a track being one wanted where it is the `same`: one that is no longer
/// among them is dropped, and one is made for one new among them, which is
/// all that allocates. Where two are the same, as two sensors of one name
/// and label, each keeps the history it had, in order, and one gone takes
/// the last's with it.
fn arrange<'a, W: 'a, T>(
    tracks: &mut Vec<T>,
    wanted: impl Iterator<Item = &'a W> + Clone,
    same: impl Fn(&T, &W) -> bool,
    make: impl Fn(&W) -> T,
) {
    tracks.retain(|track| wanted.clone().any(|wanted| same(track, wanted)));
    let count = wanted.clone().count();
    for (at, wanted) in wanted.enumerate() {
        match tracks.iter().skip(at).position(|track| same(track, wanted)) {
            Some(0) => {}
            Some(further) => tracks.swap(at, at + further),
            None => tracks.insert(at, make(wanted)),
        }
    }
    tracks.truncate(count);
}

/// The share of the ticks between `before` and `now` that were busy, or 0
/// where none passed, or the ticks went back.
fn busy(before: Times, now: Times) -> f64 {
    let busy = now.busy.saturating_sub(before.busy);
    let all = busy.saturating_add(now.idle.saturating_sub(before.idle));
    #[expect(
        clippy::cast_precision_loss,
        reason = "the ticks between two readings are far fewer than a float holds exactly"
    )]
    let (busy, all) = (busy as f64, all as f64);
    if all > 0.0 { busy / all } else { 0.0 }
}

/// Into `rates`, the bytes a second each of `now` moved each way since
/// `before`, over `seconds`, for each device at both; 0 where no time
/// passed or a count went back, as when a device was taken out and put
/// back.
fn rates(
    before: &[Traffic<u64>],
    now: &[Traffic<u64>],
    seconds: f64,
    rates: &mut Vec<Traffic<f64>>,
) {
    rates.clear();
    rates.extend(now.iter().filter_map(|device| {
        let before = before.iter().find(|before| before.name == device.name)?;
        Some(Traffic {
            name: Arc::clone(&device.name),
            inward: per_second(device.inward.saturating_sub(before.inward), seconds),
            outward: per_second(device.outward.saturating_sub(before.outward), seconds),
        })
    }));
}

/// Into `work`, how busy each disk of `now` was since `before`, over
/// `seconds`, and how long what it completed took, for each disk at both: not
/// busy where no time passed, and busy all of the time at most, as its
/// count and the clock are not read at the same instant; and nothing done
/// where a count went back.
fn work(before: &[DiskTimes], now: &[DiskTimes], seconds: f64, work: &mut Vec<DiskWork>) {
    work.clear();
    work.extend(now.iter().filter_map(|disk| {
        let before = before.iter().find(|before| before.name == disk.name)?;
        let busy = per_second(disk.busy.saturating_sub(before.busy), seconds) / 1e3;
        let completed = disk.completed.saturating_sub(before.completed);
        let waited = float(disk.waited.saturating_sub(before.waited));
        Some(DiskWork {
            name: Arc::clone(&disk.name),
            busy: busy.min(1.0),
            latency: (completed > 0).then(|| waited / float(completed) / 1e3),
        })
    }));
}

/// Into `rates`, the packets a second each interface of `now` had go wrong
/// each way since `before`, over `seconds`, for each interface at both; 0
/// where no time passed or a count went back.
fn faults(before: &[Faults<u64>], now: &[Faults<u64>], seconds: f64, rates: &mut Vec<Faults<f64>>) {
    rates.clear();
    rates.extend(now.iter().filter_map(|interface| {
        let before = before.iter().find(|before| before.name == interface.name)?;
        let rate = |now: u64, before: u64| per_second(now.saturating_sub(before), seconds);
        Some(Faults {
            name: Arc::clone(&interface.name),
            inward_errors: rate(interface.inward_errors, before.inward_errors),
            outward_errors: rate(interface.outward_errors, before.outward_errors),
            inward_drops: rate(interface.inward_drops, before.inward_drops),
            outward_drops: rate(interface.outward_drops, before.outward_drops),
        })
    }));
}

/// What a count went up a second from `before` to `now`, over `seconds`:
/// absent where either reading did not say it, and 0 where no time passed
/// or it went back.
fn rate(before: Option<u64>, now: Option<u64>, seconds: f64) -> Option<f64> {
    before
        .zip(now)
        .map(|(before, now)| per_second(now.saturating_sub(before), seconds))
}

/// `count` over `seconds`, or 0 where no time passed.
fn per_second(count: u64, seconds: f64) -> f64 {
    let count = float(count);
    if seconds > 0.0 { count / seconds } else { 0.0 }
}

/// The bytes of `usage` in use, as a history holds them.
fn bytes(usage: Usage) -> f64 {
    float(usage.used)
}

/// A count, or bytes, as a float.
fn float(count: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "what is counted between two readings, the tasks running and a machine's bytes \
                  of memory are far fewer than a float holds exactly, 8 PiB"
    )]
    let count = count as f64;
    count
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{Processor, Times};
    use crate::system::{Activity, Compressed, Core, Fan, Memory, Paging, Status};

    fn values(ring: &Ring) -> Vec<f64> {
        ring.values().collect()
    }

    fn times(busy: u64, idle: u64) -> Times {
        Times { busy, idle }
    }

    /// A reading of a processor alone, of `all` its cores and of each,
    /// numbered from 0.
    fn processor(all: Times, cores: Vec<Times>) -> System {
        numbered(all, (0..).zip(cores).collect())
    }

    /// A reading of a processor alone, of `all` its cores and of each of
    /// those numbered.
    fn numbered(all: Times, cores: Vec<(u32, Times)>) -> System {
        System {
            processor: Some(Processor {
                all,
                cores: cores
                    .into_iter()
                    .map(|(number, value)| Core { number, value })
                    .collect(),
                booted: None,
            }),
            ..System::default()
        }
    }

    /// How busy each core was, by its number.
    fn shares(gauges: &Gauges) -> Option<Vec<(u32, f64)>> {
        gauges.figures().processor.as_ref().map(|busy| {
            busy.cores
                .iter()
                .map(|core| (core.number, core.value))
                .collect()
        })
    }

    /// The history of each core, by its number.
    fn core_rings(gauges: &Gauges) -> Vec<(u32, Vec<f64>)> {
        gauges
            .history()
            .cores
            .iter()
            .map(|core| (core.number, values(&core.value)))
            .collect()
    }

    fn traffic(name: &str, inward: u64, outward: u64) -> Traffic<u64> {
        Traffic {
            name: Arc::from(name),
            inward,
            outward,
        }
    }

    fn rates(gauges: &[Traffic<f64>]) -> Vec<(&str, f64, f64)> {
        gauges
            .iter()
            .map(|device| (&*device.name, device.inward, device.outward))
            .collect()
    }

    fn histories(tracks: &[Traffic<Ring>]) -> Vec<(&str, Vec<f64>, Vec<f64>)> {
        tracks
            .iter()
            .map(|track| (&*track.name, values(&track.inward), values(&track.outward)))
            .collect()
    }

    fn tracks(tracks: &[Track]) -> Vec<(&str, Vec<f64>)> {
        tracks
            .iter()
            .map(|track| (&*track.name, values(&track.ring)))
            .collect()
    }

    const SECOND: Duration = Duration::from_secs(1);

    /// Gauges of a machine of pages of 4 KiB.
    fn new_gauges() -> Gauges {
        Gauges::new(4096)
    }

    /// A reading of what the kernel has done alone.
    fn working(switches: u64, interrupts: u64, forks: u64, running: u64, blocked: u64) -> System {
        System {
            activity: Activity {
                switches: Some(switches),
                interrupts: Some(interrupts),
                forks: Some(forks),
                running: Some(running),
                blocked: Some(blocked),
            },
            ..System::default()
        }
    }

    #[test]
    fn the_kernels_work_is_counted_a_second_and_the_tasks_running_and_blocked_are_as_read() {
        let mut gauges = new_gauges();
        let said = |gauges: &Gauges| {
            let figures = gauges.figures();
            (
                figures.switches,
                figures.interrupts,
                figures.forks,
                figures.running,
                figures.blocked,
            )
        };
        gauges.take(working(100, 1000, 10, 2, 1), SECOND);
        assert_eq!(
            said(&gauges),
            (None, None, None, Some(2), Some(1)),
            "nothing to count from yet"
        );
        gauges.take(working(300, 1500, 14, 5, 0), Duration::from_secs(2));
        assert_eq!(
            said(&gauges),
            (Some(100.0), Some(250.0), Some(2.0), Some(5), Some(0))
        );
        gauges.take(working(200, 1600, 20, 5, 0), Duration::ZERO);
        assert_eq!(
            said(&gauges),
            (Some(0.0), Some(0.0), Some(0.0), Some(5), Some(0)),
            "a count gone back, or no time passed, is nothing done"
        );
        let history = gauges.history();
        assert_eq!(values(&history.forks), [2.0, 0.0]);
        assert_eq!(values(&history.running), [2.0, 5.0, 5.0]);
        assert_eq!(values(&history.blocked), [1.0, 0.0, 0.0]);
        gauges.take(System::default(), SECOND);
        assert_eq!(said(&gauges), (None, None, None, None, None));
        let history = gauges.history();
        assert_eq!(
            [&history.forks, &history.running, &history.blocked].map(|ring| ring.values().len()),
            [0; 3]
        );
    }

    /// A reading of what has been paged alone.
    fn paged(swapped_in: u64, swapped_out: u64, major_faults: u64, oom_kills: u64) -> System {
        System {
            paging: Paging {
                swapped_in: Some(swapped_in),
                swapped_out: Some(swapped_out),
                major_faults: Some(major_faults),
                oom_kills: Some(oom_kills),
            },
            ..System::default()
        }
    }

    #[test]
    fn swap_goes_in_and_out_in_bytes_a_second_and_programs_ended_for_memory_are_counted() {
        let mut gauges = new_gauges();
        let said = |gauges: &Gauges| {
            let figures = gauges.figures();
            (
                figures.swapped_in,
                figures.swapped_out,
                figures.major_faults,
                figures.oom_kills,
                figures.oom_killed,
            )
        };
        gauges.take(paged(10, 20, 100, 0), SECOND);
        assert_eq!(said(&gauges), (None, None, None, Some(0), None));
        gauges.take(paged(12, 25, 160, 2), Duration::from_secs(2));
        assert_eq!(
            said(&gauges),
            (Some(4096.0), Some(10_240.0), Some(30.0), Some(2), Some(2))
        );
        gauges.take(paged(12, 25, 160, 2), SECOND);
        assert_eq!(
            said(&gauges),
            (Some(0.0), Some(0.0), Some(0.0), Some(2), Some(0))
        );
        let history = gauges.history();
        assert_eq!(values(&history.swapped_in), [4096.0, 0.0]);
        assert_eq!(values(&history.swapped_out), [10_240.0, 0.0]);
        assert_eq!(values(&history.major_faults), [30.0, 0.0]);
    }

    #[test]
    fn what_memory_is_used_for_is_as_read_and_each_part_has_a_history() {
        let mut gauges = new_gauges();
        let parts = |cached| Parts {
            cached: Some(cached),
            dirty: Some(4),
            ..Parts::default()
        };
        let reading = |cached| System {
            memory: Memory {
                parts: parts(cached),
                ..Memory::default()
            },
            ..System::default()
        };
        gauges.take(reading(100), SECOND);
        gauges.take(reading(200), SECOND);
        assert_eq!(gauges.figures().parts, parts(200));
        let rings = &gauges.history().parts;
        let held = [
            &rings.cached,
            &rings.buffers,
            &rings.dirty,
            &rings.writeback,
            &rings.shared,
            &rings.reclaimable,
        ]
        .map(values);
        assert_eq!(
            held,
            [
                vec![100.0, 200.0],
                vec![],
                vec![4.0, 4.0],
                vec![],
                vec![],
                vec![]
            ]
        );
    }

    fn timed(name: &str, completed: u64, busy: u64, waited: u64) -> DiskTimes {
        DiskTimes {
            name: Arc::from(name),
            completed,
            busy,
            waited,
        }
    }

    fn worked(gauges: &Gauges) -> Vec<(&str, f64, Option<f64>)> {
        gauges
            .figures()
            .disk_work
            .iter()
            .map(|disk| (&*disk.name, disk.busy, disk.latency))
            .collect()
    }

    #[test]
    fn a_disk_is_as_busy_as_its_time_busy_of_the_time_passed_and_takes_its_wait_over_each_done() {
        let mut gauges = new_gauges();
        let reading = |disk_times| System {
            disk_times,
            ..System::default()
        };
        gauges.take(
            reading(vec![timed("sda", 100, 1000, 2000), timed("sdb", 5, 0, 0)]),
            SECOND,
        );
        assert_eq!(worked(&gauges), [], "nothing to count from yet");
        gauges.take(
            reading(vec![
                timed("sda", 150, 1500, 2500),
                timed("sdb", 5, 0, 0),
                timed("sdc", 1, 1, 1),
            ]),
            SECOND,
        );
        assert_eq!(
            worked(&gauges),
            [("sda", 0.5, Some(0.01)), ("sdb", 0.0, None)],
            "a disk that did nothing took no time over it"
        );
        gauges.take(
            reading(vec![timed("sda", 200, 3500, 2500), timed("sdb", 4, 0, 0)]),
            SECOND,
        );
        assert_eq!(
            worked(&gauges),
            [("sda", 1.0, Some(0.0)), ("sdb", 0.0, None)],
            "busy at most all of the time; a count gone back is nothing done"
        );
        gauges.take(
            reading(vec![timed("sda", 300, 4500, 3500), timed("sdb", 4, 0, 0)]),
            Duration::ZERO,
        );
        assert_eq!(
            worked(&gauges),
            [("sda", 0.0, Some(0.01)), ("sdb", 0.0, None)],
            "no time passed is not busy, not a division by nothing"
        );
        let history = gauges.history();
        assert_eq!(
            tracks(&history.disk_busy),
            [("sda", vec![0.5, 1.0, 0.0]), ("sdb", vec![0.0, 0.0, 0.0])]
        );
        assert_eq!(
            tracks(&history.disk_latency),
            [("sda", vec![0.01, 0.0, 0.01])]
        );
    }

    #[test]
    fn an_interfaces_errors_and_drops_are_counted_a_second() {
        let mut gauges = new_gauges();
        let faulted = |name: &str, counts: [u64; 4]| Faults {
            name: Arc::from(name),
            inward_errors: counts[0],
            outward_errors: counts[1],
            inward_drops: counts[2],
            outward_drops: counts[3],
        };
        let reading = |faults| System {
            faults,
            ..System::default()
        };
        gauges.take(reading(vec![faulted("wlan0", [10, 20, 30, 40])]), SECOND);
        assert_eq!(gauges.figures().faults, [], "nothing to count from yet");
        gauges.take(
            reading(vec![
                faulted("eth0", [1, 1, 1, 1]),
                faulted("wlan0", [14, 22, 36, 48]),
            ]),
            Duration::from_secs(2),
        );
        assert_eq!(
            gauges.figures().faults,
            [Faults {
                name: Arc::from("wlan0"),
                inward_errors: 2.0,
                outward_errors: 1.0,
                inward_drops: 3.0,
                outward_drops: 4.0,
            }]
        );
        gauges.take(
            reading(vec![faulted("wlan0", [0, 22, 36, 48])]),
            Duration::ZERO,
        );
        assert_eq!(
            gauges.figures().faults[0],
            Faults {
                name: Arc::from("wlan0"),
                inward_errors: 0.0,
                outward_errors: 0.0,
                inward_drops: 0.0,
                outward_drops: 0.0,
            },
            "a count gone back, or no time passed, is nothing gone wrong"
        );
    }

    #[test]
    fn each_cores_frequency_and_each_cards_has_a_history_while_it_is_said() {
        let mut gauges = new_gauges();
        let reading = |second: Option<f64>, frequency: Option<f64>| System {
            frequencies: [(0, Some(1e9)), (1, second)]
                .into_iter()
                .filter_map(|(number, value)| value.map(|value| Core { number, value }))
                .collect(),
            cards: vec![Card {
                frequency,
                ..card("card0", None)
            }],
            ..System::default()
        };
        gauges.take(reading(Some(2e9), Some(3e8)), SECOND);
        gauges.take(reading(Some(2.5e9), Some(1.1e9)), SECOND);
        assert_eq!(
            gauges.figures().frequencies,
            [
                Core {
                    number: 0,
                    value: 1e9
                },
                Core {
                    number: 1,
                    value: 2.5e9
                }
            ]
        );
        let rings = |gauges: &Gauges| -> Vec<(u32, Vec<f64>)> {
            gauges
                .history()
                .frequencies
                .iter()
                .map(|core| (core.number, values(&core.value)))
                .collect()
        };
        assert_eq!(rings(&gauges), [(0, vec![1e9, 1e9]), (1, vec![2e9, 2.5e9])]);
        assert_eq!(
            tracks(&gauges.history().card_frequency),
            [("card0", vec![3e8, 1.1e9])]
        );
        gauges.take(reading(None, None), SECOND);
        assert_eq!(rings(&gauges), [(0, vec![1e9, 1e9, 1e9])]);
        assert_eq!(tracks(&gauges.history().card_frequency), []);
    }

    #[test]
    fn fans_and_compressed_memory_are_as_read() {
        let mut gauges = new_gauges();
        let fans = vec![Fan {
            sensor: Arc::from("thinkpad"),
            label: None,
            rpm: 2900,
        }];
        let compressed = vec![Compressed {
            name: Arc::from("zram0"),
            original: 4096,
            compressed: 1024,
        }];
        gauges.take(
            System {
                fans: fans.clone(),
                compressed: compressed.clone(),
                ..System::default()
            },
            SECOND,
        );
        assert_eq!(
            (&gauges.figures().fans, &gauges.figures().compressed),
            (&fans, &compressed)
        );
    }

    #[test]
    fn the_time_since_start_and_the_files_open_are_as_read() {
        let mut gauges = new_gauges();
        let files = Files {
            open: 10,
            most: 100,
        };
        gauges.take(
            System {
                uptime: Some(Duration::from_secs(90)),
                files: Some(files),
                ..System::default()
            },
            SECOND,
        );
        assert_eq!(
            (gauges.figures().uptime, gauges.figures().files),
            (Some(Duration::from_secs(90)), Some(files))
        );
    }

    #[test]
    fn a_ring_keeps_the_last_two_minutes_of_readings_oldest_first() {
        let mut ring = Ring::new();
        assert_eq!(values(&ring), [0.0; 0]);
        for value in 0..HISTORY + 5 {
            #[expect(clippy::cast_precision_loss, reason = "a few hundred")]
            ring.push(value as f64);
        }
        let kept = values(&ring);
        assert_eq!(kept.len(), 120);
        assert_eq!((kept[0], kept[119]), (5.0, 124.0));
    }

    #[test]
    fn how_long_before_the_newest_each_reading_was_taken_is_kept_for_the_last_two_minutes() {
        let mut gauges = new_gauges();
        assert_eq!(gauges.history().ago(0), None, "nothing taken yet");
        for elapsed in [5_000, 1_000, 2_000, 500] {
            gauges.take(System::default(), Duration::from_millis(elapsed));
        }
        let ago: Vec<_> = (0..5).map(|back| gauges.history().ago(back)).collect();
        assert_eq!(
            ago,
            [
                Some(Duration::ZERO),
                Some(Duration::from_millis(500)),
                Some(Duration::from_millis(2_500)),
                Some(Duration::from_millis(3_500)),
                None
            ]
        );
        assert_eq!(gauges.history().ago(usize::MAX), None);
        for _ in 0..HISTORY {
            gauges.take(System::default(), SECOND);
        }
        let last = HISTORY - 1;
        assert_eq!(
            gauges.history().ago(last),
            Some(Duration::from_secs(u64::try_from(last).unwrap()))
        );
        assert_eq!(gauges.history().ago(HISTORY), None, "let go of");
    }

    #[test]
    fn the_rings_and_when_their_readings_were_taken_line_up_from_the_newest() {
        let mut gauges = new_gauges();
        gauges.take(memory(1000, 900, 0, 0), SECOND);
        gauges.take(System::default(), Duration::from_secs(2));
        gauges.take(memory(1000, 800, 0, 0), Duration::from_secs(3));
        gauges.take(memory(1000, 700, 0, 0), Duration::from_secs(4));
        let history = gauges.history();
        let ring = values(&history.memory);
        let when: Vec<_> = (0..ring.len())
            .map(|at| history.ago(ring.len() - 1 - at))
            .collect();
        assert_eq!(ring, [200.0, 300.0]);
        assert_eq!(when, [Some(Duration::from_secs(4)), Some(Duration::ZERO)]);
    }

    #[test]
    fn the_processor_is_as_busy_as_its_busy_ticks_are_of_all_those_since_the_last_reading() {
        let mut gauges = new_gauges();
        gauges.take(
            processor(times(100, 100), vec![times(50, 50), times(50, 50)]),
            SECOND,
        );
        assert_eq!(
            gauges.figures().processor,
            None,
            "nothing to compare with yet"
        );
        assert_eq!(values(&gauges.history().processor), [0.0; 0]);
        gauges.take(
            processor(times(175, 125), vec![times(100, 50), times(75, 75)]),
            SECOND,
        );
        assert_eq!(
            gauges.figures().processor.as_ref().map(|busy| busy.all),
            Some(0.75)
        );
        assert_eq!(shares(&gauges), Some(vec![(0, 1.0), (1, 0.5)]));
        assert_eq!(values(&gauges.history().processor), [0.75]);
        assert_eq!(core_rings(&gauges), [(0, vec![1.0]), (1, vec![0.5])]);
    }

    #[test]
    fn a_processor_whose_ticks_did_not_move_or_went_back_is_not_busy() {
        let mut gauges = new_gauges();
        let still = || processor(times(100, 100), vec![times(50, 50)]);
        gauges.take(still(), SECOND);
        gauges.take(still(), SECOND);
        assert_eq!(
            gauges.figures().processor.as_ref().map(|busy| busy.all),
            Some(0.0)
        );
        assert_eq!(shares(&gauges), Some(vec![(0, 0.0)]));
        gauges.take(processor(times(10, 300), vec![times(5, 150)]), SECOND);
        assert_eq!(
            gauges.figures().processor.as_ref().map(|busy| busy.all),
            Some(0.0)
        );
    }

    #[test]
    fn a_core_taken_offline_loses_its_history_and_the_others_keep_their_numbers_and_theirs() {
        let mut gauges = new_gauges();
        let all = times(0, 0);
        gauges.take(processor(all, vec![times(0, 0); 4]), SECOND);
        gauges.take(
            processor(
                all,
                vec![times(10, 10), times(20, 0), times(0, 20), times(5, 15)],
            ),
            SECOND,
        );
        gauges.take(
            numbered(
                all,
                vec![(0, times(20, 20)), (1, times(40, 0)), (3, times(10, 30))],
            ),
            SECOND,
        );
        assert_eq!(shares(&gauges), Some(vec![(0, 0.5), (1, 1.0), (3, 0.25)]));
        assert_eq!(
            core_rings(&gauges),
            [
                (0, vec![0.5, 0.5]),
                (1, vec![1.0, 1.0]),
                (3, vec![0.25, 0.25])
            ]
        );
        gauges.take(
            processor(
                all,
                vec![times(30, 30), times(60, 0), times(0, 40), times(15, 45)],
            ),
            SECOND,
        );
        assert_eq!(
            shares(&gauges),
            Some(vec![(0, 0.5), (1, 1.0), (3, 0.25)]),
            "a core back online has nothing to compare with yet"
        );
        gauges.take(
            processor(
                all,
                vec![times(40, 40), times(80, 0), times(10, 50), times(20, 60)],
            ),
            SECOND,
        );
        assert_eq!(
            core_rings(&gauges),
            [
                (0, vec![0.5, 0.5, 0.5, 0.5]),
                (1, vec![1.0, 1.0, 1.0, 1.0]),
                (2, vec![0.5]),
                (3, vec![0.25, 0.25, 0.25, 0.25])
            ]
        );
    }

    #[test]
    fn a_figure_absent_at_a_reading_lets_its_history_go_and_starts_it_again() {
        let mut gauges = new_gauges();
        let busy = processor(times(0, 0), vec![times(0, 0)]);
        gauges.take(busy.clone(), SECOND);
        gauges.take(busy.clone(), SECOND);
        assert_eq!(values(&gauges.history().processor), [0.0]);
        gauges.take(System::default(), SECOND);
        assert_eq!(gauges.figures().processor, None);
        assert_eq!(values(&gauges.history().processor), [0.0; 0]);
        assert_eq!(gauges.history().cores.len(), 0);
        gauges.take(busy.clone(), SECOND);
        gauges.take(busy, SECOND);
        assert_eq!(values(&gauges.history().processor), [0.0]);
    }

    fn memory(total: u64, available: u64, swap_total: u64, swap_free: u64) -> System {
        System {
            memory: Memory {
                total: Some(total),
                available: Some(available),
                swap_total: Some(swap_total),
                swap_free: Some(swap_free),
                ..Memory::default()
            },
            ..System::default()
        }
    }

    #[test]
    fn memory_in_use_is_what_is_not_available_and_swap_what_is_not_free() {
        let mut gauges = new_gauges();
        gauges.take(memory(1000, 600, 200, 150), SECOND);
        assert_eq!(
            (gauges.figures().memory, gauges.figures().swap),
            (
                Some(Usage {
                    used: 400,
                    total: 1000
                }),
                Some(Usage {
                    used: 50,
                    total: 200
                })
            )
        );
        gauges.take(memory(1000, 1200, 200, 0), SECOND);
        assert_eq!(gauges.figures().memory.map(|memory| memory.used), Some(0));
        assert_eq!(values(&gauges.history().memory), [400.0, 0.0]);
        assert_eq!(values(&gauges.history().swap), [50.0, 200.0]);
    }

    #[test]
    fn no_swap_at_all_or_memory_half_said_is_absent() {
        let mut gauges = new_gauges();
        gauges.take(memory(1000, 600, 200, 150), SECOND);
        gauges.take(memory(1000, 600, 0, 0), SECOND);
        assert_eq!(gauges.figures().swap, None);
        assert_eq!(values(&gauges.history().swap), [0.0; 0]);
        assert_eq!(values(&gauges.history().memory), [400.0, 400.0]);
        let mut half = memory(1000, 600, 200, 150);
        half.memory.available = None;
        half.memory.swap_free = None;
        gauges.take(half, SECOND);
        assert_eq!(
            (gauges.figures().memory, gauges.figures().swap),
            (None, None)
        );
        assert_eq!(values(&gauges.history().memory), [0.0; 0]);
    }

    #[test]
    fn the_load_and_the_pressure_are_as_read_and_each_pressure_has_a_history() {
        let mut gauges = new_gauges();
        let pressure = |some, full| Some(Pressure { some, full });
        let reading = |full| System {
            load: Some(Load {
                one: 1.0,
                five: 2.0,
                fifteen: 3.0,
            }),
            pressure: Pressures {
                processor: pressure(0.01, None),
                memory: pressure(0.02, full),
                io: pressure(0.6, Some(0.5)),
            },
            ..System::default()
        };
        gauges.take(reading(Some(0.01)), SECOND);
        gauges.take(reading(None), SECOND);
        assert_eq!(gauges.figures().load, reading(None).load);
        assert_eq!(gauges.figures().pressure, reading(None).pressure);
        let stall = |stall: &Stall| (values(&stall.some), values(&stall.full));
        let history = &gauges.history().pressure;
        assert_eq!(stall(&history.processor), (vec![0.01, 0.01], vec![]));
        assert_eq!(stall(&history.memory), (vec![0.02, 0.02], vec![]));
        assert_eq!(stall(&history.io), (vec![0.6, 0.6], vec![0.5, 0.5]));
    }

    fn devices(disks: Vec<Traffic<u64>>, interfaces: Vec<Traffic<u64>>) -> System {
        System {
            disks,
            interfaces,
            ..System::default()
        }
    }

    #[test]
    fn a_disk_reads_and_writes_the_bytes_it_counted_since_the_last_reading_over_its_time() {
        let mut gauges = new_gauges();
        gauges.take(
            devices(vec![traffic("sda", 1000, 5000)], Vec::new()),
            SECOND,
        );
        assert_eq!(
            rates(&gauges.figures().disks),
            [],
            "nothing to compare with yet"
        );
        gauges.take(
            devices(
                vec![traffic("sda", 3000, 5000), traffic("sdb", 7, 7)],
                Vec::new(),
            ),
            Duration::from_millis(500),
        );
        assert_eq!(rates(&gauges.figures().disks), [("sda", 4000.0, 0.0)]);
        gauges.take(
            devices(
                vec![traffic("sda", 10, 6000), traffic("sdb", 7, 3)],
                Vec::new(),
            ),
            SECOND,
        );
        assert_eq!(
            rates(&gauges.figures().disks),
            [("sda", 0.0, 1000.0), ("sdb", 0.0, 0.0)],
            "a count gone back is nothing moved"
        );
        gauges.take(
            devices(
                vec![traffic("sda", 20, 7000), traffic("sdb", 107, 3)],
                Vec::new(),
            ),
            Duration::ZERO,
        );
        assert_eq!(
            rates(&gauges.figures().disks),
            [("sda", 0.0, 0.0), ("sdb", 0.0, 0.0)],
            "no time passed is nothing moved, not a division by nothing"
        );
        assert_eq!(
            histories(&gauges.history().disks),
            [
                ("sda", vec![4000.0, 0.0, 0.0], vec![0.0, 1000.0, 0.0]),
                ("sdb", vec![0.0, 0.0], vec![0.0, 0.0])
            ]
        );
    }

    #[test]
    fn an_interface_receives_and_sends_the_bytes_it_counted_and_one_gone_has_no_history() {
        let mut gauges = new_gauges();
        let reading = |interfaces| devices(Vec::new(), interfaces);
        gauges.take(
            reading(vec![traffic("eth0", 0, 0), traffic("wlan0", 0, 0)]),
            SECOND,
        );
        gauges.take(
            reading(vec![traffic("eth0", 100, 50), traffic("wlan0", 10, 20)]),
            Duration::from_secs(2),
        );
        assert_eq!(
            rates(&gauges.figures().interfaces),
            [("eth0", 50.0, 25.0), ("wlan0", 5.0, 10.0)]
        );
        gauges.take(reading(vec![traffic("wlan0", 30, 20)]), SECOND);
        assert_eq!(
            histories(&gauges.history().interfaces),
            [("wlan0", vec![5.0, 20.0], vec![10.0, 0.0])]
        );
    }

    #[test]
    fn a_device_has_moved_something_while_its_history_holds_anything_either_way() {
        let mut gauges = new_gauges();
        let reading = |interfaces| devices(Vec::new(), interfaces);
        let moved = |gauges: &Gauges| -> Vec<bool> {
            gauges
                .history()
                .interfaces
                .iter()
                .map(Traffic::moved)
                .collect()
        };
        let counts = |sent| {
            vec![
                traffic("wwan0", 0, 0),
                traffic("eth0", 0, sent),
                traffic("wlan0", sent, 0),
            ]
        };
        gauges.take(reading(counts(0)), SECOND);
        gauges.take(reading(counts(0)), SECOND);
        assert_eq!(moved(&gauges), [false, false, false]);
        gauges.take(reading(counts(10)), SECOND);
        assert_eq!(moved(&gauges), [false, true, true]);
        for _ in 0..HISTORY - 1 {
            gauges.take(reading(counts(10)), SECOND);
        }
        assert_eq!(moved(&gauges), [false, true, true], "still held");
        gauges.take(reading(counts(10)), SECOND);
        assert_eq!(moved(&gauges), [false, false, false], "let go of");
    }

    #[test]
    fn devices_read_in_another_order_keep_each_its_own_history_in_the_order_read() {
        let mut gauges = new_gauges();
        let reading = |interfaces| devices(Vec::new(), interfaces);
        gauges.take(
            reading(vec![
                traffic("a", 0, 0),
                traffic("b", 0, 0),
                traffic("c", 0, 0),
            ]),
            SECOND,
        );
        gauges.take(
            reading(vec![
                traffic("a", 1, 1),
                traffic("b", 2, 2),
                traffic("c", 3, 3),
            ]),
            SECOND,
        );
        gauges.take(
            reading(vec![
                traffic("c", 3, 3),
                traffic("d", 0, 0),
                traffic("a", 1, 1),
            ]),
            SECOND,
        );
        gauges.take(
            reading(vec![
                traffic("c", 3, 3),
                traffic("d", 4, 4),
                traffic("a", 1, 1),
            ]),
            SECOND,
        );
        assert_eq!(
            histories(&gauges.history().interfaces),
            [
                ("c", vec![3.0, 0.0, 0.0], vec![3.0, 0.0, 0.0]),
                ("d", vec![4.0], vec![4.0]),
                ("a", vec![1.0, 0.0, 0.0], vec![1.0, 0.0, 0.0]),
            ]
        );
    }

    fn battery(name: &str, rate: Option<f64>) -> Battery {
        Battery {
            name: Arc::from(name),
            charge: Some(0.5),
            status: Some(Status::Discharging),
            rate,
            left: None,
        }
    }

    fn card(name: &str, busy: Option<f64>) -> Card {
        Card {
            name: Arc::from(name),
            busy,
            memory: None,
            frequency: None,
        }
    }

    fn sensor(sensor: &str, label: Option<&str>, celsius: f64) -> Heat {
        Heat {
            sensor: Arc::from(sensor),
            label: label.map(str::to_owned),
            celsius,
        }
    }

    /// The history of each sensor's heat, by its device and its label.
    fn heat_rings(gauges: &Gauges) -> Vec<(&str, Option<&str>, Vec<f64>)> {
        gauges
            .history()
            .heat
            .iter()
            .map(|heat| (&*heat.sensor, heat.label.as_deref(), values(&heat.celsius)))
            .collect()
    }

    #[test]
    fn each_sensor_has_a_history_of_its_heat_by_its_device_and_its_label() {
        let mut gauges = new_gauges();
        let reading = |heat| System {
            heat,
            ..System::default()
        };
        gauges.take(
            reading(vec![
                sensor("coretemp", Some("Package id 0"), 50.0),
                sensor("coretemp", Some("Core 0"), 40.0),
                sensor("nvme", None, 30.0),
            ]),
            SECOND,
        );
        // Two sensors of one name and label, as two disks of one model.
        gauges.take(
            reading(vec![
                sensor("coretemp", Some("Core 0"), 41.0),
                sensor("coretemp", Some("Package id 0"), 51.0),
                sensor("nvme", None, 31.0),
                sensor("nvme", None, 35.0),
            ]),
            SECOND,
        );
        assert_eq!(
            heat_rings(&gauges),
            [
                ("coretemp", Some("Core 0"), vec![40.0, 41.0]),
                ("coretemp", Some("Package id 0"), vec![50.0, 51.0]),
                ("nvme", None, vec![30.0, 31.0]),
                ("nvme", None, vec![35.0]),
            ]
        );
        gauges.take(reading(vec![sensor("nvme", None, 32.0)]), SECOND);
        assert_eq!(
            heat_rings(&gauges),
            [("nvme", None, vec![30.0, 31.0, 32.0])]
        );
    }

    #[test]
    fn each_cards_memory_in_use_has_a_history_while_its_driver_says_it() {
        let mut gauges = new_gauges();
        let with_memory = |used| Card {
            memory: Some(Usage { used, total: 8 }),
            ..card("card0", None)
        };
        let reading = |cards| System {
            cards,
            ..System::default()
        };
        gauges.take(
            reading(vec![with_memory(1), card("card1", Some(0.5))]),
            SECOND,
        );
        gauges.take(
            reading(vec![with_memory(2), card("card1", Some(0.5))]),
            SECOND,
        );
        assert_eq!(
            tracks(&gauges.history().card_memory),
            [("card0", vec![1.0, 2.0])]
        );
        gauges.take(reading(vec![card("card0", Some(0.1))]), SECOND);
        assert_eq!(tracks(&gauges.history().card_memory), []);
    }

    #[test]
    fn heat_batteries_and_cards_are_as_read_and_each_rate_and_load_has_a_history() {
        let mut gauges = new_gauges();
        let heat = vec![Heat {
            sensor: Arc::from("coretemp"),
            label: None,
            celsius: 50.0,
        }];
        let reading = |batteries, cards| System {
            heat: heat.clone(),
            batteries,
            cards,
            ..System::default()
        };
        gauges.take(
            reading(
                vec![battery("BAT0", Some(-10.0)), battery("BAT1", Some(-2.0))],
                vec![card("card0", Some(0.5)), card("card1", None)],
            ),
            SECOND,
        );
        gauges.take(
            reading(
                vec![battery("BAT0", Some(-12.0)), battery("BAT1", None)],
                vec![card("card0", Some(0.25)), card("card1", Some(0.1))],
            ),
            SECOND,
        );
        let figures = gauges.figures();
        assert_eq!(figures.heat, heat);
        assert_eq!(
            figures.batteries,
            [battery("BAT0", Some(-12.0)), battery("BAT1", None)]
        );
        assert_eq!(
            figures.cards,
            [card("card0", Some(0.25)), card("card1", Some(0.1))]
        );
        assert_eq!(
            tracks(&gauges.history().batteries),
            [("BAT0", vec![-10.0, -12.0])]
        );
        assert_eq!(
            tracks(&gauges.history().cards),
            [("card0", vec![0.5, 0.25]), ("card1", vec![0.1])]
        );
    }

    #[test]
    fn each_batterys_charge_has_a_history_while_it_says_it() {
        let mut gauges = new_gauges();
        let charged = |name: &str, charge| Battery {
            charge,
            ..battery(name, None)
        };
        let reading = |batteries| System {
            batteries,
            ..System::default()
        };
        gauges.take(
            reading(vec![charged("BAT0", Some(0.5)), charged("BAT1", Some(0.9))]),
            SECOND,
        );
        gauges.take(
            reading(vec![charged("BAT0", Some(0.4)), charged("BAT1", None)]),
            SECOND,
        );
        assert_eq!(
            tracks(&gauges.history().battery_charge),
            [("BAT0", vec![0.5, 0.4])]
        );
    }
}
