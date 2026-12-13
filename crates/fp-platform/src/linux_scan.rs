//! Linux scan probes: `/proc/diskstats` for disk activity, XDG autostart entries, the ACPI
//! platform profile, and Debian's restart-needed flag.

use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use fp_model::Availability;

use crate::linux::{ac_online, read};
use crate::linux_health;
use crate::scan::{fixed_volumes, uptime};
use crate::{
    DriveHealth, Fan, PowerMode, PowerProfile, PowerState, RestartSignal, ScanProbe, StartupItem, StartupList,
    Temperature, VolumeInfo,
};

#[derive(Default)]
pub(crate) struct LinuxScanProbe {
    last: Option<(Instant, HashMap<String, u64>)>,
}

fn is_physical(name: &str) -> bool {
    !["loop", "ram", "zram", "dm-", "md", "sr", "fd", "nbd"]
        .iter()
        .any(|p| name.starts_with(p))
}

/// Milliseconds spent doing I/O (`io_ticks`), per whole physical disk.
pub(crate) fn parse_diskstats(text: &str, whole_disks: &[String]) -> HashMap<String, u64> {
    text.lines()
        .filter_map(|line| {
            let f: Vec<&str> = line.split_whitespace().collect();
            let name = *f.get(2)?;
            if !is_physical(name) || !whole_disks.iter().any(|d| d == name) {
                return None;
            }
            Some((name.to_owned(), f.get(12)?.parse().ok()?))
        })
        .collect()
}

/// The busiest disk's share of `wall_ms` spent on I/O, 0–100.
pub(crate) fn busiest(prev: &HashMap<String, u64>, now: &HashMap<String, u64>, wall_ms: f64) -> Option<f64> {
    if wall_ms <= 0.0 {
        return None;
    }
    now.iter()
        .filter_map(|(name, t)| prev.get(name).map(|p| t.saturating_sub(*p) as f64 / wall_ms * 100.0))
        .reduce(f64::max)
        .map(|v| v.clamp(0.0, 100.0))
}

fn io_ticks() -> Option<HashMap<String, u64>> {
    let text = fs::read_to_string("/proc/diskstats").ok()?;
    let disks: Vec<String> = fs::read_dir("/sys/block")
        .ok()?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    Some(parse_diskstats(&text, &disks))
}

/// `(Name=, enabled)` from a `.desktop` file's `[Desktop Entry]` group.
pub(crate) fn parse_desktop(text: &str) -> (Option<String>, bool) {
    let (mut in_entry, mut name, mut enabled) = (false, None, true);
    for line in text.lines().map(str::trim) {
        if line.starts_with('[') {
            in_entry = line == "[Desktop Entry]";
            continue;
        }
        let Some((k, v)) = line.split_once('=').filter(|_| in_entry) else {
            continue;
        };
        match (k.trim(), v.trim()) {
            ("Name", v) if name.is_none() && !v.is_empty() => name = Some(v.to_owned()),
            ("Hidden", "true") | ("X-GNOME-Autostart-enabled", "false") => enabled = false,
            _ => {}
        }
    }
    (name, enabled)
}

fn autostart_dir() -> Option<PathBuf> {
    let base = std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| Path::new(&h).join(".config")))?;
    Some(base.join("autostart"))
}

pub(crate) fn classify_profile(p: &str) -> PowerMode {
    let profile = match p {
        "low-power" | "quiet" | "cool" => PowerProfile::Saver,
        "balanced" => PowerProfile::Balanced,
        "performance" | "balanced-performance" => PowerProfile::Performance,
        _ => PowerProfile::Other,
    };
    PowerMode { profile, label: p.to_owned(), source: "/sys/firmware/acpi/platform_profile" }
}

impl ScanProbe for LinuxScanProbe {
    fn prime(&mut self) {
        self.last = io_ticks().map(|t| (Instant::now(), t));
    }

    fn disk_busy_percent(&mut self) -> Availability<f64> {
        let Some(now) = io_ticks() else {
            return Availability::Error("/proc/diskstats couldn't be read".into());
        };
        let at = Instant::now();
        let busy = self
            .last
            .as_ref()
            .and_then(|(t, prev)| busiest(prev, &now, at.duration_since(*t).as_secs_f64() * 1000.0));
        self.last = Some((at, now));
        busy.map_or_else(|| Availability::Error("Waiting for a second reading".into()), Availability::Value)
    }

    fn volumes(&mut self) -> Availability<Vec<VolumeInfo>> {
        fixed_volumes("/")
    }

