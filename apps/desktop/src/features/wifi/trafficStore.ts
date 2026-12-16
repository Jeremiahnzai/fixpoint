import { useEffect, useState } from "react";
import { create } from "zustand";
import { commands, type MetricsSample, type PingResult, type PingTarget } from "../../lib/bindings";
import type { LinkLoad } from "./wifiStore";
import { useLive } from "../overview/liveStore";
import { NO_TOTALS, PING_MS, addPing, addTotals, addTraffic, type PingPoint, type Totals, type TrafficPoint } from "./trafficHistory";
import { useWifi } from "./wifiStore";

export type PingKey = "gateway" | "internet";

/** What the last request to one target said, beyond its time: the address, or why it couldn't run. */
export interface PingLine {
  points: PingPoint[];
  address: string | null;
  /** Why there's nothing to ping (no gateway, a bad host, no ping on this system). */
  problem: string | null;
  busy: boolean;
}

const EMPTY_LINE: PingLine = { points: [], address: null, problem: null, busy: false };

interface TrafficStore {
  /** The last 2 minutes of throughput, memory only. */
  points: TrafficPoint[];
  /** Counted while this tab was open, this app session. */
  totals: Totals;
  gateway: PingLine;
  internet: PingLine;
  /** The host the internet readings belong to: a new host starts a new line. */
  internetHost: string | null;
  add: (sample: MetricsSample) => void;
  ping: (key: PingKey, host?: string) => Promise<void>;
}

function problemOf(r: PingResult): string | null {
  switch (r.kind) {
    case "noGateway":
      return "No router to ping: this PC has no default gateway right now.";
    case "badHost":
    case "notSupported":
    case "failed":
      return r.reason;
    default:
      return null;
  }
}

/** Dev mock only: a router a few milliseconds away that sometimes stalls, and an internet host further off. */
function mockPing(target: PingTarget): PingResult {
  const t = Date.now();
  if (target.kind === "gateway") {
    if (Math.random() < 0.03) return { kind: "lost", address: "192.168.1.1" };
    return { kind: "reply", address: "192.168.1.1", ms: 2.2 + Math.abs(Math.sin(t / 9_000)) * 3 + Math.random() * 1.5 };
  }
  return { kind: "reply", address: target.host, ms: 14 + Math.sin(t / 15_000) * 3 + Math.random() * 4 };
}

export const useTraffic = create<TrafficStore>((set, get) => ({
  points: [],
  totals: NO_TOTALS,
  gateway: EMPTY_LINE,
  internet: EMPTY_LINE,
  internetHost: null,
  add: (sample) => {
    if (sample.tMs == null || sample.network.kind !== "value") return;
    const { rxBytesPerS: rx, txBytesPerS: tx } = sample.network.data;
    if (rx == null || tx == null) return;
    const p = { t: sample.tMs, rx, tx };
    const { points, totals } = get();
    set({ points: addTraffic(points, p), totals: addTotals(totals, p, points.at(-1)?.t ?? null) });
  },
  ping: async (key, host) => {
    if (key === "internet" && host !== get().internetHost) set({ internet: EMPTY_LINE, internetHost: host ?? null });
    if (get()[key].busy) return;
    const target: PingTarget = key === "gateway" ? { kind: "gateway" } : { kind: "host", host: host ?? "" };
    set((s) => ({ [key]: { ...s[key], busy: true } }));
    const t = Date.now();
    let result: PingResult;
    try {
      result = useWifi.getState().mode === "mock" ? mockPing(target) : await commands.netPing(target);
    } catch (e) {
      result = { kind: "failed", reason: e instanceof Error ? e.message : String(e) };
    }
    set((s) => {
      // The host changed while this request was out: its answer belongs to the old one.
      if (key === "internet" && host !== s.internetHost) return {};
      const line = s[key];
      if (result.kind === "reply" || result.kind === "lost") {
        const point = { t, ms: result.kind === "reply" ? result.ms : null };
        return { [key]: { points: addPing(line.points, point), address: result.address, problem: null, busy: false } };
      }
      return { [key]: { ...line, problem: problemOf(result), busy: false } };
    });
  },
}));

/** Dev mock only: traffic that swells and fades like a stream with page loads on top. */
function mockSample(t: number): MetricsSample {
  const wave = (Math.sin(t / 20_000) + 1) / 2;
  const burst = Math.random() < 0.12 ? 2_500_000 * Math.random() : 0;
  const rx = 150_000 + wave * 900_000 + burst + Math.random() * 60_000;
  const tx = 20_000 + wave * 60_000 + Math.random() * 15_000;
  const na = { kind: "notSupported", data: { reason: "mock" } } as const;
  return { tMs: t, cpuPercent: na, memory: na, storage: na, battery: na, network: { kind: "value", data: { rxBytesPerS: rx, txBytesPerS: tx } } };
}

/**
 * Feeds the live stream's throughput into the Traffic tab while it's mounted. The caller keeps the
 * stream running with `useLiveSubscription`; in the dev mock, readings are made up once a second.
 */
export function useTrafficFeed(mock: boolean) {
  useEffect(() => {
    const add = useTraffic.getState().add;
    if (mock) {
      const id = window.setInterval(() => add(mockSample(Date.now())), 1000);
      return () => window.clearInterval(id);
    }
    const latest = useLive.getState().latest;
    if (latest) add(latest);
    return useLive.subscribe((s, prev) => {
      if (s.latest && s.latest !== prev.latest) add(s.latest);
    });
  }, [mock]);
}

export interface TrafficTick {
  now: number;
  points: TrafficPoint[];
  totals: Totals;
  gateway: PingLine;
  internet: PingLine;
  link: LinkLoad;
}

function readTick(): TrafficTick {
  const { points, totals, gateway, internet } = useTraffic.getState();
  return { now: Date.now(), points, totals, gateway, internet, link: useWifi.getState().link };
}

/**
 * The Traffic tab's one clock: once a second, the time and the readings as they stand. The tab
 * redraws once per tick however many readings and answers arrived in between (they arrive on their
 * own schedules: throughput at 1 Hz, pings every 2 s, the Wi-Fi link every 2 s).
 */
export function useTrafficTick(): TrafficTick {
  const [tick, setTick] = useState(readTick);
  useEffect(() => {
    const id = window.setInterval(() => setTick(readTick()), 1000);
    return () => window.clearInterval(id);
  }, []);
  return tick;
}

/** True while this window's content can be seen (not minimised, not a hidden tab). */
export function useDocumentVisible(): boolean {
  const read = () => typeof document === "undefined" || !document.hidden;
  const [visible, setVisible] = useState(read);
  useEffect(() => {
    const update = () => setVisible(read());
    document.addEventListener("visibilitychange", update);
    return () => document.removeEventListener("visibilitychange", update);
  }, []);
  return visible;
}

/**
 * Pings the gateway every 2 s, and the internet host too when that's on, only while `active`. A
 * request still waiting for its answer (up to 2 s) is never doubled.
 */
export function usePinging(active: boolean, internetHost: string | null) {
  useEffect(() => {
    if (!active) return;
    const tick = () => {
      const s = useTraffic.getState();
      void s.ping("gateway");
      if (internetHost) void s.ping("internet", internetHost);
    };
    tick();
    const id = window.setInterval(tick, PING_MS);
    return () => window.clearInterval(id);
  }, [active, internetHost]);
}
