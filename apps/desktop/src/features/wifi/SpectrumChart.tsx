import { useMemo, useRef, useState, type CSSProperties, type KeyboardEvent } from "react";
import type { ApChannel, ChannelLoad, TrackedAp, WifiBand, WifiNetwork } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { CONGESTION, bandAxis, busiest, gapsOf, hillPath, loadText, stripSummary, ticksFor, xAt } from "./channelView";
import { useWifi } from "./wifiStore";
import { BAND_LABEL, QUALITY, apSummary, channelText, displayName, level, signalText } from "./wifiView";

const W = 600;
const H = 150;
/** The signal range drawn: strong at the top. */
const TOP_DBM = -30;
const BOTTOM_DBM = -95;
const TICKS_DBM = [-40, -50, -60, -70, -80, -90];

const yOf = (dbm: number) => ((TOP_DBM - Math.min(TOP_DBM, Math.max(BOTTOM_DBM, dbm))) / (TOP_DBM - BOTTOM_DBM)) * H;
const pct = (v: number) => `${(v * 100).toFixed(3)}%`;

export interface Hill extends ApChannel {
  t: TrackedAp;
  network: WifiNetwork;
}

interface SpectrumProps {
  band: WifiBand;
  loads: readonly ChannelLoad[];
  hills: readonly Hill[];
  namesHidden: boolean;
}

/**
 * One band of the spectrum (§6): each access point a translucent hill across the channels it uses,
 * as tall as its signal and coloured by quality; this PC's network outlined in the accent and named.
 * Under it, a strip with how busy each channel is. Pointing at a hill names it; the hills are also
 * one tab stop, with the arrow keys moving between them and Enter opening the details above.
 */
