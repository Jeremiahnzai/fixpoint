//! `SystemHost` on a mock platform: what it offers and refuses before anything runs.

use std::sync::Arc;

use fp_model::helper::HelperRequest;
use fp_model::{Availability, PlanKind};
use fp_platform::mock::MockPlatform;
use fp_platform::{StartupItem, StartupList, StartupSwitch};
use fp_repair::{offers, ActionReport, ActionSink, HelperRunner, HostError, RepairHost, SystemHost};

struct NeverRuns;

impl HelperRunner for NeverRuns {
    fn run(&self, _req: &HelperRequest, _elevate: bool, _sink: &mut dyn ActionSink) -> Result<ActionReport, HostError> {
        panic!("nothing should run in these tests");
    }
}

fn entry(name: &str, value: &str, machine: bool) -> StartupItem {
    let mut item = StartupItem::new(name, "Run key");
    item.switch = Some(StartupSwitch { machine, sub: "Run", value: value.into() });
    item
}

fn host() -> SystemHost {
    let mut platform = MockPlatform::new(vec![10.0]);
    platform.scan.startup = Availability::Value(StartupList {
        enabled: vec![entry("SecurityHealth", "SecurityHealth", true), entry("Contoso Chat ", "ContosoChat", false)],
        disabled: 0,
        source: "mock".into(),
    });
    SystemHost::with_support(Arc::new(platform), Box::new(NeverRuns), true)
}

#[test]
fn windows_security_is_never_offered_for_switching_off() {
    let host = host();
    let targets = host.startup_targets().unwrap();
    assert_eq!(targets.len(), 1);
    assert_eq!(targets[0].1, "Contoso Chat", "names are shown without stray spaces");

    let list = offers(&host, &[], false);
    let startup: Vec<_> = list.iter().filter(|o| o.plan.id.0.starts_with("disable-startup:")).collect();
    assert_eq!(startup.len(), 1);
    assert!(startup[0].plan.title.contains("Contoso Chat"));
    assert!(!list.iter().any(|o| o.plan.title.contains("SecurityHealth")));
}

#[test]
fn a_disable_request_for_windows_security_is_refused_even_by_key() {
    let host = host();
    host.startup_targets().unwrap();
    let key = fp_repair::startup_key(&StartupSwitch { machine: true, sub: "Run", value: "SecurityHealth".into() });
    let refused = host.resolve(PlanKind::DisableStartup, Some(&key)).unwrap_err();
    assert!(refused.contains("Windows security"), "{refused}");
    assert!(host.resolve(PlanKind::EnableStartup, Some(&key)).is_ok(), "switching it back on stays possible");
}
