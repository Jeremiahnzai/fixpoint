import { ChevronRight } from "lucide-react";
import type { RepairGuide } from "../../lib/bindings";
import { cx } from "../../lib/cx";

/** Step-by-step guides for what FixPoint won't do itself (high risk or your choice, H6). */
export function GuideList({ guides, focus }: { guides: readonly RepairGuide[]; focus: string | null }) {
  return (
    <ul className="flex flex-col gap-2">
      {guides.map((g) => (
        <li key={g.id}>
          <details
            open={focus === g.id || undefined}
            data-focused={focus === g.id || undefined}
            className={cx("group rounded-md border border-border bg-surface-2/40 p-3.5", focus === g.id && "border-accent ring-1 ring-accent")}
          >
            <summary className="flex cursor-pointer list-none items-start gap-2 rounded-sm text-sm font-medium text-text">
              <ChevronRight aria-hidden className="mt-0.5 size-4 shrink-0 transition-quick group-open:rotate-90" />
              <span>{g.title}</span>
            </summary>
            <div className="mt-2 flex flex-col gap-2 pl-6">
              <p className="text-xs text-text-muted">{g.summary}</p>
              <ol className="list-decimal space-y-1 pl-4 text-sm text-text">
                {g.steps.map((s) => (
                  <li key={s}>{s}</li>
                ))}
              </ol>
              <p className="text-xs text-text-faint">Why FixPoint doesn't do this: {g.whyGuided}</p>
            </div>
          </details>
        </li>
      ))}
    </ul>
  );
}
