import type { ReactNode } from "react";
import type { Availability, DeviceInfo, NetworkKind } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { bitRate, linkSpeed } from "../../lib/format";
import { Skeleton } from "../../components/ui/Skeleton";
import { useLive } from "./liveStore";

const KIND_LABEL: Record<NetworkKind, string> = { wifi: "Wi-Fi", ethernet: "Ethernet", cellular: "Cellular", other: "Network" };

/** `info` null + `reason` set: show the reason everywhere (preview / error). Both null: loading. */
export function DeviceFacts({ info, reason }: { info: DeviceInfo | null; reason: string | null }) {
  const row = (label: string, render: (i: DeviceInfo) => ReactNode) => (
    <>
      <dt className="text-text-muted">{label}</dt>
      <dd className="min-w-0 truncate text-text">
        {info ? render(info) : reason ? <Unavailable reason={reason} /> : <Skeleton className="h-4 w-40" />}
      </dd>
    </>
  );

  return (
    <dl className="grid min-w-0 flex-1 grid-cols-[max-content_minmax(0,1fr)] gap-x-6 gap-y-1.5 text-sm">
      {row("Device", (i) => <Avail a={i.hostName} />)}
      {row("Model", (i) => modelText(i))}
      {row("System", (i) => {
        const name = valueOf(i.osName);
        const version = valueOf(i.osVersion);
        return name ? `${name}${version ? ` · ${version}` : ""}` : <Avail a={i.osName} />;
      })}
      {row("Processor", (i) => <Avail a={i.cpuName} />)}
      {row("Network", (i) => <NetworkText info={i} />)}
    </dl>
  );
}

function modelText(i: DeviceInfo): ReactNode {
  const maker = valueOf(i.manufacturer);
  const model = valueOf(i.model);
  if (model) return maker && !model.toLowerCase().startsWith(maker.toLowerCase()) ? `${maker} ${model}` : model;
  if (maker) return maker;
  return <Avail a={i.model} />;
}

function NetworkText({ info }: { info: DeviceInfo }) {
  const latest = useLive((s) => s.latest);
  const adapters = valueOf(info.networkAdapters);
  if (!adapters) return <Unavailable reason={unavailableReason(info.networkAdapters) ?? NOT_AVAILABLE_LABEL} />;
  const primary = adapters.find((a) => a.connected);
  if (!primary) return <span className="text-text-muted">Not connected</span>;
  const net = latest ? valueOf(latest.network) : null;
  return (
    <span>
      {KIND_LABEL[primary.kind]} · {primary.description || primary.name}
      {primary.linkMbps ? ` · ${linkSpeed(primary.linkMbps)} link` : ""}
      {net && net.rxBytesPerS !== null && net.txBytesPerS !== null && (
        <span className="text-text-muted">
          {" "}
          · ↓ {bitRate(net.rxBytesPerS)} ↑ {bitRate(net.txBytesPerS)}
        </span>
      )}
    </span>
  );
}

function Avail({ a }: { a: Availability<string> }) {
  const v = valueOf(a);
  return v !== null ? <>{v}</> : <Unavailable reason={unavailableReason(a) ?? NOT_AVAILABLE_LABEL} />;
}

export function Unavailable({ reason }: { reason: string }) {
  return (
    <span className="text-text-faint">
      <span aria-hidden className="text-na">
        —{" "}
      </span>
      <span className="sr-only">Not available: </span>
      {reason}
    </span>
  );
}
