import type { Marker } from "../radarLayout";

/** Radar units (0–1, −90 dBm = 1) to world units. */
export const WORLD_R = 10;
/** Markers float this high above the disc, on a thin stem to the spot that shows their signal. */
export const MARKER_H = 0.9;
/** One turn of the sweep, in seconds (as in 2D). */
export const SWEEP_S = 4;
/** The sweep's width, in degrees. */
export const SWEEP_SPAN = 40;
/** A ping lasts this share of a turn after the sweep passes. */
const PING_SHARE = 0.24;

/**
 * Where a radar point sits in the scene: the disc is the XZ plane, north is −Z, east is +X, so the
 * picture matches the 2D radar seen from above.
 */
export function toWorld(x: number, y: number, h = 0): [number, number, number] {
  return [x * WORLD_R, h, y * WORLD_R];
}

export const markerWorld = (m: Marker): [number, number, number] => toWorld(m.x, m.y, MARKER_H);

/** 0…1 through a marker's ping after the sweep's leading edge passed it, or null between pings. */
export function pingProgress(sweepDeg: number, markerDeg: number): number | null {
  const behind = (((sweepDeg - markerDeg) % 360) + 360) % 360;
  const p = behind / (360 * PING_SHARE);
  return p < 1 ? p : null;
}

/** The sweep's angle after `dt` seconds. A long gap (after a pause) never jumps more than 0.1 s. */
export function advanceSweep(deg: number, dt: number): number {
  return (deg + (Math.min(Math.max(dt, 0), 0.1) * 360) / SWEEP_S) % 360;
}

/**
 * Frames per second the 3D radar asks for (§3): none while hidden, scrolled away or with ambient
 * motion paused; 60 while someone drags, zooms or the camera settles; 30 for the sweep; none when
 * nothing moves (Reduce motion forced into 3D). A still scene redraws only when something changes.
 */
export function frameRate(s: { visible: boolean; ambient: boolean; interacting: boolean; still: boolean }): 0 | 30 | 60 {
  if (!s.visible) return 0;
  if (s.interacting) return 60;
  if (!s.ambient || s.still) return 0;
  return 30;
}

/**
 * The sweep as triangles fanned from the centre, from 40° behind north up to north (clockwise),
 * with `t` running 0 → 1 from the trailing edge to the leading one for the fade.
 */
export function sweepFan(radius: number, segments = 24): { positions: Float32Array; t: Float32Array } {
  const positions = new Float32Array(segments * 9);
  const t = new Float32Array(segments * 3);
  const at = (deg: number): [number, number] => {
    const a = (deg * Math.PI) / 180;
    return [Math.sin(a) * radius, -Math.cos(a) * radius];
  };
  for (let i = 0; i < segments; i++) {
    const t0 = i / segments;
    const t1 = (i + 1) / segments;
    const [x0, z0] = at(-SWEEP_SPAN + SWEEP_SPAN * t0);
    const [x1, z1] = at(-SWEEP_SPAN + SWEEP_SPAN * t1);
    positions.set([0, 0, 0, x0, 0, z0, x1, 0, z1], i * 9);
    t.set([(t0 + t1) / 2, t0, t1], i * 3);
  }
  return { positions, t };
}

/** A rectangle on screen, in CSS pixels. */
export interface ScreenRect {
  left: number;
  top: number;
  right: number;
  bottom: number;
}

/** A label hanging above its point: (x, y) is the middle of its bottom edge, in CSS pixels. */
export interface LabelBox {
  id: string;
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Space kept between labels, in CSS pixels. */
export const LABEL_GAP = 3;

export function labelRect(b: LabelBox, lift = 0): ScreenRect {
  const bottom = b.y - lift;
  return { left: b.x - b.w / 2, top: bottom - b.h, right: b.x + b.w / 2, bottom };
}

/** Whether two rectangles come closer than `gap`. */
export function overlaps(a: ScreenRect, b: ScreenRect, gap = 0): boolean {
  return a.left < b.right + gap && b.left < a.right + gap && a.top < b.bottom + gap && b.top < a.bottom + gap;
}

/**
 * Keeps labels from covering each other. The label lowest on screen (nearest the camera) stays where
 * it belongs; one that would cover a label already placed, or anything in `keepClear`, moves straight
 * up until it fits. It stays above its own marker, so a line can join them. Returns each label's lift
 * in pixels (0 = not moved).
 */
export function liftLabels(boxes: readonly LabelBox[], keepClear: readonly ScreenRect[] = [], gap = LABEL_GAP): Map<string, number> {
  const placed: ScreenRect[] = [...keepClear];
  const lifts = new Map<string, number>();
  const order = [...boxes].sort((a, b) => b.y - a.y || (a.id < b.id ? -1 : a.id > b.id ? 1 : 0));
  for (const b of order) {
    let lift = 0;
    let rect = labelRect(b, lift);
    // Each move puts the label just above what it hit, so it can hit each placed rectangle once at most.
    for (let tries = 0; tries <= placed.length; tries++) {
      const hit = placed.find((p) => overlaps(rect, p, gap));
      if (!hit) break;
      lift = b.y - hit.top + gap;
      rect = labelRect(b, lift);
    }
    placed.push(rect);
    lifts.set(b.id, lift);
  }
  return lifts;
}

/** Points round a circle on the disc (for rings), `segments + 1` points so it closes. */
export function circlePoints(radius: number, segments = 96, y = 0): Float32Array {
  const out = new Float32Array((segments + 1) * 3);
  for (let i = 0; i <= segments; i++) {
    const a = (i / segments) * Math.PI * 2;
    out.set([Math.sin(a) * radius, y, -Math.cos(a) * radius], i * 3);
  }
  return out;
}
