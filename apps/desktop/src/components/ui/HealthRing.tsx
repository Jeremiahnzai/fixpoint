import type { Grade } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { gradeLabel, gradeTone, TONE_TEXT } from "../../lib/status";
import { ScanBeam, SegmentTip } from "./HealthRingParts";
import { Tooltip } from "./Tooltip";

export interface RingSegment {
  id: string;
  label: string;
  grade: Grade | null;
  /** Top reasons for this category's grade, shown on hover/focus. */
  reasons: string[];
  /** While a scan runs: whether this category's checks have finished (graded only at the end). */
  scan?: "pending" | "checked";
}

interface HealthRingProps {
  segments: readonly RingSegment[];
  overall: Grade | null;
  /** A scan is running: a beam circles the ring and segments fill as their checks finish. */
  scanning?: boolean;
  /** Changes when a new result arrives, so the segments draw in again (clockwise). */
  drawKey?: string | number;
  size?: number;
}

const C = 100;
const R = 80;
const STROKE = 14;
const CIRC = 2 * Math.PI * R;
/** Visible gap between segments (round caps eat STROKE/2 on each side, so it's added back). */
const GAP = 5;

/** A word that fits inside the ring at its size. */
function wordSize(word: string): string {
  if (word.length <= 8) return "text-[1.75rem] leading-8";
  if (word.length <= 9) return "text-xl";
  return "text-lg";
}

/**
 * One thick segment per category, coloured by grade with a soft glow, drawing in clockwise. Unscanned
 * segments are a dim track that breathes slowly. The centre shows a word, never a percentage (§7.4).
 */
export function HealthRing({ segments, overall, scanning = false, drawKey, size = 196 }: HealthRingProps) {
  const slot = CIRC / Math.max(segments.length, 1);
  const dash = Math.max(slot - GAP - STROKE, 0.5);
  const tone = gradeTone(overall);
  const checked = segments.filter((s) => s.scan === "checked").length;
  const word = scanning ? "Scanning" : gradeLabel(overall);
  const caption = scanning ? `${checked} of ${segments.length} checked` : overall ? "Overall" : "Run a scan to grade";

  const arc = (i: number) => ({
    cx: C,
    cy: C,
    r: R,
    fill: "none",
    strokeWidth: STROKE,
    strokeLinecap: "round" as const,
    strokeDasharray: `${dash} ${CIRC - dash}`,
    strokeDashoffset: -(i * slot + (GAP + STROKE) / 2),
  });
  const colourOf = (s: RingSegment) =>
    scanning ? (s.scan === "checked" ? "var(--accent)" : "var(--surface-2)") : s.grade ? `var(--${gradeTone(s.grade)})` : "var(--na)";

  return (
    <div className="relative shrink-0" style={{ width: size, height: size }}>
      <div
        aria-hidden
        className="absolute -inset-6 rounded-full"
        style={{
          background: `radial-gradient(circle, color-mix(in oklch, var(--${scanning ? "accent" : tone}) ${overall || scanning ? 20 : 8}%, transparent) 35%, transparent 70%)`,
        }}
      />
      <svg
        viewBox="0 0 200 200"
        width={size}
        height={size}
        role="group"
        aria-label={scanning ? `Scan running: ${checked} of ${segments.length} categories checked` : `Overall health: ${gradeLabel(overall)}`}
        className="relative -rotate-90"
      >
        <circle cx={C} cy={C} r={98} fill="none" stroke="var(--border)" strokeWidth={1} />
        <circle cx={C} cy={C} r={R - STROKE / 2 - 8} fill="none" stroke="var(--border)" strokeWidth={1} strokeDasharray="1 4" />
        {/* Soft glow: a blurred copy of the coloured segments, painted once. */}
        {!scanning && overall && (
          <g key={`glow-${drawKey ?? overall}`} aria-hidden className="opacity-60 blur-[6px]">
            {segments.map((s, i) =>
              s.grade ? <circle key={s.id} {...arc(i)} stroke={colourOf(s)} className="animate-[fp-fade_600ms_var(--ease)_backwards]" style={{ animationDelay: `${i * 60 + 150}ms` }} /> : null,
            )}
          </g>
        )}
        <g key={scanning ? "scan" : (drawKey ?? overall ?? "none")}>
          {segments.map((s, i) => {
            const dim = scanning ? s.scan !== "checked" : !s.grade;
            return (
              <Tooltip key={s.id} content={<SegmentTip segment={s} scanning={scanning} />}>
                <circle
                  tabIndex={0}
                  role="img"
                  aria-label={`${s.label}: ${scanning ? (s.scan === "checked" ? "Checked" : "Checking") : gradeLabel(s.grade)}`}
                  {...arc(i)}
                  stroke={colourOf(s)}
                  strokeOpacity={dim ? (scanning ? 1 : 0.28) : 1}
                  className={cx(
                    "[transform-box:view-box] origin-center",
                    !(dim && !scanning) && "animate-[fp-segment-in_520ms_var(--ease)_backwards]",
                  )}
                  style={{ animationDelay: `${i * 60}ms` }}
                />
              </Tooltip>
            );
          })}
        </g>
      </svg>
      {/* Unscanned segments breathe. The breath animates one overlay element's opacity, which the GPU
          does on its own; animating SVG children instead re-styles them on the main thread every frame. */}
      {!scanning && segments.some((s) => !s.grade) && (
        <svg aria-hidden viewBox="0 0 200 200" width={size} height={size} className="fp-pulse pointer-events-none absolute inset-0 -rotate-90">
          {segments.map((s, i) => (s.grade ? null : <circle key={s.id} {...arc(i)} stroke="var(--na)" strokeOpacity={0.3} />))}
        </svg>
      )}
      {scanning && <ScanBeam />}
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center gap-0.5 px-10 text-center">
        <span
          className={cx(
            "font-display font-semibold tracking-tight",
            wordSize(word),
            scanning ? "text-accent" : overall ? TONE_TEXT[tone] : "text-text",
          )}
        >
          {word}
        </span>
        <span className={cx("text-xs", overall || scanning ? "font-medium tracking-wider text-text-faint uppercase" : "text-text-muted")}>
          {caption}
        </span>
      </div>
    </div>
  );
}
