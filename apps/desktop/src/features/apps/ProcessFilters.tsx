import { Search } from "lucide-react";
import type { KindFilter } from "./processView";

const FILTERS: { id: KindFilter; label: string }[] = [
  { id: "all", label: "All" },
  { id: "apps", label: "Apps" },
  { id: "background", label: "Background" },
  { id: "system", label: "System" },
];

interface ProcessFiltersProps {
  query: string;
  onQuery: (q: string) => void;
  filter: KindFilter;
  onFilter: (f: KindFilter) => void;
  counts: Record<KindFilter, number>;
}

export function ProcessFilters({ query, onQuery, filter, onFilter, counts }: ProcessFiltersProps) {
  return (
    <div className="flex flex-wrap items-center gap-3">
      <label className="relative flex min-w-56 flex-1 items-center sm:max-w-xs">
        <Search aria-hidden className="pointer-events-none absolute left-2.5 size-4 text-text-faint" />
        <span className="sr-only">Search running apps</span>
        <input
          type="search"
          value={query}
          onChange={(e) => onQuery(e.target.value)}
          placeholder="Search by name or publisher"
          className="h-8 w-full rounded-md border border-border bg-bg pr-2 pl-8 text-sm text-text shadow-[inset_0_1px_2px_var(--shadow-color)] placeholder:text-text-faint focus:border-accent focus:outline-none focus-visible:shadow-[0_0_0_3px_var(--accent-soft)]"
        />
      </label>
      <div role="radiogroup" aria-label="Show" className="fp-segmented">
        {FILTERS.map((f) => (
          <button
            key={f.id}
            type="button"
            role="radio"
            aria-checked={filter === f.id}
            onClick={() => onFilter(f.id)}
            className="fp-seg-item"
          >
            {f.label} <span className="tabular-nums text-text-faint">{counts[f.id]}</span>
          </button>
        ))}
      </div>
    </div>
  );
}
