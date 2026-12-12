//! The Windows [`DeviceProbe`]: SetupAPI devices, service states, camera and microphone
//! privacy switches, Wi-Fi link state. Everything is read-only.

use fp_model::Availability;

use super::registry::{self, RegError, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
use super::{devices, services, wifi};
use crate::devices::{Consent, ConsentKind, DeviceProbe, RawDevice, ServiceReading, ServiceRole};

const CONSENT_STORE: &str = r"Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore";

pub(crate) struct WinDeviceProbe;

/// The service behind each role, and the name Services (services.msc) shows for it.
pub(crate) fn service_name(role: ServiceRole) -> (&'static str, &'static str) {
    match role {
        ServiceRole::Wlan => ("WlanSvc", "WLAN AutoConfig"),
        ServiceRole::Bluetooth => ("bthserv", "Bluetooth Support Service"),
        ServiceRole::Hotspot => ("icssvc", "Windows Mobile Hotspot Service"),
        ServiceRole::Audio => ("Audiosrv", "Windows Audio"),
        ServiceRole::AudioEndpoints => ("AudioEndpointBuilder", "Windows Audio Endpoint Builder"),
        ServiceRole::Camera => ("FrameServer", "Windows Camera Frame Server"),
    }
}

fn denied(root: registry::Hkey, path: &str) -> Result<bool, RegError> {
    Ok(registry::string_value(root, path, "Value")?.is_some_and(|v| v.eq_ignore_ascii_case("Deny")))
}

fn consent(kind: ConsentKind) -> Result<Consent, RegError> {
    let store = match kind {
        ConsentKind::Camera => format!(r"{CONSENT_STORE}\webcam"),
        ConsentKind::Microphone => format!(r"{CONSENT_STORE}\microphone"),
    };
    if denied(HKEY_LOCAL_MACHINE, &store)? {
        return Ok(Consent::DeniedForDevice);
    }
    // "Let apps access…" and, separately, "Let desktop apps access…".
    if denied(HKEY_CURRENT_USER, &store)? || denied(HKEY_CURRENT_USER, &format!(r"{store}\NonPackaged"))? {
        return Ok(Consent::DeniedForUser);
    }
    Ok(Consent::Allowed)
}

impl DeviceProbe for WinDeviceProbe {
    fn devices(&mut self) -> Result<Vec<RawDevice>, String> {
        devices::present_devices()
    }

    fn service(&mut self, role: ServiceRole) -> ServiceReading {
        let (name, display) = service_name(role);
        ServiceReading { display: format!("{display} ({name})"), status: services::status(name) }
    }

    fn consent(&mut self, kind: ConsentKind) -> Availability<Consent> {
        match consent(kind) {
            Ok(c) => Availability::Value(c),
            Err(RegError::AccessDenied) => Availability::PermissionRequired,
            Err(RegError::Other(code)) => Availability::Error(format!("The privacy setting couldn't be read (error {code})")),
        }
    }

    fn wifi_links(&mut self) -> Availability<Vec<bool>> {
        wifi::links()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn answers_every_question_on_this_machine() {
        let mut p = WinDeviceProbe;
        assert!(!p.devices().unwrap().is_empty());
        for role in [ServiceRole::Wlan, ServiceRole::Audio, ServiceRole::Camera] {
            // Installed or not, the answer is never an error.
            assert!(p.service(role).status.is_available(), "{role:?}");
        }
        assert!(p.consent(ConsentKind::Camera).is_available());
    }
}
