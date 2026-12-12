//! Scoring edge cases (spec §11: table-driven tests for grade derivation).

use super::*;
use crate::config::EngineConfig;
use fp_model::ActionKind;

fn finding(id: &str, category: Category, severity: Severity, confidence: f32, priority: f32) -> Finding {
    Finding {
        id: id.into(),
        category,
        title: format!("{id} title"),
        plain_summary: String::new(),
        technical_detail: String::new(),
        severity,
        confidence,
        priority,
        evidence: Vec::new(),
        impact: String::new(),
        recommended: Vec::new(),
        action_kind: ActionKind::Manual,
    }
}

fn sev(severity: Severity, confidence: f32) -> Finding {
    finding("x", Category::Storage, severity, confidence, 0.5)
}

fn check(category: Category, status: CheckStatus) -> CheckResult {
    CheckResult { id: "c".into(), title: "c".into(), category, status }
}

fn passed(category: Category) -> CheckResult {
    check(category, CheckStatus::Passed { summary: "fine".into() })
}

#[test]
fn priority_formula() {
    let w = EngineConfig::embedded().scoring;
    let close = |a: f32, b: f64| (f64::from(a) - b).abs() < 1e-6;
    assert!(close(priority(Severity::Critical, 1.0, 1.0, 1.0, &w), 1.0));
    assert!(close(priority(Severity::Medium, 1.0, 1.0, 1.0, &w), 0.6));
    assert!(close(priority(Severity::Critical, 1.0, 0.0, 0.0, &w), 0.35));
    assert!(close(priority(Severity::Critical, 0.0, 1.0, 0.0, &w), 0.25));
    assert!(close(priority(Severity::Critical, 0.0, 0.0, 1.0, &w), 0.40));
    assert!(close(priority(Severity::Info, 0.5, 0.5, 0.5, &w), 0.1));
    // Out-of-range and non-finite inputs are clamped, never amplified.
    assert!(close(priority(Severity::Critical, 7.0, -1.0, f64::NAN, &w), 0.35));
    assert!(priority(Severity::High, 0.9, 0.9, 0.9, &w) > priority(Severity::Medium, 0.9, 0.9, 0.9, &w));
}

#[test]
fn category_grade_table() {
    use Severity::*;
    let cases: Vec<(Vec<Finding>, Grade)> = vec![
        (vec![], Grade::Healthy),
        (vec![sev(Info, 1.0), sev(Info, 1.0), sev(Info, 1.0)], Grade::Healthy),
        (vec![sev(Low, 1.0)], Grade::Healthy),
        (vec![sev(Low, 0.2), sev(Low, 0.2)], Grade::Attention),
        (vec![sev(Medium, 0.1)], Grade::Attention),
        (vec![sev(High, 0.59)], Grade::Attention),
        (vec![sev(High, 0.6)], Grade::Critical),
        (vec![sev(Critical, 0.3)], Grade::Attention),
        (vec![sev(Critical, 0.95)], Grade::Critical),
        (vec![sev(Low, 1.0), sev(High, 0.8)], Grade::Critical),
    ];
    for (i, (findings, want)) in cases.iter().enumerate() {
        assert_eq!(category_grade(findings, 0.6), *want, "case {i}");
    }
}

#[test]
fn unchecked_categories_are_never_healthy() {
    let checks = vec![
        passed(Category::Storage),
        check(Category::Memory, CheckStatus::Unavailable { reason: "no data".into() }),
    ];
    let cats = grade_categories(&[], &checks, 0.6);
    assert_eq!(cats.len(), Category::ALL.len());
    let status = |c: Category| &cats.iter().find(|r| r.category == c).unwrap().status;
    assert!(matches!(status(Category::Storage), CategoryStatus::Graded { grade: Grade::Healthy, .. }));
    assert_eq!(status(Category::Memory), &CategoryStatus::NotChecked { reason: "no data".into() });
    assert!(matches!(status(Category::DriversDevices), CategoryStatus::NotChecked { reason } if reason.contains("later update")));
}

#[test]
fn overall_is_the_worst_grade_with_its_reasons() {
    let findings = vec![
        finding("startup.many-apps", Category::Performance, Severity::Low, 0.6, 0.2),
        finding("storage.low-space:C", Category::Storage, Severity::High, 0.95, 0.7),
    ];
    let checks = vec![
        check(Category::Performance, CheckStatus::Found { finding_ids: vec!["startup.many-apps".into()] }),
        check(Category::Storage, CheckStatus::Found { finding_ids: vec!["storage.low-space:C".into()] }),
        passed(Category::Memory),
    ];
    let cats = grade_categories(&findings, &checks, 0.6);
    let (grade, reasons) = overall(&cats, &findings);
    assert_eq!(grade, Some(Grade::Critical));
    assert_eq!(reasons[0], "storage.low-space:C title (Storage)");
    assert!(reasons.last().unwrap().starts_with("Not checked:"));
}

#[test]
fn overall_without_any_check_is_none() {
    let cats = grade_categories(&[], &[], 0.6);
    let (grade, reasons) = overall(&cats, &[]);
    assert_eq!(grade, None);
    assert_eq!(reasons.len(), 1);
}

#[test]
fn healthy_overall_names_what_was_skipped() {
    let cats = grade_categories(&[], &[passed(Category::Storage), passed(Category::Memory)], 0.6);
    let (grade, reasons) = overall(&cats, &[]);
    assert_eq!(grade, Some(Grade::Healthy));
    assert_eq!(reasons[0], "No problems found in the 2 categories checked");
    assert!(reasons[1].contains("Drivers & devices"));
}

#[test]
fn bottleneck_follows_the_top_performance_finding() {
    let findings = vec![
        finding("startup.many-apps", Category::Performance, Severity::Low, 0.6, 0.2),
        finding("cpu.sustained", Category::CpuGpu, Severity::Medium, 0.7, 0.5),
        finding("storage.low-space:C", Category::Storage, Severity::High, 0.95, 0.9),
    ];
    assert_eq!(bottleneck(&findings), Some(Bottleneck::Cpu));
    assert_eq!(bottleneck(&findings[..1]), Some(Bottleneck::StartupLoad));
    assert_eq!(bottleneck(&[]), None);
    let info_only = [finding("power.saver", Category::Power, Severity::Info, 0.6, 0.1)];
    assert_eq!(bottleneck(&info_only), None);
}

#[test]
fn a_graded_category_is_explained_by_its_findings_not_its_passed_checks() {
    let findings = vec![finding("storage.low-space:C", Category::Storage, Severity::High, 0.95, 0.7)];
    let checks = vec![
        check(Category::Storage, CheckStatus::Found { finding_ids: vec!["storage.low-space:C".into()] }),
        check(Category::Storage, CheckStatus::Passed { summary: "The busiest disk was active 1% of the time".into() }),
        passed(Category::Memory),
    ];
    let cats = grade_categories(&findings, &checks, 0.6);
    let reasons = |c: Category| match &cats.iter().find(|r| r.category == c).unwrap().status {
        CategoryStatus::Graded { reasons, .. } => reasons.clone(),
        CategoryStatus::NotChecked { .. } => panic!("{c:?} should be graded"),
    };
    assert_eq!(reasons(Category::Storage), vec!["storage.low-space:C title".to_owned()]);
    assert_eq!(reasons(Category::Memory), vec!["fine".to_owned()]);
}
