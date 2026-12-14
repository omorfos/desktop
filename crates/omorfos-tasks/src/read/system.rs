//! Reading the system's figures: the files of `/proc` and `/sys` that say
//! what the machine is doing, under the reader's root.

use std::ffi::{OsStr, OsString};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use crate::parse;
use crate::system::{
    Battery, Card, Compressed, Core, Fan, Heat, Left, Pressures, Status, System, Usage,
};

use super::{Reader, contents};

impl Reader {
    /// What the system says now: the processor, memory and swap, the
    /// pressure on each, the disks and network interfaces, the heat of each
    /// sensor, the batteries and the graphics cards.
    ///
    /// A figure the machine does not say, or says in a form not understood,
    /// is absent; nothing is an error. Besides what it hands back, a reading
    /// allocates the names of a few dozen files of devices.
    pub fn system(&mut self) -> System {
        let (mut disks, mut disk_times) = self
            .whole("proc/diskstats")
            .map(|text| (parse::disks(text), parse::disk_times(text)))
            .unwrap_or_default();
        disks.retain(|disk| self.is_disk(&disk.name));
        disk_times.retain(|disk| self.is_disk(&disk.name));
        by_name(&mut disks, |disk| &disk.name);
        by_name(&mut disk_times, |disk| &disk.name);
        let (mut interfaces, mut faults) = self
            .whole("proc/net/dev")
            .map(|text| (parse::interfaces(text), parse::faults(text)))
            .unwrap_or_default();
        by_name(&mut interfaces, |interface| &interface.name);
        by_name(&mut faults, |interface| &interface.name);
        let (processor, activity) = self
            .whole("proc/stat")
            .map(|text| (parse::processor(text), parse::activity(text)))
            .unwrap_or_default();
        let (heat, fans) = self.sensors();
        System {
            heat,
            fans,
            frequencies: self.frequencies(),
            compressed: self.compressed(),
            processor,
            activity,
            paging: self
                .whole("proc/vmstat")
                .map(parse::paging)
                .unwrap_or_default(),
            uptime: self.whole("proc/uptime").and_then(parse::uptime),
            files: self.whole("proc/sys/fs/file-nr").and_then(parse::files),
            disk_times,
            faults,
            load: self.whole("proc/loadavg").and_then(parse::load),
            memory: self
                .whole("proc/meminfo")
                .map(parse::memory)
                .unwrap_or_default(),
            pressure: Pressures {
                processor: self.whole("proc/pressure/cpu").and_then(parse::pressure),
                memory: self.whole("proc/pressure/memory").and_then(parse::pressure),
                io: self.whole("proc/pressure/io").and_then(parse::pressure),
            },
            disks,
            interfaces,
            batteries: self.batteries(),
            cards: self.cards(),
        }
    }

    /// What the file at `relative` under the root says, whole, or `None`
    /// where it cannot be read. The kernel's files of the system are read
    /// whole, as they grow with the cores and the devices of the machine,
    /// and only the kernel writes them.
    fn whole(&mut self, relative: &str) -> Option<&[u8]> {
        self.path.clone_from(&self.root);
        self.path.push(relative);
        contents(&self.path, &mut self.buffer, u64::MAX)
    }

    /// Whether block device `name` is a disk of the machine: one of
    /// `/sys/block`, which partitions are not, with a device of its own.
    /// What is made of other disks (a mapping, as of an encrypted disk or
    /// of LVM, or a RAID) or of memory (a loop device, a RAM disk, zram) has
    /// none, so that what is read and written is counted once, where it
    /// reaches the hardware.
    fn is_disk(&mut self, name: &str) -> bool {
        if name.contains('/') {
            return false;
        }
        self.path.clone_from(&self.sys);
        self.path.push("block");
        self.path.push(name);
        self.path.push("device");
        self.path.exists()
    }

    /// The heat of each sensor of `/sys/class/hwmon` that has a name, and
    /// the speed of each fan, in the order of the sensors' numbers and
    /// then of their own.
    fn sensors(&mut self) -> (Vec<Heat>, Vec<Fan>) {
        let mut heat = Vec::new();
        let mut fans = Vec::new();
        let sensors = self.sys.join("class/hwmon");
        for sensor in numbered(&sensors, "hwmon", "") {
            self.directory.clone_from(&sensors);
            self.directory.push(format!("hwmon{sensor}"));
            let Some(name) = self.file("name").and_then(parse::text) else {
                continue;
            };
            let name: Arc<str> = Arc::from(name);
            for input in numbered(&self.directory, "temp", "_input") {
                let millidegrees = self
                    .file(&format!("temp{input}_input"))
                    .and_then(parse::value::<i64>);
                let label = self
                    .file(&format!("temp{input}_label"))
                    .and_then(parse::text);
                heat.extend(millidegrees.map(|millidegrees| Heat {
                    sensor: Arc::clone(&name),
                    label,
                    celsius: thousandths(millidegrees),
                }));
            }
            for input in numbered(&self.directory, "fan", "_input") {
                let rpm = self
                    .file(&format!("fan{input}_input"))
                    .and_then(parse::value::<u64>);
                let label = self
                    .file(&format!("fan{input}_label"))
                    .and_then(parse::text);
                fans.extend(rpm.map(|rpm| Fan {
                    sensor: Arc::clone(&name),
                    label,
                    rpm,
                }));
            }
        }
        (heat, fans)
    }

