import { ArrowRight, Check, CircleDashed, TriangleAlert, X } from "lucide-react";
import type { Evidence, RepairResult } from "../../lib/bindings";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { cx } from "../../lib/cx";
import { endLabel } from "./repairView";

type Look = "fixed" | "partial" | "failed" | "none";

/** Only a verified fix gets the green check (H7). Partial results are amber, not dressed up as success. */
function lookOf(result: RepairResult): Look {
  if (result.end.kind !== "completed") return "none";
  switch (result.end.outcome) {
    case "verifiedFixed":
      return "fixed";
    case "failed":
      return "failed";
    case "unableToVerify":
      return "none";
    default:
      return "partial";
  }
}

function Mark({ look }: { look: Look }) {
  if (look === "fixed") {
    return (
      <span aria-hidden className="relative flex size-10 shrink-0 items-center justify-center">
        <span className="fp-halo absolute inset-0 rounded-full bg-ok opacity-0" />
        <span className="fp-pop relative flex size-10 items-center justify-center rounded-full bg-ok text-bg shadow-[0_0_18px_color-mix(in_oklch,var(--ok)_45%,transparent)]">
          <Check className="size-5" strokeWidth={3} />
        </span>
      </span>
    );
  }
  const style = {
    partial: { icon: TriangleAlert, cls: "bg-warn/15 text-warn ring-1 ring-warn/40" },
    failed: { icon: X, cls: "bg-crit/15 text-crit ring-1 ring-crit/40" },
    none: { icon: CircleDashed, cls: "bg-surface-2 text-na ring-1 ring-border" },
  }[look];
  const Icon = style.icon;
  return (
    <span aria-hidden className={cx("fp-pop flex size-10 shrink-0 items-center justify-center rounded-full", style.cls)}>
      <Icon className="size-5" strokeWidth={2.25} />
    </span>
  );
}

function Side({ heading, evidence, empty, tint }: { heading: string; evidence: readonly Evidence[]; empty: string; tint?: Look }) {
  return (
    <section
      aria-label={heading}
      className={cx(
        "flex min-w-0 flex-1 flex-col gap-2 rounded-md border p-3.5",
        tint === "fixed" ? "border-ok/35 bg-ok/6" : tint === "partial" ? "border-warn/35 bg-warn/6" : "border-border bg-surface-2/40",
      )}
    >
      <h4 className="fp-eyebrow">{heading}</h4>
      {evidence.length === 0 ? (
        <p className="text-sm text-text-muted">{empty}</p>
      ) : (
        evidence.map((e) => (
          <dl key={`${e.signal}-${e.source}`} className="flex flex-col gap-0.5">
            <dt className="text-xs text-text-muted">{e.signal}</dt>
            <dd className="font-display text-lg font-semibold tracking-tight text-text">{e.observed}</dd>
            {e.threshold && <dd className="text-xs text-text-muted">Target: {e.threshold}</dd>}
            <dd className="text-xs text-text-faint">Source: {e.source}</dd>
          </dl>
        ))
      )}
    </section>
  );
}

/** How a repair ended, with the diagnostic before and after side by side (§7.5, H7). */
export function OutcomeCard({ result }: { result: RepairResult }) {
  const { label, tone } = endLabel(result.end);
  const ran = result.end.kind === "completed";
  const look = lookOf(result);
  return (
    <div aria-label="Outcome" role="group" className="fp-card flex flex-col gap-4 p-4">
      <div className="flex items-start gap-3">
        <Mark look={look} />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <span className="text-sm font-semibold text-text">Outcome</span>
            <StatusBadge tone={tone} label={label} />
          </div>
          <p className="text-sm text-text-muted">{result.summary}</p>
        </div>
      </div>
      <div className="flex flex-col items-stretch gap-2 sm:flex-row sm:items-center">
        <Side heading="Before" evidence={result.before} empty="Not measured: the repair didn't start." />
        <ArrowRight aria-hidden className="size-4 shrink-0 self-center text-text-faint max-sm:rotate-90" />
        <Side heading="After" evidence={result.after} empty={ran ? "Not measured." : "Nothing was changed."} tint={look} />
      </div>
      <div className="flex flex-wrap justify-between gap-2 text-xs">
        {result.recovery ? <span className="text-text-muted">Recovery: {result.recovery}</span> : <span />}
        <span className="text-text-faint">Took {(result.durationMs / 1000).toFixed(1)} s.</span>
      </div>
    </div>
  );
}
