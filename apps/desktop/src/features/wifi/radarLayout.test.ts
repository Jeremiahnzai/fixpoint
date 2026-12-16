import { describe, expect, it } from "vitest";
import { network, mockNetworks } from "./fixtures";
import { RING_DBM, clockwise, layoutMarkers, linkBend, networkLinks, radiusFor, step } from "./radarLayout";
import { level } from "./wifiView";

describe("radiusFor", () => {
  it("puts stronger signals closer to the centre, with −90 dBm on the outer ring", () => {
    const radii = RING_DBM.map(radiusFor);
    for (let i = 1; i < radii.length; i++) expect(radii[i]).toBeGreaterThan(radii[i - 1] as number);
    expect(radiusFor(-90)).toBeCloseTo(1);
    expect(radiusFor(-65)).toBeCloseTo((radiusFor(-40) + radiusFor(-90)) / 2);
  });

  it("keeps extremes on the chart", () => {
    expect(radiusFor(-10)).toBeGreaterThan(0.05);
    expect(radiusFor(-25)).toBeLessThan(radiusFor(-40));
    expect(radiusFor(-120)).toBeLessThanOrEqual(1.04);
  });
});

describe("layoutMarkers", () => {
  it("places one marker per access point at its own signal's radius (R1)", () => {
    const nets = mockNetworks();
    const markers = layoutMarkers(nets);
    expect(markers).toHaveLength(nets.reduce((n, net) => n + net.aps.length, 0));
    for (const m of markers) {
      expect(m.r).toBeCloseTo(radiusFor(level(m.ap.ap.signal)));
      expect(Math.hypot(m.x, m.y)).toBeCloseTo(m.r);
    }
  });

  it("is the same picture every time for the same scan, whatever the order (R2)", () => {
    const a = layoutMarkers(mockNetworks());
    const b = layoutMarkers([...mockNetworks()].reverse());
    expect(b.map((m) => [m.key, m.angle])).toEqual(a.map((m) => [m.key, m.angle]));
  });

  it("nudges markers that would overlap apart along their ring, never in or out", () => {
    // Two access points with the same signal at nearly the same angle.
    const nets = [
      network("A", [{ bssid: "00:00:00:00:00:01", dbm: -60, band: "ghz5", channel: 36 }]),
      network("B", [{ bssid: "00:00:00:00:00:02", dbm: -60, band: "ghz5", channel: 40 }]),
    ];
    for (const n of nets) for (const ap of n.aps) ap.angle = 90;
    const [m1, m2] = layoutMarkers(nets);
    expect(m1 && m2).toBeTruthy();
    if (!m1 || !m2) return;
    expect(Math.hypot(m1.x - m2.x, m1.y - m2.y)).toBeGreaterThanOrEqual(0.074);
    expect(m1.r).toBeCloseTo(radiusFor(-60));
    expect(m2.r).toBeCloseTo(radiusFor(-60));
    // Only a little: they stay near where their address put them.
    expect(Math.abs(m1.angle - 90)).toBeLessThan(15);
    expect(Math.abs(m2.angle - 90)).toBeLessThan(15);
  });

  it("leaves markers that don't overlap where their address put them", () => {
    const nets = [
      network("A", [{ bssid: "00:00:00:00:00:01", dbm: -50, band: "ghz5", channel: 36 }]),
      network("B", [{ bssid: "00:00:00:00:00:02", dbm: -80, band: "ghz5", channel: 40 }]),
    ];
    const angles = nets.map((n) => n.aps[0]?.angle);
    expect(layoutMarkers(nets).map((m) => m.angle).sort()).toEqual([...angles].sort());
  });
});

