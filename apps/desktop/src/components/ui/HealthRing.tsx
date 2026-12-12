import type { Grade } from "../../lib/bindings";
import { gradeLabel, gradeTone } from "../../lib/status";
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

const R = 52;
const STROKE = 10;
const CIRC = 2 * Math.PI * R;
const GAP = 3;

/** One segment per category, coloured by grade. The centre shows a word, never a percentage (§7.4). */
export function HealthRing({ segments, overall, size = 120 }: HealthRingProps) {
  const slot = CIRC / Math.max(segments.length, 1);
  return (
    <div className="relative shrink-0" style={{ width: size, height: size }}>
      <svg
        viewBox="0 0 120 120"
        width={size}
        height={size}
        role="group"
        aria-label={`Overall health: ${gradeLabel(overall)}`}
        className="-rotate-90"
      >
        <circle cx={60} cy={60} r={R} fill="none" stroke="var(--surface-2)" strokeWidth={STROKE} />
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
              strokeOpacity={s.grade ? 1 : 0.35}
              strokeWidth={STROKE}
              strokeDasharray={`${slot - GAP} ${CIRC - slot + GAP}`}
              strokeDashoffset={-i * slot}
            />
          </Tooltip>
        ))}
      </svg>
      <div className="pointer-events-none absolute inset-0 flex flex-col items-center justify-center text-center">
        <span className="text-base leading-tight font-semibold text-text">{gradeLabel(overall)}</span>
        <span className="text-xs text-text-faint">Overall</span>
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
