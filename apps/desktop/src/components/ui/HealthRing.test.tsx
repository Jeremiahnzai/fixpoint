import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { HealthRing } from "./HealthRing";

afterEach(cleanup);

const segments = [
  { id: "a", label: "Storage", grade: "attention" as const, reasons: ["Drive C: 2% free"] },
  { id: "b", label: "Memory", grade: "healthy" as const, reasons: [] },
];

describe("HealthRing", () => {
  it("shows the grade word in the centre, never a percentage", () => {
    const { container } = render(<HealthRing segments={segments} overall="attention" />);
    expect(screen.getByText("Attention")).toBeTruthy();
    expect(container.textContent).not.toMatch(/%/);
  });

  it("says Not scanned, and how to get a grade, when there is none", () => {
    render(<HealthRing segments={segments} overall={null} />);
    expect(screen.getByText("Not scanned")).toBeTruthy();
    expect(screen.getByText("Run a scan to grade")).toBeTruthy();
  });

  it("while scanning, counts checked categories instead of showing a grade", () => {
    const scanning = [
      { id: "a", label: "Storage", grade: null, reasons: [], scan: "checked" as const },
      { id: "b", label: "Memory", grade: null, reasons: [], scan: "pending" as const },
    ];
    const { container } = render(<HealthRing segments={scanning} overall={null} scanning />);
    expect(screen.getByText("Scanning")).toBeTruthy();
    expect(screen.getByText("1 of 2 checked")).toBeTruthy();
    expect(screen.getByLabelText("Storage: Checked")).toBeTruthy();
    expect(screen.getByLabelText("Memory: Checking")).toBeTruthy();
    expect(container.querySelector(".fp-beam")).not.toBeNull();
  });

  it("gives every segment an accessible, focusable label", () => {
    render(<HealthRing segments={segments} overall="attention" />);
    expect(screen.getByLabelText("Storage: Attention").getAttribute("tabindex")).toBe("0");
    expect(screen.getByLabelText("Memory: Healthy")).toBeTruthy();
  });
});
