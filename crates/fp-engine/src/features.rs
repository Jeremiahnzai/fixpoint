//! The per-feature chains (§6.5). Most configuration and test nodes are `Unknown` with a
//! guided check; the ones FixPoint can read (services, privacy switches, Wi-Fi link
//! state, audio endpoints) are judged.

use fp_model::{Advice, Availability, Device, DeviceState, FeatureGraph, FeatureId, NodeLayer as L};
use fp_platform::{Consent, RawDevice, ServiceRole};

use crate::graphs::{driver, failed, find, finish, hardware, keys, ok, service, services, unknown, DeviceFacts, Step};
use crate::guided;

pub fn all(facts: &DeviceFacts) -> Vec<FeatureGraph> {
    FeatureId::ALL.iter().map(|&f| graph(facts, f)).collect()
}

pub fn graph(facts: &DeviceFacts, feature: FeatureId) -> FeatureGraph {
    let steps = match feature {
        FeatureId::Wifi => wifi(facts),
        FeatureId::Bluetooth => bluetooth(facts),
        FeatureId::MobileHotspot => hotspot(facts),
        FeatureId::AudioOut => audio(facts, false),
        FeatureId::AudioIn => audio(facts, true),
        FeatureId::Camera => camera(facts),
        FeatureId::Touchpad => touchpad(facts),
        FeatureId::KeyboardBacklight => keyboard(facts),
    };
    finish(feature, steps, guided::for_feature(feature))
}

fn lower(r: &RawDevice) -> String {
    r.name.to_lowercase()
}

fn class_is(r: &RawDevice, class: &str) -> bool {
    r.class_name.eq_ignore_ascii_case(class)
}

pub fn is_wifi(r: &RawDevice) -> bool {
    let n = lower(r);
    class_is(r, "Net")
        && ["wi-fi", "wifi", "wireless", "wlan", "802.11"].iter().any(|w| n.contains(w))
        && !n.contains("virtual")
        && !n.contains("wi-fi direct")
}

pub fn is_bluetooth_radio(r: &RawDevice) -> bool {
    let n = lower(r);
    let profile = r.hardware_ids.iter().any(|h| h.to_ascii_uppercase().starts_with("BTH"));
    class_is(r, "Bluetooth") && !profile && !n.contains("enumerator") && !n.contains("rfcomm")
}

/// Software-only devices (`SW\`, `SWD\`, `ROOT\`), such as the streaming proxy, aren't sound hardware.
fn is_software(r: &RawDevice) -> bool {
    r.hardware_ids.iter().any(|h| {
        let h = h.to_ascii_uppercase();
        h.starts_with("SW\\") || h.starts_with("SWD\\") || h.starts_with("ROOT\\")
    })
}

fn is_audio_controller(r: &RawDevice) -> bool {
    class_is(r, "MEDIA") && !is_software(r)
}

/// Windows audio endpoints: `{0.0.0.…}` are outputs, `{0.0.1.…}` inputs.
fn is_endpoint(r: &RawDevice, input: bool) -> bool {
    let tag = if input { "{0.0.1." } else { "{0.0.0." };
    class_is(r, "AudioEndpoint") && r.instance_id.contains(tag)
}

fn is_camera(r: &RawDevice) -> bool {
    class_is(r, "Camera") || (class_is(r, "Image") && lower(r).contains("cam"))
}

/// Makers name them differently: "Synaptics Pointing Device", "AlpsAlpine PTP Filter" (PTP is
/// Precision TouchPad), "ELAN Touchpad".
fn is_touchpad(r: &RawDevice) -> bool {
    let n = lower(r);
    let phrase = ["touchpad", "touch pad", "trackpad", "clickpad", "precision touch", "pointing device", "pointing-device"];
    phrase.iter().any(|w| n.contains(w)) || n.split(|c: char| !c.is_alphanumeric()).any(|w| w == "ptp")
}

