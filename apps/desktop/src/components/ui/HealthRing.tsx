import type { Grade } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { gradeLabel, gradeTone, TONE_TEXT } from "../../lib/status";
import { Tooltip } from "./Tooltip";

export interface RingSegment {
  id: string;
  label: string;
  grade: Grade | null;
  /** Top reasons for this category's grade, shown on hover/focus. */
  reasons: string[];
}

interface HealthRingProps {
  segments: readonly RingSegment[];
  overall: Grade | null;
  size?: number;
}

const R = 50;
const STROKE = 9;
const CIRC = 2 * Math.PI * R;
/** Visible gap between segments (round caps eat STROKE/2 on each side, so it's added back). */
const GAP = 4;

/**
 * One segment per category, coloured by grade, settling into place on first draw. A soft glow in the
 * grade's colour sits behind it. The centre shows a word, never a percentage (§7.4).
 */
export function HealthRing({ segments, overall, size = 120 }: HealthRingProps) {
  const slot = CIRC / Math.max(segments.length, 1);
  const dash = Math.max(slot - GAP - STROKE, 0.5);
  const tone = gradeTone(overall);
  return (
    <div className="relative shrink-0" style={{ width: size, height: size }}>
      {overall && (
        <div
          aria-hidden
          className="absolute -inset-4 rounded-full"
          style={{ background: `radial-gradient(circle, color-mix(in oklch, var(--${tone}) 22%, transparent) 30%, transparent 70%)` }}
        />
      )}
      <svg
        viewBox="0 0 120 120"
        width={size}
        height={size}
        role="group"
        aria-label={`Overall health: ${gradeLabel(overall)}`}
        className="relative -rotate-90"
      >
        <circle cx={60} cy={60} r={59} fill="none" stroke="var(--border)" strokeWidth={1} />
        <circle cx={60} cy={60} r={R} fill="none" stroke="var(--surface-2)" strokeWidth={STROKE} />
        <circle cx={60} cy={60} r={R - 9} fill="none" stroke="var(--border)" strokeWidth={1} strokeDasharray="1 3" />
        {/* Keyed on the grade so the segments draw in again when a new result arrives. */}
        <g key={overall ?? "none"}>
          {segments.map((s, i) => (
            <Tooltip key={s.id} content={<SegmentTip segment={s} />}>
              <circle
                tabIndex={0}
                role="img"
                aria-label={`${s.label}: ${gradeLabel(s.grade)}`}
                cx={60}
                cy={60}
                r={R}
                fill="none"
                stroke={`var(--${gradeTone(s.grade)})`}
                strokeOpacity={s.grade ? 1 : 0.4}
                strokeWidth={STROKE}
                strokeLinecap="round"
                strokeDasharray={`${dash} ${CIRC - dash}`}
                strokeDashoffset={-(i * slot + (GAP + STROKE) / 2)}
                className="[transform-box:view-box] origin-center animate-[fp-segment-in_520ms_var(--ease)_backwards]"
                style={{ animationDelay: `${i * 55}ms` }}
              />
            </Tooltip>
          ))}
        </g>
      </svg>
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
        <span
          className={cx(
            "font-display leading-tight font-semibold",
            gradeLabel(overall).length > 9 ? "text-sm" : "text-base",
            overall ? TONE_TEXT[tone] : "text-text-muted",
          )}
        >
          {gradeLabel(overall)}
        </span>
        <span className="text-xs font-medium tracking-wider text-text-faint uppercase">Overall</span>
      </div>
    </div>
  );
}

function SegmentTip({ segment }: { segment: RingSegment }) {
  return (
    <div className="flex flex-col gap-1">
      <span className="font-medium">
        {segment.label} · {gradeLabel(segment.grade)}
      </span>
      {segment.reasons.length === 0 ? (
        <span className="text-text-muted">No findings in this category.</span>
      ) : (
        <ul className="list-disc pl-4 text-text-muted">
          {segment.reasons.slice(0, 3).map((r) => (
            <li key={r}>{r}</li>
          ))}
        </ul>
      )}
    </div>
  );
}
