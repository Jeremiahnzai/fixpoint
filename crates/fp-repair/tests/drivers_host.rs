//! Driver updates through `SystemHost` on a mock platform, with a scripted source and a
//! scripted helper: lookups stay off until allowed, listings are matched and checked,
//! only a package that passed every check becomes installable, and an install can be
//! undone. Nothing here touches the machine.

use std::sync::{Arc, Mutex};

use fp_drivers::{Catalog, Listed, SourceError};
use fp_model::helper::{HelperEvent, HelperRequest};
use fp_model::{CandidateState, DriverMessage, DriverSource, PlanKind, TrustCheck};
use fp_platform::mock::{raw_device, MockPlatform};
use fp_platform::RawCondition;
use fp_repair::{offers, ActionReport, ActionSink, HelperRunner, HostError, Probe, RepairHost, SystemHost};

const UPDATE: &str = "fac1fb01-e980-48a1-9e36-53f80abed5fc";
const HWID: &str = r"USB\VID_8087&PID_0AAA";

struct Source(Result<Vec<Listed>, SourceError>);

impl Catalog for Source {
    fn source(&self) -> DriverSource {
        DriverSource::WindowsUpdate
    }
    fn available(&self) -> Result<(), String> {
        Ok(())
    }
    fn search(&self) -> Result<Vec<Listed>, SourceError> {
        self.0.clone()
    }
}

fn listed(update: &str, hwid: &str, version: &str, date: &str) -> Listed {
    Listed {
        update_id: update.into(),
        title: format!("Contoso - Bluetooth - {version}"),
        hardware_id: hwid.into(),
        provider: Some("Contoso".into()),
        class: Some("Bluetooth".into()),
        date: Some(date.into()),
        size_bytes: Some(60_000.0),
    }
}

/// Replays helper events; records what it was asked to run.
struct Script {
    events: Vec<HelperEvent>,
    result: Result<ActionReport, HostError>,
    asked: Arc<Mutex<Vec<HelperRequest>>>,
}

impl HelperRunner for Script {
    fn run(&self, req: &HelperRequest, elevate: bool, sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        assert!(elevate, "driver actions always run elevated");
        req.validate().expect("only well-formed requests reach the helper");
        self.asked.lock().unwrap().push(req.clone());
        for ev in &self.events {
            match ev {
                HelperEvent::Step { step } => sink.step(step),
                other => sink.event(other),
            }
        }
        self.result.clone()
    }
}

fn gate_events(fail: Option<(TrustCheck, &str)>) -> Vec<HelperEvent> {
    TrustCheck::ALL
        .iter()
        .map(|c| {
            let passed = match fail {
                Some((f, _)) if f == *c => Some(false),
                Some((f, _)) if f < *c => None,
                _ => Some(true),
            };
            let detail = fail.filter(|(f, _)| f == c).map_or("ok".to_owned(), |(_, d)| d.to_owned());
            HelperEvent::Gate { check: c.slug().into(), passed, detail }
        })
        .collect()
}

fn staged() -> HelperEvent {
    HelperEvent::Staged {
        staging: "FixPoint-0123456789abcdef".into(),
        inf: "contoso.inf".into(),
        version: "2.0.0.0".into(),
        date: "2025-01-01".into(),
        signer: "Microsoft Windows Hardware Compatibility Publisher".into(),
        files: 3,
    }
}

fn ok() -> Result<ActionReport, HostError> {
    Ok(ActionReport { ok: true, detail: "done".into(), restart: false })
}

fn setup(listing: Vec<Listed>, events: Vec<HelperEvent>, result: Result<ActionReport, HostError>) -> (SystemHost, Arc<Mutex<Vec<HelperRequest>>>) {
    let mut platform = MockPlatform::new(vec![10.0]);
    platform.devices.devices = Ok(vec![raw_device("Contoso Bluetooth", "Bluetooth", HWID, RawCondition::Working)]);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let runner = Script { events, result, asked: Arc::clone(&asked) };
    let host = SystemHost::with_support(Arc::new(platform), Box::new(runner), true).with_catalog(Box::new(Source(Ok(listing))));
    (host, asked)
}

