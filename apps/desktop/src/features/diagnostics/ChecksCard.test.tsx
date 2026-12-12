import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { IDLE, useScan } from "../../app/stores/scan";
import { ChecksCard } from "./ChecksCard";
import { report } from "./fixtures";

afterEach(() => {
  cleanup();
  useScan.setState(IDLE);
});

const checks = [
  { id: "space", title: "Free space", category: "storage", status: { kind: "passed", summary: "C: has 120 GB free" } },
  { id: "cpu", title: "Processor load", category: "cpuGpu", status: { kind: "unavailable", reason: "Only 10 s of readings" } },
] as const;

describe("ChecksCard", () => {
  it("renders nothing before any scan", () => {
    const { container } = render(<ChecksCard />);
    expect(container.innerHTML).toBe("");
  });

  it("lists every check, with the reason a check couldn't run", () => {
    useScan.setState({ phase: "finished", report: report({ checks: [...checks] }) });
    render(<ChecksCard />);
    expect(screen.getByText("C: has 120 GB free")).toBeTruthy();
    expect(screen.getByText("Not checked")).toBeTruthy();
    expect(screen.getByText("Only 10 s of readings")).toBeTruthy();
    expect(screen.queryByText(/From the last finished/)).toBeNull();
  });

  it("says the results are from an earlier scan while a new one runs or after a cancel", () => {
    for (const phase of ["running", "cancelled"] as const) {
      useScan.setState({ phase, report: report({ checks: [...checks] }) });
      render(<ChecksCard />);
      expect(screen.getByText(/From the last finished quick scan/)).toBeTruthy();
      cleanup();
    }
  });
});
