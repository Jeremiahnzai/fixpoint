import type { ReactNode } from "react";
import { Info } from "lucide-react";
import { cx } from "../../lib/cx";

/** Inline, muted note explaining a platform limit or a manual check (H8). */
export function CapabilityNote({ children, action, className }: { children: ReactNode; action?: ReactNode; className?: string }) {
  return (
    <div
      role="note"
      className={cx(
        "flex flex-wrap items-start gap-2.5 rounded-md border border-border bg-surface-2/60 px-3 py-2.5 text-sm text-text-muted",
        className,
      )}
    >
      <Info aria-hidden className="mt-0.5 size-4 shrink-0 text-text-faint" />
      <div className="min-w-0 flex-1">{children}</div>
      {action}
    </div>
  );
}
