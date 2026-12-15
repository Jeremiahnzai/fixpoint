import { Activity, Lightbulb, Minus, TrendingDown, TrendingUp, type LucideIcon } from "lucide-react";
import { Tooltip } from "../../components/ui/Tooltip";
import { SignalChart } from "./SignalChart";
import { QualityTag, useNow } from "./SignalParts";
import {
  FLUCTUATING_DB,
  SAMPLE_MS,
  STABILITY_LABEL,
  TREND_DB_PER_MIN,
  qualityOf,
  signalEvents,
  signalTip,
  stability,
  stabilityNumbers,
  summary,
  type SignalSample,
  type Stability,
  type StabilityReading,
} from "./signalHistory";
import { QUALITY, dbmText } from "./wifiView";
import { useWifi } from "./wifiStore";

const STABILITY_LOOK: Record<Stability, { icon: LucideIcon; color: string }> = {
  stable: { icon: Minus, color: "var(--sig-excellent)" },
  improving: { icon: TrendingUp, color: "var(--sig-excellent)" },
  fluctuating: { icon: Activity, color: "var(--sig-fair)" },
  deteriorating: { icon: TrendingDown, color: "var(--sig-weak)" },
};

/**
 * Signal (§4): this PC's own connection over the last 5 minutes, read every 2 s while the page is in
 * front. Stability from the last minute, switches and drop-outs on the chart, and a tip only when
 * the readings call for one.
 */
export function SignalTab() {
  const samples = useWifi((s) => s.samples);
  const link = useWifi((s) => s.link);
  const networks = useWifi((s) => s.view?.networks);
  const now = useNow(SAMPLE_MS);
  const last = samples.at(-1);
  const connected = link.status === "ready" && link.state.kind === "connected";

  if (!samples.length) {
    return (
      <p className="fp-signal-empty">
        {link.status === "ready" && !connected ? "Not connected to Wi-Fi. The chart starts when this PC joins a network." : "Collecting readings: one every 2 seconds while this page is open."}
      </p>
    );
  }

  const st = stability(samples, now);
  const sum = summary(samples);
  const events = signalEvents(samples, now);
  const roams = events.filter((e) => e.kind === "roam").length;
  const drops = events.filter((e) => e.kind === "dropout").length;
  const tip = signalTip(samples, now, networks);
  const label = [
    "Signal over the last 5 minutes.",
    sum.now != null ? `Now ${dbmText(sum.now)}, ${QUALITY[qualityOf(sum.now)].label}.` : "Not connected now.",
    sum.lowest != null && sum.highest != null ? `Lowest ${dbmText(sum.lowest)}, highest ${dbmText(sum.highest)}.` : "",
    roams ? `Switched access point ${roams === 1 ? "once" : `${roams} times`}.` : "",
    drops ? `Disconnected ${drops === 1 ? "once" : `${drops} times`}.` : "No drop-outs.",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <div className="flex flex-col gap-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <dl className="flex flex-wrap gap-x-6 gap-y-2">
          <Stat label="Now" dbm={sum.now} quality />
          <Stat label="Average" dbm={sum.average} />
          <Stat label="Lowest" dbm={sum.lowest} />
          <Stat label="Highest" dbm={sum.highest} />
        </dl>
        <StabilityChip reading={st} last={last} />
      </div>
      <SignalChart samples={samples} now={now} label={label} />
      {tip && (
        <p className="fp-signal-tip">
          <Lightbulb aria-hidden className="mt-0.5 size-4 shrink-0" />
          <span>{tip}</span>
        </p>
      )}
      <p className="text-[11px] text-text-faint">
        Read every 2 seconds while this page is open, kept for 5 minutes, in memory only.
        {sum.estimated && " Some values are estimated from the percentage the system reports, which gives no dBm."}
      </p>
    </div>
  );
}

function Stat({ label, dbm, quality }: { label: string; dbm: number | null; quality?: boolean }) {
  return (
    <div className="flex flex-col gap-0.5">
      <dt className="text-[11px] text-text-muted">{label}</dt>
      <dd className="flex items-baseline gap-2 font-display text-base font-semibold text-text tabular-nums">
        {dbm == null ? "—" : dbmText(dbm)}
        {quality && dbm != null && <QualityTag quality={qualityOf(dbm)} className="font-sans" />}
      </dd>
    </div>
  );
}

/** Stable / Fluctuating / Improving / Deteriorating, with the numbers behind it in a tooltip. */
function StabilityChip({ reading, last }: { reading: StabilityReading | null; last: SignalSample | undefined }) {
  if (!reading) {
    const why =
      last?.kind !== "connected"
        ? "Stability: not connected"
        : !last.bssid
          ? "Stability needs the access point's address, which this system doesn't report"
          : "Measuring stability…";
    return <span className="fp-signal-chip text-text-muted">{why}</span>;
  }
  const look = STABILITY_LOOK[reading.stability];
  const Icon = look.icon;
  return (
    <Tooltip
      content={
        <span className="flex flex-col gap-1">
          <span className="font-medium tabular-nums">{stabilityNumbers(reading)}</span>
          <span className="text-text-muted">
            From the last minute ({reading.count} readings). σ is how far readings stray from their trend: {FLUCTUATING_DB} dB or more is Fluctuating. A trend of
            ±{TREND_DB_PER_MIN} dB a minute or more is Improving or Deteriorating.
          </span>
        </span>
      }
    >
      <button type="button" className="fp-signal-chip" aria-label={`Stability: ${STABILITY_LABEL[reading.stability]}. ${stabilityNumbers(reading)}`}>
        <Icon aria-hidden className="size-3.5" style={{ color: look.color }} />
        {STABILITY_LABEL[reading.stability]}
      </button>
    </Tooltip>
  );
}
