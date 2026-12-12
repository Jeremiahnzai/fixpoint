//! Steady-state rules: free space, startup apps, power settings and pending restarts.

use fp_model::{Availability, Category, PlanKind, Severity};
use fp_platform::{PowerProfile, PowerState, RestartSignal, StartupList, VolumeInfo};

use super::{bytes_from_gb, ev, gb, CheckId, Draft, RuleOutput};
use crate::config::EngineConfig;
use crate::fusion::{should_raise, Signal, SignalState};

const SPACE: CheckId = CheckId { id: "storage.free-space", title: "Free space", category: Category::Storage };
const STARTUP: CheckId = CheckId { id: "startup.apps", title: "Startup apps", category: Category::Performance };
const POWER: CheckId = CheckId { id: "power.settings", title: "Power settings", category: Category::Power };
const RESTART: CheckId = CheckId { id: "restart.pending", title: "Pending restart", category: Category::Performance };

fn reason<T>(a: &Availability<T>) -> String {
    match a {
        Availability::Value(_) => String::new(),
        Availability::NotSupported { reason } => reason.clone(),
        Availability::PermissionRequired => "FixPoint doesn't have permission to read this".into(),
        Availability::Error(e) => e.clone(),
    }
}

fn state_of(a: &Availability<bool>) -> SignalState {
    match a {
        Availability::Value(true) => SignalState::Fired,
        Availability::Value(false) => SignalState::Quiet,
        _ => SignalState::Unavailable,
    }
}

/// `C:\` → "Drive C:", `/home` → "The drive at /home".
fn drive_label(mount: &str) -> String {
    let trimmed = mount.trim_end_matches(['\\', '/']);
    if trimmed.ends_with(':') {
        format!("Drive {trimmed}")
    } else {
        format!("The drive at {}", if trimmed.is_empty() { "/" } else { trimmed })
    }
}

fn id_part(mount: &str) -> String {
    let s: String = mount.chars().filter(char::is_ascii_alphanumeric).collect();
    if s.is_empty() {
        "root".into()
    } else {
        s
    }
}

pub fn space(volumes: &Availability<Vec<VolumeInfo>>, cfg: &EngineConfig) -> RuleOutput {
    let s = &cfg.space;
    let Availability::Value(list) = volumes else {
        return SPACE.unavailable(reason(volumes));
    };
    let judged: Vec<&VolumeInfo> =
        list.iter().filter(|v| v.is_system || v.total_bytes >= bytes_from_gb(s.min_volume_gb)).collect();
    if judged.is_empty() {
        return SPACE.unavailable("No drive large enough to judge was found");
    }
    let (mut drafts, mut summary) = (Vec::new(), Vec::new());
    for v in judged {
        let (free, total) = (v.available_bytes.max(0.0), v.total_bytes);
        let percent = if total > 0.0 { free / total * 100.0 } else { 0.0 };
        let label = drive_label(&v.mount);
        summary.push(format!("{label}: {} free of {} ({percent:.0}%)", gb(free), gb(total)));
        let (severity, threshold) = if v.is_system && free < bytes_from_gb(s.critical_free_gb) {
            (Severity::Critical, format!("under {:.0} GB on the system drive", s.critical_free_gb))
        } else if percent < s.high_free_percent && free < bytes_from_gb(s.high_free_gb) {
            (Severity::High, format!("under {:.0}% and under {:.0} GB", s.high_free_percent, s.high_free_gb))
        } else if percent < s.medium_free_percent && free < bytes_from_gb(s.medium_free_gb) {
            (Severity::Medium, format!("under {:.0}% and under {:.0} GB", s.medium_free_percent, s.medium_free_gb))
        } else {
            continue;
        };
        let (why, impact) = if v.is_system {
            (
                "The system needs free space for updates, and apps can fail to save files.",
                "Updates can fail to install, and apps can slow down or crash as the drive fills up.",
            )
        } else {
            ("Files may fail to save to this drive.", "New files can't be saved to this drive once it's full.")
        };
        drafts.push(Draft {
            id: format!("storage.low-space:{}", id_part(&v.mount)),
            category: Category::Storage,
            title: if severity >= Severity::High {
                format!("{label} is almost full")
            } else {
                format!("{label} is running low on space")
            },
            plain_summary: format!("Only {} of {} is free. {why}", gb(free), gb(total)),
            technical_detail: format!("{}: {free:.0} of {total:.0} bytes free ({percent:.1}%).", v.mount),
            severity,
            evidence: vec![ev(
                "Free space",
                format!("{} of {} ({percent:.0}%)", gb(free), gb(total)),
                Some(threshold),
                None,
                "File system",
            )],
            impact: impact.into(),
            signals: vec![Signal::new("space.reading", s.w_reading, SignalState::Fired)],
            persistence: 1.0,
            user_impact: if v.is_system { s.user_impact } else { s.user_impact * 0.6 },
            // The OS cleanup FixPoint runs only covers the system drive.
            fix: v.is_system.then(|| PlanKind::Cleanup.id(None)),
        });
    }
    if drafts.is_empty() {
        SPACE.passed(summary.join("; "))
    } else {
        SPACE.found(drafts, cfg)
    }
}

