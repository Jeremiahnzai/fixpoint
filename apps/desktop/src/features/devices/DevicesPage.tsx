import { Cpu, MousePointerClick } from "lucide-react";
import { NOT_YET } from "../../lib/notYet";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";

export default function DevicesPage() {
  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[minmax(260px,1fr)_2fr]">
      <Card title="Devices">
        <EmptyState icon={Cpu} message={NOT_YET.devices} />
      </Card>
      <Card title="Details">
        <EmptyState
          icon={MousePointerClick}
          message="Select a device to see its status, driver version and what was checked."
        />
      </Card>
    </div>
  );
}
