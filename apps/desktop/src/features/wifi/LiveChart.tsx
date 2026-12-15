import { useId, useState, type PointerEvent } from "react";
import { smoothPath, type Point } from "../../lib/chart";
import { TRAFFIC_WINDOW_MS } from "./trafficHistory";

const W = 600;
const H = 160;

export interface ChartSeries {
  id: string;
  label: string;
  /** A CSS colour for the mark only; words stay in text colours. */
  color: string;
  /** `v` null: a reading that got no value (a lost ping), drawn as a break and a mark. */
  points: readonly { t: number; v: number | null }[];
  /** A longer silence than this breaks the line (the tab was closed). */
  gapMs: number;
  area?: boolean;
}

interface LiveChartProps {
  series: readonly ChartSeries[];
  now: number;
  /** The value at the top edge. */
  top: number;
  /** Values that get a dashed gridline and a label. */
  ticks: readonly number[];
  tickText: (v: number) => string;
  valueText: (v: number) => string;
  /** What a `null` reading means, for the hover readout and the legend ("No answer"). */
  missingText?: string;
  /** The chart's meaning for screen readers; the stats beside it say the same in text. */
  label: string;
}

const pct = (v: number, of: number) => `${((v / of) * 100).toFixed(3)}%`;
const agoText = (ms: number) => (ms < 1500 ? "now" : `${Math.round(ms / 1000)} s ago`);

/** Unbroken runs of values: split where a reading is missing or the readings paused. */
function lines(points: ChartSeries["points"], gapMs: number, start: number): { t: number; v: number }[][] {
  const out: { t: number; v: number }[][] = [];
  let cur: { t: number; v: number }[] = [];
  let prevT: number | null = null;
  for (const p of points) {
    if (p.t < start - gapMs) continue;
    if (p.v == null || (prevT != null && p.t - prevT > gapMs)) {
      if (cur.length) out.push(cur);
      cur = [];
    }
    if (p.v != null) cur.push({ t: p.t, v: p.v });
    prevT = p.t;
  }
  if (cur.length) out.push(cur);
  return out;
}

/**
 * The last 2 minutes as lines or areas over one value axis, shifting left as readings arrive (no
 * tweening). Missing readings break the line and get a small mark along the bottom. Pointing at the
 * chart shows a crosshair with each series' reading at that moment.
 */
