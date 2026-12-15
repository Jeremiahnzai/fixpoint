//! FixPoint Tauri shell: commands, events, window and capabilities.
//!
//! Heavy work never happens here; it lives in the `fp-*` crates so it can be tested
//! headless. Commands are registered through tauri-specta, which also generates the
//! TypeScript bindings (`apps/desktop/src/lib/bindings.ts`).

mod cleanup_cmds;
mod commands;
mod device_cmds;
mod drivers_cmds;
mod files_cmds;
mod live;
mod repair_cmds;
mod scan_cmds;
mod usage_cmds;
mod wifi_cmds;

use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use fp_engine::{EngineConfig, LiveSampler, ProcessStream, Scanner, UsageTracker};
use fp_platform::Platform;
use tauri::{Manager, RunEvent};
use tauri_specta::{collect_commands, Builder};

/// Where the generated bindings are written, relative to this crate.
pub const BINDINGS_PATH: &str = "../src/lib/bindings.ts";

/// Live views sample at 1 Hz (§6.1).
const LIVE_INTERVAL: Duration = Duration::from_secs(1);
/// The Running table refreshes once a second, like Task Manager's default.
const PROCESS_INTERVAL: Duration = Duration::from_secs(1);
/// Screen time counts whole seconds.
const USAGE_TICK: Duration = Duration::from_secs(1);

pub struct AppState {
    pub platform: Arc<dyn Platform>,
    pub live: LiveSampler,
    pub processes: ProcessStream,
    pub usage: UsageTracker,
    pub scanner: Scanner,
    pub repairs: repair_cmds::Repairs,
    pub cleanup: cleanup_cmds::Cleanup,
    pub wifi: wifi_cmds::Wifi,
    pub minimized: AtomicBool,
}

/// The single source of truth for the IPC surface.
pub fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new()
        .commands(collect_commands![
            commands::app_info,
            commands::startup_elapsed_ms,
            commands::device_info,
            commands::subscribe_live,
            commands::unsubscribe_live,
            commands::subscribe_processes,
            commands::unsubscribe_processes,
            commands::reset_streams,
            commands::end_process,
            commands::app_icon,
            usage_cmds::usage_status,
            usage_cmds::usage_configure,
            usage_cmds::usage_summary,
            usage_cmds::usage_clear,
            scan_cmds::start_scan,
            scan_cmds::cancel_scan,
            scan_cmds::last_scan,
            scan_cmds::report_preview,
            scan_cmds::export_report,
            device_cmds::devices_report,
            drivers_cmds::drivers_status,
            drivers_cmds::drivers_configure,
            drivers_cmds::drivers_search,
            drivers_cmds::drivers_check,
            drivers_cmds::firmware_search,
            repair_cmds::repair_offers,
            repair_cmds::repair_offer,
            repair_cmds::repair_guides,
            repair_cmds::start_repair,
            repair_cmds::answer_repair,
            repair_cmds::cancel_repair,
            repair_cmds::repair_history,
            repair_cmds::logs_status,
            repair_cmds::logs_configure,
            repair_cmds::logs_delete,
            cleanup_cmds::cleanup_apps,
            cleanup_cmds::start_uninstall,
            cleanup_cmds::answer_uninstall,
            cleanup_cmds::cancel_uninstall,
            cleanup_cmds::recycle_paths,
            cleanup_cmds::open_in_folder,
            files_cmds::cleanup_space,
            files_cmds::junk_report,
            files_cmds::clean_junk,
            files_cmds::empty_recycle_bin,
            files_cmds::scan_large_files,
            files_cmds::cancel_large_scan,
            wifi_cmds::wifi_view,
            wifi_cmds::wifi_scan,
            wifi_cmds::wifi_link,
            wifi_cmds::wifi_open_location_settings,
            wifi_cmds::net_ping,
        ])
        // Model types the UI already renders, exported ahead of the commands that use them.
        .typ::<fp_model::Finding>()
        .typ::<fp_model::Grade>()
        .typ::<fp_model::DeviceState>()
        .typ::<fp_model::Capability>()
        .typ::<fp_model::Availability<f64>>()
}