fn newer() -> Vec<Listed> {
    vec![
        listed(UPDATE, HWID, "2.0.0.0", "2025-01-01"),
        listed("0b5c2d3e-0000-4000-8000-000000000001", r"PCI\VEN_FFFF&DEV_0001", "9.0.0.0", "2025-01-01"),
    ]
}

#[test]
fn nothing_is_looked_up_until_allowed() {
    let (host, asked) = setup(newer(), Vec::new(), ok());
    assert!(!host.driver_status().lookups_allowed, "off by default");
    let err = host.driver_search().unwrap_err();
    assert!(err.contains("Settings"), "{err}");
    assert!(host.driver_status().last.is_none());
    assert!(asked.lock().unwrap().is_empty());
}

#[test]
fn listings_are_matched_to_devices_and_checked() {
    let older = vec![listed(UPDATE, HWID, "1.0.0.0", "2023-01-01")];
    let (host, _) = setup(older, Vec::new(), ok());
    host.set_driver_lookups(true);
    let s = host.driver_search().unwrap();
    assert_eq!(s.candidates.len(), 1);
    assert!(matches!(&s.candidates[0].state, CandidateState::Rejected { check: TrustCheck::Newer, .. }), "{:?}", s.candidates[0].state);

    let (host, _) = setup(newer(), Vec::new(), ok());
    host.set_driver_lookups(true);
    let s = host.driver_search().unwrap();
    assert_eq!((s.candidates.len(), s.unmatched), (1, 1), "the PCI listing is for a device this PC doesn't have");
    let c = &s.candidates[0];
    assert_eq!(c.state, CandidateState::Found);
    assert_eq!(c.listed_version.as_deref(), Some("2.0.0.0"));
    assert!(!c.key.contains("TEST") && !c.device_key.contains("TEST"), "instance IDs stay in Rust");
    assert!(host.driver_targets().is_empty(), "found isn't installable");
}

#[test]
fn a_package_that_passes_every_check_becomes_installable() {
    let mut events = vec![HelperEvent::Step { step: "download".into() }, HelperEvent::Bytes { done: 30_000.0, total: Some(60_000.0) }];
    events.extend(gate_events(None));
    events.push(staged());
    let (host, asked) = setup(newer(), events, ok());
    host.set_driver_lookups(true);
    let key = host.driver_search().unwrap().candidates[0].key.clone();

    let mut seen = Vec::new();
    let (c, summary) = host.driver_check(&key, &mut |m| seen.push(m)).unwrap();
    assert_eq!(c.state, CandidateState::Verified, "{summary}");
    assert_eq!(c.package.as_ref().map(|p| p.version.as_str()), Some("2.0.0.0"));
    assert!(seen.iter().any(|m| matches!(m, DriverMessage::Bytes { percent: Some(p), bytes_per_s: None, .. } if (*p - 50.0).abs() < 0.01)));
    assert_eq!(seen.iter().filter(|m| matches!(m, DriverMessage::Gate { .. })).count(), 8);
    assert!(matches!(&asked.lock().unwrap()[0], HelperRequest::DownloadDriver { update_id, .. } if update_id == UPDATE));

    let offers = offers(&host, &[], false);
    let o = offers.iter().find(|o| o.plan.id == PlanKind::UpdateDriver.id(Some(&key))).expect("offered");
    assert!(o.unavailable.is_none() && o.plan.steps[0].id == "restore");
    let t = host.resolve(PlanKind::UpdateDriver, Some(&key)).unwrap();
    assert!(matches!(&t.action, HelperRequest::InstallDriver { staging, inf, version, .. }
        if staging == "FixPoint-0123456789abcdef" && inf == "contoso.inf" && version == "2.0.0.0"));
}

