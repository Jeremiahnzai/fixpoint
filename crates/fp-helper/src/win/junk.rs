//! `clean-junk`: the categories the user ticked in Cleanup, cleared by Windows' own Disk
//! Cleanup (`cleanmgr /sagerun:43`). Only the handlers mapped below are ever selected: never
//! the Recycle Bin, Downloads or previous Windows installations. The selection is removed
//! again afterwards. Slot 43 is separate from the Repair Centre's preset (42).

use fp_model::helper::HelperEvent;
use fp_model::JunkKind;

use super::registry::{self, HKEY_LOCAL_MACHINE};
use super::{done, exec};
use crate::events;

const CACHES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches";
const FLAG: &str = "StateFlags0043";

/// Disk Cleanup handlers for each category. The user's temp folder is cleared by the app.
fn handlers(kind: JunkKind) -> &'static [&'static str] {
    match kind {
        JunkKind::UserTemp => &[],
        JunkKind::WindowsTemp => &["Temporary Files", "Temporary Setup Files"],
        JunkKind::UpdateCleanup => &["Update Cleanup"],
        JunkKind::DeliveryOptimization => &["Delivery Optimization Files"],
        JunkKind::Thumbnails => &["Thumbnail Cache"],
        JunkKind::CrashDumps => &["Windows Error Reporting Files", "System error memory dump files", "System error minidump files"],
    }
}

pub fn run(drive: &str, kinds: &[JunkKind]) -> HelperEvent {
    let mut selected = Vec::new();
    for handler in kinds.iter().flat_map(|k| handlers(*k)) {
        let path = format!(r"{CACHES}\{handler}");
        if let Ok(Some(key)) = registry::open_for_write(HKEY_LOCAL_MACHINE, &path) {
            if key.set_dword(FLAG, 2).is_ok() {
                selected.push(key);
            }
        }
    }
    if selected.is_empty() {
        return done(false, "None of these cleanup categories are available on this PC.", false);
    }
    let slow = if kinds.contains(&JunkKind::UpdateCleanup) { " Windows Update cleanup can take several minutes." } else { "" };
    events::progress(None, &format!("Windows Disk Cleanup is clearing {} categories on {drive}.{slow}", selected.len()));
    let result = exec::run_quiet("cleanmgr.exe", &["/sagerun:43"]);
    for key in &selected {
        key.delete(FLAG);
    }
    match result {
        Ok(0) => done(true, "Windows Disk Cleanup finished.", false),
        Ok(code) => done(false, format!("Disk Cleanup stopped with exit code {code}."), false),
        Err(e) => done(false, e, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn categories_never_select_personal_files() {
        let all: Vec<&str> = JunkKind::ALL.iter().flat_map(|k| handlers(*k)).copied().collect();
        for never in ["Recycle Bin", "DownloadsFolder", "Previous Installations", "Windows Upgrade Log Files", "Internet Cache Files"] {
            assert!(!all.contains(&never), "{never}");
        }
        assert!(handlers(JunkKind::UserTemp).is_empty());
    }
}
