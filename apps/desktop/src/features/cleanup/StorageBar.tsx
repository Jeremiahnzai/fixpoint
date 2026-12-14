import type { DriveSpace } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { storageState } from "../../lib/metricState";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { size } from "./cleanupView";

interface StorageBarProps {
  space: DriveSpace | null;
  /** Why the drive couldn't be read, when it couldn't. */
  note: string | null;
  className?: string;
}

/** The system drive: used against free, amber when low and red when critically low. */
export function StorageBar({ space, note, className }: StorageBarProps) {
  const total = space?.totalBytes ?? null;
  const free = space?.freeBytes ?? null;
  if (!space || total === null || free === null || total <= 0) {
    return (
      <div className={cx("flex flex-col gap-2", className)}>
        <div className="flex items-baseline justify-between gap-3 text-xs text-text-muted">
          <span>System drive</span>
          <span>—</span>
        </div>
        <div className="fp-bar h-2.5" aria-hidden />
        <p className="text-xs text-text-faint">{note ?? "Not available on this device"}</p>
      </div>
    );
  }
  const used = Math.max(0, total - free);
  const state = storageState(free, total);
  return (
    <div className={cx("flex flex-col gap-2", className)}>
      <div className="flex flex-wrap items-baseline justify-between gap-x-3 gap-y-1 text-xs">
        <span className="font-medium text-text">
          {space.mount} · <span className="tabular-nums">{size(free)}</span> free of <span className="tabular-nums">{size(total)}</span>
        </span>
        <StatusBadge tone={state.tone} label={state.label} />
      </div>
      <div
        role="meter"
        aria-label={`${space.mount} space used`}
        aria-valuemin={0}
        aria-valuemax={100}
        aria-valuenow={Math.round((used / total) * 100)}
        aria-valuetext={`${size(used)} used, ${size(free)} free`}
        className="fp-bar h-2.5"
      >
        <span
          className={cx("fp-bar-fill fp-bar-storage", state.tone === "warn" && "is-low", state.tone === "crit" && "is-critical")}
          style={{ transform: `scaleX(${used / total})` }}
        />
      </div>
    </div>
  );
}
