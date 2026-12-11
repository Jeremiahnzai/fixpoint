import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import type { Finding } from "../../lib/bindings";
import { FindingCard } from "./FindingCard";

afterEach(cleanup);

const finding: Finding = {
  id: "perf.cpu.sustained",
  category: "performance",
  title: "CPU stayed busy",
  plainSummary: "Your processor was busy most of the time.",
  technicalDetail: "cpu_total p95=97%",
  severity: "high",
  confidence: 0.9,
  priority: 0.7,
  evidence: [
    { signal: "CPU total", observed: "97%", threshold: "85%", durationS: 52, source: "sysinfo" },
    { signal: "Top process", observed: "x.exe", threshold: null, durationS: null, source: "sysinfo" },
  ],
  impact: "Slow apps",
  recommended: [],
  actionKind: "confirm",
};

describe("FindingCard", () => {
  it("shows title, summary, severity text and a confidence chip", () => {
    render(<FindingCard finding={finding} plainLanguage={false} />);
    expect(screen.getByText("CPU stayed busy")).toBeTruthy();
    expect(screen.getByText(finding.plainSummary)).toBeTruthy();
    expect(screen.getByText("High severity")).toBeTruthy();
    expect(screen.getByText("High confidence · 2 signals")).toBeTruthy();
  });

  it("says Unknown confidence instead of inventing one when confidence is missing", () => {
    render(<FindingCard finding={{ ...finding, confidence: null }} plainLanguage={false} />);
    expect(screen.getByText("Unknown confidence · 2 signals")).toBeTruthy();
  });

  it("plain-language mode hides technical detail and IDs", () => {
    render(<FindingCard finding={finding} plainLanguage />);
    expect(screen.queryByText(/cpu_total/)).toBeNull();
    expect(screen.queryByText(/perf\.cpu\.sustained/)).toBeNull();
  });

  it("shows technical detail and ID when plain-language mode is off", () => {
    render(<FindingCard finding={finding} plainLanguage={false} />);
    expect(screen.getByText(/cpu_total/)).toBeTruthy();
    expect(screen.getByText(/perf\.cpu\.sustained/)).toBeTruthy();
  });

  it("toggles the evidence table", () => {
    render(<FindingCard finding={finding} plainLanguage={false} />);
    const toggle = screen.getByRole("button", { name: /Evidence \(2\)/ });
    expect(toggle.getAttribute("aria-expanded")).toBe("false");
    fireEvent.click(toggle);
    expect(toggle.getAttribute("aria-expanded")).toBe("true");
    expect(screen.getByText("52 s")).toBeTruthy();
  });

  it("labels the action by kind and disables it with a reason when no handler exists", () => {
    render(<FindingCard finding={finding} plainLanguage={false} />);
    const btn = screen.getByRole("button", { name: /Review fix/ });
    expect(btn.hasAttribute("disabled")).toBe(true);
    expect(btn.textContent).toMatch(/unavailable/);
  });

  it("calls the handler when an action is available", () => {
    const onAction = vi.fn();
    render(<FindingCard finding={{ ...finding, actionKind: "manual" }} plainLanguage={false} onAction={onAction} />);
    fireEvent.click(screen.getByRole("button", { name: "Show me how" }));
    expect(onAction).toHaveBeenCalledOnce();
  });
});
