import type { ChannelAdvice, ChannelLoad, ChannelSpan, Congestion, WifiBand } from "../../lib/bindings";
import { BAND_LABEL } from "./wifiView";

/** Text and colour for each bucket. The colour marks the strip; the word says it. */
export const CONGESTION: Record<Congestion, { label: string; color: string }> = {
  clear: { label: "Clear", color: "var(--sig-excellent)" },
  busy: { label: "Busy", color: "var(--sig-fair)" },
  crowded: { label: "Crowded", color: "var(--sig-weak)" },
};

/** The backend's buckets (fp_engine::wifi::channels), for the explanation. */
export const BUSY_FROM = 1;
export const CROWDED_FROM = 2.5;

/** Channel numbers under each band's strip; others are named on hover. */
const TICKS: Record<WifiBand, readonly number[]> = {
  ghz24: [1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14],
  ghz5: [36, 52, 64, 100, 116, 132, 149, 165, 177],
  ghz6: [1, 33, 65, 97, 129, 161, 193, 225],
};

/** A squeezed stretch of unused spectrum (5 GHz 5330–5490 MHz) is drawn this wide, in MHz. */
const GAP_MHZ = 14;

export interface BandAxis {
  /** Stretches of spectrum drawn, in MHz, lowest first. */
  segments: { from: number; to: number }[];
  /** Total width in MHz, squeezed gaps included. */
  total: number;
}

/**
 * A band's x-axis: frequency, so a 2.4 GHz network's overlap with its neighbours is where it really
 * is, and an 80 MHz network is four channels wide. Unused spectrum between channels is squeezed.
 */
export function bandAxis(loads: readonly ChannelLoad[], spans: readonly ChannelSpan[] = []): BandAxis {
  const segments: { from: number; to: number }[] = [];
  for (const l of [...loads].sort((a, b) => a.centerMhz - b.centerMhz)) {
    const [lo, hi] = [l.centerMhz - 10, l.centerMhz + 10];
    const last = segments.at(-1);
    if (last && lo - last.to <= 20) last.to = Math.max(last.to, hi);
    else segments.push({ from: lo, to: hi });
  }
  for (const s of spans) {
    const seg = segments.find((g) => s.highMhz > g.from && s.lowMhz < g.to);
    if (seg) {
      seg.from = Math.min(seg.from, s.lowMhz);
      seg.to = Math.max(seg.to, s.highMhz);
    }
  }
  const total = segments.reduce((sum, g) => sum + g.to - g.from, 0) + GAP_MHZ * Math.max(0, segments.length - 1);
  return { segments, total: total || 1 };
}

/** Where a frequency sits along the axis, 0–1. */
export function xAt(axis: BandAxis, mhz: number): number {
  let offset = 0;
  for (const [i, g] of axis.segments.entries()) {
    if (mhz <= g.to || i === axis.segments.length - 1) return (offset + Math.min(g.to - g.from, Math.max(0, mhz - g.from))) / axis.total;
    offset += g.to - g.from + GAP_MHZ;
  }
  return 0;
}

/** The middle of each squeezed gap, 0–1 (drawn as a break in the axis). */
export function gapsOf(axis: BandAxis): number[] {
  const out: number[] = [];
  let offset = 0;
  for (const [i, g] of axis.segments.entries()) {
    offset += g.to - g.from;
    if (i < axis.segments.length - 1) out.push((offset + GAP_MHZ / 2) / axis.total);
    offset += GAP_MHZ;
  }
  return out;
}

export const ticksFor = (band: WifiBand, loads: readonly ChannelLoad[]): ChannelLoad[] => loads.filter((l) => TICKS[band].includes(l.channel));

/**
 * A rounded hill from x0 to x1 (any units): steep shoulders, a flat top. With a non-uniform view box
 * it stays a hill, just wider or narrower.
 */
export function hillPath(x0: number, x1: number, top: number, base: number): string {
  const e = (x1 - x0) * 0.36;
  const f = (n: number) => n.toFixed(2);
  return [
    `M${f(x0)},${f(base)}`,
    `C${f(x0 + e * 0.55)},${f(base)} ${f(x0 + e * 0.45)},${f(top)} ${f(x0 + e)},${f(top)}`,
    `L${f(x1 - e)},${f(top)}`,
    `C${f(x1 - e * 0.45)},${f(top)} ${f(x1 - e * 0.55)},${f(base)} ${f(x1)},${f(base)}`,
    "Z",
  ].join("");
}

/** "6", or "36–48" for a wide channel. */
export const spanText = (s: ChannelSpan): string => (s.first === s.last ? `${s.first}` : `${s.first}–${s.last}`);

