import { RefreshCw, WifiOff, type LucideIcon } from "lucide-react";
import type { ReactNode } from "react";
import type { WifiLink, WifiLinkState } from "../../lib/bindings";
import { bitRate, linkSpeed } from "../../lib/format";
import { valueOf } from "../../lib/availability";
import { cx } from "../../lib/cx";
import { Skeleton } from "../../components/ui/Skeleton";
import { Tooltip } from "../../components/ui/Tooltip";
import { useLive, useLiveSubscription } from "../overview/liveStore";
import { QualityTag, SignalBars, useNow } from "./SignalParts";
import { useWifi } from "./wifiStore";
import { QUALITY, ago, dbmText, displayName, linkChips, problemText } from "./wifiView";

/** This PC's own connection: name, signal, radio link rate and live traffic. Never a password or a disconnect button. */
export function WifiHero() {
  const link = useWifi((s) => s.link);
  const mode = useWifi((s) => s.mode);
  const linking = useWifi((s) => s.linking);
  const refresh = useWifi((s) => s.refreshLink);
  const now = useNow();

  const updated = link.status === "idle" ? null : link.atMs;
  return (
    <section aria-labelledby="wifi-hero-title" className="fp-card fp-hero px-6 py-6 md:px-7">
      <div aria-hidden className="fp-hero-mesh" />
      <div className="relative flex flex-col gap-5">
        <div className="flex flex-wrap items-start justify-between gap-3">
          <Body state={link.status === "ready" ? link.state : null} loading={link.status === "idle" && mode === "desktop"} preview={mode === "preview"} error={link.status === "error" ? link.message : null} />
          {mode !== "preview" && (
            <div className="flex items-center gap-2 text-xs text-text-faint">
              <span aria-live="polite" className="tabular-nums">
                {updated === null ? "Reading…" : `Updated ${ago(updated, now)}`}
              </span>
              <Tooltip content="Refresh the connection details">
                <button
                  type="button"
                  aria-label="Refresh the connection details"
                  onClick={() => void refresh()}
                  disabled={linking || mode !== "desktop"}
                  className="fp-btn fp-glass-btn inline-flex size-7 items-center justify-center rounded-full text-text-muted hover:text-text disabled:opacity-50"
                >
                  <RefreshCw aria-hidden className={cx("size-3.5", linking && "animate-spin")} />
                </button>
              </Tooltip>
            </div>
          )}
        </div>
        {link.status === "ready" && link.state.kind === "connected" && <Stats link={link.state.link} />}
      </div>
    </section>
  );
}

function Body({ state, loading, preview, error }: { state: WifiLinkState | null; loading: boolean; preview: boolean; error: string | null }) {
  if (preview) return <Headline icon={WifiOff} title="Wi-Fi" note="Your connection's details are read by the desktop app." />;
  if (error) return <Headline icon={WifiOff} title="Connection unknown" note={error} />;
  if (loading || !state) {
    return (
      <div className="flex items-center gap-4">
        <Skeleton className="size-14 rounded-2xl" />
        <div className="flex flex-col gap-2">
          <Skeleton className="h-3 w-24" />
          <Skeleton className="h-7 w-48" />
        </div>
      </div>
    );
  }
  if (state.kind === "disconnected") return <Headline icon={WifiOff} title="Not connected to Wi-Fi" note="Nearby networks are still listed below." />;
  if (state.kind === "problem") {
    const p = problemText(state.problem);
    if (state.problem.kind === "locationRequired") {
      return <Headline icon={WifiOff} title="Connection details need Location access" note="Windows shows the network's name and signal to apps only when Location access is on." />;
    }
    return <Headline icon={WifiOff} title={p.title} note={p.message} />;
  }
  const l = state.link;
  const name = displayName(l.ssid, l.hidden, false);
  const signal = l.signal ?? null;
  return (
    <div className="flex min-w-0 items-center gap-4">
      <span
        aria-hidden
        className="flex size-14 shrink-0 items-center justify-center rounded-2xl border border-border bg-surface-2"
        style={signal ? { boxShadow: `inset 0 1px 0 var(--highlight), 0 0 24px -8px ${QUALITY[signal.quality].color}` } : undefined}
      >
        {signal ? <SignalBars percent={signal.percent ?? 0} quality={signal.quality} className="h-6 w-8" /> : <WifiOff className="size-6 text-text-faint" />}
      </span>
      <div className="flex min-w-0 flex-col gap-1.5">
        <p className="text-xs text-text-muted">Connected to</p>
        <h2 id="wifi-hero-title" className={cx("truncate font-display text-3xl font-semibold tracking-tight text-text", name.hidden && "italic text-text-muted")}>
          {name.text}
        </h2>
        <ul aria-label="Connection facts" className="flex flex-wrap gap-1.5">
          {signal && (
            <li className="fp-chip">
              <QualityTag quality={signal.quality} />
            </li>
          )}
          {linkChips(l).map((c) => (
            <li key={c} className="fp-chip">
              {c}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}

function Headline({ icon: Icon, title, note }: { icon: LucideIcon; title: string; note: string }) {
  return (
    <div className="flex min-w-0 items-center gap-4">
      <span aria-hidden className="flex size-14 shrink-0 items-center justify-center rounded-2xl border border-border bg-surface-2">
        <Icon className="size-6 text-text-faint" />
      </span>
      <div className="flex min-w-0 flex-col gap-1">
        <h2 id="wifi-hero-title" className="font-display text-2xl font-semibold tracking-tight text-text">
          {title}
        </h2>
        <p className="max-w-xl text-sm text-text-muted">{note}</p>
      </div>
    </div>
  );
}

function Stats({ link }: { link: WifiLink }) {
  useLiveSubscription();
  const latest = useLive((s) => s.latest);
  const net = latest ? valueOf(latest.network) : null;
  const signal = link.signal ?? null;
  const rate = (v: number | null | undefined) => (v == null ? "—" : linkSpeed(v));
  return (
    <dl className="grid gap-3 sm:grid-cols-3">
      <Stat
        label="Signal"
        value={signal ? `${Math.round(signal.percent ?? 0)}%` : "—"}
        detail={
          signal
            ? `${dbmText(signal.dbm)}${signal.reported ? " · percentage reported by the system" : ""}`
            : "The system didn't report the signal"
        }
      />
      <Stat
        label="Link rate"
        value={
          <>
            <span aria-label="receive">↓</span> {rate(link.rxMbps)} <span aria-label="send">↑</span> {rate(link.txMbps)}
          </>
        }
        detail="Radio link speed, not internet speed"
      />
      <Stat
        label="Live throughput"
        value={
          net && net.rxBytesPerS !== null && net.txBytesPerS !== null ? (
            <>
              <span aria-label="receive">↓</span> {bitRate(net.rxBytesPerS)} <span aria-label="send">↑</span> {bitRate(net.txBytesPerS)}
            </>
          ) : (
            "—"
          )
        }
        detail="Everything this PC is sending and receiving now"
      />
    </dl>
  );
}

function Stat({ label, value, detail }: { label: string; value: ReactNode; detail: string }) {
  return (
    <div className="fp-glass-btn flex flex-col gap-1 rounded-md px-3.5 py-3">
      <dt className="text-xs text-text-muted">{label}</dt>
      <dd className="font-display text-lg font-semibold text-text tabular-nums">{value}</dd>
      <dd className="text-[11px] text-text-faint">{detail}</dd>
    </div>
  );
}
