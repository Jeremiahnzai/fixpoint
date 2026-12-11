# Size and performance report

Budgets from spec §8. CI fails if the installer or the initial JS bundle goes over budget.

## Windows x64 (M3, 2026-12-11)

Build: CI run 48872820042, commit `fed999d`, rustc 1.100.1. Same dev machine, **26–38 % background CPU load** (browser, editor). Measured on a copy of `fixpoint.exe` extracted from the installer, with its own WebView2 profile and WebView2's local DevTools port enabled for the run (to drive the UI and read the table's render timings). CPU and memory cover `fixpoint.exe` plus its 6 WebView2 processes, 45 s per sample.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64) | ≤ 15 MB | **1.45 MB** | ✅ |
| `fixpoint.exe` | — | 3.77 MB | |
| Initial JS bundle (gzip) | ≤ 250 KB | **95.5 KB** | ✅ |
| Apps route chunk (gzip, lazy) | — | 29.3 KB (Radix Dialog for the confirmation, TanStack Virtual) | |
| Process table refresh, 331–338 processes (stream message → table committed, 120 updates) | ≤ 20 ms | **median 11.1 ms, p95 16.0 ms, max 18.7 ms**; only 20–21 rows in the DOM | ✅ |
| Same, one run on a quieter machine | ≤ 20 ms | median 3.8 ms, p95 5.7 ms (58 updates) | ✅ |
| IPC events while the Apps page is open | ≤ 4 /s | 1 /s (changed rows only) | ✅ |
| Idle CPU, Overview visible (1 Hz readings) | ≤ 1 % | **0.29 / 0.30 / 0.33 %**; FixPoint's own process 0.022–0.035 % | ✅ |
| Overview after a page reload (F5) | ≤ 1 % | 0.34 %; FixPoint 0.035 % (0.27 % before the fix below) | ✅ |
| CPU with the Apps page open (1 Hz process list) | — | 1.22–1.53 % (5 runs); FixPoint's own process 0.51–0.62 % | see below |
| Apps page, minimised | 0 work | **0.02 %**; FixPoint 0 % (stream paused, WebView2 hidden) | ✅ |
| Idle RAM, Task Manager "Memory" (private working set), Overview | ≤ 150 MB | 126–133 MB | ✅ |
| Same, Apps page open | — | 145–158 MB | |

RAM here isn't directly comparable with M2 (108–117 MB): this run had the DevTools port enabled and a separate WebView2 profile.

Startup wasn't re-measured; nothing on the start path changed except 1.4 KB of initial JS (M2: 1.29–1.65 s under load).

### Process list cost

Listing about 335 processes once a second costs FixPoint's own process roughly 0.5–0.6 % of the machine (sysinfo's CPU and memory refresh, window enumeration for the Foreground type, building rows and diffs), and the WebView2 side about 0.8–0.9 % (parsing the changed rows, sorting, rendering about 20 rows). It only runs while the Running tab is open and visible (or the Overview usage row, when screen time is on). An earlier build measured 0.25–0.30 % for FixPoint's process; the difference wasn't explained, so the higher figure is the one reported. Possible reductions, if needed: send memory at display precision so fewer rows change each second, or refresh every 2 s.

### Fixed while measuring

- **Sorting cost 27 ms per refresh.** With most processes at 0.0 % CPU, nearly every comparison fell through to the name, and `localeCompare` with options builds a collator on each call. One shared `Intl.Collator`: 0.4 ms (Node, same data). WebView2 median refresh went from 22.7 ms to 3.8 ms on the same machine.
- **Rows never skipped re-rendering:** a new `style` object per row each tick defeated `memo`; start times built two `Intl.DateTimeFormat`s per row per tick.
- **Streams outlived a reloaded page.** After F5 the old page's channel subscriptions stayed registered (sends to them still succeed), so the process stream kept running on Overview: 0.27 % CPU instead of 0.03 %. The page now asks the backend to drop stale subscriptions once at startup, before subscribing.

### M3 accuracy

`fixpoint --snapshot` against `Get-Process` in the same second: 331 rows vs 330 processes (the extra row is the snapshot process itself, which had exited); no process missing. Working-set memory of the 8 largest processes identical to `WorkingSet64` (e.g. chrome 424.2 MB, Code 414.8 vs 415.0 MB). 158 processes classed System (session 0, kernel, or core Windows processes), none of them endable; 8 Foreground, matching the apps with windows on the taskbar.

## Windows x64 (M2, 2026-12-11)

Build: CI run 48853226041, commit `1e6345b`, rustc 1.100.1. Same dev machine and `scripts/measure.ps1` as M1 (15 s settle, 45 s per window, 3 runs).
**The machine had 33–70 % CPU load from other apps (browser, editor) during these runs**, which mostly affects startup.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64) | ≤ 15 MB | **1.33 MB** | ✅ |
| `fixpoint.exe` | — | 3.50 MB | |
| Initial JS bundle (gzip) | ≤ 250 KB | **94.1 KB** | ✅ |
| Overview route chunk (gzip) | — | 5.1 KB | |
| Cold start → first paint | ≤ 1.5 s | **1.29 / 1.52 / 1.65 s** | ⚠️ 1 of 3 within budget under load; M1 measured 1.30–1.38 s on a quieter machine. Re-measure when idle. |
| Idle CPU, Overview visible with live readings (1 Hz) | ≤ 1 % | **0.25 / 0.31 / 0.26 %** | ✅ |
| FixPoint's own process while visible (sampler + IPC) | — | 0.020 % | |
| Idle CPU, minimised | 0 work | **0.02 / 0.06 / 0.03 %**: sampler paused, WebView2 hidden | ✅ (M1: 0.26 %) |
| Idle RAM, Task Manager "Memory" (private working set, app + 5 WebView2 processes) | ≤ 150 MB | **107.5 / 110.4 / 116.5 MB** | ✅ |
| Idle RAM, private commit (the stricter figure M1 reported) | ≤ 150 MB | 150.6 / 154.7 / 162.9 MB | ⚠️ up to 13 MB over |

