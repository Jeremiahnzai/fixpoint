//! Space you could free: drive space, junk-file categories, the Recycle Bin and large files
//! in the user's personal folders. Sizes are measured; "freed" comes from free space before
//! and after (never an estimate). Only Downloads, Desktop, Videos and Documents are scanned,
//! and nothing is removed without the user ticking it and confirming (H6).

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use fp_engine::cleanup::junk_report as build_report;
use fp_model::{Availability, CleanMessage, CleanResult, DriveSpace, JunkKind, JunkReport, LargeScanMessage};
use fp_repair::CleanHost;
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::cleanup_cmds::lock;
use crate::AppState;

/// Files listed by the large-file scan are at least this big.
const LARGE_FILE_BYTES: u64 = 100 * 1024 * 1024;

/// Free and total space on the system drive.
#[tauri::command]
pub async fn cleanup_space(app: AppHandle) -> Availability<DriveSpace> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || handle.state::<AppState>().cleanup.host.space())
        .await
        .unwrap_or_else(|e| Availability::Error(e.to_string()))
}

/// Each junk category's size, measured now, with the Recycle Bin and drive space.
#[tauri::command]
pub async fn junk_report(app: AppHandle) -> JunkReport {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let mut probe = handle.state::<AppState>().platform.cleanup_probe();
        build_report(probe.junk_sizes(), probe.recycle_bin(), probe.drive_space())
    })
    .await
    .unwrap_or_else(|e| {
        let why = format!("Measuring failed: {e}");
        JunkReport { categories: Vec::new(), recycle_bin: Availability::Error(why.clone()), space: Availability::Error(why) }
    })
}

/// Clear the categories the user ticked. Returns `false` if a cleanup is already running.
#[tauri::command]
pub fn clean_junk(app: AppHandle, kinds: Vec<JunkKind>, on_message: Channel<CleanMessage>) -> bool {
    let state = app.state::<AppState>();
    if kinds.is_empty() || state.cleanup.cleaning.swap(true, Ordering::SeqCst) {
        return false;
    }
    let host = Arc::clone(&state.cleanup.host);
    let handle = app.clone();
    std::thread::spawn(move || {
        let _ = fp_repair::clean_junk(&kinds, &*host, &mut |m| {
            let _ = on_message.send(m);
        });
        handle.state::<AppState>().cleanup.cleaning.store(false, Ordering::SeqCst);
    });
    true
}

/// Empty the Recycle Bin, after the user confirmed. The space freed is measured.
#[tauri::command]
pub async fn empty_recycle_bin(app: AppHandle) -> CleanResult {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let before = state.cleanup.host.space();
        let notes = match state.platform.cleanup_probe().empty_recycle_bin() {
            Ok(()) => Vec::new(),
            Err(e) => vec![e],
        };
        CleanResult::measured(before, state.cleanup.host.space(), 0, notes)
    })
    .await
    .unwrap_or_else(|e| {
        let why = || Availability::Error(e.to_string());
        CleanResult::measured(why(), why(), 0, vec!["The Recycle Bin couldn't be emptied.".into()])
    })
}

/// Look for files over 100 MB in Downloads, Desktop, Videos and Documents, in the
/// background. Returns `false` if a scan is already running.
#[tauri::command]
pub fn scan_large_files(app: AppHandle, on_message: Channel<LargeScanMessage>) -> bool {
    let state = app.state::<AppState>();
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut running = lock(&state.cleanup.large_scan);
        if running.is_some() {
            return false;
        }
        *running = Some(Arc::clone(&cancel));
    }
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<AppState>();
        let mut probe = state.platform.cleanup_probe();
        let (roots, one_drive) = (probe.user_folders(), probe.one_drive());
        let scan = fp_platform::files::large_files(&roots, LARGE_FILE_BYTES, one_drive.as_deref(), &cancel, &mut |files, folder| {
            let _ = on_message.send(LargeScanMessage::Progress { files, folder });
        });
        for f in &scan.files {
            state.cleanup.offer(&f.path, false);
        }
        *lock(&state.cleanup.large_scan) = None;
        let _ = on_message.send(LargeScanMessage::Finished {
            files: scan.files,
            scanned: scan.scanned,
            skipped: scan.skipped,
            cancelled: scan.cancelled,
        });
    });
    true
}

#[tauri::command]
pub fn cancel_large_scan(state: State<'_, AppState>) -> bool {
    let running = lock(&state.cleanup.large_scan);
    let Some(cancel) = running.as_ref() else { return false };
    cancel.store(true, Ordering::Relaxed);
    true
}
