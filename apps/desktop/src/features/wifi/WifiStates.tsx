import { useState } from "react";
import { MapPin, Radar, RefreshCw, Settings, TriangleAlert, WifiOff, type LucideIcon } from "lucide-react";
import type { WifiProblem } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { EmptyState } from "../../components/ui/EmptyState";
import { useWifi } from "./wifiStore";
import { problemText } from "./wifiView";

const ICON: Record<WifiProblem["kind"], LucideIcon> = {
  locationRequired: MapPin,
  noAdapter: WifiOff,
  radioOff: WifiOff,
  notSupported: WifiOff,
  failed: TriangleAlert,
};

/** Why there's no list, and the one thing that would help. */
export function ProblemState({ problem }: { problem: WifiProblem }) {
  const scan = useWifi((s) => s.scan);
  const scanning = useWifi((s) => s.scanning);
  if (problem.kind === "locationRequired") return <LocationCard canOpen={problem.settings} />;
  const t = problemText(problem);
  const retry = problem.kind !== "notSupported";
  return (
    <div className="fp-card">
      <EmptyState
        icon={ICON[problem.kind]}
        title={t.title}
        message={t.message}
        action={retry ? { label: "Try again", icon: RefreshCw, onClick: () => void scan(), disabledReason: scanning ? "Scanning…" : undefined } : undefined}
      />
    </div>
  );
}

/**
 * Windows 11 24H2 and later hide nearby networks from apps without Location access. FixPoint
 * explains and links to the setting; it never asks for administrator rights to get around it.
 */
function LocationCard({ canOpen }: { canOpen: boolean }) {
  const open = useWifi((s) => s.openLocationSettings);
  const scan = useWifi((s) => s.scan);
  const scanning = useWifi((s) => s.scanning);
  const [failed, setFailed] = useState(false);
  const t = problemText({ kind: "locationRequired", settings: canOpen });
  return (
    <section aria-labelledby="wifi-location-title" className="fp-card flex flex-col items-center gap-4 px-6 py-10 text-center">
      <span aria-hidden className="flex size-14 items-center justify-center rounded-full bg-accent-soft text-accent shadow-[inset_0_0_0_1px_var(--accent-glow)]">
        <MapPin strokeWidth={1.75} className="size-6" />
      </span>
      <div className="flex max-w-md flex-col gap-1.5">
        <h2 id="wifi-location-title" className="font-display text-base font-semibold text-text">
          {t.title}
        </h2>
        <p className="text-sm text-text-muted">{t.message}</p>
        <p className="text-xs text-text-faint">
          Turn on <span className="text-text-muted">Location services</span> and <span className="text-text-muted">Let desktop apps access your location</span>, then come back.
        </p>
      </div>
      <div className="flex flex-wrap justify-center gap-2">
        {canOpen && (
          <Button
            variant="primary"
            icon={Settings}
            onClick={() =>
              void open().then((ok) => {
                setFailed(!ok);
              })
            }
          >
            Open settings
          </Button>
        )}
        <Button icon={RefreshCw} onClick={() => void scan()} disabledReason={scanning ? "Scanning…" : undefined}>
          Retry
        </Button>
      </div>
      {failed && (
        <p role="status" className="text-xs text-text-muted">
          Windows didn't open it. Go to Settings › Privacy &amp; security › Location.
        </p>
      )}
    </section>
  );
}

/** The first scan, before anything is heard. */
export function ListeningState() {
  return (
    <div className="fp-card">
      <EmptyState icon={Radar} art="radar" title="Listening for networks…" message="Your Wi-Fi adapter is scanning. This takes a few seconds." />
    </div>
  );
}

/** Nothing scanned yet and none running (the window isn't in front, or auto-scan is off). */
export function NotScannedState() {
  const scan = useWifi((s) => s.scan);
  return (
    <div className="fp-card">
      <EmptyState
        icon={Radar}
        art="radar"
        title="Not scanned yet"
        message="Scan to see the Wi-Fi networks your adapter can hear."
        action={{ label: "Scan now", icon: Radar, primary: true, onClick: () => void scan() }}
      />
    </div>
  );
}

/** A scan finished and heard nothing. */
export function NoNetworksState({ filtered }: { filtered: boolean }) {
  const scan = useWifi((s) => s.scan);
  const clear = useWifi((s) => s.clearFilters);
  const scanning = useWifi((s) => s.scanning);
  return filtered ? (
    <EmptyState icon={Radar} message="No networks match these filters." action={{ label: "Clear filters", onClick: clear }} />
  ) : (
    <EmptyState
      icon={Radar}
      art="radar"
      title="No networks heard"
      message="Your adapter didn't hear any Wi-Fi networks. Move closer to a router, or scan again."
      action={{ label: "Scan again", icon: RefreshCw, onClick: () => void scan(), disabledReason: scanning ? "Scanning…" : undefined }}
    />
  );
}

/** The browser UI preview has no backend to scan with. */
export function PreviewState() {
  return (
    <div className="fp-card">
      <EmptyState
        icon={Radar}
        art="radar"
        title="Wi-Fi Radar"
        message={`Nearby networks appear in the desktop app, which can read your Wi-Fi adapter.${import.meta.env.DEV ? " Add ?mock=wifi to the address to see made-up data." : ""}`}
      />
    </div>
  );
}

/** The call to the backend itself failed. */
export function CallFailedState({ message }: { message: string }) {
  const scan = useWifi((s) => s.scan);
  return (
    <div className="fp-card">
      <EmptyState
        icon={TriangleAlert}
        title="The scan didn't work"
        message={message}
        action={{ label: "Try again", icon: RefreshCw, onClick: () => void scan() }}
      />
    </div>
  );
}

/** Dev builds with `?mock=wifi` only: nothing on this page is real (R4). */
export function MockRibbon() {
  return (
    <div role="note" aria-label="Mock data: these networks are made up" className="fp-mock-ribbon">
      MOCK DATA
    </div>
  );
}
