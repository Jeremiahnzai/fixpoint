import { memo } from "react";
import type { ProcessInfo, ProcessKind } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { cx } from "../../lib/cx";
import type { Tone } from "../../lib/status";
import { Button } from "../../components/ui/Button";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { AppIcon } from "./AppIcon";
import { KIND_LABEL, cpuText, displayName, memoryText, startedText } from "./processView";

/** Shared by the header and the rows so columns line up. */
export const ROW_GRID =
  "grid grid-cols-[minmax(0,1fr)_6.5rem_8rem_5.5rem_5.5rem_minmax(0,0.6fr)_6rem] items-center gap-3 px-3";
export const ROW_HEIGHT = 40;

const KIND_TONE: Record<ProcessKind, Tone> = { foreground: "accent", background: "ok", user: "ok", system: "na" };

function Missing({ reason }: { reason: string }) {
  return (
    <span className="text-text-faint" title={reason}>
      <span aria-hidden>—</span>
      <span className="sr-only">Not available: {reason}</span>
    </span>
  );
}

interface ProcessRowProps {
  p: ProcessInfo;
  index: number;
  /** Top offset in px inside the virtual list. A number, so `memo` can skip unchanged rows. */
  top: number;
  onEnd: (p: ProcessInfo) => void;
}

export const ProcessRow = memo(function ProcessRow({ p, index, top, onEnd }: ProcessRowProps) {
  const system = p.kind === "system";
  const publisher = valueOf(p.publisher);
  const started = startedText(p.startedUnixS);
  const cpuShare = Math.min(1, p.cpuTenths / 1000);
  return (
    <div
      role="row"
      aria-rowindex={index + 2}
      style={{ height: ROW_HEIGHT, transform: `translateY(${top}px)` }}
      className={cx(ROW_GRID, "absolute inset-x-0 top-0 rounded-sm border-b border-border/50 text-sm hover:bg-surface-2/60", system && "text-text-faint")}
    >
      <div role="cell" className="flex min-w-0 items-center gap-2">
        <span className="flex size-7 shrink-0 items-center justify-center rounded-sm border border-border bg-surface-2">
          <AppIcon path={p.exePath} kind={p.kind} />
        </span>
        <span className={cx("truncate", !system && "font-medium text-text")}>{displayName(p)}</span>
        {p.description && <span className="hidden truncate text-xs text-text-faint lg:inline">{p.name}</span>}
      </div>
      <div role="cell">
        <StatusBadge tone={KIND_TONE[p.kind]} label={KIND_LABEL[p.kind]} />
      </div>
      <div role="cell" className="flex items-center gap-2">
        <span className="w-12 text-right tabular-nums">{cpuText(p.cpuTenths)}</span>
        <span aria-hidden className="h-1.5 flex-1 overflow-hidden rounded-full bg-surface-2">
          <span
            className={cx("block h-full min-w-0.5 rounded-full", cpuShare >= 0.5 ? "bg-warn" : "bg-accent", system && "opacity-60")}
            style={{ width: `${cpuShare * 100}%` }}
          />
        </span>
      </div>
      <div role="cell" className="text-right tabular-nums">
        {p.memoryTenthMib > 0 ? memoryText(p.memoryTenthMib) : <Missing reason="Memory isn't reported for this process" />}
      </div>
      <div role="cell" className="tabular-nums">
        {started ?? <Missing reason="Start time not reported" />}
      </div>
      <div role="cell" className="truncate">
        {publisher ?? <Missing reason={unavailableReason(p.publisher) ?? NOT_AVAILABLE_LABEL} />}
      </div>
      <div role="cell" className="flex justify-end">
        {system ? null : p.end.kind === "allowed" ? (
          <Button size="sm" variant="ghost" onClick={() => onEnd(p)} aria-label={`End task: ${displayName(p)}`}>
            End task
          </Button>
        ) : (
          <Button size="sm" variant="ghost" disabledReason={p.end.reason}>
            End task
          </Button>
        )}
      </div>
    </div>
  );
});
