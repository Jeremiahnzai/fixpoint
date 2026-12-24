use fp_model::{AccessPoint, SignalTrend, WifiSecurity, WifiSignal};

use super::*;

fn ap(bssid: &str, ssid: &str, dbm: f64, band: WifiBand, channel: u32, width: u32) -> TrackedAp {
    TrackedAp {
        key: bssid.to_string(),
        ap: AccessPoint {
            bssid: Some(bssid.to_string()),
            ssid: ssid.to_string(),
            hidden: ssid.is_empty(),
            signal: WifiSignal::from_dbm(dbm),
            frequency_mhz: Some(center_mhz(band, channel)),
            band: Some(band),
            channel: Some(channel),
            width_mhz: Some(width),
            security: WifiSecurity::Wpa2Personal,
            standard: None,
            connected: false,
        },
        angle: 0.0,
        first_seen_ms: 0.0,
        last_seen_ms: 0.0,
        is_new: false,
        gone: false,
        trend: SignalTrend::Unknown,
        history: Vec::new(),
    }
}

fn mine(mut t: TrackedAp) -> TrackedAp {
    t.ap.connected = true;
    t
}

/// Access points that share a name form one network, as the tracker groups them.
fn nets(aps: Vec<TrackedAp>) -> Vec<WifiNetwork> {
    let mut out: Vec<WifiNetwork> = Vec::new();
    for t in aps {
        let key = format!("ssid:{}", t.ap.ssid);
        match out.iter_mut().find(|n| n.key == key) {
            Some(n) => n.aps.push(t),
            None => out.push(WifiNetwork { key, ssid: t.ap.ssid.clone(), hidden: false, aps: vec![t] }),
        }
    }
    out
}

fn load_of(s: &ChannelSurvey, band: WifiBand, channel: u32) -> ChannelLoad {
    *s.bands.iter().find(|b| b.band == band).unwrap().channels.iter().find(|c| c.channel == channel).unwrap()
}

fn channels(s: &ChannelSurvey, band: WifiBand) -> Vec<u32> {
    s.bands.iter().find(|b| b.band == band).unwrap().channels.iter().map(|c| c.channel).collect()
}

const G24: WifiBand = WifiBand::Ghz24;
const G5: WifiBand = WifiBand::Ghz5;
const G6: WifiBand = WifiBand::Ghz6;

#[test]
fn weight_fades_from_excellent_to_nothing() {
    assert_eq!(weight(-40.0), 1.0);
    assert_eq!(weight(-55.0), 1.0);
    assert!((weight(-72.5) - 0.5).abs() < 1e-9);
    assert_eq!(weight(-90.0), 0.0);
    assert_eq!(weight(-97.0), 0.0);
}

#[test]
fn scores_bucket_into_clear_busy_and_crowded() {
    assert_eq!(congestion(0.0), Congestion::Clear);
    assert_eq!(congestion(0.99), Congestion::Clear);
    assert_eq!(congestion(1.0), Congestion::Busy);
    assert_eq!(congestion(2.49), Congestion::Busy);
    assert_eq!(congestion(2.5), Congestion::Crowded);
}

#[test]
fn spans_follow_the_channel_width_and_fixed_blocks() {
    let s = |first, last, low_mhz, high_mhz| ChannelSpan { first, last, low_mhz, high_mhz };
    assert_eq!(span(G24, 6, Some(20)), s(6, 6, 2427, 2447));
    assert_eq!(span(G24, 1, Some(40)), s(1, 5, 2402, 2442));
    assert_eq!(span(G24, 11, Some(40)), s(7, 11, 2432, 2472));
    assert_eq!(span(G24, 14, Some(20)), s(14, 14, 2474, 2494));
    assert_eq!(span(G5, 36, None), s(36, 36, 5170, 5190));
    assert_eq!(span(G5, 44, Some(80)), s(36, 48, 5170, 5250));
    assert_eq!(span(G5, 157, Some(80)), s(149, 161, 5735, 5815));
    assert_eq!(span(G5, 104, Some(160)), s(100, 128, 5490, 5650));
    assert_eq!(span(G6, 37, Some(160)), s(33, 61, 6105, 6265));
    assert_eq!(span(G6, 2, Some(20)), s(2, 2, 5925, 5945));
}

