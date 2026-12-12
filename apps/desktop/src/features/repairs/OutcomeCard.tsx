import type { Evidence, RepairResult } from "../../lib/bindings";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { endLabel } from "./repairView";

function Side({ heading, evidence, empty }: { heading: string; evidence: readonly Evidence[]; empty: string }) {
  return (
    <section aria-label={heading} className="flex min-w-0 flex-1 flex-col gap-1.5 rounded-md border border-border p-3">
      <h4 className="text-xs font-semibold tracking-wide text-text-faint uppercase">{heading}</h4>
      {evidence.length === 0 ? (
        <p className="text-sm text-text-muted">{empty}</p>
      ) : (
        evidence.map((e) => (
          <dl key={`${e.signal}-${e.source}`} className="flex flex-col gap-0.5">
            <dt className="text-xs text-text-muted">{e.signal}</dt>
            <dd className="text-sm font-medium text-text">{e.observed}</dd>
            {e.threshold && <dd className="text-xs text-text-faint">Target: {e.threshold}</dd>}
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
  return (
    <div aria-label="Outcome" role="group" className="flex flex-col gap-3 rounded-lg border border-border bg-surface-1 p-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <span className="text-sm font-semibold text-text">Outcome</span>
        <StatusBadge tone={tone} label={label} />
      </div>
      <p className="text-sm text-text">{result.summary}</p>
      <div className="flex flex-col gap-3 sm:flex-row">
        <Side heading="Before" evidence={result.before} empty="Not measured: the repair didn't start." />
        <Side heading="After" evidence={result.after} empty={ran ? "Not measured." : "Nothing was changed."} />
      </div>
      {result.recovery && <p className="text-xs text-text-muted">Recovery: {result.recovery}</p>}
      <p className="text-xs text-text-faint">Took {(result.durationMs / 1000).toFixed(1)} s.</p>
    </div>
  );
}
