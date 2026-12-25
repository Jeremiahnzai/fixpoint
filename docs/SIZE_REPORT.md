# Size and performance report

Budgets from spec §8. CI fails if the installer or the initial JS bundle goes over budget.

## Wi-Fi Radar channels (step F, 2026-12-24)

Built locally, measured with `scripts/check-bundle.mjs` against the step E commit built the same way: initial JS unchanged at 104.1 KB gzip; initial CSS 16.2 KB (was 15.6: the tab's styles); Wi-Fi page chunk 26.9 KB (was 22.8); 3D chunk unchanged (192.8 KB). The tab samples nothing: it redraws only when a scan lands (every 15–60 s, or never with auto-scan off), plus hover and focus.

Measured on 2026-12-26 with the installed CI build (run for 4b635a3) on the same PC (8 logical cores, Intel UHD 620): real connection, the scans heard 2 to 4 access points, all on 2.4 GHz ("Channel 5 is clear here"). Auto-scan every 30 s, internet latency off. The window was behind another, so the page was told it had focus over the debugging connection. Each tab had a 40 s warm-up, then two 30 s runs. Whole app (`fixpoint.exe` and its WebView2 processes), CPU as a share of all 8 cores:

| State | CPU (all cores) | CPU (one core) | Memory |
|---|---|---|---|
| Channels tab, page focused | 0.53–0.66 % | 4–5 % | 225–235 MB |
| Signal tab, the same | 0.46–0.64 % | 4–5 % | 241 MB |
| Traffic tab, the same | 0.63–0.68 % | 5 % | 245 MB |
| Window minimised, Channels tab open | 0.01–0.03 % | under 1 % | 246 MB |

The Channels tab costs no more than the other two. Counting DOM changes by where they happen confirmed that the tab changes only when a scan lands: the hills, the strip cells and the labels, together, once per auto-scan. The other changes in those 40 s came from the page header, the same on every tab: the Refresh button turning busy on each 2 s link reading (40 attribute changes), the "scanned … ago" clock and the connection values. Without focus the whole page made 1 change in 35 s. Memory is private bytes; the differences between tabs are within what one tab varies between runs. No screenshot from the installed app: the window was behind another and drew no frames (the Playwright screenshots cover the look).

## Wi-Fi Radar traffic (step E, 2026-12-16)

Initial JS 104.1 KB gzip (+0.1 KB: the internet-latency setting); Wi-Fi page chunk 22.7 KB (was 18.8); 3D chunk unchanged (192.8 KB). Windows x64 installer 2.23 MB (CI run for ac9d19e).

The installed CI builds on the same PC (8 logical cores, Intel UHD 620), Wi-Fi page open on the Traffic tab, real connection, router pings every 2 s (60 requests in the 2-minute window, as intended), internet latency off. Whole app, CPU as a share of all 8 cores, 30 s runs:

| State | CPU (all cores) | CPU (one core) | Memory |
|---|---|---|---|
| Before the redraw fix (507e3fb): Traffic tab, window focused, runs after the first | 1.4–1.7 % | 11–14 % | about 320 MB |
| The same moment, Signal tab | 1.0 % | 8 % | 309 MB |
| After the fix (ac9d19e): Traffic tab, window visible, not focused (3D sweep paused) | 0.3 % | 2 % | 281 MB |
| After the fix: Traffic tab, page focused (focus emulated over the debugging connection), after the first run | 1.4 % | 11 % | 307 MB |
| After the fix: Signal tab, the same | 0.9 % | 7 % | 315 MB |
| Window minimised, Traffic tab open (no pings, no redraws) | 0.0–0.1 % | under 1 % | — |

The first 30 s after the window gains focus costs more (2.3–4.6 % of all cores) while the 3D radar wakes up; that happens on any tab. Before the fix the Traffic tab redrew about 2.6 times a second (throughput, each ping and its answer, the Wi-Fi link, and two clocks, each on its own schedule); after it, once a second (10 DOM updates in 10 s, was 26). That cut the cost with the window unfocused, but with focus the Traffic tab still costs about half a point of all cores (4 % of one core) more than the Signal tab: two charts that shift every second, against one every 2 s. Turning off the panel's backdrop blur changed CPU by nothing measurable (GPU 3.8 → 1.4 %). Memory is private bytes, not the private working set the idle budget uses (see step D).

## Wi-Fi Radar signal monitor (step D, 2026-12-15)

Initial JS 104.0 KB gzip (+0.5 KB: the new toaster, on every page); Wi-Fi page chunk 18.8 KB (was 14.9); 3D chunk unchanged (192.8 KB).

The installed CI build (run for ea3e592) on the same PC (8 logical cores, Intel UHD 620), Wi-Fi page open on real data. The app window was behind another, so the page was told it had focus over the debugging connection: the same code path, but the 3D canvas, which draws nothing while hidden, wasn't measured here (see step C). Whole app (`fixpoint.exe` and its WebView2 processes), CPU as a share of all 8 cores:

| State | CPU (all cores) | CPU (one core) | Memory |
|---|---|---|---|
| Wi-Fi page, readings every 2 s, sweep paused (idle 45 s), run 1 | 0.8 % | 6 % | 244 MB |
| The same, run 2 | 0.4 % | 3 % | 245 MB |
| Window in the background (no readings, no scans) | 0.1 % | 1 % | 179 MB |

Per process, readings on: `fixpoint.exe` 0–0.1 % of one core between scans (3.6 % over a window that included the 30 s auto-scan); the WebView's renderer and GPU processes about 3 % of one core each, for the page's repaints (the chart every 2 s, "Updated … ago" every second). Hiding the Signal panel or turning off backdrop blur changed the WebView figures by under 0.5 points, so neither is the cost. Memory here is private bytes (commit), not the private working set the 150 MB idle budget uses (M6 measured 113 MB working set against 167 MB commit), so it isn't compared with the budget; in step C the Overview page measured 211 MB the same way.

## Wi-Fi Radar 3D (step C, 2026-12-15)

New dependencies: three 0.187 and @react-three/fiber 9.8 (both MIT), loaded only when the 3D radar shows. R3F's `Canvas` registers all of three.js, which tree-shaking can't remove; the radar uses R3F's `createRoot` and registers only `Group`, `Mesh` and `Sprite`. `vite build` + `pnpm run size:bundle` (which now fails CI if the 3D chunk passes 220 KB or loads at startup):

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Initial JS (gzip) | ≤ 250 KB | **103.5 KB** (unchanged; three.js isn't in it) | ✅ |
| Wi-Fi Radar 3D chunk (gzip) | ≤ 220 KB | **192.9 KB** (192.3 before label layout) | ✅ |
| Wi-Fi page chunk (gzip) | — | 14.9 KB | |

Frame pacing and main-thread cost: production build (`vite build --mode e2e`, the mock backend's 9 access points), headless Edge on this PC's Intel UHD Graphics 620 (ANGLE, Direct3D 11), 1440 × 900, DPR 1. Frames are counted at WebGL's `clear`; main thread from DevTools' Performance metrics. GPU time isn't in these figures.

| State | Budget (§3) | Frames/s | Main thread |
|---|---|---|---|
| Sweep, camera still (the default) | 30 fps | ≈ 29 | ≈ 8 % of one core |
| Sweep with auto-rotate on | 30 fps | ≈ 29 | ≈ 15 % |
| Dragging or zooming | 60 fps | ≈ 57 | ≈ 30 % |
| Window unfocused or idle 45 s (ambient off), hidden, or scrolled away | 0 | **0** | ≈ 1 % (the rest of the page) |

What the measurements changed:

- **Frames now come only from the radar's own pacing loop** (R3F's `frameloop: "never"`), capped at 60 a second: displays at 120 Hz or more would otherwise have drawn at their own rate while dragging. (A first measurement showed 96 a second; that was the headless browser's input-driven frames plus a measuring mistake, but the cap stays.)
- **Labels are written only when they move.** With the camera still, the sweep redraws the canvas and not the page. Moving labels are why auto-rotate costs twice as much, so it starts off.
- Each R3F root gets its own canvas: R3F frees a root's renderer half a second after unmounting, and reusing the canvas (React's development double mount) warned and risked a blank view.

### In the installed app

The CI Windows x64 installer (run for 91baf55) on the same PC: 8 logical cores, Intel UHD Graphics 620, display scale 125 % (so DPR 1.25), window 1600 × 1025, Wi-Fi page on real scan data (5 networks). Whole app: `fixpoint.exe` and its 6 WebView2 processes. CPU from process times over about 20 s; GPU is the 3D engine's utilisation (Windows "GPU Engine" counters for those processes); memory is private bytes. To keep ambient motion on, a small mouse move every 4 s went to the page heading, which costs a little itself.

| State | CPU (% of one core) | GPU (3D engine) | Memory |
|---|---|---|---|
| Overview page (for comparison) | 3 % | 0.4 % | 211 MB |
| Wi-Fi, 3D, ambient off (idle 45 s) | 3 % | 0.7 % | 262 MB |
| Wi-Fi, 3D, sweep running (the default) | 22 % | 8.4 % | 277 MB |
| Wi-Fi, 3D, sweep and "Turn slowly" | 23 % | 7.4 % | 270 MB |
| Wi-Fi, 3D, dragging | 27 % | 7.1 % | 263 MB |
| Wi-Fi, 2D, Low-resource mode (sweep still) | 3 % | 0.4 % | 233 MB |

Across all 8 cores the sweep is under 3 % and dragging about 3.3 %. The 3D view adds about 50 MB to the page. Idle and Low-resource mode cost the same as the Overview page.

Found while measuring: turning Low-resource mode on and off again left the page in 2D saying "the 3D view stopped working". R3F drops the WebGL context on purpose after unmounting, and the radar treated that context loss as a failure (leaving the Wi-Fi page and coming back did the same). Fixed: context loss counts only while the view is open. The Playwright audit now checks that the earlier view comes back after Low-resource mode is turned off; it failed without the fix.

## Overview redesign (2026-12-13/14)

A hero card, a 196 px health ring that fills as a scan runs, colour-coded metric cards and illustrated empty states (commits `a4b85a1` to `8fa8539`). Still no new dependency. `vite build` + `pnpm run size:bundle`:

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Initial JS (gzip) | ≤ 250 KB | **102.1 KB** (+1.3 KB) | ✅ |
| Initial CSS (gzip) | — | 11.7 KB (+2.0 KB) | |
| Overview chunk (gzip) | — | 9.2 KB | |

Runtime: the installed build from CI run 49162444290 against the previous design's build (`c8e59ff`), launched alternately with their own WebView2 profiles on the same i7-8650U, Overview visible with live readings, 60 s after launch. Page work comes from DevTools' Performance metrics, which aren't affected by other programs; process CPU and RAM are whole-app figures and are noisy on this machine (about 13 of 16 GB in use and 3 GB free on the system drive, so Windows trims and pages WebView2 between runs).

| Metric | Budget | Previous design | This build | Result |
|---|---|---|---|---|
| Page work (main thread) | — | 0.53 % of one core | 0.84 % of one core | |
| Style recalculations | — | 1 / s | 1 / s | |
| Idle CPU, whole app | ≤ 1 % | 0.21–0.36 % | **0.27–0.93 %** | ✅ |
| Idle CPU, window covered | ≤ 1 % | 0–0.04 % | 0.01–0.04 % | ✅ |
| Idle RAM, private | ≤ 150 MB | 131–133 MB | **133–156 MB**, one reading of 190 MB | ⚠️ near the limit |

What the measurements changed along the way:

- **A looping hero mesh drift cost 3–4 % CPU and about 20 MB**, even stepped at 2 Hz, because it kept a large clipped layer on the GPU. The mesh now drifts into place over 16 s when Overview opens and then rests.
- **Never-ending breathing loops cost about 5 % CPU while the window was in use**, even when GPU-composited, because they keep WebView2 drawing every frame. The unscanned ring segments and the status dot now breathe three times and stop. Animating opacity on the SVG circles themselves also re-styled them on the main thread (11.5 recalcs/s); it now animates one overlay element.
- **Chromium sends pointer moves when content changes under a still cursor**, so "idle for 45 s" never arrived. Only real movement counts now.
- The sparkline glow is a wide faint stroke rather than a drop-shadow filter, which re-blurred on every 1 Hz update.

Loops now run only while something is loading or a scan is running (skeleton shimmer, progress sweep, the ring's scan beam).

RAM is the figure to watch. In controlled runs of the same visuals (CSS switched by DevTools) it measured 120–135 MB; static decoration (mesh, dot grid, blurred ring glow) accounts for about 14 MB of that.

## UI redesign (2026-12-13)

New design tokens (deeper layered surfaces, layered shadows, accent glow), a reworked component kit and every screen restyled. All motion is CSS (keyframes and transitions on `transform` and `opacity` only, off under `prefers-reduced-motion`), so no animation library was added and no dependency changed. Measured with `vite build` + `pnpm run size:bundle`:

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Initial JS (gzip) | ≤ 250 KB | **100.8 KB** (v0.2.0: `index` chunk 103.99 kB gzip → 104.45 kB as Vite reports it, +0.5 kB) | ✅ |
| Initial CSS (gzip) | — | 9.7 KB (was 6.9 KB: the new card, glass, shimmer and motion styles) | |
| Largest lazy route chunk (gzip) | — | 16.96 kB (Apps) | |

Looping animations run only while something is loading or a scan or repair is running (skeleton shimmer, progress sweep, the running stage's halo, the step spinner). Entrance animations use `backwards` fill, so nothing stays in effect once they finish (with `both`, 16 finished animations were held on Overview).

Runtime, measured in the installed app (Windows x64 build from CI run 49133783088, commit `c8e59ff`, unpacked copy with its own WebView2 profile, same i7-8650U machine as M7/M8). Fresh launch, Overview visible, sampled after 60 s, three 30 s runs:

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Idle CPU, Overview visible | ≤ 1 % | **0.02–0.25 %** | ✅ |
| Idle RAM (private working set, app + WebView2) | ≤ 150 MB | **126–138 MB**; the pre-redesign build measured 109–115 MB in the same session | ✅ (+~20 MB) |
| Quick scan duration | ≤ 15 s | **11 s** | ✅ |

The extra ~20 MB is in the WebView2 GPU process (+11–15 MB) and renderer (+2 MB). It isn't the decorative effects: relaunching with the backdrop blur, the Overview gradient, or every shadow, filter, gradient, mask, animation and the sticky top bar switched off gave the same figure (138–142 MB with the page reloaded, which itself adds a few MB).

## Final report: every OS and architecture (M8, 2026-12-12)

Installers built by `bundle.yml` in CI run 49001913769 (commit `85df9dd`, rustc 1.100.1), measured by `scripts/size-report.mjs`. "Installed" is what lands on disk: `fixpoint.exe` + `fp-helper.exe` for the NSIS installer, the `.deb`'s `Installed-Size`, or the `.app` bundle. All builds use the system WebView (WebView2, WebKitGTK 4.1, WKWebView), which isn't counted.

| OS / arch | Runner | Installer | Size | Budget ≤ 15 MB | Installed |
|---|---|---|---|---|---|
| Windows x64 | windows-latest | `FixPoint_0.1.0_x64-setup.exe` (NSIS, LZMA) | **1.82 MB** | ✅ | 5.01 MB (`fixpoint.exe` 4.57 MB + helper 0.44 MB) |
| Windows arm64 | windows-latest (cross) | `FixPoint_0.1.0_arm64-setup.exe` | **1.66 MB** | ✅ | 4.65 MB (4.24 + 0.41 MB) |
| Linux x64 | ubuntu-22.04 | `FixPoint_0.1.0_amd64.deb` / `FixPoint-0.1.0-1.x86_64.rpm` | **2.32 / 2.33 MB** | ✅ | 5.30 MB |
| Linux arm64 | ubuntu-22.04-arm | `FixPoint_0.1.0_arm64.deb` / `FixPoint-0.1.0-1.aarch64.rpm` | **2.25 / 2.26 MB** | ✅ | 4.85 MB |
| macOS Apple silicon | macos-latest | `FixPoint_0.1.0_aarch64.dmg` | **2.06 MB** | ✅ | 4.26 MB (`FixPoint.app`) |
| macOS Intel | macos-latest (cross) | `FixPoint_0.1.0_x64.dmg` | **2.21 MB** | ✅ | 4.69 MB |

**Not shipped: AppImage.** Built once (CI run 48996957191) it measured **77.16 MB**, because it bundles WebKitGTK and GStreamer, about five times the budget. Linux gets `.deb` and `.rpm`, which depend on the distribution's WebKitGTK 4.1 instead.

| Metric (all OSes) | Budget | Measured | Result |
|---|---|---|---|
| Initial JS (gzip) | ≤ 250 KB | **100.3 KB** (same UI on every OS); the Playwright mock is compiled out (no trace in `dist/`) | ✅ |
| Initial CSS (gzip) | — | 6.9 KB | |
| Process list, 300 rows, render | ≤ 20 ms | enforced by `ProcessTable.perf.test.tsx` in CI (frontend job) | ✅ |

### Windows x64 runtime (dev machine, M8 build)

Same machine and method as M7 (i7-8650U, 4 cores / 8 threads; a copy extracted from the CI installer, own WebView2 profile, local DevTools port; 31 % background load from other apps). Read-only: one Quick scan at a time, nothing repaired.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Cold start → first paint, repeat launches | ≤ 1.5 s | **1.34 / 1.41 / 1.41 / 1.42 s** | ✅ |
| Cold start → first paint, very first launch of this copy | ≤ 1.5 s | 1.71 s | ⚠️ includes WebView2 creating its profile (M1: 1.84 s), once per install |
| Idle CPU, Overview visible / minimised | ≤ 1 %, 0 work minimised | **0.25 % / 0.02 %** | ✅ |
| Idle RAM (private working set, app + WebView2) | ≤ 150 MB | **112.9 MB** (private commit 166.5 MB) | ✅ |
| Quick scan duration | ≤ 15 s | **10.8 / 10.9 / 11.0 s** (4 findings, 9 checks) | ✅ |
| Frames during a Quick scan (Diagnostics already open) | < 16 ms | p50 16.7 ms, p99 16.8–17.0 ms (60 Hz vsync), no long animation frames; one 33 ms frame in 1 of 3 runs | ✅ (one dropped frame) |
| Frames when Diagnostics is first opened and a scan started at once | — | one 83 ms long animation frame (the page's first render) | ⚠️ |

Linux and macOS runtime figures (start-up, idle CPU and RAM) haven't been measured: the CI runners have no display, and no real Linux or macOS desktop was available. The size figures above are real; the runtime ones are Windows only.

## Windows x64 (M7, 2026-12-12)

Build: CI run 48981312185, commit `1187530`, rustc 1.100.1. Same machine and method as M6. On the dev machine the driver search ran once with lookups off (refused) and once with them on; nothing was downloaded or installed, and the helper didn't run.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64) | ≤ 15 MB | **1.81 MB** (M6: 1.74 MB) | ✅ |
| `fixpoint.exe` | — | 4.56 MB (M6: 4.45 MB) | |
| `fp-helper.exe` (release) | — | 446.5 KB (M6: 322 KB): Windows Update download, catalog and signature checks, INF parsing | |
| Initial JS bundle (gzip) | ≤ 250 KB | **100.3 KB** (M6: 97.0 KB; the restart banner and lookup sync are app-wide) | ✅ |
| Drivers page chunk (gzip, lazy) | — | 5.3 KB | |
| `drivers_search` (Windows Update, 2 listings, both matched) | — | 150.7 s; an earlier probe of the same search took 33 s | |
| `devices_report` after a search (overlay applied) | — | 722 ms | |
| Idle CPU, window in the background | ≤ 1 % | **0.00 / 0.00 %** | ✅ |
| Idle RAM (private working set, app + WebView2) | ≤ 150 MB | 97.3–97.6 MB | ✅ |

The search runs on a blocking thread and the UI shows an indeterminate "Asking Windows Update" bar with elapsed time; it doesn't invent a percentage.

### Trust-gate checks on the CI runner (Windows Server, read-only)

A third-party package copied from the runner's driver store (without the `.pnf` files Windows adds) passed all eight checks. One byte appended to a file, an extra file in the folder, and two flipped bytes in the catalog were each rejected on the right line (Package hash, Package hash, Signature). Restoring the files restored approval.

## Windows x64 (M6, 2026-12-12)

Build: CI run 48969284926, commit `35261f5`, rustc 1.100.1. Same dev machine and method as M5 (a copy of `fixpoint.exe` and `fp-helper.exe` extracted from the installer, its own WebView2 profile, local DevTools port). On the dev machine the Repair Centre was only opened and read: no repair was started, and no helper process ran.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64), now with the helper | ≤ 15 MB | **1.74 MB** (M5: 1.62 MB) | ✅ |
| `fixpoint.exe` | — | 4.45 MB (M5: 4.27 MB) | |
| `fp-helper.exe` (release) | — | 322 KB | |
| Initial JS bundle (gzip) | ≤ 250 KB | **97.0 KB** | ✅ |
| Repair Centre route chunks (gzip, lazy) | — | 4.3 KB page + 1.8 KB store + 2.1 KB finding actions | |
| `repair_offers` (13 offers: 3 general + 10 startup entries), 5 calls | — | 26 / 25 / 29 / 23 / 26 ms; 11.5 KB JSON | |
| Idle CPU, Repair Centre visible | ≤ 1 % | **0.07 / 0.11 %** | ✅ |
| Idle RAM (private working set, app + WebView2) | ≤ 150 MB | 119.0–121.6 MB | ✅ |

The idle RAM is about 12 MB above M5's figure on the Devices page. Each measurement opens a different page, so some of the difference may come from the page rather than from M6.

### VM repair run (CI runner, throwaway VM)

| Repair | Before | After | Outcome |
|---|---|---|---|
| Start WLAN AutoConfig | Stopped | Running | VerifiedFixed |
| Turn on `ROOT\KDNIC\0000` | Problem code 22 | Working | VerifiedFixed |
| Switch off a temporary HKCU Run entry | On | Off | VerifiedFixed |
| Undo: switch it back on | Off | On | VerifiedFixed |
| Restore point | — | "System Restore isn't available on this edition of Windows" (Server image) | Reported, not hidden |
| `restart-service` for `WinDefend` | — | Rejected by the helper's allowlist | Rejected |

### Fixed while measuring

- The startup list offered to switch off `SecurityHealth` (the Windows Security tray app). That would weaken security (H6), so Windows Security's entries are now left out of the list, refused by the host and refused by the helper's own validation, with tests at each layer.
- Startup names with a trailing space ("Autodesk Genuine Service ") are trimmed in titles.
- The cleanup confirm sheet now says Disk Cleanup applies its categories to every fixed drive, not only the system drive.

## Windows x64 (M5, 2026-12-12)

Build: CI run 48961857342, commit `daaebcd` (size check repeated on run 48962886094, commit `ca93272`), rustc 1.100.1. Same dev machine, same method as M4 (a copy of `fixpoint.exe` extracted from the installer, own WebView2 profile, local DevTools port). Device checks on the dev machine were read-only; nothing was disabled there.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64) | ≤ 15 MB | **1.62 MB** | ✅ |
| `fixpoint.exe` | — | 4.27 MB | |
| Initial JS bundle (gzip) | ≤ 250 KB | **96.7 KB** | ✅ |
| Devices route chunks (gzip, lazy) | — | 3.4 KB page + 3.1 KB store/view | |
| `devices_report` (215 devices, 8 graphs), 5 calls | — | 566 / 586 / 601 / 622 / 700 ms; 91 KB JSON | |
| Devices page, Refresh → re-rendered | — | 570–650 ms | |
| Quick scan with the Devices stage | ≤ 15 s | **11.1 s** (M4: 10.4–10.7 s) | ✅ |
| Idle CPU, Devices page visible | ≤ 1 % | **0.01 / 0.02 %** | ✅ |
| Idle RAM (private working set, app + WebView2) | ≤ 150 MB | 107.5–107.9 MB | ✅ |
| Instance IDs in the IPC payload | 0 | 0 (only FNV keys and masked hardware IDs) | ✅ |

## Windows x64 (M4, 2026-12-12)

Build: CI run 48956111484, commit `6ec38f7`, rustc 1.100.1. Same dev machine (i7-8650U, 4 cores / 8 threads), 30–55 % background CPU load from other apps. Measured on a copy of `fixpoint.exe` extracted from the installer, with its own WebView2 profile and the local DevTools port enabled to drive the UI. Frame timing is the interval between `requestAnimationFrame` callbacks (60 Hz display) plus Long Animation Frame entries (> 50 ms). CPU loads were Node scripts I started and stopped myself, busy-looping on every core.

| Metric | Budget | Measured | Result |
|---|---|---|---|
| Installer (NSIS, x64) | ≤ 15 MB | **1.58 MB** | ✅ |
| `fixpoint.exe` | — | 4.16 MB | |
| Initial JS bundle (gzip) | ≤ 250 KB | **96.6 KB** | ✅ |
| Diagnostics / Reports route chunks (gzip, lazy) | — | 3.9 KB / 1.9 KB | |
| Quick scan, start to finish | ≤ 15 s | **10.35 / 10.65 / 10.67 / 10.73 s** | ✅ |
| Quick scan with every core saturated | — | 16.7 s, 18.9 s | over (see STATUS known issues) |
| Full scan (2 cores busy) | — | 30.9 s | |
| Frame interval during an idle Quick scan | < 16 ms frame time | p50 16.7 ms, p99 16.8–17.0 ms; **one 51–56 ms frame at scan start in 3 of 4 runs** | ⚠️ |
| Same, no scan running (baseline, 2 × 10 s) | — | p99 16.8–16.9 ms, max 17.3 ms, no long frames | |
| Cancel → scan stopped | — | 13 ms | |
| Idle CPU, Overview visible | ≤ 1 % | **0.13 / 0.25 %**; FixPoint's own process 0.03–0.065 % | ✅ |
| Idle RAM (private working set, app + WebView2) | ≤ 150 MB | 120.7–121.8 MB | ✅ |
| Report preview (HTML) | — | 7.5 KB, no scripts, shown in a `sandbox=""` frame | |
| Exported Markdown report | — | 4.7 KB | |

### DoD runs

| Run | Window | CPU check | Finding |
|---|---|---|---|
| Idle machine | 60 s | Passed: 33 % average | none |
| 8 s spike on every core, Quick scan right after | 60 s | Passed: above 85 % for 12 % of the window | **none** ✅ |
| 78 s sustained load, Quick scan at 62 s | 49 s | Found: above 85 % for 97 %, p95 94 % | **"The processor has been under heavy load"**, Medium, 5 evidence rows ✅ |

### Fixed while measuring

- **Device facts stalled scans on a busy PC.** Each scan re-ran the WMI device query, which took about 40 s with every core busy, so the 30 s sampling window started after the load had ended and no CPU finding was raised. Scans now reuse the facts Overview loaded at startup. Full scan: 70 s before the fix (every core busy); 30.9 s after (2 cores busy; the saturated case wasn't re-run as a Full scan, but the saturated Quick scan took 16.7 s instead of 18.9 s).
- **Findings re-rendered on every progress tick.** The findings panel subscribed to the whole scan store; it now subscribes to the three fields it shows.
- **Graded categories listed passed checks as reasons** (Storage "Critical" also said "the busiest disk was active 1 % of the time"). Reasons for Attention or Critical are now only the findings.
- **A cancelled scan left its stage showing "Running"**; it now shows "Stopped", and "What was checked" says when its results come from an earlier scan.
- Rule summaries could print "-0%" from rounding; percentages are now clamped.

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
- M8: Linux ships as `.deb`/`.rpm` against the system WebKitGTK instead of a 77 MB AppImage; the elevated helper ships only in the Windows installer (repairs are Windows-only in v1); macOS battery readings are cached for 30 s, so the live view starts `pmset` at most twice a minute (and not at all when minimised); the other Linux and macOS tools run only when a scan or the Devices page asks; no D-Bus, IOKit or plist crates (allowlisted read-only tools instead).

## Other platforms

Linux and macOS are built, packaged and measured in CI since M8 (see the final report at the top). The table below is the M4 scan-probe status, kept for history; current per-OS status is in [CAPABILITIES.md](CAPABILITIES.md).
