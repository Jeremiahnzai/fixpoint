use std::collections::VecDeque;

use fp_model::{AccessPoint, SignalTrend, WifiBand, WifiProblem, WifiScan, WifiSecurity, WifiSignal};

use super::*;

fn ap(bssid: &str, ssid: &str, dbm: f64) -> AccessPoint {
    AccessPoint {
        bssid: Some(bssid.to_string()),
        ssid: ssid.to_string(),
        hidden: ssid.is_empty(),
        signal: WifiSignal::from_dbm(dbm),
        frequency_mhz: Some(5180),
        band: Some(WifiBand::Ghz5),
        channel: Some(36),
        width_mhz: Some(80),
        security: WifiSecurity::Wpa2Personal,
        standard: None,
        connected: false,
    }
}

fn scan(aps: Vec<AccessPoint>) -> WifiScan {
    WifiScan { adapter: "Wi-Fi".into(), access_points: aps, names_hidden: false, note: None }
}

fn find<'a>(view: &'a WifiView, key: &str) -> Option<&'a TrackedAp> {
    view.networks.iter().flat_map(|n| &n.aps).find(|a| a.key == key)
}

#[test]
fn angle_is_stable_and_in_range() {
    let a = angle_for("8c:44:4f:00:16:35");
    assert_eq!(a, angle_for("8c:44:4f:00:16:35"));
    assert!((0.0..360.0).contains(&a));
    assert_ne!(a, angle_for("8c:44:4f:00:16:36"));
}

#[test]
fn key_falls_back_when_bssid_is_hidden() {
    let mut a = ap("x", "Home", -50.0);
    a.bssid = None;
    assert_eq!(key_of(&a), "Home|Some(Ghz5)|36");
}

#[test]
fn first_scan_is_not_new_but_later_arrivals_are_for_ten_seconds() {
    let mut t = WifiTracker::new();
    t.record(scan(vec![ap("aa", "One", -50.0)]), 0.0);
    assert!(!find(&t.view(0.0), "aa").unwrap().is_new);

    t.record(scan(vec![ap("aa", "One", -50.0), ap("bb", "Two", -60.0)]), 30_000.0);
    assert!(find(&t.view(30_000.0), "bb").unwrap().is_new);
    assert!(!find(&t.view(30_000.0), "aa").unwrap().is_new);
    assert!(!find(&t.view(40_001.0), "bb").unwrap().is_new);
}

#[test]
fn gone_after_two_missed_scans_and_forgotten_after_five_minutes() {
    let mut t = WifiTracker::new();
    t.record(scan(vec![ap("aa", "One", -50.0), ap("bb", "Two", -60.0)]), 0.0);
    t.record(scan(vec![ap("aa", "One", -50.0)]), 30_000.0);
    assert!(!find(&t.view(30_000.0), "bb").unwrap().gone);
    t.record(scan(vec![ap("aa", "One", -50.0)]), 60_000.0);
    let v = t.view(60_000.0);
    let bb = find(&v, "bb").unwrap();
    assert!(bb.gone);
    assert_eq!(bb.last_seen_ms, 0.0);

    t.record(scan(vec![ap("aa", "One", -50.0)]), 300_000.0);
    assert!(find(&t.view(300_000.0), "bb").is_some());
    t.record(scan(vec![ap("aa", "One", -50.0)]), 300_001.0);
    assert!(find(&t.view(300_001.0), "bb").is_none());
}

#[test]
fn a_gone_access_point_that_returns_is_live_again() {
    let mut t = WifiTracker::new();
    t.record(scan(vec![ap("aa", "One", -50.0)]), 0.0);
    t.record(scan(vec![]), 30_000.0);
    t.record(scan(vec![]), 60_000.0);
    assert!(find(&t.view(60_000.0), "aa").unwrap().gone);
    t.record(scan(vec![ap("aa", "One", -52.0)]), 90_000.0);
    let v = t.view(90_000.0);
    let a = find(&v, "aa").unwrap();
    assert!(!a.gone);
    assert_eq!(a.history, vec![Some(-50.0), None, None, Some(-52.0)]);
}

#[test]
fn unseen_access_points_are_no_longer_connected() {
    let mut t = WifiTracker::new();
    let mut mine = ap("aa", "One", -50.0);
    mine.connected = true;
    t.record(scan(vec![mine]), 0.0);
    assert!(find(&t.view(0.0), "aa").unwrap().ap.connected);
    t.record(scan(vec![]), 30_000.0);
    assert!(!find(&t.view(30_000.0), "aa").unwrap().ap.connected);
}

#[test]
fn history_is_capped() {
    let mut t = WifiTracker::new();
    for i in 0..30 {
        t.record(scan(vec![ap("aa", "One", -50.0 - f64::from(i))]), f64::from(i) * 30_000.0);
    }
    let v = t.view(900_000.0);
    let h = &find(&v, "aa").unwrap().history;
    assert_eq!(h.len(), HISTORY);
    assert_eq!(h.last(), Some(&Some(-79.0)));
}