    /// How fast each core of `/sys/devices/system/cpu` runs now, in hertz,
    /// where its driver says, by its number: one offline says nothing.
    fn frequencies(&mut self) -> Vec<Core<f64>> {
        let cores = self.sys.join("devices/system/cpu");
        numbered(&cores, "cpu", "")
            .into_iter()
            .filter_map(|number| {
                self.directory.clone_from(&cores);
                self.directory.push(format!("cpu{number}"));
                let kilohertz = self
                    .file("cpufreq/scaling_cur_freq")
                    .and_then(parse::value::<u64>)?;
                Some(Core {
                    number,
                    value: float(kilohertz) * 1e3,
                })
            })
            .collect()
    }

    /// What each compressed RAM disk of `/sys/block` holds, in the order of
    /// their numbers.
    fn compressed(&mut self) -> Vec<Compressed> {
        let block = self.sys.join("block");
        numbered(&block, "zram", "")
            .into_iter()
            .filter_map(|number| {
                let name = format!("zram{number}");
                self.directory.clone_from(&block);
                self.directory.push(&name);
                let (original, compressed) = self.file("mm_stat").and_then(parse::zram)?;
                Some(Compressed {
                    name: Arc::from(name),
                    original,
                    compressed,
                })
            })
            .collect()
    }

    /// Each battery of `/sys/class/power_supply`, in the order of their
    /// names.
    fn batteries(&mut self) -> Vec<Battery> {
        let supplies = self.sys.join("class/power_supply");
        let mut names: Vec<_> = entries(&supplies).collect();
        names.sort_unstable();
        names
            .iter()
            .filter_map(|name| {
                self.directory.clone_from(&supplies);
                self.directory.push(name);
                self.battery(name)
            })
            .collect()
    }

    /// The supply being read, if it is a battery of the machine: of the
    /// type `Battery`, and not of a device, as a mouse or a keyboard says
    /// of its own (`scope` is `Device`).
    fn battery(&mut self, name: &OsStr) -> Option<Battery> {
        let kind = self.file("type").and_then(parse::text);
        let scope = self.file("scope").and_then(parse::text);
        if kind.as_deref() != Some("Battery") || scope.as_deref() == Some("Device") {
            return None;
        }
        let status = self.file("status").and_then(parse::status);
        let charge = self
            .file("capacity")
            .and_then(parse::value::<u8>)
            .map(|percent| f64::from(percent) / 100.0);
        let rate = self.power().map(|watts| {
            if status == Some(Status::Discharging) {
                -watts
            } else {
                watts
            }
        });
        Some(Battery {
            name: parse::name_of(name.as_bytes()),
            charge,
            status,
            rate,
            left: self.left(status),
        })
    }

    /// How long the battery being read has left, doing what `status` says,
    /// at the rate it goes now: from its energy, in microwatt-hours, and
    /// its power, in microwatts, or else its charge, in microampere-hours,
    /// and its current, in microamperes. A rate below zero, as some drivers
    /// say while it discharges, is taken as it is above.
    fn left(&mut self, status: Option<Status>) -> Option<Left> {
        let (now, full, rate) = self
            .store(["energy_now", "energy_full", "power_now"])
            .or_else(|| self.store(["charge_now", "charge_full", "current_now"]))?;
        let (amount, left): (u64, fn(Duration) -> Left) = match status? {
            Status::Discharging => (now, Left::ToEmpty),
            Status::Charging => (full?.saturating_sub(now), Left::ToFull),
            Status::NotCharging | Status::Full => return None,
        };
        // At a rate of nothing, the time is endless, or not a number, and
        // neither is a duration, as is one too long to hold.
        Duration::try_from_secs_f64(float(amount) / float(rate) * 3600.0)
            .ok()
            .map(left)
    }

    /// What the battery being read holds now, what it holds full, and the
    /// rate it goes at, from the files named so: `None` without what it
    /// holds now or its rate.
    fn store(&mut self, [now, full, rate]: [&str; 3]) -> Option<(u64, Option<u64>, u64)> {
        let now = self.file(now).and_then(parse::value::<u64>)?;
        let rate = self.file(rate).and_then(parse::value::<i64>)?;
        let full = self.file(full).and_then(parse::value::<u64>);
        Some((now, full, rate.unsigned_abs()))
    }

    /// The power the battery being read takes or gives, in watts, either
    /// way: from what it says of its power, in microwatts, or else of its
    /// current and its voltage, in microamperes and microvolts. Some
    /// drivers say these below zero while it discharges and some do not,
    /// so which way it goes is left to its status.
    fn power(&mut self) -> Option<f64> {
        self.file("power_now")
            .and_then(parse::value::<i64>)
            .map(millionths)
            .or_else(|| {
                let current = self.file("current_now").and_then(parse::value::<i64>);
                let voltage = self.file("voltage_now").and_then(parse::value::<i64>);
                current
                    .zip(voltage)
                    .map(|(current, voltage)| millionths(current) * millionths(voltage))
            })
    }

