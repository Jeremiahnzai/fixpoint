//! Pure parsing for Wi-Fi: the signal model, frequency → band and channel, SSID display,
//! 802.11 information elements, and the security and PHY strings `nmcli` and macOS print.

use super::{SignalQuality, WifiBand, WifiSecurity, WifiStandard};

/// clamp(2 × (dBm + 100), 0, 100): −50 dBm → 100 %, −100 dBm → 0 %.
pub fn percent_from_dbm(dbm: f64) -> f64 {
    (2.0 * (dbm + 100.0)).clamp(0.0, 100.0)
}

/// Excellent ≥ −55 dBm · Good −56…−67 · Fair −68…−75 · Weak < −75.
pub fn quality_from_dbm(dbm: f64) -> SignalQuality {
    if dbm >= -55.0 {
        SignalQuality::Excellent
    } else if dbm >= -67.0 {
        SignalQuality::Good
    } else if dbm >= -75.0 {
        SignalQuality::Fair
    } else {
        SignalQuality::Weak
    }
}

/// Centre frequency (MHz) → band and channel number, including 6 GHz. `None` outside the
/// Wi-Fi bands FixPoint knows (e.g. 4.9 GHz public-safety channels).
pub fn band_channel(mhz: u32) -> Option<(WifiBand, u32)> {
    match mhz {
        2484 => Some((WifiBand::Ghz24, 14)),
        2412..=2472 if (mhz - 2407).is_multiple_of(5) => Some((WifiBand::Ghz24, (mhz - 2407) / 5)),
        5935 => Some((WifiBand::Ghz6, 2)),
        5955..=7115 if (mhz - 5950).is_multiple_of(5) => Some((WifiBand::Ghz6, (mhz - 5950) / 5)),
        5150..=5895 if mhz.is_multiple_of(5) => Some((WifiBand::Ghz5, (mhz - 5000) / 5)),
        _ => None,
    }
}

/// Bidirectional-text controls: they could make a name display as something else.
fn is_bidi_control(c: char) -> bool {
    matches!(c, '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2066}'..='\u{2069}')
}

/// An SSID (up to 32 raw bytes, not necessarily UTF-8) as text to display, and whether the
/// network is hidden. Decoded lossily; control and bidi-control characters are removed;
/// nothing else is changed or filtered. Always rendered as text, never as markup.
pub fn display_ssid(raw: &[u8]) -> (String, bool) {
    let raw = &raw[..raw.len().min(32)];
    if raw.iter().all(|b| *b == 0) {
        return (String::new(), true);
    }
    let text: String = String::from_utf8_lossy(raw).chars().filter(|c| !c.is_control() && !is_bidi_control(*c)).collect();
    let hidden = text.is_empty();
    (text, hidden)
}

pub fn format_bssid(b: &[u8; 6]) -> String {
    b.iter().map(|x| format!("{x:02x}")).collect::<Vec<_>>().join(":")
}

/// What a beacon's information elements say.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct IeFacts {
    pub ssid: Option<Vec<u8>>,
    /// `None` without an RSN or WPA element: the caller decides between Open and WEP from the
    /// capability Privacy bit.
    pub security: Option<WifiSecurity>,
    pub standard: Option<WifiStandard>,
    pub width_mhz: Option<u32>,
}

const IEEE_OUI: [u8; 3] = [0x00, 0x0f, 0xac];
const MS_OUI: [u8; 3] = [0x00, 0x50, 0xf2];

/// AKM suite types (IEEE OUI) from an RSN or WPA element body, after its version field.
fn akm_suites(body: &[u8], oui: [u8; 3]) -> Vec<u8> {
    // Group cipher (4), then pairwise count + suites, then AKM count + suites.
    let mut i = 4;
    let count = |i: usize| body.get(i..i + 2).map(|c| u16::from_le_bytes([c[0], c[1]]) as usize);
    let Some(pairwise) = count(i) else { return vec![1] }; // absent: 802.1X by default
    i += 2 + 4 * pairwise;
    let Some(akms) = count(i) else { return vec![1] };
    i += 2;
    (0..akms)
        .filter_map(|n| body.get(i + 4 * n..i + 4 * n + 4))
        .filter(|s| s[..3] == oui)
        .map(|s| s[3])
        .collect()
}

