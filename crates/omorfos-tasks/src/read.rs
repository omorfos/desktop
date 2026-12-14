//! Reading the system: the files of `/proc` and `/sys`, and the password
//! file, under a root given to the reader.

use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rustix::process::Pid;

use crate::parse::{self, Users};
use crate::process::{Id, Process, Reading};

mod system;

/// The most of any one file of a process that is read. The files the
/// kernel writes of a process are shorter but for its command line, which
/// a program may make as long as it likes; the rest of it is not shown.
const LONGEST: u64 = 4096;

/// How long a tick of this machine's processor clock is, and how large a
/// page of its memory: what the model needs to make figures of a reading.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Units {
    /// The ticks of the processor's clock in a second, as `/proc` counts
    /// the time a process has run.
    pub ticks_per_second: u64,
    /// The bytes of a page of memory, as `/proc` counts what a process
    /// holds.
    pub page_size: u64,
}

impl Units {
    /// The units of the machine this runs on.
    #[must_use]
    pub fn of_this_machine() -> Self {
        Self {
            ticks_per_second: rustix::param::clock_ticks_per_second(),
            page_size: rustix::param::page_size() as u64,
        }
    }
}

/// Reads the processes of the system, and its figures, under a root: `/`
/// on a running system, a tree of a test's own in the tests.
///
/// What it reads with is kept from one reading to the next, so that a
/// reading allocates only what it hands back.
#[derive(Debug)]
pub struct Reader {
    root: PathBuf,
    proc: PathBuf,
    sys: PathBuf,
    passwd: PathBuf,
    /// The directory of the process or the device being read, and its file
    /// being read.
    directory: PathBuf,
    path: PathBuf,
    /// What the file being read says.
    buffer: Vec<u8>,
    /// The processes listed, by number and by the name of their directory.
    listed: Vec<(Pid, OsString)>,
    users: Users,
    /// When the password file was last changed, and how long it was, when
    /// it was read: it is read again only once either changes.
    seen: Option<(Option<SystemTime>, u64)>,
}

impl Reader {
    /// A reader of the system under `root`.
    pub fn new(root: impl Into<PathBuf>) -> Self {
        let root = root.into();
        Self {
            proc: root.join("proc"),
            sys: root.join("sys"),
            passwd: root.join("etc/passwd"),
            root,
            directory: PathBuf::new(),
            path: PathBuf::new(),
            buffer: Vec::new(),
            listed: Vec::new(),
            users: Users::default(),
            seen: None,
        }
    }

    /// The root it reads under.
    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Every process running now, in the order of their numbers.
    ///
    /// A process that ends while it is read, or whose files say what is not
    /// understood, is left out.
    ///
    /// # Errors
    ///
    /// Where the processes cannot be listed at all, as with no `proc` under
    /// the root.
    pub fn read(&mut self) -> io::Result<Reading> {
        self.listed.clear();
        let listed = &mut self.listed;
        fs::read_dir(&self.proc).and_then(|mut entries| {
            entries.try_for_each(|entry| {
                entry.map(|entry| {
                    let name = entry.file_name();
                    listed.extend(number(&name).map(|pid| (pid, name)));
                })
            })
        })?;
        self.listed
            .sort_unstable_by_key(|&(pid, _)| pid.as_raw_nonzero());
        self.refresh_users();
        let listed = std::mem::take(&mut self.listed);
        let mut processes = Vec::with_capacity(listed.len());
        processes.extend(
            listed
                .iter()
                .filter_map(|(pid, name)| self.process(*pid, name)),
        );
        self.listed = listed;
        Ok(Reading { processes })
    }

    /// Reads the password file again if it changed since it was last read.
    fn refresh_users(&mut self) {
        let seen = fs::metadata(&self.passwd)
            .ok()
            .map(|about| (about.modified().ok(), about.len()));
        if seen != self.seen {
            let read = fs::read(&self.passwd);
            // One that could not be read is not taken to have been, and is
            // tried again at the next reading; meanwhile, the names read
            // last are kept.
            self.seen = seen.filter(|_| read.is_ok());
            if let Ok(text) = read {
                self.users = Users::parse(&text);
            }
        }
    }

    /// Process `pid`, in the directory `name`, or `None` where it ended
    /// meanwhile or one of its files is not understood.
    fn process(&mut self, pid: Pid, name: &OsStr) -> Option<Process> {
        self.directory.clone_from(&self.proc);
        self.directory.push(name);
        let stat = parse::stat(self.file("stat")?)?;
        let user = parse::user(self.file("status")?)?;
        let cmdline = self.file("cmdline")?;
        let command = parse::command(cmdline);
        let name = parse::whole_name(stat.name, stat.cut, cmdline);
        let resident = parse::resident(self.file("statm")?)?;
        let number = pid.as_raw_nonzero().get();
        Some(Process {
            id: Id::of(pid, stat.start),
            kernel: (number == 2 || stat.parent == 2) && command.is_empty(),
            parent: stat.parent,
            name,
            command,
            user: self.users.name(user),
            ticks: stat.ticks,
            threads: stat.threads,
            resident,
        })
    }

