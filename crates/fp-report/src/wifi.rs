//! The report's Wi-Fi section (§8): this PC's own connection and how crowded its channel is,
//! from what Wi-Fi Radar holds in memory. Nearby networks belong to other people: they're listed
//! only when the user turns off "Leave out nearby Wi-Fi networks", and their names are hidden
//! too while "Hide network names and addresses" is on.

use fp_model::{
    ChannelAdvice, ChannelLoad, ChannelSpan, Congestion, Redaction, SignalQuality, WifiBand, WifiLink, WifiLinkState,
    WifiProblem, WifiSignal, WifiStandard, WifiView,
};

use crate::doc::Builder;
use crate::WifiInput;

const HIDDEN: &str = "[hidden]";

fn band_label(b: WifiBand) -> &'static str {
    match b {
        WifiBand::Ghz24 => "2.4 GHz",
        WifiBand::Ghz5 => "5 GHz",
        WifiBand::Ghz6 => "6 GHz",
    }
}

fn standard_label(s: WifiStandard) -> &'static str {
    match s {
        WifiStandard::Legacy => "Wi-Fi a/b/g",
        WifiStandard::Wifi4 => "Wi-Fi 4",
        WifiStandard::Wifi5 => "Wi-Fi 5",
        WifiStandard::Wifi6 => "Wi-Fi 6",
        WifiStandard::Wifi6e => "Wi-Fi 6E",
        WifiStandard::Wifi7 => "Wi-Fi 7",
    }
}

fn quality_label(q: SignalQuality) -> &'static str {
    match q {
        SignalQuality::Excellent => "Excellent",
        SignalQuality::Good => "Good",
        SignalQuality::Fair => "Fair",
        SignalQuality::Weak => "Weak",
    }
}

fn congestion_label(c: Congestion) -> &'static str {
    match c {
        Congestion::Clear => "Clear",
        Congestion::Busy => "Busy",
        Congestion::Crowded => "Crowded",
    }
}

fn problem_text(p: &WifiProblem) -> String {
    match p {
        WifiProblem::NoAdapter => "no Wi-Fi adapter".into(),
        WifiProblem::RadioOff => "Wi-Fi is off".into(),
        WifiProblem::LocationRequired { .. } => "Location access is off, which the system needs to list nearby networks".into(),
        WifiProblem::NotSupported { reason } | WifiProblem::Failed { reason } => reason.clone(),
    }
}

fn plural(n: u32, one: &str) -> String {
    format!("{n} {one}{}", if n == 1 { "" } else { "s" })
}

/// "just now", "40 s before this report", "3 min before this report".
fn ago(s: u64) -> String {
    match s {
        0..5 => "just now".into(),
        5..60 => format!("{s} s before this report"),
        60..3600 => format!("{} min before this report", s / 60),
        _ => format!("{} h before this report", s / 3600),
    }
}

fn dbm(v: f64) -> String {
    format!("{v:.0} dBm").replace('-', "−")
}

fn signal_text(s: &WifiSignal) -> String {
    let q = quality_label(s.quality);
    match s.dbm {
        Some(d) => format!("{} · {q} ({:.0}%)", dbm(d), s.percent),
        None => format!("{:.0}% · {q}", s.percent),
    }
}

/// "5 GHz · channel 36 · 80 MHz", leaving out what isn't known.
fn channel_text(band: Option<WifiBand>, channel: Option<u32>, width: Option<u32>) -> String {
    let mut parts = Vec::new();
    if let Some(b) = band {
        parts.push(band_label(b).to_owned());
    }
    if let Some(c) = channel {
        parts.push(format!("channel {c}"));
    }
    if let Some(w) = width {
        parts.push(format!("{w} MHz"));
    }
    if parts.is_empty() { "—".into() } else { parts.join(" · ") }
}

fn rate_text(rx: Option<f64>, tx: Option<f64>) -> String {
    let note = "the radio's rate, not internet speed";
    match (rx, tx) {
        (Some(r), Some(t)) if (r - t).abs() >= 0.5 => format!("{r:.0} Mbps down, {t:.0} Mbps up ({note})"),
        (Some(r), _) | (None, Some(r)) => format!("{r:.0} Mbps ({note})"),
        (None, None) => "—".into(),
    }
}

