import type { EndOutcome, ProcessInfo, RepairPlan } from "../../lib/bindings";
import { displayName } from "./processView";

/** The confirmation names the app and warns about unsaved work (H6). Never elevated (H2). */
export function endTaskPlan(p: ProcessInfo): RepairPlan {
  const name = displayName(p);
  return {
    id: `end-task-${p.pid}`,
    title: `End ${name}?`,
    risk: "medium",
    needsElevation: false,
    prerequisites: [],
    steps: [
      { id: "check", title: `Check that ${name} is still the same program (process ${p.pid})`, cancelSafe: true },
      { id: "close", title: `Ask ${name} to close, then stop it if it doesn't`, cancelSafe: false },
    ],
    sideEffects: [`Any unsaved work in ${name} is lost.`],
    restart: "none",
    rollback: { kind: "manual", instructions: `Open ${name} again. Work that wasn't saved can't be recovered.` },
    verify: { diagnosticId: "process.running", expectation: `${name} is no longer running` },
  };
}

export interface EndResult {
  tone: "ok" | "warn" | "crit";
  message: string;
}

/** What to tell the user. "Ended" is only said once the process is verified gone (H7). */
export function describeOutcome(name: string, outcome: EndOutcome): EndResult {
  switch (outcome.kind) {
    case "ended":
      return { tone: "ok", message: `${name} was ended. It's no longer running.` };
    case "notRunning":
      return { tone: "ok", message: `${name} had already closed.` };
    case "refused":
      return { tone: "warn", message: `${name} wasn't ended: ${outcome.reason}` };
    case "accessDenied":
      return {
        tone: "crit",
        message: `Windows didn't let FixPoint end ${name}. It may belong to another user or run with higher permissions.`,
      };
    case "stillRunning":
      return { tone: "warn", message: `${name} is still running. It may be waiting for you to save or close a dialog.` };
  }
}