pub fn startup(list: &Availability<StartupList>, cfg: &EngineConfig) -> RuleOutput {
    let s = &cfg.startup;
    let Availability::Value(l) = list else {
        return STARTUP.unavailable(reason(list));
    };
    let n = l.enabled.len();
    let off = if l.disabled > 0 { format!(" ({} more switched off)", l.disabled) } else { String::new() };
    let severity = match n {
        n if n >= s.medium_count => Severity::Medium,
        n if n >= s.low_count => Severity::Low,
        _ => return STARTUP.passed(format!("{n} apps start when you sign in{off}")),
    };
    let names: Vec<&str> = l.enabled.iter().take(8).map(|i| i.name.as_str()).collect();
    let more = n - names.len();
    let names_text = if more > 0 { format!("{}, and {more} more", names.join(", ")) } else { names.join(", ") };
    STARTUP.found(
        vec![Draft {
            id: "startup.many-apps".into(),
            category: Category::Performance,
            title: format!("{n} apps start when you sign in"),
            plain_summary: "Many apps start automatically when you sign in. Each one adds to the wait before the PC is ready, and some keep running in the background.".into(),
            technical_detail: format!("{n} enabled startup entries{off}. {}", l.source),
            severity,
            evidence: vec![
                ev("Apps that start at sign-in", format!("{n}{off}"), Some(format!("{} or more", s.low_count)), None, &l.source),
                ev("Startup apps", names_text, None, None, "Startup list"),
            ],
            impact: "Sign-in takes longer, and background apps use memory and processor time.".into(),
            signals: vec![Signal::new("startup.count", s.w_count, SignalState::Fired)],
            persistence: 1.0,
            user_impact: s.user_impact,
            // The Repair Centre lists each entry; the user picks which to switch off.
            fix: Some(PlanKind::DisableStartup.id(None)),
        }],
        cfg,
    )
}

