//! Diagnostic rules (M4). Each rule turns readings into one [`CheckResult`] and zero or more
//! findings. A finding can only be built through [`Draft::finish`], which refuses one without
//! evidence or without a corroborating signal, and computes confidence and priority (§6.2).

mod cleanup;
mod devices;
mod health;
mod perf;
mod system;

pub use cleanup::{unused_apps, UNUSED};
pub use devices::{advice_text, device_problems, feature_failures};
pub use health::{drives, thermal, ThermalInputs};
pub use perf::{cpu, disk, memory, PerfInputs, ProcFrame, Series};
pub use system::{power, restart, space, startup};

use fp_model::{ActionKind, Category, CheckResult, CheckStatus, Evidence, Finding, RepairPlanId, Severity};

use crate::config::EngineConfig;
use crate::fusion::{self, Signal};
use crate::scoring;

/// A finding before scoring.
pub struct Draft {
    pub id: String,
    pub category: Category,
    pub title: String,
    pub plain_summary: String,
    pub technical_detail: String,
    pub severity: Severity,
    pub evidence: Vec<Evidence>,
    pub impact: String,
    pub signals: Vec<Signal>,
    /// Share of the window the problem was present (1 for steady conditions such as low space).
    pub persistence: f64,
    pub user_impact: f64,
    /// The repair that fixes this, if FixPoint has one (M6). The Repair Centre still checks
    /// policy before offering it.
    pub fix: Option<RepairPlanId>,
}

impl Draft {
    pub fn finish(self, cfg: &EngineConfig) -> Result<Finding, String> {
        if self.evidence.is_empty() {
            return Err(format!("{}: a finding needs evidence", self.id));
        }
        let confidence = fusion::confidence(&self.signals, cfg.scoring.unavailable_penalty);
        if !(confidence > 0.0 && confidence <= 1.0) {
            return Err(format!("{}: no signal supports this finding", self.id));
        }
        let priority = scoring::priority(self.severity, confidence, self.persistence, self.user_impact, &cfg.scoring);
        Ok(Finding {
            id: self.id,
            category: self.category,
            title: self.title,
            plain_summary: self.plain_summary,
            technical_detail: self.technical_detail,
            severity: self.severity,
            confidence: confidence as f32,
            priority,
            evidence: self.evidence,
            impact: self.impact,
            action_kind: if self.fix.is_some() { ActionKind::Confirm } else { ActionKind::Manual },
            recommended: self.fix.into_iter().collect(),
        })
    }
}

/// One check's result and the findings it raised.
#[derive(Debug, Clone, PartialEq)]
pub struct RuleOutput {
    pub check: CheckResult,
    pub findings: Vec<Finding>,
}

/// Identity of a check, shared by its outcomes.
#[derive(Clone, Copy)]
pub struct CheckId {
    pub id: &'static str,
    pub title: &'static str,
    pub category: Category,
}

impl CheckId {
    fn result(self, status: CheckStatus) -> CheckResult {
        CheckResult { id: self.id.into(), title: self.title.into(), category: self.category, status }
    }

    pub fn passed(self, summary: impl Into<String>) -> RuleOutput {
        RuleOutput { check: self.result(CheckStatus::Passed { summary: summary.into() }), findings: Vec::new() }
    }

    pub fn unavailable(self, reason: impl Into<String>) -> RuleOutput {
        RuleOutput { check: self.result(CheckStatus::Unavailable { reason: reason.into() }), findings: Vec::new() }
    }

    /// Scores the drafts. One that can't be finished makes the check "unavailable" with the
    /// reason, instead of showing a finding without evidence.
    pub fn found(self, drafts: Vec<Draft>, cfg: &EngineConfig) -> RuleOutput {
        match drafts.into_iter().map(|d| d.finish(cfg)).collect::<Result<Vec<_>, _>>() {
            Ok(findings) if !findings.is_empty() => {
                let finding_ids = findings.iter().map(|f| f.id.clone()).collect();
                RuleOutput { check: self.result(CheckStatus::Found { finding_ids }), findings }
            }
            Ok(_) => self.unavailable("internal: a finding was expected but none was built"),
            Err(e) => self.unavailable(format!("internal: {e}")),
        }
    }
}

pub(crate) fn ev(signal: &str, observed: String, threshold: Option<String>, duration_s: Option<f64>, source: &str) -> Evidence {
    Evidence {
        signal: signal.into(),
        observed,
        threshold,
        duration_s: duration_s.map(|d| d.round().clamp(0.0, f64::from(u32::MAX)) as u32),
        source: source.into(),
    }
}

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

/// Bytes as GB the way Windows shows them (binary units, one decimal under 100).
pub(crate) fn gb(bytes: f64) -> String {
    let v = bytes / GIB;
    if v < 100.0 {
        format!("{v:.1} GB")
    } else {
        format!("{v:.0} GB")
    }
}

pub(crate) fn bytes_from_gb(v: f64) -> f64 {
    v * GIB
}

/// A share as a whole percentage. Clamped, so rounding error can't print "-0%".
pub(crate) fn pct(share: f64) -> String {
    format!("{:.0}%", (share * 100.0).clamp(0.0, 100.0))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fusion::SignalState;

    fn draft(evidence: Vec<Evidence>, signals: Vec<Signal>) -> Draft {
        Draft {
            id: "t".into(),
            category: Category::Storage,
            title: "t".into(),
            plain_summary: String::new(),
            technical_detail: String::new(),
            severity: Severity::Medium,
            evidence,
            impact: String::new(),
            signals,
            persistence: 1.0,
            user_impact: 0.5,
            fix: None,
        }
    }

    #[test]
    fn percentages_never_print_negative_zero() {
        assert_eq!(pct(-1e-17), "0%");
        assert_eq!(pct(0.124), "12%");
        assert_eq!(pct(1.0000001), "100%");
    }

    #[test]
    fn findings_need_evidence_and_a_signal() {
        let cfg = EngineConfig::embedded();
        let e = || vec![ev("s", "o".into(), None, Some(3.4), "src")];
        let fired = || vec![Signal::new("a", 0.9, SignalState::Fired)];
        assert!(draft(Vec::new(), fired()).finish(&cfg).is_err());
        assert!(draft(e(), vec![Signal::new("a", 0.9, SignalState::Quiet)]).finish(&cfg).is_err());
        let f = draft(e(), fired()).finish(&cfg).unwrap();
        assert!((f.confidence - 0.9).abs() < 1e-6);
        assert_eq!(f.evidence[0].duration_s, Some(3));
        let id = CheckId { id: "c", title: "c", category: Category::Storage };
        let out = id.found(vec![draft(Vec::new(), fired())], &cfg);
        assert!(out.findings.is_empty());
        assert!(matches!(out.check.status, CheckStatus::Unavailable { .. }));
    }

    #[test]
    fn units() {
        assert_eq!(gb(7.21 * GIB), "7.2 GB");
        assert_eq!(gb(476.9 * GIB), "477 GB");
        assert_eq!(pct(0.923), "92%");
    }
}
