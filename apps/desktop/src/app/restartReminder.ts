import { create } from "zustand";
import type { RepairResult } from "../lib/bindings";

export const SNOOZE_MS = 60 * 60 * 1000;

/** The newest finished repair Windows still wants a restart for, if any. */
export function pendingRestart(history: RepairResult[]): RepairResult | null {
  return history.find((r) => r.restartPending || (r.end.kind === "completed" && r.end.outcome === "restartRequired")) ?? null;
}

interface ReminderState {
  /** Plan ID + start time of the repair the user dismissed. Memory only (H1). */
  dismissed: string | null;
  snoozedUntilMs: number | null;
  dismiss: (r: RepairResult) => void;
  snooze: (nowMs: number) => void;
}

export const reminderId = (r: RepairResult): string => `${r.planId}@${r.startedUnixMs ?? 0}`;

export const useRestartReminder = create<ReminderState>((set) => ({
  dismissed: null,
  snoozedUntilMs: null,
  dismiss: (r) => set({ dismissed: reminderId(r), snoozedUntilMs: null }),
  snooze: (nowMs) => set({ snoozedUntilMs: nowMs + SNOOZE_MS }),
}));

/** Whether the banner shows for `r` at `nowMs`. */
export function reminderVisible(r: RepairResult | null, s: Pick<ReminderState, "dismissed" | "snoozedUntilMs">, nowMs: number): boolean {
  if (!r || s.dismissed === reminderId(r)) return false;
  return s.snoozedUntilMs === null || nowMs >= s.snoozedUntilMs;
}
