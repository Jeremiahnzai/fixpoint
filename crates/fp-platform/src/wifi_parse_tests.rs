use fp_model::{WifiBand, WifiSecurity, WifiStandard};
use serde_json::json;

use super::*;

#[test]
fn terse_lines_unescape_colons_and_backslashes() {
    assert_eq!(split_terse(r"*:AA\:BB\:CC\:DD\:EE\:FF:a\\b"), ["*", "AA:BB:CC:DD:EE:FF", r"a\b"]);
    assert_eq!(split_terse(""), [""]);
    assert_eq!(split_terse("a::b"), ["a", "", "b"]);
}

#[test]
fn nmcli_fields_match_what_the_parser_reads() {
    // `nmcli_access_points` reads the columns by position.
    let hex: Vec<&str> = NMCLI_FIELDS.split(',').collect();
    let plain: Vec<&str> = NMCLI_FIELDS_PLAIN.split(',').collect();
    assert_eq!(hex, ["IN-USE", "BSSID", "SSID-HEX", "CHAN", "FREQ", "SIGNAL", "SECURITY", "DEVICE"]);
    assert_eq!(plain, ["IN-USE", "BSSID", "SSID", "CHAN", "FREQ", "SIGNAL", "SECURITY", "DEVICE"]);
}

#[test]
fn nmcli_devices_and_radio() {
    let devices = "lo:loopback:connected (externally)\nwlp2s0:wifi:connected\np2p-dev-wlp2s0:wifi-p2p:disconnected\neth0:ethernet:unavailable\n";
    assert_eq!(nmcli_wifi_devices(devices), [("wlp2s0".to_owned(), "connected".to_owned())]);
    assert!(nmcli_wifi_devices("eth0:ethernet:connected\n").is_empty());
    assert_eq!(nmcli_radio_on("enabled\n"), Some(true));
    assert_eq!(nmcli_radio_on("disabled\n"), Some(false));
    assert_eq!(nmcli_radio_on("Error: NetworkManager is not running.\n"), None);
}

#[test]
fn nmcli_access_points_from_hex_names() {
    let text = concat!(
        r"*:8C\:44\:4F\:00\:16\:35:486F6D65:36:5180 MHz:82:WPA2 WPA3:wlp2s0",
        "\n",
        r" :8C\:44\:4F\:00\:16\:36::6:2437 MHz:40:WPA2:wlp2s0",
        "\n",
        r" :11\:22\:33\:44\:55\:66:436166C3A9:37:6135 MHz:30::wlp2s0",
        "\n",
        r" :11\:22\:33\:44\:55\:67:43FF:1:2412 MHz:20:WPA1 802.1X:wlp2s0",
        "\n",
        "garbage line\n",
    );
    let aps = nmcli_access_points(text, true);
    assert_eq!(aps.len(), 4);
    let (dev, home) = &aps[0];
    assert_eq!(dev, "wlp2s0");
    assert_eq!(home.bssid.as_deref(), Some("8c:44:4f:00:16:35"));
    assert_eq!(home.ssid, "Home");
    assert!(home.connected && !home.hidden);
    assert_eq!((home.band, home.channel, home.frequency_mhz), (Some(WifiBand::Ghz5), Some(36), Some(5180)));
    assert_eq!(home.security, WifiSecurity::Wpa2Wpa3Personal);
    assert!(home.signal.reported);
    assert_eq!(home.signal.percent, 82.0);
    assert_eq!(home.signal.dbm, None);

    assert!(aps[1].1.hidden);
    assert_eq!(aps[1].1.ssid, "");
    assert_eq!(aps[1].1.band, Some(WifiBand::Ghz24));
    assert!(!aps[1].1.connected);

    assert_eq!(aps[2].1.ssid, "Café");
    assert_eq!((aps[2].1.band, aps[2].1.channel), (Some(WifiBand::Ghz6), Some(37)));
    assert_eq!(aps[2].1.security, WifiSecurity::Open);

    // Not UTF-8: shown lossily, never dropped.
    assert_eq!(aps[3].1.ssid, "C\u{fffd}");
    assert_eq!(aps[3].1.security, WifiSecurity::Enterprise);
}

#[test]
fn nmcli_access_points_from_plain_names() {
    let text = concat!(r" :AA\:BB\:CC\:DD\:EE\:FF:My\:Net:11:2462 MHz:55:WPA2:wlan0", "\n", r" :AA\:BB\:CC\:DD\:EE\:00:--:11:2462 MHz:55:WPA2:wlan0");
    let aps = nmcli_access_points(text, false);
    assert_eq!(aps[0].1.ssid, "My:Net");
    assert!(aps[1].1.hidden);
}

