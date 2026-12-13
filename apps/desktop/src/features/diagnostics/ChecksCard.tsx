import { useScan } from "../../app/stores/scan";
import { Card } from "../../components/ui/Card";
import { StatusBadge } from "../../components/ui/StatusBadge";
import type { CheckResult } from "../../lib/bindings";
import { CATEGORY_LABEL, type Tone } from "../../lib/status";
import { KIND_LABEL, plural } from "./scanView";

const TIME = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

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
  // While a new scan runs, or after one was stopped, these results are from an earlier scan.
  const earlier = useScan((s) => s.phase !== "finished" && s.phase !== "idle");
  if (!report) return null;
  const when = report.startedUnixMs === null ? "" : ` at ${TIME.format(new Date(report.startedUnixMs))}`;
  return (
    <Card title="What was checked">
      {earlier && (
        <p className="mb-3 text-xs text-text-muted">
          From the last finished {KIND_LABEL[report.kind].toLowerCase()}
          {when}.
        </p>
      )}
      <ul className="flex flex-col divide-y divide-border">
        {report.checks.map((c) => {
          const d = describe(c);
          return (
            <li key={c.id} className="flex flex-col gap-1 py-2.5 first:pt-0 last:pb-0">
              <div className="flex items-center justify-between gap-2">
                <span className="flex min-w-0 flex-col">
                  <span className="text-sm text-text">{c.title}</span>
                  <span className="text-xs text-text-faint">{CATEGORY_LABEL[c.category]}</span>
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
