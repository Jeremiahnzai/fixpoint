import type { SignalQuality, WifiBand, WifiLinkState, WifiNetwork } from "../../lib/bindings";
import { BAND_LABEL, QUALITY, dbmText, level } from "./wifiView";

/**
 * The Signal tab's readings (§4): this PC's own connection, read every 2 s while the Wi-Fi page is
 * in front, kept for 5 minutes in memory only. Everything here is measured; nothing is filled in.
 */

/** How long the chart looks back. */
export const WINDOW_MS = 5 * 60_000;
/** How often the connection is read while the page is in front. */
export const SAMPLE_MS = 2_000;
/** Readings further apart than this weren't taken (page hidden): the line breaks, nothing is drawn. */
export const GAP_MS = 3 * SAMPLE_MS + 500;
/** Stability looks at the last minute. */
export const STABILITY_MS = 60_000;

export type SignalSample =
  | {
      t: number;
      kind: "connected";
      /** dBm; estimated from the reported percentage when the OS gives no dBm. Null: no reading. */
      dbm: number | null;
      estimated: boolean;
      bssid: string | null;
      ssid: string;
      band: WifiBand | null;
    }
  | { t: number; kind: "disconnected" };

/** One reading from a connection check; null when the check itself failed (no reading, no gap marker). */
export function sampleOf(state: WifiLinkState, t: number): SignalSample | null {
  if (state.kind === "connected") {
    const { link } = state;
    const s = link.signal ?? null;
    return {
      t,
      kind: "connected",
      dbm: s && (s.dbm != null || s.percent != null) ? level(s) : null,
      estimated: s != null && s.dbm == null,
      bssid: link.bssid ?? null,
      ssid: link.ssid,
      band: link.band ?? null,
    };
  }
  if (state.kind === "disconnected") return { t, kind: "disconnected" };
  // Radio off is a drop-out too; other problems (no adapter, unsupported) aren't readings.
  return state.problem.kind === "radioOff" ? { t, kind: "disconnected" } : null;
}

/** Adds a reading and forgets those older than the window. */
export function addSample(list: readonly SignalSample[], s: SignalSample): SignalSample[] {
  const from = s.t - WINDOW_MS - GAP_MS;
  const kept = list.filter((x) => x.t >= from && x.t < s.t);
  kept.push(s);
  return kept;
}

export type SignalEvent =
  /** The BSSID changed between two connected readings. */
  | { kind: "roam"; t: number; network: boolean; to: string }
  /** From the first disconnected reading to the next connected one (or now). */
  | { kind: "dropout"; from: number; to: number; ongoing: boolean };

/** Lines of connected readings with a dBm value, broken at gaps, drop-outs and roams. */
export function segments(list: readonly SignalSample[]): { t: number; dbm: number }[][] {
  const out: { t: number; dbm: number }[][] = [];
  let cur: { t: number; dbm: number }[] = [];
  let prev: SignalSample | null = null;
  for (const s of list) {
    const breaks = !prev || s.t - prev.t > GAP_MS || prev.kind !== "connected" || s.kind !== "connected" || prev.bssid !== s.bssid;
    if (breaks && cur.length) {
      out.push(cur);
      cur = [];
    }
    if (s.kind === "connected" && s.dbm != null) cur.push({ t: s.t, dbm: s.dbm });
    prev = s;
  }
  if (cur.length) out.push(cur);
  return out;
}

/** Access-point switches and drop-outs, oldest first. */
export function signalEvents(list: readonly SignalSample[], now: number): SignalEvent[] {
  const out: SignalEvent[] = [];
  let lastConnected: Extract<SignalSample, { kind: "connected" }> | null = null;
  let dropFrom: number | null = null;
  for (const s of list) {
    if (s.kind === "disconnected") {
      dropFrom ??= s.t;
      continue;
    }
    if (dropFrom !== null) {
      out.push({ kind: "dropout", from: dropFrom, to: s.t, ongoing: false });
      dropFrom = null;
    } else if (lastConnected && lastConnected.bssid && s.bssid && lastConnected.bssid !== s.bssid) {
      out.push({ kind: "roam", t: s.t, network: lastConnected.ssid !== s.ssid, to: s.ssid });
    }
    lastConnected = s;
  }
  if (dropFrom !== null) out.push({ kind: "dropout", from: dropFrom, to: now, ongoing: true });
  return out;
}

