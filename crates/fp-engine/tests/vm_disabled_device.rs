//! M5 DoD: "a disabled device is detected as `Disabled`". This disables a real device, so it
//! must only ever run in a throwaway VM (§11, H6): it needs `--features vm-tests` *and*
//! `FIXPOINT_VM=1`, which only the CI runner sets. The device is turned back on afterwards,
//! even if an assertion fails.
#![cfg(all(windows, feature = "vm-tests"))]

use std::process::Command;

use fp_engine::graphs;
use fp_model::DeviceState;

/// Virtual devices that nothing on a CI runner depends on, most harmless first: the kernel
/// debugger's network adapter, the Remote Desktop redirector bus, the SMBIOS driver.
const CANDIDATES: [&str; 4] = [r"ROOT\KDNIC\", r"ROOT\RDPBUS\", r"ROOT\MSSMBIOS\", r"ROOT\UMBUS\"];

fn pnputil(args: &[&str]) -> (i32, String) {
    // Arguments are passed as a list, never through a shell (H3).
    let out = Command::new("pnputil.exe").args(args).output().expect("pnputil runs");
    let text = String::from_utf8_lossy(&out.stdout).into_owned() + &String::from_utf8_lossy(&out.stderr);
    (out.status.code().unwrap_or(-1), text)
}

/// Turns the device back on when dropped, so a failed assertion can't leave it off.
struct Reenable(String);

impl Drop for Reenable {
    fn drop(&mut self) {
        let (code, text) = pnputil(&["/enable-device", &self.0]);
        eprintln!("re-enabled {} (exit {code}): {}", self.0, text.trim());
    }
}

fn state_of(instance_id: &str) -> Option<(DeviceState, Option<u32>)> {
    let facts = graphs::gather(&mut *fp_platform::native().device_probe());
    let key = fp_engine::devices::key(instance_id);
    let list = facts.devices.expect("device list");
    list.iter().find(|(_, d)| d.key == key).map(|(_, d)| (d.state, d.problem_code))
}

#[test]
fn a_disabled_device_is_detected_as_disabled() {
    assert_eq!(std::env::var("FIXPOINT_VM").as_deref(), Ok("1"), "refusing to disable a device outside a VM");
    let mut probe = fp_platform::native().device_probe();
    let devices = probe.devices().expect("device list");
    let mut tried = Vec::new();
    for prefix in CANDIDATES {
        let Some(raw) = devices.iter().find(|d| d.instance_id.to_ascii_uppercase().starts_with(prefix)) else {
            continue;
        };
        let id = raw.instance_id.clone();
        let before = state_of(&id).map(|s| s.0);
        assert_ne!(before, Some(DeviceState::Disabled), "{id} was already off; leave it alone");
        let (code, text) = pnputil(&["/disable-device", &id]);
        let guard = Reenable(id.clone());
        eprintln!("disabled {id} (exit {code}): {}", text.trim());
        if code != 0 {
            // Not disableable without a restart on this image; try the next one.
            tried.push(format!("{id}: exit {code}"));
            drop(guard);
            continue;
        }
        let (state, problem) = state_of(&id).expect("the disabled device is still listed");
        assert_eq!(state, DeviceState::Disabled, "{id}");
        assert_eq!(problem, Some(22), "{id}");

        // The full report says the same, and gives no driver advice for it.
        let report = graphs::report(&graphs::gather(&mut *fp_platform::native().device_probe()), 0.0);
        let key = fp_engine::devices::key(&id);
        let listed = report.devices.value().expect("devices");
        let device = listed.iter().find(|d| d.key == key).expect("listed in the report");
        assert!(!device.advice.is_driver_advice(), "{:?}", device.advice);

        drop(guard);
        assert_eq!(state_of(&id).map(|s| s.0), before, "{id} is back as it was");
        return;
    }
    panic!("no candidate device could be disabled: {tried:?}");
}
