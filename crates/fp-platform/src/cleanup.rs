//! Cleanup & Unused Apps (platform side): installed apps as the OS registers them, launch
//! history, junk-file locations, the Recycle Bin and personal folders. The engine decides
//! what's unused or protected; this module only reads, plus the few OS calls that act on
//! one item the user confirmed (remove a Store app, recycle a file, empty the Recycle Bin).

use std::path::{Path, PathBuf};

use fp_model::{
    AppIconSource, AppKind, AppSize, Availability, DriveSpace, JunkKind, RecycleBinInfo, RecycleOutcome, UninstallSupport,
    UserFolder,
};

/// Which installed app, as FixPoint finds it again later. Displayed as an opaque string.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum AppId {
    /// An entry under the Uninstall keys: `HKLM` (`machine`) or `HKCU`, which registry view,
    /// and the key name.
    Desktop { machine: bool, wow64: bool, key: String },
    /// A Store package for this user, by full name.
    Store { full_name: String },
}

impl AppId {
    /// `d|m|64|<key>`, `d|u|64|<key>`, `s|<full name>`.
    pub fn encode(&self) -> String {
        match self {
            Self::Desktop { machine, wow64, key } => {
                format!("d|{}|{}|{key}", if *machine { "m" } else { "u" }, if *wow64 { "32" } else { "64" })
            }
            Self::Store { full_name } => format!("s|{full_name}"),
        }
    }

    pub fn decode(s: &str) -> Option<Self> {
        if let Some(full_name) = s.strip_prefix("s|") {
            let ok = !full_name.is_empty()
                && full_name.len() <= 255
                && full_name.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-~".contains(&b));
            return ok.then(|| Self::Store { full_name: full_name.to_owned() });
        }
        let mut parts = s.strip_prefix("d|")?.splitn(3, '|');
        let machine = match parts.next()? {
            "m" => true,
            "u" => false,
            _ => return None,
        };
        let wow64 = match parts.next()? {
            "32" => true,
            "64" => false,
            _ => return None,
        };
        let key = parts.next().filter(|k| !k.is_empty() && !k.contains(['\\', '/']))?;
        Some(Self::Desktop { machine, wow64, key: key.to_owned() })
    }

    pub fn kind(&self) -> AppKind {
        match self {
            Self::Desktop { .. } => AppKind::Desktop,
            Self::Store { .. } => AppKind::Store,
        }
    }

    /// Installed for every user, so changing it needs administrator permission.
    pub fn machine_wide(&self) -> bool {
        matches!(self, Self::Desktop { machine: true, .. })
    }
}

/// One installed app before the engine adds "last used" and protection.
#[derive(Debug, Clone, PartialEq)]
pub struct RawApp {
    pub id: AppId,
    pub name: String,
    pub publisher: Option<String>,
    pub version: Option<String>,
    /// `YYYY-MM-DD`.
    pub install_date: Option<String>,
    pub size: Option<AppSize>,
    pub icon: Option<AppIconSource>,
    pub uninstall: UninstallSupport,
    /// The registered install folder, when it's specific enough to mean something.
    pub install_location: Option<String>,
    /// Folders its programs live in, lowercase, for matching launch history.
    pub dirs: Vec<String>,
    /// Its programs' file names, lowercase (`editor.exe`), for screen time and Prefetch.
    pub exes: Vec<String>,
    /// Store apps: the package family name, lowercase.
    pub family: Option<String>,
}

/// What a launch-history entry names.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LaunchTarget {
    /// A program's full path, lowercase.
    Path(String),
    /// An app user model ID (`family!App`), lowercase.
    AppId(String),
    /// A Start-menu shortcut's name without `.lnk`, lowercase.
    Shortcut(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LaunchRecord {
    pub target: LaunchTarget,
    pub last_unix_s: f64,
    pub count: Option<u32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RawInventory {
    pub apps: Vec<RawApp>,
    /// Windows' launch history (UserAssist).
    pub launches: Availability<Vec<LaunchRecord>>,
    /// Prefetch: (program file name, lowercase; last run), only when already elevated.
    pub prefetch: Availability<Vec<(String, f64)>>,
    /// The PC's maker as the firmware reports it ("HP").
    pub maker: Option<String>,
    pub os_installed_unix_s: Option<f64>,
    /// What couldn't be listed, in plain words.
    pub notes: Vec<String>,
}

/// A place uninstalled apps leave folders in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LeftoverRoot {
    pub path: PathBuf,
    /// "Program Files", "ProgramData" or "AppData".
    pub label: &'static str,
    pub needs_admin: bool,
}

/// What clearing the user's temp folder did.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct TempClean {
    pub files_removed: u32,
    /// Left alone because a program had them open (or Windows refused).
    pub skipped: u32,
}

