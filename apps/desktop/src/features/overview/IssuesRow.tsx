import { CircleCheck, ListChecks, ScanSearch } from "lucide-react";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FindingCard } from "../../components/ui/FindingCard";
import { findingCardAction } from "../repairs/findingActions";
import { scanBlockedReason, useScan } from "../../app/stores/scan";
import { useSettings } from "../../app/stores/settings";
import { hrefFor } from "../../app/router";
import { startScanAndShow } from "../diagnostics/ScanButtons";
import { topIssues } from "../diagnostics/scanView";
import { DriversCard } from "./DriversCard";

function TopIssues() {
  const report = useScan((s) => s.report);
  const phase = useScan((s) => s.phase);
  const plainLanguage = useSettings((s) => s.plainLanguage);
  const blocked = scanBlockedReason(phase) ?? undefined;
  if (!report) {
    return (
      <EmptyState
        art="radar"
        icon={ScanSearch}
        title={phase === "starting" || phase === "running" ? "Scanning…" : "Nothing scanned yet"}
        message={
          phase === "starting" || phase === "running"
            ? "Anything that needs attention will be listed here, with the evidence, when the scan ends."
            : "A quick scan takes under 15 seconds and lists anything that needs attention here, with the evidence."
        }
        action={{ label: "Run quick scan", icon: ScanSearch, primary: true, onClick: () => startScanAndShow("quick"), disabledReason: blocked }}
      />
    );
  }
  const top = topIssues(report.findings);
  if (top.length === 0) {
    return <EmptyState art="clear" icon={CircleCheck} title="All clear" message="The last scan found no issues." />;
  }
  const more = report.findings.length - top.length;
  return (
    <div className="fp-stagger flex flex-col gap-3">
      {top.map((f) => (
        <FindingCard key={f.id} finding={f} plainLanguage={plainLanguage} {...findingCardAction(f)} />
      ))}
      {more > 0 && (
        <a href={hrefFor("/diagnostics")} className="self-start rounded-sm text-xs font-medium text-accent hover:underline">
          See all {report.findings.length} findings in Diagnostics
        </a>
      )}
    </div>
  );
}

export function IssuesRow() {
  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[2fr_1fr]">
      <Card title="Top issues" icon={ListChecks}>
        <TopIssues />
      </Card>
      <DriversCard />
    </div>
  );
}
