import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { RepairPlan } from "../../lib/bindings";
import { ConfirmSheet, describeRollback } from "./ConfirmSheet";

afterEach(cleanup);

const plan: RepairPlan = {
  id: "p",
  title: "Update Wi-Fi driver",
  risk: "medium",
  needsElevation: true,
  prerequisites: [],
  steps: [{ id: "s1", title: "Create a restore point", cancelSafe: true }],
  sideEffects: ["Wi-Fi disconnects briefly."],
  restart: "recommended",
  rollback: { kind: "restorePoint" },
  verify: { diagnosticId: "wifi", expectation: "no problem code" },
};

describe("ConfirmSheet", () => {
  it("lists changes, side effects, restart, recovery and elevation, and names the action", () => {
    const onConfirm = vi.fn();
    render(
      <ConfirmSheet open onOpenChange={() => {}} plan={plan} reason="Problem code 10." primaryLabel="Create restore point & update driver" onConfirm={onConfirm} />,
    );
    expect(screen.getByRole("dialog")).toBeTruthy();
    expect(screen.getByText("Create a restore point")).toBeTruthy();
    expect(screen.getByText("Wi-Fi disconnects briefly.")).toBeTruthy();
    expect(screen.getByText(/restart is recommended/)).toBeTruthy();
    expect(screen.getByText(/restore point is created first/)).toBeTruthy();
    expect(screen.getByText(/administrator permission for this repair only/)).toBeTruthy();
    expect(screen.getByText("Medium risk")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Create restore point & update driver" }));
    expect(onConfirm).toHaveBeenCalledOnce();
  });

  it("describes every rollback method", () => {
    expect(describeRollback({ kind: "none" })).toMatch(/Nothing to undo/);
    expect(describeRollback({ kind: "reversible", description: "Re-enable it" })).toBe("Re-enable it");
    expect(describeRollback({ kind: "manual", instructions: "Do X" })).toBe("Do X");
  });
});
