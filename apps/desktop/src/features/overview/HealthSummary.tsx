import { Card } from "../../components/ui/Card";
import { HealthRing, type RingSegment } from "../../components/ui/HealthRing";
import { useScan } from "../../app/stores/scan";
import type { Grade, ScanReport } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { ALL_CATEGORIES, CATEGORY_LABEL, gradeLabel, gradeTone, TONE_BG } from "../../lib/status";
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

const HEADLINE: Record<Grade, string> = {
  healthy: "Your PC looks healthy",
  attention: "A few things need attention",
  critical: "Something needs fixing",
};

export function HealthSummary() {
  const report = useScan((s) => s.report);
  const segments = segmentsFrom(report);
  const overall = report?.overall ?? null;
  const headline = overall ? HEADLINE[overall] : report ? "No grade from this scan" : "Not scanned yet";
  return (
    <Card title="Health" className="overflow-hidden">
      <div className="grid grid-cols-1 items-center gap-8 lg:grid-cols-[auto_minmax(0,1fr)_minmax(0,300px)]">
        <HealthRing segments={segments} overall={overall} />
        <div className="flex min-w-0 flex-col gap-2">
          <p className="font-display text-xl font-semibold tracking-tight text-text">
            {headline}
          </p>
          {report ? (
            <>
              <h3 className="sr-only">Why this grade</h3>
              <ul className="flex flex-col gap-1.5 text-sm text-text-muted">
                {report.overallReasons.map((r) => (
                  <li key={r} className="flex gap-2">
                    <span aria-hidden className="mt-2 size-1 shrink-0 rounded-full bg-text-faint" />
                    {r}
                  </li>
                ))}
              </ul>
              <p className="text-xs text-text-faint">
                From the {KIND_LABEL[report.kind].toLowerCase()}
                {report.startedUnixMs !== null && ` at ${TIME.format(new Date(report.startedUnixMs))}`}.
              </p>
            </>
          ) : (
            <p className="max-w-prose text-sm text-text-muted">
              There's no grade until a scan runs. A grade only ever comes from findings with evidence, and each one
              will be listed here.
            </p>
          )}
        </div>
        <ul aria-label="Health by category" className="grid grid-cols-1 gap-x-6 gap-y-2 sm:grid-cols-2 lg:grid-cols-1 lg:border-l lg:border-border lg:pl-8">
          {segments.map((s) => (
            <li key={s.id} className="flex items-center justify-between gap-3 text-sm">
              <span className="flex min-w-0 items-center gap-2 text-text-muted">
                <span aria-hidden className={cx("size-2 shrink-0 rounded-full", TONE_BG[gradeTone(s.grade)], !s.grade && "opacity-50")} />
                <span className="truncate">{s.label}</span>
              </span>
              <span className={cx("shrink-0 text-xs font-medium", s.grade ? "text-text" : "text-text-faint")}>
                {s.grade ? gradeLabel(s.grade) : "—"}
                {!s.grade && <span className="sr-only">{s.reasons[0] ?? "Not scanned"}</span>}
              </span>
            </li>
          ))}
        </ul>
      </div>
    </Card>
  );
}
