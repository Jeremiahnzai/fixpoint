import { ListChecks } from "lucide-react";
import { NOT_YET } from "../../lib/notYet";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";

/** The stages a Quick scan will run (§6.1). Shown as a plan, not as results. */
const STAGES = [
  "Collect system information",
  "Sample performance for 10 seconds",
  "Check storage and free space",
  "Check drivers and devices",
  "Check power and restart state",
  "Score and explain findings",
];

export default function DiagnosticsPage() {
  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(240px,1fr)_2fr]">
      <Card
        title="Scan timeline"
        actions={
          <Button size="sm" variant="primary" disabledReason={NOT_YET.scan}>
            Start quick scan
          </Button>
        }
      >
        <ol className="flex flex-col">
          {STAGES.map((stage, i) => (
            <li key={stage} className="flex gap-3">
              <div className="flex flex-col items-center">
                <span aria-hidden className="mt-1 size-2.5 rounded-full border border-na" />
                {i < STAGES.length - 1 && <span aria-hidden className="w-px flex-1 bg-border" />}
              </div>
              <div className="flex flex-1 items-baseline justify-between gap-2 pb-4">
                <span className="text-sm text-text-muted">{stage}</span>
                <span className="text-xs text-text-faint">Not run</span>
              </div>
            </li>
          ))}
        </ol>
      </Card>
      <Card title="Findings">
        <EmptyState
          icon={ListChecks}
          message="Findings will appear here as a scan runs, grouped by category, each with its evidence."
          action={{ label: "Start quick scan", disabledReason: NOT_YET.scan }}
        />
      </Card>
    </div>
  );
}
