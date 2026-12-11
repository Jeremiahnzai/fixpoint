import { describe, expect, it } from "vitest";
import type { ProcessInfo } from "../../lib/bindings";
import { applyProcessMessage, useProcesses } from "./processStore";

const p = (pid: number, cpuTenths = 0): ProcessInfo => ({
  pid,
  name: `app${pid}.exe`,
  description: null,
  exePath: null,
  kind: "background",
  cpuTenths,
  memoryTenthMib: 100,
  startedUnixS: null,
  publisher: { kind: "notSupported", data: { reason: "test" } },
  end: { kind: "allowed" },
});

const initial = useProcesses.getState();

describe("applyProcessMessage", () => {
  it("replaces rows on a snapshot and patches them on a diff", () => {
    let s = applyProcessMessage(initial, { kind: "snapshot", processes: [p(1), p(2)], complete: true }, 5);
    expect(s.status).toBe("live");
    expect([...s.rows.keys()]).toEqual([1, 2]);
    expect(s.receivedAt).toBe(5);

    s = applyProcessMessage(s, { kind: "diff", upserts: [p(2, 50), p(3)], removed: [1] }, 9);
    expect([...s.rows.keys()].sort()).toEqual([2, 3]);
    expect(s.rows.get(2)?.cpuTenths).toBe(50);
  });

  it("an incomplete first snapshot keeps the connecting state", () => {
    const s = applyProcessMessage(initial, { kind: "snapshot", processes: [p(1)], complete: false });
    expect(s.status).toBe("connecting");
  });

  it("an error keeps the previous rows visible", () => {
    const live = applyProcessMessage(initial, { kind: "snapshot", processes: [p(1)], complete: true });
    const s = applyProcessMessage(live, { kind: "error", message: "boom" });
    expect(s.status).toBe("live");
    expect(s.error).toBe("boom");
    expect(s.rows.size).toBe(1);
    expect(applyProcessMessage(initial, { kind: "error", message: "boom" }).status).toBe("error");
  });

  it("does not mutate the previous map", () => {
    const a = applyProcessMessage(initial, { kind: "snapshot", processes: [p(1)], complete: true });
    applyProcessMessage(a, { kind: "diff", upserts: [], removed: [1] });
    expect(a.rows.size).toBe(1);
  });
});
