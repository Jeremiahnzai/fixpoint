import type { ReactNode } from "react";
import { ChevronDown, Eye, EyeOff, Lock, LockOpen } from "lucide-react";
import type { TrackedAp, WifiBand, WifiNetwork } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { Tooltip } from "../../components/ui/Tooltip";
import { QualityTag, SignalBars, TrendMark } from "./SignalParts";
import { NoNetworksState } from "./WifiStates";
import { useWifi } from "./wifiStore";
import {
  BAND_LABEL,
  FILTERS,
  SECURITY_LABEL,
  STANDARD_LABEL,
  applyFilters,
  channelText,
  clock,
  dbmText,
  displayName,
  isSecured,
  maskBssid,
} from "./wifiView";

/** Nearby networks, strongest first. Access points that share a name are grouped and expand. */
export function NetworkList({ networks, namesHidden }: { networks: readonly WifiNetwork[]; namesHidden: boolean }) {
  const filters = useWifi((s) => s.filters);
  const toggleFilter = useWifi((s) => s.toggleFilter);
  const reveal = useWifi((s) => s.reveal);
  const setReveal = useWifi((s) => s.setReveal);
  const shown = applyFilters(networks, filters);
  const hasBssids = networks.some((n) => n.aps.some((a) => a.ap.bssid));

  return (
    <section aria-labelledby="wifi-list-title" className="fp-card flex flex-col gap-3 p-4">
      <header className="flex flex-wrap items-center justify-between gap-2">
        <h2 id="wifi-list-title" className="text-base font-semibold tracking-tight text-text">
          Nearby networks <span className="text-sm font-normal text-text-muted tabular-nums">{shown.length}</span>
        </h2>
        {hasBssids && (
          <button
            type="button"
            aria-pressed={reveal}
            onClick={() => setReveal(!reveal)}
            className="fp-btn inline-flex h-7 items-center gap-1.5 rounded-sm px-2 text-xs text-text-muted hover:text-text"
          >
            {reveal ? <EyeOff aria-hidden className="size-3.5" /> : <Eye aria-hidden className="size-3.5" />}
            {reveal ? "Mask addresses" : "Show full addresses"}
          </button>
        )}
      </header>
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
      {shown.length === 0 ? (
        <NoNetworksState filtered={networks.length > 0} />
      ) : (
        <ul aria-label="Networks" className="flex flex-col gap-1">
          {shown.map((n) => (
            <NetworkRow key={n.key} network={n} namesHidden={namesHidden} reveal={reveal} />
          ))}
        </ul>
      )}
    </section>
  );
}

function NetworkRow({ network, namesHidden, reveal }: { network: WifiNetwork; namesHidden: boolean; reveal: boolean }) {
  const expanded = useWifi((s) => s.expanded.includes(network.key));
  const toggle = useWifi((s) => s.toggleExpanded);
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
    <li className={cx("rounded-md border border-transparent", expanded && "border-border bg-surface-2/40", allGone && "opacity-60")}>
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
            <ApRow key={a.key} ap={a} reveal={reveal} />
          ))}
        </ul>
      )}
    </li>
  );
}

function ApRow({ ap: t, reveal }: { ap: TrackedAp; reveal: boolean }) {
  const a = t.ap;
  return (
    <li className={cx("grid grid-cols-[minmax(0,1fr)_auto] items-center gap-x-3 gap-y-0.5 rounded-sm bg-surface-1 px-3 py-2 sm:grid-cols-[10rem_minmax(0,1fr)_auto]", t.gone && "opacity-60")}>
      <span className="font-mono text-xs text-text tabular-nums">
        {a.bssid ? (
          reveal ? a.bssid : (
            <Tooltip content="Middle of the address hidden. Use Show full addresses to see it.">
              <span tabIndex={0}>{maskBssid(a.bssid)}</span>
            </Tooltip>
          )
        ) : (
          <span className="font-sans text-text-faint">Address not given</span>
        )}
      </span>
      <span className="order-3 col-span-2 text-xs text-text-muted sm:order-none sm:col-span-1">
        {channelText(a)}
        {a.standard ? ` · ${STANDARD_LABEL[a.standard]}` : ""}
        {t.gone ? ` · not seen since ${clock(t.lastSeenMs ?? 0)}` : ""}
      </span>
      <span className="flex items-center gap-2 justify-self-end">
        <TrendMark trend={t.trend} />
        <span className="text-xs text-text tabular-nums">{signalText(t)}</span>
      </span>
    </li>
  );
}

/** "−52 dBm", or "64%" when the OS gives only a percentage. */
function signalText(t: TrackedAp): string {
  const s = t.ap.signal;
  return s.dbm != null ? dbmText(s.dbm) : `${Math.round(s.percent ?? 0)}%`;
}

function Tag({ children, tone }: { children: ReactNode; tone?: "accent" }) {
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
