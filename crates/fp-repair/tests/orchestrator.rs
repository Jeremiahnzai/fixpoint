//! The orchestrator against a fake host (§11): policy rejection, consent missing,
//! elevation denied, cancellation, partial failure, restart-required and rollback.
//! Nothing here touches the real machine.

use std::collections::VecDeque;
use std::sync::Mutex;

use fp_model::helper::HelperRequest;
use fp_model::{Outcome, PlanKind, RepairEnd, RepairMessage, RepairPhase, StepState};
use fp_repair::plans::Subject;
use fp_repair::{run, ActionReport, ActionSink, CheckState, Consent, HostError, Probe, Reading, RepairHost, Request, RunIo, Target};

/// A pretend PC with one problem that a successful action fixes.
struct Fake {
    fixed: Mutex<bool>,
    /// What each helper run returns, in order; `None` means "succeeds and fixes it".
    script: Mutex<VecDeque<Result<ActionReport, HostError>>>,
    calls: Mutex<Vec<String>>,
    /// Health events the system-files action reports (before, after).
    health: (Option<bool>, Option<bool>),
}

impl Fake {
    fn new() -> Self {
        Self { fixed: Mutex::new(false), script: Mutex::new(VecDeque::new()), calls: Mutex::new(Vec::new()), health: (Some(false), Some(true)) }
    }

    fn then(self, r: Result<ActionReport, HostError>) -> Self {
        self.script.lock().unwrap().push_back(r);
        self
    }

    fn calls(&self) -> Vec<String> {
        self.calls.lock().unwrap().clone()
    }
}

fn ok(detail: &str) -> ActionReport {
    ActionReport { ok: true, detail: detail.into(), restart: false }
}

impl RepairHost for Fake {
    fn resolve(&self, kind: PlanKind, target: Option<&str>) -> Result<Target, String> {
        let subject = Subject { label: "Thing".into(), elevated: true };
        let (action, probe) = match kind {
            PlanKind::Cleanup => (HelperRequest::Cleanup { drive: "C:".into() }, Probe::FreeSpace),
            PlanKind::SystemFiles => (HelperRequest::SystemFiles, Probe::ComponentStore),
            PlanKind::RestartService => (HelperRequest::RestartService { name: "WlanSvc".into() }, Probe::Service("WlanSvc".into())),
            PlanKind::DisableStartup | PlanKind::EnableStartup => {
                let on = kind == PlanKind::EnableStartup;
                (
                    HelperRequest::SetStartup { sub: "Run".into(), value: "App".into(), enabled: on, machine: true },
                    Probe::Startup { key: target.unwrap_or_default().into(), want_on: on },
                )
            }
            _ => return Err("not in this fake".into()),
        };
        Ok(Target { subject, action, probe })
    }

    fn read(&self, probe: &Probe) -> Reading {
        let fixed = *self.fixed.lock().unwrap();
        let state = match probe {
            // `fixed` means "switched off"; the entry starts on.
            Probe::Startup { want_on, .. } => {
                if fixed != *want_on {
                    CheckState::Pass
                } else {
                    CheckState::Fail
                }
            }
            _ if fixed => CheckState::Pass,
            _ => CheckState::Fail,
        };
        Reading::new(state, "signal", format!("{state:?}"), "fake")
    }

    fn startup_targets(&self) -> Result<Vec<(String, String)>, String> {
        Ok(vec![("s1".into(), "App".into())])
    }

    fn run(&self, action: &HelperRequest, _elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        self.calls.lock().unwrap().push(action.action_id().into());
        let scripted = self.script.lock().unwrap().pop_front();
        if matches!(action, HelperRequest::SystemFiles) {
            sink.health("before", self.health.0, "before");
            sink.step("dism");
            sink.progress(Some(50.0), "Repairing 50%");
            sink.step("sfc");
            sink.health("after", self.health.1, "after");
        }
        let r = scripted.unwrap_or_else(|| Ok(ok("done")));
        if let (Ok(rep), false) = (&r, matches!(action, HelperRequest::CreateRestorePoint { .. })) {
            if rep.ok {
                let mut f = self.fixed.lock().unwrap();
                *f = match action {
                    HelperRequest::SetStartup { enabled, .. } => !enabled,
                    _ => true,
                };
            }
        }
        r
    }
}

#[derive(Default)]
struct Io {
    messages: Vec<RepairMessage>,
    answer: bool,
    asked: Vec<String>,
    cancel_always: bool,
    cancel_on_step: Option<&'static str>,
    cancel_now: bool,
}

impl RunIo for Io {
    fn emit(&mut self, msg: RepairMessage) {
        if let (Some(step), RepairMessage::Step { step: s, state: StepState::Running, .. }) = (self.cancel_on_step, &msg) {
            if s == step {
                self.cancel_now = true;
            }
        }
        self.messages.push(msg);
    }

