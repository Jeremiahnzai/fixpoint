import type { AppUsage } from "../../lib/bindings";
import { appLabel, usageDuration } from "./usageStore";

/** Folds the tail into "Other" so the list stays readable; it is never given a colour of its own. */
export function topApps(apps: readonly AppUsage[], limit: number): AppUsage[] {
  const sorted = [...apps].sort((a, b) => b.seconds - a.seconds || a.exe.localeCompare(b.exe));
  if (sorted.length <= limit) return sorted;
  const rest = sorted.slice(limit - 1).reduce((sum, a) => sum + a.seconds, 0);
  return [...sorted.slice(0, limit - 1), { exe: "Other apps", seconds: rest }];
}

/** One series, ranked: a single accent hue, labels and values in text colours, no legend. */
export function UsageBars({ apps, limit = 10, label }: { apps: readonly AppUsage[]; limit?: number; label: string }) {
  const rows = topApps(apps, limit);
  const max = Math.max(1, ...rows.map((a) => a.seconds));
  return (
    <ul aria-label={label} className="fp-stagger flex flex-col gap-2.5">
      {rows.map((a) => {
        const text = `${appLabel(a.exe)}: ${usageDuration(a.seconds)}`;
        return (
          <li key={a.exe} title={text} className="grid grid-cols-[minmax(0,11rem)_1fr_5rem] items-center gap-3 text-sm">
            <span className="flex min-w-0 items-center gap-2.5">
              <AppBadge name={appLabel(a.exe)} other={a.exe === "Other apps"} />
              <span className="truncate text-text">{appLabel(a.exe)}</span>
            </span>
            <span aria-hidden className="h-2 rounded-r-[4px] bg-surface-2">
              <span
                className="block h-full rounded-r-[4px] bg-accent"
                style={{ width: `${Math.max(1, (a.seconds / max) * 100)}%` }}
              />
            </span>
            <span className="text-right text-text-muted tabular-nums">{usageDuration(a.seconds)}</span>
          </li>
        );
      })}
    </ul>
  );
}

/** Usage only knows executable names, so the app is marked by its initial in a neutral tile (no invented icon). */
function AppBadge({ name, other }: { name: string; other: boolean }) {
  return (
    <span aria-hidden className="flex size-7 shrink-0 items-center justify-center rounded-sm border border-border bg-surface-2 text-xs font-semibold text-text-muted">
      {other ? "…" : name.charAt(0).toUpperCase()}
    </span>
  );
}