export type Stability = "stable" | "fluctuating" | "improving" | "deteriorating";

export interface StabilityReading {
  stability: Stability;
  /** Spread of the readings around their trend line, in dB. */
  sigma: number;
  /** dB per minute. */
  slope: number;
  /** Readings used (this access point, last minute). */
  count: number;
}

/** σ at or above this (around the trend) is "Fluctuating". */
export const FLUCTUATING_DB = 4;
/** A trend at least this steep, in dB per minute, is "Improving" or "Deteriorating". */
export const TREND_DB_PER_MIN = 3;
const MIN_READINGS = 10;
const MIN_SPAN_MS = 20_000;

/**
 * Stable / Fluctuating / Improving / Deteriorating from the last minute's readings on the current
 * access point: a least-squares line gives the slope, the spread around it gives σ. A noisy signal
 * is "Fluctuating" before any trend is read into it. Null until there are enough readings, and
 * without the access point's address: macOS gives none, and repeats one reading for about 20 s, which
 * would read as "Stable" whatever the signal does.
 */
export function stability(list: readonly SignalSample[], now: number): StabilityReading | null {
  const last = list.at(-1);
  if (!last || last.kind !== "connected" || !last.bssid) return null;
  const pts: { t: number; dbm: number }[] = [];
  for (let i = list.length - 1; i >= 0; i--) {
    const s = list[i];
    if (!s || s.t < now - STABILITY_MS || s.kind !== "connected" || s.bssid !== last.bssid) break;
    if (s.dbm != null) pts.push({ t: s.t, dbm: s.dbm });
  }
  if (pts.length < MIN_READINGS) return null;
  const first = pts.at(-1);
  if (!first || (pts[0]?.t ?? 0) - first.t < MIN_SPAN_MS) return null;
  const n = pts.length;
  const mt = pts.reduce((a, p) => a + p.t, 0) / n;
  const md = pts.reduce((a, p) => a + p.dbm, 0) / n;
  let sxx = 0;
  let sxy = 0;
  for (const p of pts) {
    sxx += (p.t - mt) ** 2;
    sxy += (p.t - mt) * (p.dbm - md);
  }
  const perMs = sxx === 0 ? 0 : sxy / sxx;
  const resid = pts.reduce((a, p) => a + (p.dbm - (md + perMs * (p.t - mt))) ** 2, 0);
  const sigma = Math.sqrt(resid / Math.max(1, n - 2));
  const slope = perMs * 60_000;
  const state: Stability =
    sigma >= FLUCTUATING_DB ? "fluctuating" : slope >= TREND_DB_PER_MIN ? "improving" : slope <= -TREND_DB_PER_MIN ? "deteriorating" : "stable";
  return { stability: state, sigma, slope, count: n };
}

export const STABILITY_LABEL: Record<Stability, string> = {
  stable: "Stable",
  fluctuating: "Fluctuating",
  improving: "Improving",
  deteriorating: "Deteriorating",
};

const fmt = (n: number, digits = 1) => n.toFixed(digits).replace("-", "−");

/** The tooltip's numbers, e.g. "σ 2.1 dB, slope −0.4 dB/min". */
export function stabilityNumbers(r: StabilityReading): string {
  return `σ ${fmt(r.sigma)} dB, slope ${r.slope > 0 ? "+" : ""}${fmt(r.slope)} dB/min`;
}

/** The quality band a dBm value falls in (the same cut-offs as the backend, §2). */
export function qualityOf(dbm: number): SignalQuality {
  const d = Math.round(dbm);
  return d >= -55 ? "excellent" : d >= -67 ? "good" : d >= -75 ? "fair" : "weak";
}

export interface SignalSummary {
  now: number | null;
  average: number | null;
  lowest: number | null;
  highest: number | null;
  estimated: boolean;
}

/** Now / average / lowest / highest over the window (connected readings with a value). */
export function summary(list: readonly SignalSample[]): SignalSummary {
  const vals: number[] = [];
  let estimated = false;
  for (const s of list) {
    if (s.kind === "connected" && s.dbm != null) {
      vals.push(s.dbm);
      estimated ||= s.estimated;
    }
  }
  const last = list.at(-1);
  return {
    now: last?.kind === "connected" ? last.dbm : null,
    average: vals.length ? vals.reduce((a, b) => a + b, 0) / vals.length : null,
    lowest: vals.length ? Math.min(...vals) : null,
    highest: vals.length ? Math.max(...vals) : null,
    estimated,
  };
}

