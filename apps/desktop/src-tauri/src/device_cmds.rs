//! Drivers & Devices (M5): the device list and the feature dependency graphs. Read-only:
//! nothing here can enable, disable or install anything (H2, H6). Driver updates (M7)
//! only add "possibly outdated" or "update available" from the session's search.

use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use fp_engine::graphs;
use fp_model::{Availability, DevicesReport};
use tauri::{AppHandle, Manager};

use crate::AppState;

/// Every present device with its classification, plus one dependency graph per feature.
/// Runs on a blocking thread: the OS device list can take a moment to read.
#[tauri::command]
pub async fn devices_report(app: AppHandle) -> DevicesReport {
    let platform = Arc::clone(&app.state::<AppState>().platform);
    let book = app.state::<AppState>().repairs.host.driver_book();
    let job = tauri::async_runtime::spawn_blocking(move || {
        let facts = graphs::gather(&mut *platform.device_probe());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0);
        let mut report = graphs::report(&facts, now);
        // Update states from this session's driver search (M7), if there was one.
        if let (Availability::Value(devices), Some(search)) = (&mut report.devices, book.search()) {
            fp_drivers::overlay::overlay(devices, &search.candidates);
        }
        report
    });
    match job.await {
        Ok(report) => report,
        Err(e) => DevicesReport {
            devices: Availability::Error(format!("Reading the device list failed: {e}")),
            features: Vec::new(),
            collected_unix_ms: 0.0,
        },
    }
}
