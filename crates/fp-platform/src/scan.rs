//! Readings only a scan needs (M4): disk activity, every fixed volume, startup items, power
//! settings and restart flags. Kept out of the live sampler so idle views never pay for them.

use fp_model::Availability;
use sysinfo::Disks;

use crate::health::{DriveHealth, Fan, Temperature};

/// One mounted, fixed volume.
#[derive(Debug, Clone, PartialEq)]
pub struct VolumeInfo {
    pub mount: String,
    pub total_bytes: f64,
    pub available_bytes: f64,
    /// The volume the OS runs from.
    pub is_system: bool,
}

/// A program that starts when the user signs in. Only its name is kept, never the command
/// line, so no paths or arguments end up in findings or reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupItem {
    pub name: String,
    /// Where it's registered, e.g. "Registry (this user)".
    pub location: &'static str,
    /// How to switch it off and on again, where FixPoint can (M6).
    pub switch: Option<StartupSwitch>,
}

impl StartupItem {
    pub fn new(name: impl Into<String>, location: &'static str) -> Self {
        Self { name: name.into(), location, switch: None }
    }
}

/// Windows: the `StartupApproved` value Task Manager writes to switch an entry off.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupSwitch {
    /// `HKLM` (all users, needs administrator) rather than `HKCU`.
    pub machine: bool,
    /// `Run`, `Run32` or `StartupFolder`.
    pub sub: &'static str,
    /// The registry value name or the Startup-folder file name, exactly as stored.
    pub value: String,
}

/// Startup items that are switched on, and where they were looked for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartupList {
    pub enabled: Vec<StartupItem>,
    /// Items present but switched off (Task Manager's "Disabled").
    pub disabled: usize,
    /// Human-readable list of the places checked, and what isn't covered.
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PowerProfile {
    /// Favours battery life over speed.
    Saver,
    Balanced,
    Performance,
    /// A custom or vendor plan FixPoint can't classify.
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PowerMode {
    pub profile: PowerProfile,
    /// The OS's own name for it, e.g. "Best power efficiency".
    pub label: String,
    pub source: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PowerState {
    pub mode: Availability<PowerMode>,
    /// Battery saver / Energy saver.
    pub saver_on: Availability<bool>,
    pub on_ac: Availability<bool>,
}

/// One OS flag that says a restart is pending.
#[derive(Debug, Clone, PartialEq)]
pub struct RestartSignal {
    pub name: &'static str,
    pub source: &'static str,
    /// A strong signal is enough on its own; weak ones only count when another agrees.
    pub strong: bool,
    pub present: Availability<bool>,
}

/// What the OS says about internet access (Windows' network connectivity hint).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Connectivity {
    None,
    /// Connected to a network, but it doesn't reach the internet.
    LocalOnly,
    /// Internet behind a sign-in page (captive portal) or otherwise limited.
    Constrained,
    Internet,
}

/// Probes a scan runs. Cheap to create; nothing is read until a method is called.
pub trait ScanProbe: Send {
    /// Baseline for rate counters (disk activity).
    fn prime(&mut self);
    /// Busiest physical disk's active time since the previous call, 0–100.
    fn disk_busy_percent(&mut self) -> Availability<f64>;
    fn volumes(&mut self) -> Availability<Vec<VolumeInfo>>;
    fn startup_items(&mut self) -> Availability<StartupList>;
    fn power(&mut self) -> PowerState;
    fn restart_signals(&mut self) -> Vec<RestartSignal>;
    /// Seconds since the OS last booted.
    fn uptime_s(&mut self) -> Availability<u64>;
    /// Each physical drive's own health verdict (SMART or the OS's equivalent).
    fn drive_health(&mut self) -> Availability<Vec<DriveHealth>> {
        Availability::not_supported("Drive health isn't read on this operating system yet")
    }
    /// Temperature sensors the OS exposes, read now. Cheap: a scan reads them every few seconds.
    fn temperatures(&mut self) -> Availability<Vec<Temperature>> {
        Availability::not_supported("Temperatures aren't read on this operating system yet")
    }
    fn fans(&mut self) -> Availability<Vec<Fan>> {
        Availability::not_supported("Fan speeds aren't read on this operating system yet")
    }
}

/// Fixed (non-removable) volumes with a size, via sysinfo. `system_mount` is compared
/// case-insensitively, e.g. `C:\` or `/`.
pub(crate) fn fixed_volumes(system_mount: &str) -> Availability<Vec<VolumeInfo>> {
    let disks = match Disks::new_with_refreshed_list() {
        Ok(d) => d,
        Err(e) => return Availability::Error(format!("Drives couldn't be listed: {e}")),
    };
    let want = system_mount.to_lowercase();
    let mut out: Vec<VolumeInfo> = Vec::new();
    for d in disks.iter() {
        let mount = d.mount_point().to_string_lossy().into_owned();
        let fs = d.file_system().to_string_lossy().to_lowercase();
        // Pseudo and network file systems aren't local drives the user can clean up.
        let skip = ["squashfs", "overlay", "tmpfs", "devtmpfs", "efivarfs", "ramfs", "nfs", "nfs4", "cifs", "smb3"];
        if d.is_removable() || d.total_space() == 0 || skip.contains(&fs.as_str()) || fs.starts_with("fuse.") {
            continue;
        }
        if out.iter().any(|v| v.mount == mount) {
            continue;
        }
        out.push(VolumeInfo {
            is_system: mount.to_lowercase() == want,
            mount,
            total_bytes: d.total_space() as f64,
            available_bytes: d.available_space() as f64,
        });
    }
    if out.is_empty() {
        Availability::Error("No fixed drives were reported".into())
    } else {
        Availability::Value(out)
    }
}

pub(crate) fn uptime() -> Availability<u64> {
    match sysinfo::System::uptime() {
        Ok(0) => Availability::Error("The OS didn't report its uptime".into()),
        Ok(s) => Availability::Value(s),
        Err(e) => Availability::Error(e.to_string()),
    }
}

/// When the OS last started, in Unix seconds: the clock now minus the uptime the OS reports.
pub(crate) fn boot_time() -> Availability<u32> {
    let Ok(now) = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) else {
        return Availability::Error("The system clock is set before 1970".into());
    };
    match uptime() {
        Availability::Value(up) => u32::try_from(now.as_secs().saturating_sub(up))
            .map_or_else(|_| Availability::Error("The boot time is out of range".into()), Availability::Value),
        Availability::NotSupported { reason } => Availability::NotSupported { reason },
        Availability::PermissionRequired => Availability::PermissionRequired,
        Availability::Error(e) => Availability::Error(e),
    }
}

#[cfg(test)]
mod boot_tests {
    #[test]
    fn boot_time_is_in_the_past() {
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs();
        match super::boot_time() {
            fp_model::Availability::Value(b) => assert!(u64::from(b) <= now && u64::from(b) > 1_000_000_000),
            other => panic!("boot time unavailable on the CI runner: {other:?}"),
        }
    }
}
