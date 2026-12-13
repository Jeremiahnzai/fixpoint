import { cx } from "../../lib/cx";

/** Shimmering placeholder (the shimmer is a transform-only sweep; off with reduced motion). */
export function Skeleton({ className }: { className?: string }) {
  return <div aria-hidden className={cx("fp-skeleton rounded-sm", className)} />;
}

export function PageSkeleton() {
  return (
    <div role="status" aria-label="Loading" className="flex flex-col gap-6">
      <Skeleton className="h-28 w-full rounded-lg" />
      <div className="grid grid-cols-2 gap-4 lg:grid-cols-4">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} className="h-36 rounded-lg" />
        ))}
      </div>
      <Skeleton className="h-48 w-full rounded-lg" />
    </div>
  );
}
