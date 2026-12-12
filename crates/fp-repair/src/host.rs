//! What the orchestrator needs from the machine: resolving a target, reading a diagnostic
//! and running one allowlisted helper action. Tests use a fake; the app uses
//! [`crate::SystemHost`].

use fp_model::helper::{HelperEvent, HelperRequest};
use fp_model::PlanKind;

use crate::plans::Subject;
use crate::verify::{ActionReport, Reading};

/// Which diagnostic a plan re-runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Probe {
    /// The OS service is running.
    Service(String),
    /// The device (by key) reports no problem.
    Device(String),
    /// Windows reports internet access.
    Connectivity,
    /// The system drive isn't low on space.
    FreeSpace,
    /// A startup entry (by key) is in the wanted state.
    Startup { key: String, want_on: bool },
    /// Checked by the helper itself (DISM), reported through health events.
    ComponentStore,
    /// The device (by key) runs the driver version a candidate (by key) installs.
    Driver { device_key: String, candidate_key: String, version: String },
    /// The device no longer uses the published driver package `inf` (`oemNN.inf`).
    DriverGone { device_key: String, inf: String },
}

/// A resolved request: what it acts on, the helper action that does it and the check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub subject: Subject,
    pub action: HelperRequest,
    pub probe: Probe,
}

/// Why an action didn't run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostError {
    /// The user declined the administrator prompt. Nothing was changed.
    ElevationDenied,
    /// The helper couldn't be started or stopped without a result.
    Failed(String),
}

/// Where a running action reports progress.
pub trait ActionSink {
    /// The action moved on to one of the plan's steps.
    fn step(&mut self, id: &str);
    /// `percent` only when the tool reports one.
    fn progress(&mut self, percent: Option<f32>, text: &str);
    fn line(&mut self, text: &str);
    /// A health check run inside the action (`stage` is `before` or `after`).
    fn health(&mut self, stage: &str, healthy: Option<bool>, text: &str);
    /// Driver events (bytes downloaded, trust-gate lines, the staged or published
    /// package). Repairs that don't use them ignore them.
    fn event(&mut self, _ev: &HelperEvent) {}
}

pub trait RepairHost: Send + Sync {
    /// Looks the target up on this machine. `Err` carries the reason it can't run (H8).
    fn resolve(&self, kind: PlanKind, target: Option<&str>) -> Result<Target, String>;
    fn read(&self, probe: &Probe) -> Reading;
    /// Startup entries that can be switched off right now, as (key, name).
    fn startup_targets(&self) -> Result<Vec<(String, String)>, String>;
    /// Driver updates that passed every trust check and can be installed, as (candidate
    /// key, reason).
    fn driver_targets(&self) -> Vec<(String, String)> {
        Vec::new()
    }
    /// Runs the helper: elevated through the OS prompt when `elevate`, otherwise as the
    /// signed-in user.
    fn run(&self, action: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError>;
}
