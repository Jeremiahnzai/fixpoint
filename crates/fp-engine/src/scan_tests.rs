//! The scan pipeline end to end against `fp_platform::mock`: streaming, history merging,
//! cancellation, one scan at a time, and well-formed findings.

use super::*;
use crate::stream::test_support::{eventually, VecSink};
use fp_model::{Grade, MemoryReading, Severity};
use fp_platform::mock::MockPlatform;
use fp_platform::{PowerMode, PowerProfile, PowerState, RestartSignal, StartupItem, StartupList, VolumeInfo};

fn fast(kind: ScanKind) -> ScanPlan {
    ScanPlan { kind, window: Duration::from_millis(100), interval: Duration::from_millis(10), process_every: 2 }
}

/// Live history: one sample a second, ending just before the scan's first mock sample (t = 0).
fn history(cpu: &[f64]) -> Vec<MetricsSample> {
    let n = cpu.len() as f64;
    cpu.iter()
        .enumerate()
        .map(|(i, c)| MetricsSample {
            t_ms: (i as f64 - n) * 1000.0,
            cpu_percent: Availability::Value(*c),
            memory: Availability::Value(MemoryReading { used_bytes: 4e9, total_bytes: 16e9, available_bytes: 12e9 }),
            storage: Availability::not_supported("test"),
            battery: Availability::not_supported("test"),
            network: Availability::not_supported("test"),
        })
        .collect()
}

fn scanner(p: MockPlatform) -> Scanner {
    Scanner::new(Arc::new(p), EngineConfig::embedded())
}

fn finished(sink: &VecSink<ScanMessage>) -> Option<ScanReport> {
    sink.got.lock().unwrap().iter().find_map(|m| match m {
        ScanMessage::Finished { report } => Some((**report).clone()),
        _ => None,
    })
}

fn run_to_end(s: &Scanner, plan: ScanPlan, hist: Vec<MetricsSample>) -> (ScanReport, Vec<ScanMessage>) {
    let sink = VecSink::default();
    assert!(s.start(plan, hist, Box::new(sink.clone())));
    eventually("scan finished", || finished(&sink).is_some());
    eventually("slot freed", || !s.is_running());
    let report = finished(&sink).unwrap();
    let msgs = sink.got.lock().unwrap().clone();
    (report, msgs)
}

#[test]
fn a_cpu_spike_in_the_last_minute_is_not_a_finding() {
    // 51 s at 10 % with a 9 s spike to 100 % at the end, then the scan at 10 %.
    let mut cpu = vec![10.0; 41];
    cpu.extend([100.0; 9]);
    let (report, _) = run_to_end(&scanner(MockPlatform::new(vec![10.0])), fast(ScanKind::Quick), history(&cpu));
    assert!(report.findings.iter().all(|f| !f.id.starts_with("cpu")), "{:?}", report.findings);
    let cpu_check = report.checks.iter().find(|c| c.id == "cpu.sustained").unwrap();
    assert!(matches!(cpu_check.status, CheckStatus::Passed { .. }), "{:?}", cpu_check.status);
}

#[test]
fn a_sustained_minute_of_load_is_a_finding_streamed_before_the_report() {
    let (report, msgs) = run_to_end(&scanner(MockPlatform::new(vec![95.0])), fast(ScanKind::Quick), history(&[95.0; 50]));
    let f = report.findings.iter().find(|f| f.id == "cpu.sustained").expect("cpu finding");
    assert!(!f.evidence.is_empty() && f.confidence > 0.0);
    // 50 s of history before t = 0, plus however many 1 s mock samples the runner's timer
    // fits into the 100 ms window (fewer on macOS runners). The scan alone spans ≤ 10 s.
    assert!(report.sampled_s >= 50, "history was merged: {}", report.sampled_s);
    let streamed = msgs.iter().position(|m| matches!(m, ScanMessage::Finding { finding } if finding.id == "cpu.sustained"));
    let done = msgs.iter().position(|m| matches!(m, ScanMessage::Finished { .. }));
    assert!(streamed.unwrap() < done.unwrap());
    assert_eq!(report.bottleneck, Some(fp_model::Bottleneck::Cpu));
}

#[test]
fn messages_follow_the_stage_order() {
    let (_, msgs) = run_to_end(&scanner(MockPlatform::new(vec![10.0])), fast(ScanKind::Full), Vec::new());
    assert!(matches!(msgs[0], ScanMessage::Started { scan: ScanKind::Full, .. }));
    assert!(matches!(msgs.last(), Some(ScanMessage::Finished { .. })));
    let started: Vec<ScanStage> =
        msgs.iter().filter_map(|m| if let ScanMessage::StageStarted { stage } = m { Some(*stage) } else { None }).collect();
    assert_eq!(started, ScanStage::ALL);
    let percents: Vec<f32> =
        msgs.iter().filter_map(|m| if let ScanMessage::Progress { percent, .. } = m { Some(*percent) } else { None }).collect();
    assert!(percents.windows(2).all(|w| w[0] <= w[1]) && percents.iter().all(|p| *p <= 99.0));
}

#[test]
fn a_healthy_mock_grades_healthy_and_names_unchecked_categories() {
    let (report, _) = run_to_end(&scanner(MockPlatform::new(vec![10.0])), fast(ScanKind::Quick), history(&[10.0; 50]));
    assert!(report.findings.is_empty(), "{:?}", report.findings);
    assert_eq!(report.overall, Some(Grade::Healthy));
    assert!(report.overall_reasons.iter().any(|r| r.starts_with("Not checked:")));
    assert_eq!(report.categories.len(), 7);
}

