//! Drive health and temperatures on Windows, read as a standard user.
//!
//! - Drives: `MSFT_PhysicalDisk` (Storage Management API): `HealthStatus` and
//!   `OperationalStatus`, the same verdict Settings › Storage › Disks shows. Drive temperature
//!   and wear (`MSFT_StorageReliabilityCounter`) need administrator rights, which the app never
//!   has (H2), so they aren't read.
//! - Temperatures: the ACPI thermal-zone counters (`\Thermal Zone Information(*)\High Precision
//!   Temperature`, tenths of a kelvin). Their trip points (`MSAcpi_ThermalZoneTemperature`) need
//!   administrator rights. Many PCs report zones without a sensor as 0 °C; those are left out.
//! - Fans: Windows has no standard reading.

use fp_model::Availability;
use serde::Deserialize;

use super::pdh::{open_counter, read_array, PdhCloseQuery};
use super::wmi_info::connect;
use crate::health::{kind_from_name, plausible_c, DriveHealth, DriveState, Temperature};

const DISK_SOURCE: &str = "Windows Storage (MSFT_PhysicalDisk)";
const ZONE_SOURCE: &str = "ACPI thermal zones (performance counters)";
/// `(counter path, divisor to kelvin)`. The high-precision counter exists since Windows 10 1709.
const ZONE_COUNTERS: [(&str, f64); 2] = [
    (r"\Thermal Zone Information(*)\High Precision Temperature", 10.0),
    (r"\Thermal Zone Information(*)\Temperature", 1.0),
];

#[derive(Deserialize)]
#[serde(rename = "MSFT_PhysicalDisk", rename_all = "PascalCase")]
struct PhysicalDiskRow {
    friendly_name: Option<String>,
    health_status: Option<u16>,
    operational_status: Option<Vec<u16>>,
}

fn health_name(code: Option<u16>) -> &'static str {
    match code {
        Some(0) => "Healthy",
        Some(1) => "Warning",
        Some(2) => "Unhealthy",
        Some(5) => "Unknown",
        _ => "not reported",
    }
}

fn operational_name(code: u16) -> String {
    let name = match code {
        0 => "Unknown",
        1 => "Other",
        2 => "OK",
        3 => "Degraded",
        4 => "Stressed",
        5 => "Predictive Failure",
        6 => "Error",
        7 => "Non-Recoverable Error",
        8 => "Starting",
        9 => "Stopping",
        10 => "Stopped",
        11 => "In Service",
        12 => "No Contact",
        13 => "Lost Communication",
        14 => "Aborted",
        15 => "Dormant",
        16 => "Supporting Entity in Error",
        17 => "Completed",
        18 => "Power Mode",
        _ => return format!("code {code}"),
    };
    name.to_owned()
}

/// Windows' own verdict for one disk, and the words it used.
pub(crate) fn disk_state(health: Option<u16>, operational: &[u16]) -> (DriveState, String) {
    let failing = operational.iter().any(|c| matches!(c, 5..=7));
    let warning = operational.iter().any(|c| matches!(c, 3 | 4 | 13 | 16));
    let state = match health {
        Some(2) => DriveState::Failing,
        _ if failing => DriveState::Failing,
        Some(1) => DriveState::Warning,
        _ if warning => DriveState::Warning,
        Some(0) => DriveState::Healthy,
        _ => DriveState::Unknown,
    };
    let ops: Vec<String> = operational.iter().map(|c| operational_name(*c)).collect();
    let ops = if ops.is_empty() { "not reported".to_owned() } else { ops.join(", ") };
    (state, format!("Health status: {}; operational status: {ops}", health_name(health)))
}

pub(crate) fn drive_health() -> Availability<Vec<DriveHealth>> {
    let rows = match connect("ROOT\\Microsoft\\Windows\\Storage").and_then(|c| {
        c.raw_query::<PhysicalDiskRow>("SELECT FriendlyName, HealthStatus, OperationalStatus FROM MSFT_PhysicalDisk")
            .map_err(|e| format!("Windows Storage couldn't be queried: {e}"))
    }) {
        Ok(r) => r,
        Err(e) => return Availability::Error(e),
    };
    if rows.is_empty() {
        return Availability::not_supported("Windows listed no physical disks");
    }
    Availability::Value(
        rows.into_iter()
            .map(|r| {
                let (state, detail) = disk_state(r.health_status, r.operational_status.as_deref().unwrap_or_default());
                let name = r.friendly_name.map(|n| n.trim().to_owned()).filter(|n| !n.is_empty());
                DriveHealth {
                    name: name.unwrap_or_else(|| "Disk".into()),
                    state,
                    detail,
                    wear_percent: None,
                    source: DISK_SOURCE,
                }
            })
            .collect(),
    )
}

