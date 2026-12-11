import { afterEach, describe, expect, it } from "vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { MetricCard } from "./MetricCard";

afterEach(cleanup);

describe("MetricCard", () => {
  it("shows the value, unit and sub-line when available", () => {
    render(<MetricCard label="CPU" reading={{ kind: "value", data: 42 }} unit="%" history={[1, 2, 3]} subline="8 cores" />);
    expect(screen.getByText("42")).toBeTruthy();
    expect(screen.getByText("%")).toBeTruthy();
    expect(screen.getByText("8 cores")).toBeTruthy();
  });

  it("shows a dash and the reason when unsupported, never 0 (H8)", () => {
    const { container } = render(
      <MetricCard label="Temperature" reading={{ kind: "notSupported", data: { reason: "No sensor" } }} unit="°C" />,
    );
    expect(screen.getByText("—")).toBeTruthy();
    expect(screen.getByText("No sensor")).toBeTruthy();
    expect(container.textContent).not.toMatch(/\b0\b/);
  });

  it("explains permission and error states", () => {
    render(<MetricCard label="Battery" reading={{ kind: "permissionRequired" }} />);
    expect(screen.getByText("Requires administrator")).toBeTruthy();
    cleanup();
    render(<MetricCard label="Battery" reading={{ kind: "error", data: "WMI timeout" }} />);
    expect(screen.getByText(/WMI timeout/)).toBeTruthy();
  });

  it("renders a value of exactly 0 when 0 is real", () => {
    render(<MetricCard label="Queue" reading={{ kind: "value", data: 0 }} />);
    expect(screen.getByText("0")).toBeTruthy();
    expect(screen.queryByText("—")).toBeNull();
  });

  it("shows a loading skeleton before the first reading", () => {
    render(<MetricCard label="CPU" reading={null} />);
    expect(screen.getByRole("status", { name: "CPU: loading" })).toBeTruthy();
    expect(screen.queryByText("—")).toBeNull();
  });

  it("draws a level bar instead of a sparkline when given a meter, plus a footnote", () => {
    const { container } = render(
      <MetricCard label="Battery" reading={{ kind: "value", data: 80 }} unit="%" meter={0.8} footnote="Health 91%" />,
    );
    expect(container.querySelector("svg")).toBeNull();
    expect(container.querySelector('[style*="width: 80%"]')).toBeTruthy();
    expect(screen.getByText("Health 91%")).toBeTruthy();
  });
});
