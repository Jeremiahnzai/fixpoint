use std::sync::{Arc, OnceLock};
use std::time::Instant;

use fp_model::{AppInfo, BuildKind, DeviceInfo, EndOutcome, LiveMessage, PrivilegeMode, ProcessMessage};
use fp_platform::{Native, SystemIdentity};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::live::ChannelSink;
use crate::AppState;

/// Set as the first thing in `run()`, used to measure cold start (§8 budget: ≤ 1.5 s).
pub static PROCESS_START: OnceLock<Instant> = OnceLock::new();

/// Static facts about this build and the machine. Cheap; no sampling.
#[tauri::command]
pub fn app_info() -> AppInfo {
    let platform = Native;
    AppInfo {
        name: "FixPoint".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        os: platform.os(),
        arch: platform.arch().into(),
        // Never elevated (H2). Since M3 it can end the user's own apps after confirmation,
        // with the user's rights only.
        privilege: PrivilegeMode::StandardUser,
        build: if cfg!(debug_assertions) {
            BuildKind::Debug
        } else {
            BuildKind::Release
        },
    }
}

/// Milliseconds since process start. The UI calls this right after its first paint.
/// `None` if the start time was never recorded, never a made-up `0` (H8).
#[tauri::command]
pub fn startup_elapsed_ms() -> Option<u32> {
    let ms = PROCESS_START
        .get()
        .map(|t| u32::try_from(t.elapsed().as_millis()).unwrap_or(u32::MAX));
    // Measurement hook for scripts/measure.ps1. Does nothing unless the variable is set,
    // so normal runs persist nothing (H1).
    if let (Some(ms), Some(path)) = (ms, std::env::var_os("FIXPOINT_STARTUP_LOG")) {
        let _ = std::fs::write(path, ms.to_string());
    }
    ms
}

/// Device, OS, CPU, battery-health and network-adapter facts. Runs off the main thread
/// because WMI queries can take a few hundred milliseconds.
#[tauri::command]
pub async fn device_info(app: AppHandle) -> DeviceInfo {
    let platform = Arc::clone(&app.state::<AppState>().platform);
    match tauri::async_runtime::spawn_blocking(move || platform.device_info()).await {
        Ok(info) => {
            // Scans reuse these facts instead of waiting on WMI again.
            app.state::<AppState>().scanner.remember_device(info.clone());
            info
        }
        Err(e) => DeviceInfo::all_error(&format!("Gathering device facts failed: {e}")),
    }
}

/// Start receiving live samples: first the recent history, then one sample per second.
/// Returns a subscription id for `unsubscribe_live`.
#[tauri::command]
pub fn subscribe_live(state: State<'_, AppState>, on_message: Channel<LiveMessage>) -> u32 {
    state.live.subscribe(Box::new(ChannelSink(on_message)))
}

/// Stop a subscription. With no subscribers left the sampler thread exits.
#[tauri::command]
pub fn unsubscribe_live(state: State<'_, AppState>, id: u32) {
    state.live.unsubscribe(id);
}

/// Start receiving the process list: a snapshot, then changes once per second.
#[tauri::command]
pub fn subscribe_processes(state: State<'_, AppState>, on_message: Channel<ProcessMessage>) -> u32 {
    state.processes.subscribe(Box::new(ChannelSink(on_message)))
}

#[tauri::command]
pub fn unsubscribe_processes(state: State<'_, AppState>, id: u32) {
    state.processes.unsubscribe(id);
}

/// Drop every stream subscription and cancel a running scan. The page calls this once at
/// startup, before subscribing: a reloaded page's old channels can't receive, but sends to
/// them still succeed.
#[tauri::command]
pub fn reset_streams(state: State<'_, AppState>) {
    state.live.unsubscribe_all();
    state.processes.unsubscribe_all();
    state.scanner.cancel();
}

/// End a process the user confirmed in the UI. The backend re-checks everything: the pid
/// must still be the process that started at `started_unix_s`, and it must be one FixPoint
/// allows ending (never system processes or FixPoint itself). Then it checks the result.
#[tauri::command]
pub async fn end_process(app: AppHandle, pid: u32, started_unix_s: Option<u32>) -> EndOutcome {
    let platform = Arc::clone(&app.state::<AppState>().platform);
    tauri::async_runtime::spawn_blocking(move || platform.end_process(pid, started_unix_s))
        .await
        .unwrap_or_else(|e| EndOutcome::Refused { reason: format!("Couldn't check the process: {e}") })
}

/// An executable's icon as a PNG data URL, or `None`. Asked for only for visible rows.
#[tauri::command]
pub async fn app_icon(app: AppHandle, exe_path: String) -> Option<String> {
    let platform = Arc::clone(&app.state::<AppState>().platform);
    tauri::async_runtime::spawn_blocking(move || platform.app_icon(&exe_path)).await.ok().flatten()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_standard_user_and_current_platform() {
        let info = app_info();
        assert_eq!(info.privilege, PrivilegeMode::StandardUser);
        assert_eq!(info.os, fp_model::Os::current());
        assert!(!info.version.is_empty());
    }

    #[test]
    fn startup_time_is_none_until_recorded() {
        // Tests never call `run()`, so the start time is unset.
        assert_eq!(startup_elapsed_ms(), None);
    }
}
