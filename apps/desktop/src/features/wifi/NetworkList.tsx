import type { ReactNode } from "react";
import { ChevronDown, ChevronRight, Eye, EyeOff, Lock, LockOpen } from "lucide-react";
import type { TrackedAp, WifiBand, WifiNetwork } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { QualityTag, SignalBars, TrendMark } from "./SignalParts";
import { NoNetworksState } from "./WifiStates";
import { useFlip } from "./useFlip";
import { useWifi } from "./wifiStore";
import { BAND_LABEL, FILTERS, SECURITY_LABEL, STANDARD_LABEL, channelText, clock, displayName, isSecured, maskBssid, signalText } from "./wifiView";

/** The filters and the address toggle, shared by the radar and the list. */
export function WifiToolbar({ hasBssids }: { hasBssids: boolean }) {
  const filters = useWifi((s) => s.filters);
  const toggleFilter = useWifi((s) => s.toggleFilter);
  const reveal = useWifi((s) => s.reveal);
  const setReveal = useWifi((s) => s.setReveal);
  return (
    <div className="flex flex-wrap items-center justify-between gap-2">
      <div role="group" aria-label="Filter networks" className="flex flex-wrap gap-1.5">
        {FILTERS.map((f) => (
          <button
            key={f.value}
            type="button"
            aria-pressed={filters.includes(f.value)}
            onClick={() => toggleFilter(f.value)}
            className={cx(
              "fp-btn h-7 rounded-full border px-3 text-xs",
              filters.includes(f.value) ? "border-[var(--accent-glow)] bg-accent-soft font-medium text-text" : "border-border text-text-muted hover:text-text",
            )}
          >
            {f.label}
          </button>
        ))}
      </div>
      {hasBssids && <RevealToggle reveal={reveal} onChange={setReveal} />}
    </div>
  );
}

export function RevealToggle({ reveal, onChange }: { reveal: boolean; onChange: (on: boolean) => void }) {
  return (
    <button
      type="button"
      aria-pressed={reveal}
      onClick={() => onChange(!reveal)}
      className="fp-btn inline-flex h-7 items-center gap-1.5 rounded-sm px-2 text-xs text-text-muted hover:text-text"
    >
      {reveal ? <EyeOff aria-hidden className="size-3.5" /> : <Eye aria-hidden className="size-3.5" />}
      {reveal ? "Mask addresses" : "Show full addresses"}
    </button>
  );
}

/** Nearby networks, strongest first. Access points that share a name are grouped and expand. */
export function NetworkList({ networks, filtered, namesHidden }: { networks: readonly WifiNetwork[]; filtered: boolean; namesHidden: boolean }) {
  const reveal = useWifi((s) => s.reveal);
  const setHovered = useWifi((s) => s.setHovered);
  const list = useFlip<HTMLUListElement>(networks.map((n) => n.key).join("\n"));

  return (
    <section aria-labelledby="wifi-list-title" className="flex min-h-0 flex-1 flex-col gap-2">
      <h2 id="wifi-list-title" className="px-1 text-base font-semibold tracking-tight text-text">
        Nearby networks <span className="text-sm font-normal text-text-muted tabular-nums">{networks.length}</span>
      </h2>
      {networks.length === 0 ? (
        <NoNetworksState filtered={filtered} />
      ) : (
        <ul ref={list} aria-label="Networks" className="relative -mx-1 flex min-h-0 flex-1 flex-col gap-1 overflow-y-auto px-1" onPointerLeave={() => setHovered(null)}>
          {networks.map((n) => (
            <NetworkRow key={n.key} network={n} namesHidden={namesHidden} reveal={reveal} />
          ))}
        </ul>
      )}
    </section>
  );
}

