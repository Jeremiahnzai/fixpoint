import { useEffect, useState, type ReactNode } from "react";
import { Cable, Clock, Cpu, Signal, Wifi, WifiOff, type LucideIcon } from "lucide-react";
import type { DeviceInfo, NetworkKind } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { bitRate, linkSpeed, shortCpuName, uptime } from "../../lib/format";
import { Tooltip } from "../../components/ui/Tooltip";
import { useLive } from "./liveStore";

const KIND: Record<NetworkKind, { label: string; icon: LucideIcon }> = {
  wifi: { label: "Wi-Fi", icon: Wifi },
  ethernet: { label: "Ethernet", icon: Cable },
  cellular: { label: "Cellular", icon: Signal },
  other: { label: "Network", icon: Wifi },
};

/** One fact with an icon. A tooltip carries the detail; it's also in the accessible name. */
function Chip({ icon: Icon, label, tip, muted }: { icon: LucideIcon; label: ReactNode; tip: string; muted?: boolean }) {
  return (
    <li>
      <Tooltip content={tip}>
        <span tabIndex={0} className="fp-chip">
          <Icon aria-hidden strokeWidth={1.75} className={muted ? "size-3.5 text-text-faint" : "size-3.5 text-accent"} />
          <span className={muted ? "text-text-faint" : "text-text"}>{label}</span>
          <span className="sr-only">. {tip}</span>
        </span>
      </Tooltip>
    </li>
  );
}

export function CpuChip({ info }: { info: DeviceInfo }) {
  const name = valueOf(info.cpuName);
  const threads = valueOf(info.logicalCores);
  if (!name) return <Chip icon={Cpu} label="Processor —" tip={unavailableReason(info.cpuName) ?? NOT_AVAILABLE_LABEL} muted />;
  return (
    <Chip
      icon={Cpu}
      label={`${shortCpuName(name)}${threads ? ` · ${threads} threads` : ""}`}
      tip={name}
    />
  );
}

export function NetworkChip({ info }: { info: DeviceInfo }) {
  const latest = useLive((s) => s.latest);
  const adapters = valueOf(info.networkAdapters);
  if (!adapters) {
    return <Chip icon={WifiOff} label="Network —" tip={unavailableReason(info.networkAdapters) ?? NOT_AVAILABLE_LABEL} muted />;
  }
  const primary = adapters.find((a) => a.connected);
  if (!primary) return <Chip icon={WifiOff} label="Offline" tip="No network adapter is connected." muted />;
  const kind = KIND[primary.kind];
  const net = latest ? valueOf(latest.network) : null;
  const rates =
    net && net.rxBytesPerS !== null && net.txBytesPerS !== null ? (
      <span className="text-text-muted tabular-nums">
        {" "}
        ↓ {bitRate(net.rxBytesPerS)} ↑ {bitRate(net.txBytesPerS)}
      </span>
    ) : null;
  const tip = `${primary.description || primary.name}${primary.linkMbps ? ` · ${linkSpeed(primary.linkMbps)} link` : ""}`;
  return (
    <Chip
      icon={kind.icon}
      label={
        <>
          {kind.label}
          {rates}
        </>
      }
      tip={tip}
    />
  );
}

/** Uptime from the OS's boot time, recomputed each minute (never estimated). */
export function UptimeChip({ info }: { info: DeviceInfo }) {
  const boot = valueOf(info.bootTimeUnixS);
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (boot === null) return;
    const t = window.setInterval(() => setNow(Date.now()), 60_000);
    return () => window.clearInterval(t);
  }, [boot]);
  if (boot === null) {
    return <Chip icon={Clock} label="Uptime —" tip={unavailableReason(info.bootTimeUnixS) ?? NOT_AVAILABLE_LABEL} muted />;
  }
  const since = new Date(boot * 1000);
  return (
    <Chip
      icon={Clock}
      label={`Up ${uptime(now / 1000 - boot)}`}
      tip={`Last restarted ${since.toLocaleString(undefined, { dateStyle: "medium", timeStyle: "short" })}`}
    />
  );
}
