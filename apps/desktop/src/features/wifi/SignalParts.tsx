import { useEffect, useState } from "react";
import { ArrowDownRight, ArrowUpRight } from "lucide-react";
import type { SignalQuality, SignalTrend } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { QUALITY, bars } from "./wifiView";

/** Four rising bars, the strongest few lit in the quality colour. Decorative: always paired with text. */
export function SignalBars({ percent, quality, className }: { percent: number; quality: SignalQuality; className?: string }) {
  const lit = bars(percent);
  return (
    <svg viewBox="0 0 20 16" aria-hidden className={cx("shrink-0", className)}>
      {[0, 1, 2, 3].map((i) => (
        <rect
          key={i}
          x={1 + i * 5}
          y={12 - i * 3.5}
          width="3.2"
          height={4 + i * 3.5}
          rx="1"
          fill={i < lit ? QUALITY[quality].color : "var(--border-strong)"}
          fillOpacity={i < lit ? 1 : 0.6}
        />
      ))}
    </svg>
  );
}

/** Dot + "Good". The dot carries the colour; the word carries the meaning. */
export function QualityTag({ quality, className }: { quality: SignalQuality; className?: string }) {
  const q = QUALITY[quality];
  return (
    <span className={cx("inline-flex items-center gap-1.5 text-xs font-medium text-text", className)}>
      <span aria-hidden className="size-2 shrink-0 rounded-full" style={{ background: q.color, boxShadow: `0 0 8px -1px ${q.color}` }} />
      {q.label}
    </span>
  );
}

/** A small arrow for a signal that's clearly getting stronger or weaker; nothing when steady. */
export function TrendMark({ trend }: { trend: SignalTrend }) {
  if (trend === "improving") {
    return (
      <span className="inline-flex items-center gap-0.5 text-[11px] text-text-muted">
        <ArrowUpRight aria-hidden className="size-3" style={{ color: "var(--sig-excellent)" }} />
        Stronger
      </span>
    );
  }
  if (trend === "weakening") {
    return (
      <span className="inline-flex items-center gap-0.5 text-[11px] text-text-muted">
        <ArrowDownRight aria-hidden className="size-3" style={{ color: "var(--sig-weak)" }} />
        Weaker
      </span>
    );
  }
  return null;
}

/** `Date.now()`, refreshed every `everyMs` while mounted (for "3 s ago" and countdowns). */
export function useNow(everyMs = 1000): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const id = window.setInterval(() => setNow(Date.now()), everyMs);
    return () => window.clearInterval(id);
  }, [everyMs]);
  return now;
}
