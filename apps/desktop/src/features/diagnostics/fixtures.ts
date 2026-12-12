// Test-only data for scan and report tests. Not imported by app code.
import type { Finding, ScanReport } from "../../lib/bindings";

export function finding(patch: Partial<Finding> = {}): Finding {
  return {
    id: "cpu.sustained",
    category: "cpuGpu",
    title: "Processor stayed busy",
    plainSummary: "Your processor was busy for most of the last minute.",
    technicalDetail: "cpu share above 85% = 0.92",
    severity: "medium",
    confidence: 0.8,
    priority: 0.5,
    evidence: [{ signal: "CPU above 85%", observed: "92% of 60 s", threshold: "60%", durationS: 55, source: "sysinfo" }],
    impact: "Apps may respond slowly.",
    recommended: [],
    actionKind: "manual",
    ...patch,
  };
}

export function report(patch: Partial<ScanReport> = {}): ScanReport {
  return {
    kind: "quick",
    startedUnixMs: Date.UTC(2026, 11, 12, 9, 30),
    durationMs: 11_200,
    sampledS: 10,
    findings: [finding()],
    checks: [],
    categories: [],
    overall: "attention",
    overallReasons: ["Processor stayed busy"],
    bottleneck: "cpu",
    device: {} as ScanReport["device"],
    ...patch,
  };
}
