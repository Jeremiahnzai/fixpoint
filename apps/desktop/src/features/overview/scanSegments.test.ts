import { describe, expect, it } from "vitest";
import { scanSegments } from "./HealthSummary";

describe("scanSegments", () => {
  it("lights a category only once the stage that checks it is done, and never grades mid-scan", () => {
    const segs = scanSegments({
      storage: { state: "done", note: null },
      performance: { state: "running", note: null },
    });
    const by = Object.fromEntries(segs.map((s) => [s.id, s.scan]));
    expect(by.storage).toBe("checked");
    expect(by.memory).toBe("pending");
    expect(by.driversDevices).toBe("pending");
    expect(segs.every((s) => s.grade === null)).toBe(true);
    expect(segs).toHaveLength(7);
  });
});
