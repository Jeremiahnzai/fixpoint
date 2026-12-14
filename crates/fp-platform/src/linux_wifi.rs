//! Wi-Fi on Linux through NetworkManager: `nmcli` (on the H3 allowlist, query arguments only)
//! plus `/proc/net/wireless` for the connected signal in dBm. No D-Bus library is linked, and
//! nothing here connects, disconnects, switches the radio or reads secrets.

use std::time::Duration;

use fp_model::{WifiLink, WifiProblem, WifiScan, WifiSignal};

use crate::exec::{self, Tool};
use crate::wifi::WifiProbe;
use crate::wifi_parse::{self as parse, NMCLI_FIELDS, NMCLI_FIELDS_PLAIN};

const QUICK: Duration = Duration::from_secs(5);
/// `--rescan yes` waits for NetworkManager's scan to finish.
const RESCAN: Duration = Duration::from_secs(20);

pub(crate) struct NmWifi;

fn nmcli(args: &[&str], limit: Duration) -> Result<String, WifiProblem> {
    if !exec::installed(Tool::Nmcli) {
        return Err(WifiProblem::NotSupported {
            reason: "Wi-Fi Radar on Linux uses NetworkManager (nmcli), which isn't installed".to_owned(),
        });
    }
    let ran = exec::run_full(Tool::Nmcli, args, limit).map_err(|reason| WifiProblem::Failed { reason })?;
    if ran.code == Some(0) {
        return Ok(ran.stdout);
    }
    let why = ran.stderr.lines().next().unwrap_or_default().trim().trim_start_matches("Error: ").to_owned();
    if why.contains("NetworkManager is not running") {
        return Err(WifiProblem::NotSupported {
            reason: "NetworkManager isn't running, and Wi-Fi Radar on Linux reads from it".to_owned(),
        });
    }
    Err(WifiProblem::Failed { reason: if why.is_empty() { "nmcli failed".to_owned() } else { format!("nmcli: {why}") } })
}

/// The Wi-Fi device to report on: the connected one, else the first.
fn device() -> Result<(String, bool), WifiProblem> {
    let devices = parse::nmcli_wifi_devices(&nmcli(&["-t", "-f", "DEVICE,TYPE,STATE", "device"], QUICK)?);
    let connected = devices.iter().find(|(_, state)| state.starts_with("connected"));
    match connected.or_else(|| devices.first()) {
        Some((name, state)) => Ok((name.clone(), state.starts_with("connected"))),
        None => Err(WifiProblem::NoAdapter),
    }
}

/// `device wifi list` for one device, with names as hex when this nmcli supports it.
fn list(dev: &str, rescan: bool) -> Result<Vec<fp_model::AccessPoint>, WifiProblem> {
    let again = if rescan { "yes" } else { "no" };
    let limit = if rescan { RESCAN } else { QUICK };
    let run = |fields: &str| nmcli(&["-t", "-f", fields, "device", "wifi", "list", "ifname", dev, "--rescan", again], limit);
    let (text, hex) = match run(NMCLI_FIELDS) {
        Ok(t) => (t, true),
        Err(WifiProblem::Failed { reason }) if reason.contains("SSID-HEX") || reason.contains("invalid field") => {
            (run(NMCLI_FIELDS_PLAIN)?, false)
        }
        Err(e) => return Err(e),
    };
    let mut aps: Vec<_> = parse::nmcli_access_points(&text, hex).into_iter().filter(|(d, _)| d == dev).map(|(_, ap)| ap).collect();
    // NetworkManager gives a percentage; the kernel has the connected link's dBm.
    let levels = std::fs::read_to_string("/proc/net/wireless").map(|t| parse::proc_wireless(&t)).unwrap_or_default();
    if let Some((_, dbm)) = levels.iter().find(|(name, _)| name == dev) {
        for ap in aps.iter_mut().filter(|a| a.connected) {
            ap.signal = WifiSignal::reported(Some(*dbm), ap.signal.percent);
        }
    }
    Ok(aps)
}

impl WifiProbe for NmWifi {
    fn scan(&mut self) -> Result<WifiScan, WifiProblem> {
        let (dev, _) = device()?;
        if parse::nmcli_radio_on(&nmcli(&["-t", "-f", "WIFI", "radio"], QUICK)?) == Some(false) {
            return Err(WifiProblem::RadioOff);
        }
        let (access_points, note) = match list(&dev, true) {
            Ok(aps) => (aps, None),
            // Scanning can be refused (policy, or the device is busy): the last scan still helps.
            Err(WifiProblem::Failed { .. }) => {
                (list(&dev, false)?, Some("NetworkManager didn't start a new scan, so this is its most recent one".to_owned()))
            }
            Err(e) => return Err(e),
        };
        Ok(WifiScan { adapter: dev, access_points, names_hidden: false, note })
    }

    fn link(&mut self) -> Result<Option<WifiLink>, WifiProblem> {
        let (dev, connected) = device()?;
        if !connected {
            return Ok(None);
        }
        let Some(ap) = list(&dev, false)?.into_iter().find(|a| a.connected) else {
            return Ok(None);
        };
        let speed = nmcli(&["-g", "CAPABILITIES.SPEED", "device", "show", &dev], QUICK).ok().and_then(|t| parse::nmcli_speed(&t));
        Ok(Some(WifiLink {
            adapter: dev,
            ssid: ap.ssid,
            hidden: ap.hidden,
            bssid: ap.bssid,
            signal: Some(ap.signal),
            frequency_mhz: ap.frequency_mhz,
            band: ap.band,
            channel: ap.channel,
            width_mhz: ap.width_mhz,
            security: Some(ap.security),
            cipher: None,
            standard: ap.standard,
            // NetworkManager reports one rate: the transmit rate.
            rx_mbps: None,
            tx_mbps: speed,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_or_says_why() {
        // CI runners have neither Wi-Fi nor (usually) NetworkManager: a reason is fine.
        match NmWifi.scan() {
            Ok(scan) => assert!(!scan.adapter.is_empty()),
            Err(WifiProblem::NotSupported { reason } | WifiProblem::Failed { reason }) => assert!(!reason.is_empty()),
            Err(_) => {}
        }
        let _ = NmWifi.link();
    }
}