describe("networkLinks", () => {
  it("joins a mesh the short way round, leaving out the widest gap", () => {
    const nets = [
      network("Mesh", [
        { bssid: "00:00:00:00:00:01", dbm: -50, band: "ghz5", channel: 36 },
        { bssid: "00:00:00:00:00:02", dbm: -60, band: "ghz5", channel: 40 },
        { bssid: "00:00:00:00:00:03", dbm: -70, band: "ghz5", channel: 44 },
      ]),
    ];
    const angles = [2, 178, 200];
    nets[0]?.aps.forEach((a, i) => (a.angle = angles[i] as number));
    const links = networkLinks(layoutMarkers(nets)).map(([a, b]) => [a.key.slice(-2), b.key.slice(-2)]);
    // Gaps: 2→178 is 176°, 178→200 is 22°, 200→2 is 162°. The 176° one is left out.
    expect(links).toEqual([
      ["02", "03"],
      ["03", "01"],
    ]);
  });

  it("joins access points that share a network name, and nothing else", () => {
    const markers = layoutMarkers(mockNetworks());
    const links = networkLinks(markers);
    // Harbour Lane has three access points: two links. Everything else stands alone.
    expect(links).toHaveLength(2);
    for (const [a, b] of links) {
      expect(a.networkKey).toBe("ssid:Harbour Lane");
      expect(b.networkKey).toBe("ssid:Harbour Lane");
    }
  });
});

describe("linkBend", () => {
  const curveMid = (a: { x: number; y: number }, c: { x: number; y: number }, b: { x: number; y: number }) => ({
    x: (a.x + 2 * c.x + b.x) / 4,
    y: (a.y + 2 * c.y + b.y) / 4,
  });

  it("never runs a link through the centre, even between opposite markers", () => {
    const nets = [
      network("Mesh", [
        { bssid: "00:00:00:00:00:01", dbm: -60, band: "ghz5", channel: 36 },
        { bssid: "00:00:00:00:00:02", dbm: -60, band: "ghz5", channel: 40 },
      ]),
    ];
    const [a, b] = nets[0]?.aps ?? [];
    if (!a || !b) throw new Error("fixture");
    a.angle = 10;
    b.angle = 190;
    const [m1, m2] = layoutMarkers(nets);
    if (!m1 || !m2) throw new Error("layout");
    const mid = curveMid(m1, linkBend(m1, m2), m2);
    expect(Math.hypot(mid.x, mid.y)).toBeGreaterThan(radiusFor(-60));
  });

  const pair = (a1: number, a2: number) => {
    const nets = [
      network("Mesh", [
        { bssid: "00:00:00:00:00:01", dbm: -55, band: "ghz5", channel: 36 },
        { bssid: "00:00:00:00:00:02", dbm: -70, band: "ghz5", channel: 40 },
      ]),
    ];
    const [x, y] = nets[0]?.aps ?? [];
    if (!x || !y) throw new Error("fixture");
    x.angle = a1;
    y.angle = a2;
    const [m1, m2] = layoutMarkers(nets);
    if (!m1 || !m2) throw new Error("layout");
    return [m1, m2] as const;
  };

  it("bows a link between markers far apart just outside the farther of the two", () => {
    const [m1, m2] = pair(10, 150);
    const mid = curveMid(m1, linkBend(m1, m2), m2);
    expect(Math.hypot(mid.x, mid.y)).toBeCloseTo(Math.max(m1.r, m2.r) * 1.1);
  });

  it("joins neighbours with a straight line", () => {
    const [m1, m2] = pair(100, 115);
    const c = linkBend(m1, m2);
    expect(c.x).toBeCloseTo((m1.x + m2.x) / 2);
    expect(c.y).toBeCloseTo((m1.y + m2.y) / 2);
  });
});

describe("keyboard order", () => {
  it("moves clockwise and wraps around", () => {
    const markers = layoutMarkers(mockNetworks());
    const order = clockwise(markers).map((m) => m.key);
    expect(step(markers, null, 1)).toBe(order[0]);
    expect(step(markers, null, -1)).toBe(order.at(-1));
    expect(step(markers, order[0] as string, 1)).toBe(order[1]);
    expect(step(markers, order.at(-1) as string, 1)).toBe(order[0]);
    expect(step(markers, order[0] as string, -1)).toBe(order.at(-1));
    expect(step([], null, 1)).toBeNull();
  });
});
