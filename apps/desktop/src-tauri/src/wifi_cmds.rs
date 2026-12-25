//! Wi-Fi Radar: nearby access points and this PC's own connection. Read-only.
//!
//! Nearby network names and BSSIDs belong to other people: they stay in this process's
//! memory (the tracker keeps the last 20 scans per access point) and are never logged or
//! written to disk. Scans are throttled to one per 15 s whatever the UI asks; the UI scans
//! only while the page is visible and the window focused.

use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use fp_engine::wifi::WifiTracker;
use fp_model::{PingResult, PingTarget, WifiLinkState, WifiView};
use fp_platform::{Pinger, Platform, WifiProbe};
use fp_report::{Aged, WifiInput};
use tauri::{AppHandle, Manager, State};

use crate::cleanup_cmds::lock;
use crate::AppState;

pub struct Wifi {
    platform: Arc<dyn Platform>,
    /// Scans run one at a time; a second request waits, then gets the fresh view.
    scanner: Mutex<Box<dyn WifiProbe>>,
    linker: Mutex<Box<dyn WifiProbe>>,
    tracker: Mutex<WifiTracker>,
    /// One for the gateway and one for the internet host, so neither waits for the other.
    gateway_pinger: Mutex<Pinger>,
    host_pinger: Mutex<Pinger>,
    /// The last reading of this PC's connection and when it was taken, for the report.
    last_link: Mutex<Option<(WifiLinkState, f64)>>,
}

impl Wifi {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self {
            scanner: Mutex::new(platform.wifi_probe()),
            linker: Mutex::new(platform.wifi_probe()),
            tracker: Mutex::new(WifiTracker::new()),
            gateway_pinger: Mutex::new(Pinger::new()),
            host_pinger: Mutex::new(Pinger::new()),
            last_link: Mutex::new(None),
            platform,
        }
    }

    /// What the report's Wi-Fi section is built from: the last readings, never a new one.
    pub fn report_input(&self) -> WifiInput {
        let now = now_ms();
        let age = |t: f64| Duration::from_secs_f64(((now - t) / 1000.0).max(0.0)).as_secs();
        let link = lock(&self.last_link).clone().map(|(value, at)| Aged { value, age_s: age(at) });
        let view = lock(&self.tracker).view(now);
        let view = if view.scans > 0 || view.problem.is_some() {
            let at = view.scanned_ms.unwrap_or(now);
            Some(Aged { value: view, age_s: age(at) })
        } else {
            None
        };
        WifiInput { link, view }
    }
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64() * 1000.0)
}

/// Nearby networks as last scanned, without scanning.
#[tauri::command]
pub fn wifi_view(state: State<'_, AppState>) -> WifiView {
    lock(&state.wifi.tracker).view(now_ms())
}

/// Scan for nearby networks and return the updated view. At most one scan runs per 15 s;
/// asking sooner returns the current view. Takes a few seconds.
#[tauri::command]
pub async fn wifi_scan(app: AppHandle) -> WifiView {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let wifi = &state.wifi;
        let mut probe = lock(&wifi.scanner);
        if !lock(&wifi.tracker).may_scan(now_ms()) {
            return lock(&wifi.tracker).view(now_ms());
        }
        let result = probe.scan();
        drop(probe);
        let now = now_ms();
        let mut tracker = lock(&wifi.tracker);
        match result {
            Ok(scan) => tracker.record(scan, now),
            Err(problem) => tracker.record_problem(problem),
        }
        tracker.view(now)
    })
    .await
    .unwrap_or_else(|_| lock(&app.state::<AppState>().wifi.tracker).view(now_ms()))
}

/// This PC's own Wi-Fi connection, without scanning.
#[tauri::command]
pub async fn wifi_link(app: AppHandle) -> WifiLinkState {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let result = lock(&state.wifi.linker).link();
        let link = match result {
            Ok(Some(link)) => WifiLinkState::Connected { link },
            Ok(None) => WifiLinkState::Disconnected,
            Err(problem) => WifiLinkState::Problem { problem },
        };
        *lock(&state.wifi.last_link) = Some((link.clone(), now_ms()));
        link
    })
    .await
    .unwrap_or(WifiLinkState::Disconnected)
}

/// Open Windows' Location privacy settings, where the user can let apps see nearby Wi-Fi.
/// `false` if it couldn't be opened (the page then says where to find it).
#[tauri::command]
pub async fn wifi_open_location_settings(app: AppHandle) -> bool {
    tauri::async_runtime::spawn_blocking(move || {
        app.state::<AppState>().wifi.platform.wifi_probe().open_location_settings().is_ok()
    })
    .await
    .unwrap_or(false)
}

/// One ICMP echo request for the Traffic tab, to the default gateway or to the host the user
/// set in Settings (internet latency, off by default). Echo requests only: nothing is captured
/// or inspected. Waits up to 2 s for the reply.
#[tauri::command]
pub async fn net_ping(app: AppHandle, target: PingTarget) -> PingResult {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<AppState>();
        let pinger = match target {
            PingTarget::Gateway => &state.wifi.gateway_pinger,
            PingTarget::Host { .. } => &state.wifi.host_pinger,
        };
        let mut pinger = lock(pinger);
        pinger.ping(&target)
    })
    .await
    .unwrap_or_else(|_| PingResult::Failed { reason: "The ping was interrupted".to_owned() })
}
