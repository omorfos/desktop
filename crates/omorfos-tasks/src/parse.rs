//! What each file of `/proc` and `/sys`, and the password file, says, from
//! its text.
//!
//! Each function takes the bytes as the kernel wrote them, which need not
//! be UTF-8 where a process chose them, and says `None` of what it does
//! not understand: such a file is left out, not taken for an error, as the
//! kernel's own files only fail to read so when a process has just ended
//! or a kernel writes them in another form (ADR 137). Every word a process,
//! a user or a device chose is cleaned here, as it is read, of Unicode's
//! control and format characters, so that nothing past this module can be
//! handed an escape sequence or a reordering of the text.

use std::collections::HashMap;
use std::str::FromStr;
use std::sync::Arc;
use std::time::Duration;

use omorfos_shell::clean::clean;

use crate::system::{
    Activity, Core, DiskTimes, Faults, Files, Load, Memory, Paging, Pressure, Status, Traffic,
};

/// The most of a process's name the kernel keeps, in bytes: a longer one
/// is cut to it (`TASK_COMM_LEN`, less the NUL that ends it).
const NAME_KEPT: usize = 15;

/// What `/proc/<pid>/stat` says of a process that the task manager shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    /// The name the process gave itself, cleaned: at most 15 bytes as the
    /// kernel keeps it.
    pub name: String,
    /// Whether the name, as the kernel wrote it, is as long as it keeps,
    /// and so may have been cut from a longer one.
    pub cut: bool,
    /// What it is doing, by the kernel's letter for it: `Z` for one that
    /// has ended and whose parent has not yet waited for it.
    pub state: char,
    /// The number of its parent: 0 for the first process and for the
    /// kernel's own first thread, 2 for the kernel's other threads.
    pub parent: i32,
    /// The ticks of the processor's clock it has run, in user space and in
    /// the kernel together.
    pub ticks: u64,
    /// The threads it runs, its first among them.
    pub threads: u32,
    /// When it started, in ticks after the machine did: with its number,
    /// what tells it from a process given the same number after it.
    pub start: u64,
}

/// What `/proc/<pid>/stat` says, or `None` of a line not understood.
///
/// The name stands between parentheses and is the process's to choose, so
/// it may hold spaces and parentheses itself: it is taken to end at the
/// last `)` of the line, after which the kernel writes only numbers.
#[must_use]
pub fn stat(text: &[u8]) -> Option<Stat> {
    let open = text.iter().position(|&byte| byte == b'(')?;
    let close = text.iter().rposition(|&byte| byte == b')')?;
    let name = text.get(open + 1..close)?;
    let (_, after) = text.split_at(close + 1);
    // From the state, the third field of the line, a letter: the parent is
    // the fourth, the ticks in user space and in the kernel the 14th and
    // 15th, the threads the 20th, and the start the 22nd (proc_pid_stat(5)).
    let mut fields = words(after);
    let state = fields.next().and_then(<[u8]>::first).copied()?;
    let parent = fields.next().and_then(number)?;
    let user = fields.nth(9).and_then(number::<u64>)?;
    let system = fields.next().and_then(number::<u64>)?;
    let threads = fields.nth(4).and_then(number)?;
    let start = fields.nth(1).and_then(number)?;
    Some(Stat {
        name: clean(&String::from_utf8_lossy(name)),
        cut: name.len() == NAME_KEPT,
        state: char::from(state),
        parent,
        ticks: user.saturating_add(system),
        threads,
        start,
    })
}

/// The effective user of a process, from `/proc/<pid>/status`: the one
/// `ps` and `top` show, as what it acts as.
#[must_use]
pub fn user(status: &[u8]) -> Option<u32> {
    lines(status)
        .find_map(|line| line.strip_prefix(b"Uid:"))
        .and_then(|users| words(users).nth(1))
        .and_then(number)
}

/// The number of the process a descriptor holds (a `pidfd`), from what
/// `/proc/self/fdinfo/<fd>` says of it: as the processes are numbered in
/// that `/proc`, 0 where it is not among them, and -1 once it has ended
/// and been waited for.
#[must_use]
pub fn held(fdinfo: &[u8]) -> Option<i32> {
    lines(fdinfo)
        .find_map(|line| line.strip_prefix(b"Pid:"))
        .and_then(|said| words(said).next())
        .and_then(number)
}

/// A process's command line, from `/proc/<pid>/cmdline`: its arguments
/// parted by spaces, cleaned. Empty for the kernel's threads, and for a
/// process that has ended but not yet been waited for.
#[must_use]
pub fn command(cmdline: &[u8]) -> String {
    let mut command = clean(&String::from_utf8_lossy(cmdline).replace('\0', " "));
    command.truncate(command.trim_end().len());
    command
}

/// The name to show of a process that calls itself `name`, which the
/// kernel may have `cut`, and whose command line is `cmdline` as
/// `/proc/<pid>/cmdline` has it: where it was cut, the program its command
/// line starts with, the base name of its first word up to a NUL or a
/// space, where that starts with the name, as the whole it was cut from;
/// and otherwise the name as it is, as of a program that names itself
/// apart from the file it was started from.
#[must_use]
pub fn whole_name(name: String, cut: bool, cmdline: &[u8]) -> String {
    if !cut {
        return name;
    }
    let first = cmdline
        .iter()
        .position(|&byte| byte == 0 || byte == b' ')
        .map_or(cmdline, |end| &cmdline[..end]);
    let base = first
        .iter()
        .rposition(|&byte| byte == b'/')
        .map_or(first, |slash| &first[slash + 1..]);
    let base = clean(&String::from_utf8_lossy(base));
    if base.starts_with(&name) { base } else { name }
}

