import { useId, type ReactNode } from "react";
import { cx } from "../../lib/cx";

interface CardProps {
  title?: string;
  actions?: ReactNode;
  className?: string;
  children: ReactNode;
}

export function Card({ title, actions, className, children }: CardProps) {
  const id = useId();
  return (
    <section
      aria-labelledby={title ? id : undefined}
      className={cx("rounded-lg border border-border bg-surface-1 p-5 shadow-1", className)}
    >
      {title && (
        <header className="mb-4 flex min-h-7 flex-wrap items-center justify-between gap-2">
          <h2 id={id} className="text-sm font-semibold text-text">
            {title}
          </h2>
          {actions}
        </header>
      )}
      {children}
    </section>
  );
}
