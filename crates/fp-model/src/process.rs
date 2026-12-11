//! Running processes for the Apps page (spec §7.5, M3).

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::Availability;

/// How a process is classified in the Running table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProcessKind {
    /// Has a visible app window (what Task Manager lists under "Apps").
    Foreground,
    /// A process of the signed-in user without a visible window.
    Background,
    /// Part of the operating system, or another account's. FixPoint never ends these.
    System,
    /// The user's process, but this OS can't tell whether it has a window (Linux, others).
    User,
}

/// Whether FixPoint offers "End task" for a process, and if not, why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EndPolicy {
    Allowed,
    Blocked { reason: String },
}

/// One row of the Running table. Integers only, so rows compare exactly when diffing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ProcessInfo {
    pub pid: u32,
    /// Executable file name, e.g. `chrome.exe`.
    pub name: String,
    /// Friendly name from the file's version information ("Google Chrome"), if any.
    pub description: Option<String>,
    /// Executable path, used only to look up its icon. `None` when the OS won't say.
    pub exe_path: Option<String>,
    pub kind: ProcessKind,
    /// Share of the whole machine's CPU, in tenths of a percent (0–1000), like Task Manager.
    pub cpu_tenths: u32,
    /// Memory (working set) in tenths of a MiB.
    pub memory_tenth_mib: u32,
    /// Start time in seconds since the Unix epoch.
    pub started_unix_s: Option<u32>,
    /// Company name as written in the file's version information. Not a verified signature.
    pub publisher: Availability<String>,
    pub end: EndPolicy,
}

/// Process stream messages (one `Channel`, at most 1 per second).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ProcessMessage {
    /// Sent first to each subscriber. `complete` is false until the first list was read.
    Snapshot { processes: Vec<ProcessInfo>, complete: bool },
    /// Changes since the previous message: new or changed rows, and pids that exited.
    Diff { upserts: Vec<ProcessInfo>, removed: Vec<u32> },
    /// The list couldn't be read this time; the previous rows stay as they were.
    Error { message: String },
}

/// What happened after "End task". Checked afterwards, never assumed (H7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum EndOutcome {
    /// The process is gone.
    Ended,
    /// It had already exited, or its pid now belongs to a different process.
    NotRunning,
    /// FixPoint won't end it (system process, part of the OS, FixPoint itself).
    Refused { reason: String },
    /// The OS refused, e.g. because it runs as administrator.
    AccessDenied,
    /// The request was sent but it's still running a few seconds later.
    StillRunning,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_tagged_for_the_ui() {
        let msg = ProcessMessage::Diff { upserts: vec![], removed: vec![7] };
        let json = serde_json::to_string(&msg).unwrap();
        assert_eq!(json, r#"{"kind":"diff","upserts":[],"removed":[7]}"#);
        let blocked = EndPolicy::Blocked { reason: "System process".into() };
        assert_eq!(serde_json::to_string(&blocked).unwrap(), r#"{"kind":"blocked","reason":"System process"}"#);
    }
}
