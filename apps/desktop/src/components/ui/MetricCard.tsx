import type { CSSProperties, ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import type { Availability } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { cx } from "../../lib/cx";
import type { MetricState } from "../../lib/metricState";
import { TONE_TEXT, type Tone } from "../../lib/status";
import { useCountUp } from "../../lib/useCountUp";
import { Skeleton } from "./Skeleton";
import { Sparkline } from "./Sparkline";
import { StatusBadge } from "./StatusBadge";

interface MetricCardProps {
  label: string;
  icon?: LucideIcon;
  /** Identity colour (a CSS colour such as "var(--violet)"). A warn/crit state replaces it. */
  color?: string;
  /** What the reading means right now, shown as a chip ("Normal", "Critically low space"). */
  state?: MetricState;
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
  /** Forces a warn/crit colour without a chip. */
  tone?: Tone;
  /** Count up from 0 the first time a value arrives. Later updates are shown as is. */
  countUp?: boolean;
}

const defaultFormat = (n: number) => (Number.isInteger(n) ? String(n) : n.toFixed(1));
const isAlarm = (t: Tone | undefined): t is "warn" | "crit" => t === "warn" || t === "crit";

export function MetricCard(props: MetricCardProps) {
  const { label, icon: Icon, color = "var(--accent)", state, reading, unit, format = defaultFormat } = props;
  const { history = [], historyMax, meter, subline, footnote, tone, countUp = false } = props;
  const value = reading === null ? null : valueOf(reading);
  const shown = useCountUp(value, countUp);
  // A critical value is never drawn in the calm identity colour.
  const alarm = isAlarm(state?.tone) ? state.tone : isAlarm(tone) ? tone : null;
  const metric = alarm ? `var(--${alarm})` : color;
  const style = {
    "--metric": metric,
    "--card-glow": `color-mix(in oklch, ${metric} 55%, transparent)`,
  } as CSSProperties;

  return (
    <section style={style} className="fp-card fp-lift flex min-w-0 flex-col p-5">
      {/* Top-edge glow in the card's colour. */}
      <span aria-hidden className="absolute inset-x-8 -top-px h-px bg-[linear-gradient(90deg,transparent,var(--metric),transparent)]" />
      <span
        aria-hidden
        className="absolute inset-x-0 top-0 h-24 rounded-t-xl bg-[radial-gradient(70%_100%_at_50%_0%,color-mix(in_oklch,var(--metric)_13%,transparent),transparent)]"
      />
      <div className="relative flex min-w-0 flex-col gap-4">
        <header className="flex min-w-0 flex-col gap-3">
          <div className="flex min-w-0 items-center gap-2.5">
            {Icon && (
              <span
                aria-hidden
                className="flex size-9 shrink-0 items-center justify-center rounded-full bg-[color-mix(in_oklch,var(--metric)_15%,transparent)] text-[var(--metric)] shadow-[inset_0_0_0_1px_color-mix(in_oklch,var(--metric)_30%,transparent),0_0_16px_-4px_var(--metric)]"
              >
                <Icon strokeWidth={1.75} className="size-[18px]" />
              </span>
            )}
            <h3 className="fp-eyebrow truncate">{label}</h3>
          </div>
          {/* Its own row, so a long state ("Critically low space") never squeezes the label. */}
          <div className="flex h-6 min-w-0 items-center">{state && value !== null && <StateChip state={state} />}</div>
        </header>
        {reading === null ? (
          <div role="status" aria-label={`${label}: loading`} className="flex flex-col gap-4">
            <Skeleton className="h-10 w-28" />
            <Skeleton className="h-14 w-full" />
            <Skeleton className="h-4 w-32" />
          </div>
        ) : value === null ? (
          <>
            <p className="font-display text-[2.5rem] leading-10 font-semibold text-na">
              <span aria-hidden>—</span>
              <span className="sr-only">Not available</span>
            </p>
            <div aria-hidden className="h-14" />
            <p className="text-xs text-text-muted">{unavailableReason(reading) ?? NOT_AVAILABLE_LABEL}</p>
          </>
        ) : (
          <>
            <p className="flex items-baseline gap-1.5">
              <span
                className={cx(
                  "font-display text-[2.5rem] leading-10 font-semibold tracking-tight tabular-nums",
                  alarm ? TONE_TEXT[alarm] : "text-text",
                )}
              >
                {format(shown ?? value)}
              </span>
              {unit && <span className="text-sm text-text-muted">{unit}</span>}
            </p>
            {meter === undefined ? (
              <Sparkline values={history} min={0} max={historyMax} className="text-[var(--metric)]" />
            ) : (
              <Meter fraction={meter} />
            )}
            {(subline || footnote) && (
              <div className="flex flex-col gap-0.5">
                {subline && <p className="truncate text-xs text-text-muted">{subline}</p>}
                {footnote && <p className="truncate text-xs text-text-faint">{footnote}</p>}
              </div>
            )}
          </>
        )}
      </div>
    </section>
  );
}

/** Calm states are a quiet badge; warn/crit states get a tinted pill so they read at a glance. */
function StateChip({ state }: { state: MetricState }) {
  if (!isAlarm(state.tone)) return <StatusBadge tone={state.tone} label={state.label} className="shrink-0" />;
  return (
    <span className="inline-flex h-6 shrink-0 items-center gap-1.5 rounded-full border border-[color-mix(in_oklch,var(--metric)_45%,transparent)] bg-[color-mix(in_oklch,var(--metric)_12%,var(--surface-1))] px-2.5 text-xs font-medium whitespace-nowrap text-text shadow-[0_0_14px_-4px_var(--metric)]">
      <span aria-hidden className="size-1.5 rounded-full bg-[var(--metric)] shadow-[0_0_6px_var(--metric)]" />
      {state.label}
    </span>
  );
}

/** A thick rounded level bar with a gradient and a soft glow in the card's colour. */
function Meter({ fraction }: { fraction: number }) {
  const pct = Math.min(1, Math.max(0, fraction)) * 100;
  return (
    <div aria-hidden className="flex h-14 items-center">
      <div className="h-3 w-full rounded-full bg-surface-2 shadow-[inset_0_1px_2px_var(--shadow-color)]">
        <div
          className="h-full rounded-full bg-[linear-gradient(90deg,color-mix(in_oklch,var(--metric)_55%,transparent),var(--metric))] shadow-[0_0_14px_-2px_var(--metric)]"
          style={{ width: `${pct}%` }}
        />
      </div>
    </div>
  );
}
