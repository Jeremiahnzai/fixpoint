import { useEffect, type ReactNode } from "react";
import { Info, Lightbulb, Settings } from "lucide-react";
import { useSettings } from "../../app/stores/settings";
import { hrefFor } from "../../app/router";
import { SwitchField } from "../../components/ui/Switch";
import { Tooltip } from "../../components/ui/Tooltip";
import { valueOf } from "../../lib/availability";
import { bitRate, duration, linkSpeed } from "../../lib/format";
import { useLiveSubscription } from "../overview/liveStore";
import { shownInfo, useDevice } from "../overview/deviceStore";
import { ChartLegend, LiveChart, type ChartSeries } from "./LiveChart";
import { useNow } from "./SignalParts";
import {
  PING_GAP_MS,
  TRAFFIC_GAP_MS,
  TRAFFIC_WINDOW_MS,
  bytesText,
  latencyStats,
  latencyTip,
  lossText,
  msText,
  niceMsTop,
  niceTop,
  shareText,
  utilisation,
  wifiCarriesAll,
  type LatencyStats,
  type PingPoint,
} from "./trafficHistory";
import { useDocumentVisible, usePinging, useTraffic, useTrafficFeed, type PingLine } from "./trafficStore";
import { useWifi } from "./wifiStore";

const DOWN = "var(--series-a)";
const UP = "var(--series-b)";
const ROUTER = "var(--series-a)";
const INTERNET = "var(--series-b)";

const SPEED_TEST_NOTE =
  "Live throughput is what this PC is sending and receiving right now, not the most your internet can do. FixPoint doesn't run speed tests.";

/**
 * Traffic (§5), this PC only: throughput from the system's byte counters and latency from echo
 * requests to the router (and, if the person turns it on, to an internet host they chose). Counters
 * and ping only: nothing is captured or inspected, and there's no speed test.
 */
export function TrafficTab() {
  const mode = useWifi((s) => s.mode);
  const latency = useSettings((s) => s.internetLatency);
  const visible = useDocumentVisible();
  useLiveSubscription();
  useTrafficFeed(mode === "mock");
  usePinging(visible, latency.enabled ? latency.host : null);
  return (
    <div className="flex flex-col gap-6">
      <Throughput />
      <Latency />
    </div>
  );
}

