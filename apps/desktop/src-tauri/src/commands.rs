use std::sync::{Arc, OnceLock};
use std::time::Instant;

use fp_model::{AppInfo, BuildKind, DeviceInfo, LiveMessage, PrivilegeMode};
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
        // M1 ships no repair path at all, so the honest label is read-only.
        privilege: PrivilegeMode::ReadOnly,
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
    tauri::async_runtime::spawn_blocking(move || platform.device_info())
        .await
        .unwrap_or_else(|e| DeviceInfo::all_error(&format!("Gathering device facts failed: {e}")))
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reports_read_only_and_current_platform() {
        let info = app_info();
        assert_eq!(info.privilege, PrivilegeMode::ReadOnly);
        assert_eq!(info.os, fp_model::Os::current());
        assert!(!info.version.is_empty());
    }

    #[test]
    fn startup_time_is_none_until_recorded() {
        // Tests never call `run()`, so the start time is unset.
        assert_eq!(startup_elapsed_ms(), None);
    }
}