/// The pages of memory a process holds, from `/proc/<pid>/statm`.
#[must_use]
pub fn resident(statm: &[u8]) -> Option<u64> {
    words(statm).nth(1).and_then(number)
}

/// The ticks a processor has been busy and idle.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Times {
    /// Busy: running programs, the kernel, and answering the hardware, and
    /// taken by the machine a virtual one runs on.
    pub busy: u64,
    /// Idle, waiting for input and output among it.
    pub idle: u64,
}

/// What `/proc/stat` says of the processor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Processor {
    /// Every core together.
    pub all: Times,
    /// Each core online, by its number, in the order the kernel writes
    /// them: one offline has no line, and leaves no place among the rest.
    pub cores: Vec<Core<Times>>,
    /// When the machine started, in seconds since 1970, if it says.
    pub booted: Option<u64>,
}

/// What `/proc/stat` says of the processor, or `None` where it says
/// nothing of every core together. A core whose line is not understood,
/// its number among it, is left out.
#[must_use]
pub fn processor(text: &[u8]) -> Option<Processor> {
    let mut all = None;
    let mut cores = Vec::new();
    let mut booted = None;
    for line in lines(text) {
        let mut fields = words(line);
        match fields.next() {
            Some(b"cpu") => all = times(fields),
            Some(label) if label.starts_with(b"cpu") => cores.extend(
                label
                    .strip_prefix(b"cpu")
                    .and_then(number)
                    .zip(times(fields))
                    .map(|(number, value)| Core { number, value }),
            ),
            Some(b"btime") => booted = fields.next().and_then(number),
            _ => {}
        }
    }
    all.map(|all| Processor { all, cores, booted })
}

/// A line of a processor's times: user, nice, system, idle, and since
/// Linux 2.6 also waiting, interrupts, soft interrupts and stolen. What
/// a guest runs is counted in user and nice already.
fn times<'a>(fields: impl Iterator<Item = &'a [u8]>) -> Option<Times> {
    let mut values = [0_u64; 8];
    let mut read = 0;
    for (value, field) in values.iter_mut().zip(fields) {
        *value = number(field)?;
        read += 1;
    }
    let [user, nice, system, idle, waiting, interrupts, soft, stolen] = values;
    (read >= 4).then(|| Times {
        busy: [user, nice, system, interrupts, soft, stolen]
            .into_iter()
            .fold(0, u64::saturating_add),
        idle: idle.saturating_add(waiting),
    })
}

/// The names of the users, by number, from the password file.
#[derive(Debug, Clone, Default)]
pub struct Users {
    names: HashMap<u32, Arc<str>>,
}

impl Users {
    /// The users the password file names, cleaned; where two lines name one
    /// number, the first, as the C library's lookup finds it.
    #[must_use]
    pub fn parse(passwd: &[u8]) -> Self {
        let mut names = HashMap::new();
        for line in lines(passwd) {
            let mut fields = line.split(|&byte| byte == b':');
            let name = fields.next().filter(|name| !name.is_empty());
            let number = fields.nth(1).and_then(number);
            if let Some((name, number)) = name.zip(number) {
                names
                    .entry(number)
                    .or_insert_with(|| Arc::from(clean(&String::from_utf8_lossy(name))));
            }
        }
        Self { names }
    }

    /// The name of user `number`, or the number itself where the password
    /// file names no one so; kept, so that it is written out only once.
    pub fn name(&mut self, number: u32) -> Arc<str> {
        Arc::clone(
            self.names
                .entry(number)
                .or_insert_with(|| Arc::from(number.to_string())),
        )
    }
}

/// The load averages, from `/proc/loadavg`: its first three figures.
#[must_use]
pub fn load(text: &[u8]) -> Option<Load> {
    let mut fields = words(text);
    let mut next = || fields.next().and_then(figure);
    Some(Load {
        one: next()?,
        five: next()?,
        fifteen: next()?,
    })
}

/// Memory and swap, from `/proc/meminfo`, which counts them in kilobytes
/// of 1024 bytes.
#[must_use]
pub fn memory(text: &[u8]) -> Memory {
    let mut memory = Memory::default();
    for line in lines(text) {
        let mut fields = words(line);
        let parts = &mut memory.parts;
        let field = match fields.next() {
            Some(b"MemTotal:") => &mut memory.total,
            Some(b"MemAvailable:") => &mut memory.available,
            Some(b"SwapTotal:") => &mut memory.swap_total,
            Some(b"SwapFree:") => &mut memory.swap_free,
            Some(b"Cached:") => &mut parts.cached,
            Some(b"Buffers:") => &mut parts.buffers,
            Some(b"Dirty:") => &mut parts.dirty,
            Some(b"Writeback:") => &mut parts.writeback,
            Some(b"Shmem:") => &mut parts.shared,
            Some(b"SReclaimable:") => &mut parts.reclaimable,
            _ => continue,
        };
        *field = fields
            .next()
            .and_then(number::<u64>)
            .and_then(|kilobytes| kilobytes.checked_mul(1024));
    }
    memory
}

/// What the kernel has done besides running the processor, and the tasks
/// running and blocked now, from `/proc/stat`: of the interrupts, the
/// first figure of their line, which counts every kind.
#[must_use]
pub fn activity(text: &[u8]) -> Activity {
    let mut activity = Activity::default();
    for line in lines(text) {
        let mut fields = words(line);
        let field = match fields.next() {
            Some(b"ctxt") => &mut activity.switches,
            Some(b"intr") => &mut activity.interrupts,
            Some(b"processes") => &mut activity.forks,
            Some(b"procs_running") => &mut activity.running,
            Some(b"procs_blocked") => &mut activity.blocked,
            _ => continue,
        };
        *field = fields.next().and_then(number);
    }
    activity
}

