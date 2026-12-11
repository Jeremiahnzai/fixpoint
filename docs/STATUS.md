# Status

Legend: **Implemented** · **Partial** · **Not started** · **Not supported** (platform can't do it) · **Not tested** (code exists but hasn't been built or run on that OS).

Current milestone: **M1: skeleton and design system. Done on Windows (2026-12-11).**

## M1 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Tauri 2 + React 19 + Tailwind v4 workspace, `fp-*` crates | Implemented (built in CI, installed and run on the dev machine) | Not tested | Not tested |
| Design tokens, dark/light/system theme, WCAG AA contrast test | Implemented | Not tested | Not tested |
| Sidebar (224/64 px, collapsible) + top bar (48 px) layout | Implemented | Not tested | Not tested |
| 7 routes, each with a designed empty state | Implemented | Not tested | Not tested |
| §7.4 components + `#/dev/ui` gallery (dev builds only, mock data) | Implemented | Not tested | Not tested |
| tauri-specta bindings, drift-checked in CI | Implemented | — | — |
| CI: typecheck, lint, test, build, bundle and installer budgets | Implemented (Windows + Ubuntu runners) | Frontend only | — |
| `fp-helper` with allowlist | Partial: allowlist empty, rejects every request | Not tested | Not tested |

M1 Definition of Done: launches without login ✅ · theme toggle works and persists ✅ · contrast test passes (60 checks) ✅ · installer size recorded (1.24 MB) ✅. Measurements: [SIZE_REPORT.md](SIZE_REPORT.md).

## What the app shows today

No real readings yet. Scan, repair, export and tracking controls are disabled and say why. Metric cards show `—` with a reason. The only real data is the OS, CPU architecture, app version and startup time.

## Features

| Feature | Windows | Linux | macOS |
|---|---|---|---|
| Live metrics, device/OS/battery info | Not started (M2) | Not started | Not started |
| Apps & screen time | Not started (M3) | Not started | Not started |
| Diagnostics engine and scans | Not started (M4) | Not started | Not started |
| Devices and dependency graphs | Not started (M5) | Not started | Not started |
| Repairs and elevated helper | Not started (M6) | Not started | Not started |
| Driver updates | Not started (M7) | Not started | Not started |
| Report export | Not started (M4) | Not started | Not started |

## Known issues

- Minimised idle CPU is ≈ 0.3 % from the WebView2 runtime (FixPoint itself ≈ 0.01 %). Budget is "0 work". To address in M2.
- Very first launch after install takes 1.84 s (WebView2 profile creation); later launches 1.30–1.38 s.
- Installer is unsigned (signing is part of M8).
- Rust is compiled and tested only in CI; the dev machine has no Rust toolchain (disk space).
