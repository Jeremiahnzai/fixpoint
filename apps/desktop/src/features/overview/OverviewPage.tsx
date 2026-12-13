import { DeviceHeader } from "./DeviceHeader";
import { HealthSummary } from "./HealthSummary";
import { MetricsRow } from "./MetricsRow";
import { IssuesRow } from "./IssuesRow";
import { UsageRow } from "./UsageRow";

/** Overview (§7.5). Row 5 (usage) appears only when screen-time tracking is on. */
export default function OverviewPage() {
  return (
    <div className="fp-stagger flex flex-col gap-6">
      <DeviceHeader />
      <HealthSummary />
      <MetricsRow />
      <IssuesRow />
      <UsageRow />
    </div>
  );
}
