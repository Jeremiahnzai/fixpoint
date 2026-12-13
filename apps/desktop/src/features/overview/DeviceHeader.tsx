import { useEffect } from "react";
import { RefreshCw } from "lucide-react";
import { ScanButtons } from "../diagnostics/ScanButtons";
import { DeviceFacts } from "./DeviceFacts";
import { shownInfo, useDevice } from "./deviceStore";

/** Overview hero: who this PC is, at a glance, and the scan buttons. */
export function DeviceHeader() {
  const device = useDevice((s) => s.device);
  const load = useDevice((s) => s.load);

  useEffect(() => {
    if (device.status === "idle") void load();
  }, [device.status, load]);

  const reason =
    device.status === "preview"
      ? "Browser preview has no system access"
      : device.status === "error"
        ? `Couldn't read device details: ${device.message}`
        : null;

  return (
    <section aria-label="This device" className="fp-card fp-hero px-6 py-7 md:px-8">
      <div aria-hidden className="fp-hero-mesh" />
      <div aria-hidden className="fp-hero-dots" />
      <div className="flex flex-wrap items-center justify-between gap-6">
        <DeviceFacts info={shownInfo(device)} reason={reason} />
        <div className="flex items-center gap-2">
          <button
            type="button"
            aria-label="Refresh device details"
            title="Read the device details again"
            onClick={() => void load()}
            disabled={device.status === "loading" || device.status === "preview"}
            className="fp-btn inline-flex size-11 items-center justify-center rounded-md text-text-muted hover:text-text disabled:cursor-not-allowed disabled:opacity-50"
          >
            <RefreshCw aria-hidden className="size-4" />
          </button>
          <ScanButtons navigate hero />
        </div>
      </div>
    </section>
  );
}
