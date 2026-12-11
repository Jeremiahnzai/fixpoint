import { create } from "zustand";
import { createJSONStorage, persist, type StateStorage } from "zustand/middleware";

export type ThemePref = "system" | "dark" | "light";

export const RETENTION_DAYS = [7, 14, 30] as const;

/** Screen-time choices (H9): off by default; memory only unless `persist` is on. */
export interface ScreenTimePrefs {
  enabled: boolean;
  persist: boolean;
  retentionDays: (typeof RETENTION_DAYS)[number];
}

interface SettingsState {
  theme: ThemePref;
  plainLanguage: boolean;
  sidebarCollapsed: boolean;
  screenTime: ScreenTimePrefs;
  setTheme: (theme: ThemePref) => void;
  setPlainLanguage: (on: boolean) => void;
  toggleSidebar: () => void;
  setScreenTime: (patch: Partial<ScreenTimePrefs>) => void;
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
      setTheme: (theme) => set({ theme }),
      setPlainLanguage: (plainLanguage) => set({ plainLanguage }),
      toggleSidebar: () => set((s) => ({ sidebarCollapsed: !s.sidebarCollapsed })),
      setScreenTime: (patch) => set((s) => ({ screenTime: { ...s.screenTime, ...patch } })),
    }),
    {
      name: "fixpoint.settings.v1",
      storage: createJSONStorage(() => safeStorage),
      partialize: ({ theme, plainLanguage, sidebarCollapsed, screenTime }) => ({
        theme,
        plainLanguage,
        sidebarCollapsed,
        screenTime,
      }),
    },
  ),
);
