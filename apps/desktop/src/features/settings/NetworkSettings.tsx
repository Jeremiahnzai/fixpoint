import { Card } from "../../components/ui/Card";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { SwitchField } from "../../components/ui/Switch";
import { useSettings } from "../../app/stores/settings";
import { inDesktopApp } from "../../lib/ipc";
import { NOT_YET } from "../../lib/notYet";
import { useDrivers } from "../devices/driversStore";

/** Settings → Network (§7.5): driver lookups, off by default, and the trusted sources. */
export function NetworkSettings() {
  const allowed = useSettings((s) => s.driverLookups);
  const set = useSettings((s) => s.setDriverLookups);
  const status = useDrivers((s) => s.status);
  const unavailable = status?.unavailable ?? null;
  const blocked = inDesktopApp() ? (unavailable ?? undefined) : NOT_YET.desktopOnly;
  return (
    <Card title="Network">
      <SwitchField
        label="Allow driver lookups"
        description="Off by default. When on, Drivers → Driver updates can ask Windows Update which driver updates it has for this PC. FixPoint sends nothing of its own; Windows Update sees what it always sees when Windows checks for updates."
        checked={allowed && !blocked}
        onCheckedChange={set}
        disabledReason={blocked}
      />
      <div className="flex flex-col gap-2 pt-3">
        <span className="text-sm text-text">Trusted sources</span>
        {(status?.sources ?? []).map((s) => (
          <div key={s.name} className="flex flex-wrap items-start justify-between gap-2 rounded-md border border-border p-3">
            <div className="flex min-w-0 flex-col gap-0.5">
              <span className="text-sm font-medium text-text">{s.name}</span>
              <span className="text-xs text-text-muted">{s.detail}</span>
            </div>
            <StatusBadge tone={s.available ? "ok" : "na"} label={s.available ? "In use" : "Not available"} />
          </div>
        ))}
        {!status && <span className="text-xs text-text-muted">—</span>}
      </div>
    </Card>
  );
}
