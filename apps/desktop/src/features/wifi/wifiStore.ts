import { useEffect, useState } from "react";
import { create } from "zustand";
import { useSettings } from "../../app/stores/settings";
import { toast } from "../../app/stores/toasts";
import { commands, type WifiLinkState, type WifiView } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { SAMPLE_MS, WEAKENING_EVERY_MS, addSample, sampleOf, weakeningAlert, type SignalSample } from "./signalHistory";
import { newNetworkAlert } from "./wifiAlerts";
import { useWifiBadge } from "./wifiBadge";
import { liveCount, type WifiFilter } from "./wifiView";

/** Dev builds only: `?mock=wifi` shows made-up networks under a MOCK DATA ribbon (R4). */
export function isMockWifi(): boolean {
  if (!import.meta.env.DEV || typeof window === "undefined") return false;
  return new URLSearchParams(window.location.search).get("mock") === "wifi";
}

export type LinkLoad =
  | { status: "idle" }
  | { status: "ready"; state: WifiLinkState; atMs: number }
  | { status: "error"; message: string; atMs: number };

interface WifiStore {
  /** "preview": the browser UI preview, which has no backend (and no mock asked for). */
  mode: "desktop" | "mock" | "preview";
  /** The first view has arrived (or failed): polling waits for it so a recent scan isn't repeated. */
  ready: boolean;
  view: WifiView | null;
  scanning: boolean;
  /** When this window last asked for a scan (the backend may have answered from its 15 s throttle). */
  askedMs: number | null;
  /** The call itself failed (not a scan problem, which is in `view.problem`). */
  error: string | null;
  link: LinkLoad;
  linking: boolean;
  /** The Signal tab's readings of this PC's connection: the last 5 minutes, memory only. */
  samples: SignalSample[];
  /** Networks heard this session (null until the first list), for "New network nearby". */
  known: Set<string> | null;
  /** When "Connection is weakening" last showed. */
  weakAlertMs: number;
  filters: WifiFilter[];
  expanded: string[];
  /** Show full BSSIDs instead of masked ones. Not remembered. */
  reveal: boolean;
  /** Pointed at in the radar or the list: an access point's key or a network's key. */
  hovered: string | null;
  /** The access point whose details the side panel shows. */
  selected: string | null;
  /** The person asked for 3D despite software graphics or Reduce motion. This session only. */
  force3d: boolean;
  /** The 3D view failed (no context, lost context, an error): 2D for the rest of the session. */
  radar3dFailed: boolean;
  init: () => Promise<void>;
  scan: () => Promise<void>;
  refreshLink: () => Promise<void>;
  openLocationSettings: () => Promise<boolean>;
  toggleFilter: (f: WifiFilter) => void;
  clearFilters: () => void;
  toggleExpanded: (key: string) => void;
  setReveal: (on: boolean) => void;
  setHovered: (key: string | null) => void;
  select: (key: string | null) => void;
  setForce3d: (on: boolean) => void;
  fail3d: () => void;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

function showView(view: WifiView): Partial<WifiStore> {
  useWifiBadge.setState({ count: view.problem ? null : liveCount(view.networks) });
  return { view, error: null };
}

/** A fresh scan: the view, plus "New network nearby" when something new turned up (one per scan). */
function showScan(view: WifiView, known: Set<string> | null): Partial<WifiStore> {
  if (view.problem) return showView(view);
  const alert = newNetworkAlert(known, view.networks, view.namesHidden);
  if (alert.title && useSettings.getState().wifiAlerts.newNetworks) toast({ title: alert.title });
  return { ...showView(view), known: alert.known };
}

/** Dev mock only: a connection whose signal drifts and wobbles, so the Signal tab has something to show. */
function mockLinkState(link: Extract<WifiLinkState, { kind: "connected" }>["link"], t: number): WifiLinkState {
  const dbm = Math.round(-58 + 7 * Math.sin(t / 40_000) + 2.5 * Math.sin(t / 3_100) + (Math.random() - 0.5) * 2);
  const percent = Math.min(100, Math.max(0, 2 * (dbm + 100)));
  const quality = dbm >= -55 ? "excellent" : dbm >= -67 ? "good" : dbm >= -75 ? "fair" : "weak";
  return { kind: "connected", link: { ...link, signal: { dbm, percent, reported: false, quality } } };
}

async function mockData() {
  // Dead code in release builds, so the made-up networks aren't even shipped there (R4).
  if (!import.meta.env.DEV) throw new Error("Mock data exists only in dev builds");
  const f = await import("./fixtures");
  // Shift the fixed fixture clock to now, so "3 s ago" and "new" read naturally.
  const shift = Date.now() - f.MOCK_NOW;
  const view = f.mockView();
  view.scannedMs = (view.scannedMs ?? f.MOCK_NOW) + shift;
  view.nextScanMs = (view.nextScanMs ?? f.MOCK_NOW) + shift;
  for (const n of view.networks) {
    for (const a of n.aps) {
      a.firstSeenMs = (a.firstSeenMs ?? f.MOCK_NOW) + shift;
      a.lastSeenMs = (a.lastSeenMs ?? f.MOCK_NOW) + shift;
    }
  }
  return { view, link: f.mockLink() };
}

export const useWifi = create<WifiStore>((set, get) => ({
  mode: inDesktopApp() ? "desktop" : isMockWifi() ? "mock" : "preview",
  ready: false,
  view: null,
  scanning: false,
  askedMs: null,
  error: null,
  link: { status: "idle" },
  linking: false,
  samples: [],
  known: null,
  weakAlertMs: 0,
  filters: [],
  expanded: [],
  reveal: false,
  hovered: null,
  selected: null,
  force3d: false,
  radar3dFailed: false,
  init: async () => {
    const { mode } = get();
    if (mode === "preview") return;
    if (mode === "mock") {
      const { view } = await mockData();
      set({ ...showScan(view, null), ready: true, askedMs: view.scannedMs });
      void get().refreshLink();
      return;
    }
    try {
      const view = await commands.wifiView();
      const cur = get();
      // A recent scan (from an earlier visit) counts, so returning to the page doesn't rescan at once.
      const askedMs = Math.max(cur.askedMs ?? 0, view.scannedMs ?? 0) || null;
      // A scan that finished first is newer than this view.
      set(cur.view && cur.view.scans > view.scans ? { askedMs } : { ...showScan(view, cur.known), askedMs });
    } catch (e) {
      set({ error: message(e) });
    } finally {
      set({ ready: true });
    }
    void get().refreshLink();
  },
  scan: async () => {
    const { mode, scanning } = get();
    if (mode === "preview" || scanning) return;
    set({ scanning: true, askedMs: Date.now() });
    try {
      if (mode === "mock") {
        await new Promise((r) => setTimeout(r, 1200));
        const { view } = await mockData();
        set(showScan(view, get().known));
      } else {
        set(showScan(await commands.wifiScan(), get().known));
      }
    } catch (e) {
      set({ error: message(e) });
    } finally {
      set({ scanning: false });
    }
  },
  refreshLink: async () => {
    const { mode, linking } = get();
    if (mode === "preview" || linking) return;
    set({ linking: true });
    try {
      const state = mode === "mock" ? mockLinkState((await mockData()).link, Date.now()) : await commands.wifiLink();
      const now = Date.now();
      const sample = sampleOf(state, now);
      const samples = sample ? addSample(get().samples, sample) : get().samples;
      set({ link: { status: "ready", state, atMs: now }, samples });
      const weak = sample ? weakeningAlert(samples, now) : null;
      if (weak && now - get().weakAlertMs >= WEAKENING_EVERY_MS && useSettings.getState().wifiAlerts.weakening) {
        toast({ title: "Connection is weakening", body: weak, tone: "warn" });
        set({ weakAlertMs: now });
      }
    } catch (e) {
      set({ link: { status: "error", message: message(e), atMs: Date.now() } });
    } finally {
      set({ linking: false });
    }
  },
  openLocationSettings: async () => {
    if (get().mode !== "desktop") return false;
    try {
      return await commands.wifiOpenLocationSettings();
    } catch {
      return false;
    }
  },
  toggleFilter: (f) => set((s) => ({ filters: s.filters.includes(f) ? s.filters.filter((x) => x !== f) : [...s.filters, f] })),
  clearFilters: () => set({ filters: [] }),
  toggleExpanded: (key) => set((s) => ({ expanded: s.expanded.includes(key) ? s.expanded.filter((k) => k !== key) : [...s.expanded, key] })),
  setReveal: (reveal) => set({ reveal }),
  setHovered: (hovered) => set((s) => (s.hovered === hovered ? s : { hovered })),
  select: (selected) => set({ selected }),
  setForce3d: (force3d) => set({ force3d }),
  fail3d: () => set({ radar3dFailed: true }),
}));

/** True while the page can be seen and the window has focus: the only time FixPoint scans. */
export function usePageActive(): boolean {
  const read = () => typeof document !== "undefined" && !document.hidden && document.hasFocus();
  const [active, setActive] = useState(read);
  useEffect(() => {
    const update = () => setActive(read());
    window.addEventListener("focus", update);
    window.addEventListener("blur", update);
    document.addEventListener("visibilitychange", update);
    update();
    return () => {
      window.removeEventListener("focus", update);
      window.removeEventListener("blur", update);
      document.removeEventListener("visibilitychange", update);
    };
  }, []);
  return active;
}

/** How often the connection is read while the page is in front: the Signal tab's sampling (§4). */
export const LINK_EVERY_MS = SAMPLE_MS;

/**
 * Scans every `everyS` seconds (never under 15 s; 0 = off) and reads the connection every 2 s, only
 * while `active`. One 1 Hz check, and nothing at all while the page is hidden.
 */
export function useWifiPolling(everyS: number, active: boolean) {
  useEffect(() => {
    if (!active) return;
    const tick = () => {
      const s = useWifi.getState();
      const now = Date.now();
      if (everyS > 0 && s.ready && !s.scanning && (s.askedMs === null || now - s.askedMs >= Math.max(15, everyS) * 1000)) void s.scan();
      // A reading lands a little after the tick that asked for it: half a tick of slack keeps it at
      // every 2 s rather than every 3.
      if (s.link.status === "idle" || now - s.link.atMs >= LINK_EVERY_MS - 500) void s.refreshLink();
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, [everyS, active]);
}
