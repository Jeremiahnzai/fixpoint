//! macOS devices (M8, read-only): one `system_profiler -json` run lists Wi-Fi, Bluetooth,
//! audio, cameras and built-in input devices, and their radio switches. macOS manages these
//! itself, so there are no services to check and no driver updates (spec §9).

use fp_model::Availability;

use crate::devices::{
    Backlight, Consent, ConsentKind, DeviceProbe, Radio, RadioSwitch, RawDevice, ServiceReading, ServiceRole,
};
use crate::macos::profiler;
use crate::macos_parse::{profile, Profile};

const TYPES: [&str; 6] =
    ["SPAirPortDataType", "SPBluetoothDataType", "SPAudioDataType", "SPCameraDataType", "SPSPIDataType", "SPUSBDataType"];

/// Reads `system_profiler` once per probe; every method answers from that one run.
#[derive(Default)]
pub(crate) struct MacDeviceProbe {
    read: Option<Result<Profile, String>>,
}

impl MacDeviceProbe {
    fn profile(&mut self) -> &Result<Profile, String> {
        self.read.get_or_insert_with(|| profiler(&TYPES).map(|v| profile(&v)))
    }

    fn radio_reading(&mut self, pick: fn(&Profile) -> Option<RadioSwitch>) -> Availability<RadioSwitch> {
        match self.profile() {
            Ok(p) => pick(p).map_or_else(|| Availability::not_supported("macOS didn't report this switch"), Availability::Value),
            Err(e) => Availability::Error(e.clone()),
        }
    }
}

impl DeviceProbe for MacDeviceProbe {
    fn devices(&mut self) -> Result<Vec<RawDevice>, String> {
        self.profile().as_ref().map(|p| p.devices.clone()).map_err(Clone::clone)
    }

    fn service(&mut self, _role: ServiceRole) -> ServiceReading {
        ServiceReading {
            display: "macOS".into(),
            name: String::new(),
            status: Availability::not_supported("macOS runs these parts itself; there's no service to check"),
        }
    }

    fn consent(&mut self, _kind: ConsentKind) -> Availability<Consent> {
        Availability::not_supported("macOS asks per app, and FixPoint can't read those answers. See System Settings › Privacy & Security")
    }

    fn wifi_links(&mut self) -> Availability<Vec<bool>> {
        match self.profile() {
            Ok(p) => Availability::Value(p.wifi_links.clone()),
            Err(e) => Availability::Error(e.clone()),
        }
    }

    fn radio(&mut self, radio: Radio) -> Availability<RadioSwitch> {
        match radio {
            Radio::Wifi => self.radio_reading(|p| p.wifi_radio),
            Radio::Bluetooth => self.radio_reading(|p| p.bluetooth_radio),
        }
    }

    fn keyboard_backlight(&mut self) -> Availability<Backlight> {
        Availability::not_supported("macOS doesn't let apps read the keyboard backlight level")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The macOS CI runner is a VM: few devices, but the read must work and be consistent.
    #[test]
    fn reads_once_and_answers_consistently() {
        let mut p = MacDeviceProbe::default();
        let first = p.devices();
        assert!(first.is_ok(), "{first:?}");
        assert_eq!(p.devices(), first);
        assert!(!p.service(ServiceRole::Wlan).status.is_available());
    }
}
