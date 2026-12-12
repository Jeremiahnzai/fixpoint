//! Table-driven tests for the feature graphs (§6.5, §11): the lowest failed node is the one
//! reported, and configuration or service failures never lead to driver advice (M5 DoD).

use fp_model::{Advice, Availability, DeviceState, FeatureGraph, FeatureId, FeatureVerdict, NodeLayer, NodeStatus};
use fp_platform::mock::{raw_device, MockDevices, MockPlatform};
use fp_platform::{Consent, Platform, RawCondition, RawDevice, RunState, ServiceRole, ServiceStatus, StartType};

use crate::features::graph;
use crate::graphs::{gather, report, DeviceFacts};

const WIFI: &str = "Intel(R) Wireless-AC 9560 160MHz";
const BT: &str = "Intel(R) Wireless Bluetooth(R)";
const SOUND: &str = "Realtek High Definition Audio";
const SPEAKERS: &str = "Speakers (Realtek(R) Audio)";
const MIC: &str = "Microphone Array (Realtek(R) Audio)";
const CAMERA: &str = "Integrated Camera";

fn endpoint(name: &str, input: bool) -> RawDevice {
    let mut d = raw_device(name, "AudioEndpoint", r"SWD\MMDEVAPI\{0.0.0.00000000}", RawCondition::Working);
    let flow = if input { 1 } else { 0 };
    d.instance_id = format!(r"SWD\MMDEVAPI\{{0.0.{flow}.00000000}}.{{{}}}", name.len());
    d
}

/// A typical laptop where everything works.
fn laptop() -> MockDevices {
    MockDevices {
        devices: Ok(vec![
            raw_device(WIFI, "Net", r"PCI\VEN_8086&DEV_9DF0&SUBSYS_00348086", RawCondition::Working),
            raw_device("WAN Miniport (IP)", "Net", r"ms_ndiswanip", RawCondition::Working),
            raw_device(BT, "Bluetooth", r"USB\VID_8087&PID_0AAA&REV_0002", RawCondition::Working),
            raw_device("Microsoft Bluetooth Enumerator", "Bluetooth", r"BTH\MS_BTHBRB", RawCondition::Working),
            raw_device(SOUND, "MEDIA", r"HDAUDIO\FUNC_01&VEN_10EC&DEV_0257", RawCondition::Working),
            endpoint(SPEAKERS, false),
            endpoint(MIC, true),
            raw_device(CAMERA, "Camera", r"USB\VID_04F2&PID_B604&MI_00", RawCondition::Working),
            raw_device("Synaptics SMBus TouchPad", "Mouse", r"ACPI\SYN1234", RawCondition::Working),
            raw_device("Standard PS/2 Keyboard", "Keyboard", r"ACPI\PNP0303", RawCondition::Working),
        ]),
        wifi: Availability::Value(vec![true]),
        ..MockDevices::default()
    }
}

fn facts(m: MockDevices) -> DeviceFacts {
    let mut p = MockPlatform::new(Vec::new());
    p.devices = m;
    gather(&mut *p.device_probe())
}

fn set(m: &mut MockDevices, name: &str, condition: RawCondition) {
    let list = m.devices.as_mut().expect("device list");
    list.iter_mut().filter(|d| d.name == name).for_each(|d| d.condition = condition);
}

fn remove(m: &mut MockDevices, name: &str) {
    m.devices.as_mut().expect("device list").retain(|d| d.name != name);
}

fn service(m: &mut MockDevices, role: ServiceRole, state: RunState, start: StartType) {
    m.services.insert(role, Availability::Value(Some(ServiceStatus { state, start })));
}

fn lowest_layer(g: &FeatureGraph) -> Option<NodeLayer> {
    g.lowest_failed.map(|i| g.nodes[i as usize].layer)
}

type Mutate = fn(&mut MockDevices);

struct Case {
    name: &'static str,
    mutate: Mutate,
    feature: FeatureId,
    verdict: FeatureVerdict,
    lowest: Option<NodeLayer>,
    advice: Advice,
}

