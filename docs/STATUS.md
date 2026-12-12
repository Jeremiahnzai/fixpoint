# Status

Legend: **Implemented** · **Partial** · **Not started** · **Not supported** (platform can't do it) · **Not tested** (code exists but hasn't been built or run on that OS).

Current milestone: **M7: trusted driver updates from Windows Update (trust gate, download & check, install with a restore point, rollback). Done on Windows (2026-12-12).** Next: M8.

## M7 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| `fp-drivers`: trust gate (8 checks, each with a reason), INF parsing, version and date rules, progress meter, session candidate list | Implemented | Implemented (CI) | — |
| Settings → Network: "Allow driver lookups", off by default, and the list of trusted sources; the backend refuses a search while it's off | Implemented | Shows driver updates as unavailable, with the reason | Not tested |
| Windows Update driver search (`IUpdateSearcher`, `Type='Driver'`), matched to this PC's hardware and compatible IDs, with the listing checks | Implemented | Not supported in v1 (fwupd not wired) | — |
| Download & check in the elevated helper: WUA download with real progress (percent only with a known size, speed and time left only when steady), protected staging folder, every check on the copy | Implemented | — | — |
| Install as a Medium-risk repair: restore point, the helper re-checks the folder and the package, `pnputil /add-driver /install`, then a re-scan of the device's driver version | Implemented | — | — |
| Restart-later reminder (banner with "Remind me in 1 hour" and Dismiss, memory only) | Implemented | Implemented | — |
| Rollback: History's Undo removes the package the install added (`pnputil /delete-driver oemNN.inf /uninstall`), verified; the restore point as well | Implemented | — | — |
| Device list: "Possibly outdated" / "Update available" after a search; devices with a missing or failed driver keep their state and say Windows Update has a driver | Implemented | — | — |

M7 Definition of Done (tests reject each case with its own reason; `crates/fp-drivers/tests/gate.rs` runs on Windows and Linux in CI):
- **Wrong hardware ID** ✅: an INF that doesn't list the device's IDs, and a listing whose ID isn't the device's (`rejects_a_wrong_hardware_id`; also `a_package_for_a_different_device_is_rejected` on a real signed package).
- **Wrong build** ✅: a section for a later build, and a server-only section on a desktop (`rejects_a_wrong_build`).
- **Wrong architecture** ✅: x86-only, ARM64-only and undecorated sections on x64 (`rejects_a_wrong_architecture`).
- **Bad signature** ✅: an invalid catalog signature and a valid one from another publisher (`rejects_a_bad_signature`); on the Windows runner, a real catalog with two bytes flipped fails the Signature line.
- **Hash mismatch** ✅: a file not in the catalog, and no catalog (`rejects_a_hash_mismatch`); on the Windows runner, a real package's file changed by one byte, and an extra file, each fail the Package hash line (`a_copied_store_package_passes_and_tampering_is_rejected`, which also shows the untouched copy passing all eight checks).
- **Unreachable source** ✅ and **interrupted download** ✅: the Transport line fails with the reason and the package checks are left unchecked (`rejects_an_unreachable_source`, `rejects_an_interrupted_download`); the host maps Windows Update's network errors to these (`a_failed_check_is_rejected_and_never_installable`).
- Also tested: older or equal versions, a higher version with an older date, a source off the list, lookups refused while off, a declined prompt downloads nothing, seven of eight passing lines isn't trusted, install → undo bookkeeping.

