import type { Availability } from "../../lib/bindings";
import { NOT_YET } from "../../lib/notYet";
import { MetricCard } from "../../components/ui/MetricCard";

const pending: Availability<number> = { kind: "notSupported", data: { reason: NOT_YET.live } };

export function MetricsRow() {
  return (
    <section aria-label="Live readings" className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <MetricCard label="CPU" reading={pending} unit="%" />
      <MetricCard label="Memory" reading={pending} unit="GB" />
      <MetricCard label="Storage" reading={pending} unit="GB free" />
      <MetricCard label="Battery" reading={pending} unit="%" />
    </section>
  );
}
