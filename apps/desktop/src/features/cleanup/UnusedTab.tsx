import { useState } from "react";
import { ChevronDown, PartyPopper } from "lucide-react";
import type { AppInventory } from "../../lib/bindings";
import { Card } from "../../components/ui/Card";
import { EmptyState } from "../../components/ui/EmptyState";
import { appBytes, noRecordApps, size, sumBytes, unusedApps } from "./cleanupView";
import { useApps } from "./appsStore";
import { AppList } from "./AppList";
import { InventoryGate } from "./InventoryGate";
import { SourcesNote } from "./SourcesNote";

function DaysPicker({ choices, days, onPick }: { choices: number[]; days: number; onPick: (d: number) => void }) {
  return (
    <div role="radiogroup" aria-label="Not opened for at least" className="fp-segmented">
      {choices.map((d) => (
        <button key={d} type="button" role="radio" aria-checked={d === days} onClick={() => onPick(d)} className="fp-seg-item">
          {d}+ days
        </button>
      ))}
    </div>
  );
}

function UnusedList({ inventory, nowS }: { inventory: AppInventory; nowS: number }) {
  const picked = useApps((s) => s.days);
  const setDays = useApps((s) => s.setDays);
  const [showNoRecord, setShowNoRecord] = useState(false);
  const days = picked ?? inventory.defaultDays;
  const unused = unusedApps(inventory, days, nowS);
  const noRecord = noRecordApps(inventory, days, nowS);
  const historyKnown = inventory.sources.some((s) => s.available);

  return (
    <Card
      title="Unused apps"
      description={
        unused.length > 0
          ? `${unused.length} not opened in ${days}+ days · ${size(sumBytes(unused, appBytes))}, largest first`
          : `Apps not opened in ${days}+ days, largest first`
      }
      actions={<DaysPicker choices={inventory.dayChoices} days={days} onPick={setDays} />}
    >
      <div className="flex flex-col gap-4">
        {unused.length > 0 ? (
          <AppList apps={unused} nowS={nowS} oldDays={days} label={`Apps not opened in ${days} or more days`} />
        ) : (
          <EmptyState
            icon={PartyPopper}
            art="clear"
            title={historyKnown ? "Nothing unused" : "No launch history to go on"}
            message={
              historyKnown
                ? `Every app with a record of use was opened in the last ${days} days.`
                : "Windows didn't share when apps were last opened, so none are called unused. All installed apps are still listed."
            }
          />
        )}
        {noRecord.length > 0 && (
          <section className="flex flex-col gap-2 border-t border-border pt-4">
            <button
              type="button"
              aria-expanded={showNoRecord}
              onClick={() => setShowNoRecord((v) => !v)}
              className="flex items-center gap-2 self-start text-sm font-medium text-text hover:text-accent"
            >
              <ChevronDown aria-hidden className={`size-4 transition-transform ${showNoRecord ? "" : "-rotate-90"}`} />
              No record of use ({noRecord.length} · {size(sumBytes(noRecord, appBytes))})
            </button>
            <p className="text-xs text-text-muted">
              No source knows when these were last opened. That isn't proof they're unused: some run in the background or start another
              way.
            </p>
            {showNoRecord && <AppList apps={noRecord} nowS={nowS} oldDays={days} label="Apps with no record of use" />}
          </section>
        )}
        <SourcesNote inventory={inventory} />
      </div>
    </Card>
  );
}

export function UnusedTab({ nowS }: { nowS: number }) {
  return <InventoryGate>{(inv) => <UnusedList inventory={inv} nowS={nowS} />}</InventoryGate>;
}
