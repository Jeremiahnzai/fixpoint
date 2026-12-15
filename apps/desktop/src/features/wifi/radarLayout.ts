import type { TrackedAp, WifiNetwork } from "../../lib/bindings";
import { level } from "./wifiView";

/**
 * Radar geometry, shared by the 2D radar now and the 3D one later. The honesty rules:
 * R1: distance from the centre shows signal strength in dBm (rings −40 … −90), never metres.
 * R2: the angle comes from a hash of the BSSID (stable between scans); markers are only ever
 *     nudged sideways (angle), never in or out, so the radius stays the measured signal.
 */

export const RING_DBM = [-40, -50, -60, -70, -80, -90] as const;
const STRONGEST = -40;
const WEAKEST = -90;
/** Radius of the −40 dBm ring; stronger signals sit inside it, down to MIN_R. */
const INNER = 0.14;
const MIN_R = 0.08;

/** dBm → radius in 0…1 (1 = the −90 dBm ring). Weaker than −90 sits just outside it. */
export function radiusFor(dbm: number): number {
  if (dbm >= STRONGEST) return Math.max(MIN_R, INNER - ((dbm - STRONGEST) / 20) * (INNER - MIN_R));
  const t = (STRONGEST - dbm) / (STRONGEST - WEAKEST);
  return Math.min(1.04, INNER + t * (1 - INNER));
}

export interface Marker {
  key: string;
  networkKey: string;
  ap: TrackedAp;
  /** Degrees clockwise from north, after nudging. */
  angle: number;
  r: number;
  x: number;
  y: number;
}

const toXY = (angle: number, r: number) => {
  const a = (angle * Math.PI) / 180;
  return { x: Math.sin(a) * r, y: -Math.cos(a) * r };
};

/** Shortest signed difference b − a in degrees (−180 … 180]. */
function angleDiff(a: number, b: number): number {
  const d = (((b - a) % 360) + 540) % 360 - 180;
  return d === -180 ? 180 : d;
}

/**
 * One marker per access point. Markers closer than `minGap` (in radar units) are pushed apart
 * along their ring, a few degrees at a time, so overlapping routers stay clickable. Deterministic:
 * the same scan always gives the same picture.
 */
