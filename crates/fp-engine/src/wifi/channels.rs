//! Channel intelligence for the Channels tab (§6): where each access point sits on the spectrum,
//! how crowded each channel is, and whether this PC's router would do better on another channel.
//! Only networks this PC can hear count, so the router may see a different picture. Advice only:
//! FixPoint never changes router settings.
//!
//! The score of a channel is the signal-weighted sum of the networks on it or overlapping it:
//! a network counts fully at −55 dBm or stronger, fading to nothing at −90 dBm. On 2.4 GHz,
//! channels up to 4 apart overlap, less the further apart they are (channel 6 counts 0.8 on
//! channel 5 and 0.2 on channel 2). On 5 and 6 GHz, channels don't overlap, but a wider network
//! covers several: fully on its primary channel and half on the others, where it only transmits
//! when they're free.

use std::collections::HashSet;

use fp_model::{
    ApChannel, BandSurvey, ChannelAdvice, ChannelLoad, ChannelSpan, ChannelSurvey, Congestion, OtherBand, TrackedAp,
    WifiBand, WifiNetwork,
};

/// From this score a channel is Busy: about one strong network on it.
pub const BUSY_FROM: f64 = 1.0;
/// From this score a channel is Crowded.
pub const CROWDED_FROM: f64 = 2.5;
/// A channel is suggested only when it's at least this much quieter, and in a quieter bucket.
const BETTER_BY: f64 = 1.0;
const MAX_QUIETER: usize = 2;
/// 2.4 GHz channels this many apart (or fewer) overlap.
const OVERLAP_24: u32 = 4;
/// What a wider network counts on its secondary channels.
const SECONDARY: f64 = 0.5;
/// The other band is suggested only when it's heard at least this well (as the Signal tab's tip).
const OTHER_BAND_FROM_DBM: f64 = -70.0;
/// 2.4 GHz channels that don't overlap each other: the only ones worth suggesting.
const CLEAN_24: [u32; 3] = [1, 6, 11];

/// 5 GHz channels drawn and suggested (UNII-1 to UNII-3). Others heard (UNII-4) are drawn too.
const GHZ5: [u32; 25] = [
    36, 40, 44, 48, 52, 56, 60, 64, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140, 144, 149, 153, 157, 161, 165,
];
const GHZ6_LAST: u32 = 233;

/// 0–1: full weight at −55 dBm (Excellent) or stronger, nothing at −90 dBm.
pub fn weight(level: f64) -> f64 {
    ((level + 90.0) / 35.0).clamp(0.0, 1.0)
}

pub fn congestion(score: f64) -> Congestion {
    if score >= CROWDED_FROM {
        Congestion::Crowded
    } else if score >= BUSY_FROM {
        Congestion::Busy
    } else {
        Congestion::Clear
    }
}

/// A 20 MHz channel's centre frequency.
pub fn center_mhz(band: WifiBand, channel: u32) -> u32 {
    let step = channel.saturating_mul(5);
    match band {
        WifiBand::Ghz24 if channel == 14 => 2484,
        WifiBand::Ghz24 => 2407u32.saturating_add(step),
        WifiBand::Ghz5 => 5000u32.saturating_add(step),
        WifiBand::Ghz6 if channel == 2 => 5935,
        WifiBand::Ghz6 => 5950u32.saturating_add(step),
    }
}

/// Radar detection (DFS) channels: a router must leave them at once if it hears radar, so some
/// avoid them. Suggested only to a router that already uses them.
fn is_dfs(channel: u32) -> bool {
    (52..=144).contains(&channel)
}

/// Wide 5 and 6 GHz channels sit in fixed blocks: 80 MHz on 36 is 36–48, as it is on 44.
fn aligned(band: WifiBand, channel: u32, n: u32) -> (u32, u32) {
    let base = match band {
        WifiBand::Ghz5 if channel >= 149 => 149,
        WifiBand::Ghz5 => 36,
        _ => 1,
    };
    if n <= 1 || channel < base || !(channel - base).is_multiple_of(4) {
        return (channel, channel);
    }
    let i = (channel - base) / 4;
    let first = base + 4 * (i - i % n);
    (first, first + 4 * (n - 1))
}

