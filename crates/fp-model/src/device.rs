//! Devices, their drivers, and feature dependency graphs (spec §5, §6.5, M5).

use serde::{Deserialize, Serialize};
use specta::Type;

use crate::Availability;

/// Device classification (§5). `UnableToVerify` is an honest answer, not a failure.
/// `PossiblyOutdated` and `UpdateAvailable` need a trusted driver source (M7) and aren't
/// produced before then.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum DeviceState {
    Ok,
    DriverMissing,
    DriverError { code: u32 },
    Disabled,
    PossiblyOutdated,
    UpdateAvailable,
    UnableToVerify,
    PossibleHardwareFault,
}

/// How the device list is grouped in the UI.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum DeviceGroup {
    Network,
    Bluetooth,
    Audio,
    Camera,
    Display,
    Input,
    Storage,
    Usb,
    Power,
    System,
    Other,
}

/// What the installed driver says about itself. Any part can be missing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DriverDetails {
    pub version: Option<String>,
    /// `YYYY-MM-DD`.
    pub date: Option<String>,
    pub provider: Option<String>,
}

/// What to do about a device or a feature. Advice follows the layer that failed, so a
/// configuration problem never gets driver advice (M5 DoD).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Advice {
    NoAction,
    /// The device is turned off in Device Manager.
    ReEnableDevice,
    /// No driver is installed.
    InstallDriver,
    /// A driver is installed but failed.
    ReinstallDriver,
    /// The device reports a fault the driver can't fix.
    CheckHardware,
    /// A system service the feature needs isn't running. `service` is the name shown to
    /// people, `name` the OS service name a repair acts on.
    StartService { service: String, name: String },
    /// A setting turns the feature off, e.g. camera privacy.
    ChangeSetting { setting: String },
    /// Nothing failed that FixPoint can see; a short manual check settles it.
    FollowGuidedCheck,
}

impl Advice {
    /// Whether this advice is about drivers. Used to prove that configuration and service
    /// failures never lead to driver advice.
    pub fn is_driver_advice(&self) -> bool {
        matches!(self, Self::InstallDriver | Self::ReinstallDriver)
    }
}

/// One device, as shown in the Drivers & Devices tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct Device {
    /// Opaque key for this session. The OS instance ID (which can contain serial numbers)
    /// never leaves the Rust side.
    pub key: String,
    pub name: String,
    /// The OS device class, e.g. `Net` or `Bluetooth`.
    pub class_name: String,
    pub group: DeviceGroup,
    pub state: DeviceState,
    /// The OS problem code, when it reports one.
    pub problem_code: Option<u32>,
    /// Plain-language explanation of the state.
    pub explanation: String,
    pub advice: Advice,
    pub driver: Availability<DriverDetails>,
    /// The first hardware ID with everything after vendor and device masked.
    pub hardware_id: Availability<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FeatureId {
    Wifi,
    Bluetooth,
    MobileHotspot,
    AudioOut,
    AudioIn,
    Camera,
    Touchpad,
    KeyboardBacklight,
}

impl FeatureId {
    pub const ALL: [FeatureId; 8] = [
        Self::Wifi,
        Self::Bluetooth,
        Self::MobileHotspot,
        Self::AudioOut,
        Self::AudioIn,
        Self::Camera,
        Self::Touchpad,
        Self::KeyboardBacklight,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::Wifi => "Wi-Fi",
            Self::Bluetooth => "Bluetooth",
            Self::MobileHotspot => "Mobile hotspot",
            Self::AudioOut => "Sound output",
            Self::AudioIn => "Microphone",
            Self::Camera => "Camera",
            Self::Touchpad => "Touchpad",
            Self::KeyboardBacklight => "Keyboard Fn keys and backlight",
        }
    }
}

/// The layers of a feature, bottom-up (§6.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum NodeLayer {
    Hardware,
    Driver,
    Service,
    Configuration,
    Test,
}

/// ✓ / ✗ / ? for one node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum NodeStatus {
    Ok { detail: String },
    Failed { detail: String },
    Unknown { reason: String },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GraphNode {
    pub layer: NodeLayer,
    pub label: String,
    pub status: NodeStatus,
    /// Devices this node was judged from (keys into the device list).
    pub device_keys: Vec<String>,
}

/// A short manual check for what can't be verified automatically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct GuidedCheck {
    pub title: String,
    /// Rough time it takes, e.g. 30.
    pub seconds: u32,
    pub steps: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum FeatureVerdict {
    /// Every node passed.
    Working,
    /// A node failed; `lowest_failed` names it.
    Failing,
    /// Nothing failed, but some nodes couldn't be checked.
    Unverified,
    /// The hardware isn't there, so there's nothing to fix.
    NotPresent,
}

/// One feature's dependency chain: hardware → driver → service → configuration → test.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct FeatureGraph {
    pub feature: FeatureId,
    pub title: String,
    /// Bottom-up: `nodes[0]` is the hardware.
    pub nodes: Vec<GraphNode>,
    /// Index into `nodes` of the lowest node that failed (§6.5).
    pub lowest_failed: Option<u32>,
    pub verdict: FeatureVerdict,
    pub summary: String,
    pub advice: Advice,
    pub guided: Option<GuidedCheck>,
}

/// Everything the Drivers & Devices page shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub struct DevicesReport {
    pub devices: Availability<Vec<Device>>,
    pub features: Vec<FeatureGraph>,
    pub collected_unix_ms: f64,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn internally_tagged() {
        assert_eq!(
            serde_json::to_value(DeviceState::DriverError { code: 43 }).unwrap(),
            json!({"kind": "driverError", "code": 43})
        );
        assert_eq!(serde_json::to_value(DeviceState::Disabled).unwrap(), json!({"kind": "disabled"}));
        assert_eq!(
            serde_json::to_value(Advice::StartService { service: "Windows Audio".into(), name: "Audiosrv".into() }).unwrap(),
            json!({"kind": "startService", "service": "Windows Audio", "name": "Audiosrv"})
        );
        assert_eq!(
            serde_json::to_value(NodeStatus::Unknown { reason: "r".into() }).unwrap(),
            json!({"kind": "unknown", "reason": "r"})
        );
    }

    #[test]
    fn only_driver_advice_is_driver_advice() {
        assert!(Advice::InstallDriver.is_driver_advice());
        assert!(Advice::ReinstallDriver.is_driver_advice());
        for a in [
            Advice::NoAction,
            Advice::ReEnableDevice,
            Advice::CheckHardware,
            Advice::StartService { service: "x".into(), name: "x".into() },
            Advice::ChangeSetting { setting: "x".into() },
            Advice::FollowGuidedCheck,
        ] {
            assert!(!a.is_driver_advice(), "{a:?}");
        }
    }

    #[test]
    fn camel_case_fields() {
        let g = FeatureGraph {
            feature: FeatureId::Wifi,
            title: "Wi-Fi".into(),
            nodes: Vec::new(),
            lowest_failed: Some(1),
            verdict: FeatureVerdict::Failing,
            summary: String::new(),
            advice: Advice::NoAction,
            guided: None,
        };
        let v = serde_json::to_value(g).unwrap();
        assert_eq!(v["lowestFailed"], json!(1));
        assert_eq!(v["verdict"], json!("failing"));
    }
}
