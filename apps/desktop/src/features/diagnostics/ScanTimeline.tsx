import { Check, Info } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { ProgressRow } from "../../components/ui/ProgressRow";
import { isScanning, useScan, type StageInfo } from "../../app/stores/scan";
import type { ScanKind, ScanStage } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { currentStage, KIND_LABEL, PLANNED_STAGES, plural, stageLabel } from "./scanView";
import { ScanButtons } from "./ScanButtons";

function StageDot({ info }: { info: StageInfo | undefined }) {
  if (info?.state === "done") {
    return (
      <span className="flex size-4 items-center justify-center rounded-full bg-ok/15 text-ok">
        <Check aria-hidden className="size-3" strokeWidth={3} />
      </span>
    );
  }
  return (
    <span
      aria-hidden
      className={cx(
        "mt-0.5 size-3 rounded-full border-2",
        info?.state === "running" ? "border-accent bg-accent" : info?.state === "stopped" ? "border-na bg-na" : "border-na bg-transparent",
      )}
    />
  );
}

const STATE_TEXT = { pending: "Waiting", running: "Running", done: "Done", stopped: "Stopped" } as const;

function StageList({ order, kind }: { order: readonly ScanStage[]; kind: ScanKind | null }) {
  const stages = useScan((s) => s.stages);
  return (
    <ol className="flex flex-col">
      {order.map((stage, i) => {
        const info = stages[stage];
        return (
          <li key={stage} className="flex gap-3">
            <div className="flex w-4 flex-col items-center">
              <StageDot info={info} />
              {i < order.length - 1 && <span aria-hidden className="my-1 w-px flex-1 bg-border" />}
            </div>
            <div className="flex flex-1 flex-col gap-0.5 pb-4">
              <div className="flex items-baseline justify-between gap-2">
                <span className={cx("text-sm", info?.state === "running" ? "font-medium text-text" : "text-text-muted")}>
                  {stageLabel(stage, kind)}
                </span>
                <span className="text-xs text-text-faint">{info ? STATE_TEXT[info.state] : "Not run"}</span>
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
          <ProgressRow
            stage={stage ? stageLabel(stage, kind) : "Starting"}
            percent={phase === "starting" ? null : percent}
            elapsedS={elapsedMs / 1000}
            counter={`${plural(findings.length, "finding")} so far`}
          />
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
