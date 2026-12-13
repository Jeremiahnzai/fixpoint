import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Search } from "lucide-react";
import { Button } from "./Button";
import { EmptyState, ErrorState } from "./EmptyState";
import { ProgressRow, formatElapsed } from "./ProgressRow";
import { RiskTag } from "./RiskTag";
import { Sparkline } from "./Sparkline";
import { StatusBadge } from "./StatusBadge";

afterEach(cleanup);

describe("Button", () => {
  it("is disabled and explains why when given a reason", () => {
    const onClick = vi.fn();
    render(<Button onClick={onClick} disabledReason="Not in this build">Scan</Button>);
    const btn = screen.getByRole("button", { name: /Scan/ });
    expect(btn.hasAttribute("disabled")).toBe(true);
    expect(btn.textContent).toContain("Not in this build");
    fireEvent.click(btn);
    expect(onClick).not.toHaveBeenCalled();
  });
});

describe("StatusBadge / RiskTag", () => {
  it("always carries a text label", () => {
    render(<StatusBadge tone="crit" label="Critical" />);
    expect(screen.getByText("Critical")).toBeTruthy();
  });

  it("marks high risk with text and a lock icon", () => {
    const { container } = render(<RiskTag risk="high" />);
    expect(screen.getByText("High risk")).toBeTruthy();
    expect(container.querySelector("svg")).not.toBeNull();
  });
});

describe("EmptyState / ErrorState", () => {
  it("renders one sentence and one action", () => {
    const onClick = vi.fn();
    render(<EmptyState icon={Search} message="Nothing yet." action={{ label: "Scan", onClick }} />);
    fireEvent.click(screen.getByRole("button", { name: "Scan" }));
    expect(onClick).toHaveBeenCalledOnce();
  });

  it("announces errors and offers a retry", () => {
    const onRetry = vi.fn();
    render(<ErrorState message="Couldn't read." onRetry={onRetry} />);
    expect(screen.getByRole("alert").textContent).toContain("Couldn't read.");
    fireEvent.click(screen.getByRole("button", { name: "Try again" }));
    expect(onRetry).toHaveBeenCalledOnce();
  });
});

describe("ProgressRow", () => {
  it("shows percent when determinate", () => {
    render(<ProgressRow stage="Sampling" percent={42.4} elapsedS={4} counter="3 findings so far" />);
    expect(screen.getByText(/42%/)).toBeTruthy();
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBe("42.4");
    expect(screen.getByText("3 findings so far").getAttribute("aria-live")).toBe("polite");
  });

  it("omits percent when indeterminate", () => {
    render(<ProgressRow stage="Checking" percent={null} elapsedS={75} />);
    expect(screen.queryByText(/%/)).toBeNull();
    expect(screen.getByRole("progressbar").getAttribute("aria-valuenow")).toBeNull();
  });

  it("formats elapsed time", () => {
    expect(formatElapsed(4.2)).toBe("4s");
    expect(formatElapsed(75)).toBe("1m 15s");
  });
});

describe("Sparkline", () => {
  it("draws no line for fewer than two samples and says it's still collecting", () => {
    const { container } = render(<Sparkline values={[5]} />);
    expect(container.querySelectorAll("path")).toHaveLength(0);
    expect(container.textContent).toContain("Collecting readings");
  });

  it("draws a smooth 2px line over a gradient area that fades to transparent", () => {
    const { container } = render(<Sparkline values={[1, 5, 3]} />);
    const [area, , line] = container.querySelectorAll("path");
    const gradient = container.querySelector("linearGradient");
    expect(area?.getAttribute("fill")).toBe(`url(#${gradient?.id})`);
    const stops = [...(gradient?.querySelectorAll("stop") ?? [])].map((s) => s.getAttribute("stop-opacity"));
    expect(stops).toEqual(["0.32", "0"]);
    expect(line?.getAttribute("stroke-width")).toBe("2");
    expect(line?.getAttribute("d")).toContain("C");
  });

  it("spreads the samples it has across the full width (no invented padding)", () => {
    const { container } = render(<Sparkline values={[1, 5, 3]} />);
    const d = container.querySelectorAll("path")[2]?.getAttribute("d") ?? "";
    expect(d.startsWith("M0.00,")).toBe(true);
    expect(d).toMatch(/300\.00,[\d.]+$/);
  });
});
