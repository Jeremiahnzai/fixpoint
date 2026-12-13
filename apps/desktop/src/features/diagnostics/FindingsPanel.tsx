import { useState, type ReactNode } from "react";
import { CircleCheck, ListChecks } from "lucide-react";
import { useShallow } from "zustand/react/shallow";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { FindingCard } from "../../components/ui/FindingCard";
import { findingCardAction } from "../repairs/findingActions";
import { useSettings } from "../../app/stores/settings";
import { isScanning, scanBlockedReason, useScan } from "../../app/stores/scan";
import type { Category } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { ALL_CATEGORIES, CATEGORY_LABEL } from "../../lib/status";
import { BOTTLENECK_LABEL, categoryCounts, groupFindings, plural, type CategoryFilter } from "./scanView";

function Chips({ value, onChange, counts, total }: {
  value: CategoryFilter;
  onChange: (c: CategoryFilter) => void;
  counts: Map<Category, number>;
  total: number;
}) {
  const options: { id: CategoryFilter; label: string; n: number }[] = [
    { id: "all", label: "All", n: total },
    ...ALL_CATEGORIES.filter((c) => counts.has(c)).map((c) => ({ id: c, label: CATEGORY_LABEL[c], n: counts.get(c) ?? 0 })),
  ];
  return (
    <div role="radiogroup" aria-label="Filter findings by category" className="flex flex-wrap gap-1.5">
      {options.map((o) => (
        <button
          key={o.id}
          type="button"
          role="radio"
          aria-checked={value === o.id}
          onClick={() => onChange(o.id)}
          className={cx(
            "fp-btn h-7 rounded-full border px-3 text-xs",
            value === o.id
              ? "border-accent/60 bg-accent-soft font-medium text-text"
              : "border-border text-text-muted hover:text-text",
          )}
        >
          {o.label} <span className="tabular-nums text-text-faint">{o.n}</span>
        </button>
      ))}
    </div>
  );
}

export function FindingsPanel() {
  // Only what this panel shows, so progress ticks don't re-render every finding card.
  const { phase, findings, report } = useScan(useShallow((s) => ({ phase: s.phase, findings: s.findings, report: s.report })));
  const plainLanguage = useSettings((s) => s.plainLanguage);
  const [filter, setFilter] = useState<CategoryFilter>("all");
  const counts = categoryCounts(findings);
  const active = filter !== "all" && !counts.has(filter) ? "all" : filter;
  const groups = groupFindings(findings, active);
  const running = isScanning(phase);
  const bottleneck = phase === "finished" ? report?.bottleneck : null;

  let empty: ReactNode = null;
  if (findings.length === 0) {
    if (running) {
      empty = <EmptyState icon={ListChecks} message="No problems found so far. Findings appear here as each check finishes." />;
    } else if (phase === "finished" || (phase === "idle" && report)) {
      const ran = report?.checks.filter((c) => c.status.kind !== "unavailable").length ?? 0;
      empty = <EmptyState icon={CircleCheck} message={`No problems found. ${plural(ran, "check")} ran; see what was checked below.`} />;
    } else {
      const blocked = scanBlockedReason(phase) ?? undefined;
      empty = (
        <EmptyState
          icon={ListChecks}
          message="Findings appear here as a scan runs, grouped by category, each with its evidence."
          action={{ label: "Start quick scan", onClick: () => void useScan.getState().start("quick"), disabledReason: blocked }}
        />
      );
    }
  }

  return (
    <Card title={findings.length > 0 ? `Findings (${findings.length})` : "Findings"}>
      <div className="flex flex-col gap-4">
        {bottleneck && (
          <p className="rounded-md border border-border bg-surface-2/50 px-3 py-2 text-sm text-text-muted">
            Main slowdown: <span className="font-medium text-text">{BOTTLENECK_LABEL[bottleneck]}</span>
          </p>
        )}
        {findings.length > 0 && <Chips value={active} onChange={setFilter} counts={counts} total={findings.length} />}
        <div aria-live="polite" className="flex flex-col gap-5">
          {empty}
          {groups.map((g) => (
            <section key={g.category} aria-label={CATEGORY_LABEL[g.category]} className="flex flex-col gap-2">
              <h3 className="fp-eyebrow flex items-center gap-2">
                {CATEGORY_LABEL[g.category]}
                <span aria-hidden className="h-px flex-1 bg-border" />
              </h3>
              {/* Each card slides in once, as its finding arrives. */}
              {g.findings.map((f) => (
                <div key={f.id} className="fp-slide-in">
                  <FindingCard finding={f} plainLanguage={plainLanguage} {...findingCardAction(f)} />
                </div>
              ))}
            </section>
          ))}
        </div>
      </div>
    </Card>
  );
}
