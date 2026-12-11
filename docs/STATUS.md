# Status

Legend: **Implemented** · **Partial** · **Not started** · **Not supported** (platform can't do it) · **Not tested** (code exists but hasn't been built or run on that OS).

Current milestone: **M2: live readings and device info. Done on Windows (2026-12-11).** Next: M3 (apps and screen time).

## M2 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| `fp-platform` traits (`Platform`, `MetricsSampler`) + `mock` adapter | Implemented | Implemented | — |
| OS adapter | Implemented: PDH "% Processor Utility" (Task Manager's CPU figure), sysinfo memory/disk, `GetIfEntry2` on hardware adapters, `GetSystemPowerStatus`, WMI facts | Implemented, **built and tested in CI only** (sysinfo, `/sys/class/dmi`, `power_supply`, `net`) | Not started (generic sysinfo fallback says "Not implemented for this operating system yet") |
| `fp-engine` live sampler: 1 Hz, 120-sample ring, backlog on subscribe, stops with no subscribers, pauses when minimised | Implemented | Implemented (CI) | — |
| Overview: live CPU/memory/storage/battery cards with sparklines and meters | Implemented | Not tested | Not tested |
| Device header: name, model, OS, processor, primary network adapter, live throughput | Implemented | Not tested | Not tested |
| Every reading is `Availability<T>`; unavailable shows `—` and a reason | Implemented | Implemented | — |
| WebView2 hidden while minimised (no rendering work) | Implemented | n/a | n/a |
| `fixpoint --snapshot` (one JSON reading, for checking against OS tools) | Implemented | Implemented | — |

M2 Definition of Done (Windows, dev machine): values match Task Manager's sources ✅ (see [SIZE_REPORT.md](SIZE_REPORT.md#m2-accuracy)) · unavailable fields show `—` with a reason ✅ (unit-tested; browser preview shows every card this way) · idle CPU within budget ✅ (0.25–0.31 % visible, 0.02–0.06 % minimised).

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

Overview shows live CPU, memory, storage and battery (once a second, last 60 s as sparklines), device facts, battery health and network. Health, issues and drivers are honest empty states until scans exist (M4/M5). Scan, repair, export and tracking controls are disabled and say why.

## Features

| Feature | Windows | Linux | macOS |
|---|---|---|---|
| Live metrics, device/OS/battery info | Implemented (M2) | Implemented, not run on a real Linux desktop (CI only) | Not started |
| Apps & screen time | Not started (M3) | Not started | Not started |
| Diagnostics engine and scans | Not started (M4) | Not started | Not started |
| Devices and dependency graphs | Not started (M5) | Not started | Not started |
| Repairs and elevated helper | Not started (M6) | Not started | Not started |
| Driver updates | Not started (M7) | Not started | Not started |
| Report export | Not started (M4) | Not started | Not started |

## Known issues

- Battery "time remaining" is often not reported by Windows (it returns "unknown" while estimating); the card then says "On battery" without a time.
- A network adapter plugged in after launch is counted within 5 minutes (the adapter list is refreshed every 300 samples).
- Startup measured 1.29–1.65 s in M2 under 33–70 % background load (budget 1.5 s); M1 measured 1.30–1.38 s on a quieter machine. Very first launch after install is slower (WebView2 profile creation, 1.84 s in M1).
- Idle RAM: 108–117 MB by Task Manager's figure, but 151–163 MB by private commit (budget 150 MB). About 149 MB of it is the WebView2 runtime, mostly its GPU process.
- Installer is unsigned (signing is part of M8).
- Rust is compiled and tested only in CI; the dev machine has no Rust toolchain (disk space).
