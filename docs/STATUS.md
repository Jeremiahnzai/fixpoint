# Status

Legend: **Implemented** · **Partial** · **Not started** · **Not supported** (platform can't do it) · **Not tested** (code exists but hasn't been built or run on that OS).

Current milestone: **Post-v1: §9 gaps (drive health, temperatures, fwupd). Done (2026-12-13).** v0.1.0 was released on 2026-12-12 (M8); v0.2.0, with this work, was released on 2026-12-13. v0.2.1 (the redesigned UI and Overview) was released on 2026-12-14. What remains is listed under Known issues: signing certificates, real-desktop runs on Linux and macOS, and Linux restore snapshots.

In progress: **Cleanup & Unused Apps** (Windows), below. Not released. Built and tested in CI on all three platforms (PR #1); not yet run on a real PC.

## Wi-Fi Radar & Network Intelligence (in progress, 2026-12-14)

A new page after Drivers & Devices, built in steps: (A) real scan data and the list, (B) a 2D radar, (C) the 3D radar, (D) signal monitor, (E) traffic, (F) channels. Read-only: no connect or disconnect, no passwords, no packet capture, no router changes.

| Step A item | Windows | Linux | macOS |
|---|---|---|---|
| Scan for nearby access points: signal, band, channel, width, security and standard parsed from each beacon's information elements; hidden networks; SSIDs decoded lossily with control and bidi characters removed, shown as text only | **Partial:** CI only, not run on a real PC | **Partial:** `nmcli`, CI only | **Partial:** `system_profiler`, CI only |
| Tracking in memory: last 20 scans per access point, "new" for 10 s, gone after 2 missed scans ("Not seen since 21:42"), forgotten after 5 min, smoothed trend with a ±3 dB dead band, access points grouped by name, stable angle from the BSSID; scans at most once per 15 s | Implemented (engine, unit-tested) | same | same |
| This PC's connection: name, signal %, dBm, quality, standard, band and channel, security and cipher, link rate ↓/↑ ("radio link speed, not internet speed"), live throughput, "Updated 3 s ago" | **Partial:** CI only | **Partial:** one link rate | **Partial:** one link rate |
| Location required (Windows 11 24H2+): explained, **Open settings** (`ms-settings:privacy-location`) and Retry; never asks for administrator rights | **Partial:** CI only | — | names withheld: "—" with a note |
| Page: hero, scan now, auto-scan 15/30/60 s/Off only while visible and focused, filters (2.4/5/6 GHz, Secured, Open, Hidden), grouped list with masked BSSIDs and a reveal toggle, designed states (Location, no adapter, Wi-Fi off, listening, no networks, scan failed, not scanned), sidebar count, emerald accent and `--sig-*` tokens on this page only, `?mock=wifi` in dev builds with a MOCK DATA ribbon | Implemented (UI) | same UI | same UI |

Checked locally (2026-12-14): `pnpm typecheck`, `pnpm lint` and `pnpm test` pass (41 files, 314 tests; new: the view helpers, the page against fixtures, and contrast for the new tokens). Playwright smoke, keyboard walk-through and axe pass with the new page (the keyboard test failed once on a cold dev server and passed on rerun). Build: the page is its own chunk (8.0 KB gzip); initial JS 103.3 KB gzip of 250 KB; mock data isn't in the release build.

CI (PR #2, run for 18b6164): `cargo check`, `clippy -D warnings` and the bindings check pass; 400 Rust tests on Windows (33 new), 345 on Linux (30 new), 335 on macOS (30 new). New tests cover the information-element parser (WPA2/WPA3/transition/Enterprise/OWE, Wi-Fi 4–7, widths, truncated elements), SSID safety (non-UTF-8, control and bidi characters), the tracker (new/gone/forgotten, trend dead band, grouping, the 15 s throttle), the nmcli, `/proc/net/wireless` and system_profiler parsers on fixtures, the WLAN struct layouts, and a live scan on each runner (no Wi-Fi there: a reason, not a crash). The first run caught a clippy lint (`is_multiple_of`), an unused constant outside Linux and a wrong test fixture; all fixed. Installers: Windows x64 2.03 MB (was 1.99 MB), Linux x64 `.deb` 2.57 MB (was 2.51 MB). **Not yet done:** a run on a real PC with Wi-Fi (Windows with and without Location access, NetworkManager, macOS). Step A was later installed on a Windows PC and the page worked there.

| Step B item (2D radar, frontend only) | All platforms |
|---|---|
| SVG radar: rings at −40 … −90 dBm (no metres, R1); angle from the backend's BSSID hash, overlapping markers nudged along their ring only, never in or out (R2); the caption from R3 always shown, with an ⓘ that explains it | Implemented (UI, unit-tested) |
| Markers coloured by quality and never by colour alone; connected one ringed; hidden names hollow; not seen recently dashed and faded; new ones pulse 3 times; names for the connection, the 3 strongest and whatever is pointed at; access points of one network joined by a link that never runs through "This PC" | Implemented |
| Sweep (40°, one turn per 4 s) with a ping as it passes each marker: compositor-only CSS, paused with the other ambient motion (window hidden, unfocused or idle 45 s), gone under reduced motion | Implemented; CPU not yet measured in the app |
| Radar about 62 % beside a glass panel (list, or one access point's details with masked address and reveal, band, channel, width, standard, security, first/last seen, signal history and the network's other access points); one column below 1100 px; shared filters; hovering either side highlights the other; list reorders with FLIP | Implemented |
| Keyboard: the radar is one tab stop; arrow keys move round it clockwise, Home/End, Enter opens, Escape closes; every marker has a spoken summary | Implemented; axe passes on the radar and the details |

Checked locally (2026-12-15): typecheck, lint and `pnpm test` pass (42 files, 333 tests; new: the radar maths, and the page's radar, details, sync, keyboard and filters). Playwright: smoke, keyboard and axe pass in both themes, now with Wi-Fi data in the e2e backend and an audit of the open detail panel. That audit found a step A problem: with a count showing, the sidebar link's spoken name didn't start with its visible text (WCAG 2.5.3). Fixed. Page chunk 13.5 KB gzip (was 8.0); initial JS unchanged at 103.4 KB. The 2D radar is also what step C will fall back to.
CI (PR #2, run for 47fd041) passed, except the macOS x64 installer: twice it waited about 15 minutes for a runner and was cancelled without running a step (macOS arm64 passed). Installed on the same Windows PC; the page worked there.

| Step C item (3D radar, frontend only) | All platforms |
|---|---|
| 3D radar with React Three Fiber and three.js, no drei, no postprocessing, no model files, loaded only when shown (192 KB gzip of 220) | Implemented |
| Same honesty rules as 2D: rings at −40 … −90 dBm on the disc, angle from the BSSID, the R3 caption; each access point floats on a stem over the spot that shows its signal; links within a network | Implemented |
| Sweep (40°, every 4 s) with a ping on the disc as it passes each marker; markers by quality with connected, hidden-name, not-seen-recently and new states | Implemented |
| Orbit (drag), zoom (wheel), no panning; buttons to turn, zoom, reset and auto-rotate (off by default); hover and click; the same details panel, list sync and filters as 2D | Implemented |
| Keyboard: one tab stop with the same arrow-key order, Enter and Escape; a visible ring on the focused marker; every word is HTML (labels, buttons); the radar has a spoken summary | Implemented; axe passes on it (locally, where Edge gets the GPU) |
| DPR ≤ 1.5; 30 fps for the sweep, 60 while the camera moves, nothing while hidden, scrolled away, unfocused or idle | Implemented; measured in a browser and in the installed app ([SIZE_REPORT](SIZE_REPORT.md#wi-fi-radar-3d-step-c-2026-12-15)): sweep about 22 % of one core and 8 % GPU on an Intel UHD 620; idle and Low-resource mode about 3 %, the same as Overview |
| Falls back to 2D, with the reason, for: Low-resource mode (a switch on the page and in Settings → Appearance; it also holds the 2D sweep still), no WebGL 2, software graphics, Reduce motion, or a 3D view that fails or loses its context. "Use 3D anyway" for software graphics and Reduce motion (3D then holds still) | Implemented, unit-tested |

Checked locally (2026-12-15): typecheck, lint and `pnpm test` pass (44 files, 346 tests; new: the 3D/2D choice, the scene maths and frame pacing, and on the page the 2D reasons, the Low-resource switch, "Use 3D anyway" and the fall-back when 3D can't start). Playwright: smoke, keyboard and axe pass in both themes; axe now also audits the radar in Low-resource mode, so 2D is checked wherever 3D runs. New npm dependencies are all MIT (one BSD-3-Clause, `ieee754` through `buffer`).
CI (PR #2, runs for ef96693 and 91baf55) passed, after committing the licence notices CI regenerated for the new dependencies. One macOS installer job again waited 15 minutes for a runner and was cancelled without running a step. Installed on the same Windows PC: 3D runs on real scan data. Measuring there found that turning Low-resource mode off (or coming back to the page) left the radar in 2D saying "the 3D view stopped working": the radar counted its own context release on closing as a failure. Fixed, with a Playwright check. It also showed labels overlapping when access points sit at nearly the same angle and signal. Fixed: a label that would cover another (or "This PC") moves up over its own marker, with a line down to it, and a dBm ring label hides under a label. Checked by turning the camera round in 30° steps over a test cluster of three access points within 4° of each other: no overlaps at any angle. 3D chunk now 192.9 KB gzip.

| Step D item (signal monitor, frontend only) | Windows | Linux | macOS |
|---|---|---|---|
| Signal tab under the radar (Signal · Traffic · Channels; Traffic and Channels marked "Soon"), shown even when Location access hides nearby networks | Implemented | Implemented | Implemented |
| This PC's signal read every 2 s while the page is in front (was 5 s), kept 5 minutes in memory only; chart with the quality zones, smooth line, gradient fill; where no readings were taken the line just stops | Implemented; measured in the app (below) | **Not tested:** each reading runs `nmcli`; dBm where `/proc/net/wireless` has it, else estimated from the percentage (said under the chart) | **Not tested:** macOS repeats one reading for about 20 s (`system_profiler` is slow), so the line moves in steps |
| Now / average / lowest / highest; stability (Stable, Fluctuating, Improving, Deteriorating) from the last minute on the current access point: σ around a least-squares trend (Fluctuating from 4 dB), then the slope (±3 dB a minute), with the numbers in a tooltip | Implemented, unit-tested | Implemented | **Not supported:** no access point address, and repeated readings would look stable; the chip says why |
| "Switched access point" (BSSID changed) as dashed markers; drop-outs (disconnected or Wi-Fi off) as red spans | Implemented, unit-tested | Implemented | Drop-outs only (no BSSID) |
| One plain-language tip when the readings call for it: repeated drop-outs, Fair or Weak (and 5 GHz only if this network is heard there at −70 dBm or better), a jumpy signal, frequent switching, a falling one | Implemented, unit-tested | Implemented | Weak signal and drop-outs only |
| Toasts (new; the app had none): a polite live region, bottom right, 6 s, held while pointed at or focused, at most 3. "New network nearby: …" (at most one per scan, never for the first list, each network once per session) and "Connection is weakening" (falling and already Fair or worse, at most every 5 minutes). Both can be turned off in Settings → Wi-Fi alerts | Implemented, unit-tested | Implemented | Weakening: not shown (see stability) |

Checked locally (2026-12-15): typecheck, lint and `pnpm test` pass (48 files, 386 tests; new: the readings, events, stability, tips and alerts; the tab's states and its spoken summary; the 2 s sampling; the toaster). Playwright: smoke, keyboard and axe pass in both themes with the Signal tab on the page. Initial JS 104.0 KB gzip (+0.5 KB, the toaster); Wi-Fi page chunk 18.8 KB (was 14.9). Measuring found the connection was read every 3 s, not every 2 (or 6, not 5, before): a reading lands a moment after the 1 s tick that asked for it, so the next tick came up a few milliseconds short. Fixed with half a tick of slack, with a test.
CI (PR #2, run for ea3e592) passed for Windows, Linux and macOS x64 (macOS arm64 was still queued). Installed on the same Windows PC: the Signal tab charts the real connection (−66 to −72 dBm here), a reading every 2 s. Whole app with the Wi-Fi page open, readings on and the sweep paused (idle 45 s): 0.4–0.8 % of all 8 cores in two 30 s runs, within the 1 % idle budget; the connection readings themselves barely register in `fixpoint.exe` (the larger bumps are the 30 s auto-scan). Window in the background: 0.1 %, no readings. Details in [SIZE_REPORT](SIZE_REPORT.md#wi-fi-radar-signal-monitor-step-d-2026-12-15).

| Step E item (traffic) | Windows | Linux | macOS |
|---|---|---|---|
| Traffic tab (Signal · Traffic · Channels; Channels still "Soon"); only the open tab samples or pings | Implemented | Implemented | Implemented |
| Throughput ↓/↑ once a second from the live stream's byte counters (all hardware adapters, as on Overview), a 2-minute dual-area chart with a hover readout, and totals received and sent "with this tab open" this session (memory only). An ⓘ says live throughput is current traffic, not internet speed: no speed test | Implemented (`GetIfEntry2`) | Implemented (sysinfo) | Implemented (sysinfo) |
| Link use = throughput ÷ the radio link rate, each way, labelled "of the Wi-Fi link"; shown only when Wi-Fi is the one connected adapter, otherwise it says why | Implemented, unit-tested | Implemented (one link rate) | Implemented (one link rate) |
| One ICMP echo request to the default gateway every 2 s while the tab is visible (never doubled while one waits; 2 s timeout); RTT chart, jitter (mean change between consecutive answers), loss %, a tip for loss ≥ 5 % or a slow router, from at least 15 requests | **Partial:** CI only (`GetBestRoute`, `IcmpSendEcho`) | **Partial:** CI only (`/proc/net/route`, system `ping`) | **Partial:** CI only (`route -n get default`, system `ping`) |
| "Test internet latency": off by default; pings a host shown and editable in Settings → Network (default 1.1.1.1). The host is checked in the UI and again in Rust (an IPv4 address or a DNS name only), resolved to IPv4 at most every 5 minutes | **Partial:** CI only | **Partial:** CI only | **Partial:** CI only |

Checked locally (2026-12-16): typecheck, lint and `pnpm test` pass (51 files, 406 tests; new: the traffic and latency maths, host checks, the tab's stats, link use, the 2 s pings and their pause while hidden, the Settings host field). Rust: not compiled locally (no toolchain here); new parser tests for `/proc/net/route`, `route -n get` and `ping` output, host checks, and on Windows a loopback ping and a gateway lookup through the real API. Playwright: smoke, keyboard and axe pass in both themes, now with an audit of the Traffic tab. The keyboard walk-through was flaky on a busy PC before this change too (its first Tab could land before the app rendered); it now waits for the Overview heading. Wi-Fi page chunk 22.7 KB gzip (was 18.8); initial JS 104.1 KB. Chart colours (two new tokens, `--series-a` emerald and `--series-b` violet) pass a colour-blind separation check on both themes' surfaces.
CI (PR #2, runs for 507e3fb, d672775 and ac9d19e) passed on Windows, Linux and macOS after committing the bindings CI generated (specta types the round-trip time as `number | null`). Installed on the same Windows PC: the router answers (192.168.1.1 at about 5 ms on one network; 10.96.98.1 later, with 13 % loss), live throughput, session totals and link use "of the Wi-Fi link" (54 Mbps) all show. Measuring found the tab redrew about 2.6 times a second; it now redraws once a second from one clock. Whole app with the Traffic tab open: 0.3 % of all cores with the window visible but not focused, 1.4 % focused (the Signal tab: 0.9 %), nothing while minimised. Internet latency not yet tried on a real PC (off by default). Details in [SIZE_REPORT](SIZE_REPORT.md#wi-fi-radar-traffic-step-e-2026-12-16).

| Step F item (channels) | Windows | Linux | macOS |
|---|---|---|---|
| Channels tab (the "Soon" badge is gone); reads nothing of its own: it shows the last scan, so it costs nothing between scans | Implemented | Implemented | Implemented |
| Spectrum by band (2.4, 5 and 6 GHz, only the bands heard): each access point a translucent rounded hill across the channels it uses, as tall as its signal and coloured by quality; this PC's router (its access point, and its guest network or other band, matched by address, never by name) outlined in the accent, the connection named with "You"; hills grow in when the tab opens; hover or focus names one (SSID, dBm, quality, channel); one tab stop with arrow keys, Enter opens the access point's details above and pointing lights it up on the radar | Implemented (widths from the beacon) | **Partial:** NetworkManager gives no width, so every network is drawn and scored as 20 MHz | **Partial:** no BSSIDs, so only the connection itself counts as this PC's router (a guest network on it counts as a neighbour) |
| Congestion per 20 MHz channel in Rust (`fp_engine::wifi::channels`): networks on it or overlapping it, weighted by signal (1 at −55 dBm or stronger, nothing at −90); 2.4 GHz channels up to 4 apart overlap (1 − distance/5); on 5/6 GHz a wider network counts 1 on its primary channel and ½ on the others it covers. Clear under 1, Busy, Crowded from 2.5, as a heat strip under each band with the channel numbers, a hover readout and the busy runs in words. This PC's router isn't counted against itself | Implemented, unit-tested | same | same |
| Recommendation card, only when connected and this PC's access point is in the scan: clear ("No change needed"), busy with nothing clearly better ("changing it probably wouldn't help"), or quieter channels of the same width (at least 1 quieter and a bucket lower; 2.4 GHz: 1, 6 or 11; 5 GHz: no radar-detection channels unless the router already uses them, said when suggested). Suggests 5 or 6 GHz when the 2.4 GHz channel is busy and the same router is heard there at −70 dBm or better. Says the view only sees what this PC hears, and that FixPoint never changes router settings | Implemented, unit-tested | same | same |

Checked locally (2026-12-24): typecheck, lint and `pnpm test` pass (53 files, 423 tests; new: the tab's states, the advice for the spec's example and the other cases, the spectrum's keyboard and hover, withheld names, the axis and the strip's words, and a port of the scoring for mock data that runs the Rust tests' worked examples). Playwright: smoke, keyboard and axe pass in both themes, now with an audit of the Channels tab. Wi-Fi page chunk 26.9 KB gzip (was 22.8, measured the same way); initial JS unchanged at 104.1 KB. Rust: not compiled locally (no toolchain here); 16 new tests for the spans, overlap, scoring, buckets, this PC's router, the advice and the view. Measured later in the installed app; see below.
CI (PR #2, runs for 911c69f and 4b635a3, with the report section below) passed on Windows, Linux and macOS: `cargo check`, clippy and the 16 new channel tests. The first run failed only the bindings check, on a line break missing from the hand-written `bindings.ts` before the new `channels` field (the types themselves matched what specta generates); fixed in 4b635a3. Installers built for all six targets within their size budgets.
Installed on a Windows PC (CI build for 4b635a3, 2026-12-26): with real scans (2 to 4 access points on 2.4 GHz), the tab shows the spectrum, the strip and the advice ("Channel 5 is clear here"). Whole app with the Channels tab open and the page focused: 0.5–0.7 % of all cores, the same as the Signal (0.5–0.6 %) and Traffic (0.6–0.7 %) tabs; nothing while minimised. The tab changes only when a scan lands. Details in [SIZE_REPORT](SIZE_REPORT.md#wi-fi-radar-channels-step-f-2026-12-24). Not yet tried with 5 or 6 GHz networks in range, or on Linux or macOS.

| Report Wi-Fi section (§8) | All platforms |
|---|---|
| A "Wi-Fi" section in every format, from what Wi-Fi Radar holds in memory (nothing is read for a report; without a visit to Wi-Fi Radar it says so): this PC's connection (network, signal, band and channel, standard, security and cipher, link rate "not internet speed", access point and adapter) with how long before the report it was read; disconnected, or why it couldn't be read | Implemented, unit-tested (Rust) |
| Channel congestion: the survey's advice about this PC's channel in one paragraph (quieter channels, the other band) and each band heard in a line ("crowded: channels 9–11; busy: …"), with the scan's age and that only networks this PC heard count; why it's missing when Location access hid the networks | Implemented, unit-tested (Rust) |
| Redaction: "Hide network names and addresses" (on by default) now also hides this PC's network name, access point and adapter, and the other band's name in the advice. New switch "Leave out nearby Wi-Fi networks", on by default (session only, like the others): off, the report lists each network heard once (name, signal, band and channel, security; never addresses), names still hidden while the switch above is on. The footer lists nearby networks among what was hidden | Implemented, unit-tested |

Checked locally (2026-12-24): typecheck, lint and `pnpm test` pass (53 files, 423 tests). Rust: not compiled locally; 4 new report tests (no visit to Wi-Fi Radar; the default report hides names, addresses and nearby networks in every format and has the connection, the advice and the band lines; nearby networks only when asked, named only with names shown; disconnected and Location off). The switch is "Leave out …" (on by default) rather than the spec's "Include nearby networks" (off by default): the same choice, worded like the other redaction switches.
CI (PR #2, runs for 911c69f and 4b635a3) passed on Windows, Linux and macOS, with the 4 new report tests. Not yet tried in the installed app with a real connection.

## Cleanup & Unused Apps (in progress, 2026-12-14)

A new page between Apps & Screen Time and Drivers & Devices: what's taking space and safe ways to get it back. Nothing is removed without the user ticking it and confirming (H6).

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Installed apps: the `Uninstall` keys (HKLM, HKLM WOW6432Node, HKCU), skipping system components and updates (`ParentKeyName`); Store apps for the current user from `PackageManager` (main packages only, framework, resource and system packages skipped). Icon, publisher, version, install date, size (installer's figure shown with `~`, or measured on request) | **Partial:** CI only, not run on a real PC | Not supported, with the reason | Not supported, with the reason |
| Honest "last used": newest of FixPoint's screen time, Explorer's UserAssist launch history and Prefetch (only when already readable). Each date names its source; with none, "Last used: unknown". File access times are never used. Apps with no record are listed apart and never counted as unused | **Partial:** CI only | — | — |
| Protected apps: runtimes, drivers and hardware helpers, security software, Windows parts and FixPoint itself, by word-start rules in `crates/fp-engine/cleanup.toml` (unit-tested; checked at start-up). Never listed as unused; the checkbox is disabled with the reason | **Partial:** CI only | — | — |
| Safe uninstall: review sheet, restore point first when an app is machine-wide (H5, asks on failure), the app's own uninstaller one at a time with its window visible, verified by re-reading the registry (H7). Outcomes: Removed / Uninstaller cancelled by user / Failed (exit code in plain words) / Restart needed / Still installed | **Partial:** CI only | — | — |
| Leftover folders after a verified removal: sizes shown, never ticked or deleted automatically, sent to the Recycle Bin on request | **Partial:** CI only | — | — |
| Temporary files: your temp folder (in-app), Windows temp, Update cleanup, Delivery Optimization, thumbnails, crash dumps (Windows Disk Cleanup, preset slot 43, one administrator prompt). Recycle Bin separate, always asked. "Freed" is free space measured before and after | **Partial:** CI only | — | — |
| Large files: over 100 MB in Downloads, Desktop, Videos and Documents only, cancellable background scan; filters for installers in Downloads and files older than 6 months; Open folder, Send to Recycle Bin (confirmed, OneDrive noted) | **Partial:** CI only | — | — |
| Links: Overview's Storage card shows "Free up space" when space is critically low; the Repair Centre's cleanup offer links to Junk files; Diagnostics' new Info finding `apps.unused-space` (unused apps over 5 GB) opens the Unused tab | Implemented (UI) | same UI | same UI |

Checked locally (2026-12-14): `pnpm typecheck`, `pnpm lint` and `pnpm test` pass (39 files, 256 tests; 20 new: the view helpers, the queue, and the page against fixtures: unused list and sorting, protected apps disabled with the reason, review → uninstall → verified outcome → measured "Freed", the Recycle Bin confirmation, preview without zeros). Playwright smoke, keyboard walk-through and axe (WCAG 2.2 AA, both themes) pass with the new page.

CI (run 49351532685, PR #1, all 12 jobs green; the macOS jobs needed re-runs because GitHub's macOS runners dropped them before they started): `cargo check`, `clippy -D warnings`, the bindings check and 367 Rust tests on Windows including the VM tests (66 new); 315 on Linux (51 new) and 305 on macOS (51 new). The new Rust tests cover UninstallString parsing (quoted paths, arguments, `a.exe & del` and other shell strings), the MSI product-code validator, uninstallers outside the allowed folders being rejected, the protection rules and their config, last-used fusion, leftover-folder safety, the junk categories, the unused-apps finding, and the uninstall queue and junk cleaning with fake hosts (restore point only for machine-wide apps, a failed restore point asks, exit codes 1602/1603/3010, cancel, verified removal, measured freed space). Two compile errors from the first CI build were fixed (a lifetime in the Windows app-folder list, a type in the junk report's error fallback). Installers: Windows x64 1.99 MB (was 1.84 MB), Linux x64 `.deb` 2.51 MB (was 2.36 MB). **Not yet done:** a run on a real PC (listing apps, uninstalling a per-user test app, cleaning temporary files); nothing has been uninstalled or deleted outside tests.

## Post-v1: drive health, temperatures and fwupd (§9)

v1 shipped without three parts of the §9 capability matrix. This adds them, at the levels §9 sets.

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Drive health: each drive's own verdict, in the scan's Storage stage | **Partial (as §9):** `MSFT_PhysicalDisk` health and operational status, read as a standard user. Wear, temperature and error counters need administrator rights and aren't read | **Partial (as §9):** `smartctl --json` when smartmontools is installed (added to the H3 allowlist, read-only arguments only). Without administrator rights the check says so instead of guessing | **ReadOnly (as §9):** `system_profiler` SMART status |
| Temperatures, read every 2 s during the scan's Performance stage | **Partial:** ACPI thermal zones from the performance counters; 0 °C placeholders dropped | **Partial:** `/sys/class/hwmon`, CPU chips reduced to their package reading, the sensor's own critical limit used | **Unsupported (as §9):** no public API; the check says so |
| Fans | Not supported: Windows has no standard reading | **Partial:** `hwmon` `fan*_input`, shown in the temperature check's evidence | Not supported (no public API) |
| Rules: `storage.drive-health` (Failing = Critical, Warning = High) and `thermal.temperatures` (sustained only; hot while idle = High; near the sensor's critical limit = High). Thresholds in `engine.toml`; thermal findings feed the "heat or power" bottleneck | Implemented | Implemented | Drive rule only |
| Guides in the Repair Centre: "Back up before a drive fails" and "Help the PC cool down", opened from the findings | Implemented | same UI | same UI |
| Firmware updates from fwupd, listed as advice: a Firmware updates card on Drivers & Devices, behind "Allow driver lookups"; each device's upgrade with version, urgency, date, remote and restart; how to install it. FixPoint refreshes, downloads and installs nothing | — (Windows Update covers firmware) | **Partial (as §9):** `fwupdmgr get-updates --json`, read-only, on the H3 allowlist | — (Software Update) |

Tests in CI (run 49097081977, all 12 jobs green on the first run): 295 Rust on Windows including the 6 VM tests (24 new); 257 on Linux (22 new); 248 on macOS (21 new); 195 frontend (2 new assertions). The new tests cover the drive verdicts (Windows status codes, smartctl JSON for healthy, failing, warning, permission-denied, USB-bridge and virtual disks, macOS SMART status), the hwmon reader on a fake sysfs tree (package reading, `Tdie` over `Tctl`, hottest core, placeholder and 65535-RPM values dropped), the Windows zone conversion with real readings from this PC, both rules (one hot reading isn't a finding; sustained under load = Medium; hot while idle = High; critical limit lowers the threshold; too few readings = unavailable with the reason) and a full mock scan that reaches the report with the thermal bottleneck.

fwupd (run 49099583410, all 12 jobs green): 301 Rust on Windows, 264 on Linux, 254 on macOS, 201 frontend. New: the fwupd parser on a fixture (newest upgrade per device, downgrades skipped, unflagged releases from older fwupd, dates), the host (no card without a source, refused while lookups are off, the answer kept for the session, a missing or failing fwupd says why), a live `fwupdmgr` call on the Linux runner (an answer or a reason), and the card (hidden off Linux, disabled with the reason, lists versions and urgency, no install button). Installers: Windows x64 1.84 MB, Linux x64 `.deb` 2.36 MB.

Real machine (HP laptop, Windows x64, read-only, CI build of 736c268): the Quick scan's Drive health check passed with "INTEL SSDPEMKF256G8H: healthy (Health status: Healthy; operational status: OK)". Temperatures passed with six ACPI zones (CPUZ up to 68 °C, CHGZ 71 °C, LOCZ and EXTZ 61 °C, BATZ 36 °C, HEPZ 30 °C); GFXZ and PCHZ report Windows' 0 °C placeholder and were left out. Quick scan 11.1 and 11.7 s, against 10.8–11.0 s in M8 and a 15 s budget. Installer 1.83 MB (was 1.82 MB), installed 5.05 MB.

## M8 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| Adapter completion / read-only adapter | — | **Completed:** systemd service checks (`systemctl show`, allowlisted), rfkill radio switches, keyboard backlight level, report export through the GTK Save dialog | **New, read-only:** model and build (`sysctl`), battery (`pmset`, `ioreg`), network services and devices (`system_profiler -json`), launch agents, Low Power Mode, screen time via `NSWorkspace`, End task refused, report export through the AppKit Save dialog |
| Feature graphs judge radio switches and the backlight where the OS reports them | Unchanged ("can't be read", guided) | Implemented | Wi-Fi and Bluetooth switches |
| Accessibility audit: axe-core (WCAG 2.0–2.2 A/AA) on all 7 pages in light and dark themes, plus a keyboard walk-through (skip link, every nav item by keyboard, visible focus ring, no keyboard trap) | Implemented (Playwright in CI, Chromium, mocked backend) | same UI | same UI |
| Playwright smoke test: launch → Quick Scan → open finding → export report (§11) | Implemented (CI) | — | — |
| Dependency and licence audit: `cargo deny` (advisories, licences, bans, sources) for all six targets; npm licence allowlist; `THIRD_PARTY_NOTICES.md` generated and drift-checked | Implemented (CI) | Implemented (CI) | Implemented (CI) |
| H3 source scan: only three files may start a process, and no file names a shell | Implemented (CI on all three OSes) | ✓ | ✓ |
| Installers per OS/arch, each with the 15 MB budget enforced | x64 + arm64 NSIS (with helper) | x64 + arm64 `.deb` and `.rpm` (no AppImage: 77 MB) | Apple silicon + Intel `.dmg` |
| Signed release builds | **Partial:** `release.yml` Authenticode-signs and verifies when `WINDOWS_CERTIFICATE` is set; no certificate is configured, so builds are unsigned | Not signed (normal for .deb/.rpm outside a repository) | **Partial:** Developer ID + notarisation when the `APPLE_*` secrets are set; none configured, so ad-hoc signed |
| Release provenance: SHA256SUMS + Sigstore attestation per file, draft release | Implemented in `release.yml`. **v0.1.0** (tag on b12fd63, run 49005285954): 8 installers, `SHA256SUMS` and the size reports, published on 2026-12-12; the x64 installer's checksum and attestation verified after download. **v0.2.0** (tag on c4a11c5, run 49100975998): the same set, checked the same way, published on 2026-12-13. **v0.2.1** (tag on a94eab1, run 49166500863): the same set, checked the same way, published on 2026-12-14 | same | same |
| Final SIZE_REPORT per OS/arch; README (setup, dev, build, package, test); ARCHITECTURE, CAPABILITIES, PRIVACY, SECURITY updated; licence placeholder + third-party notices | Done | Done | Done |

M8 Definition of Done:
- **Linux adapter completion** ✅ (what §9 targets for v1, except fwupd, Timeshift/snapper and SMART, which are listed under Known issues; SMART and hwmon temperatures were added after v1, above): service state, radio switches and backlight unit-tested on parsers and run against the real runner (`linux_services.rs`, `linux_devices.rs`); the graphs' new switch paths are table-tested (`graphs_switch_tests.rs`).
- **macOS read-only adapter** ✅: compiled, clippy-clean and tested on the macOS runner (`device_info_on_this_machine`, `reads_once_and_answers_consistently`, `front_app_off_the_main_thread`, End task refused); the output parsers are tested on every runner (`macos_parse_tests.rs`). Not run on a real Mac.
- **Accessibility audit (axe + keyboard walk-through)** ✅: found and fixed one real issue: the health ring's segments had `aria-label` without a role, so screen readers ignored the label (axe `aria-prohibited-attr`, serious); they're now `role="img"`. All pages then pass in both themes.
- **Dependency/licence audit** ✅: `cargo deny check` passes (no advisories, every licence on the allowlist); 48 npm production packages all allowed; 329 crates listed in the notices with 175 distinct licence texts.
- **Signed release builds** ⚠️ partial: the pipeline signs and verifies when certificates exist; none is configured for this repository. Builds are checksummed and carry Sigstore provenance (v0.1.0 was released this way, unsigned).
- **Final SIZE_REPORT per OS/architecture** ✅: six installers, 1.66–2.33 MB each (budget 15 MB): [SIZE_REPORT.md](SIZE_REPORT.md#final-report-every-os-and-architecture-m8-2026-12-12).
- **Complete docs** ✅: README, ARCHITECTURE, CAPABILITIES, PRIVACY, SECURITY, STATUS, SIZE_REPORT, DEPENDENCIES, THIRD_PARTY_NOTICES.

Real machine (Windows, read-only, M8 build): repeat cold start 1.34–1.42 s (first launch of the copy 1.71 s, WebView2 profile creation); idle CPU 0.25 % visible, 0.02 % minimised; idle RAM 112.9 MB; Quick scan 10.8–11.0 s with p99 frame interval 16.8–17.0 ms. Tests in CI (run 49003605203, all 12 jobs green): 265 Rust on Windows, plus 1 VM device test and 5 VM repair tests; 235 on Linux; 227 on macOS; 195 frontend (Vitest); 4 Playwright (smoke, axe light, axe dark, keyboard).

## M7 deliverables

| Item | Windows | Linux | macOS |
|---|---|---|---|
| `fp-drivers`: trust gate (8 checks, each with a reason), INF parsing, version and date rules, progress meter, session candidate list | Implemented | Implemented (CI) | — |
| Settings → Network: "Allow driver lookups", off by default, and the list of trusted sources; the backend refuses a search while it's off | Implemented | Shows driver updates as unavailable, with the reason | Not tested |
| Windows Update driver search (`IUpdateSearcher`, `Type='Driver'`), matched to this PC's hardware and compatible IDs, with the listing checks | Implemented | Not supported (firmware from fwupd is listed since post-v1, see above) | — |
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
| Live metrics, device/OS/battery info | Implemented (M2) | Implemented, CI only (not run on a Linux desktop) | Implemented (M8), CI only (not run on a Mac) |
| Apps & screen time | Implemented (M3) | Implemented, CI only; Wayland: tracking unsupported with the reason | Listed read-only, End task refused; screen time via `NSWorkspace` (CI only) |
| Diagnostics engine and scans | Implemented (M4) | Implemented, CI only | Implemented, CI only (no disk activity or restart flag; says so) |
| Devices and dependency graphs | Implemented (M5) | Partial (M8): sysfs devices, systemd services, rfkill, backlight; CI only | Read-only (M8): `system_profiler` devices and radio switches; CI only |
| Repairs and elevated helper | Implemented (M6) | Unavailable, with the reason (guides shown) | Unavailable, with the reason (guides shown) |
| Driver updates | Implemented (M7) | Firmware from fwupd, listed as advice (post-v1); kernel drivers come with the distribution | Unsupported (Apple ships drivers with macOS) |
| Report export | Implemented (M4) | Implemented (M8, GTK dialog), CI-built only | Implemented (M8, AppKit dialog), CI-built only |
| Cleanup & unused apps | Partial (in progress): built and tested in CI, not run on a real PC | Not supported, with the reason | Not supported, with the reason |
| Installers | x64, arm64 | x64, arm64 (.deb, .rpm) | Apple silicon, Intel (.dmg) |

## Known issues

- **Linux and macOS haven't been run on a real desktop.** Every adapter is compiled, linted and tested on GitHub's runners, and the installers are built and measured there, but nobody has launched the UI on a Linux or macOS desktop yet. Start-up, idle CPU and RAM are measured on Windows only.
- **No signing certificates are configured.** Windows builds are unsigned (SmartScreen warns), macOS builds are ad-hoc signed (Gatekeeper asks). The release workflow signs and verifies as soon as the secrets exist. v0.1.0 is out unsigned.
- **Not implemented (§9 target):** Linux restore snapshots (Timeshift/snapper). Linux has no repairs, so there is nothing yet for a snapshot to protect.
- **fwupd's list is only as fresh as fwupd's last refresh.** FixPoint never refreshes it (that downloads from the LVFS); fwupd does so on its own timer, and the card says how to refresh by hand. The fwupd path has run only against a parser fixture and the CI runner (a VM without updatable firmware), not a real Linux laptop.
- **Drive health and temperatures are partial, by design (§9).** Windows reads the drive's health verdict but not its wear or temperature (administrator only). On Linux, `smartctl` usually needs administrator rights to open a disk, so most desktops will see "needs administrator rights" rather than a verdict. Windows' ACPI zones are named by the PC maker's firmware (`CPUZ` is often near the CPU, not in it), and many PCs have none. Only seen on one real PC (Windows); On Linux, `hwmon` and `smartctl` have only run on the CI runner, a VM.
- **macOS:** Login Items (System Settings › General) aren't counted as startup items, only launch agents; network adapters show no link speed; a battery's time-left updates at most every 30 s.
- **Linux:** `systemctl --user` needs a desktop session, so audio services outside one show "couldn't be read" with the reason; the radio switches are read from rfkill only, so Wi-Fi turned off in a network manager without an rfkill block isn't recognised as switched off (the link state still shows it isn't connected).

- **A vendor driver that replaces Microsoft's generic one can be rejected as "not newer".** The rule is strict (§6.6): the offered version must be higher than the installed one. Microsoft's inbox drivers use Windows' own version numbers (10.0.26100.x), so Windows Update's vendor package for the same device (here Wacom 7.6.1.55 for HP Pen Service) is rejected with that reason, even though Windows itself might rank it higher.
- **The driver search can take minutes.** It's Windows Update's own search: 33 s in one probe, 151 s in another on the same PC. The UI shows elapsed time and no percentage.
- **The full Windows Update download → install → undo path hasn't run end to end yet.** Each part is tested: the trust gate on real signed packages on the CI runner, the host flow with a scripted helper, and `pnputil` through the M6 helper path. But no driver was downloaded or installed on the dev machine (H6), and there's no VM test for it yet, because it depends on Windows Update offering the runner a driver.

- **On Windows, several settings can't be read, so most features end as "Needs a quick check":** Airplane mode and the Wi-Fi radio switch (inferred only when connected), the Bluetooth switch, the touchpad switch, and Fn/backlight state. Each has a guided check instead of a guess. (Linux reads the radio switches and the backlight level since M8; macOS reads the radio switches.)
- Touchpads are found by name ("touchpad", "PTP", "pointing device" and similar). One listed under a generic name ("I2C HID Device") shows as "can't verify", not "absent".
- A sound output turned off in Sound settings is judged from its device state; that path is unit-tested but hasn't been seen on a real machine yet.
- Overview reads the device list once at startup (about 0.6 s on a background thread, after the window is shown).
- Linux has no system-wide camera or microphone privacy switch, so those graph nodes say so.

- **Under a load that saturates every core, the busiest process can be missing from the CPU finding's evidence.** With my test load on all 8 threads, the finding was raised correctly, but its "top processes" named VS Code and WebView2 instead of the load. The Apps list also stopped updating until the load ended. With the load on 2 threads, the Apps list showed it correctly (23.4 %). Cause not found yet; the next step is a CI test that saturates the runner and checks the process list.
- **One long frame when a scan starts, sometimes.** M4: one 51–56 ms frame right after Start in 3 of 4 scans. M8: with Diagnostics already open, no long frames in 3 scans (one 33 ms frame in one); opening Diagnostics and starting a scan at once gave one 83 ms frame (the page's first render). Not fully explained.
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
- Rust is compiled and tested only in CI; the dev machine has no Rust toolchain (disk space).
