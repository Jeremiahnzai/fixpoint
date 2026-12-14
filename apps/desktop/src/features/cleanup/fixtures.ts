import type { AppInventory, InstalledApp, JunkReport, LargeFile } from "../../lib/bindings";

const GiB = 1024 ** 3;
const MiB = 1024 ** 2;
const DAY_S = 86_400;

/** "Now" for tests and the mocked backend: fixed, so ages don't drift. */
export const NOW_S = 1_765_000_000;

export function app(over: Partial<InstalledApp> = {}): InstalledApp {
  return {
    id: "d|m|64|{11111111-2222-3333-4444-555555555555}",
    kind: "desktop",
    name: "Contoso Studio",
    publisher: "Contoso Ltd.",
    version: "4.2",
    installDate: "2024-01-10",
    size: { bytes: 2.4 * GiB, source: "reported" },
    lastUsed: { unixS: NOW_S - 150 * DAY_S, source: "launchHistory", launches: 4 },
    icon: null,
    protection: null,
    origin: null,
    uninstall: { kind: "supported", admin: true },
    ...over,
  };
}

export function inventory(apps: InstalledApp[] = defaultApps(), over: Partial<AppInventory> = {}): AppInventory {
  return {
    apps,
    sources: [
      { source: "screenTime", available: false, note: "Screen time is off." },
      { source: "launchHistory", available: true, note: "Windows records programs opened from Start, the taskbar or the desktop." },
      { source: "prefetch", available: false, note: "Prefetch needs administrator rights." },
    ],
    notes: [],
    dayChoices: [30, 60, 90, 180],
    defaultDays: 90,
    scannedUnixMs: NOW_S * 1000,
    ...over,
  };
}

export function defaultApps(): InstalledApp[] {
  return [
    app(),
    app({ id: "d|u|64|Racer", name: "Racer 2", publisher: "Fast Games", size: { bytes: 3.8 * GiB, source: "measured" }, lastUsed: { unixS: NOW_S - 400 * DAY_S, source: "launchHistory", launches: 1 }, uninstall: { kind: "supported", admin: false } }),
    app({ id: "d|m|64|Notes", name: "Quick Notes", publisher: "Notes Co", size: { bytes: 120 * MiB, source: "reported" }, lastUsed: { unixS: NOW_S - 2 * DAY_S, source: "screenTime", launches: null } }),
    app({ id: "d|m|64|Trial", name: "HP Documentation", publisher: "HP Inc.", origin: "Pre-installed by HP", size: { bytes: 300 * MiB, source: "reported" }, lastUsed: null, installDate: "2023-05-02" }),
    app({
      id: "d|m|64|VC",
      name: "Microsoft Visual C++ 2015-2022 Redistributable (x64)",
      publisher: "Microsoft Corporation",
      size: { bytes: 25 * MiB, source: "reported" },
      lastUsed: null,
      protection: { kind: "runtime", reason: "Other apps need this to run. Removing it can stop them working." },
    }),
    app({
      id: "d|m|64|Hotkey",
      name: "HP Hotkey Support",
      publisher: "HP Inc.",
      size: { bytes: 40 * MiB, source: "reported" },
      protection: { kind: "hardware", reason: "Your Fn keys, audio or other hardware may need this." },
    }),
  ];
}

export function junkReport(over: Partial<JunkReport> = {}): JunkReport {
  const cat = (kind: JunkReport["categories"][number]["kind"], title: string, bytes: number | null, needsAdmin = true) => ({
    kind,
    title,
    explanation: `${title}: files Windows or apps can make again.`,
    size: bytes === null ? ({ kind: "notSupported", data: { reason: "Windows works this size out during the cleanup itself" } } as const) : ({ kind: "value", data: bytes } as const),
    partial: false,
    needsAdmin,
    method: needsAdmin ? "Windows Disk Cleanup" : "FixPoint",
    preselected: kind !== "updateCleanup" && kind !== "thumbnails",
    caution: kind === "updateCleanup" ? "Afterwards you can't uninstall the updates it tidies up." : null,
  });
  return {
    categories: [
      cat("userTemp", "Your temporary files", 1.4 * GiB, false),
      cat("windowsTemp", "Windows temporary files", 0.6 * GiB),
      cat("updateCleanup", "Windows Update cleanup", null),
      cat("deliveryOptimization", "Delivery Optimization files", 0.9 * GiB),
      cat("thumbnails", "Thumbnail cache", 0.2 * GiB),
      cat("crashDumps", "Crash dumps and error reports", 0.3 * GiB),
    ],
    recycleBin: { kind: "value", data: { bytes: 2.1 * GiB, items: 214 } },
    space: { kind: "value", data: { mount: "C:", totalBytes: 237 * GiB, freeBytes: 4.3 * GiB } },
    ...over,
  };
}

export function largeFile(over: Partial<LargeFile> = {}): LargeFile {
  return {
    path: "C:\\Users\\me\\Downloads\\setup-old.exe",
    name: "setup-old.exe",
    root: "downloads",
    folder: "",
    bytes: 1.6 * GiB,
    modifiedUnixS: NOW_S - 300 * DAY_S,
    kind: "installer",
    inOneDrive: false,
    ...over,
  };
}

export const largeFiles = (): LargeFile[] => [
  largeFile(),
  largeFile({ path: "C:\\Users\\me\\Videos\\trip.mp4", name: "trip.mp4", root: "videos", bytes: 3.2 * GiB, kind: "video", modifiedUnixS: NOW_S - 20 * DAY_S }),
  largeFile({ path: "C:\\Users\\me\\Documents\\VMs\\test.vhdx", name: "test.vhdx", root: "documents", folder: "VMs", bytes: 8.4 * GiB, kind: "diskImage", inOneDrive: true }),
];
