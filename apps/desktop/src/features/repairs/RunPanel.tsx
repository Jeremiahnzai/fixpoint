import { useState } from "react";
import { CircleCheck, CircleDashed, CircleX, Loader2, MinusCircle } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { cx } from "../../lib/cx";
import { OutcomeCard } from "./OutcomeCard";
import { cancelBlockedReason, PHASE_LABEL, type RunView, type StepView } from "./repairView";

const ICON = {
  pending: CircleDashed,
  running: Loader2,
  done: CircleCheck,
  failed: CircleX,
  skipped: MinusCircle,
} as const;

const STATE_TEXT: Record<StepView["state"], string> = {
  pending: "Waiting",
  running: "In progress",
  done: "Done",
  failed: "Failed",
  skipped: "Not reached",
};

function StepRow({ step, progress }: { step: StepView; progress: RunView["progress"] }) {
  const Icon = ICON[step.state];
  const live = step.state === "running" && progress?.step === step.id ? progress : null;
  return (
    <li className="flex items-start gap-2.5">
      <Icon
        aria-hidden
        className={cx(
          "mt-0.5 size-4 shrink-0",
          step.state === "running" && "animate-spin text-accent",
          step.state === "done" && "text-ok",
          step.state === "failed" && "text-crit",
          (step.state === "pending" || step.state === "skipped") && "text-text-faint",
        )}
      />
      <div className="flex min-w-0 flex-1 flex-col gap-1">
        <span className="text-sm text-text">
          {step.title} <span className="sr-only">({STATE_TEXT[step.state]})</span>
        </span>
        {live && (
          <div className="flex items-center gap-2">
            {live.percent !== null && (
              <div
                role="progressbar"
                aria-label={step.title}
                aria-valuenow={Math.round(live.percent)}
                aria-valuemin={0}
                aria-valuemax={100}
                className="h-1.5 w-32 overflow-hidden rounded-full bg-surface-2"
              >
                <div className="h-full bg-accent" style={{ width: `${live.percent}%` }} />
              </div>
            )}
            <span className="truncate text-xs text-text-muted">{live.text}</span>
          </div>
        )}
        {step.detail && step.state !== "running" && <span className="text-xs text-text-muted">{step.detail}</span>}
      </div>
    </li>
  );
}

interface RunPanelProps {
  run: RunView;
  onAnswer: (yes: boolean) => void;
  onCancel: () => void;
  onDismiss: () => void;
}

export function RunPanel({ run, onAnswer, onCancel, onDismiss }: RunPanelProps) {
  const [showLog, setShowLog] = useState(false);
  const finished = run.result !== null;
  const actions = finished ? (
    <Button size="sm" variant="ghost" onClick={onDismiss}>
      Close
    </Button>
  ) : (
    <Button size="sm" onClick={onCancel} disabledReason={cancelBlockedReason(run)}>
      Cancel
    </Button>
  );
  return (
    <Card title={run.plan.title} actions={actions}>
      <div className="flex flex-col gap-4">
        <p aria-live="polite" className="text-xs font-medium tracking-wide text-text-muted uppercase">
          {PHASE_LABEL[run.phase]}
        </p>
        {run.decision && (
          <div role="alertdialog" aria-label="Decision needed" className="flex flex-col gap-3 rounded-md border border-warn p-3">
            <p className="text-sm text-text">{run.decision}</p>
            <div className="flex gap-2">
              <Button size="sm" variant="primary" onClick={() => onAnswer(false)}>
                Stop here
              </Button>
              <Button size="sm" onClick={() => onAnswer(true)}>
                Continue without one
              </Button>
            </div>
          </div>
        )}
        <ol aria-label="Steps" className="flex flex-col gap-2.5">
          {run.steps.map((s) => (
            <StepRow key={s.id} step={s} progress={run.progress} />
          ))}
        </ol>
        {run.result && <OutcomeCard result={run.result} />}
        <div className="flex flex-col gap-2">
          <button
            type="button"
            aria-expanded={showLog}
            onClick={() => setShowLog((v) => !v)}
            className="self-start text-xs font-medium text-text-muted hover:text-text"
          >
            {showLog ? "Hide" : "Show"} session log ({run.log.length})
          </button>
          {showLog && (
            <ol aria-label="Session log" className="max-h-48 overflow-y-auto rounded-md bg-surface-2 p-2 font-mono text-xs text-text-muted">
              {run.log.map((l, i) => (
                <li key={`${l.unixMs}-${i}`}>
                  {new Date(l.unixMs ?? 0).toLocaleTimeString()} {l.text}
                </li>
              ))}
            </ol>
          )}
        </div>
      </div>
    </Card>
  );
}
