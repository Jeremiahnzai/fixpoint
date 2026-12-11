import type { ReactNode } from "react";
import { ScanSearch } from "lucide-react";
import type { Os } from "../../lib/bindings";
import { NOT_YET } from "../../lib/notYet";
import { Button } from "../../components/ui/Button";
import { Skeleton } from "../../components/ui/Skeleton";
import { useSystem } from "../../app/stores/system";

const OS_LABEL: Record<Os, string> = { windows: "Windows", linux: "Linux", macos: "macOS", other: "Unknown OS" };

export function DeviceHeader() {
  const appInfo = useSystem((s) => s.appInfo);

  let os: ReactNode;
  if (appInfo.status === "loading") os = <Skeleton className="h-4 w-28" />;
  else if (appInfo.status === "ready") os = `${OS_LABEL[appInfo.info.os]} · ${appInfo.info.arch}`;
  else os = <Unavailable reason={appInfo.status === "preview" ? "Browser preview has no system access" : "Couldn't read"} />;

  return (
    <section
      aria-label="This device"
      className="flex flex-wrap items-center justify-between gap-4 rounded-lg border border-border bg-surface-1 p-5 shadow-1"
    >
      <dl className="grid grid-cols-[auto_1fr] gap-x-6 gap-y-1 text-sm">
        <dt className="text-text-muted">Device</dt>
        <dd>
          <Unavailable reason="Device name and model arrive with live readings" />
        </dd>
        <dt className="text-text-muted">System</dt>
        <dd className="text-text">{os}</dd>
      </dl>
      <div className="flex gap-2">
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

function Unavailable({ reason }: { reason: string }) {
  return (
    <span className="text-text-faint">
      <span aria-hidden className="text-na">
        —{" "}
      </span>
      <span className="sr-only">Not available: </span>
      {reason}
    </span>
  );
}
