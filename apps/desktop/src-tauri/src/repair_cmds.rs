//! Repair Centre (M6). Repairs run in `fp-repair` on their own thread and stream their
//! steps over a channel. The app itself never runs elevated: privileged steps go through
//! `fp-helper` and the OS prompt (§6.3, H2). History lives in memory only (H1); log files
//! are written only if the user turns them on in Settings.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex, MutexGuard};

use fp_model::{LogConfig, LogStatus, RepairGuide, RepairMessage, RepairOffer, RepairPlanId, RepairResult};
use fp_platform::Platform;
use fp_repair::{Consent, Launcher, Request, RunIo, Session, SystemHost};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};

use crate::AppState;

struct Active {
    cancel: Arc<AtomicBool>,
    answers: Sender<bool>,
}

pub struct Repairs {
    pub host: Arc<SystemHost>,
    pub session: Session,
    active: Mutex<Option<Active>>,
}

impl Repairs {
    pub fn new(platform: Arc<dyn Platform>) -> Self {
        Self {
            host: Arc::new(SystemHost::new(platform, Box::new(Launcher::beside_app()))),
            session: Session::default(),
            active: Mutex::new(None),
        }
    }

    fn active(&self) -> MutexGuard<'_, Option<Active>> {
        self.active.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

struct ChannelIo {
    app: AppHandle,
    channel: Channel<RepairMessage>,
    cancel: Arc<AtomicBool>,
    answers: Receiver<bool>,
}

impl RunIo for ChannelIo {
    fn emit(&mut self, msg: RepairMessage) {
        // Record before the UI hears "finished", so History is current when it asks.
        if let RepairMessage::Finished { result } = &msg {
            self.app.state::<AppState>().repairs.session.record(result);
        }
        let _ = self.channel.send(msg);
    }

    fn decide(&mut self, _question: &str) -> bool {
        // Cancelling answers "no" (see `cancel_repair`); a closed channel does too.
        self.answers.recv().unwrap_or(false)
    }

    fn cancel_requested(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }
}

/// Repairs for the last scan's findings first, then the others FixPoint can run. Runs on a
/// blocking thread: it reads services, devices and startup entries.
#[tauri::command]
pub async fn repair_offers(app: AppHandle) -> Vec<RepairOffer> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let findings = state.scanner.last_report().map(|r| r.findings.clone()).unwrap_or_default();
        fp_repair::offers(&*state.repairs.host, &findings, state.repairs.session.admin_declined())
    })
    .await
    .unwrap_or_default()
}

/// The offer for one plan, e.g. the undo of a finished repair. `None` if it's refused.
#[tauri::command]
pub async fn repair_offer(app: AppHandle, plan_id: String) -> Option<RepairOffer> {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<AppState>();
        let reason = "Undoes an earlier repair from this session.";
        fp_repair::offer_for(&*state.repairs.host, &plan_id, reason, state.repairs.session.admin_declined())
    })
    .await
    .ok()
    .flatten()
}

/// Step-by-step guides for what FixPoint won't do itself.
#[tauri::command]
pub fn repair_guides() -> Vec<RepairGuide> {
    fp_repair::guides()
}

/// Start a repair the user confirmed in the ConfirmSheet. `consented` is the user's
/// explicit "yes"; without it the run ends at the policy check. Returns `false` if another
/// repair is already running.
#[tauri::command]
pub fn start_repair(app: AppHandle, plan_id: String, consented: bool, on_message: Channel<RepairMessage>) -> bool {
    let state = app.state::<AppState>();
    let mut active = state.repairs.active();
    if active.is_some() {
        return false;
    }
    let (tx, rx) = mpsc::channel();
    let cancel = Arc::new(AtomicBool::new(false));
    *active = Some(Active { cancel: Arc::clone(&cancel), answers: tx });
    drop(active);
    let host = Arc::clone(&state.repairs.host);
    let handle = app.clone();
    std::thread::spawn(move || {
        let consent = consented.then(|| Consent { plan: RepairPlanId(plan_id.clone()) });
        let mut io = ChannelIo { app: handle.clone(), channel: on_message, cancel, answers: rx };
        let _ = fp_repair::run(&Request { plan_id, consent }, &*host, &mut io);
        *handle.state::<AppState>().repairs.active() = None;
    });
    true
}

/// The user's answer to a `decision` message.
#[tauri::command]
pub fn answer_repair(state: State<'_, AppState>, yes: bool) -> bool {
    state.repairs.active().as_ref().is_some_and(|a| a.answers.send(yes).is_ok())
}

/// Ask the running repair to stop. It stops at the next point where that's safe (§6.4).
#[tauri::command]
pub fn cancel_repair(state: State<'_, AppState>) -> bool {
    let active = state.repairs.active();
    let Some(a) = active.as_ref() else { return false };
    a.cancel.store(true, Ordering::Relaxed);
    let _ = a.answers.send(false);
    true
}

/// This session's finished repairs, newest first.
#[tauri::command]
pub fn repair_history(state: State<'_, AppState>) -> Vec<RepairResult> {
    state.repairs.session.history()
}

#[tauri::command]
pub fn logs_status(state: State<'_, AppState>) -> LogStatus {
    state.repairs.session.status()
}

/// Apply the user's log settings; prunes old files right away.
#[tauri::command]
pub async fn logs_configure(app: AppHandle, config: LogConfig) -> LogStatus {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || handle.state::<AppState>().repairs.session.configure(config))
        .await
        .unwrap_or_else(|_| app.state::<AppState>().repairs.session.status())
}

/// Delete every repair log file.
#[tauri::command]
pub async fn logs_delete(app: AppHandle) -> LogStatus {
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || handle.state::<AppState>().repairs.session.delete_logs())
        .await
        .unwrap_or_else(|_| app.state::<AppState>().repairs.session.status())
}
