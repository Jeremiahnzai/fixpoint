//! Report rendering and redaction, in every format.

use super::*;
use fp_model::{
    ActionKind, Availability, Category, CategoryResult, CategoryStatus, CheckResult, CheckStatus, DeviceInfo, Evidence,
    Finding, Grade, NetworkAdapter, NetworkKind, ScanKind, Severity,
};

fn device() -> DeviceInfo {
    let mut d = DeviceInfo::all_error("not read");
    d.host_name = Availability::Value("DESKTOP-SAM42".into());
    d.model = Availability::Value("ThinkPad X1 <Gen 6>".into());
    d.network_adapters = Availability::Value(vec![NetworkAdapter {
        name: "Wi-Fi".into(),
        description: "Intel Wireless-AC 8265".into(),
        kind: NetworkKind::Wifi,
        connected: true,
        link_mbps: Some(866.0),
    }]);
    d
}

fn report() -> ScanReport {
    let finding = Finding {
        id: "storage.low-space:C".into(),
        category: Category::Storage,
        title: "Drive C: is almost full".into(),
        plain_summary: "Only 7.2 GB of 237 GB is free.".into(),
        technical_detail: r"Couldn't read C:\Users\sam\AppData\Local\Temp | 10.0.0.5".into(),
        severity: Severity::High,
        confidence: 0.95,
        priority: 0.8,
        evidence: vec![Evidence {
            signal: "Free space".into(),
            observed: "7.2 GB of 237 GB (3%)".into(),
            threshold: Some("under 5% and under 10 GB".into()),
            duration_s: None,
            source: "File system".into(),
        }],
        impact: "Updates can fail.".into(),
        recommended: Vec::new(),
        action_kind: ActionKind::Manual,
    };
    ScanReport {
        kind: ScanKind::Quick,
        started_unix_ms: 0.0,
        duration_ms: 11_200,
        sampled_s: 58,
        findings: vec![finding],
        checks: vec![CheckResult {
            id: "storage.free-space".into(),
            title: "Free space".into(),
            category: Category::Storage,
            status: CheckStatus::Found { finding_ids: vec!["storage.low-space:C".into()] },
        }],
        categories: vec![CategoryResult {
            category: Category::Storage,
            status: CategoryStatus::Graded { grade: Grade::Critical, reasons: vec!["Drive C: is almost full".into()] },
        }],
        overall: Some(Grade::Critical),
        overall_reasons: vec!["Drive C: is almost full (Storage)".into()],
        bottleneck: None,
        device: device(),
    }
}

fn input(report: &ScanReport) -> ReportInput<'_> {
    ReportInput {
        report,
        app_version: "0.1.0",
        generated_at: "12 Dec 2026, 14:32",
        secrets: Secrets { host_name: Some("DESKTOP-SAM42".into()), user_name: Some("sam".into()) },
        wifi: WifiInput::default(),
    }
}

const ALL: [ReportFormat; 3] = [ReportFormat::Html, ReportFormat::Markdown, ReportFormat::Text];

#[test]
fn redaction_is_on_by_default_in_every_format() {
    let r = report();
    for format in ALL {
        let out = render(&input(&r), format, Redaction::default());
        for secret in ["DESKTOP-SAM42", r"Users\sam", "10.0.0.5", "Intel Wireless-AC 8265"] {
            assert!(!out.contains(secret), "{format:?} leaks {secret}");
        }
        assert!(out.contains("Drive C: is almost full"), "{format:?}");
        assert!(out.contains("Free space"), "{format:?} has the evidence");
        assert!(out.contains("Nothing was uploaded"), "{format:?}");
    }
}

#[test]
fn turning_redaction_off_shows_the_values() {
    let r = report();
    let off = Redaction { names: false, serials: true, paths: false, network: false, nearby_wifi: false };
    let out = render(&input(&r), ReportFormat::Text, off);
    for value in ["DESKTOP-SAM42", r"C:\Users\sam\AppData\Local\Temp", "10.0.0.5", "Intel Wireless-AC 8265"] {
        assert!(out.contains(value), "missing {value}");
    }
    assert!(out.contains("Nothing was hidden."));
}

#[test]
fn html_is_escaped_and_self_contained() {
    let r = report();
    let out = render(&input(&r), ReportFormat::Html, Redaction::default());
    assert!(out.starts_with("<!doctype html>"));
    assert!(out.contains("ThinkPad X1 &lt;Gen 6&gt;"));
    assert!(!out.contains("<Gen 6>"));
    assert!(!out.contains("<script"), "no scripts");
    assert!(!out.contains("http"), "no external resources");
}

