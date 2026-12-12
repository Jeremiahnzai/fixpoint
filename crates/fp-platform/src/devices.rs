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
    /// IDs a less specific driver can match (Windows compatible IDs). Used to match driver
    /// updates to devices (M7); never shown.
    pub compatible_ids: Vec<String>,
    pub condition: RawCondition,
    pub driver: Option<DriverDetails>,
    /// The installed driver's INF name in the driver store (`oem12.inf` for one added after
    /// Windows was installed). Used to undo a driver update (M7).
    pub inf_name: Option<String>,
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

impl ServiceRole {
    pub const ALL: [ServiceRole; 6] =
        [Self::Wlan, Self::Bluetooth, Self::Hotspot, Self::Audio, Self::AudioEndpoints, Self::Camera];

    /// The Windows service behind the role, and the name Services (services.msc) shows.
    pub fn windows_service(self) -> (&'static str, &'static str) {
        match self {
            Self::Wlan => ("WlanSvc", "WLAN AutoConfig"),
            Self::Bluetooth => ("bthserv", "Bluetooth Support Service"),
            Self::Hotspot => ("icssvc", "Windows Mobile Hotspot Service"),
            Self::Audio => ("Audiosrv", "Windows Audio"),
            Self::AudioEndpoints => ("AudioEndpointBuilder", "Windows Audio Endpoint Builder"),
            Self::Camera => ("FrameServer", "Windows Camera Frame Server"),
        }
    }

    /// The role whose Windows service is `name` (case-insensitive).
    pub fn from_windows_service(name: &str) -> Option<ServiceRole> {
        Self::ALL.into_iter().find(|r| r.windows_service().0.eq_ignore_ascii_case(name))
    }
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

#[derive(Debug, Clone, PartialEq)]
pub struct ServiceReading {
    /// The OS name shown to the user, e.g. "WLAN AutoConfig (WlanSvc)".
    pub display: String,
    /// The OS service name, e.g. `WlanSvc`. Empty where services aren't checked.
    pub name: String,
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
    /// Whether a radio is switched on (Linux rfkill). Windows doesn't expose this without
    /// the Radio Manager UWP API, so the default says it can't be read.
    fn radio(&mut self, _radio: Radio) -> Availability<RadioSwitch> {
        Availability::not_supported("This operating system's radio switches can't be read")
    }
    /// The keyboard backlight's brightness (Linux `/sys/class/leds/*kbd_backlight`).
    fn keyboard_backlight(&mut self) -> Availability<Backlight> {
        Availability::not_supported("The keyboard backlight is run by the PC maker's firmware and software, which FixPoint can't read")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Radio {
    Wifi,
    Bluetooth,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RadioSwitch {
    On,
    /// Off in software: Airplane mode, the network menu or an Fn key handled by the OS.
    OffInSoftware,
    /// Off by a hardware switch or a firmware-handled Fn key.
    OffByHardware,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backlight {
    pub level: u32,
    pub max: u32,
}
