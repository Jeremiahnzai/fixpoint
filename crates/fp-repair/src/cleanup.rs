//! Clearing junk files and recycling leftover folders (Cleanup & Unused Apps). Only what the
//! user ticked is touched (H6). Space freed is measured before and after, never estimated,
//! and a recycled folder counts only once it is really gone (H7).

use std::path::{Path, PathBuf};

use fp_model::helper::HelperRequest;
use fp_model::{Availability, CleanMessage, CleanResult, CleanState, DriveSpace, JunkKind, RecycleOutcome, RecycleResult};
use fp_platform::TempClean;

use crate::host::{ActionSink, HostError};
use crate::verify::ActionReport;

/// What cleaning needs from the machine. Tests use a fake.
pub trait CleanHost {
    fn space(&self) -> Availability<DriveSpace>;
    fn clean_user_temp(&self) -> Result<TempClean, String>;
    /// Moves one path the user can change to the Recycle Bin.
    fn recycle(&self, path: &Path) -> RecycleOutcome;
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError>;
}

/// Ignores the helper's progress; the categories report their own state.
struct Quiet;

impl ActionSink for Quiet {
    fn step(&mut self, _id: &str) {}
    fn progress(&mut self, _percent: Option<f32>, _text: &str) {}
    fn line(&mut self, _text: &str) {}
    fn health(&mut self, _stage: &str, _healthy: Option<bool>, _text: &str) {}
}

/// Clears the ticked categories: the user's temp folder in-app, the rest with Windows' own
/// Disk Cleanup through the helper (one administrator prompt for all of them).
pub fn clean_junk(kinds: &[JunkKind], host: &dyn CleanHost, emit: &mut dyn FnMut(CleanMessage)) -> CleanResult {
    let mut kinds = kinds.to_vec();
    kinds.sort();
    kinds.dedup();
    let before = host.space();
    for k in &kinds {
        emit(CleanMessage::Category { category: *k, state: CleanState::Waiting, detail: None });
    }
    let (mut skipped, mut notes) = (0u32, Vec::new());

    if kinds.contains(&JunkKind::UserTemp) {
        emit(CleanMessage::Category { category: JunkKind::UserTemp, state: CleanState::Running, detail: None });
        let (state, detail) = match host.clean_user_temp() {
            Ok(t) => {
                skipped = t.skipped;
                let open = if t.skipped > 0 { format!("; {} in use were left alone", t.skipped) } else { String::new() };
                (CleanState::Done, format!("{} files removed{open}", t.files_removed))
            }
            Err(e) => {
                notes.push(format!("Your temporary files: {e}"));
                (CleanState::Failed, e)
            }
        };
        emit(CleanMessage::Category { category: JunkKind::UserTemp, state, detail: Some(detail) });
    }

    let admin: Vec<JunkKind> = kinds.iter().copied().filter(|k| *k != JunkKind::UserTemp).collect();
    if !admin.is_empty() {
        for k in &admin {
            emit(CleanMessage::Category { category: *k, state: CleanState::Running, detail: None });
        }
        let drive = before.value().map_or_else(|| "C:".to_owned(), |s| s.mount.clone());
        let req = HelperRequest::CleanJunk { drive, kinds: admin.clone() };
        let (state, detail) = match host.run(&req, true, &mut Quiet) {
            Ok(rep) if rep.ok => (CleanState::Done, rep.detail),
            Ok(rep) => (CleanState::Failed, rep.detail),
            Err(HostError::ElevationDenied) => {
                (CleanState::Skipped, "Administrator permission was declined, so Windows' cleanup didn't run.".to_owned())
            }
            Err(HostError::Failed(e)) => (CleanState::Failed, e),
        };
        if state != CleanState::Done {
            notes.push(detail.clone());
        }
        for k in &admin {
            emit(CleanMessage::Category { category: *k, state, detail: (!detail.is_empty()).then(|| detail.clone()) });
        }
    }

    let result = CleanResult::measured(before, host.space(), skipped, notes);
    emit(CleanMessage::Finished { result: result.clone() });
    result
}

/// Sends leftover folders to the Recycle Bin: folders the user can change directly, the rest
/// through the helper (`needs_admin`). Each result comes from looking afterwards.
pub fn recycle_leftovers(paths: &[(PathBuf, bool)], host: &dyn CleanHost) -> Vec<RecycleResult> {
    let mut results = Vec::new();
    let admin: Vec<&PathBuf> = paths.iter().filter(|(_, a)| *a).map(|(p, _)| p).collect();
    for (p, _) in paths.iter().filter(|(_, a)| !*a) {
        results.push(RecycleResult { path: p.to_string_lossy().into_owned(), outcome: checked(p, host.recycle(p)) });
    }
    if !admin.is_empty() {
        let req = HelperRequest::RecycleLeftovers { paths: admin.iter().map(|p| p.to_string_lossy().into_owned()).collect() };
        let ran = host.run(&req, true, &mut Quiet);
        for p in admin {
            let said = match &ran {
                Ok(_) => RecycleOutcome::Recycled,
                Err(HostError::ElevationDenied) => RecycleOutcome::Declined,
                Err(HostError::Failed(e)) => RecycleOutcome::Failed { reason: e.clone() },
            };
            results.push(RecycleResult { path: p.to_string_lossy().into_owned(), outcome: checked(p, said) });
        }
    }
    results
}

/// What happened, checked against whether the folder is really gone.
fn checked(path: &Path, said: RecycleOutcome) -> RecycleOutcome {
    let gone = !path.exists();
    match said {
        RecycleOutcome::Recycled if gone => RecycleOutcome::Recycled,
        RecycleOutcome::Recycled => RecycleOutcome::Failed { reason: "It's still there; something may have it open.".into() },
        other => other,
    }
}

#[cfg(test)]
#[path = "cleanup_tests.rs"]
mod tests;