    /// What the file `name` of the process or device being read says, up
    /// to [`LONGEST`] bytes, or `None` where it cannot be read, as once the
    /// process has ended.
    fn file(&mut self, name: &str) -> Option<&[u8]> {
        self.path.clone_from(&self.directory);
        self.path.push(name);
        contents(&self.path, &mut self.buffer, LONGEST)
    }
}

/// What the file at `path` says, up to `longest` bytes, read into `buffer`;
/// or `None` where it cannot be read.
fn contents<'a>(path: &Path, buffer: &'a mut Vec<u8>, longest: u64) -> Option<&'a [u8]> {
    buffer.clear();
    File::open(path)
        .and_then(|file| file.take(longest).read_to_end(buffer))
        .ok()
        .map(|_| buffer.as_slice())
}

/// The process a directory of `/proc` is of, if it is of one: a name of
/// decimal digits alone, of a number above zero.
fn number(name: &OsStr) -> Option<Pid> {
    name.to_str()
        .filter(|name| name.bytes().all(|byte| byte.is_ascii_digit()))
        .and_then(|name| name.parse::<i32>().ok())
        .and_then(Pid::from_raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::time::Duration;

    /// What a test's process is: its number, name, parent, ticks run,
    /// threads, start, effective user, command line and pages held.
    struct Made<'a> {
        number: i32,
        name: &'a str,
        parent: i32,
        ticks: u64,
        threads: u32,
        start: u64,
        user: u32,
        cmdline: &'a [u8],
        resident: u64,
    }

    impl Made<'_> {
        fn of(number: i32) -> Self {
            Made {
                number,
                name: "sleep",
                parent: 1,
                ticks: 30,
                threads: 1,
                start: 1000,
                user: 1000,
                cmdline: b"sleep\x00100\x00",
                resident: 64,
            }
        }
    }

    /// Writes the files of `made` under `root`, as Linux has them.
    fn make(root: &Path, made: &Made) {
        let directory = root.join("proc").join(made.number.to_string());
        fs::create_dir_all(&directory).unwrap();
        fs::write(
            directory.join("stat"),
            format!(
                "{} ({}) S {} 1 1 0 -1 0 0 0 0 0 {} 0 0 0 20 0 {} 0 {} 0 0\n",
                made.number, made.name, made.parent, made.ticks, made.threads, made.start
            ),
        )
        .unwrap();
        fs::write(
            directory.join("status"),
            format!("Name:\t{}\nUid:\t5\t{}\t5\t5\n", made.name, made.user),
        )
        .unwrap();
        fs::write(directory.join("cmdline"), made.cmdline).unwrap();
        fs::write(
            directory.join("statm"),
            format!("100 {} 10 1 0 5 0\n", made.resident),
        )
        .unwrap();
    }

    fn root() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("proc")).unwrap();
        fs::create_dir_all(root.path().join("etc")).unwrap();
        fs::write(
            root.path().join("etc/passwd"),
            "root:x:0:0::/root:/bin/sh\nrafal:x:1000:1000::/home/rafal:/bin/sh\n",
        )
        .unwrap();
        root
    }

    fn numbers(reading: &Reading) -> Vec<i32> {
        reading
            .processes
            .iter()
            .map(|process| process.id.number())
            .collect()
    }

    #[test]
    fn each_process_is_read_in_the_order_of_its_number() {
        let root = root();
        make(root.path(), &Made::of(300));
        make(
            root.path(),
            &Made {
                name: "foot",
                parent: 300,
                ticks: 7,
                threads: 12,
                start: 2000,
                user: 0,
                cmdline: b"foot\x00--server\x00",
                resident: 2,
                ..Made::of(41)
            },
        );
        let reading = Reader::new(root.path()).read().unwrap();
        assert_eq!(
            reading.processes,
            [
                Process {
                    id: Id::new(41, 2000).unwrap(),
                    parent: 300,
                    name: "foot".to_owned(),
                    command: "foot --server".to_owned(),
                    user: Arc::from("root"),
                    ticks: 7,
                    threads: 12,
                    resident: 2,
                    kernel: false,
                },
                Process {
                    id: Id::new(300, 1000).unwrap(),
                    parent: 1,
                    name: "sleep".to_owned(),
                    command: "sleep 100".to_owned(),
                    user: Arc::from("rafal"),
                    ticks: 30,
                    threads: 1,
                    resident: 64,
                    kernel: false,
                },
            ]
        );
    }

    #[test]
    fn a_name_the_kernel_cut_is_the_whole_program_its_command_line_starts_with() {
        let root = root();
        for made in [
            // Cut to 15 bytes, of the program the command line names.
            Made {
                name: "omorfos-recordi",
                cmdline: b"/usr/local/bin/omorfos-recording\x00--quiet\x00",
                ..Made::of(10)
            },
            // Of 15 bytes, and not of the program the command line names.
            Made {
                name: "Isolated Web Co",
                cmdline: b"/usr/lib/firefox-esr/firefox-esr\x00-contentproc\x00",
                ..Made::of(11)
            },
            // Shorter, and so whole.
            Made {
                name: "omorfos",
                cmdline: b"/usr/bin/omorfos-session\x00",
                ..Made::of(12)
            },
            // Cut, with no command line.
            Made {
                name: "kworker/u16:2-e",
                cmdline: b"",
                ..Made::of(13)
            },
            // Cut, with a command line its program wrote over, as one line.
            Made {
                name: "abcdefghijklmno",
                cmdline: b"abcdefghijklmnopq: serving",
                ..Made::of(14)
            },
        ] {
            make(root.path(), &made);
        }
        let reading = Reader::new(root.path()).read().unwrap();
        let names: Vec<&str> = reading
            .processes
            .iter()
            .map(|process| process.name.as_str())
            .collect();
        assert_eq!(
            names,
            [
                "omorfos-recording",
                "Isolated Web Co",
                "omorfos",
                "kworker/u16:2-e",
                "abcdefghijklmnopq:"
            ]
        );
    }

    #[test]
    fn the_kernels_threads_are_marked_and_a_process_not_yet_waited_for_is_not() {
        let root = root();
        let threads = Made {
            cmdline: b"",
            ..Made::of(2)
        };
        make(
            root.path(),
            &Made {
                parent: 0,
                ..threads
            },
        );
        make(
            root.path(),
            &Made {
                parent: 2,
                ..Made {
                    number: 3,
                    ..threads
                }
            },
        );
        make(
            root.path(),
            &Made {
                parent: 2,
                ..Made::of(4)
            },
        );
        make(
            root.path(),
            &Made {
                number: 5,
                ..threads
            },
        );
        let reading = Reader::new(root.path()).read().unwrap();
        let kernel: Vec<_> = reading
            .processes
            .iter()
            .map(|process| (process.id.number(), process.kernel))
            .collect();
        assert_eq!(kernel, [(2, true), (3, true), (4, false), (5, false)]);
    }

    #[test]
    fn only_numbers_above_zero_are_read_as_processes() {
        let root = root();
        for number in [7, 0] {
            make(root.path(), &Made::of(number));
        }
        for name in ["self", "+7", "-7", "7a", "99999999999"] {
            let directory = root.path().join("proc").join(name);
            fs::create_dir_all(&directory).unwrap();
            for file in ["stat", "status", "cmdline", "statm"] {
                fs::copy(root.path().join("proc/7").join(file), directory.join(file)).unwrap();
            }
        }
        fs::write(root.path().join("proc/uptime"), "1.0 1.0\n").unwrap();
        fs::write(root.path().join("proc/8"), "not a process\n").unwrap();
        let reading = Reader::new(root.path()).read().unwrap();
        assert_eq!(numbers(&reading), [7]);
    }

    #[test]
    fn a_process_that_ended_meanwhile_or_reads_wrongly_is_left_out() {
        let root = root();
        for number in 10..=19 {
            make(root.path(), &Made::of(number));
        }
        let proc = root.path().join("proc");
        fs::remove_file(proc.join("11/stat")).unwrap();
        fs::write(proc.join("12/stat"), "12 (cut) S\n").unwrap();
        fs::remove_file(proc.join("13/status")).unwrap();
        fs::write(proc.join("14/status"), "Name:\tx\n").unwrap();
        fs::remove_file(proc.join("15/cmdline")).unwrap();
        fs::remove_file(proc.join("16/statm")).unwrap();
        fs::write(proc.join("17/statm"), "100\n").unwrap();
        fs::remove_file(proc.join("18/stat")).unwrap();
        fs::create_dir(proc.join("18/stat")).unwrap();
        fs::remove_dir_all(proc.join("19")).unwrap();
        let reading = Reader::new(root.path()).read().unwrap();
        assert_eq!(numbers(&reading), [10]);
    }

    #[test]
    fn a_long_command_line_is_read_only_so_far() {
        let root = root();
        let long = vec![b'a'; 10_000];
        make(
            root.path(),
            &Made {
                cmdline: &long,
                ..Made::of(7)
            },
        );
        let reading = Reader::new(root.path()).read().unwrap();
        assert_eq!(reading.processes[0].command.len(), 4096);
    }

    #[test]
    fn a_root_whose_processes_cannot_be_listed_is_an_error() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(
            Reader::new(root.path()).read().unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
        fs::write(root.path().join("proc"), "").unwrap();
        assert_eq!(
            Reader::new(root.path()).read().unwrap_err().kind(),
            io::ErrorKind::NotADirectory
        );
    }

    #[test]
    fn without_a_password_file_users_are_named_by_number() {
        let root = root();
        fs::remove_file(root.path().join("etc/passwd")).unwrap();
        make(root.path(), &Made::of(7));
        let reading = Reader::new(root.path()).read().unwrap();
        assert_eq!(&*reading.processes[0].user, "1000");
    }

    /// Writes `text` as the password file, changed at `when`.
    fn passwd(root: &Path, text: &str, when: SystemTime) {
        let path = root.join("etc/passwd");
        fs::write(&path, text).unwrap();
        File::options()
            .write(true)
            .open(path)
            .unwrap()
            .set_modified(when)
            .unwrap();
    }

    #[test]
    fn the_password_file_is_read_again_only_once_it_has_changed() {
        let root = root();
        make(root.path(), &Made::of(7));
        let then = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);
        passwd(root.path(), "alice:x:1000:1000::/:/\n", then);
        let mut reader = Reader::new(root.path());
        let user = |reader: &mut Reader| Arc::clone(&reader.read().unwrap().processes[0].user);
        assert_eq!(&*user(&mut reader), "alice");
        passwd(root.path(), "carol:x:1000:1000::/:/\n", then);
        assert_eq!(&*user(&mut reader), "alice", "the same time and length");
        passwd(
            root.path(),
            "carol:x:1000:1000::/:/\n",
            then + Duration::from_secs(1),
        );
        assert_eq!(&*user(&mut reader), "carol");
    }

    #[test]
    fn a_password_file_that_cannot_be_read_leaves_the_names_read_last() {
        let root = root();
        make(root.path(), &Made::of(7));
        let mut reader = Reader::new(root.path());
        let user = |reader: &mut Reader| Arc::clone(&reader.read().unwrap().processes[0].user);
        assert_eq!(&*user(&mut reader), "rafal");
        let path = root.path().join("etc/passwd");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(&*user(&mut reader), "rafal", "there but not to be read");
        fs::remove_dir(&path).unwrap();
        assert_eq!(&*user(&mut reader), "rafal", "gone");
    }

    #[test]
    fn a_password_file_that_could_not_be_read_is_read_again_at_the_next_reading() {
        let root = root();
        make(root.path(), &Made::of(7));
        let path = root.path().join("etc/passwd");
        let line = "alice:x:1000:1000::/:/\n";
        // There, but not to be read: a directory, with entries enough to be
        // said to be longer than the line, as an empty one is said to be
        // as long as nothing on some file systems.
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let longer = u64::try_from(line.len()).unwrap();
        let about = (0..1000)
            .map(|entry| {
                fs::write(path.join(format!("entry-{entry}")), "").unwrap();
                fs::metadata(&path).unwrap()
            })
            .find(|about| about.len() > longer)
            .expect("a directory said to be longer than a line");
        let mut reader = Reader::new(root.path());
        let user = |reader: &mut Reader| Arc::clone(&reader.read().unwrap().processes[0].user);
        assert_eq!(&*user(&mut reader), "1000");
        // A file in its place, changed when it was and as long: told apart
        // from it only by being read.
        fs::remove_dir_all(&path).unwrap();
        let length = usize::try_from(about.len()).unwrap();
        let text = format!("{line}{}\n", "#".repeat(length - line.len() - 1));
        passwd(root.path(), &text, about.modified().unwrap());
        assert_eq!(fs::metadata(&path).unwrap().len(), about.len());
        assert_eq!(&*user(&mut reader), "alice");
    }

    #[test]
    fn this_machines_clock_ticks_and_has_pages() {
        let units = Units::of_this_machine();
        assert!(units.ticks_per_second > 0);
        assert!(units.page_size.is_power_of_two());
        assert!(units.page_size >= 4096);
    }

    #[test]
    fn the_reader_says_its_root() {
        assert_eq!(Reader::new("/").root(), Path::new("/"));
    }
}
