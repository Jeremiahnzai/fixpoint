//! macOS adapter (M8, read-only in v1 per spec §9). Live CPU, memory, disk and network come
//! from sysinfo; the rest from the allowlisted read-only tools in `exec` (`sysctl`, `pmset`,
//! `ioreg`, `system_profiler`). Nothing here can change the system, and ending a process
//! is refused.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use fp_model::{Availability, BatteryHealth, BatteryReading, DeviceInfo, EndOutcome};
use sysinfo::System;

use crate::common::{self, NetFilter, SysinfoSampler};
use crate::exec::{self, Tool};
use crate::macos_apps::{MacForeground, MacHooks, READ_ONLY};
use crate::macos_parse as parse;
use crate::processes::SysinfoLister;
use crate::{ForegroundProbe, MetricsSampler, Platform, ProcessLister, ScanProbe};

pub use crate::macos_apps::local_today;

pub(crate) struct MacPlatform;

const QUICK: Duration = Duration::from_secs(5);
/// `system_profiler` can take several seconds on a busy Mac.
pub(crate) const PROFILER: Duration = Duration::from_secs(30);

pub(crate) fn sysctl(name: &str) -> Option<String> {
    exec::run(Tool::Sysctl, &["-n", name], QUICK).ok().map(|s| s.trim().to_owned()).filter(|s| !s.is_empty())
}

/// `system_profiler -json <types…>`, parsed.
pub(crate) fn profiler(types: &[&str]) -> Result<serde_json::Value, String> {
    let mut args = vec!["-json", "-detailLevel", "mini"];
    args.extend_from_slice(types);
    let out = exec::run(Tool::SystemProfiler, &args, PROFILER)?;
    serde_json::from_str(&out).map_err(|e| format!("system_profiler's output couldn't be read: {e}"))
}

impl Platform for MacPlatform {
    fn device_info(&self) -> DeviceInfo {
        let (cpu_name, logical_cores, physical_cores) = common::cpu_facts();
        let os_version = match (System::os_version(), sysctl("kern.osversion")) {
            (Ok(v), Some(build)) => Availability::Value(format!("{v} ({build})")),
            (Ok(v), None) => Availability::Value(v),
            (Err(e), _) => Availability::Error(e.to_string()),
        };
        DeviceInfo {
            host_name: common::host_name(),
            manufacturer: Availability::Value("Apple".into()),
            model: sysctl("hw.model")
                .map_or_else(|| Availability::Error("The model couldn't be read".into()), Availability::Value),
            os_name: System::long_os_version()
                .map_or_else(|e| Availability::Error(e.to_string()), Availability::Value),
            os_version,
            cpu_name,
            logical_cores,
            physical_cores,
            memory_total_bytes: common::memory_total(),
            battery_health: battery_health(),
            network_adapters: profiler(&["SPNetworkDataType"])
                .map_or_else(Availability::Error, |v| Availability::Value(parse::network_adapters(&v))),
            boot_time_unix_s: crate::scan::boot_time(),
        }
    }

    fn sampler(&self) -> Box<dyn MetricsSampler> {
        Box::new(SysinfoSampler::new("/", None, battery_now, None, NetFilter::Names(None)))
    }

    fn process_lister(&self) -> Box<dyn ProcessLister> {
        Box::new(SysinfoLister::new(MacHooks::new()))
    }

    fn foreground_probe(&self) -> Box<dyn ForegroundProbe> {
        Box::new(MacForeground)
    }

    fn end_process(&self, _pid: u32, _started_unix_s: Option<u32>) -> EndOutcome {
        EndOutcome::Refused { reason: READ_ONLY.into() }
    }

    fn app_icon(&self, _exe_path: &str) -> Option<String> {
        None // icons live in app bundles (.icns), not in executables
    }

    fn scan_probe(&self) -> Box<dyn ScanProbe> {
        Box::new(crate::macos_scan::MacScanProbe)
    }

    fn device_probe(&self) -> Box<dyn crate::DeviceProbe> {
        Box::new(crate::macos_devices::MacDeviceProbe::default())
    }

    fn wifi_probe(&self) -> Box<dyn crate::WifiProbe> {
        Box::new(crate::macos_wifi::MacWifi::default())
    }
}

/// `pmset -g batt`, cached for 30 s: the live view samples every second, and starting a
/// process that often would break the idle CPU budget (§8).
fn pmset_batt() -> Option<(Option<BatteryReading>, bool)> {
    type Cached = Option<(Instant, Option<(Option<BatteryReading>, bool)>)>;
    static CACHE: Mutex<Cached> = Mutex::new(None);
    let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, v)) = cache.as_ref() {
        if at.elapsed() < Duration::from_secs(30) {
            return v.clone();
        }
    }
    let v = exec::run(Tool::Pmset, &["-g", "batt"], QUICK).ok().and_then(|t| parse::pmset_batt(&t));
    *cache = Some((Instant::now(), v.clone()));
    v
}

pub(crate) fn on_ac() -> Availability<bool> {
    pmset_batt().map_or_else(|| Availability::Error("pmset couldn't be read".into()), |(_, ac)| Availability::Value(ac))
}

fn battery_now() -> Availability<BatteryReading> {
    match pmset_batt() {
        Some((Some(r), _)) => Availability::Value(r),
        Some((None, _)) => Availability::not_supported("No battery detected"),
        None => Availability::Error("The battery couldn't be read (pmset)".into()),
    }
}

fn battery_health() -> Availability<BatteryHealth> {
    if matches!(pmset_batt(), Some((None, _))) {
        return Availability::not_supported("No battery detected");
    }
    match exec::run(Tool::Ioreg, &["-r", "-c", "AppleSmartBattery"], QUICK) {
        Ok(text) => parse::battery_health(&parse::ioreg_numbers(&text)).map_or_else(
            || Availability::not_supported("The battery doesn't report its capacity"),
            Availability::Value,
        ),
        Err(e) => Availability::Error(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs on the macOS CI runner (a VM without a battery): honest, never zero.
    #[test]
    fn device_info_on_this_machine() {
        let info = MacPlatform.device_info();
        assert!(info.os_name.is_available(), "{:?}", info.os_name);
        assert!(info.model.is_available(), "{:?}", info.model);
        assert!(info.memory_total_bytes.is_available());
        assert!(matches!(MacPlatform.end_process(1, None), EndOutcome::Refused { .. }));
    }
}
