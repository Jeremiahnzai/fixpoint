import type {
  Finding,
  LogLine,
  Outcome,
  RepairEnd,
  RepairMessage,
  RepairOffer,
  RepairPhase,
  RepairPlan,
  RepairResult,
  StepState,
} from "../../lib/bindings";
import type { Tone } from "../../lib/status";

/** Honest outcome labels (H7). Colour always comes with the words. */
export const OUTCOME_LABEL: Record<Outcome, string> = {
  verifiedFixed: "Fixed and verified",
  improved: "Improved",
  restartRequired: "Restart required",
  failed: "Not fixed",
  unableToVerify: "Couldn't verify",
  hardwareOrVendorNeeded: "Needs the device maker",
};

export const OUTCOME_TONE: Record<Outcome, Tone> = {
  verifiedFixed: "ok",
  improved: "warn",
  restartRequired: "warn",
  failed: "crit",
  unableToVerify: "na",
  hardwareOrVendorNeeded: "warn",
};

export function endLabel(end: RepairEnd): { label: string; tone: Tone } {
  switch (end.kind) {
    case "completed":
      return { label: OUTCOME_LABEL[end.outcome], tone: OUTCOME_TONE[end.outcome] };
    case "needsAdmin":
      return { label: "Requires administrator", tone: "warn" };
    case "cancelled":
      return { label: "Cancelled", tone: "na" };
    case "notRun":
      return { label: "Not run", tone: "na" };
  }
}

export const PHASE_LABEL: Record<RepairPhase, string> = {
  proposed: "Checking the plan",
  consented: "Confirmed",
  recoveryCreated: "Recovery ready",
  running: "Repairing",
  verifying: "Checking the result",
  finished: "Finished",
};

/** The ConfirmSheet's primary button states the action (§7.5). */
export function primaryLabel(plan: RepairPlan): string {
  if (plan.rollback.kind !== "restorePoint") return plan.title;
  return `Create restore point & ${plan.title.charAt(0).toLowerCase()}${plan.title.slice(1)}`;
}

export interface StepView {
  id: string;
  title: string;
  cancelSafe: boolean;
  state: StepState | "pending";
  detail: string | null;
}

export interface RunView {
  plan: RepairPlan;
  target: string | null;
  phase: RepairPhase;
  steps: StepView[];
  progress: { step: string; percent: number | null; text: string } | null;
  log: LogLine[];
  decision: string | null;
  result: RepairResult | null;
  cancelRequested: boolean;
}

export function newRun(offer: RepairOffer): RunView {
  return {
    plan: offer.plan,
    target: offer.target ?? null,
    phase: "proposed",
    steps: offer.plan.steps.map((s) => ({ id: s.id, title: s.title, cancelSafe: s.cancelSafe, state: "pending", detail: null })),
    progress: null,
    log: [],
    decision: null,
    result: null,
    cancelRequested: false,
  };
}

/** Fold one repair message into the run. Pure, for tests. */
export function applyRepairMessage(run: RunView, msg: RepairMessage): RunView {
  switch (msg.kind) {
    case "phase":
      return { ...run, phase: msg.phase };
    case "step":
      return {
        ...run,
        steps: run.steps.map((s) => (s.id === msg.step ? { ...s, state: msg.state, detail: msg.detail ?? s.detail } : s)),
        progress: msg.state === "running" || run.progress?.step !== msg.step ? run.progress : null,
      };
    case "progress":
      return { ...run, progress: { step: msg.step, percent: msg.percent ?? null, text: msg.text } };
    case "log":
      return { ...run, log: [...run.log, msg.line] };
    case "decision":
      return { ...run, decision: msg.question };
    case "finished":
      return {
        ...run,
        phase: "finished",
        result: msg.result,
        decision: null,
        progress: null,
        // Steps never reached stay visibly unfinished rather than looking done.
        steps: run.steps.map((s) => (s.state === "running" ? { ...s, state: "skipped" } : s)),
      };
  }
}

/** Cancelling is allowed before Running, and during it only on cancel-safe steps (§6.4). */
export function canCancel(run: RunView): boolean {
  if (run.result) return false;
  if (run.phase === "proposed" || run.phase === "consented" || run.phase === "recoveryCreated") return true;
  if (run.phase !== "running") return false;
  const current = run.steps.find((s) => s.state === "running");
  return current?.cancelSafe ?? false;
}

export function cancelBlockedReason(run: RunView): string | undefined {
  if (run.result) return "The repair has finished.";
  if (run.cancelRequested) return "Stopping at the next safe point.";
  return canCancel(run) ? undefined : "This step can't be stopped safely once it has started.";
}

/** What a finding's action button does: open its repair, open a guide, or nothing (with why). */
export type FindingAction =
  | { kind: "repair"; planId: string }
  | { kind: "guide"; guideId: string }
  | { kind: "cleanup"; tab: "unused" }
  | { kind: "none"; reason: string };

export function findingAction(f: Finding): FindingAction {
  const plan = f.recommended[0];
  if (plan) return { kind: "repair", planId: plan };
  if (f.id === "apps.unused-space") return { kind: "cleanup", tab: "unused" };
  if (f.id.startsWith("restart.")) return { kind: "guide", guideId: "restart" };
  if (f.id.startsWith("devices.problem:")) return { kind: "guide", guideId: "driver-update" };
  if (f.id.startsWith("storage.low-space:")) return { kind: "guide", guideId: "storage-sense" };
  if (f.id.startsWith("storage.drive-health:")) return { kind: "guide", guideId: "back-up" };
  if (f.id.startsWith("thermal.hot:")) return { kind: "guide", guideId: "cooling" };
  return { kind: "none", reason: "FixPoint has no repair for this; the summary above says what you can do." };
}

/** Offers grouped for the Recommended column: the scan's, then the rest. */
export function groupOffers(offers: readonly RepairOffer[]): { forFindings: RepairOffer[]; others: RepairOffer[] } {
  return {
    forFindings: offers.filter((o) => o.findingId !== null),
    others: offers.filter((o) => o.findingId === null),
  };
}

/** Does `id` (a plan ID or a bare kind like `disable-startup`) point at this offer? */
export function offerMatches(offer: RepairOffer, id: string): boolean {
  return offer.plan.id === id || (!id.includes(":") && offer.plan.id.startsWith(`${id}:`));
}
