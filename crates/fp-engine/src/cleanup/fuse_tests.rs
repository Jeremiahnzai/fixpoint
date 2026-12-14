use std::collections::HashMap;

use fp_model::{AppSize, Availability, LastUsedSource, LocalDate, SizeSource, UninstallSupport};
use fp_platform::{AppId, LaunchRecord, LaunchTarget, RawApp, RawInventory};

use super::*;

const NOW_S: f64 = 1_765_000_000.0; // December 2025
const DAY: f64 = 86_400.0;

fn app(key: &str, name: &str, gb: f64) -> RawApp {
    RawApp {
        id: AppId::Desktop { machine: true, wow64: false, key: key.into() },
        name: name.into(),
        publisher: None,
        version: None,
        install_date: None,
        size: Some(AppSize { bytes: gb * 1e9, source: SizeSource::Reported }),
        icon: None,
        uninstall: UninstallSupport::Supported { admin: true },
        install_location: None,
        dirs: Vec::new(),
        exes: Vec::new(),
        family: None,
    }
}

fn inventory(apps: Vec<RawApp>, launches: Vec<LaunchRecord>) -> RawInventory {
    RawInventory {
        apps,
        launches: Availability::Value(launches),
        prefetch: Availability::PermissionRequired,
        maker: Some("HP".into()),
        os_installed_unix_s: Some(NOW_S - 400.0 * DAY),
        notes: Vec::new(),
    }
}

fn build(raw: RawInventory, screen: &ScreenTimeSeen) -> fp_model::AppInventory {
    build_inventory(raw, screen, &CleanupConfig::embedded(), NOW_S * 1000.0)
}

fn launch(target: LaunchTarget, days_ago: f64, count: u32) -> LaunchRecord {
    LaunchRecord { target, last_unix_s: NOW_S - days_ago * DAY, count: Some(count) }
}

#[test]
fn newest_source_wins_and_is_named() {
    let mut editor = app("Editor", "Editor", 1.0);
    editor.dirs = vec![r"c:\program files\editor".into()];
    editor.exes = vec!["editor.exe".into()];
    let launches = vec![
        launch(LaunchTarget::Path(r"c:\program files\editor\editor.exe".into()), 150.0, 4),
        launch(LaunchTarget::Path(r"c:\program files\editor\bin\tool.exe".into()), 200.0, 2),
        launch(LaunchTarget::Path(r"c:\program files\editorx\editor.exe".into()), 1.0, 9),
    ];
    let inv = build(inventory(vec![editor.clone()], launches.clone()), &ScreenTimeSeen::default());
    let used = inv.apps[0].last_used.clone().unwrap();
    assert_eq!(used.source, LastUsedSource::LaunchHistory);
    assert!((used.unix_s - (NOW_S - 150.0 * DAY)).abs() < 1.0, "a sibling folder doesn't count");
    assert_eq!(used.launches, Some(6));

    let ten_days_ago = LocalDate::from_days(((NOW_S - 10.0 * DAY) / DAY) as i64);
    let screen = ScreenTimeSeen { enabled: true, last_day: HashMap::from([("editor.exe".to_owned(), ten_days_ago)]) };
    let inv = build(inventory(vec![editor], launches), &screen);
    let used = inv.apps[0].last_used.clone().unwrap();
    assert_eq!(used.source, LastUsedSource::ScreenTime);
    assert_eq!(used.launches, None);
}

#[test]
fn unknown_stays_unknown() {
    let inv = build(inventory(vec![app("Quiet", "Quiet app", 2.0)], Vec::new()), &ScreenTimeSeen::default());
    assert_eq!(inv.apps[0].last_used, None);
    assert_eq!(unused_apps(&inv, 90, NOW_S), (0, 0.0), "no record is not the same as unused");
}

#[test]
fn store_apps_match_by_family_and_shortcuts_by_plain_name() {
    let mut store = app("x", "Photo Studio", 0.5);
    store.id = AppId::Store { full_name: "Contoso.PhotoStudio_1.0.0.0_x64__abc".into() };
    store.family = Some("contoso.photostudio_abc".into());
    let zoom = app("Zoom", "Zoom Workplace (64-bit)", 0.3);
    let launches = vec![
        launch(LaunchTarget::AppId("contoso.photostudio_abc!app".into()), 100.0, 3),
        launch(LaunchTarget::Shortcut("zoom workplace".into()), 5.0, 12),
    ];
    let inv = build(inventory(vec![store, zoom], launches), &ScreenTimeSeen::default());
    assert!(inv.apps.iter().all(|a| a.last_used.as_ref().is_some_and(|u| u.source == LastUsedSource::LaunchHistory)));
}

