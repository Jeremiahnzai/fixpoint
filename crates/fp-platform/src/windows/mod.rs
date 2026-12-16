//! Windows adapter: sysinfo for memory and disk, the "% Processor Utility" counter for
//! CPU (what Task Manager shows), `GetIfEntry2` on hardware adapters for network,
//! `GetSystemPowerStatus` for live battery state and WMI for static facts (model, OS
//! edition, battery capacity, network adapters). Cleanup reads the Uninstall keys, the
//! Store package manager and UserAssist (`apps`, `store`, `launches`, `cleanup`).

mod apps;
mod cleanup;
mod connectivity;
mod device_probe;
mod devices;
mod disk;
mod ffi;
mod foreground;
mod health;
mod icon;
mod known;
mod launches;
mod net;
mod pdh;
pub(crate) mod ping;
mod power;
mod power_mode;
mod procs;
mod registry;
mod scan;
mod services;
mod shell;
mod startup;
mod store;
mod wifi;
mod wlan;
mod wmi_info;

pub use self::connectivity::connectivity as current_connectivity;
pub use foreground::local_today;

use fp_model::{Availability, DeviceInfo, EndOutcome};

use crate::common::{self, NetFilter, SysinfoSampler};
use crate::processes::SysinfoLister;
use crate::{CleanupProbe, DeviceProbe, ForegroundProbe, MetricsSampler, Platform, ProcessLister, ScanProbe};

pub(crate) struct WindowsPlatform;

impl Platform for WindowsPlatform {
    fn device_info(&self) -> DeviceInfo {
        let (cpu_name, logical_cores, physical_cores) = common::cpu_facts();
        let wmi = wmi_info::gather();
        let battery_health = if power::has_battery() {
            wmi.battery_health
        } else {
            Availability::not_supported("No battery detected")
        };
        DeviceInfo {
            host_name: common::host_name(),
            manufacturer: wmi.manufacturer,
            model: wmi.model,
            os_name: wmi.os_name,
            os_version: wmi.os_version,
            cpu_name,
            logical_cores,
            physical_cores,
            memory_total_bytes: common::memory_total(),
            battery_health,
            network_adapters: wmi.network_adapters,
            boot_time_unix_s: crate::scan::boot_time(),
        }
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        Box::new(SysinfoSampler::new(
            format!("{drive}\\"),
            Some(Box::new(pdh::ProcessorUtility::default())),
            power::battery_now,
            Some(Box::new(net::HardwareCounters::default())),
            NetFilter::Lazy(wmi_info::hardware_adapter_names),
        ))
    }

    fn process_lister(&self) -> Box<dyn ProcessLister> {
        Box::new(SysinfoLister::new(procs::WinHooks::new()))
    }

    fn foreground_probe(&self) -> Box<dyn ForegroundProbe> {
        Box::new(foreground::WinForeground::default())
    }

    fn end_process(&self, pid: u32, started_unix_s: Option<u32>) -> EndOutcome {
        SysinfoLister::new(procs::WinHooks::new()).end(pid, started_unix_s)
    }

    fn app_icon(&self, exe_path: &str) -> Option<String> {
        icon::icon_data_url(std::path::Path::new(exe_path))
    }

    fn scan_probe(&self) -> Box<dyn ScanProbe> {
        Box::new(scan::WinScanProbe::default())
    }

    fn device_probe(&self) -> Box<dyn DeviceProbe> {
        Box::new(device_probe::WinDeviceProbe)
    }

    fn cleanup_probe(&self) -> Box<dyn CleanupProbe> {
        Box::new(cleanup::WinCleanup)
    }

    fn wifi_probe(&self) -> Box<dyn crate::WifiProbe> {
        Box::new(wlan::WinWifi)
    }
}