Where private commit goes (one run): WebView2 GPU process 61 MB, renderer 36 MB, browser 34 MB, network service 11 MB, storage service 7 MB; FixPoint itself 10 MB (5 MB in M1: WMI/COM and PDH). The WebView2 GPU process is the largest share and the next thing to look at.

### Sampler cost

The first M2 build measured 0.38–1.30 % visible CPU, and FixPoint's own process used about 8 ms of CPU per second. Two causes: sysinfo's Windows network refresh walks every interface (dozens of filter and virtual ones) and re-reads all adapter addresses each second, and sysinfo's CPU refresh ran on every tick even though the PDH counter supplies the value. Windows now reads `GetIfEntry2` for the hardware adapters only, and refreshes sysinfo's CPU only if PDH fails. FixPoint's own CPU dropped about 5× (0.098 % → 0.020 %).

### M2 accuracy

`fixpoint --snapshot` (prime, 1 s, one sample) run alongside the sources Task Manager uses:

| Reading | FixPoint | Windows | Source compared |
|---|---|---|---|
| CPU % | 48.4 / 37.6 / 71.1 | 43.0 / 45.0 / 74.0 | `\Processor Information(_Total)\% Processor Utility`, same second; busy machine, so ± a few points |
| Memory in use | 12.37 / 12.33 / 12.11 GB | 12.34 / 12.28 / 12.20 GB | `Win32_OperatingSystem` total − free |
| Memory total | 15.85 GB | 15.85 GB | same |
| C: free / total | 4.64 / 237.28 GB | 4.64 / 237.28 GB | `Get-Volume` |
| Battery | 82 % / 68 % on battery | 81 % / 67 % | `Win32_Battery` (rounds differently) |
| Battery health | 56,210 → 35,805 mWh, 1,324 cycles, 63.7 % | identical | `powercfg /batteryreport` |
| Network ↓ / ↑ (4 runs) | 5.4–6.6 KB/s / 138–240 KB/s | 5.9–7.7 KB/s / 116–224 KB/s | `\Network Interface(*)\Bytes Received/Sent/sec`, Wi-Fi adapter |
| Model, OS, CPU, cores | HP EliteBook x360 1030 G3, Windows 11 Pro 10.0.26300, i7-8650U, 8/4 | identical | CIM |

## Windows x64 (M1, 2026-12-11)

Build: CI run 48843377761, commit `cbd94d1`, rustc 1.100.1, `windows-latest`.
Runtime measurements: dev machine (Windows 11 Pro 10.0.26300, 8 logical cores, WebView2 158.0.4370.61), installed build, `scripts/measure.ps1`.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64) | ≤ 15 MB | **1.24 MB** (1,303,448 B) | ✅ |
| `fixpoint.exe` | — | 3.28 MB | |
| Installed size | — | 3.36 MB (exe + uninstaller) | |
| Initial JS bundle (gzip) | ≤ 250 KB | **93.4 KB** | ✅ |
| Initial CSS (gzip) | — | 5.7 KB | |
| Largest lazy route chunk (gzip) | — | 5.8 KB (Apps) | |
| Cold start → first paint, repeat launches | ≤ 1.5 s | **1.30 – 1.38 s** (5 runs) | ✅ |
| Cold start → first paint, very first launch | ≤ 1.5 s | 1.84 s | ⚠️ includes WebView2 creating its profile folder; once per install |
| Idle CPU, Overview visible (60 s) | ≤ 1 % | **0.12 %** | ✅ |
| Idle CPU, minimised (60 s) | 0 work | **0.26 %** total; FixPoint's own process **0.010 %** | ⚠️ see below |
| Idle RAM, private (app + 5 WebView2 processes) | ≤ 150 MB | **138.9 MB** (FixPoint 5.2 MB, WebView2 ≈ 134 MB) | ✅ |
| Idle RAM, summed working sets | — | 357 MB (double-counts pages shared between processes) | |

"Startup" is measured inside the app: process start (`PROCESS_START` in Rust) to the first frame after React mounts.

### Known gap: minimised CPU (fixed in M2)

FixPoint runs no timers or sampling in M1, and its own process is effectively idle when minimised (0.010 %). The WebView2 runtime is not: right after minimising, its browser, GPU and renderer processes use about 1.9 % for roughly 20 s, then settle near 0.3–0.5 %. M2 introduces the live sampler and will try hiding the webview and lowering WebView2's memory target while minimised, then re-measure.

## Optimisations applied

- Rust release profile: `lto = "fat"`, `codegen-units = 1`, `opt-level = "s"`, `strip = true`, `panic = "abort"`.
- NSIS installer with LZMA compression, per-user install; the WebView2 bootstrapper is downloaded only if WebView2 is missing.
- Each route is a `React.lazy` chunk; the dev-only UI gallery is compiled out of production builds (checked by `size:bundle`).
- No bundled fonts (system font stack), no chart or component library, lucide icons by named import.
- Only the Radix packages the UI uses (Dialog, Tooltip, Tabs, Switch, Progress).
- The Running table is virtualised (TanStack Virtual), rows and icons are memoised, the stream sends only changed rows, and nothing streams while minimised.

## Other platforms

Linux and macOS: not built yet (planned for M8).
