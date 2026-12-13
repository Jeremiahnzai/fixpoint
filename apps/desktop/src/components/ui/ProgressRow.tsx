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

/** Stage, elapsed time and a bar. While it runs, a soft light sweeps along the filled part (transform only). */
export function ProgressRow({ stage, percent, elapsedS, counter }: ProgressRowProps) {
  const pct = percent === null ? null : Math.min(100, Math.max(0, percent));
  const running = pct === null || pct < 100;
  return (
    <div className="flex flex-col gap-2">
      <div className="flex items-baseline justify-between gap-3">
        <span className="text-sm font-medium text-text">{stage}</span>
        <span className="text-xs text-text-muted">
          {formatElapsed(elapsedS)}
          {pct !== null && <span className="ml-1.5 font-semibold text-text">{Math.round(pct)}%</span>}
        </span>
      </div>
      <P.Root
        value={pct}
        max={100}
        aria-label={stage}
        className="relative h-2 overflow-hidden rounded-full bg-surface-2 shadow-[inset_0_1px_2px_var(--shadow-color)]"
      >
        <P.Indicator
          className={cx(
            "relative h-full overflow-hidden rounded-full bg-accent shadow-[0_0_12px_var(--accent-glow)] transition-soft",
            pct === null ? "fp-indeterminate w-2/5" : "w-full",
          )}
          style={pct === null ? undefined : { transform: `translateX(-${100 - pct}%)` }}
        >
          {pct !== null && running && (
            <span aria-hidden className="fp-sweep absolute inset-y-0 left-0 w-1/4"
              style={{ background: "linear-gradient(90deg, transparent, oklch(1 0 0 / 0.45), transparent)" }}
            />
          )}
        </P.Indicator>
      </P.Root>
      {counter && (
        <p aria-live="polite" className="text-xs text-text-muted">
          {counter}
        </p>
      )}
    </div>
  );
}
