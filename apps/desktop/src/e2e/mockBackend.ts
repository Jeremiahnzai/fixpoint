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
import { guides, offer, result } from "../features/repairs/fixtures";
import { MOCK_NOW, mockLink, mockView } from "../features/wifi/fixtures";
import { cleanupCommand } from "./mockCleanup";

interface Sink<T> {
  onmessage: (m: T) => void;
}

const value = <T,>(data: T) => ({ kind: "value", data }) as const;
const GB = 1024 ** 3;

const APP: AppInfo = { name: "FixPoint", version: "0.1.0", os: "windows", arch: "x86_64", privilege: "standardUser", build: "debug" };

/** Screenshot knobs in localStorage: `fixpoint.mock.scenario` = "stressed" (full disk, worn battery,
 *  busy CPU) and `fixpoint.mock.backlog` = how many seconds of history the first message carries. */
function knob(key: string): string | null {
  try {
    return localStorage.getItem(`fixpoint.mock.${key}`);
  } catch {
    return null;
  }
}
const STRESSED = knob("scenario") === "stressed";
const BACKLOG = Math.min(60, Math.max(0, Number(knob("backlog") ?? 60)));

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
  batteryHealth: STRESSED
    ? value({ healthPercent: 64, designCapacity: 57_000, fullChargeCapacity: 36_480, unit: "mWh", cycleCount: 812 })
    : { kind: "notSupported", data: { reason: "No battery detected" } },
  networkAdapters: value([{ name: "Wi-Fi", description: "Contoso Wireless", kind: "wifi" as const, connected: true, linkMbps: 433 }]),
  bootTimeUnixS: value(Math.floor(Date.now() / 1000) - (3 * 86_400 + 4 * 3600 + 12 * 60)),
};

/** Deterministic but lively readings: a few overlapping waves, so charts have shape. */
function sample(t: number): MetricsSample {
  const s = t / 1000;
  const cpu = (STRESSED ? 78 : 14) + 7 * Math.sin(s / 4) + 4 * Math.sin(s * 1.7) + 3 * Math.max(0, Math.sin(s / 2.3)) ** 6 * 6;
  const used = (7.2 + 0.25 * Math.sin(s / 9) + 0.08 * Math.sin(s * 1.3)) * GB;
  return {
    tMs: t,
    cpuPercent: value(Math.max(1, Math.min(100, cpu))),
    memory: value({ usedBytes: used, totalBytes: 16 * GB, availableBytes: 16 * GB - used }),
    storage: value({ mount: "C:\\", totalBytes: 476 * GB, availableBytes: (STRESSED ? 3.2 : 120) * GB }),
    battery: STRESSED
      ? value({ percent: 72, charging: false, powerSource: "battery" as const, secondsRemaining: 7_800 })
      : { kind: "notSupported", data: { reason: "No battery detected" } },
    network: value({ rxBytesPerS: 12_000, txBytesPerS: 3_000 }),
  };
}

