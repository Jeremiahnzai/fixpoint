import type { Availability } from "../../lib/bindings";
import { notSupported, numberField, valueOf } from "../../lib/availability";
import { duration, gb, percent, shortCpuName } from "../../lib/format";
import { batteryState, cpuState, memoryState, storageState } from "../../lib/metricState";
import { BatteryMedium, Cpu, HardDrive, MemoryStick, Sparkles } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { MetricCard } from "../../components/ui/MetricCard";
import { openCleanup } from "../cleanup/cleanupNav";
import { shownInfo, useDevice } from "./deviceStore";
import { useLive, useLiveSubscription } from "./liveStore";

const GiB = 1024 ** 3;
const PREVIEW = notSupported("Browser preview has no system access");

/** a / b, or undefined when either side is unknown (so nothing is drawn rather than a fake 0). */
const ratio = (a: number | null | undefined, b: number | null | undefined) =>
  a != null && b != null && b > 0 ? a / b : undefined;

export function MetricsRow() {
  useLiveSubscription();
  const live = useLive();
  const info = shownInfo(useDevice((s) => s.device));
  const s = live.latest;

  // One override for every card when there's no backend or the stream failed.
  const override: Availability<never> | null =
    live.status === "preview" ? PREVIEW : live.status === "error" ? { kind: "error", data: live.error ?? "unknown" } : null;
  const pick = <T,>(a: Availability<T> | undefined): Availability<T> | null => override ?? a ?? null;

  const cpu = pick(s?.cpuPercent);
  const memory = pick(s?.memory);
  const storage = pick(s?.storage);
  const battery = pick(s?.battery);
  const mem = memory ? valueOf(memory) : null;
  const disk = storage ? valueOf(storage) : null;
  const storageNow = disk?.availableBytes != null && disk.totalBytes != null ? storageState(disk.availableBytes, disk.totalBytes) : undefined;
  const bat = battery ? valueOf(battery) : null;
  const health = info ? valueOf(info.batteryHealth) : null;
  const cpuName = info ? valueOf(info.cpuName) : null;
  const cores = info ? valueOf(info.logicalCores) : null;
  const diskUsed = ratio(disk && disk.availableBytes !== null && disk.totalBytes !== null ? disk.totalBytes - disk.availableBytes : null, disk?.totalBytes);
  const memTotal = mem?.totalBytes ?? null;
  const memFractions = memTotal ? live.memoryUsed.map((b) => b / memTotal) : [];

  return (
    <section aria-label="Live readings" className="fp-stagger grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
      <MetricCard
        countUp
        label="CPU"
        icon={Cpu}
        color="var(--accent)"
        state={cpuState(live.cpu)}
        reading={cpu && numberField(cpu, (n) => n)}
        unit="%"
        format={(n) => String(Math.round(n))}
        history={live.cpu}
        historyMax={100}
        subline={cpuName ? shortCpuName(cpuName) : undefined}
        footnote={cores ? `${cores} logical processors` : undefined}
      />
      <MetricCard
        countUp
        label="Memory"
        icon={MemoryStick}
        color="var(--violet)"
        state={memoryState(memFractions)}
        reading={memory && numberField(memory, (m) => ratio(m.usedBytes, GiB) ?? null)}
        unit="GB"
        format={(n) => n.toFixed(1)}
        history={live.memoryUsed.map((b) => b / GiB)}
        historyMax={memTotal !== null ? memTotal / GiB : undefined}
        subline={
          memTotal !== null
            ? `of ${gb(memTotal)} GB${mem?.availableBytes != null ? ` · ${gb(mem.availableBytes)} GB available` : ""}`
            : undefined
        }
      />
      <MetricCard
        countUp
        label="Storage"
        icon={HardDrive}
        color="var(--blue)"
        state={storageNow}
        reading={storage && numberField(storage, (d) => ratio(d.availableBytes, GiB) ?? null)}
        unit="GB free"
        format={(n) => (n >= 100 ? n.toFixed(0) : n.toFixed(1))}
        meter={diskUsed}
        subline={
          disk?.totalBytes != null
            ? `of ${gb(disk.totalBytes)} GB on ${disk.mount.replace(/\\$/, "")}${diskUsed !== undefined ? ` · ${percent(diskUsed * 100)} used` : ""}`
            : undefined
        }
        footnote={
          storageNow?.tone === "crit" ? (
            <Button size="sm" variant="primary" icon={Sparkles} onClick={() => openCleanup("unused")} className="mt-1">
              Free up space
            </Button>
          ) : undefined
        }
      />
      <MetricCard
        countUp
        label="Battery"
        icon={BatteryMedium}
        color="var(--ok)"
        state={bat ? batteryState(bat, health?.healthPercent ?? null) : undefined}
        reading={battery && numberField(battery, (b) => b.percent)}
        unit="%"
        format={(n) => String(Math.round(n))}
        meter={ratio(bat?.percent, 100)}
        subline={bat ? batteryStatus(bat) : undefined}
        footnote={
          health?.healthPercent != null
            ? `${percent(health.healthPercent)} of design capacity${health.cycleCount ? ` · ${health.cycleCount.toLocaleString()} cycles` : ""}`
            : undefined
        }
      />
    </section>
  );
}

interface BatteryLike {
  charging: boolean;
  powerSource: "ac" | "battery" | "unknown";
  secondsRemaining?: number | null;
}

export function batteryStatus(b: BatteryLike): string {
  if (b.charging) return "Charging";
  if (b.powerSource === "ac") return "Plugged in, not charging";
  if (b.powerSource === "battery") {
    return b.secondsRemaining ? `On battery · ${duration(b.secondsRemaining)} left` : "On battery";
  }
  return "Power source unknown";
}
