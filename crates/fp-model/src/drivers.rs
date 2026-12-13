//! Driver updates from official sources (H4, spec §6.6, M7).
//!
//! A candidate goes through the trust gate twice: the source's listing is checked first
//! (source, hardware ID, newer), then the downloaded package (download, hardware ID,
//! architecture, OS build, newer, file hashes against the signed catalog, signer). Only a
//! candidate that passed every check can be installed.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::DriverDetails;

/// Where a driver comes from. Only official sources are ever used (H4).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DriverSource {
    /// Microsoft's Windows Update service.
    WindowsUpdate,
    /// The update server this PC's organisation set up (WSUS); it serves Windows Update content.
    OrganisationServer,
    /// An entry from FixPoint's reviewed OEM registry (`registry.toml`). Empty in v1.
    Registry { name: String },
}

impl DriverSource {
    pub fn label(&self) -> String {
        match self {
            Self::WindowsUpdate => "Windows Update".into(),
            Self::OrganisationServer => "Your organisation's update server".into(),
            Self::Registry { name } => name.clone(),
        }
    }
}

/// One condition of the trust gate (§6.6). A candidate is installable only if all pass.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum TrustCheck {
    /// The source is on the allowlist.
    Source,
    /// It was fetched over a verified channel, completely.
    Transport,
    /// The package is made for this device's hardware ID.
    HardwareId,
    /// The package has a section for this PC's processor architecture.
    Architecture,
    /// This PC's Windows build is one the package supports.
    OsBuild,
    /// It's newer than the installed driver.
    Newer,
    /// Every file matches the hashes in the package's signed catalog.
    PackageHash,
    /// The catalog's signature is valid and the signer is the expected publisher.
    Signature,
}

impl TrustCheck {
    /// The order checks are evaluated and shown in.
    pub const ALL: [TrustCheck; 8] = [
        Self::Source,
        Self::Transport,
        Self::HardwareId,
        Self::Architecture,
        Self::OsBuild,
        Self::Newer,
        Self::PackageHash,
        Self::Signature,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::Source => "source",
            Self::Transport => "transport",
            Self::HardwareId => "hardware-id",
            Self::Architecture => "architecture",
            Self::OsBuild => "os-build",
            Self::Newer => "newer",
            Self::PackageHash => "package-hash",
            Self::Signature => "signature",
        }
    }

    pub fn from_slug(slug: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.slug() == slug)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Source => "Official source",
            Self::Transport => "Complete, verified download",
            Self::HardwareId => "Made for this device",
            Self::Architecture => "Right processor type",
            Self::OsBuild => "Supports this Windows build",
            Self::Newer => "Newer than the installed driver",
            Self::PackageHash => "Files match the signed catalog",
            Self::Signature => "Valid signature from the expected publisher",
        }
    }
}

/// One line of a candidate's trust report.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GateLine {
    pub check: TrustCheck,
    /// `None` when it hasn't been checked yet (the package checks need the download).
    pub passed: Option<bool>,
    pub detail: String,
}

/// Where a candidate is in the pipeline.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CandidateState {
    /// The listing passed its checks; the package hasn't been downloaded and checked yet.
    Found,
    /// A check failed. Nothing is installed.
    Rejected { check: TrustCheck, reason: String },
    /// Downloaded and every check passed; ready to install.
    Verified,
    /// Installed this session (see the repair's outcome for the verification).
    Installed,
}

/// What the checked package says about itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct PackageFacts {
    /// The INF file name inside the package.
    pub inf: String,
    pub version: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// The catalog's signer.
    pub signer: String,
    pub files: u32,
}

