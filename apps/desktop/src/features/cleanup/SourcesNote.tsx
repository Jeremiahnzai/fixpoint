import { Info } from "lucide-react";
import type { AppInventory } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { Tooltip } from "../../components/ui/Tooltip";
import { sourceLabel } from "./cleanupView";

/** Where "last used" comes from, which sources were readable, and what couldn't be listed. */
export function SourcesNote({ inventory }: { inventory: AppInventory }) {
  return (
    <div className="flex flex-col gap-1.5 text-xs text-text-muted">
      <p className="flex flex-wrap items-center gap-x-2 gap-y-1">
        <span>Last used is read</span>
        {inventory.sources.map((s) => (
          <Tooltip key={s.source} content={s.note}>
            <span
              tabIndex={0}
              className={cx(
                "inline-flex items-center gap-1 rounded-full border px-2 py-0.5",
                s.available ? "border-border text-text" : "border-dashed border-border text-text-faint",
              )}
            >
              {sourceLabel(s.source)}
              {!s.available && <span className="sr-only"> (not available: {s.note})</span>}
              <Info aria-hidden className="size-3 opacity-60" />
            </span>
          </Tooltip>
        ))}
        <span>· the newest wins. File access times are never used.</span>
      </p>
      {inventory.notes.map((n) => (
        <p key={n} className="text-text-faint">
          {n}
        </p>
      ))}
    </div>
  );
}
