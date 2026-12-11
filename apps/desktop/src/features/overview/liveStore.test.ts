import { describe, expect, it } from "vitest";
import type { MetricsSample } from "../../lib/bindings";
import { applySamples, SPARK_POINTS, useLive } from "./liveStore";

const NA = { kind: "notSupported", data: { reason: "No battery detected" } } as const;

function sample(t: number, cpu: number | null, used = 4e9): MetricsSample {
  return {
    tMs: t,
    cpuPercent: cpu === null ? { kind: "error", data: "PDH failed" } : { kind: "value", data: cpu },
    memory: { kind: "value", data: { usedBytes: used, totalBytes: 16e9, availableBytes: 16e9 - used } },
    storage: NA,
    battery: NA,
    network: NA,
  } as MetricsSample;
}

describe("applySamples", () => {
  const base = useLive.getState();

  it("skips unavailable readings instead of charting them as 0 (H8)", () => {
    const s = applySamples(base, [sample(1, 10), sample(2, null), sample(3, 30)], true);
    expect(s.cpu).toEqual([10, 30]);
    expect(s.memoryUsed).toHaveLength(3);
    expect(s.latest?.tMs).toBe(3);
    expect(s.status).toBe("live");
  });

  it("keeps at most one minute of points and resets on a backlog", () => {
    const many = Array.from({ length: SPARK_POINTS + 15 }, (_, i) => sample(i, i));
    const s = applySamples(base, many, true);
    expect(s.cpu).toHaveLength(SPARK_POINTS);
    expect(s.cpu[0]).toBe(15);
    const next = applySamples(s, [sample(999, 50)], false);
    expect(next.cpu.at(-1)).toBe(50);
    expect(applySamples(next, [], true).cpu).toEqual([]);
  });
});
