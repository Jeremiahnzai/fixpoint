//! Space you could free: drive space, junk-file categories, large personal files and the
//! Recycle Bin. Sizes are measured, never estimated; nothing is removed without the user
//! ticking it and confirming (H6), and removals go to the Recycle Bin where they can.

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::Availability;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DriveSpace {
    /// e.g. `C:`
    pub mount: String,
    pub total_bytes: f64,
    pub free_bytes: f64,
}

/// Temporary and cache files FixPoint knows how to clear. Nothing outside these locations
/// is ever touched: no browser data, passwords or cookies, and no personal folders.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum JunkKind {
    /// The user's temp folder; FixPoint clears it itself, without administrator rights.
    UserTemp,
    WindowsTemp,
    /// Superseded Windows Update components (Disk Cleanup's "Windows Update Cleanup").
    UpdateCleanup,
    DeliveryOptimization,
    Thumbnails,
    /// Crash dumps and Windows error reports.
    CrashDumps,
}

impl JunkKind {
    pub const ALL: [Self; 6] =
        [Self::UserTemp, Self::WindowsTemp, Self::UpdateCleanup, Self::DeliveryOptimization, Self::Thumbnails, Self::CrashDumps];
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JunkCategory {
    pub kind: JunkKind,
    pub title: String,
    pub explanation: String,
    /// Measured now. Unavailable when the folder needs administrator rights to read.
    pub size: Availability<f64>,
    /// Some of its locations couldn't be read, so the size is a lower bound.
    pub partial: bool,
    pub needs_admin: bool,
    /// Who clears it, e.g. "Windows Disk Cleanup".
    pub method: String,
    pub preselected: bool,
    /// A side effect worth knowing before ticking it.
    pub caution: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecycleBinInfo {
    pub bytes: f64,
    pub items: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct JunkReport {
    pub categories: Vec<JunkCategory>,
    pub recycle_bin: Availability<RecycleBinInfo>,
    pub space: Availability<DriveSpace>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum CleanState {
    Waiting,
    Running,
    Done,
    Failed,
    Skipped,
}

/// The result of a cleanup, measured: free space before and after, never an estimate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CleanResult {
    pub before: Availability<DriveSpace>,
    pub after: Availability<DriveSpace>,
    /// `after.free − before.free`, only when both were measured.
    pub freed_bytes: Option<f64>,
    /// Files left alone because a program had them open.
    pub skipped_in_use: u32,
    pub notes: Vec<String>,
}

impl CleanResult {
    pub fn measured(before: Availability<DriveSpace>, after: Availability<DriveSpace>, skipped_in_use: u32, notes: Vec<String>) -> Self {
        let freed_bytes = match (&before, &after) {
            (Availability::Value(b), Availability::Value(a)) => Some(a.free_bytes - b.free_bytes),
            _ => None,
        };
        Self { before, after, freed_bytes, skipped_in_use, notes }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CleanMessage {
    Category { category: JunkKind, state: CleanState, detail: Option<String> },
    Finished { result: CleanResult },
}

/// The personal folders the large-file scan looks in. Nothing else is scanned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum UserFolder {
    Downloads,
    Desktop,
    Videos,
    Documents,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FileKind {
    Video,
    Audio,
    Image,
    Archive,
    Installer,
    DiskImage,
    Document,
    Other,
}

impl FileKind {
    /// From the file's extension (lowercase or not).
    pub fn of(name: &str) -> Self {
        let ext = name.rsplit_once('.').map(|(_, e)| e.to_ascii_lowercase()).unwrap_or_default();
        match ext.as_str() {
            "mp4" | "mkv" | "mov" | "avi" | "wmv" | "webm" | "m4v" | "mts" | "flv" => Self::Video,
            "mp3" | "wav" | "flac" | "m4a" | "aac" | "ogg" | "wma" => Self::Audio,
            "jpg" | "jpeg" | "png" | "heic" | "raw" | "cr2" | "nef" | "tif" | "tiff" | "psd" | "gif" => Self::Image,
            "zip" | "7z" | "rar" | "tar" | "gz" | "xz" | "bz2" | "cab" => Self::Archive,
            "exe" | "msi" | "msix" | "msixbundle" | "appx" => Self::Installer,
            "iso" | "img" | "vhd" | "vhdx" | "vmdk" | "dmg" | "wim" => Self::DiskImage,
            "pdf" | "docx" | "doc" | "pptx" | "ppt" | "xlsx" | "xls" | "pst" | "ost" => Self::Document,
            _ => Self::Other,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LargeFile {
    pub path: String,
    pub name: String,
    pub root: UserFolder,
    /// The folder under `root` it sits in ("" for the root itself).
    pub folder: String,
    pub bytes: f64,
    pub modified_unix_s: Option<f64>,
    pub kind: FileKind,
    /// Synced by OneDrive: recycling it also removes it from OneDrive.
    pub in_one_drive: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LargeScanMessage {
    Progress { files: u32, folder: UserFolder },
    /// Largest first. `skipped`: folders that couldn't be read, with the reason.
    Finished { files: Vec<LargeFile>, scanned: u32, skipped: Vec<String>, cancelled: bool },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RecycleOutcome {
    /// In the Recycle Bin; it can be restored from there.
    Recycled,
    /// It was already gone.
    Missing,
    /// Windows asked to delete it permanently (too big for the Recycle Bin) and the
    /// answer was no, so it's untouched.
    Declined,
    Failed { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RecycleResult {
    pub path: String,
    pub outcome: RecycleOutcome,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn freed_space_is_measured_not_estimated() {
        let space = |free: f64| Availability::Value(DriveSpace { mount: "C:".into(), total_bytes: 100.0, free_bytes: free });
        assert_eq!(CleanResult::measured(space(10.0), space(13.5), 0, Vec::new()).freed_bytes, Some(3.5));
        assert_eq!(CleanResult::measured(Availability::PermissionRequired, space(13.5), 0, Vec::new()).freed_bytes, None);
    }

    #[test]
    fn file_kinds_from_extensions() {
        assert_eq!(FileKind::of("Setup.EXE"), FileKind::Installer);
        assert_eq!(FileKind::of("holiday.mkv"), FileKind::Video);
        assert_eq!(FileKind::of("ubuntu.iso"), FileKind::DiskImage);
        assert_eq!(FileKind::of("no-extension"), FileKind::Other);
    }

    #[test]
    fn junk_kinds_are_camel_case() {
        assert_eq!(serde_json::to_value(JunkKind::DeliveryOptimization).unwrap(), "deliveryOptimization");
    }
}
