import { useEffect } from "react";
import { create } from "zustand";
import { commands, type UsageRange, type UsageStatus, type UsageSummary } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { useSettings, type ScreenTimePrefs } from "../../app/stores/settings";

interface UsageState {
  /** Null in the browser preview or before the backend answered. */
  status: UsageStatus | null;
  summaries: Partial<Record<UsageRange, UsageSummary>>;
  error: string | null;
}

export const useUsage = create<UsageState>(() => ({ status: null, summaries: {}, error: null }));

const toConfig = (p: ScreenTimePrefs) => ({ enabled: p.enabled, persist: p.persist, retentionDays: p.retentionDays });

function push(prefs: ScreenTimePrefs) {
  commands
    .usageConfigure(toConfig(prefs))
    .then((status) => useUsage.setState({ status, error: null }))
    .catch((e: unknown) => useUsage.setState({ error: String(e) }));
}

/** Mounted once (App): the backend follows the saved screen-time settings, now and on change. */
export function useUsageSync() {
  useEffect(() => {
    if (!inDesktopApp()) return;
    push(useSettings.getState().screenTime);
    return useSettings.subscribe((s, prev) => {
      if (s.screenTime !== prev.screenTime) push(s.screenTime);
    });
  }, []);
}

export async function refreshSummary(range: UsageRange): Promise<void> {
  if (!inDesktopApp()) return;
  try {
    const summary = await commands.usageSummary(range);
    useUsage.setState((s) => ({ summaries: { ...s.summaries, [range]: summary }, error: null }));
  } catch (e) {
    useUsage.setState({ error: String(e) });
  }
}

/** Re-read the summary while mounted and tracking is on. Totals move by seconds, so 30 s is plenty. */
export function useUsageSummary(range: UsageRange, active: boolean, everyMs = 30_000) {
  useEffect(() => {
    if (!active) return;
    void refreshSummary(range);
    const t = setInterval(() => void refreshSummary(range), everyMs);
    return () => clearInterval(t);
  }, [range, active, everyMs]);
  return useUsage((s) => s.summaries[range]);
}

/** Delete everything recorded, in memory and on disk, then re-read. */
export async function clearUsage(): Promise<void> {
  if (!inDesktopApp()) return;
  await commands.usageClear();
  useUsage.setState({ summaries: {} });
  await Promise.all([refreshSummary("today"), refreshSummary("week")]);
}

/** "code.exe" → "code"; short durations stay honest instead of rounding to "0 min". */
export const appLabel = (exe: string): string => exe.replace(/\.exe$/i, "");

export function usageDuration(seconds: number): string {
  if (seconds < 60) return "< 1 min";
  const totalMin = Math.round(seconds / 60);
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  if (h === 0) return `${m} min`;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}
