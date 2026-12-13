//! The Windows scan probe: disk activity, volumes, startup items, power settings, restart
//! flags and uptime. Every read is a standard-user query; nothing is changed.

use fp_model::Availability;

use super::disk::DiskActiveTime;
use super::health::{self, ThermalZones};
use super::registry::{self, RegError, HKEY_LOCAL_MACHINE};
use super::{power, power_mode, startup};
use crate::scan::{fixed_volumes, uptime};
use crate::{DriveHealth, Fan, PowerState, RestartSignal, ScanProbe, StartupList, Temperature, VolumeInfo};

#[derive(Default)]
pub(crate) struct WinScanProbe {
    disk: DiskActiveTime,
    zones: ThermalZones,
}

fn present(r: Result<bool, RegError>) -> Availability<bool> {
    match r {
        Ok(b) => Availability::Value(b),
        Err(RegError::AccessDenied) => Availability::PermissionRequired,
        Err(RegError::Other(code)) => Availability::Error(format!("Registry error {code}")),
    }
}

impl ScanProbe for WinScanProbe {
    fn prime(&mut self) {
        self.disk.prime();
    }

    fn disk_busy_percent(&mut self) -> Availability<f64> {
        self.disk.read().map_or_else(Availability::Error, Availability::Value)
    }

    fn volumes(&mut self) -> Availability<Vec<VolumeInfo>> {
        let drive = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
        fixed_volumes(&format!("{drive}\\"))
    }

    fn startup_items(&mut self) -> Availability<StartupList> {
        startup::startup_items()
    }

    fn power(&mut self) -> PowerState {
        let (saver_on, on_ac) = power::saver_and_ac();
        PowerState { mode: power_mode::power_mode(), saver_on, on_ac }
    }

    fn restart_signals(&mut self) -> Vec<RestartSignal> {
        const WU: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\WindowsUpdate\Auto Update\RebootRequired";
        const CBS: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Component Based Servicing\RebootPending";
        const SESSION: &str = r"SYSTEM\CurrentControlSet\Control\Session Manager";
        vec![
            RestartSignal {
                name: "Windows Update restart flag",
                source: r"HKLM\…\WindowsUpdate\Auto Update\RebootRequired",
                strong: true,
                present: present(registry::key_exists(HKEY_LOCAL_MACHINE, WU)),
            },
            RestartSignal {
                name: "Servicing restart flag",
                source: r"HKLM\…\Component Based Servicing\RebootPending",
                strong: true,
                present: present(registry::key_exists(HKEY_LOCAL_MACHINE, CBS)),
            },
            RestartSignal {
                name: "Files waiting to be replaced at restart",
                source: r"HKLM\…\Session Manager\PendingFileRenameOperations",
                strong: false,
                present: present(registry::value_exists(HKEY_LOCAL_MACHINE, SESSION, "PendingFileRenameOperations")),
            },
        ]
    }

    fn uptime_s(&mut self) -> Availability<u64> {
        uptime()
    }

    fn drive_health(&mut self) -> Availability<Vec<DriveHealth>> {
        health::drive_health()
    }

    fn temperatures(&mut self) -> Availability<Vec<Temperature>> {
        self.zones.read()
    }

    fn fans(&mut self) -> Availability<Vec<Fan>> {
        Availability::not_supported("Windows has no standard fan-speed reading; the PC maker's own app may show it")
    }
}