/// The channels a network on `channel` with this width covers. On 2.4 GHz a 40 MHz network's
/// second channel isn't reported: it's taken as above for channels 1–7 and below for 8–13,
/// the only way each can go.
pub fn span(band: WifiBand, channel: u32, width_mhz: Option<u32>) -> ChannelSpan {
    let n = width_mhz.map_or(1, |w| (w / 20).max(1));
    let (first, last) = match band {
        WifiBand::Ghz24 if n >= 2 && channel <= 7 => (channel, channel + 4),
        WifiBand::Ghz24 if n >= 2 => (channel.saturating_sub(4), channel),
        WifiBand::Ghz24 => (channel, channel),
        WifiBand::Ghz5 | WifiBand::Ghz6 => aligned(band, channel, n),
    };
    ChannelSpan {
        first,
        last,
        low_mhz: center_mhz(band, first).saturating_sub(10),
        high_mhz: center_mhz(band, last).saturating_add(10),
    }
}

struct Placed<'a> {
    t: &'a TrackedAp,
    net: &'a str,
    band: WifiBand,
    channel: u32,
    span: ChannelSpan,
    weight: f64,
    own: bool,
}

/// How much a network counts on a channel or block of channels (0–1, before its signal weight).
fn overlap(p: &Placed, band: WifiBand, target: &ChannelSpan) -> f64 {
    if p.band != band {
        return 0.0;
    }
    if band == WifiBand::Ghz24 {
        let lo = |s: &ChannelSpan| center_mhz(band, s.first);
        let hi = |s: &ChannelSpan| center_mhz(band, s.last);
        let gap = lo(&p.span).max(lo(target)).saturating_sub(hi(&p.span).min(hi(target)));
        let apart = gap / 5;
        return if apart <= OVERLAP_24 { 1.0 - f64::from(apart) / 5.0 } else { 0.0 };
    }
    if p.span.low_mhz >= target.high_mhz || target.low_mhz >= p.span.high_mhz {
        return 0.0;
    }
    let primary = center_mhz(band, p.channel);
    if primary > target.low_mhz && primary < target.high_mhz {
        1.0
    } else {
        SECONDARY
    }
}

/// The score on `target` from `others`, and how many networks add to it.
fn load(others: &[&Placed], band: WifiBand, target: &ChannelSpan) -> (f64, u32) {
    let mut score = 0.0;
    let mut nets = HashSet::new();
    for p in others {
        let c = p.weight * overlap(p, band, target);
        if c > 0.0 {
            score += c;
            nets.insert(p.net);
        }
    }
    ((score * 100.0_f64).round() / 100.0, u32::try_from(nets.len()).unwrap_or(u32::MAX))
}

/// `8c:44:4f:a1:16:34` and `8e:44:4f:a1:16:35`: one router's radios and extra networks (guest, the
/// other band) usually differ only in the first and last octets.
fn same_router(a: Option<&str>, b: Option<&str>) -> bool {
    let (Some(a), Some(b)) = (a, b) else { return false };
    let (a, b): (Vec<&str>, Vec<&str>) = (a.split(':').collect(), b.split(':').collect());
    a.len() == 6 && b.len() == 6 && a[1..5] == b[1..5]
}

/// Every channel of a band, lowest frequency first, with any others heard (UNII-4, channel 14).
fn channels_of(band: WifiBand, placed: &[Placed]) -> Vec<u32> {
    let mut list: Vec<u32> = match band {
        WifiBand::Ghz24 => (1..=13).collect(),
        WifiBand::Ghz5 => GHZ5.to_vec(),
        WifiBand::Ghz6 => (1..=GHZ6_LAST).step_by(4).collect(),
    };
    for p in placed.iter().filter(|p| p.band == band) {
        list.push(p.channel);
        if band != WifiBand::Ghz24 {
            list.extend((p.span.first..=p.span.last).step_by(4));
        }
    }
    list.sort_by_key(|&c| center_mhz(band, c));
    list.dedup();
    list
}

/// Where the router could move instead: on 2.4 GHz channel 1, 6 or 11; on 5 and 6 GHz another
/// block of the same width (on 5 GHz not a radar-detection one, unless it already uses them).
fn candidates(me: &Placed) -> Vec<ChannelSpan> {
    let band = me.band;
    let starts: Vec<u32> = match band {
        WifiBand::Ghz24 => {
            return CLEAN_24.iter().filter(|&&c| c != me.channel).map(|&c| span(band, c, None)).collect();
        }
        WifiBand::Ghz5 => GHZ5.to_vec(),
        WifiBand::Ghz6 => (1..=GHZ6_LAST).step_by(4).collect(),
    };
    let n = ((me.span.high_mhz - me.span.low_mhz) / 20).max(1);
    let dfs_ok = (me.span.first..=me.span.last).any(is_dfs);
    starts
        .iter()
        .filter_map(|&c| {
            let (first, last) = aligned(band, c, n);
            let whole = match band {
                WifiBand::Ghz5 => (first..=last).step_by(4).all(|ch| GHZ5.contains(&ch)),
                _ => last <= GHZ6_LAST,
            };
            let allowed = band != WifiBand::Ghz5 || dfs_ok || !(first..=last).any(is_dfs);
            (first == c && whole && allowed && first != me.span.first).then(|| span(band, c, Some(n * 20)))
        })
        .collect()
}

