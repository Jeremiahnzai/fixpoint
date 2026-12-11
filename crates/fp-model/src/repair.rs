use serde::{Deserialize, Serialize};
use specta::Type;

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(transparent)]
pub struct RepairPlanId(pub String);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Risk {
    Low,
    Medium,
    High,
}

/// A precondition that must hold before a plan may run.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Check {
    pub id: String,
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub title: String,
    /// Cancelling during `Running` is only allowed for cancel-safe steps (§6.4).
    pub cancel_safe: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum RestartNeed {
    None,
    Recommended,
    Required,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum RollbackMethod {
    /// Nothing to roll back (read-only or naturally reversible).
    None,
    RestorePoint,
    Reversible { description: String },
    Manual { instructions: String },
}

/// Which diagnostic to re-run after the repair, and what a pass looks like (H7).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct VerificationSpec {
    pub diagnostic_id: String,
    pub expectation: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct RepairPlan {
    pub id: RepairPlanId,
    pub title: String,
    pub risk: Risk,
    pub needs_elevation: bool,
    pub prerequisites: Vec<Check>,
    pub steps: Vec<Step>,
    pub side_effects: Vec<String>,
    pub restart: RestartNeed,
    pub rollback: RollbackMethod,
    pub verify: VerificationSpec,
}

/// Honest outcome labels (§6.4). `VerifiedFixed` is only reachable through verification;
/// that rule is enforced in `fp-repair` (M6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum Outcome {
    VerifiedFixed,
    Improved,
    RestartRequired,
    Failed,
    UnableToVerify,
    HardwareOrVendorNeeded,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plan_id_is_a_plain_string_on_the_wire() {
        let id = RepairPlanId("restart-service".into());
        assert_eq!(serde_json::to_string(&id).unwrap(), "\"restart-service\"");
    }

    #[test]
    fn risk_orders_low_to_high() {
        assert!(Risk::Low < Risk::Medium && Risk::Medium < Risk::High);
    }
}