/// This PC's network name as the report may show it.
fn own_name(ssid: &str, hidden: bool, redaction: Redaction) -> String {
    if hidden {
        "Hidden network".into()
    } else if redaction.network {
        HIDDEN.into()
    } else if ssid.is_empty() {
        "—".into()
    } else {
        ssid.to_owned()
    }
}

fn link_facts(link: &WifiLink, redaction: Redaction) -> Vec<(&'static str, String)> {
    let security = link.security.map_or_else(
        || "—".to_owned(),
        |s| match &link.cipher {
            Some(c) => format!("{} ({c})", s.label()),
            None => s.label().to_owned(),
        },
    );
    let mut facts = vec![
        ("Network", own_name(&link.ssid, link.hidden, redaction)),
        ("Signal", link.signal.as_ref().map_or_else(|| "—".into(), signal_text)),
        ("Band and channel", channel_text(link.band, link.channel, link.width_mhz)),
        ("Wi-Fi standard", link.standard.map_or("—", standard_label).to_owned()),
        ("Security", security),
        ("Link rate", rate_text(link.rx_mbps, link.tx_mbps)),
    ];
    if let Some(b) = &link.bssid {
        facts.push(("Access point", if redaction.network { HIDDEN.into() } else { b.clone() }));
    }
    if !redaction.network {
        facts.push(("Adapter", link.adapter.clone()));
    }
    facts
}

fn span_text(s: &ChannelSpan) -> String {
    if s.first == s.last { s.first.to_string() } else { format!("{}–{}", s.first, s.last) }
}

/// What the channel survey says about this PC's channel, in one paragraph.
fn advice_text(a: &ChannelAdvice, own_ssid: Option<&str>, redaction: Redaction) -> String {
    let width = a.width_mhz.map(|w| format!(", {w} MHz")).unwrap_or_default();
    let level = congestion_label(a.congestion).to_lowercase();
    let overlap = if a.overlapping == 0 {
        "no nearby network overlaps it".to_owned()
    } else {
        format!("it overlaps with {}", plural(a.overlapping, "nearby network"))
    };
    let mut out = format!("Channel {} ({}{width}) is {level}: {overlap}.", a.channel, band_label(a.band));
    if !a.quieter.is_empty() {
        let names: Vec<String> = a.quieter.iter().map(span_text).collect();
        let many = names.len() > 1 || a.quieter.iter().any(|s| s.first != s.last);
        let (noun, verb) = if many { ("Channels", "are") } else { ("Channel", "is") };
        out.push_str(&format!(" {noun} {} {verb} quieter here; this can be changed in the router's settings.", names.join(" and ")));
    } else if a.congestion == Congestion::Clear {
        out.push_str(" No change needed.");
    } else {
        out.push_str(" No other channel is clearly quieter, so changing it probably wouldn't help.");
    }
    if let Some(o) = &a.other_band {
        let name = if o.hidden {
            "a hidden network".to_owned()
        } else if redaction.network {
            "a network".to_owned()
        } else if Some(o.ssid.as_str()) == own_ssid {
            "this network".to_owned()
        } else {
            format!("“{}”", o.ssid)
        };
        out.push_str(&format!(" The router also broadcasts {name} on {}, which has more room.", band_label(o.band)));
    }
    out
}

/// Runs of neighbouring channels in one bucket: "1, 6", "2–5".
fn runs(loads: &[ChannelLoad], level: Congestion) -> Vec<String> {
    let mut out = Vec::new();
    let mut run: Option<(u32, u32)> = None;
    for l in loads {
        if l.congestion == level {
            run = Some(run.map_or((l.channel, l.channel), |(first, _)| (first, l.channel)));
        } else if let Some((first, last)) = run.take() {
            out.push(if first == last { first.to_string() } else { format!("{first}–{last}") });
        }
    }
    if let Some((first, last)) = run {
        out.push(if first == last { first.to_string() } else { format!("{first}–{last}") });
    }
    out
}