/// `\_TZ.CPUZ` → "ACPI zone CPUZ". The zone name is the firmware's; it hints at what it measures.
fn zone_label(instance: &str) -> String {
    let last = instance.rsplit('.').next().unwrap_or(instance).trim_start_matches('\\');
    format!("ACPI zone {}", last.to_ascii_uppercase())
}

/// Readings in `divisor`ths of a kelvin → temperatures, placeholders left out.
pub(crate) fn zones(raw: &[(String, f64)], divisor: f64) -> Vec<Temperature> {
    raw.iter()
        .filter_map(|(name, v)| {
            let c = v / divisor - 273.15;
            plausible_c(c).then(|| Temperature {
                label: zone_label(name),
                kind: kind_from_name(name),
                celsius: (c * 10.0).round() / 10.0,
                critical_c: None,
                source: ZONE_SOURCE,
            })
        })
        .collect()
}

/// The thermal-zone counter, opened on first use and kept for the scan.
#[derive(Default)]
pub(crate) struct ThermalZones {
    handles: Option<(isize, isize, f64)>,
    tried: bool,
}

impl ThermalZones {
    pub(crate) fn read(&mut self) -> Availability<Vec<Temperature>> {
        if !self.tried {
            self.tried = true;
            self.handles = ZONE_COUNTERS
                .iter()
                .find_map(|(path, div)| open_counter(path).map(|(q, c)| (q, c, *div)));
        }
        let Some((query, counter, divisor)) = self.handles else {
            return Availability::not_supported("This PC has no ACPI thermal zones Windows can read; the PC maker's own app may show temperatures");
        };
        match read_array(query, counter) {
            Ok(raw) => {
                let list = zones(&raw, divisor);
                if list.is_empty() {
                    Availability::not_supported("This PC's thermal zones report no temperature (Windows shows 0 °C for zones without a sensor)")
                } else {
                    Availability::Value(list)
                }
            }
            Err(e) => Availability::Error(format!("The thermal zone counter {e}")),
        }
    }
}

impl Drop for ThermalZones {
    fn drop(&mut self) {
        if let Some((query, _, _)) = self.handles.take() {
            // SAFETY: closing the query we opened; also frees its counter.
            unsafe {
                PdhCloseQuery(query);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::health::SensorKind;

    #[test]
    fn disk_verdicts() {
        assert_eq!(disk_state(Some(0), &[2]).0, DriveState::Healthy);
        assert_eq!(disk_state(Some(0), &[2]).1, "Health status: Healthy; operational status: OK");
        assert_eq!(disk_state(Some(1), &[3]).0, DriveState::Warning);
        assert_eq!(disk_state(Some(2), &[2]).0, DriveState::Failing);
        assert_eq!(disk_state(Some(0), &[5]).0, DriveState::Failing);
        assert_eq!(disk_state(Some(5), &[]).0, DriveState::Unknown);
        assert_eq!(disk_state(None, &[13]).0, DriveState::Warning);
        assert!(disk_state(Some(0), &[53264]).1.contains("code 53264"));
    }

    #[test]
    fn zones_drop_placeholders() {
        // Readings from a real HP laptop: GFXZ and PCHZ have no sensor.
        let raw = [
            (r"\_TZ.CPUZ".to_string(), 3382.0),
            (r"\_TZ.GFXZ".to_string(), 2732.0),
            (r"\_SB.PCI0.LPCB.EC0.HEPZ".to_string(), 3032.0),
        ];
        let z = zones(&raw, 10.0);
        assert_eq!(z.len(), 2);
        assert_eq!((z[0].label.as_str(), z[0].kind), ("ACPI zone CPUZ", SensorKind::Cpu));
        assert!((z[0].celsius - 65.05).abs() < 0.06, "{}", z[0].celsius);
        assert_eq!(z[1].label, "ACPI zone HEPZ");
        assert!((zones(&[("x".into(), 338.0)], 1.0)[0].celsius - 64.85).abs() < 0.06);
    }

    /// Real queries on the CI runner (a VM): must not panic. A VM usually has no thermal zones.
    #[test]
    fn reads_this_pc() {
        let _ = drive_health();
        let _ = ThermalZones::default().read();
    }
}
