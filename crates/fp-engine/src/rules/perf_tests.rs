//! M4 Definition of Done: a CPU spike under 10 s produces no finding; 60 s of sustained load
//! does, with evidence and confidence. Plus spike-vs-sustained tables for memory and disk.

use super::*;
use crate::config::EngineConfig;
use fp_model::{CheckStatus, Finding};

fn cfg() -> EngineConfig {
    EngineConfig::embedded()
}

/// Values `step_ms` apart, ending at t = 0.
fn series(values: &[f64], step_ms: f64) -> Series {
    let n = values.len() as f64;
    let points = values.iter().enumerate().map(|(i, v)| ((i as f64 - n + 1.0) * step_ms, *v)).collect();
    Series { points, missing: None }
}

fn with_spike(total_s: usize, spike_s: usize, base: f64, peak: f64) -> Vec<f64> {
    let mut v = vec![base; total_s - spike_s];
    v.resize(total_s, peak);
    v
}

fn cpu_input(values: &[f64], step_ms: f64) -> PerfInputs {
    PerfInputs { cpu: series(values, step_ms), ..PerfInputs::default() }
}

fn frames(cpu_percent: &[f64], step_ms: f64) -> Vec<ProcFrame> {
    let n = cpu_percent.len() as f64;
    cpu_percent
        .iter()
        .enumerate()
        .map(|(i, c)| {
            let mut f = ProcFrame { t_ms: (i as f64 - n + 1.0) * step_ms, total_cpu_percent: *c, ..ProcFrame::default() };
            f.by_name.insert("busy.exe".into(), (*c * 0.8, 512.0 * 1024.0 * 1024.0));
            f.by_name.insert("other.exe".into(), (*c * 0.2, 2048.0 * 1024.0 * 1024.0));
            f
        })
        .collect()
}

fn assert_well_formed(f: &Finding) {
    assert!(!f.evidence.is_empty(), "{} has no evidence", f.id);
    assert!(f.confidence > 0.0 && f.confidence <= 1.0, "{} confidence {}", f.id, f.confidence);
    assert!(f.priority > 0.0 && f.priority <= 1.0, "{} priority {}", f.id, f.priority);
}

#[test]
fn short_cpu_spikes_never_raise_a_finding() {
    for spike_s in 1..10 {
        // In a minute of history at 1 Hz.
        let out = cpu(&cpu_input(&with_spike(60, spike_s, 10.0, 100.0), 1000.0), &cfg());
        assert!(out.findings.is_empty(), "{spike_s} s spike in 60 s");
        assert!(matches!(out.check.status, CheckStatus::Passed { .. }));
        // A Full scan alone (30 s at 2 Hz), with the process list agreeing about the spike.
        let values = with_spike(60, spike_s * 2, 10.0, 100.0);
        let mut input = cpu_input(&values, 500.0);
        input.frames = frames(&with_spike(30, spike_s, 10.0, 100.0), 1000.0);
        assert!(cpu(&input, &cfg()).findings.is_empty(), "{spike_s} s spike in a full scan");
    }
}

#[test]
fn a_quick_scan_alone_is_too_short_to_judge() {
    // 10 s at 2 Hz, all of it at 100 %: could be a spike, so no finding, and no false "OK".
    let out = cpu(&cpu_input(&[100.0; 20], 500.0), &cfg());
    assert!(out.findings.is_empty());
    let CheckStatus::Unavailable { reason } = &out.check.status else { panic!("{:?}", out.check.status) };
    assert!(reason.contains("Full scan"), "{reason}");
}

#[test]
fn sixty_seconds_of_sustained_load_raise_a_finding() {
    let mut input = cpu_input(&[95.0; 60], 1000.0);
    input.frames = frames(&[95.0; 30], 1000.0);
    let out = cpu(&input, &cfg());
    assert_eq!(out.findings.len(), 1);
    let f = &out.findings[0];
    assert_well_formed(f);
    assert_eq!(f.id, "cpu.sustained");
    assert_eq!(f.severity, fp_model::Severity::High);
    // Sustained, peak and process list all agree: 1 − 0.4 × 0.7 × 0.8.
    assert!((f.confidence - 0.776).abs() < 1e-4, "{}", f.confidence);
    assert!(f.evidence.iter().any(|e| e.signal == "Process: busy.exe"), "names the top processes");
    assert!(matches!(&out.check.status, CheckStatus::Found { finding_ids } if finding_ids == &["cpu.sustained"]));
}

