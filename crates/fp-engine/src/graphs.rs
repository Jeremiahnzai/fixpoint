//! Feature dependency graphs (spec §6.5): hardware → driver → service → configuration →
//! observable test. The lowest node that failed is the one reported, and the advice comes
//! from that node, so a configuration problem can't lead to driver advice (M5 DoD).
//! The per-feature chains are in `features.rs`.

use std::collections::HashMap;

use fp_model::{
    Advice, Availability, Device, DeviceState, DevicesReport, FeatureGraph, FeatureId, FeatureVerdict, GraphNode,
    GuidedCheck, NodeLayer, NodeStatus,
};
use fp_platform::{
    Backlight, Consent, ConsentKind, DeviceProbe, Radio, RadioSwitch, RawDevice, RunState, ServiceReading, ServiceRole,
    StartType,
};

use crate::devices;

/// Everything the graphs are built from, read once.
pub struct DeviceFacts {
    /// Raw and classified devices, in the same order.
    pub devices: Result<Vec<(RawDevice, Device)>, String>,
    pub services: HashMap<ServiceRole, ServiceReading>,
    pub camera: Availability<Consent>,
    pub microphone: Availability<Consent>,
    pub wifi: Availability<Vec<bool>>,
    pub wifi_radio: Availability<RadioSwitch>,
    pub bluetooth_radio: Availability<RadioSwitch>,
    pub backlight: Availability<Backlight>,
}

const ROLES: [ServiceRole; 6] = [
    ServiceRole::Wlan,
    ServiceRole::Bluetooth,
    ServiceRole::Hotspot,
    ServiceRole::Audio,
    ServiceRole::AudioEndpoints,
    ServiceRole::Camera,
];

pub fn gather(probe: &mut dyn DeviceProbe) -> DeviceFacts {
    let devices = probe.devices().map(|raw| {
        raw.into_iter()
            .map(|r| {
                let d = devices::device(&r);
                (r, d)
            })
            .collect()
    });
    DeviceFacts {
        devices,
        services: ROLES.iter().map(|&r| (r, probe.service(r))).collect(),
        camera: probe.consent(ConsentKind::Camera),
        microphone: probe.consent(ConsentKind::Microphone),
        wifi: probe.wifi_links(),
        wifi_radio: probe.radio(Radio::Wifi),
        bluetooth_radio: probe.radio(Radio::Bluetooth),
        backlight: probe.keyboard_backlight(),
    }
}

pub fn report(facts: &DeviceFacts, collected_unix_ms: f64) -> DevicesReport {
    let devices = match &facts.devices {
        Ok(list) => Availability::Value(devices::sorted(list.iter().map(|(_, d)| d.clone()).collect())),
        Err(e) => Availability::Error(e.clone()),
    };
    DevicesReport { devices, features: crate::features::all(facts), collected_unix_ms }
}

/// A node plus the advice that applies if it's the lowest failure.
pub struct Step {
    pub node: GraphNode,
    pub advice: Advice,
}

pub fn ok(layer: NodeLayer, label: &str, detail: impl Into<String>, keys: Vec<String>) -> Step {
    let node = GraphNode { layer, label: label.into(), status: NodeStatus::Ok { detail: detail.into() }, device_keys: keys };
    Step { node, advice: Advice::NoAction }
}

pub fn failed(layer: NodeLayer, label: &str, detail: impl Into<String>, advice: Advice, keys: Vec<String>) -> Step {
    let status = NodeStatus::Failed { detail: detail.into() };
    Step { node: GraphNode { layer, label: label.into(), status, device_keys: keys }, advice }
}

pub fn unknown(layer: NodeLayer, label: &str, reason: impl Into<String>, keys: Vec<String>) -> Step {
    let status = NodeStatus::Unknown { reason: reason.into() };
    Step { node: GraphNode { layer, label: label.into(), status, device_keys: keys }, advice: Advice::FollowGuidedCheck }
}

pub fn keys(found: &[&Device]) -> Vec<String> {
    found.iter().map(|d| d.key.clone()).collect()
}

/// Devices matching `pred`, from the facts.
pub fn find(facts: &DeviceFacts, pred: impl Fn(&RawDevice) -> bool) -> Result<Vec<&Device>, String> {
    match &facts.devices {
        Ok(list) => Ok(list.iter().filter(|(r, _)| pred(r)).map(|(_, d)| d).collect()),
        Err(e) => Err(e.clone()),
    }
}

/// The hardware node: is there at least one such device?
pub fn hardware(found: &Result<Vec<&Device>, String>, label: &str, missing: &str) -> Step {
    match found {
        Err(e) => unknown(NodeLayer::Hardware, label, format!("The device list couldn't be read: {e}"), Vec::new()),
        Ok(list) if list.is_empty() => failed(NodeLayer::Hardware, label, missing, Advice::NoAction, Vec::new()),
        Ok(list) => {
            let names: Vec<&str> = list.iter().map(|d| d.name.as_str()).collect();
            ok(NodeLayer::Hardware, label, names.join(", "), keys(list))
        }
    }
}

