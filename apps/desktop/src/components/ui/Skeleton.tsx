import { cx } from "../../lib/cx";

export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={cx("fp-skeleton rounded-sm bg-surface-2", className)} />;
}

export function PageSkeleton() {
  return (
    <div role="status" aria-label="Loading" className="flex flex-col gap-6">
      <Skeleton className="h-24 w-full rounded-lg" />
      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} className="h-32 rounded-lg" />
        ))}
      </div>
    </div>
  );
}
