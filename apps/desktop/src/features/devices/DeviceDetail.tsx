import type { ReactNode } from "react";
import type { Device, FeatureGraph } from "../../lib/bindings";
import { NOT_AVAILABLE_LABEL, unavailableReason, valueOf } from "../../lib/availability";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { Unavailable } from "../overview/DeviceFacts";
import { adviceText, featuresUsing, GROUP_LABEL, STATE_TONE, stateLabel, VERDICT_LABEL } from "./deviceView";
import { useDevices } from "./devicesStore";
import { GraphChain } from "./GraphChain";

function Row({ label, children }: { label: string; children: ReactNode }) {
  return (
    <>
      <dt className="text-text-muted">{label}</dt>
      <dd className="min-w-0 break-words text-text">{children}</dd>
    </>
  );
}

const missing = (reason: string) => <Unavailable reason={reason} />;

export function DeviceDetail({ device, features }: { device: Device; features: readonly FeatureGraph[] }) {
  const select = useDevices((s) => s.select);
  const driver = valueOf(device.driver);
  const driverReason = unavailableReason(device.driver) ?? NOT_AVAILABLE_LABEL;
  const hardwareId = valueOf(device.hardwareId);
  const using = featuresUsing(features, device.key);
  const showAdvice = device.advice.kind !== "noAction";
  return (
    <div className="flex flex-col gap-4">
      <header className="flex flex-wrap items-center gap-2">
        <h3 className="min-w-0 text-base font-semibold break-words text-text">{device.name}</h3>
        <StatusBadge tone={STATE_TONE[device.state.kind]} label={stateLabel(device.state)} />
      </header>
      <p className="text-sm text-text-muted">{device.explanation}</p>
      {showAdvice && (
        <p className="rounded-md border border-border bg-surface-2 px-3 py-2 text-sm text-text">
          <span className="font-medium">What to do: </span>
          {adviceText(device.advice)}
        </p>
      )}
      <dl className="grid grid-cols-[max-content_minmax(0,1fr)] gap-x-6 gap-y-1.5 text-sm">
        <Row label="Group">{GROUP_LABEL[device.group]}</Row>
        <Row label="Device class">{device.className || missing("The system gives no class for this device")}</Row>
        <Row label="Driver version">{driver?.version ?? missing(driver ? "Not recorded by the driver" : driverReason)}</Row>
        <Row label="Driver date">{driver?.date ?? missing(driver ? "Not recorded by the driver" : driverReason)}</Row>
        <Row label="Driver provider">
          {driver?.provider ?? missing(driver ? "Not recorded by the driver" : driverReason)}
        </Row>
        <Row label="Problem code">{device.problemCode ?? missing("The system reports no problem code")}</Row>
        <Row label="Hardware ID">
          {hardwareId !== null ? (
            <span className="font-mono text-xs">
              {hardwareId}
              {hardwareId.includes("…") && (
                <span className="ml-2 font-sans text-text-faint">(the unit-specific part is hidden)</span>
              )}
            </span>
          ) : (
            missing(unavailableReason(device.hardwareId) ?? NOT_AVAILABLE_LABEL)
          )}
        </Row>
      </dl>
      {using.map((g) => (
        <section key={g.feature} aria-label={`${g.title} dependency chain`} className="flex flex-col gap-2">
          <h4 className="flex flex-wrap items-center gap-2 text-sm font-medium text-text">
            Used by {g.title}
            <button
              type="button"
              onClick={() => select({ type: "feature", id: g.feature })}
              className="text-xs font-normal text-accent hover:underline"
            >
              {VERDICT_LABEL[g.verdict]}: see the feature
            </button>
          </h4>
          <GraphChain graph={g} />
        </section>
      ))}
    </div>
  );
}
