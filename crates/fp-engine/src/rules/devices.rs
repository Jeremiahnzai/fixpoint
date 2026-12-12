//! Device rules (M5): devices the OS reports a problem for, and features whose dependency
//! graph failed at a service or a setting. A feature that fails at its driver is already
//! covered by the device finding, so it isn't reported twice.

use fp_model::helper::RESTARTABLE_SERVICES;
use fp_model::{
    Advice, Category, Device, DeviceState, FeatureGraph, FeatureVerdict, NodeLayer, NodeStatus, PlanKind, Severity,
};

use super::{ev, CheckId, Draft, RuleOutput};
use crate::config::EngineConfig;
use crate::fusion::{Signal, SignalState};
use crate::graphs::DeviceFacts;

const PROBLEMS: CheckId =
    CheckId { id: "devices.problems", title: "Device problems", category: Category::DriversDevices };
const FEATURES: CheckId =
    CheckId { id: "devices.features", title: "Feature dependencies", category: Category::DriversDevices };

/// One line telling the user what to do.
pub fn advice_text(a: &Advice) -> String {
    match a {
        Advice::NoAction => "Nothing needs doing.".into(),
        Advice::ReEnableDevice => "Turn it back on in Device Manager if you didn't turn it off on purpose.".into(),
        Advice::InstallDriver => "Install the driver from the PC or device maker.".into(),
        Advice::ReinstallDriver => "Reinstall the driver from the PC or device maker.".into(),
        Advice::CheckHardware => "Reconnect the device or restart the PC; if it keeps happening, have it checked.".into(),
        Advice::StartService { service, .. } => format!("Start the {service} service."),
        Advice::ChangeSetting { setting } => format!("Change it in {setting}."),
        Advice::FollowGuidedCheck => "Try the short manual check on the Drivers & Devices page.".into(),
    }
}

fn severity(state: DeviceState) -> Option<Severity> {
    match state {
        DeviceState::Disabled => Some(Severity::Low),
        DeviceState::DriverMissing | DeviceState::DriverError { .. } => Some(Severity::Medium),
        DeviceState::PossibleHardwareFault => Some(Severity::High),
        _ => None,
    }
}

fn title(d: &Device) -> String {
    match d.state {
        DeviceState::Disabled => format!("{} is turned off", d.name),
        DeviceState::DriverMissing => format!("{} has no working driver", d.name),
        DeviceState::PossibleHardwareFault => format!("{} may have a hardware problem", d.name),
        _ => format!("{} isn't working", d.name),
    }
}

fn device_draft(d: &Device, severity: Severity, cfg: &EngineConfig) -> Draft {
    let observed = match d.problem_code {
        Some(code) => format!("Problem code {code}: {}", d.explanation),
        None => d.explanation.clone(),
    };
    let hardware_id = d.hardware_id.value().cloned().unwrap_or_else(|| "—".into());
    Draft {
        id: format!("devices.problem:{}", d.key),
        category: Category::DriversDevices,
        title: title(d),
        plain_summary: format!("{} {}", d.explanation, advice_text(&d.advice)),
        technical_detail: format!("Class {}, hardware ID {hardware_id}, state {:?}.", d.class_name, d.state),
        severity,
        evidence: vec![ev("Device status", observed, None, None, "Operating system device list")],
        impact: "Anything that uses this device won't work until it's fixed.".into(),
        signals: vec![Signal::new("devices.problem-code", cfg.devices.w_problem_code, SignalState::Fired)],
        persistence: 1.0,
        user_impact: cfg.devices.user_impact,
        // Code 29 (off in firmware) is also "disabled", but only the user can change that (H6).
        fix: (d.problem_code == Some(22)).then(|| PlanKind::EnableDevice.id(Some(&d.key))),
    }
}

/// Audio endpoints are switched on and off in Sound settings, often on purpose (unused
/// HDMI outputs); the audio graphs judge them as configuration instead.
fn judged(d: &Device) -> bool {
    !d.class_name.eq_ignore_ascii_case("AudioEndpoint")
}

pub fn device_problems(facts: &DeviceFacts, cfg: &EngineConfig) -> RuleOutput {
    let list = match &facts.devices {
        Ok(list) => list,
        Err(e) => return PROBLEMS.unavailable(format!("The device list couldn't be read: {e}")),
    };
    let devices: Vec<&Device> = list.iter().map(|(_, d)| d).filter(|d| judged(d)).collect();
    let drafts: Vec<Draft> =
        devices.iter().filter_map(|d| severity(d.state).map(|s| device_draft(d, s, cfg))).collect();
    if drafts.is_empty() {
        let unverified = devices.iter().filter(|d| d.state == DeviceState::UnableToVerify).count();
        return PROBLEMS.passed(format!(
            "{} devices checked; none reports a problem ({unverified} couldn't be verified)",
            devices.len()
        ));
    }
    PROBLEMS.found(drafts, cfg)
}

fn failed_detail(g: &FeatureGraph) -> Option<(NodeLayer, &str, &str)> {
    let node = &g.nodes[g.lowest_failed? as usize];
    match &node.status {
        NodeStatus::Failed { detail } => Some((node.layer, node.label.as_str(), detail.as_str())),
        _ => None,
    }
}

fn feature_draft(g: &FeatureGraph, cfg: &EngineConfig) -> Option<Draft> {
    let (layer, label, detail) = failed_detail(g)?;
    let title = match layer {
        NodeLayer::Service => format!("{} can't work: a system service isn't running", g.title),
        NodeLayer::Configuration => format!("{} is turned off in settings", g.title),
        _ => return None,
    };
    Some(Draft {
        id: format!("devices.feature:{:?}", g.feature).to_lowercase(),
        category: Category::DriversDevices,
        title,
        plain_summary: format!("{} {}", g.summary, advice_text(&g.advice)),
        technical_detail: format!("Lowest failed node: {layer:?} \"{label}\". The driver isn't the cause."),
        severity: Severity::Medium,
        evidence: vec![ev(label, detail.to_owned(), None, None, "Feature dependency graph")],
        impact: format!("{} won't work until this is changed.", g.title),
        signals: vec![Signal::new("devices.graph", cfg.devices.w_graph, SignalState::Fired)],
        persistence: 1.0,
        user_impact: cfg.devices.user_impact,
        fix: match &g.advice {
            Advice::StartService { name, .. } if RESTARTABLE_SERVICES.contains(&name.as_str()) => {
                Some(PlanKind::RestartService.id(Some(name)))
            }
            _ => None,
        },
    })
}

pub fn feature_failures(graphs: &[FeatureGraph], cfg: &EngineConfig) -> RuleOutput {
    let drafts: Vec<Draft> =
        graphs.iter().filter(|g| g.verdict == FeatureVerdict::Failing).filter_map(|g| feature_draft(g, cfg)).collect();
    if drafts.is_empty() {
        let count = |v: FeatureVerdict| graphs.iter().filter(|g| g.verdict == v).count();
        return FEATURES.passed(format!(
            "{} features checked: {} working, {} held back by a device problem, {} need a quick manual check, \
             {} not present",
            graphs.len(),
            count(FeatureVerdict::Working),
            count(FeatureVerdict::Failing),
            count(FeatureVerdict::Unverified),
            count(FeatureVerdict::NotPresent),
        ));
    }
    FEATURES.found(drafts, cfg)
}
