//! Quick and Full scans (§6.1): gather facts, run every rule, stream findings as soon as
//! they're found, then grade. One scan at a time, on its own thread, cancellable between any
//! two steps. Performance is sampled at 2 Hz for 10 s (Quick) or 30 s (Full), and recent
//! live history is added so the rules can judge a full minute.

use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::thread;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fp_model::{Availability, CheckStatus, DeviceInfo, Finding, MetricsSample, ScanKind, ScanMessage, ScanReport, ScanStage};
use fp_platform::{Platform, ScanProbe};

use crate::cleanup::{build_inventory, CleanupConfig, ScreenTimeSeen};
use crate::config::EngineConfig;
use crate::{features, graphs};
use crate::rules::{self, PerfInputs, ProcFrame, RuleOutput, ThermalInputs};
use crate::scoring;
use crate::stream::Sink;
use crate::timed;

/// How long and how often a scan samples. Tests shrink these.
#[derive(Debug, Clone, Copy)]
pub struct ScanPlan {
    pub kind: ScanKind,
    pub window: Duration,
    pub interval: Duration,
    /// Read the process list every n-th tick (it's the most expensive probe).
    pub process_every: u32,
}

impl ScanPlan {
    pub fn for_kind(kind: ScanKind) -> Self {
        Self {
            kind,
            window: Duration::from_secs(kind.sample_window_s().into()),
            interval: Duration::from_millis(500),
            process_every: 2,
        }
    }

    /// Sampling plus about 2 s for the other stages (the device list takes about 0.6 s);
    /// drives the progress bar only.
    fn expected_ms(&self) -> u32 {
        u32::try_from(self.window.as_millis()).unwrap_or(u32::MAX).saturating_add(2000)
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Default)]
struct Cancel {
    flag: Mutex<bool>,
    cv: Condvar,
}

impl Cancel {
    fn cancel(&self) {
        *lock(&self.flag) = true;
        self.cv.notify_all();
    }

    fn check(&self) -> Result<(), Stop> {
        if *lock(&self.flag) {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    }

    /// Sleeps up to `d`, waking early on cancel.
    fn wait(&self, d: Duration) -> Result<(), Stop> {
        let guard = lock(&self.flag);
        let (guard, _) = self.cv.wait_timeout_while(guard, d, |c| !*c).unwrap_or_else(PoisonError::into_inner);
        if *guard {
            Err(Stop::Cancelled)
        } else {
            Ok(())
        }
    }
}

enum Stop {
    Cancelled,
}

#[derive(Default)]
struct Slot {
    running: Option<Arc<Cancel>>,
    last: Option<Arc<ScanReport>>,
    /// Device facts for this session. WMI can take tens of seconds on a busy PC, and that
    /// delay would push the sampling window past the load the user wants diagnosed.
    device: Option<DeviceInfo>,
}

pub struct Scanner {
    platform: Arc<dyn Platform>,
    config: Arc<EngineConfig>,
    slot: Arc<Mutex<Slot>>,
}

/// Sends to the subscriber; if the page is gone, there's no one to scan for: cancel.
struct Emitter {
    sink: Box<dyn Sink<ScanMessage>>,
    cancel: Arc<Cancel>,
}

impl Emitter {
    fn send(&self, msg: ScanMessage) {
        if !self.sink.send(msg) {
            self.cancel.cancel();
        }
    }
}

impl Scanner {
    pub fn new(platform: Arc<dyn Platform>, config: EngineConfig) -> Self {
        Self { platform, config: Arc::new(config), slot: Arc::new(Mutex::new(Slot::default())) }
    }

    /// Start a scan unless one is already running (then `false`). `history` is recent live
    /// samples, oldest first.
    pub fn start(&self, plan: ScanPlan, history: Vec<MetricsSample>, sink: Box<dyn Sink<ScanMessage>>) -> bool {
        let cancel = Arc::new(Cancel::default());
        let device = {
            let mut slot = lock(&self.slot);
            if slot.running.is_some() {
                return false;
            }
            slot.running = Some(Arc::clone(&cancel));
            slot.device.clone()
        };
        let (platform, config, slot) = (Arc::clone(&self.platform), Arc::clone(&self.config), Arc::clone(&self.slot));
        let spawned = thread::Builder::new().name("fp-scan".into()).spawn(move || {
            let out = Emitter { sink, cancel: Arc::clone(&cancel) };
            let result = run(&plan, platform.as_ref(), &config, history, device, &out, &cancel);
            let msg = {
                let mut s = lock(&slot);
                s.running = None;
                match result {
                    Ok(report) => {
                        s.device.get_or_insert_with(|| report.device.clone());
                        let msg = ScanMessage::Finished { report: Box::new(report.clone()) };
                        s.last = Some(Arc::new(report));
                        msg
                    }
                    Err(Stop::Cancelled) => ScanMessage::Cancelled,
                }
            };
            out.send(msg);
        });
        if spawned.is_err() {
            lock(&self.slot).running = None;
            return false;
        }
        true
    }