fn cases() -> Vec<Case> {
    use FeatureId as F;
    use FeatureVerdict as V;
    use NodeLayer as L;
    let setting = |s: &str| Advice::ChangeSetting { setting: s.into() };
    let start = Advice::StartService { service: "Wlan service".into(), name: "WlanSvc".into() };
    vec![
        Case { name: "healthy Wi-Fi", mutate: |_| {}, feature: F::Wifi, verdict: V::Working, lowest: None, advice: Advice::NoAction },
        Case {
            name: "Wi-Fi adapter disabled",
            mutate: |m| set(m, WIFI, RawCondition::Problem(22)),
            feature: F::Wifi,
            verdict: V::Failing,
            lowest: Some(L::Driver),
            advice: Advice::ReEnableDevice,
        },
        Case {
            name: "Wi-Fi driver not installed",
            mutate: |m| set(m, WIFI, RawCondition::Problem(28)),
            feature: F::Wifi,
            verdict: V::Failing,
            lowest: Some(L::Driver),
            advice: Advice::InstallDriver,
        },
        Case {
            name: "WLAN service stopped",
            mutate: |m| service(m, ServiceRole::Wlan, RunState::Stopped, StartType::Automatic),
            feature: F::Wifi,
            verdict: V::Failing,
            lowest: Some(L::Service),
            advice: start.clone(),
        },
        Case {
            name: "WLAN service disabled",
            mutate: |m| service(m, ServiceRole::Wlan, RunState::Stopped, StartType::Disabled),
            feature: F::MobileHotspot,
            verdict: V::Failing,
            lowest: Some(L::Service),
            advice: start,
        },
        Case {
            name: "disabled adapter and stopped service: the driver layer is lowest",
            mutate: |m| {
                set(m, WIFI, RawCondition::Problem(22));
                service(m, ServiceRole::Wlan, RunState::Stopped, StartType::Automatic);
            },
            feature: F::Wifi,
            verdict: V::Failing,
            lowest: Some(L::Driver),
            advice: Advice::ReEnableDevice,
        },
        Case {
            name: "no Wi-Fi adapter",
            mutate: |m| remove(m, WIFI),
            feature: F::Wifi,
            verdict: V::NotPresent,
            lowest: Some(L::Hardware),
            advice: Advice::NoAction,
        },
        Case {
            name: "camera blocked in privacy settings",
            mutate: |m| m.camera = Availability::Value(Consent::DeniedForUser),
            feature: F::Camera,
            verdict: V::Failing,
            lowest: Some(L::Configuration),
            advice: setting("Settings › Privacy & security › Camera"),
        },
        Case {
            name: "camera driver error and privacy block: the driver layer is lowest",
            mutate: |m| {
                set(m, CAMERA, RawCondition::Problem(10));
                m.camera = Availability::Value(Consent::DeniedForDevice);
            },
            feature: F::Camera,
            verdict: V::Failing,
            lowest: Some(L::Driver),
            advice: Advice::ReinstallDriver,
        },
        Case {
            name: "microphone blocked for every user",
            mutate: |m| m.microphone = Availability::Value(Consent::DeniedForDevice),
            feature: F::AudioIn,
            verdict: V::Failing,
            lowest: Some(L::Configuration),
            advice: setting("Settings › Privacy & security › Microphone"),
        },
        Case {
            name: "every sound output turned off",
            mutate: |m| set(m, SPEAKERS, RawCondition::Problem(22)),
            feature: F::AudioOut,
            verdict: V::Failing,
            lowest: Some(L::Configuration),
            advice: setting("Settings › System › Sound › Output"),
        },
        Case {
            name: "audio service stopped",
            mutate: |m| service(m, ServiceRole::Audio, RunState::Stopped, StartType::Automatic),
            feature: F::AudioOut,
            verdict: V::Failing,
            lowest: Some(L::Service),
            advice: Advice::StartService { service: "Audio service".into(), name: "Audiosrv".into() },
        },
        Case {
            name: "Bluetooth radio reports a fault",
            mutate: |m| set(m, BT, RawCondition::Problem(43)),
            feature: F::Bluetooth,
            verdict: V::Failing,
            lowest: Some(L::Driver),
            advice: Advice::CheckHardware,
        },
        Case {
            name: "only the Bluetooth enumerator is left",
            mutate: |m| remove(m, BT),
            feature: F::Bluetooth,
            verdict: V::NotPresent,
            lowest: Some(L::Hardware),
            advice: Advice::NoAction,
        },
        Case {
            name: "the device list can't be read",
            mutate: |m| m.devices = Err("access denied".into()),
            feature: F::Wifi,
            verdict: V::Unverified,
            lowest: None,
            advice: Advice::FollowGuidedCheck,
        },
        Case {
            name: "a stopped on-demand service is normal",
            mutate: |m| service(m, ServiceRole::Camera, RunState::Stopped, StartType::OnDemand),
            feature: F::Camera,
            verdict: V::Unverified,
            lowest: None,
            advice: Advice::FollowGuidedCheck,
        },
    ]
}

