//! Static facts through WMI. Each query fails independently into an honest `Availability`.

use std::collections::HashSet;

use fp_model::{Availability, BatteryHealth, NetworkAdapter, NetworkKind};
use serde::Deserialize;
use wmi::WMIConnection;

use crate::common::firmware_string;

pub(crate) struct WmiFacts {
    pub manufacturer: Availability<String>,
    pub model: Availability<String>,
    pub os_name: Availability<String>,
    pub os_version: Availability<String>,
    pub battery_health: Availability<BatteryHealth>,
    pub network_adapters: Availability<Vec<NetworkAdapter>>,
}

#[derive(Deserialize)]
#[serde(rename = "Win32_ComputerSystem", rename_all = "PascalCase")]
struct ComputerSystem {
    manufacturer: Option<String>,
    model: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename = "Win32_OperatingSystem", rename_all = "PascalCase")]
struct OperatingSystem {
    caption: Option<String>,
    version: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryStaticData {
    designed_capacity: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryFullChargedCapacity {
    full_charged_capacity: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct BatteryCycleCount {
    cycle_count: Option<u32>,
}

/// WMI returns `uint64` properties as strings; accept either form.
#[derive(Deserialize)]
#[serde(untagged)]
enum WmiU64 {
    Num(u64),
    Text(String),
}

impl WmiU64 {
    fn get(&self) -> Option<u64> {
        match self {
            Self::Num(n) => Some(*n),
            Self::Text(s) => s.trim().parse().ok(),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct NetAdapterRow {
    name: Option<String>,
    interface_description: Option<String>,
    ndis_physical_medium: Option<u32>,
    media_connect_state: Option<u32>,
    speed: Option<WmiU64>,
    interface_index: Option<u32>,
}

const NET_QUERY: &str = "SELECT Name, InterfaceDescription, NdisPhysicalMedium, MediaConnectState, Speed, InterfaceIndex \
     FROM MSFT_NetAdapter WHERE HardwareInterface = TRUE";

pub(crate) fn connect(namespace: &str) -> Result<WMIConnection, String> {
    WMIConnection::with_namespace_path(namespace).map_err(|e| format!("WMI unavailable: {e}"))
}

pub(crate) fn gather() -> WmiFacts {
    let (manufacturer, model, os_name, os_version) = match connect("ROOT\\CIMV2") {
        Ok(con) => {
            let (manufacturer, model) = match con.query::<ComputerSystem>() {
                Ok(mut rows) if !rows.is_empty() => {
                    let cs = rows.swap_remove(0);
                    (firmware_string(cs.manufacturer), firmware_string(cs.model))
                }
                Ok(_) => (none("No computer system record"), none("No computer system record")),
                Err(e) => (Availability::Error(e.to_string()), Availability::Error(e.to_string())),
            };
            let (os_name, os_version) = match con.query::<OperatingSystem>() {
                Ok(mut rows) if !rows.is_empty() => {
                    let os = rows.swap_remove(0);
                    (
                        text(os.caption.map(|c| c.trim_start_matches("Microsoft ").trim().to_owned())),
                        text(os.version),
                    )
                }
                Ok(_) => (none("No operating system record"), none("No operating system record")),
                Err(e) => (Availability::Error(e.to_string()), Availability::Error(e.to_string())),
            };
            (manufacturer, model, os_name, os_version)
        }
        Err(e) => (
            Availability::Error(e.clone()),
            Availability::Error(e.clone()),
            Availability::Error(e.clone()),
            Availability::Error(e),
        ),
    };
    WmiFacts {
        manufacturer,
        model,
        os_name,
        os_version,
        battery_health: battery_health(),
        network_adapters: network_adapters(),
    }
}

fn none<T>(reason: &str) -> Availability<T> {
    Availability::not_supported(reason)
}

fn text(v: Option<String>) -> Availability<String> {
    match v {
        Some(s) if !s.trim().is_empty() => Availability::Value(s),
        _ => none("Not reported by Windows"),
    }
}

fn battery_health() -> Availability<BatteryHealth> {
    const NO_CAPACITY: &str = "Windows doesn't expose battery capacity on this device";
    let con = match connect("ROOT\\WMI") {
        Ok(c) => c,
        Err(e) => return Availability::Error(e),
    };
    let design: Option<u32> = con
        .raw_query::<BatteryStaticData>("SELECT DesignedCapacity FROM BatteryStaticData")
        .ok()
        .and_then(|r| r.into_iter().find_map(|b| b.designed_capacity));
    let full: Option<u32> = con
        .raw_query::<BatteryFullChargedCapacity>("SELECT FullChargedCapacity FROM BatteryFullChargedCapacity")
        .ok()
        .and_then(|r| r.into_iter().find_map(|b| b.full_charged_capacity));
    let cycles: Option<u32> = con
        .raw_query::<BatteryCycleCount>("SELECT CycleCount FROM BatteryCycleCount")
        .ok()
        .and_then(|r| r.into_iter().find_map(|b| b.cycle_count))
        .filter(|c| *c > 0);
    match (design, full) {
        (Some(d), Some(f)) => BatteryHealth::from_capacities(f64::from(d), f64::from(f), "mWh", cycles)
            .map_or_else(|| none(NO_CAPACITY), Availability::Value),
        _ => none(NO_CAPACITY),
    }
}

fn medium_kind(ndis_physical_medium: Option<u32>) -> NetworkKind {
    match ndis_physical_medium {
        Some(1 | 9) => NetworkKind::Wifi,
        Some(14) => NetworkKind::Ethernet,
        Some(8) => NetworkKind::Cellular,
        _ => NetworkKind::Other,
    }
}

fn query_adapters() -> Result<Vec<NetAdapterRow>, String> {
    connect("ROOT\\StandardCimv2")?
        .raw_query::<NetAdapterRow>(NET_QUERY)
        .map_err(|e| e.to_string())
}

fn network_adapters() -> Availability<Vec<NetworkAdapter>> {
    let rows = match query_adapters() {
        Ok(r) => r,
        Err(e) => return Availability::Error(e),
    };
    let mut seen: HashSet<String> = HashSet::new();
    let mut list: Vec<NetworkAdapter> = rows
        .into_iter()
        .filter_map(|r| {
            let name = r.name?;
            if !seen.insert(name.clone()) {
                return None;
            }
            let connected = r.media_connect_state == Some(1);
            let link_mbps = r
                .speed
                .as_ref()
                .and_then(WmiU64::get)
                .filter(|bps| connected && *bps > 0 && *bps < u64::MAX)
                .map(|bps| bps as f64 / 1_000_000.0);
            Some(NetworkAdapter {
                name,
                description: r.interface_description.unwrap_or_default(),
                kind: medium_kind(r.ndis_physical_medium),
                connected,
                link_mbps,
            })
        })
        .collect();
    // Connected adapters first, then by name, so the UI can show the primary one.
    list.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    Availability::Value(list)
}

/// Names of physical adapters; sysinfo reports the same interface aliases.
pub(crate) fn hardware_adapter_names() -> Option<Vec<String>> {
    let names: Vec<String> = query_adapters().ok()?.into_iter().filter_map(|r| r.name).collect();
    (!names.is_empty()).then_some(names)
}

/// Interface indexes of physical adapters, for `GetIfEntry2`.
pub(crate) fn hardware_adapter_indices() -> Option<Vec<u32>> {
    let mut indices: Vec<u32> = query_adapters().ok()?.into_iter().filter_map(|r| r.interface_index).collect();
    indices.sort_unstable();
    indices.dedup();
    (!indices.is_empty()).then_some(indices)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_physical_medium() {
        assert_eq!(medium_kind(Some(9)), NetworkKind::Wifi);
        assert_eq!(medium_kind(Some(14)), NetworkKind::Ethernet);
        assert_eq!(medium_kind(Some(8)), NetworkKind::Cellular);
        assert_eq!(medium_kind(None), NetworkKind::Other);
    }

    #[test]
    fn parses_wmi_u64_in_both_forms() {
        assert_eq!(WmiU64::Text(" 866700000 ".into()).get(), Some(866_700_000));
        assert_eq!(WmiU64::Num(1_000_000_000).get(), Some(1_000_000_000));
        assert_eq!(WmiU64::Text("n/a".into()).get(), None);
    }

    /// Runs real WMI queries on the CI runner (a VM): must not panic, and the OS name must be read.
    #[test]
    fn gathers_on_this_machine() {
        let facts = gather();
        assert!(facts.os_name.is_available(), "{:?}", facts.os_name);
    }
}
