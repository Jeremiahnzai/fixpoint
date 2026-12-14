//! `uninstall-app`: runs one app's own official uninstaller. The helper reads the app's
//! Uninstall entry itself (the app sends only where it is registered), parses the command
//! into a program and an argument array (`fp_model::uninstall`), and starts it only from
//! an allowed folder (H3). Windows Installer apps go through `msiexec /x {product code}`.
//! The vendor's window is shown, never hidden, and the user can cancel in it.

use std::path::PathBuf;
use std::time::Duration;

use fp_model::helper::HelperEvent;
use fp_model::uninstall::{self, UninstallCommand};
use fp_model::{exit_code_restart, exit_code_text};

use super::ffi::system32;
use super::known::Places;
use super::registry::{self, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use super::{done, exec};
use crate::events;

const UNINSTALL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
/// Long enough for an uninstaller that waits on the user; it is never killed.
const TIMEOUT: Duration = Duration::from_secs(2 * 60 * 60);

/// What to start, checked.
fn resolve(machine: bool, wow64: bool, key: &str) -> Result<(PathBuf, Vec<String>, bool, String), String> {
    let root = if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let entry = registry::open_read(root, &format!(r"{UNINSTALL}\{key}"), wow64)?
        .ok_or("The app is no longer listed as installed")?;
    let name = entry.string("DisplayName").ok_or("The app's entry has no name")?;
    if entry.dword("SystemComponent") == Some(1) || entry.dword("NoRemove") == Some(1) {
        return Err(format!("{name} is marked as part of Windows or not removable"));
    }
    let msi = entry.dword("WindowsInstaller") == Some(1);
    let line = entry.string("UninstallString").unwrap_or_default();
    match uninstall::parse(&line, msi, key)? {
        UninstallCommand::Msi { product } => {
            let msiexec = system32().ok_or("The Windows system folder couldn't be found")?.join("msiexec.exe");
            Ok((msiexec, vec!["/x".into(), product], true, name))
        }
        UninstallCommand::Exe { path, args } => {
            let places = Places::read();
            let location = entry.string("InstallLocation").and_then(|l| places.usable_location(&l));
            let real = std::fs::canonicalize(&path).map_err(|_| "Its uninstaller is missing from this PC".to_owned())?;
            let real_text = real.to_string_lossy().into_owned();
            let is_exe = real.is_file() && real_text.to_lowercase().ends_with(".exe");
            if !is_exe || !places.uninstaller_allowed(&real_text, machine, location.as_deref()) {
                return Err("Its uninstaller is outside the folders FixPoint starts programs from".into());
            }
            Ok((real, args, false, name))
        }
    }
}

pub fn run(machine: bool, wow64: bool, key: &str) -> HelperEvent {
    let (exe, args, msi, name) = match resolve(machine, wow64, key) {
        Ok(r) => r,
        Err(e) => return done(false, e, false),
    };
    events::progress(None, &format!("{name}'s uninstaller is open. Follow its steps; FixPoint waits until it closes."));
    match exec::run_uninstaller(&exe, &args, TIMEOUT) {
        Ok(code) => {
            events::emit(&HelperEvent::Exit { code });
            let restart = exit_code_restart(code);
            done(code == 0 || restart, exit_code_text(code, msi), restart)
        }
        Err(e) => done(false, e, false),
    }
}
