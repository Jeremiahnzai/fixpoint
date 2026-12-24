import type {
  ApChannel,
  BandSurvey,
  ChannelAdvice_Serialize,
  ChannelLoad,
  ChannelSpan,
  ChannelSurvey_Serialize,
  Congestion,
  OtherBand,
  TrackedAp,
  WifiBand,
  WifiNetwork,
} from "../../lib/bindings";

/**
 * Dev and test data only: a port of `fp_engine::wifi::channels`, so mock views carry a channel
 * survey that matches their networks. The app always shows the survey the backend computes; keep
 * this in step with it (the Rust tests and `mockChannels.test.ts` share their worked examples).
 */

const GHZ5 = [36, 40, 44, 48, 52, 56, 60, 64, 100, 104, 108, 112, 116, 120, 124, 128, 132, 136, 140, 144, 149, 153, 157, 161, 165];
const GHZ6 = Array.from({ length: 59 }, (_, i) => 1 + 4 * i);
const CLEAN_24 = [1, 6, 11];

const levelOf = (t: TrackedAp) => t.ap.signal.dbm ?? (t.ap.signal.percent ?? 0) / 2 - 100;
const weight = (level: number) => Math.min(1, Math.max(0, (level + 90) / 35));
const congestion = (score: number): Congestion => (score >= 2.5 ? "crowded" : score >= 1 ? "busy" : "clear");
const rank: Record<Congestion, number> = { clear: 0, busy: 1, crowded: 2 };
const isDfs = (c: number) => c >= 52 && c <= 144;

export function centerMhz(band: WifiBand, ch: number): number {
  if (band === "ghz24") return ch === 14 ? 2484 : 2407 + 5 * ch;
  if (band === "ghz5") return 5000 + 5 * ch;
  return ch === 2 ? 5935 : 5950 + 5 * ch;
}

function aligned(band: WifiBand, ch: number, n: number): [number, number] {
  const base = band === "ghz5" ? (ch >= 149 ? 149 : 36) : 1;
  if (n <= 1 || ch < base || (ch - base) % 4 !== 0) return [ch, ch];
  const i = (ch - base) / 4;
  const first = base + 4 * (i - (i % n));
  return [first, first + 4 * (n - 1)];
}

export function spanOf(band: WifiBand, ch: number, width: number | null | undefined): ChannelSpan {
  const n = width == null ? 1 : Math.max(1, Math.floor(width / 20));
  let [first, last] = [ch, ch];
  if (band === "ghz24") {
    if (n >= 2) [first, last] = ch <= 7 ? [ch, ch + 4] : [ch - 4, ch];
  } else {
    [first, last] = aligned(band, ch, n);
  }
  return { first, last, lowMhz: centerMhz(band, first) - 10, highMhz: centerMhz(band, last) + 10 };
}

interface Placed {
  t: TrackedAp;
  net: string;
  band: WifiBand;
  channel: number;
  span: ChannelSpan;
  weight: number;
  own: boolean;
}

function overlap(p: Placed, band: WifiBand, target: ChannelSpan): number {
  if (p.band !== band) return 0;
  if (band === "ghz24") {
    const lo = (s: ChannelSpan) => centerMhz(band, s.first);
    const hi = (s: ChannelSpan) => centerMhz(band, s.last);
    const apart = Math.floor(Math.max(0, Math.max(lo(p.span), lo(target)) - Math.min(hi(p.span), hi(target))) / 5);
    return apart <= 4 ? 1 - apart / 5 : 0;
  }
  if (p.span.lowMhz >= target.highMhz || target.lowMhz >= p.span.highMhz) return 0;
  const primary = centerMhz(band, p.channel);
  return primary > target.lowMhz && primary < target.highMhz ? 1 : 0.5;
}

function load(others: readonly Placed[], band: WifiBand, target: ChannelSpan): [number, number] {
  let score = 0;
  const nets = new Set<string>();
  for (const p of others) {
    const c = p.weight * overlap(p, band, target);
    if (c > 0) {
      score += c;
      nets.add(p.net);
    }
  }
  return [Math.round(score * 100) / 100, nets.size];
}

function sameRouter(a: string | null | undefined, b: string | null | undefined): boolean {
  if (!a || !b) return false;
  const [x, y] = [a.split(":"), b.split(":")];
  return x.length === 6 && y.length === 6 && x.slice(1, 5).join(":") === y.slice(1, 5).join(":");
}

