//! Parsers for the macOS tools' output (M8). Kept free of OS calls so they're tested on every
//! CI runner. The fixtures follow the tools' published output formats; the macOS CI job runs
//! the real tools too.

use std::collections::HashMap;

use fp_model::{BatteryHealth, BatteryReading, NetworkAdapter, NetworkKind, PowerSource};
use serde_json::Value;

use crate::devices::{RadioSwitch, RawCondition, RawDevice};

/// `pmset -g batt`. `Ok(None)`: no battery (a desktop Mac). The bool is "on AC power".
pub(crate) fn pmset_batt(text: &str) -> Option<(Option<BatteryReading>, bool)> {
    let ac = text.lines().next()?.contains("'AC Power'");
    let Some(line) = text.lines().find(|l| l.contains("InternalBattery")) else {
        return Some((None, ac));
    };
    let after = line.split('\t').nth(1).unwrap_or(line);
    let mut parts = after.split(';').map(str::trim);
    let percent: f64 = parts.next()?.trim_end_matches('%').parse().ok()?;
    let state = parts.next().unwrap_or_default();
    let rest = parts.next().unwrap_or_default();
    let seconds_remaining = rest.split_whitespace().next().and_then(|t| {
        let (h, m) = t.split_once(':')?;
        let secs = h.parse::<u32>().ok()? * 3600 + m.parse::<u32>().ok()? * 60;
        (secs > 0).then_some(secs)
    });
    let reading = BatteryReading {
        percent: percent.clamp(0.0, 100.0),
        charging: state == "charging" || state == "finishing charge",
        power_source: if ac { PowerSource::Ac } else { PowerSource::Battery },
        seconds_remaining,
    };
    Some((Some(reading), ac))
}

/// `"Key" = 123` lines from `ioreg -r -c AppleSmartBattery`.
pub(crate) fn ioreg_numbers(text: &str) -> HashMap<String, i64> {
    text.lines()
        .filter_map(|l| {
            // Without -r, ioreg draws the device tree with "|" in front of each property.
            let (k, v) = l.trim_start_matches(|c: char| c.is_whitespace() || c == '|').trim_end().split_once(" = ")?;
            let key = k.strip_prefix('"')?.strip_suffix('"')?;
            Some((key.to_owned(), v.trim().parse().ok()?))
        })
        .collect()
}

/// Apple Silicon reports `MaxCapacity` as a percentage and the real value as
/// `AppleRawMaxCapacity`; Intel Macs report mAh in `MaxCapacity`.
pub(crate) fn battery_health(n: &HashMap<String, i64>) -> Option<BatteryHealth> {
    let design = *n.get("DesignCapacity").filter(|v| **v > 0)?;
    let full = n
        .get("AppleRawMaxCapacity")
        .or_else(|| n.get("MaxCapacity").filter(|v| **v > 100))
        .or_else(|| n.get("NominalChargeCapacity"))
        .filter(|v| **v > 0)?;
    let cycles = n.get("CycleCount").and_then(|c| u32::try_from(*c).ok()).filter(|c| *c > 0);
    BatteryHealth::from_capacities(design as f64, *full as f64, "mAh", cycles)
}

/// `pmset -g`: Low Power Mode, where the Mac has it.
pub(crate) fn low_power_mode(text: &str) -> Option<bool> {
    text.lines().find_map(|l| {
        let mut f = l.split_whitespace();
        (f.next()? == "lowpowermode").then(|| f.next() == Some("1"))
    })
}

fn items<'a>(root: &'a Value, data_type: &str) -> impl Iterator<Item = &'a Value> {
    root.get(data_type).and_then(Value::as_array).into_iter().flatten()
}

fn text<'a>(v: &'a Value, key: &str) -> Option<&'a str> {
    v.get(key).and_then(Value::as_str)
}

fn built_in(name: String, class: &str, id: String) -> RawDevice {
    RawDevice {
        instance_id: id,
        name,
        class_name: class.into(),
        hardware_ids: Vec::new(),
        compatible_ids: Vec::new(),
        condition: RawCondition::Working,
        driver: Some(fp_model::DriverDetails { version: None, date: None, provider: Some("Apple (part of macOS)".into()) }),
        inf_name: None,
    }
}

/// Everything the device probe needs from one `system_profiler -json` run.
#[derive(Debug, Default, PartialEq)]
pub(crate) struct Profile {
    pub devices: Vec<RawDevice>,
    /// Connected, per Wi-Fi interface.
    pub wifi_links: Vec<bool>,
    pub wifi_radio: Option<RadioSwitch>,
    pub bluetooth_radio: Option<RadioSwitch>,
}