/// The driver node: working if any of the devices works; otherwise the first device's
/// problem, with the advice its classification gave (re-enable, install, reinstall…).
pub fn driver(found: &Result<Vec<&Device>, String>, label: &str) -> Step {
    let list = match found {
        Ok(list) if !list.is_empty() => list,
        _ => return unknown(NodeLayer::Driver, label, "There's no device to check", Vec::new()),
    };
    if let Some(d) = list.iter().find(|d| d.state == DeviceState::Ok) {
        let version = d.driver.value().and_then(|v| v.version.clone());
        let detail = match version {
            Some(v) => format!("{}: working, driver {v}", d.name),
            None => format!("{}: working", d.name),
        };
        return ok(NodeLayer::Driver, label, detail, keys(list));
    }
    let worst = list.iter().find(|d| d.state != DeviceState::UnableToVerify).unwrap_or(&list[0]);
    let detail = format!("{}: {}", worst.name, worst.explanation);
    if worst.state == DeviceState::UnableToVerify {
        return unknown(NodeLayer::Driver, label, detail, keys(list));
    }
    failed(NodeLayer::Driver, label, detail, worst.advice.clone(), keys(list))
}

/// A service node. `must_run`: the service should be running all the time; otherwise it
/// starts on demand and "stopped" is normal.
pub fn service(reading: Option<&ServiceReading>, must_run: bool) -> Step {
    const LABEL: &str = "System service";
    let Some(r) = reading else {
        return unknown(NodeLayer::Service, LABEL, "Not checked", Vec::new());
    };
    let start = Advice::StartService { service: r.display.clone(), name: r.name.clone() };
    match &r.status {
        Availability::Value(Some(s)) if s.start == StartType::Disabled => {
            failed(NodeLayer::Service, LABEL, format!("{} is disabled", r.display), start, Vec::new())
        }
        Availability::Value(Some(s)) if s.state == RunState::Running => {
            ok(NodeLayer::Service, LABEL, format!("{} is running", r.display), Vec::new())
        }
        Availability::Value(Some(_)) if must_run => {
            failed(NodeLayer::Service, LABEL, format!("{} isn't running", r.display), start, Vec::new())
        }
        Availability::Value(Some(_)) => {
            ok(NodeLayer::Service, LABEL, format!("{} starts when it's needed", r.display), Vec::new())
        }
        Availability::Value(None) => failed(
            NodeLayer::Service,
            LABEL,
            format!("{} isn't installed", r.display),
            Advice::FollowGuidedCheck,
            Vec::new(),
        ),
        Availability::NotSupported { reason } => unknown(NodeLayer::Service, LABEL, reason.clone(), Vec::new()),
        Availability::PermissionRequired => {
            unknown(NodeLayer::Service, LABEL, "Reading this service needs administrator rights", Vec::new())
        }
        Availability::Error(e) => unknown(NodeLayer::Service, LABEL, e.clone(), Vec::new()),
    }
}

/// Several services as one node: the first that failed, else the first unknown, else ok.
pub fn services(steps: Vec<Step>) -> Step {
    let pick = |want: fn(&NodeStatus) -> bool| steps.iter().position(|s| want(&s.node.status));
    let i = pick(|s| matches!(s, NodeStatus::Failed { .. }))
        .or_else(|| pick(|s| matches!(s, NodeStatus::Unknown { .. })))
        .unwrap_or(0);
    let mut steps = steps;
    if steps.iter().all(|s| matches!(s.node.status, NodeStatus::Ok { .. })) {
        let details: Vec<String> = steps
            .iter()
            .filter_map(|s| match &s.node.status {
                NodeStatus::Ok { detail } => Some(detail.clone()),
                _ => None,
            })
            .collect();
        let mut first = steps.swap_remove(0);
        first.node.status = NodeStatus::Ok { detail: details.join("; ") };
        return first;
    }
    steps.swap_remove(i)
}

/// Bottom-up walk: the lowest failed node decides the verdict and the advice.
pub fn finish(feature: FeatureId, steps: Vec<Step>, guided: GuidedCheck) -> FeatureGraph {
    let title = feature.label().to_owned();
    let lowest = steps.iter().position(|s| matches!(s.node.status, NodeStatus::Failed { .. }));
    let any_unknown = steps.iter().any(|s| matches!(s.node.status, NodeStatus::Unknown { .. }));
    let (verdict, advice, summary) = match lowest {
        Some(0) => {
            let detail = failure_detail(&steps[0].node);
            (FeatureVerdict::NotPresent, Advice::NoAction, format!("{detail}, so there's nothing to fix here."))
        }
        Some(i) => {
            let s = &steps[i];
            let detail = failure_detail(&s.node);
            (FeatureVerdict::Failing, s.advice.clone(), format!("{title} can't work: {detail}."))
        }
        None if any_unknown => (
            FeatureVerdict::Unverified,
            Advice::FollowGuidedCheck,
            "Nothing FixPoint can check is wrong. The rest needs a quick check by you.".to_owned(),
        ),
        None => (FeatureVerdict::Working, Advice::NoAction, format!("{title}: every check passed.")),
    };
    let guided = (verdict != FeatureVerdict::Working && verdict != FeatureVerdict::NotPresent).then_some(guided);
    FeatureGraph {
        feature,
        title,
        nodes: steps.into_iter().map(|s| s.node).collect(),
        lowest_failed: lowest.and_then(|i| u32::try_from(i).ok()),
        verdict,
        summary,
        advice,
        guided,
    }
}

fn failure_detail(node: &GraphNode) -> String {
    match &node.status {
        NodeStatus::Failed { detail } => detail.trim_end_matches('.').to_owned(),
        _ => String::new(),
    }
}