/// What has been paged so far, from `/proc/vmstat`.
#[must_use]
pub fn paging(text: &[u8]) -> Paging {
    let mut paging = Paging::default();
    for line in lines(text) {
        let mut fields = words(line);
        let field = match fields.next() {
            Some(b"pswpin") => &mut paging.swapped_in,
            Some(b"pswpout") => &mut paging.swapped_out,
            Some(b"pgmajfault") => &mut paging.major_faults,
            Some(b"oom_kill") => &mut paging.oom_kills,
            _ => continue,
        };
        *field = fields.next().and_then(number);
    }
    paging
}

/// How long it is since the machine started, from `/proc/uptime`: its
/// first figure, in seconds.
#[must_use]
pub fn uptime(text: &[u8]) -> Option<Duration> {
    words(text)
        .next()
        .and_then(figure)
        .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
}

/// The files open, from `/proc/sys/fs/file-nr`: those given out, less
/// those free again, which Linux has said are none since 2.6, of the most
/// there may be.
#[must_use]
pub fn files(text: &[u8]) -> Option<Files> {
    let mut fields = words(text);
    let mut next = || fields.next().and_then(number::<u64>);
    let given = next()?;
    let free = next()?;
    Some(Files {
        open: given.saturating_sub(free),
        most: next()?,
    })
}

/// The pressure, from a file of `/proc/pressure`: the average of the last
/// ten seconds, which the kernel writes in hundredths, of the line `some`,
/// and of the line `full` where there is one. `None` without a `some`
/// understood.
#[must_use]
pub fn pressure(text: &[u8]) -> Option<Pressure> {
    let mut some = None;
    let mut full = None;
    for line in lines(text) {
        let mut fields = words(line);
        let kind = match fields.next() {
            Some(b"some") => &mut some,
            Some(b"full") => &mut full,
            _ => continue,
        };
        *kind = fields
            .find_map(|field| field.strip_prefix(b"avg10="))
            .and_then(figure)
            .map(|percent| percent / 100.0);
    }
    some.map(|some| Pressure { some, full })
}

/// The disks, from `/proc/diskstats`: every block device the kernel
/// counts, as what each has read and written, in sectors that are always
/// of 512 bytes whatever the disk's own (Documentation/block/stat.rst). A
/// line not understood is left out.
#[must_use]
pub fn disks(text: &[u8]) -> Vec<Traffic<u64>> {
    lines(text)
        .filter_map(|line| {
            // The name is the third field, the sectors read the sixth and
            // those written the tenth (Documentation/admin-guide/iostats.rst).
            let mut fields = words(line);
            let name = fields.nth(2)?;
            let inward = fields.nth(2).and_then(sectors)?;
            let outward = fields.nth(3).and_then(sectors)?;
            Some(Traffic {
                name: name_of(name),
                inward,
                outward,
            })
        })
        .collect()
}

/// What the disks have spent their time on, from `/proc/diskstats`: the
/// reads and writes each has completed, and the milliseconds it has been
/// busy and they have waited. A line not understood, as of a kernel before
/// 2.6, which writes fewer figures, is left out.
#[must_use]
pub fn disk_times(text: &[u8]) -> Vec<DiskTimes> {
    lines(text)
        .filter_map(|line| {
            // The name is the third field, the reads completed the fourth,
            // the writes the eighth, the milliseconds busy the 13th and
            // those waited the 14th (Documentation/admin-guide/iostats.rst).
            let mut fields = words(line);
            let name = fields.nth(2)?;
            let reads = fields.next().and_then(number::<u64>)?;
            let writes = fields.nth(3).and_then(number::<u64>)?;
            let busy = fields.nth(4).and_then(number)?;
            let waited = fields.next().and_then(number)?;
            Some(DiskTimes {
                name: name_of(name),
                completed: reads.saturating_add(writes),
                busy,
                waited,
            })
        })
        .collect()
}

/// What has gone wrong on each interface, from `/proc/net/dev`: the
/// packets received and sent with errors, and those dropped, the loopback
/// left out, as [`interfaces`] has it. A line not understood is left out.
#[must_use]
pub fn faults(text: &[u8]) -> Vec<Faults<u64>> {
    lines(text)
        .filter_map(|line| {
            let colon = line.iter().position(|&byte| byte == b':')?;
            let (name, figures) = line.split_at(colon);
            // The errors and drops received are the third and fourth
            // figures, and those sent the 11th and 12th.
            let mut fields = words(&figures[1..]);
            let inward_errors = fields.nth(2).and_then(number)?;
            let inward_drops = fields.next().and_then(number)?;
            let outward_errors = fields.nth(6).and_then(number)?;
            let outward_drops = fields.next().and_then(number)?;
            Some(Faults {
                name: name_of(name.trim_ascii()),
                inward_errors,
                outward_errors,
                inward_drops,
                outward_drops,
            })
        })
        .filter(|interface| &*interface.name != "lo")
        .collect()
}

/// The interfaces, from `/proc/net/dev`: what each has received and sent,
/// the loopback left out, as it is the machine talking to itself. A line
/// not understood, the two of headings among them, is left out.
#[must_use]
pub fn interfaces(text: &[u8]) -> Vec<Traffic<u64>> {
    lines(text)
        .filter_map(|line| {
            // A name cannot hold a colon, and the first figure may follow
            // it without a space.
            let colon = line.iter().position(|&byte| byte == b':')?;
            let (name, figures) = line.split_at(colon);
            let mut fields = words(&figures[1..]);
            let inward = fields.next().and_then(number)?;
            let outward = fields.nth(7).and_then(number)?;
            Some(Traffic {
                name: name_of(name.trim_ascii()),
                inward,
                outward,
            })
        })
        .filter(|interface| &*interface.name != "lo")
        .collect()
}

