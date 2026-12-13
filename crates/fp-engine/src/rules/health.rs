//! Hardware health rules (spec §9): each drive's own health verdict, and temperatures held
//! high through the scan. A drive's verdict is the drive's (or the OS's) own reading, never
//! FixPoint's guess; a temperature finding needs the sensor above its limit for most of the
//! scan, not one hot reading (§6.1).

use fp_model::{Availability, Category, Severity};
use fp_platform::{DriveHealth, DriveState, Fan, SensorKind, Temperature};

use super::{ev, pct, CheckId, Draft, RuleOutput};
use crate::config::{EngineConfig, Thermal};
use crate::fusion::{Signal, SignalState};

const DRIVES: CheckId = CheckId { id: "storage.drive-health", title: "Drive health", category: Category::Storage };
const THERMAL: CheckId = CheckId { id: "thermal.temperatures", title: "Temperatures", category: Category::CpuGpu };

fn reason<T>(a: &Availability<T>, permission: &str) -> String {
    match a {
        Availability::Value(_) => String::new(),
        Availability::NotSupported { reason } => reason.clone(),
        Availability::PermissionRequired => permission.into(),
        Availability::Error(e) => e.clone(),
    }
}

fn id_part(s: &str) -> String {
    let v: String = s.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_lowercase();
    if v.is_empty() {
        "drive".into()
    } else {
        v
    }
}

fn drive_line(d: &DriveHealth) -> String {
    let wear = d.wear_percent.map(|w| format!(", {w:.0}% of rated endurance used")).unwrap_or_default();
    format!("{}: {} ({}{wear})", d.name, state_word(d.state), d.detail)
}

fn state_word(s: DriveState) -> &'static str {
    match s {
        DriveState::Healthy => "healthy",
        DriveState::Warning => "warning",
        DriveState::Failing => "failing",
        DriveState::Unknown => "no verdict",
    }
}

pub fn drives(read: &Availability<Vec<DriveHealth>>, cfg: &EngineConfig) -> RuleOutput {
    let Availability::Value(list) = read else {
        return DRIVES.unavailable(reason(read, "Reading drive health needs administrator rights, which FixPoint doesn't use for reading"));
    };
    if list.is_empty() || list.iter().all(|d| d.state == DriveState::Unknown) {
        let why: Vec<String> = list.iter().map(|d| format!("{}: {}", d.name, d.detail)).collect();
        return DRIVES.unavailable(if why.is_empty() { "No drive reported its health".into() } else { why.join("; ") });
    }
    let c = &cfg.drives;
    let mut drafts = Vec::new();
    for (i, d) in list.iter().enumerate() {
        let (severity, title, summary, impact) = match d.state {
            DriveState::Failing => (
                Severity::Critical,
                format!("{} reports that it's failing", d.name),
                "The drive's own health check says it may fail. Back up your files now, then plan to replace the drive.",
                "You could lose the files on this drive, and the PC may stop starting if it's the system drive.",
            ),
            DriveState::Warning => (
                Severity::High,
                format!("{} reports a problem", d.name),
                "The drive's own health check gives a warning. Back up your files, and check the drive maker's tool for details.",
                "Warnings like this often come before a failure; files on this drive are at risk.",
            ),
            DriveState::Healthy | DriveState::Unknown => continue,
        };
        drafts.push(Draft {
            id: format!("storage.drive-health:{}{i}", id_part(&d.name)),
            category: Category::Storage,
            title,
            plain_summary: summary.into(),
            technical_detail: format!("{} — {}", d.source, drive_line(d)),
            severity,
            evidence: vec![ev("Drive's own health verdict", d.detail.clone(), None, None, d.source)],
            impact: impact.into(),
            signals: vec![Signal::new("drive.self-report", c.w_self_report, SignalState::Fired)],
            persistence: 1.0,
            user_impact: c.user_impact,
            fix: None,
        });
    }
    if drafts.is_empty() {
        DRIVES.passed(list.iter().map(drive_line).collect::<Vec<_>>().join("; "))
    } else {
        DRIVES.found(drafts, cfg)
    }
}

/// Temperatures read during the scan, and the CPU's average load over the same time.
#[derive(Debug, Clone, Default)]
pub struct ThermalInputs {
    pub reads: Vec<Availability<Vec<Temperature>>>,
    pub fans: Option<Availability<Vec<Fan>>>,
    /// Average CPU use over the scan, when known: hot while idle points at cooling.
    pub cpu_mean_percent: Option<f64>,
}

fn limit(t: &Thermal, kind: SensorKind) -> f64 {
    match kind {
        SensorKind::Cpu => t.cpu_hot_c,
        SensorKind::Gpu => t.gpu_hot_c,
        SensorKind::Drive => t.drive_hot_c,
        SensorKind::Battery => t.battery_hot_c,
        SensorKind::Board => t.board_hot_c,
    }
}

/// One sensor's readings through the scan.
struct Track {
    first: Temperature,
    values: Vec<f64>,
}

