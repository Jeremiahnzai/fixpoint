import { useId, useState } from "react";
import { ChevronRight } from "lucide-react";
import type { ActionKind, Finding } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { NOT_YET } from "../../lib/notYet";
import { confidenceLabel, SEVERITY_LABEL, SEVERITY_TONE, TONE_BG } from "../../lib/status";
import { Button } from "./Button";
import { EvidenceTable } from "./EvidenceTable";
import { StatusBadge } from "./StatusBadge";

/** Button wording matches the risk of what happens next (§7.4). */
export const ACTION_LABEL: Record<ActionKind, string> = {
  automatic: "Fix",
  confirm: "Review fix",
  manual: "Show me how",
};

interface FindingCardProps {
  finding: Finding;
  /** Plain-language mode hides technical detail and IDs (§7.2). */
  plainLanguage: boolean;
  onAction?: (finding: Finding) => void;
  /** Why the action button is disabled when there's no `onAction`. */
  actionDisabledReason?: string;
}

export function FindingCard({ finding, plainLanguage, onAction, actionDisabledReason }: FindingCardProps) {
  const [open, setOpen] = useState(false);
  const titleId = useId();
  const evidenceId = useId();
  const tone = SEVERITY_TONE[finding.severity];
  const n = finding.evidence.length;

  return (
    <article
      aria-labelledby={titleId}
      className="relative overflow-hidden rounded-lg border border-border bg-surface-1 shadow-1"
    >
      <span aria-hidden className={cx("absolute inset-y-0 left-0 w-1", TONE_BG[tone])} />
      <div className="flex flex-col gap-3 py-4 pr-4 pl-5">
        <div className="flex flex-wrap items-start justify-between gap-2">
          <h3 id={titleId} className="text-sm font-semibold text-text">
            {finding.title}
          </h3>
          <div className="flex flex-wrap gap-1.5">
            <StatusBadge tone={tone} label={`${SEVERITY_LABEL[finding.severity]} severity`} />
            <StatusBadge
              tone="na"
              label={`${confidenceLabel(finding.confidence)} confidence · ${n} signal${n === 1 ? "" : "s"}`}
            />
          </div>
        </div>
        <p className="text-sm text-text-muted">{finding.plainSummary}</p>
        {!plainLanguage && (
          <p className="font-mono text-xs text-text-faint">
            {finding.technicalDetail} <span className="whitespace-nowrap">· {finding.id}</span>
          </p>
        )}
        <div className="flex flex-wrap items-center justify-between gap-2">
          <button
            type="button"
            aria-expanded={open}
            aria-controls={evidenceId}
            onClick={() => setOpen((o) => !o)}
            className="inline-flex items-center gap-1 rounded-sm text-xs font-medium text-text-muted hover:text-text"
          >
            <ChevronRight aria-hidden className={cx("size-3.5 transition-quick", open && "rotate-90")} />
            Evidence ({n})
          </button>
          <Button
            size="sm"
            variant={finding.actionKind === "manual" ? "secondary" : "primary"}
            onClick={onAction ? () => onAction(finding) : undefined}
            disabledReason={onAction ? undefined : (actionDisabledReason ?? NOT_YET.preview)}
          >
            {ACTION_LABEL[finding.actionKind]}
          </Button>
        </div>
        <EvidenceTable id={evidenceId} evidence={finding.evidence} hidden={!open} />
      </div>
    </article>
  );
}
