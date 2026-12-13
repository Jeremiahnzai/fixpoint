import type { ReactNode } from "react";
import type { Availability, DeviceInfo } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { Skeleton } from "../../components/ui/Skeleton";
import { CpuChip, NetworkChip, UptimeChip } from "./HeroChips";

/** `info` null + `reason` set: show the reason everywhere (preview / error). Both null: loading. */
export function DeviceFacts({ info, reason }: { info: DeviceInfo | null; reason: string | null }) {
  const cell = (render: (i: DeviceInfo) => ReactNode, skeleton: string) =>
    info ? render(info) : reason ? <Unavailable reason={reason} /> : <Skeleton className={skeleton} />;

  return (
    <div className="flex min-w-0 flex-1 flex-col gap-4">
      <dl className="flex min-w-0 flex-wrap items-center gap-x-2 gap-y-1 text-sm text-text-muted">
        <div className="min-w-0 basis-full">
          <dt className="sr-only">Device</dt>
          <dd className="truncate font-display text-[1.875rem] leading-9 font-semibold tracking-tight text-text">
            {cell((i) => <Avail a={i.hostName} />, "h-8 w-48")}
          </dd>
        </div>
        <div className="min-w-0">
          <dt className="sr-only">Model</dt>
          <dd className="truncate">{cell((i) => modelText(i), "h-4 w-28")}</dd>
        </div>
        <div className="flex min-w-0 items-center gap-2">
          <dt className="sr-only">System</dt>
          <dd className="truncate">
            <span aria-hidden className="mr-2 text-text-faint">
              ·
            </span>
            {cell((i) => osText(i), "inline-block h-4 w-36")}
          </dd>
        </div>
      </dl>
      <ul aria-label="At a glance" className="flex flex-wrap gap-2">
        {info ? (
          <>
            <CpuChip info={info} />
            <NetworkChip info={info} />
            <UptimeChip info={info} />
          </>
        ) : reason ? null : (
          <>
            <Skeleton className="h-7 w-40 rounded-full" />
            <Skeleton className="h-7 w-44 rounded-full" />
            <Skeleton className="h-7 w-28 rounded-full" />
          </>
        )}
      </ul>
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

function osText(i: DeviceInfo): ReactNode {
  const name = valueOf(i.osName);
  const version = valueOf(i.osVersion);
  return name ? `${name}${version ? ` ${version}` : ""}` : <Avail a={i.osName} />;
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
