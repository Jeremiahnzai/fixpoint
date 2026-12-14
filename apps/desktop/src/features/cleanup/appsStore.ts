import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import { commands, type AppInventory, type InstalledApp, type RecycleResult, type UninstallMessage } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { applyQueueMessage, newQueue, type QueueView } from "./queueView";
import { useFiles } from "./filesStore";

export type InventoryLoad =
  | { status: "idle" }
  | { status: "loading"; previous: AppInventory | null }
  | { status: "ready"; inventory: AppInventory }
  | { status: "unavailable"; reason: string }
  | { status: "preview" }
  | { status: "error"; message: string };

interface AppsStore {
  inventory: InventoryLoad;
  /** Folder sizes were added up (slower); otherwise sizes are what installers reported. */
  measured: boolean;
  /** "Not opened for" threshold; null until the user picks one (the inventory's default). */
  days: number | null;
  selected: string[];
  reviewing: boolean;
  queue: QueueView | null;
  startError: string | null;
  /** Results of sending leftover folders to the Recycle Bin, by path. */
  leftoverResults: Record<string, RecycleResult>;
  load: (measure?: boolean) => Promise<void>;
  ensure: () => void;
  setDays: (days: number) => void;
  toggle: (id: string) => void;
  clearSelection: () => void;
  review: (open: boolean) => void;
  start: () => Promise<void>;
  answer: (yes: boolean) => Promise<void>;
  cancel: () => Promise<void>;
  dismissQueue: () => void;
  recycleLeftovers: (paths: string[]) => Promise<void>;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));

export const useApps = create<AppsStore>((set, get) => ({
  inventory: { status: "idle" },
  measured: false,
  days: null,
  selected: [],
  reviewing: false,
  queue: null,
  startError: null,
  leftoverResults: {},
  load: async (measure = false) => {
    if (!inDesktopApp()) {
      set({ inventory: { status: "preview" } });
      return;
    }
    const current = get().inventory;
    if (current.status === "loading") return;
    set({ inventory: { status: "loading", previous: current.status === "ready" ? current.inventory : null } });
    try {
      const a = await commands.cleanupApps(measure);
      if (a.kind === "value") {
        const ids = new Set(a.data.apps.map((x) => x.id));
        set((s) => ({ inventory: { status: "ready", inventory: a.data }, measured: measure, selected: s.selected.filter((id) => ids.has(id)) }));
      } else {
        const reason = a.kind === "notSupported" ? a.data.reason : a.kind === "error" ? a.data : "Windows didn't let FixPoint list installed apps.";
        set({ inventory: { status: "unavailable", reason } });
      }
    } catch (e) {
      set({ inventory: { status: "error", message: message(e) } });
    }
  },
  ensure: () => {
    if (get().inventory.status === "idle") void get().load();
  },
  setDays: (days) => set({ days }),
  toggle: (id) => set((s) => ({ selected: s.selected.includes(id) ? s.selected.filter((x) => x !== id) : [...s.selected, id] })),
  clearSelection: () => set({ selected: [] }),
  review: (reviewing) => set({ reviewing }),
  start: async () => {
    const inv = shownInventory(get().inventory);
    const live = get().queue;
    if (!inv || !inDesktopApp() || (live && !live.finished)) return;
    const apps = get()
      .selected.map((id) => inv.apps.find((a) => a.id === id))
      .filter((a): a is InstalledApp => Boolean(a));
    if (apps.length === 0) return;
    const before = await useFiles.getState().loadSpace();
    set({ reviewing: false, queue: newQueue(apps, before), startError: null, leftoverResults: {} });
    const channel = new Channel<UninstallMessage>();
    channel.onmessage = (msg) => {
      set((s) => (s.queue ? { queue: applyQueueMessage(s.queue, msg) } : {}));
      if (msg.kind === "finished") void afterQueue();
    };
    try {
      const started = await commands.startUninstall(apps.map((a) => a.id), channel);
      if (!started) set({ queue: null, startError: "Another uninstall is still running, or the list changed. Refresh and try again." });
    } catch (e) {
      set({ queue: null, startError: message(e) });
    }
  },
  answer: async (yes) => {
    set((s) => (s.queue ? { queue: { ...s.queue, decision: null } } : {}));
    await commands.answerUninstall(yes).catch(() => false);
  },
  cancel: async () => {
    set((s) => (s.queue ? { queue: { ...s.queue, cancelRequested: true } } : {}));
    await commands.cancelUninstall().catch(() => false);
  },
  dismissQueue: () => set({ queue: null }),
  recycleLeftovers: async (paths) => {
    if (paths.length === 0 || !inDesktopApp()) return;
    const results = await commands.recyclePaths(paths).catch((e: unknown) =>
      paths.map((path) => ({ path, outcome: { kind: "failed" as const, reason: message(e) } })),
    );
    set((s) => ({ leftoverResults: { ...s.leftoverResults, ...Object.fromEntries(results.map((r) => [r.path, r])) } }));
    void useFiles.getState().loadSpace();
  },
}));

/** After the queue: measure the drive again (the freed number comes from that) and re-list apps. */
async function afterQueue() {
  const after = await useFiles.getState().loadSpace();
  useApps.setState((s) => (s.queue ? { queue: { ...s.queue, spaceAfter: after }, selected: [] } : {}));
  await useApps.getState().load(useApps.getState().measured);
}

/** The inventory to show: fresh, or the previous one while a refresh runs. */
export function shownInventory(l: InventoryLoad): AppInventory | null {
  if (l.status === "ready") return l.inventory;
  if (l.status === "loading") return l.previous;
  return null;
}
