import { useId } from "react";
import { smoothPath, type Point } from "../../lib/chart";
import { QUALITY } from "./wifiView";
import { WINDOW_MS, segments, signalEvents, type SignalSample } from "./signalHistory";

const W = 600;
const H = 220;
/** The dBm range drawn: strong at the top. Readings outside it sit on the edge. */
const TOP = -30;
const BOTTOM = -90;
const TICKS = [-40, -50, -60, -70, -80, -90];
/** Quality zones, top to bottom (the radar's cut-offs). */
const ZONES = [
  { q: "excellent", from: TOP, to: -55.5 },
  { q: "good", from: -55.5, to: -67.5 },
  { q: "fair", from: -67.5, to: -75.5 },
  { q: "weak", from: -75.5, to: BOTTOM },
] as const;

const yOf = (dbm: number) => ((TOP - Math.min(TOP, Math.max(BOTTOM, dbm))) / (TOP - BOTTOM)) * H;
const pct = (v: number, of: number) => `${((v / of) * 100).toFixed(3)}%`;

/**
 * RSSI over the last 5 minutes (§4): the quality zones behind, a smooth line over a gradient fill,
 * dashed lines where this PC switched access point, red where it was disconnected. Where no readings
 * were taken (the page was closed) the line simply stops. Live: it shifts, never tweens. The words
 * are HTML over the SVG so they don't stretch; the chart's meaning is in its label and the stats.
 */
export function SignalChart({ samples, now, label }: { samples: readonly SignalSample[]; now: number; label: string }) {
  const gradientId = `sig${useId().replace(/[^a-zA-Z0-9]/g, "")}`;
  const start = now - WINDOW_MS;
  const xOf = (t: number) => ((t - start) / WINDOW_MS) * W;
  const lines = segments(samples)
    .map((seg) => seg.filter((p) => p.t >= start - 4_000))
    .filter((seg) => seg.length > 0);
  const events = signalEvents(samples, now).filter((e) => (e.kind === "roam" ? e.t >= start : e.to >= start));
  const roams = events.filter((e) => e.kind === "roam");
  const lastRoam = roams.at(-1);
  const last = samples.at(-1);
  const end = last?.kind === "connected" && last.dbm != null && now - last.t < 10_000 ? { x: xOf(last.t), y: yOf(last.dbm) } : null;

  return (
    <div className="fp-signal-chart">
      <div role="img" aria-label={label} className="relative h-56 w-full">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" focusable="false" aria-hidden className="absolute inset-0 size-full overflow-visible">
          <defs>
            <linearGradient id={gradientId} x1="0" y1="0" x2="0" y2="1">
              <stop offset="0" stopColor="var(--radar)" stopOpacity={0.3} />
              <stop offset="1" stopColor="var(--radar)" stopOpacity={0} />
            </linearGradient>
          </defs>
          {ZONES.map((z) => (
            <rect key={z.q} x={0} width={W} y={yOf(z.from)} height={yOf(z.to) - yOf(z.from)} fill={QUALITY[z.q].color} fillOpacity={0.07} />
          ))}
          {TICKS.map((d) => (
            <line key={d} x1={0} x2={W} y1={yOf(d)} y2={yOf(d)} stroke="var(--border)" strokeDasharray="3 5" vectorEffect="non-scaling-stroke" />
          ))}
          {events.map((e) =>
            e.kind === "dropout" ? (
              <rect
                key={`d${e.from}`}
                x={Math.max(0, xOf(e.from))}
                width={Math.max(2, xOf(e.to) - Math.max(0, xOf(e.from)))}
                y={0}
                height={H}
                fill="var(--sig-weak)"
                fillOpacity={0.16}
              />
            ) : null,
          )}
          {roams.map((e) => (
            <line key={`r${e.t}`} x1={xOf(e.t)} x2={xOf(e.t)} y1={0} y2={H} stroke="var(--sig-good)" strokeWidth={1.5} strokeDasharray="4 4" vectorEffect="non-scaling-stroke" />
          ))}
          {lines.map((seg) => {
            const pts: Point[] = seg.map((p) => [xOf(p.t), yOf(p.dbm)]);
            if (pts.length === 1) return null;
            const line = smoothPath(pts);
            const first = pts[0]?.[0] ?? 0;
            const lastX = pts.at(-1)?.[0] ?? 0;
            return (
              <g key={seg[0]?.t}>
                <path d={`${line}L${lastX},${H}L${first},${H}Z`} fill={`url(#${gradientId})`} />
                <path d={line} fill="none" stroke="var(--radar)" strokeOpacity={0.16} strokeWidth={7} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
                <path d={line} fill="none" stroke="var(--radar)" strokeWidth={2} strokeLinejoin="round" strokeLinecap="round" vectorEffect="non-scaling-stroke" />
              </g>
            );
          })}
        </svg>
        <div aria-hidden className="pointer-events-none absolute inset-0 text-[10px] text-text-faint tabular-nums">
          {TICKS.map((d) => (
            <span key={d} className="absolute left-1 -translate-y-1/2 bg-surface-1/70 px-0.5" style={{ top: pct(yOf(d), H) }}>
              {`${d}`.replace("-", "−")}
            </span>
          ))}
          {ZONES.map((z) => (
            <span key={z.q} className="absolute right-1.5 -translate-y-1/2 font-medium" style={{ top: pct((yOf(z.from) + yOf(z.to)) / 2, H), color: QUALITY[z.q].color }}>
              {QUALITY[z.q].label}
            </span>
          ))}
          {events.map((e) =>
            e.kind === "dropout" && xOf(e.to) - xOf(e.from) > W * 0.09 ? (
              <span key={`dl${e.from}`} className="fp-signal-flag fp-signal-flag-drop" style={{ left: pct(Math.max(0, xOf(e.from)), W) }}>
                {e.ongoing ? "Not connected" : "Disconnected"}
              </span>
            ) : null,
          )}
          {lastRoam && (
            <span className="fp-signal-flag fp-signal-flag-roam" style={{ left: pct(xOf(lastRoam.t), W) }}>
              {lastRoam.network ? `Switched to ${lastRoam.to}` : "Switched access point"}
            </span>
          )}
        </div>
        {end && (
          <span
            aria-hidden
            className="absolute size-2 -translate-x-1/2 -translate-y-1/2 rounded-full bg-[var(--radar)] shadow-[0_0_0_3px_color-mix(in_oklch,var(--radar)_25%,transparent),0_0_10px_var(--radar)]"
            style={{ left: pct(end.x, W), top: pct(end.y, H) }}
          />
        )}
      </div>
      <div aria-hidden className="mt-1.5 flex justify-between text-[10px] text-text-faint tabular-nums">
        <span>5 min ago</span>
        <span>4 min</span>
        <span>3 min</span>
        <span>2 min</span>
        <span>1 min</span>
        <span>now</span>
      </div>
    </div>
  );
}
