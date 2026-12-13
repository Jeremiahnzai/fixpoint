import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { ProcessInfo } from "../../lib/bindings";
import { ProcessRow } from "./ProcessRow";

afterEach(cleanup);

const base: ProcessInfo = {
  pid: 7,
  name: "notepad.exe",
  description: "Notepad",
  exePath: null,
  kind: "foreground",
  cpuTenths: 12,
  memoryTenthMib: 345,
  startedUnixS: null,
  publisher: { kind: "notSupported", data: { reason: "No version info" } },
  end: { kind: "allowed" },
};

function show(p: ProcessInfo, onEnd = vi.fn()) {
  render(
    <div role="table">
      <ProcessRow p={p} index={0} top={0} onEnd={onEnd} />
    </div>,
  );
  return onEnd;
}

describe("ProcessRow", () => {
  it("offers End task for an eligible app and passes the row up (no kill here)", () => {
    const onEnd = show(base);
    fireEvent.click(screen.getByRole("button", { name: "End task: Notepad" }));
    expect(onEnd).toHaveBeenCalledWith(base);
  });

  it("system processes have no End task at all", () => {
    show({ ...base, kind: "system", end: { kind: "blocked", reason: "Windows system process" } });
    expect(screen.queryByRole("button", { name: /end/i })).toBeNull();
  });

  it("blocked apps show a disabled button", () => {
    show({ ...base, kind: "background", end: { kind: "blocked", reason: "This is part of FixPoint" } });
    expect(screen.getByRole("button", { name: /end task/i })).toHaveProperty("disabled", true);
  });

  it("shows a dash with a reason, never 0, for missing values (H8)", () => {
    show(base);
    expect(screen.getByText("Not available: No version info")).toBeTruthy();
    expect(screen.getByText("Not available: Start time not reported")).toBeTruthy();
  });

  it("an unreported memory figure is a dash, not 0 MB", () => {
    show({ ...base, memoryTenthMib: 0 });
    expect(screen.getByText("Not available: Memory isn't reported for this process")).toBeTruthy();
    expect(screen.queryByText(/0\.0 MB/)).toBeNull();
  });
});
