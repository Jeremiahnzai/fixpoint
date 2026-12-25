import { Download, FileText } from "lucide-react";
import type { ScanReport } from "../../lib/bindings";
import { gradeLabel, gradeTone } from "../../lib/status";
import { KIND_LABEL, plural } from "../diagnostics/scanView";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { SwitchField } from "../../components/ui/Switch";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { scanBlockedReason, useScan } from "../../app/stores/scan";
import { commands, type Redaction, type ReportFormat } from "../../lib/bindings";
import { startScanAndShow } from "../diagnostics/ScanButtons";
import { ReportPreview } from "./ReportPreview";
import { FORMAT_LABEL, generatedAt, outcomeText, useReportUi } from "./reportStore";

const REDACTIONS: { id: keyof Redaction; label: string; disabledReason?: string }[] = [
  { id: "names", label: "Hide computer and user names" },
  { id: "serials", label: "Hide serial numbers and hardware IDs" },
  { id: "paths", label: "Hide file paths" },
  { id: "network", label: "Hide network names and addresses" },
  // Other people's networks, from Wi-Fi Radar's last scan. Their names stay hidden while the switch above is on.
  { id: "nearbyWifi", label: "Leave out nearby Wi-Fi networks" },
];

async function exportAs(format: ReportFormat) {
  const ui = useReportUi.getState();
  useReportUi.setState({ exporting: format, outcome: null });
  try {
    const outcome = await commands.exportReport(format, ui.redaction, generatedAt());
    useReportUi.setState({ outcome });
  } catch (e) {
    useReportUi.setState({ outcome: { kind: "failed", reason: e instanceof Error ? e.message : String(e) } });
  } finally {
    useReportUi.setState({ exporting: null });
  }
}

function ExportCard() {
  const { exporting, outcome } = useReportUi();
  const banner = outcomeText(outcome);
  return (
    <Card title="Export">
      <div className="flex flex-col gap-3">
        <div className="flex flex-wrap gap-2">
          {(Object.keys(FORMAT_LABEL) as ReportFormat[]).map((f, i) => (
            <Button
              key={f}
              variant={i === 0 ? "primary" : "secondary"}
              icon={i === 0 ? Download : undefined}
              onClick={() => void exportAs(f)}
              disabledReason={exporting ? "Finish the export that's in progress first." : undefined}
            >
              Export {FORMAT_LABEL[f]}
            </Button>
          ))}
        </div>
        <p className="text-xs text-text-muted">You choose where it's saved. Nothing is uploaded.</p>
        <div aria-live="polite">
          {banner && <StatusBadge tone={banner.tone} label={banner.text} className="whitespace-normal" />}
        </div>
      </div>
    </Card>
  );
}

const WHEN = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

/** What the report covers, from the scan it's built from. */
function ReportSummary({ report }: { report: ScanReport }) {
  return (
    <Card title="This report">
      <dl className="grid grid-cols-2 gap-x-4 gap-y-4">
        <div className="flex flex-col gap-1">
          <dt className="fp-eyebrow">Grade</dt>
          <dd>
            <StatusBadge tone={gradeTone(report.overall ?? null)} label={gradeLabel(report.overall ?? null)} />
          </dd>
        </div>
        <div className="flex flex-col gap-1">
          <dt className="fp-eyebrow">Findings</dt>
          <dd className="font-display text-xl leading-none font-semibold text-text">{report.findings.length}</dd>
        </div>
        <div className="col-span-2 flex flex-col gap-1">
          <dt className="fp-eyebrow">From</dt>
          <dd className="text-sm text-text">
            {KIND_LABEL[report.kind]}
            {report.startedUnixMs !== null && ` · ${WHEN.format(new Date(report.startedUnixMs))}`}
            <span className="text-text-muted"> · {plural(report.checks.length, "check")}</span>
          </dd>
        </div>
      </dl>
    </Card>
  );
}

export default function ReportsPage() {
  const report = useScan((s) => s.report);
  const phase = useScan((s) => s.phase);
  const { redaction, setRedaction } = useReportUi();

  if (!report) {
    return (
      <Card title="Preview">
        <EmptyState
          icon={FileText}
          message="Run a scan to build a report you can preview and export."
          action={{
            label: "Run a quick scan",
            onClick: () => startScanAndShow("quick"),
            disabledReason: scanBlockedReason(phase) ?? undefined,
          }}
        />
      </Card>
    );
  }

  return (
    <div className="fp-stagger grid grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(0,2fr)_minmax(300px,1fr)]">
      <ReportPreview report={report} />
      <div className="flex flex-col gap-4">
        <ReportSummary report={report} />
        <Card title="Redaction">
          <p className="mb-2 text-xs text-text-muted">On by default. Turn an item off only if you need it in the report.</p>
          {REDACTIONS.map((r) => (
            <SwitchField
              key={r.id}
              label={r.label}
              checked={redaction[r.id]}
              onCheckedChange={(on) => setRedaction({ [r.id]: on })}
              disabledReason={r.disabledReason}
            />
          ))}
        </Card>
        <ExportCard />
      </div>
    </div>
  );
}
