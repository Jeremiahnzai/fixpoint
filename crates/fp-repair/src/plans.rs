//! The plan catalogue (M6): what each repair does, its risk, steps, side effects, restart
//! need, how to undo it and how it's verified. Shown in full on the ConfirmSheet.

use fp_model::{Check, PlanKind, RepairPlan, RestartNeed, Risk, RollbackMethod, Step, VerificationSpec};

/// Step IDs shared with the helper's `step` events.
pub mod step {
    pub const READ: &str = "read";
    pub const RESTORE: &str = "restore";
    pub const ACT: &str = "act";
    pub const DNS: &str = "dns";
    pub const RENEW: &str = "renew";
    pub const DISM: &str = "dism";
    pub const SFC: &str = "sfc";
    /// The helper repeats the package checks just before installing a driver.
    pub const RECHECK: &str = "recheck";
    pub const VERIFY: &str = "verify";
}

fn s(id: &str, title: impl Into<String>, cancel_safe: bool) -> Step {
    Step { id: id.into(), title: title.into(), cancel_safe }
}

fn check(id: &str, description: impl Into<String>) -> Check {
    Check { id: id.into(), description: description.into() }
}

fn verify(diagnostic_id: &str, expectation: impl Into<String>) -> VerificationSpec {
    VerificationSpec { diagnostic_id: diagnostic_id.into(), expectation: expectation.into() }
}

/// What the plan acts on, as the user knows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Subject {
    pub label: String,
    /// Changing it needs administrator permission.
    pub elevated: bool,
}

/// The full plan for `kind` acting on `subject`.
pub fn plan(kind: PlanKind, target: Option<&str>, subject: &Subject) -> RepairPlan {
    let label = subject.label.as_str();
    let read = |t: &str| s(step::READ, t, true);
    let check_again = |t: &str| s(step::VERIFY, t, true);
    let (title, risk, prerequisites, steps, side_effects, restart, rollback, spec) = match kind {
        PlanKind::RestartService => (
            format!("Start {label}"),
            Risk::Low,
            vec![check("allowlisted", "It's one of the non-critical services FixPoint may start")],
            vec![read("Check the service"), s(step::ACT, "Start (or restart) the service", false), check_again("Check that it's running")],
            vec![format!("Anything that uses {label} pauses for a few seconds.")],
            RestartNeed::None,
            RollbackMethod::None,
            verify("service.running", format!("{label} is running")),
        ),
        PlanKind::EnableDevice => (
            format!("Turn {label} back on"),
            Risk::Low,
            vec![check("disabled", "The device is turned off (problem code 22)")],
            vec![read("Check the device"), s(step::ACT, "Turn the device on", false), check_again("Check the device again")],
            vec!["Windows loads the device's driver again; you may hear the connect sound.".into()],
            RestartNeed::None,
            RollbackMethod::Reversible { description: "Turn it off again in Device Manager.".into() },
            verify("device.state", "The device reports no problem"),
        ),
        PlanKind::NetworkQuickFix => (
            "Refresh network settings".into(),
            Risk::Low,
            Vec::new(),
            vec![
                read("Check internet access"),
                s(step::DNS, "Clear the DNS cache", false),
                s(step::RENEW, "Renew network addresses", false),
                check_again("Check internet access again"),
            ],
            vec!["Network connections drop for a few seconds while addresses are renewed.".into()],
            RestartNeed::None,
            RollbackMethod::None,
            verify("network.connectivity", "Windows reports internet access"),
        ),
        PlanKind::Cleanup => (
            "Clean up temporary system files".into(),
            Risk::Low,
            vec![check("preset", "Only FixPoint's fixed list of temporary-file and cache categories is selected")],
            vec![read("Measure free space"), s(step::ACT, "Run Windows Disk Cleanup with the preset", false), check_again("Measure free space again")],
            vec![
                "Removes temporary files, thumbnail and shader caches, old error reports and update delivery caches.".into(),
                "Never touches Downloads, the Recycle Bin, Documents or any other personal folder.".into(),
                "Disk Cleanup applies the same categories to every fixed drive, not only the system drive.".into(),
            ],
            RestartNeed::None,
            RollbackMethod::Manual { instructions: "Removed cache files can't be restored; Windows rebuilds caches when it needs them.".into() },
            verify("storage.free-space", "The system drive is no longer low on space"),
        ),
        PlanKind::DisableStartup => (
            format!("Stop {label} starting at sign-in"),
            Risk::Low,
            Vec::new(),
            vec![read("Check the startup entry"), s(step::ACT, "Switch the entry off", false), check_again("Check the entry again")],
            vec![format!("{label} no longer opens when you sign in. Nothing is uninstalled or deleted.")],
            RestartNeed::None,
            RollbackMethod::Reversible {
                description: "Switch it back on from History here, or in Task Manager under Startup apps.".into(),
            },
            verify("startup.entry", "The entry is switched off"),
        ),
        PlanKind::EnableStartup => (
            format!("Let {label} start at sign-in again"),
            Risk::Low,
            Vec::new(),
            vec![read("Check the startup entry"), s(step::ACT, "Switch the entry on", false), check_again("Check the entry again")],
            vec![format!("{label} opens again when you sign in.")],
            RestartNeed::None,
            RollbackMethod::Reversible { description: "Switch it off again from the Repair Centre.".into() },
            verify("startup.entry", "The entry is switched on"),
        ),
        PlanKind::SystemFiles => (
            "Repair Windows system files".into(),
            Risk::Medium,
            vec![check("restore-point", "A restore point is created first; if that fails, FixPoint asks before going on")],
            vec![
                s(step::RESTORE, "Create a restore point", false),
                s(step::READ, "Check the component store", false),
                s(step::DISM, "Repair the component store (DISM)", false),
                s(step::SFC, "Check and repair system files (System File Checker)", false),
                check_again("Check the component store again"),
            ],
            vec![
                "Takes 10 to 40 minutes and keeps the disk and processor busy.".into(),
                "DISM may download replacement files from Windows Update.".into(),
            ],
            RestartNeed::Recommended,
            RollbackMethod::RestorePoint,
            verify("system.component-store", "DISM reports the component store healthy"),
        ),
        PlanKind::UpdateDriver => (
            format!("Install {label}"),
            Risk::Medium,
            vec![
                check("trust-gate", "Every trust check passed after the download: source, download, device, processor, Windows build, newer version, file hashes and signature"),
                check("restore-point", "A restore point is created first; if that fails, FixPoint asks before going on"),
            ],
            vec![
                s(step::RESTORE, "Create a restore point", false),
                read("Check the installed driver"),
                s(step::RECHECK, "Check the package again: device, Windows build, file hashes and signature", true),
                s(step::ACT, "Install the driver (Windows PnP utility)", false),
                check_again("Check which driver the device uses"),
            ],
            vec![
                "The device stops for a moment while Windows switches drivers.".into(),
                "Windows may ask for a restart to finish.".into(),
                "The previous driver stays on the PC, so it can be put back.".into(),
            ],
            RestartNeed::Recommended,
            RollbackMethod::RestorePoint,
            verify("driver.version", "The device uses the new driver version"),
        ),
        PlanKind::RemoveDriver => (
            format!("Remove {label}"),
            Risk::Medium,
            vec![check("restore-point", "A restore point is created first; if that fails, FixPoint asks before going on")],
            vec![
                s(step::RESTORE, "Create a restore point", false),
                read("Check which driver the device uses"),
                s(step::ACT, "Remove the driver package FixPoint installed (Windows PnP utility)", false),
                check_again("Check which driver the device uses"),
            ],
            vec![
                "Windows switches the device back to the best remaining driver, usually the previous one.".into(),
                "The device stops for a moment, and Windows may ask for a restart.".into(),
            ],
            RestartNeed::Recommended,
            RollbackMethod::RestorePoint,
            verify("driver.package", "The device no longer uses the removed driver"),
        ),
    };
    let needs_elevation = match kind {
        PlanKind::DisableStartup | PlanKind::EnableStartup => subject.elevated,
        _ => true,
    };
    RepairPlan {
        id: kind.id(target),
        title,
        risk,
        needs_elevation,
        prerequisites,
        steps,
        side_effects,
        restart,
        rollback,
        verify: spec,
    }
}

