import { useEffect } from "react";
import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import { commands, type DriverMessage, type DriverStatus } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { useSettings } from "../../app/stores/settings";
import { useDevices } from "./devicesStore";
import { applyDriverMessage, isDone, newCheck, type CheckView } from "./driverView";

interface DriversStore {
  /** Null in the browser preview or before the backend answered. */
  status: DriverStatus | null;
  searching: boolean;
  searchStartedMs: number | null;
  searchError: string | null;
  /** The running (or last) download & check. */
  check: CheckView | null;
  /** fwupd (Linux): a search is running, since when, and why the last one failed. */
  firmwareSearching: boolean;
  firmwareStartedMs: number | null;
  firmwareError: string | null;
  search: () => Promise<void>;
  searchFirmware: () => Promise<void>;
  startCheck: (key: string) => Promise<void>;
  dismissCheck: () => void;
}

export const useDrivers = create<DriversStore>((set, get) => ({
  status: null,
  searching: false,
  searchStartedMs: null,
  searchError: null,
  check: null,
  firmwareSearching: false,
  firmwareStartedMs: null,
  firmwareError: null,
  search: async () => {
    if (!inDesktopApp() || get().searching) return;
    set({ searching: true, searchStartedMs: Date.now(), searchError: null });
    try {
      const out = await commands.driversSearch();
      if (out.kind === "failed") set({ searchError: out.reason });
      set({ status: await commands.driversStatus() });
      // The device list shows "possibly outdated" from the search.
      void useDevices.getState().refresh();
    } catch (e) {
      set({ searchError: String(e) });
    } finally {
      set({ searching: false, searchStartedMs: null });
    }
  },
  searchFirmware: async () => {
    if (!inDesktopApp() || get().firmwareSearching) return;
    set({ firmwareSearching: true, firmwareStartedMs: Date.now(), firmwareError: null });
    try {
      const out = await commands.firmwareSearch();
      if (out.kind === "failed") set({ firmwareError: out.reason });
      set({ status: await commands.driversStatus() });
    } catch (e) {
      set({ firmwareError: String(e) });
    } finally {
      set({ firmwareSearching: false, firmwareStartedMs: null });
    }
  },
  startCheck: async (key) => {
    const live = get().check;
    if (!inDesktopApp() || (live && !isDone(live))) return;
    set({ check: newCheck(key, Date.now()) });
    const channel = new Channel<DriverMessage>();
    channel.onmessage = (msg) => {
      set((s) => (s.check?.key === key ? { check: applyDriverMessage(s.check, msg) } : {}));
      if (msg.kind === "finished" || msg.kind === "failed") {
        void commands.driversStatus().then((status) => set({ status }));
        if (msg.kind === "finished") void useDevices.getState().refresh();
      }
    };
    try {
      const started = await commands.driversCheck(key, channel);
      if (!started) set({ check: { ...newCheck(key, Date.now()), error: "Another download & check is still running." } });
    } catch (e) {
      set({ check: { ...newCheck(key, Date.now()), error: String(e) } });
    }
  },
  dismissCheck: () => set({ check: null }),
}));

/** Mounted once (App): the backend follows Settings → Network, now and on change. */
export function useDriverLookupsSync() {
  useEffect(() => {
    if (!inDesktopApp()) return;
    const push = (allowed: boolean) =>
      commands
        .driversConfigure(allowed)
        .then((status) => useDrivers.setState({ status }))
        .catch(() => undefined);
    void push(useSettings.getState().driverLookups);
    return useSettings.subscribe((s, prev) => {
      if (s.driverLookups !== prev.driverLookups) void push(s.driverLookups);
    });
  }, []);
}
