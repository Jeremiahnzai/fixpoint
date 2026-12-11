import { useEffect } from "react";
import { RefreshCw, ScanSearch } from "lucide-react";
import { NOT_YET } from "../../lib/notYet";
import { Button } from "../../components/ui/Button";
import { DeviceFacts } from "./DeviceFacts";
import { shownInfo, useDevice } from "./deviceStore";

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
    <section
      aria-label="This device"
      className="flex flex-wrap items-start justify-between gap-4 rounded-lg border border-border bg-surface-1 p-5 shadow-1"
    >
      <DeviceFacts info={shownInfo(device)} reason={reason} />
      <div className="flex gap-2">
        <Button
          variant="ghost"
          aria-label="Refresh device details"
          onClick={() => void load()}
          disabled={device.status === "loading" || device.status === "preview"}
        >
          <RefreshCw aria-hidden className="size-4" />
        </Button>
        <Button variant="secondary" disabledReason={NOT_YET.scan}>
          Full scan
        </Button>
        <Button variant="primary" icon={ScanSearch} disabledReason={NOT_YET.scan}>
          Quick scan
        </Button>
      </div>
    </section>
  );
}
