import { Cpu, ScanSearch } from "lucide-react";
import { NOT_YET } from "../../lib/notYet";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";

export function IssuesRow() {
  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[2fr_1fr]">
      <Card title="Top issues">
        <EmptyState
          icon={ScanSearch}
          message="No issues to show because no scan has run yet."
          action={{ label: "Run a quick scan", disabledReason: NOT_YET.scan }}
        />
      </Card>
      <Card title="Drivers">
        <EmptyState icon={Cpu} message="Device and driver status hasn't been checked yet." />
      </Card>
    </div>
  );
}