#[test]
fn on_2_4_ghz_channels_up_to_four_apart_overlap_less_with_distance() {
    let s = survey(&nets(vec![ap("00:01:01:01:01:01", "A", -50.0, G24, 6, 20)]));
    assert_eq!(load_of(&s, G24, 6).score, 1.0);
    assert_eq!(load_of(&s, G24, 6).networks, 1);
    assert_eq!(load_of(&s, G24, 6).congestion, Congestion::Busy);
    assert_eq!(load_of(&s, G24, 5).score, 0.8);
    assert_eq!(load_of(&s, G24, 2).score, 0.2);
    assert_eq!(load_of(&s, G24, 10).score, 0.2);
    assert_eq!(load_of(&s, G24, 1).score, 0.0);
    assert_eq!(load_of(&s, G24, 1).networks, 0);
    assert_eq!(load_of(&s, G24, 11).score, 0.0);
}

#[test]
fn on_5_ghz_a_wide_network_counts_fully_on_its_primary_and_half_on_the_rest() {
    let s = survey(&nets(vec![ap("00:01:01:01:01:01", "A", -50.0, G5, 36, 80)]));
    assert_eq!(load_of(&s, G5, 36).score, 1.0);
    assert_eq!(load_of(&s, G5, 40).score, 0.5);
    assert_eq!(load_of(&s, G5, 48).score, 0.5);
    assert_eq!(load_of(&s, G5, 48).congestion, Congestion::Clear);
    assert_eq!(load_of(&s, G5, 52).score, 0.0);
    assert_eq!(s.placed[0].span, span(G5, 36, Some(80)));
}

#[test]
fn every_band_lists_all_its_channels_and_any_others_heard() {
    let s = survey(&[]);
    assert_eq!(channels(&s, G24), (1..=13).collect::<Vec<_>>());
    assert_eq!(channels(&s, G5).len(), 25);
    assert_eq!(channels(&s, G6).len(), 59);
    assert!(s.own.is_none());

    let s = survey(&nets(vec![
        ap("00:01:01:01:01:01", "A", -60.0, G24, 14, 20),
        ap("00:02:02:02:02:02", "B", -60.0, G5, 173, 20),
        ap("00:03:03:03:03:03", "C", -60.0, G6, 2, 20),
    ]));
    assert_eq!(channels(&s, G24).last(), Some(&14));
    assert_eq!(channels(&s, G5).last(), Some(&173));
    assert_eq!(channels(&s, G6).first(), Some(&2), "channel 2 (5935 MHz) sits below channel 1");
}

#[test]
fn gone_and_unplaced_access_points_are_left_out() {
    let mut gone = ap("00:01:01:01:01:01", "A", -50.0, G24, 6, 20);
    gone.gone = true;
    let mut unknown = ap("00:02:02:02:02:02", "B", -50.0, G24, 6, 20);
    unknown.ap.channel = None;
    let s = survey(&nets(vec![gone, unknown, ap("00:03:03:03:03:03", "C", -90.0, G24, 1, 20)]));
    assert_eq!(s.placed.len(), 1);
    assert_eq!(load_of(&s, G24, 6).score, 0.0);
    assert_eq!(load_of(&s, G24, 1).networks, 0, "a network at −90 dBm adds nothing");
}

#[test]
fn a_network_with_two_access_points_counts_once() {
    let s = survey(&nets(vec![
        ap("00:01:01:01:01:01", "Mesh", -50.0, G24, 6, 20),
        ap("00:02:02:02:02:02", "Mesh", -60.0, G24, 6, 20),
    ]));
    assert_eq!(load_of(&s, G24, 6).networks, 1);
    assert_eq!(load_of(&s, G24, 6).score, 1.86);
}