/// The plan that reverses `kind`, where one exists.
pub fn undo(kind: PlanKind) -> Option<PlanKind> {
    match kind {
        PlanKind::DisableStartup => Some(PlanKind::EnableStartup),
        PlanKind::EnableStartup => Some(PlanKind::DisableStartup),
        PlanKind::UpdateDriver => Some(PlanKind::RemoveDriver),
        _ => None,
    }
}

/// Plans that need a recovery point first (H5): medium risk and above.
pub fn needs_restore_point(plan: &RepairPlan) -> bool {
    plan.risk >= Risk::Medium
}

#[cfg(test)]
mod tests {
    use super::*;

    fn subject() -> Subject {
        Subject { label: "Thing".into(), elevated: false }
    }

    #[test]
    fn every_plan_is_complete() {
        for kind in PlanKind::ALL {
            let target = kind.has_target().then_some("t");
            let p = plan(kind, target, &subject());
            assert_eq!(p.id, kind.id(target));
            assert!(!p.title.is_empty() && !p.side_effects.is_empty(), "{kind:?}");
            assert!(p.risk < Risk::High, "high-risk repairs are guided only (H6)");
            assert_eq!(p.steps.iter().filter(|s| s.id == step::VERIFY).count(), 1, "{kind:?} must verify (H7)");
            assert!(p.steps.last().is_some_and(|s| s.id == step::VERIFY));
            assert!(!p.verify.diagnostic_id.is_empty());
        }
    }

    #[test]
    fn only_medium_risk_needs_a_restore_point() {
        assert!(needs_restore_point(&plan(PlanKind::SystemFiles, None, &subject())));
        assert!(!needs_restore_point(&plan(PlanKind::Cleanup, None, &subject())));
        assert_eq!(plan(PlanKind::SystemFiles, None, &subject()).steps[0].id, step::RESTORE);
    }

    #[test]
    fn startup_entries_only_elevate_for_all_users() {
        assert!(!plan(PlanKind::DisableStartup, Some("s1"), &subject()).needs_elevation);
        let all_users = Subject { label: "Thing".into(), elevated: true };
        assert!(plan(PlanKind::DisableStartup, Some("s1"), &all_users).needs_elevation);
        assert!(plan(PlanKind::Cleanup, None, &subject()).needs_elevation);
        assert_eq!(undo(PlanKind::DisableStartup), Some(PlanKind::EnableStartup));
    }

    #[test]
    fn driver_plans_make_a_restore_point_and_pair_up() {
        for kind in [PlanKind::UpdateDriver, PlanKind::RemoveDriver] {
            let p = plan(kind, Some("d1"), &subject());
            assert!(needs_restore_point(&p) && p.needs_elevation, "{kind:?}");
            assert_eq!(p.steps[0].id, step::RESTORE);
        }
        assert!(plan(PlanKind::UpdateDriver, Some("d1"), &subject()).steps.iter().any(|s| s.id == step::RECHECK));
        assert_eq!(undo(PlanKind::UpdateDriver), Some(PlanKind::RemoveDriver));
        assert_eq!(undo(PlanKind::RemoveDriver), None, "putting a removed update back goes through the trust gate again");
    }
}
