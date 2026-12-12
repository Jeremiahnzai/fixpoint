import { Trash2 } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { SwitchField } from "../../components/ui/Switch";
import { Tooltip } from "../../components/ui/Tooltip";
import { RETENTION_DAYS, useSettings } from "../../app/stores/settings";
import { cx } from "../../lib/cx";
import { inDesktopApp } from "../../lib/ipc";
import { NOT_YET } from "../../lib/notYet";
import { deleteLogs, useLogs } from "./logsStore";

function size(bytes: number): string {
  return bytes < 1024 * 1024 ? `${Math.ceil(bytes / 1024)} KB` : `${(bytes / 1024 / 1024).toFixed(1)} MB`;
}

export function LogsSettings() {
  const prefs = useSettings((s) => s.logs);
  const set = useSettings((s) => s.setLogs);
  const { status, error } = useLogs();
  const blocked = inDesktopApp() ? undefined : NOT_YET.desktopOnly;
  const retentionReason = blocked ?? (prefs.enabled ? undefined : "Turn on repair logs first.");
  const files = status?.files ?? 0;
  const deleteReason = blocked ?? (files === 0 ? "There are no log files to delete." : undefined);

  const retention = (
    <div role="radiogroup" aria-labelledby="log-retention-label" className="flex gap-1 rounded-md border border-border p-1">
      {RETENTION_DAYS.map((d) => (
        <button
          key={d}
          type="button"
          role="radio"
          aria-checked={prefs.retentionDays === d}
          disabled={Boolean(retentionReason)}
          onClick={() => set({ retentionDays: d })}
          className={cx(
            "h-6 rounded-sm px-2.5 text-xs text-text-muted hover:text-text disabled:cursor-not-allowed disabled:opacity-50",
            prefs.retentionDays === d && "bg-surface-2 font-medium text-text",
          )}
        >
          {d} days
        </button>
      ))}
    </div>
  );

  return (
    <Card title="Logs">
      <SwitchField
        label="Keep repair logs"
        description="Off by default. Saves each repair's steps and before/after evidence in small files on this PC: at most 2 MB, never uploaded. This session's History is kept either way until FixPoint closes."
        checked={prefs.enabled}
        onCheckedChange={(enabled) => set({ enabled })}
        disabledReason={blocked}
      />
      <div className="flex items-center justify-between gap-4 py-2">
        <span id="log-retention-label" className="text-sm text-text">
          Keep log files for
        </span>
        {retentionReason ? <Tooltip content={retentionReason}>{retention}</Tooltip> : retention}
      </div>
      <div className="flex flex-wrap items-center justify-between gap-3 pt-2">
        <span className="text-xs text-text-muted">
          {status ? `${files} file${files === 1 ? "" : "s"} · ${size(status.bytes ?? 0)}` : "—"}
          {error && <span className="text-crit"> · {error}</span>}
        </span>
        <Button size="sm" icon={Trash2} onClick={() => void deleteLogs()} disabledReason={deleteReason}>
          Delete all logs
        </Button>
      </div>
    </Card>
  );
}
