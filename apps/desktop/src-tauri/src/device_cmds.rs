//! Drivers & Devices (M5): the device list and the feature dependency graphs. Read-only:
//! nothing here can enable, disable or install anything (H2, H6).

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
    let job = tauri::async_runtime::spawn_blocking(move || {
        let facts = graphs::gather(&mut *platform.device_probe());
        let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0);
        graphs::report(&facts, now)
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
