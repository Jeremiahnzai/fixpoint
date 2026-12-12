// A browser-only stand-in for the Rust backend, for the Playwright smoke and accessibility
// tests (M8, §11). main.tsx installs it only when Vite runs with `--mode e2e`; production
// builds compile the check to `false` and never include this file (see e2e/README.md).
import { mockIPC } from "@tauri-apps/api/mocks";
import type {
  AppInfo,
  DeviceInfo,
  ExportOutcome,
  LogStatus,
  MetricsSample,
  ProcessInfo,
  ScanKind,
  ScanMessage,
  ScanReport,
  ScanStage,
  UsageStatus,
} from "../lib/bindings";
import { finding, report } from "../features/diagnostics/fixtures";
import { devicesReport, failingWifi } from "../features/devices/fixtures";
import { status as driverStatus } from "../features/devices/driverFixtures";
import { guides } from "../features/repairs/fixtures";

interface Sink<T> {
  onmessage: (m: T) => void;
}

const value = <T,>(data: T) => ({ kind: "value", data }) as const;
const GB = 1024 ** 3;

const APP: AppInfo = { name: "FixPoint", version: "0.1.0", os: "windows", arch: "x86_64", privilege: "standardUser", build: "debug" };

const DEVICE: DeviceInfo = {
  hostName: value("TEST-PC"),
  manufacturer: value("Contoso"),
  model: value("Laptop 14"),
  osName: value("Windows 11 Pro"),
  osVersion: value("10.0.26100"),
  cpuName: value("Contoso CPU @ 2.4 GHz"),
  logicalCores: value(8),
  physicalCores: value(4),
  memoryTotalBytes: value(16 * GB),
  batteryHealth: { kind: "notSupported", data: { reason: "No battery detected" } },
  networkAdapters: value([{ name: "Wi-Fi", description: "Contoso Wireless", kind: "wifi" as const, connected: true, linkMbps: 433 }]),
};

function sample(t: number): MetricsSample {
  return {
    tMs: t,
    cpuPercent: value(12 + 6 * Math.sin(t / 3000)),
    memory: value({ usedBytes: 7.2 * GB, totalBytes: 16 * GB, availableBytes: 8.8 * GB }),
    storage: value({ mount: "C:\\", totalBytes: 476 * GB, availableBytes: 120 * GB }),
    battery: { kind: "notSupported", data: { reason: "No battery detected" } },
    network: value({ rxBytesPerS: 12_000, txBytesPerS: 3_000 }),
  };
}

const PROCESSES: ProcessInfo[] = ["explorer.exe", "msedge.exe", "Code.exe"].map((name, i) => ({
  pid: 1000 + i,
  name,
  description: null,
  exePath: `C:\\Program Files\\${name}`,
  kind: i === 0 ? "system" : "foreground",
  cpuTenths: 10 * (i + 1),
  memoryTenthMib: 1500 * (i + 1),
  startedUnixS: 1_765_000_000,
  publisher: value("Contoso"),
  end: i === 0 ? { kind: "blocked", reason: "Part of Windows" } : { kind: "allowed" },
}));

const STAGES: ScanStage[] = ["systemInfo", "storage", "startup", "powerRestart", "devices", "performance", "scoring"];

function scanReport(kind: ScanKind): ScanReport {
  const found = [
    finding(),
    finding({ id: "storage.low", category: "storage", title: "System drive is nearly full", severity: "high", plainSummary: "Only 8% of the system drive is free." }),
  ];
  return report({
    kind,
    startedUnixMs: Date.now() - 1200,
    durationMs: 1200,
    findings: found,
    checks: [{ id: "memory.pressure", title: "Memory pressure", category: "memory", status: { kind: "passed", summary: "45% in use" } }],
    categories: [
      { category: "performance", status: { kind: "graded", grade: "attention", reasons: ["Processor stayed busy"] } },
      { category: "storage", status: { kind: "graded", grade: "critical", reasons: ["System drive is nearly full"] } },
      { category: "memory", status: { kind: "graded", grade: "healthy", reasons: [] } },
    ],
    overall: "critical",
    overallReasons: ["System drive is nearly full"],
    device: DEVICE as ScanReport["device"],
  });
}

let last: ScanReport | null = null;
let timers: number[] = [];

function runScan(kind: ScanKind, ch: Sink<ScanMessage>) {
  const r = scanReport(kind);
  const steps: ScanMessage[] = [
    { kind: "started", scan: kind, stages: STAGES, expectedMs: 1200 },
    ...STAGES.flatMap((stage): ScanMessage[] => [{ kind: "stageStarted", stage }, { kind: "stageDone", stage, note: null }]),
    ...r.findings.map((f): ScanMessage => ({ kind: "finding", finding: f })),
    { kind: "finished", report: r },
  ];
  steps.forEach((m, i) => {
    timers.push(
      window.setTimeout(() => {
        if (m.kind === "finished") last = r;
        ch.onmessage(m);
      }, 60 * (i + 1)),
    );
  });
}

const LOGS: LogStatus = { config: { enabled: false, retentionDays: 14 }, files: 0, bytes: 0 };
const USAGE: UsageStatus = { support: { kind: "supported" }, config: { enabled: false, persist: false, retentionDays: 7 }, active: false };
const SAVED: ExportOutcome = { kind: "saved", path: "C:\\Users\\you\\Documents\\FixPoint report.html" };

type Args = Record<string, unknown> & { onMessage?: Sink<unknown> };

function handle(cmd: string, args: Args): unknown {
  const ch = args.onMessage;
  switch (cmd) {
    case "app_info":
      return APP;
    case "startup_elapsed_ms":
      return 420;
    case "device_info":
      return DEVICE;
    case "subscribe_live": {
      const t0 = Date.now();
      ch?.onmessage({ kind: "backlog", samples: [sample(t0 - 2000), sample(t0 - 1000)] });
      timers.push(window.setInterval(() => ch?.onmessage({ kind: "sample", sample: sample(Date.now()) }), 1000));
      return 1;
    }
    case "subscribe_processes":
      ch?.onmessage({ kind: "snapshot", processes: PROCESSES, complete: true });
      return 2;
    case "start_scan":
      runScan(args.kind as ScanKind, ch as Sink<ScanMessage>);
      return true;
    case "last_scan":
      return last;
    case "report_preview":
      return args.format === "html"
        ? "<!doctype html><html lang=\"en\"><title>FixPoint report</title><h1>FixPoint report</h1><p>2 findings.</p></html>"
        : "# FixPoint report\n\n2 findings.";
    case "export_report":
      return last ? SAVED : { kind: "noReport" };
    case "devices_report":
      return devicesReport({ features: [failingWifi()] });
    case "drivers_status":
    case "drivers_configure":
      return driverStatus({ lookupsAllowed: false });
    case "drivers_search":
      return { kind: "failed", reason: "Driver lookups are switched off" };
    case "repair_guides":
      return guides;
    case "repair_offers":
    case "repair_history":
      return [];
    case "usage_status":
    case "usage_configure":
      return USAGE;
    case "usage_summary":
      return { range: args.range ?? "today", apps: [], totalSeconds: 0, daysWithData: 0 };
    case "logs_status":
    case "logs_configure":
    case "logs_delete":
      return LOGS;
    case "reset_streams":
      timers.forEach((t) => window.clearTimeout(t));
      timers = [];
      return null;
    default:
      // Anything else (unsubscribe, cancel, end_process…) is a no-op here.
      return null;
  }
}

export function installMockBackend() {
  mockIPC((cmd, args) => handle(cmd, (args ?? {}) as Args));
  (globalThis as { isTauri?: boolean }).isTauri = true;
}
