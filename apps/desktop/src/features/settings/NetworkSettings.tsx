import { useId, useState } from "react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { SwitchField } from "../../components/ui/Switch";
import { DEFAULT_LATENCY_HOST, useSettings } from "../../app/stores/settings";
import { inDesktopApp } from "../../lib/ipc";
import { NOT_YET } from "../../lib/notYet";
import { useDrivers } from "../devices/driversStore";
import { hostProblem } from "../wifi/trafficHistory";

/**
 * Settings → Network (§7.5): driver lookups and the internet latency check, both off by default, and
 * the trusted sources.
 */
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
      <InternetLatencySettings />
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

/** Wi-Fi Radar → Traffic: also ping a host on the internet. Off by default; the host is the person's to see and change. */
function InternetLatencySettings() {
  const latency = useSettings((s) => s.internetLatency);
  const set = useSettings((s) => s.setInternetLatency);
  const [draft, setDraft] = useState(latency.host);
  const [seen, setSeen] = useState(latency.host);
  const id = useId();
  // The host can change elsewhere (Reset); show the saved one unless the person is mid-edit.
  if (latency.host !== seen) {
    setSeen(latency.host);
    setDraft(latency.host);
  }
  const problem = hostProblem(draft);
  const save = () => {
    if (!problem && draft.trim() !== latency.host) set({ host: draft.trim() });
  };
  return (
    <div className="flex flex-col gap-2 border-t border-border pt-2">
      <SwitchField
        label="Test internet latency"
        description={`Off by default. When on, Wi-Fi Radar → Traffic also sends one echo request (ping) to the host below every 2 seconds while that tab is open, to show your internet's delay. That host sees the requests and your public IP address; nothing else is sent.`}
        checked={latency.enabled}
        onCheckedChange={(enabled) => set({ enabled })}
      />
      <div className="flex flex-wrap items-start gap-2 pb-2">
        <label htmlFor={id} className="sr-only">
          Internet latency host
        </label>
        <div className="flex min-w-56 flex-1 flex-col gap-1 sm:max-w-xs">
          <input
            id={id}
            value={draft}
            spellCheck={false}
            autoComplete="off"
            onChange={(e) => setDraft(e.target.value)}
            onBlur={save}
            onKeyDown={(e) => {
              if (e.key === "Enter") save();
            }}
            aria-invalid={problem ? true : undefined}
            aria-describedby={`${id}-h`}
            className="h-8 w-full rounded-md border border-border bg-bg px-2 text-sm text-text shadow-[inset_0_1px_2px_var(--shadow-color)] focus:border-accent focus:outline-none focus-visible:shadow-[0_0_0_3px_var(--accent-soft)] aria-[invalid]:border-crit"
          />
          <span id={`${id}-h`} className={problem ? "text-xs text-crit" : "text-xs text-text-muted"}>
            {problem ?? (draft.trim() === latency.host ? `Pinging ${latency.host} when the check is on.` : "Press Enter to save.")}
          </span>
        </div>
        <Button size="sm" variant="ghost" onClick={() => set({ host: DEFAULT_LATENCY_HOST })} disabledReason={latency.host === DEFAULT_LATENCY_HOST ? "Already the default" : undefined}>
          Reset to {DEFAULT_LATENCY_HOST}
        </Button>
      </div>
    </div>
  );
}
