import { useMemo } from "react";
import { Clock } from "lucide-react";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { useSettings } from "../../app/stores/settings";
import { inDesktopApp } from "../../lib/ipc";
import { AppIcon } from "../apps/AppIcon";
import { useProcesses, useProcessSubscription } from "../apps/processStore";
import { cpuText, displayName, visibleRows } from "../apps/processView";
import { UsageBars } from "../screentime/UsageBars";
import { useUsage, useUsageSummary } from "../screentime/usageStore";

/** Overview row 5 (§7.5): only when the user has turned screen time on. */
export function UsageRow() {
  const enabled = useSettings((s) => s.screenTime.enabled);
  const supported = useUsage((s) => s.status?.support.kind === "supported");
  if (!enabled || !supported || !inDesktopApp()) return null;
  return (
    <div className="grid gap-4 lg:grid-cols-2">
      <MostUsed />
      <HeavyNow />
    </div>
  );
}

function MostUsed() {
  const summary = useUsageSummary("today", true);
  return (
    <Card title="Most-used apps today">
      {summary && summary.apps.length > 0 ? (
        <UsageBars apps={summary.apps} limit={5} label="Most-used apps today" />
      ) : (
        <EmptyState icon={Clock} message={summary ? "Nothing recorded yet today." : "Loading…"} />
      )}
    </Card>
  );
}

function HeavyNow() {
  useProcessSubscription();
  const rows = useProcesses((s) => s.rows);
  const top = useMemo(() => visibleRows(rows.values(), "all", "", "cpu", "desc").slice(0, 3), [rows]);
  return (
    <Card title="Heavy right now">
      {top.length === 0 ? (
        <p className="text-sm text-text-muted">Reading running apps…</p>
      ) : (
        <ol className="flex flex-col gap-2">
          {top.map((p) => (
            <li key={p.pid} className="flex items-center gap-3 text-sm">
              <AppIcon path={p.exePath} kind={p.kind} />
              <span className="min-w-0 flex-1 truncate text-text">{displayName(p)}</span>
              <span className="text-text-muted tabular-nums">{cpuText(p.cpuTenths)} CPU</span>
            </li>
          ))}
        </ol>
      )}
    </Card>
  );
}