/// macOS lists only devices it recognises, each with its built-in driver, so every one is
/// reported as working; problems aren't visible here (spec §9: devices are read-only).
pub(crate) fn profile(root: &Value) -> Profile {
    let mut p = Profile::default();
    for item in items(root, "SPAirPortDataType") {
        for iface in item.get("spairport_airport_interfaces").and_then(Value::as_array).into_iter().flatten() {
            let Some(name) = text(iface, "_name") else { continue };
            let status = text(iface, "spairport_status_information").unwrap_or_default();
            p.wifi_links.push(status.ends_with("_connected"));
            if status.ends_with("_off") {
                p.wifi_radio = Some(RadioSwitch::OffInSoftware);
            } else if p.wifi_radio.is_none() && !status.is_empty() {
                p.wifi_radio = Some(RadioSwitch::On);
            }
            p.devices.push(built_in(format!("Wi-Fi adapter ({name})"), "Net", format!("macos/net/{name}")));
        }
    }
    for item in items(root, "SPBluetoothDataType") {
        let Some(ctrl) = item.get("controller_properties") else { continue };
        let chip = text(ctrl, "controller_chipset").unwrap_or("built in");
        p.bluetooth_radio = match text(ctrl, "controller_state") {
            Some("attrib_on") => Some(RadioSwitch::On),
            Some("attrib_off") => Some(RadioSwitch::OffInSoftware),
            _ => None,
        };
        p.devices.push(built_in(format!("Bluetooth controller ({chip})"), "Bluetooth", "macos/bluetooth/0".into()));
    }
    let mut audio = false;
    for group in items(root, "SPAudioDataType") {
        for dev in group.get("_items").and_then(Value::as_array).into_iter().flatten() {
            let Some(name) = text(dev, "_name") else { continue };
            audio = true;
            // The feature graphs recognise Windows endpoint IDs: {0.0.0.…} out, {0.0.1.…} in.
            if dev.get("coreaudio_device_output").is_some() {
                p.devices.push(built_in(name.into(), "AudioEndpoint", format!("macos/audio/{{0.0.0.}}/{name}")));
            }
            if dev.get("coreaudio_device_input").is_some() {
                p.devices.push(built_in(name.into(), "AudioEndpoint", format!("macos/audio/{{0.0.1.}}/{name}")));
            }
        }
    }
    if audio {
        p.devices.push(built_in("Core Audio (built into macOS)".into(), "MEDIA", "macos/audio".into()));
    }
    for cam in items(root, "SPCameraDataType") {
        if let Some(name) = text(cam, "_name") {
            p.devices.push(built_in(name.into(), "Camera", format!("macos/camera/{name}")));
        }
    }
    for bus in ["SPSPIDataType", "SPUSBDataType"] {
        collect_input(items(root, bus), &mut p.devices);
    }
    p
}

/// Keyboards and trackpads, at any depth of the bus tree.
fn collect_input<'a>(nodes: impl Iterator<Item = &'a Value>, out: &mut Vec<RawDevice>) {
    for node in nodes {
        if let Some(name) = text(node, "_name") {
            let lower = name.to_lowercase();
            let class = if lower.contains("trackpad") { Some("Mouse") } else { lower.contains("keyboard").then_some("Keyboard") };
            if let Some(class) = class {
                if !out.iter().any(|d| d.name == name && d.class_name == class) {
                    out.push(built_in(name.into(), class, format!("macos/input/{class}/{name}")));
                }
            }
        }
        collect_input(node.get("_items").and_then(Value::as_array).into_iter().flatten(), out);
    }
}

/// `system_profiler -json SPNetworkDataType`: the network services and their interfaces.
pub(crate) fn network_adapters(root: &Value) -> Vec<NetworkAdapter> {
    let mut list: Vec<NetworkAdapter> = items(root, "SPNetworkDataType")
        .filter_map(|s| {
            let name = text(s, "interface")?.to_owned();
            let kind = match text(s, "type").unwrap_or_default() {
                "AirPort" | "Wi-Fi" => NetworkKind::Wifi,
                "Ethernet" => NetworkKind::Ethernet,
                _ => NetworkKind::Other,
            };
            let connected = s.get("ip_address").and_then(Value::as_array).is_some_and(|a| !a.is_empty());
            let description = text(s, "_name").unwrap_or_default().to_owned();
            Some(NetworkAdapter { name, description, kind, connected, link_mbps: None })
        })
        .collect();
    list.sort_by(|a, b| b.connected.cmp(&a.connected).then_with(|| a.name.cmp(&b.name)));
    list
}

/// Whether a launchd property list is switched on (no `Disabled` = true). Binary plists
/// can't be read this way and count as switched on.
pub(crate) fn launchd_enabled(text: &str) -> bool {
    let compact: String = text.split_whitespace().collect();
    !compact.contains("<key>Disabled</key><true/>")
}

#[cfg(test)]
#[path = "macos_parse_tests.rs"]
mod tests;
