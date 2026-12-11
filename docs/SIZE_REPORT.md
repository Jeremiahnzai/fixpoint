# Size and performance report

Budgets from spec §8. CI fails if the installer or the initial JS bundle goes over budget.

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

## Other platforms

Linux and macOS: not built yet (planned for M8).