fn unsupported<T>() -> Availability<T> {
    Availability::not_supported("Cleanup & Unused Apps works on Windows only in this version")
}

const NOT_HERE: &str = "This isn't available on this operating system in this version";

/// Cleanup probes. Cheap to create; nothing is read until a method runs. Every method is
/// blocking: call from a background thread. The defaults say "not supported" (H8).
pub trait CleanupProbe: Send {
    /// Installed apps and launch history. `measure`: add up the folders of apps that don't
    /// report a size (seconds of disk reads); otherwise sizes are what installers reported.
    fn inventory(&mut self, _measure: bool) -> Availability<RawInventory> {
        unsupported()
    }
    /// Whether the app is still installed, read fresh (H7).
    fn installed(&mut self, _id: &AppId) -> Availability<bool> {
        unsupported()
    }
    /// Removes a Store app for this user through the OS package manager (no admin needed).
    fn remove_store_app(&mut self, _full_name: &str) -> Result<(), String> {
        Err(NOT_HERE.into())
    }
    /// Free space on the system drive.
    fn drive_space(&mut self) -> Availability<DriveSpace> {
        unsupported()
    }
    /// Each junk category's size now; the flag says some locations couldn't be read.
    fn junk_sizes(&mut self) -> Vec<(JunkKind, Availability<f64>, bool)> {
        JunkKind::ALL.iter().map(|k| (*k, unsupported(), false)).collect()
    }
    /// Deletes files in the user's temp folder not changed for a day, skipping any in use.
    fn clean_user_temp(&mut self) -> Result<TempClean, String> {
        Err(NOT_HERE.into())
    }
    fn recycle_bin(&mut self) -> Availability<RecycleBinInfo> {
        unsupported()
    }
    fn empty_recycle_bin(&mut self) -> Result<(), String> {
        Err(NOT_HERE.into())
    }
    /// The personal folders the large-file scan may look in.
    fn user_folders(&mut self) -> Vec<(UserFolder, PathBuf)> {
        Vec::new()
    }
    /// The OneDrive folder, if this user has one.
    fn one_drive(&mut self) -> Option<PathBuf> {
        None
    }
    /// Moves a file or folder to the Recycle Bin, never deleting it permanently without
    /// Windows asking first.
    fn recycle(&mut self, _path: &Path) -> RecycleOutcome {
        RecycleOutcome::Failed { reason: NOT_HERE.into() }
    }
    /// Opens the folder that holds `path`, with it selected.
    fn open_folder(&mut self, _path: &Path) -> Result<(), String> {
        Err(NOT_HERE.into())
    }
    fn leftover_roots(&mut self) -> Vec<LeftoverRoot> {
        Vec::new()
    }
}

/// The probe for operating systems without cleanup support.
pub struct NoCleanup;

impl CleanupProbe for NoCleanup {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_round_trip_and_reject_paths() {
        let ids = [
            AppId::Desktop { machine: true, wow64: false, key: "{23170F69-40C1-2702-2409-000001000000}".into() },
            AppId::Desktop { machine: false, wow64: true, key: "Contoso Editor | beta".into() },
            AppId::Store { full_name: "Contoso.Notes_1.2.3.0_x64__8wekyb3d8bbwe".into() },
        ];
        for id in ids {
            assert_eq!(AppId::decode(&id.encode()), Some(id));
        }
        for bad in ["", "d|m|64|", "d|x|64|k", "d|m|16|k", r"d|m|64|..\Run", "s|", "s|a b", "s|x;calc", "q|x"] {
            assert_eq!(AppId::decode(bad), None, "{bad}");
        }
        assert!(AppId::decode("d|m|32|k").unwrap().machine_wide());
        assert!(!AppId::decode("d|u|64|k").unwrap().machine_wide());
    }

    #[test]
    fn other_systems_say_why() {
        let mut p = NoCleanup;
        assert!(matches!(p.inventory(true), Availability::NotSupported { .. }));
        assert!(p.remove_store_app("x").is_err());
        assert_eq!(p.junk_sizes().len(), JunkKind::ALL.len());
    }
}
