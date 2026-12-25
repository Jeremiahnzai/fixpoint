//! Parsers for the Wi-Fi tools' output: `nmcli` (Linux, NetworkManager), `/proc/net/wireless`
//! and `system_profiler SPAirPortDataType -json` (macOS). Free of OS calls so every CI runner
//! tests them.

// Each OS uses only its own half; the tests use both.
#![cfg_attr(not(test), allow(dead_code))]

use fp_model::wifi::{band_channel, display_ssid, security_from_macos, security_from_nmcli, standard_from_macos};
use fp_model::{AccessPoint, WifiBand, WifiSignal};

// ---------- nmcli ----------

/// One line of `nmcli -t` output: fields split on `:`, with `\:` and `\\` unescaped.
pub(crate) fn split_terse(line: &str) -> Vec<String> {
    let mut out = vec![String::new()];
    let mut chars = line.chars();
    while let Some(c) = chars.next() {
        match c {
            '\\' => {
                if let (Some(next), Some(f)) = (chars.next(), out.last_mut()) {
                    f.push(next);
                }
            }
            ':' => out.push(String::new()),
            c => {
                if let Some(f) = out.last_mut() {
                    f.push(c);
                }
            }
        }
    }
    out
}

/// `nmcli -t -f DEVICE,TYPE,STATE device`: the Wi-Fi devices and their state, e.g.
/// `("wlp2s0", "connected")`. Wi-Fi Direct (`wifi-p2p`) devices are left out.
pub(crate) fn nmcli_wifi_devices(text: &str) -> Vec<(String, String)> {
    text.lines()
        .map(split_terse)
        .filter(|f| f.len() >= 3 && f[1] == "wifi" && !f[0].is_empty())
        .map(|f| (f[0].clone(), f[2].clone()))
        .collect()
}

/// `nmcli -t -f WIFI radio`: `enabled` / `disabled`.
pub(crate) fn nmcli_radio_on(text: &str) -> Option<bool> {
    match text.lines().next()?.trim() {
        "enabled" => Some(true),
        "disabled" => Some(false),
        _ => None,
    }
}

