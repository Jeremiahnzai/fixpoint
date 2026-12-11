import { useLayoutEffect, useRef } from "react";
import { useVirtualizer } from "@tanstack/react-virtual";
import { ArrowDown, ArrowUp } from "lucide-react";
import type { ProcessInfo } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { useProcesses } from "./processStore";
import { ProcessRow, ROW_GRID, ROW_HEIGHT } from "./ProcessRow";
import type { SortDir, SortKey } from "./processView";

const COLUMNS: { key: SortKey | null; label: string; align?: "right" }[] = [
  { key: "name", label: "Name" },
  { key: "kind", label: "Type" },
  { key: "cpu", label: "CPU" },
  { key: "memory", label: "Memory", align: "right" },
  { key: "started", label: "Started" },
  { key: "publisher", label: "Publisher" },
  { key: null, label: "Action" },
];

/** Last render times (ms) of the table after a stream update, for the §8 budget check. */
function useRenderTiming(rows: readonly ProcessInfo[]) {
  const receivedAt = useProcesses((s) => s.receivedAt);
  useLayoutEffect(() => {
    if (!receivedAt) return;
    const w = window as unknown as { __fpProcessRenderMs?: number[] };
    const log = (w.__fpProcessRenderMs ??= []);
    log.push(performance.now() - receivedAt);
    if (log.length > 120) log.shift();
  }, [receivedAt, rows]);
}

interface ProcessTableProps {
  rows: readonly ProcessInfo[];
  sortKey: SortKey;
  sortDir: SortDir;
  onSort: (key: SortKey) => void;
  onEnd: (p: ProcessInfo) => void;
}

/** Virtualised: only the rows on screen exist in the DOM (§8: 300 processes ≤ 20 ms). */
export function ProcessTable({ rows, sortKey, sortDir, onSort, onEnd }: ProcessTableProps) {
  const scrollRef = useRef<HTMLDivElement>(null);
  // eslint-disable-next-line react-hooks/incompatible-library -- the virtualizer is read during render on purpose
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    overscan: 8,
    getItemKey: (i) => rows[i]?.pid ?? i,
  });
  useRenderTiming(rows);

  return (
    <div role="table" aria-label="Running processes" aria-rowcount={rows.length + 1} className="flex min-h-0 flex-1 flex-col">
      <div role="rowgroup">
        <div role="row" aria-rowindex={1} className={cx(ROW_GRID, "h-9 border-b border-border text-xs text-text-muted")}>
          {COLUMNS.map((c) => {
            const active = c.key !== null && c.key === sortKey;
            const Arrow = sortDir === "asc" ? ArrowUp : ArrowDown;
            return (
              <div
                key={c.label}
                role="columnheader"
                aria-sort={active ? (sortDir === "asc" ? "ascending" : "descending") : undefined}
                className={cx(c.align === "right" && "text-right", c.key === null && "sr-only")}
              >
                {c.key === null ? (
                  c.label
                ) : (
                  <button
                    type="button"
                    onClick={() => c.key && onSort(c.key)}
                    className={cx("inline-flex items-center gap-1 rounded-sm hover:text-text", active && "font-medium text-text")}
                  >
                    {c.label}
                    {active && <Arrow aria-hidden className="size-3" />}
                  </button>
                )}
              </div>
            );
          })}
        </div>
      </div>
      <div ref={scrollRef} role="rowgroup" className="min-h-0 flex-1 overflow-y-auto">
        <div className="relative" style={{ height: virtualizer.getTotalSize() }}>
          {virtualizer.getVirtualItems().map((item) => {
            const p = rows[item.index];
            if (!p) return null;
            return (
              <ProcessRow
                key={item.key}
                p={p}
                index={item.index}
                style={{ height: ROW_HEIGHT, transform: `translateY(${item.start}px)` }}
                onEnd={onEnd}
              />
            );
          })}
        </div>
      </div>
    </div>
  );
}