fn security_from_akms(akms: &[u8], wpa1: bool) -> WifiSecurity {
    let has = |set: &[u8]| akms.iter().any(|a| set.contains(a));
    let (sae, psk) = (has(&[8, 9, 24, 25]), has(&[2, 4, 6]));
    if has(&[18]) && !sae && !psk {
        WifiSecurity::Owe
    } else if sae && psk {
        WifiSecurity::Wpa2Wpa3Personal
    } else if sae {
        WifiSecurity::Wpa3Personal
    } else if psk {
        if wpa1 { WifiSecurity::WpaPersonal } else { WifiSecurity::Wpa2Personal }
    } else if has(&[1, 3, 5, 11, 12, 13]) {
        WifiSecurity::Enterprise
    } else {
        WifiSecurity::Unknown
    }
}

/// Channel width from the 6 GHz Operation Information of an HE Operation element body.
fn he_6ghz_width(body: &[u8]) -> Option<u32> {
    let params = u32::from_le_bytes([*body.first()?, *body.get(1)?, *body.get(2)?, 0]);
    if params & (1 << 17) == 0 {
        return None;
    }
    // Params (3), BSS colour (1), basic MCS (2), then the optional VHT info (3) and co-hosted (1).
    let mut i = 6;
    if params & (1 << 14) != 0 {
        i += 3;
    }
    if params & (1 << 15) != 0 {
        i += 1;
    }
    // Primary channel, then Control: bits 0–1 = 20/40/80/160.
    let control = *body.get(i + 1)?;
    Some(20 << (control & 0x03))
}

/// Channel width from an EHT Operation element body, when it carries operation information.
fn eht_width(body: &[u8]) -> Option<u32> {
    if body.first()? & 0x01 == 0 {
        return None;
    }
    // Parameters (1), basic EHT-MCS and NSS set (4), then Control: bits 0–2.
    match body.get(5)? & 0x07 {
        w @ 0..=3 => Some(20 << w),
        4 => Some(320),
        _ => None,
    }
}

fn vht_width(body: &[u8]) -> Option<u32> {
    let (width, ccfs0, ccfs1) = (*body.first()?, *body.get(1)?, *body.get(2)?);
    match width {
        0 => None,
        1 if ccfs1 != 0 && (i16::from(ccfs1) - i16::from(ccfs0)).abs() >= 8 => Some(160),
        1 => Some(80),
        _ => Some(160),
    }
}

/// Reads a beacon's or probe response's information elements. `band` separates Wi-Fi 6 from 6E.
pub fn parse_ies(ies: &[u8], band: Option<WifiBand>) -> IeFacts {
    let mut out = IeFacts::default();
    let (mut rsn, mut wpa) = (None, None);
    let (mut ht, mut vht, mut he, mut eht, mut any) = (false, false, false, false, false);
    let (mut w_ht, mut w_vht, mut w_he, mut w_eht) = (None, None, None, None);
    let mut i = 0;
    while let (Some(&id), Some(&len)) = (ies.get(i), ies.get(i + 1)) {
        let Some(body) = ies.get(i + 2..i + 2 + len as usize) else { break };
        any = true;
        match id {
            0 => out.ssid = Some(body.to_vec()),
            48 => rsn = Some(akm_suites(body.get(2..).unwrap_or_default(), IEEE_OUI)),
            221 if body.len() >= 6 && body[..3] == MS_OUI && body[3] == 1 => wpa = Some(akm_suites(&body[6..], MS_OUI)),
            45 => ht = true,
            61 => {
                if let Some(b) = body.get(1) {
                    w_ht = Some(if matches!(b & 0x03, 1 | 3) && b & 0x04 != 0 { 40 } else { 20 });
                }
            }
            191 => vht = true,
            192 => w_vht = vht_width(body),
            255 => match body.first() {
                Some(35) => he = true,
                Some(36) => w_he = he_6ghz_width(&body[1..]),
                Some(108) => eht = true,
                Some(106) => w_eht = eht_width(&body[1..]),
                _ => {}
            },
            _ => {}
        }
        i += 2 + len as usize;
    }
    out.security = match (rsn, wpa) {
        (Some(akms), _) => Some(security_from_akms(&akms, false)),
        (None, Some(akms)) => Some(security_from_akms(&akms, true)),
        (None, None) => None,
    };
    out.standard = if eht {
        Some(WifiStandard::Wifi7)
    } else if he {
        Some(if band == Some(WifiBand::Ghz6) { WifiStandard::Wifi6e } else { WifiStandard::Wifi6 })
    } else if vht {
        Some(WifiStandard::Wifi5)
    } else if ht {
        Some(WifiStandard::Wifi4)
    } else if any {
        Some(WifiStandard::Legacy)
    } else {
        None
    };
    out.width_mhz = w_eht.or(w_he).or(w_vht).or(w_ht).or(any.then_some(20));
    out
}

