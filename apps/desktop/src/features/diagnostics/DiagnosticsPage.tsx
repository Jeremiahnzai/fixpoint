import { ChecksCard } from "./ChecksCard";
import { FindingsPanel } from "./FindingsPanel";
import { ScanTimeline } from "./ScanTimeline";

/** Diagnostics (§7.5): scan timeline, findings streaming in by category, and every check. */
export default function DiagnosticsPage() {
  return (
    <div className="fp-stagger grid grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(300px,360px)_minmax(0,1fr)]">
      <div className="flex flex-col gap-4">
        <ScanTimeline />
        <ChecksCard />
      </div>
      <FindingsPanel />
    </div>
  );
}