    /// Cancel the running scan, if any. Returns whether one was running.
    pub fn cancel(&self) -> bool {
        match &lock(&self.slot).running {
            Some(c) => {
                c.cancel();
                true
            }
            None => false,
        }
    }

    pub fn is_running(&self) -> bool {
        lock(&self.slot).running.is_some()
    }

    /// Device facts already gathered elsewhere (Overview asks at startup), so scans needn't
    /// query them again. Memory only (H1).
    pub fn remember_device(&self, info: DeviceInfo) {
        lock(&self.slot).device = Some(info);
    }

    /// The last finished scan of this session (memory only, H1).
    pub fn last_report(&self) -> Option<Arc<ScanReport>> {
        lock(&self.slot).last.clone()
    }
}

/// The informational "unused apps" check: installed apps and Windows' launch history only
/// (sizes as installers reported them; no folder is measured during a scan).
fn unused_apps(platform: &dyn Platform, cfg: &EngineConfig) -> RuleOutput {
    let cleanup = CleanupConfig::embedded();
    let now = now_ms();
    let inventory = platform
        .cleanup_probe()
        .inventory(false)
        .map(|raw| build_inventory(raw, &ScreenTimeSeen::default(), &cleanup, now));
    rules::unused_apps(&inventory, &cleanup, cfg, now / 1000.0)
}

fn now_ms() -> f64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as f64).unwrap_or(0.0)
}

/// Collects check results and streams their findings.
struct Results<'a> {
    out: &'a Emitter,
    checks: Vec<fp_model::CheckResult>,
    findings: Vec<Finding>,
    started: Instant,
    expected_ms: u32,
}

impl Results<'_> {
    /// Adds a rule's output; returns a note when the check couldn't run.
    fn add(&mut self, o: RuleOutput) -> Option<String> {
        for f in &o.findings {
            self.out.send(ScanMessage::Finding { finding: f.clone() });
        }
        let note = match &o.check.status {
            CheckStatus::Unavailable { reason } => Some(format!("{}: {reason}", o.check.title)),
            _ => None,
        };
        self.checks.push(o.check);
        self.findings.extend(o.findings);
        note
    }

    fn stage(&self, stage: ScanStage) {
        self.out.send(ScanMessage::StageStarted { stage });
    }

    fn done(&self, stage: ScanStage, notes: Vec<Option<String>>) {
        let notes: Vec<String> = notes.into_iter().flatten().collect();
        let note = (!notes.is_empty()).then(|| notes.join(" "));
        self.out.send(ScanMessage::StageDone { stage, note });
        self.progress();
    }

    fn progress(&self) {
        let elapsed_ms = u32::try_from(self.started.elapsed().as_millis()).unwrap_or(u32::MAX);
        let percent = (f64::from(elapsed_ms) / f64::from(self.expected_ms.max(1)) * 100.0).min(99.0) as f32;
        self.out.send(ScanMessage::Progress { elapsed_ms, percent });
    }
}

