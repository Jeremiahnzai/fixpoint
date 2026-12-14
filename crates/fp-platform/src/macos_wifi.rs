//! Wi-Fi on macOS from `system_profiler -json SPAirPortDataType` (on the H3 allowlist,
//! read-only). It reports macOS's own most recent scan; FixPoint can't ask for a new one.
//! macOS gives no BSSIDs here, and without Location Services it replaces network names with
//! `<redacted>`: the page then says so and shows a dash, never a guessed name.

use std::time::{Duration, Instant};

use fp_model::{WifiLink, WifiProblem, WifiScan};

use crate::exec::{self, Tool};
use crate::macos::PROFILER;
use crate::wifi::WifiProbe;
use crate::wifi_parse::{self as parse, MacAirport};

/// `system_profiler` costs a second or more of CPU: the connection reuses a recent reading.
const REUSE_FOR: Duration = Duration::from_secs(20);

#[derive(Default)]
pub(crate) struct MacWifi {
    last: Option<(Instant, MacAirport)>,
}

fn read() -> Result<MacAirport, WifiProblem> {
    let out = exec::run(Tool::SystemProfiler, &["-json", "SPAirPortDataType"], PROFILER)
        .map_err(|reason| WifiProblem::Failed { reason })?;
    let v: serde_json::Value = serde_json::from_str(&out)
        .map_err(|e| WifiProblem::Failed { reason: format!("system_profiler's output couldn't be read: {e}") })?;
    let airport = parse::mac_airport(&v).ok_or(WifiProblem::NoAdapter)?;
    if airport.radio_off {
        return Err(WifiProblem::RadioOff);
    }
    Ok(airport)
}

impl MacWifi {
    fn fresh(&mut self, reuse: bool) -> Result<MacAirport, WifiProblem> {
        if let Some((at, a)) = &self.last {
            if reuse && at.elapsed() < REUSE_FOR {
                return Ok(a.clone());
            }
        }
        let a = read()?;
        self.last = Some((Instant::now(), a.clone()));
        Ok(a)
    }
}

impl WifiProbe for MacWifi {
    fn scan(&mut self) -> Result<WifiScan, WifiProblem> {
        let a = self.fresh(false)?;
        let mut access_points = a.others;
        if let Some(cur) = a.current {
            access_points.insert(0, cur);
        }
        let note = if a.names_hidden {
            "macOS hides Wi-Fi names and addresses from apps without Location Services access. Signal and channels are still accurate"
        } else {
            "macOS reports its own most recent scan and doesn't give access point addresses"
        };
        Ok(WifiScan { adapter: a.adapter, access_points, names_hidden: a.names_hidden, note: Some(note.to_owned()) })
    }

    fn link(&mut self) -> Result<Option<WifiLink>, WifiProblem> {
        let a = self.fresh(true)?;
        Ok(a.current.map(|ap| WifiLink {
            adapter: a.adapter,
            ssid: ap.ssid,
            hidden: ap.hidden,
            bssid: None,
            signal: Some(ap.signal),
            frequency_mhz: ap.frequency_mhz,
            band: ap.band,
            channel: ap.channel,
            width_mhz: ap.width_mhz,
            security: Some(ap.security),
            cipher: None,
            standard: ap.standard,
            rx_mbps: None,
            tx_mbps: a.rate_mbps,
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_or_says_why() {
        // CI Macs have no Wi-Fi adapter in use: a reason is fine, a panic isn't.
        let mut w = MacWifi::default();
        match w.scan() {
            Ok(scan) => assert!(!scan.adapter.is_empty()),
            Err(WifiProblem::Failed { reason } | WifiProblem::NotSupported { reason }) => assert!(!reason.is_empty()),
            Err(_) => {}
        }
        let _ = w.link();
    }
}