    /// Each graphics card of `/sys/class/drm` whose driver says its load,
    /// its memory or its frequency, in the order of their numbers.
    /// Connectors, as `card0-DP-1`, are not cards. A card asleep is left out
    /// rather than woken to be asked: an older driver wakes it to answer,
    /// and a card kept awake by being watched drains a battery.
    fn cards(&mut self) -> Vec<Card> {
        let cards = self.sys.join("class/drm");
        numbered(&cards, "card", "")
            .into_iter()
            .filter_map(|card| {
                let name = format!("card{card}");
                self.directory.clone_from(&cards);
                self.directory.push(&name);
                let asleep = self
                    .file("device/power/runtime_status")
                    .is_some_and(|status| status.trim_ascii_end() == b"suspended");
                if asleep {
                    return None;
                }
                let busy = self
                    .file("device/gpu_busy_percent")
                    .and_then(parse::value::<u8>)
                    .map(|percent| f64::from(percent) / 100.0);
                let used = self
                    .file("device/mem_info_vram_used")
                    .and_then(parse::value);
                let total = self
                    .file("device/mem_info_vram_total")
                    .and_then(parse::value);
                let memory = used.zip(total).map(|(used, total)| Usage { used, total });
                // Intel's i915 says it of the card, not of its device.
                let frequency = self
                    .file("gt_cur_freq_mhz")
                    .and_then(parse::value::<u32>)
                    .map(|megahertz| f64::from(megahertz) * 1e6);
                (busy.is_some() || memory.is_some() || frequency.is_some()).then(|| Card {
                    name: Arc::from(name),
                    busy,
                    memory,
                    frequency,
                })
            })
            .collect()
    }
}

/// The names of the entries of `directory`: none where it cannot be
/// listed, and an entry that cannot be read is left out.
fn entries(directory: &Path) -> impl Iterator<Item = OsString> {
    fs::read_dir(directory)
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name())
}

/// The numbers `n` of the entries of `directory` named
/// `<prefix><n><suffix>`, in order and each once.
fn numbered(directory: &Path, prefix: &str, suffix: &str) -> Vec<u32> {
    let mut numbers: Vec<u32> = entries(directory)
        .filter_map(|name| {
            name.to_str()?
                .strip_prefix(prefix)?
                .strip_suffix(suffix)?
                .parse()
                .ok()
        })
        .collect();
    numbers.sort_unstable();
    numbers.dedup();
    numbers
}

/// Puts devices in the order of their names, as `name` has each.
fn by_name<T>(devices: &mut [T], name: impl Fn(&T) -> &Arc<str>) {
    devices.sort_unstable_by(|left, right| name(left).cmp(name(right)));
}

/// A count the kernel writes, as a float.
fn float(value: u64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a frequency in kilohertz, or a battery's energy, charge or rate in millionths, \
                  is far below what a float holds exactly"
    )]
    let value = value as f64;
    value
}

/// A figure the kernel writes in thousandths, as of a degree.
fn thousandths(value: i64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a heat in thousandths of a degree is far below what a float holds exactly"
    )]
    let value = value as f64;
    value / 1e3
}

