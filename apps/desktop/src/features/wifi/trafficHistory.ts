import type { NetworkAdapter } from "../../lib/bindings";

/** The Traffic tab's charts show the last 2 minutes (§5). */
export const TRAFFIC_WINDOW_MS = 120_000;
/** One echo request to each target every 2 s while the tab is open. */
export const PING_MS = 2_000;
/** Throughput readings arrive at 1 Hz; a longer silence (the tab was closed) breaks the line. */
export const TRAFFIC_GAP_MS = 3_500;
/** A ping gap: the tab was closed, or a request ran long. */
export const PING_GAP_MS = 6_500;

/** One live reading: bytes per second received and sent, by all of this PC's network adapters. */
export interface TrafficPoint {
  t: number;
  rx: number;
  tx: number;
}

/** One echo request: `ms` null when no answer came back. */
export interface PingPoint {
  t: number;
  ms: number | null;
}

/** Bytes counted while the tab was open, and for how long. */
export interface Totals {
  rx: number;
  tx: number;
  seconds: number;
}

export const NO_TOTALS: Totals = { rx: 0, tx: 0, seconds: 0 };

function within<T extends { t: number }>(points: readonly T[], p: T, windowMs: number): T[] {
  return [...points.filter((q) => q.t > p.t - windowMs && q.t < p.t), p];
}

/** Adds a reading, drops what fell out of the window, ignores a repeat of one already seen. */
export function addTraffic(points: readonly TrafficPoint[], p: TrafficPoint): TrafficPoint[] {
  const last = points.at(-1);
  if (last && p.t <= last.t) return points as TrafficPoint[];
  return within(points, p, TRAFFIC_WINDOW_MS);
}

/**
 * Counts one reading into the totals. Each reading is the average over the second before it, so
 * it adds one second's worth; a repeat (same time) adds nothing.
 */
export function addTotals(totals: Totals, p: TrafficPoint, lastT: number | null): Totals {
  if (lastT != null && p.t <= lastT) return totals;
  return { rx: totals.rx + p.rx, tx: totals.tx + p.tx, seconds: totals.seconds + 1 };
}

export function addPing(points: readonly PingPoint[], p: PingPoint): PingPoint[] {
  return within(points, p, TRAFFIC_WINDOW_MS);
}

/** Runs of points without a gap longer than `gapMs`, for drawing lines that stop where readings did. */
export function runs<T extends { t: number }>(points: readonly T[], gapMs: number): T[][] {
  const out: T[][] = [];
  let cur: T[] = [];
  for (const p of points) {
    const prev = cur.at(-1);
    if (prev && p.t - prev.t > gapMs) {
      out.push(cur);
      cur = [];
    }
    cur.push(p);
  }
  if (cur.length) out.push(cur);
  return out;
}

export interface LatencyStats {
  /** The last answer, or null when the last request got none. */
  last: number | null;
  average: number | null;
  /** Mean change between consecutive answers (how much the delay wobbles). Needs two in a row. */
  jitter: number | null;
  /** Share of requests with no answer, 0–1. */
  loss: number;
  sent: number;
  lost: number;
}

export function latencyStats(points: readonly PingPoint[]): LatencyStats {
  const answered = points.flatMap((p) => (p.ms == null ? [] : [p.ms]));
  const lost = points.length - answered.length;
  let diffs = 0;
  let n = 0;
  for (let i = 1; i < points.length; i++) {
    const a = points[i - 1]?.ms;
    const b = points[i]?.ms;
    if (a != null && b != null) {
      diffs += Math.abs(b - a);
      n += 1;
    }
  }
  return {
    last: points.at(-1)?.ms ?? null,
    average: answered.length ? answered.reduce((s, v) => s + v, 0) / answered.length : null,
    jitter: n ? diffs / n : null,
    loss: points.length ? lost / points.length : 0,
    sent: points.length,
    lost,
  };
}

/** "0.4 ms", "3.2 ms", "14 ms", "1.2 s". */
export function msText(ms: number): string {
  if (ms >= 1000) return `${(ms / 1000).toFixed(1)} s`;
  if (ms >= 10) return `${Math.round(ms)} ms`;
  return `${ms < 0.1 ? "<0.1" : ms.toFixed(1)} ms`;
}

/** "0%", "3%", "0.5%". */
export function lossText(loss: number): string {
  const p = loss * 100;
  if (p === 0) return "0%";
  return p < 1 ? `${p.toFixed(1)}%` : `${Math.round(p)}%`;
}

