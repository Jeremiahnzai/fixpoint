import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import { commands, type Finding, type ScanKind, type ScanMessage, type ScanReport, type ScanStage } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { streamsReady } from "../../lib/sharedStream";

export type ScanPhase = "idle" | "starting" | "running" | "finished" | "cancelled" | "failed";
export type StageState = "pending" | "running" | "done" | "stopped";

export interface StageInfo {
  state: StageState;
  /** Why a stage could only partly run. */
  note: string | null;
}

export interface ScanState {
  phase: ScanPhase;
  kind: ScanKind | null;
  stageOrder: ScanStage[];
  stages: Partial<Record<ScanStage, StageInfo>>;
  percent: number;
  elapsedMs: number;
  /** Findings of the current (or last) scan, in the order they arrived. */
  findings: Finding[];
  /** The last finished scan. Kept while a new scan runs, so Overview keeps its grade. */
  report: ScanReport | null;
  error: string | null;
}

export const IDLE: ScanState = {
  phase: "idle",
  kind: null,
  stageOrder: [],
  stages: {},
  percent: 0,
  elapsedMs: 0,
  findings: [],
  report: null,
  error: null,
};

/** A cancelled or failed scan leaves no stage looking like it's still running. */
function stopRunning(stages: ScanState["stages"]): ScanState["stages"] {
  return Object.fromEntries(
    Object.entries(stages).map(([k, v]) => [k, v?.state === "running" ? { ...v, state: "stopped" } : v]),
  );
}

/** Fold one scan message into the state. Pure, for tests. */
export function applyScanMessage(s: ScanState, msg: ScanMessage): ScanState {
  switch (msg.kind) {
    case "started":
      return {
        ...s,
        phase: "running",
        kind: msg.scan,
        stageOrder: msg.stages,
        stages: Object.fromEntries(msg.stages.map((st) => [st, { state: "pending", note: null }])),
        percent: 0,
        elapsedMs: 0,
        findings: [],
        error: null,
      };
    case "stageStarted":
      return { ...s, stages: { ...s.stages, [msg.stage]: { state: "running", note: null } } };
    case "stageDone":
      return { ...s, stages: { ...s.stages, [msg.stage]: { state: "done", note: msg.note ?? null } } };
    case "progress":
      return { ...s, percent: msg.percent ?? s.percent, elapsedMs: msg.elapsedMs };
    case "finding":
      return { ...s, findings: [...s.findings, msg.finding] };
    case "finished":
      return {
        ...s,
        phase: "finished",
        percent: 100,
        elapsedMs: msg.report.durationMs,
        findings: msg.report.findings,
        report: msg.report,
      };
    case "cancelled":
      return { ...s, phase: "cancelled", stages: stopRunning(s.stages) };
    case "failed":
      return { ...s, phase: "failed", error: msg.reason, stages: stopRunning(s.stages) };
  }
}

export const isScanning = (p: ScanPhase): boolean => p === "starting" || p === "running";

interface ScanActions {
  start: (kind: ScanKind) => Promise<void>;
  cancel: () => Promise<void>;
  /** After a page reload: pick up the last report the backend still holds. */
  restore: () => Promise<void>;
}

export const useScan = create<ScanState & ScanActions>((set, get) => ({
  ...IDLE,
  start: async (kind) => {
    if (!inDesktopApp() || isScanning(get().phase)) return;
    set({ phase: "starting", kind, error: null, findings: [], percent: 0, elapsedMs: 0 });
    const channel = new Channel<ScanMessage>();
    channel.onmessage = (msg) => set((s) => applyScanMessage(s, msg));
    try {
      // A page reset cancels running scans, so it must happen before this one starts.
      await streamsReady();
      const started = await commands.startScan(kind, channel);
      if (!started) set({ phase: "failed", error: "Another scan is already running. Wait for it to finish, then try again." });
    } catch (e) {
      set({ phase: "failed", error: e instanceof Error ? e.message : String(e) });
    }
  },
  cancel: async () => {
    if (!isScanning(get().phase)) return;
    await commands.cancelScan().catch(() => false);
  },
  restore: async () => {
    if (!inDesktopApp() || get().report) return;
    const report = await commands.lastScan().catch(() => null);
    if (report && !get().report) set({ report, findings: report.findings, kind: report.kind });
  },
}));

/** Why scan buttons are disabled, or null when a scan can start. */
export function scanBlockedReason(phase: ScanPhase): string | null {
  if (!inDesktopApp()) return "Scanning needs the FixPoint app; the browser preview has no system access.";
  if (isScanning(phase)) return "A scan is already running.";
  return null;
}
