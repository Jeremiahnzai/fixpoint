//! Windows Disk Cleanup (`cleanmgr /sagerun`) with FixPoint's fixed preset. Only cache and
//! temporary-file categories are selected; the Recycle Bin, Downloads, previous Windows
//! installations and update backups are never selected. The selection is removed again
//! afterwards, so nothing is left behind.

use fp_model::helper::HelperEvent;

use super::registry::{self, HKEY_LOCAL_MACHINE};
use super::{done, exec};
use crate::events;

const CACHES: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Explorer\VolumeCaches";
/// `StateFlags0042`: FixPoint's preset slot (`/sagerun:42`).
const FLAG: &str = "StateFlags0042";
const PRESET: [&str; 9] = [
    "Temporary Files",
    "Thumbnail Cache",
    "D3D Shader Cache",
    "Delivery Optimization Files",
    "Internet Cache Files",
    "Temporary Setup Files",
    "Old ChkDsk Files",
    "Setup Log Files",
    "Windows Error Reporting Files",
];

pub fn run(drive: &str) -> HelperEvent {
    let mut selected = Vec::new();
    for handler in PRESET {
        let path = format!(r"{CACHES}\{handler}");
        if let Ok(Some(key)) = registry::open_for_write(HKEY_LOCAL_MACHINE, &path) {
            if key.set_dword(FLAG, 2).is_ok() {
                selected.push(key);
            }
        }
    }
    if selected.is_empty() {
        return done(false, "None of the cleanup categories are available on this PC.", false);
    }
    events::progress(None, &format!("Disk Cleanup is clearing {} categories on {drive} and other drives", selected.len()));
    let result = exec::run_quiet("cleanmgr.exe", &["/sagerun:42"]);
    for key in &selected {
        key.delete(FLAG);
    }
    match result {
        Ok(0) => done(true, "Disk Cleanup finished.", false),
        Ok(code) => done(false, format!("Disk Cleanup stopped with exit code {code}."), false),
        Err(e) => done(false, e, false),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_preset_never_selects_personal_files() {
        for never in ["Recycle Bin", "DownloadsFolder", "Previous Installations", "Update Cleanup", "Windows Upgrade Log Files"] {
            assert!(!PRESET.contains(&never), "{never}");
        }
    }
}
