//! The uninstall queue (Cleanup & Unused Apps). Only apps the user ticked and confirmed are
//! uninstalled (H6), one at a time, each with its own official uninstaller in its own
//! window. A restore point comes first when any app installed for all users is selected,
//! and a failure there is reported and asked about (H5). Every app is looked up again
//! afterwards: "Removed" means Windows no longer lists it (H7).

use std::time::Duration;

use fp_model::helper::{HelperEvent, HelperRequest};
use fp_model::{
    exit_code_cancelled, exit_code_restart, exit_code_text, Availability, LeftoverFolder, QueueState, RestoreState, UninstallMessage,
    UninstallOutcome, UninstallSupport,
};
use fp_platform::AppId;

use crate::host::{ActionSink, HostError};
use crate::verify::ActionReport;

/// How long to keep looking for the app to disappear after its uninstaller closed.
const VERIFY_TRIES: u32 = 10;
const VERIFY_EVERY: Duration = Duration::from_secs(1);

/// One app the user confirmed, as the backend resolved it from its own list.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedApp {
    pub id: AppId,
    pub name: String,
    pub publisher: Option<String>,
    pub install_location: Option<String>,
    /// Set for protected apps: they are never uninstalled.
    pub protected: Option<String>,
    pub uninstall: UninstallSupport,
}

impl QueuedApp {
    fn runnable(&self) -> Result<(), String> {
        if let Some(reason) = &self.protected {
            return Err(format!("Protected: {reason}"));
        }
        match &self.uninstall {
            UninstallSupport::Supported { .. } => Ok(()),
            UninstallSupport::Unsupported { reason } => Err(reason.clone()),
        }
    }
}

/// The UI side of the queue.
pub trait UninstallIo {
    fn emit(&mut self, msg: UninstallMessage);
    /// Pauses the queue until the user answers yes or no.
    fn decide(&mut self, question: &str) -> bool;
    /// Stops the queue before the next app (a running uninstaller is never interrupted).
    fn cancel_requested(&self) -> bool;
}

