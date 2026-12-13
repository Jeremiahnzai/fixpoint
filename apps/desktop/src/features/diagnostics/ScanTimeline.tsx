import { Check, Info } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ProgressRow } from "../../components/ui/ProgressRow";
import { isScanning, useScan, type StageInfo } from "../../app/stores/scan";
import type { ScanKind, ScanStage } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { currentStage, KIND_LABEL, PLANNED_STAGES, plural, stageLabel } from "./scanView";
import { ScanButtons } from "./ScanButtons";

/** Stepper node. Each state is its own element, so a node pops in when its stage changes state. */
function StageDot({ info }: { info: StageInfo | undefined }) {
  if (info?.state === "done") {
    return (
      <span key="done" className="fp-pop flex size-5 items-center justify-center rounded-full bg-ok text-bg shadow-[0_0_10px_color-mix(in_oklch,var(--ok)_45%,transparent)]">
        <Check aria-hidden className="size-3" strokeWidth={3.5} />
      </span>
    );
  }
  if (info?.state === "running") {
    return (
      <span key="running" aria-hidden className="fp-pop relative flex size-5 items-center justify-center">
        <span className="absolute inset-0 animate-[fp-halo_1.4s_var(--ease)_infinite] rounded-full bg-accent" />
        <span className="relative size-2.5 rounded-full bg-accent shadow-[0_0_8px_var(--accent-glow)]" />
      </span>
    );
  }
  return (
    <span aria-hidden className="flex size-5 items-center justify-center">
      <span className={cx("size-2.5 rounded-full border-2", info?.state === "stopped" ? "border-na bg-na" : "border-border-strong")} />
    </span>
  );
}

const STATE_TEXT = { pending: "Waiting", running: "Running", done: "Done", stopped: "Stopped" } as const;

function StageList({ order, kind }: { order: readonly ScanStage[]; kind: ScanKind | null }) {
  const stages = useScan((s) => s.stages);
  return (
    <ol className="flex flex-col">
      {order.map((stage, i) => {
        const info = stages[stage];
        const done = info?.state === "done";
        return (
          <li key={stage} className="flex gap-3">
            <div className="flex w-5 flex-col items-center">
              <StageDot info={info} />
              {i < order.length - 1 && (
                <span aria-hidden className={cx("my-1 w-px flex-1", done ? "bg-ok/50" : "bg-border")} />
              )}
            </div>
            <div className="flex min-w-0 flex-1 flex-col gap-0.5 pb-4">
              <div className="flex items-baseline justify-between gap-3">
                <span className={cx("text-sm", info?.state === "running" ? "font-medium text-text" : done ? "text-text" : "text-text-muted")}>
                  {stageLabel(stage, kind)}
                </span>
                <span className="shrink-0 text-xs whitespace-nowrap text-text-faint">{info ? STATE_TEXT[info.state] : "Not run"}</span>
              </div>
              {info?.note && (
                <p className="flex gap-1 text-xs text-text-muted">
                  <Info aria-hidden className="mt-0.5 size-3 shrink-0 text-na" />
                  {info.note}
                </p>
              )}
            </div>
          </li>
        );
      })}
    </ol>
  );
}

function Summary() {
  const { phase, kind, elapsedMs, findings, error } = useScan();
  const label = kind ? KIND_LABEL[kind] : "Scan";
  const text =
    phase === "finished"
      ? `${label} finished in ${Math.round(elapsedMs / 1000)} s with ${plural(findings.length, "finding")}.`
      : phase === "cancelled"
        ? `${label} cancelled. The results below are incomplete.`
        : phase === "failed"
          ? `${label} couldn't run: ${error ?? "unknown error"}`
          : null;
  if (!text) return null;
  return (
    <p role="status" className={cx("text-sm", phase === "failed" ? "text-crit" : "text-text-muted")}>
      {text}
    </p>
  );
}

export function ScanTimeline() {
  const { phase, kind, stageOrder, stages, percent, elapsedMs, findings } = useScan();
  const cancel = useScan((s) => s.cancel);
  const running = isScanning(phase);
  const stage = currentStage(stageOrder, stages);
  const order = stageOrder.length > 0 ? stageOrder : PLANNED_STAGES;

  return (
    <Card title="Scan timeline" actions={<ScanButtons size="sm" />}>
      <div className="flex flex-col gap-4">
        {running && (
          <div className="rounded-md border border-border bg-surface-2/50 p-3">
          <ProgressRow
            stage={stage ? stageLabel(stage, kind) : "Starting"}
            percent={phase === "starting" ? null : percent}
            elapsedS={elapsedMs / 1000}
            counter={`${plural(findings.length, "finding")} so far`}
          />
          </div>
        )}
        <Summary />
        <StageList order={order} kind={kind} />
        <Button
          size="sm"
          className="self-start"
          onClick={() => void cancel()}
          disabledReason={running ? undefined : "No scan is running."}
        >
          Cancel scan
        </Button>
      </div>
    </Card>
  );
}
