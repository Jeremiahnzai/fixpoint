//! Wi-Fi Radar: nearby access points and this PC's own link. Nearby networks belong to other
//! people: they're kept in memory only, never logged or written to disk (H1).

mod parse;

pub use parse::{
    band_channel, display_ssid, format_bssid, parse_ies, percent_from_dbm, quality_from_dbm, security_from_macos,
    security_from_nmcli, standard_from_macos, IeFacts,
};

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WifiBand {
    Ghz24,
    Ghz5,
    Ghz6,
}

/// How a network protects its traffic, as it advertises it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WifiSecurity {
    Open,
    /// Open but encrypted (Opportunistic Wireless Encryption, "Enhanced Open").
    Owe,
    Wep,
    WpaPersonal,
    Wpa2Personal,
    /// WPA3-Personal (SAE).
    Wpa3Personal,
    /// WPA2/WPA3 transition mode: both are accepted.
    Wpa2Wpa3Personal,
    /// 802.1X: a username or certificate, usually at work or school.
    Enterprise,
    Unknown,
}

impl WifiSecurity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Open => "Open",
            Self::Owe => "Enhanced Open (OWE)",
            Self::Wep => "WEP",
            Self::WpaPersonal => "WPA-Personal",
            Self::Wpa2Personal => "WPA2-Personal",
            Self::Wpa3Personal => "WPA3-Personal",
            Self::Wpa2Wpa3Personal => "WPA2/WPA3-Personal",
            Self::Enterprise => "Enterprise (802.1X)",
            Self::Unknown => "Unknown",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum WifiStandard {
    /// 802.11a/b/g.
    Legacy,
    Wifi4,
    Wifi5,
    Wifi6,
    Wifi6e,
    Wifi7,
}

/// The four bands of the signal model; each has its own colour token and a text label.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SignalQuality {
    Weak,
    Fair,
    Good,
    Excellent,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WifiSignal {
    /// Received signal strength, when the OS reports it.
    pub dbm: Option<f64>,
    /// 0–100.
    pub percent: f64,
    /// `percent` is the OS's own figure rather than computed from dBm.
    pub reported: bool,
    pub quality: SignalQuality,
}

impl WifiSignal {
    /// Only dBm is known: percent = clamp(2 × (dBm + 100), 0, 100).
    pub fn from_dbm(dbm: f64) -> Self {
        Self { dbm: Some(dbm), percent: percent_from_dbm(dbm), reported: false, quality: quality_from_dbm(dbm) }
    }

    /// The OS reports a percentage (and maybe dBm). Quality comes from dBm when known,
    /// otherwise from the dBm the percentage stands for.
    pub fn reported(dbm: Option<f64>, percent: f64) -> Self {
        let percent = percent.clamp(0.0, 100.0);
        Self { dbm, percent, reported: true, quality: quality_from_dbm(dbm.unwrap_or_else(|| Self::dbm_for(percent))) }
    }

    /// The dBm a percentage corresponds to under the same mapping (for placing a network
    /// when the OS gives only a percentage). Never shown as a reading.
    pub fn dbm_for(percent: f64) -> f64 {
        percent / 2.0 - 100.0
    }

    /// dBm if measured, otherwise the equivalent of the percentage.
    pub fn level(&self) -> f64 {
        self.dbm.unwrap_or_else(|| Self::dbm_for(self.percent))
    }
}

/// One access point (BSSID) heard in a scan.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AccessPoint {
    /// Lower-case `aa:bb:cc:dd:ee:ff`; `None` when the OS hides it.
    pub bssid: Option<String>,
    /// As broadcast: lossy UTF-8 with control characters removed. Empty when hidden.
    pub ssid: String,
    pub hidden: bool,
    pub signal: WifiSignal,
    pub frequency_mhz: Option<u32>,
    pub band: Option<WifiBand>,
    pub channel: Option<u32>,
    pub width_mhz: Option<u32>,
    pub security: WifiSecurity,
    pub standard: Option<WifiStandard>,
    /// This PC is connected through it.
    pub connected: bool,
}

/// This PC's own connection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WifiLink {
    pub adapter: String,
    pub ssid: String,
    pub hidden: bool,
    pub bssid: Option<String>,
    pub signal: Option<WifiSignal>,
    pub frequency_mhz: Option<u32>,
    pub band: Option<WifiBand>,
    pub channel: Option<u32>,
    pub width_mhz: Option<u32>,
    pub security: Option<WifiSecurity>,
    /// e.g. "CCMP".
    pub cipher: Option<String>,
    pub standard: Option<WifiStandard>,
    /// The radio's negotiated rate, not internet speed.
    pub rx_mbps: Option<f64>,
    pub tx_mbps: Option<f64>,
}

/// Why there is no list of nearby networks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WifiProblem {
    NoAdapter,
    RadioOff,
    /// The OS hides nearby networks until Location access is on. `settings`: FixPoint can open
    /// the right settings page.
    LocationRequired { settings: bool },
    NotSupported { reason: String },
    Failed { reason: String },
}

