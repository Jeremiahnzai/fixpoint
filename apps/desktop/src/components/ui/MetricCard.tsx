import type { ReactNode } from "react";
import type { Availability } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { cx } from "../../lib/cx";
import { TONE_BG, TONE_TEXT, type Tone } from "../../lib/status";
import { Skeleton } from "./Skeleton";
import { Sparkline } from "./Sparkline";

interface MetricCardProps {
  label: string;
  /** `null` while the first reading is on its way (skeleton). */
  reading: Availability<number> | null;
  unit?: string;
  format?: (n: number) => string;
  /** Up to 60 samples for the sparkline. */
  history?: readonly number[];
  historyMax?: number;
  /** 0–1: draws a level bar instead of a sparkline (storage, battery). */
  meter?: number;
  /** e.g. "8 of 16 GB · 2.1 GB available" */
  subline?: ReactNode;
  footnote?: ReactNode;
  tone?: Tone;
}

const defaultFormat = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1));

export function MetricCard(props: MetricCardProps) {
  const { label, reading, unit, format = defaultFormat, history = [], historyMax, meter, subline, footnote, tone = "accent" } = props;
  const value = reading === null ? null : valueOf(reading);
  return (
    <section className="flex min-w-0 flex-col gap-2 rounded-lg border border-border bg-surface-1 p-4 shadow-1">
      <h3 className="text-xs font-medium text-text-muted">{label}</h3>
      {reading === null ? (
        <div role="status" aria-label={`${label}: loading`} className="flex flex-col gap-2">
          <Skeleton className="h-8 w-20" />
          <Skeleton className="h-8 w-full" />
          <Skeleton className="h-4 w-32" />
        </div>
      ) : value === null ? (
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
          {meter === undefined ? (
            <Sparkline values={history} min={0} max={historyMax} className={TONE_TEXT[tone]} />
          ) : (
            <Meter fraction={meter} tone={tone} />
          )}
          {subline && <p className="truncate text-xs text-text-muted">{subline}</p>}
          {footnote && <p className="truncate text-xs text-text-faint">{footnote}</p>}
        </>
      )}
    </section>
  );
}

function Meter({ fraction, tone }: { fraction: number; tone: Tone }) {
  const pct = Math.min(1, Math.max(0, fraction)) * 100;
  return (
    <div aria-hidden className="flex h-8 items-center">
      <div className="h-1.5 w-full overflow-hidden rounded-full bg-surface-2">
        <div className={cx("h-full rounded-full", TONE_BG[tone])} style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
