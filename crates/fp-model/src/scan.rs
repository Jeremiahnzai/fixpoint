//! Scans, their streamed messages and the finished report (spec §6.1, §6.2, M4).

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{Category, DeviceInfo, Finding, Grade};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScanKind {
    /// Samples performance for 10 s.
    Quick,
    /// Samples performance for 30 s, long enough to judge disk activity too.
    Full,
}

impl ScanKind {
    /// Seconds of live sampling at 2 Hz (§6.1).
    pub fn sample_window_s(self) -> u32 {
        match self {
            Self::Quick => 10,
            Self::Full => 30,
        }
    }
}

/// The stages of a scan, in the order they run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ScanStage {
    SystemInfo,
    Storage,
    Startup,
    PowerRestart,
    /// Device list, problem codes and feature dependency graphs (M5).
    Devices,
    Performance,
    Scoring,
}

impl ScanStage {
    pub const ALL: [ScanStage; 7] = [
        Self::SystemInfo,
        Self::Storage,
        Self::Startup,
        Self::PowerRestart,
        Self::Devices,
        Self::Performance,
        Self::Scoring,
    ];
}

/// What one check concluded. Every check appears in the report, passed or not.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CheckStatus {
    /// Nothing wrong; `summary` says what was measured.
    Passed { summary: String },
    /// Raised one or more findings.
    Found {
        #[serde(rename = "findingIds")]
        finding_ids: Vec<String>,
    },
    /// Couldn't be checked, and why. Never counted as healthy.
    Unavailable { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CheckResult {
    pub id: String,
    pub title: String,
    pub category: Category,
    pub status: CheckStatus,
}

/// A category's grade, or why it has none.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum CategoryStatus {
    Graded { grade: Grade, reasons: Vec<String> },
    NotChecked { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct CategoryResult {
    pub category: Category,
    pub status: CategoryStatus,
}

/// What most likely slows the PC down right now (§6.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Bottleneck {
    Cpu,
    Memory,
    Storage,
    ThermalPower,
    StartupLoad,
}

/// A finished scan. Kept in memory only (H1); gone when the app closes.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct ScanReport {
    pub kind: ScanKind,
    /// Unix time in milliseconds.
    pub started_unix_ms: f64,
    pub duration_ms: u32,
    /// Seconds of performance data the rules looked at (scan samples plus recent history).
    pub sampled_s: u32,
    /// Highest priority first.
    pub findings: Vec<Finding>,
    pub checks: Vec<CheckResult>,
    /// One entry per category, in a fixed order.
    pub categories: Vec<CategoryResult>,
    /// Worst graded category; `None` if no category could be graded.
    pub overall: Option<Grade>,
    /// The reasons behind `overall`, most important first.
    pub overall_reasons: Vec<String>,
    pub bottleneck: Option<Bottleneck>,
    pub device: DeviceInfo,
}

/// What a scan's channel carries, at most a few messages per second.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ScanMessage {
    Started {
        scan: ScanKind,
        stages: Vec<ScanStage>,
        #[serde(rename = "expectedMs")]
        expected_ms: u32,
    },
    StageStarted { stage: ScanStage },
    /// `note` explains a stage that could only partly run.
    StageDone { stage: ScanStage, note: Option<String> },
    Progress {
        #[serde(rename = "elapsedMs")]
        elapsed_ms: u32,
        percent: f32,
    },
    Finding { finding: Finding },
    Finished { report: Box<ScanReport> },
    Cancelled,
    Failed { reason: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ReportFormat {
    Html,
    Markdown,
    Text,
}

impl ReportFormat {
    pub fn extension(self) -> &'static str {
        match self {
            Self::Html => "html",
            Self::Markdown => "md",
            Self::Text => "txt",
        }
    }
}

/// What a report hides. Everything is hidden unless the user turns it off.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Redaction {
    /// Computer name and the signed-in user's name.
    pub names: bool,
    /// Serial numbers and hardware IDs.
    pub serials: bool,
    /// File and folder paths.
    pub paths: bool,
    /// Network adapter names, Wi-Fi network names, IP and MAC addresses.
    pub network: bool,
    /// Nearby Wi-Fi networks (other people's): left out of the report altogether.
    pub nearby_wifi: bool,
}

impl Default for Redaction {
    fn default() -> Self {
        Self { names: true, serials: true, paths: true, network: true, nearby_wifi: true }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum ExportOutcome {
    Saved { path: String },
    /// The user closed the save dialog.
    Cancelled,
    /// No scan has finished in this session.
    NoReport,
    Failed { reason: String },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redaction_hides_everything_by_default() {
        let r = Redaction::default();
        assert!(r.names && r.serials && r.paths && r.network);
    }

    #[test]
    fn windows_match_the_spec() {
        assert_eq!(ScanKind::Quick.sample_window_s(), 10);
        assert_eq!(ScanKind::Full.sample_window_s(), 30);
    }

    #[test]
    fn messages_are_tagged() {
        let m = ScanMessage::Progress { elapsed_ms: 500, percent: 5.0 };
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["kind"], "progress");
        assert_eq!(v["elapsedMs"], 500);
        let s = CheckStatus::Unavailable { reason: "x".into() };
        assert_eq!(serde_json::to_value(&s).unwrap()["kind"], "unavailable");
        let f = CheckStatus::Found { finding_ids: vec!["a".into()] };
        assert_eq!(serde_json::to_value(&f).unwrap()["findingIds"][0], "a");
        let st = ScanMessage::Started { scan: ScanKind::Quick, stages: vec![], expected_ms: 1 };
        assert_eq!(serde_json::to_value(&st).unwrap()["expectedMs"], 1);
    }
}
