import { useEffect, useMemo } from "react";
import { useSettings } from "../../app/stores/settings";
import type { WifiView } from "../../lib/bindings";
import { ApDetails } from "./ApDetails";
import { NetworkList, WifiToolbar } from "./NetworkList";
import { RadarCard } from "./RadarCard";
import { ScanControls } from "./ScanControls";
import { WifiHero } from "./WifiHero";
import { WifiTabs } from "./WifiTabs";
import { CallFailedState, ListeningState, MockRibbon, NotScannedState, PreviewState, ProblemState } from "./WifiStates";
import { usePageActive, useWifi, useWifiPolling } from "./wifiStore";
import { applyFilters } from "./wifiView";

/**
 * Wi-Fi Radar: this PC's connection and the networks its adapter hears. Read-only: it never
 * connects, disconnects, shows passwords or changes a router. Scans only while the page is in front.
 */
export default function WifiPage() {
  const mode = useWifi((s) => s.mode);
  const view = useWifi((s) => s.view);
  const scanning = useWifi((s) => s.scanning);
  const error = useWifi((s) => s.error);
  const init = useWifi((s) => s.init);
  const auto = useSettings((s) => s.wifiAutoScan);
  const active = usePageActive();

  useEffect(() => {
    void init();
  }, [init]);
  // With auto-scan off, the first visit still scans once.
  useWifiPolling(auto === 0 && (view?.scans ?? 0) === 0 ? 15 : auto, active && mode !== "preview");

  return (
    <div className="fp-wifi relative flex flex-col gap-5">
      {mode === "mock" && <MockRibbon />}
      <WifiHero />
      <ScanControls />
      <Body mode={mode} scanning={scanning} error={error} />
      {/* Own connection only: shown even when Location access hides the nearby networks. */}
      {mode !== "preview" && <WifiTabs />}
    </div>
  );
}

function Body({ mode, scanning, error }: { mode: string; scanning: boolean; error: string | null }) {
  const view = useWifi((s) => s.view);
  if (mode === "preview") return <PreviewState />;
  if (view?.problem) return <ProblemState problem={view.problem} />;
  if (error && !view?.networks.length) return <CallFailedState message={error} />;
  if (!view || (view.scans === 0 && view.networks.length === 0)) return scanning || !view ? <ListeningState /> : <NotScannedState />;
  return <RadarView view={view} scanning={scanning} />;
}

/**
 * The radar (about 62 %) beside a glass panel with the list or one access point's details; one
 * column below 1100 px, radar first. Both follow the same filters, and pointing at either lights
 * up the other.
 */
function RadarView({ view, scanning }: { view: WifiView; scanning: boolean }) {
  const filters = useWifi((s) => s.filters);
  const selected = useWifi((s) => s.selected);
  const shown = useMemo(() => applyFilters(view.networks, filters), [view.networks, filters]);
  const filtered = filters.length > 0 && view.networks.length > 0;
  const hasBssids = view.networks.some((n) => n.aps.some((a) => a.ap.bssid));
  return (
    <>
      <WifiToolbar hasBssids={hasBssids} />
      <div className="grid gap-5 min-[1100px]:grid-cols-[minmax(0,62fr)_minmax(0,38fr)]">
        <RadarCard networks={shown} namesHidden={view.namesHidden} filtered={filtered} scanning={scanning} />
        <aside aria-label="Networks and details" className="fp-wifi-panel flex min-w-0 flex-col p-3 min-[1100px]:h-0 min-[1100px]:min-h-full">
          <div key={selected ?? "list"} className="fp-panel-in flex min-h-0 flex-1 flex-col">
            {selected ? (
              <ApDetails apKey={selected} networks={view.networks} namesHidden={view.namesHidden} />
            ) : (
              <NetworkList networks={shown} filtered={filtered} namesHidden={view.namesHidden} />
            )}
          </div>
        </aside>
      </div>
    </>
  );
}