fn wifi(facts: &DeviceFacts) -> Vec<Step> {
    let found = find(facts, is_wifi);
    let connected = match &facts.wifi {
        Availability::Value(links) => Some(links.iter().any(|&up| up)),
        _ => None,
    };
    let config = if connected == Some(true) {
        ok(L::Configuration, "Wi-Fi switched on", "On: it's connected, so Airplane mode is off", Vec::new())
    } else {
        unknown(L::Configuration, "Wi-Fi switched on", "Airplane mode and the Wi-Fi switch can't be read", Vec::new())
    };
    let test = match (&facts.wifi, connected) {
        (_, Some(true)) => ok(L::Test, "Connected to a network", "Connected", Vec::new()),
        (_, Some(false)) => unknown(
            L::Test,
            "Connected to a network",
            "Not connected right now. That's normal if you haven't picked a network",
            Vec::new(),
        ),
        (Availability::NotSupported { reason }, _) => unknown(L::Test, "Connected to a network", reason, Vec::new()),
        _ => unknown(L::Test, "Connected to a network", "The link state couldn't be read", Vec::new()),
    };
    vec![
        hardware(&found, "Wi-Fi adapter", "No Wi-Fi adapter was found"),
        driver(&found, "Wi-Fi driver"),
        service(facts.services.get(&ServiceRole::Wlan), true),
        config,
        test,
    ]
}

fn bluetooth(facts: &DeviceFacts) -> Vec<Step> {
    let found = find(facts, is_bluetooth_radio);
    vec![
        hardware(&found, "Bluetooth radio", "No Bluetooth radio was found"),
        driver(&found, "Bluetooth driver"),
        service(facts.services.get(&ServiceRole::Bluetooth), false),
        unknown(L::Configuration, "Bluetooth switched on", "The Bluetooth switch in Settings can't be read", Vec::new()),
        unknown(L::Test, "Finds devices nearby", "Needs a Bluetooth device near you", Vec::new()),
    ]
}

fn hotspot(facts: &DeviceFacts) -> Vec<Step> {
    let found = find(facts, is_wifi);
    vec![
        hardware(&found, "Wi-Fi adapter", "No Wi-Fi adapter was found, and the hotspot needs one"),
        driver(&found, "Wi-Fi driver"),
        services(vec![
            service(facts.services.get(&ServiceRole::Wlan), true),
            service(facts.services.get(&ServiceRole::Hotspot), false),
        ]),
        unknown(
            L::Configuration,
            "Hotspot allowed",
            "Whether the network lets this PC share its connection can't be read",
            Vec::new(),
        ),
        unknown(L::Test, "Other devices can join", "Needs a phone or another device to try it", Vec::new()),
    ]
}

/// Endpoint configuration: is at least one output (or input) enabled?
fn endpoints(facts: &DeviceFacts, input: bool) -> Step {
    let label = if input { "Microphone enabled in Sound settings" } else { "Output enabled in Sound settings" };
    let setting = Advice::ChangeSetting {
        setting: if input { "Settings › System › Sound › Input" } else { "Settings › System › Sound › Output" }.into(),
    };
    let list = match find(facts, |r| is_endpoint(r, input)) {
        Ok(list) => list,
        Err(e) => return unknown(L::Configuration, label, e, Vec::new()),
    };
    if list.is_empty() {
        let reason = "No sound devices are listed here (this OS may not list them, or none is plugged in)";
        return unknown(L::Configuration, label, reason, Vec::new());
    }
    let working: Vec<&Device> = list.iter().copied().filter(|d| d.state == DeviceState::Ok).collect();
    if !working.is_empty() {
        let names: Vec<&str> = working.iter().map(|d| d.name.as_str()).collect();
        return ok(L::Configuration, label, names.join(", "), keys(&list));
    }
    if list.iter().all(|d| d.state == DeviceState::Disabled) {
        let what = if input { "Every microphone is turned off" } else { "Every sound output is turned off" };
        return failed(L::Configuration, label, what, setting, keys(&list));
    }
    unknown(L::Configuration, label, "None of them reports that it's ready", keys(&list))
}