#[test]
fn markdown_tables_survive_pipes() {
    let r = report();
    let off = Redaction { names: false, serials: true, paths: false, network: false, nearby_wifi: false };
    let out = render(&input(&r), ReportFormat::Markdown, off);
    assert!(out.contains(r"Temp \| 10.0.0.5"), "pipe escaped");
    assert!(out.contains("| Signal | Observed | Threshold | Duration | Source |"));
    assert!(out.contains("# FixPoint report"));
}

#[test]
fn unavailable_values_show_a_dash_with_the_reason() {
    let r = report();
    let out = render(&input(&r), ReportFormat::Text, Redaction::default());
    assert!(out.contains("— (not read)"), "{out}");
}

mod wifi {
    use super::*;
    use fp_model::{
        AccessPoint, ApChannel, BandSurvey, ChannelAdvice, ChannelLoad, ChannelSpan, ChannelSurvey, Congestion, OtherBand,
        SignalTrend, TrackedAp, WifiBand, WifiLink, WifiLinkState, WifiNetwork, WifiProblem, WifiSecurity, WifiSignal,
        WifiStandard, WifiView,
    };

    const G24: WifiBand = WifiBand::Ghz24;

    fn tracked(bssid: &str, ssid: &str, dbm: f64, channel: u32, connected: bool) -> TrackedAp {
        TrackedAp {
            key: bssid.into(),
            ap: AccessPoint {
                bssid: Some(bssid.into()),
                ssid: ssid.into(),
                hidden: false,
                signal: WifiSignal::from_dbm(dbm),
                frequency_mhz: Some(2407 + 5 * channel),
                band: Some(G24),
                channel: Some(channel),
                width_mhz: Some(20),
                security: WifiSecurity::Wpa2Personal,
                standard: Some(WifiStandard::Wifi4),
                connected,
            },
            angle: 0.0,
            first_seen_ms: 0.0,
            last_seen_ms: 0.0,
            is_new: false,
            gone: false,
            trend: SignalTrend::Steady,
            history: Vec::new(),
        }
    }

    fn net(ssid: &str, aps: Vec<TrackedAp>) -> WifiNetwork {
        WifiNetwork { key: format!("ssid:{ssid}"), ssid: ssid.into(), hidden: false, aps }
    }

    fn span(c: u32) -> ChannelSpan {
        ChannelSpan { first: c, last: c, low_mhz: 2397 + 5 * c, high_mhz: 2417 + 5 * c }
    }

    /// This PC on 2.4 GHz channel 10 among five neighbours: the spec's example.
    fn view() -> WifiView {
        let networks = vec![
            net("Home", vec![tracked("8c:44:4f:a1:16:35", "Home", -50.0, 10, true)]),
            net("Next door", vec![tracked("00:11:22:33:44:55", "Next door", -55.0, 11, false)]),
        ];
        let congestion = |c: u32| match c {
            9..=11 => Congestion::Crowded,
            6..=8 | 12 => Congestion::Busy,
            _ => Congestion::Clear,
        };
        let channels = (1..=13)
            .map(|c| ChannelLoad { channel: c, center_mhz: 2407 + 5 * c, score: 0.0, congestion: congestion(c), networks: 0 })
            .collect();
        let placed = networks
            .iter()
            .flat_map(|n| &n.aps)
            .map(|a| ApChannel { key: a.key.clone(), band: G24, span: span(a.ap.channel.unwrap()), own_router: a.ap.connected })
            .collect();
        let own = ChannelAdvice {
            band: G24,
            channel: 10,
            width_mhz: Some(20),
            span: span(10),
            score: 3.49,
            congestion: Congestion::Crowded,
            overlapping: 5,
            quieter: vec![span(1), span(6)],
            other_band: Some(OtherBand { band: WifiBand::Ghz5, ssid: "Home".into(), hidden: false }),
        };
        WifiView {
            adapter: Some("Wi-Fi".into()),
            networks,
            problem: None,
            names_hidden: false,
            note: None,
            scanned_ms: Some(0.0),
            next_scan_ms: None,
            scans: 3,
            channels: ChannelSurvey {
                bands: vec![
                    BandSurvey { band: G24, channels },
                    BandSurvey { band: WifiBand::Ghz5, channels: Vec::new() },
                    BandSurvey { band: WifiBand::Ghz6, channels: Vec::new() },
                ],
                placed,
                own: Some(own),
            },
        }
    }