/// What a platform scan returned.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct WifiScan {
    pub adapter: String,
    pub access_points: Vec<AccessPoint>,
    /// The OS hid network names (macOS without Location Services).
    pub names_hidden: bool,
    /// Something worth saying, e.g. "Windows reused its last scan".
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SignalTrend {
    Improving,
    Steady,
    Weakening,
    /// Too few scans to tell.
    Unknown,
}

/// An access point as the radar tracks it across scans.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct TrackedAp {
    /// The BSSID, or a stand-in when the OS hides it.
    pub key: String,
    pub ap: AccessPoint,
    /// 0–360 from a hash of `key`: stable between scans. Not a direction.
    pub angle: f64,
    pub first_seen_ms: f64,
    pub last_seen_ms: f64,
    /// Appeared in the last 10 s (never on the first scan).
    pub is_new: bool,
    /// Missing from the last 2 or more scans.
    pub gone: bool,
    pub trend: SignalTrend,
    /// Signal level for up to the last 20 scans, oldest first; `None` where it wasn't heard.
    pub history: Vec<Option<f64>>,
}

/// Access points that share a name (mesh or dual-band routers). A hidden one is its own network.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WifiNetwork {
    pub key: String,
    pub ssid: String,
    pub hidden: bool,
    /// Strongest first.
    pub aps: Vec<TrackedAp>,
}

/// Everything the Wi-Fi Radar page shows about nearby networks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct WifiView {
    pub adapter: Option<String>,
    /// Strongest first.
    pub networks: Vec<WifiNetwork>,
    pub problem: Option<WifiProblem>,
    pub names_hidden: bool,
    pub note: Option<String>,
    pub scanned_ms: Option<f64>,
    /// When the next scan will really run; asking sooner returns this view (Windows throttles scans).
    pub next_scan_ms: Option<f64>,
    pub scans: u32,
    /// The Channels tab: how crowded each channel is here, and advice about this PC's own.
    pub channels: ChannelSurvey,
}

/// How busy a channel is with other networks, as this PC hears them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Congestion {
    Clear,
    Busy,
    Crowded,
}

/// The 20 MHz channels a transmission covers, first to last, and its edges in MHz.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSpan {
    pub first: u32,
    pub last: u32,
    pub low_mhz: u32,
    pub high_mhz: u32,
}

/// One 20 MHz channel's load from the networks heard on it or overlapping it.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChannelLoad {
    pub channel: u32,
    pub center_mhz: u32,
    /// Signal-weighted sum: a strong network right on the channel counts 1.
    pub score: f64,
    pub congestion: Congestion,
    /// Networks on it or overlapping it, other than this PC's own router's.
    pub networks: u32,
}

/// One band's channels, lowest frequency first.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct BandSurvey {
    pub band: WifiBand,
    pub channels: Vec<ChannelLoad>,
}

/// Where an access point sits on the spectrum (the key is the tracked access point's).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ApChannel {
    pub key: String,
    pub band: WifiBand,
    pub span: ChannelSpan,
    /// This PC's access point, or another network its router broadcasts (guest, the other band).
    pub own_router: bool,
}

/// The same router on another band (it broadcasts this name, or has a near-identical address).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct OtherBand {
    pub band: WifiBand,
    pub ssid: String,
    pub hidden: bool,
}

/// What the scan says about this PC's own channel. Advice only: FixPoint never changes a router.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChannelAdvice {
    pub band: WifiBand,
    /// The primary channel the router uses.
    pub channel: u32,
    pub width_mhz: Option<u32>,
    pub span: ChannelSpan,
    pub score: f64,
    pub congestion: Congestion,
    /// Nearby networks that overlap it.
    pub overlapping: u32,
    /// Clearly quieter choices of the same width, quietest first (at most 2).
    pub quieter: Vec<ChannelSpan>,
    /// Set when the 2.4 GHz channel is busy and the router also broadcasts on 5 or 6 GHz.
    pub other_band: Option<OtherBand>,
}

/// Channel intelligence from the last scan. Only networks this PC can hear count.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ChannelSurvey {
    /// 2.4, 5 and 6 GHz, always all three.
    pub bands: Vec<BandSurvey>,
    /// Access points still heard whose band and channel are known.
    pub placed: Vec<ApChannel>,
    /// `None` when not connected, or this PC's access point isn't in the scan.
    pub own: Option<ChannelAdvice>,
}

/// This PC's own Wi-Fi connection.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WifiLinkState {
    Connected { link: WifiLink },
    Disconnected,
    Problem { problem: WifiProblem },
}

/// What the Traffic tab pings. Echo requests only: no packets are captured or inspected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PingTarget {
    /// This PC's default gateway, usually the Wi-Fi router.
    Gateway,
    /// A host the user can see and change in Settings (internet latency, off by default).
    Host { host: String },
}

/// One echo request's outcome.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum PingResult {
    /// `address`: the IPv4 address that answered; `ms`: the round-trip time.
    Reply { address: String, ms: f64 },
    /// No answer within the time limit.
    Lost { address: String },
    /// This PC has no default route, so there is no gateway to ping.
    NoGateway,
    /// The host isn't an address or a valid name, or the name didn't resolve.
    BadHost { reason: String },
    NotSupported { reason: String },
    Failed { reason: String },
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod parse_tests;
