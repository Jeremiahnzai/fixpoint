import { useScan } from "../../app/stores/scan";
import { Card } from "../../components/ui/Card";
import { StatusBadge } from "../../components/ui/StatusBadge";
import type { CheckResult } from "../../lib/bindings";
import { CATEGORY_LABEL, type Tone } from "../../lib/status";
import { plural } from "./scanView";

function describe(c: CheckResult): { tone: Tone; label: string; text: string } {
  switch (c.status.kind) {
    case "passed":
      return { tone: "ok", label: "Passed", text: c.status.summary };
    case "found":
      return { tone: "warn", label: "Found", text: plural(c.status.findingIds.length, "issue") };
    case "unavailable":
      return { tone: "na", label: "Not checked", text: c.status.reason };
  }
}

/** Every check of the last scan, including the ones that couldn't run and why (H8). */
export function ChecksCard() {
  const report = useScan((s) => s.report);
  if (!report) return null;
  return (
    <Card title="What was checked">
      <ul className="flex flex-col divide-y divide-border">
        {report.checks.map((c) => {
          const d = describe(c);
          return (
            <li key={c.id} className="flex flex-col gap-1 py-2.5 first:pt-0 last:pb-0">
              <div className="flex items-center justify-between gap-2">
                <span className="text-sm text-text">
                  {c.title} <span className="text-xs text-text-faint">· {CATEGORY_LABEL[c.category]}</span>
                </span>
                <StatusBadge tone={d.tone} label={d.label} />
              </div>
              <p className="text-xs text-text-muted">{d.text}</p>
            </li>
          );
        })}
      </ul>
    </Card>
  );
}
