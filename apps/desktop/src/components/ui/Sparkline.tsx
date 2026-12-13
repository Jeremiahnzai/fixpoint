import { useId } from "react";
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

/**
 * 1.5 px line over a gradient area fill (about 8% on average), with a dot on the newest sample.
 * Shifts, never tweens (§7.6). Decorative: values are shown as text.
 */
export function Sparkline({ values, capacity = 60, min, max, className }: SparklineProps) {
  const gradientId = `spark${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const data = values.slice(-capacity);

  const lo = min ?? Math.min(...data);
  const hi = max ?? Math.max(...data);
  const span = hi - lo || 1;
  const step = W / (capacity - 1);
  const first = capacity - data.length;
  const x = (i: number) => (first + i) * step;
  const y = (v: number) => H - 1 - ((Math.min(Math.max(v, lo), hi) - lo) / span) * (H - 2);
  const f = (n: number) => n.toFixed(2);

  const line = data.map((v, i) => `${i === 0 ? "M" : "L"}${f(x(i))},${f(y(v))}`).join("");
  const area = data.length > 1 ? `${line}L${f(x(data.length - 1))},${H}L${f(x(0))},${H}Z` : "";
  const last = data.at(-1);

  return (
    <div aria-hidden className={cx("relative h-10 w-full", className)}>
      <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" focusable="false" className="absolute inset-0 size-full overflow-visible">
        <defs>
          <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="currentColor" stopOpacity={0.18} />
            <stop offset="1" stopColor="currentColor" stopOpacity={0} />
          </linearGradient>
        </defs>
        <line x1={0} x2={W} y1={H - 0.5} y2={H - 0.5} stroke="var(--border)" strokeWidth={1} vectorEffect="non-scaling-stroke" />
        {area && <path d={area} fill={`url(#${gradientId})`} />}
        {data.length > 1 && (
          <path
            d={line}
            fill="none"
            stroke="currentColor"
            strokeWidth={1.5}
            strokeLinejoin="round"
            strokeLinecap="round"
            vectorEffect="non-scaling-stroke"
          />
        )}
      </svg>
      {/* The end dot lives outside the stretched SVG so it stays round. */}
      {last !== undefined && (
        <span
          className="absolute size-1.5 -translate-x-1/2 -translate-y-1/2 rounded-full bg-current shadow-[0_0_0_3px_color-mix(in_oklch,currentColor_25%,transparent)]"
          style={{ left: `${(x(data.length - 1) / W) * 100}%`, top: `${(y(last) / H) * 100}%` }}
        />
      )}
    </div>
  );
}