export function layoutMarkers(networks: readonly WifiNetwork[], minGap = 0.075, rounds = 24): Marker[] {
  const markers: Marker[] = networks.flatMap((n) =>
    n.aps.map((ap) => {
      const r = radiusFor(level(ap.ap.signal));
      const angle = ap.angle ?? 0;
      return { key: ap.key, networkKey: n.key, ap, angle, r, ...toXY(angle, r) };
    }),
  );
  markers.sort((a, b) => (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
  for (let round = 0; round < rounds; round++) {
    let moved = false;
    for (let i = 0; i < markers.length; i++) {
      for (let j = i + 1; j < markers.length; j++) {
        const a = markers[i] as Marker;
        const b = markers[j] as Marker;
        const dist = Math.hypot(a.x - b.x, a.y - b.y);
        if (dist >= minGap) continue;
        // Degrees that move a marker at this radius by about the missing distance.
        const rr = Math.max(0.12, (a.r + b.r) / 2);
        const step = Math.min(12, (((minGap - dist) / rr) * 180) / Math.PI / 2 + 0.5);
        const dir = angleDiff(a.angle, b.angle) >= 0 ? 1 : -1;
        a.angle = (a.angle - dir * step + 360) % 360;
        b.angle = (b.angle + dir * step + 360) % 360;
        Object.assign(a, toXY(a.angle, a.r));
        Object.assign(b, toXY(b.angle, b.r));
        moved = true;
      }
    }
    if (!moved) break;
  }
  return markers;
}

/**
 * Lines joining access points of the same network (mesh or dual-band): a chain round the circle
 * that leaves out the widest gap, so the network is joined the short way round.
 */
export function networkLinks(markers: readonly Marker[]): [Marker, Marker][] {
  const byNet = new Map<string, Marker[]>();
  for (const m of markers) {
    if (!m.networkKey.startsWith("ssid:")) continue;
    byNet.set(m.networkKey, [...(byNet.get(m.networkKey) ?? []), m]);
  }
  const links: [Marker, Marker][] = [];
  for (const group of byNet.values()) {
    if (group.length < 2) continue;
    const sorted = [...group].sort((a, b) => a.angle - b.angle);
    const n = sorted.length;
    // Gap i runs from marker i to the next one clockwise (the last wraps round to the first).
    const gap = (i: number) => (((sorted[(i + 1) % n] as Marker).angle - (sorted[i] as Marker).angle + 360) % 360) || 360;
    let widest = n - 1;
    for (let i = 0; i < n; i++) if (gap(i) > gap(widest)) widest = i;
    for (let k = 1; k < n; k++) {
      const i = (widest + k) % n;
      links.push([sorted[i] as Marker, sorted[(i + 1) % n] as Marker]);
    }
  }
  return links;
}

/** Keyboard order: clockwise from north, then strongest first. */
export function clockwise(markers: readonly Marker[]): Marker[] {
  return [...markers].sort((a, b) => a.angle - b.angle || a.r - b.r);
}

/** The marker after/before `key` in clockwise order, wrapping around. */
export function step(markers: readonly Marker[], key: string | null, delta: 1 | -1): string | null {
  const order = clockwise(markers);
  if (order.length === 0) return null;
  const i = order.findIndex((m) => m.key === key);
  if (i < 0) return (delta === 1 ? order[0] : order[order.length - 1])?.key ?? null;
  return order[(i + delta + order.length) % order.length]?.key ?? null;
}

/**
 * The bend for a link between two markers, as a quadratic curve's control point (radar units).
 * Neighbours get a straight line. The wider apart they are round the circle, the more the line
 * bows out, until its middle sits just outside the farther of the two: a link reads as an orbit
 * and never runs through "This PC" (where it would look like a path from this computer).
 */
export function linkBend(a: Marker, b: Marker): { x: number; y: number } {
  const straight = { x: (a.x + b.x) / 2, y: (a.y + b.y) / 2 };
  const apart = Math.abs(angleDiff(a.angle, b.angle));
  const t = Math.min(1, Math.max(0, (apart - 30) / 90));
  if (t === 0) return straight;
  let dx = a.x / (a.r || 1) + b.x / (b.r || 1);
  let dy = a.y / (a.r || 1) + b.y / (b.r || 1);
  let len = Math.hypot(dx, dy);
  // Nearly opposite: go round the side, a quarter turn on from the first.
  if (len < 0.3) {
    ({ x: dx, y: dy } = toXY(a.angle + 90, 1));
    len = 1;
  }
  const out = Math.max(a.r, b.r) * 1.1;
  const m = { x: straight.x + t * ((dx / len) * out - straight.x), y: straight.y + t * ((dy / len) * out - straight.y) };
  // A quadratic's midpoint is (P1 + 2C + P2) / 4: solve for C.
  return { x: 2 * m.x - straight.x, y: 2 * m.y - straight.y };
}

/** Markers that always carry a name: the connection and the few strongest. */
const LABEL_STRONGEST = 3;

/** Which markers carry a name: the connection, the strongest few, and whatever is pointed at. */
export function labelKeys(markers: readonly Marker[], hovered: string | null, selected: string | null, focused: string | null): Set<string> {
  const keys = new Set<string>();
  const live = markers.filter((m) => !m.ap.gone).sort((a, b) => a.r - b.r);
  for (const m of live.slice(0, LABEL_STRONGEST)) keys.add(m.key);
  for (const m of markers) {
    if (m.ap.ap.connected || m.key === hovered || m.key === selected || m.key === focused) keys.add(m.key);
  }
  return keys;
}