#[test]
fn this_pcs_router_doesnt_count_against_its_own_channel() {
    let s = survey(&nets(vec![
        mine(ap("8c:44:4f:a1:16:35", "Home", -50.0, G24, 6, 20)),
        ap("8e:44:4f:a1:16:36", "Home Guest", -50.0, G24, 6, 20),
        ap("00:11:22:33:44:55", "Next door", -50.0, G24, 6, 20),
    ]));
    assert_eq!(load_of(&s, G24, 6).score, 1.0);
    assert_eq!(load_of(&s, G24, 6).networks, 1);
    let own: Vec<bool> = s.placed.iter().map(|p| p.own_router).collect();
    assert_eq!(own, vec![true, true, false]);
    let advice = s.own.unwrap();
    assert_eq!((advice.channel, advice.overlapping, advice.congestion), (6, 1, Congestion::Busy));
    let quieter: Vec<u32> = advice.quieter.iter().map(|q| q.first).collect();
    assert_eq!(quieter, vec![1, 11]);
}

#[test]
fn this_pcs_router_is_left_out_on_its_other_band_too_but_a_shared_name_is_not_enough() {
    let s = survey(&nets(vec![
        mine(ap("8c:44:4f:a1:16:35", "Home", -50.0, G5, 36, 80)),
        ap("8c:44:4f:a1:16:34", "Home", -45.0, G24, 6, 20),
        ap("02:9a:41:7c:2e:01", "Home", -55.0, G24, 1, 20),
    ]));
    assert_eq!(load_of(&s, G24, 6).score, 0.0);
    assert_eq!(load_of(&s, G24, 1).score, 1.0, "another router that happens to use the same name counts");
    let own: Vec<bool> = s.placed.iter().map(|p| p.own_router).collect();
    assert_eq!(own, vec![true, true, false]);
}

/// The example from the spec: "Your router uses channel 10, which overlaps with 5 nearby
/// networks. Channels 1 and 6 are quieter here."
#[test]
fn a_crowded_2_4_ghz_channel_gets_quieter_clean_channels_and_the_5_ghz_band() {
    let s = survey(&nets(vec![
        mine(ap("8c:44:4f:a1:16:35", "Home", -50.0, G24, 10, 20)),
        ap("8c:44:4f:a1:16:36", "Home", -60.0, G5, 36, 80),
        ap("00:01:01:01:01:01", "N1", -50.0, G24, 8, 20),
        ap("00:02:02:02:02:02", "N2", -55.0, G24, 9, 20),
        ap("00:03:03:03:03:03", "N3", -50.0, G24, 11, 20),
        ap("00:04:04:04:04:04", "N4", -60.0, G24, 11, 20),
        ap("00:05:05:05:05:05", "N5", -55.0, G24, 12, 20),
    ]));
    let advice = s.own.unwrap();
    assert_eq!(advice.band, G24);
    assert_eq!(advice.channel, 10);
    assert_eq!(advice.overlapping, 5);
    assert_eq!(advice.score, 3.49);
    assert_eq!(advice.congestion, Congestion::Crowded);
    let quieter: Vec<u32> = advice.quieter.iter().map(|q| q.first).collect();
    assert_eq!(quieter, vec![1, 6], "1 is clear, 6 is busy, 11 is as crowded as 10");
    assert_eq!(advice.other_band, Some(OtherBand { band: G5, ssid: "Home".into(), hidden: false }));
}

