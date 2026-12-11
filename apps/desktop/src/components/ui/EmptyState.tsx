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

export function EmptyState({ icon: Icon, message, action, className }: EmptyStateProps) {
  return (
    <div
      className={cx(
        "flex flex-col items-center justify-center gap-3 rounded-md border border-dashed border-border px-6 py-10 text-center",
        className,
      )}
    >
      <Icon aria-hidden strokeWidth={1.5} className="size-6 text-text-faint" />
      <p className="max-w-sm text-sm text-text-muted">{message}</p>
      {action && (
        <Button size="sm" onClick={action.onClick} disabledReason={action.disabledReason}>
          {action.label}
        </Button>
      )}
    </div>
  );
}

export function ErrorState({ message, onRetry, className }: { message: string; onRetry?: () => void; className?: string }) {
  return (
    <div
      role="alert"
      className={cx(
        "flex flex-col items-center justify-center gap-3 rounded-md border border-crit/40 px-6 py-10 text-center",
        className,
      )}
    >
      <TriangleAlert aria-hidden strokeWidth={1.5} className="size-6 text-crit" />
      <p className="max-w-sm text-sm text-text">{message}</p>
      {onRetry && (
        <Button size="sm" onClick={onRetry}>
          Try again
        </Button>
      )}
    </div>
  );
}
