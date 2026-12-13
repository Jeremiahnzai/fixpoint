use super::*;
use fp_model::CheckStatus;
use fp_platform::mock::{drive, temperature};

fn cfg() -> EngineConfig {
    EngineConfig::embedded()
}

fn reads(values: &[f64], kind: SensorKind, critical: Option<f64>) -> Vec<Availability<Vec<Temperature>>> {
    values.iter().map(|c| Availability::Value(vec![temperature("Sensor", kind, *c, critical)])).collect()
}

fn heat(values: &[f64], kind: SensorKind, critical: Option<f64>, cpu_mean: Option<f64>) -> ThermalInputs {
    ThermalInputs { reads: reads(values, kind, critical), fans: None, cpu_mean_percent: cpu_mean }
}

// ---- drives

#[test]
fn healthy_drives_pass_with_their_own_words() {
    let out = drives(&Availability::Value(vec![drive("INTEL SSD", DriveState::Healthy)]), &cfg());
    assert!(out.findings.is_empty());
    match out.check.status {
        CheckStatus::Passed { summary } => assert!(summary.starts_with("INTEL SSD: healthy"), "{summary}"),
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_failing_drive_is_critical_and_a_warning_is_high() {
    let list = vec![
        drive("Disk A", DriveState::Failing),
        drive("Disk B", DriveState::Warning),
        drive("Disk C", DriveState::Healthy),
    ];
    let out = drives(&Availability::Value(list), &cfg());
    assert_eq!(out.findings.len(), 2);
    let a = &out.findings[0];
    assert_eq!(a.severity, Severity::Critical);
    assert_eq!(a.title, "Disk A reports that it's failing");
    assert!(a.confidence >= 0.9, "{}", a.confidence);
    assert!(a.plain_summary.contains("Back up"));
    assert_eq!(out.findings[1].severity, Severity::High);
    assert_ne!(a.id, out.findings[1].id);
}

#[test]
fn drives_without_a_verdict_are_unavailable_not_healthy() {
    let none = drives(&Availability::Value(vec![drive("USB disk", DriveState::Unknown)]), &cfg());
    assert!(matches!(none.check.status, CheckStatus::Unavailable { ref reason } if reason.contains("USB disk")));
    let denied = drives(&Availability::PermissionRequired, &cfg());
    assert!(matches!(denied.check.status, CheckStatus::Unavailable { ref reason } if reason.contains("administrator")));
    let missing = drives(&Availability::not_supported("Drive health needs smartctl"), &cfg());
    assert!(matches!(missing.check.status, CheckStatus::Unavailable { ref reason } if reason.contains("smartctl")));
}

// ---- temperatures

#[test]
fn one_hot_reading_is_not_a_finding() {
    let out = thermal(&heat(&[60.0, 61.0, 97.0, 62.0, 60.0], SensorKind::Cpu, None, Some(80.0)), &cfg());
    assert!(out.findings.is_empty());
    assert!(matches!(out.check.status, CheckStatus::Passed { ref summary } if summary.contains("up to 97 °C")));
}

#[test]
fn sustained_heat_under_load_is_medium() {
    let out = thermal(&heat(&[92.0, 93.0, 94.0, 93.0, 80.0], SensorKind::Cpu, None, Some(85.0)), &cfg());
    assert_eq!(out.findings.len(), 1);
    let f = &out.findings[0];
    assert_eq!(f.severity, Severity::Medium);
    assert_eq!(f.id, "thermal.hot:sensor");
    assert!((f.confidence - 0.8).abs() < 1e-6, "{}", f.confidence);
    assert!(f.evidence.iter().any(|e| e.signal == "CPU use at the same time"));
}

#[test]
fn hot_while_idle_points_at_cooling_and_is_high() {
    let out = thermal(&heat(&[91.0; 5], SensorKind::Cpu, None, Some(8.0)), &cfg());
    let f = &out.findings[0];
    assert_eq!(f.severity, Severity::High);
    assert!(f.plain_summary.contains("mostly idle"));
    assert!((f.confidence - 0.9).abs() < 1e-6, "{}", f.confidence);
}

#[test]
fn the_sensors_own_critical_limit_lowers_the_threshold() {
    // A drive rated critical at 75 °C: 71 °C is within the 5 °C margin.
    let out = thermal(&heat(&[71.0; 4], SensorKind::Drive, Some(75.0), None), &cfg());
    let f = &out.findings[0];
    assert_eq!(f.severity, Severity::High);
    assert!(f.evidence.iter().any(|e| e.signal == "Sensor's critical limit"));
    // The same reading on a board sensor without a limit is fine.
    assert!(thermal(&heat(&[71.0; 4], SensorKind::Board, None, None), &cfg()).findings.is_empty());
}

#[test]
fn too_few_or_no_readings_say_why() {
    let few = thermal(&heat(&[95.0, 95.0], SensorKind::Cpu, None, None), &cfg());
    assert!(matches!(few.check.status, CheckStatus::Unavailable { ref reason } if reason.contains("at least 3")));
    let none = ThermalInputs {
        reads: vec![Availability::not_supported("This PC has no ACPI thermal zones")],
        ..ThermalInputs::default()
    };
    let out = thermal(&none, &cfg());
    assert!(matches!(out.check.status, CheckStatus::Unavailable { ref reason } if reason.contains("ACPI")));
}

#[test]
fn fans_are_named_in_the_summary() {
    let mut input = heat(&[50.0; 3], SensorKind::Cpu, None, Some(10.0));
    input.fans = Some(Availability::Value(vec![Fan { label: "Fan 1 (thinkpad)".into(), rpm: 2900.0 }]));
    let out = thermal(&input, &cfg());
    assert!(matches!(out.check.status, CheckStatus::Passed { ref summary } if summary.contains("Fan 1 (thinkpad) 2900 RPM")));
}
