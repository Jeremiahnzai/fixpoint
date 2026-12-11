import { describe, expect, it } from "vitest";
import { batteryStatus } from "./MetricsRow";

describe("batteryStatus", () => {
  it("describes each power state in words", () => {
    expect(batteryStatus({ charging: true, powerSource: "ac" })).toBe("Charging");
    expect(batteryStatus({ charging: false, powerSource: "ac" })).toBe("Plugged in, not charging");
    expect(batteryStatus({ charging: false, powerSource: "battery", secondsRemaining: 5400 })).toMatch(/^On battery · .+ left$/);
    expect(batteryStatus({ charging: false, powerSource: "battery", secondsRemaining: null })).toBe("On battery");
    expect(batteryStatus({ charging: false, powerSource: "unknown" })).toBe("Power source unknown");
  });
});
