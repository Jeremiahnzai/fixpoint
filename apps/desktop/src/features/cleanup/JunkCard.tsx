import { TriangleAlert } from "lucide-react";
import type { CleanState, JunkCategory } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { useCountUp } from "../../lib/useCountUp";
import { StatusBadge } from "../../components/ui/StatusBadge";
import type { Tone } from "../../lib/status";
import { junkBytes, size } from "./cleanupView";

const STATE: Record<CleanState, { tone: Tone; label: string }> = {
  waiting: { tone: "na", label: "Waiting" },
  running: { tone: "accent", label: "Cleaning…" },
  done: { tone: "ok", label: "Cleaned" },
  failed: { tone: "crit", label: "Didn't finish" },
  skipped: { tone: "na", label: "Skipped" },
};

interface JunkCardProps {
  category: JunkCategory;
  picked: boolean;
  onPick: () => void;
  /** Live state while cleaning, with Windows' words when it said something. */
  run?: { state: CleanState; detail: string | null };
  locked: boolean;
}

/** One kind of temporary file: what it is, how big, who clears it, and anything worth knowing first. */
export function JunkCard({ category: c, picked, onPick, run, locked }: JunkCardProps) {
  const bytes = junkBytes(c);
  const shown = useCountUp(bytes, true, 800);
  const unavailable = c.size.kind !== "value";
  return (
    <label
      className={cx(
        "fp-card fp-lift flex cursor-pointer flex-col gap-3 p-4 transition-colors",
        picked && "border-[color-mix(in_oklch,var(--accent)_45%,transparent)] bg-accent-soft",
        locked && "cursor-default",
      )}
    >
      <div className="flex items-start gap-3">
        <input
          type="checkbox"
          checked={picked}
          disabled={locked}
          onChange={onPick}
          className="mt-1 size-4 shrink-0 accent-[var(--accent)]"
        />
        <div className="flex min-w-0 flex-1 flex-col gap-1">
          <span className="text-sm font-semibold text-text">{c.title}</span>
          <span className="text-xs text-text-muted">{c.explanation}</span>
        </div>
        <span className="font-display text-lg font-semibold text-text tabular-nums">
          {shown !== null ? `${c.partial ? "≥ " : ""}${size(shown)}` : "—"}
        </span>
      </div>
      <div className="flex flex-wrap items-center gap-2 text-xs text-text-faint">
        <span>Cleared by {c.method}</span>
        {c.needsAdmin && <StatusBadge tone="warn" label="Needs administrator" />}
        {unavailable && <span>Size can't be read without administrator permission</span>}
        {c.partial && <span>Some locations couldn't be read</span>}
        {run && <StatusBadge tone={STATE[run.state].tone} label={STATE[run.state].label} className="ml-auto" />}
      </div>
      {c.caution && (
        <p className="flex gap-1.5 text-xs text-text-muted">
          <TriangleAlert aria-hidden className="mt-px size-3.5 shrink-0 text-warn" />
          {c.caution}
        </p>
      )}
      {run?.detail && <p className="text-xs text-text-muted">{run.detail}</p>}
    </label>
  );
}
