//! Performance rules: sustained CPU load, memory pressure and disk activity (§6.1).
//! A spike is not a finding: each rule needs enough data, then a metric above its threshold
//! for most of the window, or two independent signals that agree.

use std::collections::HashMap;

use fp_model::{Category, ProcessInfo, Severity};

use super::{bytes_from_gb, ev, gb, pct, CheckId, Draft, RuleOutput};
use crate::config::EngineConfig;
use crate::fusion::{should_raise, Signal, SignalState};
use crate::timed::{self, Point};

/// One metric's readings, and why the last failed reading failed.
#[derive(Debug, Clone, Default)]
pub struct Series {
    pub points: Vec<Point>,
    pub missing: Option<String>,
}

impl Series {
    pub fn push(&mut self, t_ms: f64, value: Result<f64, String>) {
        match value {
            Ok(v) if v.is_finite() => self.points.push((t_ms, v)),
            Ok(_) => self.missing = Some("The reading wasn't a number".into()),
            Err(e) => self.missing = Some(e),
        }
    }
}

/// One process list, summed per executable name (a browser has many processes).
#[derive(Debug, Clone, Default)]
pub struct ProcFrame {
    pub t_ms: f64,
    /// Sum of all processes' CPU, % of the whole machine.
    pub total_cpu_percent: f64,
    /// Name → (CPU %, memory bytes).
    pub by_name: HashMap<String, (f64, f64)>,
}

impl ProcFrame {
    pub fn from_list(t_ms: f64, list: &[ProcessInfo]) -> Self {
        let mut frame = Self { t_ms, ..Self::default() };
        // pid 0 is the idle process on Windows: its "CPU" is idle time.
        for p in list.iter().filter(|p| p.pid != 0) {
            let cpu = f64::from(p.cpu_tenths) / 10.0;
            let mem = f64::from(p.memory_tenth_mib) / 10.0 * 1024.0 * 1024.0;
            let e = frame.by_name.entry(p.name.clone()).or_insert((0.0, 0.0));
            e.0 += cpu;
            e.1 += mem;
            frame.total_cpu_percent += cpu;
        }
        frame
    }
}

#[derive(Debug, Clone, Default)]
pub struct PerfInputs {
    pub cpu: Series,
    pub memory_percent: Series,
    pub memory_available_bytes: Series,
    pub disk_busy: Series,
    pub frames: Vec<ProcFrame>,
    pub process_error: Option<String>,
}

const CPU: CheckId = CheckId { id: "cpu.sustained", title: "Processor load", category: Category::CpuGpu };
const MEMORY: CheckId = CheckId { id: "memory.pressure", title: "Memory use", category: Category::Memory };
const DISK: CheckId = CheckId { id: "disk.busy", title: "Disk activity", category: Category::Storage };
const SAMPLED: &str = "Live readings, 1–2 a second";
const PROCESS_SOURCE: &str = "Process list during the scan";

fn short_window(what: &str, span: f64, min_s: u32) -> String {
    format!(
        "Only {span:.0} s of {what} readings so far; telling a short spike from sustained load needs at \
         least {min_s} s. Run a Full scan, or keep Overview open for a minute first."
    )
}

fn frame_points(frames: &[ProcFrame]) -> Vec<Point> {
    frames.iter().map(|f| (f.t_ms, f.total_cpu_percent)).collect()
}

/// Whether the process list, an independent source, also shows sustained load.
fn process_signal(input: &PerfInputs, threshold: f64, min_s: u32, ratio: f64) -> SignalState {
    if input.frames.is_empty() {
        return if input.process_error.is_some() { SignalState::Unavailable } else { SignalState::Quiet };
    }
    let pts = frame_points(&input.frames);
    let sustained = timed::span_s(&pts) >= f64::from(min_s)
        && timed::share_above(&pts, threshold).is_some_and(|s| s >= ratio);
    if sustained {
        SignalState::Fired
    } else {
        SignalState::Quiet
    }
}

/// Top `n` executables by the average of `key` over the scan's process lists.
fn top_processes(frames: &[ProcFrame], n: usize, key: fn(&(f64, f64)) -> f64) -> (Vec<(String, f64)>, f64) {
    if frames.is_empty() {
        return (Vec::new(), 0.0);
    }
    let mut sums: HashMap<&str, f64> = HashMap::new();
    for f in frames {
        for (name, v) in &f.by_name {
            *sums.entry(name.as_str()).or_insert(0.0) += key(v);
        }
    }
    let count = frames.len() as f64;
    let mut avg: Vec<(String, f64)> = sums.into_iter().map(|(k, v)| (k.to_owned(), v / count)).collect();
    avg.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    avg.truncate(n);
    (avg, timed::span_s(&frame_points(frames)))
}

