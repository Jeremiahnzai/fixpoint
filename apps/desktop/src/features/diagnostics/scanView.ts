import type { Bottleneck, Category, Finding, ScanKind, ScanStage } from "../../lib/bindings";
import { ALL_CATEGORIES } from "../../lib/status";
import type { StageInfo } from "../../app/stores/scan";

export const KIND_LABEL: Record<ScanKind, string> = { quick: "Quick scan", full: "Full scan" };

/** The order the engine runs stages in; shown as a plan before the first scan. */
export const PLANNED_STAGES: readonly ScanStage[] = [
  "systemInfo",
  "storage",
  "startup",
  "powerRestart",
  "devices",
  "performance",
  "scoring",
];

export function stageLabel(stage: ScanStage, kind: ScanKind | null): string {
  switch (stage) {
    case "systemInfo":
      return "Collect system information";
    case "storage":
      return "Check free space";
    case "startup":
      return "Check startup apps";
    case "powerRestart":
      return "Check power settings and pending restarts";
    case "devices":
      return "Check devices and what they need to work";
    case "performance":
      return kind === "full" ? "Sample performance for 30 seconds" : "Sample performance for 10 seconds";
    case "scoring":
      return "Score and explain findings";
  }
}

export const BOTTLENECK_LABEL: Record<Bottleneck, string> = {
  cpu: "Processor load",
  memory: "Memory pressure",
  storage: "Disk activity",
  thermalPower: "Heat or power settings",
  startupLoad: "Startup apps",
};

export type CategoryFilter = Category | "all";

export interface FindingGroup {
  category: Category;
  findings: Finding[];
}

const byPriority = (a: Finding, b: Finding) => (b.priority ?? 0) - (a.priority ?? 0);

/** Findings grouped by category in a fixed order, highest priority first in each group. */
export function groupFindings(findings: readonly Finding[], filter: CategoryFilter): FindingGroup[] {
  return ALL_CATEGORIES.filter((c) => filter === "all" || c === filter)
    .map((category) => ({ category, findings: findings.filter((f) => f.category === category).sort(byPriority) }))
    .filter((g) => g.findings.length > 0);
}

export function categoryCounts(findings: readonly Finding[]): Map<Category, number> {
  const counts = new Map<Category, number>();
  for (const f of findings) counts.set(f.category, (counts.get(f.category) ?? 0) + 1);
  return counts;
}

/** The highest-priority findings, for Overview's "Top issues" (max 3, §7.5). Info is left out. */
export function topIssues(findings: readonly Finding[], max = 3): Finding[] {
  return findings.filter((f) => f.severity !== "info").sort(byPriority).slice(0, max);
}

/** The stage to name in the progress row: the running one, else the last finished. */
export function currentStage(order: readonly ScanStage[], stages: Partial<Record<ScanStage, StageInfo>>): ScanStage | null {
  const running = order.find((s) => stages[s]?.state === "running");
  if (running) return running;
  const done = order.filter((s) => stages[s]?.state === "done");
  return done[done.length - 1] ?? null;
}

export const plural = (n: number, one: string, many = `${one}s`): string => `${n} ${n === 1 ? one : many}`;
