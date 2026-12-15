import { describe, expect, it } from "vitest";
import { SWEEP_SPAN, WORLD_R, advanceSweep, circlePoints, frameRate, pingProgress, sweepFan, toWorld } from "./sceneMath";

describe("toWorld", () => {
  it("matches the 2D radar seen from above: north is −Z, east is +X", () => {
    expect(toWorld(0, -1)).toEqual([0, 0, -WORLD_R]);
    expect(toWorld(1, 0, 2)).toEqual([WORLD_R, 2, 0]);
  });
});

describe("pingProgress", () => {
  it("pings just after the sweep passes a marker, then stays quiet until the next turn", () => {
    expect(pingProgress(90, 90)).toBe(0);
    expect(pingProgress(100, 90)).toBeGreaterThan(0);
    expect(pingProgress(100, 90)).toBeLessThan(1);
    expect(pingProgress(80, 90)).toBeNull();
    expect(pingProgress(200, 90)).toBeNull();
    // Across north.
    expect(pingProgress(5, 355)).not.toBeNull();
  });
});

describe("advanceSweep", () => {
  it("turns once every 4 s, and never jumps more than 0.1 s after a pause", () => {
    expect(advanceSweep(0, 1)).toBeCloseTo(9);
    expect(advanceSweep(0, 0.05)).toBeCloseTo(4.5);
    expect(advanceSweep(355, 0.1)).toBeCloseTo(4);
    expect(advanceSweep(10, -1)).toBe(10);
  });
});

describe("frameRate", () => {
  it("draws nothing hidden or idle, 30 for the sweep, 60 while the camera moves", () => {
    expect(frameRate({ visible: false, ambient: true, interacting: true, still: false })).toBe(0);
    expect(frameRate({ visible: true, ambient: false, interacting: false, still: false })).toBe(0);
    expect(frameRate({ visible: true, ambient: true, interacting: false, still: true })).toBe(0);
    expect(frameRate({ visible: true, ambient: true, interacting: false, still: false })).toBe(30);
    expect(frameRate({ visible: true, ambient: false, interacting: true, still: true })).toBe(60);
  });
});

describe("sweepFan", () => {
  it("spans 40° up to north, fading in from the trailing edge", () => {
    const segments = 8;
    const { positions, t } = sweepFan(10, segments);
    expect(positions).toHaveLength(segments * 9);
    expect(t).toHaveLength(segments * 3);
    // The last triangle's outer corner is due north; the first one's is 40° anticlockwise of it.
    const last = (segments - 1) * 9;
    expect(positions[last + 6]).toBeCloseTo(0);
    expect(positions[last + 8]).toBeCloseTo(-10);
    const a = Math.atan2(positions[3] as number, -(positions[5] as number)) * (180 / Math.PI);
    expect(a).toBeCloseTo(-SWEEP_SPAN);
    expect(Math.min(...t)).toBe(0);
    expect(Math.max(...t)).toBe(1);
  });
});

describe("circlePoints", () => {
  it("closes the circle", () => {
    const p = circlePoints(3, 12, 0.5);
    expect(p).toHaveLength(13 * 3);
    for (let i = 0; i < 3; i++) expect(p[36 + i]).toBeCloseTo(p[i] as number);
    expect(p[1]).toBe(0.5);
  });
});
