//! Live readings (spec §6.1, M2). Byte counts are `f64` because JSON/TypeScript numbers
//! can't carry `u64` safely; f64 is exact up to 2^53 bytes (8 PiB).

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::Availability;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MemoryReading {
    pub used_bytes: f64,
    pub total_bytes: f64,
    pub available_bytes: f64,
}

/// Space on the drive the OS runs from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct StorageReading {
    pub mount: String,
    pub total_bytes: f64,
    pub available_bytes: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum PowerSource {
    Ac,
    Battery,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BatteryReading {
    pub percent: f64,
    pub charging: bool,
    pub power_source: PowerSource,
    /// Only when the OS gives an estimate; never guessed.
    pub seconds_remaining: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NetworkThroughput {
    pub rx_bytes_per_s: f64,
    pub tx_bytes_per_s: f64,
}

/// One live sample. Every field can be unavailable on its own.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct MetricsSample {
    /// Unix time in milliseconds.
    pub t_ms: f64,
    pub cpu_percent: Availability<f64>,
    pub memory: Availability<MemoryReading>,
    pub storage: Availability<StorageReading>,
    pub battery: Availability<BatteryReading>,
    pub network: Availability<NetworkThroughput>,
}

/// What the live channel carries: first the recent history, then one sample per tick.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LiveMessage {
    Backlog { samples: Vec<MetricsSample> },
    Sample { sample: MetricsSample },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BatteryHealth {
    /// Full-charge capacity as a share of design capacity, 0–100+.
    pub health_percent: f64,
    pub design_capacity: f64,
    pub full_charge_capacity: f64,
    /// Unit of the two capacities, e.g. "mWh" or "mAh".
    pub unit: String,
    pub cycle_count: Option<u32>,
}

impl BatteryHealth {
    /// `None` when the design capacity is missing or zero (a ratio would be meaningless).
    pub fn from_capacities(
        design: f64,
        full: f64,
        unit: impl Into<String>,
        cycle_count: Option<u32>,
    ) -> Option<Self> {
        if !design.is_finite() || !full.is_finite() || design <= 0.0 || full <= 0.0 {
            return None;
        }
        Some(Self {
            health_percent: full / design * 100.0,
            design_capacity: design,
            full_charge_capacity: full,
            unit: unit.into(),
            cycle_count,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum NetworkKind {
    Wifi,
    Ethernet,
    Cellular,
    Other,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct NetworkAdapter {
    pub name: String,
    pub description: String,
    pub kind: NetworkKind,
    pub connected: bool,
    /// Negotiated link speed, only when connected and reported by the driver.
    pub link_mbps: Option<f64>,
}

/// Mostly static facts about the machine. Gathered on demand, never sampled.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DeviceInfo {
    pub host_name: Availability<String>,
    pub manufacturer: Availability<String>,
    pub model: Availability<String>,
    pub os_name: Availability<String>,
    pub os_version: Availability<String>,
    pub cpu_name: Availability<String>,
    pub logical_cores: Availability<u32>,
    pub physical_cores: Availability<u32>,
    pub memory_total_bytes: Availability<f64>,
    pub battery_health: Availability<BatteryHealth>,
    pub network_adapters: Availability<Vec<NetworkAdapter>>,
    /// When the OS last started, in Unix seconds (now minus the uptime the OS reports).
    /// The UI derives uptime from it, so the value stays right however long it's cached.
    pub boot_time_unix_s: Availability<u32>,
}

impl DeviceInfo {
    /// Every field `Error(reason)`. Used when gathering failed as a whole.
    pub fn all_error(reason: &str) -> Self {
        let e = || reason.to_owned();
        Self {
            host_name: Availability::Error(e()),
            manufacturer: Availability::Error(e()),
            model: Availability::Error(e()),
            os_name: Availability::Error(e()),
            os_version: Availability::Error(e()),
            cpu_name: Availability::Error(e()),
            logical_cores: Availability::Error(e()),
            physical_cores: Availability::Error(e()),
            memory_total_bytes: Availability::Error(e()),
            battery_health: Availability::Error(e()),
            network_adapters: Availability::Error(e()),
            boot_time_unix_s: Availability::Error(e()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn battery_health_ratio() {
        let h = BatteryHealth::from_capacities(50_000.0, 43_500.0, "mWh", Some(312)).unwrap();
        assert!((h.health_percent - 87.0).abs() < 1e-9);
        assert_eq!(h.cycle_count, Some(312));
    }

    #[test]
    fn battery_health_rejects_missing_design_capacity() {
        assert!(BatteryHealth::from_capacities(0.0, 40_000.0, "mWh", None).is_none());
        assert!(BatteryHealth::from_capacities(f64::NAN, 1.0, "mWh", None).is_none());
    }

    #[test]
    fn live_message_is_tagged() {
        let m = LiveMessage::Backlog { samples: vec![] };
        assert_eq!(
            serde_json::to_value(&m).unwrap(),
            serde_json::json!({"kind": "backlog", "samples": []})
        );
    }

    #[test]
    fn device_info_all_error_has_no_values() {
        let d = DeviceInfo::all_error("boom");
        assert!(!d.host_name.is_available());
        assert!(!d.memory_total_bytes.is_available());
    }
}
