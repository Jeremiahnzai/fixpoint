import { useEffect } from "react";
import { ArrowRight, Cpu, TriangleAlert } from "lucide-react";
import { cx } from "../../lib/cx";
import { TONE_BG } from "../../lib/status";
import { unavailableReason, valueOf } from "../../lib/availability";
import { NOT_YET } from "../../lib/notYet";
import { hrefFor } from "../../app/router";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { countByState, STATE_TONE } from "../devices/deviceView";
import { shownReport, useDevices } from "../devices/devicesStore";

function Body() {
  const load = useDevices((s) => s.load);
  const ensure = useDevices((s) => s.ensure);
  const refresh = useDevices((s) => s.refresh);
  useEffect(ensure, [ensure]);
  if (load.status === "preview") return <EmptyState icon={Cpu} message={NOT_YET.desktopOnly} />;
  if (load.status === "error") {
    return (
      <EmptyState
        icon={TriangleAlert}
        message={`The device list couldn't be read: ${load.message}`}
        action={{ label: "Try again", onClick: () => void refresh() }}
      />
    );
  }
  const report = shownReport(load);
  if (!report) {
    return (
      <div role="status" aria-label="Loading devices" className="flex flex-col gap-2">
        <Skeleton className="h-5 w-40" />
        <Skeleton className="h-5 w-32" />
      </div>
    );
  }
  const devices = valueOf(report.devices);
  if (!devices) {
    return <EmptyState icon={Cpu} message={`The device list couldn't be read: ${unavailableReason(report.devices)}`} />;
  }
  const failing = report.features.filter((f) => f.verdict === "failing").length;
  const counts = countByState(devices);
  const total = counts.reduce((n, c) => n + c.count, 0) || 1;
  return (
    <div className="flex flex-col gap-4">
      <div className="flex items-baseline gap-2">
        <span className="font-display text-2xl font-semibold tracking-tight text-text">{devices.length}</span>
        <span className="text-sm text-text-muted">devices found</span>
      </div>
      <ul aria-label="Devices by state" className="flex flex-col gap-3 text-sm">
        {counts.map((c) => (
          <li key={c.kind} className="flex flex-col gap-1.5">
            <div className="flex items-center justify-between gap-2">
              <StatusBadge tone={STATE_TONE[c.kind]} label={c.label} />
              <span className="font-medium text-text tabular-nums">{c.count}</span>
            </div>
            <div aria-hidden className="h-1 overflow-hidden rounded-full bg-surface-2">
              <div className={cx("h-full rounded-full", TONE_BG[STATE_TONE[c.kind]])} style={{ width: `${(c.count / total) * 100}%` }} />
            </div>
          </li>
        ))}
      </ul>
      <p className="text-xs text-text-muted">
        {failing === 0 ? "No feature is failing." : `${failing} ${failing === 1 ? "feature isn't" : "features aren't"} working.`}
      </p>
      <a href={hrefFor("/devices")} className="group inline-flex items-center gap-1 self-start rounded-sm text-xs font-medium text-accent">
        Open Drivers &amp; Devices
        <ArrowRight aria-hidden className="size-3.5 transition-quick group-hover:translate-x-0.5" />
      </a>
    </div>
  );
}

/** Overview row 4: drivers, counted by state (§7.5). */
export function DriversCard() {
  return (
    <Card title="Drivers">
      <Body />
    </Card>
  );
}
