import { describe, expect, it } from "vitest";
import type { WifiLink } from "../../lib/bindings";
import { mockLink, mockNetworks, network } from "./fixtures";
import {
  SAMPLE_MS,
  WINDOW_MS,
  addSample,
  qualityOf,
  sampleOf,
  segments,
  signalEvents,
  signalTip,
  stability,
  stabilityNumbers,
  summary,
  weakeningAlert,
  type SignalSample,
} from "./signalHistory";

const T0 = 1_000_000;

/** Connected readings every 2 s from `from`, dBm from `f(i)`. */
function run(from: number, count: number, f: (i: number) => number, over: Partial<Extract<SignalSample, { kind: "connected" }>> = {}): SignalSample[] {
  return Array.from({ length: count }, (_, i) => ({
    t: from + i * SAMPLE_MS,
    kind: "connected" as const,
    dbm: f(i),
    estimated: false,
    bssid: "aa:aa:aa:aa:aa:01",
    ssid: "Home",
    band: "ghz5" as const,
    ...over,
  }));
}
const off = (t: number): SignalSample => ({ t, kind: "disconnected" });
const end = (list: SignalSample[]) => list.at(-1)?.t ?? T0;

describe("sampleOf", () => {
  it("reads dBm, or estimates it from the reported percentage when the OS gives none", () => {
    const link: WifiLink = mockLink();
    expect(sampleOf({ kind: "connected", link }, 5)).toMatchObject({ kind: "connected", dbm: -48, estimated: false, bssid: link.bssid, ssid: "Harbour Lane" });
    const noDbm = mockLink({ signal: { dbm: null, percent: 60, reported: true, quality: "good" } });
    expect(sampleOf({ kind: "connected", link: noDbm }, 5)).toMatchObject({ dbm: -70, estimated: true });
  });

  it("counts disconnected and radio off as drop-outs; a failed check is no reading at all", () => {
    expect(sampleOf({ kind: "disconnected" }, 5)).toEqual({ t: 5, kind: "disconnected" });
    expect(sampleOf({ kind: "problem", problem: { kind: "radioOff" } }, 5)).toEqual({ t: 5, kind: "disconnected" });
    expect(sampleOf({ kind: "problem", problem: { kind: "noAdapter" } }, 5)).toBeNull();
  });
});

describe("addSample", () => {
  it("keeps 5 minutes and forgets the rest", () => {
    let list: SignalSample[] = [];
    for (const s of run(T0, 200, () => -60)) list = addSample(list, s);
    const span = end(list) - (list[0]?.t ?? 0);
    expect(span).toBeLessThanOrEqual(WINDOW_MS + 7 * SAMPLE_MS);
    expect(span).toBeGreaterThanOrEqual(WINDOW_MS);
  });
});

describe("segments and events", () => {
  it("breaks the line where no readings were taken, without calling it a drop-out", () => {
    const list = [...run(T0, 5, () => -60), ...run(T0 + 60_000, 5, () => -62)];
    expect(segments(list)).toHaveLength(2);
    expect(signalEvents(list, end(list))).toEqual([]);
  });

  it("marks an access point switch, and a switch to another network", () => {
    const list = [...run(T0, 5, () => -60), ...run(T0 + 10_000, 5, () => -55, { bssid: "aa:aa:aa:aa:aa:02" }), ...run(T0 + 20_000, 3, () => -50, { bssid: "bb", ssid: "Other" })];
    const ev = signalEvents(list, end(list));
    expect(ev).toEqual([
      { kind: "roam", t: T0 + 10_000, network: false, to: "Home" },
      { kind: "roam", t: T0 + 20_000, network: true, to: "Other" },
    ]);
    expect(segments(list)).toHaveLength(3);
  });

  it("shows a drop-out from the first disconnected reading to the reconnection, or to now", () => {
    const list = [...run(T0, 3, () => -60), off(T0 + 6_000), off(T0 + 8_000), ...run(T0 + 10_000, 3, () => -61)];
    expect(signalEvents(list, end(list))).toEqual([{ kind: "dropout", from: T0 + 6_000, to: T0 + 10_000, ongoing: false }]);
    const still = [...run(T0, 3, () => -60), off(T0 + 6_000)];
    expect(signalEvents(still, T0 + 9_000)).toEqual([{ kind: "dropout", from: T0 + 6_000, to: T0 + 9_000, ongoing: true }]);
  });

  it("doesn't call a reconnection to another access point a switch: the drop-out shows it", () => {
    const list = [...run(T0, 3, () => -60), off(T0 + 6_000), ...run(T0 + 8_000, 3, () => -61, { bssid: "other" })];
    expect(signalEvents(list, end(list)).map((e) => e.kind)).toEqual(["dropout"]);
  });
});

