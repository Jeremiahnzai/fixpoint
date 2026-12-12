//! Switch a startup entry off or on by writing its `StartupApproved` value, exactly as Task
//! Manager does. The entry itself (the Run value or the shortcut) is never touched, so
//! switching it back on restores it completely.

use std::path::PathBuf;

use fp_model::helper::{startup_approved, HelperEvent};

use super::done;
use super::registry::{self, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

fn folder(machine: bool) -> Option<PathBuf> {
    let (var, rest) = if machine {
        ("ProgramData", r"Microsoft\Windows\Start Menu\Programs\StartUp")
    } else {
        ("APPDATA", r"Microsoft\Windows\Start Menu\Programs\Startup")
    };
    std::env::var_os(var).map(|v| PathBuf::from(v).join(rest))
}

/// The entry must exist where the request says it does.
fn exists(sub: &str, value: &str, machine: bool) -> Result<bool, String> {
    let root = if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    match sub {
        "Run" => registry::value_exists(root, RUN, value),
        "Run32" if machine => registry::value_exists(root, RUN32, value),
        "StartupFolder" => Ok(folder(machine).is_some_and(|d| d.join(value).is_file())),
        _ => Ok(false),
    }
}

fn filetime_now() -> u64 {
    // 100 ns intervals between 1601-01-01 and 1970-01-01.
    const EPOCH_DIFF: u64 = 116_444_736_000_000_000;
    let since = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    EPOCH_DIFF + since.as_nanos() as u64 / 100
}

pub fn set(sub: &str, value: &str, enabled: bool, machine: bool) -> HelperEvent {
    match exists(sub, value, machine) {
        Ok(true) => {}
        Ok(false) => return done(false, "That startup entry no longer exists.", false),
        Err(e) => return done(false, format!("The startup entry couldn't be checked: {e}"), false),
    }
    let root = if machine { HKEY_LOCAL_MACHINE } else { HKEY_CURRENT_USER };
    let key = match registry::create(root, &format!(r"{APPROVED}\{sub}")) {
        Ok(k) => k,
        Err(e) => return done(false, format!("The startup setting couldn't be opened: {e}"), false),
    };
    match key.set_binary(value, &startup_approved(enabled, filetime_now())) {
        Ok(()) if enabled => done(true, "Switched on; it starts at the next sign-in.", false),
        Ok(()) => done(true, "Switched off; it won't start at the next sign-in.", false),
        Err(e) => done(false, format!("The startup setting couldn't be changed: {e}"), false),
    }
}
