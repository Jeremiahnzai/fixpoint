import { afterAll, beforeAll, describe, expect, it } from "vitest";
import { act, cleanup, render } from "@testing-library/react";
import type { ProcessInfo, ProcessMessage } from "../../lib/bindings";
import { applyProcessMessage, useProcesses } from "./processStore";
import { visibleRows } from "./processView";
import { ProcessTable } from "./ProcessTable";

/**
 * Coarse CI guard for §8 (300 processes, ≤ 20 ms): only visible rows are in the DOM, and a refresh
 * (fold diff → sort → React commit) stays bounded. happy-dom is several times slower than WebView2
 * at creating DOM, so the limit is loose: it catches losing virtualisation (all 300 rows rendered),
 * not small slowdowns. This file runs in the "perf" project (vite.config.ts), alone and after the
 * other tests, so it doesn't share the CPU with them. The real 20 ms figure
 * is measured in the app over DevTools (docs/SIZE_REPORT.md).
 */
const HAPPY_DOM_GUARD_MS = 150;
/** 40 refreshes at happy-dom speed, sharing the CPU with the suite: allow more than Vitest's 5 s.
 *  The test judges the median refresh above, not its own run time. */
const RUN_TIMEOUT_MS = 30_000;
const N = 300;
const KINDS = ["foreground", "background", "system", "user"] as const;

function proc(pid: number, cpuTenths: number): ProcessInfo {
  return {
    pid,
    name: `process-${pid}.exe`,
    description: pid % 3 === 0 ? `Process ${pid}` : null,
    exePath: null,
    kind: KINDS[pid % 4] ?? "background",
    cpuTenths,
    memoryTenthMib: 1000 + pid * 7,
    startedUnixS: 1_765_000_000 + pid,
    publisher: pid % 2 ? { kind: "value", data: "Example Corp" } : { kind: "notSupported", data: { reason: "x" } },
    end: pid % 4 === 2 ? { kind: "blocked", reason: "System process" } : { kind: "allowed" },
  };
}

beforeAll(() => {
  // happy-dom has no layout: give the scroll area a real window's height so rows render.
  Object.defineProperty(HTMLElement.prototype, "clientHeight", { configurable: true, get: () => 700 });
  Object.defineProperty(HTMLElement.prototype, "clientWidth", { configurable: true, get: () => 1200 });
});
afterAll(() => {
  cleanup();
  delete (HTMLElement.prototype as { clientHeight?: number }).clientHeight;
  delete (HTMLElement.prototype as { clientWidth?: number }).clientWidth;
});

const median = (xs: number[]) => [...xs].sort((a, b) => a - b)[Math.floor(xs.length / 2)] ?? 0;

describe("ProcessTable render budget", () => {
  it(`refreshes ${N} processes with bounded DOM and time`, () => {
    let state = applyProcessMessage(useProcesses.getState(), {
      kind: "snapshot",
      processes: Array.from({ length: N }, (_, i) => proc(i + 1, (i * 37) % 400)),
      complete: true,
    });
    const view = (s: typeof state) => visibleRows(s.rows.values(), "all", "", "cpu", "desc");
    const props = { sortKey: "cpu" as const, sortDir: "desc" as const, onSort: () => {}, onEnd: () => {} };
    const { rerender, container } = render(<ProcessTable rows={view(state)} {...props} />);

    const times: number[] = [];
    for (let tick = 1; tick <= 40; tick++) {
      // A typical second: ~40 processes change CPU/memory, one exits, one starts.
      const upserts = Array.from({ length: 40 }, (_, j) => proc(((tick * 41 + j * 7) % N) + 1, (tick * 13 + j * 29) % 500));
      upserts.push(proc(N + tick, 5));
      const msg: ProcessMessage = { kind: "diff", upserts, removed: [tick] };
      const t0 = performance.now();
      act(() => {
        state = applyProcessMessage(state, msg);
        rerender(<ProcessTable rows={view(state)} {...props} />);
      });
      times.push(performance.now() - t0);
    }
    const steady = times.slice(5);
    const rowCount = container.querySelectorAll('[role="row"]').length - 1;
    console.info(
      `[perf] ${N} processes, ${rowCount} rows in DOM: median ${median(steady).toFixed(2)} ms, max ${Math.max(...steady).toFixed(2)} ms`,
    );
    expect(rowCount).toBeGreaterThan(10);
    expect(rowCount).toBeLessThan(60);
    expect(median(steady)).toBeLessThanOrEqual(HAPPY_DOM_GUARD_MS);
  }, RUN_TIMEOUT_MS);
});
