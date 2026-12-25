//! Tracks Wi-Fi access points across scans, in memory only: when each appeared and was last
//! heard, whether it's gone, its signal trend, and a stable angle for the radar. Access points
//! that share a name are grouped into one network.

pub mod channels;

use std::collections::{HashMap, HashSet, VecDeque};

use fp_model::{AccessPoint, SignalTrend, TrackedAp, WifiNetwork, WifiProblem, WifiScan, WifiView};

/// Scans of history kept per access point.
pub const HISTORY: usize = 20;
/// Never scan more often than this: Windows throttles scans, and scanning briefly costs the
/// connection itself some latency.
pub const MIN_SCAN_GAP_MS: f64 = 15_000.0;
/// "New" tag lifetime.
const NEW_FOR_MS: f64 = 10_000.0;
/// Missing from this many scans in a row = gone (shown as a ghost).
const GONE_AFTER: u32 = 2;
/// A gone access point is forgotten this long after it was last heard.
const FORGET_AFTER_MS: f64 = 5.0 * 60_000.0;
/// Smoothing for the trend, and the change that counts as a trend rather than noise.
const EWMA_ALPHA: f64 = 0.5;
const TREND_SPAN: usize = 5;
const DEAD_BAND_DB: f64 = 3.0;

struct Track {
    ap: AccessPoint,
    history: VecDeque<Option<f64>>,
    first_seen_ms: f64,
    last_seen_ms: f64,
    misses: u32,
    /// Heard in the very first scan: everything is new then, so nothing is tagged.
    from_first_scan: bool,
}

#[derive(Default)]
pub struct WifiTracker {
    tracks: HashMap<String, Track>,
    scans: u32,
    adapter: Option<String>,
    problem: Option<WifiProblem>,
    names_hidden: bool,
    note: Option<String>,
    scanned_ms: Option<f64>,
}

/// The BSSID, or a stand-in when the OS hides it (name, band and channel).
pub fn key_of(ap: &AccessPoint) -> String {
    ap.bssid.clone().unwrap_or_else(|| format!("{}|{:?}|{}", ap.ssid, ap.band, ap.channel.unwrap_or(0)))
}

/// 0–360° from an FNV-1a hash of the key: the same access point always sits at the same angle.
pub fn angle_for(key: &str) -> f64 {
    let mut h: u32 = 0x811c_9dc5;
    for b in key.bytes() {
        h ^= u32::from(b);
        h = h.wrapping_mul(0x0100_0193);
    }
    f64::from(h % 3600) / 10.0
}

/// Change of the smoothed (EWMA) signal over the last few scans: ±3 dB or less is steady.
pub fn trend(history: &VecDeque<Option<f64>>) -> SignalTrend {
    let values: Vec<f64> = history.iter().flatten().copied().collect();
    if values.len() < 3 {
        return SignalTrend::Unknown;
    }
    let mut smoothed = Vec::with_capacity(values.len());
    let mut e = values[0];
    for v in &values {
        e = EWMA_ALPHA * v + (1.0 - EWMA_ALPHA) * e;
        smoothed.push(e);
    }
    let last = smoothed.len() - 1;
    let change = smoothed[last] - smoothed[last - TREND_SPAN.min(last)];
    if change > DEAD_BAND_DB {
        SignalTrend::Improving
    } else if change < -DEAD_BAND_DB {
        SignalTrend::Weakening
    } else {
        SignalTrend::Steady
    }
}

impl WifiTracker {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a new scan may run now (at most one per [`MIN_SCAN_GAP_MS`]).
    pub fn may_scan(&self, now_ms: f64) -> bool {
        self.scanned_ms.is_none_or(|t| now_ms - t >= MIN_SCAN_GAP_MS || now_ms < t)
    }