fn troubled() -> MockPlatform {
    let mut p = MockPlatform::new(vec![97.0]);
    p.scan.volumes = Availability::Value(vec![VolumeInfo {
        mount: "C:\\".into(),
        total_bytes: 64e9,
        available_bytes: 0.4e9,
        is_system: true,
    }]);
    p.scan.startup = Availability::Value(StartupList {
        enabled: (0..22).map(|i| StartupItem::new(format!("App {i}"), "mock")).collect(),
        disabled: 0,
        source: "mock".into(),
    });
    p.scan.power = PowerState {
        mode: Availability::Value(PowerMode { profile: PowerProfile::Saver, label: "Best power efficiency".into(), source: "mock" }),
        saver_on: Availability::Value(true),
        on_ac: Availability::Value(true),
    };
    p.scan.restart = vec![RestartSignal { name: "Flag", source: "mock", strong: true, present: Availability::Value(true) }];
    p
}

#[test]
fn every_finding_has_evidence_and_confidence() {
    let (report, _) = run_to_end(&scanner(troubled()), fast(ScanKind::Full), history(&[97.0; 50]));
    let ids: Vec<&str> = report.findings.iter().map(|f| f.id.as_str()).collect();
    for want in ["storage.low-space:C", "startup.many-apps", "power.saving", "restart.pending", "cpu.sustained"] {
        assert!(ids.contains(&want), "{want} missing from {ids:?}");
    }
    for f in &report.findings {
        assert!(!f.evidence.is_empty(), "{}", f.id);
        assert!(f.confidence > 0.0 && f.confidence <= 1.0, "{} {}", f.id, f.confidence);
    }
    assert!(report.findings.windows(2).all(|w| w[0].priority >= w[1].priority), "sorted by priority");
    assert_eq!(report.findings[0].severity, Severity::Critical);
    assert_eq!(report.overall, Some(Grade::Critical));
}

#[test]
fn cancelling_stops_the_scan_and_keeps_no_report() {
    let s = scanner(MockPlatform::new(vec![10.0]));
    let sink = VecSink::default();
    let plan = ScanPlan { window: Duration::from_secs(30), ..fast(ScanKind::Full) };
    assert!(s.start(plan, Vec::new(), Box::new(sink.clone())));
    eventually("sampling", || sink.got.lock().unwrap().iter().any(|m| matches!(m, ScanMessage::StageStarted { stage: ScanStage::Performance })));
    assert!(!s.start(fast(ScanKind::Quick), Vec::new(), Box::new(VecSink::default())), "one scan at a time");
    assert!(s.cancel());
    eventually("cancelled", || sink.got.lock().unwrap().iter().any(|m| matches!(m, ScanMessage::Cancelled)));
    eventually("slot freed", || !s.is_running());
    assert!(s.last_report().is_none());
    assert!(!s.cancel(), "nothing left to cancel");
}

#[test]
fn a_closed_page_cancels_the_scan() {
    let s = scanner(MockPlatform::new(vec![10.0]));
    let sink: VecSink<ScanMessage> = VecSink::default();
    sink.dead.store(true, std::sync::atomic::Ordering::SeqCst);
    let plan = ScanPlan { window: Duration::from_secs(30), ..fast(ScanKind::Full) };
    assert!(s.start(plan, Vec::new(), Box::new(sink)));
    eventually("stopped", || !s.is_running());
    assert!(s.last_report().is_none());
}

#[test]
fn the_last_report_is_kept_in_memory() {
    let s = scanner(MockPlatform::new(vec![10.0]));
    let (report, _) = run_to_end(&s, fast(ScanKind::Quick), Vec::new());
    assert_eq!(s.last_report().as_deref(), Some(&report));
}

#[test]
fn scans_reuse_device_facts_instead_of_querying_again() {
    let s = scanner(MockPlatform::new(vec![10.0]));
    let mut known = MockPlatform::new(vec![10.0]).info;
    known.host_name = Availability::Value("REMEMBERED-PC".into());
    s.remember_device(known.clone());
    let (report, _) = run_to_end(&s, fast(ScanKind::Quick), history(&[10.0; 30]));
    assert_eq!(report.device, known);
}

#[test]
fn the_first_scan_keeps_the_device_facts_it_gathered() {
    let s = scanner(MockPlatform::new(vec![10.0]));
    let (first, _) = run_to_end(&s, fast(ScanKind::Quick), Vec::new());
    assert_eq!(lock(&s.slot).device.as_ref(), Some(&first.device));
}

#[test]
fn drive_health_and_sustained_heat_reach_the_report() {
    use fp_platform::mock::{drive, temperature};
    use fp_platform::{DriveState, SensorKind};
    let mut p = MockPlatform::new(vec![10.0]);
    p.scan.drives = Availability::Value(vec![drive("Disk A", DriveState::Failing)]);
    p.scan.temperatures = vec![Availability::Value(vec![temperature("CPU", SensorKind::Cpu, 95.0, None)])];
    // Long enough for several temperature readings even on a coarse timer.
    let plan = ScanPlan { window: Duration::from_millis(400), ..fast(ScanKind::Quick) };
    let (report, _) = run_to_end(&scanner(p), plan, history(&[10.0; 50]));
    let ids: Vec<&str> = report.findings.iter().map(|f| f.id.as_str()).collect();
    assert!(ids.contains(&"storage.drive-health:diska0"), "{ids:?}");
    let hot = report.findings.iter().find(|f| f.id == "thermal.hot:cpu").expect("thermal finding");
    // 95 °C while the CPU averaged 10 %: a cooling problem.
    assert_eq!(hot.severity, Severity::High);
    assert_eq!(report.bottleneck, Some(fp_model::Bottleneck::ThermalPower));
    assert_eq!(report.overall, Some(Grade::Critical));
}
