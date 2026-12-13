//! macOS scan probes (M8): free space and uptime from sysinfo, launchd agents for startup
//! items, `pmset` for power. Disk activity and a restart-needed flag have no public source.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use fp_model::Availability;

use crate::exec::{self, Tool};
use crate::health::{DriveHealth, Fan, Temperature};
use crate::health_parse::mac_drives;
use crate::macos_parse::{launchd_enabled, low_power_mode};
use crate::scan::{fixed_volumes, uptime};
use crate::{PowerState, RestartSignal, ScanProbe, StartupItem, StartupList, VolumeInfo};

pub(crate) struct MacScanProbe;

/// Where launchd agents that start at sign-in live, with the label shown for each.
fn agent_dirs() -> Vec<(PathBuf, &'static str)> {
    let mut dirs = Vec::new();
    if let Some(home) = std::env::var_os("HOME") {
        dirs.push((PathBuf::from(home).join("Library/LaunchAgents"), "Launch agent (this user)"));
    }
    dirs.push((PathBuf::from("/Library/LaunchAgents"), "Launch agent (all users)"));
    dirs
}

impl ScanProbe for MacScanProbe {
    fn prime(&mut self) {}

    fn disk_busy_percent(&mut self) -> Availability<f64> {
        Availability::not_supported("macOS has no public disk-activity counter that FixPoint can read without extra rights")
    }

    fn volumes(&mut self) -> Availability<Vec<VolumeInfo>> {
        // "/" is the sealed system volume; its free space is shared with the Data volume.
        fixed_volumes("/")
    }

    fn startup_items(&mut self) -> Availability<StartupList> {
        let source = "Launch agents in ~/Library/LaunchAgents and /Library/LaunchAgents. Login items in System Settings › General › Login Items aren't counted.".to_owned();
        let mut list = StartupList { enabled: Vec::new(), disabled: 0, source };
        for (dir, location) in agent_dirs() {
            let Ok(entries) = fs::read_dir(&dir) else { continue };
            for path in entries.flatten().map(|e| e.path()) {
                if path.extension().and_then(|e| e.to_str()) != Some("plist") {
                    continue;
                }
                // Binary plists read as non-UTF-8 and count as switched on.
                let enabled = fs::read_to_string(&path).map(|t| launchd_enabled(&t)).unwrap_or(true);
                if !enabled {
                    list.disabled += 1;
                    continue;
                }
                let label = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
                list.enabled.push(StartupItem::new(label, location));
            }
        }
        Availability::Value(list)
    }

    fn power(&mut self) -> PowerState {
        let saver_on = match exec::run(Tool::Pmset, &["-g"], Duration::from_secs(5)) {
            Ok(text) => low_power_mode(&text)
                .map_or_else(|| Availability::not_supported("This Mac has no Low Power Mode"), Availability::Value),
            Err(e) => Availability::Error(e),
        };
        PowerState {
            mode: Availability::not_supported("macOS has no power plans; Low Power Mode is the only switch"),
            saver_on,
            on_ac: crate::macos::on_ac(),
        }
    }

    fn restart_signals(&mut self) -> Vec<RestartSignal> {
        vec![RestartSignal {
            name: "Restart-needed flag",
            source: "none",
            strong: true,
            present: Availability::not_supported("macOS doesn't publish a restart-needed flag; Software Update shows it"),
        }]
    }

    fn uptime_s(&mut self) -> Availability<u64> {
        uptime()
    }

    fn drive_health(&mut self) -> Availability<Vec<DriveHealth>> {
        match crate::macos::profiler(&["SPNVMeDataType", "SPSerialATADataType"]) {
            Ok(v) => {
                let list = mac_drives(&v);
                if list.is_empty() {
                    Availability::not_supported("macOS reported no SMART status for any drive")
                } else {
                    Availability::Value(list)
                }
            }
            Err(e) => Availability::Error(e),
        }
    }

    fn temperatures(&mut self) -> Availability<Vec<Temperature>> {
        Availability::not_supported("macOS has no public interface for temperature sensors")
    }

    fn fans(&mut self) -> Availability<Vec<Fan>> {
        Availability::not_supported("macOS has no public interface for fan speeds")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_without_failing() {
        let mut p = MacScanProbe;
        assert!(p.volumes().is_available());
        assert!(p.startup_items().is_available());
        assert!(p.uptime_s().is_available());
        let _ = p.power();
    }
}
