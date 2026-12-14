//! The system as one reading of it saw it: what the kernel counts so far,
//! and what it says of now.
//!
//! Every figure is one the machine may not report, and is then absent: an
//! `Option` that is `None`, or a list without it (ADR 137).

use std::sync::Arc;
use std::time::Duration;

use crate::parse::Processor;

/// What one reading of the system saw.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct System {
    /// The ticks each core and all of them together have been busy and
    /// idle, from `/proc/stat`.
    pub processor: Option<Processor>,
    /// The load averages, from `/proc/loadavg`.
    pub load: Option<Load>,
    /// Memory and swap, from `/proc/meminfo`.
    pub memory: Memory,
    /// The pressure on the processor, memory and input and output, from
    /// `/proc/pressure`: absent where the kernel was built without it.
    pub pressure: Pressures<Option<Pressure>>,
    /// The bytes each disk has read and written so far, in the order of
    /// their names.
    pub disks: Vec<Traffic<u64>>,
    /// The bytes each network interface has received and sent so far, in
    /// the order of their names, the loopback left out.
    pub interfaces: Vec<Traffic<u64>>,
    /// The heat of each sensor that reports one.
    pub heat: Vec<Heat>,
    /// Each battery of the machine, in the order of their names.
    pub batteries: Vec<Battery>,
    /// Each graphics card whose driver says its load, its memory or its
    /// frequency, in the order of their numbers.
    pub cards: Vec<Card>,
    /// What the kernel has done so far besides running the processor, and
    /// the tasks running and blocked now, from `/proc/stat`.
    pub activity: Activity,
    /// What has been paged so far, from `/proc/vmstat`.
    pub paging: Paging,
    /// How long each disk has been busy so far, and waited for what it
    /// completed, in the order of their names, as [`System::disks`].
    pub disk_times: Vec<DiskTimes>,
    /// What each network interface has had go wrong so far, in the order
    /// of their names, the loopback left out, as [`System::interfaces`].
    pub faults: Vec<Faults<u64>>,
    /// How long it is since the machine started, from `/proc/uptime`.
    pub uptime: Option<Duration>,
    /// The files open, of all there may be, from `/proc/sys/fs/file-nr`.
    pub files: Option<Files>,
    /// The speed of each fan that reports one, from the same sensors as
    /// the heat.
    pub fans: Vec<Fan>,
    /// How fast each core online runs now, in hertz, by its number, where
    /// its driver says.
    pub frequencies: Vec<Core<f64>>,
    /// What each compressed RAM disk (zram) holds, in the order of their
    /// numbers.
    pub compressed: Vec<Compressed>,
}

/// The speed of one fan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fan {
    /// The name its driver gives the device it is on, cleaned.
    pub sensor: Arc<str>,
    /// What the driver calls this fan, cleaned, if it says.
    pub label: Option<String>,
    /// Its speed, in turns a minute.
    pub rpm: u64,
}

/// What a compressed RAM disk (zram) holds, in bytes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Compressed {
    /// Its name, as `zram0`.
    pub name: Arc<str>,
    /// What has been put in it, as it was.
    pub original: u64,
    /// What that takes, compressed.
    pub compressed: u64,
}

/// How long a battery has left as it goes now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Left {
    /// Until it is empty, as it discharges.
    ToEmpty(Duration),
    /// Until it is full, as it charges.
    ToFull(Duration),
}

/// What `/proc/stat` says the kernel has done besides running the
/// processor: what it counts so far, and what it says of now. Each is
/// absent where it is not said or not understood.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Activity {
    /// The times a core went from one task to another, so far (`ctxt`).
    pub switches: Option<u64>,
    /// The interrupts the processor answered, of every kind, so far
    /// (`intr`).
    pub interrupts: Option<u64>,
    /// The processes and threads started, so far (`processes`).
    pub forks: Option<u64>,
    /// The tasks running, or ready to run, now (`procs_running`).
    pub running: Option<u64>,
    /// The tasks blocked waiting for input or output now
    /// (`procs_blocked`).
    pub blocked: Option<u64>,
}

/// What `/proc/vmstat` says has been paged so far. Each is absent where it
/// is not said or not understood, as `oom_kill` before Linux 4.13.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Paging {
    /// The pages read in from swap (`pswpin`).
    pub swapped_in: Option<u64>,
    /// The pages written out to swap (`pswpout`).
    pub swapped_out: Option<u64>,
    /// The faults of a page that had to be read from a disk
    /// (`pgmajfault`).
    pub major_faults: Option<u64>,
    /// The programs the kernel has ended for want of memory (`oom_kill`).
    pub oom_kills: Option<u64>,
}

/// What a disk has spent its time on so far, from `/proc/diskstats`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DiskTimes {
    /// The disk's name, cleaned.
    pub name: Arc<str>,
    /// The reads and writes it has completed.
    pub completed: u64,
    /// The milliseconds it has been busy with any (`io_ticks`).
    pub busy: u64,
    /// The milliseconds every one of them has waited, from being asked
    /// for to being completed, together: of several at once, each counted.
    pub waited: u64,
}

/// What has gone wrong on a network interface: the packets received and
/// sent with errors, and those dropped. In packets so far in a reading,
/// and in packets a second in the figures.
#[derive(Debug, Clone, PartialEq)]
pub struct Faults<T> {
    /// The interface's name, cleaned.
    pub name: Arc<str>,
    /// Received with errors.
    pub inward_errors: T,
    /// Sent with errors.
    pub outward_errors: T,
    /// Dropped as they were received.
    pub inward_drops: T,
    /// Dropped as they were to be sent.
    pub outward_drops: T,
}

