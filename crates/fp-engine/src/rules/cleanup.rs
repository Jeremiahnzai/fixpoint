//! Informational: apps nobody has opened for a long time that take a lot of space. Never a
//! problem in itself, and nothing is offered for removal here; the finding points to
//! Cleanup & Unused Apps, where the user decides.

use fp_model::{AppInventory, Availability, Category, LastUsedSource, Severity};

use super::{bytes_from_gb, ev, gb, CheckId, Draft, RuleOutput};
use crate::cleanup::CleanupConfig;
use crate::config::EngineConfig;
use crate::fusion::{Signal, SignalState};

pub const UNUSED: CheckId = CheckId { id: "apps.unused-space", title: "Unused apps", category: Category::Storage };

pub fn unused_apps(inventory: &Availability<AppInventory>, cleanup: &CleanupConfig, cfg: &EngineConfig, now_unix_s: f64) -> RuleOutput {
    let inv = match inventory {
        Availability::Value(inv) => inv,
        Availability::NotSupported { reason } => return UNUSED.unavailable(reason.clone()),
        Availability::PermissionRequired => return UNUSED.unavailable("FixPoint doesn't have permission to list installed apps"),
        Availability::Error(e) => return UNUSED.unavailable(e.clone()),
    };
    let history = inv.sources.iter().any(|s| s.available && s.source != LastUsedSource::ScreenTime);
    if !history {
        return UNUSED.unavailable("Windows' launch history couldn't be read, so FixPoint can't tell which apps go unused");
    }
    let u = &cleanup.unused;
    let (count, bytes) = crate::cleanup::unused_apps(inv, u.finding_days, now_unix_s);
    if bytes < bytes_from_gb(u.finding_min_gb) {
        return UNUSED.passed(match count {
            0 => format!("No app with a size on record went unopened for {}+ days", u.finding_days),
            n => format!("{n} app{} not opened for {}+ days, {} in all", plural(n), u.finding_days, gb(bytes)),
        });
    }
    let draft = Draft {
        id: UNUSED.id.into(),
        category: Category::Storage,
        title: format!("{count} app{} you haven't opened in {}+ days take {}", plural(count), u.finding_days, gb(bytes)),
        plain_summary: format!(
            "Windows' launch history shows {} hasn't been opened for over {} days. If you don't need {}, uninstalling could free about {}. Review the list in Cleanup & Unused Apps.",
            if count == 1 { "this app" } else { "these apps" },
            u.finding_days,
            if count == 1 { "it" } else { "them" },
            gb(bytes)
        ),
        technical_detail: format!(
            "{count} unprotected apps whose newest recorded use is over {} days old; their registered sizes add up to {bytes:.0} bytes. Apps with no record of use aren't counted.",
            u.finding_days
        ),
        severity: Severity::Info,
        evidence: vec![ev(
            "Apps not opened recently",
            format!("{count} app{} · {}", plural(count), gb(bytes)),
            Some(format!("not opened for {}+ days and over {:.0} GB together", u.finding_days, u.finding_min_gb)),
            None,
            "Windows launch history",
        )],
        impact: "Space you could get back. Nothing is removed unless you choose to.".into(),
        signals: vec![Signal::new("apps.unused", u.w_history, SignalState::Fired)],
        persistence: 1.0,
        user_impact: u.user_impact,
        fix: None,
    };
    UNUSED.found(vec![draft], cfg)
}

fn plural(n: u32) -> &'static str {
    if n == 1 {
        ""
    } else {
        "s"
    }
}

#[cfg(test)]
mod tests {
    use fp_model::{AppKind, AppSize, InstalledApp, LastUsed, SizeSource, SourceNote, UninstallSupport};

    use super::*;

    const NOW: f64 = 1_765_000_000.0;

    fn app(gb_size: f64, days_ago: f64) -> InstalledApp {
        InstalledApp {
            id: format!("d|m|64|{gb_size}"),
            kind: AppKind::Desktop,
            name: "Game".into(),
            publisher: None,
            version: None,
            install_date: None,
            size: Some(AppSize { bytes: bytes_from_gb(gb_size), source: SizeSource::Reported }),
            last_used: Some(LastUsed { unix_s: NOW - days_ago * 86_400.0, source: LastUsedSource::LaunchHistory, launches: None }),
            icon: None,
            protection: None,
            origin: None,
            uninstall: UninstallSupport::Supported { admin: true },
        }
    }

    fn inv(apps: Vec<InstalledApp>, history: bool) -> Availability<AppInventory> {
        let note = SourceNote { source: LastUsedSource::LaunchHistory, available: history, note: String::new() };
        Availability::Value(AppInventory {
            apps,
            sources: vec![note],
            notes: Vec::new(),
            day_choices: vec![90],
            default_days: 90,
            scanned_unix_ms: NOW * 1000.0,
        })
    }

    fn run(a: &Availability<AppInventory>) -> RuleOutput {
        unused_apps(a, &CleanupConfig::embedded(), &EngineConfig::embedded(), NOW)
    }

    #[test]
    fn informs_when_old_apps_take_a_lot_of_space() {
        let out = run(&inv(vec![app(4.0, 200.0), app(2.0, 120.0), app(30.0, 10.0)], true));
        assert_eq!(out.findings.len(), 1);
        let f = &out.findings[0];
        assert_eq!(f.severity, Severity::Info);
        assert!(f.title.starts_with("2 apps"), "{}", f.title);
        assert!(f.recommended.is_empty(), "nothing is removed from Diagnostics");
    }

    #[test]
    fn stays_quiet_below_the_threshold_or_without_history() {
        assert!(run(&inv(vec![app(1.0, 200.0)], true)).findings.is_empty());
        let out = run(&inv(vec![app(40.0, 200.0)], false));
        assert!(out.findings.is_empty());
        assert!(matches!(out.check.status, fp_model::CheckStatus::Unavailable { .. }));
        let out = run(&Availability::not_supported("Windows only"));
        assert!(matches!(out.check.status, fp_model::CheckStatus::Unavailable { .. }));
    }
}
