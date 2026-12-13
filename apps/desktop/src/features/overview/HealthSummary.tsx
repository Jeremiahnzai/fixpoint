import type { CSSProperties } from "react";
import { Activity } from "lucide-react";
import { Card } from "../../components/ui/Card";
import { HealthRing, type RingSegment } from "../../components/ui/HealthRing";
import { isScanning, useScan, type StageInfo } from "../../app/stores/scan";
import type { Category, Grade, ScanReport, ScanStage } from "../../lib/bindings";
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

/** Which categories a scan stage's checks feed (crates/fp-engine/src/scan.rs). Grades come only at the end. */
const STAGE_CATEGORIES: Record<ScanStage, Category[]> = {
  systemInfo: [],
  storage: ["storage"],
  startup: [],
  powerRestart: ["power"],
  devices: ["driversDevices"],
  performance: ["performance", "memory", "cpuGpu"],
  scoring: ["securityPosture"],
};

/** While a scan runs: each category is "checked" once every stage that feeds it is done. */
export function scanSegments(stages: Partial<Record<ScanStage, StageInfo>>): RingSegment[] {
  const done = new Set<Category>();
  for (const [stage, info] of Object.entries(stages) as [ScanStage, StageInfo | undefined][]) {
    if (info?.state === "done") STAGE_CATEGORIES[stage].forEach((c) => done.add(c));
  }
  return ALL_CATEGORIES.map((c) => ({
    id: c,
    label: CATEGORY_LABEL[c],
    grade: null,
    reasons: [],
    scan: done.has(c) ? "checked" : "pending",
  }));
}

const HEADLINE: Record<Grade, string> = {
  healthy: "Your PC looks healthy",
  attention: "A few things need attention",
  critical: "Something needs fixing",
};

export function HealthSummary() {
  const report = useScan((s) => s.report);
  const scanning = useScan((s) => isScanning(s.phase));
  const stages = useScan((s) => s.stages);
  const segments = scanning ? scanSegments(stages) : segmentsFrom(report);
  const overall = report?.overall ?? null;
  const headline = scanning
    ? "Scanning your PC…"
    : overall
      ? HEADLINE[overall]
      : report
        ? "No grade from this scan"
        : "Not scanned yet";
  return (
    <Card title="Health" icon={Activity} className="overflow-hidden">
      <div className="grid grid-cols-1 items-center gap-8 lg:grid-cols-[auto_minmax(0,1fr)_minmax(0,280px)]">
        <div className="flex justify-center px-2">
          <HealthRing
            segments={segments}
            overall={scanning ? null : overall}
            scanning={scanning}
            drawKey={report?.startedUnixMs ?? undefined}
          />
        </div>
        <div className="flex min-w-0 flex-col gap-2">
          <p className="font-display text-xl font-semibold tracking-tight text-text">{headline}</p>
          {scanning ? (
            <p className="max-w-prose text-sm text-text-muted">
              Each category lights up as its checks finish. Grades appear when the scan ends, and only from findings
              with evidence.
            </p>
          ) : report ? (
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
        <CategoryList segments={segments} scanning={scanning} />
      </div>
    </Card>
  );
}

function CategoryList({ segments, scanning }: { segments: RingSegment[]; scanning: boolean }) {
  return (
    <ul aria-label="Health by category" className="flex flex-col gap-1 lg:border-l lg:border-border lg:pl-8">
      {segments.map((s) => {
        const tone = scanning ? (s.scan === "checked" ? "accent" : "na") : gradeTone(s.grade);
        const lit = scanning ? s.scan === "checked" : Boolean(s.grade);
        const status = scanning ? (s.scan === "checked" ? "Checked" : "Checking…") : s.grade ? gradeLabel(s.grade) : "Not scanned";
        return (
          <li key={s.id} className="flex h-7 items-center justify-between gap-3 text-sm">
            <span className="flex min-w-0 items-center gap-2.5 text-text-muted">
              <span
                aria-hidden
                className={cx("size-2 shrink-0 rounded-full", TONE_BG[tone], lit ? "shadow-[0_0_8px_var(--dot)]" : "opacity-40")}
                style={lit ? ({ "--dot": `var(--${tone})` } as CSSProperties) : undefined}
              />
              <span className="truncate">{s.label}</span>
            </span>
            <span className={cx("shrink-0 text-xs font-medium", lit ? "text-text" : "text-text-faint")}>
              {status}
              {!scanning && !s.grade && s.reasons[0] && <span className="sr-only">: {s.reasons[0]}</span>}
            </span>
          </li>
        );
      })}
    </ul>
  );
}
