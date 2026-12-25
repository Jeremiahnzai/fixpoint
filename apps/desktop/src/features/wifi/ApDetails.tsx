import { useEffect, useRef, type ReactNode } from "react";
import { ArrowLeft, Lock, LockOpen } from "lucide-react";
import type { TrackedAp, WifiNetwork } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { Sparkline } from "../../components/ui/Sparkline";
import { RevealToggle, Tag } from "./NetworkList";
import { QualityTag, TrendMark } from "./SignalParts";
import { useWifi } from "./wifiStore";
import {
  BAND_LABEL,
  QUALITY,
  SECURITY_LABEL,
  STANDARD_LABEL,
  clock,
  dbmText,
  displayName,
  findAp,
  isSecured,
  maskBssid,
  signalText,
} from "./wifiView";

/** Everything known about one access point, with the way back to the list. */
export function ApDetails({ apKey, networks, namesHidden }: { apKey: string; networks: readonly WifiNetwork[]; namesHidden: boolean }) {
  const select = useWifi((s) => s.select);
  const reveal = useWifi((s) => s.reveal);
  const setReveal = useWifi((s) => s.setReveal);
  const back = useRef<HTMLButtonElement>(null);
  const found = findAp(networks, apKey);

  // Opened from the list, the row that was clicked is gone: focus moves to the way back.
  useEffect(() => {
    if (document.activeElement === document.body || document.activeElement == null) back.current?.focus();
  }, [apKey]);

  const close = () => {
    select(null);
    // Back in the list, focus returns to the access point's row when it's there.
    requestAnimationFrame(() => {
      const row = Array.from(document.querySelectorAll<HTMLElement>("[data-ap-key]")).find((el) => el.dataset.apKey === apKey);
      row?.focus();
    });
  };

  const header = (
    <button
      ref={back}
      type="button"
      onClick={close}
      className="fp-btn inline-flex h-7 items-center gap-1.5 self-start rounded-sm px-2 text-xs text-text-muted hover:text-text"
    >
      <ArrowLeft aria-hidden className="size-3.5" />
      All networks
    </button>
  );

  if (!found) {
    return (
      <section aria-label="Access point details" className="flex flex-col gap-3" onKeyDown={(e) => e.key === "Escape" && close()}>
        {header}
        <p className="px-1 text-sm text-text-muted">This access point isn't in the latest scan any more.</p>
      </section>
    );
  }

  const { network, ap: t } = found;
  const a = t.ap;
  const name = displayName(network.ssid, network.hidden, namesHidden);
  const q = QUALITY[a.signal.quality];
  const history = t.history.filter((v): v is number => v != null);
  const siblings = network.aps.filter((x) => x.key !== t.key);

  return (
    <section
      aria-label={`Access point details: ${name.text}`}
      className="flex min-h-0 flex-1 flex-col gap-4 overflow-y-auto"
      onKeyDown={(e) => {
        if (e.key !== "Escape") return;
        e.stopPropagation();
        close();
      }}
    >
      {header}
      <div className="flex flex-col gap-1 px-1">
        <div className="flex min-w-0 flex-wrap items-center gap-2">
          <h2 className={cx("truncate text-lg font-semibold tracking-tight text-text", name.hidden && "italic text-text-muted")}>
            {name.text}
          </h2>
          {a.connected && <Tag tone="accent">Connected</Tag>}
          {t.isNew && !t.gone && <Tag tone="accent">New</Tag>}
          {t.gone && <Tag>Not seen since {clock(t.lastSeenMs ?? 0)}</Tag>}
        </div>
        <div className="flex items-baseline gap-3">
          <span className="font-display text-3xl font-semibold text-text tabular-nums" style={{ textShadow: `0 0 24px ${q.color}` }}>
            {a.signal.dbm != null ? dbmText(a.signal.dbm) : signalText(t)}
          </span>
          <QualityTag quality={a.signal.quality} />
          <TrendMark trend={t.trend} />
        </div>
        <p className="text-xs text-text-muted">
          {a.signal.percent != null && <span className="tabular-nums">{Math.round(a.signal.percent)}% · </span>}
          {q.range}
          {!a.signal.reported && " · estimated from the percentage"}
        </p>
      </div>

      <div className="flex flex-col gap-1 px-1" style={{ color: q.color }}>
        <span className="text-[11px] text-text-muted">Signal over the last {history.length} scan{history.length === 1 ? "" : "s"}</span>
        <Sparkline values={history} capacity={20} min={-95} max={-30} />
      </div>

      <dl className="grid grid-cols-[auto_minmax(0,1fr)] gap-x-4 gap-y-2 px-1 text-sm">
        <Fact term="Address">
          {a.bssid ? (
            <span className="flex flex-wrap items-center gap-x-2">
              <span className="font-mono text-xs tabular-nums">{reveal ? a.bssid : maskBssid(a.bssid)}</span>
              <RevealToggle reveal={reveal} onChange={setReveal} />
            </span>
          ) : (
            <span className="text-text-faint">Not given by the system</span>
          )}
        </Fact>
        <Fact term="Band">{a.band ? BAND_LABEL[a.band] : "—"}</Fact>
        <Fact term="Channel">
          {a.channel ?? "—"}
          {a.frequencyMhz != null && <span className="text-text-muted"> · {a.frequencyMhz} MHz</span>}
        </Fact>
        <Fact term="Channel width">{a.widthMhz != null ? `${a.widthMhz} MHz` : "—"}</Fact>
        <Fact term="Standard">{a.standard ? STANDARD_LABEL[a.standard] : "—"}</Fact>
        <Fact term="Security">
          <span className="inline-flex items-center gap-1.5">
            {isSecured(a.security) ? <Lock aria-hidden className="size-3.5" /> : <LockOpen aria-hidden className="size-3.5" />}
            {SECURITY_LABEL[a.security]}
          </span>
        </Fact>
        <Fact term="First seen">{t.firstSeenMs != null ? clock(t.firstSeenMs) : "—"}</Fact>
        <Fact term="Last seen">{t.lastSeenMs != null ? clock(t.lastSeenMs) : "—"}</Fact>
      </dl>

      {siblings.length > 0 && <Siblings name={name.text} aps={siblings} />}
    </section>
  );
}

function Fact({ term, children }: { term: string; children: ReactNode }) {
  return (
    <>
      <dt className="text-text-muted">{term}</dt>
      <dd className="min-w-0 text-text tabular-nums">{children}</dd>
    </>
  );
}

/** The network's other access points (mesh nodes or the other band), one click away. */
function Siblings({ name, aps }: { name: string; aps: TrackedAp[] }) {
  const select = useWifi((s) => s.select);
  const reveal = useWifi((s) => s.reveal);
  return (
    <div className="flex flex-col gap-1.5 px-1">
      <h3 className="text-xs font-medium text-text-muted">Also part of {name}</h3>
      <ul className="flex flex-col gap-1">
        {aps.map((s) => (
          <li key={s.key}>
            <button
              type="button"
              onClick={() => select(s.key)}
              className={cx("fp-btn flex w-full items-center justify-between gap-3 rounded-sm bg-surface-1 px-3 py-2 text-left text-xs", s.gone && "opacity-60")}
            >
              <span className="font-mono text-text tabular-nums">{s.ap.bssid ? (reveal ? s.ap.bssid : maskBssid(s.ap.bssid)) : "Address not given"}</span>
              <span className="text-text-muted">{s.ap.band ? BAND_LABEL[s.ap.band] : ""}</span>
              <span className="text-text tabular-nums">{signalText(s)}</span>
            </button>
          </li>
        ))}
      </ul>
    </div>
  );
}
