import { useId, type ReactNode } from "react";
import type { LucideIcon } from "lucide-react";
import { cx } from "../../lib/cx";

interface CardProps {
  title?: string;
  /** A small icon in a tinted circle before the title. */
  icon?: LucideIcon;
  /** One quiet line under the title. */
  description?: ReactNode;
  actions?: ReactNode;
  /** Lifts 1 px and brightens its border on hover (cards you act on). */
  interactive?: boolean;
  className?: string;
  children: ReactNode;
}

export function Card({ title, icon: Icon, description, actions, interactive, className, children }: CardProps) {
  const id = useId();
  return (
    <section
      aria-labelledby={title ? id : undefined}
      className={cx("fp-card p-5", interactive && "fp-lift", className)}
    >
      {title && (
        <header className="mb-4 flex min-h-8 flex-wrap items-start justify-between gap-x-3 gap-y-2">
          <div className="flex min-w-0 items-center gap-3">
            {Icon && (
              <span
                aria-hidden
                className="flex size-8 shrink-0 items-center justify-center rounded-full bg-accent-soft text-accent shadow-[inset_0_0_0_1px_var(--accent-glow)]"
              >
                <Icon strokeWidth={1.75} className="size-4" />
              </span>
            )}
            <div className="flex min-w-0 flex-col gap-0.5">
              <h2 id={id} className="text-base font-semibold tracking-tight text-text">
                {title}
              </h2>
              {description && <p className="text-xs text-text-muted">{description}</p>}
            </div>
          </div>
          {actions}
        </header>
      )}
      {children}
    </section>
  );
}
