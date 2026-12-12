//! macOS support for the Apps page: process classification (read-only: nothing can be
//! ended in v1), and screen time through `NSWorkspace.frontmostApplication`. Only the front
//! app's executable file name is read, never window titles or documents (H9).

use std::path::Path;

use fp_model::{Availability, LocalDate, ProcessKind, TrackingSupport};

use crate::processes::{FileInfo, ProcessHooks, Raw};
use crate::ForegroundProbe;

pub(crate) const READ_ONLY: &str = "FixPoint is read-only on macOS in this version; use Activity Monitor to quit apps";

/// Folders that only hold parts of macOS.
const SYSTEM_DIRS: [&str; 4] = ["/System/", "/usr/libexec/", "/usr/sbin/", "/sbin/"];

pub(crate) struct MacHooks;

impl MacHooks {
    pub(crate) fn new() -> Self {
        Self
    }
}

impl ProcessHooks for MacHooks {
    fn classify(&mut self, raw: &Raw) -> ProcessKind {
        if raw.pid <= 1 {
            return ProcessKind::System;
        }
        let exe = raw.exe.as_deref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        // No path means another user's or a protected process: sysinfo can't see its file.
        if exe.is_empty() || SYSTEM_DIRS.iter().any(|d| exe.starts_with(d)) {
            ProcessKind::System
        } else {
            ProcessKind::User
        }
    }

    fn protected(&self, _raw: &Raw, _kind: ProcessKind) -> Option<String> {
        Some(READ_ONLY.into())
    }

    fn file_info(&mut self, _exe: &Path) -> FileInfo {
        FileInfo {
            publisher: Availability::not_supported("Code signatures aren't read on macOS in this version"),
            description: None,
        }
    }

    fn system_reason(&self) -> &'static str {
        "Part of macOS"
    }
}

/// Screen time on macOS: the front app from `NSWorkspace`, the API Apple documents for it.
pub(crate) struct MacForeground;

impl ForegroundProbe for MacForeground {
    fn support(&self) -> TrackingSupport {
        TrackingSupport::Supported
    }

    fn foreground_exe(&mut self) -> Option<String> {
        front_exe()
    }
}

#[allow(unused_unsafe)] // some objc2 bindings are safe in newer releases
fn front_exe() -> Option<String> {
    use objc2_app_kit::NSWorkspace;
    // SAFETY: NSWorkspace is thread-safe; frontmostApplication and executableURL are plain
    // getters, and every returned object is retained by objc2 for as long as it's used.
    unsafe {
        let app = NSWorkspace::sharedWorkspace().frontmostApplication()?;
        let url = app.executableURL()?;
        let name = url.lastPathComponent()?;
        Some(name.to_string()).filter(|n| !n.is_empty())
    }
}

/// Today's date in the user's time zone.
pub fn local_today() -> LocalDate {
    // SAFETY: `time(NULL)` has no preconditions; `tm` is a valid out buffer for localtime_r.
    unsafe {
        let now = libc::time(std::ptr::null_mut());
        let mut tm: libc::tm = std::mem::zeroed();
        if libc::localtime_r(&now, &mut tm).is_null() {
            return crate::common::utc_today();
        }
        LocalDate::new(tm.tm_year + 1900, (tm.tm_mon + 1) as u32, tm.tm_mday as u32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_can_be_ended() {
        let raw = Raw { pid: 500, parent: Some(1), name: "Safari".into(), exe: None, cpu: 0.0, memory: 0, started: 0 };
        assert!(MacHooks::new().protected(&raw, ProcessKind::User).is_some());
    }

    #[test]
    fn local_date_is_plausible() {
        let d = local_today();
        assert!(d.year >= 2024 && (1..=12).contains(&d.month));
    }

    /// The CI runner has a logged-in console session, so something is in front; elsewhere
    /// `None` is fine. Either way it must not crash off the main thread.
    #[test]
    fn front_app_off_the_main_thread() {
        let name = std::thread::spawn(front_exe).join().unwrap();
        if let Some(n) = name {
            assert!(!n.contains('/'), "{n}");
        }
    }
}
