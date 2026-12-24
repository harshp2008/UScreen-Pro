//! Memory and CPU pressure watchdog (record 124, research in record 120).
//!
//! Every 2 s the daemon reads the kernel's pressure files (`/proc/pressure/memory`,
//! `/proc/pressure/cpu`) and `MemAvailable` from `/proc/meminfo`. When memory stays tight for
//! 10 s it shows one desktop notification that names the three apps using the most memory, so
//! the person can close one before the desktop freezes or systemd-oomd kills a whole group.
//! CPU starvation is only logged.
//!
//! It never kills, closes or changes anything. It does not lower the tablet's fps either:
//! today an fps change re-creates the virtual monitor (a hotplug the compositor has to
//! process, see `capture/supervisor.rs`), which is the wrong thing to do while the machine is
//! short of memory. Turn it off with `memory_watchdog = false` in config.toml.

use std::collections::HashMap;
use std::time::{Duration, Instant};
use tracing::{info, warn};

/// How often the pressure files are read.
const SAMPLE_EVERY: Duration = Duration::from_secs(2);
/// Memory "some" pressure (avg10, percent of time a task waited on memory) that counts as tight.
const MEM_SOME_TIGHT: f64 = 10.0;
/// Available memory below this counts as tight, whatever the pressure says.
const MEM_AVAIL_TIGHT_KB: u64 = 1_536 * 1024;
/// CPU "some" pressure (avg10) that counts as starved.
const CPU_SOME_STARVED: f64 = 40.0;
/// A condition must hold this long before anything is said.
const SUSTAIN: Duration = Duration::from_secs(10);
/// At most one notification per this long.
const WARN_COOLDOWN: Duration = Duration::from_secs(600);

/// One reading of the pressure files.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// `some avg10` from /proc/pressure/memory.
    pub mem_some: f64,
    /// `full avg10` from /proc/pressure/memory.
    pub mem_full: f64,
    /// `some avg10` from /proc/pressure/cpu.
    pub cpu_some: f64,
    /// `MemAvailable` from /proc/meminfo, in kB.
    pub mem_avail_kb: u64,
}

/// What the watchdog decided after a sample.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Alert {
    /// Memory has been tight for `SUSTAIN`: warn the person (once per cooldown).
    MemoryTight,
    /// Memory was tight and is fine again.
    MemoryCalm,
    /// CPU has been starved for `SUSTAIN` (logged only).
    CpuStarved,
    /// CPU was starved and is fine again.
    CpuCalm,
}

/// Thresholds, so a test run can lower them (`USCREEN_PRESSURE_TEST_AVAIL_MB`).
#[derive(Debug, Clone, Copy)]
pub struct Limits {
    pub mem_some: f64,
    pub mem_avail_kb: u64,
    pub cpu_some: f64,
    pub sustain: Duration,
    pub cooldown: Duration,
}

impl Default for Limits {
    fn default() -> Self {
        Self {
            mem_some: MEM_SOME_TIGHT,
            mem_avail_kb: MEM_AVAIL_TIGHT_KB,
            cpu_some: CPU_SOME_STARVED,
            sustain: SUSTAIN,
            cooldown: WARN_COOLDOWN,
        }
    }
}

impl Limits {
    /// The defaults, or a test override of the available-memory line from the environment.
    pub fn from_env() -> Self {
        let mut l = Self::default();
        if let Some(mb) = std::env::var("USCREEN_PRESSURE_TEST_AVAIL_MB")
            .ok()
            .and_then(|v| v.parse::<u64>().ok())
        {
            l.mem_avail_kb = mb * 1024;
            l.cooldown = Duration::from_secs(60);
        }
        l
    }
}

/// The pure part of the watchdog: feed it samples, it says when to speak.
#[derive(Debug)]
pub struct Watch {
    limits: Limits,
    mem_since: Option<Instant>,
    mem_alerted: bool,
    cpu_since: Option<Instant>,
    cpu_alerted: bool,
    last_warn: Option<Instant>,
}

