import { cx } from "../../lib/cx";

interface SparklineProps {
  values: readonly number[];
  /** Number of sample slots; new samples enter from the right. */
  capacity?: number;
  min?: number;
  max?: number;
  className?: string;
}

const W = 100;
const H = 32;

/** Stroke-only sparkline with an 8% area fill. Shifts, never tweens (§7.6). Decorative: values are shown as text. */
export function Sparkline({ values, capacity = 60, min, max, className }: SparklineProps) {
  const data = values.slice(-capacity);
  if (data.length < 2) return <div aria-hidden className={cx("h-8", className)} />;

  const lo = min ?? Math.min(...data);
  const hi = max ?? Math.max(...data);
  const span = hi - lo || 1;
  const step = W / (capacity - 1);
  const first = capacity - data.length;
  const x = (i: number) => ((first + i) * step).toFixed(2);
  const y = (v: number) => (H - 1 - ((Math.min(Math.max(v, lo), hi) - lo) / span) * (H - 2)).toFixed(2);

  const line = data.map((v, i) => `${i === 0 ? "M" : "L"}${x(i)},${y(v)}`).join("");
  const area = `${line}L${x(data.length - 1)},${H}L${x(0)},${H}Z`;

  return (
    <svg
      viewBox={`0 0 ${W} ${H}`}
      preserveAspectRatio="none"
      aria-hidden
      focusable="false"
      className={cx("h-8 w-full overflow-visible", className)}
    >
      <path d={area} fill="currentColor" fillOpacity={0.08} />
      <path
        d={line}
        fill="none"
        stroke="currentColor"
        strokeWidth={1.5}
        strokeLinejoin="round"
        strokeLinecap="round"
        vectorEffect="non-scaling-stroke"
      />
    </svg>
  );
}