    pub fn record(&mut self, scan: WifiScan, now_ms: f64) {
        self.scans += 1;
        let first = self.scans == 1;
        let mut seen = HashSet::new();
        let mut aps = scan.access_points;
        aps.sort_by(|a, b| b.signal.level().partial_cmp(&a.signal.level()).unwrap_or(std::cmp::Ordering::Equal));
        // Without BSSIDs (macOS), access points on one channel share a stand-in key: number
        // them by strength so they stay apart.
        let mut stand_ins: HashMap<String, u32> = HashMap::new();
        for ap in aps {
            let mut key = key_of(&ap);
            if ap.bssid.is_none() {
                let n = stand_ins.entry(key.clone()).or_insert(0);
                *n += 1;
                if *n > 1 {
                    key = format!("{key}#{n}");
                }
            }
            let level = ap.signal.level();
            if !seen.insert(key.clone()) {
                // The same BSSID twice in one scan: keep the stronger reading.
                if let Some(t) = self.tracks.get_mut(&key) {
                    if level > t.ap.signal.level() {
                        t.ap = ap;
                        if let Some(last) = t.history.back_mut() {
                            *last = Some(level);
                        }
                    }
                }
                continue;
            }
            match self.tracks.get_mut(&key) {
                Some(t) => {
                    t.ap = ap;
                    t.history.push_back(Some(level));
                    t.last_seen_ms = now_ms;
                    t.misses = 0;
                }
                None => {
                    let track = Track {
                        ap,
                        history: VecDeque::from([Some(level)]),
                        first_seen_ms: now_ms,
                        last_seen_ms: now_ms,
                        misses: 0,
                        from_first_scan: first,
                    };
                    self.tracks.insert(key, track);
                }
            }
        }
        for (key, t) in &mut self.tracks {
            if !seen.contains(key) {
                t.misses += 1;
                t.history.push_back(None);
                t.ap.connected = false;
            }
            while t.history.len() > HISTORY {
                t.history.pop_front();
            }
        }
        self.tracks.retain(|_, t| t.misses < GONE_AFTER || now_ms - t.last_seen_ms <= FORGET_AFTER_MS);
        self.adapter = Some(scan.adapter);
        self.problem = None;
        self.names_hidden = scan.names_hidden;
        self.note = scan.note;
        self.scanned_ms = Some(now_ms);
    }

    /// A scan that couldn't list networks. Old results are dropped rather than shown as current.
    pub fn record_problem(&mut self, problem: WifiProblem) {
        self.tracks.clear();
        self.problem = Some(problem);
        self.note = None;
        self.names_hidden = false;
    }

    pub fn view(&self, now_ms: f64) -> WifiView {
        let mut groups: Vec<WifiNetwork> = Vec::new();
        let mut by_name: HashMap<String, usize> = HashMap::new();
        for (key, t) in &self.tracks {
            let tracked = TrackedAp {
                key: key.clone(),
                ap: t.ap.clone(),
                angle: angle_for(key),
                first_seen_ms: t.first_seen_ms,
                last_seen_ms: t.last_seen_ms,
                is_new: !t.from_first_scan && now_ms - t.first_seen_ms < NEW_FOR_MS,
                gone: t.misses >= GONE_AFTER,
                trend: trend(&t.history),
                history: t.history.iter().copied().collect(),
            };
            let shared = !t.ap.hidden && !t.ap.ssid.is_empty();
            let existing = if shared { by_name.get(&t.ap.ssid).copied() } else { None };
            match existing {
                Some(i) => groups[i].aps.push(tracked),
                None => {
                    if shared {
                        by_name.insert(t.ap.ssid.clone(), groups.len());
                    }
                    let net_key = if shared { format!("ssid:{}", t.ap.ssid) } else { format!("ap:{key}") };
                    groups.push(WifiNetwork { key: net_key, ssid: t.ap.ssid.clone(), hidden: t.ap.hidden, aps: vec![tracked] });
                }
            }
        }
        let rank = |a: &TrackedAp| (a.gone, -a.ap.signal.level());
        for g in &mut groups {
            g.aps.sort_by(|a, b| rank(a).partial_cmp(&rank(b)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.key.cmp(&b.key)));
        }
        let best = |g: &WifiNetwork| g.aps.first().map_or((true, 0.0), rank);
        groups.sort_by(|a, b| best(a).partial_cmp(&best(b)).unwrap_or(std::cmp::Ordering::Equal).then_with(|| a.key.cmp(&b.key)));
        let channels = channels::survey(&groups);
        WifiView {
            adapter: self.adapter.clone(),
            networks: groups,
            problem: self.problem.clone(),
            names_hidden: self.names_hidden,
            note: self.note.clone(),
            scanned_ms: self.scanned_ms,
            next_scan_ms: self.scanned_ms.map(|t| t + MIN_SCAN_GAP_MS),
            scans: self.scans,
            channels,
        }
    }
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
