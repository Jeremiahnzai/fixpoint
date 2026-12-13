import type { ReactNode } from "react";
import type { Availability } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { cx } from "../../lib/cx";
import { TONE_BG, TONE_TEXT, type Tone } from "../../lib/status";
import { useCountUp } from "../../lib/useCountUp";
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
  /** Accent normally; warn/crit once a threshold is crossed (the value and chart change colour). */
  tone?: Tone;
  /** Count up from 0 the first time a value arrives. Later updates are shown as is. */
  countUp?: boolean;
}

const defaultFormat = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1));

export function MetricCard(props: MetricCardProps) {
  const { label, reading, unit, format = defaultFormat, history = [], historyMax, meter, subline, footnote, tone = "accent", countUp = false } = props;
  const value = reading === null ? null : valueOf(reading);
  const shown = useCountUp(value, countUp);
  const alarm = tone === "warn" || tone === "crit";
  return (
    <section className="fp-card fp-lift flex min-w-0 flex-col gap-3 p-5">
      <h3 className="fp-eyebrow">{label}</h3>
      {reading === null ? (
        <div role="status" aria-label={`${label}: loading`} className="flex flex-col gap-3">
          <Skeleton className="h-10 w-24" />
          <Skeleton className="h-10 w-full" />
          <Skeleton className="h-4 w-32" />
        </div>
      ) : value === null ? (
        <>
          <p className="font-display text-2xl font-semibold text-na">
            <span aria-hidden>—</span>
            <span className="sr-only">Not available</span>
          </p>
          <div aria-hidden className="h-10" />
          <p className="text-xs text-text-muted">{unavailableReason(reading) ?? NOT_AVAILABLE_LABEL}</p>
        </>
      ) : (
        <>
          <p className="flex items-baseline gap-1.5">
            <span className={cx("font-display text-2xl font-semibold tracking-tight", alarm ? TONE_TEXT[tone] : "text-text")}>
              {format(shown ?? value)}
            </span>
            {unit && <span className="text-sm text-text-muted">{unit}</span>}
          </p>
          {meter === undefined ? (
            <Sparkline values={history} min={0} max={historyMax} className={TONE_TEXT[tone]} />
          ) : (
            <Meter fraction={meter} tone={tone} />
          )}
          {(subline || footnote) && (
            <div className="flex flex-col gap-0.5">
              {subline && <p className="truncate text-xs text-text-muted">{subline}</p>}
              {footnote && <p className="truncate text-xs text-text-faint">{footnote}</p>}
            </div>
          )}
        </>
      )}
    </section>
  );
}

function Meter({ fraction, tone }: { fraction: number; tone: Tone }) {
  const pct = Math.min(1, Math.max(0, fraction)) * 100;
  return (
    <div aria-hidden className="flex h-10 items-center">
      <div className="h-2 w-full overflow-hidden rounded-full bg-surface-2 shadow-[inset_0_1px_2px_var(--shadow-color)]">
        <div className={cx("h-full rounded-full", TONE_BG[tone])} style={{ width: `${pct}%` }} />
      </div>
    </div>
  );
}