/// A privacy switch (§6.5): a configuration problem, so the advice is the setting.
fn consent(reading: &Availability<Consent>, label: &str, page: &str) -> Step {
    let setting = Advice::ChangeSetting { setting: format!("Settings › Privacy & security › {page}") };
    match reading {
        Availability::Value(Consent::Allowed) => ok(L::Configuration, label, "Allowed", Vec::new()),
        Availability::Value(Consent::DeniedForUser) => {
            failed(L::Configuration, label, "Turned off for your account in privacy settings", setting, Vec::new())
        }
        Availability::Value(Consent::DeniedForDevice) => {
            failed(L::Configuration, label, "Turned off for everyone on this PC in privacy settings", setting, Vec::new())
        }
        Availability::NotSupported { reason } => unknown(L::Configuration, label, reason.clone(), Vec::new()),
        Availability::PermissionRequired => {
            unknown(L::Configuration, label, "Reading this setting needs administrator rights", Vec::new())
        }
        Availability::Error(e) => unknown(L::Configuration, label, e.clone(), Vec::new()),
    }
}

fn audio(facts: &DeviceFacts, input: bool) -> Vec<Step> {
    let found = find(facts, is_audio_controller);
    let mut steps = vec![
        hardware(&found, "Sound hardware", "No sound hardware was found"),
        driver(&found, "Sound driver"),
        services(vec![
            service(facts.services.get(&ServiceRole::Audio), true),
            service(facts.services.get(&ServiceRole::AudioEndpoints), true),
        ]),
        endpoints(facts, input),
    ];
    if input {
        steps.push(consent(&facts.microphone, "Apps allowed to use the microphone", "Microphone"));
        steps.push(unknown(L::Test, "Picks up sound", "FixPoint doesn't record you", Vec::new()));
    } else {
        steps.push(unknown(L::Test, "Plays sound", "FixPoint can't hear the speakers", Vec::new()));
    }
    steps
}

fn camera(facts: &DeviceFacts) -> Vec<Step> {
    let found = find(facts, is_camera);
    vec![
        hardware(&found, "Camera", "No camera was found"),
        driver(&found, "Camera driver"),
        service(facts.services.get(&ServiceRole::Camera), false),
        consent(&facts.camera, "Apps allowed to use the camera", "Camera"),
        unknown(L::Test, "Shows a picture", "FixPoint doesn't turn the camera on", Vec::new()),
    ]
}

fn touchpad(facts: &DeviceFacts) -> Vec<Step> {
    let found = find(facts, is_touchpad);
    // Touchpads often show up under a general name ("I2C HID Device"), so not finding one
    // by name isn't proof that there's none.
    let hw = match &found {
        Ok(list) if list.is_empty() => unknown(
            L::Hardware,
            "Touchpad",
            "No device calls itself a touchpad; it may be listed under a general name",
            Vec::new(),
        ),
        _ => hardware(&found, "Touchpad", ""),
    };
    vec![
        hw,
        driver(&found, "Touchpad driver"),
        unknown(L::Configuration, "Touchpad switched on", "The touchpad switch and Fn toggle can't be read", Vec::new()),
        unknown(L::Test, "Responds to touch", "Needs your finger on the pad", Vec::new()),
    ]
}

fn keyboard(facts: &DeviceFacts) -> Vec<Step> {
    let found = find(facts, |r| class_is(r, "Keyboard"));
    vec![
        hardware(&found, "Keyboard", "No keyboard was found"),
        driver(&found, "Keyboard driver"),
        unknown(
            L::Configuration,
            "Fn keys and backlight",
            "These are run by the PC maker's firmware and software, which FixPoint can't read",
            Vec::new(),
        ),
        unknown(L::Test, "Backlight lights up", "Needs you to press the key", Vec::new()),
    ]
}
