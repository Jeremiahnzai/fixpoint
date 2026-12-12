//! Programs that start at sign-in, from the same places Task Manager's Startup tab reads:
//! the `Run` registry keys and the two Startup folders, with its on/off state from
//! `StartupApproved`. Only names are kept, never command lines (no paths in findings).
//! Microsoft Store apps' startup tasks aren't covered.

use std::path::PathBuf;

use fp_model::Availability;

use super::registry::{self, Hkey, RegError, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use crate::{StartupItem, StartupList, StartupSwitch};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const SOURCE: &str = "Registry Run keys and Startup folders, as in Task Manager's Startup tab. \
                      Microsoft Store apps' startup tasks aren't included.";

type Approvals = Vec<(String, Vec<u8>)>;

/// `StartupApproved` data: the first byte is even when enabled, odd when disabled.
/// `None` when the item has no entry (it is then enabled).
pub(crate) fn approval(list: &Approvals, name: &str) -> Option<bool> {
    list.iter()
        .find(|(n, _)| n.eq_ignore_ascii_case(name))
        .and_then(|(_, data)| data.first())
        .map(|b| b & 1 == 0)
}

fn approvals(root: Hkey, sub: &str) -> Approvals {
    registry::values(root, &format!(r"{APPROVED}\{sub}")).unwrap_or_default()
}

/// Enabled unless `StartupApproved` says otherwise; the item's own root is asked first.
fn enabled(own: &Approvals, other: &Approvals, name: &str) -> bool {
    approval(own, name).or_else(|| approval(other, name)).unwrap_or(true)
}

fn startup_folder(var: &str, rest: &str) -> Option<PathBuf> {
    std::env::var_os(var).map(|base| PathBuf::from(base).join(rest))
}

fn folder_entries(dir: Option<PathBuf>) -> Result<Vec<String>, String> {
    let Some(dir) = dir else { return Ok(Vec::new()) };
    match std::fs::read_dir(&dir) {
        Ok(entries) => Ok(entries
            .flatten()
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .filter(|n| !n.eq_ignore_ascii_case("desktop.ini"))
            .collect()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Vec::new()),
        Err(e) => Err(e.to_string()),
    }
}

/// Where an entry lives, and which `StartupApproved` value switches it.
#[derive(Clone, Copy)]
struct Place {
    location: &'static str,
    machine: bool,
    sub: &'static str,
    folder: bool,
}

impl Place {
    const fn new(location: &'static str, machine: bool, sub: &'static str, folder: bool) -> Self {
        Self { location, machine, sub, folder }
    }
}

fn display_name(file: &str) -> String {
    file.strip_suffix(".lnk").or_else(|| file.strip_suffix(".LNK")).unwrap_or(file).to_owned()
}

pub(crate) fn startup_items() -> Availability<StartupList> {
    let mut list = StartupList { enabled: Vec::new(), disabled: 0, source: SOURCE.to_owned() };
    let mut failures: Vec<String> = Vec::new();
    let mut add = |names: Vec<String>, own: &Approvals, other: &Approvals, place: Place| {
        for name in names.into_iter().filter(|n| !n.is_empty()) {
            if enabled(own, other, &name) {
                let shown = if place.folder { display_name(&name) } else { name.clone() };
                let switch = StartupSwitch { machine: place.machine, sub: place.sub, value: name };
                list.enabled.push(StartupItem { name: shown, location: place.location, switch: Some(switch) });
            } else {
                list.disabled += 1;
            }
        }
    };

    let (cu_run, lm_run) = (approvals(HKEY_CURRENT_USER, "Run"), approvals(HKEY_LOCAL_MACHINE, "Run"));
    let (cu_run32, lm_run32) = (approvals(HKEY_CURRENT_USER, "Run32"), approvals(HKEY_LOCAL_MACHINE, "Run32"));
    let registry_keys = [
        (HKEY_CURRENT_USER, RUN, &cu_run, &lm_run, Place::new("Registry (this user)", false, "Run", false)),
        (HKEY_LOCAL_MACHINE, RUN, &lm_run, &cu_run, Place::new("Registry (all users)", true, "Run", false)),
        (HKEY_LOCAL_MACHINE, RUN32, &lm_run32, &cu_run32, Place::new("Registry (all users, 32-bit)", true, "Run32", false)),
    ];
    let locations = registry_keys.len() + 2;
    for (root, path, own, other, place) in registry_keys {
        let location = place.location;
        match registry::values(root, path) {
            Ok(values) => add(values.into_iter().map(|(n, _)| n).collect(), own, other, place),
            Err(RegError::AccessDenied) => failures.push(format!("{location}: access denied")),
            Err(RegError::Other(code)) => failures.push(format!("{location}: registry error {code}")),
        }
    }

    let (cu_folder, lm_folder) =
        (approvals(HKEY_CURRENT_USER, "StartupFolder"), approvals(HKEY_LOCAL_MACHINE, "StartupFolder"));
    let folders = [
        (
            startup_folder("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Startup"),
            &cu_folder,
            &lm_folder,
            Place::new("Startup folder (this user)", false, "StartupFolder", true),
        ),
        (
            startup_folder("ProgramData", r"Microsoft\Windows\Start Menu\Programs\StartUp"),
            &lm_folder,
            &cu_folder,
            Place::new("Startup folder (all users)", true, "StartupFolder", true),
        ),
    ];
    for (dir, own, other, place) in folders {
        let location = place.location;
        match folder_entries(dir) {
            Ok(names) => add(names, own, other, place),
            Err(e) => failures.push(format!("{location}: {e}")),
        }
    }

    if failures.len() == locations {
        return Availability::Error(format!("No startup location could be read ({})", failures.join("; ")));
    }
    if !failures.is_empty() {
        list.source = format!("{SOURCE} Not read: {}.", failures.join("; "));
    }
    Availability::Value(list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn approval_bytes() {
        let list: Approvals = vec![
            ("OneDrive".into(), vec![0x02, 0, 0, 0]),
            ("Spotify".into(), vec![0x03, 0, 0, 0]),
            ("Teams".into(), vec![0x06]),
            ("Old".into(), vec![0x07]),
        ];
        assert_eq!(approval(&list, "onedrive"), Some(true));
        assert_eq!(approval(&list, "Spotify"), Some(false));
        assert_eq!(approval(&list, "Teams"), Some(true));
        assert_eq!(approval(&list, "Old"), Some(false));
        assert_eq!(approval(&list, "Missing"), None);
        assert!(enabled(&Vec::new(), &Vec::new(), "Missing"));
        assert!(!enabled(&Vec::new(), &list, "Spotify"));
    }

    #[test]
    fn shortcut_names_drop_the_extension() {
        assert_eq!(display_name("Send to OneNote.lnk"), "Send to OneNote");
        assert_eq!(display_name("script.cmd"), "script.cmd");
    }

    #[test]
    fn reads_this_pc() {
        // Every location is readable by a standard user, so this is a value, never an error.
        assert!(startup_items().is_available());
    }
}