impl Watch {
    pub fn new(limits: Limits) -> Self {
        Self {
            limits,
            mem_since: None,
            mem_alerted: false,
            cpu_since: None,
            cpu_alerted: false,
            last_warn: None,
        }
    }

    /// Feeds one sample taken at `now` and returns what to do, if anything.
    pub fn observe(&mut self, s: Sample, now: Instant) -> Vec<Alert> {
        let mut out = Vec::new();
        let mem_tight =
            s.mem_some >= self.limits.mem_some || s.mem_avail_kb < self.limits.mem_avail_kb;
        if mem_tight {
            let since = *self.mem_since.get_or_insert(now);
            if !self.mem_alerted && now.duration_since(since) >= self.limits.sustain {
                self.mem_alerted = true;
                let cooled = self
                    .last_warn
                    .is_none_or(|t| now.duration_since(t) >= self.limits.cooldown);
                if cooled {
                    self.last_warn = Some(now);
                    out.push(Alert::MemoryTight);
                }
            }
        } else {
            if self.mem_alerted {
                out.push(Alert::MemoryCalm);
            }
            self.mem_since = None;
            self.mem_alerted = false;
        }
        let cpu_starved = s.cpu_some >= self.limits.cpu_some;
        if cpu_starved {
            let since = *self.cpu_since.get_or_insert(now);
            if !self.cpu_alerted && now.duration_since(since) >= self.limits.sustain {
                self.cpu_alerted = true;
                out.push(Alert::CpuStarved);
            }
        } else {
            if self.cpu_alerted {
                out.push(Alert::CpuCalm);
            }
            self.cpu_since = None;
            self.cpu_alerted = false;
        }
        out
    }
}

/// Reads `<kind> avg10=<x>` from the text of a /proc/pressure file.
pub fn parse_avg10(text: &str, kind: &str) -> Option<f64> {
    text.lines()
        .find(|l| l.starts_with(kind))?
        .split_whitespace()
        .find_map(|f| f.strip_prefix("avg10="))?
        .parse()
        .ok()
}

/// Reads `MemAvailable` in kB from the text of /proc/meminfo.
pub fn parse_mem_available(text: &str) -> Option<u64> {
    text.lines()
        .find(|l| l.starts_with("MemAvailable:"))?
        .split_whitespace()
        .nth(1)?
        .parse()
        .ok()
}

/// Takes one sample from /proc. `None` when the kernel has no pressure files (PSI off).
pub fn read_sample() -> Option<Sample> {
    let mem = std::fs::read_to_string("/proc/pressure/memory").ok()?;
    let cpu = std::fs::read_to_string("/proc/pressure/cpu").ok()?;
    let info = std::fs::read_to_string("/proc/meminfo").ok()?;
    Some(Sample {
        mem_some: parse_avg10(&mem, "some")?,
        mem_full: parse_avg10(&mem, "full").unwrap_or(0.0),
        cpu_some: parse_avg10(&cpu, "some")?,
        mem_avail_kb: parse_mem_available(&info)?,
    })
}

/// The apps using the most memory, summed by process name, biggest first. Uses each process's
/// proportional share (Pss from smaps_rollup), so memory shared by a browser's many processes
/// is counted once; falls back to VmRSS where smaps_rollup can't be read.
/// Only runs when a warning is shown, so reading every process is fine.
pub fn top_memory_users(n: usize) -> Vec<(String, u64)> {
    let mut by_name: HashMap<String, u64> = HashMap::new();
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };
    for e in dir.flatten() {
        let name = e.file_name();
        let Some(pid) = name
            .to_str()
            .filter(|s| s.bytes().all(|b| b.is_ascii_digit()))
        else {
            continue;
        };
        let Ok(status) = std::fs::read_to_string(format!("/proc/{pid}/status")) else {
            continue;
        };
        if let Some((comm, rss)) = parse_status(&status) {
            let pss = std::fs::read_to_string(format!("/proc/{pid}/smaps_rollup"))
                .ok()
                .and_then(|t| parse_pss(&t))
                .unwrap_or(rss);
            *by_name.entry(comm).or_default() += pss;
        }
    }
    let mut v: Vec<_> = by_name.into_iter().collect();
    v.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    v.truncate(n);
    v
}

