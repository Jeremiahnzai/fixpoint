import { ScanSearch } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { hrefFor } from "../../app/router";
import { scanBlockedReason, useScan } from "../../app/stores/scan";
import type { ScanKind } from "../../lib/bindings";

/** Start a scan and show its progress on the Diagnostics page. */
export function startScanAndShow(kind: ScanKind) {
  void useScan.getState().start(kind);
  if (window.location.hash !== hrefFor("/diagnostics")) window.location.hash = hrefFor("/diagnostics");
}

/** Quick scan (primary) and Full scan (secondary), disabled with a reason while one runs. */
export function ScanButtons({ size = "md", navigate = false }: { size?: "sm" | "md"; navigate?: boolean }) {
  const phase = useScan((s) => s.phase);
  const blocked = scanBlockedReason(phase) ?? undefined;
  const run = (kind: ScanKind) => (navigate ? startScanAndShow(kind) : void useScan.getState().start(kind));
  return (
    <div className="flex gap-2">
      <Button
        size={size}
        variant="secondary"
        disabledReason={blocked}
        onClick={() => run("full")}
        title={blocked ? undefined : "Samples for 30 seconds, long enough to judge disk activity too"}
      >
        Full scan
      </Button>
      <Button
        size={size}
        variant="primary"
        icon={ScanSearch}
        disabledReason={blocked}
        onClick={() => run("quick")}
        title={blocked ? undefined : "Samples for 10 seconds and uses the last minute of live readings"}
      >
        Quick scan
      </Button>
    </div>
  );
}