pub fn power(state: &PowerState, cfg: &EngineConfig) -> RuleOutput {
    let p = &cfg.power;
    let saving_mode = match &state.mode {
        Availability::Value(m) => state_of(&Availability::Value(m.profile == PowerProfile::Saver)),
        _ => SignalState::Unavailable,
    };
    let signals = vec![
        Signal::new("power.saver", p.w_saver, state_of(&state.saver_on)),
        Signal::new("power.mode", p.w_mode, saving_mode),
    ];
    if signals.iter().all(|s| s.state == SignalState::Unavailable) {
        return POWER.unavailable(format!("{}; {}", reason(&state.mode), reason(&state.saver_on)));
    }
    let on_ac = state.on_ac.value().copied();
    let ac_text = match on_ac {
        Some(true) => "plugged in",
        Some(false) => "on battery",
        None => "power source unknown",
    };
    let mode_text = state.mode.value().map_or("power mode unknown", |m| m.label.as_str());
    let saver_text = match &state.saver_on {
        Availability::Value(true) => "energy saver on",
        Availability::Value(false) => "energy saver off",
        _ => "energy saver unknown",
    };
    let primary = signals.iter().any(|s| s.state == SignalState::Fired);
    if !should_raise(primary, &signals) {
        return POWER.passed(format!("{mode_text}; {saver_text}; {ac_text}"));
    }
    let mut evidence = Vec::new();
    if signals[0].state == SignalState::Fired {
        evidence.push(ev("Energy saver", "On".into(), None, None, "OS power status"));
    }
    if let (SignalState::Fired, Availability::Value(m)) = (signals[1].state, &state.mode) {
        evidence.push(ev("Power mode", m.label.clone(), Some("Balanced or faster".into()), None, m.source));
    }
    evidence.push(ev("Power source", ac_text.into(), None, None, "OS power status"));
    let on_battery = on_ac == Some(false);
    POWER.found(
        vec![Draft {
            id: "power.saving".into(),
            category: Category::Power,
            title: "Power settings favour battery life over speed".into(),
            plain_summary: if on_battery {
                "You're on battery and power saving is on, so the PC runs slower to make the battery last. That's expected; plug in for full speed.".into()
            } else {
                "Power saving is on while the PC is plugged in, which slows it down with no battery benefit.".into()
            },
            technical_detail: format!("{mode_text}; {saver_text}; {ac_text}."),
            severity: if on_battery { Severity::Info } else { Severity::Low },
            evidence,
            impact: "The processor runs slower and background work is held back.".into(),
            signals,
            persistence: 1.0,
            user_impact: p.user_impact,
            fix: None,
        }],
        cfg,
    )
}

fn duration_text(secs: u64) -> String {
    match secs {
        s if s >= 2 * 86_400 => format!("{} days", s / 86_400),
        s if s >= 2 * 3600 => format!("{} hours", s / 3600),
        s => format!("{} minutes", s / 60),
    }
}

pub fn restart(flags: &[RestartSignal], uptime: &Availability<u64>, cfg: &EngineConfig) -> RuleOutput {
    let r = &cfg.restart;
    if !flags.iter().any(|f| f.present.is_available()) {
        let reasons: Vec<String> = flags.iter().map(|f| reason(&f.present)).collect();
        return RESTART.unavailable(if reasons.is_empty() { "No restart flags to read".into() } else { reasons.join("; ") });
    }
    let signals: Vec<Signal> = flags
        .iter()
        .map(|f| {
            let (id, w) = if f.strong { ("restart.strong", r.w_strong) } else { ("restart.weak", r.w_weak) };
            Signal::new(id, w, state_of(&f.present))
        })
        .collect();
    let fired: Vec<&RestartSignal> =
        flags.iter().filter(|f| f.present == Availability::Value(true)).collect();
    let primary = fired.iter().any(|f| f.strong);
    if !should_raise(primary, &signals) {
        let note = if fired.is_empty() {
            ""
        } else {
            " (some files are waiting to be replaced at the next restart, but nothing requires one)"
        };
        return RESTART.passed(format!("No restart is pending{note}"));
    }
    let mut evidence: Vec<_> = fired.iter().map(|f| ev(f.name, "Present".into(), None, None, f.source)).collect();
    if let Availability::Value(s) = uptime {
        evidence.push(ev(
            "Time since the OS last started",
            duration_text(*s),
            None,
            None,
            "OS uptime. With Fast Startup, shutting down doesn't reset it; restarting does",
        ));
    }
    let names: Vec<&str> = fired.iter().map(|f| f.name).collect();
    RESTART.found(
        vec![Draft {
            id: "restart.pending".into(),
            category: Category::Performance,
            title: "A restart is needed to finish installing updates".into(),
            plain_summary: "Some updates or changes only take effect after a restart. Until then, what they change isn't active.".into(),
            technical_detail: format!("Restart flags present: {}.", names.join(", ")),
            severity: Severity::Low,
            evidence,
            impact: "Updates aren't fully applied until you restart.".into(),
            signals,
            persistence: 1.0,
            user_impact: r.user_impact,
            fix: None,
        }],
        cfg,
    )
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
