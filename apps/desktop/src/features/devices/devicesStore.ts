import { create } from "zustand";
import { commands, type DevicesReport, type FeatureId } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";

export type DevicesLoad =
  | { status: "idle" }
  | { status: "loading"; previous: DevicesReport | null }
  | { status: "ready"; report: DevicesReport }
  | { status: "preview" }
  | { status: "error"; message: string };

export type Selection = { type: "feature"; id: FeatureId } | { type: "device"; key: string } | null;

interface DevicesStore {
  load: DevicesLoad;
  selection: Selection;
  problemsOnly: boolean;
  refresh: () => Promise<void>;
  /** Loads once per session; the Refresh button reloads. Memory only (H1). */
  ensure: () => void;
  select: (s: Selection) => void;
  setProblemsOnly: (v: boolean) => void;
}

export const useDevices = create<DevicesStore>((set, get) => ({
  load: { status: "idle" },
  selection: null,
  problemsOnly: false,
  refresh: async () => {
    if (!inDesktopApp()) {
      set({ load: { status: "preview" } });
      return;
    }
    const current = get().load;
    if (current.status === "loading") return;
    set({ load: { status: "loading", previous: current.status === "ready" ? current.report : null } });
    try {
      set({ load: { status: "ready", report: await commands.devicesReport() } });
    } catch (e) {
      set({ load: { status: "error", message: e instanceof Error ? e.message : String(e) } });
    }
  },
  ensure: () => {
    if (get().load.status === "idle") void get().refresh();
  },
  select: (selection) => set({ selection }),
  setProblemsOnly: (problemsOnly) => set({ problemsOnly }),
}));

/** The report to show: fresh, or the previous one while a refresh is in flight. */
export function shownReport(l: DevicesLoad): DevicesReport | null {
  if (l.status === "ready") return l.report;
  if (l.status === "loading") return l.previous;
  return null;
}