/// What a compressed RAM disk holds, from its `mm_stat`: the bytes put in
/// it, as they were, and what they take, compressed; its first two
/// figures (Documentation/admin-guide/blockdev/zram.rst).
#[must_use]
pub fn zram(text: &[u8]) -> Option<(u64, u64)> {
    let mut fields = words(text);
    let original = fields.next().and_then(number)?;
    let compressed = fields.next().and_then(number)?;
    Some((original, compressed))
}

/// A value the kernel writes alone in a file of `/sys`, or `None`.
#[must_use]
pub fn value<T: FromStr>(text: &[u8]) -> Option<T> {
    words(text).next().and_then(number)
}

/// A word or a few the kernel writes alone in a file of `/sys`, cleaned,
/// or `None` where nothing is left of it.
#[must_use]
pub fn text(text: &[u8]) -> Option<String> {
    let text = clean(&String::from_utf8_lossy(text.trim_ascii()));
    (!text.is_empty()).then_some(text)
}

/// What a battery is doing, from its `status`; `None` where it says it
/// does not know, or what is not understood.
#[must_use]
pub fn status(text: &[u8]) -> Option<Status> {
    match text.trim_ascii_end() {
        b"Charging" => Some(Status::Charging),
        b"Discharging" => Some(Status::Discharging),
        b"Not charging" => Some(Status::NotCharging),
        b"Full" => Some(Status::Full),
        _ => None,
    }
}

/// A device's name, cleaned.
pub(crate) fn name_of(name: &[u8]) -> Arc<str> {
    Arc::from(clean(&String::from_utf8_lossy(name)))
}

/// Sectors of 512 bytes, in bytes, or `None`.
fn sectors(word: &[u8]) -> Option<u64> {
    number::<u64>(word).and_then(|sectors| sectors.checked_mul(512))
}

/// A figure written in decimal, which may have a fraction, or `None`:
/// also for what is not a finite number, which Rust would read from
/// `nan` or `inf`.
fn figure(word: &[u8]) -> Option<f64> {
    number::<f64>(word).filter(|figure| figure.is_finite())
}

/// The lines of `text`.
fn lines(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(|&byte| byte == b'\n')
}

/// The words of `text`, parted by any white space.
fn words(text: &[u8]) -> impl Iterator<Item = &[u8]> {
    text.split(u8::is_ascii_whitespace)
        .filter(|word| !word.is_empty())
}

