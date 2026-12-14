use super::*;

#[test]
fn signal_model_percent_and_quality() {
    assert_eq!(percent_from_dbm(-50.0), 100.0);
    assert_eq!(percent_from_dbm(-53.0), 94.0);
    assert_eq!(percent_from_dbm(-100.0), 0.0);
    assert_eq!(percent_from_dbm(-20.0), 100.0);
    assert_eq!(percent_from_dbm(-120.0), 0.0);
    assert_eq!(quality_from_dbm(-55.0), SignalQuality::Excellent);
    assert_eq!(quality_from_dbm(-56.0), SignalQuality::Good);
    assert_eq!(quality_from_dbm(-67.0), SignalQuality::Good);
    assert_eq!(quality_from_dbm(-68.0), SignalQuality::Fair);
    assert_eq!(quality_from_dbm(-75.0), SignalQuality::Fair);
    assert_eq!(quality_from_dbm(-76.0), SignalQuality::Weak);
    let reported = WifiSignal::reported(None, 85.0);
    assert!(reported.reported && reported.dbm.is_none());
    assert_eq!(reported.level(), -57.5);
    assert_eq!(reported.quality, SignalQuality::Good);
    let measured = WifiSignal::from_dbm(-53.0);
    assert!(!measured.reported);
    assert_eq!(measured.quality, SignalQuality::Excellent);
}

#[test]
fn frequencies_map_to_band_and_channel() {
    assert_eq!(band_channel(2412), Some((WifiBand::Ghz24, 1)));
    assert_eq!(band_channel(2457), Some((WifiBand::Ghz24, 10)));
    assert_eq!(band_channel(2484), Some((WifiBand::Ghz24, 14)));
    assert_eq!(band_channel(5180), Some((WifiBand::Ghz5, 36)));
    assert_eq!(band_channel(5825), Some((WifiBand::Ghz5, 165)));
    assert_eq!(band_channel(5935), Some((WifiBand::Ghz6, 2)));
    assert_eq!(band_channel(5955), Some((WifiBand::Ghz6, 1)));
    assert_eq!(band_channel(6115), Some((WifiBand::Ghz6, 33)));
    assert_eq!(band_channel(7115), Some((WifiBand::Ghz6, 233)));
    for bad in [0, 2400, 2413, 4920, 5000, 7200] {
        assert_eq!(band_channel(bad), None, "{bad}");
    }
}

#[test]
fn ssids_are_shown_safely_and_as_broadcast() {
    assert_eq!(display_ssid(b"Gate B Court(1)"), ("Gate B Court(1)".into(), false));
    assert_eq!(display_ssid(b""), (String::new(), true));
    assert_eq!(display_ssid(&[0, 0, 0]), (String::new(), true));
    // Not UTF-8: decoded lossily, never dropped.
    assert_eq!(display_ssid(&[b'C', 0xff, b'a', b'f', 0xe9]), ("C\u{fffd}af\u{fffd}".into(), false));
    // Control and bidi characters go; everything else (including words some find rude) stays.
    assert_eq!(display_ssid("Home\n\u{7}Net\u{202E}".as_bytes()), ("HomeNet".into(), false));
    assert_eq!(display_ssid("Fuck Off!".as_bytes()).0, "Fuck Off!");
    assert_eq!(display_ssid("<b>x</b>".as_bytes()).0, "<b>x</b>");
    assert_eq!(display_ssid(&[b'a'; 40]).0.len(), 32);
    assert_eq!(display_ssid(&[0x1b, 0x07]), (String::new(), true));
    assert_eq!(format_bssid(&[0x8c, 0x44, 0xbb, 0x3d, 0x16, 0x35]), "8c:44:bb:3d:16:35");
}

fn ie(id: u8, body: &[u8]) -> Vec<u8> {
    let mut v = vec![id, body.len() as u8];
    v.extend_from_slice(body);
    v
}

fn rsn(akms: &[u8]) -> Vec<u8> {
    let mut b = vec![1, 0, 0x00, 0x0f, 0xac, 4, 1, 0, 0x00, 0x0f, 0xac, 4];
    b.extend_from_slice(&(akms.len() as u16).to_le_bytes());
    for a in akms {
        b.extend_from_slice(&[0x00, 0x0f, 0xac, *a]);
    }
    b.extend_from_slice(&[0, 0]);
    ie(48, &b)
}

fn sec(ies: &[u8]) -> Option<WifiSecurity> {
    parse_ies(ies, Some(WifiBand::Ghz24)).security
}

#[test]
fn rsn_and_wpa_elements_give_the_security_mode() {
    assert_eq!(sec(&rsn(&[2])), Some(WifiSecurity::Wpa2Personal));
    assert_eq!(sec(&rsn(&[6])), Some(WifiSecurity::Wpa2Personal));
    assert_eq!(sec(&rsn(&[8])), Some(WifiSecurity::Wpa3Personal));
    assert_eq!(sec(&rsn(&[24])), Some(WifiSecurity::Wpa3Personal));
    assert_eq!(sec(&rsn(&[2, 8])), Some(WifiSecurity::Wpa2Wpa3Personal));
    assert_eq!(sec(&rsn(&[1])), Some(WifiSecurity::Enterprise));
    assert_eq!(sec(&rsn(&[12])), Some(WifiSecurity::Enterprise));
    assert_eq!(sec(&rsn(&[18])), Some(WifiSecurity::Owe));
    assert_eq!(sec(&rsn(&[99])), Some(WifiSecurity::Unknown));
    // WPA1 vendor element (00-50-F2, type 1) with PSK.
    let wpa1 = ie(221, &[0x00, 0x50, 0xf2, 1, 1, 0, 0x00, 0x50, 0xf2, 2, 1, 0, 0x00, 0x50, 0xf2, 2, 1, 0, 0x00, 0x50, 0xf2, 2]);
    assert_eq!(sec(&wpa1), Some(WifiSecurity::WpaPersonal));
    // RSN wins over WPA1 when both are present.
    assert_eq!(sec(&[wpa1, rsn(&[2])].concat()), Some(WifiSecurity::Wpa2Personal));
    // No RSN or WPA element: Open or WEP is the caller's call (Privacy bit).
    assert_eq!(sec(&ie(0, b"x")), None);
    // An element longer than the data left is ignored; never a panic.
    assert_eq!(sec(&[48, 10, 1, 0, 0x00]), None);
    // An RSN element with no AKM list means 802.1X, the standard's default.
    assert_eq!(sec(&[48, 2, 1, 0]), Some(WifiSecurity::Enterprise));
}