/// The files open on the machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Files {
    /// The files open now: those given out, less those free again.
    pub open: u64,
    /// The most there may be.
    pub most: u64,
}

/// What some of memory is in use for, in bytes: each of what
/// `/proc/meminfo` says, absent where it does not; a ring of each in the
/// history. Each overlaps others, and none is all of what is used.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts<T> {
    /// Kept of files read, to be read again without a disk (`Cached`).
    pub cached: T,
    /// Kept of disks, of what is not a file (`Buffers`).
    pub buffers: T,
    /// Changed and not yet written to its disk (`Dirty`).
    pub dirty: T,
    /// Being written to its disk now (`Writeback`).
    pub writeback: T,
    /// Shared between programs, and of files held in memory alone
    /// (`Shmem`).
    pub shared: T,
    /// Held by the kernel for itself, but given up when asked
    /// (`SReclaimable`).
    pub reclaimable: T,
}

/// One core of the processor, by the number the kernel gives it, which
/// stays its own while another core is taken offline: its ticks in a
/// reading, how busy it was in the figures, a ring of that in the history.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Core<T> {
    /// Its number, as in `cpu2`.
    pub number: u32,
    /// What is said of it.
    pub value: T,
}

/// The load averages: how many tasks were running or waiting to, on
/// average over the last minute, five and fifteen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Load {
    /// Over the last minute.
    pub one: f64,
    /// Over the last five minutes.
    pub five: f64,
    /// Over the last fifteen minutes.
    pub fifteen: f64,
}

/// What `/proc/meminfo` says of memory and swap, in bytes; each absent
/// where it is not said or not understood.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Memory {
    /// All the memory there is.
    pub total: Option<u64>,
    /// What programs could be given without swapping: what is free, and
    /// what the kernel holds but would give up.
    pub available: Option<u64>,
    /// All the swap there is.
    pub swap_total: Option<u64>,
    /// The swap not in use.
    pub swap_free: Option<u64>,
    /// What some of memory is in use for.
    pub parts: Parts<Option<u64>>,
}

/// How much of something is used, of how much there is, in bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Usage {
    /// What is in use.
    pub used: u64,
    /// All there is.
    pub total: u64,
}

/// The share of the last ten seconds in which tasks were held up waiting
/// for something, where one is the whole of the time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pressure {
    /// When some task was held up.
    pub some: f64,
    /// When every task that would have run was held up at once; absent
    /// for the processor on kernels before 5.13.
    pub full: Option<f64>,
}

/// The pressure on each of the three things the kernel reports it for.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Pressures<T> {
    /// On the processor.
    pub processor: T,
    /// On memory.
    pub memory: T,
    /// On input and output.
    pub io: T,
}

/// What has gone through a device each way: a disk reads (`inward`) and
/// writes (`outward`), an interface receives and sends. In bytes so far
/// in a reading, in bytes a second in the figures, a ring of those in the
/// history.
#[derive(Debug, Clone, PartialEq)]
pub struct Traffic<T> {
    /// The device's name, cleaned.
    pub name: Arc<str>,
    /// What has come in: read from a disk, received by an interface.
    pub inward: T,
    /// What has gone out: written to a disk, sent by an interface.
    pub outward: T,
}

/// The heat of one sensor, in degrees Celsius: in a reading and the
/// figures, and a ring of it in the history.
#[derive(Debug, Clone, PartialEq)]
pub struct Heat<T = f64> {
    /// The name its driver gives the device it is on, cleaned.
    pub sensor: Arc<str>,
    /// What the driver calls this sensor of it, cleaned, if it says.
    pub label: Option<String>,
    /// The heat, in degrees Celsius.
    pub celsius: T,
}

/// What a battery is doing, as it says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Being charged.
    Charging,
    /// Powering the machine.
    Discharging,
    /// Neither, though it is not full, as when the charging is held back
    /// to spare it.
    NotCharging,
    /// Full.
    Full,
}

/// A battery of the machine.
#[derive(Debug, Clone, PartialEq)]
pub struct Battery {
    /// Its name, cleaned.
    pub name: Arc<str>,
    /// Its charge, where one is full, if it says.
    pub charge: Option<f64>,
    /// What it is doing, if it says in a way understood.
    pub status: Option<Status>,
    /// The power going into it, in watts, or out of it where that is
    /// below zero, as it is only while it is discharging; if it says.
    pub rate: Option<f64>,
    /// How long it has left, to empty as it discharges and to full as it
    /// charges, at the rate it goes now: from its energy and its power, or
    /// else its charge and its current; absent where it is doing neither,
    /// or says too little, or goes at no rate at all.
    pub left: Option<Left>,
}

/// A graphics card whose driver says its load, its memory or its
/// frequency.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    /// Its name, as `card0`.
    pub name: Arc<str>,
    /// The share of the time it was busy, where one is all of it, if its
    /// driver says.
    pub busy: Option<f64>,
    /// Its own memory, if its driver says.
    pub memory: Option<Usage>,
    /// How fast it runs now, in hertz, if its driver says, as Intel's says
    /// in place of its load.
    pub frequency: Option<f64>,
}
