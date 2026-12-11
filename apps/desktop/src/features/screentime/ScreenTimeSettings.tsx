import { Card } from "../../components/ui/Card";
import { SwitchField } from "../../components/ui/Switch";
import { NOT_YET } from "../../lib/notYet";
import { inDesktopApp } from "../../lib/ipc";
import { cx } from "../../lib/cx";
import { RETENTION_DAYS, useSettings } from "../../app/stores/settings";
import { Tooltip } from "../../components/ui/Tooltip";
import { ClearUsageButton } from "./ClearUsageButton";
import { useUsage } from "./usageStore";

export function ScreenTimeSettings() {
  const prefs = useSettings((s) => s.screenTime);
  const set = useSettings((s) => s.setScreenTime);
  const support = useUsage((s) => s.status?.support);
  const blocked = !inDesktopApp() ? NOT_YET.desktopOnly : support?.kind === "unsupported" ? support.reason : undefined;
  const keepReason = blocked ?? (prefs.enabled ? undefined : "Turn on screen-time tracking first.");
  const retentionReason = keepReason ?? (prefs.persist ? undefined : "Only used when daily summaries are saved.");

  const retention = (
    <div role="radiogroup" aria-labelledby="retention-label" className="flex gap-1 rounded-md border border-border p-1">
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
    <Card title="Screen time">
      <SwitchField
        label="Track foreground app time"
        description="Off by default. Records app names and durations only — never window titles, web addresses or documents."
        checked={prefs.enabled}
        onCheckedChange={(enabled) => set({ enabled })}
        disabledReason={blocked}
      />
      <SwitchField
        label="Keep daily summaries"
        description="Saves one small file per day on this device so the weekly view survives a restart. Off: memory only."
        checked={prefs.persist}
        onCheckedChange={(persist) => set({ persist })}
        disabledReason={keepReason}
      />
      <div className="flex items-center justify-between gap-4 py-2">
        <span id="retention-label" className="text-sm text-text">
          Keep saved days for
        </span>
        {retentionReason ? <Tooltip content={retentionReason}>{retention}</Tooltip> : retention}
      </div>
      <div className="pt-2">
        <ClearUsageButton disabledReason={blocked} />
      </div>
    </Card>
  );
}
