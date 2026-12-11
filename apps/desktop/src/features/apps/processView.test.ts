import { describe, expect, it } from "vitest";
import type { ProcessInfo } from "../../lib/bindings";
import { countByFilter, cpuText, displayName, memoryText, startedText, visibleRows } from "./processView";

function proc(pid: number, name: string, over: Partial<ProcessInfo> = {}): ProcessInfo {
  return {
    pid,
    name,
    description: null,
    exePath: null,
    kind: "background",
    cpuTenths: 0,
    memoryTenthMib: 100,
    startedUnixS: 1_700_000_000,
    publisher: { kind: "notSupported", data: { reason: "x" } },
    end: { kind: "allowed" },
    ...over,
  } as ProcessInfo;
}

const rows = [
  proc(1, "chrome.exe", { description: "Google Chrome", kind: "foreground", cpuTenths: 52, publisher: { kind: "value", data: "Google LLC" } }),
  proc(2, "svchost.exe", { kind: "system", cpuTenths: 5 }),
  proc(3, "OneDrive.exe", { cpuTenths: 52 }),
  proc(4, "code.exe", { kind: "foreground", cpuTenths: 120, memoryTenthMib: 15_000 }),
];

describe("visibleRows", () => {
  it("sorts by CPU, high first, with a stable tiebreak by name", () => {
    expect(visibleRows(rows, "all", "", "cpu", "desc").map((r) => r.pid)).toEqual([4, 1, 3, 2]);
  });

  it("filters by kind and searches name, description, publisher and pid", () => {
    expect(visibleRows(rows, "apps", "", "name", "asc").map((r) => r.pid)).toEqual([4, 1]);
    expect(visibleRows(rows, "all", "google", "name", "asc").map((r) => r.pid)).toEqual([1]);
    expect(visibleRows(rows, "all", "3", "name", "asc").map((r) => r.pid)).toEqual([3]);
    expect(visibleRows(rows, "system", "", "name", "asc").map((r) => r.pid)).toEqual([2]);
  });

  it("counts chips", () => {
    expect(countByFilter(rows)).toEqual({ all: 4, apps: 2, background: 1, system: 1 });
  });
});

describe("formatting", () => {
  it("shows the friendly name when the file has one", () => {
    expect(displayName(rows[0] as ProcessInfo)).toBe("Google Chrome");
    expect(displayName(rows[1] as ProcessInfo)).toBe("svchost.exe");
  });

  it("formats CPU and memory like Task Manager", () => {
    expect(cpuText(52)).toBe("5.2%");
    expect(memoryText(1234)).toBe("123.4 MB");
    expect(memoryText(15_000)).toBe("1.5 GB");
  });

  it("never invents a start time", () => {
    expect(startedText(null)).toBeNull();
    expect(startedText(0)).toBeNull();
    const now = Date.UTC(2026, 11, 11, 12);
    expect(startedText(now / 1000 - 60, now)).toMatch(/\d/);
  });
});
