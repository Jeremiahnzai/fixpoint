import { describe, expect, it } from "vitest";
import type { NetworkAdapter } from "../../lib/bindings";
import {
  NO_TOTALS,
  TRAFFIC_WINDOW_MS,
  addPing,
  addTotals,
  addTraffic,
  bytesText,
  hostProblem,
  latencyStats,
  latencyTip,
  lossText,
  msText,
  niceMsTop,
  niceTop,
  runs,
  shareText,
  utilisation,
  wifiCarriesAll,
  type PingPoint,
} from "./trafficHistory";

describe("throughput history", () => {
  it("keeps 2 minutes and ignores a reading it already has", () => {
    let pts = addTraffic([], { t: 1000, rx: 1, tx: 1 });
    pts = addTraffic(pts, { t: 2000, rx: 2, tx: 2 });
    expect(addTraffic(pts, { t: 2000, rx: 9, tx: 9 })).toBe(pts);
    pts = addTraffic(pts, { t: 2000 + TRAFFIC_WINDOW_MS, rx: 3, tx: 3 });
    expect(pts.map((p) => p.t)).toEqual([2000 + TRAFFIC_WINDOW_MS]);
  });

  it("counts each reading as one second of traffic, once", () => {
    let totals = addTotals(NO_TOTALS, { t: 1000, rx: 500, tx: 100 }, null);
    totals = addTotals(totals, { t: 2000, rx: 1500, tx: 300 }, 1000);
    totals = addTotals(totals, { t: 2000, rx: 1500, tx: 300 }, 2000);
    expect(totals).toEqual({ rx: 2000, tx: 400, seconds: 2 });
  });

  it("breaks runs at gaps", () => {
    const pts = [{ t: 0 }, { t: 1000 }, { t: 9000 }, { t: 10_000 }];
    expect(runs(pts, 3500).map((r) => r.length)).toEqual([2, 2]);
  });
});

describe("latency", () => {
  const pings = (ms: (number | null)[]): PingPoint[] => ms.map((v, i) => ({ t: i * 2000, ms: v }));

  it("averages answers, counts losses and measures jitter between consecutive answers only", () => {
    const s = latencyStats(pings([2, 4, null, 3, 3]));
    expect(s.average).toBe(3);
    expect(s.loss).toBeCloseTo(0.2);
    expect(s.lost).toBe(1);
    // |4−2| and |3−3|: the pair around the lost request doesn't count.
    expect(s.jitter).toBe(1);
    expect(s.last).toBe(3);
  });

  it("says nothing it didn't measure", () => {
    const s = latencyStats([]);
    expect(s).toMatchObject({ last: null, average: null, jitter: null, loss: 0, sent: 0 });
    expect(latencyStats(pings([null])).last).toBeNull();
    expect(latencyStats(pings([5])).jitter).toBeNull();
  });

  it("drops pings older than 2 minutes", () => {
    let pts = addPing([], { t: 0, ms: 1 });
    pts = addPing(pts, { t: TRAFFIC_WINDOW_MS + 1, ms: 2 });
    expect(pts).toHaveLength(1);
  });

  it("tips only after half a minute, loss before slowness", () => {
    expect(latencyTip(latencyStats(pings(Array(10).fill(null))))).toBeNull();
    const lossy = latencyTip(latencyStats(pings([...Array(18).fill(3), null, null])));
    expect(lossy).toMatch(/^10% of requests to your router got no answer in the last 40 seconds/);
    expect(latencyTip(latencyStats(pings(Array(20).fill(45))))).toMatch(/takes 45 ms on average/);
    expect(latencyTip(latencyStats(pings(Array(20).fill(3))))).toBeNull();
  });
});

describe("utilisation", () => {
  it("is throughput over the radio link rate, each way", () => {
    // 10 Mbit/s down over a 100 Mbps link; 1 Mbit/s up over 50.
    const u = utilisation(1_250_000, 125_000, 100, 50);
    expect(u.rx).toBeCloseTo(0.1);
    expect(u.tx).toBeCloseTo(0.02);
    expect(utilisation(1, 1, null, 0)).toEqual({ rx: null, tx: null });
    expect(utilisation(1e9, 0, 100, 100).rx).toBe(1);
  });

  it("applies only when Wi-Fi is the one connected adapter", () => {
    const a = (kind: NetworkAdapter["kind"], connected: boolean): NetworkAdapter => ({ name: kind, description: "", kind, connected, linkMbps: null });
    expect(wifiCarriesAll([a("wifi", true), a("ethernet", false)])).toBe(true);
    expect(wifiCarriesAll([a("wifi", true), a("ethernet", true)])).toBe(false);
    expect(wifiCarriesAll([a("wifi", false)])).toBe(false);
    expect(wifiCarriesAll(null)).toBeNull();
  });
});

describe("formatting and axes", () => {
  it("formats", () => {
    expect(msText(0.05)).toBe("<0.1 ms");
    expect(msText(3.24)).toBe("3.2 ms");
    expect(msText(14.6)).toBe("15 ms");
    expect(msText(1234)).toBe("1.2 s");
    expect(lossText(0)).toBe("0%");
    expect(lossText(0.005)).toBe("0.5%");
    expect(lossText(0.25)).toBe("25%");
    expect(bytesText(512)).toBe("512 B");
    expect(bytesText(1536)).toBe("1.5 KB");
    expect(bytesText(250 * 1024 ** 2)).toBe("250 MB");
    expect(shareText(0.004)).toBe("<1%");
    expect(shareText(0)).toBe("0%");
    expect(shareText(0.126)).toBe("13%");
  });

  it("rounds axis tops up to 1, 2 or 5", () => {
    expect(niceTop(0) * 8).toBe(1e6);
    expect(niceTop(1_000_000) * 8).toBe(1e7);
    expect(niceTop(3_000_000) * 8).toBe(5e7);
    expect(niceMsTop(0)).toBe(10);
    expect(niceMsTop(9)).toBe(20);
    expect(niceMsTop(30)).toBe(50);
    expect(niceMsTop(120)).toBe(200);
  });
});

describe("internet latency host", () => {
  it("accepts IPv4 addresses and host names", () => {
    for (const ok of ["1.1.1.1", " one.one.one.one ", "example.com.", "router", "a-b.c0"]) expect(hostProblem(ok)).toBeNull();
  });

  it("refuses anything else, as the backend does", () => {
    for (const bad of ["", "-f", "a b", "http://x.com", "x.com/path", "x;y", "-a.com", "a-.com", "a..com", "999.1.1.1", "1.2.3", "a".repeat(64)]) {
      expect(hostProblem(bad), bad).not.toBeNull();
    }
    expect(hostProblem("::1")).toMatch(/IPv4/);
  });
});
