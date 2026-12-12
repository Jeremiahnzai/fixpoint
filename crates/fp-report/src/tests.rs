//! Report rendering and redaction, in every format.

use super::*;
use fp_model::{
    ActionKind, Availability, Category, CategoryResult, CategoryStatus, CheckResult, CheckStatus, DeviceInfo, Evidence,
    Finding, Grade, NetworkAdapter, NetworkKind, ScanKind, Severity,
};

fn device() -> DeviceInfo {
    let mut d = DeviceInfo::all_error("not read");
    d.host_name = Availability::Value("DESKTOP-SAM42".into());
    d.model = Availability::Value("ThinkPad X1 <Gen 6>".into());
    d.network_adapters = Availability::Value(vec![NetworkAdapter {
        name: "Wi-Fi".into(),
        description: "Intel Wireless-AC 8265".into(),
        kind: NetworkKind::Wifi,
        connected: true,
        link_mbps: Some(866.0),
    }]);
    d
}

fn report() -> ScanReport {
    let finding = Finding {
        id: "storage.low-space:C".into(),
        category: Category::Storage,
        title: "Drive C: is almost full".into(),
        plain_summary: "Only 7.2 GB of 237 GB is free.".into(),
        technical_detail: r"Couldn't read C:\Users\sam\AppData\Local\Temp | 10.0.0.5".into(),
        severity: Severity::High,
        confidence: 0.95,
        priority: 0.8,
        evidence: vec![Evidence {
            signal: "Free space".into(),
            observed: "7.2 GB of 237 GB (3%)".into(),
            threshold: Some("under 5% and under 10 GB".into()),
            duration_s: None,
            source: "File system".into(),
        }],
        impact: "Updates can fail.".into(),
        recommended: Vec::new(),
        action_kind: ActionKind::Manual,
    };
    ScanReport {
        kind: ScanKind::Quick,
        started_unix_ms: 0.0,
        duration_ms: 11_200,
        sampled_s: 58,
        findings: vec![finding],
        checks: vec![CheckResult {
            id: "storage.free-space".into(),
            title: "Free space".into(),
            category: Category::Storage,
            status: CheckStatus::Found { finding_ids: vec!["storage.low-space:C".into()] },
        }],
        categories: vec![CategoryResult {
            category: Category::Storage,
            status: CategoryStatus::Graded { grade: Grade::Critical, reasons: vec!["Drive C: is almost full".into()] },
        }],
        overall: Some(Grade::Critical),
        overall_reasons: vec!["Drive C: is almost full (Storage)".into()],
        bottleneck: None,
        device: device(),
    }
}

fn input(report: &ScanReport) -> ReportInput<'_> {
    ReportInput {
        report,
        app_version: "0.1.0",
        generated_at: "12 Dec 2026, 14:32",
        secrets: Secrets { host_name: Some("DESKTOP-SAM42".into()), user_name: Some("sam".into()) },
    }
}

const ALL: [ReportFormat; 3] = [ReportFormat::Html, ReportFormat::Markdown, ReportFormat::Text];

#[test]
fn redaction_is_on_by_default_in_every_format() {
    let r = report();
    for format in ALL {
        let out = render(&input(&r), format, Redaction::default());
        for secret in ["DESKTOP-SAM42", r"Users\sam", "10.0.0.5", "Intel Wireless-AC 8265"] {
            assert!(!out.contains(secret), "{format:?} leaks {secret}");
        }
        assert!(out.contains("Drive C: is almost full"), "{format:?}");
        assert!(out.contains("Free space"), "{format:?} has the evidence");
        assert!(out.contains("Nothing was uploaded"), "{format:?}");
    }
}

#[test]
fn turning_redaction_off_shows_the_values() {
    let r = report();
    let off = Redaction { names: false, serials: true, paths: false, network: false };
    let out = render(&input(&r), ReportFormat::Text, off);
    for value in ["DESKTOP-SAM42", r"C:\Users\sam\AppData\Local\Temp", "10.0.0.5", "Intel Wireless-AC 8265"] {
        assert!(out.contains(value), "missing {value}");
    }
    assert!(out.contains("Nothing was hidden."));
}

#[test]
fn html_is_escaped_and_self_contained() {
    let r = report();
    let out = render(&input(&r), ReportFormat::Html, Redaction::default());
    assert!(out.starts_with("<!doctype html>"));
    assert!(out.contains("ThinkPad X1 &lt;Gen 6&gt;"));
    assert!(!out.contains("<Gen 6>"));
    assert!(!out.contains("<script"), "no scripts");
    assert!(!out.contains("http"), "no external resources");
}

#[test]
fn markdown_tables_survive_pipes() {
    let r = report();
    let off = Redaction { names: false, serials: true, paths: false, network: false };
    let out = render(&input(&r), ReportFormat::Markdown, off);
    assert!(out.contains(r"Temp \| 10.0.0.5"), "pipe escaped");
    assert!(out.contains("| Signal | Observed | Threshold | Duration | Source |"));
    assert!(out.contains("# FixPoint report"));
}

#[test]
fn unavailable_values_show_a_dash_with_the_reason() {
    let r = report();
    let out = render(&input(&r), ReportFormat::Text, Redaction::default());
    assert!(out.contains("— (not read)"), "{out}");
}

#[test]
fn file_names() {
    assert_eq!(file_name(ReportFormat::Markdown), "FixPoint report.md");
}