/// A number written in decimal, or `None`.
fn number<T: FromStr>(word: &[u8]) -> Option<T> {
    std::str::from_utf8(word)
        .ok()
        .and_then(|word| word.parse().ok())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::Parts;

    /// A line of `/proc/<pid>/stat` as Linux writes it, for a process
    /// called `name`, whose parent is 1, which has run 700 ticks in user
    /// space and 42 in the kernel, has 7 threads, and started 123456 ticks
    /// after boot.
    fn stat_of(name: &str) -> Vec<u8> {
        format!(
            "4242 ({name}) S 1 4242 4242 0 -1 4194560 1528 0 0 0 700 42 0 0 20 0 7 0 123456 \
             10551296 1234 18446744073709551615 1 1 0 0 0 0 0 0 0 0 0 0 17 3 0 0 0 0 0\n"
        )
        .into_bytes()
    }

    #[test]
    fn a_stat_says_the_name_the_parent_the_ticks_run_the_threads_and_the_start() {
        assert_eq!(
            stat(&stat_of("bash")),
            Some(Stat {
                name: "bash".to_owned(),
                cut: false,
                state: 'S',
                parent: 1,
                ticks: 742,
                threads: 7,
                start: 123_456,
            })
        );
    }

    #[test]
    fn a_stat_says_a_process_ended_and_not_yet_waited_for_by_its_state() {
        let zombie = b"7 (sh) Z 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 9 0 0\n";
        assert_eq!(stat(zombie).map(|stat| stat.state), Some('Z'));
    }

    #[test]
    fn a_name_with_spaces_and_closing_parentheses_ends_at_the_last_one() {
        let parsed = stat(&stat_of("a) S 9 (b) x")).unwrap();
        assert_eq!(parsed.name, "a) S 9 (b) x");
        assert_eq!((parsed.parent, parsed.ticks), (1, 742));
    }

    #[test]
    fn a_name_as_long_as_the_kernel_keeps_may_have_been_cut_by_its_bytes() {
        let cut = |name: &str| stat(&stat_of(name)).unwrap().cut;
        assert!(cut("omorfos-recordi"));
        assert!(!cut("omorfos-record"));
        assert!(cut("ł\x1bcdefghijklmn"), "of 15 bytes before it is cleaned");
    }

    #[test]
    fn a_name_cut_is_the_program_the_command_line_starts_with_where_it_starts_so() {
        let name = |name: &str, cut, cmdline: &[u8]| whole_name(name.to_owned(), cut, cmdline);
        assert_eq!(
            name("omorfos-recordi", true, b"/usr/bin/omorfos-recording\0-q\0"),
            "omorfos-recording"
        );
        assert_eq!(
            name("omorfos-recordi", true, b"omorfos-recording"),
            "omorfos-recording",
            "with no path nor arguments"
        );
        assert_eq!(
            name("omorfos-recordi", false, b"/usr/bin/omorfos-recording\0"),
            "omorfos-recordi",
            "a name not cut is the process's own"
        );
        assert_eq!(
            name("Isolated Web Co", true, b"/usr/lib/firefox\0-contentproc\0"),
            "Isolated Web Co"
        );
        assert_eq!(
            name(
                "omorfos-recordi",
                true,
                b"/usr/bin/omorfos-recordi\x1b[2J\0"
            ),
            "omorfos-recordi[2J",
            "cleaned"
        );
    }

    #[test]
    fn a_name_is_cleaned_of_what_would_instruct_a_terminal() {
        let parsed = stat(&stat_of("\x1b]0;owned\x07evil\u{202E}")).unwrap();
        assert_eq!(parsed.name, "]0;ownedevil");
    }

    #[test]
    fn a_name_that_is_not_utf8_is_kept_as_far_as_it_reads() {
        let mut text = b"7 (n\xe9) S 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 9 0 0".to_vec();
        text.push(b'\n');
        assert_eq!(stat(&text).unwrap().name, "n\u{FFFD}");
    }

    #[test]
    fn a_stat_the_kernel_did_not_write_is_not_understood() {
        let read: Vec<_> = [
            &b""[..],
            b"7 no parentheses at all",
            b"7 (never closed S 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 9",
            b"7 ) backwards (",
            b"7 (cut)",
            b"7 (cut) S",
            b"7 (cut) S x 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 9",
            b"7 (cut) S 1 7 7 0 -1 0 0 0 0 0",
            b"7 (cut) S 1 7 7 0 -1 0 0 0 0 0 1",
            b"7 (cut) S 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0",
            b"7 (cut) S 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 1 0 \xff",
            b"7 (cut) S 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0 x 0 9",
            b"7 (cut) S 1 7 7 0 -1 0 0 0 0 0 1 2 0 0 20 0",
        ]
        .into_iter()
        .map(stat)
        .collect();
        assert_eq!(read, [const { None }; 13]);
    }

    #[test]
    fn the_fdinfo_of_a_held_process_says_its_number() {
        let fdinfo =
            b"pos:\t0\nflags:\t02000002\nmnt_id:\t15\nino:\t1057\nPid:\t4242\nNSpid:\t4242\n";
        assert_eq!(held(fdinfo), Some(4242));
        assert_eq!(held(b"Pid:\t-1\n"), Some(-1));
        assert_eq!(held(b"pos:\t0\n"), None);
        assert_eq!(held(b"Pid:\tx\n"), None);
    }

    #[test]
    fn a_status_says_the_effective_user() {
        let status = b"Name:\tsudo\nUmask:\t0022\nState:\tS (sleeping)\nUid:\t1000\t0\t0\t0\nGid:\t1000\t1000\t1000\t1000\n";
        assert_eq!(user(status), Some(0));
    }

    #[test]
    fn a_status_without_users_says_none() {
        assert_eq!(user(b"Name:\tx\nGid:\t0\t0\t0\t0\n"), None);
        assert_eq!(user(b"Uid:\t1000\n"), None);
    }

    #[test]
    fn a_command_line_is_its_arguments_parted_by_spaces() {
        assert_eq!(
            command(b"/usr/bin/foot\0--server\0--log-level=warning\0"),
            "/usr/bin/foot --server --log-level=warning"
        );
    }

    #[test]
    fn a_command_line_rewritten_by_its_program_is_kept_as_it_says() {
        assert_eq!(command(b"sshd: rafal [priv]"), "sshd: rafal [priv]");
    }

    #[test]
    fn a_command_line_is_cleaned_of_control_and_format_characters() {
        assert_eq!(
            command(b"sh\0-c\0echo\x1b[2J\xe2\x80\xae done\n\0"),
            "sh -c echo[2J done"
        );
    }

    #[test]
    fn a_kernel_thread_has_no_command_line() {
        assert_eq!(command(b""), "");
    }

    #[test]
    fn a_statm_says_the_pages_held_in_memory() {
        assert_eq!(resident(b"2576 1234 900 200 0 400 0\n"), Some(1234));
        assert_eq!(resident(b"2576\n"), None);
        assert_eq!(resident(b"2576 lots 900\n"), None);
    }

    const PROC_STAT: &[u8] = b"cpu  100 20 30 1000 50 5 6 7 0 0
cpu0 50 10 15 500 25 2 3 4 0 0
cpu1 50 10 15 500 25 3 3 3 0 0
intr 12345 0 0
ctxt 99999
btime 1764979200
processes 4242
procs_running 3
procs_blocked 1
softirq 1 2 3
";

    #[test]
    fn what_the_kernel_counts_of_its_work_is_read_from_its_stat() {
        assert_eq!(
            activity(PROC_STAT),
            Activity {
                switches: Some(99_999),
                interrupts: Some(12_345),
                forks: Some(4242),
                running: Some(3),
                blocked: Some(1),
            }
        );
    }

    #[test]
    fn what_the_kernel_counts_of_its_work_not_understood_is_absent() {
        assert_eq!(
            activity(b"ctxt x\nintr\nprocesses -1\nprocs_running 2\nprocs_blocked 1.5\n"),
            Activity {
                running: Some(2),
                ..Activity::default()
            }
        );
        assert_eq!(activity(b""), Activity::default());
    }

    #[test]
    fn the_processors_times_are_read_as_busy_and_idle_for_all_and_each_core() {
        assert_eq!(
            processor(PROC_STAT),
            Some(Processor {
                all: Times {
                    busy: 168,
                    idle: 1050
                },
                cores: vec![
                    Core {
                        number: 0,
                        value: Times {
                            busy: 84,
                            idle: 525
                        }
                    },
                    Core {
                        number: 1,
                        value: Times {
                            busy: 84,
                            idle: 525
                        }
                    }
                ],
                booted: Some(1_764_979_200),
            })
        );
    }

    #[test]
    fn each_core_is_read_by_its_own_number_with_one_offline_between_others() {
        let read = processor(b"cpu 3 0 0 3\ncpu0 1 0 0 1\ncpu1 1 0 0 1\ncpu3 1 0 0 1\n");
        let numbers: Vec<_> = read
            .iter()
            .flat_map(|read| &read.cores)
            .map(|core| core.number)
            .collect();
        assert_eq!(numbers, [0, 1, 3]);
    }

    #[test]
    fn an_old_kernel_with_four_times_a_processor_is_read_and_no_boot_is_none() {
        assert_eq!(
            processor(b"cpu 1 2 3 4\n"),
            Some(Processor {
                all: Times { busy: 6, idle: 4 },
                cores: Vec::new(),
                booted: None,
            })
        );
    }

    #[test]
    fn the_processors_times_not_understood_are_left_out() {
        assert_eq!(processor(b"intr 1\n"), None);
        assert_eq!(processor(b"cpu 1 2 3\n"), None);
        assert_eq!(processor(b"cpu 1 2 x 4\n"), None);
        assert_eq!(
            processor(b"cpu 1 2 3 4\ncpu0 1 2\ncpux 1 2 3 4\ncpu-1 1 2 3 4\ncpu2 1 2 3 4\n").map(
                |read| read
                    .cores
                    .iter()
                    .map(|core| core.number)
                    .collect::<Vec<_>>()
            ),
            Some(vec![2])
        );
    }

    #[test]
    fn users_are_named_from_the_password_file_and_the_first_name_of_a_number_wins() {
        let mut users = Users::parse(
            b"root:x:0:0:root:/root:/bin/bash\n\
              rafal:x:1000:1000:Rafal,,,:/home/rafal:/usr/bin/fish\n\
              toor:x:0:0::/root:/bin/sh\n",
        );
        assert_eq!(&*users.name(0), "root");
        assert_eq!(&*users.name(1000), "rafal");
    }

    #[test]
    fn a_user_not_in_the_password_file_is_named_by_number() {
        let mut users = Users::parse(b"root:x:0:0::/root:/bin/sh\n");
        assert_eq!(&*users.name(1234), "1234");
        assert_eq!(&*users.name(1234), "1234");
    }

    #[test]
    fn lines_of_the_password_file_not_understood_are_left_out_and_names_cleaned() {
        let mut users = Users::parse(
            b"\n+::::::\n:x:5:5::/:/bin/sh\nbroken\nev\x1b[1mil:x:7:7::/:/bin/sh\nnobody:x:x:0::/:/\n",
        );
        assert_eq!(&*users.name(5), "5");
        assert_eq!(&*users.name(7), "ev[1mil");
    }

    #[test]
    fn the_load_averages_are_the_first_three_figures() {
        assert_eq!(
            load(b"1.92 2.20 2.24 2/1169 2658693\n"),
            Some(Load {
                one: 1.92,
                five: 2.2,
                fifteen: 2.24
            })
        );
    }

    #[test]
    fn load_averages_not_understood_are_left_out() {
        assert_eq!(load(b""), None);
        assert_eq!(load(b"1.92\n"), None);
        assert_eq!(load(b"1.92 2.20\n"), None);
        assert_eq!(load(b"1.92 x 2.24 2/1169 1\n"), None);
        assert_eq!(load(b"nan 2.20 2.24 2/1169 1\n"), None);
        assert_eq!(load(b"1.92 2.20 inf 2/1169 1\n"), None);
    }

    const MEMINFO: &[u8] = b"MemTotal:       16053536 kB
MemFree:         2010548 kB
MemAvailable:   11131276 kB
Buffers:             316 kB
Cached:          9348124 kB
SwapCached:       440620 kB
Dirty:              1872 kB
Writeback:             4 kB
Shmem:           1563900 kB
SReclaimable:     652756 kB
SUnreclaim:       211584 kB
SwapTotal:      16445436 kB
SwapFree:       14560472 kB
HugePages_Total:       0
";

    #[test]
    fn memory_and_swap_are_read_in_bytes() {
        assert_eq!(
            memory(MEMINFO),
            Memory {
                total: Some(16_053_536 * 1024),
                available: Some(11_131_276 * 1024),
                swap_total: Some(16_445_436 * 1024),
                swap_free: Some(14_560_472 * 1024),
                parts: Parts {
                    cached: Some(9_348_124 * 1024),
                    buffers: Some(316 * 1024),
                    dirty: Some(1872 * 1024),
                    writeback: Some(4 * 1024),
                    shared: Some(1_563_900 * 1024),
                    reclaimable: Some(652_756 * 1024),
                },
            }
        );
    }

    #[test]
    fn memory_not_said_or_not_understood_is_absent() {
        assert_eq!(
            memory(
                b"MemTotal: 100 kB\nMemAvailable: lots kB\nSwapFree:\nSwapTotalish: 5 kB\n\
                  Dirty: x kB\nShmem: 1 kB\n"
            ),
            Memory {
                total: Some(102_400),
                parts: Parts {
                    shared: Some(1024),
                    ..Parts::default()
                },
                ..Memory::default()
            }
        );
        assert_eq!(memory(b""), Memory::default());
    }

    #[test]
    fn paging_is_counted_in_pages_and_faults_and_ended_programs_as_they_are() {
        assert_eq!(
            paging(
                b"nr_free_pages 418395\npswpin 2474217\npswpout 3141893\npgfault 9\n\
                  pgmajfault 6462003\noom_kill 0\n"
            ),
            Paging {
                swapped_in: Some(2_474_217),
                swapped_out: Some(3_141_893),
                major_faults: Some(6_462_003),
                oom_kills: Some(0),
            }
        );
    }

    #[test]
    fn paging_not_said_or_not_understood_is_absent() {
        assert_eq!(
            paging(b"pswpin x\npswpout\npgmajfault -1\noom_kill 1\n"),
            Paging {
                oom_kills: Some(1),
                ..Paging::default()
            }
        );
        assert_eq!(paging(b""), Paging::default());
    }

    #[test]
    fn the_time_since_the_machine_started_is_the_first_figure_of_its_uptime() {
        assert_eq!(
            uptime(b"439770.5 2009060.13\n"),
            Some(Duration::from_millis(439_770_500))
        );
        let read: Vec<_> = [
            &b""[..],
            b"x 1.0\n",
            b"-1.0 1.0\n",
            b"inf 1.0\n",
            b"1e300 1.0\n",
        ]
        .into_iter()
        .map(uptime)
        .collect();
        assert_eq!(read, [None; 5]);
    }

    #[test]
    fn the_open_files_are_those_given_out_and_not_free_of_the_most_there_may_be() {
        assert_eq!(
            files(b"8964\t0\t9223372036854775807\n"),
            Some(Files {
                open: 8964,
                most: 9_223_372_036_854_775_807
            })
        );
        assert_eq!(
            files(b"100\t30\t500\n"),
            Some(Files {
                open: 70,
                most: 500
            })
        );
        assert_eq!(
            files(b"100\t300\t500\n").map(|files| files.open),
            Some(0),
            "more free than given out is none open"
        );
        let read: Vec<_> = [&b""[..], b"x 0 5\n", b"1 x 5\n", b"1 0\n", b"1 0 x\n"]
            .into_iter()
            .map(files)
            .collect();
        assert_eq!(read, [None; 5]);
    }

    #[test]
    fn a_figure_of_memory_too_large_to_count_in_bytes_is_absent() {
        assert_eq!(memory(b"MemTotal: 18446744073709551615 kB\n").total, None);
    }

    #[test]
    fn pressure_is_the_share_of_the_last_ten_seconds_held_up() {
        assert_eq!(
            pressure(
                b"some avg10=61.00 avg60=56.51 avg300=55.23 total=240222207044\n\
                  full avg10=55.75 avg60=51.13 avg300=48.77 total=210573734558\n"
            ),
            Some(Pressure {
                some: 0.61,
                full: Some(0.5575)
            })
        );
    }

    #[test]
    fn pressure_on_the_processor_of_an_older_kernel_has_no_full_line() {
        assert_eq!(
            pressure(b"some avg10=1.50 avg60=0.01 avg300=0.46 total=12873945056\n"),
            Some(Pressure {
                some: 0.015,
                full: None
            })
        );
    }

    #[test]
    fn pressure_not_understood_is_left_out() {
        assert_eq!(pressure(b""), None);
        assert_eq!(
            pressure(b"full avg10=1.00 avg60=0.00 avg300=0.00 total=0\n"),
            None
        );
        assert_eq!(pressure(b"some avg60=1.00 total=0\n"), None);
        assert_eq!(pressure(b"some avg10=lots avg60=1.00\n"), None);
        assert_eq!(pressure(b"some avg10=NaN avg60=1.00\n"), None);
        assert_eq!(
            pressure(b"some avg10=2.00 total=0\nfull avg10=x total=0\n"),
            Some(Pressure {
                some: 0.02,
                full: None
            })
        );
    }

    fn traffic(name: &str, inward: u64, outward: u64) -> Traffic<u64> {
        Traffic {
            name: Arc::from(name),
            inward,
            outward,
        }
    }

    #[test]
    fn disks_have_read_and_written_their_sectors_of_512_bytes() {
        let read = disks(
            b" 259       0 nvme0n1 6975856 572273 638873181 2659004 11747317 2734306 2165067327 118754474 0 4457896 121931760 0 0 0 0 85574 518280
 254       0 dm-0 7543423 0 638769869 5003776 14481503 0 2165066701 4136474996 0 5749416 4141478772 0 0 0 0 0 0
   8       0 sda 1 0 2 0 3 0 4 0 0 0 0
",
        );
        assert_eq!(
            read,
            [
                traffic("nvme0n1", 638_873_181 * 512, 2_165_067_327 * 512),
                traffic("dm-0", 638_769_869 * 512, 2_165_066_701 * 512),
                traffic("sda", 1024, 2048),
            ]
        );
    }

    #[test]
    fn disks_have_been_busy_and_waited_for_the_input_and_output_they_completed() {
        let read = disk_times(
            b" 259       0 nvme0n1 6975856 572273 638873181 2659004 11747317 2734306 2165067327 118754474 0 4457896 121931760 0 0 0 0 85574 518280
   8       0 sda 1 0 2 0 3 0 4 0 0 0 0
",
        );
        assert_eq!(
            read,
            [
                DiskTimes {
                    name: Arc::from("nvme0n1"),
                    completed: 6_975_856 + 11_747_317,
                    busy: 4_457_896,
                    waited: 121_931_760,
                },
                DiskTimes {
                    name: Arc::from("sda"),
                    completed: 4,
                    busy: 0,
                    waited: 0,
                },
            ]
        );
    }

    #[test]
    fn times_of_the_disks_not_understood_are_left_out_and_names_cleaned() {
        let read = disk_times(
            b"8 0 sda 1 0 2 0 3 0 4 0 0 0\n\
              8 1 sdb x 0 2 0 3 0 4 0 0 0 0\n\
              8 2 sdc 1 0 2 0 y 0 4 0 0 0 0\n\
              8 3 sdd 1 0 2 0 3 0 4 0 0 z 0\n\
              8 4 sde 1 0 2 0 3 0 4 0 0 0 w\n\
              8 5\n\
              8 6 s\x1b[1mf 18446744073709551615 0 2 0 1 0 4 0 0 7 9\n",
        );
        assert_eq!(
            read,
            [DiskTimes {
                name: Arc::from("s[1mf"),
                completed: u64::MAX,
                busy: 7,
                waited: 9,
            }]
        );
    }

    #[test]
    fn lines_of_the_disks_not_understood_are_left_out_and_names_cleaned() {
        let read = disks(
            b"8 0 sda 1 0 2 0 3 0\n\
              8 1 sdb 1 0 x 0 3 0 4\n\
              8 2 sdc 1 0 2 0 3 0 y\n\
              8 3\n\
              \n\
              8 4 s\x1b[1md 1 0 2 0 3 0 4 0 0 0 0\n\
              8 5 sde 1 0 18446744073709551615 0 3 0 4 0 0 0 0\n",
        );
        assert_eq!(read, [traffic("s[1md", 1024, 2048)]);
    }

    const NET_DEV: &[u8] = b"Inter-|   Receive                                                |  Transmit
 face |bytes    packets errs drop fifo frame compressed multicast|bytes    packets errs drop fifo colls carrier compressed
    lo: 19269337  320531    0    0    0     0          0         0 19269337  320531    0    0    0     0       0          0
enp0s31f6:       0       0    0    0    0     0          0         0        0       0    0    0    0     0       0          0
wlp0s20f3: 378490992 1405534    0    3    0     0          0         0 815750008 1108187    0   22    0     0       0          0
  eth1:12345678901 1 0 0 0 0 0 0 42 1 0 0 0 0 0 0
";

    #[test]
    fn interfaces_have_received_and_sent_bytes_and_the_loopback_is_left_out() {
        assert_eq!(
            interfaces(NET_DEV),
            [
                traffic("enp0s31f6", 0, 0),
                traffic("wlp0s20f3", 378_490_992, 815_750_008),
                traffic("eth1", 12_345_678_901, 42),
            ]
        );
    }

    #[test]
    fn lines_of_the_interfaces_not_understood_are_left_out_and_names_cleaned() {
        assert_eq!(
            interfaces(
                b"no colon here\n\
                  eth0: 1 2 3 4 5 6 7 8\n\
                  eth1: x 2 3 4 5 6 7 8 9\n\
                  eth2: 1 2 3 4 5 6 7 8 y\n\
                  ev\x1b]0;il: 1 2 3 4 5 6 7 8 9\n"
            ),
            [traffic("ev]0;il", 1, 9)]
        );
    }

    fn faulted(name: &str, errors: (u64, u64), drops: (u64, u64)) -> Faults<u64> {
        Faults {
            name: Arc::from(name),
            inward_errors: errors.0,
            outward_errors: errors.1,
            inward_drops: drops.0,
            outward_drops: drops.1,
        }
    }

    #[test]
    fn interfaces_have_had_errors_and_dropped_packets_each_way_and_the_loopback_is_left_out() {
        assert_eq!(
            faults(NET_DEV),
            [
                faulted("enp0s31f6", (0, 0), (0, 0)),
                faulted("wlp0s20f3", (0, 0), (3, 22)),
                faulted("eth1", (0, 0), (0, 0)),
            ]
        );
        assert_eq!(
            faults(b"eth0: 0 0 1 2 0 0 0 0 0 0 3 4 0 0 0 0\n"),
            [faulted("eth0", (1, 3), (2, 4))]
        );
    }

    #[test]
    fn faults_of_the_interfaces_not_understood_are_left_out_and_names_cleaned() {
        assert_eq!(
            faults(
                b"no colon here\n\
                  eth0: 1 2 x 4 5 6 7 8 9 10 11 12\n\
                  eth1: 1 2 3 x 5 6 7 8 9 10 11 12\n\
                  eth2: 1 2 3 4 5 6 7 8 9 10 x 12\n\
                  eth3: 1 2 3 4 5 6 7 8 9 10 11 x\n\
                  eth4: 1 2 3 4 5 6 7 8 9 10 11\n\
                  ev\x1b]0;il: 1 2 3 4 5 6 7 8 9 10 11 12\n"
            ),
            [faulted("ev]0;il", (3, 11), (4, 12))]
        );
    }

    #[test]
    fn a_zram_says_what_it_holds_and_what_that_takes_compressed() {
        assert_eq!(
            zram(b"   4096     1024     8192        0     8192        0        0        0\n"),
            Some((4096, 1024))
        );
        let read: Vec<_> = [&b""[..], b"4096\n", b"x 1024\n", b"4096 -1\n"]
            .into_iter()
            .map(zram)
            .collect();
        assert_eq!(read, [None; 4]);
    }

    #[test]
    fn a_value_of_the_kernel_is_the_first_word_of_its_file() {
        assert_eq!(value::<u64>(b"17168000\n"), Some(17_168_000));
        assert_eq!(value::<i64>(b"-42000\n"), Some(-42_000));
        assert_eq!(value::<u64>(b"\n"), None);
        assert_eq!(value::<u64>(b"lots\n"), None);
    }

    #[test]
    fn a_word_of_the_kernel_is_its_file_cleaned_without_the_line_end() {
        assert_eq!(text(b"Package id 0\n").as_deref(), Some("Package id 0"));
        assert_eq!(
            text(b"ev\x1b[1mil\xe2\x80\xae\n").as_deref(),
            Some("ev[1mil")
        );
        assert_eq!(text(b" \n").as_deref(), None);
        assert_eq!(text(b"\x1b\n").as_deref(), None);
    }

    #[test]
    fn a_battery_says_what_it_is_doing_in_one_of_four_words() {
        let read: Vec<_> = [
            &b"Charging\n"[..],
            b"Discharging\n",
            b"Not charging\n",
            b"Full\n",
            b"Unknown\n",
            b"charging\n",
            b"",
        ]
        .into_iter()
        .map(status)
        .collect();
        assert_eq!(
            read,
            [
                Some(Status::Charging),
                Some(Status::Discharging),
                Some(Status::NotCharging),
                Some(Status::Full),
                None,
                None,
                None
            ]
        );
    }
}
