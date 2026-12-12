import { describe, expect, it } from "vitest";
import { applyDriverMessage, bytesText, CHECK_ORDER, gateLines, isDone, newCheck, stateBadge, versionLine } from "./driverView";
import { candidate, lines } from "./driverFixtures";

describe("download progress text", () => {
  it("shows only what was measured", () => {
    expect(bytesText({ done: 512 * 1024, total: null, percent: null, bytesPerS: null, etaS: null })).toBe("512 KB so far");
    expect(bytesText({ done: 1024 * 1024, total: 4 * 1024 * 1024, percent: 25, bytesPerS: null, etaS: null })).toBe("1.0 MB of 4.0 MB");
    expect(bytesText({ done: 1024 * 1024, total: 4 * 1024 * 1024, percent: 25, bytesPerS: 300 * 1024, etaS: 10.4 })).toBe(
      "1.0 MB of 4.0 MB · 300 KB/s · about 10 s left",
    );
    expect(bytesText({ done: 10, total: null, percent: null, bytesPerS: 5, etaS: null })).not.toMatch(/%|left/);
  });
});

describe("trust report", () => {
  it("always lists the eight checks in order", () => {
    const shown = gateLines([{ check: "signature", passed: false, detail: "bad" }]);
    expect(shown.map((l) => l.check)).toEqual(CHECK_ORDER);
    expect(shown.filter((l) => l.passed === null)).toHaveLength(7);
    expect(shown[7]).toMatchObject({ passed: false, detail: "bad" });
  });

  it("labels each state with text", () => {
    expect(stateBadge({ kind: "found" }).label).toBe("Not checked yet");
    expect(stateBadge({ kind: "rejected", check: "signature", reason: "x" })).toEqual({ tone: "crit", label: "Rejected" });
    expect(stateBadge({ kind: "verified" }).tone).toBe("ok");
    expect(versionLine(candidate())).toBe("1.2.3.4 → 2.0.0.0");
    expect(versionLine(candidate({ installed: null, listedVersion: null }))).toBe("Version not listed");
  });
});

describe("a running check", () => {
  it("follows the messages to the end", () => {
    let v = newCheck("d1", 0);
    v = applyDriverMessage(v, { kind: "step", text: "Downloading from Windows Update" });
    v = applyDriverMessage(v, { kind: "bytes", done: 100, total: 400, percent: 25, bytes_per_s: null, eta_s: null });
    expect(v.bytes?.percent).toBe(25);
    for (const line of lines("packageHash")) v = applyDriverMessage(v, { kind: "gate", line });
    expect(v.gate).toHaveLength(8);
    expect(isDone(v)).toBe(false);
    v = applyDriverMessage(v, { kind: "finished", candidate: candidate({ gate: lines("packageHash") }), summary: "Rejected: x" });
    expect(isDone(v)).toBe(true);
    expect(applyDriverMessage(newCheck("d1", 0), { kind: "failed", reason: "declined" }).error).toBe("declined");
  });
});
