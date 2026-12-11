import { create } from "zustand";
import { commands, type DeviceInfo } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";

export type DeviceState =
  | { status: "idle" }
  | { status: "loading"; previous: DeviceInfo | null }
  | { status: "ready"; info: DeviceInfo }
  | { status: "preview" }
  | { status: "error"; message: string };

interface DeviceStore {
  device: DeviceState;
  load: () => Promise<void>;
}

export const useDevice = create<DeviceStore>((set, get) => ({
  device: { status: "idle" },
  load: async () => {
    if (!inDesktopApp()) {
      set({ device: { status: "preview" } });
      return;
    }
    const current = get().device;
    if (current.status === "loading") return;
    set({ device: { status: "loading", previous: current.status === "ready" ? current.info : null } });
    try {
      set({ device: { status: "ready", info: await commands.deviceInfo() } });
    } catch (e) {
      set({ device: { status: "error", message: e instanceof Error ? e.message : String(e) } });
    }
  },
}));

/** The info to display: fresh, or the previous copy while a refresh is in flight. */
export function shownInfo(d: DeviceState): DeviceInfo | null {
  if (d.status === "ready") return d.info;
  if (d.status === "loading") return d.previous;
  return null;
}
