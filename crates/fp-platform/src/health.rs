//! Drive health, temperatures and fans (spec §9), as each OS publishes them. Nothing here is
//! estimated: a sensor that reports a placeholder is left out, and a drive that can't be read
//! says why (H8).

/// What a drive says about its own health.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DriveState {
    Healthy,
    /// The drive warns of trouble ahead: degraded, worn out or a SMART warning.
    Warning,
    /// The drive predicts its own failure, or the OS marks it unhealthy.
    Failing,
    /// The drive answered, but without a health verdict.
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DriveHealth {
    /// The model name the drive reports, e.g. "INTEL SSDPEMKF256G8H". Never a serial number.
    pub name: String,
    pub state: DriveState,
    /// What the OS said, in its own terms, e.g. "Health status: Healthy; operational status: OK".
    pub detail: String,
    /// Share of the rated write endurance used (NVMe "Percentage Used"), when reported.
    pub wear_percent: Option<f64>,
    pub source: &'static str,
}

/// What a temperature sensor measures, judged from the sensor's own name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SensorKind {
    Cpu,
    Gpu,
    Drive,
    Battery,
    /// Motherboard, chipset, Wi-Fi card or an ACPI zone whose name says nothing more.
    Board,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Temperature {
    /// The sensor's name as the OS gives it, e.g. "Package id 0 (coretemp)".
    pub label: String,
    pub kind: SensorKind,
    pub celsius: f64,
    /// The sensor's own critical limit, when it publishes one.
    pub critical_c: Option<f64>,
    pub source: &'static str,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Fan {
    pub label: String,
    pub rpm: f64,
}

/// Readings outside this range are placeholders: Windows reports 0 °C (273.2 K) for an ACPI
/// zone without a sensor, and some drivers report -128 °C or 255 °C for "no reading".
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) fn plausible_c(c: f64) -> bool {
    c.is_finite() && c > 1.0 && c < 150.0
}

/// Sensor kind from a chip or zone name. Order matters: "cpu" wins over "board".
#[cfg_attr(not(any(windows, target_os = "linux")), allow(dead_code))]
pub(crate) fn kind_from_name(name: &str) -> SensorKind {
    let n = name.to_ascii_lowercase();
    let any = |keys: &[&str]| keys.iter().any(|k| n.contains(k));
    if any(&["coretemp", "k10temp", "zenpower", "cpu", "proc", "tctl", "tdie", "package id"]) {
        SensorKind::Cpu
    } else if any(&["amdgpu", "nouveau", "radeon", "gpu", "gfx"]) {
        SensorKind::Gpu
    } else if any(&["nvme", "drivetemp", "ssd", "hdd", "disk"]) {
        SensorKind::Drive
    } else if any(&["bat"]) {
        SensorKind::Battery
    } else {
        SensorKind::Board
    }
}

/// Only letters and digits: a sysfs block-device name passed on as `/dev/<name>`.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
pub(crate) fn safe_device_name(name: &str) -> bool {
    !name.is_empty() && name.len() <= 32 && name.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn placeholders_are_not_temperatures() {
        assert!(!plausible_c(0.05));
        assert!(!plausible_c(-128.0));
        assert!(!plausible_c(255.0));
        assert!(!plausible_c(f64::NAN));
        assert!(plausible_c(65.05));
    }

    #[test]
    fn kinds_from_names() {
        assert_eq!(kind_from_name(r"\_TZ.CPUZ"), SensorKind::Cpu);
        assert_eq!(kind_from_name("coretemp"), SensorKind::Cpu);
        assert_eq!(kind_from_name("amdgpu"), SensorKind::Gpu);
        assert_eq!(kind_from_name(r"\_TZ.GFXZ"), SensorKind::Gpu);
        assert_eq!(kind_from_name("nvme"), SensorKind::Drive);
        assert_eq!(kind_from_name(r"\_TZ.BATZ"), SensorKind::Battery);
        assert_eq!(kind_from_name("acpitz"), SensorKind::Board);
        assert_eq!(kind_from_name("iwlwifi_1"), SensorKind::Board);
    }

    #[test]
    fn device_names_are_plain() {
        assert!(safe_device_name("nvme0n1"));
        assert!(safe_device_name("sda"));
        assert!(!safe_device_name("../sda"));
        assert!(!safe_device_name("-h"));
        assert!(!safe_device_name(""));
    }
}
