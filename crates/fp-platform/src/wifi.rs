//! Wi-Fi Radar (platform side): nearby access points and this PC's own connection.
//!
//! Read-only. Nothing here connects, disconnects, reads saved passwords or profile keys,
//! captures packets or uses monitor mode. Nearby names and BSSIDs are returned to the
//! caller only, never logged or stored.

use fp_model::{WifiLink, WifiProblem, WifiScan};

pub trait WifiProbe: Send {
    /// Asks the adapter for a fresh scan and returns what it heard. Blocks for a few
    /// seconds; the caller throttles (at most one scan per 15 s).
    fn scan(&mut self) -> Result<WifiScan, WifiProblem>;
    /// This PC's current Wi-Fi connection, without scanning. `Ok(None)`: not connected.
    fn link(&mut self) -> Result<Option<WifiLink>, WifiProblem>;
    /// Opens the OS's Location privacy settings (Windows). `Err` says why it couldn't.
    fn open_location_settings(&self) -> Result<(), String> {
        Err("There's no Location setting to open on this system".to_owned())
    }
}

/// Systems without a Wi-Fi adapter for FixPoint.
pub struct NoWifi;

const NOT_YET: &str = "Wi-Fi scanning isn't available on this operating system yet";

impl WifiProbe for NoWifi {
    fn scan(&mut self) -> Result<WifiScan, WifiProblem> {
        Err(WifiProblem::NotSupported { reason: NOT_YET.to_owned() })
    }

    fn link(&mut self) -> Result<Option<WifiLink>, WifiProblem> {
        Err(WifiProblem::NotSupported { reason: NOT_YET.to_owned() })
    }
}
