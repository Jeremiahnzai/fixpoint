import { useState } from "react";
import { History } from "lucide-react";
import type { RepairResult } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { EmptyState } from "../../components/ui/EmptyState";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { OutcomeCard } from "./OutcomeCard";
import { endLabel } from "./repairView";

interface HistoryListProps {
  history: readonly RepairResult[];
  busyReason: string | undefined;
  onUndo: (r: RepairResult) => void;
}

/** This session's repairs, newest first. Memory only (H1). */
export function HistoryList({ history, busyReason, onUndo }: HistoryListProps) {
  const [open, setOpen] = useState<number | null>(null);
  if (history.length === 0) {
    return <EmptyState icon={History} message="Repairs from this session are listed here with their outcome." />;
  }
  return (
    <ul className="flex flex-col gap-3">
      {history.map((r, i) => {
        const { label, tone } = endLabel(r.end);
        const key = `${r.planId}-${r.startedUnixMs}`;
        return (
          <li key={key} className="flex flex-col gap-2 rounded-md border border-border bg-surface-2/40 p-3.5">
            <div className="flex flex-wrap items-start justify-between gap-2">
              <span className="text-sm font-medium text-text">{r.title}</span>
              <StatusBadge tone={tone} label={label} />
            </div>
            <span className="text-xs text-text-faint">{new Date(r.startedUnixMs ?? 0).toLocaleTimeString()}</span>
            <div className="flex flex-wrap gap-2">
              <Button size="sm" variant="ghost" aria-expanded={open === i} onClick={() => setOpen(open === i ? null : i)}>
                {open === i ? "Hide details" : "Before and after"}
              </Button>
              {r.undo && (
                <Button size="sm" onClick={() => onUndo(r)} disabledReason={busyReason}>
                  Undo
                </Button>
              )}
            </div>
            {open === i && <OutcomeCard result={r} />}
          </li>
        );
      })}
    </ul>
  );
}
