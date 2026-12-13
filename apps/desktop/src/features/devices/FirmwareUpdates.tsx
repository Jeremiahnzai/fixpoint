import { Search, Settings } from "lucide-react";
import type { FirmwareUpdate } from "../../lib/bindings";
import { hrefFor } from "../../app/router";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { ProgressRow } from "../../components/ui/ProgressRow";
import { StatusBadge } from "../../components/ui/StatusBadge";
import type { Tone } from "../../lib/status";
import { inDesktopApp } from "../../lib/ipc";
import { NOT_YET } from "../../lib/notYet";
import { useDrivers } from "./driversStore";
import { useElapsedS } from "./useElapsed";

const URGENCY_TONE: Record<string, Tone> = { critical: "crit", high: "warn", medium: "accent", low: "na" };

/** "Urgency: high", or nothing when fwupd didn't say. */
export function urgencyBadge(urgency: string | null | undefined): { tone: Tone; label: string } | null {
  if (!urgency) return null;
  return { tone: URGENCY_TONE[urgency] ?? "na", label: `Urgency: ${urgency}` };
}

function UpdateRow({ u }: { u: FirmwareUpdate }) {
  const badge = urgencyBadge(u.urgency);
  const meta = [
    `${u.installedVersion ?? "—"} → ${u.version}`,
    u.releaseDate ? `released ${u.releaseDate}` : null,
    u.remote ? `from ${u.remote}` : null,
    u.needsRestart ? "needs a restart" : null,
  ]
    .filter(Boolean)
    .join(" · ");
  return (
    <li className="flex flex-wrap items-start justify-between gap-2 rounded-md border border-border bg-surface-2/40 p-3">
      <div className="flex min-w-0 flex-col gap-0.5">
        <span className="text-sm font-medium text-text">{u.device}</span>
        {(u.summary || u.vendor) && <span className="text-xs text-text-muted">{u.summary ?? u.vendor}</span>}
        <span className="text-xs text-text-faint">{meta}</span>
      </div>
      {badge && <StatusBadge tone={badge.tone} label={badge.label} />}
    </li>
  );
}

/** Firmware updates fwupd knows of (Linux, §9). Listed only: the user installs them. */
export function FirmwareUpdates() {
  const { status, firmwareSearching, firmwareStartedMs, firmwareError, searchFirmware } = useDrivers();
  const elapsed = useElapsedS(firmwareStartedMs);
  const firmware = status?.firmware ?? null;
  if (!firmware) return null;
  const desktop = inDesktopApp();
  const allowed = status?.lookupsAllowed ?? false;
  const reason = !desktop
    ? NOT_YET.desktopOnly
    : firmware.unavailable
      ? firmware.unavailable
      : !allowed
        ? "Driver lookups are off. Turn them on in Settings, under Network."
        : firmwareSearching
          ? "Already asking fwupd"
          : undefined;
  const last = firmware.last ?? null;
  const updates = last?.updates ?? [];

  const action = (
    <Button size="sm" icon={Search} onClick={() => void searchFirmware()} disabledReason={reason}>
      Ask fwupd
    </Button>
  );
  return (
    <Card title="Firmware updates" actions={action}>
      <div className="flex flex-col gap-3">
        {firmware.unavailable && <CapabilityNote>{firmware.unavailable}</CapabilityNote>}
        {!firmware.unavailable && !allowed && (
          <CapabilityNote
            action={
              <Button size="sm" variant="ghost" icon={Settings} onClick={() => (window.location.hash = hrefFor("/settings"))}>
                Open Settings
              </Button>
            }
          >
            Driver lookups are off. When you turn them on, FixPoint can ask this PC's fwupd service which firmware
            updates it already knows of. FixPoint doesn't download or install firmware.
          </CapabilityNote>
        )}
        {!firmwareSearching && allowed && !firmware.unavailable && !last && !firmwareError && (
          <p className="text-sm text-text-muted">Not asked yet this session. Asking reads fwupd's list only.</p>
        )}
        {firmwareSearching && <ProgressRow stage="Asking fwupd" percent={null} elapsedS={elapsed} />}
        {firmwareError && <p className="text-sm text-crit">{firmwareError}</p>}
        {last && updates.length === 0 && (
          <p className="text-sm text-text-muted">
            fwupd has no firmware updates for this PC. It refreshes its list on its own schedule; run{" "}
            <code>fwupdmgr refresh</code> to check now.
          </p>
        )}
        {updates.length > 0 && (
          <>
            <ul className="flex flex-col gap-2">
              {updates.map((u) => (
                <UpdateRow key={`${u.device}-${u.version}`} u={u} />
              ))}
            </ul>
            <p className="text-xs text-text-faint">
              Install these with your software app (GNOME Software, KDE Discover) or <code>fwupdmgr update</code>. Keep
              the PC plugged in and don't switch it off while firmware installs. FixPoint only lists them.
            </p>
          </>
        )}
      </div>
    </Card>
  );
}
