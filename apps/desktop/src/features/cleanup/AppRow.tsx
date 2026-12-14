import { memo } from "react";
import { AppWindow, Lock, ShoppingBag } from "lucide-react";
import type { InstalledApp } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { Tooltip } from "../../components/ui/Tooltip";
import { useExeIcon } from "../apps/AppIcon";
import { ageTone, appBytes, lastUsedLabel, size, uninstallBlocked, type AgeTone } from "./cleanupView";

const CHIP: Record<AgeTone, string> = {
  recent: "border-[color-mix(in_oklch,var(--ok)_35%,transparent)] bg-[color-mix(in_oklch,var(--ok)_12%,transparent)] text-text",
  old: "border-[color-mix(in_oklch,var(--warn)_40%,transparent)] bg-[color-mix(in_oklch,var(--warn)_14%,transparent)] text-text",
  unknown: "border-border bg-surface-2 text-text-muted",
};
const DOT: Record<AgeTone, string> = { recent: "bg-ok", old: "bg-warn", unknown: "bg-na" };

function AppTile({ app }: { app: InstalledApp }) {
  const exe = app.icon?.kind === "exe" ? app.icon.path : null;
  const fetched = useExeIcon(exe);
  const url = app.icon?.kind === "image" ? app.icon.url : fetched;
  const Fallback = app.kind === "store" ? ShoppingBag : AppWindow;
  return (
    <span aria-hidden className="fp-icon-tile size-9">
      {url ? <img src={url} alt="" width={22} height={22} className="size-[22px]" /> : <Fallback strokeWidth={1.75} className="size-4 text-text-faint" />}
    </span>
  );
}

interface AppRowProps {
  app: InstalledApp;
  nowS: number;
  oldDays: number;
  /** The largest size in the list, for the size bar. */
  maxBytes: number;
  selected: boolean;
  onToggle: (id: string) => void;
}

/** One installed app: tile, name and publisher, a size bar and the last-used chip. */
export const AppRow = memo(function AppRow({ app, nowS, oldDays, maxBytes, selected, onToggle }: AppRowProps) {
  const blocked = uninstallBlocked(app);
  const bytes = appBytes(app);
  const tone = ageTone(app, nowS, oldDays);
  const checkbox = (
    <input
      type="checkbox"
      checked={selected}
      disabled={blocked !== null}
      onChange={() => onToggle(app.id)}
      aria-label={blocked ? `${app.name} can't be uninstalled here: ${blocked}` : `Select ${app.name} to uninstall`}
      className="size-4 shrink-0 accent-[var(--accent)] disabled:cursor-not-allowed"
    />
  );
  return (
    <li
      className={cx(
        "flex items-center gap-3 rounded-md border px-3 py-2.5 transition-colors",
        selected ? "border-[color-mix(in_oklch,var(--accent)_45%,transparent)] bg-accent-soft" : "border-transparent hover:bg-surface-2",
      )}
    >
      {blocked ? (
        <Tooltip content={blocked}>
          <span tabIndex={0} className="inline-flex rounded-sm">
            {checkbox}
          </span>
        </Tooltip>
      ) : (
        checkbox
      )}
      <AppTile app={app} />
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <div className="flex min-w-0 items-center gap-2">
          <span className="truncate text-sm font-medium text-text">{app.name}</span>
          {app.protection && (
            <Tooltip content={app.protection.reason}>
              <span tabIndex={0} className="inline-flex shrink-0 items-center gap-1 rounded-full border border-border px-1.5 text-[11px] text-text-muted">
                <Lock aria-hidden className="size-3" />
                Protected
              </span>
            </Tooltip>
          )}
        </div>
        <span className="truncate text-xs text-text-muted">
          {[app.publisher, app.origin].filter(Boolean).join(" · ") || "Publisher not recorded"}
        </span>
      </div>
      <div className="hidden w-36 shrink-0 flex-col gap-1 sm:flex">
        <span className="text-right text-xs font-medium text-text tabular-nums">
          {bytes !== null ? `${app.size?.source === "reported" ? "~" : ""}${size(bytes)}` : "Size unknown"}
        </span>
        <span className="fp-bar h-1.5" aria-hidden>
          {bytes !== null && maxBytes > 0 && (
            <span className="fp-bar-fill fp-bar-size" style={{ transform: `scaleX(${Math.max(0.02, Math.min(1, bytes / maxBytes))})` }} />
          )}
        </span>
      </div>
      <span className={cx("inline-flex h-6 max-w-64 shrink-0 items-center gap-1.5 truncate rounded-full border px-2 text-xs", CHIP[tone])}>
        <span aria-hidden className={cx("size-1.5 shrink-0 rounded-full", DOT[tone])} />
        <span className="truncate">{lastUsedLabel(app, nowS)}</span>
      </span>
    </li>
  );
});