fn tracks(reads: &[Availability<Vec<Temperature>>]) -> Vec<Track> {
    let mut out: Vec<Track> = Vec::new();
    for list in reads.iter().filter_map(Availability::value) {
        for t in list {
            match out.iter_mut().find(|k| k.first.label == t.label) {
                Some(k) => k.values.push(t.celsius),
                None => out.push(Track { first: t.clone(), values: vec![t.celsius] }),
            }
        }
    }
    out
}

fn fans_line(fans: Option<&Availability<Vec<Fan>>>) -> Option<String> {
    match fans? {
        Availability::Value(f) if !f.is_empty() => {
            Some(f.iter().map(|f| format!("{} {:.0} RPM", f.label, f.rpm)).collect::<Vec<_>>().join(", "))
        }
        _ => None,
    }
}

pub fn thermal(input: &ThermalInputs, cfg: &EngineConfig) -> RuleOutput {
    let t = &cfg.thermal;
    let read_count = input.reads.iter().filter(|r| r.is_available()).count();
    if read_count == 0 {
        let why = input.reads.iter().rev().map(|r| reason(r, "Reading temperatures needs administrator rights")).find(|s| !s.is_empty());
        return THERMAL.unavailable(why.unwrap_or_else(|| "No temperature readings were taken".into()));
    }
    if read_count < t.min_samples {
        return THERMAL.unavailable(format!(
            "Only {read_count} temperature reading(s) during the scan; judging heat needs at least {}",
            t.min_samples
        ));
    }
    let fans = fans_line(input.fans.as_ref());
    let mut drafts = Vec::new();
    let mut summary = Vec::new();
    for k in tracks(&input.reads) {
        let s = &k.first;
        let max = k.values.iter().copied().fold(f64::MIN, f64::max);
        summary.push(format!("{} up to {max:.0} °C", s.label));
        let hot = limit(t, s.kind);
        // The sensor's own critical limit, less a margin, overrides when it's lower.
        let near_critical = s.critical_c.map(|c| c - t.critical_margin_c);
        let threshold = near_critical.map_or(hot, |n| n.min(hot));
        let share = k.values.iter().filter(|v| **v >= threshold).count() as f64 / read_count as f64;
        if share < cfg.window.sustained_ratio {
            continue;
        }
        let at_critical = near_critical.is_some_and(|n| max >= n);
        let idle = s.kind == SensorKind::Cpu && input.cpu_mean_percent.is_some_and(|m| m < t.idle_cpu_percent);
        let idle_state = match (s.kind, input.cpu_mean_percent) {
            (SensorKind::Cpu, None) => SignalState::Unavailable,
            (SensorKind::Cpu, Some(_)) if idle => SignalState::Fired,
            _ => SignalState::Quiet,
        };
        let severity = if at_critical || idle { Severity::High } else { Severity::Medium };
        let mut evidence = vec![ev(
            "Temperature",
            format!("At or above {threshold:.0} °C in {} of {read_count} readings (highest {max:.0} °C)", pct(share)),
            Some(format!("{threshold:.0} °C for at least {} of the scan", pct(cfg.window.sustained_ratio))),
            None,
            s.source,
        )];
        if let Some(c) = s.critical_c {
            evidence.push(ev("Sensor's critical limit", format!("{c:.0} °C"), None, None, s.source));
        }
        if let Some(m) = input.cpu_mean_percent.filter(|_| s.kind == SensorKind::Cpu) {
            evidence.push(ev("CPU use at the same time", format!("{m:.0}% on average"), None, None, "Live readings"));
        }
        if let Some(f) = &fans {
            evidence.push(ev("Fans", f.clone(), None, None, s.source));
        }
        let why = if idle {
            "It stayed hot even though the processor was mostly idle, which points at cooling: blocked vents, dust in the fan, or a soft surface under a laptop."
        } else {
            "PCs slow themselves down to cool off (throttling), so apps can feel slower. Keep the vents clear and use a laptop on a hard surface."
        };
        drafts.push(Draft {
            id: format!("thermal.hot:{}", id_part(&s.label)),
            category: Category::CpuGpu,
            title: format!("{} is running hot", s.label),
            plain_summary: format!("It stayed at {threshold:.0} °C or more for most of the scan. {why}"),
            technical_detail: format!(
                "{}: {} readings, {} at or above {threshold:.1} °C, max {max:.1} °C (sensor kind {:?}).",
                s.label, k.values.len(), pct(share), s.kind
            ),
            severity,
            evidence,
            impact: "Heat makes the PC slow itself down, and running hot for long periods shortens the life of its parts.".into(),
            signals: vec![
                Signal::new("thermal.sustained", t.w_sustained, SignalState::Fired),
                Signal::new("thermal.idle", t.w_idle, idle_state),
            ],
            persistence: share,
            user_impact: t.user_impact,
            fix: None,
        });
    }
    if drafts.is_empty() {
        let fans = fans.map(|f| format!("; fans: {f}")).unwrap_or_default();
        THERMAL.passed(format!("{}{fans}", summary.join(", ")))
    } else {
        THERMAL.found(drafts, cfg)
    }
}

#[cfg(test)]
#[path = "health_tests.rs"]
mod tests;