#[test]
fn ht_vht_he_eht_give_the_standard_and_width() {
    let ht_cap = ie(45, &[0; 26]);
    let ht_op_40 = ie(61, &[6, 0x05, 0, 0, 0]);
    let facts = parse_ies(&[ht_cap.clone(), ht_op_40].concat(), Some(WifiBand::Ghz24));
    assert_eq!((facts.standard, facts.width_mhz), (Some(WifiStandard::Wifi4), Some(40)));

    let vht = [ht_cap.clone(), ie(191, &[0; 12]), ie(192, &[1, 42, 0, 0, 0])].concat();
    let facts = parse_ies(&vht, Some(WifiBand::Ghz5));
    assert_eq!((facts.standard, facts.width_mhz), (Some(WifiStandard::Wifi5), Some(80)));
    let vht160 = [ht_cap.clone(), ie(191, &[0; 12]), ie(192, &[1, 42, 50, 0, 0])].concat();
    assert_eq!(parse_ies(&vht160, Some(WifiBand::Ghz5)).width_mhz, Some(160));

    let he_cap = ie(255, &[35, 0, 0, 0]);
    let he = [ht_cap.clone(), he_cap.clone()].concat();
    assert_eq!(parse_ies(&he, Some(WifiBand::Ghz5)).standard, Some(WifiStandard::Wifi6));
    // 6 GHz: HE with 6 GHz operation info (bit 17) and a 160 MHz control field.
    let he_op = ie(255, &[36, 0x00, 0x00, 0x02, 0, 0, 0, 37, 0x03, 0, 0, 0]);
    let six = [he_cap.clone(), he_op].concat();
    let facts = parse_ies(&six, Some(WifiBand::Ghz6));
    assert_eq!((facts.standard, facts.width_mhz), (Some(WifiStandard::Wifi6e), Some(160)));

    let eht = [he_cap, ie(255, &[108, 0, 0]), ie(255, &[106, 0x01, 0, 0, 0, 0, 0x04, 0, 0])].concat();
    let facts = parse_ies(&eht, Some(WifiBand::Ghz6));
    assert_eq!((facts.standard, facts.width_mhz), (Some(WifiStandard::Wifi7), Some(320)));

    let legacy = parse_ies(&ie(0, b"old"), Some(WifiBand::Ghz24));
    assert_eq!((legacy.standard, legacy.width_mhz, legacy.ssid), (Some(WifiStandard::Legacy), Some(20), Some(b"old".to_vec())));
    assert_eq!(parse_ies(&[], None), IeFacts::default());
}

#[test]
fn nmcli_and_macos_strings() {
    assert_eq!(security_from_nmcli(""), WifiSecurity::Open);
    assert_eq!(security_from_nmcli("--"), WifiSecurity::Open);
    assert_eq!(security_from_nmcli("WPA2"), WifiSecurity::Wpa2Personal);
    assert_eq!(security_from_nmcli("WPA1 WPA2"), WifiSecurity::Wpa2Personal);
    assert_eq!(security_from_nmcli("WPA2 WPA3"), WifiSecurity::Wpa2Wpa3Personal);
    assert_eq!(security_from_nmcli("WPA3"), WifiSecurity::Wpa3Personal);
    assert_eq!(security_from_nmcli("WPA2 802.1X"), WifiSecurity::Enterprise);
    assert_eq!(security_from_nmcli("OWE"), WifiSecurity::Owe);
    assert_eq!(security_from_nmcli("WEP"), WifiSecurity::Wep);

    assert_eq!(security_from_macos("spairport_security_mode_none"), WifiSecurity::Open);
    assert_eq!(security_from_macos("spairport_security_mode_wpa2_personal"), WifiSecurity::Wpa2Personal);
    assert_eq!(security_from_macos("spairport_security_mode_wpa3_transition"), WifiSecurity::Wpa2Wpa3Personal);
    assert_eq!(security_from_macos("spairport_security_mode_wpa3_personal"), WifiSecurity::Wpa3Personal);
    assert_eq!(security_from_macos("spairport_security_mode_wpa2_enterprise"), WifiSecurity::Enterprise);
    assert_eq!(security_from_macos("spairport_security_mode_owe"), WifiSecurity::Owe);

    assert_eq!(standard_from_macos("802.11ax", Some(WifiBand::Ghz5)), Some(WifiStandard::Wifi6));
    assert_eq!(standard_from_macos("802.11ax", Some(WifiBand::Ghz6)), Some(WifiStandard::Wifi6e));
    assert_eq!(standard_from_macos("802.11a/b/g/n/ac", None), Some(WifiStandard::Wifi5));
    assert_eq!(standard_from_macos("802.11b/g/n", None), Some(WifiStandard::Wifi4));
    assert_eq!(standard_from_macos("802.11be", None), Some(WifiStandard::Wifi7));
    assert_eq!(standard_from_macos("", None), None);
}
