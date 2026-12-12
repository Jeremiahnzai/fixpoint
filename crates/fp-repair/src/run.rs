//! The orchestrator (§6.4): policy, consent, recovery, the action, verification and an
//! honest outcome, streamed to the UI as it happens.

use std::time::Instant;

use fp_model::helper::HelperRequest;
use fp_model::{LogLine, Outcome, PlanKind, RepairEnd, RepairMessage, RepairPhase, RepairPlan, RepairResult, RollbackMethod, StepState};

use crate::host::{ActionSink, HostError, Probe, RepairHost};
use crate::machine::{now_ms, Machine};
use crate::plans::{self, step};
use crate::policy::{self, Consent};
use crate::verify::{judge, ActionReport, CheckState, Reading};

/// The UI side of a run.
pub trait RunIo {
    fn emit(&mut self, msg: RepairMessage);
    /// Pauses the run until the user answers yes or no.
    fn decide(&mut self, question: &str) -> bool;
    fn cancel_requested(&self) -> bool;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    pub plan_id: String,
    pub consent: Option<Consent>,
}

const DECLINED: &str =
    "Administrator permission was declined, so nothing was changed. FixPoint keeps working read-only; you can try again any time.";

struct Runner<'a> {
    io: &'a mut dyn RunIo,
    machine: Machine,
    steps: Vec<fp_model::Step>,
    current: Option<String>,
    health_before: Option<Reading>,
    health_after: Option<Reading>,
    cancel_noted: bool,
}

impl Runner<'_> {
    fn log(&mut self, text: &str) {
        let line = self.machine.note(text);
        self.io.emit(RepairMessage::Log { line });
    }

    fn phase(&mut self, to: RepairPhase) {
        match self.machine.advance(to) {
            Ok(line) => {
                self.io.emit(RepairMessage::Phase { phase: to });
                self.io.emit(RepairMessage::Log { line });
            }
            Err(e) => self.log(&e),
        }
    }

    fn set_step(&mut self, id: &str, state: StepState, detail: Option<String>) {
        if state == StepState::Running {
            self.current = Some(id.to_owned());
        }
        self.io.emit(RepairMessage::Step { step: id.to_owned(), state, detail });
    }

    /// Ends the current step (if any) with `state`.
    fn end_step(&mut self, state: StepState, detail: Option<String>) {
        if let Some(id) = self.current.take() {
            self.io.emit(RepairMessage::Step { step: id, state, detail });
        }
    }

    /// True when the user asked to cancel and it's allowed now (§6.4).
    fn cancelled(&mut self, step_cancel_safe: bool) -> bool {
        if !self.io.cancel_requested() {
            return false;
        }
        if self.machine.can_cancel(step_cancel_safe) {
            return true;
        }
        if !self.cancel_noted {
            self.cancel_noted = true;
            self.log("This step can't be stopped safely, so it will finish first.");
        }
        false
    }
}

impl ActionSink for Runner<'_> {
    fn step(&mut self, id: &str) {
        if !self.steps.iter().any(|s| s.id == id) || self.current.as_deref() == Some(id) {
            return;
        }
        self.end_step(StepState::Done, None);
        self.set_step(id, StepState::Running, None);
    }

    fn progress(&mut self, percent: Option<f32>, text: &str) {
        let step = self.current.clone().unwrap_or_default();
        self.io.emit(RepairMessage::Progress { step, percent, text: text.to_owned() });
    }

    fn line(&mut self, text: &str) {
        self.log(text);
    }

    fn health(&mut self, stage: &str, healthy: Option<bool>, text: &str) {
        let state = match healthy {
            Some(true) => CheckState::Pass,
            Some(false) => CheckState::Fail,
            None => CheckState::Unknown,
        };
        let reading = Reading::new(state, "Component store (DISM)", text, "DISM health check");
        if stage == "before" {
            self.health_before = Some(reading);
        } else {
            self.health_after = Some(reading);
        }
    }
}