#[test]
fn each_case_reports_the_lowest_failed_node_and_its_advice() {
    for c in cases() {
        let mut m = laptop();
        (c.mutate)(&mut m);
        let g = graph(&facts(m), c.feature);
        assert_eq!(g.verdict, c.verdict, "{}: {g:#?}", c.name);
        assert_eq!(lowest_layer(&g), c.lowest, "{}", c.name);
        assert_eq!(g.advice, c.advice, "{}", c.name);
    }
}

#[test]
fn nothing_recommends_a_driver_update_for_a_configuration_or_service_problem() {
    for c in cases() {
        let mut m = laptop();
        (c.mutate)(&mut m);
        let f = facts(m);
        for feature in FeatureId::ALL {
            let g = graph(&f, feature);
            if matches!(lowest_layer(&g), Some(NodeLayer::Service | NodeLayer::Configuration)) {
                assert!(!g.advice.is_driver_advice(), "{} / {feature:?}: {:?}", c.name, g.advice);
            }
            if g.advice.is_driver_advice() {
                assert_eq!(lowest_layer(&g), Some(NodeLayer::Driver), "{} / {feature:?}", c.name);
            }
        }
    }
}

#[test]
fn nodes_above_the_lowest_failure_are_still_reported() {
    let mut m = laptop();
    set(&mut m, WIFI, RawCondition::Problem(22));
    service(&mut m, ServiceRole::Wlan, RunState::Stopped, StartType::Automatic);
    let g = graph(&facts(m), FeatureId::Wifi);
    assert_eq!(g.lowest_failed, Some(1));
    assert!(matches!(g.nodes[2].status, NodeStatus::Failed { .. }));
    assert!(g.summary.contains("Turned off in Device Manager"), "{}", g.summary);
}

