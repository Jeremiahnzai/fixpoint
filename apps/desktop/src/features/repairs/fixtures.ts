import type { Evidence, RepairGuide, RepairOffer, RepairPlan, RepairResult } from "../../lib/bindings";

export function plan(over: Partial<RepairPlan> = {}): RepairPlan {
  return {
    id: "restart-service:WlanSvc",
    title: "Start WLAN AutoConfig",
    risk: "low",
    needsElevation: true,
    prerequisites: [],
    steps: [
      { id: "read", title: "Check the service", cancelSafe: true },
      { id: "act", title: "Start (or restart) the service", cancelSafe: false },
      { id: "verify", title: "Check that it's running", cancelSafe: true },
    ],
    sideEffects: ["Anything that uses WLAN AutoConfig pauses for a few seconds."],
    restart: "none",
    rollback: { kind: "none" },
    verify: { diagnosticId: "service.running", expectation: "WLAN AutoConfig is running" },
    ...over,
  };
}

export function offer(over: Partial<RepairOffer> = {}): RepairOffer {
  return {
    plan: plan(),
    target: "WLAN AutoConfig",
    reason: "Wi-Fi can't work: a system service isn't running",
    findingId: "devices.feature:wifi",
    requiresAdmin: false,
    unavailable: null,
    ...over,
  };
}

const ev = (observed: string): Evidence => ({
  signal: "WLAN AutoConfig service",
  observed,
  threshold: null,
  durationS: null,
  source: "Service Control Manager",
});

export function result(over: Partial<RepairResult> = {}): RepairResult {
  return {
    planId: "restart-service:WlanSvc",
    title: "Start WLAN AutoConfig",
    target: "WLAN AutoConfig",
    end: { kind: "completed", outcome: "verifiedFixed" },
    summary: "Fixed and verified: WLAN AutoConfig is running.",
    before: [ev("Stopped")],
    after: [ev("Running")],
    recovery: null,
    undo: null,
    restartPending: false,
    log: [{ unixMs: 1_700_000_000_000, text: "Proposed" }],
    startedUnixMs: 1_700_000_000_000,
    durationMs: 2400,
    ...over,
  };
}

export const guides: RepairGuide[] = [
  {
    id: "restart",
    title: "Restart to finish updates",
    summary: "Some updates only take effect after a restart.",
    steps: ["Save your work.", "Open Start, select Power, then Restart."],
    whyGuided: "FixPoint never restarts your PC; you choose when.",
  },
];
