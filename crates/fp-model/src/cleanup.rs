//! Cleanup & Unused Apps: installed apps with an honest "last used", and the uninstall
//! queue. Nothing is uninstalled without the user ticking it and confirming (H6); every
//! uninstall is checked afterwards (H7). Junk and large files are in `files.rs`.

use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum AppKind {
    /// A desktop program registered under the Windows Uninstall keys.
    Desktop,
    /// A Microsoft Store (packaged) app installed for this user.
    Store,
}

/// Where a "last used" time came from. The UI names it next to the time.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum LastUsedSource {
    /// FixPoint's own opt-in screen time (day precision).
    ScreenTime,
    /// Windows' launch history for the Start menu, taskbar and desktop (UserAssist).
    LaunchHistory,
    /// Windows Prefetch, readable only when FixPoint already runs as administrator.
    Prefetch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LastUsed {
    pub unix_s: f64,
    pub source: LastUsedSource,
    /// Launches Windows counted, when the source keeps a count.
    pub launches: Option<u32>,
}

/// Why an app is kept off the "unused" list and can't be uninstalled here.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ProtectKind {
    /// A runtime or framework other apps need (Visual C++, .NET, WebView2, Java…).
    Runtime,
    /// A driver package or a helper that controls hardware (hotkeys, audio, touchpad…).
    Hardware,
    Security,
    FixPoint,
    /// Part of Windows itself, or how apps get installed (Store, App Installer).
    System,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Protection {
    pub kind: ProtectKind,
    /// Shown on the disabled Uninstall button.
    pub reason: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum SizeSource {
    /// FixPoint added up the files in the app's folder.
    Measured,
    /// The size the app's installer registered (`EstimatedSize`); it can be out of date.
    Reported,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppSize {
    pub bytes: f64,
    pub source: SizeSource,
}

/// Where an app's icon comes from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum AppIconSource {
    /// A program or icon file; the UI asks for it with `app_icon` while the row is visible.
    Exe { path: String },
    /// A small logo already encoded as a `data:` URL (Store apps).
    Image { url: String },
}

/// Whether FixPoint can start this app's own uninstaller.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UninstallSupport {
    /// `admin`: installed for all users, so Windows asks for administrator permission.
    Supported { admin: bool },
    Unsupported { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct InstalledApp {
    /// Opaque key the backend resolves again before acting; never a command.
    pub id: String,
    pub kind: AppKind,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    /// `YYYY-MM-DD`, as the installer recorded it.
    pub install_date: Option<String>,
    pub size: Option<AppSize>,
    /// `None` when no source knows: shown as "Last used: unknown", never guessed.
    pub last_used: Option<LastUsed>,
    pub icon: Option<AppIconSource>,
    pub protection: Option<Protection>,
    /// A neutral note on where it came from, e.g. "Pre-installed by HP".
    pub origin: Option<String>,
    pub uninstall: UninstallSupport,
}

/// Whether a "last used" source could be read on this PC, and what that means.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct SourceNote {
    pub source: LastUsedSource,
    pub available: bool,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct AppInventory {
    /// Largest first.
    pub apps: Vec<InstalledApp>,
    pub sources: Vec<SourceNote>,
    /// What couldn't be listed, in plain words (e.g. Store apps on an edition without them).
    pub notes: Vec<String>,
    /// "Not opened for" thresholds the Unused tab offers, and the one it starts on.
    pub day_choices: Vec<u32>,
    pub default_days: u32,
    pub scanned_unix_ms: f64,
}

/// A folder an uninstalled app left behind. Listed only, never removed automatically.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LeftoverFolder {
    pub path: String,
    pub bytes: Option<f64>,
    /// In Program Files or ProgramData: recycling it needs administrator permission.
    pub needs_admin: bool,
    /// "Program Files", "ProgramData" or "AppData".
    pub location: String,
}

/// How one uninstall ended, after FixPoint looked again (H7).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UninstallOutcome {
    /// Verified gone. `restart`: the uninstaller asked for a restart to finish tidying up.
    Removed { restart: bool },
    /// Still listed, and the uninstaller says a restart finishes the job.
    RestartNeeded,
    /// The uninstaller reported that it was cancelled.
    Cancelled,
    /// The uninstaller closed without an error, but the app is still installed (perhaps
    /// cancelled in its own window).
    StillInstalled,
    /// `code`: the uninstaller's exit code (a Windows DWORD, shown signed); `reason`: what it
    /// means, in plain words.
    Failed { code: Option<i32>, reason: String },
    /// Nothing was started (permission declined, protected app, unsupported uninstaller).
    NotRun { reason: String },
    /// The uninstaller finished, but FixPoint couldn't check whether the app is gone.
    Unverified { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum QueueState {
    Waiting,
    Running,
    Verifying,
    Finished,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RestoreState {
    /// No app installed for all users was selected.
    NotNeeded,
    Creating,
    Created,
    Failed,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum UninstallMessage {
    Restore { state: RestoreState, detail: Option<String> },
    /// The queue waits for a yes or no (the restore point failed, H5).
    Decision { question: String },
    App { id: String, state: QueueState },
    Done { id: String, outcome: UninstallOutcome, leftovers: Vec<LeftoverFolder> },
    Finished { cancelled: bool },
}

/// An uninstaller's exit code in plain words. `msi`: Windows Installer's own codes apply.
pub fn exit_code_text(code: i64, msi: bool) -> String {
    let known = match code {
        0 => Some("The uninstaller reported success."),
        2 => Some("A file the uninstaller needs is missing."),
        5 => Some("Windows denied access to something the uninstaller needed."),
        740 => Some("The uninstaller needs administrator rights."),
        1223 => Some("The uninstaller was cancelled."),
        1602 => Some("You cancelled the uninstaller."),
        1603 => Some("Windows Installer hit a fatal error while removing the app."),
        1605 => Some("Windows Installer says this product isn't installed."),
        1618 => Some("Another installation is already running. Try again when it has finished."),
        1619 | 1620 => Some("The app's installation package couldn't be opened."),
        1625 | 1643 | 1644 => Some("A system policy blocks this change."),
        1641 => Some("The uninstaller started a restart to finish."),
        3010 => Some("A restart is needed to finish."),
        _ => None,
    };
    if let Some(text) = known {
        return text.to_owned();
    }
    if !(-0xFFFF..=0xFFFF).contains(&code) {
        let hex = (code as u64) & 0xFFFF_FFFF;
        return format!("The uninstaller stopped with error 0x{hex:08X}.");
    }
    if msi {
        format!("Windows Installer stopped with code {code}.")
    } else {
        format!("The uninstaller stopped with code {code}; its maker doesn't document what that means.")
    }
}

/// Exit codes that mean "done, restart to finish".
pub fn exit_code_restart(code: i64) -> bool {
    matches!(code, 1641 | 3010)
}

/// Exit codes that mean the user cancelled.
pub fn exit_code_cancelled(code: i64) -> bool {
    matches!(code, 1223 | 1602)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_codes_read_as_plain_words() {
        assert_eq!(exit_code_text(1602, true), "You cancelled the uninstaller.");
        assert!(exit_code_text(3010, true).contains("restart"));
        assert_eq!(exit_code_text(-2147024891, false), "The uninstaller stopped with error 0x80070005.");
        assert!(exit_code_text(42, false).contains("code 42"));
        assert!(exit_code_text(42, true).starts_with("Windows Installer"));
        assert!(exit_code_restart(3010) && exit_code_restart(1641) && !exit_code_restart(0));
        assert!(exit_code_cancelled(1602) && !exit_code_cancelled(1603));
    }

    #[test]
    fn messages_are_tagged_for_the_ui() {
        let m = UninstallMessage::Done { id: "s|x".into(), outcome: UninstallOutcome::Removed { restart: false }, leftovers: Vec::new() };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["kind"], "done");
        assert_eq!(v["outcome"]["kind"], "removed");
    }
}
