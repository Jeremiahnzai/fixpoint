import { describe, expect, it } from "vitest";
import { finding } from "./fixtures";
import { categoryCounts, currentStage, groupFindings, plural, stageLabel, topIssues } from "./scanView";

const cpuLow = finding({ id: "cpu-low", category: "cpuGpu", priority: 0.2, severity: "low" });
const cpuHigh = finding({ id: "cpu-high", category: "cpuGpu", priority: 0.7, severity: "high" });
const space = finding({ id: "space", category: "storage", priority: 0.5 });
const power = finding({ id: "power", category: "performance", priority: 0.9, severity: "info" });

describe("groupFindings", () => {
  it("groups by category, highest priority first, and leaves out empty groups", () => {
    const groups = groupFindings([cpuLow, space, cpuHigh], "all");
    expect(groups.map((g) => g.category).sort()).toEqual(["cpuGpu", "storage"]);
    expect(groups.find((g) => g.category === "cpuGpu")?.findings.map((f) => f.id)).toEqual(["cpu-high", "cpu-low"]);
  });

  it("applies the category filter", () => {
    expect(groupFindings([cpuLow, space], "storage").map((g) => g.category)).toEqual(["storage"]);
    expect(groupFindings([cpuLow], "memory")).toEqual([]);
  });

  it("does not reorder the input", () => {
    const input = [cpuLow, cpuHigh];
    groupFindings(input, "all");
    expect(input.map((f) => f.id)).toEqual(["cpu-low", "cpu-high"]);
  });
});

describe("topIssues", () => {
  it("takes up to three by priority and skips Info", () => {
    const extra = finding({ id: "extra", priority: 0.1 });
    expect(topIssues([cpuLow, space, power, cpuHigh, extra]).map((f) => f.id)).toEqual(["cpu-high", "space", "cpu-low"]);
  });

  it("treats a missing priority as lowest", () => {
    expect(topIssues([finding({ id: "none", priority: null }), cpuLow]).map((f) => f.id)).toEqual(["cpu-low", "none"]);
  });
});

describe("categoryCounts", () => {
  it("counts findings per category", () => {
    const counts = categoryCounts([cpuLow, cpuHigh, space]);
    expect(counts.get("cpuGpu")).toBe(2);
    expect(counts.get("storage")).toBe(1);
    expect(counts.has("memory")).toBe(false);
  });
});

describe("currentStage", () => {
  const order = ["systemInfo", "storage", "performance"] as const;

  it("names the running stage", () => {
    expect(currentStage(order, { systemInfo: { state: "done", note: null }, storage: { state: "running", note: null } })).toBe(
      "storage",
    );
  });

  it("falls back to the last finished stage, or null before any", () => {
    expect(currentStage(order, { systemInfo: { state: "done", note: null }, storage: { state: "done", note: null } })).toBe(
      "storage",
    );
    expect(currentStage(order, {})).toBeNull();
  });
});

describe("labels", () => {
  it("states the sampling time for each scan kind", () => {
    expect(stageLabel("performance", "quick")).toContain("10 seconds");
    expect(stageLabel("performance", "full")).toContain("30 seconds");
  });

  it("pluralises", () => {
    expect(plural(1, "finding")).toBe("1 finding");
    expect(plural(3, "finding")).toBe("3 findings");
  });
});
