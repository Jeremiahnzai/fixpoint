import { useDeferredValue, useMemo, useState, type ReactNode } from "react";
import { AppWindow, CircleCheck, TriangleAlert, X } from "lucide-react";
import type { ProcessInfo } from "../../lib/bindings";
import { NOT_YET } from "../../lib/notYet";
import { cx } from "../../lib/cx";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState, ErrorState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { useProcesses, useProcessSubscription } from "./processStore";
import { countByFilter, defaultDir, visibleRows, type KindFilter, type SortDir, type SortKey } from "./processView";
import type { EndResult } from "./endTask";
import { EndTaskSheet } from "./EndTaskSheet";
import { ProcessFilters } from "./ProcessFilters";
import { ProcessTable } from "./ProcessTable";

export function RunningTab() {
  useProcessSubscription();
  const status = useProcesses((s) => s.status);
  const error = useProcesses((s) => s.error);
  const rows = useProcesses((s) => s.rows);
  const [query, setQuery] = useState("");
  const [filter, setFilter] = useState<KindFilter>("all");
  const [sort, setSort] = useState<{ key: SortKey; dir: SortDir }>({ key: "cpu", dir: "desc" });
  const [target, setTarget] = useState<ProcessInfo | null>(null);
  const [result, setResult] = useState<EndResult | null>(null);
  const deferredQuery = useDeferredValue(query);

  const all = useMemo(() => [...rows.values()], [rows]);
  const counts = useMemo(() => countByFilter(all), [all]);
  const shown = useMemo(
    () => visibleRows(all, filter, deferredQuery, sort.key, sort.dir),
    [all, filter, deferredQuery, sort],
  );

  const onSort = (key: SortKey) =>
    setSort((s) => (s.key === key ? { key, dir: s.dir === "asc" ? "desc" : "asc" } : { key, dir: defaultDir(key) }));

  return (
    <Card title="Running apps" className="flex h-[calc(100vh-11rem)] min-h-96 flex-col">
      <div className="flex min-h-0 flex-1 flex-col gap-3">
        <ProcessFilters query={query} onQuery={setQuery} filter={filter} onFilter={setFilter} counts={counts} />
        {result && <ResultBanner result={result} onDismiss={() => setResult(null)} />}
        {error && rows.size > 0 && (
          <p className="text-xs text-warn">The last refresh failed ({error}). Showing the previous list.</p>
        )}
        <Body status={status} error={error} empty={rows.size === 0}>
          {shown.length === 0 ? (
            <EmptyState icon={AppWindow} message="Nothing matches this search or filter." />
          ) : (
            <ProcessTable rows={shown} sortKey={sort.key} sortDir={sort.dir} onSort={onSort} onEnd={setTarget} />
          )}
        </Body>
      </div>
      <EndTaskSheet target={target} onClose={() => setTarget(null)} onResult={setResult} />
    </Card>
  );
}

function Body({
  status,
  error,
  empty,
  children,
}: {
  status: string;
  error: string | null;
  empty: boolean;
  children: ReactNode;
}) {
  if (status === "preview") return <EmptyState icon={AppWindow} message={NOT_YET.desktopOnly} />;
  if (status === "error" && empty) return <ErrorState message={error ?? "Couldn't read the process list."} />;
  if (empty)
    return (
      <div aria-busy className="flex flex-col gap-2" aria-label="Loading running apps">
        {Array.from({ length: 8 }, (_, i) => (
          <Skeleton key={i} className="h-8 w-full" />
        ))}
      </div>
    );
  return <>{children}</>;
}

function ResultBanner({ result, onDismiss }: { result: EndResult; onDismiss: () => void }) {
  const Icon = result.tone === "ok" ? CircleCheck : TriangleAlert;
  return (
    <div
      role="status"
      className={cx(
        "flex items-center gap-2 rounded-md border px-3 py-2 text-sm",
        result.tone === "ok" && "border-ok/40 text-ok",
        result.tone === "warn" && "border-warn/40 text-warn",
        result.tone === "crit" && "border-crit/40 text-crit",
      )}
    >
      <Icon aria-hidden className="size-4 shrink-0" />
      <span className="flex-1 text-text">{result.message}</span>
      <Button variant="ghost" size="sm" aria-label="Dismiss" onClick={onDismiss}>
        <X aria-hidden className="size-4" />
      </Button>
    </div>
  );
}