#[test]
fn duplicate_bssid_in_one_scan_keeps_the_stronger_reading() {
    let mut t = WifiTracker::new();
    t.record(scan(vec![ap("aa", "One", -70.0), ap("aa", "One", -55.0), ap("aa", "One", -80.0)]), 0.0);
    let v = t.view(0.0);
    let a = find(&v, "aa").unwrap();
    assert_eq!(a.ap.signal.dbm, Some(-55.0));
    assert_eq!(a.history, vec![Some(-55.0)]);
}

#[test]
fn access_points_without_a_bssid_on_one_channel_stay_apart() {
    let mut t = WifiTracker::new();
    let mut a = ap("x", "", -70.0);
    let mut b = ap("x", "", -50.0);
    a.bssid = None;
    b.bssid = None;
    t.record(scan(vec![a, b]), 0.0);
    let v = t.view(0.0);
    assert_eq!(v.networks.len(), 2);
    assert_eq!(find(&v, "|Some(Ghz5)|36").unwrap().ap.signal.dbm, Some(-50.0));
    assert_eq!(find(&v, "|Some(Ghz5)|36#2").unwrap().ap.signal.dbm, Some(-70.0));
}

#[test]
fn trend_uses_a_dead_band() {
    let h = |v: &[f64]| v.iter().map(|x| Some(*x)).collect::<VecDeque<_>>();
    assert_eq!(trend(&h(&[-60.0, -60.0])), SignalTrend::Unknown);
    assert_eq!(trend(&h(&[-60.0, -61.0, -59.0, -60.0, -62.0, -60.0])), SignalTrend::Steady);
    assert_eq!(trend(&h(&[-60.0, -62.0, -66.0, -70.0, -74.0])), SignalTrend::Weakening);
    assert_eq!(trend(&h(&[-80.0, -76.0, -70.0, -65.0, -60.0])), SignalTrend::Improving);
    // Gaps (missed scans) are skipped, not read as a drop.
    let gaps: VecDeque<_> = [Some(-60.0), None, Some(-60.0), None, Some(-61.0)].into_iter().collect();
    assert_eq!(trend(&gaps), SignalTrend::Steady);
}

#[test]
fn access_points_sharing_a_name_are_grouped_but_hidden_ones_are_not() {
    let mut t = WifiTracker::new();
    t.record(
        scan(vec![
            ap("aa", "Home", -70.0),
            ap("bb", "Home", -50.0),
            ap("cc", "", -45.0),
            ap("dd", "", -80.0),
            ap("ee", "Cafe", -60.0),
        ]),
        0.0,
    );
    let v = t.view(0.0);
    assert_eq!(v.networks.len(), 4);
    // Strongest first; inside a group too.
    assert_eq!(v.networks[0].key, "ap:cc");
    assert!(v.networks[0].hidden);
    assert_eq!(v.networks[1].key, "ssid:Home");
    let home: Vec<_> = v.networks[1].aps.iter().map(|a| a.key.as_str()).collect();
    assert_eq!(home, ["bb", "aa"]);
    assert_eq!(v.networks[2].key, "ssid:Cafe");
    assert_eq!(v.networks[3].key, "ap:dd");
}

#[test]
fn gone_access_points_sort_after_live_ones() {
    let mut t = WifiTracker::new();
    t.record(scan(vec![ap("aa", "Strong", -40.0), ap("bb", "Weak", -85.0)]), 0.0);
    t.record(scan(vec![ap("bb", "Weak", -85.0)]), 30_000.0);
    t.record(scan(vec![ap("bb", "Weak", -85.0)]), 60_000.0);
    let v = t.view(60_000.0);
    assert_eq!(v.networks[0].key, "ssid:Weak");
    assert_eq!(v.networks[1].key, "ssid:Strong");
    assert!(v.networks[1].aps[0].gone);
}

#[test]
fn scans_are_throttled_to_fifteen_seconds() {
    let mut t = WifiTracker::new();
    assert!(t.may_scan(0.0));
    t.record(scan(vec![]), 100_000.0);
    assert!(!t.may_scan(100_000.0));
    assert!(!t.may_scan(114_999.0));
    assert!(t.may_scan(115_000.0));
    // A clock that went backwards never blocks scanning forever.
    assert!(t.may_scan(50_000.0));
    assert_eq!(t.view(100_000.0).next_scan_ms, Some(115_000.0));
}

#[test]
fn a_problem_drops_old_results() {
    let mut t = WifiTracker::new();
    t.record(scan(vec![ap("aa", "One", -50.0)]), 0.0);
    t.record_problem(WifiProblem::LocationRequired { settings: true });
    let v = t.view(0.0);
    assert!(v.networks.is_empty());
    assert!(matches!(v.problem, Some(WifiProblem::LocationRequired { settings: true })));
    t.record(scan(vec![ap("aa", "One", -50.0)]), 30_000.0);
    assert!(t.view(30_000.0).problem.is_none());
}