function Throughput() {
  const points = useTraffic((s) => s.points);
  const totals = useTraffic((s) => s.totals);
  const link = useWifi((s) => s.link);
  const device = useDevice((s) => s.device);
  const loadDevice = useDevice((s) => s.load);
  const now = useNow(1000);
  useEffect(() => {
    if (device.status === "idle") void loadDevice();
  }, [device.status, loadDevice]);

  const info = shownInfo(device);
  const carriesAll = wifiCarriesAll(info ? valueOf(info.networkAdapters) : null);
  const recent = points.filter((p) => p.t > now - TRAFFIC_WINDOW_MS);
  const last = recent.at(-1);
  const fresh = last && now - last.t < TRAFFIC_GAP_MS ? last : null;
  const wifi = link.status === "ready" && link.state.kind === "connected" ? link.state.link : null;
  const top = niceTop(Math.max(0, ...recent.map((p) => Math.max(p.rx, p.tx))));
  const series: ChartSeries[] = [
    { id: "rx", label: "Download", color: DOWN, area: true, gapMs: TRAFFIC_GAP_MS, points: recent.map((p) => ({ t: p.t, v: p.rx })) },
    { id: "tx", label: "Upload", color: UP, area: true, gapMs: TRAFFIC_GAP_MS, points: recent.map((p) => ({ t: p.t, v: p.tx })) },
  ];

  let use: { value: ReactNode; detail: string };
  if (!wifi) use = { value: "—", detail: "Not connected to Wi-Fi" };
  else if (carriesAll === false) use = { value: "—", detail: "Another network adapter is connected, so not all of this traffic is Wi-Fi" };
  else if (!wifi.rxMbps && !wifi.txMbps) use = { value: "—", detail: "The system doesn't report the Wi-Fi link rate" };
  else if (!fresh) use = { value: "—", detail: "Waiting for a reading" };
  else {
    const u = utilisation(fresh.rx, fresh.tx, wifi.rxMbps, wifi.txMbps);
    use = {
      value: (
        <Arrows down={u.rx == null ? "—" : shareText(u.rx)} up={u.tx == null ? "—" : shareText(u.tx)} />
      ),
      detail: `of the Wi-Fi link (${wifi.rxMbps ? linkSpeed(wifi.rxMbps) : "—"} ↓, ${wifi.txMbps ? linkSpeed(wifi.txMbps) : "—"} ↑)`,
    };
  }

  const label = fresh
    ? `Throughput over the last 2 minutes. Now ${bitRate(fresh.rx)} down and ${bitRate(fresh.tx)} up; the highest was ${bitRate(Math.max(...recent.map((p) => p.rx)))} down.`
    : "Throughput over the last 2 minutes. No reading yet.";

  return (
    <section aria-labelledby="fp-traffic-throughput" className="flex flex-col gap-3">
      <div className="flex items-center gap-1.5">
        <h3 id="fp-traffic-throughput" className="text-sm font-semibold text-text">
          Throughput
        </h3>
        <Tooltip content={SPEED_TEST_NOTE}>
          <button type="button" aria-label="About live throughput" className="fp-icon-tip">
            <Info aria-hidden className="size-3.5" />
          </button>
        </Tooltip>
      </div>
      <dl className="grid gap-3 sm:grid-cols-3">
        <Stat label="Now" value={fresh ? <Arrows down={bitRate(fresh.rx)} up={bitRate(fresh.tx)} /> : "—"} detail="All of this PC's traffic, not a speed test" />
        <Stat
          label="This session"
          value={<Arrows down={bytesText(totals.rx)} up={bytesText(totals.tx)} />}
          detail={totals.seconds ? `Received and sent in ${span(totals.seconds)} with this tab open` : "Counts while this tab is open"}
        />
        <Stat label="Link use" value={use.value} detail={use.detail} />
      </dl>
      <ChartLegend
        items={[
          { label: "Download", color: DOWN },
          { label: "Upload", color: UP },
        ]}
      />
      <LiveChart
        series={series}
        now={now}
        top={top}
        ticks={[top / 2, top]}
        tickText={(v) => bitRate(v).replace(".0 ", " ")}
        valueText={(v) => bitRate(v)}
        label={label}
      />
      <p className="text-[11px] text-text-faint">
        From the system's byte counters for this PC's network adapters, once a second while this tab is open, in memory only. FixPoint never captures or reads
        the traffic itself.
      </p>
    </section>
  );
}

