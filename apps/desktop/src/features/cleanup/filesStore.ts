import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import {
  commands,
  type CleanMessage,
  type CleanResult,
  type CleanState,
  type DriveSpace,
  type JunkKind,
  type JunkReport,
  type LargeFile,
  type LargeScanMessage,
  type RecycleResult,
  type UserFolder,
} from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import type { LargeFilter } from "./cleanupView";

export type Loadable<T> = { status: "idle" | "loading" | "preview" } | { status: "ready"; data: T } | { status: "error"; message: string };

export interface CleanRun {
  states: Partial<Record<JunkKind, { state: CleanState; detail: string | null }>>;
  result: CleanResult | null;
}

export interface LargeScan {
  status: "idle" | "scanning" | "done" | "preview" | "error";
  files: LargeFile[];
  scanned: number;
  folder: UserFolder | null;
  skipped: string[];
  cancelled: boolean;
  message?: string;
}

interface FilesStore {
  /** Drive space; `null` data when it couldn't be read (never shown as 0). */
  space: DriveSpace | null;
  spaceNote: string | null;
  junk: Loadable<JunkReport>;
  junkPicked: JunkKind[];
  clean: CleanRun | null;
  binResult: CleanResult | null;
  large: LargeScan;
  largePicked: string[];
  filter: LargeFilter;
  recycled: Record<string, RecycleResult>;
  loadSpace: () => Promise<DriveSpace | null>;
  loadJunk: () => Promise<void>;
  ensure: () => void;
  pickJunk: (kind: JunkKind) => void;
  cleanJunk: () => Promise<void>;
  emptyBin: () => Promise<void>;
  scanLarge: () => Promise<void>;
  cancelLarge: () => Promise<void>;
  toggleLarge: (path: string) => void;
  setFilter: (f: Partial<LargeFilter>) => void;
  recycleLarge: (paths: string[]) => Promise<void>;
}

const message = (e: unknown) => (e instanceof Error ? e.message : String(e));
const IDLE_SCAN: LargeScan = { status: "idle", files: [], scanned: 0, folder: null, skipped: [], cancelled: false };

export const useFiles = create<FilesStore>((set, get) => ({
  space: null,
  spaceNote: null,
  junk: { status: "idle" },
  junkPicked: [],
  clean: null,
  binResult: null,
  large: IDLE_SCAN,
  largePicked: [],
  filter: { installers: false, old: false },
  recycled: {},
  loadSpace: async () => {
    if (!inDesktopApp()) return null;
    const a = await commands.cleanupSpace().catch((e: unknown) => ({ kind: "error", data: message(e) }) as const);
    if (a.kind === "value") {
      set({ space: a.data, spaceNote: null });
      return a.data;
    }
    set({ spaceNote: a.kind === "notSupported" ? a.data.reason : "Free space couldn't be read." });
    return null;
  },
  loadJunk: async () => {
    if (!inDesktopApp()) {
      set({ junk: { status: "preview" } });
      return;
    }
    // A refresh after cleaning keeps the old figures on screen (and the freed banner) until new ones arrive.
    if (get().junk.status !== "ready") set({ junk: { status: "loading" } });
    try {
      const report = await commands.junkReport();
      const space = report.space.kind === "value" ? report.space.data : get().space;
      set({ junk: { status: "ready", data: report }, junkPicked: report.categories.filter((c) => c.preselected).map((c) => c.kind), space });
    } catch (e) {
      set({ junk: { status: "error", message: message(e) } });
    }
  },
  ensure: () => {
    if (get().junk.status === "idle") void get().loadJunk();
    if (get().large.status === "idle") void get().scanLarge();
  },
  pickJunk: (kind) => set((s) => ({ junkPicked: s.junkPicked.includes(kind) ? s.junkPicked.filter((k) => k !== kind) : [...s.junkPicked, kind] })),
  cleanJunk: async () => {
    const kinds = get().junkPicked;
    if (kinds.length === 0 || !inDesktopApp() || (get().clean && !get().clean?.result)) return;
    set({ clean: { states: Object.fromEntries(kinds.map((k) => [k, { state: "waiting", detail: null }])), result: null } });
    const channel = new Channel<CleanMessage>();
    channel.onmessage = (msg) => {
      if (msg.kind === "category") {
        set((s) => (s.clean ? { clean: { ...s.clean, states: { ...s.clean.states, [msg.category]: { state: msg.state, detail: msg.detail ?? null } } } } : {}));
      } else {
        set((s) => ({ clean: { states: s.clean?.states ?? {}, result: msg.result } }));
        void get().loadJunk();
      }
    };
    const started = await commands.cleanJunk(kinds, channel).catch(() => false);
    if (!started) set({ clean: null });
  },
  emptyBin: async () => {
    if (!inDesktopApp()) return;
    const result = await commands.emptyRecycleBin().catch(() => null);
    set({ binResult: result });
    void get().loadJunk();
  },
  scanLarge: async () => {
    if (!inDesktopApp()) {
      set({ large: { ...IDLE_SCAN, status: "preview" } });
      return;
    }
    if (get().large.status === "scanning") return;
    set({ large: { ...IDLE_SCAN, status: "scanning" }, largePicked: [], recycled: {} });
    const channel = new Channel<LargeScanMessage>();
    channel.onmessage = (msg) => {
      if (msg.kind === "progress") set((s) => ({ large: { ...s.large, scanned: msg.files, folder: msg.folder } }));
      else set({ large: { status: "done", files: msg.files, scanned: msg.scanned, folder: null, skipped: msg.skipped, cancelled: msg.cancelled } });
    };
    const started = await commands.scanLargeFiles(channel).catch(() => false);
    if (!started) set((s) => (s.large.status === "scanning" ? { large: { ...IDLE_SCAN, status: "error", message: "A scan is already running." } } : {}));
  },
  cancelLarge: async () => {
    await commands.cancelLargeScan().catch(() => false);
  },
  toggleLarge: (path) => set((s) => ({ largePicked: s.largePicked.includes(path) ? s.largePicked.filter((p) => p !== path) : [...s.largePicked, path] })),
  setFilter: (f) => set((s) => ({ filter: { ...s.filter, ...f } })),
  recycleLarge: async (paths) => {
    if (paths.length === 0 || !inDesktopApp()) return;
    const results = await commands.recyclePaths(paths).catch((e: unknown) =>
      paths.map((path) => ({ path, outcome: { kind: "failed" as const, reason: message(e) } })),
    );
    const gone = new Set(results.filter((r) => r.outcome.kind === "recycled" || r.outcome.kind === "missing").map((r) => r.path.toLowerCase()));
    set((s) => ({
      recycled: { ...s.recycled, ...Object.fromEntries(results.map((r) => [r.path, r])) },
      large: { ...s.large, files: s.large.files.filter((f) => !gone.has(f.path.toLowerCase())) },
      largePicked: s.largePicked.filter((p) => !gone.has(p.toLowerCase())),
    }));
    void get().loadSpace();
  },
}));
