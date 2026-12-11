# Status

Legend: **Implemented** · **Partial** · **Not started** · **Not supported** (platform can't do it) · **Not tested** (code exists but hasn't been built or run on that OS).

Current milestone: **M3: running apps, End task, opt-in screen time. Done on Windows (2026-12-11).** Next: M4 (diagnostics engine and scans).

## M3 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Process list: type (Foreground / Background / System), CPU share, working set, start time, publisher and description from version info, app icons | Implemented | Implemented, **built and tested in CI only** (type by owner uid; publisher shown as not available) | Not started |
| `fp-engine` process stream: 1 Hz, sends only changed rows (diffs), stops with no subscribers, pauses when minimised | Implemented | Implemented (CI) | — |
| Running tab: virtualised table, search, type filters with counts, sortable columns; System rows greyed with no End task; blocked rows say why | Implemented | Not tested | Not tested |
| End task: eligible user apps only, confirmation names the app and warns about unsaved work, start time re-checked so a reused pid is never hit, result reported only once verified | Implemented (Windows terminates, as Task Manager does) | Implemented (SIGTERM), CI only | — |
| Opt-in screen time: exe name + seconds only, off by default, memory-only unless "Keep daily summaries" is on; bounded daily JSON files (7/14/30 days), Clear data | Implemented | X11 implemented (CI only); Wayland shows "unsupported" with the reason | Not started |
| Screen time tab (today / 7 days bars, "Foreground time ≠ attention"), Settings card, Overview row 5 (most used today, heavy right now) | Implemented | Not tested | Not tested |
| Window titles never read (H9): a test scans all Rust sources for window-title, accessibility-name and X11 name APIs | Implemented (CI, both OSes) | Implemented | — |

M3 Definition of Done (Windows, dev machine): system processes can't be ended ✅ (0 of 158 System rows offer End task; the backend re-checks the same policy before ending anything and refuses itself) · window titles never read ✅ (`crates/fp-platform/tests/no_window_titles.rs`) · Wayland limitation shown where it applies ✅ (Linux probe reports it; the Screen time tab and Settings show the reason). End task verified on a process started for the test (Character Map): confirmation shown, process gone, "no longer running" reported. Process list checked against `Get-Process` (same processes, identical working sets). Measurements: [SIZE_REPORT.md](SIZE_REPORT.md#windows-x64-m3-2026-12-11).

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

Overview shows live CPU, memory, storage and battery (once a second, last 60 s as sparklines), device facts, battery health and network, plus most-used apps and the heaviest processes when screen time is on. Apps & Screen Time lists running processes and can end eligible apps after confirmation; screen time is opt-in. Health, issues and drivers are honest empty states until scans exist (M4/M5). Scan, repair and export controls are disabled and say why.

## Features

| Feature | Windows | Linux | macOS |
|---|---|---|---|
| Live metrics, device/OS/battery info | Implemented (M2) | Implemented, not run on a real Linux desktop (CI only) | Not started |
| Apps & screen time | Implemented (M3) | Implemented, not run on a real Linux desktop (CI only) | Not started |
| Diagnostics engine and scans | Not started (M4) | Not started | Not started |
| Devices and dependency graphs | Not started (M5) | Not started | Not started |
| Repairs and elevated helper | Not started (M6) | Not started | Not started |
| Driver updates | Not started (M7) | Not started | Not started |
| Report export | Not started (M4) | Not started | Not started |

## Known issues

- Windows ends a task immediately (like Task Manager's End task); the app isn't asked to save first, which the confirmation says.
- Publisher is the company name in the file's version information, not a verified signature (signature checks are planned with diagnostics).
- Classification is by heuristics: a background process under the Windows folder is treated as part of Windows and can't be ended; some third-party helpers count as Background.

- Battery "time remaining" is often not reported by Windows (it returns "unknown" while estimating); the card then says "On battery" without a time.
- A network adapter plugged in after launch is counted within 5 minutes (the adapter list is refreshed every 300 samples).
- Startup measured 1.29–1.65 s in M2 under 33–70 % background load (budget 1.5 s); M1 measured 1.30–1.38 s on a quieter machine. Very first launch after install is slower (WebView2 profile creation, 1.84 s in M1).
- With the Running tab open, the 1 Hz process list costs 1.2–1.5 % CPU in total (FixPoint's own process 0.5–0.6 %); it stops when you leave the tab or minimise.
- Idle RAM (M2): 108–117 MB by Task Manager's figure, but 151–163 MB by private commit (budget 150 MB). About 149 MB of it is the WebView2 runtime, mostly its GPU process.
- Installer is unsigned (signing is part of M8).
- Rust is compiled and tested only in CI; the dev machine has no Rust toolchain (disk space).