    fn link() -> WifiLinkState {
        WifiLinkState::Connected {
            link: WifiLink {
                adapter: "Intel Wi-Fi 6 AX201".into(),
                ssid: "Home".into(),
                hidden: false,
                bssid: Some("8c:44:4f:a1:16:35".into()),
                signal: Some(WifiSignal::from_dbm(-50.0)),
                frequency_mhz: Some(2457),
                band: Some(G24),
                channel: Some(10),
                width_mhz: Some(20),
                security: Some(WifiSecurity::Wpa2Personal),
                cipher: Some("CCMP".into()),
                standard: Some(WifiStandard::Wifi4),
                rx_mbps: Some(144.4),
                tx_mbps: Some(72.2),
            },
        }
    }

    fn with_wifi(r: &ScanReport, wifi: WifiInput, format: ReportFormat, redaction: Redaction) -> String {
        let mut i = input(r);
        i.wifi = wifi;
        render(&i, format, redaction)
    }

    fn full() -> WifiInput {
        WifiInput { link: Some(Aged { value: link(), age_s: 4 }), view: Some(Aged { value: view(), age_s: 180 }) }
    }

    #[test]
    fn without_a_visit_to_wi_fi_radar_the_section_says_so() {
        let r = report();
        for format in ALL {
            let out = render(&input(&r), format, Redaction::default());
            assert!(out.contains("checked in this session. Open Wi-Fi Radar before exporting"), "{format:?}");
            assert!(out.contains("nearby Wi-Fi networks"), "{format:?}: the footer says nearby networks are left out");
        }
    }

    #[test]
    fn by_default_only_this_pcs_connection_without_names_or_addresses() {
        let r = report();
        for format in ALL {
            let out = with_wifi(&r, full(), format, Redaction::default());
            for secret in ["Home", "8c:44:4f:a1:16:35", "Next door", "Intel Wi-Fi 6 AX201"] {
                assert!(!out.contains(secret), "{format:?} leaks {secret}");
            }
            assert!(!out.contains("Nearby networks"), "{format:?}: no nearby table");
            assert!(out.contains("Channels 1 and 6 are quieter here"), "{format:?}");
        }
        let out = with_wifi(&r, full(), ReportFormat::Text, Redaction::default());
        for text in [
            "as Wi-Fi Radar last read it just now",
            "−50 dBm · Excellent (100%)",
            "2.4 GHz · channel 10 · 20 MHz",
            "WPA2-Personal (CCMP)",
            "144 Mbps down, 72 Mbps up (the radio's rate, not internet speed)",
            "From the last scan of nearby networks, 3 min before this report.",
            "Channel 10 (2.4 GHz, 20 MHz) is crowded: it overlaps with 5 nearby networks. Channels 1 and 6 are quieter here",
            "The router also broadcasts a network on 5 GHz",
            "crowded: channels 9–11; busy: channels 6–8, 12; the rest clear",
        ] {
            assert!(out.contains(text), "lacks {text}\n{out}");
        }
    }

    #[test]
    fn nearby_networks_are_listed_only_when_asked_and_named_only_when_names_are_shown() {
        let r = report();
        let names_hidden = Redaction { nearby_wifi: false, ..Redaction::default() };
        let md = with_wifi(&r, full(), ReportFormat::Markdown, names_hidden);
        assert!(md.contains("| Network | Signal | Band and channel | Security |"));
        let out = with_wifi(&r, full(), ReportFormat::Text, names_hidden);
        assert!(out.contains("[hidden] (this PC)"), "{out}");
        assert!(!out.contains("Next door") && !md.contains("Next door"));

        let all = Redaction { names: false, serials: true, paths: false, network: false, nearby_wifi: false };
        let out = with_wifi(&r, full(), ReportFormat::Text, all);
        for text in ["Home (this PC)", "Next door", "8c:44:4f:a1:16:35", "Intel Wi-Fi 6 AX201", "The router also broadcasts this network on 5 GHz"] {
            assert!(out.contains(text), "lacks {text}\n{out}");
        }
    }

    #[test]
    fn a_disconnected_pc_and_a_scan_without_location_access_are_explained() {
        let r = report();
        let mut v = view();
        v.problem = Some(WifiProblem::LocationRequired { settings: true });
        let wifi = WifiInput { link: Some(Aged { value: WifiLinkState::Disconnected, age_s: 200 }), view: Some(Aged { value: v, age_s: 0 }) };
        let out = with_wifi(&r, wifi, ReportFormat::Text, Redaction::default());
        assert!(out.contains("Not connected to Wi-Fi when last read, 3 min before this report."), "{out}");
        assert!(out.contains("channel congestion wasn't assessed: Location access is off"), "{out}");
    }
}

#[test]
fn file_names() {
    assert_eq!(file_name(ReportFormat::Markdown), "FixPoint report.md");
}
