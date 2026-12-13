//! Parsers for drive health reports: `smartctl --json` (Linux, from smartmontools) and
//! `system_profiler -json SPNVMeDataType SPSerialATADataType` (macOS). Pure functions, tested
//! on every runner.

// Linux uses the smartctl half, macOS the system_profiler half.
#![cfg_attr(not(test), allow(dead_code))]

use serde_json::Value;

use crate::health::{DriveHealth, DriveState};

/// What one `smartctl` run said about one drive.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum SmartRead {
    Read(DriveHealth),
    /// The device couldn't be opened without administrator rights.
    NoPermission,
    /// smartctl ran but has no verdict for this drive (a USB bridge, a virtual disk), and why.
    NoVerdict(String),
}

pub(crate) const SMARTCTL: &str = "smartctl (smartmontools)";
const MAC: &str = "system_profiler (SMART status)";

/// smartctl's exit status is a bit mask: bit 1 means the device couldn't be opened, bit 3
/// "disk failing", bit 4 a pre-failure attribute at or below its threshold now, bit 7 errors in
/// the self-test log.
const OPEN_FAILED: u64 = 1 << 1;
const DISK_FAILING: u64 = 1 << 3;
const PREFAIL_NOW: u64 = 1 << 4;
const SELF_TEST_ERRORS: u64 = 1 << 7;

fn messages(v: &Value) -> String {
    v.pointer("/smartctl/messages")
        .and_then(Value::as_array)
        .map(|m| m.iter().filter_map(|x| x.get("string")?.as_str()).collect::<Vec<_>>().join("; "))
        .unwrap_or_default()
}

/// Parses `smartctl --json=c --info --health /dev/<dev>`. `dev` names the drive when the
/// output has no model name.
pub(crate) fn smartctl(text: &str, dev: &str) -> Result<SmartRead, String> {
    let v: Value = serde_json::from_str(text).map_err(|e| format!("smartctl's output couldn't be read: {e}"))?;
    let exit = v.pointer("/smartctl/exit_status").and_then(Value::as_u64).unwrap_or(0);
    let said = messages(&v);
    if exit & OPEN_FAILED != 0 {
        let lower = said.to_ascii_lowercase();
        if lower.contains("permission denied") || lower.contains("operation not permitted") {
            return Ok(SmartRead::NoPermission);
        }
        return Ok(SmartRead::NoVerdict(if said.is_empty() { "The drive couldn't be opened".into() } else { said }));
    }
    let name = v.get("model_name").and_then(Value::as_str).map_or_else(|| dev.to_owned(), |s| s.trim().to_owned());
    let Some(passed) = v.pointer("/smart_status/passed").and_then(Value::as_bool) else {
        let why = if said.is_empty() { "The drive gave no SMART health verdict".to_owned() } else { said };
        return Ok(SmartRead::NoVerdict(why));
    };
    let nvme = v.get("nvme_smart_health_information_log");
    let critical_warning = nvme.and_then(|n| n.get("critical_warning")).and_then(Value::as_u64).unwrap_or(0);
    let wear_percent = nvme.and_then(|n| n.get("percentage_used")).and_then(Value::as_f64);
    let mut notes = vec![format!("SMART overall health: {}", if passed { "PASSED" } else { "FAILED" })];
    let mut state = if passed && exit & DISK_FAILING == 0 { DriveState::Healthy } else { DriveState::Failing };
    let mut warn = |note: String| {
        notes.push(note);
        if state == DriveState::Healthy {
            state = DriveState::Warning;
        }
    };
    if critical_warning != 0 {
        warn(format!("NVMe critical warning 0x{critical_warning:02x}"));
    }
    if exit & PREFAIL_NOW != 0 {
        warn("a pre-failure attribute is at or below its threshold".into());
    }
    if exit & SELF_TEST_ERRORS != 0 {
        warn("the self-test log records errors".into());
    }
    if let Some(w) = wear_percent.filter(|w| *w >= 100.0) {
        warn(format!("{w:.0}% of rated endurance used"));
    }
    Ok(SmartRead::Read(DriveHealth { name, state, detail: notes.join("; "), wear_percent, source: SMARTCTL }))
}

