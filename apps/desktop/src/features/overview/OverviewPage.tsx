import { DeviceHeader } from "./DeviceHeader";
import { HealthSummary } from "./HealthSummary";
import { MetricsRow } from "./MetricsRow";
import { IssuesRow } from "./IssuesRow";

/** Overview (§7.5). Row 5 (usage) appears only when screen-time tracking is on, which this build can't do. */
export default function OverviewPage() {
  return (
    <div className="flex flex-col gap-6">
      <DeviceHeader />
      <HealthSummary />
      <MetricsRow />
      <IssuesRow />
    </div>
  );
}
