//! Verification (H7): every repair re-reads its diagnostic, and the outcome comes from
//! comparing the reading before with the reading after.
//!
//! `Outcome::VerifiedFixed` can only be produced by [`fixed`], which needs a [`Verified`]
//! proof. The only way to get one is [`Verified::check`], which demands a failing reading
//! before and a passing one after. Its field is private, so no other code can make one:
//!
//! ```compile_fail
//! let forged = fp_repair::Verified { _proof: () };
//! ```
//!
//! `tests/verified_fixed_only_here.rs` checks that no other source file names the variant.

use fp_model::{Evidence, Outcome};

/// What one reading of a diagnostic says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CheckState {
    /// The diagnostic passes.
    Pass,
    /// The problem the plan targets is present.
    Fail,
    /// It fails for a reason this repair can't change (a driver or hardware fault).
    Blocked,
    /// It couldn't be read.
    Unknown,
}

/// One reading of a plan's diagnostic, with the evidence shown in the Outcome card.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub state: CheckState,
    pub evidence: Evidence,
    /// A measured amount where "more is better" (free bytes, connectivity level), so a
    /// repair that helps without fully passing can be called `Improved`.
    pub amount: Option<f64>,
}

impl Reading {
    pub fn new(state: CheckState, signal: &str, observed: impl Into<String>, source: &str) -> Self {
        Self {
            state,
            evidence: Evidence {
                signal: signal.into(),
                observed: observed.into(),
                threshold: None,
                duration_s: None,
                source: source.into(),
            },
            amount: None,
        }
    }

    pub fn unknown(signal: &str, why: impl Into<String>, source: &str) -> Self {
        Self::new(CheckState::Unknown, signal, why, source)
    }

    pub fn with_amount(mut self, amount: f64) -> Self {
        self.amount = Some(amount);
        self
    }

    pub fn with_threshold(mut self, threshold: impl Into<String>) -> Self {
        self.evidence.threshold = Some(threshold.into());
        self
    }
}

/// Proof that a diagnostic failed before the repair and passes after it.
#[derive(Debug)]
pub struct Verified {
    _proof: (),
}

impl Verified {
    /// The only constructor.
    pub fn check(before: &Reading, after: &Reading) -> Option<Verified> {
        (before.state == CheckState::Fail && after.state == CheckState::Pass).then_some(Verified { _proof: () })
    }
}

/// The only way to produce `VerifiedFixed`.
pub fn fixed(_proof: Verified) -> Outcome {
    Outcome::VerifiedFixed
}

/// What the action itself reported.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActionReport {
    /// Every step of the action succeeded.
    pub ok: bool,
    pub detail: String,
    /// The OS said a restart is needed to finish.
    pub restart: bool,
}

/// An outcome and the plain sentence that explains it.
#[derive(Debug, Clone, PartialEq)]
pub struct Judgement {
    pub outcome: Outcome,
    pub summary: String,
}

fn judgement(outcome: Outcome, summary: impl Into<String>) -> Judgement {
    Judgement { outcome, summary: summary.into() }
}

/// Compares the readings (§6.4). The action's own report never makes a repair "fixed";
/// only the after reading can.
pub fn judge(before: &Reading, after: &Reading, action: &ActionReport, expectation: &str) -> Judgement {
    if let Some(proof) = Verified::check(before, after) {
        let note = if action.ok { "" } else { " One step reported a problem, but the check now passes." };
        return judgement(fixed(proof), format!("Fixed and verified: {}.{note}", expectation.trim_end_matches('.')));
    }
    if action.restart && after.state != CheckState::Pass {
        return judgement(Outcome::RestartRequired, "Windows needs a restart to finish this repair. Check again after restarting.");
    }
    match (before.state, after.state) {
        (_, CheckState::Unknown) => judgement(Outcome::UnableToVerify, "The check couldn't be read after the repair, so FixPoint can't say whether it worked."),
        (_, CheckState::Blocked) => judgement(
            Outcome::HardwareOrVendorNeeded,
            "The check still fails for a reason this repair can't change. The device maker's driver or support is needed.",
        ),
        (CheckState::Pass, CheckState::Pass) => judgement(
            Outcome::UnableToVerify,
            "The check already passed before the repair, so there was nothing for FixPoint to verify.",
        ),
        (_, CheckState::Pass) => judgement(
            Outcome::UnableToVerify,
            "The check passes now, but it couldn't be read before the repair, so FixPoint can't say the repair fixed it.",
        ),
        (_, CheckState::Fail) => match (before.amount, after.amount) {
            (Some(b), Some(a)) if a > b => judgement(Outcome::Improved, "Better than before, but the check doesn't pass yet."),
            _ if !action.ok => judgement(Outcome::Failed, format!("The repair didn't work: {}", action.detail)),
            _ => judgement(Outcome::Failed, "The repair ran, but the check still fails."),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use CheckState::*;

    fn r(state: CheckState) -> Reading {
        Reading::new(state, "s", "o", "src")
    }

    fn ok() -> ActionReport {
        ActionReport { ok: true, detail: String::new(), restart: false }
    }

    fn outcome(before: CheckState, after: CheckState, action: &ActionReport) -> Outcome {
        judge(&r(before), &r(after), action, "it works").outcome
    }

    #[test]
    fn verified_fixed_needs_fail_then_pass() {
        assert_eq!(outcome(Fail, Pass, &ok()), Outcome::VerifiedFixed);
        for before in [Pass, Blocked, Unknown] {
            assert_ne!(outcome(before, Pass, &ok()), Outcome::VerifiedFixed, "{before:?}");
        }
        for after in [Fail, Blocked, Unknown] {
            for before in [Pass, Fail, Blocked, Unknown] {
                assert_ne!(outcome(before, after, &ok()), Outcome::VerifiedFixed, "{before:?} → {after:?}");
            }
        }
        assert!(Verified::check(&r(Pass), &r(Pass)).is_none());
    }

    #[test]
    fn honest_labels() {
        let failed = ActionReport { ok: false, detail: "access denied".into(), restart: false };
        assert_eq!(outcome(Fail, Fail, &failed), Outcome::Failed);
        assert!(judge(&r(Fail), &r(Fail), &failed, "x").summary.contains("access denied"));
        assert_eq!(outcome(Fail, Fail, &ok()), Outcome::Failed);
        assert_eq!(outcome(Pass, Pass, &ok()), Outcome::UnableToVerify);
        assert_eq!(outcome(Fail, Unknown, &ok()), Outcome::UnableToVerify);
        assert_eq!(outcome(Fail, Blocked, &ok()), Outcome::HardwareOrVendorNeeded);
        let restart = ActionReport { ok: true, detail: String::new(), restart: true };
        assert_eq!(outcome(Fail, Fail, &restart), Outcome::RestartRequired);
        assert_eq!(outcome(Fail, Pass, &restart), Outcome::VerifiedFixed);
        let more = judge(&r(Fail).with_amount(1.0), &r(Fail).with_amount(2.0), &ok(), "x");
        assert_eq!(more.outcome, Outcome::Improved);
        let less = judge(&r(Fail).with_amount(2.0), &r(Fail).with_amount(2.0), &ok(), "x");
        assert_eq!(less.outcome, Outcome::Failed);
    }
}
