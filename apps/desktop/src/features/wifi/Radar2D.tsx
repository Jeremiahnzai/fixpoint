import { useId, useMemo, useRef, useState, type KeyboardEvent } from "react";
import type { WifiNetwork } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { RING_DBM, clockwise, layoutMarkers, linkBend, networkLinks, radiusFor, step, type Marker } from "./radarLayout";
import { useWifi } from "./wifiStore";
import { QUALITY, apSummary, displayName, signalText } from "./wifiView";

/** Radar units (0–1) to SVG units. The view box is ±110: room round the −90 dBm ring (r = 100) for labels. */
const S = 100;
const VIEW = 110;
/** The sweep covers the outer ring, which sits just outside −90 dBm. */
const SWEEP_R = radiusFor(-90) * S + 4;
/** One turn of the sweep, in seconds; each marker pings as the sweep passes it. */
export const SWEEP_S = 4;
/** Markers that always carry a name: the connection and the few strongest. */
const LABEL_STRONGEST = 3;

interface RadarProps {
  networks: readonly WifiNetwork[];
  namesHidden: boolean;
  /** Filters hide every access point (as opposed to none heard at all). */
  filtered: boolean;
  /** The caption that explains what the radar shows (R3). */
  describedBy?: string;
}

/**
 * The 2D radar (§3 fallback): an SVG, so it costs nothing to draw between scans. The sweep and the
 * pings are compositor-only CSS animations that pause with the other ambient motion and are gone
 * under reduced motion. Distance from the centre is signal in dBm (R1); the angle only comes from
 * the access point's address (R2).
 */