/// Write `bindings.ts`. Used by the `export_bindings` test and by debug runs.
pub fn export_bindings(path: &std::path::Path) {
    specta_builder()
        .export(
            specta_typescript::Typescript::default()
                .header("// @ts-nocheck\n/* eslint-disable */"),
            path,
        )
        .expect("failed to export TypeScript bindings");
}

/// `fixpoint --snapshot`: print device facts, one live sample and the process list as JSON.
/// Read-only; used to compare FixPoint's readings with Task Manager (M2 DoD).
pub fn snapshot_json() -> String {
    let platform = fp_platform::native();
    let mut sampler = platform.sampler();
    let mut lister = platform.process_lister();
    sampler.prime();
    lister.prime();
    std::thread::sleep(LIVE_INTERVAL);
    let sample = sampler.sample();
    let mut processes = lister.list().unwrap_or_default();
    processes.sort_by_key(|p| std::cmp::Reverse(p.cpu_tenths));
    let info = platform.device_info();
    let doc = serde_json::json!({ "deviceInfo": info, "sample": sample, "processes": processes });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|e| format!("{{\"error\":\"{e}\"}}"))
}

pub fn run() {
    commands::PROCESS_START.get_or_init(std::time::Instant::now);
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(BINDINGS_PATH));

    let platform = fp_platform::native();
    let state = AppState {
        live: fp_engine::live_sampler(platform.sampler(), LIVE_INTERVAL),
        processes: fp_engine::process_stream(platform.process_lister(), PROCESS_INTERVAL),
        // Folder set in `setup`, once Tauri has resolved it. Nothing is written unless
        // the user turns on both tracking and "keep daily summaries".
        usage: UsageTracker::new(platform.foreground_probe(), None, fp_platform::local_today, USAGE_TICK),
        scanner: Scanner::new(Arc::clone(&platform), EngineConfig::embedded()),
        repairs: repair_cmds::Repairs::new(Arc::clone(&platform)),
        cleanup: cleanup_cmds::Cleanup::new(Arc::clone(&platform)),
        wifi: wifi_cmds::Wifi::new(Arc::clone(&platform)),
        platform,
        minimized: AtomicBool::new(false),
    };

    tauri::Builder::default()
        .manage(state)
        .invoke_handler(builder.invoke_handler())
        .on_window_event(live::on_window_event)
        .setup(|app| {
            if let Ok(dir) = app.path().app_local_data_dir() {
                app.state::<AppState>().usage.set_dir(dir.join("usage"));
                // Repair logs are only written if the user turns them on (Settings → Logs).
                app.state::<AppState>().repairs.session.set_dir(dir.join("logs"));
            }
            Ok(())
        })
        .build(tauri::generate_context!())
        .expect("error while building FixPoint")
        .run(|app, event| {
            if let RunEvent::Exit = event {
                app.state::<AppState>().usage.flush();
            }
        });
}

#[cfg(test)]
mod tests {
    /// Regenerates the bindings; CI fails if the committed file is out of date.
    #[test]
    fn export_bindings() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(super::BINDINGS_PATH);
        super::export_bindings(&path);
        let text = std::fs::read_to_string(&path).expect("bindings were written");
        for command in [
            "appInfo",
            "deviceInfo",
            "subscribeLive",
            "unsubscribeLive",
            "subscribeProcesses",
            "endProcess",
            "appIcon",
            "usageConfigure",
            "usageSummary",
            "usageClear",
            "startScan",
            "cancelScan",
            "lastScan",
            "reportPreview",
            "exportReport",
            "devicesReport",
            "driversStatus",
            "driversConfigure",
            "driversSearch",
            "driversCheck",
            "repairOffers",
            "repairOffer",
            "repairGuides",
            "startRepair",
            "answerRepair",
            "cancelRepair",
            "repairHistory",
            "logsStatus",
            "logsConfigure",
            "logsDelete",
            "cleanupApps",
            "startUninstall",
            "answerUninstall",
            "cancelUninstall",
            "recyclePaths",
            "openInFolder",
            "cleanupSpace",
            "junkReport",
            "cleanJunk",
            "emptyRecycleBin",
            "scanLargeFiles",
            "cancelLargeScan",
            "wifiView",
            "wifiScan",
            "wifiLink",
            "wifiOpenLocationSettings",
        ] {
            assert!(text.contains(command), "{command} must be exported");
        }
    }
}