    fn decide(&mut self, question: &str) -> bool {
        self.asked.push(question.into());
        self.answer
    }

    fn cancel_requested(&self) -> bool {
        self.cancel_always || self.cancel_now
    }
}

impl Io {
    fn phases(&self) -> Vec<RepairPhase> {
        self.messages
            .iter()
            .filter_map(|m| match m {
                RepairMessage::Phase { phase } => Some(*phase),
                _ => None,
            })
            .collect()
    }
}

fn consented(id: &str) -> Request {
    Request { plan_id: id.into(), consent: Some(Consent { plan: fp_model::RepairPlanId(id.into()) }) }
}

fn outcome(end: &RepairEnd) -> Option<Outcome> {
    match end {
        RepairEnd::Completed { outcome } => Some(*outcome),
        _ => None,
    }
}

#[test]
fn a_successful_repair_is_verified_with_before_and_after() {
    let host = Fake::new();
    let mut io = Io::default();
    let r = run(&consented("restart-service:WlanSvc"), &host, &mut io);
    assert_eq!(outcome(&r.end), Some(Outcome::VerifiedFixed), "{r:?}");
    assert_eq!((r.before.len(), r.after.len()), (1, 1));
    assert_eq!(r.before[0].observed, "Fail");
    assert_eq!(r.after[0].observed, "Pass");
    use RepairPhase::*;
    assert_eq!(io.phases(), [Proposed, Consented, RecoveryCreated, Running, Verifying, Finished]);
    assert!(matches!(io.messages.last(), Some(RepairMessage::Finished { .. })));
    assert_eq!(r.log.iter().filter(|l| l.text == "Verifying").count(), 1, "transitions are logged");
}

#[test]
fn policy_rejection_runs_nothing() {
    for id in ["format-disk", "restart-service:WinDefend", "cleanup:C", "enable-device"] {
        let host = Fake::new();
        let mut io = Io::default();
        let r = run(&consented(id), &host, &mut io);
        assert!(matches!(r.end, RepairEnd::NotRun { .. }), "{id}: {:?}", r.end);
        assert!(host.calls().is_empty(), "{id}");
    }
}

#[test]
fn missing_consent_runs_nothing() {
    let host = Fake::new();
    let mut io = Io::default();
    let r = run(&Request { plan_id: "cleanup".into(), consent: None }, &host, &mut io);
    assert!(matches!(r.end, RepairEnd::NotRun { .. }));
    assert!(host.calls().is_empty());
    let wrong = Request { plan_id: "cleanup".into(), consent: Some(Consent { plan: PlanKind::SystemFiles.id(None) }) };
    assert!(matches!(run(&wrong, &host, &mut Io::default()).end, RepairEnd::NotRun { .. }));
    assert!(host.calls().is_empty());
}

#[test]
fn declined_elevation_degrades_gracefully() {
    let host = Fake::new().then(Err(HostError::ElevationDenied));
    let mut io = Io::default();
    let r = run(&consented("cleanup"), &host, &mut io);
    assert!(matches!(r.end, RepairEnd::NeedsAdmin { .. }), "{:?}", r.end);
    assert!(r.summary.contains("nothing was changed"), "{}", r.summary);
    assert_eq!(r.undo, None);
    assert!(io.messages.iter().any(|m| matches!(m, RepairMessage::Step { state: StepState::Failed, .. })));
}

#[test]
fn cancelling_before_running_changes_nothing() {
    let host = Fake::new();
    let mut io = Io { cancel_always: true, ..Io::default() };
    let r = run(&consented("cleanup"), &host, &mut io);
    assert!(matches!(r.end, RepairEnd::Cancelled { .. }));
    assert!(host.calls().is_empty());
    assert!(!io.phases().contains(&RepairPhase::Running));
}

#[test]
fn cancelling_during_an_unsafe_step_waits_for_it_and_still_verifies() {
    let host = Fake::new();
    let mut io = Io { cancel_on_step: Some("act"), ..Io::default() };
    let r = run(&consented("cleanup"), &host, &mut io);
    assert_eq!(outcome(&r.end), Some(Outcome::VerifiedFixed));
    assert!(r.log.iter().any(|l| l.text.contains("can't be stopped safely")));
}

#[test]
fn partial_failure_is_reported_as_failed_not_fixed() {
    let host = Fake::new().then(Ok(ActionReport { ok: false, detail: "Disk Cleanup exited with code 5".into(), restart: false }));
    let mut io = Io::default();
    let r = run(&consented("cleanup"), &host, &mut io);
    assert_eq!(outcome(&r.end), Some(Outcome::Failed));
    assert!(r.summary.contains("code 5"), "{}", r.summary);
    assert!(io.messages.iter().any(|m| matches!(m, RepairMessage::Step { step, state: StepState::Failed, .. } if step == "act")));
}

