import { describe, expect, it } from "vitest";
import type { Finding } from "../../lib/bindings";
import { offer, plan, result } from "./fixtures";
import {
  applyRepairMessage,
  canCancel,
  cancelBlockedReason,
  endLabel,
  findingAction,
  groupOffers,
  newRun,
  offerMatches,
  primaryLabel,
} from "./repairView";

const finding = (over: Partial<Finding>): Finding => ({
  id: "x",
  category: "performance",
  title: "t",
  plainSummary: "",
  technicalDetail: "",
  severity: "low",
  confidence: 0.8,
  priority: 0.5,
  evidence: [],
  impact: "",
  recommended: [],
  actionKind: "manual",
  ...over,
});

describe("repair runs", () => {
  it("folds messages into steps, progress, decisions and the result", () => {
    let run = newRun(offer());
    run = applyRepairMessage(run, { kind: "phase", phase: "running" });
    run = applyRepairMessage(run, { kind: "step", step: "act", state: "running", detail: null });
    run = applyRepairMessage(run, { kind: "progress", step: "act", percent: 40, text: "Starting" });
    expect(run.progress).toEqual({ step: "act", percent: 40, text: "Starting" });
    run = applyRepairMessage(run, { kind: "decision", question: "Continue?" });
    expect(run.decision).toBe("Continue?");
    run = applyRepairMessage(run, { kind: "log", line: { unixMs: 1, text: "hello" } });
    run = applyRepairMessage(run, { kind: "finished", result: result() });
    expect(run.phase).toBe("finished");
    expect(run.decision).toBeNull();
    expect(run.steps.find((s) => s.id === "act")?.state).toBe("skipped");
    expect(run.log.map((l) => l.text)).toEqual(["hello"]);
  });

  it("allows cancelling before running, and during it only on cancel-safe steps", () => {
    let run = newRun(offer());
    expect(canCancel(run)).toBe(true);
    run = applyRepairMessage(run, { kind: "phase", phase: "running" });
    run = applyRepairMessage(run, { kind: "step", step: "act", state: "running", detail: null });
    expect(canCancel(run)).toBe(false);
    expect(cancelBlockedReason(run)).toMatch(/can't be stopped safely/);
    run = applyRepairMessage(run, { kind: "step", step: "act", state: "done", detail: null });
    run = applyRepairMessage(run, { kind: "step", step: "verify", state: "running", detail: null });
    run = applyRepairMessage(run, { kind: "phase", phase: "verifying" });
    expect(canCancel(run)).toBe(false);
  });

  it("labels every ending honestly", () => {
    expect(endLabel({ kind: "completed", outcome: "verifiedFixed" })).toEqual({ label: "Fixed and verified", tone: "ok" });
    expect(endLabel({ kind: "completed", outcome: "unableToVerify" }).label).toBe("Couldn't verify");
    expect(endLabel({ kind: "needsAdmin", reason: "x" }).label).toBe("Requires administrator");
    expect(endLabel({ kind: "cancelled", reason: "x" }).label).toBe("Cancelled");
  });

  it("names the action on the confirm button, restore point first when there is one", () => {
    expect(primaryLabel(plan())).toBe("Start WLAN AutoConfig");
    const sfc = plan({ title: "Repair Windows system files", rollback: { kind: "restorePoint" } });
    expect(primaryLabel(sfc)).toBe("Create restore point & repair Windows system files");
  });
});

describe("finding actions and offers", () => {
  it("opens a repair, a guide, or explains why there's nothing to do", () => {
    expect(findingAction(finding({ recommended: ["cleanup"] }))).toEqual({ kind: "repair", planId: "cleanup" });
    expect(findingAction(finding({ id: "restart.pending" }))).toEqual({ kind: "guide", guideId: "restart" });
    expect(findingAction(finding({ id: "apps.unused-space" }))).toEqual({ kind: "cleanup", tab: "unused" });
    expect(findingAction(finding({ id: "storage.drive-health:intelssd0" }))).toEqual({ kind: "guide", guideId: "back-up" });
    expect(findingAction(finding({ id: "thermal.hot:acpizonecpuz" }))).toEqual({ kind: "guide", guideId: "cooling" });
    expect(findingAction(finding({ id: "cpu.sustained" })).kind).toBe("none");
  });

  it("matches bare kinds to targeted offers and groups by finding", () => {
    const startup = offer({ plan: plan({ id: "disable-startup:s1" }), findingId: null });
    expect(offerMatches(startup, "disable-startup")).toBe(true);
    expect(offerMatches(startup, "disable-startup:s2")).toBe(false);
    expect(offerMatches(offer(), "restart-service:WlanSvc")).toBe(true);
    const g = groupOffers([offer(), startup]);
    expect(g.forFindings).toHaveLength(1);
    expect(g.others).toHaveLength(1);
  });
});