/// `nmcli`'s SECURITY column: "WPA2", "WPA1 WPA2", "WPA2 WPA3", "WPA3", "WPA2 802.1X",
/// "OWE", "WEP", or "" / "--" for an open network.
pub fn security_from_nmcli(s: &str) -> WifiSecurity {
    let words: Vec<&str> = s.split_whitespace().collect();
    let has = |w: &str| words.iter().any(|x| x.eq_ignore_ascii_case(w));
    if words.is_empty() || s.trim() == "--" {
        WifiSecurity::Open
    } else if has("802.1X") {
        WifiSecurity::Enterprise
    } else if has("WPA3") && has("WPA2") {
        WifiSecurity::Wpa2Wpa3Personal
    } else if has("WPA3") {
        WifiSecurity::Wpa3Personal
    } else if has("WPA2") {
        WifiSecurity::Wpa2Personal
    } else if has("WPA1") || has("WPA") {
        WifiSecurity::WpaPersonal
    } else if has("OWE") {
        WifiSecurity::Owe
    } else if has("WEP") {
        WifiSecurity::Wep
    } else {
        WifiSecurity::Unknown
    }
}

/// macOS `spairport_security_mode_*` values.
pub fn security_from_macos(s: &str) -> WifiSecurity {
    let s = s.to_ascii_lowercase();
    let mode = s.strip_prefix("spairport_security_mode_").unwrap_or(&s);
    if mode == "none" || mode == "open" {
        WifiSecurity::Open
    } else if mode.contains("owe") {
        WifiSecurity::Owe
    } else if mode.contains("wep") {
        WifiSecurity::Wep
    } else if mode.contains("enterprise") {
        WifiSecurity::Enterprise
    } else if mode.contains("wpa3") && (mode.contains("wpa2") || mode.contains("transition")) {
        WifiSecurity::Wpa2Wpa3Personal
    } else if mode.contains("wpa3") {
        WifiSecurity::Wpa3Personal
    } else if mode.contains("wpa2") {
        WifiSecurity::Wpa2Personal
    } else if mode.contains("wpa") {
        WifiSecurity::WpaPersonal
    } else {
        WifiSecurity::Unknown
    }
}

/// macOS PHY mode ("802.11ax", "802.11a/b/g/n/ac"): the newest standard listed.
pub fn standard_from_macos(phy: &str, band: Option<WifiBand>) -> Option<WifiStandard> {
    let p = phy.to_ascii_lowercase();
    let parts: Vec<&str> = p.trim_start_matches("802.11").split(['/', ' ', ',']).collect();
    let has = |m: &str| parts.iter().any(|x| x.trim_start_matches("802.11") == m);
    if has("be") {
        Some(WifiStandard::Wifi7)
    } else if has("ax") {
        Some(if band == Some(WifiBand::Ghz6) { WifiStandard::Wifi6e } else { WifiStandard::Wifi6 })
    } else if has("ac") {
        Some(WifiStandard::Wifi5)
    } else if has("n") {
        Some(WifiStandard::Wifi4)
    } else if ["a", "b", "g"].iter().any(|m| has(m)) {
        Some(WifiStandard::Legacy)
    } else {
        None
    }
}
