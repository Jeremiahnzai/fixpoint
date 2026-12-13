//! Firmware updates (fwupd, Linux) through `SystemHost` with a scripted source: hidden where
//! there's no source, refused while lookups are off, listed (and kept for the session) once
//! allowed, and a failure says why. Nothing here touches the machine.

use std::sync::Arc;

use fp_model::helper::HelperRequest;
use fp_model::FirmwareUpdate;
use fp_platform::mock::{MockFirmware, MockPlatform};
use fp_repair::{ActionReport, ActionSink, HelperRunner, HostError, SystemHost};

struct NoHelper;

impl HelperRunner for NoHelper {
    fn run(&self, _: &HelperRequest, _: bool, _: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        panic!("firmware advice never runs the helper");
    }
}

fn update() -> FirmwareUpdate {
    FirmwareUpdate {
        device: "System Firmware".into(),
        vendor: Some("Contoso".into()),
        installed_version: Some("1.2".into()),
        version: "1.3".into(),
        summary: Some("Contoso laptop firmware".into()),
        urgency: Some("high".into()),
        release_date: Some("2026-11-02".into()),
        remote: Some("lvfs".into()),
        needs_restart: true,
    }
}

fn host(firmware: Option<MockFirmware>) -> SystemHost {
    let source = firmware.map(|f| Box::new(f) as Box<dyn fp_platform::FirmwareSource>);
    SystemHost::with_support(Arc::new(MockPlatform::new(vec![10.0])), Box::new(NoHelper), false).with_firmware(source)
}

#[test]
fn no_source_means_no_firmware_panel() {
    let h = host(None);
    assert!(h.driver_status().firmware.is_none());
    assert!(h.firmware_search().is_err());
    assert!(!h.driver_status().sources.iter().any(|s| s.name.contains("fwupd")));
}

#[test]
fn lookups_gate_the_search_and_the_answer_is_kept() {
    let h = host(Some(MockFirmware { available: Ok(()), updates: Ok(vec![update()]) }));
    let status = h.driver_status().firmware.expect("a firmware source");
    assert_eq!((status.unavailable, status.last), (None, None));
    assert!(h.driver_status().sources.iter().any(|s| s.name.contains("fwupd") && s.available));

    let refused = h.firmware_search().unwrap_err();
    assert!(refused.contains("lookups are off"), "{refused}");

    h.set_driver_lookups(true);
    let found = h.firmware_search().unwrap();
    assert_eq!(found.updates, vec![update()]);
    assert_eq!(h.driver_status().firmware.unwrap().last.unwrap().updates.len(), 1);
}

#[test]
fn a_missing_or_failing_fwupd_says_why() {
    let missing = host(Some(MockFirmware {
        available: Err("Firmware updates need fwupd (package fwupd), which isn't installed.".into()),
        updates: Ok(Vec::new()),
    }));
    missing.set_driver_lookups(true);
    let status = missing.driver_status().firmware.unwrap();
    assert!(status.unavailable.unwrap().contains("isn't installed"));
    assert!(missing.firmware_search().unwrap_err().contains("isn't installed"));
    assert!(missing.driver_status().sources.iter().any(|s| s.name.contains("fwupd") && !s.available));

    let failing = host(Some(MockFirmware { available: Ok(()), updates: Err("fwupd couldn't list firmware updates: x".into()) }));
    failing.set_driver_lookups(true);
    assert!(failing.firmware_search().unwrap_err().starts_with("fwupd couldn't"));
    assert!(failing.driver_status().firmware.unwrap().last.is_none());
}
