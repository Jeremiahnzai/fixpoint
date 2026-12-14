import { useEffect } from "react";
import { useSettings } from "../../app/stores/settings";
import { NetworkList } from "./NetworkList";
import { ScanControls } from "./ScanControls";
import { WifiHero } from "./WifiHero";
import { CallFailedState, ListeningState, MockRibbon, NotScannedState, PreviewState, ProblemState } from "./WifiStates";
import { usePageActive, useWifi, useWifiPolling } from "./wifiStore";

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
    </div>
  );
}

function Body({ mode, scanning, error }: { mode: string; scanning: boolean; error: string | null }) {
  const view = useWifi((s) => s.view);
  if (mode === "preview") return <PreviewState />;
  if (view?.problem) return <ProblemState problem={view.problem} />;
  if (error && !view?.networks.length) return <CallFailedState message={error} />;
  if (!view || (view.scans === 0 && view.networks.length === 0)) return scanning || !view ? <ListeningState /> : <NotScannedState />;
  return <NetworkList networks={view.networks} namesHidden={view.namesHidden} />;
}
