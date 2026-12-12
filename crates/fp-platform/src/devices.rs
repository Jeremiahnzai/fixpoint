//! Raw device facts for the Drivers & Devices page and the feature graphs (M5).
//! Read-only: nothing here can enable, disable or install anything (H2, H6).

use fp_model::{Availability, DriverDetails};

/// What the OS says about a device, before FixPoint classifies it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RawCondition {
    /// Started, no problem reported.
    Working,
    /// Present, no problem reported, but not started (some devices only start when used).
    NotStarted,
    /// No driver bound (Linux: no `driver` link).
    NoDriver,
    /// A Windows `CM_PROB_*` problem code. 22 means disabled in Device Manager.
    Problem(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RawDevice {
    /// The OS instance ID. Can contain serial numbers: it stays in Rust and is only hashed
    /// into an opaque key for the UI.
    pub instance_id: String,
    pub name: String,
    /// The OS device class (Windows class name; Linux adapters use the same names).
    pub class_name: String,
    pub hardware_ids: Vec<String>,
    pub condition: RawCondition,
    pub driver: Option<DriverDetails>,
}

/// System services the feature graphs depend on, named by role so each OS can map them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ServiceRole {
    Wlan,
    Bluetooth,
    Hotspot,
    Audio,
    AudioEndpoints,
    Camera,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Running,
    Stopped,
    /// Starting, stopping, pausing or paused.
    Changing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartType {
    Automatic,
    /// Started on demand (Windows "Manual", including trigger-start services).
    OnDemand,
    Disabled,
    Other,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ServiceStatus {
    pub state: RunState,
    pub start: StartType,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceReading {
    /// The OS name shown to the user, e.g. "WLAN AutoConfig (WlanSvc)".
    pub display: String,
    /// `Value(None)`: the service isn't installed.
    pub status: Availability<Option<ServiceStatus>>,
}

/// Privacy switches that can turn a feature off.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConsentKind {
    Camera,
    Microphone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Consent {
    Allowed,
    /// Off for this user.
    DeniedForUser,
    /// Off for every user on this device.
    DeniedForDevice,
}

/// Device facts. Every method is read-only and may be slow (call from a blocking thread).
pub trait DeviceProbe: Send {
    fn devices(&mut self) -> Result<Vec<RawDevice>, String>;
    fn service(&mut self, role: ServiceRole) -> ServiceReading;
    fn consent(&mut self, kind: ConsentKind) -> Availability<Consent>;
    /// Whether each Wi-Fi interface is connected.
    fn wifi_links(&mut self) -> Availability<Vec<bool>>;
}
