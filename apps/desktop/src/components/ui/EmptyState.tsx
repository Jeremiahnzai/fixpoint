import { TriangleAlert, type LucideIcon } from "lucide-react";
import { cx } from "../../lib/cx";
import { Button } from "./Button";

export interface StateAction {
  label: string;
  onClick?: () => void;
  /** Disables the action and explains why. */
  disabledReason?: string;
}

interface EmptyStateProps {
  icon: LucideIcon;
  /** One sentence. */
  message: string;
  action?: StateAction;
  className?: string;
}

/** A designed empty state: a small line illustration around the icon, one sentence, at most one action. */
export function EmptyState({ icon, message, action, className }: EmptyStateProps) {
  return (
    <div className={cx("flex flex-col items-center justify-center gap-4 px-6 py-10 text-center", className)}>
      <Illustration icon={icon} />
      <p className="max-w-sm text-sm text-text-muted">{message}</p>
      {action && (
        <Button size="sm" onClick={action.onClick} disabledReason={action.disabledReason}>
          {action.label}
        </Button>
      )}
    </div>
  );
}

/** Concentric line rings with three orbit dots, the icon in a raised tile at the centre. Pure SVG + CSS. */
function Illustration({ icon: Icon }: { icon: LucideIcon }) {
  return (
    <div aria-hidden className="relative flex size-24 items-center justify-center">
      <svg viewBox="0 0 96 96" className="absolute inset-0 size-full text-border-strong" fill="none">
        <circle cx="48" cy="48" r="46" stroke="currentColor" strokeOpacity="0.35" strokeDasharray="2 5" />
        <circle cx="48" cy="48" r="34" stroke="currentColor" strokeOpacity="0.6" />
        <circle cx="48" cy="2" r="2" fill="var(--accent)" fillOpacity="0.7" />
        <circle cx="14" cy="48" r="1.5" fill="currentColor" />
        <circle cx="82" cy="60" r="1.5" fill="currentColor" />
      </svg>
      <span className="fp-card relative flex size-12 items-center justify-center rounded-md">
        <Icon strokeWidth={1.5} className="size-5 text-text-muted" />
      </span>
    </div>
  );
}

export function ErrorState({ message, onRetry, className }: { message: string; onRetry?: () => void; className?: string }) {
  return (
    <div
      role="alert"
      className={cx(
        "flex flex-col items-center justify-center gap-3 rounded-md border border-crit/40 bg-crit/5 px-6 py-10 text-center",
        className,
      )}
    >
      <span className="flex size-10 items-center justify-center rounded-full bg-crit/10">
        <TriangleAlert aria-hidden strokeWidth={1.5} className="size-5 text-crit" />
      </span>
      <p className="max-w-sm text-sm text-text">{message}</p>
      {onRetry && (
        <Button size="sm" onClick={onRetry}>
          Try again
        </Button>
      )}
    </div>
  );
}
