//! Scans and report export. The scan runs in `fp-engine` on its own thread; reports are
//! rendered by `fp-report` from the last scan, which lives in memory only (H1).

use fp_engine::ScanPlan;
use fp_model::{ExportOutcome, MetricsSample, Redaction, ReportFormat, ScanKind, ScanMessage, ScanReport};
use fp_report::{ReportInput, Secrets};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::live::ChannelSink;
use crate::AppState;

/// Start a Quick or Full scan. Messages stream over `on_message`: stages, progress (2 a
/// second at most), each finding as soon as it's found, then the report. Returns `false`
/// if a scan is already running.
#[tauri::command]
pub fn start_scan(state: State<'_, AppState>, kind: ScanKind, on_message: Channel<ScanMessage>) -> bool {
    // Recent live readings, so the rules can judge a full minute, not just the scan.
    let history: Vec<MetricsSample> = state.live.with_memory(|ring| ring.iter().cloned().collect());
    state.scanner.start(ScanPlan::for_kind(kind), history, Box::new(ChannelSink(on_message)))
}

/// Cancel the running scan. Returns whether one was running.
#[tauri::command]
pub fn cancel_scan(state: State<'_, AppState>) -> bool {
    state.scanner.cancel()
}

/// The last finished scan of this session, if any.
#[tauri::command]
pub fn last_scan(state: State<'_, AppState>) -> Option<ScanReport> {
    state.scanner.last_report().map(|r| (*r).clone())
}

fn user_name() -> Option<String> {
    std::env::var(if cfg!(windows) { "USERNAME" } else { "USER" }).ok()
}

fn render(state: &AppState, report: &ScanReport, format: ReportFormat, redaction: Redaction, generated_at: &str) -> String {
    let input = ReportInput {
        report,
        app_version: env!("CARGO_PKG_VERSION"),
        generated_at,
        secrets: Secrets { host_name: report.device.host_name.value().cloned(), user_name: user_name() },
        // Wi-Fi Radar's last readings (memory only); nothing new is read for a report.
        wifi: state.wifi.report_input(),
    };
    fp_report::render(&input, format, redaction)
}

/// The report as it would be exported, or `None` before the first scan finishes.
/// `generated_at` is the local date and time, formatted by the UI.
#[tauri::command]
pub fn report_preview(
    state: State<'_, AppState>,
    format: ReportFormat,
    redaction: Redaction,
    generated_at: String,
) -> Option<String> {
    state.scanner.last_report().map(|r| render(&state, &r, format, redaction, &generated_at))
}

/// Ask where to save, then write the report there. Nothing is written without the dialog.
#[tauri::command]
pub async fn export_report(
    app: AppHandle,
    format: ReportFormat,
    redaction: Redaction,
    generated_at: String,
) -> ExportOutcome {
    let content = {
        let state = app.state::<AppState>();
        let Some(report) = state.scanner.last_report() else {
            return ExportOutcome::NoReport;
        };
        render(&state, &report, format, redaction, &generated_at)
    };
    tauri::async_runtime::spawn_blocking(move || save(&app, format, &content))
        .await
        .unwrap_or_else(|e| ExportOutcome::Failed { reason: format!("The save dialog failed: {e}") })
}

fn dialog(format: ReportFormat) -> rfd::FileDialog {
    let label = match format {
        ReportFormat::Html => "Web page",
        ReportFormat::Markdown => "Markdown",
        ReportFormat::Text => "Text",
    };
    rfd::FileDialog::new()
        .set_title("Save FixPoint report")
        .set_file_name(fp_report::file_name(format))
        .add_filter(label, &[format.extension()])
}

/// Windows dialogs can open from any thread.
#[cfg(windows)]
fn pick(_app: &AppHandle, format: ReportFormat) -> Option<std::path::PathBuf> {
    dialog(format).save_file()
}

/// GTK and AppKit dialogs must open on the UI thread; this thread waits for the answer.
#[cfg(not(windows))]
fn pick(app: &AppHandle, format: ReportFormat) -> Option<std::path::PathBuf> {
    let (tx, rx) = std::sync::mpsc::channel();
    app.run_on_main_thread(move || {
        let _ = tx.send(dialog(format).save_file());
    })
    .ok()?;
    rx.recv().ok().flatten()
}

fn save(app: &AppHandle, format: ReportFormat, content: &str) -> ExportOutcome {
    let Some(path) = pick(app, format) else {
        return ExportOutcome::Cancelled;
    };
    match std::fs::write(&path, content) {
        Ok(()) => ExportOutcome::Saved { path: path.display().to_string() },
        Err(e) => ExportOutcome::Failed { reason: format!("Couldn't write the file: {e}") },
    }
}
