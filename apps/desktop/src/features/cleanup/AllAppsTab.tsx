import { useDeferredValue, useState } from "react";
import { Ruler, Search, SearchX } from "lucide-react";
import type { AppInventory } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { matchesQuery } from "./cleanupView";
import { useApps } from "./appsStore";
import { AppList } from "./AppList";
import { InventoryGate } from "./InventoryGate";
import { SourcesNote } from "./SourcesNote";

function AllList({ inventory, nowS }: { inventory: AppInventory; nowS: number }) {
  const [query, setQuery] = useState("");
  const deferred = useDeferredValue(query);
  const measured = useApps((s) => s.measured);
  const loading = useApps((s) => s.inventory.status === "loading");
  const load = useApps((s) => s.load);
  const days = useApps((s) => s.days) ?? inventory.defaultDays;
  const apps = inventory.apps.filter((a) => matchesQuery(a, deferred));
  const protectedCount = inventory.apps.filter((a) => a.protection).length;

  return (
    <Card
      title="All installed apps"
      description={`${inventory.apps.length} apps · ${protectedCount} protected · sizes ${measured ? "measured on disk" : "as installers reported them (~)"}`}
      actions={
        <Button
          size="sm"
          icon={Ruler}
          onClick={() => void load(true)}
          disabledReason={measured ? "Folder sizes are already measured." : loading ? "Still listing apps…" : undefined}
        >
          {loading && !measured ? "Measuring…" : "Measure folder sizes"}
        </Button>
      }
    >
      <div className="flex flex-col gap-4">
        <label className="relative flex max-w-sm items-center">
          <Search aria-hidden className="pointer-events-none absolute left-2.5 size-4 text-text-faint" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search by name or publisher"
            aria-label="Search installed apps"
            className="h-8 w-full rounded-sm border border-border bg-bg pr-3 pl-8 text-sm text-text placeholder:text-text-faint focus:border-border-strong focus:outline-none"
          />
        </label>
        {apps.length > 0 ? (
          <AppList apps={apps} nowS={nowS} oldDays={days} label="Installed apps" />
        ) : (
          <EmptyState icon={SearchX} message={`No installed app matches "${deferred.trim()}".`} />
        )}
        <SourcesNote inventory={inventory} />
      </div>
    </Card>
  );
}

export function AllAppsTab({ nowS }: { nowS: number }) {
  return <InventoryGate>{(inv) => <AllList inventory={inv} nowS={nowS} />}</InventoryGate>;
}
