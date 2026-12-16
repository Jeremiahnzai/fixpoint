//! Platform adapters (spec §3, §4).
//!
//! Every OS-specific reading sits behind [`Platform`] and [`MetricsSampler`], so
//! `fp-engine` can be tested headless against [`mock`]. Every reading is an
//! `Availability<T>`: an adapter says why a value is missing instead of returning 0 (H8).

mod cleanup;
mod common;
#[cfg(any(windows, test))]
mod encode;
mod devices;
#[cfg(any(target_os = "linux", target_os = "macos"))]
mod exec;
pub mod files;
mod fwupd;
mod health;
#[cfg(any(target_os = "linux", target_os = "macos", test))]
mod health_parse;
#[cfg(any(target_os = "linux", test))]
mod hwmon;
pub mod mock;
mod mock_devices;
mod ping;
mod processes;
mod scan;
mod wifi;
#[cfg(any(target_os = "linux", target_os = "macos", test))]
mod wifi_parse;

#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod linux_apps;
#[cfg(target_os = "linux")]
mod linux_devices;
#[cfg(target_os = "linux")]
mod linux_health;
#[cfg(target_os = "linux")]
mod linux_scan;
#[cfg(target_os = "linux")]
mod linux_services;
#[cfg(target_os = "linux")]
mod linux_wifi;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(target_os = "macos")]
mod macos_apps;
#[cfg(target_os = "macos")]
mod macos_devices;
#[cfg(any(target_os = "macos", test))]
mod macos_parse;
#[cfg(target_os = "macos")]
mod macos_scan;
#[cfg(target_os = "macos")]
mod macos_wifi;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
mod other;
#[cfg(windows)]
mod windows;

use std::sync::Arc;

use fp_model::{DeviceInfo, EndOutcome, MetricsSample, Os, ProcessInfo, TrackingSupport};

pub use cleanup::{
    AppId, CleanupProbe, LaunchRecord, LaunchTarget, LeftoverRoot, NoCleanup, RawApp, RawInventory, TempClean,
};
pub use devices::{
    Backlight, Consent, ConsentKind, DeviceProbe, Radio, RadioSwitch, RawCondition, RawDevice, RunState, ServiceReading,
    ServiceRole, ServiceStatus, StartType,
};
pub use fwupd::{native_firmware, FirmwareSource};
pub use health::{DriveHealth, DriveState, Fan, SensorKind, Temperature};
pub use scan::{
    Connectivity, PowerMode, PowerProfile, PowerState, RestartSignal, ScanProbe, StartupItem, StartupList, StartupSwitch,
    VolumeInfo,
};
pub use wifi::{NoWifi, WifiProbe};
pub use ping::{check_host, Pinger, ECHO_TIMEOUT};

/// Identity of the machine the app is running on.
pub trait SystemIdentity: Send + Sync {
    fn os(&self) -> Os;
    fn arch(&self) -> &str;
}

/// The adapter for the OS this binary was compiled for.
#[derive(Debug, Default, Clone, Copy)]
pub struct Native;

impl SystemIdentity for Native {
    fn os(&self) -> Os {
        Os::current()
    }

    fn arch(&self) -> &str {
        std::env::consts::ARCH
    }
}

/// Read-only access to one machine.
pub trait Platform: Send + Sync {
    /// Mostly static facts. May be slow (WMI, sysfs); call it from a blocking thread.
    fn device_info(&self) -> DeviceInfo;
    /// A fresh sampler for live readings. Cheap: no OS queries until [`MetricsSampler::prime`].
    fn sampler(&self) -> Box<dyn MetricsSampler>;
    /// A fresh process lister for the Running table.
    fn process_lister(&self) -> Box<dyn ProcessLister>;
    /// Reports which executable is in front, for opt-in screen time.
    fn foreground_probe(&self) -> Box<dyn ForegroundProbe>;
    /// End a process the user confirmed, after re-checking that it's allowed and that `pid`
    /// still belongs to the process that started at `started_unix_s`. Slow: blocking thread.
    fn end_process(&self, pid: u32, started_unix_s: Option<u32>) -> EndOutcome;
    /// The executable's icon as a `data:image/png;base64,…` URL, if it has one.
    fn app_icon(&self, exe_path: &str) -> Option<String>;
    /// Probes for a diagnostics scan. Cheap: nothing is read until a probe method runs.
    fn scan_probe(&self) -> Box<dyn ScanProbe>;
    /// Device, service and privacy-setting facts (M5). Cheap until a method runs.
    fn device_probe(&self) -> Box<dyn DeviceProbe>;
    /// Installed apps, junk files, the Recycle Bin and personal folders (Cleanup & Unused
    /// Apps). Cheap until a method runs. Windows only for now; elsewhere it says so (H8).
    fn cleanup_probe(&self) -> Box<dyn CleanupProbe> {
        Box::new(NoCleanup)
    }
    /// Nearby Wi-Fi access points and this PC's own connection (Wi-Fi Radar). Read-only.
    fn wifi_probe(&self) -> Box<dyn WifiProbe> {
        Box::new(NoWifi)
    }
}

/// Lists running processes. CPU shares are computed between consecutive calls.
pub trait ProcessLister: Send {
    /// Take a CPU baseline, so the first list doesn't show every process at 0 %.
    fn prime(&mut self);
    fn list(&mut self) -> Result<Vec<ProcessInfo>, String>;
}

/// Which executable is in front. Implementations must never read window titles, URLs or
/// document names (H9); `tests/no_window_titles.rs` checks the source for the APIs that do.
pub trait ForegroundProbe: Send {
    fn support(&self) -> TrackingSupport;
    /// File name of the foreground app's executable, or `None` (locked, nothing in front,
    /// unsupported).
    fn foreground_exe(&mut self) -> Option<String>;
}

#[cfg(target_os = "linux")]
pub use linux::local_today;
#[cfg(target_os = "macos")]
pub use macos::local_today;
#[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
pub use other::local_today;
#[cfg(windows)]
pub use windows::local_today;

/// Produces live samples. Rates (CPU, network) are computed between consecutive calls.
pub trait MetricsSampler: Send {
    /// Take a baseline without producing a sample. Call before the first `sample()` and
    /// after any pause, so the first value isn't an average over the pause.
    fn prime(&mut self);
    fn sample(&mut self) -> MetricsSample;
}

/// Whether this PC reaches the internet, as the OS judges it. Windows only for now.
#[cfg(not(windows))]
pub fn connectivity() -> fp_model::Availability<Connectivity> {
    fp_model::Availability::not_supported("Connectivity is only read on Windows in this version")
}
#[cfg(windows)]
pub use windows::current_connectivity as connectivity;

/// The platform adapter for the current OS.
pub fn native() -> Arc<dyn Platform> {
    #[cfg(windows)]
    let platform = windows::WindowsPlatform;
    #[cfg(target_os = "linux")]
    let platform = linux::LinuxPlatform;
    #[cfg(target_os = "macos")]
    let platform = macos::MacPlatform;
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    let platform = other::OtherPlatform;
    Arc::new(platform)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn native_matches_compile_target() {
        assert_eq!(Native.arch(), std::env::consts::ARCH);
        assert_eq!(Native.os(), Os::current());
    }
}
