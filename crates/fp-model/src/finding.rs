use serde::{Deserialize, Serialize};
use specta::Type;

use crate::RepairPlanId;

/// One piece of evidence behind a finding. A finding without evidence is not a finding.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Evidence {
    pub signal: String,
    pub observed: String,
    pub threshold: Option<String>,
    pub duration_s: Option<u32>,
    pub source: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Severity {
    Info,
    Low,
    Medium,
    High,
    Critical,
}

impl Severity {
    pub fn label(self) -> &'static str {
        match self {
            Self::Info => "Info",
            Self::Low => "Low",
            Self::Medium => "Medium",
            Self::High => "High",
            Self::Critical => "Critical",
        }
    }

    /// Internal 0–5 scale used by the scoring formula (§6.2): `priority = severity/5 × …`.
    /// 0 is reserved for "no finding"; Info is the lowest real severity.
    pub fn score(self) -> u8 {
        match self {
            Self::Info => 1,
            Self::Low => 2,
            Self::Medium => 3,
            Self::High => 4,
            Self::Critical => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Category {
    Performance,
    Storage,
    Memory,
    CpuGpu,
    Power,
    DriversDevices,
    SecurityPosture,
}

impl Category {
    /// Every category, in the order the UI and reports list them.
    pub const ALL: [Category; 7] = [
        Self::Performance,
        Self::Storage,
        Self::Memory,
        Self::CpuGpu,
        Self::Power,
        Self::DriversDevices,
        Self::SecurityPosture,
    ];

    /// Same wording as the UI (`lib/status.ts`).
    pub fn label(self) -> &'static str {
        match self {
            Self::Performance => "Performance",
            Self::Storage => "Storage",
            Self::Memory => "Memory",
            Self::CpuGpu => "CPU & GPU",
            Self::Power => "Power",
            Self::DriversDevices => "Drivers & devices",
            Self::SecurityPosture => "Security settings",
        }
    }
}

/// Category / overall grade (§6.2). Shown as a word, never as a percentage.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Grade {
    Healthy,
    Attention,
    Critical,
}

impl Grade {
    pub fn label(self) -> &'static str {
        match self {
            Self::Healthy => "Healthy",
            Self::Attention => "Attention",
            Self::Critical => "Critical",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum ActionKind {
    Automatic,
    Confirm,
    Manual,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Finding {
    pub id: String,
    pub category: Category,
    pub title: String,
    pub plain_summary: String,
    pub technical_detail: String,
    pub severity: Severity,
    /// 0..=1
    pub confidence: f32,
    pub priority: f32,
    pub evidence: Vec<Evidence>,
    pub impact: String,
    pub recommended: Vec<RepairPlanId>,
    pub action_kind: ActionKind,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn severity_scores_are_ordered_and_bounded() {
        let all = [
            Severity::Info,
            Severity::Low,
            Severity::Medium,
            Severity::High,
            Severity::Critical,
        ];
        let scores: Vec<u8> = all.iter().map(|s| s.score()).collect();
        assert!(scores.windows(2).all(|w| w[0] < w[1]));
        assert!(scores.iter().all(|s| (1..=5).contains(s)));
    }

    #[test]
    fn uses_camel_case_on_the_wire() {
        assert_eq!(
            serde_json::to_string(&Category::DriversDevices).unwrap(),
            "\"driversDevices\""
        );
        let e = Evidence {
            signal: "cpu".into(),
            observed: "92%".into(),
            threshold: Some("85%".into()),
            duration_s: Some(60),
            source: "sysinfo".into(),
        };
        let v = serde_json::to_value(&e).unwrap();
        assert_eq!(v["durationS"], 60);
    }
}
