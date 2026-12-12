//! Radio switches and the keyboard backlight (M8, read on Linux from rfkill and sysfs).

use super::*;
use fp_platform::{Backlight, Radio, RadioSwitch};

fn with_radio(radio: Radio, switch: RadioSwitch) -> MockDevices {
    let mut m = laptop();
    m.wifi = Availability::Value(vec![false]);
    m.radios.insert(radio, Availability::Value(switch));
    m
}

#[test]
fn a_blocked_radio_fails_at_configuration_with_setting_advice() {
    for (radio, feature) in [(Radio::Wifi, FeatureId::Wifi), (Radio::Bluetooth, FeatureId::Bluetooth)] {
        for switch in [RadioSwitch::OffInSoftware, RadioSwitch::OffByHardware] {
            let g = graph(&facts(with_radio(radio, switch)), feature);
            assert_eq!(g.verdict, FeatureVerdict::Failing, "{feature:?} {switch:?}");
            assert_eq!(lowest_layer(&g), Some(NodeLayer::Configuration));
            assert!(matches!(g.advice, Advice::ChangeSetting { .. }), "{:?}", g.advice);
        }
    }
}

#[test]
fn a_radio_that_is_on_passes_the_switch_node() {
    let g = graph(&facts(with_radio(Radio::Wifi, RadioSwitch::On)), FeatureId::Wifi);
    let node = g.nodes.iter().find(|n| n.layer == NodeLayer::Configuration).expect("switch node");
    assert!(matches!(node.status, NodeStatus::Ok { .. }), "{:?}", node.status);
}

#[test]
fn an_unreadable_switch_stays_unknown() {
    let mut m = laptop();
    m.wifi = Availability::Value(vec![false]);
    let g = graph(&facts(m), FeatureId::Wifi);
    let node = g.nodes.iter().find(|n| n.layer == NodeLayer::Configuration).expect("switch node");
    assert!(matches!(node.status, NodeStatus::Unknown { .. }));
}

#[test]
fn backlight_level_is_reported_and_off_is_not_a_failure() {
    let mut m = laptop();
    m.backlight = Availability::Value(Backlight { level: 2, max: 3 });
    let g = graph(&facts(m.clone()), FeatureId::KeyboardBacklight);
    let node = g.nodes.iter().find(|n| n.layer == NodeLayer::Configuration).expect("backlight node");
    assert!(matches!(&node.status, NodeStatus::Ok { detail } if detail.contains("2 of 3")), "{:?}", node.status);

    m.backlight = Availability::Value(Backlight { level: 0, max: 3 });
    let g = graph(&facts(m), FeatureId::KeyboardBacklight);
    assert_ne!(g.verdict, FeatureVerdict::Failing);
}
