# Size and performance report

Budgets from spec §8. CI fails if the installer or the initial JS bundle goes over budget.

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

### Known gap: minimised CPU

FixPoint runs no timers or sampling in M1, and its own process is effectively idle when minimised (0.010 %). The WebView2 runtime is not: right after minimising, its browser, GPU and renderer processes use about 1.9 % for roughly 20 s, then settle near 0.3–0.5 %. M2 introduces the live sampler and will try hiding the webview and lowering WebView2's memory target while minimised, then re-measure.

## Optimisations applied

- Rust release profile: `lto = "fat"`, `codegen-units = 1`, `opt-level = "s"`, `strip = true`, `panic = "abort"`.
- NSIS installer with LZMA compression, per-user install; the WebView2 bootstrapper is downloaded only if WebView2 is missing.
- Each route is a `React.lazy` chunk; the dev-only UI gallery is compiled out of production builds (checked by `size:bundle`).
- No bundled fonts (system font stack), no chart or component library, lucide icons by named import.
- Only the Radix packages the UI uses (Dialog, Tooltip, Tabs, Switch, Progress).

## Other platforms

Linux and macOS: not built yet (planned for M8).
