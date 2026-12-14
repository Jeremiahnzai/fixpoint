import type { ReactNode } from "react";
import { AppWindow, MonitorOff } from "lucide-react";
import type { AppInventory } from "../../lib/bindings";
import { EmptyState, ErrorState } from "../../components/ui/EmptyState";
import { AppListSkeleton } from "./AppList";
import { shownInventory, useApps } from "./appsStore";

/** Renders `children` with the installed-app list once there is one; otherwise its loading or missing state. */
export function InventoryGate({ children }: { children: (inv: AppInventory) => ReactNode }) {
  const inventory = useApps((s) => s.inventory);
  const load = useApps((s) => s.load);
  const inv = shownInventory(inventory);
  if (inv) return <>{children(inv)}</>;
  switch (inventory.status) {
    case "preview":
      return <EmptyState icon={MonitorOff} message="Browser preview has no system access, so installed apps can't be listed here." />;
    case "unavailable":
      return <EmptyState icon={AppWindow} title="Installed apps couldn't be listed" message={inventory.reason} />;
    case "error":
      return <ErrorState message={`Couldn't list installed apps: ${inventory.message}`} onRetry={() => void load()} />;
    default:
      return <AppListSkeleton />;
  }
}
