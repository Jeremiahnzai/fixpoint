import { useEffect } from "react";
import { Cpu, MousePointerClick, RefreshCw, TriangleAlert } from "lucide-react";
import type { DevicesReport } from "../../lib/bindings";
import { unavailableReason, valueOf } from "../../lib/availability";
import { NOT_YET } from "../../lib/notYet";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { EmptyState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { DeviceDetail } from "./DeviceDetail";
import { DeviceTree } from "./DeviceTree";
import { DriverUpdates } from "./DriverUpdates";
import { FirmwareUpdates } from "./FirmwareUpdates";
import { FeatureDetail } from "./FeatureDetail";
import { FeatureList } from "./FeatureList";
import { defaultSelection } from "./deviceView";
import { shownReport, useDevices } from "./devicesStore";

function Detail({ report }: { report: DevicesReport }) {
  const chosen = useDevices((s) => s.selection) ?? defaultSelection(report);
  const devices = valueOf(report.devices) ?? [];
  if (chosen?.type === "feature") {
    const g = report.features.find((f) => f.feature === chosen.id);
    if (g) return <FeatureDetail graph={g} />;
  }
  if (chosen?.type === "device") {
    const d = devices.find((x) => x.key === chosen.key);
    if (d) return <DeviceDetail device={d} features={report.features} />;
  }
  return <EmptyState icon={MousePointerClick} message="Select a feature or a device to see what was checked." />;
}

function ListSkeleton() {
  return (
    <div role="status" aria-label="Loading devices" className="flex flex-col gap-2">
      {[0, 1, 2, 3, 4].map((i) => (
        <Skeleton key={i} className="h-6 w-full" />
      ))}
    </div>
  );
}

export default function DevicesPage() {
  const load = useDevices((s) => s.load);
  const refresh = useDevices((s) => s.refresh);
  const ensure = useDevices((s) => s.ensure);
  const selection = useDevices((s) => s.selection);
  const select = useDevices((s) => s.select);
  const report = shownReport(load);
  useEffect(ensure, [ensure]);
  // Pick something to show (and highlight in the lists) once there's a report.
  useEffect(() => {
    if (report && !selection) select(defaultSelection(report));
  }, [report, selection, select]);

  if (load.status === "preview") {
    return <EmptyState icon={Cpu} message={`Devices can't be listed here. ${NOT_YET.desktopOnly}`} />;
  }
  if (load.status === "error") {
    return (
      <EmptyState
        icon={TriangleAlert}
        message={`The device list couldn't be read: ${load.message}`}
        action={{ label: "Try again", onClick: () => void refresh() }}
      />
    );
  }
  const loading = load.status === "loading" || load.status === "idle";
  const devices = report ? valueOf(report.devices) : null;
  const refreshButton = (
    <Button size="sm" icon={RefreshCw} onClick={() => void refresh()} disabledReason={loading ? "Already reading the device list" : undefined}>
      Refresh
    </Button>
  );
  return (
    <div className="fp-stagger grid grid-cols-1 items-start gap-4 lg:grid-cols-[minmax(300px,360px)_minmax(0,1fr)]">
      <div className="flex min-w-0 flex-col gap-4">
        <Card title="Features">{report ? <FeatureList features={report.features} /> : <ListSkeleton />}</Card>
        <Card title="Devices" actions={refreshButton}>
          {!report && <ListSkeleton />}
          {report && devices && <DeviceTree devices={devices} />}
          {report && !devices && (
            <CapabilityNote>
              The device list couldn't be read: {unavailableReason(report.devices)}. The feature checks above use
              what could be read.
            </CapabilityNote>
          )}
        </Card>
      </div>
      <Card title="Details" className="min-w-0">
        {report ? <Detail report={report} /> : <ListSkeleton />}
      </Card>
      <div className="flex min-w-0 flex-col gap-4 lg:col-span-2">
        <DriverUpdates />
        <FirmwareUpdates />
      </div>
    </div>
  );
}