#[test]
fn the_other_band_is_suggested_only_when_heard_well_and_may_have_another_name() {
    let base = || {
        vec![
            mine(ap("8c:44:4f:a1:16:35", "Home", -50.0, G24, 6, 20)),
            ap("00:01:01:01:01:01", "N1", -50.0, G24, 6, 20),
            ap("00:02:02:02:02:02", "N2", -50.0, G24, 6, 20),
        ]
    };
    let mut weak = base();
    weak.push(ap("8c:44:4f:a1:16:36", "Home", -80.0, G5, 36, 80));
    assert_eq!(survey(&nets(weak)).own.unwrap().other_band, None);

    let mut renamed = base();
    renamed.push(ap("8e:44:4f:a1:16:37", "Home-5G", -62.0, G5, 44, 80));
    renamed.push(ap("02:aa:bb:cc:dd:01", "Stranger", -40.0, G5, 149, 80));
    let other = survey(&nets(renamed)).own.unwrap().other_band;
    assert_eq!(other, Some(OtherBand { band: G5, ssid: "Home-5G".into(), hidden: false }));
}

#[test]
fn a_clear_channel_needs_no_change() {
    let s = survey(&nets(vec![
        mine(ap("8c:44:4f:a1:16:35", "Home", -45.0, G5, 36, 80)),
        ap("00:01:01:01:01:01", "Far", -85.0, G5, 36, 80),
    ]));
    let advice = s.own.unwrap();
    assert_eq!(advice.congestion, Congestion::Clear);
    assert_eq!(advice.overlapping, 1);
    assert!(advice.quieter.is_empty());
    assert_eq!(advice.other_band, None);
}

#[test]
fn a_busy_channel_with_nothing_quieter_gets_no_suggestion() {
    let s = survey(&nets(vec![
        mine(ap("8c:44:4f:a1:16:35", "Home", -50.0, G24, 6, 20)),
        ap("00:01:01:01:01:01", "A", -50.0, G24, 1, 20),
        ap("00:02:02:02:02:02", "B", -50.0, G24, 6, 20),
        ap("00:03:03:03:03:03", "C", -50.0, G24, 11, 20),
    ]));
    let advice = s.own.unwrap();
    assert_eq!(advice.congestion, Congestion::Busy);
    assert!(advice.quieter.is_empty());
}

#[test]
fn on_5_ghz_suggestions_keep_the_width_and_avoid_radar_channels_unless_already_used() {
    let crowd = |channel: u32, others: [u32; 3]| {
        let mut aps = vec![mine(ap("8c:44:4f:a1:16:35", "Home", -50.0, G5, channel, 80))];
        for (i, c) in others.into_iter().enumerate() {
            aps.push(ap(&format!("00:0{i}:0{i}:0{i}:0{i}:0{i}"), &format!("N{i}"), -50.0, G5, c, 80));
        }
        aps
    };
    let mut aps = crowd(36, [36, 44, 40]);
    aps.push(ap("00:09:09:09:09:09", "Far side", -50.0, G5, 149, 80));
    let advice = survey(&nets(aps)).own.unwrap();
    assert_eq!(advice.span, span(G5, 36, Some(80)));
    assert_eq!(advice.congestion, Congestion::Crowded);
    assert_eq!(advice.quieter, vec![span(G5, 149, Some(80))], "52–64 and 100–144 are radar channels");

    let advice = survey(&nets(crowd(100, [100, 104, 108]))).own.unwrap();
    assert_eq!(advice.quieter, vec![span(G5, 36, Some(80)), span(G5, 52, Some(80))]);
}

#[test]
fn the_tracker_view_carries_the_survey() {
    use crate::wifi::WifiTracker;
    use fp_model::WifiScan;
    let mut a = ap("8c:44:4f:a1:16:35", "Home", -50.0, G24, 6, 20).ap;
    a.connected = true;
    let b = ap("00:01:01:01:01:01", "N1", -50.0, G24, 6, 20).ap;
    let mut t = WifiTracker::new();
    t.record(WifiScan { adapter: "Wi-Fi".into(), access_points: vec![a, b], names_hidden: false, note: None }, 0.0);
    let v = t.view(0.0);
    assert_eq!(v.channels.placed.len(), 2);
    assert_eq!(v.channels.own.as_ref().map(|o| o.channel), Some(6));
    assert_eq!(load_of(&v.channels, G24, 6).networks, 1);
}