/// The fields FixPoint asks `nmcli device wifi list` for, in order. Older NetworkManager
/// lacks `SSID-HEX`; [`NMCLI_FIELDS_PLAIN`] is the fallback.
pub(crate) const NMCLI_FIELDS: &str = "IN-USE,BSSID,SSID-HEX,CHAN,FREQ,SIGNAL,SECURITY,DEVICE";
pub(crate) const NMCLI_FIELDS_PLAIN: &str = "IN-USE,BSSID,SSID,CHAN,FREQ,SIGNAL,SECURITY,DEVICE";

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || !s.is_ascii() {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

fn leading_number(s: &str) -> Option<f64> {
    s.split_whitespace().next()?.parse().ok()
}

/// `nmcli -t -f <NMCLI_FIELDS> device wifi list`: each access point and the device that heard
/// it. NetworkManager gives a 0–100 strength, not dBm, so the signal is marked "reported".
pub(crate) fn nmcli_access_points(text: &str, ssid_hex: bool) -> Vec<(String, AccessPoint)> {
    text.lines()
        .filter_map(|line| {
            let f = split_terse(line);
            if f.len() < 8 {
                return None;
            }
            let bssid = f[1].trim().to_ascii_lowercase();
            let bssid = (bssid.len() == 17).then_some(bssid);
            let raw = if ssid_hex {
                unhex(f[2].trim()).unwrap_or_default()
            } else if f[2] == "--" {
                Vec::new()
            } else {
                f[2].as_bytes().to_vec()
            };
            let (ssid, hidden) = display_ssid(&raw);
            let percent: f64 = f[5].trim().parse().ok()?;
            let frequency_mhz = leading_number(&f[4]).map(|v| v as u32).filter(|v| *v > 0);
            let (band, channel) = match frequency_mhz.and_then(band_channel) {
                Some((b, c)) => (Some(b), Some(c)),
                None => (None, f[3].trim().parse().ok()),
            };
            let ap = AccessPoint {
                bssid,
                ssid,
                hidden,
                signal: WifiSignal::reported(None, percent),
                frequency_mhz,
                band,
                channel,
                width_mhz: None,
                security: security_from_nmcli(f[6].trim()),
                standard: None,
                connected: f[0].trim() == "*",
            };
            Some((f[7].clone(), ap))
        })
        .collect()
}

/// `nmcli -g CAPABILITIES.SPEED device show <dev>`: `866 Mb/s`, or `unknown`.
pub(crate) fn nmcli_speed(text: &str) -> Option<f64> {
    let t = text.trim();
    let n = leading_number(t)?;
    (t.contains("Mb/s") && n > 0.0).then_some(n)
}

/// `/proc/net/wireless`: the signal level (dBm) of each connected interface.
pub(crate) fn proc_wireless(text: &str) -> Vec<(String, f64)> {
    text.lines()
        .skip(2)
        .filter_map(|l| {
            let (name, rest) = l.split_once(':')?;
            let level: f64 = rest.split_whitespace().nth(2)?.trim_end_matches('.').parse().ok()?;
            // A level of 0 or above means the driver doesn't report dBm.
            (-127.0..0.0).contains(&level).then(|| (name.trim().to_owned(), level))
        })
        .collect()
}

// ---------- system_profiler ----------

/// What `system_profiler SPAirPortDataType -json` says about the first Wi-Fi interface.
#[derive(Debug, Clone, Default)]
pub(crate) struct MacAirport {
    pub adapter: String,
    pub radio_off: bool,
    pub current: Option<AccessPoint>,
    /// The current network's transmit rate.
    pub rate_mbps: Option<f64>,
    pub others: Vec<AccessPoint>,
    /// macOS replaced network names with `<redacted>` (no Location Services access).
    pub names_hidden: bool,
}

/// `36 (5GHz, 80MHz)`, `6 (2GHz, 20MHz)`, `37 (6GHz, 160MHz)`, or a bare number.
pub(crate) fn mac_channel(v: &serde_json::Value) -> (Option<u32>, Option<WifiBand>, Option<u32>) {
    let text = match v {
        serde_json::Value::Number(n) => n.to_string(),
        serde_json::Value::String(s) => s.clone(),
        _ => return (None, None, None),
    };
    let channel: Option<u32> = text.split(|c: char| !c.is_ascii_digit()).next().and_then(|d| d.parse().ok());
    let lower = text.to_ascii_lowercase();
    let band = if lower.contains("6ghz") {
        Some(WifiBand::Ghz6)
    } else if lower.contains("5ghz") {
        Some(WifiBand::Ghz5)
    } else if lower.contains("2ghz") || lower.contains("2.4ghz") {
        Some(WifiBand::Ghz24)
    } else {
        channel.map(|c| if c <= 14 { WifiBand::Ghz24 } else { WifiBand::Ghz5 })
    };
    let width = lower
        .split(|c: char| c == '(' || c == ',' || c == ')' || c.is_whitespace())
        .find_map(|t| t.strip_suffix("mhz")?.parse().ok());
    (channel, band, width)
}

/// Centre frequency of a channel, for the spectrum view.
pub(crate) fn frequency_for(band: WifiBand, channel: u32) -> u32 {
    match band {
        WifiBand::Ghz24 if channel == 14 => 2484,
        WifiBand::Ghz24 => 2407 + 5 * channel,
        WifiBand::Ghz5 => 5000 + 5 * channel,
        WifiBand::Ghz6 if channel == 2 => 5935,
        WifiBand::Ghz6 => 5950 + 5 * channel,
    }
}

/// `-52 dBm / -93 dBm` → -52.
fn mac_dbm(v: Option<&serde_json::Value>) -> Option<f64> {
    let n = leading_number(v?.as_str()?)?;
    (-127.0..0.0).contains(&n).then_some(n)
}

fn mac_network(n: &serde_json::Value, connected: bool, names_hidden: &mut bool) -> Option<AccessPoint> {
    let dbm = mac_dbm(n.get("spairport_signal_noise"))?;
    let name = n.get("_name").and_then(|v| v.as_str()).unwrap_or_default();
    let (ssid, hidden) = if name == "<redacted>" {
        *names_hidden = true;
        (String::new(), false)
    } else {
        display_ssid(name.as_bytes())
    };
    let (channel, band, width_mhz) = n.get("spairport_network_channel").map_or((None, None, None), mac_channel);
    let str_of = |k: &str| n.get(k).and_then(|v| v.as_str()).unwrap_or_default();
    Some(AccessPoint {
        bssid: None,
        ssid,
        hidden,
        signal: WifiSignal::from_dbm(dbm),
        frequency_mhz: band.zip(channel).map(|(b, c)| frequency_for(b, c)),
        band,
        channel,
        width_mhz,
        security: security_from_macos(str_of("spairport_security_mode")),
        standard: standard_from_macos(str_of("spairport_network_phymode"), band),
        connected,
    })
}

/// `None`: no Wi-Fi interface.
pub(crate) fn mac_airport(v: &serde_json::Value) -> Option<MacAirport> {
    let iface = v
        .get("SPAirPortDataType")?
        .as_array()?
        .iter()
        .filter_map(|e| e.get("spairport_airport_interfaces")?.as_array())
        .flatten()
        .find(|i| i.get("_name").and_then(|n| n.as_str()).is_some_and(|n| n.starts_with("en")))?;
    let mut out = MacAirport {
        adapter: iface.get("_name").and_then(|n| n.as_str()).unwrap_or_default().to_owned(),
        ..MacAirport::default()
    };
    let status = iface.get("spairport_status_information").and_then(|s| s.as_str()).unwrap_or_default();
    out.radio_off = status.ends_with("_off");
    if let Some(cur) = iface.get("spairport_current_network_information") {
        out.rate_mbps = cur.get("spairport_network_rate").and_then(serde_json::Value::as_f64).filter(|r| *r > 0.0);
        out.current = mac_network(cur, true, &mut out.names_hidden);
    }
    if let Some(list) = iface.get("spairport_airport_other_local_wireless_networks").and_then(|l| l.as_array()) {
        for n in list {
            if let Some(ap) = mac_network(n, false, &mut out.names_hidden) {
                out.others.push(ap);
            }
        }
    }
    Some(out)
}

#[cfg(test)]
#[path = "wifi_parse_tests.rs"]
mod tests;
