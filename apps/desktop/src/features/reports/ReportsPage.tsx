import { FileText } from "lucide-react";
import { NOT_YET } from "../../lib/notYet";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { SwitchField } from "../../components/ui/Switch";

const REDACTIONS = [
  { id: "user", label: "Hide user and computer names" },
  { id: "serials", label: "Hide serial numbers and hardware IDs" },
  { id: "paths", label: "Hide file paths" },
  { id: "network", label: "Hide network names and addresses" },
];

export default function ReportsPage() {
  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[2fr_minmax(260px,1fr)]">
      <Card title="Preview">
        <EmptyState icon={FileText} message="Run a scan to build a report you can preview and export." />
      </Card>
      <div className="flex flex-col gap-4">
        <Card title="Redaction">
          <p className="mb-2 text-xs text-text-muted">On by default. Turn an item off only if you need it in the report.</p>
          {REDACTIONS.map((r) => (
            <SwitchField key={r.id} label={r.label} checked disabledReason={NOT_YET.export} />
          ))}
        </Card>
        <Card title="Export">
          <div className="flex flex-wrap gap-2">
            {["HTML", "Markdown", "Text"].map((f) => (
              <Button key={f} disabledReason={NOT_YET.export}>
                Export {f}
              </Button>
            ))}
          </div>
        </Card>
      </div>
    </div>
  );
}