/// `Name` and `VmRSS` (kB) from the text of `/proc/<pid>/status`. Kernel threads have no VmRSS.
pub fn parse_status(text: &str) -> Option<(String, u64)> {
    let name = text
        .lines()
        .find_map(|l| l.strip_prefix("Name:"))?
        .trim()
        .to_string();
    let rss = text
        .lines()
        .find_map(|l| l.strip_prefix("VmRSS:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    Some((name, rss))
}

/// `Pss` (kB) from the text of `/proc/<pid>/smaps_rollup`.
pub fn parse_pss(text: &str) -> Option<u64> {
    text.lines()
        .find_map(|l| l.strip_prefix("Pss:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()
}

/// "chrome 6.1 GB, java 2.7 GB, gortex 1.6 GB"
pub fn describe(users: &[(String, u64)]) -> String {
    users
        .iter()
        .map(|(n, kb)| format!("{} {:.1} GB", n, *kb as f64 / 1024.0 / 1024.0))
        .collect::<Vec<_>>()
        .join(", ")
}

fn notify(title: &str, body: &str) {
    let _ = std::process::Command::new("notify-send")
        .args(["-a", "UScreen", "-u", "critical", title, body])
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn();
}

/// Runs until the process ends. Does nothing when the kernel has no pressure files.
pub async fn run() {
    let limits = Limits::from_env();
    if read_sample().is_none() {
        info!("Pressure watchdog: /proc/pressure is not available, watchdog off");
        return;
    }
    info!(
        "Pressure watchdog on: warns when memory pressure >= {}% or available < {} MB for {} s",
        limits.mem_some,
        limits.mem_avail_kb / 1024,
        limits.sustain.as_secs()
    );
    let mut w = Watch::new(limits);
    let mut tick = tokio::time::interval(SAMPLE_EVERY);
    loop {
        tick.tick().await;
        let Some(s) = read_sample() else { continue };
        for a in w.observe(s, Instant::now()) {
            match a {
                Alert::MemoryTight => {
                    let top = describe(&top_memory_users(3));
                    warn!(
                        "Memory is nearly full: pressure {:.1}% (full {:.1}%), {} MB available. Biggest: {}",
                        s.mem_some,
                        s.mem_full,
                        s.mem_avail_kb / 1024,
                        top
                    );
                    notify(
                        "Memory is nearly full",
                        &format!(
                            "{} MB left. Closing one of these frees the most: {}.",
                            s.mem_avail_kb / 1024,
                            top
                        ),
                    );
                }
                Alert::MemoryCalm => info!(
                    "Memory pressure back to normal ({} MB available)",
                    s.mem_avail_kb / 1024
                ),
                Alert::CpuStarved => warn!(
                    "CPU is overloaded: tasks waited {:.1}% of the last 10 s",
                    s.cpu_some
                ),
                Alert::CpuCalm => info!("CPU pressure back to normal"),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MEM: &str = "some avg10=12.50 avg60=3.00 avg300=1.00 total=123\nfull avg10=4.00 avg60=1.00 avg300=0.10 total=45\n";

    fn calm() -> Sample {
        Sample {
            mem_some: 0.0,
            mem_full: 0.0,
            cpu_some: 0.0,
            mem_avail_kb: 8 * 1024 * 1024,
        }
    }

    #[test]
    fn parses_pressure_and_meminfo() {
        assert_eq!(parse_avg10(MEM, "some"), Some(12.5));
        assert_eq!(parse_avg10(MEM, "full"), Some(4.0));
        assert_eq!(parse_avg10("", "some"), None);
        assert_eq!(
            parse_mem_available("MemTotal: 100 kB\nMemAvailable:    4718592 kB\n"),
            Some(4718592)
        );
        assert_eq!(
            parse_status("Name:\tchrome\nVmRSS:\t  2048 kB\n"),
            Some(("chrome".into(), 2048))
        );
        assert_eq!(parse_status("Name:\tkworker/0:1\n"), None);
        assert_eq!(
            parse_pss("Rss:  900 kB\nPss:  400 kB\nPss_Anon:  300 kB\n"),
            Some(400)
        );
    }

    #[test]
    fn warns_once_after_sustain_and_reports_calm() {
        let t0 = Instant::now();
        let mut w = Watch::new(Limits::default());
        let tight = Sample {
            mem_avail_kb: 512 * 1024,
            ..calm()
        };
        assert!(w.observe(tight, t0).is_empty());
        assert!(w.observe(tight, t0 + Duration::from_secs(8)).is_empty());
        assert_eq!(
            w.observe(tight, t0 + Duration::from_secs(10)),
            vec![Alert::MemoryTight]
        );
        assert!(w.observe(tight, t0 + Duration::from_secs(30)).is_empty());
        assert_eq!(
            w.observe(calm(), t0 + Duration::from_secs(32)),
            vec![Alert::MemoryCalm]
        );
    }

    #[test]
    fn short_spike_says_nothing() {
        let t0 = Instant::now();
        let mut w = Watch::new(Limits::default());
        let tight = Sample {
            mem_some: 50.0,
            ..calm()
        };
        assert!(w.observe(tight, t0).is_empty());
        assert!(w.observe(calm(), t0 + Duration::from_secs(4)).is_empty());
        assert!(w.observe(tight, t0 + Duration::from_secs(6)).is_empty());
        assert!(w.observe(tight, t0 + Duration::from_secs(14)).is_empty());
    }

    #[test]
    fn cooldown_holds_back_a_second_warning() {
        let t0 = Instant::now();
        let mut w = Watch::new(Limits::default());
        let tight = Sample {
            mem_some: 20.0,
            ..calm()
        };
        w.observe(tight, t0);
        assert_eq!(
            w.observe(tight, t0 + Duration::from_secs(10)),
            vec![Alert::MemoryTight]
        );
        w.observe(calm(), t0 + Duration::from_secs(12));
        w.observe(tight, t0 + Duration::from_secs(14));
        // Tight again for 10 s, but inside the 10-minute cooldown: nothing.
        assert!(w.observe(tight, t0 + Duration::from_secs(24)).is_empty());
        // After the cooldown a new episode warns again.
        w.observe(calm(), t0 + Duration::from_secs(700));
        w.observe(tight, t0 + Duration::from_secs(702));
        assert_eq!(
            w.observe(tight, t0 + Duration::from_secs(712)),
            vec![Alert::MemoryTight]
        );
    }

    #[test]
    fn cpu_is_tracked_separately() {
        let t0 = Instant::now();
        let mut w = Watch::new(Limits::default());
        let busy = Sample {
            cpu_some: 60.0,
            ..calm()
        };
        w.observe(busy, t0);
        assert_eq!(
            w.observe(busy, t0 + Duration::from_secs(10)),
            vec![Alert::CpuStarved]
        );
        assert_eq!(
            w.observe(calm(), t0 + Duration::from_secs(12)),
            vec![Alert::CpuCalm]
        );
    }

    /// Live check on a real machine: `cargo test -p uscreen live_pressure -- --ignored --nocapture`.
    /// Reads the real files, lists the top users and shows one test notification.
    #[test]
    #[ignore]
    fn live_pressure_read_and_notify() {
        let s = read_sample().expect("/proc/pressure available");
        let top = top_memory_users(3);
        println!("sample {:?}", s);
        println!("top {}", describe(&top));
        assert_eq!(top.len(), 3);
        notify(
            "UScreen test: memory warning",
            &format!(
                "{} MB left. Biggest: {}.",
                s.mem_avail_kb / 1024,
                describe(&top)
            ),
        );
    }

    #[test]
    fn describe_formats_gigabytes() {
        let v = vec![
            ("chrome".to_string(), 3 * 1024 * 1024),
            ("java".to_string(), 1024 * 1024 / 2),
        ];
        assert_eq!(describe(&v), "chrome 3.0 GB, java 0.5 GB");
    }
}
