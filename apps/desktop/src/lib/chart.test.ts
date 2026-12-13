import { describe, expect, it } from "vitest";
import { smoothPath } from "./chart";

/** Control-point y values of every segment. */
const controlYs = (d: string) =>
  [...d.matchAll(/C([\d.-]+),([\d.-]+),([\d.-]+),([\d.-]+),/g)].flatMap((c) => [Number(c[2]), Number(c[4])]);

describe("smoothPath", () => {
  it("draws nothing for fewer than two points", () => {
    expect(smoothPath([])).toBe("");
    expect(smoothPath([[0, 5]])).toBe("");
  });

  it("starts at the first point and ends at the last", () => {
    const d = smoothPath([[0, 10], [50, 20], [100, 5]]);
    expect(d.startsWith("M0.00,10.00")).toBe(true);
    expect(d.endsWith("100.00,5.00")).toBe(true);
  });

  it("never overshoots: a flat run stays flat and control points stay within the data range", () => {
    const flat = controlYs(smoothPath([[0, 10], [10, 10], [20, 10]]));
    expect(flat.every((y) => y === 10)).toBe(true);
    const ys = controlYs(smoothPath([[0, 0], [10, 30], [20, 30], [30, 2], [40, 0]]));
    expect(Math.max(...ys)).toBeLessThanOrEqual(30);
    expect(Math.min(...ys)).toBeGreaterThanOrEqual(0);
  });
});
