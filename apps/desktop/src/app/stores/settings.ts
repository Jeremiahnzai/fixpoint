import { create } from "zustand";
import { createJSONStorage, persist, type StateStorage } from "zustand/middleware";

export type ThemePref = "system" | "dark" | "light";

/** Wi-Fi Radar auto-scan, in seconds; 0 = off. Never faster than 15 s. */
export const WIFI_AUTO_SCAN = [15, 30, 60, 0] as const;
export type WifiAutoScan = (typeof WIFI_AUTO_SCAN)[number];

export const RETENTION_DAYS = [7, 14, 30] as const;

/** Screen-time choices (H9): off by default; memory only unless `persist` is on. */
export interface ScreenTimePrefs {
  enabled: boolean;
  persist: boolean;
  retentionDays: (typeof RETENTION_DAYS)[number];
}

/** Repair log files (Settings → Logs): off by default, bounded, deletable. */
export interface LogPrefs {
  enabled: boolean;
  retentionDays: (typeof RETENTION_DAYS)[number];
}

interface SettingsState {
  theme: ThemePref;
  plainLanguage: boolean;
  sidebarCollapsed: boolean;
  screenTime: ScreenTimePrefs;
  logs: LogPrefs;
  /** Settings → Network: ask Windows Update for driver updates. Off by default. */
  driverLookups: boolean;
  /** Wi-Fi Radar: scan every N seconds while the page is in front (0 = only when asked). */
  wifiAutoScan: WifiAutoScan;
  /** Low-resource mode: the Wi-Fi Radar uses the flat 2D view and stops its sweep. Off by default. */
  lowResource: boolean;
  setTheme: (theme: ThemePref) => void;
  setPlainLanguage: (on: boolean) => void;
  toggleSidebar: () => void;
  setScreenTime: (patch: Partial<ScreenTimePrefs>) => void;
  setLogs: (patch: Partial<LogPrefs>) => void;
  setDriverLookups: (on: boolean) => void;
  setWifiAutoScan: (s: WifiAutoScan) => void;
  setLowResource: (on: boolean) => void;
}

/** Small UI preferences only (H1). Storage failures fall back to in-memory defaults. */
const safeStorage: StateStorage = {
  getItem: (k) => {
    try {
      return localStorage.getItem(k);
    } catch {
      return null;
    }
  },
  setItem: (k, v) => {
    try {
      localStorage.setItem(k, v);
    } catch {
      /* preferences simply won't persist */
    }
  },
  removeItem: (k) => {
    try {
      localStorage.removeItem(k);
    } catch {
      /* ignore */
    }
  },
};

export const useSettings = create<SettingsState>()(
  persist(
    (set) => ({
      theme: "dark",
      plainLanguage: false,
      sidebarCollapsed: false,
      screenTime: { enabled: false, persist: false, retentionDays: 7 },
      logs: { enabled: false, retentionDays: 14 },
      driverLookups: false,
      wifiAutoScan: 30,
      lowResource: false,
      setTheme: (theme) => set({ theme }),
      setPlainLanguage: (plainLanguage) => set({ plainLanguage }),
      toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
      setScreenTime: (patch) => set((s) => ({ screenTime: { ...s.screenTime, ...patch } })),
      setLogs: (patch) => set((s) => ({ logs: { ...s.logs, ...patch } })),
      setDriverLookups: (driverLookups) => set({ driverLookups }),
      setWifiAutoScan: (wifiAutoScan) => set({ wifiAutoScan }),
      setLowResource: (lowResource) => set({ lowResource }),
    }),
    {
      name: "fixpoint.settings.v1",
      storage: createJSONStorage(() => safeStorage),
      partialize: ({ theme, plainLanguage, sidebarCollapsed, screenTime, logs, driverLookups, wifiAutoScan, lowResource }) => ({
        theme,
        plainLanguage,
        sidebarCollapsed,
        screenTime,
        logs,
        driverLookups,
        wifiAutoScan,
        lowResource,
      }),
    },
  ),
);
