//! Fallback for operating systems without a dedicated adapter (the BSDs, for example).
//! Live CPU/memory/disk/network come from sysinfo; everything else says it isn't implemented.

use std::path::Path;

use fp_model::{
    Availability, BatteryReading, DeviceInfo, EndOutcome, LocalDate, ProcessKind, TrackingSupport,
};
use sysinfo::System;

use crate::common::{self, NetFilter, SysinfoSampler};
use crate::processes::{FileInfo, ProcessHooks, Raw, SysinfoLister};
use crate::scan::{fixed_volumes, uptime};
use crate::{
    ForegroundProbe, MetricsSampler, Platform, PowerState, ProcessLister, RestartSignal, ScanProbe, StartupList,
    VolumeInfo,
};

pub(crate) struct OtherPlatform;

const NOT_YET: &str = "Not implemented for this operating system yet";

fn battery_now() -> Availability<BatteryReading> {
    Availability::not_supported(NOT_YET)
}

impl Platform for OtherPlatform {
    fn device_info(&self) -> DeviceInfo {
        let (cpu_name, logical_cores, physical_cores) = common::cpu_facts();
        DeviceInfo {
            host_name: common::host_name(),
            manufacturer: Availability::not_supported(NOT_YET),
            model: Availability::not_supported(NOT_YET),
            os_name: System::long_os_version()
                .map_or_else(|e| Availability::Error(e.to_string()), Availability::Value),
            os_version: System::os_version()
                .map_or_else(|e| Availability::Error(e.to_string()), Availability::Value),
            cpu_name,
            logical_cores,
            physical_cores,
            memory_total_bytes: common::memory_total(),
            battery_health: Availability::not_supported(NOT_YET),
            network_adapters: Availability::not_supported(NOT_YET),
            boot_time_unix_s: crate::scan::boot_time(),
        }
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        Box::new(SysinfoSampler::new("/", None, battery_now, None, NetFilter::Names(None)))
    }

    fn process_lister(&self) -> Box<dyn ProcessLister> {
        Box::new(SysinfoLister::new(OtherHooks))
    }

    fn foreground_probe(&self) -> Box<dyn ForegroundProbe> {
        Box::new(NoForeground)
    }

    fn end_process(&self, _pid: u32, _started_unix_s: Option<u32>) -> EndOutcome {
        EndOutcome::Refused { reason: NOT_YET.into() }
    }

    fn app_icon(&self, _exe_path: &str) -> Option<String> {
        None
    }

    fn scan_probe(&self) -> Box<dyn ScanProbe> {
        Box::new(OtherScanProbe)
    }

    fn device_probe(&self) -> Box<dyn crate::DeviceProbe> {
        Box::new(OtherDeviceProbe)
    }
}

/// No device adapter on this OS yet; every answer says so.
struct OtherDeviceProbe;

const NOT_YET: &str = "Device checks aren't available on this operating system yet";

impl crate::DeviceProbe for OtherDeviceProbe {
    fn devices(&mut self) -> Result<Vec<crate::RawDevice>, String> {
        Err(NOT_YET.into())
    }

    fn service(&mut self, _role: crate::ServiceRole) -> crate::ServiceReading {
        crate::ServiceReading { display: String::new(), name: String::new(), status: Availability::not_supported(NOT_YET) }
    }

    fn consent(&mut self, _kind: crate::ConsentKind) -> Availability<crate::Consent> {
        Availability::not_supported(NOT_YET)
    }

    fn wifi_links(&mut self) -> Availability<Vec<bool>> {
        Availability::not_supported(NOT_YET)
    }
}

/// Free space and uptime come from sysinfo; the rest has no adapter on this OS yet.
struct OtherScanProbe;

impl ScanProbe for OtherScanProbe {
    fn prime(&mut self) {}

    fn disk_busy_percent(&mut self) -> Availability<f64> {
        Availability::not_supported(NOT_YET)
    }

    fn volumes(&mut self) -> Availability<Vec<VolumeInfo>> {
        fixed_volumes("/")
    }

    fn startup_items(&mut self) -> Availability<StartupList> {
        Availability::not_supported(NOT_YET)
    }

    fn power(&mut self) -> PowerState {
        PowerState {
            mode: Availability::not_supported(NOT_YET),
            saver_on: Availability::not_supported(NOT_YET),
            on_ac: Availability::not_supported(NOT_YET),
        }
    }

    fn restart_signals(&mut self) -> Vec<RestartSignal> {
        vec![RestartSignal {
            name: "Restart-needed flag",
            source: "none",
            strong: true,
            present: Availability::not_supported(NOT_YET),
        }]
    }

    fn uptime_s(&mut self) -> Availability<u64> {
        uptime()
    }
}

/// Lists processes read-only: nothing can be ended until this OS has its own rules.
struct OtherHooks;

impl ProcessHooks for OtherHooks {
    fn classify(&mut self, raw: &Raw) -> ProcessKind {
        if raw.pid <= 1 { ProcessKind::System } else { ProcessKind::User }
    }

    fn protected(&self, _raw: &Raw, _kind: ProcessKind) -> Option<String> {
        Some(NOT_YET.into())
    }

    fn file_info(&mut self, _exe: &Path) -> FileInfo {
        FileInfo { publisher: Availability::not_supported(NOT_YET), description: None }
    }

    fn system_reason(&self) -> &'static str {
        NOT_YET
    }
}

struct NoForeground;

impl ForegroundProbe for NoForeground {
    fn support(&self) -> TrackingSupport {
        TrackingSupport::Unsupported { reason: NOT_YET.into() }
    }

    fn foreground_exe(&mut self) -> Option<String> {
        None
    }
}

/// Today's date (UTC: no local-time adapter for this OS yet).
pub fn local_today() -> LocalDate {
    crate::common::utc_today()
}