/// Every drive with a `smart_status` in a `system_profiler -json` result. Partitions and
/// volumes have none and are skipped.
pub(crate) fn mac_drives(v: &Value) -> Vec<DriveHealth> {
    let mut out = Vec::new();
    let Some(types) = v.as_object() else { return out };
    for controllers in types.values().filter_map(Value::as_array) {
        for controller in controllers {
            for item in controller.get("_items").and_then(Value::as_array).into_iter().flatten() {
                let Some(status) = item.get("smart_status").and_then(Value::as_str) else { continue };
                let name = item
                    .get("device_model")
                    .or_else(|| item.get("_name"))
                    .and_then(Value::as_str)
                    .unwrap_or("Drive")
                    .trim()
                    .to_owned();
                let state = match status {
                    "Verified" => DriveState::Healthy,
                    "Failing" => DriveState::Failing,
                    _ => DriveState::Unknown,
                };
                out.push(DriveHealth { name, state, detail: format!("SMART status: {status}"), wear_percent: None, source: MAC });
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn read(v: Value) -> SmartRead {
        smartctl(&v.to_string(), "/dev/sda").unwrap()
    }

    fn health(r: SmartRead) -> DriveHealth {
        match r {
            SmartRead::Read(h) => h,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_healthy_nvme_drive() {
        let h = health(read(json!({
            "smartctl": {"exit_status": 0},
            "model_name": "Samsung SSD 980 PRO 1TB ",
            "smart_status": {"passed": true, "nvme": {"value": 0}},
            "nvme_smart_health_information_log": {"critical_warning": 0, "percentage_used": 3}
        })));
        assert_eq!(h.name, "Samsung SSD 980 PRO 1TB");
        assert_eq!(h.state, DriveState::Healthy);
        assert_eq!(h.wear_percent, Some(3.0));
        assert_eq!(h.detail, "SMART overall health: PASSED");
    }

    #[test]
    fn failing_and_warning_drives() {
        let f = health(read(json!({"smartctl": {"exit_status": 8}, "model_name": "WDC", "smart_status": {"passed": false}})));
        assert_eq!(f.state, DriveState::Failing);
        assert!(f.detail.contains("FAILED"));
        let w = health(read(json!({
            "smartctl": {"exit_status": 0}, "model_name": "X", "smart_status": {"passed": true},
            "nvme_smart_health_information_log": {"critical_warning": 4, "percentage_used": 104}
        })));
        assert_eq!(w.state, DriveState::Warning);
        assert!(w.detail.contains("0x04") && w.detail.contains("104% of rated endurance"), "{}", w.detail);
        let p = health(read(json!({"smartctl": {"exit_status": 16}, "model_name": "X", "smart_status": {"passed": true}})));
        assert_eq!(p.state, DriveState::Warning);
        let s = health(read(json!({"smartctl": {"exit_status": 128}, "model_name": "X", "smart_status": {"passed": true}})));
        assert_eq!(s.state, DriveState::Warning);
    }

    #[test]
    fn permission_and_no_verdict() {
        let denied = json!({"smartctl": {"exit_status": 2, "messages": [{"string": "Smartctl open device: /dev/sda failed: Permission denied", "severity": "error"}]}});
        assert_eq!(read(denied), SmartRead::NoPermission);
        let bridge = json!({"smartctl": {"exit_status": 2, "messages": [{"string": "/dev/sdb: Unknown USB bridge [0x1234:0x5678]"}]}});
        assert!(matches!(read(bridge), SmartRead::NoVerdict(m) if m.contains("USB bridge")));
        let virt = json!({"smartctl": {"exit_status": 4}, "model_name": "QEMU HARDDISK"});
        assert!(matches!(read(virt), SmartRead::NoVerdict(_)));
        assert!(smartctl("not json", "/dev/sda").is_err());
    }

    #[test]
    fn mac_smart_status() {
        let v = json!({
            "SPNVMeDataType": [{"_name": "Apple SSD Controller", "_items": [
                {"_name": "APPLE SSD AP0512Q", "smart_status": "Verified", "volumes": []}
            ]}],
            "SPSerialATADataType": [{"_name": "Controller", "_items": [
                {"_name": "Disk", "device_model": "ST1000 ", "smart_status": "Failing"},
                {"_name": "Optical"}
            ]}]
        });
        let d = mac_drives(&v);
        assert_eq!(d.len(), 2);
        assert_eq!((d[0].name.as_str(), d[0].state), ("APPLE SSD AP0512Q", DriveState::Healthy));
        assert_eq!((d[1].name.as_str(), d[1].state), ("ST1000", DriveState::Failing));
        assert!(mac_drives(&json!([])).is_empty());
    }
}