    fn startup_items(&mut self) -> Availability<StartupList> {
        let Some(dir) = autostart_dir() else {
            return Availability::Error("The home folder isn't set".into());
        };
        let source = "Your autostart folder (~/.config/autostart). Desktop components in /etc/xdg/autostart aren't counted.".to_owned();
        let entries = match fs::read_dir(&dir) {
            Ok(e) => e,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Availability::Value(StartupList { enabled: Vec::new(), disabled: 0, source });
            }
            Err(e) => return Availability::Error(format!("The autostart folder couldn't be read: {e}")),
        };
        let mut list = StartupList { enabled: Vec::new(), disabled: 0, source };
        for path in entries.flatten().map(|e| e.path()) {
            if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                continue;
            }
            let Ok(text) = fs::read_to_string(&path) else { continue };
            let (name, enabled) = parse_desktop(&text);
            if !enabled {
                list.disabled += 1;
                continue;
            }
            let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
            list.enabled.push(StartupItem::new(name.unwrap_or(stem), "Autostart folder"));
        }
        Availability::Value(list)
    }

    fn power(&mut self) -> PowerState {
        PowerState {
            mode: read("/sys/firmware/acpi/platform_profile").map_or_else(
                || Availability::not_supported("This device doesn't expose an ACPI platform profile"),
                |p| Availability::Value(classify_profile(&p)),
            ),
            saver_on: Availability::not_supported("Linux has no system-wide battery saver flag to read"),
            on_ac: ac_online()
                .map_or_else(|| Availability::not_supported("No mains power supply reported"), Availability::Value),
        }
    }

    fn restart_signals(&mut self) -> Vec<RestartSignal> {
        let present = if Path::new("/etc/debian_version").exists() {
            Availability::Value(
                Path::new("/run/reboot-required").exists() || Path::new("/var/run/reboot-required").exists(),
            )
        } else {
            Availability::not_supported("Only Debian-based systems publish a restart-needed flag")
        };
        vec![RestartSignal {
            name: "Restart-needed flag",
            source: "/run/reboot-required",
            strong: true,
            present,
        }]
    }

    fn uptime_s(&mut self) -> Availability<u64> {
        uptime()
    }

    fn drive_health(&mut self) -> Availability<Vec<DriveHealth>> {
        linux_health::drive_health()
    }

    fn temperatures(&mut self) -> Availability<Vec<Temperature>> {
        linux_health::temperatures()
    }

    fn fans(&mut self) -> Availability<Vec<Fan>> {
        linux_health::fans()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STATS: &str = "\
   7       0 loop0 1 0 2 0 0 0 0 0 0 999 0
   8       0 sda 100 0 200 50 10 0 20 5 0 4000 55
   8       1 sda1 90 0 180 40 9 0 18 4 0 3000 44
 259       0 nvme0n1 5 0 9 1 1 0 2 1 0 1200 3";

    #[test]
    fn diskstats_keeps_whole_physical_disks() {
        let disks = ["loop0", "sda", "nvme0n1"].map(String::from);
        let m = parse_diskstats(STATS, &disks);
        assert_eq!(m.len(), 2);
        assert_eq!(m["sda"], 4000);
        assert_eq!(m["nvme0n1"], 1200);
    }

    #[test]
    fn busiest_disk_share() {
        let prev = HashMap::from([("sda".to_string(), 1000_u64), ("nvme0n1".to_string(), 0)]);
        let now = HashMap::from([("sda".to_string(), 1250_u64), ("nvme0n1".to_string(), 900)]);
        assert_eq!(busiest(&prev, &now, 1000.0), Some(90.0));
        assert_eq!(busiest(&prev, &now, 0.0), None);
    }

    #[test]
    fn desktop_entries() {
        let on = "[Desktop Entry]\nName=Syncthing\nName[de]=X\nExec=syncthing\n";
        assert_eq!(parse_desktop(on), (Some("Syncthing".into()), true));
        let off = "[Desktop Entry]\nName=Foo\nX-GNOME-Autostart-enabled=false\n";
        assert!(!parse_desktop(off).1);
        let other_group = "[Desktop Action x]\nHidden=true\n[Desktop Entry]\nName=Bar\n";
        assert_eq!(parse_desktop(other_group), (Some("Bar".into()), true));
    }

    #[test]
    fn platform_profiles() {
        assert_eq!(classify_profile("low-power").profile, PowerProfile::Saver);
        assert_eq!(classify_profile("balanced").profile, PowerProfile::Balanced);
        assert_eq!(classify_profile("performance").profile, PowerProfile::Performance);
        assert_eq!(classify_profile("custom").profile, PowerProfile::Other);
    }
}
