import type { ReactNode } from "react";
import type { Availability } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { TONE_TEXT, type Tone } from "../../lib/status";
import { Sparkline } from "./Sparkline";

interface MetricCardProps {
  label: string;
  reading: Availability<number>;
  unit?: string;
  format?: (n: number) => string;
  history?: readonly number[];
  historyMax?: number;
  /** e.g. "8 of 16 GB · 2.1 GB cached" */
  subline?: ReactNode;
  tone?: Tone;
}

const defaultFormat = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1));

export function MetricCard({
  label,
  reading,
  unit,
  format = defaultFormat,
  history = [],
  historyMax,
  subline,
  tone = "accent",
}: MetricCardProps) {
  const value = valueOf(reading);
  return (
    <section className="flex min-w-0 flex-col gap-2 rounded-lg border border-border bg-surface-1 p-4 shadow-1">
      <h3 className="text-xs font-medium text-text-muted">{label}</h3>
      {value === null ? (
        <>
          <p className="text-xl font-semibold text-na">
            <span aria-hidden>—</span>
            <span className="sr-only">Not available</span>
          </p>
          <div aria-hidden className="h-8 border-b border-dashed border-border" />
          <p className="text-xs text-text-faint">{unavailableReason(reading) ?? NOT_AVAILABLE_LABEL}</p>
        </>
      ) : (
        <>
          <p className="flex items-baseline gap-1">
            <span className="text-xl font-semibold text-text">{format(value)}</span>
            {unit && <span className="text-sm text-text-muted">{unit}</span>}
          </p>
          <Sparkline values={history} min={0} max={historyMax} className={TONE_TEXT[tone]} />
          {subline && <p className="truncate text-xs text-text-muted">{subline}</p>}
        </>
      )}
    </section>
  );
}
