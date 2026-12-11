//! Screen-time commands (opt-in, H9). Settings live in the UI and are pushed here on start
//! and whenever they change; nothing is recorded until the user turns tracking on.

use fp_model::{UsageConfig, UsageRange, UsageStatus, UsageSummary};
use tauri::{AppHandle, Manager, State};

use crate::AppState;

#[tauri::command]
pub fn usage_status(state: State<'_, AppState>) -> UsageStatus {
    state.usage.status()
}

/// Apply the user's screen-time settings. May read or prune daily files: blocking thread.
#[tauri::command]
pub async fn usage_configure(app: AppHandle, config: UsageConfig) -> UsageStatus {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || handle.state::<AppState>().usage.configure(config))
        .await
        .unwrap_or_else(|_| app.state::<AppState>().usage.status())
}

#[tauri::command]
pub fn usage_summary(state: State<'_, AppState>, range: UsageRange) -> UsageSummary {
    state.usage.summary(range)
}

/// Delete all recorded screen time, in memory and on disk.
#[tauri::command]
pub async fn usage_clear(app: AppHandle) {
    let _ = tauri::async_runtime::spawn_blocking(move || app.state::<AppState>().usage.clear()).await;
}