Real machine (HP laptop, read-only: a search only, nothing downloaded or installed): with lookups off the search was refused ("Driver lookups are off…"); with them on, Windows Update listed 2 driver updates, both matched to devices here. "Intel - System - 3.1.0.4101" for `Intel_Sensor`, which has no driver: found, passing source, hardware ID and newer. "Wacom Technology - 7.6.1.55" for HP Pen Service: rejected, "Version 7.6.1.55 isn't newer than the installed 10.0.26100.1". The search took 151 s (an earlier probe of the same search took 33 s; the time is Windows Update's). Found and fixed while checking: the device with a missing driver showed no hint of the available driver; its explanation now says so. Installer 1.81 MB, helper 446.5 KB. Measurements: [SIZE_REPORT.md](SIZE_REPORT.md#windows-x64-m7-2026-12-12). Tests in CI (run 48993351984): 250 Rust on Windows, plus 1 VM device test and 5 VM repair tests; 214 on Linux; 195 frontend.

## M6 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| `fp-repair`: plans, policy (allowlist, consent, High = guided only), state machine Proposed → Consented → RecoveryCreated → Running → Verifying → Outcome with a log line per transition, cancel rules, verification | Implemented | Implemented, **CI only** (the host says repairs are Windows-only) | — |
| `fp-helper`: compiled-in allowlist of 7 actions, typed JSON parameters validated again in the helper, progress file checks, JSON-line progress; started through the UAC prompt, or without elevation for HKCU startup entries | Implemented | Not supported in v1 | — |
| Repairs in the spec's order: start or restart a feature service (6 allowlisted) → turn a disabled device back on (code 22 only) → refresh network settings (flush DNS, renew) → Disk Cleanup with a fixed safe preset → switch a startup entry off (reversible, verified undo) → DISM + SFC with progress and health stages | Implemented | Unavailable, with the reason | — |
| Restore point before medium-risk repairs; if it fails, the app says so and asks before continuing (H5) | Implemented | — | — |
| Findings recommend repairs (low space on the system drive, many startup apps, a disabled device, a stopped feature service) and the finding card's button opens the repair | Implemented | Implemented (CI) | — |
| Repair Centre: Recommended / Guided / History (this session); ConfirmSheet → live step log with progress and decisions → Outcome card with before and after side by side; Undo from History | Implemented | Renders; repairs unavailable | Not tested |
| Settings → Logs: off by default, retention 1–90 days, file count and size, Delete all | Implemented | Implemented (CI) | — |
| Helper shipped in the installer (Tauri sidecar) | Implemented | — | — |
| VM repair tests (`--features vm-tests`, CI runner only) | Implemented, run on every push | — | — |

M6 Definition of Done:
- **Refusing elevation degrades gracefully** ✅: a declined prompt (Windows error 1223) ends the run as "Requires administrator" with the summary "Administrator permission was declined, so nothing was changed. FixPoint keeps working read-only…". Nothing after the prompt runs, and the other admin repairs get a "Requires administrator" badge until one succeeds. Tests: `declined_elevation_degrades_gracefully` (orchestrator) and the UI's partial-state test. Repairs that don't need administrator rights (HKCU startup entries) still work.
- **Every repair shows before vs after** ✅: every completed run reads the plan's check before and after, and the Outcome card shows both columns. A run that stops early says so in the column ("Not measured: the repair didn't start", "Nothing was changed"). On the CI VM: WLAN AutoConfig Stopped → Running, `ROOT\KDNIC\0000` "Problem code 22" → "Working", a test startup entry On → Off and back Off → On.
- **`VerifiedFixed` is impossible without a passing verification (types and tests)** ✅: `fixed()` needs a `Verified` proof whose only constructor, `Verified::check`, demands Fail before and Pass after. A `compile_fail` doctest shows the proof can't be built anywhere else, and `tests/verified_fixed_only_here.rs` scans every source file so no other place names the variant. Pass → Pass is "nothing to verify", never Fixed.
- §11 coverage: policy rejection, missing consent, declined elevation, cancellation (before Running; refused on an unsafe step), partial failure, restart required and rollback, all in `tests/orchestrator.rs`. Destructive cases ran only on the CI VM; nothing was repaired on the dev machine.

Real machine (HP laptop, read-only): the Repair Centre listed 3 general repairs, 10 startup entries and 5 guides. `repair_offers` took 23–29 ms. The DISM + SFC confirm sheet lists the restore point, the 5 steps, the side effects, the restart and the administrator prompt. Found and fixed while checking: Windows Security's startup entry was offered for switching off (now refused at three layers). Installer 1.74 MB with the 322 KB helper. Measurements: [SIZE_REPORT.md](SIZE_REPORT.md#windows-x64-m6-2026-12-12). Tests in CI (run 48971008622): 206 Rust on Windows, plus 1 VM device test and 5 VM repair tests; 177 on Linux; 185 frontend.

## M5 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Device enumeration (read-only): every present device incl. disabled ones, class, hardware IDs, node status, problem code, driver version / date / provider | Implemented (SetupAPI) | Implemented, **CI only** (sysfs: network, Bluetooth, sound, cameras, touchpads, keyboards; bound driver module) | Not started |
| Classification (§5): problem code → state, plain explanation, advice that matches the cause; `PossiblyOutdated` / `UpdateAvailable` wait for M7 | Implemented | Implemented (CI) | — |
| Feature dependency graphs (§6.5) for Wi-Fi, Bluetooth, Mobile hotspot, Sound output, Microphone, Camera, Touchpad, Keyboard Fn/backlight; lowest failed node reported | Implemented | Implemented (CI); services and privacy switches say they aren't supported | — |
| Service state (read-only, connect + query rights), camera / microphone privacy switches, Wi-Fi link state | Implemented | Wi-Fi link state only | — |
| Guided checks for nodes that can't be verified | Implemented | Implemented | — |
| Scan stage "Devices": device-problem and feature-dependency checks, graded under Drivers & devices | Implemented | Implemented (CI) | — |
| Drivers & Devices page: feature list + grouped device tree, detail pane (state, driver, masked hardware ID, chain with ✓ / ✗ / ?), "only problems" filter; Overview Drivers card (count by state) | Implemented | Not tested | Not tested |
| Report redaction of hardware IDs (the switch is now live) | Implemented | Implemented | — |
| Disabled-device test in a VM (`--features vm-tests`, CI runner only) | Implemented, runs on every push | — | — |

M5 Definition of Done:
- **A disabled device is detected as `Disabled` (tested in a VM)** ✅: on the CI Windows runner (a throwaway VM), `tests/vm_disabled_device.rs` disabled `ROOT\KDNIC\0000` (the kernel debugger's network adapter) with `pnputil`, read it back as `Disabled`, problem code 22, advice "turn it back on" (not driver advice), re-enabled it and checked it was back as before. It runs on every push and is gated by `--features vm-tests` plus `FIXPOINT_VM=1`, so it can't run on a real PC. Nothing was disabled on the dev machine.
- **The graph pinpoints the lowest failed node** ✅: 16 table-driven cases in `graphs_tests.rs`, including two with failures on two layers (disabled adapter + stopped WLAN service → the driver node; camera driver error + privacy block → the driver node). The page marks that node "Lowest failure, start here" (UI test).
- **Nothing recommends a driver update for a configuration problem** ✅: advice comes from the lowest failed node, and a test checks every case × every feature that a service or setting failure never carries driver advice, and that driver advice only ever comes from a driver node. Codes 22, 29 and 32 (settings) are tested to give non-driver advice; the UI test checks the wording too. On the dev machine the only driver advice was for a device with no driver at all (Intel sensor, code 28).

Real machine (HP laptop, read-only): 215 devices in 0.57–0.70 s; 198 working, 16 can't verify, 1 driver missing. Wi-Fi verified working end to end (adapter, driver, WLAN AutoConfig, connected); the other 7 features need a short manual check. Quick scan 11.1 s with the Devices stage (budget 15 s). Measurements: [SIZE_REPORT.md](SIZE_REPORT.md#windows-x64-m5-2026-12-12). Tests in CI: 161 Rust on Windows (+1 VM test), 138 on Linux, 173 frontend.

## M4 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Scan probes: free space per fixed volume, startup apps (Run keys and Startup folders, with on/off state), power plan and Power mode, Battery saver and power source, pending-restart flags, disk activity | Implemented | Implemented, **built and tested in CI only** (XDG autostart, `platform_profile`, `/run/reboot-required`, `/proc/diskstats`) | Not started |
| Rules: CPU, memory, disk activity (Full scan), low space, startup load, power saving, pending restart | Implemented | Implemented (CI) | — |
| Spike filter: 60 s time-weighted window; a finding needs ≥ 60 % of the window above threshold or two agreeing signals; too little data is "not checked", never "passed" | Implemented | Implemented (CI) | — |
| Evidence fusion, confidence, priority, category grades and overall grade, weights in `engine.toml` | Implemented | Implemented (CI) | — |
| Quick (10 s) and Full (30 s) scans at 2 Hz, streamed through a `Channel`, one at a time, cancellable | Implemented | Implemented (CI) | — |
| Diagnostics page: timeline with stages and notes, Cancel always visible, findings by category with filter chips, "What was checked" | Implemented | Not tested | Not tested |
| Overview: grade and reasons from the last scan, top 3 issues; top bar "Scanning N%" pill | Implemented | Not tested | Not tested |
| Reports: preview of exactly what's exported (HTML in a sandboxed frame), redaction on by default, Export HTML / Markdown / Text through the native Save dialog | Implemented | Preview implemented; export says it isn't available yet | Not started |

M4 Definition of Done (Windows, dev machine, with my own CPU load on every core):
- **An 8 s spike produces no finding** ✅: the Quick scan right after the spike reported "Processor load · Passed, above 85 % for 12 % of the last 60 s". Unit-tested for spikes under 10 s in a 60 s window (`perf_tests.rs`, `scan_tests.rs`).
- **A 60 s sustained load does produce a finding** ✅: "The processor has been under heavy load", Medium, 5 evidence rows (above 85 % for 97 % of 49 s, p95 94 %).
- **Every finding has evidence and a confidence** ✅: enforced in `Draft::finish`, which refuses a finding without evidence or with zero confidence. The cards show "High / Medium confidence · N signals".
- **Engine unit tests cover the scoring edge cases** ✅: the priority formula, the grade table (Medium, 2 × Low, High below and above confidence 0.6), unchecked categories never counted as Healthy, the unavailable-signal penalty, empty input, and graded reasons. 133 Rust tests on Windows and 115 on Linux (an earlier version of this line said 246 on Windows; that was both runners added together), 159 frontend tests.

Measurements: [SIZE_REPORT.md](SIZE_REPORT.md#windows-x64-m4-2026-12-12).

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

Overview shows live CPU, memory, storage and battery (once a second, last 60 s as sparklines), device facts, battery health and network, plus the health grade and top issues from the last scan. Quick and Full scans check free space, startup apps, power settings, pending restarts, processor, memory and (Full scan) disk activity, and explain each finding with its evidence. Reports previews and exports the last scan, with personal details hidden by default. Apps & Screen Time lists running processes and can end eligible apps after confirmation; screen time is opt-in. Drivers & Devices lists every device with its state and driver, and shows what each feature (Wi-Fi, Bluetooth, hotspot, sound, microphone, camera, touchpad, keyboard backlight) depends on, with a short manual check for what can't be read. Security checks are reported as "not checked" until a later milestone. The Repair Centre runs verified repairs through the elevated helper (M6). With driver lookups allowed in Settings → Network, Drivers & Devices lists Windows Update's driver updates for this PC with their trust checks; Download & check runs every check on a protected copy, and a verified driver installs from the Repair Centre after a restore point, with Undo in History (M7).

## Features

| Feature | Windows | Linux | macOS |
|---|---|---|---|
| Live metrics, device/OS/battery info | Implemented (M2) | Implemented, not run on a real Linux desktop (CI only) | Not started |
| Apps & screen time | Implemented (M3) | Implemented, not run on a real Linux desktop (CI only) | Not started |
| Diagnostics engine and scans | Implemented (M4) | Implemented, CI only | Not started |
| Devices and dependency graphs | Implemented (M5) | Implemented, CI only | Not started |
| Repairs and elevated helper | Implemented (M6) | Unavailable, with the reason | Not started |
| Driver updates | Implemented (M7) | Unavailable, with the reason (fwupd not wired) | Not started |
| Report export | Implemented (M4) | Preview only; export not wired | Not started |

## Known issues

- **A vendor driver that replaces Microsoft's generic one can be rejected as "not newer".** The rule is strict (§6.6): the offered version must be higher than the installed one. Microsoft's inbox drivers use Windows' own version numbers (10.0.26100.x), so Windows Update's vendor package for the same device (here Wacom 7.6.1.55 for HP Pen Service) is rejected with that reason, even though Windows itself might rank it higher.
- **The driver search can take minutes.** It's Windows Update's own search: 33 s in one probe, 151 s in another on the same PC. The UI shows elapsed time and no percentage.
- **The full Windows Update download → install → undo path hasn't run end to end yet.** Each part is tested: the trust gate on real signed packages on the CI runner, the host flow with a scripted helper, and `pnputil` through the M6 helper path. But no driver was downloaded or installed on the dev machine (H6), and there's no VM test for it yet, because it depends on Windows Update offering the runner a driver.

- **Several settings can't be read yet, so most features end as "Needs a quick check":** Airplane mode and the Wi-Fi radio switch (inferred only when connected), the Bluetooth switch, the touchpad switch, and Fn/backlight state. Each has a guided check instead of a guess.
- Touchpads are found by name ("touchpad", "PTP", "pointing device" and similar). One listed under a generic name ("I2C HID Device") shows as "can't verify", not "absent".
- A sound output turned off in Sound settings is judged from its device state; that path is unit-tested but hasn't been seen on a real machine yet.
- Overview reads the device list once at startup (about 0.6 s on a background thread, after the window is shown).
- Linux: service and privacy-switch checks say they aren't supported yet; device detection is CI-tested only.

- **Under a load that saturates every core, the busiest process can be missing from the CPU finding's evidence.** With my test load on all 8 threads, the finding was raised correctly, but its "top processes" named VS Code and WebView2 instead of the load. The Apps list also stopped updating until the load ended. With the load on 2 threads, the Apps list showed it correctly (23.4 %). Cause not found yet; the next step is a CI test that saturates the runner and checks the process list.
- **One long frame when a scan starts.** In 3 of 4 idle Quick scans, one frame took 51–56 ms right after Start (no page script ran in it); every other frame during the scan was on time (p99 16.8–17.0 ms). Not yet explained.
- **Scans take longer on a fully loaded PC:** Quick scan 16.7–18.9 s with every core busy (10.4–10.7 s normally; budget 15 s).
- A Quick scan judges CPU over the last minute only if Overview was open (live readings run only while it's visible); otherwise it says it needs a Full scan, instead of guessing.
- Startup apps: Microsoft Store apps' startup tasks aren't included yet; the check says so.
- `fixpoint --snapshot` shows near-zero per-process CPU: it takes only two readings, and sysinfo's first CPU figure for a process is measured against the time since boot.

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