#[test]
fn a_disabled_device_is_classified_as_disabled_in_the_report() {
    let mut m = laptop();
    set(&mut m, WIFI, RawCondition::Problem(22));
    let r = report(&facts(m), 1.0);
    let devices = r.devices.value().expect("devices");
    let wifi = devices.iter().find(|d| d.name == WIFI).expect("Wi-Fi adapter");
    assert_eq!(wifi.state, DeviceState::Disabled);
    assert_eq!(wifi.problem_code, Some(22));
    assert_eq!(r.features.len(), FeatureId::ALL.len());
    // Instance IDs stay in Rust.
    let json = serde_json::to_string(&r).expect("json");
    assert!(!json.contains(r"TEST\"), "an instance ID leaked");
}

#[test]
fn features_that_cant_be_verified_come_with_a_guided_check() {
    let f = facts(laptop());
    let g = graph(&f, FeatureId::KeyboardBacklight);
    assert_eq!(g.verdict, FeatureVerdict::Unverified);
    let check = g.guided.expect("guided check");
    assert_eq!(check.seconds, 30);
    assert!(!check.steps.is_empty());
    // A working feature needs no manual check.
    assert!(graph(&f, FeatureId::Wifi).guided.is_none());
}

#[test]
fn touchpads_are_recognised_by_the_names_makers_use() {
    for name in ["AlpsAlpine PTP Filter", "Synaptics Pointing Device", "ELAN Touchpad", "Alps Pointing-device"] {
        let mut m = laptop();
        remove(&mut m, "Synaptics SMBus TouchPad");
        m.devices.as_mut().expect("list").push(raw_device(name, "HIDClass", r"HID\VEN_ALP&DEV_001C", RawCondition::Working));
        let g = graph(&facts(m), FeatureId::Touchpad);
        assert!(matches!(g.nodes[0].status, NodeStatus::Ok { .. }), "{name}");
    }
}

#[test]
fn a_software_audio_proxy_isnt_sound_hardware() {
    let mut m = laptop();
    remove(&mut m, SOUND);
    let proxy = r"SW\{96E080C7-143C-11D1-B40F-00A0C9223196}";
    m.devices.as_mut().expect("list").push(raw_device("Microsoft Streaming Service Proxy", "MEDIA", proxy, RawCondition::Working));
    assert_eq!(graph(&facts(m), FeatureId::AudioOut).verdict, FeatureVerdict::NotPresent);
}

#[test]
fn an_unnamed_touchpad_is_unverified_not_absent() {
    let mut m = laptop();
    remove(&mut m, "Synaptics SMBus TouchPad");
    let g = graph(&facts(m), FeatureId::Touchpad);
    assert_eq!(g.verdict, FeatureVerdict::Unverified);
    assert!(matches!(g.nodes[0].status, NodeStatus::Unknown { .. }));
}

mod rules {
    use super::*;
    use crate::config::EngineConfig;
    use crate::features::all;
    use crate::rules::{device_problems, feature_failures};
    use fp_model::{CheckStatus, Severity};

    #[test]
    fn a_disabled_device_raises_a_low_finding_without_driver_advice() {
        let mut m = laptop();
        set(&mut m, WIFI, RawCondition::Problem(22));
        let out = device_problems(&facts(m), &EngineConfig::embedded());
        assert_eq!(out.findings.len(), 1);
        let f = &out.findings[0];
        assert_eq!(f.severity, Severity::Low);
        assert!(f.title.contains("turned off"), "{}", f.title);
        assert!(!f.plain_summary.to_lowercase().contains("driver"), "{}", f.plain_summary);
        assert!(f.evidence[0].observed.contains("22"));
        assert_eq!(f.recommended, [fp_model::PlanKind::EnableDevice.id(Some(&f.id["devices.problem:".len()..]))]);
        assert_eq!(f.action_kind, fp_model::ActionKind::Confirm);
    }

    #[test]
    fn a_stopped_service_recommends_restarting_it() {
        let mut m = laptop();
        service(&mut m, ServiceRole::Wlan, RunState::Stopped, StartType::OnDemand);
        let out = feature_failures(&all(&facts(m)), &EngineConfig::embedded());
        let f = out.findings.iter().find(|f| f.id == "devices.feature:wifi").expect("wifi finding");
        assert_eq!(f.recommended, [fp_model::PlanKind::RestartService.id(Some("WlanSvc"))]);
    }

    #[test]
    fn a_turned_off_sound_output_is_a_setting_not_a_device_problem() {
        let mut m = laptop();
        set(&mut m, SPEAKERS, RawCondition::Problem(22));
        let f = facts(m);
        assert!(device_problems(&f, &EngineConfig::embedded()).findings.is_empty());
        let out = feature_failures(&all(&f), &EngineConfig::embedded());
        assert_eq!(out.findings.len(), 1);
        assert_eq!(out.findings[0].title, "Sound output is turned off in settings");
    }

    #[test]
    fn a_privacy_block_is_a_feature_finding_that_never_mentions_drivers() {
        let mut m = laptop();
        m.camera = Availability::Value(Consent::DeniedForUser);
        let out = feature_failures(&all(&facts(m)), &EngineConfig::embedded());
        let f = out.findings.iter().find(|f| f.id == "devices.feature:camera").expect("camera finding");
        assert!(!f.plain_summary.to_lowercase().contains("driver"), "{}", f.plain_summary);
    }

    #[test]
    fn a_feature_failing_at_its_driver_isnt_reported_twice() {
        let mut m = laptop();
        set(&mut m, WIFI, RawCondition::Problem(28));
        let f = facts(m);
        let cfg = EngineConfig::embedded();
        assert_eq!(device_problems(&f, &cfg).findings.len(), 1);
        assert!(feature_failures(&all(&f), &cfg).findings.is_empty());
    }

    #[test]
    fn an_unreadable_device_list_makes_the_check_unavailable() {
        let mut m = laptop();
        m.devices = Err("access denied".into());
        let out = device_problems(&facts(m), &EngineConfig::embedded());
        assert!(matches!(out.check.status, CheckStatus::Unavailable { ref reason } if reason.contains("access denied")));
    }
}

#[path = "graphs_switch_tests.rs"]
mod switches;