fn run(
    plan: &ScanPlan,
    platform: &dyn Platform,
    cfg: &EngineConfig,
    history: Vec<MetricsSample>,
    device: Option<DeviceInfo>,
    out: &Emitter,
    cancel: &Cancel,
) -> Result<ScanReport, Stop> {
    let started_unix_ms = now_ms();
    let expected_ms = plan.expected_ms();
    out.send(ScanMessage::Started { scan: plan.kind, stages: ScanStage::ALL.to_vec(), expected_ms });
    let mut r = Results { out, checks: Vec::new(), findings: Vec::new(), started: Instant::now(), expected_ms };

    r.stage(ScanStage::SystemInfo);
    let device = device.unwrap_or_else(|| platform.device_info());
    r.done(ScanStage::SystemInfo, Vec::new());
    cancel.check()?;

    let mut probe = platform.scan_probe();
    r.stage(ScanStage::Storage);
    let a = r.add(rules::space(&probe.volumes(), cfg));
    let b = r.add(rules::drives(&probe.drive_health(), cfg));
    let c = r.add(unused_apps(platform, cfg));
    r.done(ScanStage::Storage, vec![a, b, c]);
    cancel.check()?;

    r.stage(ScanStage::Startup);
    let note = r.add(rules::startup(&probe.startup_items(), cfg));
    r.done(ScanStage::Startup, vec![note]);
    cancel.check()?;

    r.stage(ScanStage::PowerRestart);
    let a = r.add(rules::power(&probe.power(), cfg));
    let b = r.add(rules::restart(&probe.restart_signals(), &probe.uptime_s(), cfg));
    r.done(ScanStage::PowerRestart, vec![a, b]);
    cancel.check()?;

    r.stage(ScanStage::Devices);
    let facts = graphs::gather(&mut *platform.device_probe());
    let feature_graphs = features::all(&facts);
    let a = r.add(rules::device_problems(&facts, cfg));
    let b = r.add(rules::feature_failures(&feature_graphs, cfg));
    r.done(ScanStage::Devices, vec![a, b]);
    cancel.check()?;

    r.stage(ScanStage::Performance);
    let (perf, mut heat) = sample(plan, platform, probe.as_mut(), history, cfg, &r, cancel)?;
    heat.cpu_mean_percent = timed::mean(&timed::window(&perf.cpu.points, cfg.window.seconds));
    let notes = vec![
        r.add(rules::cpu(&perf, cfg)),
        r.add(rules::memory(&perf, cfg)),
        r.add(rules::disk(&perf, cfg)),
        r.add(rules::thermal(&heat, cfg)),
    ];
    r.done(ScanStage::Performance, notes);
    cancel.check()?;

    r.stage(ScanStage::Scoring);
    let mut findings = std::mem::take(&mut r.findings);
    findings.sort_by(|a, b| b.priority.total_cmp(&a.priority));
    let categories = scoring::grade_categories(&findings, &r.checks, cfg.scoring.critical_confidence);
    let (overall, overall_reasons) = scoring::overall(&categories, &findings);
    let sampled_s = timed::span_s(&timed::window(&perf.cpu.points, cfg.window.seconds)).round() as u32;
    r.done(ScanStage::Scoring, Vec::new());
    Ok(ScanReport {
        kind: plan.kind,
        started_unix_ms,
        duration_ms: u32::try_from(r.started.elapsed().as_millis()).unwrap_or(u32::MAX),
        sampled_s,
        bottleneck: scoring::bottleneck(&findings),
        findings,
        checks: std::mem::take(&mut r.checks),
        categories,
        overall,
        overall_reasons,
        device,
    })
}

fn why_missing<T>(a: &Availability<T>) -> String {
    match a {
        Availability::Value(_) => String::new(),
        Availability::NotSupported { reason } => reason.clone(),
        Availability::PermissionRequired => "FixPoint doesn't have permission to read this".into(),
        Availability::Error(e) => e.clone(),
    }
}

fn result(a: &Availability<f64>) -> Result<f64, String> {
    a.value().copied().ok_or_else(|| why_missing(a))
}

fn push_sample(input: &mut PerfInputs, s: &MetricsSample) {
    input.cpu.push(s.t_ms, result(&s.cpu_percent));
    let memory = match &s.memory {
        Availability::Value(m) if m.total_bytes > 0.0 => Ok((m.used_bytes / m.total_bytes * 100.0, m.available_bytes)),
        Availability::Value(_) => Err("Memory size couldn't be read".to_string()),
        other => Err(why_missing(other)),
    };
    input.memory_percent.push(s.t_ms, memory.clone().map(|m| m.0));
    input.memory_available_bytes.push(s.t_ms, memory.map(|m| m.1));
}

/// Samples performance for the scan's window, and temperatures every few ticks alongside.
fn sample(
    plan: &ScanPlan,
    platform: &dyn Platform,
    probe: &mut dyn ScanProbe,
    history: Vec<MetricsSample>,
    cfg: &EngineConfig,
    r: &Results<'_>,
    cancel: &Cancel,
) -> Result<(PerfInputs, ThermalInputs), Stop> {
    let mut input = PerfInputs::default();
    let mut heat = ThermalInputs { fans: Some(probe.fans()), ..ThermalInputs::default() };
    heat.reads.push(probe.temperatures());
    history.iter().for_each(|s| push_sample(&mut input, s));
    let mut sampler = platform.sampler();
    let mut lister = platform.process_lister();
    sampler.prime();
    lister.prime();
    probe.prime();
    let end = Instant::now() + plan.window;
    for tick in 1u32.. {
        cancel.wait(plan.interval)?;
        let s = sampler.sample();
        push_sample(&mut input, &s);
        input.disk_busy.push(s.t_ms, result(&probe.disk_busy_percent()));
        if tick % cfg.thermal.read_every_ticks.max(1) == 0 {
            heat.reads.push(probe.temperatures());
        }
        if tick % plan.process_every.max(1) == 0 {
            match lister.list() {
                Ok(list) => input.frames.push(ProcFrame::from_list(s.t_ms, &list)),
                Err(e) => input.process_error = Some(e),
            }
        }
        r.progress();
        if Instant::now() >= end {
            break;
        }
    }
    Ok((input, heat))
}

#[cfg(test)]
#[path = "scan_tests.rs"]
mod tests;
