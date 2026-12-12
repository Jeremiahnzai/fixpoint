//! Policy checks run before anything changes (§6.3, H2, H6). A refusal ends the run as
//! "not run" with the reason; nothing is executed.

use fp_model::helper::RESTARTABLE_SERVICES;
use fp_model::{PlanKind, RepairPlan, RepairPlanId, Risk};

/// The user's explicit "yes" from the ConfirmSheet, for exactly one plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Consent {
    pub plan: RepairPlanId,
}

/// Why a request was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Refusal {
    UnknownPlan(String),
    MissingTarget,
    UnexpectedTarget,
    BadTarget(String),
    /// High-risk work is guided only in v1 (H6).
    GuidedOnly,
    NoConsent,
    /// Consent was given for a different plan.
    ConsentMismatch,
}

impl Refusal {
    pub fn reason(&self) -> String {
        match self {
            Self::UnknownPlan(id) => format!("\"{id}\" isn't a repair FixPoint knows."),
            Self::MissingTarget => "This repair needs to know what to act on.".into(),
            Self::UnexpectedTarget => "This repair doesn't act on a single item.".into(),
            Self::BadTarget(why) => why.clone(),
            Self::GuidedOnly => "High-risk repairs are guided only; FixPoint won't run them itself.".into(),
            Self::NoConsent => "You haven't confirmed this repair, so nothing was changed.".into(),
            Self::ConsentMismatch => "The confirmation was for a different repair, so nothing was changed.".into(),
        }
    }
}

/// Parses a plan ID and checks its target's shape. Targets are looked up later; this only
/// rejects what can never be valid.
pub fn admit(id: &str) -> Result<(PlanKind, Option<String>), Refusal> {
    let (kind, target) = PlanKind::parse(id).ok_or_else(|| Refusal::UnknownPlan(id.to_owned()))?;
    match (kind.has_target(), target) {
        (true, None) | (true, Some("")) => return Err(Refusal::MissingTarget),
        (false, Some(_)) => return Err(Refusal::UnexpectedTarget),
        _ => {}
    }
    if let Some(t) = target {
        if t.len() > 64 || !t.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
            return Err(Refusal::BadTarget("That target isn't a valid key.".into()));
        }
        if kind == PlanKind::RestartService && !RESTARTABLE_SERVICES.contains(&t) {
            return Err(Refusal::BadTarget(format!("{t} isn't one of the services FixPoint may start.")));
        }
    }
    Ok((kind, target.map(str::to_owned)))
}

/// The plan may run only with consent for exactly this plan, and never above medium risk.
pub fn authorise(plan: &RepairPlan, consent: Option<&Consent>) -> Result<(), Refusal> {
    if plan.risk >= Risk::High {
        return Err(Refusal::GuidedOnly);
    }
    match consent {
        None => Err(Refusal::NoConsent),
        Some(c) if c.plan != plan.id => Err(Refusal::ConsentMismatch),
        Some(_) => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plans::{plan, Subject};

    #[test]
    fn rejects_bad_ids_and_targets() {
        assert_eq!(admit("format-c"), Err(Refusal::UnknownPlan("format-c".into())));
        assert_eq!(admit("enable-device"), Err(Refusal::MissingTarget));
        assert_eq!(admit("enable-device:"), Err(Refusal::MissingTarget));
        assert_eq!(admit("cleanup:C"), Err(Refusal::UnexpectedTarget));
        assert!(matches!(admit("restart-service:WinDefend"), Err(Refusal::BadTarget(_))));
        assert!(matches!(admit("enable-device:..\\x"), Err(Refusal::BadTarget(_))));
        assert!(matches!(admit("disable-startup:a b"), Err(Refusal::BadTarget(_))));
        assert_eq!(admit("restart-service:WlanSvc"), Ok((PlanKind::RestartService, Some("WlanSvc".into()))));
        assert_eq!(admit("cleanup"), Ok((PlanKind::Cleanup, None)));
    }

    #[test]
    fn consent_is_required_and_specific() {
        let subject = Subject { label: "x".into(), elevated: true };
        let mut p = plan(PlanKind::Cleanup, None, &subject);
        assert_eq!(authorise(&p, None), Err(Refusal::NoConsent));
        let other = Consent { plan: PlanKind::SystemFiles.id(None) };
        assert_eq!(authorise(&p, Some(&other)), Err(Refusal::ConsentMismatch));
        assert_eq!(authorise(&p, Some(&Consent { plan: p.id.clone() })), Ok(()));
        p.risk = Risk::High;
        assert_eq!(authorise(&p, Some(&Consent { plan: p.id.clone() })), Err(Refusal::GuidedOnly));
    }
}
