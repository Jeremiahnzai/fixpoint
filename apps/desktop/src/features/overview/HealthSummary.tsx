import { Card } from "../../components/ui/Card";
import { HealthRing, type RingSegment } from "../../components/ui/HealthRing";
import { useScan } from "../../app/stores/scan";
import type { ScanReport } from "../../lib/bindings";
import { ALL_CATEGORIES, CATEGORY_LABEL } from "../../lib/status";
import { KIND_LABEL } from "../diagnostics/scanView";

const TIME = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });

/** Ring segments from a report; without one, every category is honestly "Not scanned". */
export function segmentsFrom(report: ScanReport | null): RingSegment[] {
  return ALL_CATEGORIES.map((c) => {
    const r = report?.categories.find((x) => x.category === c);
    if (!r) return { id: c, label: CATEGORY_LABEL[c], grade: null, reasons: [] };
    return r.status.kind === "graded"
      ? { id: c, label: CATEGORY_LABEL[c], grade: r.status.grade, reasons: r.status.reasons }
      : { id: c, label: CATEGORY_LABEL[c], grade: null, reasons: [`Not checked: ${r.status.reason}`] };
  });
}

export function HealthSummary() {
  const report = useScan((s) => s.report);
  return (
    <Card title="Health">
      <div className="flex flex-wrap items-center gap-8">
        <HealthRing segments={segmentsFrom(report)} overall={report?.overall ?? null} />
        <div className="flex min-w-60 flex-1 flex-col gap-2">
          <h3 className="text-sm font-medium text-text">Why this grade</h3>
          {report ? (
            <>
              <ul className="flex list-disc flex-col gap-1 pl-5 text-sm text-text-muted">
                {report.overallReasons.map((r) => (
                  <li key={r}>{r}</li>
                ))}
              </ul>
              <p className="text-xs text-text-faint">
                From the {KIND_LABEL[report.kind].toLowerCase()}
                {report.startedUnixMs !== null && ` at ${TIME.format(new Date(report.startedUnixMs))}`}.
              </p>
            </>
          ) : (
            <p className="text-sm text-text-muted">
              No scan has run yet, so there's no grade. A grade only ever comes from findings with evidence, and
              each one will be listed here.
            </p>
          )}
        </div>
      </div>
    </Card>
  );
}
