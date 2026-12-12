//! Threshold tables for the steady-state rules.

use super::*;
use fp_model::CheckStatus;
use fp_platform::{PowerMode, StartupItem};

const GIB: f64 = 1024.0 * 1024.0 * 1024.0;

fn cfg() -> EngineConfig {
    EngineConfig::embedded()
}

fn vol(mount: &str, total_gb: f64, free_gb: f64, is_system: bool) -> VolumeInfo {
    VolumeInfo { mount: mount.into(), total_bytes: total_gb * GIB, available_bytes: free_gb * GIB, is_system }
}

fn severities(out: &RuleOutput) -> Vec<Severity> {
    out.findings.iter().map(|f| f.severity).collect()
}

#[test]
fn free_space_table() {
    use Severity::*;
    let cases: Vec<(VolumeInfo, Vec<Severity>)> = vec![
        (vol("C:\\", 237.0, 84.0, true), vec![]),
        // Under 10 % and under 25 GB.
        (vol("C:\\", 237.0, 20.0, true), vec![Medium]),
        // 8 % free of 2 TB is still 160 GB: not low.
        (vol("D:\\", 2000.0, 160.0, false), vec![]),
        (vol("C:\\", 237.0, 9.0, true), vec![High]),
        (vol("C:\\", 64.0, 0.5, true), vec![Critical]),
        // Under 1 GB on a data drive is High, not Critical.
        (vol("D:\\", 64.0, 0.5, false), vec![High]),
        // Small non-system volumes (EFI, recovery, /boot) aren't judged.
        (vol("/boot", 1.0, 0.01, false), vec![]),
    ];
    for (i, (v, want)) in cases.into_iter().enumerate() {
        let out = space(&Availability::Value(vec![v]), &cfg());
        assert_eq!(severities(&out), want, "case {i}");
        for f in &out.findings {
            assert!(!f.evidence.is_empty() && f.confidence > 0.9);
        }
    }
}

#[test]
fn free_space_ids_titles_and_unavailability() {
    let out = space(&Availability::Value(vec![vol("C:\\", 237.0, 9.0, true), vol("/home", 500.0, 8.0, false)]), &cfg());
    let ids: Vec<&str> = out.findings.iter().map(|f| f.id.as_str()).collect();
    assert_eq!(ids, ["storage.low-space:C", "storage.low-space:home"]);
    assert_eq!(out.findings[0].title, "Drive C: is almost full");
    assert_eq!(out.findings[1].title, "The drive at /home is almost full");
    // The OS cleanup only covers the system drive.
    assert_eq!(out.findings[0].recommended, [fp_model::PlanKind::Cleanup.id(None)]);
    assert!(out.findings[1].recommended.is_empty());
    let none = space(&Availability::Error("boom".into()), &cfg());
    assert_eq!(none.check.status, CheckStatus::Unavailable { reason: "boom".into() });
}

fn startup_list(n: usize, disabled: usize) -> Availability<StartupList> {
    let enabled = (0..n).map(|i| StartupItem::new(format!("App {i}"), "test")).collect();
    Availability::Value(StartupList { enabled, disabled, source: "test".into() })
}

#[test]
fn startup_table() {
    assert!(startup(&startup_list(9, 4), &cfg()).findings.is_empty());
    assert_eq!(severities(&startup(&startup_list(10, 0), &cfg())), [Severity::Low]);
    let out = startup(&startup_list(23, 2), &cfg());
    assert_eq!(severities(&out), [Severity::Medium]);
    let names = &out.findings[0].evidence[1].observed;
    assert!(names.ends_with("and 15 more"), "{names}");
    assert!(out.findings[0].evidence[0].observed.contains("2 more switched off"));
    let unsupported = startup(&Availability::not_supported("no adapter"), &cfg());
    assert!(matches!(unsupported.check.status, CheckStatus::Unavailable { .. }));
}

fn power_state(profile: Option<PowerProfile>, saver: Availability<bool>, ac: Option<bool>) -> PowerState {
    PowerState {
        mode: profile.map_or_else(
            || Availability::not_supported("none"),
            |profile| Availability::Value(PowerMode { profile, label: "Mode".into(), source: "test" }),
        ),
        saver_on: saver,
        on_ac: ac.map_or_else(|| Availability::not_supported("none"), Availability::Value),
    }
}

#[test]
fn power_table() {
    use PowerProfile::*;
    let on = || Availability::Value(true);
    let off = || Availability::Value(false);
    let cases = [
        (power_state(Some(Balanced), off(), Some(true)), None),
        (power_state(Some(Saver), off(), Some(true)), Some(Severity::Low)),
        (power_state(Some(Balanced), on(), Some(true)), Some(Severity::Low)),
        (power_state(Some(Saver), on(), Some(false)), Some(Severity::Info)),
        (power_state(None, on(), None), Some(Severity::Low)),
        (power_state(Some(Performance), Availability::not_supported("linux"), Some(true)), None),
    ];
    for (i, (state, want)) in cases.iter().enumerate() {
        let out = power(state, &cfg());
        assert_eq!(out.findings.first().map(|f| f.severity), *want, "case {i}");
    }
    let unknown = power(&power_state(None, Availability::not_supported("x"), None), &cfg());
    assert!(matches!(unknown.check.status, CheckStatus::Unavailable { .. }));
    // A missing signal lowers confidence.
    let partial = &power(&power_state(None, on(), Some(true)), &cfg()).findings[0];
    assert!((partial.confidence - 0.6 * 0.7).abs() < 1e-4);
}

fn flag(strong: bool, present: Availability<bool>) -> RestartSignal {
    RestartSignal { name: if strong { "Strong" } else { "Weak" }, source: "test", strong, present }
}

#[test]
fn restart_fusion() {
    let up = Availability::Value(30 * 86_400);
    let yes = || Availability::Value(true);
    let no = || Availability::Value(false);
    // A weak flag alone is not enough.
    let weak_only = restart(&[flag(true, no()), flag(false, yes())], &up, &cfg());
    assert!(weak_only.findings.is_empty());
    assert!(matches!(&weak_only.check.status, CheckStatus::Passed { summary } if summary.contains("waiting")));
    // A strong flag is.
    let strong = restart(&[flag(true, yes()), flag(false, no())], &up, &cfg());
    let f = &strong.findings[0];
    assert!((f.confidence - 0.7).abs() < 1e-4);
    assert!(f.evidence.iter().any(|e| e.observed == "30 days"));
    // Strong and weak agree: more confidence.
    let both = restart(&[flag(true, yes()), flag(false, yes())], &up, &cfg());
    assert!(both.findings[0].confidence > f.confidence);
    // Nothing readable: unavailable, not "no restart pending".
    let unread = restart(&[flag(true, Availability::PermissionRequired)], &up, &cfg());
    assert!(matches!(unread.check.status, CheckStatus::Unavailable { .. }));
}

#[test]
fn durations() {
    assert_eq!(duration_text(3 * 86_400 + 5), "3 days");
    assert_eq!(duration_text(5 * 3600), "5 hours");
    assert_eq!(duration_text(90 * 60), "90 minutes");
}
