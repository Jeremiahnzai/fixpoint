//! Scripted device facts for headless tests. The default is a machine with no devices,
//! every service running and both privacy switches on.

use std::collections::HashMap;

use fp_model::{Availability, DriverDetails};

use crate::devices::{
    Consent, ConsentKind, DeviceProbe, RawCondition, RawDevice, RunState, ServiceReading, ServiceRole, ServiceStatus,
    StartType,
};

#[derive(Clone)]
pub struct MockDevices {
    pub devices: Result<Vec<RawDevice>, String>,
    /// Roles missing here are running and automatic.
    pub services: HashMap<ServiceRole, Availability<Option<ServiceStatus>>>,
    pub camera: Availability<Consent>,
    pub microphone: Availability<Consent>,
    pub wifi: Availability<Vec<bool>>,
}

impl Default for MockDevices {
    fn default() -> Self {
        Self {
            devices: Ok(Vec::new()),
            services: HashMap::new(),
            camera: Availability::Value(Consent::Allowed),
            microphone: Availability::Value(Consent::Allowed),
            wifi: Availability::Value(Vec::new()),
        }
    }
}

pub const RUNNING: ServiceStatus = ServiceStatus { state: RunState::Running, start: StartType::Automatic };

/// A device for tests. The instance ID is derived from the name.
pub fn raw_device(name: &str, class: &str, hardware_id: &str, condition: RawCondition) -> RawDevice {
    RawDevice {
        instance_id: format!(r"TEST\{}\0001", name.replace(' ', "_")),
        name: name.into(),
        class_name: class.into(),
        hardware_ids: vec![hardware_id.into()],
        compatible_ids: Vec::new(),
        condition,
        driver: Some(DriverDetails {
            version: Some("1.2.3.4".into()),
            date: Some("2024-05-01".into()),
            provider: Some("Contoso".into()),
        }),
        inf_name: Some("oem7.inf".into()),
    }
}

pub(crate) struct MockDeviceProbe(pub(crate) MockDevices);

impl DeviceProbe for MockDeviceProbe {
    fn devices(&mut self) -> Result<Vec<RawDevice>, String> {
        self.0.devices.clone()
    }

    fn service(&mut self, role: ServiceRole) -> ServiceReading {
        ServiceReading {
            display: format!("{role:?} service"),
            name: role.windows_service().0.to_owned(),
            status: self.0.services.get(&role).cloned().unwrap_or(Availability::Value(Some(RUNNING))),
        }
    }

    fn consent(&mut self, kind: ConsentKind) -> Availability<Consent> {
        match kind {
            ConsentKind::Camera => self.0.camera.clone(),
            ConsentKind::Microphone => self.0.microphone.clone(),
        }
    }

    fn wifi_links(&mut self) -> Availability<Vec<bool>> {
        self.0.wifi.clone()
    }
}