#[test]
fn unused_counts_only_known_old_unprotected_apps_sorted_by_size() {
    let mut old = app("Old", "Old game", 3.0);
    old.dirs = vec![r"c:\games\old".into()];
    let mut runtime = app("VC", "Microsoft Visual C++ 2015-2022 Redistributable (x64)", 0.1);
    runtime.dirs = vec![r"c:\program files\vc".into()];
    let mut recent = app("New", "New tool", 5.0);
    recent.dirs = vec![r"c:\tools\new".into()];
    let launches = vec![
        launch(LaunchTarget::Path(r"c:\games\old\game.exe".into()), 200.0, 1),
        launch(LaunchTarget::Path(r"c:\program files\vc\x.exe".into()), 400.0, 1),
        launch(LaunchTarget::Path(r"c:\tools\new\new.exe".into()), 3.0, 1),
    ];
    let inv = build(inventory(vec![old, runtime, recent], launches), &ScreenTimeSeen::default());
    assert_eq!(inv.apps[0].name, "New tool", "largest first");
    assert!(inv.apps[2].protection.is_some());
    assert_eq!(unused_apps(&inv, 90, NOW_S), (1, 3e9));
    assert_eq!(unused_apps(&inv, 365, NOW_S), (0, 0.0));
}

#[test]
fn origin_is_neutral_and_needs_matching_maker() {
    let os = NOW_S - 400.0 * DAY;
    let day = |t: f64| {
        let d = LocalDate::from_days((t / DAY) as i64);
        format!("{:04}-{:02}-{:02}", d.year, d.month, d.day)
    };
    let mut pre = app("A", "HP Documentation", 0.1);
    pre.publisher = Some("HP Inc.".into());
    pre.install_date = Some(day(os + 3.0 * DAY));
    let mut later = pre.clone();
    later.id = AppId::Desktop { machine: true, wow64: false, key: "B".into() };
    later.install_date = Some(day(os + 200.0 * DAY));
    let mut other = app("C", "Other", 0.1);
    other.publisher = Some("Contoso".into());
    let inv = build(inventory(vec![pre, later, other], Vec::new()), &ScreenTimeSeen::default());
    let origins: Vec<_> = inv.apps.iter().map(|a| a.origin.clone()).collect();
    assert!(origins.contains(&Some("Pre-installed by HP".into())));
    assert!(origins.contains(&Some("Made by HP, your PC's maker".into())));
    assert!(origins.contains(&None));
}

#[test]
fn names_dates_and_makers_parse_carefully() {
    assert_eq!(plain_name("Zoom Workplace (64-bit)"), "Zoom Workplace");
    assert_eq!(plain_name("Python 3.12.1 X64"), "Python");
    assert_eq!(plain_name("Tool V2.1 [beta]"), "Tool");
    assert_eq!(date_unix_s("1970-01-02"), None, "before 1980 is not a real install date");
    assert_eq!(date_unix_s("2024-02-30x"), None);
    assert_eq!(date_unix_s("2000-01-01"), Some(946_684_800.0));
    assert_eq!(brand("Hewlett-Packard").map(|b| b.0), Some("hp"));
    assert_eq!(brand("ASUSTeK COMPUTER INC.").map(|b| b.0), Some("asus"));
    assert_eq!(brand("HPE Software"), None, "a longer word isn't the maker");
    assert_eq!(brand("Microsoft Corporation"), None);
}

#[test]
fn sources_say_what_was_readable() {
    let inv = build(inventory(Vec::new(), Vec::new()), &ScreenTimeSeen::default());
    let by = |s: LastUsedSource| inv.sources.iter().find(|n| n.source == s).unwrap().available;
    assert!(by(LastUsedSource::LaunchHistory));
    assert!(!by(LastUsedSource::Prefetch));
    assert!(!by(LastUsedSource::ScreenTime));
}
