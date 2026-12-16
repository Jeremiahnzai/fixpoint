//! Linux adapter: sysinfo for live readings, `/sys` for firmware, battery and network facts.

use std::fs;
use std::path::{Path, PathBuf};

use fp_model::{
    Availability, BatteryHealth, BatteryReading, DeviceInfo, EndOutcome, NetworkAdapter, NetworkKind,
    PowerSource,
};
use sysinfo::System;

use crate::common::{self, firmware_string, NetFilter, SysinfoSampler};
use crate::linux_apps::{LinuxHooks, X11Foreground};
use crate::processes::SysinfoLister;
use crate::{ForegroundProbe, MetricsSampler, Platform, ProcessLister, ScanProbe};

pub use crate::linux_apps::local_today;

pub(crate) struct LinuxPlatform;

pub(crate) fn read(p: impl AsRef<Path>) -> Option<String> {
    fs::read_to_string(p)
        .ok()
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
}

fn read_f64(p: impl AsRef<Path>) -> Option<f64> {
    read(p)?.parse().ok()
}

impl Platform for LinuxPlatform {
    fn device_info(&self) -> DeviceInfo {
        let (cpu_name, logical_cores, physical_cores) = common::cpu_facts();
        DeviceInfo {
            host_name: common::host_name(),
            manufacturer: firmware_string(read("/sys/class/dmi/id/sys_vendor")),
            model: firmware_string(read("/sys/class/dmi/id/product_name")),
            os_name: System::long_os_version()
                .map_or_else(|e| Availability::Error(e.to_string()), Availability::Value),
            os_version: System::kernel_version().map_or_else(
                |e| Availability::Error(e.to_string()),
                |v| Availability::Value(format!("Linux {v}")),
            ),
            cpu_name,
            logical_cores,
            physical_cores,
            memory_total_bytes: common::memory_total(),
            battery_health: battery_health(),
            network_adapters: Availability::Value(adapters()),
            boot_time_unix_s: crate::scan::boot_time(),
        }
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        Box::new(SysinfoSampler::new("/", None, battery_now, None, NetFilter::Lazy(physical_names)))
    }

    fn process_lister(&self) -> Box<dyn ProcessLister> {
        Box::new(SysinfoLister::new(LinuxHooks::new()))
    }

    fn foreground_probe(&self) -> Box<dyn ForegroundProbe> {
        Box::new(X11Foreground::new())
    }

    fn end_process(&self, pid: u32, started_unix_s: Option<u32>) -> EndOutcome {
        SysinfoLister::new(LinuxHooks::new()).end(pid, started_unix_s)
    }

    fn app_icon(&self, _exe_path: &str) -> Option<String> {
        None // icons live in .desktop files and icon themes, not in executables
    }

    fn scan_probe(&self) -> Box<dyn ScanProbe> {
        Box::new(crate::linux_scan::LinuxScanProbe::default())
    }

    fn device_probe(&self) -> Box<dyn crate::DeviceProbe> {
        Box::new(crate::linux_devices::LinuxDeviceProbe)
    }

    fn wifi_probe(&self) -> Box<dyn crate::WifiProbe> {
        Box::new(crate::linux_wifi::NmWifi)
    }
}

fn power_supplies() -> Vec<PathBuf> {
    fs::read_dir("/sys/class/power_supply")
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default()
}

fn battery_dir() -> Option<PathBuf> {
    power_supplies().into_iter().find(|p| {
        read(p.join("type")).as_deref() == Some("Battery") && read(p.join("present")).as_deref() != Some("0")
    })
}

pub(crate) fn ac_online() -> Option<bool> {
    power_supplies()
        .into_iter()
        .find(|p| read(p.join("type")).as_deref() == Some("Mains"))
        .and_then(|p| read(p.join("online")))
        .map(|v| v == "1")
}

fn battery_now() -> Availability<BatteryReading> {
    let Some(dir) = battery_dir() else {
        return Availability::not_supported("No battery detected");
    };
    let Some(percent) = read_f64(dir.join("capacity")) else {
        return Availability::Error("The battery charge level couldn't be read".into());
    };
    let status = read(dir.join("status")).unwrap_or_default();
    Availability::Value(BatteryReading {
        percent: percent.clamp(0.0, 100.0),
        charging: status == "Charging",
        power_source: match ac_online() {
            Some(true) => PowerSource::Ac,
            Some(false) => PowerSource::Battery,
            None => PowerSource::Unknown,
        },
        seconds_remaining: None,
    })
}

fn battery_health() -> Availability<BatteryHealth> {
    let Some(dir) = battery_dir() else {
        return Availability::not_supported("No battery detected");
    };
    let cycles = read(dir.join("cycle_count"))
        .and_then(|c| c.parse::<u32>().ok())
        .filter(|c| *c > 0);
    // energy_* is in µWh, charge_* in µAh.
    let energy = read_f64(dir.join("energy_full_design")).zip(read_f64(dir.join("energy_full")));
    let charge = read_f64(dir.join("charge_full_design")).zip(read_f64(dir.join("charge_full")));
    let health = match (energy, charge) {
        (Some((d, f)), _) => BatteryHealth::from_capacities(d / 1000.0, f / 1000.0, "mWh", cycles),
        (None, Some((d, f))) => BatteryHealth::from_capacities(d / 1000.0, f / 1000.0, "mAh", cycles),
        (None, None) => None,
    };
    health.map_or_else(
        || Availability::not_supported("The battery driver doesn't report its capacity"),
        Availability::Value,
    )
}

fn adapters() -> Vec<NetworkAdapter> {
    let Ok(dir) = fs::read_dir("/sys/class/net") else {
        return Vec::new();
    };
    let mut list: Vec<NetworkAdapter> = dir
        .flatten()
        .filter_map(|e| {
            let path = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            // Physical adapters have a backing device; virtual ones (lo, docker0, veth…) don't.
            if !path.join("device").exists() {
                return None;
            }
            let kind = if path.join("wireless").exists() || path.join("phy80211").exists() {
                NetworkKind::Wifi
            } else if read(path.join("type")).as_deref() == Some("1") {
                NetworkKind::Ethernet
            } else {
                NetworkKind::Other
            };
            let connected = read(path.join("operstate")).as_deref() == Some("up");
            let link_mbps = read_f64(path.join("speed")).filter(|s| connected && *s > 0.0);
            let description = fs::read_link(path.join("device/driver"))
                .ok()
                .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
                .unwrap_or_default();
            Some(NetworkAdapter { name, description, kind, connected, link_mbps })
        })
        .collect();
    list.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    list
}

fn physical_names() -> Option<Vec<String>> {
    let names: Vec<String> = adapters().into_iter().map(|a| a.name).collect();
    (!names.is_empty()).then_some(names)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs on the Linux CI runner (a VM with no battery): must be honest, not zero.
    #[test]
    fn device_info_on_this_machine() {
        let info = LinuxPlatform.device_info();
        assert!(info.os_name.is_available(), "{:?}", info.os_name);
        assert!(info.memory_total_bytes.is_available());
        if battery_dir().is_none() {
            assert!(matches!(info.battery_health, Availability::NotSupported { .. }));
            assert!(matches!(battery_now(), Availability::NotSupported { .. }));
        }
    }
}