#[test]
fn restart_required_when_windows_says_so_and_the_check_still_fails() {
    let mut host = Fake::new().then(Ok(ok("restore point 7"))).then(Ok(ActionReport { ok: true, detail: "Repaired; restart needed".into(), restart: true }));
    host.health = (Some(false), Some(false));
    let mut io = Io::default();
    let r = run(&consented("system-files"), &host, &mut io);
    assert_eq!(outcome(&r.end), Some(Outcome::RestartRequired), "{r:?}");
    assert_eq!(host.calls(), ["create-restore-point", "system-files"]);
    assert_eq!(r.recovery.as_deref(), Some("restore point 7"));
    assert!(io.messages.iter().any(|m| matches!(m, RepairMessage::Progress { step, percent: Some(_), .. } if step == "dism")));
}

#[test]
fn system_files_are_verified_by_the_helpers_health_checks() {
    let host = Fake::new();
    let r = run(&consented("system-files"), &host, &mut Io::default());
    assert_eq!(outcome(&r.end), Some(Outcome::VerifiedFixed));
    let mut healthy_before = Fake::new();
    healthy_before.health = (Some(true), Some(true));
    let r = run(&consented("system-files"), &healthy_before, &mut Io::default());
    assert_eq!(outcome(&r.end), Some(Outcome::UnableToVerify), "nothing was wrong before");
}

#[test]
fn a_failed_restore_point_asks_before_continuing() {
    let host = Fake::new().then(Ok(ActionReport { ok: false, detail: "System Protection is off".into(), restart: false }));
    let mut io = Io { answer: false, ..Io::default() };
    let r = run(&consented("system-files"), &host, &mut io);
    assert!(matches!(r.end, RepairEnd::Cancelled { .. }));
    assert_eq!(io.asked.len(), 1);
    assert!(io.asked[0].contains("System Protection is off"));
    assert_eq!(host.calls(), ["create-restore-point"], "nothing after the refused restore point");
    assert!(io.messages.iter().any(|m| matches!(m, RepairMessage::Decision { .. })));

    let host = Fake::new().then(Ok(ActionReport { ok: false, detail: "off".into(), restart: false }));
    let mut io = Io { answer: true, ..Io::default() };
    let r = run(&consented("system-files"), &host, &mut io);
    assert_eq!(outcome(&r.end), Some(Outcome::VerifiedFixed));
    assert_eq!(r.recovery, None);
}

#[test]
fn a_reversible_repair_can_be_rolled_back_and_the_undo_is_verified() {
    let host = Fake::new();
    let r = run(&consented("disable-startup:s1"), &host, &mut Io::default());
    assert_eq!(outcome(&r.end), Some(Outcome::VerifiedFixed));
    let undo = r.undo.expect("disabling a startup entry can be undone");
    assert_eq!(undo.0, "enable-startup:s1");
    let back = run(&consented(&undo.0), &host, &mut Io::default());
    assert_eq!(outcome(&back.end), Some(Outcome::VerifiedFixed), "{back:?}");
    assert_eq!(back.after[0].observed, "Pass");
    assert_eq!(back.undo.map(|u| u.0), Some("disable-startup:s1".into()));
}

#[test]
fn offers_follow_findings_and_list_every_startup_entry() {
    let mut f = fp_model::Finding {
        id: "startup.many-apps".into(),
        category: fp_model::Category::Performance,
        title: "12 apps start when you sign in".into(),
        plain_summary: String::new(),
        technical_detail: String::new(),
        severity: fp_model::Severity::Low,
        confidence: 0.8,
        priority: 0.5,
        evidence: Vec::new(),
        impact: String::new(),
        recommended: vec![PlanKind::DisableStartup.id(None)],
        action_kind: fp_model::ActionKind::Confirm,
    };
    let host = Fake::new();
    let list = fp_repair::offers(&host, std::slice::from_ref(&f), false);
    assert_eq!(list[0].plan.id.0, "disable-startup:s1");
    assert_eq!(list[0].finding_id.as_deref(), Some("startup.many-apps"));
    assert_eq!(list.iter().filter(|o| o.plan.id.0 == "disable-startup:s1").count(), 1, "no duplicates");
    let net = list.iter().find(|o| o.plan.id.0 == "network-quick-fix").expect("listed");
    assert!(net.unavailable.is_some(), "the fake can't resolve it, so it says why (H8)");
    f.recommended.clear();
    let declined = fp_repair::offers(&host, &[f], true);
    assert!(declined.iter().filter(|o| o.unavailable.is_none()).all(|o| o.requires_admin));
}
