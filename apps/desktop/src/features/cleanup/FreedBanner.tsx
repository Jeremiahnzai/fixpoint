import { CircleCheck, Info } from "lucide-react";
import { useCountUp } from "../../lib/useCountUp";
import { size } from "./cleanupView";

interface FreedBannerProps {
  /** Measured before and after; null when it couldn't be measured or nothing changed. */
  freed: number | null;
  /** What was done, e.g. "Removed 2 apps". */
  what: string;
  /** Why there's no number, when there isn't one. */
  unmeasured?: string;
}

/** The success moment: the freed number counts up. It is always a before/after measurement, never an estimate. */
export function FreedBanner({ freed, what, unmeasured }: FreedBannerProps) {
  const shown = useCountUp(freed, true, 1100);
  return (
    <div
      role="status"
      className="flex items-center gap-4 rounded-lg border border-[color-mix(in_oklch,var(--ok)_35%,transparent)] bg-[color-mix(in_oklch,var(--ok)_10%,transparent)] px-4 py-3 animate-[fp-rise_320ms_var(--ease)_backwards]"
    >
      <span aria-hidden className="flex size-10 shrink-0 items-center justify-center rounded-full bg-[color-mix(in_oklch,var(--ok)_20%,transparent)] text-ok">
        {freed === null ? <Info className="size-5" /> : <CircleCheck className="size-5" />}
      </span>
      <div className="flex min-w-0 flex-col">
        {freed !== null && shown !== null ? (
          <p className="font-display text-2xl font-semibold text-text tabular-nums">
            Freed {size(shown)}
            <span className="sr-only"> (measured: {size(freed)})</span>
          </p>
        ) : (
          <p className="text-sm font-semibold text-text">{what}</p>
        )}
        <p className="text-xs text-text-muted">
          {freed !== null ? `${what} · measured as free space before and after` : (unmeasured ?? "Free space didn't measurably change.")}
        </p>
      </div>
    </div>
  );
}