export function LiveChart({ series, now, top, ticks, tickText, valueText, missingText, label }: LiveChartProps) {
  const gradientBase = `lc${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const [hoverT, setHoverT] = useState<number | null>(null);
  const start = now - TRAFFIC_WINDOW_MS;
  const xOf = (t: number) => ((t - start) / TRAFFIC_WINDOW_MS) * W;
  const yOf = (v: number) => H - (Math.min(top, Math.max(0, v)) / top) * H;
  const missing = series.flatMap((s) => s.points.filter((p) => p.v == null && p.t >= start).map((p) => ({ id: s.id, t: p.t, color: s.color })));

  const onMove = (e: PointerEvent<HTMLDivElement>) => {
    const r = e.currentTarget.getBoundingClientRect();
    if (r.width <= 0) return;
    setHoverT(start + ((e.clientX - r.left) / r.width) * TRAFFIC_WINDOW_MS);
  };
  const nearest = (s: ChartSeries, t: number) => {
    let best: ChartSeries["points"][number] | null = null;
    for (const p of s.points) if (!best || Math.abs(p.t - t) < Math.abs(best.t - t)) best = p;
    return best && Math.abs(best.t - t) <= Math.max(1500, s.gapMs / 3) ? best : null;
  };
  const hover =
    hoverT == null
      ? null
      : series.map((s) => ({ s, p: nearest(s, hoverT) })).filter((h): h is { s: ChartSeries; p: ChartSeries["points"][number] } => h.p != null);
  const hoverAt = hover?.[0]?.p.t ?? null;

  return (
    <div className="fp-live-chart">
      <div role="img" aria-label={label} className="relative h-40 w-full" onPointerMove={onMove} onPointerLeave={() => setHoverT(null)}>
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" focusable="false" aria-hidden className="absolute inset-0 size-full overflow-visible">
          <defs>
            {series.map((s) => (
              <linearGradient key={s.id} id={`${gradientBase}${s.id}`} x1="0" y1="0" x2="0" y2="1">
                <stop offset="0" stopColor={s.color} stopOpacity={0.34} />
                <stop offset="1" stopColor={s.color} stopOpacity={0.1} />
              </linearGradient>
            ))}
          </defs>
          {ticks.map((v) => (
            <line key={v} x1={0} x2={W} y1={yOf(v)} y2={yOf(v)} stroke="var(--border)" strokeDasharray="3 5" vectorEffect="non-scaling-stroke" />
          ))}
          <line x1={0} x2={W} y1={H} y2={H} stroke="var(--border-strong)" vectorEffect="non-scaling-stroke" />
          {series.map((s) =>
            lines(s.points, s.gapMs, start).map((run) => {
              const pts: Point[] = run.map((p) => [xOf(p.t), yOf(p.v)]);
              const first = pts[0];
              if (!first) return null;
              if (pts.length === 1) {
                return <circle key={`${s.id}${run[0]?.t}`} cx={first[0]} cy={first[1]} r={2} fill={s.color} />;
              }
              const d = smoothPath(pts);
              const lastX = pts.at(-1)?.[0] ?? 0;
              return (
                <g key={`${s.id}${run[0]?.t}`}>
                  {s.area && <path d={`${d}L${lastX},${H}L${first[0]},${H}Z`} fill={`url(#${gradientBase}${s.id})`} />}
                  <path d={d} fill="none" stroke={s.color} strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
                </g>
              );
            }),
          )}
          {missing.map((m) => (
            <line key={`${m.id}${m.t}`} x1={xOf(m.t)} x2={xOf(m.t)} y1={H - 10} y2={H} stroke="var(--crit)" strokeWidth={2} vectorEffect="non-scaling-stroke" />
          ))}
          {hoverAt != null && <line x1={xOf(hoverAt)} x2={xOf(hoverAt)} y1={0} y2={H} stroke="var(--text-faint)" strokeWidth={1} vectorEffect="non-scaling-stroke" />}
        </svg>
        <div aria-hidden className="pointer-events-none absolute inset-0 text-[10px] text-text-faint tabular-nums">
          {ticks.map((v) => (
            <span key={v} className="absolute left-1 -translate-y-1/2 bg-surface-1/70 px-0.5" style={{ top: pct(yOf(v), H) }}>
              {tickText(v)}
            </span>
          ))}
        </div>
        {hover && hoverAt != null && hover.length > 0 && (
          <div
            aria-hidden
            className="fp-live-tip"
            style={{ left: pct(xOf(hoverAt), W), transform: `translateX(${xOf(hoverAt) > W * 0.6 ? "calc(-100% - 10px)" : "10px"})` }}
          >
            <span className="text-text-faint">{agoText(now - hoverAt)}</span>
            {hover.map(({ s, p }) => (
              <span key={s.id} className="flex items-center gap-1.5">
                <span className="size-2 rounded-full" style={{ background: s.color }} />
                <span className="text-text-muted">{s.label}</span>
                <span className="ml-auto pl-3 font-medium text-text">{p.v == null ? (missingText ?? "—") : valueText(p.v)}</span>
              </span>
            ))}
          </div>
        )}
      </div>
      <div aria-hidden className="mt-1.5 flex justify-between text-[10px] text-text-faint tabular-nums">
        <span>2 min ago</span>
        <span>90 s</span>
        <span>60 s</span>
        <span>30 s</span>
        <span>now</span>
      </div>
    </div>
  );
}

/** Series names with their colour, so identity never rests on colour alone. */
export function ChartLegend({ items }: { items: readonly { label: string; color: string; missing?: boolean }[] }) {
  return (
    <ul aria-hidden className="flex flex-wrap items-center gap-x-4 gap-y-1 text-[11px] text-text-muted">
      {items.map((i) => (
        <li key={i.label} className="flex items-center gap-1.5">
          {i.missing ? <span className="h-2.5 w-0.5 rounded-full" style={{ background: i.color }} /> : <span className="h-0.5 w-3 rounded-full" style={{ background: i.color }} />}
          {i.label}
        </li>
      ))}
    </ul>
  );
}
