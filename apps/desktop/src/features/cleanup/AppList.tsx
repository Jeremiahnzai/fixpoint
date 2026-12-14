import type { InstalledApp } from "../../lib/bindings";
import { Skeleton } from "../../components/ui/Skeleton";
import { appBytes } from "./cleanupView";
import { AppRow } from "./AppRow";
import { useApps } from "./appsStore";

interface AppListProps {
  apps: readonly InstalledApp[];
  nowS: number;
  oldDays: number;
  label: string;
}

/** A list of app rows; ticking one adds it to the uninstall selection. */
export function AppList({ apps, nowS, oldDays, label }: AppListProps) {
  const selected = useApps((s) => s.selected);
  const toggle = useApps((s) => s.toggle);
  const maxBytes = apps.reduce((m, a) => Math.max(m, appBytes(a) ?? 0), 0);
  return (
    <ul aria-label={label} className="flex flex-col gap-1">
      {apps.map((a) => (
        <AppRow key={a.id} app={a} nowS={nowS} oldDays={oldDays} maxBytes={maxBytes} selected={selected.includes(a.id)} onToggle={toggle} />
      ))}
    </ul>
  );
}

export function AppListSkeleton() {
  return (
    <div role="status" aria-label="Loading installed apps" className="flex flex-col gap-2">
      {[0, 1, 2, 3, 4].map((i) => (
        <div key={i} className="flex items-center gap-3 px-3 py-2.5">
          <Skeleton className="size-4" />
          <Skeleton className="size-9 rounded-[10px]" />
          <div className="flex flex-1 flex-col gap-1.5">
            <Skeleton className="h-3.5 w-48" />
            <Skeleton className="h-3 w-32" />
          </div>
          <Skeleton className="hidden h-3 w-36 sm:block" />
          <Skeleton className="h-6 w-44 rounded-full" />
        </div>
      ))}
    </div>
  );
}