#[test]
fn nmcli_speed_and_proc_wireless() {
    assert_eq!(nmcli_speed("866 Mb/s\n"), Some(866.0));
    assert_eq!(nmcli_speed("unknown\n"), None);
    let proc = "Inter-| sta-|   Quality        |   Discarded packets               | Missed | WE\n face | tus | link level noise |  nwid  crypt   frag  retry   misc | beacon | 22\nwlp2s0: 0000   58.  -52.  -256        0      0      0      0     12        0\nwlan1: 0000   0.  0.  0        0      0      0      0     0        0\n";
    assert_eq!(proc_wireless(proc), [("wlp2s0".to_owned(), -52.0)]);
}

#[test]
fn mac_channels() {
    assert_eq!(mac_channel(&json!("36 (5GHz, 80MHz)")), (Some(36), Some(WifiBand::Ghz5), Some(80)));
    assert_eq!(mac_channel(&json!("6 (2GHz, 20MHz)")), (Some(6), Some(WifiBand::Ghz24), Some(20)));
    assert_eq!(mac_channel(&json!("37 (6GHz, 160MHz)")), (Some(37), Some(WifiBand::Ghz6), Some(160)));
    assert_eq!(mac_channel(&json!(149)), (Some(149), Some(WifiBand::Ghz5), None));
    assert_eq!(mac_channel(&json!("11")), (Some(11), Some(WifiBand::Ghz24), None));
    assert_eq!(mac_channel(&json!(null)), (None, None, None));
    assert_eq!(frequency_for(WifiBand::Ghz24, 1), 2412);
    assert_eq!(frequency_for(WifiBand::Ghz24, 14), 2484);
    assert_eq!(frequency_for(WifiBand::Ghz5, 36), 5180);
    assert_eq!(frequency_for(WifiBand::Ghz6, 37), 6135);
    assert_eq!(frequency_for(WifiBand::Ghz6, 2), 5935);
}

fn airport(name: &str, others: serde_json::Value) -> serde_json::Value {
    json!({ "SPAirPortDataType": [{
        "spairport_airport_interfaces": [
            { "_name": "awdl0" },
            {
                "_name": "en0",
                "spairport_status_information": "spairport_status_connected",
                "spairport_current_network_information": {
                    "_name": name,
                    "spairport_network_channel": "36 (5GHz, 80MHz)",
                    "spairport_network_phymode": "802.11ax",
                    "spairport_network_rate": 1201,
                    "spairport_security_mode": "spairport_security_mode_wpa3_transition",
                    "spairport_signal_noise": "-52 dBm / -93 dBm"
                },
                "spairport_airport_other_local_wireless_networks": others
            }
        ]
    }]})
}

#[test]
fn mac_airport_reads_current_and_nearby_networks() {
    let v = airport(
        "Home",
        json!([
            { "_name": "Cafe", "spairport_network_channel": "6 (2GHz, 20MHz)", "spairport_network_phymode": "802.11b/g/n",
              "spairport_security_mode": "spairport_security_mode_none", "spairport_signal_noise": "-71 dBm / -90 dBm" },
            { "_name": "NoSignal", "spairport_network_channel": 1 }
        ]),
    );
    let a = mac_airport(&v).unwrap();
    assert_eq!(a.adapter, "en0");
    assert!(!a.radio_off && !a.names_hidden);
    assert_eq!(a.rate_mbps, Some(1201.0));
    let cur = a.current.unwrap();
    assert!(cur.connected);
    assert_eq!(cur.ssid, "Home");
    assert_eq!(cur.bssid, None);
    assert_eq!(cur.signal.dbm, Some(-52.0));
    assert_eq!(cur.security, WifiSecurity::Wpa2Wpa3Personal);
    assert_eq!(cur.standard, Some(WifiStandard::Wifi6));
    assert_eq!((cur.frequency_mhz, cur.width_mhz), (Some(5180), Some(80)));
    // A network without a signal reading can't be placed, so it's left out.
    assert_eq!(a.others.len(), 1);
    assert_eq!(a.others[0].security, WifiSecurity::Open);
    assert_eq!(a.others[0].standard, Some(WifiStandard::Wifi4));
}

#[test]
fn mac_airport_redacted_names_and_radio_off() {
    let v = airport("<redacted>", json!([{ "_name": "<redacted>", "spairport_signal_noise": "-60 dBm / -90 dBm" }]));
    let a = mac_airport(&v).unwrap();
    assert!(a.names_hidden);
    assert_eq!(a.current.unwrap().ssid, "");
    assert!(!a.others[0].hidden, "redacted isn't the same as a hidden network");

    let off = json!({ "SPAirPortDataType": [{ "spairport_airport_interfaces": [
        { "_name": "en0", "spairport_status_information": "spairport_status_off" }
    ]}]});
    let a = mac_airport(&off).unwrap();
    assert!(a.radio_off && a.current.is_none() && a.others.is_empty());

    assert!(mac_airport(&json!({ "SPAirPortDataType": [{}] })).is_none());
    assert!(mac_airport(&json!({})).is_none());
}
