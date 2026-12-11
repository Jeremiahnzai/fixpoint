//! Fallback for operating systems without a dedicated adapter yet (macOS until M8).
//! Live CPU/memory/disk/network come from sysinfo; everything else says it isn't implemented.

use std::path::Path;

use fp_model::{
    Availability, BatteryReading, DeviceInfo, EndOutcome, LocalDate, ProcessKind, TrackingSupport,
};
use sysinfo::System;

use crate::common::{self, NetFilter, SysinfoSampler};
use crate::processes::{FileInfo, ProcessHooks, Raw, SysinfoLister};
use crate::{ForegroundProbe, MetricsSampler, Platform, ProcessLister};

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
