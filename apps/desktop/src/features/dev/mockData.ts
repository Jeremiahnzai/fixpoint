/**
 * MOCK DATA for the dev-only UI gallery (/dev/ui). Never imported by product routes;
 * the gallery chunk is not emitted in production builds.
 */
import type { Availability, Finding, RepairPlan } from "../../lib/bindings";
import type { RingSegment } from "../../components/ui/HealthRing";

export const wave = (n: number, base: number, amp: number, phase = 0) =>
  Array.from({ length: n }, (_, i) => base + amp * Math.sin(i / 6 + phase) + (amp / 3) * Math.sin(i / 2.3));

export const value = (n: number): Availability<number> => ({ kind: "value", data: n });

export const mockFindings: Finding[] = [
  {
    id: "perf.cpu.sustained",
    category: "performance",
    title: "CPU stayed busy for most of the scan",
    plainSummary: "Your processor was over 85% busy for 52 of 60 seconds, mostly because of two apps.",
    technicalDetail: "cpu_total p95=97% sustained_ratio=0.87 window=60s",
    severity: "high",
    confidence: 0.86,
    priority: 0.71,
    evidence: [
      { signal: "CPU total", observed: "p95 97%", threshold: "85%", durationS: 52, source: "sysinfo" },
      { signal: "Top process", observed: "MockIndexer.exe 41%", threshold: null, durationS: 60, source: "sysinfo" },
      { signal: "Clock speed", observed: "1.2 GHz of 3.4 GHz", threshold: null, durationS: null, source: "mock" },
    ],
    impact: "Apps feel slow to open and respond.",
    recommended: ["review-startup"],
    actionKind: "confirm",
  },
  {
    id: "storage.low_space",
    category: "storage",
    title: "Drive C: is almost full",
    plainSummary: "Only 4.8 GB is free. Windows needs room for updates and temporary files.",
    technicalDetail: "volume C: free=4.8GB (2.0%) threshold=10%",
    severity: "medium",
    confidence: 0.95,
    priority: 0.52,
    evidence: [{ signal: "Free space C:", observed: "4.8 GB (2%)", threshold: "10%", durationS: null, source: "mock" }],
    impact: "Updates can fail and the PC slows down when space runs out.",
    recommended: [],
    actionKind: "manual",
  },
];

export const mockPlan: RepairPlan = {
  id: "driver-update",
  title: "Update Wi-Fi driver",
  risk: "medium",
  needsElevation: true,
  prerequisites: [{ id: "restore-enabled", description: "System Restore is turned on" }],
  steps: [
    { id: "rp", title: "Create a restore point", cancelSafe: true },
    { id: "dl", title: "Download the driver from Windows Update", cancelSafe: true },
    { id: "install", title: "Install the driver", cancelSafe: false },
  ],
  sideEffects: ["Wi-Fi disconnects for a few seconds."],
  restart: "recommended",
  rollback: { kind: "restorePoint" },
  verify: { diagnosticId: "wifi.graph", expectation: "Adapter reports no problem code" },
};

export const mockSegments: RingSegment[] = [
  { id: "performance", label: "Performance", grade: "critical", reasons: ["CPU busy 87% of the scan"] },
  { id: "storage", label: "Storage", grade: "attention", reasons: ["Drive C: 2% free"] },
  { id: "memory", label: "Memory", grade: "healthy", reasons: [] },
  { id: "cpuGpu", label: "CPU & GPU", grade: "healthy", reasons: [] },
  { id: "power", label: "Power", grade: "attention", reasons: ["Battery at 71% of design capacity"] },
  { id: "driversDevices", label: "Drivers & devices", grade: "healthy", reasons: [] },
  { id: "securityPosture", label: "Security settings", grade: null, reasons: [] },
];