function Latency() {
  const gateway = useTraffic((s) => s.gateway);
  const internet = useTraffic((s) => s.internet);
  const latency = useSettings((s) => s.internetLatency);
  const setLatency = useSettings((s) => s.setInternetLatency);
  const now = useNow(1000);
  const start = now - TRAFFIC_WINDOW_MS;
  const inWindow = (pts: readonly PingPoint[]) => pts.filter((p) => p.t > start);
  const router = latencyStats(inWindow(gateway.points));
  const net = latency.enabled ? latencyStats(inWindow(internet.points)) : null;
  const tip = latencyTip(router);
  const msPoints = [...inWindow(gateway.points), ...(latency.enabled ? inWindow(internet.points) : [])].flatMap((p) => (p.ms == null ? [] : [p.ms]));
  const top = niceMsTop(Math.max(0, ...msPoints));
  const series: ChartSeries[] = [
    { id: "gw", label: "Router", color: ROUTER, gapMs: PING_GAP_MS, points: gateway.points.map((p) => ({ t: p.t, v: p.ms })) },
    ...(latency.enabled
      ? [{ id: "net", label: "Internet", color: INTERNET, gapMs: PING_GAP_MS, points: internet.points.map((p) => ({ t: p.t, v: p.ms })) }]
      : []),
  ];
  const label = [
    "Latency over the last 2 minutes.",
    statsSentence("Router", router),
    net ? statsSentence(`Internet host ${latency.host}`, net) : "",
  ]
    .filter(Boolean)
    .join(" ");

  return (
    <section aria-labelledby="fp-traffic-latency" className="flex flex-col gap-3">
      <h3 id="fp-traffic-latency" className="text-sm font-semibold text-text">
        Latency
      </h3>
      <table className="fp-latency-table">
        <caption className="sr-only">Round-trip time, jitter and loss over the last 2 minutes</caption>
        <thead>
          <tr>
            <th scope="col">Target</th>
            <th scope="col">Now</th>
            <th scope="col">Average</th>
            <th scope="col">
              <Tooltip content="How much the delay changes from one request to the next. Low jitter matters for calls and games.">
                <button type="button" className="fp-th-tip">
                  Jitter
                </button>
              </Tooltip>
            </th>
            <th scope="col">Loss</th>
          </tr>
        </thead>
        <tbody>
          <LatencyRow name="Router" color={ROUTER} line={gateway} stats={router} />
          {net && <LatencyRow name="Internet" color={INTERNET} line={internet} stats={net} host={latency.host} />}
        </tbody>
      </table>
      <div className="rounded-md border border-border px-3">
        <SwitchField
          label="Test internet latency"
          description={`Also pings ${latency.host} every 2 seconds while this tab is open. That request leaves your network; the router check doesn't.`}
          checked={latency.enabled}
          onCheckedChange={(enabled) => setLatency({ enabled })}
        />
        <p className="-mt-1 pb-2">
          <a href={hrefFor("/settings")} className="inline-flex items-center gap-1 text-xs text-accent hover:underline">
            <Settings aria-hidden className="size-3" />
            Change the host in Settings
          </a>
        </p>
      </div>
      <ChartLegend
        items={[
          { label: "Router", color: ROUTER },
          ...(latency.enabled ? [{ label: "Internet", color: INTERNET }] : []),
          { label: "No answer", color: "var(--crit)", missing: true },
        ]}
      />
      <LiveChart series={series} now={now} top={top} ticks={[top / 2, top]} tickText={msText} valueText={msText} missingText="No answer" label={label} />
      {tip && (
        <p className="fp-signal-tip">
          <Lightbulb aria-hidden className="mt-0.5 size-4 shrink-0" />
          <span>{tip}</span>
        </p>
      )}
      <p className="text-[11px] text-text-faint">
        One echo request to your router every 2 seconds while this tab is open. It stays on your own network. Loss counts requests with no answer within 2
        seconds.
      </p>
    </section>
  );
}

function LatencyRow({ name, color, line, stats, host }: { name: string; color: string; line: PingLine; stats: LatencyStats; host?: string }) {
  const where = host ?? line.address;
  return (
    <tr>
      <th scope="row">
        <span className="flex items-center gap-2">
          <span aria-hidden className="h-0.5 w-3 rounded-full" style={{ background: color }} />
          <span className="flex flex-col">
            <span className="text-text">{name}</span>
            {line.problem ? (
              <span className="text-[11px] font-normal text-text-muted">{line.problem}</span>
            ) : (
              where && <span className="text-[11px] font-normal text-text-faint">{where}</span>
            )}
          </span>
        </span>
      </th>
      <td>{stats.sent === 0 ? "—" : stats.last == null ? "No answer" : msText(stats.last)}</td>
      <td>{stats.average == null ? "—" : msText(stats.average)}</td>
      <td>{stats.jitter == null ? "—" : msText(stats.jitter)}</td>
      <td>{stats.sent === 0 ? "—" : `${lossText(stats.loss)}${stats.lost ? ` (${stats.lost} of ${stats.sent})` : ""}`}</td>
    </tr>
  );
}

function statsSentence(name: string, s: LatencyStats): string {
  if (!s.sent) return `${name}: no requests yet.`;
  const avg = s.average == null ? "no answers" : `average ${msText(s.average)}`;
  return `${name}: ${avg}, jitter ${s.jitter == null ? "unknown" : msText(s.jitter)}, ${lossText(s.loss)} lost.`;
}

function span(seconds: number): string {
  return seconds < 60 ? `${seconds} s` : duration(seconds);
}

function Arrows({ down, up }: { down: string; up: string }) {
  return (
    <>
      <span aria-hidden>↓</span>
      <span className="sr-only">Download</span> {down} <span aria-hidden>↑</span>
      <span className="sr-only">Upload</span> {up}
    </>
  );
}

function Stat({ label, value, detail }: { label: string; value: ReactNode; detail: string }) {
  return (
    <div className="fp-glass-btn flex flex-col gap-1 rounded-md px-3.5 py-3">
      <dt className="text-xs text-text-muted">{label}</dt>
      <dd className="font-display text-base font-semibold text-text tabular-nums">{value}</dd>
      <dd className="text-[11px] text-text-faint">{detail}</dd>
    </div>
  );
}