pub fn cpu(input: &PerfInputs, cfg: &EngineConfig) -> RuleOutput {
    let c = &cfg.cpu;
    let win = timed::window(&input.cpu.points, cfg.window.seconds);
    let span = timed::span_s(&win);
    if win.is_empty() {
        return CPU.unavailable(input.cpu.missing.clone().unwrap_or_else(|| "No CPU readings".into()));
    }
    if span < f64::from(c.min_window_s) {
        return CPU.unavailable(short_window("CPU", span, c.min_window_s));
    }
    let share = timed::share_above(&win, c.threshold_percent).unwrap_or(0.0);
    let mean = timed::mean(&win).unwrap_or(0.0);
    let p95 = timed::percentile(&win, 95.0).unwrap_or(0.0);
    let primary = share >= cfg.window.sustained_ratio;
    let signals = vec![
        Signal::from_bool("cpu.sustained", c.w_sustained, primary),
        Signal::new("cpu.processes", c.w_processes, process_signal(input, c.threshold_percent, c.min_window_s, cfg.window.sustained_ratio)),
        Signal::from_bool("cpu.peak", c.w_peak, p95 >= c.high_percent),
    ];
    let thr = c.threshold_percent;
    if !should_raise(primary, &signals) {
        return CPU.passed(format!(
            "CPU averaged {mean:.0}% over the last {span:.0} s and was above {thr:.0}% for {} of that time",
            pct(share)
        ));
    }
    let severity = match (primary, mean >= c.high_percent && share >= 0.9) {
        (false, _) => Severity::Low,
        (true, true) => Severity::High,
        (true, false) => Severity::Medium,
    };
    let mut evidence = vec![
        ev("CPU use", format!("Above {thr:.0}% for {} of {span:.0} s (average {mean:.0}%)", pct(share)),
            Some(format!("{thr:.0}% for at least {} of the time", pct(cfg.window.sustained_ratio))), Some(span), SAMPLED),
        ev("Peak CPU use", format!("95th percentile {p95:.0}%"), Some(format!("{:.0}%", c.high_percent)), Some(span), SAMPLED),
    ];
    let (top, top_span) = top_processes(&input.frames, 3, |v| v.0);
    for (name, v) in top.into_iter().filter(|(_, v)| *v >= 0.5) {
        evidence.push(ev(&format!("Process: {name}"), format!("{v:.0}% of total CPU on average"), None, Some(top_span), PROCESS_SOURCE));
    }
    let mut detail = format!("CPU above {thr:.0}% for {} of a {span:.0} s window; mean {mean:.0}%, p95 {p95:.0}%.", pct(share));
    if let Some(e) = &input.process_error {
        detail.push_str(&format!(" Process list unavailable: {e}."));
    }
    CPU.found(
        vec![Draft {
            id: CPU.id.into(),
            category: CPU.category,
            title: "The processor has been under heavy load".into(),
            plain_summary: format!(
                "Your processor was busy for most of the last {span:.0} s, so apps can feel slow. The busiest programs are listed in the evidence."
            ),
            technical_detail: detail,
            severity,
            evidence,
            impact: "Apps respond slowly, and the fan may run loudly, while the load lasts.".into(),
            signals,
            persistence: share,
            user_impact: c.user_impact,
            fix: None,
        }],
        cfg,
    )
}

