import { Download, Wrench } from "lucide-react";
import type { DriverCandidate } from "../../lib/bindings";
import { hrefFor } from "../../app/router";
import { Button } from "../../components/ui/Button";
import { ProgressRow } from "../../components/ui/ProgressRow";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { useRepairs } from "../repairs/repairsStore";
import { bytesText, formatBytes, isDone, stateBadge, versionLine, type CheckView } from "./driverView";
import { GateReport } from "./GateReport";
import { useElapsedS } from "./useElapsed";

interface CandidateRowProps {
  candidate: DriverCandidate;
  /** The download & check for this candidate, if it's the running or last one. */
  check: CheckView | null;
  /** Why "Download & check" can't start now, if so. */
  busyReason: string | undefined;
  onCheck: (key: string) => void;
}

function CheckProgress({ check }: { check: CheckView }) {
  const elapsed = useElapsedS(isDone(check) ? null : check.startedMs);
  if (check.error) return <p className="text-xs text-crit">{check.error}</p>;
  if (check.summary) return <p className="text-xs text-text-muted">{check.summary}</p>;
  return (
    <ProgressRow
      stage={check.step}
      percent={check.bytes?.percent ?? null}
      elapsedS={elapsed}
      counter={check.bytes ? bytesText(check.bytes) : undefined}
    />
  );
}

function openInRepairCentre(key: string) {
  useRepairs.getState().setFocus(`update-driver:${key}`);
  void useRepairs.getState().refresh();
  window.location.hash = hrefFor("/repairs");
}

export function CandidateRow({ candidate: c, check, busyReason, onCheck }: CandidateRowProps) {
  const badge = stateBadge(c.state);
  const meta = [versionLine(c), c.listedDate ? `dated ${c.listedDate}` : null, c.sizeBytes ? formatBytes(c.sizeBytes) : null]
    .filter(Boolean)
    .join(" · ");
  const running = check !== null && !isDone(check);
  return (
    <li className="flex flex-col gap-3 rounded-md border border-border bg-surface-2/40 p-3">
      <div className="flex flex-wrap items-start justify-between gap-2">
        <div className="flex min-w-0 flex-col gap-0.5">
          <span className="text-sm font-medium text-text">{c.deviceName}</span>
          <span className="text-xs text-text-muted">{c.title}</span>
          <span className="text-xs text-text-faint">{meta}</span>
        </div>
        <StatusBadge tone={badge.tone} label={badge.label} />
      </div>
      {c.state.kind === "rejected" && <p className="text-xs text-crit">Rejected: {c.state.reason}</p>}
      {check && <CheckProgress check={check} />}
      <details className="text-xs">
        <summary className="cursor-pointer text-text-muted hover:text-text">Trust checks</summary>
        <div className="pt-2">
          <GateReport lines={check && !check.summary ? check.gate : c.gate} />
        </div>
      </details>
      <div className="flex flex-wrap gap-2">
        {c.state.kind === "found" && (
          <Button size="sm" icon={Download} onClick={() => onCheck(c.key)} disabledReason={running ? "Checking now" : busyReason}>
            Download & check
          </Button>
        )}
        {c.state.kind === "rejected" && c.state.check === "transport" && (
          <Button size="sm" icon={Download} onClick={() => onCheck(c.key)} disabledReason={busyReason}>
            Try the download again
          </Button>
        )}
        {c.state.kind === "verified" && (
          <Button size="sm" variant="primary" icon={Wrench} onClick={() => openInRepairCentre(c.key)}>
            Review install in Repair Centre
          </Button>
        )}
      </div>
    </li>
  );
}
