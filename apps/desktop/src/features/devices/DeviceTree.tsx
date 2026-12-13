import { ChevronRight } from "lucide-react";
import type { Device } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { SwitchField } from "../../components/ui/Switch";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { groupDevices, isProblem, STATE_TONE, stateLabel } from "./deviceView";
import { useDevices } from "./devicesStore";

function DeviceRow({ device }: { device: Device }) {
  const active = useDevices((s) => s.selection?.type === "device" && s.selection.key === device.key);
  const select = useDevices((s) => s.select);
  return (
    <li>
      <button
        type="button"
        aria-current={active ? "true" : undefined}
        onClick={() => select({ type: "device", key: device.key })}
        className={cx(
          "fp-btn flex w-full items-center justify-between gap-2 rounded-sm py-1.5 pr-2 pl-7 text-left text-sm text-text-muted hover:text-text",
          active && "bg-accent-soft font-medium text-text",
        )}
      >
        <span className="min-w-0 truncate">{device.name}</span>
        {(isProblem(device) || device.state.kind === "unableToVerify") && (
          <StatusBadge tone={STATE_TONE[device.state.kind]} label={stateLabel(device.state)} />
        )}
      </button>
    </li>
  );
}

/** Devices grouped like Device Manager. Groups with problems start open. */
export function DeviceTree({ devices }: { devices: readonly Device[] }) {
  const problemsOnly = useDevices((s) => s.problemsOnly);
  const setProblemsOnly = useDevices((s) => s.setProblemsOnly);
  const groups = groupDevices(devices, problemsOnly);
  return (
    <div className="flex flex-col gap-2">
      <SwitchField label="Only devices with problems" checked={problemsOnly} onCheckedChange={setProblemsOnly} />
      {groups.length === 0 && (
        <p className="px-2 py-3 text-sm text-text-muted">
          {problemsOnly ? "No device reports a problem." : "The system listed no devices."}
        </p>
      )}
      {groups.map((g) => (
        <details key={g.group} open={problemsOnly || g.problems > 0} className="group">
          <summary className="fp-btn flex cursor-pointer list-none items-center gap-1.5 rounded-sm px-1.5 py-1.5 text-sm font-medium text-text">
            <ChevronRight aria-hidden className="size-4 text-text-faint transition-quick group-open:rotate-90" />
            <span className="min-w-0 flex-1 truncate">{g.label}</span>
            <span className="text-xs font-normal text-text-faint">
              {g.problems > 0 ? `${g.problems} of ${g.devices.length} need attention` : g.devices.length}
            </span>
          </summary>
          <ul aria-label={g.label} className="flex flex-col gap-0.5">
            {g.devices.map((d) => (
              <DeviceRow key={d.key} device={d} />
            ))}
          </ul>
        </details>
      ))}
    </div>
  );
}
