import { useId, type ReactNode } from "react";
import { cx } from "../../lib/cx";

interface CardProps {
  title?: string;
  /** One quiet line under the title. */
  description?: ReactNode;
  actions?: ReactNode;
  /** Lifts 1 px and brightens its border on hover (cards you act on). */
  interactive?: boolean;
  className?: string;
  children: ReactNode;
}

export function Card({ title, description, actions, interactive, className, children }: CardProps) {
  const id = useId();
  return (
    <section
      aria-labelledby={title ? id : undefined}
      className={cx("fp-card p-5", interactive && "fp-lift", className)}
    >
      {title && (
        <header className="mb-4 flex min-h-8 flex-wrap items-start justify-between gap-x-3 gap-y-2">
          <div className="flex min-w-0 flex-col gap-0.5">
            <h2 id={id} className="text-base font-semibold tracking-tight text-text">
              {title}
            </h2>
            {description && <p className="text-xs text-text-muted">{description}</p>}
          </div>
          {actions}
        </header>
      )}
      {children}
    </section>
  );
}
