import { useMemo, type CSSProperties } from "react";
import { CheckCircle2, Info, Lightbulb } from "lucide-react";
import { Tooltip } from "../../components/ui/Tooltip";
import type { ChannelAdvice, WifiBand, WifiView } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { BUSY_FROM, CONGESTION, CROWDED_FROM, adviceText } from "./channelView";
import { SpectrumChart, type Hill } from "./SpectrumChart";
import { useWifi } from "./wifiStore";
import { BAND_LABEL, QUALITY, problemText } from "./wifiView";

const SCORE_NOTE =
  `Each channel's score adds up the networks on it or overlapping it, weighted by signal: a network at −55 dBm or stronger counts 1, ` +
  `fading to nothing at −90 dBm. On 2.4 GHz, channels up to 4 apart overlap. On 5 and 6 GHz a wider network counts fully on its main ` +
  `channel and half on the others it covers. Under ${BUSY_FROM} is Clear, from ${CROWDED_FROM} Crowded. Your own router isn't counted.`;

/**
 * Channels (§6): every network this PC hears, laid out on the spectrum by band, how busy each channel
 * is, and whether your router would do better on another one. From the last scan: nothing extra is
 * read for this tab. Advice only: FixPoint never changes router settings.
 */
export function ChannelsTab() {
  const view = useWifi((s) => s.view);
  const scanning = useWifi((s) => s.scanning);
  const link = useWifi((s) => s.link);

  if (!view || (view.scans === 0 && view.networks.length === 0)) {
    return <p className="fp-signal-empty">{scanning ? "Listening for networks…" : "Channels appear after the first scan of nearby networks."}</p>;
  }
  if (view.problem) {
    return <p className="fp-signal-empty">{`Channels need the list of nearby networks. ${problemText(view.problem).title}.`}</p>;
  }
  const connected = link.status === "ready" && link.state.kind === "connected" ? link.state.link : null;
  const notConnected = link.status === "ready" && link.state.kind !== "connected";
  return <Survey view={view} ssid={connected?.ssid ?? null} notConnected={notConnected} />;
}

function Survey({ view, ssid, notConnected }: { view: WifiView; ssid: string | null; notConnected: boolean }) {
  const survey = view.channels;
  const panels = useMemo(() => {
    const byKey = new Map(view.networks.flatMap((n) => n.aps.map((t) => [t.key, { t, network: n }] as const)));
    return survey.bands.map((b) => ({
      band: b.band,
      loads: b.channels,
      hills: survey.placed.flatMap((p): Hill[] => {
        const found = p.band === b.band ? byKey.get(p.key) : undefined;
        return found ? [{ ...p, ...found }] : [];
      }),
    }));
  }, [view.networks, survey]);
  const heard = panels.filter((p) => p.hills.length > 0);
  const quiet = panels.filter((p) => p.hills.length === 0).map((p) => p.band);

  return (
    <div className="flex flex-col gap-5">
      <Advice advice={survey.own ?? null} ssid={ssid} notConnected={notConnected} anyHeard={heard.length > 0} />
      {heard.length > 0 ? (
        <>
          <Legend />
          {heard.map((p) => (
            <SpectrumChart key={p.band} band={p.band} loads={p.loads} hills={p.hills} namesHidden={view.namesHidden} />
          ))}
        </>
      ) : (
        <p className="fp-signal-empty">No networks with a known channel were heard in the last scan.</p>
      )}
      {quiet.length > 0 && heard.length > 0 && <p className="text-xs text-text-muted">{quietText(quiet)}</p>}
      <p className="text-[11px] text-text-faint">
        Only networks this PC can hear are counted, from the last scan. Your router may hear others, or fewer, so its own channel scan can
        disagree. FixPoint never changes router settings.
      </p>
    </div>
  );
}

const quietText = (bands: readonly WifiBand[]) => `Nothing heard on ${bands.map((b) => BAND_LABEL[b]).join(" or ")}.`;

function Advice({ advice, ssid, notConnected, anyHeard }: { advice: ChannelAdvice | null; ssid: string | null; notConnected: boolean; anyHeard: boolean }) {
  if (!advice) {
    if (!anyHeard) return null;
    return (
      <p className="text-sm text-text-muted">
        {notConnected ? "Connect to Wi-Fi to get advice about your router's channel." : "Your access point wasn't in the last scan, so there's no advice about its channel yet."}
      </p>
    );
  }
  const text = adviceText(advice, ssid);
  const Icon = text.act ? Lightbulb : CheckCircle2;
  return (
    <section aria-labelledby="fp-channel-advice" className={cx("fp-channel-advice", text.act && "fp-channel-advice-act")}>
      <Icon aria-hidden className="mt-0.5 size-4 shrink-0" />
      <div className="flex min-w-0 flex-col gap-1">
        <h3 id="fp-channel-advice" className="text-sm font-semibold text-text">
          {text.title}
          <span className="fp-congestion-tag" style={{ "--tag": CONGESTION[advice.congestion].color } as CSSProperties}>
            {CONGESTION[advice.congestion].label}
          </span>
        </h3>
        {text.lines.map((l) => (
          <p key={l} className="text-sm text-text-muted">
            {l}
          </p>
        ))}
      </div>
    </section>
  );
}

/** What the shapes and colours mean, in words. */
function Legend() {
  return (
    <div className="flex flex-wrap items-center gap-x-5 gap-y-1.5 text-[11px] text-text-muted">
      <span className="flex items-center gap-1.5">
        Hills: taller is stronger, coloured by quality ·
        {(["excellent", "good", "fair", "weak"] as const).map((q) => (
          <span key={q} className="flex items-center gap-1">
            <span aria-hidden className="size-2 rounded-full" style={{ background: QUALITY[q].color }} />
            {QUALITY[q].label}
          </span>
        ))}
      </span>
      <span className="flex items-center gap-1.5">
        Strip: how busy each channel is ·
        {(["clear", "busy", "crowded"] as const).map((c) => (
          <span key={c} className="flex items-center gap-1">
            <span aria-hidden className="h-2 w-3 rounded-sm" style={{ background: CONGESTION[c].color }} />
            {CONGESTION[c].label}
          </span>
        ))}
        <Tooltip content={SCORE_NOTE}>
          <button type="button" aria-label="How busy is worked out" className="fp-icon-tip">
            <Info aria-hidden className="size-3.5" />
          </button>
        </Tooltip>
      </span>
      <span className="flex items-center gap-1.5">
        <span aria-hidden className="h-2.5 w-4 rounded-t-md border-2 border-b-0 border-[var(--radar)]" />
        Your network
      </span>
    </div>
  );
}