/// A driver update for one device.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DriverCandidate {
    /// Opaque key for this session.
    pub key: String,
    /// The device's key on the Drivers & Devices page.
    pub device_key: String,
    pub device_name: String,
    pub title: String,
    pub source: DriverSource,
    pub provider: Option<String>,
    /// Version as the source lists it, before the package is checked.
    pub listed_version: Option<String>,
    /// `YYYY-MM-DD`, as the source lists it.
    pub listed_date: Option<String>,
    pub installed: Option<DriverDetails>,
    /// The largest download the source expects; `None` when it doesn't say.
    pub size_bytes: Option<f64>,
    pub state: CandidateState,
    pub gate: Vec<GateLine>,
    /// Set once the package passed every check.
    pub package: Option<PackageFacts>,
}

/// The result of asking the sources for driver updates.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DriverSearch {
    pub source: DriverSource,
    pub candidates: Vec<DriverCandidate>,
    /// Updates the source listed that match no device present now (not offered).
    pub unmatched: u32,
    pub searched_unix_ms: f64,
    pub duration_ms: f64,
}

/// A source FixPoint may use, for Settings → Network.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrustedSource {
    pub name: String,
    pub detail: String,
    /// Whether this build can use it on this OS.
    pub available: bool,
}

/// What the Drivers page needs to draw the updates panel.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DriverStatus {
    /// Driver lookups contact the source, so they're off until the user turns them on.
    pub lookups_allowed: bool,
    /// Why driver updates can't be looked up on this OS, if they can't (H8).
    pub unavailable: Option<String>,
    pub sources: Vec<TrustedSource>,
    pub last: Option<DriverSearch>,
    /// Firmware updates from fwupd (Linux). `None` on an OS without a firmware source.
    pub firmware: Option<FirmwareStatus>,
}

/// A firmware update fwupd lists for one device (Linux). Advice only: FixPoint shows it and
/// says how to install it; the user installs it with their software app or `fwupdmgr`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareUpdate {
    /// The device as fwupd names it, e.g. "System Firmware" or "Thunderbolt host controller".
    pub device: String,
    pub vendor: Option<String>,
    pub installed_version: Option<String>,
    pub version: String,
    /// The release's one-line summary.
    pub summary: Option<String>,
    /// `low`, `medium`, `high` or `critical`, when the release says.
    pub urgency: Option<String>,
    /// `YYYY-MM-DD`, when the release lists it.
    pub release_date: Option<String>,
    /// The fwupd remote that lists it, e.g. `lvfs`.
    pub remote: Option<String>,
    /// Installing it needs a restart.
    pub needs_restart: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareSearch {
    pub updates: Vec<FirmwareUpdate>,
    pub searched_unix_ms: f64,
    pub duration_ms: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FirmwareStatus {
    /// Why fwupd can't be asked on this PC, if it can't (H8).
    pub unavailable: Option<String>,
    pub last: Option<FirmwareSearch>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FirmwareOutcome {
    Done { search: FirmwareSearch },
    Failed { reason: String },
}

/// The answer to a search: the candidates, or why there are none to show.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SearchOutcome {
    Done { search: DriverSearch },
    Failed { reason: String },
}

/// Streamed while a package is downloaded and checked.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DriverMessage {
    Step { text: String },
    /// `percent` only when the size is known; speed and time left only once stable.
    Bytes { done: f64, total: Option<f64>, percent: Option<f32>, bytes_per_s: Option<f64>, eta_s: Option<f64> },
    Gate { line: GateLine },
    Finished { candidate: Box<DriverCandidate>, summary: String },
    /// The check didn't run or couldn't finish; nothing was kept or installed.
    Failed { reason: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn check_slugs_round_trip_in_order() {
        for c in TrustCheck::ALL {
            assert_eq!(TrustCheck::from_slug(c.slug()), Some(c));
        }
        let mut sorted = TrustCheck::ALL;
        sorted.sort();
        assert_eq!(sorted, TrustCheck::ALL);
    }

    #[test]
    fn messages_are_tagged() {
        let m = DriverMessage::Step { text: "x".into() };
        assert!(serde_json::to_string(&m).unwrap().contains(r#""kind":"step""#));
    }
}
