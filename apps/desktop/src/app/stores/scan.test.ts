import { describe, expect, it } from "vitest";
import { finding, report } from "../../features/diagnostics/fixtures";
import { IDLE, applyScanMessage, isScanning, type ScanState } from "./scan";

const started: ScanState = applyScanMessage(IDLE, {
  kind: "started",
  scan: "quick",
  stages: ["systemInfo", "performance", "scoring"],
  expectedMs: 12_000,
});

describe("applyScanMessage", () => {
  it("starts with every planned stage pending and clears the last scan's findings", () => {
    const before = { ...IDLE, findings: [finding()], error: "old" };
    const s = applyScanMessage(before, { kind: "started", scan: "full", stages: ["storage"], expectedMs: 33_000 });
    expect(s.phase).toBe("running");
    expect(s.kind).toBe("full");
    expect(s.stages).toEqual({ storage: { state: "pending", note: null } });
    expect(s.findings).toEqual([]);
    expect(s.error).toBeNull();
  });

  it("tracks stage progress and keeps a stage's note", () => {
    let s = applyScanMessage(started, { kind: "stageStarted", stage: "systemInfo" });
    expect(s.stages.systemInfo?.state).toBe("running");
    s = applyScanMessage(s, { kind: "stageDone", stage: "systemInfo", note: "Power mode isn't readable here." });
    expect(s.stages.systemInfo).toEqual({ state: "done", note: "Power mode isn't readable here." });
    s = applyScanMessage(s, { kind: "progress", elapsedMs: 4000, percent: 40 });
    expect(s.percent).toBe(40);
    expect(s.elapsedMs).toBe(4000);
  });

  it("streams findings in arrival order", () => {
    const a = finding({ id: "a" });
    const b = finding({ id: "b" });
    const s = [a, b].reduce((acc, f) => applyScanMessage(acc, { kind: "finding", finding: f }), started);
    expect(s.findings.map((f) => f.id)).toEqual(["a", "b"]);
  });

  it("takes the report's findings as final on finish", () => {
    const r = report({ findings: [finding({ id: "final" })] });
    const s = applyScanMessage(started, { kind: "finished", report: r });
    expect(s.phase).toBe("finished");
    expect(s.percent).toBe(100);
    expect(s.elapsedMs).toBe(r.durationMs);
    expect(s.findings.map((f) => f.id)).toEqual(["final"]);
    expect(s.report).toBe(r);
  });

  it("keeps the previous report when a scan is cancelled or fails", () => {
    const r = report();
    const withReport = { ...started, report: r };
    expect(applyScanMessage(withReport, { kind: "cancelled" })).toMatchObject({ phase: "cancelled", report: r });
    expect(applyScanMessage(withReport, { kind: "failed", reason: "boom" })).toMatchObject({
      phase: "failed",
      error: "boom",
      report: r,
    });
  });
});

describe("isScanning", () => {
  it("is true only while starting or running", () => {
    expect(isScanning("starting")).toBe(true);
    expect(isScanning("running")).toBe(true);
    for (const p of ["idle", "finished", "cancelled", "failed"] as const) expect(isScanning(p)).toBe(false);
  });
});

describe("stopping", () => {
  it("marks the running stage as stopped when a scan is cancelled or fails", () => {
    const running = applyScanMessage(
      applyScanMessage(started, { kind: "stageDone", stage: "systemInfo", note: null }),
      { kind: "stageStarted", stage: "performance" },
    );
    for (const msg of [{ kind: "cancelled" }, { kind: "failed", reason: "x" }] as const) {
      const s = applyScanMessage(running, msg);
      expect(s.stages.performance?.state).toBe("stopped");
      expect(s.stages.systemInfo?.state).toBe("done");
      expect(s.stages.scoring?.state).toBe("pending");
    }
  });
});