struct Ending {
    end: RepairEnd,
    summary: String,
    before: Option<Reading>,
    after: Option<Reading>,
    recovery: Option<String>,
    restart: bool,
}

impl Ending {
    fn early(end: RepairEnd, summary: String) -> Self {
        Self { end, summary, before: None, after: None, recovery: None, restart: false }
    }
}

fn not_run(reason: String) -> Ending {
    Ending::early(RepairEnd::NotRun { reason: reason.clone() }, reason)
}

fn cancelled(reason: &str) -> Ending {
    Ending::early(RepairEnd::Cancelled { reason: reason.into() }, reason.into())
}

fn needs_admin() -> Ending {
    Ending::early(RepairEnd::NeedsAdmin { reason: DECLINED.into() }, DECLINED.into())
}

fn restore_description(plan: &RepairPlan) -> String {
    let mut d = format!("FixPoint: {}", plan.title);
    d.truncate(d.char_indices().nth(64).map_or(d.len(), |(i, _)| i));
    d
}

/// Runs one repair from start to finish. Never panics on bad input: every refusal or
/// failure becomes an honest [`RepairEnd`].
pub fn run(req: &Request, host: &dyn RepairHost, io: &mut dyn RunIo) -> RepairResult {
    let started_unix_ms = now_ms();
    let clock = Instant::now();
    let mut r = Runner {
        io,
        machine: Machine::new(),
        steps: Vec::new(),
        current: None,
        health_before: None,
        health_after: None,
        cancel_noted: false,
    };
    r.io.emit(RepairMessage::Phase { phase: RepairPhase::Proposed });

    let mut plan_id = fp_model::RepairPlanId(req.plan_id.clone());
    let mut title = "Repair".to_owned();
    let mut label = None;
    let mut undo = None;
    let ending = match policy::admit(&req.plan_id) {
        Err(e) => not_run(e.reason()),
        Ok((kind, target)) => match host.resolve(kind, target.as_deref()) {
            Err(why) => not_run(why),
            Ok(t) => {
                let plan = plans::plan(kind, target.as_deref(), &t.subject);
                plan_id = plan.id.clone();
                title = plan.title.clone();
                label = kind.has_target().then(|| t.subject.label.clone());
                r.steps = plan.steps.clone();
                let ending = execute(&mut r, host, &plan, &t.action, &t.probe, req.consent.as_ref());
                let changed = matches!(ending.end, RepairEnd::Completed { outcome } if outcome != Outcome::Failed);
                undo = plans::undo(kind).filter(|_| changed).map(|u: PlanKind| u.id(target.as_deref()));
                ending
            }
        },
    };

    r.log(&ending.summary);
    if r.machine.phase() != RepairPhase::Finished {
        r.phase(RepairPhase::Finished);
    }
    let log: Vec<LogLine> = std::mem::take(&mut r.machine).into_log();
    let result = RepairResult {
        plan_id,
        title,
        target: label,
        end: ending.end,
        summary: ending.summary,
        before: ending.before.map(|b| vec![b.evidence]).unwrap_or_default(),
        after: ending.after.map(|a| vec![a.evidence]).unwrap_or_default(),
        recovery: ending.recovery,
        undo,
        restart_pending: ending.restart,
        log,
        started_unix_ms,
        duration_ms: u32::try_from(clock.elapsed().as_millis()).unwrap_or(u32::MAX),
    };
    r.io.emit(RepairMessage::Finished { result: Box::new(result.clone()) });
    result
}