#[test]
fn a_missing_process_list_lowers_confidence() {
    let mut input = cpu_input(&[90.0; 60], 1000.0);
    input.process_error = Some("access denied".into());
    let f = &cpu(&input, &cfg()).findings[0];
    assert_eq!(f.severity, fp_model::Severity::Medium);
    assert!((f.confidence - 0.6 * 0.7).abs() < 1e-4, "{}", f.confidence);
    assert!(f.technical_detail.contains("access denied"));
}

#[test]
fn two_independent_signals_can_raise_a_low_finding() {
    // History dilutes the CPU counter below 60 %, but the scan's own process lists show
    // sustained load and the peak is high: two signals agree.
    let mut values = vec![20.0; 30];
    values.extend([99.0; 30]);
    let mut input = cpu_input(&values, 1000.0);
    input.frames = frames(&[99.0; 30], 1000.0);
    let out = cpu(&input, &cfg());
    assert_eq!(out.findings.len(), 1);
    assert_eq!(out.findings[0].severity, fp_model::Severity::Low);
}

#[test]
fn cpu_without_readings_is_unavailable_with_the_reason() {
    let input = PerfInputs { cpu: Series { points: Vec::new(), missing: Some("counter failed".into()) }, ..PerfInputs::default() };
    assert_eq!(cpu(&input, &cfg()).check.status, CheckStatus::Unavailable { reason: "counter failed".into() });
}

fn memory_input(percent: &[f64], available_gb: f64) -> PerfInputs {
    let gib = 1024.0 * 1024.0 * 1024.0;
    PerfInputs {
        memory_percent: series(percent, 1000.0),
        memory_available_bytes: series(&vec![available_gb * gib; percent.len()], 1000.0),
        frames: frames(&[10.0; 10], 1000.0),
        ..PerfInputs::default()
    }
}

#[test]
fn memory_table() {
    let cases = [
        (with_spike(60, 9, 50.0, 97.0), 8.0, None),
        (vec![93.0; 60], 1.5, Some(fp_model::Severity::Medium)),
        (vec![97.0; 60], 0.4, Some(fp_model::Severity::High)),
        (vec![70.0; 4], 0.2, None), // too little data: unavailable
    ];
    for (i, (percent, avail, want)) in cases.iter().enumerate() {
        let out = memory(&memory_input(percent, *avail), &cfg());
        assert_eq!(out.findings.first().map(|f| f.severity), *want, "case {i}");
        out.findings.iter().for_each(assert_well_formed);
    }
    let f = &memory(&memory_input(&[97.0; 60], 0.4), &cfg()).findings[0];
    assert_eq!(f.evidence.iter().filter(|e| e.signal.starts_with("Process:")).count(), 2);
    assert_eq!(f.evidence[2].signal, "Process: other.exe", "largest first");
}

#[test]
fn disk_needs_a_full_scan_and_sustained_activity() {
    let quick = PerfInputs { disk_busy: series(&[100.0; 20], 500.0), ..PerfInputs::default() };
    assert!(matches!(disk(&quick, &cfg()).check.status, CheckStatus::Unavailable { .. }));
    let burst = PerfInputs { disk_busy: series(&with_spike(60, 16, 5.0, 100.0), 500.0), ..PerfInputs::default() };
    assert!(disk(&burst, &cfg()).findings.is_empty());
    let busy = PerfInputs { disk_busy: series(&[99.0; 60], 500.0), ..PerfInputs::default() };
    let out = disk(&busy, &cfg());
    assert_eq!(out.findings.len(), 1);
    assert_well_formed(&out.findings[0]);
}

#[test]
fn frames_sum_by_name_and_skip_the_idle_process() {
    use fp_platform::mock::process;
    let list = vec![process(0, "Idle", 900), process(10, "chrome.exe", 100), process(11, "chrome.exe", 50)];
    let f = ProcFrame::from_list(5.0, &list);
    assert_eq!(f.by_name.len(), 1);
    assert!((f.by_name["chrome.exe"].0 - 15.0).abs() < 1e-9);
    assert!((f.total_cpu_percent - 15.0).abs() < 1e-9);
}