/// What the queue needs from the machine. Tests use a fake.
pub trait UninstallHost {
    /// Runs one allowlisted helper action (restore point or uninstall).
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError>;
    /// Removes a Store app for this user (no administrator permission needed).
    fn remove_store(&self, full_name: &str) -> Result<(), String>;
    /// Whether the app is still installed, read fresh.
    fn installed(&self, id: &AppId) -> Availability<bool>;
    /// Folders the app left behind, listed only.
    fn leftovers(&self, app: &QueuedApp) -> Vec<LeftoverFolder>;
    fn wait(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// How each app ended, with the leftover folders found for removed ones.
pub type QueueResult = Vec<(String, UninstallOutcome, Vec<LeftoverFolder>)>;

/// Captures the uninstaller's exit code from the helper's events.
#[derive(Default)]
struct Exit {
    code: Option<i64>,
}

impl ActionSink for Exit {
    fn step(&mut self, _id: &str) {}
    fn progress(&mut self, _percent: Option<f32>, _text: &str) {}
    fn line(&mut self, _text: &str) {}
    fn health(&mut self, _stage: &str, _healthy: Option<bool>, _text: &str) {}
    fn event(&mut self, ev: &HelperEvent) {
        if let HelperEvent::Exit { code } = ev {
            self.code = Some(*code);
        }
    }
}

const DECLINED: &str = "Administrator permission was declined, so it wasn't uninstalled.";

pub fn run_queue(apps: &[QueuedApp], host: &dyn UninstallHost, io: &mut dyn UninstallIo) -> QueueResult {
    let mut results: QueueResult = Vec::new();
    let mut done = |io: &mut dyn UninstallIo, id: String, outcome: UninstallOutcome, leftovers: Vec<LeftoverFolder>| {
        io.emit(UninstallMessage::Done { id: id.clone(), outcome: outcome.clone(), leftovers: leftovers.clone() });
        io.emit(UninstallMessage::App { id: id.clone(), state: QueueState::Finished });
        results.push((id, outcome, leftovers));
    };

    let runnable: Vec<&QueuedApp> = apps.iter().filter(|a| a.runnable().is_ok()).collect();
    if !restore_first(&runnable, host, io) {
        for a in apps {
            let reason = "Stopped: you chose not to continue without a restore point. Nothing was uninstalled.".to_owned();
            done(io, a.id.encode(), UninstallOutcome::NotRun { reason }, Vec::new());
        }
        io.emit(UninstallMessage::Finished { cancelled: true });
        return results;
    }

    let mut cancelled = false;
    for a in apps {
        let id = a.id.encode();
        if let Err(reason) = a.runnable() {
            done(io, id, UninstallOutcome::NotRun { reason }, Vec::new());
            continue;
        }
        if cancelled || io.cancel_requested() {
            cancelled = true;
            done(io, id, UninstallOutcome::NotRun { reason: "Cancelled before it started.".into() }, Vec::new());
            continue;
        }
        io.emit(UninstallMessage::App { id: id.clone(), state: QueueState::Running });
        let outcome = uninstall_one(a, host, io);
        let leftovers = if matches!(outcome, UninstallOutcome::Removed { .. }) { host.leftovers(a) } else { Vec::new() };
        done(io, id, outcome, leftovers);
    }
    io.emit(UninstallMessage::Finished { cancelled });
    results
}

/// Creates a restore point when an app installed for all users is selected. Returns false
/// when it failed and the user chose not to continue.
fn restore_first(runnable: &[&QueuedApp], host: &dyn UninstallHost, io: &mut dyn UninstallIo) -> bool {
    if !runnable.iter().any(|a| a.id.machine_wide()) {
        io.emit(UninstallMessage::Restore { state: RestoreState::NotNeeded, detail: None });
        return true;
    }
    io.emit(UninstallMessage::Restore { state: RestoreState::Creating, detail: None });
    let req = HelperRequest::CreateRestorePoint { description: "FixPoint: before uninstalling apps".into() };
    let why = match host.run(&req, true, &mut Exit::default()) {
        Ok(rep) if rep.ok => {
            io.emit(UninstallMessage::Restore { state: RestoreState::Created, detail: Some(rep.detail) });
            return true;
        }
        Ok(rep) => rep.detail,
        Err(HostError::Failed(w)) => w,
        Err(HostError::ElevationDenied) => "administrator permission was declined".into(),
    };
    io.emit(UninstallMessage::Restore { state: RestoreState::Failed, detail: Some(why.clone()) });
    let question = format!("A restore point couldn't be created ({why}). Continue uninstalling without one?");
    io.emit(UninstallMessage::Decision { question: question.clone() });
    io.decide(&question)
}

fn uninstall_one(a: &QueuedApp, host: &dyn UninstallHost, io: &mut dyn UninstallIo) -> UninstallOutcome {
    let mut exit = Exit::default();
    let report = match &a.id {
        AppId::Desktop { machine, wow64, key } => {
            let req = HelperRequest::UninstallApp { machine: *machine, wow64: *wow64, key: key.clone() };
            match host.run(&req, *machine, &mut exit) {
                Ok(rep) => rep,
                Err(HostError::ElevationDenied) => return UninstallOutcome::NotRun { reason: DECLINED.into() },
                Err(HostError::Failed(reason)) => return UninstallOutcome::Failed { code: None, reason },
            }
        }
        AppId::Store { full_name } => match host.remove_store(full_name) {
            Ok(()) => ActionReport { ok: true, detail: String::new(), restart: false },
            Err(reason) => return UninstallOutcome::Failed { code: None, reason },
        },
    };

    io.emit(UninstallMessage::App { id: a.id.encode(), state: QueueState::Verifying });
    let mut still = host.installed(&a.id);
    for _ in 1..VERIFY_TRIES {
        if !matches!(still, Availability::Value(true)) {
            break;
        }
        host.wait(VERIFY_EVERY);
        still = host.installed(&a.id);
    }
    judge(&still, exit.code, &report)
}

/// The outcome from the fresh lookup first, then the uninstaller's own report.
fn judge(still: &Availability<bool>, code: Option<i64>, report: &ActionReport) -> UninstallOutcome {
    let restart = report.restart || code.is_some_and(exit_code_restart);
    // Exit codes are 32-bit on Windows; one that isn't is reported as unknown.
    let shown = |c: i64| i32::try_from(c).ok();
    let reason = |c: i64| if report.detail.is_empty() { exit_code_text(c, false) } else { report.detail.clone() };
    match still {
        Availability::Value(false) => UninstallOutcome::Removed { restart },
        Availability::Value(true) => match code {
            Some(c) if exit_code_cancelled(c) => UninstallOutcome::Cancelled,
            _ if restart => UninstallOutcome::RestartNeeded,
            Some(c) if c != 0 => UninstallOutcome::Failed { code: shown(c), reason: reason(c) },
            _ if !report.ok => UninstallOutcome::Failed { code: code.and_then(shown), reason: report.detail.clone() },
            _ => UninstallOutcome::StillInstalled,
        },
        _ => {
            let why = match still {
                Availability::NotSupported { reason } => reason.clone(),
                Availability::Error(e) => e.clone(),
                _ => "Windows didn't let FixPoint check the list of installed apps.".into(),
            };
            match code {
                Some(c) if c != 0 && !exit_code_restart(c) => UninstallOutcome::Failed { code: shown(c), reason: reason(c) },
                _ => UninstallOutcome::Unverified { reason: why },
            }
        }
    }
}

#[cfg(test)]
#[path = "uninstall_tests.rs"]
mod tests;