/** The same network heard on another band, from the latest scan: for the "try 5 GHz" tip. */
export function otherBand(networks: readonly WifiNetwork[] | undefined, ssid: string, band: WifiBand | null): { band: WifiBand; dbm: number } | null {
  if (!networks || !ssid || !band) return null;
  let best: { band: WifiBand; dbm: number } | null = null;
  for (const n of networks) {
    if (n.hidden || n.ssid !== ssid) continue;
    for (const a of n.aps) {
      const b = a.ap.band;
      if (a.gone || !b || b === band || b === "ghz24") continue;
      const dbm = level(a.ap.signal);
      if (!best || dbm > best.dbm) best = { band: b, dbm };
    }
  }
  return best;
}

/** Usable alternative band: at least Good-ish (−70 dBm or stronger) where it was heard. */
const USABLE_DBM = -70;

/**
 * At most one plain-language tip, only when the readings call for it (§4). Most pressing first:
 * repeated drop-outs, a weak signal, a jumpy one, frequent switching, a falling one.
 */
export function signalTip(list: readonly SignalSample[], now: number, networks?: readonly WifiNetwork[]): string | null {
  const events = signalEvents(list, now);
  const drops = events.filter((e) => e.kind === "dropout").length;
  if (drops >= 2) {
    return `The connection dropped ${drops} times in the last 5 minutes. If this keeps happening, restarting the router or updating the Wi-Fi driver often helps.`;
  }
  const last = list.at(-1);
  if (last?.kind !== "connected") return null;
  const recent = list.filter((s): s is Extract<SignalSample, { kind: "connected" }> => s.kind === "connected" && s.dbm != null && s.t >= now - STABILITY_MS && s.bssid === last.bssid);
  const avg = recent.length >= 5 ? recent.reduce((a, s) => a + (s.dbm ?? 0), 0) / recent.length : null;
  if (avg !== null && avg < -67.5) {
    const q = QUALITY[qualityOf(avg)].label;
    let tip = `Signal is ${q} (${dbmText(avg)}). Moving closer to the router, or away from walls and metal, usually helps.`;
    const alt = last.band === "ghz24" ? otherBand(networks, last.ssid, last.band) : null;
    if (alt && alt.dbm >= USABLE_DBM) {
      tip += ` Your network also broadcasts on ${BAND_LABEL[alt.band]} here (${dbmText(alt.dbm)}), which is usually faster and less crowded.`;
    }
    return tip;
  }
  const st = stability(list, now);
  if (st?.stability === "fluctuating") {
    return `The signal has varied by about ±${Math.round(st.sigma)} dB in the last minute. People or doors moving, or a microwave oven, can do this; if it stays jumpy, try moving the PC or the router.`;
  }
  const roams = events.filter((e) => e.kind === "roam").length;
  if (roams >= 3) {
    return `This PC switched access points ${roams} times in 5 minutes. That's normal on mesh networks when you move around; while sitting still, it can cause short drop-outs.`;
  }
  if (st?.stability === "deteriorating") {
    return `Signal has been falling by about ${Math.round(-st.slope)} dB a minute. If you're moving away from the router, that's expected.`;
  }
  return null;
}

/** How long between two "Connection is weakening" alerts. */
export const WEAKENING_EVERY_MS = 5 * 60_000;

/**
 * "Connection is weakening": the signal is falling and already Fair or worse (a fall from −40 to
 * −48 dBm isn't news). Returns the alert's text, or null.
 */
export function weakeningAlert(list: readonly SignalSample[], now: number): string | null {
  const st = stability(list, now);
  const last = list.at(-1);
  if (!st || st.stability !== "deteriorating" || last?.kind !== "connected" || last.dbm == null || last.dbm >= -67.5) return null;
  return `Signal is down to ${dbmText(last.dbm)} (${QUALITY[qualityOf(last.dbm)].label}), falling about ${Math.round(-st.slope)} dB a minute.`;
}