/// "Crowded: 1, 6. Busy: 2–5. The rest are clear."
fn band_summary(loads: &[ChannelLoad]) -> String {
    let crowded = runs(loads, Congestion::Crowded);
    let busy = runs(loads, Congestion::Busy);
    if crowded.is_empty() && busy.is_empty() {
        return "every channel is clear".into();
    }
    let mut parts = Vec::new();
    if !crowded.is_empty() {
        parts.push(format!("crowded: channels {}", crowded.join(", ")));
    }
    if !busy.is_empty() {
        parts.push(format!("busy: channels {}", busy.join(", ")));
    }
    parts.push(if loads.iter().any(|l| l.congestion == Congestion::Clear) { "the rest clear".into() } else { "none clear".into() });
    parts.join("; ")
}

fn congestion(b: &mut Builder<'_>, view: &WifiView, age_s: u64, own_ssid: Option<&str>, redaction: Redaction) {
    b.h(3, "Channel congestion");
    b.p(&format!(
        "From the last scan of nearby networks, {}. Only networks this PC could hear count, so the router may see a different picture.",
        ago(age_s)
    ));
    match &view.channels.own {
        Some(a) => b.p(&advice_text(a, own_ssid, redaction)),
        None => b.p("This PC's access point wasn't in that scan, so there's no advice about its channel."),
    }
    let facts = view
        .channels
        .bands
        .iter()
        .filter_map(|band| {
            let heard = view.channels.placed.iter().filter(|p| p.band == band.band).count();
            (heard > 0).then(|| {
                let heard = u32::try_from(heard).unwrap_or(u32::MAX);
                (band_label(band.band), format!("{} heard; {}", plural(heard, "access point"), band_summary(&band.channels)))
            })
        })
        .collect::<Vec<_>>();
    if !facts.is_empty() {
        b.facts(facts);
    }
}

/// Every network heard in the last scan, strongest first, by its strongest access point.
fn nearby(b: &mut Builder<'_>, view: &WifiView, redaction: Redaction) {
    b.h(3, "Nearby networks");
    let rows: Vec<Vec<String>> = view
        .networks
        .iter()
        .filter_map(|n| n.aps.iter().find(|a| !a.gone).map(|a| (n, a)))
        .map(|(n, a)| {
            let mut name = if n.hidden {
                "Hidden network".to_owned()
            } else if redaction.network {
                HIDDEN.to_owned()
            } else if n.ssid.is_empty() {
                "—".to_owned()
            } else {
                n.ssid.clone()
            };
            if n.aps.iter().any(|x| x.ap.connected) {
                name.push_str(" (this PC)");
            }
            vec![name, signal_text(&a.ap.signal), channel_text(a.ap.band, a.ap.channel, a.ap.width_mhz), a.ap.security.label().to_owned()]
        })
        .collect();
    if rows.is_empty() {
        b.p("No networks were heard in the last scan.");
    } else {
        b.p("Networks this PC could hear in the last scan. They belong to other people.");
        b.table(vec!["Network", "Signal", "Band and channel", "Security"], rows);
    }
}

pub(crate) fn section(b: &mut Builder<'_>, wifi: &WifiInput, redaction: Redaction) {
    b.h(2, "Wi-Fi");
    if wifi.link.is_none() && wifi.view.is_none() {
        b.p("Wi-Fi wasn't checked in this session. Open Wi-Fi Radar before exporting to include this PC's connection.");
        return;
    }
    let mut own_ssid = None;
    match &wifi.link {
        None => b.p("This PC's connection wasn't read in this session."),
        Some(a) => match &a.value {
            WifiLinkState::Connected { link } => {
                own_ssid = Some(link.ssid.as_str());
                b.p(&format!("This PC's connection, as Wi-Fi Radar last read it {}.", ago(a.age_s)));
                b.facts(link_facts(link, redaction));
            }
            WifiLinkState::Disconnected => b.p(&format!("Not connected to Wi-Fi when last read, {}.", ago(a.age_s))),
            WifiLinkState::Problem { problem } => b.p(&format!("This PC's connection couldn't be read: {}.", problem_text(problem))),
        },
    }
    let Some(view) = &wifi.view else {
        b.p("Nearby networks weren't scanned in this session, so channel congestion wasn't assessed.");
        return;
    };
    if let Some(p) = &view.value.problem {
        b.p(&format!("Nearby networks couldn't be listed, so channel congestion wasn't assessed: {}.", problem_text(p)));
        return;
    }
    congestion(b, &view.value, view.age_s, own_ssid, redaction);
    if !redaction.nearby_wifi {
        nearby(b, &view.value, redaction);
    }
}