fn advise(me: &Placed, placed: &[Placed]) -> ChannelAdvice {
    let others: Vec<&Placed> = placed.iter().filter(|p| p.band == me.band && !p.own).collect();
    let (score, overlapping) = load(&others, me.band, &me.span);
    let level = congestion(score);
    let mut quieter: Vec<(f64, ChannelSpan)> = if level > Congestion::Clear {
        candidates(me)
            .into_iter()
            .map(|s| (load(&others, me.band, &s).0, s))
            .filter(|(sc, _)| *sc <= score - BETTER_BY && congestion(*sc) < level)
            .collect()
    } else {
        Vec::new()
    };
    quieter.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.low_mhz.cmp(&b.1.low_mhz)));
    quieter.truncate(MAX_QUIETER);
    let other_band = if me.band == WifiBand::Ghz24 && level >= Congestion::Busy {
        placed
            .iter()
            .filter(|p| p.band != WifiBand::Ghz24 && p.t.ap.signal.level() >= OTHER_BAND_FROM_DBM)
            .filter(|p| p.net == me.net || same_router(p.t.ap.bssid.as_deref(), me.t.ap.bssid.as_deref()))
            .max_by(|a, b| a.t.ap.signal.level().total_cmp(&b.t.ap.signal.level()))
            .map(|p| OtherBand { band: p.band, ssid: p.t.ap.ssid.clone(), hidden: p.t.ap.hidden })
    } else {
        None
    };
    ChannelAdvice {
        band: me.band,
        channel: me.channel,
        width_mhz: me.t.ap.width_mhz,
        span: me.span,
        score,
        congestion: level,
        overlapping,
        quieter: quieter.into_iter().map(|(_, s)| s).collect(),
        other_band,
    }
}

/// The Channels tab's view of the last scan. Access points not heard recently are left out; so is
/// this PC's own router from the scores, on every band (it doesn't compete with itself).
pub fn survey(networks: &[WifiNetwork]) -> ChannelSurvey {
    let mut placed: Vec<Placed> = networks
        .iter()
        .flat_map(|n| n.aps.iter().map(move |t| (n, t)))
        .filter(|(_, t)| !t.gone)
        .filter_map(|(n, t)| {
            let (band, channel) = (t.ap.band?, t.ap.channel?);
            Some(Placed {
                t,
                net: &n.key,
                band,
                channel,
                span: span(band, channel, t.ap.width_mhz),
                weight: weight(t.ap.signal.level()),
                own: false,
            })
        })
        .collect();
    // This PC's router: its access point, and the networks it broadcasts beside it (guest, the
    // other band), told apart by address. Not by name: public hotspots share names.
    let mine = placed.iter().position(|p| p.t.ap.connected);
    if let Some(i) = mine {
        let (key, bssid) = (placed[i].t.key.clone(), placed[i].t.ap.bssid.clone());
        for p in &mut placed {
            p.own = p.t.key == key || same_router(p.t.ap.bssid.as_deref(), bssid.as_deref());
        }
    }
    let bands = [WifiBand::Ghz24, WifiBand::Ghz5, WifiBand::Ghz6]
        .into_iter()
        .map(|band| {
            let others: Vec<&Placed> = placed.iter().filter(|p| p.band == band && !p.own).collect();
            let channels = channels_of(band, &placed)
                .into_iter()
                .map(|channel| {
                    let (score, networks) = load(&others, band, &span(band, channel, None));
                    ChannelLoad { channel, center_mhz: center_mhz(band, channel), score, congestion: congestion(score), networks }
                })
                .collect();
            BandSurvey { band, channels }
        })
        .collect();
    let own = mine.map(|i| advise(&placed[i], &placed));
    let placed = placed
        .iter()
        .map(|p| ApChannel { key: p.t.key.clone(), band: p.band, span: p.span, own_router: p.own })
        .collect();
    ChannelSurvey { bands, placed, own }
}

#[cfg(test)]
#[path = "channels_tests.rs"]
mod tests;
