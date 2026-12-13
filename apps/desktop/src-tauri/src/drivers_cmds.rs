//! Driver updates (M7, §6.6, H4). Lookups are off until the user allows them in Settings →
//! Network, and the backend refuses a search while they're off. Download & check runs in
//! the elevated helper and installs nothing; installing is a repair in the Repair Centre,
//! with a restore point first.

use std::sync::atomic::{AtomicBool, Ordering};

use fp_model::{DriverMessage, DriverStatus, FirmwareOutcome, SearchOutcome};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::AppState;

/// One download-and-check at a time.
static CHECKING: AtomicBool = AtomicBool::new(false);

#[tauri::command]
pub fn drivers_status(state: State<'_, AppState>) -> DriverStatus {
    state.repairs.host.driver_status()
}

/// Applies Settings → Network → "Allow driver lookups".
#[tauri::command]
pub fn drivers_configure(state: State<'_, AppState>, allowed: bool) -> DriverStatus {
    state.repairs.host.set_driver_lookups(allowed);
    state.repairs.host.driver_status()
}

/// Asks Windows Update which driver updates it has for this PC's devices and runs the
/// listing checks. Read-only; takes up to a minute.
#[tauri::command]
pub async fn drivers_search(app: AppHandle) -> SearchOutcome {
    let handle = app.clone();
    let job = tauri::async_runtime::spawn_blocking(move || handle.state::<AppState>().repairs.host.driver_search());
    match job.await {
        Ok(Ok(search)) => SearchOutcome::Done { search },
        Ok(Err(reason)) => SearchOutcome::Failed { reason },
        Err(e) => SearchOutcome::Failed { reason: format!("The search stopped unexpectedly: {e}") },
    }
}

/// Asks fwupd (Linux) which firmware updates it already knows of. Read-only: nothing is
/// refreshed, downloaded or installed. Refused while driver lookups are off.
#[tauri::command]
pub async fn firmware_search(app: AppHandle) -> FirmwareOutcome {
    let handle = app.clone();
    let job = tauri::async_runtime::spawn_blocking(move || handle.state::<AppState>().repairs.host.firmware_search());
    match job.await {
        Ok(Ok(search)) => FirmwareOutcome::Done { search },
        Ok(Err(reason)) => FirmwareOutcome::Failed { reason },
        Err(e) => FirmwareOutcome::Failed { reason: format!("The search stopped unexpectedly: {e}") },
    }
}

/// Downloads one candidate and runs every trust check on it, streaming progress. Returns
/// `false` if another check is already running.
#[tauri::command]
pub fn drivers_check(app: AppHandle, key: String, on_message: Channel<DriverMessage>) -> bool {
    if CHECKING.swap(true, Ordering::AcqRel) {
        return false;
    }
    std::thread::spawn(move || {
        let host = std::sync::Arc::clone(&app.state::<AppState>().repairs.host);
        let mut emit = |m: DriverMessage| {
            let _ = on_message.send(m);
        };
        let end = match host.driver_check(&key, &mut emit) {
            Ok((candidate, summary)) => DriverMessage::Finished { candidate: Box::new(candidate), summary },
            Err(reason) => DriverMessage::Failed { reason },
        };
        let _ = on_message.send(end);
        CHECKING.store(false, Ordering::Release);
    });
    true
}