/** 1 536 → "1.5 KB"; binary units labelled KB/MB/GB, like Explorer. */
export function bytesText(bytes: number): string {
  const units = ["B", "KB", "MB", "GB", "TB"];
  let v = bytes;
  let i = 0;
  while (v >= 1024 && i < units.length - 1) {
    v /= 1024;
    i += 1;
  }
  return `${i === 0 ? Math.round(v) : v >= 100 ? v.toFixed(0) : v.toFixed(1)} ${units[i]}`;
}

/**
 * Throughput as a share of the radio link rate, each way. Only meaningful when the Wi-Fi adapter
 * carries all of this PC's traffic: the counters cover every adapter.
 */
export function utilisation(rxBytesPerS: number, txBytesPerS: number, rxMbps: number | null | undefined, txMbps: number | null | undefined) {
  const share = (bytes: number, mbps: number | null | undefined) => (mbps && mbps > 0 ? Math.min(1, (bytes * 8) / (mbps * 1e6)) : null);
  return { rx: share(rxBytesPerS, rxMbps), tx: share(txBytesPerS, txMbps) };
}

/** "<1%", "12%". */
export function shareText(share: number): string {
  const p = share * 100;
  return p > 0 && p < 1 ? "<1%" : `${Math.round(p)}%`;
}

/**
 * Whether Wi-Fi is this PC's only connected adapter, so all counted traffic went over it. `null`
 * when the adapter list isn't known.
 */
export function wifiCarriesAll(adapters: readonly NetworkAdapter[] | null): boolean | null {
  if (!adapters) return null;
  const connected = adapters.filter((a) => a.connected);
  return connected.length > 0 && connected.every((a) => a.kind === "wifi");
}

/** A round top for a bytes-per-second axis: 1, 2 or 5 × 10ⁿ bits per second, at least 1 Mbps. */
export function niceTop(maxBytesPerS: number): number {
  const bits = Math.max(1e6, maxBytesPerS * 8 * 1.1);
  const exp = 10 ** Math.floor(Math.log10(bits));
  const step = [1, 2, 5, 10].find((m) => m * exp >= bits) ?? 10;
  return (step * exp) / 8;
}

/** A round top for a milliseconds axis: 10, 20, 50, 100, … at least 10 ms. */
export function niceMsTop(maxMs: number): number {
  const v = Math.max(10, maxMs * 1.15);
  const exp = 10 ** Math.floor(Math.log10(v));
  return ([1, 2, 5, 10].find((m) => m * exp >= v) ?? 10) * exp;
}

/**
 * A plain-language note, only when the router's answers call for one: lost requests first, then
 * slow ones. Needs 15 requests (half a minute) before it says anything.
 */
export function latencyTip(gateway: LatencyStats): string | null {
  if (gateway.sent < 15) return null;
  if (gateway.loss >= 0.05) {
    return `${lossText(gateway.loss)} of requests to your router got no answer in the last ${gateway.sent * 2 >= 100 ? "2 minutes" : `${gateway.sent * 2} seconds`}. On Wi-Fi that usually means interference or a weak signal: moving closer or using 5 GHz often helps.`;
  }
  if (gateway.average != null && gateway.average >= 30) {
    return `Your router takes ${msText(gateway.average)} on average to answer; on a home network it's usually under 10 ms. A busy network or a weak signal can cause this, though some routers answer pings slowly on purpose.`;
  }
  return null;
}

/**
 * A host typed in Settings, checked as the backend checks it: an IP address, or a name of letters,
 * digits, hyphens and dots. `null` when it's fine, otherwise why not.
 */
export function hostProblem(raw: string): string | null {
  const host = raw.trim();
  if (!host) return "Enter a host name or an IP address";
  if (host.includes(":")) return "Only IPv4 addresses and host names can be pinged in this version";
  const name = host.endsWith(".") ? host.slice(0, -1) : host;
  const labels = name.split(".");
  const label = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/;
  if (/^[0-9.]+$/.test(name)) {
    const parts = labels.map(Number);
    const ipv4 = labels.length === 4 && labels.every((l) => /^\d{1,3}$/.test(l)) && parts.every((n) => n <= 255);
    return ipv4 ? null : `“${host}” isn't a valid IP address`;
  }
  if (name.length > 253 || !labels.every((l) => label.test(l))) return `“${host}” isn't a host name or an IP address`;
  return null;
}
