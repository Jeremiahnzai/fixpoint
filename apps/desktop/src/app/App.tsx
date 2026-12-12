import { useEffect } from "react";
import { loadStartupMs } from "../lib/ipc";
import { Shell } from "./Shell";
import { useScan } from "./stores/scan";
import { useSystem } from "./stores/system";
import { useStartup } from "./stores/startup";
import { useThemeSync } from "./theme";
import { useUsageSync } from "../features/screentime/usageStore";
import { useLogsSync } from "../features/settings/logsStore";
import { useDriverLookupsSync } from "../features/devices/driversStore";

export function App() {
  useThemeSync();
  useUsageSync();
  useLogsSync();
  useDriverLookupsSync();

  useEffect(() => {
    void useSystem.getState().load();
    // After a reload the last report is still in the backend's memory.
    void useScan.getState().restore();
    // Cold-start measurement: process start → first painted frame (§8 budget ≤ 1.5 s).
    const raf = requestAnimationFrame(() => {
      setTimeout(() => {
        loadStartupMs()
          .then((ms) => useStartup.setState({ firstPaintMs: ms }))
          .catch(() => useStartup.setState({ firstPaintMs: null }));
      }, 0);
    });
    return () => cancelAnimationFrame(raf);
  }, []);

  return <Shell />;
}
