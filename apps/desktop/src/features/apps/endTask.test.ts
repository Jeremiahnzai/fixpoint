import { describe, expect, it } from "vitest";
import type { ProcessInfo } from "../../lib/bindings";
import { describeOutcome, endTaskPlan } from "./endTask";

const notepad: ProcessInfo = {
  pid: 42,
  name: "notepad.exe",
  description: "Notepad",
  exePath: "C:\\Windows\\notepad.exe",
  kind: "foreground",
  cpuTenths: 0,
  memoryTenthMib: 200,
  startedUnixS: 1_700_000_000,
  publisher: { kind: "value", data: "Microsoft Corporation" },
  end: { kind: "allowed" },
};

describe("endTaskPlan", () => {
  it("names the app, warns about unsaved work and never elevates", () => {
    const plan = endTaskPlan(notepad);
    expect(plan.title).toBe("End Notepad?");
    expect(plan.sideEffects.join(" ")).toMatch(/unsaved work in Notepad is lost/);
    expect(plan.steps.map((s) => s.title).join(" ")).toMatch(/isn't asked to save/);
    expect(plan.needsElevation).toBe(false);
    expect(plan.risk).toBe("medium");
  });
});

describe("describeOutcome", () => {
  it("only says ended when the backend verified it", () => {
    expect(describeOutcome("Notepad", { kind: "ended" })).toMatchObject({ tone: "ok" });
    expect(describeOutcome("Notepad", { kind: "stillRunning" }).message).toMatch(/still running/);
    expect(describeOutcome("Notepad", { kind: "accessDenied" }).tone).toBe("crit");
    expect(describeOutcome("Notepad", { kind: "refused", reason: "Part of Windows" }).message).toMatch(
      /wasn't ended: Part of Windows/,
    );
  });
});
