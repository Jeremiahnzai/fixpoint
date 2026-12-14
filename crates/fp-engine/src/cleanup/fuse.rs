//! An honest "last used": the newest time any source actually recorded, labelled with that
//! source. When no source knows, it stays unknown; file access times are never used.

use std::collections::HashMap;

use fp_model::uninstall::path_within;
use fp_model::{AppInventory, Availability, InstalledApp, LastUsed, LastUsedSource, LocalDate, SourceNote};
use fp_platform::{LaunchRecord, LaunchTarget, RawApp, RawInventory};

use super::{protection, CleanupConfig};

const DAY_S: f64 = 86_400.0;
/// Apps from the PC's maker installed this close to Windows itself count as pre-installed.
const PREINSTALL_WINDOW_DAYS: f64 = 45.0;
/// Prefetch file names keep only the first 29 characters of a program's name.
const PREFETCH_NAME_LEN: usize = 29;

/// What FixPoint's own screen time knows: the last day each program (lowercase file name)
/// was in front.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ScreenTimeSeen {
    pub enabled: bool,
    pub last_day: HashMap<String, LocalDate>,
}

/// Installed apps with protection, "last used" and origin, largest first.
pub fn build_inventory(raw: RawInventory, screen: &ScreenTimeSeen, cfg: &CleanupConfig, now_unix_ms: f64) -> AppInventory {
    let now_s = now_unix_ms / 1000.0;
    let launches = raw.launches.value().map(Vec::as_slice).unwrap_or(&[]);
    let prefetch = raw.prefetch.value().map(Vec::as_slice).unwrap_or(&[]);
    let maker = raw.maker.as_deref().and_then(brand);
    let os_installed = raw.os_installed_unix_s;
    let mut apps: Vec<InstalledApp> = raw
        .apps
        .into_iter()
        .map(|a| {
            let last_used = last_used(&a, launches, prefetch, screen, now_s);
            let protection = protection(cfg, &a.name, a.publisher.as_deref(), a.family.as_deref());
            let origin = maker.and_then(|m| origin(&a, m, os_installed));
            InstalledApp {
                id: a.id.encode(),
                kind: a.id.kind(),
                name: a.name,
                publisher: a.publisher,
                version: a.version,
                install_date: a.install_date,
                size: a.size,
                last_used,
                icon: a.icon,
                protection,
                origin,
                uninstall: a.uninstall,
            }
        })
        .collect();
    apps.sort_by(|a, b| {
        let (sa, sb) = (a.size.as_ref().map(|s| s.bytes), b.size.as_ref().map(|s| s.bytes));
        sb.partial_cmp(&sa)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    let sources = vec![screen_note(screen), launch_note(&raw.launches), prefetch_note(&raw.prefetch)];
    AppInventory {
        apps,
        sources,
        notes: raw.notes,
        day_choices: cfg.unused.choices.clone(),
        default_days: cfg.unused.default_days,
        scanned_unix_ms: now_unix_ms,
    }
}

/// Apps known to be unused for at least `days`: not protected, with a recorded last use that
/// old. Apps nobody has a record for are not counted. Returns (count, bytes).
pub fn unused_apps(inv: &AppInventory, days: u32, now_unix_s: f64) -> (u32, f64) {
    let cutoff = now_unix_s - f64::from(days) * DAY_S;
    inv.apps
        .iter()
        .filter(|a| a.protection.is_none() && a.last_used.as_ref().is_some_and(|u| u.unix_s <= cutoff))
        .fold((0, 0.0), |(n, bytes), a| (n + 1, bytes + a.size.as_ref().map_or(0.0, |s| s.bytes)))
}

fn newer(best: &mut Option<LastUsed>, candidate: LastUsed) {
    if best.as_ref().is_none_or(|b| candidate.unix_s > b.unix_s) {
        *best = Some(candidate);
    }
}

fn last_used(a: &RawApp, launches: &[LaunchRecord], prefetch: &[(String, f64)], screen: &ScreenTimeSeen, now_s: f64) -> Option<LastUsed> {
    let mut best = None;
    let matched: Vec<&LaunchRecord> = launches.iter().filter(|r| launch_matches(a, &r.target)).collect();
    if let Some(latest) = matched.iter().map(|r| r.last_unix_s).reduce(f64::max) {
        let launches = matched.iter().filter_map(|r| r.count).reduce(u32::saturating_add);
        newer(&mut best, LastUsed { unix_s: latest, source: LastUsedSource::LaunchHistory, launches });
    }
    for day in a.exes.iter().filter_map(|e| screen.last_day.get(e)) {
        // Day precision: midday of the day it was seen, never later than now.
        let unix_s = (day.to_days() as f64 * DAY_S + DAY_S / 2.0).min(now_s);
        newer(&mut best, LastUsed { unix_s, source: LastUsedSource::ScreenTime, launches: None });
    }
    for (_, t) in prefetch.iter().filter(|(pf, _)| a.exes.iter().any(|e| prefetch_matches(e, pf))) {
        newer(&mut best, LastUsed { unix_s: *t, source: LastUsedSource::Prefetch, launches: None });
    }
    best.filter(|b| b.unix_s > 0.0 && b.unix_s.is_finite())
}

fn launch_matches(a: &RawApp, target: &LaunchTarget) -> bool {
    match target {
        LaunchTarget::Path(p) => a.dirs.iter().any(|d| path_within(p, d)),
        LaunchTarget::AppId(id) => a.family.as_deref().is_some_and(|f| id.split('!').next() == Some(f)),
        LaunchTarget::Shortcut(s) => {
            let s = plain_name(s).to_lowercase();
            s.len() >= 3 && s == plain_name(&a.name).to_lowercase()
        }
    }
}

fn prefetch_matches(exe: &str, prefetch: &str) -> bool {
    exe == prefetch || (prefetch.len() >= PREFETCH_NAME_LEN && exe.starts_with(prefetch))
}

/// A name without its version, architecture or bracketed notes, so the Start-menu shortcut
/// "Zoom Workplace" matches the app "Zoom Workplace (64-bit)". Keeps the letters' case.
pub(super) fn plain_name(name: &str) -> String {
    let mut out = String::new();
    let mut depth = 0u32;
    for c in name.chars() {
        match c {
            '(' | '[' => depth += 1,
            ')' | ']' => depth = depth.saturating_sub(1),
            _ if depth == 0 => out.push(c),
            _ => {}
        }
    }
    let noise = |w: &&str| {
        let w = w.to_lowercase();
        let digit_start = w.chars().next().is_some_and(|c| c.is_ascii_digit())
            || (w.starts_with('v') && w[1..].chars().next().is_some_and(|c| c.is_ascii_digit()));
        digit_start || matches!(w.as_str(), "-" | "x64" | "x86" | "64-bit" | "32-bit" | "arm64")
    };
    out.split_whitespace().filter(|w| !noise(w)).collect::<Vec<_>>().join(" ")
}

/// A PC maker as firmware and publishers spell it: (key, display name, spellings).
type Brand = (&'static str, &'static str, &'static [&'static str]);

static BRANDS: [Brand; 12] = [
    ("hp", "HP", &["hp", "hewlett-packard", "hewlett packard"]),
    ("dell", "Dell", &["dell"]),
    ("lenovo", "Lenovo", &["lenovo"]),
    ("asus", "ASUS", &["asus", "asustek"]),
    ("acer", "Acer", &["acer"]),
    ("msi", "MSI", &["msi", "micro-star"]),
    ("samsung", "Samsung", &["samsung"]),
    ("dynabook", "Dynabook", &["dynabook", "toshiba"]),
    ("huawei", "Huawei", &["huawei"]),
    ("razer", "Razer", &["razer"]),
    ("gigabyte", "Gigabyte", &["gigabyte"]),
    ("fujitsu", "Fujitsu", &["fujitsu"]),
];

/// The maker a firmware or publisher string starts with. Microsoft is left out on purpose:
/// on a Surface it would mark half of Windows as "from your PC's maker".
pub(super) fn brand(text: &str) -> Option<&'static Brand> {
    let t = text.trim().to_lowercase();
    BRANDS.iter().find(|(_, _, spellings)| {
        spellings.iter().any(|s| t.starts_with(s) && t[s.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric()))
    })
}