fn execute(
    r: &mut Runner<'_>,
    host: &dyn RepairHost,
    plan: &RepairPlan,
    action: &HelperRequest,
    probe: &Probe,
    consent: Option<&Consent>,
) -> Ending {
    if let Err(e) = policy::authorise(plan, consent) {
        return not_run(e.reason());
    }
    r.phase(RepairPhase::Consented);
    if r.cancelled(true) {
        return cancelled("Cancelled before anything was changed.");
    }

    // Recovery first (H5).
    let recovery = if plans::needs_restore_point(plan) {
        r.set_step(step::RESTORE, StepState::Running, None);
        let req = HelperRequest::CreateRestorePoint { description: restore_description(plan) };
        match host.run(&req, true, r) {
            Err(HostError::ElevationDenied) => {
                r.end_step(StepState::Failed, Some("Administrator permission was declined".into()));
                return needs_admin();
            }
            Ok(rep) if rep.ok => {
                r.end_step(StepState::Done, Some(rep.detail.clone()));
                Some(rep.detail)
            }
            other => {
                let why = match other {
                    Ok(rep) => rep.detail,
                    Err(HostError::Failed(w)) => w,
                    Err(HostError::ElevationDenied) => String::new(),
                };
                r.end_step(StepState::Failed, Some(why.clone()));
                let question = format!("A restore point couldn't be created ({why}). Continue without one?");
                r.io.emit(RepairMessage::Decision { question: question.clone() });
                if !r.io.decide(&question) {
                    return cancelled("Stopped: you chose not to continue without a restore point. Nothing was changed.");
                }
                r.log("Continuing without a restore point, as you chose.");
                None
            }
        }
    } else {
        r.log("No restore point needed for a low-risk repair.");
        match &plan.rollback {
            RollbackMethod::Reversible { description } => Some(description.clone()),
            _ => None,
        }
    };
    r.phase(RepairPhase::RecoveryCreated);
    if r.cancelled(true) {
        let mut e = cancelled("Cancelled before the repair started. Nothing else was changed.");
        e.recovery = recovery;
        return e;
    }

    r.phase(RepairPhase::Running);
    let measured_before = *probe != Probe::ComponentStore;
    let before = if measured_before {
        r.set_step(step::READ, StepState::Running, None);
        let b = host.read(probe);
        r.end_step(StepState::Done, Some(b.evidence.observed.clone()));
        if r.cancelled(true) {
            let mut e = cancelled("Cancelled before the repair changed anything.");
            e.before = Some(b);
            e.recovery = recovery;
            return e;
        }
        Some(b)
    } else {
        None
    };

    let first = plan.steps.iter().find(|s| ![step::READ, step::RESTORE, step::VERIFY].contains(&s.id.as_str()));
    let first_id = if measured_before { first.map(|s| s.id.clone()) } else { Some(step::READ.to_owned()) };
    if let Some(id) = first_id {
        r.set_step(&id, StepState::Running, None);
    }
    let report = match host.run(action, plan.needs_elevation, r) {
        Err(HostError::ElevationDenied) => {
            r.end_step(StepState::Failed, Some("Administrator permission was declined".into()));
            let mut e = needs_admin();
            e.before = before;
            e.recovery = recovery;
            return e;
        }
        Err(HostError::Failed(why)) => ActionReport { ok: false, detail: why, restart: false },
        Ok(rep) => rep,
    };
    let state = if report.ok { StepState::Done } else { StepState::Failed };
    r.end_step(state, (!report.detail.is_empty()).then(|| report.detail.clone()));
    let _ = r.cancelled(false);

    r.phase(RepairPhase::Verifying);
    r.set_step(step::VERIFY, StepState::Running, None);
    let missing = |stage: &str| Reading::unknown("Component store (DISM)", format!("The helper didn't report the {stage} check"), "DISM health check");
    let (before, after) = if measured_before {
        (before.unwrap_or_else(|| missing("first")), host.read(probe))
    } else {
        (r.health_before.take().unwrap_or_else(|| missing("first")), r.health_after.take().unwrap_or_else(|| missing("final")))
    };
    r.end_step(StepState::Done, Some(after.evidence.observed.clone()));
    let j = judge(&before, &after, &report, &plan.verify.expectation);
    let mut summary = j.summary;
    if report.restart && j.outcome != Outcome::RestartRequired {
        summary.push_str(" Windows asks for a restart to finish.");
    }
    Ending {
        end: RepairEnd::Completed { outcome: j.outcome },
        summary,
        before: Some(before),
        after: Some(after),
        recovery,
        restart: report.restart,
    }
}