export function SpectrumChart({ band, loads, hills, namesHidden }: SpectrumProps) {
  const hovered = useWifi((s) => s.hovered);
  const selected = useWifi((s) => s.selected);
  const setHovered = useWifi((s) => s.setHovered);
  const select = useWifi((s) => s.select);
  const [tip, setTip] = useState<string | null>(null);
  const [stripAt, setStripAt] = useState<ChannelLoad | null>(null);
  const [focusKey, setFocusKey] = useState<string | null>(null);
  const nodes = useRef(new Map<string, SVGGElement>());

  const axis = useMemo(() => bandAxis(loads, hills.map((h) => h.span)), [loads, hills]);
  const x = (mhz: number) => xAt(axis, mhz) * W;
  // Strongest at the back, so a weaker network in front of it can still be pointed at.
  const drawn = useMemo(() => [...hills].sort((a, b) => level(b.t.ap.signal) - level(a.t.ap.signal)), [hills]);
  // Keyboard order: lowest frequency first, then strongest.
  const order = useMemo(
    () => [...hills].sort((a, b) => a.span.lowMhz - b.span.lowMhz || level(b.t.ap.signal) - level(a.t.ap.signal)).map((h) => h.key),
    [hills],
  );
  const name = (h: Hill) => displayName(h.network.ssid, h.network.hidden, namesHidden);
  const tabKey = [focusKey, selected].find((k) => k != null && order.includes(k)) ?? order[0] ?? null;
  const shown = hills.find((h) => h.key === tip) ?? null;
  const mine = hills.filter((h) => h.t.ap.connected);
  const networks = new Set(hills.map((h) => h.network.key)).size;
  const top = busiest(loads);
  const step = band === "ghz24" ? 2.5 : 10;

  const focus = (key: string | null | undefined) => {
    if (!key) return;
    setFocusKey(key);
    nodes.current.get(key)?.focus();
  };
  const open = (key: string) => {
    select(selected === key ? null : key);
    const reduce = window.matchMedia?.("(prefers-reduced-motion: reduce)").matches;
    document.querySelector('[aria-label="Networks and details"]')?.scrollIntoView?.({ block: "nearest", behavior: reduce ? "auto" : "smooth" });
  };
  const onKey = (e: KeyboardEvent, key: string) => {
    const i = order.indexOf(key);
    switch (e.key) {
      case "ArrowRight":
      case "ArrowDown":
        focus(order[(i + 1) % order.length]);
        break;
      case "ArrowLeft":
      case "ArrowUp":
        focus(order[(i - 1 + order.length) % order.length]);
        break;
      case "Home":
        focus(order[0]);
        break;
      case "End":
        focus(order.at(-1));
        break;
      case "Enter":
      case " ":
        open(key);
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

  return (
    <section aria-label={`${BAND_LABEL[band]} channels`} className="fp-spectrum">
      <header className="flex flex-wrap items-baseline justify-between gap-x-4 gap-y-1">
        <h3 className="font-display text-sm font-semibold text-text">
          {BAND_LABEL[band]}
          <span className="ml-2 font-sans text-xs font-normal text-text-muted">{`${networks} network${networks === 1 ? "" : "s"}`}</span>
        </h3>
        {top && (
          <p className="text-xs text-text-muted">
            Busiest: channel {top.channel} <span className="font-medium text-text">({CONGESTION[top.congestion].label})</span>
          </p>
        )}
      </header>

      <div className="relative mt-2 h-40 w-full">
        <svg viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" focusable="false" aria-hidden className="absolute inset-0 size-full">
          {TICKS_DBM.map((d) => (
            <line key={d} x1={0} x2={W} y1={yOf(d)} y2={yOf(d)} stroke="var(--border)" strokeDasharray="3 5" vectorEffect="non-scaling-stroke" />
          ))}
          <line x1={0} x2={W} y1={H} y2={H} stroke="var(--border-strong)" vectorEffect="non-scaling-stroke" />
        </svg>
        <svg
          viewBox={`0 0 ${W} ${H}`}
          preserveAspectRatio="none"
          role="group"
          aria-label={`${BAND_LABEL[band]} spectrum: ${hills.length} access point${hills.length === 1 ? "" : "s"}. Wider means more channels used, taller means a stronger signal. Use the arrow keys to move between them.`}
          className="absolute inset-0 size-full overflow-visible"
          onPointerLeave={() => {
            setTip(null);
            setHovered(null);
          }}
        >
          {drawn.map((h, i) => {
            const color = QUALITY[h.t.ap.signal.quality].color;
            const hot = h.key === tip || h.key === hovered || h.network.key === hovered || h.key === selected;
            return (
              <g
                key={h.key}
                ref={(el) => {
                  if (el) nodes.current.set(h.key, el);
                  else nodes.current.delete(h.key);
                }}
                role="button"
                tabIndex={h.key === tabKey ? 0 : -1}
                aria-label={`${apSummary(h.t, name(h).text)}${h.ownRouter && !h.t.ap.connected ? ", your router" : ""}`}
                aria-pressed={h.key === selected}
                className={cx("fp-hill", hot && "fp-hill-hot")}
                style={{ "--i": i } as CSSProperties}
                onPointerEnter={() => {
                  setTip(h.key);
                  setHovered(h.key);
                }}
                onFocus={() => {
                  setFocusKey(h.key);
                  setTip(h.key);
                }}
                onBlur={() => setTip((k) => (k === h.key ? null : k))}
                onClick={() => {
                  setFocusKey(h.key);
                  open(h.key);
                }}
                onKeyDown={(e) => onKey(e, h.key)}
              >
                <path
                  d={hillPath(x(h.span.lowMhz), x(h.span.highMhz), yOf(level(h.t.ap.signal)), H)}
                  className="fp-hill-shape"
                  style={{ fill: color, stroke: color }}
                  vectorEffect="non-scaling-stroke"
                />
              </g>
            );
          })}
          {/* This PC's router, outlined on top of everything (not a target itself). */}
          {hills
            .filter((h) => h.ownRouter)
            .map((h) => (
              <path
                key={`own${h.key}`}
                aria-hidden
                d={hillPath(x(h.span.lowMhz), x(h.span.highMhz), yOf(level(h.t.ap.signal)), H)}
                className="fp-hill-own"
                vectorEffect="non-scaling-stroke"
              />
            ))}
        </svg>
        <div aria-hidden className="pointer-events-none absolute inset-0 text-[10px] text-text-faint tabular-nums">
          {TICKS_DBM.map((d) => (
            <span key={d} className="absolute left-1 -translate-y-1/2 bg-surface-1/70 px-0.5" style={{ top: pct(yOf(d) / H) }}>
              {`${d}`.replace("-", "−")}
            </span>
          ))}
          {gapsOf(axis).map((g) => (
            <span key={g} className="fp-spectrum-gap" style={{ left: pct(g) }} />
          ))}
          {mine.map((h) => (
            <span
              key={h.key}
              className="fp-spectrum-own"
              style={{ left: pct(xAt(axis, (h.span.lowMhz + h.span.highMhz) / 2)), top: pct(yOf(level(h.t.ap.signal)) / H) }}
            >
              <span className={cx("truncate", h.network.hidden && "italic")}>{name(h).text}</span>
              <span className="text-[var(--radar)]">You</span>
            </span>
          ))}
        </div>
        {shown && (
          <div
            aria-hidden
            className="fp-live-tip"
            style={{
              left: pct(xAt(axis, (shown.span.lowMhz + shown.span.highMhz) / 2)),
              transform: `translateX(${xAt(axis, shown.span.lowMhz) > 0.6 ? "calc(-100% - 10px)" : "10px"})`,
            }}
          >
            <span className={cx("font-medium text-text", shown.network.hidden && "italic")}>{name(shown).text}</span>
            <span className="flex items-center gap-1.5 text-text-muted">
              <span className="size-2 rounded-full" style={{ background: QUALITY[shown.t.ap.signal.quality].color }} />
              <span className="font-medium text-text">{signalText(shown.t)}</span>
              {QUALITY[shown.t.ap.signal.quality].label}
            </span>
            <span className="text-text-muted">{channelText(shown.t.ap)}</span>
          </div>
        )}
      </div>

      <div
        aria-hidden
        className="fp-spectrum-strip"
        onPointerMove={(e) => {
          const r = e.currentTarget.getBoundingClientRect();
          if (r.width <= 0) return;
          const at = (e.clientX - r.left) / r.width;
          let best: ChannelLoad | null = null;
          for (const l of loads) if (!best || Math.abs(xAt(axis, l.centerMhz) - at) < Math.abs(xAt(axis, best.centerMhz) - at)) best = l;
          setStripAt(best);
        }}
        onPointerLeave={() => setStripAt(null)}
      >
        {loads.map((l, i) => {
          // The end cells reach the axis ends (2.4 GHz channels are 5 MHz apart but 20 wide).
          const lo = i === 0 ? 0 : xAt(axis, l.centerMhz - step);
          const hi = i === loads.length - 1 ? 1 : xAt(axis, l.centerMhz + step);
          const strength = Math.min(1, (l.score ?? 0) / 3);
          return (
            <span
              key={l.channel}
              className={cx("fp-spectrum-cell", stripAt === l && "fp-spectrum-cell-hot")}
              style={{
                left: pct(lo),
                width: pct(hi - lo),
                background: `color-mix(in oklch, ${CONGESTION[l.congestion].color} ${Math.round(28 + strength * 60)}%, transparent)`,
              }}
            />
          );
        })}
        {stripAt && (
          <span className="fp-live-tip bottom-[calc(100%+6px)] top-auto" style={{ left: pct(xAt(axis, stripAt.centerMhz)), transform: "translateX(-50%)" }}>
            <span className="whitespace-nowrap font-medium text-text">{loadText(stripAt)}</span>
          </span>
        )}
      </div>
      <div aria-hidden className="relative mt-1 h-3.5 text-[10px] text-text-faint tabular-nums">
        {ticksFor(band, loads).map((l) => (
          <span key={l.channel} className="absolute -translate-x-1/2" style={{ left: pct(xAt(axis, l.centerMhz)) }}>
            {l.channel}
          </span>
        ))}
      </div>
      <p className="mt-1.5 text-[11px] text-text-muted">{stripSummary(loads)}</p>
    </section>
  );
}