/// "Pre-installed by HP" only when the app is from the PC's maker and was installed close to
/// when Windows was; otherwise "Made by HP, your PC's maker". Nothing for other publishers.
fn origin(a: &RawApp, maker: &Brand, os_installed: Option<f64>) -> Option<String> {
    let publisher = brand(a.publisher.as_deref()?)?;
    if publisher.0 != maker.0 {
        return None;
    }
    let installed = a.install_date.as_deref().and_then(date_unix_s);
    let near = matches!((installed, os_installed), (Some(i), Some(o)) if (i - o).abs() <= PREINSTALL_WINDOW_DAYS * DAY_S);
    Some(if near { format!("Pre-installed by {}", maker.1) } else { format!("Made by {}, your PC's maker", maker.1) })
}

/// `YYYY-MM-DD` → seconds since 1970 (midnight UTC).
pub(super) fn date_unix_s(date: &str) -> Option<f64> {
    let mut parts = date.splitn(3, '-').map(str::parse::<u32>);
    let (y, m, d) = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    if !(1980..=2200).contains(&y) || !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(LocalDate::new(y as i32, m, d).to_days() as f64 * DAY_S)
}

fn screen_note(screen: &ScreenTimeSeen) -> SourceNote {
    let (available, note) = match (screen.enabled, screen.last_day.is_empty()) {
        (true, _) => (true, "FixPoint's screen time: the last day each app was in front, since you turned it on."),
        (false, false) => (true, "Screen time is off now; FixPoint uses the days it already recorded."),
        (false, true) => (false, "Screen time is off. Turn it on in Apps & Screen Time and FixPoint can tell more apps apart."),
    };
    SourceNote { source: LastUsedSource::ScreenTime, available, note: note.into() }
}

fn launch_note<T>(a: &Availability<T>) -> SourceNote {
    let (available, note) = match a {
        Availability::Value(_) => {
            (true, "Windows records programs opened from Start, the taskbar or the desktop. Programs started another way aren't counted.".into())
        }
        Availability::NotSupported { reason } => (false, reason.clone()),
        Availability::PermissionRequired => (false, "Windows didn't let FixPoint read its launch history.".into()),
        Availability::Error(e) => (false, format!("Windows' launch history couldn't be read: {e}")),
    };
    SourceNote { source: LastUsedSource::LaunchHistory, available, note }
}

fn prefetch_note<T>(a: &Availability<T>) -> SourceNote {
    let (available, note) = match a {
        Availability::Value(_) => (true, "FixPoint is running as administrator, so it also read Windows' Prefetch records.".into()),
        Availability::NotSupported { reason } => (false, reason.clone()),
        Availability::PermissionRequired => {
            (false, "Prefetch needs administrator rights. FixPoint doesn't ask for them just for this.".into())
        }
        Availability::Error(e) => (false, format!("Prefetch couldn't be read: {e}")),
    };
    SourceNote { source: LastUsedSource::Prefetch, available, note }
}

#[cfg(test)]
#[path = "fuse_tests.rs"]
mod tests;