export function Radar2D({ networks, namesHidden, filtered, describedBy }: RadarProps) {
  const uid = useId().replace(/[^a-zA-Z0-9]/g, "");
  const markers = useMemo(() => layoutMarkers(networks), [networks]);
  const links = useMemo(() => networkLinks(markers), [markers]);
  const names = useMemo(() => new Map(networks.map((n) => [n.key, displayName(n.ssid, n.hidden, namesHidden).text])), [networks, namesHidden]);
  const hovered = useWifi((s) => s.hovered);
  const selected = useWifi((s) => s.selected);
  const setHovered = useWifi((s) => s.setHovered);
  const select = useWifi((s) => s.select);
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const nodes = useRef(new Map<string, SVGGElement>());
  const sweep = useRef<HTMLDivElement>(null);

  const has = (k: string | null): k is string => k != null && markers.some((m) => m.key === k);
  // One tab stop for the whole radar (roving tabindex); arrows move round it.
  const tabKey = [focusKey, selected].find(has) ?? clockwise(markers)[0]?.key ?? null;
  const labelled = labelKeys(markers, hovered, selected, focusKey);
  const hot = (m: Marker) => m.key === hovered || m.networkKey === hovered;
  const chosen = markers.find((m) => m.key === selected);
  const live = markers.filter((m) => !m.ap.gone).length;

  const focus = (key: string | null) => {
    if (!key) return;
    setFocusKey(key);
    nodes.current.get(key)?.focus();
  };
  const onKey = (e: KeyboardEvent, key: string) => {
    const order = clockwise(markers);
    switch (e.key) {
      case "ArrowRight":
      case "ArrowDown":
        focus(step(markers, key, 1));
        break;
      case "ArrowLeft":
      case "ArrowUp":
        focus(step(markers, key, -1));
        break;
      case "Home":
        focus(order[0]?.key ?? null);
        break;
      case "End":
        focus(order.at(-1)?.key ?? null);
        break;
      case "Enter":
      case " ":
        select(selected === key ? null : key);
        break;
      case "Escape":
        if (!selected) return;
        select(null);
        break;
      default:
        return;
    }
    e.preventDefault();
  };
  // Where the sweep is now, so a marker that appears later still pings as the sweep passes it.
  const sweepMs = () => {
    const t = sweep.current?.getAnimations?.()[0]?.currentTime;
    return typeof t === "number" ? t : 0;
  };

  return (
    <div className="fp-radar">
      <svg aria-hidden viewBox={`${-VIEW} ${-VIEW} ${VIEW * 2} ${VIEW * 2}`} focusable="false">
        <defs>
          <radialGradient id={`${uid}glow`}>
            <stop offset="0" stopColor="var(--radar)" stopOpacity={0.16} />
            <stop offset="0.6" stopColor="var(--radar)" stopOpacity={0.05} />
            <stop offset="1" stopColor="var(--radar)" stopOpacity={0} />
          </radialGradient>
        </defs>
        <circle r={SWEEP_R} fill={`url(#${uid}glow)`} />
        {[0, 45, 90, 135].map((a) => {
          const rad = (a * Math.PI) / 180;
          const r = radiusFor(-90) * S;
          return (
            <line key={a} x1={-Math.sin(rad) * r} y1={Math.cos(rad) * r} x2={Math.sin(rad) * r} y2={-Math.cos(rad) * r} className="fp-radar-axis" />
          );
        })}
        {RING_DBM.map((dbm) => {
          const r = radiusFor(dbm) * S;
          return (
            <g key={dbm}>
              <circle r={r} className={cx("fp-radar-ring", dbm === -90 && "fp-radar-ring-outer")} />
              <text x={1.6} y={-r - 1.4} className="fp-radar-ring-label">
                {`${dbm} dBm`.replace("-", "−")}
              </text>
            </g>
          );
        })}
      </svg>
      <div
        ref={sweep}
        aria-hidden
        className="fp-radar-sweep"
        style={{ inset: `${((VIEW - SWEEP_R) / (VIEW * 2)) * 100}%`, animationDuration: `${SWEEP_S}s` }}
      />
      <div aria-hidden className="fp-radar-pings">
        {markers.map((m) => (m.ap.gone ? null : <Ping key={m.key} marker={m} sweepMs={sweepMs} />))}
      </div>
      <svg
        viewBox={`${-VIEW} ${-VIEW} ${VIEW * 2} ${VIEW * 2}`}
        role="group"
        aria-label={`Radar of nearby Wi-Fi: ${live} access point${live === 1 ? "" : "s"}. Closer to the centre means a stronger signal. Use the arrow keys to move between them.`}
        aria-describedby={describedBy}
        onPointerLeave={() => setHovered(null)}
      >
        {chosen && (
          <g aria-hidden className="fp-radar-chosen">
            <circle r={chosen.r * S} />
            <line x1={0} y1={0} x2={chosen.x * S} y2={chosen.y * S} />
          </g>
        )}
        <g aria-hidden>
          {links.map(([a, b]) => {
            const c = linkBend(a, b);
            const p = (n: number) => (n * S).toFixed(2);
            return (
              <path
                key={`${a.key}-${b.key}`}
                d={`M${p(a.x)} ${p(a.y)}Q${p(c.x)} ${p(c.y)} ${p(b.x)} ${p(b.y)}`}
                className={cx("fp-radar-link", (hot(a) || hot(b) || a.networkKey === chosen?.networkKey) && "fp-radar-link-hot")}
              />
            );
          })}
        </g>
        <CentreGlyph />
        {markers.length === 0 && (
          <text y={22} textAnchor="middle" className="fp-radar-empty">
            {filtered ? "No access points match these filters" : "No access points heard"}
          </text>
        )}
        {markers.map((m) => {
          const name = names.get(m.networkKey) ?? "";
          return (
            <g
              key={m.key}
              ref={(el) => {
                if (el) nodes.current.set(m.key, el);
                else nodes.current.delete(m.key);
              }}
              role="button"
              tabIndex={m.key === tabKey ? 0 : -1}
              aria-label={apSummary(m.ap, name)}
              aria-pressed={m.key === selected}
              data-key={m.key}
              transform={`translate(${(m.x * S).toFixed(2)} ${(m.y * S).toFixed(2)})`}
              className={cx("fp-radar-marker", m.ap.gone && "fp-radar-gone", hot(m) && "fp-radar-hot")}
              onPointerEnter={() => setHovered(m.key)}
              onFocus={() => setFocusKey(m.key)}
              onClick={() => {
                setFocusKey(m.key);
                select(selected === m.key ? null : m.key);
              }}
              onKeyDown={(e) => onKey(e, m.key)}
            >
              <MarkerShape marker={m} selected={m.key === selected} />
              {labelled.has(m.key) && <MarkerLabel marker={m} name={name} />}
            </g>
          );
        })}
      </svg>
    </div>
  );
}

