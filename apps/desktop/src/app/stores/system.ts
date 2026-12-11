import { create } from "zustand";
import type { AppInfo } from "../../lib/bindings";
import { loadAppInfo } from "../../lib/ipc";

export type AppInfoState =
  | { status: "loading" }
  | { status: "ready"; info: AppInfo }
  | { status: "preview" }
  | { status: "error"; message: string };

interface SystemState {
  appInfo: AppInfoState;
  load: () => Promise<void>;
}

export const useSystem = create<SystemState>((set) => ({
  appInfo: { status: "loading" },
  load: async () => {
    set({ appInfo: { status: "loading" } });
    try {
      const info = await loadAppInfo();
      set({ appInfo: info ? { status: "ready", info } : { status: "preview" } });
    } catch (e) {
      set({ appInfo: { status: "error", message: e instanceof Error ? e.message : String(e) } });
    }
  },
}));
