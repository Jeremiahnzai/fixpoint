//! Running a repair (spec §6.4, M6): plan IDs, offers, lifecycle phases, the messages a run
//! streams, and its result. Kept in memory for the session (H1).

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::{Evidence, Outcome, RepairPlan, RepairPlanId};

/// The repairs FixPoint can run, in the order the spec introduces them (M6). A plan ID is
/// the kind's slug, plus `:target` for the kinds that act on one thing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PlanKind {
    /// Start or restart one allowlisted, non-critical service. Target: the OS service name.
    RestartService,
    /// Turn a device back on. Target: the device key from the Drivers & Devices page.
    EnableDevice,
    /// Flush the DNS cache and renew network addresses.
    NetworkQuickFix,
    /// The OS's own disk cleanup with a fixed set of cache categories, never user folders.
    Cleanup,
    /// Switch one startup entry off, the way Task Manager does (reversible). Target: entry key.
    DisableStartup,
    /// DISM component-store repair, then System File Checker.
    SystemFiles,
    /// Switch a startup entry back on: the undo for [`PlanKind::DisableStartup`].
    EnableStartup,
    /// Install a driver update that passed every trust check (M7). Target: candidate key.
    UpdateDriver,
    /// Remove the driver package an update added, so Windows uses the previous driver again:
    /// the undo for [`PlanKind::UpdateDriver`]. Target: the same candidate key.
    RemoveDriver,
}

impl PlanKind {
    pub const ALL: [PlanKind; 9] = [
        Self::RestartService,
        Self::EnableDevice,
        Self::NetworkQuickFix,
        Self::Cleanup,
        Self::DisableStartup,
        Self::SystemFiles,
        Self::EnableStartup,
        Self::UpdateDriver,
        Self::RemoveDriver,
    ];

    pub fn slug(self) -> &'static str {
        match self {
            Self::RestartService => "restart-service",
            Self::EnableDevice => "enable-device",
            Self::NetworkQuickFix => "network-quick-fix",
            Self::Cleanup => "cleanup",
            Self::DisableStartup => "disable-startup",
            Self::SystemFiles => "system-files",
            Self::EnableStartup => "enable-startup",
            Self::UpdateDriver => "update-driver",
            Self::RemoveDriver => "remove-driver",
        }
    }

    pub fn has_target(self) -> bool {
        !matches!(self, Self::NetworkQuickFix | Self::Cleanup | Self::SystemFiles)
    }

    pub fn id(self, target: Option<&str>) -> RepairPlanId {
        match target {
            Some(t) => RepairPlanId(format!("{}:{t}", self.slug())),
            None => RepairPlanId(self.slug().to_owned()),
        }
    }

    /// `restart-service:WlanSvc` → (RestartService, Some("WlanSvc")). A kind that needs a
    /// target without one (or the reverse) is still parsed; policy rejects it later.
    pub fn parse(id: &str) -> Option<(PlanKind, Option<&str>)> {
        let (slug, target) = match id.split_once(':') {
            Some((s, t)) => (s, Some(t)),
            None => (id, None),
        };
        Self::ALL.iter().find(|k| k.slug() == slug).map(|&k| (k, target))
    }
}

/// Lifecycle phases (§6.4). Cancelling is allowed before `Running`; during `Running` only
/// on cancel-safe steps.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RepairPhase {
    Proposed,
    Consented,
    RecoveryCreated,
    Running,
    Verifying,
    Finished,
}

/// A repair the Repair Centre can offer right now.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepairOffer {
    pub plan: RepairPlan,
    /// What it acts on, in plain words ("WLAN AutoConfig", "Spotify"), if anything.
    pub target: Option<String>,
    /// Why it's offered: the finding it fixes, or what it's for.
    pub reason: String,
    pub finding_id: Option<String>,
    /// The user declined administrator permission earlier in this session (§6.3).
    pub requires_admin: bool,
    /// Set when it can't run on this device, with the reason (H8).
    pub unavailable: Option<String>,
}

/// A step-by-step guide for something FixPoint won't do itself (high risk, or not
/// automatable).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepairGuide {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub steps: Vec<String>,
    /// Why FixPoint doesn't do this itself.
    pub why_guided: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum StepState {
    Running,
    Done,
    Failed,
    Skipped,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LogLine {
    pub unix_ms: f64,
    pub text: String,
}

/// How a run ended. `Completed` always carries an outcome that came from verification.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RepairEnd {
    Completed { outcome: Outcome },
    /// Nothing was changed: a policy check or a precondition stopped it.
    NotRun { reason: String },
    /// Nothing was changed because administrator permission was declined (§6.3).
    NeedsAdmin { reason: String },
    Cancelled { reason: String },
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepairResult {
    pub plan_id: RepairPlanId,
    pub title: String,
    pub target: Option<String>,
    pub end: RepairEnd,
    /// One or two plain sentences about what happened.
    pub summary: String,
    /// The plan's diagnostic before and after, side by side (H7).
    pub before: Vec<Evidence>,
    pub after: Vec<Evidence>,
    /// The restore point or undo method, if one was made.
    pub recovery: Option<String>,
    /// A plan that reverses this one (offered in History), if there is one.
    pub undo: Option<RepairPlanId>,
    /// Windows asked for a restart to finish, even if the check already passes.
    pub restart_pending: bool,
    pub log: Vec<LogLine>,
    pub started_unix_ms: f64,
    pub duration_ms: u32,
}

/// What a running repair streams to the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RepairMessage {
    Phase { phase: RepairPhase },
    Step { step: String, state: StepState, detail: Option<String> },
    /// `percent` only when the tool reports one; never invented.
    Progress { step: String, percent: Option<f32>, text: String },
    Log { line: LogLine },
    /// The run is paused until the user answers (e.g. the restore point failed, H5).
    Decision { question: String },
    Finished { result: Box<RepairResult> },
}

/// Repair log settings (Settings → Logs). Off by default; the session's History is kept in
/// memory either way (H1).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LogConfig {
    pub enabled: bool,
    /// Days to keep log files, 1–90.
    pub retention_days: u16,
}

impl Default for LogConfig {
    fn default() -> Self {
        Self { enabled: false, retention_days: 14 }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct LogStatus {
    pub config: LogConfig,
    pub files: u32,
    pub bytes: f64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_ids_round_trip() {
        for k in PlanKind::ALL {
            let target = k.has_target().then_some("x:y");
            let id = k.id(target);
            assert_eq!(PlanKind::parse(&id.0), Some((k, target)), "{id:?}");
        }
        assert_eq!(PlanKind::parse("format-disk"), None);
        assert_eq!(PlanKind::parse("restart-service:WlanSvc"), Some((PlanKind::RestartService, Some("WlanSvc"))));
    }

    #[test]
    fn messages_are_tagged() {
        let m = RepairMessage::Progress { step: "sfc".into(), percent: Some(42.0), text: "Verification 42%".into() };
        assert_eq!(serde_json::to_value(&m).unwrap()["kind"], "progress");
        let e = RepairEnd::Completed { outcome: Outcome::Failed };
        assert_eq!(serde_json::to_value(&e).unwrap()["outcome"], "failed");
    }
}
