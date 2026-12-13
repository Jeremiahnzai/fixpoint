import { useId } from "react";
import { smoothPath, type Point } from "../../lib/chart";
import { cx } from "../../lib/cx";

interface SparklineProps {
  values: readonly number[];
  /** Most samples drawn (the newest ones). */
  capacity?: number;
  min?: number;
  max?: number;
  className?: string;
}

const W = 300;
const H = 56;
/** Room above the line for its glow and the end dot. */
const PAD = 4;

/**
 * A smooth line over a gradient area that fades to transparent, spanning the card's full width.
 * The samples it has are spread across the whole width (never padded with made-up ones, H8), so a
 * chart is full from the second reading on. Shifts, never tweens (§7.6). Decorative: values are text.
 */
export function Sparkline({ values, capacity = 60, min, max, className }: SparklineProps) {
  const gradientId = `spark${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const data = values.slice(-capacity);

  if (data.length < 2) {
    return (
      <div aria-hidden className={cx("relative flex h-14 w-full items-end", className)}>
        <div className="h-px w-full border-t border-dashed border-current opacity-40" />
        <span className="absolute inset-x-0 bottom-2 text-center text-xs text-text-faint">Collecting readings…</span>
      </div>
    );
  }

  const lo = min ?? Math.min(...data);
  const hi = max ?? Math.max(...data);
  const span = hi - lo || 1;
  const x = (i: number) => (i / (data.length - 1)) * W;
  const y = (v: number) => H - 1 - ((Math.min(Math.max(v, lo), hi) - lo) / span) * (H - 1 - PAD);
  const pts: Point[] = data.map((v, i) => [x(i), y(v)]);
  const line = smoothPath(pts);
  const area = `${line}L${W},${H}L0,${H}Z`;
  const lastY = pts.at(-1)?.[1] ?? H;

  return (
    <div aria-hidden className={cx("relative h-14 w-full", className)}>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" focusable="false" className="absolute inset-0 size-full overflow-visible">
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="currentColor" stopOpacity={0.32} />
            <stop offset="1" stopColor="currentColor" stopOpacity={0} />
          </linearGradient>
        </defs>
        <path d={area} fill={`url(#${gradientId})`} />
        {/* Glow: a wide faint stroke under the line. A blur filter would re-blur on every 1 Hz update. */}
        <path
          d={line}
          fill="none"
          stroke="currentColor"
          strokeOpacity={0.14}
          strokeWidth={7}
          strokeLinejoin="round"
          strokeLinecap="round"
          vectorEffect="non-scaling-stroke"
        />
        <path
          d={line}
          fill="none"
          stroke="currentColor"
          strokeWidth={2}
          strokeLinejoin="round"
          strokeLinecap="round"
          vectorEffect="non-scaling-stroke"
        />
      </svg>
      {/* The end dot lives outside the stretched SVG so it stays round. */}
      <span
        className="absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-current shadow-[0_0_0_3px_color-mix(in_oklch,currentColor_25%,transparent),0_0_10px_currentColor]"
        style={{ left: "100%", top: `${(lastY / H) * 100}%` }}
      />
    </div>
  );
}
