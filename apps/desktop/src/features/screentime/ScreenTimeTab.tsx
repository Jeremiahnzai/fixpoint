import { useState } from "react";
import { Clock } from "lucide-react";
import type { UsageRange } from "../../lib/bindings";
import { NOT_YET } from "../../lib/notYet";
import { inDesktopApp } from "../../lib/ipc";
import { cx } from "../../lib/cx";
import { Card } from "../../components/ui/Card";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { EmptyState } from "../../components/ui/EmptyState";
import { useSettings } from "../../app/stores/settings";
import { ClearUsageButton } from "./ClearUsageButton";
import { ScreenTimeOptIn } from "./ScreenTimeOptIn";
import { UsageBars } from "./UsageBars";
import { usageDuration, useUsage, useUsageSummary } from "./usageStore";

const RANGES: { id: UsageRange; label: string }[] = [
  { id: "today", label: "Today" },
  { id: "week", label: "Last 7 days" },
];

export function ScreenTimeTab() {
  const prefs = useSettings((s) => s.screenTime);
  const status = useUsage((s) => s.status);
  const unsupported = status?.support.kind === "unsupported" ? status.support.reason : null;

  if (!inDesktopApp()) return <ScreenTimeOptIn disabledReason={NOT_YET.desktopOnly} />;
  if (unsupported)
    return (
      <div className="flex flex-col gap-4">
        <CapabilityNote>Screen time can't work here: {unsupported}</CapabilityNote>
        {!prefs.enabled && <ScreenTimeOptIn disabledReason={unsupported} />}
      </div>
    );
  if (!prefs.enabled) return <ScreenTimeOptIn />;
  return <ScreenTimeChart persist={prefs.persist} retentionDays={prefs.retentionDays} />;
}

function ScreenTimeChart({ persist, retentionDays }: { persist: boolean; retentionDays: number }) {
  const [range, setRange] = useState<UsageRange>("today");
  const summary = useUsageSummary(range, true);
  const title = range === "today" ? "Foreground time today" : "Foreground time, last 7 days";
  const toggle = (
    <div role="radiogroup" aria-label="Period" className="flex gap-1 rounded-md border border-border bg-surface-1 p-1">
      {RANGES.map((r) => (
        <button
          key={r.id}
          type="button"
          role="radio"
          aria-checked={range === r.id}
          onClick={() => setRange(r.id)}
          className={cx(
            "h-6 rounded-sm px-2.5 text-xs text-text-muted hover:text-text",
            range === r.id && "bg-surface-2 font-medium text-text",
          )}
        >
          {r.label}
        </button>
      ))}
    </div>
  );

  return (
    <Card title={title} actions={toggle}>
      <div className="flex flex-col gap-4">
        {!summary ? (
          <p className="text-sm text-text-muted">Loading…</p>
        ) : summary.apps.length === 0 ? (
          <EmptyState icon={Clock} message="Nothing recorded yet. Time is counted while an app is in the foreground." />
        ) : (
          <>
            <p className="text-sm text-text-muted">
              <span className="font-semibold text-text tabular-nums">{usageDuration(summary.totalSeconds)}</span> across{" "}
              {summary.apps.length} {summary.apps.length === 1 ? "app" : "apps"}
              {range === "week" && ` on ${summary.daysWithData} ${summary.daysWithData === 1 ? "day" : "days"}`}
            </p>
            <UsageBars apps={summary.apps} label={title} />
          </>
        )}
        <p className="text-xs text-text-faint">
          Foreground time ≠ attention: an app counts while its window is in front, even if you've stepped away.{" "}
          {persist
            ? `Daily summaries are saved on this device for ${retentionDays} days.`
            : range === "week"
              ? "Only today is kept (in memory) because saving daily summaries is off."
              : "Kept in memory only; it's gone when FixPoint closes."}
        </p>
        <div>
          <ClearUsageButton />
        </div>
      </div>
    </Card>
  );
}
