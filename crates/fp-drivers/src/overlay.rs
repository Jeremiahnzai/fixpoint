//! Driver update states in the device list (§5): a device with a listed newer driver is
//! "possibly outdated"; one whose update passed every trust check has an "update
//! available". Only devices that otherwise look fine change state, so a fault is never
//! hidden; a device with a missing or failed driver keeps its state and its explanation
//! says that Windows Update has a driver for it.

use fp_model::{CandidateState, Device, DeviceState, DriverCandidate};

fn note_on_fault(d: &mut Device, candidates: &[DriverCandidate]) {
    let usable = |c: &&DriverCandidate| c.device_key == d.key && matches!(c.state, CandidateState::Found | CandidateState::Verified);
    let Some(c) = candidates.iter().find(usable) else { return };
    let version = c.package.as_ref().map(|p| p.version.as_str()).or(c.listed_version.as_deref()).unwrap_or("a driver");
    let next = if c.state == CandidateState::Verified {
        "It passed every trust check; install it from the Repair Centre."
    } else {
        "Use Download & check in Drivers → Driver updates."
    };
    d.explanation = format!("{} {} lists driver {version} for this device. {next}", d.explanation.trim_end(), c.source.label());
}

pub fn overlay(devices: &mut [Device], candidates: &[DriverCandidate]) {
    for d in devices.iter_mut() {
        if matches!(d.state, DeviceState::DriverMissing | DeviceState::DriverError { .. }) {
            note_on_fault(d, candidates);
            continue;
        }
        if !matches!(d.state, DeviceState::Ok | DeviceState::UnableToVerify) {
            continue;
        }
        let mine = || candidates.iter().filter(|c| c.device_key == d.key);
        if let Some(c) = mine().find(|c| c.state == CandidateState::Verified) {
            let version = c.package.as_ref().map_or("a newer version", |p| p.version.as_str());
            d.state = DeviceState::UpdateAvailable;
            d.explanation = format!(
                "Driver {version} from {} passed every trust check. Install it from the Repair Centre; a restore point is made first.",
                c.source.label()
            );
        } else if let Some(c) = mine().find(|c| c.state == CandidateState::Found) {
            let version = c.listed_version.as_deref().unwrap_or("a newer version");
            d.state = DeviceState::PossiblyOutdated;
            d.explanation = format!(
                "{} lists driver {version} for this device. It hasn't been downloaded and checked yet (Drivers → Driver updates).",
                c.source.label()
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use fp_model::{Advice, Availability, DeviceGroup, DriverSource, PackageFacts, TrustCheck};

    fn device(key: &str, state: DeviceState) -> Device {
        Device {
            key: key.into(),
            name: "Device".into(),
            class_name: "Bluetooth".into(),
            group: DeviceGroup::Bluetooth,
            state,
            problem_code: None,
            explanation: "Working".into(),
            advice: Advice::NoAction,
            driver: Availability::NotSupported { reason: "test".into() },
            hardware_id: Availability::NotSupported { reason: "test".into() },
        }
    }

    fn candidate(device_key: &str, state: CandidateState) -> DriverCandidate {
        DriverCandidate {
            key: format!("d-{device_key}"),
            device_key: device_key.into(),
            device_name: "Device".into(),
            title: "T".into(),
            source: DriverSource::WindowsUpdate,
            provider: None,
            listed_version: Some("2.0".into()),
            listed_date: None,
            installed: None,
            size_bytes: None,
            state,
            gate: Vec::new(),
            package: Some(PackageFacts { inf: "a.inf".into(), version: "2.0.0.1".into(), date: "2025-01-01".into(), signer: "s".into(), files: 2 }),
        }
    }

    #[test]
    fn states_follow_the_candidates_and_never_hide_a_fault() {
        let mut list = vec![
            device("a", DeviceState::Ok),
            device("b", DeviceState::UnableToVerify),
            device("c", DeviceState::DriverError { code: 10 }),
            device("d", DeviceState::Ok),
            device("e", DeviceState::Ok),
        ];
        let rejected = CandidateState::Rejected { check: TrustCheck::Signature, reason: "bad".into() };
        overlay(
            &mut list,
            &[
                candidate("a", CandidateState::Found),
                candidate("b", CandidateState::Verified),
                candidate("c", CandidateState::Verified),
                candidate("d", rejected),
            ],
        );
        assert_eq!(list[0].state, DeviceState::PossiblyOutdated);
        assert!(list[0].explanation.contains("2.0"));
        assert_eq!(list[1].state, DeviceState::UpdateAvailable);
        assert!(list[1].explanation.contains("2.0.0.1"));
        assert_eq!(list[2].state, DeviceState::DriverError { code: 10 }, "a fault stays visible");
        assert!(list[2].explanation.starts_with("Working") && list[2].explanation.contains("2.0.0.1"), "{}", list[2].explanation);
        assert!(list[2].explanation.contains("Repair Centre"));
        assert_eq!(list[3].state, DeviceState::Ok, "a rejected update says nothing about the device");
        assert_eq!(list[4].state, DeviceState::Ok);
    }
}