pub fn memory(input: &PerfInputs, cfg: &EngineConfig) -> RuleOutput {
    let m = &cfg.memory;
    let win = timed::window(&input.memory_percent.points, cfg.window.seconds);
    let span = timed::span_s(&win);
    if win.is_empty() {
        return MEMORY.unavailable(input.memory_percent.missing.clone().unwrap_or_else(|| "No memory readings".into()));
    }
    if span < f64::from(m.min_window_s) {
        return MEMORY.unavailable(short_window("memory", span, m.min_window_s));
    }
    let share = timed::share_above(&win, m.threshold_percent).unwrap_or(0.0);
    let mean = timed::mean(&win).unwrap_or(0.0);
    let primary = share >= cfg.window.sustained_ratio;
    let avail = timed::median(&timed::window(&input.memory_available_bytes.points, cfg.window.seconds));
    let low_avail = match avail {
        None => SignalState::Unavailable,
        Some(a) if a < bytes_from_gb(m.low_available_gb) => SignalState::Fired,
        Some(_) => SignalState::Quiet,
    };
    let signals = vec![
        Signal::from_bool("memory.sustained", m.w_sustained, primary),
        Signal::new("memory.low-available", m.w_low_available, low_avail),
    ];
    let thr = m.threshold_percent;
    if !should_raise(primary, &signals) {
        return MEMORY.passed(format!("Memory use averaged {mean:.0}% over the last {span:.0} s"));
    }
    let severity = match (primary, mean >= m.high_percent) {
        (false, _) => Severity::Low,
        (true, true) => Severity::High,
        (true, false) => Severity::Medium,
    };
    let mut evidence = vec![ev(
        "Memory in use",
        format!("Above {thr:.0}% for {} of {span:.0} s (average {mean:.0}%)", pct(share)),
        Some(format!("{thr:.0}% for at least {} of the time", pct(cfg.window.sustained_ratio))),
        Some(span),
        SAMPLED,
    )];
    if let Some(a) = avail {
        evidence.push(ev("Available memory", format!("{} (median)", gb(a)), Some(format!("under {:.1} GB", m.low_available_gb)), Some(span), SAMPLED));
    }
    let (top, top_span) = top_processes(&input.frames, 3, |v| v.1);
    for (name, bytes) in top {
        evidence.push(ev(&format!("Process: {name}"), format!("{} on average", gb(bytes)), None, Some(top_span), PROCESS_SOURCE));
    }
    MEMORY.found(
        vec![Draft {
            id: MEMORY.id.into(),
            category: MEMORY.category,
            title: "Memory is nearly full".into(),
            plain_summary: "Most of your memory has been in use, so the PC moves data to the disk and slows down. The programs using the most memory are listed in the evidence.".into(),
            technical_detail: format!("Memory in use above {thr:.0}% for {} of a {span:.0} s window; mean {mean:.0}%.", pct(share)),
            severity,
            evidence,
            impact: "Switching between apps is slow, and apps may reload or close unexpectedly.".into(),
            signals,
            persistence: share,
            user_impact: m.user_impact,
            fix: None,
        }],
        cfg,
    )
}

pub fn disk(input: &PerfInputs, cfg: &EngineConfig) -> RuleOutput {
    let d = &cfg.disk;
    let win = timed::window(&input.disk_busy.points, cfg.window.seconds);
    let span = timed::span_s(&win);
    if win.is_empty() {
        return DISK.unavailable(input.disk_busy.missing.clone().unwrap_or_else(|| "No disk activity readings".into()));
    }
    if span < f64::from(d.min_window_s) {
        return DISK.unavailable(format!(
            "Disk activity was sampled for {span:.0} s; telling a burst from a busy disk needs at least {} s, so it's checked in a Full scan.",
            d.min_window_s
        ));
    }
    let share = timed::share_above(&win, d.busy_percent).unwrap_or(0.0);
    let mean = timed::mean(&win).unwrap_or(0.0);
    let primary = share >= cfg.window.sustained_ratio;
    let signals = vec![Signal::from_bool("disk.sustained", d.w_sustained, primary)];
    if !should_raise(primary, &signals) {
        return DISK.passed(format!("The busiest disk was active {mean:.0}% of the time over {span:.0} s"));
    }
    let thr = d.busy_percent;
    DISK.found(
        vec![Draft {
            id: DISK.id.into(),
            category: DISK.category,
            title: "The disk is busy almost all the time".into(),
            plain_summary: format!("Your disk was working flat out for most of the last {span:.0} s, so opening apps and files is slow."),
            technical_detail: format!(
                "Busiest physical disk active above {thr:.0}% for {} of {span:.0} s; mean {mean:.0}%. Per-process disk activity isn't measured yet.",
                pct(share)
            ),
            severity: Severity::Medium,
            evidence: vec![ev(
                "Disk active time",
                format!("Above {thr:.0}% for {} of {span:.0} s (average {mean:.0}%)", pct(share)),
                Some(format!("{thr:.0}% for at least {} of the time", pct(cfg.window.sustained_ratio))),
                Some(span),
                "Disk activity counter, twice a second during the scan",
            )],
            impact: "Apps and files open slowly, and the PC may pause briefly, while the disk is saturated.".into(),
            signals,
            persistence: share,
            user_impact: d.user_impact,
            fix: None,
        }],
        cfg,
    )
}

#[cfg(test)]
#[path = "perf_tests.rs"]
mod tests;
