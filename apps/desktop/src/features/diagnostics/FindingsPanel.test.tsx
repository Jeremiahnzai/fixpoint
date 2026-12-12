import { afterEach, describe, expect, it } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { IDLE, useScan } from "../../app/stores/scan";
import { FindingsPanel } from "./FindingsPanel";
import { finding, report } from "./fixtures";

afterEach(() => {
  cleanup();
  useScan.setState(IDLE);
});

describe("FindingsPanel", () => {
  it("before any scan, offers a scan and explains why it's disabled outside the app", () => {
    render(<FindingsPanel />);
    expect(screen.getByText(/Findings appear here as a scan runs/)).toBeTruthy();
    const button = screen.getByRole("button", { name: /Start quick scan/ });
    expect(button.hasAttribute("disabled")).toBe(true);
    expect(button.textContent).toContain("Scanning needs the FixPoint app");
  });

  it("while scanning with nothing found yet, says so instead of showing an empty list", () => {
    useScan.setState({ phase: "running" });
    render(<FindingsPanel />);
    expect(screen.getByText(/No problems found so far/)).toBeTruthy();
  });

  it("after a clean scan, says no problems were found and how many checks ran", () => {
    const checks = [
      { id: "a", title: "A", category: "storage", status: { kind: "passed", summary: "ok" } },
      { id: "b", title: "B", category: "memory", status: { kind: "unavailable", reason: "no data" } },
    ] as const;
    useScan.setState({ phase: "finished", findings: [], report: report({ findings: [], checks: [...checks] }) });
    render(<FindingsPanel />);
    expect(screen.getByText(/No problems found\. 1 check ran/)).toBeTruthy();
  });

  it("groups findings by category, names the main slowdown and filters with chips", () => {
    const findings = [finding({ id: "cpu" }), finding({ id: "disk", category: "storage", title: "Drive C: is almost full" })];
    useScan.setState({ phase: "finished", findings, report: report({ findings }) });
    render(<FindingsPanel />);
    expect(screen.getByText("Findings (2)")).toBeTruthy();
    expect(screen.getByText("Processor load")).toBeTruthy();
    expect(screen.getByRole("region", { name: "Storage" })).toBeTruthy();

    fireEvent.click(screen.getByRole("radio", { name: /Storage/ }));
    expect(screen.queryByText("Processor stayed busy")).toBeNull();
    expect(screen.getByText("Drive C: is almost full")).toBeTruthy();
  });
});
