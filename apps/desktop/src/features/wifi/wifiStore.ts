import { useEffect, useState } from "react";
import { create } from "zustand";
import { commands, type WifiLinkState, type WifiView } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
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
      const { view, link } = await mockData();
      set({ ...showView(view), ready: true, askedMs: view.scannedMs, link: { status: "ready", state: { kind: "connected", link }, atMs: Date.now() } });
      return;
    }
    try {
      const view = await commands.wifiView();
      const cur = get();
      // A recent scan (from an earlier visit) counts, so returning to the page doesn't rescan at once.
      const askedMs = Math.max(cur.askedMs ?? 0, view.scannedMs ?? 0) || null;
      // A scan that finished first is newer than this view.
      set(cur.view && cur.view.scans > view.scans ? { askedMs } : { ...showView(view), askedMs });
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
        set(showView(view));
      } else {
        set(showView(await commands.wifiScan()));
      }
    } catch (e) {
      set({ error: message(e) });
    } finally {
      set({ scanning: false });
    }
  },
  refreshLink: async () => {
    if (get().mode !== "desktop" || get().linking) return;
    set({ linking: true });
    try {
      const state = await commands.wifiLink();
      set({ link: { status: "ready", state, atMs: Date.now() } });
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

/** How often the connection card refreshes while the page is in front. */
export const LINK_EVERY_MS = 5_000;

/**
 * Scans every `everyS` seconds (never under 15 s; 0 = off) and refreshes the connection every
 * 5 s, only while `active`. One 1 Hz check, and nothing at all while the page is hidden.
 */
export function useWifiPolling(everyS: number, active: boolean) {
  useEffect(() => {
    if (!active) return;
    const tick = () => {
      const s = useWifi.getState();
      const now = Date.now();
      if (everyS > 0 && s.ready && !s.scanning && (s.askedMs === null || now - s.askedMs >= Math.max(15, everyS) * 1000)) void s.scan();
      if (s.link.status === "idle" || now - s.link.atMs >= LINK_EVERY_MS) void s.refreshLink();
    };
    tick();
    const id = window.setInterval(tick, 1000);
    return () => window.clearInterval(id);
  }, [everyS, active]);
}
