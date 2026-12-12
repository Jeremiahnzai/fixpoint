use serde_json::json;

use super::*;

#[test]
fn pmset_on_battery() {
    let t = "Now drawing from 'Battery Power'\n -InternalBattery-0 (id=4653155)\t87%; discharging; 4:12 remaining present: true\n";
    let (r, ac) = pmset_batt(t).unwrap();
    let r = r.unwrap();
    assert!(!ac);
    assert_eq!(r.percent, 87.0);
    assert!(!r.charging);
    assert_eq!(r.power_source, PowerSource::Battery);
    assert_eq!(r.seconds_remaining, Some(4 * 3600 + 12 * 60));
}

#[test]
fn pmset_charging_without_estimate() {
    let t = "Now drawing from 'AC Power'\n -InternalBattery-0 (id=1)\t54%; charging; (no estimate) present: true\n";
    let r = pmset_batt(t).unwrap().0.unwrap();
    assert!(r.charging);
    assert_eq!(r.power_source, PowerSource::Ac);
    assert_eq!(r.seconds_remaining, None);
}

#[test]
fn pmset_desktop_has_no_battery() {
    assert_eq!(pmset_batt("Now drawing from 'AC Power'\n"), Some((None, true)));
    assert_eq!(pmset_batt(""), None);
}

#[test]
fn ioreg_apple_silicon_uses_raw_capacity() {
    let t = r#"
    | |   "AppleRawMaxCapacity" = 4325
    | |   "MaxCapacity" = 100
    | |   "DesignCapacity" = 4382
    | |   "CycleCount" = 93
    | |   "BatteryInstalled" = Yes
"#;
    let n = ioreg_numbers(t);
    assert_eq!(n["DesignCapacity"], 4382);
    assert!(!n.contains_key("BatteryInstalled"));
    let h = battery_health(&n).unwrap();
    assert_eq!(h.cycle_count, Some(93));
    assert!(h.health_percent > 98.0 && h.health_percent < 99.0, "{}", h.health_percent);
}

#[test]
fn ioreg_intel_uses_max_capacity() {
    let n = ioreg_numbers("\"MaxCapacity\" = 5000\n\"DesignCapacity\" = 6000\n\"CycleCount\" = 0\n");
    let h = battery_health(&n).unwrap();
    assert_eq!(h.cycle_count, None);
    assert!((h.health_percent - 83.33).abs() < 0.1);
    assert!(battery_health(&HashMap::new()).is_none());
}

#[test]
fn low_power_mode_flag() {
    assert_eq!(low_power_mode(" displaysleep         10\n lowpowermode         1\n"), Some(true));
    assert_eq!(low_power_mode(" lowpowermode 0\n"), Some(false));
    assert_eq!(low_power_mode(" sleep 1\n"), None);
}

#[test]
fn profile_maps_devices_and_switches() {
    let root = json!({
        "SPAirPortDataType": [{ "spairport_airport_interfaces": [
            { "_name": "en0", "spairport_status_information": "spairport_status_connected" },
            { "_name": "awdl0" }
        ]}],
        "SPBluetoothDataType": [{ "controller_properties": { "controller_chipset": "BCM_4387", "controller_state": "attrib_off" } }],
        "SPAudioDataType": [{ "_name": "coreaudio_device", "_items": [
            { "_name": "MacBook Pro Speakers", "coreaudio_device_output": 2 },
            { "_name": "MacBook Pro Microphone", "coreaudio_device_input": 3 }
        ]}],
        "SPCameraDataType": [{ "_name": "FaceTime HD Camera" }],
        "SPSPIDataType": [{ "_name": "Apple Internal Keyboard / Trackpad", "_items": [
            { "_name": "Keyboard / Boot" }, { "_name": "Trackpad" }
        ]}]
    });
    let p = profile(&root);
    assert_eq!(p.wifi_links, vec![true, false]);
    assert_eq!(p.wifi_radio, Some(RadioSwitch::On));
    assert_eq!(p.bluetooth_radio, Some(RadioSwitch::OffInSoftware));
    let classes: Vec<&str> = p.devices.iter().map(|d| d.class_name.as_str()).collect();
    for want in ["Net", "Bluetooth", "AudioEndpoint", "MEDIA", "Camera", "Keyboard", "Mouse"] {
        assert!(classes.contains(&want), "{want} missing from {classes:?}");
    }
    assert!(p.devices.iter().all(|d| d.driver.is_some() && d.condition == RawCondition::Working));
    assert!(p.devices.iter().any(|d| d.instance_id.contains("{0.0.0.}")));
    assert!(p.devices.iter().any(|d| d.instance_id.contains("{0.0.1.}")));
}

#[test]
fn wifi_switched_off() {
    let root = json!({ "SPAirPortDataType": [{ "spairport_airport_interfaces": [
        { "_name": "en0", "spairport_status_information": "spairport_status_off" }
    ]}]});
    let p = profile(&root);
    assert_eq!(p.wifi_radio, Some(RadioSwitch::OffInSoftware));
    assert_eq!(p.wifi_links, vec![false]);
}

#[test]
fn network_services() {
    let root = json!({ "SPNetworkDataType": [
        { "_name": "Wi-Fi", "interface": "en0", "type": "AirPort", "ip_address": ["192.168.1.4"] },
        { "_name": "Thunderbolt Bridge", "interface": "bridge0", "type": "Bridge" },
        { "_name": "VPN" }
    ]});
    let list = network_adapters(&root);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].name, "en0");
    assert!(list[0].connected);
    assert_eq!(list[0].kind, NetworkKind::Wifi);
}

#[test]
fn launchd_disabled_key() {
    assert!(launchd_enabled("<plist><dict><key>Label</key><string>x</string></dict></plist>"));
    assert!(!launchd_enabled("<dict>\n  <key>Disabled</key>\n  <true/>\n</dict>"));
}