#[test]
fn a_failed_check_is_rejected_and_never_installable() {
    for (check, why) in [
        (TrustCheck::Transport, "The download didn't finish: the connection to Windows Update was lost"),
        (TrustCheck::Architecture, "No section for x64 processors"),
        (TrustCheck::PackageHash, "contoso.sys doesn't match the signed catalog"),
        (TrustCheck::Signature, "The catalog's signature isn't valid"),
    ] {
        let fail = Ok(ActionReport { ok: false, detail: why.into(), restart: false });
        let (host, _) = setup(newer(), gate_events(Some((check, why))), fail);
        host.set_driver_lookups(true);
        let key = host.driver_search().unwrap().candidates[0].key.clone();
        let (c, summary) = host.driver_check(&key, &mut |_| {}).unwrap();
        assert!(matches!(&c.state, CandidateState::Rejected { check: got, .. } if *got == check), "{check:?}: {:?}", c.state);
        assert!(summary.contains("Nothing was installed"), "{summary}");
        assert!(host.driver_targets().is_empty());
        assert!(host.resolve(PlanKind::UpdateDriver, Some(&key)).is_err());
    }
}

#[test]
fn staged_without_every_line_passing_isnt_trusted() {
    let mut events = gate_events(None);
    events.pop();
    events.push(staged());
    let (host, _) = setup(newer(), events, ok());
    host.set_driver_lookups(true);
    let key = host.driver_search().unwrap().candidates[0].key.clone();
    assert!(host.driver_check(&key, &mut |_| {}).is_err(), "seven of eight lines isn't enough");
    assert!(host.resolve(PlanKind::UpdateDriver, Some(&key)).is_err());
}

#[test]
fn declining_the_prompt_downloads_nothing() {
    let (host, _) = setup(newer(), Vec::new(), Err(HostError::ElevationDenied));
    host.set_driver_lookups(true);
    let key = host.driver_search().unwrap().candidates[0].key.clone();
    let err = host.driver_check(&key, &mut |_| {}).unwrap_err();
    assert!(err.contains("declined"), "{err}");
    assert_eq!(host.driver_status().last.unwrap().candidates[0].state, CandidateState::Found);
}

#[test]
fn an_install_records_its_package_so_it_can_be_removed() {
    let mut events = gate_events(None);
    events.push(staged());
    events.push(HelperEvent::Published { inf: "oem12.inf".into() });
    let (host, asked) = setup(newer(), events, ok());
    host.set_driver_lookups(true);
    let key = host.driver_search().unwrap().candidates[0].key.clone();
    host.driver_check(&key, &mut |_| {}).unwrap();
    assert!(host.resolve(PlanKind::RemoveDriver, Some(&key)).is_err(), "nothing installed yet");

    let t = host.resolve(PlanKind::UpdateDriver, Some(&key)).unwrap();
    struct Quiet;
    impl ActionSink for Quiet {
        fn step(&mut self, _: &str) {}
        fn progress(&mut self, _: Option<f32>, _: &str) {}
        fn line(&mut self, _: &str) {}
        fn health(&mut self, _: &str, _: Option<bool>, _: &str) {}
    }
    host.run(&t.action, true, &mut Quiet).unwrap();
    assert!(matches!(asked.lock().unwrap().last(), Some(HelperRequest::InstallDriver { .. })));

    // The mock device reports version 1.2.3.4: reading for that version passes and marks
    // the candidate installed.
    let Probe::Driver { device_key, candidate_key, .. } = t.probe else { panic!("driver probe") };
    let probe = Probe::Driver { device_key, candidate_key, version: "1.2.3.4".into() };
    assert_eq!(host.read(&probe).state, fp_repair::CheckState::Pass);
    assert_eq!(host.driver_status().last.unwrap().candidates[0].state, CandidateState::Installed);

    let undo = host.resolve(PlanKind::RemoveDriver, Some(&key)).unwrap();
    assert_eq!(undo.action, HelperRequest::RemoveDriver { inf: "oem12.inf".into() });
    // The mock device uses oem7.inf, so oem12.inf is no longer in use.
    assert_eq!(host.read(&undo.probe).state, fp_repair::CheckState::Pass);
}
