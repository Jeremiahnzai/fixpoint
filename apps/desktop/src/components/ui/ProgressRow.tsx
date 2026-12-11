import * as P from "@radix-ui/react-progress";
import { cx } from "../../lib/cx";

interface ProgressRowProps {
  stage: string;
  /** 0–100, or null when progress can't be measured (indeterminate). */
  percent: number | null;
  elapsedS: number;
  /** Live counter such as "12 findings so far". Announced politely. */
  counter?: string;
}

export function formatElapsed(s: number): string {
  const m = Math.floor(s / 60);
  const r = Math.floor(s % 60);
  return m > 0 ? `${m}m ${String(r).padStart(2, "0")}s` : `${r}s`;
}

export function ProgressRow({ stage, percent, elapsedS, counter }: ProgressRowProps) {
  const pct = percent === null ? null : Math.min(100, Math.max(0, percent));
  return (
    <div className="flex flex-col gap-1.5">
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-sm font-medium text-text">{stage}</span>
        <span className="text-xs text-text-muted">
          {formatElapsed(elapsedS)}
          {pct !== null && ` · ${Math.round(pct)}%`}
        </span>
      </div>
      <P.Root value={pct} max={100} aria-label={stage} className="relative h-1.5 overflow-hidden rounded-full bg-surface-2">
        <P.Indicator
          className={cx("h-full rounded-full bg-accent", pct === null ? "fp-indeterminate w-2/5" : "w-full")}
          style={pct === null ? undefined : { transform: `translateX(-${100 - pct}%)` }}
        />
      </P.Root>
      {counter && (
        <p aria-live="polite" className="text-xs text-text-muted">
          {counter}
        </p>
      )}
    </div>
  );
}