function channelsOf(band: WifiBand, placed: readonly Placed[]): number[] {
  const list = band === "ghz24" ? Array.from({ length: 13 }, (_, i) => i + 1) : band === "ghz5" ? [...GHZ5] : [...GHZ6];
  for (const p of placed.filter((q) => q.band === band)) {
    list.push(p.channel);
    if (band !== "ghz24") for (let c = p.span.first; c <= p.span.last; c += 4) list.push(c);
  }
  return [...new Set(list)].sort((a, b) => centerMhz(band, a) - centerMhz(band, b));
}

function candidates(me: Placed): ChannelSpan[] {
  const band = me.band;
  if (band === "ghz24") return CLEAN_24.filter((c) => c !== me.channel).map((c) => spanOf(band, c, null));
  const n = Math.max(1, (me.span.highMhz - me.span.lowMhz) / 20);
  const has = (first: number, last: number, f: (c: number) => boolean) => {
    for (let c = first; c <= last; c += 4) if (f(c)) return true;
    return false;
  };
  const dfsOk = has(me.span.first, me.span.last, isDfs);
  return (band === "ghz5" ? GHZ5 : GHZ6).flatMap((c) => {
    const [first, last] = aligned(band, c, n);
    const whole = band === "ghz5" ? !has(first, last, (ch) => !GHZ5.includes(ch)) : last <= 233;
    const allowed = band !== "ghz5" || dfsOk || !has(first, last, isDfs);
    return first === c && whole && allowed && first !== me.span.first ? [spanOf(band, c, n * 20)] : [];
  });
}

function advise(me: Placed, placed: readonly Placed[]): ChannelAdvice_Serialize {
  const others = placed.filter((p) => p.band === me.band && !p.own);
  const [score, overlapping] = load(others, me.band, me.span);
  const level = congestion(score);
  const quieter =
    level === "clear"
      ? []
      : candidates(me)
          .map((s) => [load(others, me.band, s)[0], s] as const)
          .filter(([sc]) => sc <= score - 1 && rank[congestion(sc)] < rank[level])
          .sort((a, b) => a[0] - b[0] || a[1].lowMhz - b[1].lowMhz)
          .slice(0, 2)
          .map(([, s]) => s);
  let otherBand: OtherBand | null = null;
  if (me.band === "ghz24" && level !== "clear") {
    const sib = placed
      .filter((p) => p.band !== "ghz24" && levelOf(p.t) >= -70)
      .filter((p) => p.net === me.net || sameRouter(p.t.ap.bssid, me.t.ap.bssid))
      .sort((a, b) => levelOf(b.t) - levelOf(a.t))[0];
    if (sib) otherBand = { band: sib.band, ssid: sib.t.ap.ssid, hidden: sib.t.ap.hidden };
  }
  return { band: me.band, channel: me.channel, widthMhz: me.t.ap.widthMhz ?? null, span: me.span, score, congestion: level, overlapping, quieter, otherBand };
}

export function surveyOf(networks: readonly WifiNetwork[]): ChannelSurvey_Serialize {
  const placed: Placed[] = networks.flatMap((n) =>
    n.aps.flatMap((t) => {
      const { band, channel } = t.ap;
      if (t.gone || !band || channel == null) return [];
      return [{ t, net: n.key, band, channel, span: spanOf(band, channel, t.ap.widthMhz), weight: weight(levelOf(t)), own: false }];
    }),
  );
  const me = placed.find((p) => p.t.ap.connected);
  if (me) {
    for (const p of placed) {
      p.own = p.t.key === me.t.key || sameRouter(p.t.ap.bssid, me.t.ap.bssid);
    }
  }
  const bands: BandSurvey[] = (["ghz24", "ghz5", "ghz6"] as const).map((band) => {
    const others = placed.filter((p) => p.band === band && !p.own);
    const channels: ChannelLoad[] = channelsOf(band, placed).map((channel) => {
      const [score, nets] = load(others, band, spanOf(band, channel, null));
      return { channel, centerMhz: centerMhz(band, channel), score, congestion: congestion(score), networks: nets };
    });
    return { band, channels };
  });
  const out: ApChannel[] = placed.map((p) => ({ key: p.t.key, band: p.band, span: p.span, ownRouter: p.own }));
  return { bands, placed: out, own: me ? advise(me, placed) : null };
}