const plural = (n: number, one: string, many = `${one}s`) => `${n} ${n === 1 ? one : many}`;
const isDfs = (s: ChannelSpan) => s.lowMhz < 5730 && s.highMhz > 5250;

/** "Channels 1 and 6 are", "Channel 1 is", "Channels 149–161 are". */
function choicesText(spans: readonly ChannelSpan[]): string {
  const names = spans.map(spanText);
  const many = names.length > 1 || spans.some((s) => s.first !== s.last);
  return `${many ? "Channels" : "Channel"} ${names.join(" and ")} ${many ? "are" : "is"}`;
}

/** "channel 10", "channel 36 (36–48 at 80 MHz)". */
function ownText(a: ChannelAdvice): string {
  return a.span.first === a.span.last ? `channel ${a.channel}` : `channel ${a.channel} (${spanText(a.span)} at ${a.widthMhz ?? (a.span.highMhz - a.span.lowMhz)} MHz)`;
}

export interface AdviceText {
  title: string;
  lines: string[];
  /** A change would likely help. */
  act: boolean;
}

/**
 * The recommendation card (§6), in plain words. `ssid` is this PC's network, to tell "this network"
 * from another name the router uses on the other band.
 */
export function adviceText(a: ChannelAdvice, ssid: string | null): AdviceText {
  const level = CONGESTION[a.congestion].label.toLowerCase();
  const title = `Channel ${a.channel} is ${level} here`;
  const overlaps = `overlaps with ${plural(a.overlapping, "nearby network")}`;
  const lines: string[] = [];
  if (a.quieter.length > 0) {
    lines.push(`Your router uses ${ownText(a)}, which ${overlaps}. ${choicesText(a.quieter)} quieter here. You can change this in your router's settings.`);
    if (a.quieter.some(isDfs)) lines.push("Channels 52–144 use radar detection: a router must leave them at once if it hears radar, so some avoid them.");
  } else if (a.congestion === "clear") {
    lines.push(a.overlapping > 0 ? `It ${overlaps}, but not enough to matter. No change needed.` : "No other network overlaps it. No change needed.");
  } else {
    lines.push(`It ${overlaps}, but no other channel is clearly quieter here, so changing it probably wouldn't help.`);
  }
  const other = a.otherBand;
  if (other) {
    const name = other.hidden ? "a hidden network" : other.ssid === ssid ? "this network" : `“${other.ssid}”`;
    lines.push(`Your router also broadcasts ${name} on ${BAND_LABEL[other.band]}, which has more room. Near the router, connecting there usually gives a faster, steadier connection.`);
  }
  return { title, lines, act: a.quieter.length > 0 || other != null };
}

/** Runs of neighbouring channels with the same bucket: "1, 6", "2–5". */
function runs(loads: readonly ChannelLoad[], level: Congestion): string[] {
  const out: string[] = [];
  let start: ChannelLoad | null = null;
  let prev: ChannelLoad | null = null;
  const close = () => {
    if (start && prev) out.push(start === prev ? `${start.channel}` : `${start.channel}–${prev.channel}`);
    start = null;
  };
  for (const l of loads) {
    if (l.congestion === level) {
      start ??= l;
      prev = l;
    } else {
      close();
    }
  }
  close();
  return out;
}

/** "Crowded: channels 1, 6. Busy: channels 2–5, 7. The rest are clear." */
export function stripSummary(loads: readonly ChannelLoad[]): string {
  const crowded = runs(loads, "crowded");
  const busy = runs(loads, "busy");
  if (!crowded.length && !busy.length) return "Every channel is clear.";
  const parts: string[] = [];
  const list = (r: string[]) => `${r.length === 1 && !r[0]?.includes("–") ? "channel" : "channels"} ${r.join(", ")}`;
  if (crowded.length) parts.push(`Crowded: ${list(crowded)}.`);
  if (busy.length) parts.push(`Busy: ${list(busy)}.`);
  parts.push(loads.some((l) => l.congestion === "clear") ? "The rest are clear." : "None are clear.");
  return parts.join(" ");
}

/** The busiest channel, if any is more than clear. */
export function busiest(loads: readonly ChannelLoad[]): ChannelLoad | null {
  const top = [...loads].sort((a, b) => (b.score ?? 0) - (a.score ?? 0))[0];
  return top && top.congestion !== "clear" ? top : null;
}

/** "Channel 6 · Busy · 3 networks overlap it". */
export function loadText(l: ChannelLoad): string {
  const nets = l.networks === 0 ? "no network overlaps it" : `${plural(l.networks, "network")} overlap${l.networks === 1 ? "s" : ""} it`;
  return `Channel ${l.channel} · ${CONGESTION[l.congestion].label} · ${nets}`;
}