function NetworkRow({ network, namesHidden, reveal }: { network: WifiNetwork; namesHidden: boolean; reveal: boolean }) {
  const expanded = useWifi((s) => s.expanded.includes(network.key));
  const hot = useWifi((s) => s.hovered != null && (s.hovered === network.key || network.aps.some((a) => a.key === s.hovered)));
  const toggle = useWifi((s) => s.toggleExpanded);
  const setHovered = useWifi((s) => s.setHovered);
  const best = network.aps[0];
  if (!best) return null;
  const name = displayName(network.ssid, network.hidden, namesHidden);
  const allGone = network.aps.every((a) => a.gone);
  const connected = network.aps.some((a) => a.ap.connected);
  const isNew = network.aps.some((a) => a.isNew);
  const bands = [...new Set(network.aps.map((a) => a.ap.band).filter((b): b is WifiBand => b != null))].map((b) => BAND_LABEL[b]);
  const secured = isSecured(best.ap.security);
  const panel = `wifi-aps-${network.key}`;

  return (
    <li
      data-flip={network.key}
      onPointerEnter={() => setHovered(network.key)}
      className={cx(
        "rounded-md border border-transparent transition-colors",
        expanded && "border-border bg-surface-2/40",
        hot && !expanded && "bg-surface-2/60",
        hot && "border-[var(--accent-glow)]",
        allGone && "opacity-60",
      )}
    >
      <button
        type="button"
        aria-expanded={expanded}
        aria-controls={panel}
        onClick={() => toggle(network.key)}
        className="fp-btn flex w-full items-center gap-3 rounded-md px-3 py-2.5 text-left"
      >
        <SignalBars percent={best.ap.signal.percent ?? 0} quality={best.ap.signal.quality} className="h-4 w-5" />
        <span className="flex min-w-0 flex-1 flex-col">
          <span className="flex min-w-0 items-center gap-2">
            <span className={cx("truncate text-sm font-medium text-text", name.hidden && "italic text-text-muted")}>{name.text}</span>
            {connected && <Tag tone="accent">Connected</Tag>}
            {isNew && !allGone && <Tag tone="accent">New</Tag>}
            {allGone && <Tag>Not seen since {clock(Math.max(...network.aps.map((a) => a.lastSeenMs ?? 0)))}</Tag>}
          </span>
          <span className="flex flex-wrap items-center gap-x-2 text-xs text-text-muted">
            <span className="inline-flex items-center gap-1">
              {secured ? <Lock aria-hidden className="size-3" /> : <LockOpen aria-hidden className="size-3" />}
              {SECURITY_LABEL[best.ap.security]}
            </span>
            {bands.length > 0 && <span>{bands.join(" + ")}</span>}
            {network.aps.length > 1 && <span>{network.aps.length} access points</span>}
          </span>
        </span>
        <span className="flex shrink-0 flex-col items-end gap-0.5">
          <QualityTag quality={best.ap.signal.quality} />
          <span className="text-[11px] text-text-muted tabular-nums">{signalText(best)}</span>
        </span>
        <ChevronDown aria-hidden className={cx("size-4 shrink-0 text-text-faint transition-transform", expanded && "rotate-180")} />
      </button>
      {expanded && (
        <ul id={panel} aria-label={`Access points for ${name.text}`} className="flex flex-col gap-1 px-3 pb-3">
          {network.aps.map((a) => (
            <ApRow key={a.key} ap={a} name={name.text} reveal={reveal} />
          ))}
        </ul>
      )}
    </li>
  );
}

function ApRow({ ap: t, name, reveal }: { ap: TrackedAp; name: string; reveal: boolean }) {
  const select = useWifi((s) => s.select);
  const setHovered = useWifi((s) => s.setHovered);
  const hot = useWifi((s) => s.hovered === t.key);
  const a = t.ap;
  return (
    <li onPointerEnter={() => setHovered(t.key)}>
      <button
        type="button"
        data-ap-key={t.key}
        aria-label={`Details for ${a.bssid ? (reveal ? a.bssid : maskBssid(a.bssid)) : "access point"} on ${name}: ${channelText(a)}, ${signalText(t)}${t.gone ? ", not seen recently" : ""}`}
        onClick={() => select(t.key)}
        className={cx(
          "fp-btn grid w-full grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-0.5 rounded-sm bg-surface-1 px-3 py-2 text-left sm:grid-cols-[10rem_minmax(0,1fr)_auto]",
          hot && "ring-1 ring-[var(--accent-glow)]",
          t.gone && "opacity-60",
        )}
      >
        <span className="font-mono text-xs text-text tabular-nums">
          {a.bssid ? reveal ? a.bssid : maskBssid(a.bssid) : <span className="font-sans text-text-faint">Address not given</span>}
        </span>
        <span className="order-3 col-span-2 text-xs text-text-muted sm:order-none sm:col-span-1">
          {channelText(a)}
          {a.standard ? ` · ${STANDARD_LABEL[a.standard]}` : ""}
          {t.gone ? ` · not seen since ${clock(t.lastSeenMs ?? 0)}` : ""}
        </span>
        <span className="flex items-center gap-2 justify-self-end">
          <TrendMark trend={t.trend} />
          <span className="text-xs text-text tabular-nums">{signalText(t)}</span>
          <ChevronRight aria-hidden className="size-3.5 text-text-faint" />
        </span>
      </button>
    </li>
  );
}

export function Tag({ children, tone }: { children: ReactNode; tone?: "accent" }) {
  return (
    <span
      className={cx(
        "inline-flex h-5 shrink-0 items-center rounded-full border px-1.5 text-[11px] font-medium whitespace-nowrap",
        tone === "accent" ? "border-[var(--accent-glow)] bg-accent-soft text-text" : "border-border text-text-muted",
      )}
    >
      {children}
    </span>
  );
}