describe("stability", () => {
  const noise = (i: number) => [0.8, -0.6, 0.3, -0.9, 0.5, -0.2, 0.7, -0.4][i % 8] ?? 0;

  it("waits for enough readings", () => {
    const list = run(T0, 6, () => -60);
    expect(stability(list, end(list))).toBeNull();
  });

  it("calls a level signal Stable and gives σ and the slope", () => {
    const list = run(T0, 30, (i) => -60 + noise(i));
    const r = stability(list, end(list));
    expect(r?.stability).toBe("stable");
    expect(r?.sigma).toBeLessThan(1);
    expect(Math.abs(r?.slope ?? 9)).toBeLessThan(1);
    expect(stabilityNumbers({ stability: "stable", sigma: 2.06, slope: -0.44, count: 30 })).toBe("σ 2.1 dB, slope −0.4 dB/min");
  });

  it("reads a steady fall as Deteriorating and a steady rise as Improving", () => {
    // −6 dB over the minute.
    const down = run(T0, 30, (i) => -60 - i * 0.2 + noise(i));
    expect(stability(down, end(down))?.stability).toBe("deteriorating");
    const up = run(T0, 30, (i) => -70 + i * 0.2 + noise(i));
    expect(stability(up, end(up))?.stability).toBe("improving");
  });

  it("calls a jumpy signal Fluctuating, even if the jumps happen to lean one way", () => {
    const list = run(T0, 30, (i) => -62 + (i % 2 ? 7 : -7) - i * 0.1);
    expect(stability(list, end(list))?.stability).toBe("fluctuating");
  });

  it("starts over after a switch of access point", () => {
    const list = [...run(T0, 25, () => -70), ...run(T0 + 50_000, 4, () => -50, { bssid: "new" })];
    expect(stability(list, end(list))).toBeNull();
  });
});

describe("summary and quality", () => {
  it("uses the same cut-offs as the radar", () => {
    expect([-55, -56, -67, -68, -75, -76].map(qualityOf)).toEqual(["excellent", "good", "good", "fair", "fair", "weak"]);
  });

  it("gives now, average, lowest and highest", () => {
    const list = [...run(T0, 3, (i) => -60 - i), off(T0 + 6_000)];
    expect(summary(list)).toEqual({ now: null, average: -61, lowest: -62, highest: -60, estimated: false });
  });
});

describe("signalTip", () => {
  it("says nothing when all is well", () => {
    const list = run(T0, 30, () => -50);
    expect(signalTip(list, end(list))).toBeNull();
  });

  it("explains a Fair signal with its value", () => {
    const list = run(T0, 30, () => -72);
    expect(signalTip(list, end(list))).toMatch(/^Signal is Fair \(−72 dBm\)\. Moving closer to the router/);
  });

  it("suggests 5 GHz only when this network is heard there well enough", () => {
    const list = run(T0, 30, () => -72, { band: "ghz24", ssid: "Harbour Lane" });
    // The mock scan hears Harbour Lane on 5 GHz at −48 dBm.
    expect(signalTip(list, end(list), mockNetworks())).toMatch(/also broadcasts on 5 GHz here \(−48 dBm\)/);
    const weak5 = [network("Harbour Lane", [{ bssid: "x", dbm: -80, band: "ghz5", channel: 36, security: "wpa2Personal" }])];
    expect(signalTip(list, end(list), weak5)).not.toMatch(/5 GHz/);
  });

  it("puts repeated drop-outs first", () => {
    const list = [...run(T0, 3, () => -72), off(T0 + 6_000), ...run(T0 + 8_000, 3, () => -72), off(T0 + 14_000), ...run(T0 + 16_000, 3, () => -72)];
    expect(signalTip(list, end(list))).toMatch(/^The connection dropped 2 times/);
  });

  it("mentions frequent switching", () => {
    const list = [0, 1, 2, 3].flatMap((k) => run(T0 + k * 10_000, 5, () => -50, { bssid: `ap${k}` }));
    expect(signalTip(list, end(list))).toMatch(/switched access points 3 times/);
  });
});

describe("weakeningAlert", () => {
  it("speaks up only when the signal is falling and already Fair or worse", () => {
    const strong = run(T0, 30, (i) => -45 - i * 0.25);
    expect(weakeningAlert(strong, end(strong))).toBeNull();
    const fair = run(T0, 30, (i) => -64 - i * 0.25);
    expect(weakeningAlert(fair, end(fair))).toMatch(/^Signal is down to −71 dBm \(Fair\), falling about 8 dB a minute\.$/);
    const level = run(T0, 30, () => -74);
    expect(weakeningAlert(level, end(level))).toBeNull();
  });
});

describe("without the access point's address (macOS)", () => {
  it("gives no stability, switches or weakening alert, since one reading repeats for about 20 s", () => {
    const list = run(T0, 30, (i) => -64 - i * 0.3, { bssid: null });
    expect(stability(list, end(list))).toBeNull();
    expect(weakeningAlert(list, end(list))).toBeNull();
    expect(signalEvents(list, end(list))).toEqual([]);
    // A weak signal is still worth saying.
    expect(signalTip(run(T0, 30, () => -73, { bssid: null }), T0 + 58_000)).toMatch(/^Signal is Fair/);
  });
});
