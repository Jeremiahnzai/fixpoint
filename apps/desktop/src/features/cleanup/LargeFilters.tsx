import { Check } from "lucide-react";
import { cx } from "../../lib/cx";
import type { LargeFilter } from "./cleanupView";
import { useFiles } from "./filesStore";

const FILTERS: { key: keyof LargeFilter; label: string }[] = [
  { key: "installers", label: "Installers (.exe/.msi) in Downloads" },
  { key: "old", label: "Older than 6 months" },
];

/** Toggle chips that narrow the large-file list. */
export function LargeFilters() {
  const filter = useFiles((s) => s.filter);
  const setFilter = useFiles((s) => s.setFilter);
  return (
    <div role="group" aria-label="Filters" className="flex flex-wrap gap-2">
      {FILTERS.map(({ key, label }) => (
        <button
          key={key}
          type="button"
          aria-pressed={filter[key]}
          onClick={() => setFilter({ [key]: !filter[key] })}
          className={cx(
            "fp-btn inline-flex h-7 items-center gap-1.5 rounded-full border px-3 text-xs",
            filter[key] ? "border-[color-mix(in_oklch,var(--accent)_50%,transparent)] bg-accent-soft text-text" : "border-border text-text-muted hover:text-text",
          )}
        >
          {filter[key] && <Check aria-hidden className="size-3.5 text-accent" />}
          {label}
        </button>
      ))}
    </div>
  );
}
