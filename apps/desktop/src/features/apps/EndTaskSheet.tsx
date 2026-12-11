import { useState } from "react";
import { commands, type ProcessInfo } from "../../lib/bindings";
import { ConfirmSheet } from "../../components/ui/ConfirmSheet";
import { displayName } from "./processView";
import { describeOutcome, endTaskPlan, type EndResult } from "./endTask";

interface EndTaskSheetProps {
  target: ProcessInfo | null;
  onClose: () => void;
  onResult: (result: EndResult) => void;
}

/** Nothing is ended until the user presses the button that names the app (H6). */
export function EndTaskSheet({ target, onClose, onResult }: EndTaskSheetProps) {
  const [busy, setBusy] = useState(false);
  if (!target) return null;
  const name = displayName(target);

  const confirm = () => {
    if (busy) return;
    setBusy(true);
    commands
      .endProcess(target.pid, target.startedUnixS ?? null)
      .then((outcome) => onResult(describeOutcome(name, outcome)))
      .catch((e: unknown) => onResult({ tone: "crit", message: `Couldn't end ${name}: ${String(e)}` }))
      .finally(() => {
        setBusy(false);
        onClose();
      });
  };

  return (
    <ConfirmSheet
      open
      onOpenChange={(open) => !open && !busy && onClose()}
      plan={endTaskPlan(target)}
      reason={`${name} will be closed. If it has unsaved work, save it first. FixPoint never ends Windows system processes or itself.`}
      primaryLabel={busy ? `Ending ${name}…` : `End ${name}`}
      onConfirm={confirm}
    />
  );
}
