import type { ReactNode } from "react";
import type { Availability, DeviceInfo, NetworkKind } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { bitRate, linkSpeed } from "../../lib/format";
import { Laptop } from "lucide-react";
import { Skeleton } from "../../components/ui/Skeleton";
import { useLive } from "./liveStore";

const KIND_LABEL: Record<NetworkKind, string> = { wifi: "Wi-Fi", ethernet: "Ethernet", cellular: "Cellular", other: "Network" };

/** `info` null + `reason` set: show the reason everywhere (preview / error). Both null: loading. */
export function DeviceFacts({ info, reason, actions }: { info: DeviceInfo | null; reason: string | null; actions?: ReactNode }) {
  const cell = (render: (i: DeviceInfo) => ReactNode, skeleton = "h-4 w-40") =>
    info ? render(info) : reason ? <Unavailable reason={reason} /> : <Skeleton className={skeleton} />;
  const fact = (label: string, render: (i: DeviceInfo) => ReactNode) => (
    <div className="flex min-w-0 flex-col gap-1">
      <dt className="fp-eyebrow">{label}</dt>
      <dd className="min-w-0 truncate text-sm text-text">{cell(render)}</dd>
    </div>
  );

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-5">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div className="flex min-w-0 items-center gap-4">
          <span
            aria-hidden
            className="flex size-12 shrink-0 items-center justify-center rounded-md border border-border-strong bg-accent-soft text-accent shadow-1"
          >
            <Laptop strokeWidth={1.5} className="size-6" />
          </span>
          <dl className="flex min-w-0 flex-col">
            <div className="min-w-0">
              <dt className="sr-only">Device</dt>
              <dd className="truncate font-display text-xl font-semibold tracking-tight text-text">
                {cell((i) => <Avail a={i.hostName} />, "h-6 w-32")}
              </dd>
            </div>
            <div className="min-w-0">
              <dt className="sr-only">Model</dt>
              <dd className="truncate text-sm text-text-muted">{cell((i) => modelText(i), "h-4 w-24")}</dd>
            </div>
          </dl>
        </div>
        {actions}
      </div>
      <dl className="grid grid-cols-1 gap-x-8 gap-y-4 border-t border-border pt-4 md:grid-cols-3">
        {fact("System", (i) => {
          const name = valueOf(i.osName);
          const version = valueOf(i.osVersion);
          return name ? `${name}${version ? ` · ${version}` : ""}` : <Avail a={i.osName} />;
        })}
        {fact("Processor", (i) => <Avail a={i.cpuName} />)}
        {fact("Network", (i) => <NetworkText info={i} />)}
      </dl>
    </div>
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