type Row = [name: string, kind: ProcessInfo["kind"], cpuTenths: number, memMib: number];
const ROWS: Row[] = [
  ["explorer.exe", "system", 10, 150],
  ["msedge.exe", "foreground", 20, 300],
  ["Code.exe", "foreground", 30, 450],
  ["svchost.exe", "system", 6, 42],
  ["OneDrive.exe", "background", 4, 88],
  ["Notepad.exe", "foreground", 1, 24],
  ["SearchHost.exe", "background", 2, 120],
  ["PhoneLink.exe", "background", 0, 36],
];
const PROCESSES: ProcessInfo[] = ROWS.map(([name, kind, cpuTenths, memMib], i) => ({
  pid: 1000 + i,
  name,
  description: null,
  exePath: `C:\\Program Files\\${name}`,
  kind,
  cpuTenths,
  memoryTenthMib: memMib * 10,
  startedUnixS: 1_765_000_000,
  publisher: value("Contoso"),
  end: kind === "system" ? { kind: "blocked", reason: "Part of Windows" } : { kind: "allowed" },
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
/** Scan pacing per message; screenshots slow it down with localStorage `fixpoint.mock.paceMs`. */
const PACE = (() => {
  try {
    return Number(localStorage.getItem("fixpoint.mock.paceMs")) || 60;
  } catch {
    return 60;
  }
})();
let timers: number[] = [];

function runScan(kind: ScanKind, ch: Sink<ScanMessage>) {
  const r = scanReport(kind);
  const steps: ScanMessage[] = [
    { kind: "started", scan: kind, stages: STAGES, expectedMs: 1200 },
    // Like the engine: progress after each stage, and each finding as soon as its stage finds it.
    ...STAGES.flatMap((stage, k): ScanMessage[] => [
      { kind: "stageStarted", stage },
      { kind: "progress", elapsedMs: PACE * 3 * (k + 1), percent: Math.round(((k + 0.5) / STAGES.length) * 100) },
      { kind: "stageDone", stage, note: null },
      ...r.findings
        .filter((f) => (stage === "storage" && f.category === "storage") || (stage === "performance" && f.category !== "storage"))
        .map((f): ScanMessage => ({ kind: "finding", finding: f })),
    ]),
    { kind: "finished", report: r },
  ];
  steps.forEach((m, i) => {
    timers.push(
      window.setTimeout(() => {
        if (m.kind === "finished") last = r;
        ch.onmessage(m);
      }, PACE * (i + 1)),
    );
  });
}

const LOGS: LogStatus = { config: { enabled: false, retentionDays: 14 }, files: 0, bytes: 0 };
let usage: UsageStatus = { support: { kind: "supported" }, config: { enabled: false, persist: false, retentionDays: 7 }, active: false };
const USED: [string, number][] = [
  ["Code.exe", 3 * 3600 + 1240],
  ["msedge.exe", 2 * 3600 + 410],
  ["Notepad.exe", 1880],
  ["explorer.exe", 960],
  ["PhoneLink.exe", 420],
];
const SAVED: ExportOutcome = { kind: "saved", path: "C:\\Users\\you\\Documents\\FixPoint report.html" };

type Args = Record<string, unknown> & { onMessage?: Sink<unknown> };

/** The Wi-Fi fixtures, moved from their fixed clock to now so "3 s ago" reads naturally. */
function wifiView() {
  const shift = Date.now() - MOCK_NOW;
  const view = mockView();
  const at = (ms: number | null | undefined) => (ms ?? MOCK_NOW) + shift;
  view.scannedMs = at(view.scannedMs);
  view.nextScanMs = at(view.nextScanMs);
  for (const n of view.networks) {
    for (const a of n.aps) {
      a.firstSeenMs = at(a.firstSeenMs);
      a.lastSeenMs = at(a.lastSeenMs);
    }
  }
  return view;
}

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
      // Like the real ring buffer: the last minute arrives at once.
      ch?.onmessage({ kind: "backlog", samples: Array.from({ length: BACKLOG }, (_, i) => sample(t0 - (BACKLOG - i) * 1000)) });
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
      return last ? [offer()] : [];
    case "repair_history":
      return [
        result({ startedUnixMs: Date.now() - 600_000 }),
        result({
          planId: "clear-temp",
          title: "Clear temporary files",
          target: null,
          end: { kind: "completed", outcome: "improved" },
          summary: "Freed 3.1 GB. The drive is still below the 10% free target, so this is better but not fixed.",
          before: [{ signal: "Free space on C:", observed: "4% (19 GB)", threshold: "10%", durationS: null, source: "Volume API" }],
          after: [{ signal: "Free space on C:", observed: "5% (22 GB)", threshold: "10%", durationS: null, source: "Volume API" }],
          startedUnixMs: Date.now() - 300_000,
        }),
      ];
    case "usage_status":
      return usage;
    case "usage_configure":
      usage = { ...usage, config: args.config as UsageStatus["config"], active: (args.config as UsageStatus["config"]).enabled };
      return usage;
    case "usage_summary": {
      const scale = args.range === "week" ? 5.5 : 1;
      const apps = usage.config.enabled ? USED.map(([exe, s]) => ({ exe, seconds: Math.round(s * scale) })) : [];
      const totalSeconds = apps.reduce((n, a) => n + a.seconds, 0);
      return { range: args.range ?? "today", apps, totalSeconds, daysWithData: apps.length ? (scale > 1 ? 6 : 1) : 0 };
    }
    case "logs_status":
    case "logs_configure":
    case "logs_delete":
      return LOGS;
    case "wifi_view":
    case "wifi_scan":
      return wifiView();
    case "wifi_link":
      return { kind: "connected", link: mockLink() };
    case "wifi_open_location_settings":
      return true;
    case "net_ping": {
      // Made-up round trips: a router a few milliseconds away, an internet host further off.
      const target = (args as { target: { kind: string; host?: string } }).target;
      return target.kind === "gateway"
        ? { kind: "reply", address: "192.168.1.1", ms: 2 + Math.random() * 2 }
        : { kind: "reply", address: target.host ?? "", ms: 14 + Math.random() * 4 };
    }
    case "reset_streams":
      timers.forEach((t) => window.clearTimeout(t));
      timers = [];
      return null;
    default: {
      const cleanup = cleanupCommand(cmd, args);
      if (cleanup !== undefined) return cleanup;
      // Anything else (unsubscribe, cancel, end_process…) is a no-op here.
      return null;
    }
  }
}

export function installMockBackend() {
  mockIPC((cmd, args) => handle(cmd, (args ?? {}) as Args));
  (globalThis as { isTauri?: boolean }).isTauri = true;
}
