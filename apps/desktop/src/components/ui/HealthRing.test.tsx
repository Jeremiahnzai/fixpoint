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

  it("says Not scanned when there is no grade", () => {
    render(<HealthRing segments={segments} overall={null} />);
    expect(screen.getByText("Not scanned")).toBeTruthy();
  });

  it("gives every segment an accessible, focusable label", () => {
    render(<HealthRing segments={segments} overall="attention" />);
    expect(screen.getByLabelText("Storage: Attention").getAttribute("tabindex")).toBe("0");
    expect(screen.getByLabelText("Memory: Healthy")).toBeTruthy();
  });
});