/// A figure the kernel writes in millionths, as of a watt, whichever its
/// sign.
fn millionths(value: i64) -> f64 {
    #[expect(
        clippy::cast_precision_loss,
        reason = "a battery's power, current or voltage in millionths is far below what a float \
                  holds exactly"
    )]
    let value = value.unsigned_abs() as f64;
    value / 1e6
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::{Processor, Times};
    use crate::system::{
        Activity, Battery, Card, Compressed, Core, DiskTimes, Fan, Faults, Files, Heat, Left, Load,
        Memory, Paging, Parts, Pressure, Pressures, Status, Traffic, Usage,
    };
    use std::fmt::Write;
    use std::path::Path;
    use std::time::Duration;

    /// Writes `text` at `relative` under `root`, making the directories it
    /// is in.
    fn write(root: &Path, relative: &str, text: &str) {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn traffic(name: &str, inward: u64, outward: u64) -> Traffic<u64> {
        Traffic {
            name: Arc::from(name),
            inward,
            outward,
        }
    }

    fn heat(sensor: &str, label: Option<&str>, celsius: f64) -> Heat {
        Heat {
            sensor: Arc::from(sensor),
            label: label.map(str::to_owned),
            celsius,
        }
    }

    /// A machine as this one is: a processor of two cores, memory, swap,
    /// pressure, a disk under a mapping of it, two interfaces and the
    /// loopback, sensors and fans, a battery and the mains, a graphics card
    /// whose driver says only its frequency, and compressed memory.
    fn machine() -> tempfile::TempDir {
        let root = tempfile::tempdir().unwrap();
        machine_proc(root.path());
        machine_sys(root.path());
        root
    }

    /// What [`machine`] says in `/proc`, under `at`.
    fn machine_proc(at: &Path) {
        write(
            at,
            "proc/stat",
            "cpu  100 20 30 1000 50 5 6 7 0 0\ncpu0 50 10 15 500 25 2 3 4 0 0\n\
             cpu1 50 10 15 500 25 3 3 3 0 0\nintr 900 1 2\nctxt 500\nbtime 1764979200\n\
             processes 70\nprocs_running 2\nprocs_blocked 1\n",
        );
        write(at, "proc/loadavg", "1.92 2.20 2.24 2/1169 2658693\n");
        write(
            at,
            "proc/meminfo",
            "MemTotal: 1000 kB\nMemAvailable: 600 kB\nCached: 300 kB\nDirty: 4 kB\n\
             SwapTotal: 200 kB\nSwapFree: 150 kB\n",
        );
        write(
            at,
            "proc/vmstat",
            "nr_free_pages 9\npswpin 10\npswpout 20\npgmajfault 30\noom_kill 1\n",
        );
        write(at, "proc/uptime", "100.5 300.0\n");
        write(at, "proc/sys/fs/file-nr", "1000\t0\t5000\n");
        write(
            at,
            "proc/pressure/cpu",
            "some avg10=1.00 avg60=0 avg300=0 total=0\n",
        );
        write(
            at,
            "proc/pressure/memory",
            "some avg10=2.00 avg60=0 avg300=0 total=0\nfull avg10=1.00 avg60=0 avg300=0 total=0\n",
        );
        write(
            at,
            "proc/pressure/io",
            "some avg10=61.00 avg60=0 avg300=0 total=0\nfull avg10=55.00 avg60=0 avg300=0 total=0\n",
        );
        write(
            at,
            "proc/diskstats",
            " 259 0 nvme0n1 1 0 4 0 1 0 8 0 0 30 40 0 0 0 0 0 0\n\
             259 3 nvme0n1p3 1 0 4 0 1 0 8 0 0 30 40 0 0 0 0 0 0\n\
             254 0 dm-0 1 0 4 0 1 0 8 0 0 30 40 0 0 0 0 0 0\n\
             8 0 sda 1 0 2 0 1 0 2 0 0 0 0\n",
        );
        write(
            at,
            "proc/net/dev",
            "Inter-|   Receive |  Transmit\n face |bytes packets|bytes packets\n\
             wlp0s20f3: 300 1 2 3 0 0 0 0 800 1 4 5 0 0 0 0\n\
             lo: 5 1 0 0 0 0 0 0 5 1 0 0 0 0 0 0\n\
             enp0s31f6: 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0 0\n",
        );
    }

    /// What [`machine`] says in `/sys`, under `at`.
    fn machine_sys(at: &Path) {
        write(at, "sys/block/nvme0n1/device/vendor", "0x8086\n");
        write(at, "sys/block/sda/device/vendor", "ATA\n");
        write(at, "sys/block/dm-0/dm/name", "root\n");
        write(at, "sys/class/hwmon/hwmon2/name", "nvme\n");
        write(at, "sys/class/hwmon/hwmon2/temp1_input", "38850\n");
        write(at, "sys/class/hwmon/hwmon2/temp1_label", "Composite\n");
        write(at, "sys/class/hwmon/hwmon2/temp1_crit", "84850\n");
        write(at, "sys/class/hwmon/hwmon10/name", "coretemp\n");
        write(at, "sys/class/hwmon/hwmon10/temp10_input", "51000\n");
        write(at, "sys/class/hwmon/hwmon10/temp2_input", "-5500\n");
        write(at, "sys/class/hwmon/hwmon10/temp2_label", "Core 0\n");
        write(at, "sys/class/hwmon/hwmon10/temp1_input", "52000\n");
        write(at, "sys/class/hwmon/hwmon10/temp1_label", "Package id 0\n");
        write(at, "sys/class/hwmon/hwmon3/name", "thinkpad\n");
        write(at, "sys/class/hwmon/hwmon3/fan1_input", "2900\n");
        write(at, "sys/class/hwmon/hwmon3/fan2_input", "0\n");
        write(at, "sys/class/hwmon/hwmon3/fan2_label", "GPU fan\n");
        write(at, "sys/class/power_supply/BAT0/type", "Battery\n");
        write(at, "sys/class/power_supply/BAT0/capacity", "80\n");
        write(at, "sys/class/power_supply/BAT0/status", "Discharging\n");
        write(at, "sys/class/power_supply/BAT0/power_now", "17168000\n");
        write(at, "sys/class/power_supply/BAT0/energy_now", "34336000\n");
        write(at, "sys/class/power_supply/BAT0/energy_full", "50000000\n");
        write(at, "sys/class/power_supply/AC/type", "Mains\n");
        write(at, "sys/class/power_supply/AC/online", "0\n");
        write(at, "sys/class/drm/card0/gt_cur_freq_mhz", "300\n");
        write(at, "sys/class/drm/card0/device/vendor", "0x8086\n");
        write(at, "sys/class/drm/card0-eDP-1/gt_cur_freq_mhz", "300\n");
        write(
            at,
            "sys/devices/system/cpu/cpu0/cpufreq/scaling_cur_freq",
            "3300118\n",
        );
        write(
            at,
            "sys/devices/system/cpu/cpu1/cpufreq/scaling_cur_freq",
            "800000\n",
        );
        write(at, "sys/devices/system/cpu/cpufreq/boost", "1\n");
        write(
            at,
            "sys/block/zram0/mm_stat",
            "4096 1024 8192 0 8192 0 0 0\n",
        );
        write(at, "sys/class/drm/card0-eDP-1/status", "connected\n");
        write(at, "sys/class/drm/renderD128/dev", "226:128\n");
        write(at, "sys/class/drm/version", "drm 1.1.0 20060810\n");
    }

    #[test]
    fn every_figure_the_machine_says_is_read() {
        let root = machine();
        assert_eq!(
            Reader::new(root.path()).system(),
            System {
                heat: vec![
                    heat("nvme", Some("Composite"), 38.85),
                    heat("coretemp", Some("Package id 0"), 52.0),
                    heat("coretemp", Some("Core 0"), -5.5),
                    heat("coretemp", None, 51.0),
                ],
                batteries: vec![Battery {
                    name: Arc::from("BAT0"),
                    charge: Some(0.8),
                    status: Some(Status::Discharging),
                    rate: Some(-17.168),
                    left: Some(Left::ToEmpty(Duration::from_secs(7200))),
                }],
                cards: vec![Card {
                    name: Arc::from("card0"),
                    busy: None,
                    memory: None,
                    frequency: Some(300e6),
                }],
                fans: vec![
                    Fan {
                        sensor: Arc::from("thinkpad"),
                        label: None,
                        rpm: 2900,
                    },
                    Fan {
                        sensor: Arc::from("thinkpad"),
                        label: Some("GPU fan".to_owned()),
                        rpm: 0,
                    },
                ],
                frequencies: vec![
                    Core {
                        number: 0,
                        value: 3_300_118e3,
                    },
                    Core {
                        number: 1,
                        value: 800e6,
                    },
                ],
                compressed: vec![Compressed {
                    name: Arc::from("zram0"),
                    original: 4096,
                    compressed: 1024,
                }],
                ..what_proc_says()
            }
        );
    }

    /// What [`machine`] says in `/proc`, and in `/sys` of which disks are
    /// of the machine, as it is read.
    fn what_proc_says() -> System {
        System {
            processor: Some(Processor {
                all: Times {
                    busy: 168,
                    idle: 1050,
                },
                cores: [0, 1]
                    .map(|number| Core {
                        number,
                        value: Times {
                            busy: 84,
                            idle: 525,
                        },
                    })
                    .to_vec(),
                booted: Some(1_764_979_200),
            }),
            load: Some(Load {
                one: 1.92,
                five: 2.2,
                fifteen: 2.24,
            }),
            memory: Memory {
                total: Some(1_024_000),
                available: Some(614_400),
                swap_total: Some(204_800),
                swap_free: Some(153_600),
                parts: Parts {
                    cached: Some(307_200),
                    dirty: Some(4096),
                    ..Parts::default()
                },
            },
            pressure: Pressures {
                processor: Some(Pressure {
                    some: 0.01,
                    full: None,
                }),
                memory: Some(Pressure {
                    some: 0.02,
                    full: Some(0.01),
                }),
                io: Some(Pressure {
                    some: 0.61,
                    full: Some(0.55),
                }),
            },
            disks: vec![traffic("nvme0n1", 2048, 4096), traffic("sda", 1024, 1024)],
            interfaces: vec![traffic("enp0s31f6", 0, 0), traffic("wlp0s20f3", 300, 800)],
            activity: Activity {
                switches: Some(500),
                interrupts: Some(900),
                forks: Some(70),
                running: Some(2),
                blocked: Some(1),
            },
            paging: Paging {
                swapped_in: Some(10),
                swapped_out: Some(20),
                major_faults: Some(30),
                oom_kills: Some(1),
            },
            disk_times: vec![
                DiskTimes {
                    name: Arc::from("nvme0n1"),
                    completed: 2,
                    busy: 30,
                    waited: 40,
                },
                DiskTimes {
                    name: Arc::from("sda"),
                    completed: 2,
                    busy: 0,
                    waited: 0,
                },
            ],
            faults: vec![
                Faults {
                    name: Arc::from("enp0s31f6"),
                    inward_errors: 0,
                    outward_errors: 0,
                    inward_drops: 0,
                    outward_drops: 0,
                },
                Faults {
                    name: Arc::from("wlp0s20f3"),
                    inward_errors: 2,
                    outward_errors: 4,
                    inward_drops: 3,
                    outward_drops: 5,
                },
            ],
            uptime: Some(Duration::from_millis(100_500)),
            files: Some(Files {
                open: 1000,
                most: 5000,
            }),
            ..System::default()
        }
    }

    #[test]
    fn a_machine_that_says_nothing_has_no_figures_and_no_error() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(Reader::new(root.path()).system(), System::default());
    }

    #[test]
    fn a_processor_of_many_cores_is_read_whole_however_long_its_file() {
        let root = tempfile::tempdir().unwrap();
        let mut stat = String::from("cpu 1 2 3 4\n");
        for core in 0..256 {
            writeln!(stat, "cpu{core} 1 2 3 4 5 6 7 8 9 10").unwrap();
        }
        writeln!(stat, "intr {}", "0 ".repeat(5000)).unwrap();
        assert!(stat.len() > 4096 * 4);
        write(root.path(), "proc/stat", &stat);
        let system = Reader::new(root.path()).system();
        assert_eq!(system.processor.map(|read| read.cores.len()), Some(256));
    }

    #[test]
    fn a_disk_is_a_device_of_the_machine_not_a_mapping_of_another_or_a_name_with_a_slash() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        write(
            at,
            "proc/diskstats",
            "7 0 loop0 1 0 2 0 1 0 2 0 0 0 0\n\
             252 0 zram0 1 0 2 0 1 0 2 0 0 0 0\n\
             9 0 md0 1 0 2 0 1 0 2 0 0 0 0\n\
             104 0 cciss/c0d0 1 0 2 0 1 0 2 0 0 0 0\n\
             179 0 mmcblk0 1 0 2 0 1 0 2 0 0 0 0\n",
        );
        for name in ["loop0", "zram0", "md0"] {
            write(at, &format!("sys/block/{name}/size"), "0\n");
        }
        write(at, "sys/block/cciss/c0d0/device/vendor", "HP\n");
        write(at, "sys/block/mmcblk0/device/name", "SD\n");
        let system = Reader::new(at).system();
        assert_eq!(system.disks, [traffic("mmcblk0", 1024, 1024)]);
        let timed: Vec<_> = system.disk_times.iter().map(|disk| &*disk.name).collect();
        assert_eq!(timed, ["mmcblk0"]);
    }

    #[test]
    fn the_times_of_disks_are_in_the_order_of_their_names() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        write(
            at,
            "proc/diskstats",
            "8 16 sdb 1 0 2 0 1 0 2 0 0 0 0\n8 0 sda 1 0 2 0 1 0 2 0 0 0 0\n",
        );
        for name in ["sda", "sdb"] {
            write(at, &format!("sys/block/{name}/device/vendor"), "ATA\n");
        }
        let system = Reader::new(at).system();
        let timed: Vec<_> = system.disk_times.iter().map(|disk| &*disk.name).collect();
        assert_eq!(timed, ["sda", "sdb"]);
    }

    #[test]
    fn a_sensor_without_a_name_and_heat_not_understood_are_left_out() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        write(at, "sys/class/hwmon/hwmon0/temp1_input", "40000\n");
        let sensor = "sys/class/hwmon/hwmon1";
        write(at, &format!("{sensor}/name"), "acpi\x1b[31mtz\n");
        write(at, &format!("{sensor}/temp1_input"), "lots\n");
        fs::create_dir_all(at.join(sensor).join("temp2_input")).unwrap();
        write(at, &format!("{sensor}/temp3_input"), "45000\n");
        write(at, &format!("{sensor}/temp3_label"), "\x1b\n");
        write(at, &format!("{sensor}/temp_input"), "1000\n");
        write(at, &format!("{sensor}/tempx_input"), "1000\n");
        // Read as the same number as `temp3_input`, which is read once.
        write(at, &format!("{sensor}/temp+3_input"), "1000\n");
        fs::write(
            at.join(sensor).join(OsStr::from_bytes(b"temp5\xff_input")),
            "1000\n",
        )
        .unwrap();
        write(at, "sys/class/hwmon/hwmonx/name", "fake\n");
        write(at, "sys/class/hwmon/hwmonx/temp1_input", "1000\n");
        write(at, "sys/class/hwmon/other/name", "fake\n");
        let heat_read = Reader::new(at).system().heat;
        assert_eq!(heat_read, [heat("acpi[31mtz", None, 45.0)]);
    }

    #[test]
    fn a_fan_without_a_name_and_speeds_not_understood_are_left_out() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        write(at, "sys/class/hwmon/hwmon0/fan1_input", "4000\n");
        let sensor = "sys/class/hwmon/hwmon1";
        write(at, &format!("{sensor}/name"), "dell\x1b[31msmm\n");
        write(at, &format!("{sensor}/fan1_input"), "lots\n");
        write(at, &format!("{sensor}/fan2_input"), "-5\n");
        fs::create_dir_all(at.join(sensor).join("fan3_input")).unwrap();
        write(at, &format!("{sensor}/fan4_input"), "1200\n");
        write(
            at,
            &format!("{sensor}/fan4_label"),
            "Processor\u{202E} Fan\n",
        );
        write(at, &format!("{sensor}/fan_input"), "1000\n");
        let fans = Reader::new(at).system().fans;
        assert_eq!(
            fans,
            [Fan {
                sensor: Arc::from("dell[31msmm"),
                label: Some("Processor Fan".to_owned()),
                rpm: 1200,
            }]
        );
    }

    #[test]
    fn each_cores_frequency_is_read_by_its_number_where_it_says_one() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let cpu = "sys/devices/system/cpu";
        write(
            at,
            &format!("{cpu}/cpu10/cpufreq/scaling_cur_freq"),
            "400000\n",
        );
        write(
            at,
            &format!("{cpu}/cpu2/cpufreq/scaling_cur_freq"),
            "1200000\n",
        );
        write(
            at,
            &format!("{cpu}/cpu3/cpufreq/scaling_cur_freq"),
            "fast\n",
        );
        write(at, &format!("{cpu}/cpu4/online"), "0\n");
        write(at, &format!("{cpu}/cpuidle/current_driver"), "intel_idle\n");
        write(at, &format!("{cpu}/cpux/cpufreq/scaling_cur_freq"), "1\n");
        let frequencies = Reader::new(at).system().frequencies;
        assert_eq!(
            frequencies,
            [
                Core {
                    number: 2,
                    value: 1.2e9
                },
                Core {
                    number: 10,
                    value: 400e6
                }
            ]
        );
    }

    #[test]
    fn compressed_memory_is_what_each_zram_holds_and_what_it_takes_of_it() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        write(at, "sys/block/zram1/mm_stat", "x 1024 0 0 0 0 0 0\n");
        write(at, "sys/block/zram2/mm_stat", "4096\n");
        write(at, "sys/block/zram3/size", "0\n");
        write(
            at,
            "sys/block/zram10/mm_stat",
            "8192 512 1024 0 1024 0 0 0\n",
        );
        write(at, "sys/block/sda/mm_stat", "8192 512 1024 0 1024 0 0 0\n");
        let compressed = Reader::new(at).system().compressed;
        assert_eq!(
            compressed,
            [Compressed {
                name: Arc::from("zram10"),
                original: 8192,
                compressed: 512,
            }]
        );
    }

    #[test]
    fn a_battery_charging_says_its_rate_from_its_current_and_voltage_above_zero() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let battery = "sys/class/power_supply/BAT1";
        write(at, &format!("{battery}/type"), "Battery\n");
        write(at, &format!("{battery}/status"), "Charging\n");
        write(at, &format!("{battery}/current_now"), "-1500000\n");
        write(at, &format!("{battery}/voltage_now"), "12000000\n");
        let batteries = Reader::new(at).system().batteries;
        assert_eq!(
            batteries,
            [Battery {
                name: Arc::from("BAT1"),
                charge: None,
                status: Some(Status::Charging),
                rate: Some(18.0),
                left: None,
            }]
        );
    }

    /// Writes a battery called `name` under `at`, with each of `files`, a
    /// line each.
    fn write_battery(at: &Path, name: &str, files: &[(&str, &str)]) {
        let supply = format!("sys/class/power_supply/{name}");
        write(at, &format!("{supply}/type"), "Battery\n");
        for (file, text) in files {
            write(at, &format!("{supply}/{file}"), &format!("{text}\n"));
        }
    }

    /// How long each battery under `at` says it has left, by its name.
    fn left(at: &Path) -> Vec<(String, Option<Left>)> {
        Reader::new(at)
            .system()
            .batteries
            .into_iter()
            .map(|battery| (battery.name.to_string(), battery.left))
            .collect()
    }

    #[test]
    fn a_battery_says_how_long_it_has_to_empty_or_to_full() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let battery = |name: &str, files: &[(&str, &str)]| write_battery(at, name, files);
        battery(
            "BAT0",
            &[
                ("status", "Charging"),
                ("energy_now", "25000000"),
                ("energy_full", "50000000"),
                ("power_now", "12500000"),
            ],
        );
        battery(
            "BAT1",
            &[
                ("status", "Discharging"),
                ("charge_now", "3000000"),
                ("charge_full", "4000000"),
                ("current_now", "-1500000"),
                ("voltage_now", "12000000"),
            ],
        );
        let named = |name: &str, left| (name.to_owned(), left);
        assert_eq!(
            left(at),
            [
                named("BAT0", Some(Left::ToFull(Duration::from_secs(7200)))),
                named("BAT1", Some(Left::ToEmpty(Duration::from_secs(7200)))),
            ]
        );
    }

    #[test]
    fn a_battery_doing_neither_or_saying_too_little_has_no_time_left() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let battery = |name: &str, files: &[(&str, &str)]| write_battery(at, name, files);
        battery(
            "BAT2",
            &[
                ("status", "Charging"),
                ("energy_now", "10"),
                ("power_now", "5"),
            ],
        );
        battery(
            "BAT3",
            &[
                ("status", "Discharging"),
                ("energy_now", "10"),
                ("power_now", "0"),
            ],
        );
        battery(
            "BAT4",
            &[
                ("status", "Full"),
                ("energy_now", "10"),
                ("energy_full", "10"),
                ("power_now", "5"),
            ],
        );
        battery(
            "BAT5",
            &[
                ("status", "Discharging"),
                ("energy_now", "10"),
                ("power_now", "fast"),
            ],
        );
        battery(
            "BAT6",
            &[
                ("status", "Discharging"),
                ("energy_now", "18446744073709551615"),
                ("power_now", "1"),
            ],
        );
        battery(
            "BAT7",
            &[
                ("status", "Unknown"),
                ("energy_now", "10"),
                ("energy_full", "20"),
                ("power_now", "5"),
            ],
        );
        battery(
            "BAT8",
            &[
                ("status", "Charging"),
                ("energy_now", "60"),
                ("energy_full", "50"),
                ("power_now", "10"),
            ],
        );
        battery(
            "BAT9",
            &[
                ("status", "Discharging"),
                ("energy_now", "lots"),
                ("power_now", "10"),
            ],
        );
        let named = |name: &str, left| (name.to_owned(), left);
        assert_eq!(
            left(at),
            [
                named("BAT2", None),
                named("BAT3", None),
                named("BAT4", None),
                named("BAT5", None),
                named("BAT6", None),
                named("BAT7", None),
                named("BAT8", Some(Left::ToFull(Duration::ZERO))),
                named("BAT9", None),
            ]
        );
    }

    #[test]
    fn a_battery_that_says_no_rate_has_none_and_one_of_a_device_is_not_the_machines() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let supplies = "sys/class/power_supply";
        write(at, &format!("{supplies}/BAT0/type"), "Battery\n");
        write(at, &format!("{supplies}/BAT0/status"), "Unknown\n");
        write(at, &format!("{supplies}/BAT0/capacity"), "full\n");
        write(at, &format!("{supplies}/BAT0/current_now"), "1500000\n");
        write(at, &format!("{supplies}/BAT2/type"), "Battery\n");
        write(at, &format!("{supplies}/BAT2/scope"), "System\n");
        write(at, &format!("{supplies}/BAT2/status"), "Full\n");
        write(at, &format!("{supplies}/BAT2/power_now"), "0\n");
        write(at, &format!("{supplies}/BAT2/capacity"), "100\n");
        write(at, &format!("{supplies}/hidpp_battery_0/type"), "Battery\n");
        write(at, &format!("{supplies}/hidpp_battery_0/scope"), "Device\n");
        write(at, &format!("{supplies}/hidpp_battery_0/capacity"), "50\n");
        write(at, &format!("{supplies}/ucsi/scope"), "Unknown\n");
        fs::create_dir_all(at.join(supplies).join("nothing")).unwrap();
        let batteries = Reader::new(at).system().batteries;
        assert_eq!(
            batteries,
            [
                Battery {
                    name: Arc::from("BAT0"),
                    charge: None,
                    status: None,
                    rate: None,
                    left: None,
                },
                Battery {
                    name: Arc::from("BAT2"),
                    charge: Some(1.0),
                    status: Some(Status::Full),
                    rate: Some(0.0),
                    left: None,
                }
            ]
        );
    }

    #[test]
    fn a_battery_named_by_whoever_made_it_is_cleaned() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let battery = at
            .join("sys/class/power_supply")
            .join(OsStr::from_bytes(b"hid-\x1b]0;x\x07\xff-battery"));
        fs::create_dir_all(&battery).unwrap();
        fs::write(battery.join("type"), "Battery\n").unwrap();
        let batteries = Reader::new(at).system().batteries;
        assert_eq!(
            batteries
                .iter()
                .map(|battery| &*battery.name)
                .collect::<Vec<_>>(),
            ["hid-]0;x\u{FFFD}-battery"]
        );
    }

    #[test]
    fn a_graphics_card_says_its_load_and_memory_where_its_driver_does_and_not_while_asleep() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let drm = "sys/class/drm";
        write(at, &format!("{drm}/card1/device/gpu_busy_percent"), "35\n");
        write(
            at,
            &format!("{drm}/card1/device/mem_info_vram_used"),
            "1024\n",
        );
        write(
            at,
            &format!("{drm}/card1/device/mem_info_vram_total"),
            "4096\n",
        );
        write(
            at,
            &format!("{drm}/card1/device/power/runtime_status"),
            "active\n",
        );
        write(at, &format!("{drm}/card2/device/gpu_busy_percent"), "x\n");
        write(
            at,
            &format!("{drm}/card2/device/mem_info_vram_used"),
            "1024\n",
        );
        write(at, &format!("{drm}/card10/device/gpu_busy_percent"), "5\n");
        write(
            at,
            &format!("{drm}/card10/device/mem_info_vram_total"),
            "4096\n",
        );
        write(at, &format!("{drm}/card3/device/gpu_busy_percent"), "0\n");
        write(
            at,
            &format!("{drm}/card3/device/power/runtime_status"),
            "suspended\n",
        );
        write(
            at,
            &format!("{drm}/card1-DP-1/device/gpu_busy_percent"),
            "99\n",
        );
        let cards = Reader::new(at).system().cards;
        assert_eq!(
            cards,
            [
                Card {
                    name: Arc::from("card1"),
                    busy: Some(0.35),
                    memory: Some(Usage {
                        used: 1024,
                        total: 4096
                    }),
                    frequency: None,
                },
                Card {
                    name: Arc::from("card10"),
                    busy: Some(0.05),
                    memory: None,
                    frequency: None,
                },
            ]
        );
    }

    #[test]
    fn a_graphics_card_says_its_frequency_where_its_driver_does_and_not_while_asleep() {
        let root = tempfile::tempdir().unwrap();
        let at = root.path();
        let drm = "sys/class/drm";
        write(at, &format!("{drm}/card0/gt_cur_freq_mhz"), "1100\n");
        write(at, &format!("{drm}/card0/device/gpu_busy_percent"), "20\n");
        write(at, &format!("{drm}/card1/gt_cur_freq_mhz"), "fast\n");
        write(at, &format!("{drm}/card2/gt_cur_freq_mhz"), "300\n");
        write(
            at,
            &format!("{drm}/card2/device/power/runtime_status"),
            "suspended\n",
        );
        write(at, &format!("{drm}/card3/device/gt_cur_freq_mhz"), "300\n");
        let cards = Reader::new(at).system().cards;
        assert_eq!(
            cards,
            [Card {
                name: Arc::from("card0"),
                busy: Some(0.2),
                memory: None,
                frequency: Some(1.1e9),
            }]
        );
    }
}
