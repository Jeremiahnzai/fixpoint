//! Linux drive health and temperatures (spec §9). Temperatures and fans come from
//! `/sys/class/hwmon`; drive health from `smartctl` when smartmontools is installed. Opening a
//! disk for SMART usually needs administrator rights, which FixPoint never uses to read (H2):
//! the result then says so instead of guessing.

use std::fs;
use std::path::Path;
use std::time::Duration;

use fp_model::Availability;

use crate::exec::{self, Tool};
use crate::health::{safe_device_name, DriveHealth, DriveState, Fan, Temperature};
use crate::health_parse::{smartctl, SmartRead, SMARTCTL};
use crate::hwmon;

const HWMON: &str = "/sys/class/hwmon";
const SMART_LIMIT: Duration = Duration::from_secs(10);

/// Whole physical disks: `/sys/block` entries backed by a device (not loop, RAM, zram,
/// device-mapper, RAID or optical).
fn disks() -> Vec<String> {
    let skip = ["loop", "ram", "zram", "dm-", "md", "sr", "fd", "nbd"];
    let mut out: Vec<String> = fs::read_dir("/sys/block")
        .map(|it| {
            it.flatten()
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| !skip.iter().any(|p| n.starts_with(p)) && safe_device_name(n))
                .filter(|n| Path::new("/sys/block").join(n).join("device").exists())
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn model(disk: &str) -> String {
    fs::read_to_string(Path::new("/sys/block").join(disk).join("device/model"))
        .ok()
        .map(|m| m.trim().to_owned())
        .filter(|m| !m.is_empty())
        .unwrap_or_else(|| format!("/dev/{disk}"))
}

pub(crate) fn drive_health() -> Availability<Vec<DriveHealth>> {
    let disks = disks();
    if disks.is_empty() {
        return Availability::not_supported("No physical disks are listed in /sys/block");
    }
    let (mut out, mut denied) = (Vec::new(), 0usize);
    for disk in &disks {
        let dev = format!("/dev/{disk}");
        let outcome = match exec::run(Tool::Smartctl, &["--json=c", "--info", "--health", dev.as_str()], SMART_LIMIT) {
            Err(e) if e.ends_with("isn't installed") => {
                return Availability::not_supported("Drive health needs smartctl (package smartmontools), which isn't installed");
            }
            Err(e) => Err(e),
            Ok(text) => smartctl(&text, &dev),
        };
        let unknown = |detail: String| DriveHealth {
            name: model(disk),
            state: DriveState::Unknown,
            detail,
            wear_percent: None,
            source: SMARTCTL,
        };
        match outcome {
            Ok(SmartRead::Read(h)) => out.push(h),
            Ok(SmartRead::NoPermission) => {
                denied += 1;
                out.push(unknown("Reading SMART needs administrator rights (try `sudo smartctl -H` yourself)".into()));
            }
            Ok(SmartRead::NoVerdict(why)) | Err(why) => out.push(unknown(why)),
        }
    }
    if denied == disks.len() {
        return Availability::PermissionRequired;
    }
    Availability::Value(out)
}

pub(crate) fn temperatures() -> Availability<Vec<Temperature>> {
    let (temps, _) = hwmon::read(Path::new(HWMON));
    if temps.is_empty() {
        Availability::not_supported("No temperature sensors are exposed in /sys/class/hwmon (a sensor driver may not be loaded)")
    } else {
        Availability::Value(temps)
    }
}

pub(crate) fn fans() -> Availability<Vec<Fan>> {
    let (_, fans) = hwmon::read(Path::new(HWMON));
    if fans.is_empty() {
        Availability::not_supported("No fan sensors are exposed in /sys/class/hwmon; many laptops control their fans in firmware without reporting them")
    } else {
        Availability::Value(fans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs on the CI runner: whatever the answer, it must say why when there's no value.
    #[test]
    fn reads_this_machine() {
        for d in disks() {
            assert!(safe_device_name(&d));
        }
        match drive_health() {
            Availability::Value(list) => assert!(!list.is_empty()),
            Availability::NotSupported { reason } => assert!(!reason.is_empty()),
            Availability::PermissionRequired => {}
            Availability::Error(e) => assert!(!e.is_empty()),
        }
        let _ = temperatures();
        let _ = fans();
    }
}