/** Which markers carry a name: the connection, the strongest few, and whatever is pointed at. */
export function labelKeys(markers: readonly Marker[], hovered: string | null, selected: string | null, focused: string | null): Set<string> {
  const keys = new Set<string>();
  const live = markers.filter((m) => !m.ap.gone).sort((a, b) => a.r - b.r);
  for (const m of live.slice(0, LABEL_STRONGEST)) keys.add(m.key);
  for (const m of markers) {
    if (m.ap.ap.connected || m.key === hovered || m.key === selected || m.key === focused) keys.add(m.key);
  }
  return keys;
}

function MarkerShape({ marker: m, selected }: { marker: Marker; selected: boolean }) {
  const color = QUALITY[m.ap.ap.signal.quality].color;
  const hollow = m.ap.ap.hidden || m.ap.gone;
  return (
    <>
      {/* A generous invisible hit area, so small dots are easy to point at. */}
      <circle r={8} className="fp-radar-hit" />
      <circle r={9} className="fp-radar-focus" />
      {selected && <circle r={7.6} className="fp-radar-selected" />}
      {m.ap.ap.connected && <circle r={6.2} className="fp-radar-connected" />}
      {m.ap.isNew && !m.ap.gone && <circle r={4} className="fp-radar-new" style={{ fill: color }} />}
      <circle
        r={m.ap.ap.connected ? 3.9 : 3.3}
        className="fp-radar-dot"
        style={{ fill: hollow ? "var(--surface-1)" : color, stroke: color, strokeDasharray: m.ap.gone ? "1.6 1.4" : undefined }}
      />
    </>
  );
}

function MarkerLabel({ marker: m, name }: { marker: Marker; name: string }) {
  const right = m.x * S < 52;
  const x = right ? 7.5 : -7.5;
  const short = name.length > 22 ? `${name.slice(0, 21)}…` : name;
  return (
    <text aria-hidden x={x} y={-1} textAnchor={right ? "start" : "end"} className="fp-radar-label">
      <tspan className={cx("fp-radar-label-name", m.ap.ap.hidden && "italic")}>{short}</tspan>
      <tspan x={x} dy={6.2} className="fp-radar-label-value">
        {signalText(m.ap)}
      </tspan>
    </text>
  );
}

/**
 * The ping under a marker: an HTML element so the browser can animate it off the main thread. Its
 * delay puts the ping where the sweep is, measured against the sweep's own clock (which stops when
 * ambient motion pauses), so markers that arrive with a later scan stay in step.
 */
function Ping({ marker: m, sweepMs }: { marker: Marker; sweepMs: () => number }) {
  const [born] = useState(sweepMs);
  const period = SWEEP_S * 1000;
  const delay = (m.angle / 360) * period - (born % period);
  return (
    <span
      className="fp-radar-ping"
      style={{
        left: `${((VIEW + m.x * S) / (VIEW * 2)) * 100}%`,
        top: `${((VIEW + m.y * S) / (VIEW * 2)) * 100}%`,
        animationDuration: `${SWEEP_S}s`,
        animationDelay: `${Math.round(delay)}ms`,
        color: QUALITY[m.ap.ap.signal.quality].color,
      }}
    />
  );
}

/** "This PC" at the centre: a small laptop. */
function CentreGlyph() {
  return (
    <g aria-hidden className="fp-radar-centre">
      <circle r={7.5} className="fp-radar-centre-disc" />
      <rect x={-3.6} y={-3} width={7.2} height={4.6} rx={0.7} />
      <path d="M-5 2.6h10l-.9 1.3h-8.2z" />
      <text y={12.5} textAnchor="middle" className="fp-radar-centre-label">
        This PC
      </text>
    </g>
  );
}
