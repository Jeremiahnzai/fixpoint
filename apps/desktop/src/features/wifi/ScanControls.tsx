import { Info, Radar } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { useSettings, WIFI_AUTO_SCAN, type WifiAutoScan } from "../../app/stores/settings";
import { useNow } from "./SignalParts";
import { useWifi } from "./wifiStore";
import { clock, liveCount } from "./wifiView";

const AUTO_LABEL: Record<WifiAutoScan, string> = { 15: "15 s", 30: "30 s", 60: "60 s", 0: "Off" };

/** Scan now, how often to scan by itself, and what the last scan found. */
export function ScanControls() {
  const view = useWifi((s) => s.view);
  const scanning = useWifi((s) => s.scanning);
  const mode = useWifi((s) => s.mode);
  const scan = useWifi((s) => s.scan);
  const auto = useSettings((s) => s.wifiAutoScan);
  const setAuto = useSettings((s) => s.setWifiAutoScan);
  const now = useNow();

  const wait = view?.nextScanMs != null ? Math.ceil((view.nextScanMs - now) / 1000) : 0;
  const disabledReason =
    mode === "preview"
      ? "Scanning works in the desktop app"
      : scanning
        ? "Scanning…"
        : wait > 0
          ? `Windows allows one scan every 15 seconds. Next in ${wait} s.`
          : undefined;

  const status = scanning
    ? "Listening for networks…"
    : view?.scannedMs != null
      ? `Last scan ${clock(view.scannedMs)} · ${liveCount(view.networks)} ${liveCount(view.networks) === 1 ? "network" : "networks"}`
      : "Not scanned yet";

  return (
    <div className="flex flex-col gap-2">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <Button variant="primary" icon={Radar} onClick={() => void scan()} disabledReason={disabledReason}>
            Scan now
          </Button>
          <p aria-live="polite" className="text-sm text-text-muted tabular-nums">
            {status}
          </p>
        </div>
        <div role="radiogroup" aria-label="Scan automatically every" className="flex items-center gap-2">
          <span className="text-xs text-text-muted">Auto-scan</span>
          <div className="fp-segmented">
            {WIFI_AUTO_SCAN.map((s) => (
              <button
                key={s}
                type="button"
                role="radio"
                aria-checked={auto === s}
                onClick={() => setAuto(s)}
                className="fp-seg-item"
              >
                {AUTO_LABEL[s]}
              </button>
            ))}
          </div>
        </div>
      </div>
      {view?.note && (
        <p className="flex items-start gap-1.5 text-xs text-text-muted">
          <Info aria-hidden className="mt-0.5 size-3.5 shrink-0" />
          {view.note}.
        </p>
      )}
      <p className="text-[11px] text-text-faint">Scans run only while this page is open and the window is in front. Nearby networks stay in memory and are never saved.</p>
    </div>
  );
}
