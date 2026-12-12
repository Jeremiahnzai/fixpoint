import { useEffect } from "react";
import { create } from "zustand";
import { commands, type LogStatus } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { useSettings, type LogPrefs } from "../../app/stores/settings";

interface LogsState {
  /** Null in the browser preview or before the backend answered. */
  status: LogStatus | null;
  error: string | null;
}

export const useLogs = create<LogsState>(() => ({ status: null, error: null }));

function push(prefs: LogPrefs) {
  commands
    .logsConfigure({ enabled: prefs.enabled, retentionDays: prefs.retentionDays })
    .then((status) => useLogs.setState({ status, error: null }))
    .catch((e: unknown) => useLogs.setState({ error: String(e) }));
}

/** Mounted once (App): the backend follows the saved log settings, now and on change. */
export function useLogsSync() {
  useEffect(() => {
    if (!inDesktopApp()) return;
    push(useSettings.getState().logs);
    return useSettings.subscribe((s, prev) => {
      if (s.logs !== prev.logs) push(s.logs);
    });
  }, []);
}

export async function deleteLogs(): Promise<void> {
  if (!inDesktopApp()) return;
  try {
    useLogs.setState({ status: await commands.logsDelete(), error: null });
  } catch (e) {
    useLogs.setState({ error: String(e) });
  }
}
