# Architecture

FixPoint is a Tauri 2 app: a Rust core in several crates and a React UI rendered by the system WebView.

```
apps/desktop/src-tauri   Tauri shell: commands, events, window, capabilities (thin)
apps/desktop/src         React UI (features/, components/ui/, styles/tokens.css)
crates/fp-model          Shared types (serde + specta) → generated src/lib/bindings.ts
crates/fp-platform       Adapter traits per OS + mock
crates/fp-engine         Sampler, rules, evidence fusion, dependency graph, scoring   (no Tauri)
crates/fp-repair         Planner, policy, state machine, verification               (no Tauri)
crates/fp-drivers        Source registry, trust gate, downloads
crates/fp-helper         Elevated helper binary: allowlisted action IDs only
crates/fp-report         HTML / Markdown / text export with redaction
```

## IPC

- Commands are plain `#[tauri::command]` functions registered through `tauri-specta`, which also writes `apps/desktop/src/lib/bindings.ts`. CI regenerates the file (`cargo test`) and fails if the committed copy differs. There is one source of truth for types.
- Live data will use `tauri::ipc::Channel<T>` per stream, batched to ≤ 4 messages per second, never global events (§8).
- Heavy work runs in `spawn_blocking`; the main thread never blocks.

## UI

- Hash routing (`#/settings`) in a tiny Zustand store, so routes work the same in the browser preview and under Tauri's custom protocol. Each route is a `React.lazy` chunk.
- Design tokens are CSS variables in `styles/tokens.css`, exposed to Tailwind v4 through `@theme inline`. Switching theme is one attribute on `<html>`.
- Every reading is an `Availability<T>`, so the UI can't show `0` for "unknown".

## Sampling policy (§6.1, implemented in M2/M4)

The sampler runs only while a view that needs live data is visible, or while a scan runs. 1 Hz for live views, 2 Hz during scans (Quick 10 s, Full 30 s). With the window idle or minimised there are no timers.

## Scoring (§6.2, implemented in M4)

All weights and thresholds live in [`crates/fp-engine/engine.toml`](../crates/fp-engine/engine.toml), embedded at compile time and validated by a test (each weight set sums to 1; every weight is within 0..1).

```
priority   = severity/5 × (0.35·evidence + 0.25·persistence + 0.40·user_impact)
confidence = 1 − Π(1 − wᵢ) over the signals that fired, × 0.7 if any expected signal was unavailable
category grade: Healthy (nothing ≥ Medium) | Attention (any Medium or ≥ 2 Low) | Critical (any High/Critical with confidence ≥ 0.6)
overall grade = worst category grade, shown with the reasons that drove it
```

`Severity::score()` maps Info..Critical to 1..5 (0 means "no finding"). `evidence` is the finding's confidence, `persistence` is the share of the window above threshold for performance rules (1.0 for states such as low space or a pending restart, which last until fixed), and `user_impact` is a per-rule value from `engine.toml` (lower for a non-system volume).

**Spikes are not findings.** Performance rules read a 60 s time-weighted window: each sample counts for the gap since the previous one (capped at 2.5 s), merging the live 1 Hz history with the scan's 2 Hz samples. A rule raises a finding only when ≥ 60 % of the window is above threshold, or when two independent signals agree (for CPU: sustained share, top processes' share, peak). One signal alone never raises a finding. CPU, memory and disk need a minimum amount of data (`min_window_s`); with less, the check is reported as unavailable with the reason, not as passed.

**Every finding has evidence and a confidence.** `Draft::finish` refuses to build a finding with no evidence rows or zero confidence. The top 3 contributing processes are named as evidence, as a share of total CPU, never as a judgement about the program (H10).

**Categories.** CPU and temperatures → CPU & GPU; memory → Memory; disk activity, low space and drive health → Storage; startup apps, power mode and pending restart → Performance. Device problems and feature failures at a service or setting → Drivers & devices (M5). Security is reported as "not checked" with a reason until a later milestone, so it never counts as Healthy.

**Drive health and temperatures (post-v1, §9).** Both are the OS's or the hardware's own readings, judged by fixed rules (`rules/health.rs`):

- *Drive health* uses each drive's own verdict: Windows' `MSFT_PhysicalDisk` health and operational status, the SMART result from `smartctl` on Linux, or `system_profiler`'s SMART status on macOS. Failing → Critical; Warning (a degraded or stressed disk, an NVMe critical warning, a pre-failure attribute at threshold, self-test errors, or ≥ 100 % of rated endurance used) → High. A drive with no verdict is listed with the reason and never counted as healthy; if no drive has one, the check is unavailable.
- *Temperatures* are read at the start of the performance stage and every 4th sample (every 2 s), alongside CPU and memory. A sensor is hot at or above its kind's limit (CPU and GPU 90 °C, drive 70 °C, battery 50 °C, other 90 °C), or within 5 °C of the sensor's own critical limit when it publishes one, whichever is lower. A finding needs at least 3 readings and the sensor hot in ≥ 60 % of them. Hot while the CPU averaged under 30 % is High (it points at cooling, not load); hot under load is Medium; at the sensor's critical limit is High. These findings feed the "thermal/power" bottleneck.

## Scans (M4)

`Scanner` runs one scan at a time on its own thread. Stages: system info → storage (free space, drive health) → startup → power & restart → devices → performance (10 s Quick / 30 s Full at 2 Hz, temperatures every 2 s) → scoring. Messages (`Started`, `StageStarted`, `StageDone`, `Progress`, `Finding`, `Finished`, `Cancelled`, `Failed`) stream through a Tauri `Channel`. Cancel is a condvar, so it takes effect within one sample interval; a failed channel send also cancels, so a closed window never leaves a scan running. The last report is kept in memory only (H1) for the Overview and Reports pages. Device facts come from the copy Overview already loaded at startup (or the first scan), not a fresh WMI query: on a busy PC WMI took about 40 s in testing, which pushed the sampling window past the load being diagnosed.

## Reports (M4)

`fp-report` renders a `ScanReport` to HTML (inline CSS, no scripts), Markdown or plain text. Redaction runs on the rendered text and is on by default: device and user names (whole words), file paths (drive, UNC and home prefixes; drive roots are kept), and network addresses (IPv4, IPv6, MAC). Hardware and instance IDs (`PCI\VEN_…`, `USB\VID_…` and other bus prefixes) are replaced with `[hardware ID]`; device findings only ever carry the masked form, and instance IDs never leave Rust. Export uses the native Save dialog; nothing is uploaded.

## Devices and dependency graphs (M5, §5, §6.5)

`fp-platform` reads devices read-only: SetupAPI on Windows (every present device, disabled ones included, with node status, problem code and the driver's version, date and provider), the service manager opened with connect and query rights only, the camera and microphone privacy switches from `CapabilityAccessManager\ConsentStore`, and Wi-Fi link state from `GetIfTable2`. On Linux, sysfs (`/sys/class/net`, `bluetooth`, `sound`, `video4linux`, `input`, the bound driver module).

`fp-engine::devices` maps the OS problem code to a `DeviceState` (§5) with an explanation and advice that matches the cause:

| Code | State | Advice |
|---|---|---|
| 22 | Disabled | Turn it back on (not a driver problem) |
| 29 | Disabled | Firmware (BIOS/UEFI) setting |
| 1, 28 / 18 | DriverMissing | Install / reinstall the driver |
| 3, 10, 19, 31, 37, 39, 40, 48, 52 | DriverError | Reinstall the driver |
| 32 | DriverError | The driver's start setting |
| 24, 43 | PossibleHardwareFault | Reconnect or have it checked |
| 14, 21, 45, 47, others | UnableToVerify | None, or a guided check |

The UI gets an opaque key (FNV-1a of the instance ID) and the first hardware ID with everything after vendor and device masked. `PossiblyOutdated` and `UpdateAvailable` need a trusted driver source and aren't produced before M7.

`fp-engine::graphs` and `features` build one chain per feature, bottom-up: hardware → driver → service → configuration → observable test. Each node is ✓ / ✗ / ?. The walk reports the **lowest failed node**, and the feature's advice is that node's advice, so a privacy switch or a stopped service can never produce driver advice (tested for every case and every feature in `graphs_tests.rs`). A missing hardware node means "not on this PC", not a failure. Nodes FixPoint can't read are `Unknown` and come with a guided check (`guided.rs`).

| Feature | Read automatically | Guided |
|---|---|---|
| Wi-Fi | adapter, driver, WLAN AutoConfig, connected (implies the radio is on) | Airplane mode, radio switch |
| Bluetooth | radio (profile and enumerator devices excluded), driver, Bluetooth Support Service (starts on demand) | switch, pairing |
| Mobile hotspot | Wi-Fi adapter, driver, WLAN AutoConfig + Mobile Hotspot Service | network allows sharing, a device joins |
| Sound output / Microphone | sound hardware, driver, Windows Audio + Endpoint Builder, an enabled endpoint, microphone privacy switch | hearing it / input level |
| Camera | camera, driver, Frame Server, camera privacy switch | a picture in the Camera app |
| Touchpad | a device named as one (a generically named one is "can't verify", not "absent"), driver | on/off switch, Fn toggle |
| Keyboard Fn / backlight | keyboard, driver | the backlight key and Fn keys (firmware and maker software) |

A scan's Devices stage runs two checks: device problems (Disabled Low, DriverMissing / DriverError Medium, PossibleHardwareFault High; audio endpoints are left to the graphs, since people switch unused outputs off on purpose) and feature failures at a service or setting. A feature that fails at its driver is already covered by the device finding, so it isn't reported twice.

The disabled-device test (`crates/fp-engine/tests/vm_disabled_device.rs`) disables a harmless virtual device with `pnputil` and turns it back on. It needs `--features vm-tests` and `FIXPOINT_VM=1`, and only the CI runner (a throwaway VM) sets both (§11, H6).

## Repairs (M6, §6.3, §6.4)

```
Finding.recommended ─┐
Repair Centre offer ─┴─► policy::admit(plan id) ─► ConfirmSheet ─► Consent{plan}
                                                                      │
  Proposed ─► Consented ─► RecoveryCreated ─► Running ─► Verifying ─► Outcome
                 │              │                │           │
         policy::authorise   restore point    one helper   re-read the same check,
         (High = guided)     if Medium risk   action       judge(before, after)
                             (ask on failure)
```

- **Plans** (`fp-repair::plans`) are data: steps (each marked cancel-safe or not), side effects, risk, restart need, rollback method and a `VerificationSpec`. Plan IDs are `slug[:target]`, where the target is a service name, an opaque device key or an opaque startup key; instance IDs and registry paths never reach the UI.
- **Policy** refuses unknown plans and targets, services off the allowlist, a missing or mismatched consent, and High-risk plans (guided only).
- **State machine** (`machine.rs`): every transition appends a timestamped line to the run's log, and an illegal transition is an error, not a panic. Cancel works before Running, and during Running only on cancel-safe steps; when it can't, the Cancel button says why.
- **Recovery (H5):** Medium-risk plans (DISM + SFC) create a restore point first. If Windows can't (System Restore off, or a Server edition), the run stops and asks "continue without one?"; No ends it with nothing changed. Low-risk plans record why no restore point was needed. Switching a startup entry off returns an Undo plan, which is itself verified.
- **Execution:** `SystemHost` turns a plan into one typed `HelperRequest`. Elevated actions go to `fp-helper` through `ShellExecuteExW` `runas`; switching an entry under HKCU runs the same binary without elevation. While the helper runs, the app tails its progress file and forwards each line to the UI. A declined prompt (error 1223) ends the run as `NeedsAdmin` with "nothing was changed", and the other admin repairs show "Requires administrator" until one succeeds (§6.3).
- **Verification (H7):** the plan's check is read before and after: service running, device problem code, `StartupApproved` value, free space on the system drive, Windows' own connectivity level, or DISM's health check. `verify::judge` decides, in this order:

| Before → after | Outcome |
|---|---|
| Fail → Pass | **VerifiedFixed**, and only here: `Verified::check` is the only constructor of the proof that `fixed()` needs. A `compile_fail` doctest shows the proof can't be forged, and a test scans the sources so no other file names the variant. |
| any → not Pass, helper asked for a restart | RestartRequired |
| any → unreadable | UnableToVerify |
| any → Blocked (driver or hardware) | HardwareOrVendorNeeded |
| Pass → Pass, or unreadable → Pass | UnableToVerify ("nothing to verify" / "couldn't be read before") |
| any → Fail | Improved if the measured amount went up, otherwise Failed with the helper's reason |

- **Results** carry the before and after evidence, the run log, recovery, undo and duration, and the Outcome card shows before and after side by side. History is in memory (the last 50, this session only, H1). With Settings → Logs on (off by default), each result is also appended to `logs/repairs-<UTC day>.jsonl` in the app's local data folder: at most 2 MB a day, kept 1–90 days (default 14), with Delete all.
- **Offers:** a finding's `recommended` plans come first (low space on the system drive → cleanup, many startup apps → one offer per entry, a disabled device → turn it on, a stopped feature service → start it), then the general repairs, then guides for what FixPoint won't do itself (network reset, Storage Sense, restart, System Restore, official driver sources). Windows Security's startup entries are never offered for switching off, and the host and the helper both refuse them (H6).

### Helper protocol

`fp-helper <action-id> <hex(JSON params)> <progress file>`. The helper checks the progress file (name pattern, absolute, exists, empty, not a link or reparse point), parses the parameters into `HelperRequest` (internally tagged, `deny_unknown_fields`) and validates them, does one action, writes JSON-line `HelperEvent`s (`started`, `step`, `progress`, `line`, `health`, `done`, `rejected`) and exits: 0 done, 1 failed, 2 rejected, 64/65 bad arguments or progress file. It keeps no state, has no network code and takes no free-form command. See [SECURITY.md](SECURITY.md#the-elevated-helper-m6).

### Tests

`tests/orchestrator.rs` drives the whole lifecycle against a fake host: success, policy rejection, missing consent, declined elevation, cancel before Running, cancel refused on an unsafe step, partial failure, restart required, the DISM/SFC health stages, a failed restore point that asks first, and rollback (switch off → undo, both verified). `tests/system_host.rs` checks the real host on a mock platform (Windows Security entries are neither offered nor accepted). `tests/vm_repairs.rs` needs `--features vm-tests` and `FIXPOINT_VM=1`, which only the CI runner sets. It runs the real helper on that throwaway VM: it stops WLAN AutoConfig, disables `ROOT\KDNIC\0000` and adds a temporary HKCU Run entry, then checks that each repair ends VerifiedFixed with real before and after readings. It also checks that the restore-point request gets an honest answer, and that the helper itself rejects a service off the allowlist (`WinDefend`).

## Driver updates (M7, §6.6)

`fp-drivers` holds the trust gate, INF parsing, download progress, the session's candidate list and (Windows only) the Windows Update source, catalog and signature checks, staging folders and device properties. It depends only on `fp-model` and the `windows` crate, never on Tauri.

```
 Settings → Network: lookups on (off by default)
        │
 Search (app, unelevated) ── Windows Update Agent: IsInstalled=0 and Type='Driver'
        │                     match each listing's hardware ID to this PC's hardware or compatible IDs
        ▼                     listing checks: source · hardware ID · newer (version and date)
 Found ── "Download & check" ─► fp-helper download-driver (elevated)
                                 WUA download with real progress → protected staging folder
                                 → every check on the copy → Gate lines, Staged
        ▼
 Verified ── Repair Centre: "Create restore point & install …" ─► fp-helper install-driver
                                 re-check the folder and every package check → pnputil /add-driver /install
        ▼
 Installed ── History: Undo ─► fp-helper remove-driver → pnputil /delete-driver oemNN.inf /uninstall
```

- **Source.** v1 uses only the Windows Update Agent (`IUpdateSearcher`, `Type='Driver'`), which also covers an organisation's WSUS server when Windows Update is managed. Windows Update doesn't expose download URLs, so FixPoint never builds or follows one (H4). Linux shows driver updates as unavailable with the reason; the OEM registry (`registry.toml`, signed and reviewed) isn't in v1, and Settings lists it as "Not available".
- **The gate** (`gate::check_package`) runs eight checks in order and reports each with what it found. A failed check rejects the candidate with that reason:

| Check | How it's decided |
|---|---|
| Source | On the allowlist (`allowed_sources()`: Windows Update, the organisation's server). |
| Transport | Windows Update downloaded every byte (HTTPS with certificate checks and its own hash check against signed update metadata). Unreachable or interrupted fails here. |
| Hardware ID | The listing's ID is one of the device's, and the package's INF lists one of the device's IDs for this processor. |
| Architecture | The INF has a models section decorated for this processor. An undecorated section counts for 32-bit x86 only, as Windows does. |
| OS build | A section for this processor fits this Windows version, build and product type (`NTamd64.10.0...19041`, `…0x1`). |
| Newer | Version higher **and** date not older than the installed driver's (both read from the device again just before). A missing date fails. |
| Package hash | Every file in the INF's folder (except the catalog and the downloaded cabinet) is a member of the signed catalog: `CryptCATAdminCalcHashFromFileHandle2` (SHA-256, then SHA-1) and `WinVerifyTrust` in catalog mode. An extra file fails too. |
| Signature | `WinVerifyTrust` on the catalog with whole-chain revocation, and the signer is Microsoft's driver publisher ("Microsoft Windows Hardware Compatibility Publisher" or "Microsoft Windows"). |

  `Approved` can only be made by `check_package` when all eight pass; installing needs one. Before the download only Source, Hardware ID and Newer can be judged; the others show "Checked after the download". The UI says "installable" only after every check passed.
- **Staging.** The helper downloads through WUA, then `IUpdate::CopyFromCache` copies the package into `%SystemRoot%\Temp\FixPoint-<16 hex>`, created with the DACL `O:BAD:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)` (only SYSTEM and Administrators, protected from inheritance). The checks run on that copy. A rejected package is deleted at once; folders older than 24 hours are removed on every helper run. At install time the helper opens the folder only if it isn't a link or junction, is owned by Administrators or SYSTEM and still has exactly that DACL, then reads the device's IDs, version and date itself (Configuration Manager) and repeats every package check. The INF name and version must match what was checked.
- **Install** is the `update-driver:<candidate>` repair: Medium risk, so a restore point comes first (H5); steps restore → read the installed driver → re-check → `pnputil /add-driver <inf> /install` → read again. Verified only when the device reports the new version. Exit 3010 means a restart is needed (the result carries `restart_pending`, and a banner reminds the user, with "Remind me in 1 hour" and Dismiss). Exit 259 means Windows ranked the current driver higher: the package is removed again and the outcome says nothing changed.
- **Rollback.** The install records the driver store name Windows gave the package (`oemNN.inf`, found in pnputil's output by its pattern, so the language doesn't matter). History's Undo runs `remove-driver:<candidate>`: a restore point, then `pnputil /delete-driver oemNN.inf /uninstall`, verified when the device no longer uses that package. The restore point is the second way back.
- **Progress** (`progress::Meter`): bytes come from `IDownloadJob::GetProgress` every 250 ms. A percentage appears only when Windows Update reports the size; speed and time left only once the rate has been steady for 3 s (each one-second slice within 50 % of the average). Otherwise the bar is indeterminate and the text says "so far".
- **Device list.** After a search, a device with a found update shows "Possibly outdated", one with a verified update "Update available". Only devices that otherwise look fine change, so a fault is never hidden.

### Tests

- `tests/gate.rs` (every OS), the M7 DoD cases: a wrong hardware ID, a wrong build (including a server-only section), a wrong architecture (x86-only, ARM64-only, undecorated), a bad signature (invalid, or valid from another publisher), a hash mismatch (a file not in the catalog; no catalog), an unreachable source and an interrupted download each reject with their own reason, and a package that passes everything is approved. Also: older or equal versions, an older date, a source off the list.
- `tests/inf.rs`: decorations, `[Strings]`, quoted `;`, `\` continuations, per-architecture catalogs, UTF-16 with and without a BOM, hostile input.
- `tests/windows_package.rs` (Windows CI runner, read-only): copies a third-party package from the runner's driver store, checks that it passes every check, then that a changed file, an extra file and a damaged catalog are each rejected.
- `fp-repair/tests/drivers_host.rs`: lookups refused while off, listing checks, a scripted helper that passes or fails each check, a declined prompt, and install → undo bookkeeping.

### Firmware updates on Linux (post-v1, §9)

Linux has no driver source like Windows Update: kernel drivers come with the distribution. Firmware does come from fwupd, so `fp-platform::fwupd` asks the local fwupd service which updates it already knows of (`fwupdmgr get-updates --json`, on the H3 allowlist) and keeps each device's newest upgrade: version, urgency, release date, remote, restart needed. `SystemHost::firmware_search` refuses while "Allow driver lookups" is off and keeps the answer for the session (H1). This is advice, not the M7 pipeline. There is no trust gate, helper or install, because FixPoint installs nothing on Linux (H2, H6). fwupd checks its own signatures when the user installs with their software app or `fwupdmgr update`. `fp-repair/tests/firmware_host.rs` covers the gate and the failure messages; `fwupd.rs` tests the parser on a fixture (flagged and unflagged releases, downgrades skipped, dates).

## Cleanup & Unused Apps (post-v1)

Layers, as elsewhere: `fp-platform` reads (Windows: `windows/apps.rs` for the Uninstall keys, `store.rs` for `PackageManager`, `launches.rs` for UserAssist and Prefetch, `cleanup.rs` for temp sizes, the Recycle Bin and free space, `shell.rs` for Recycle Bin moves and Open folder, `files.rs` for the large-file walk). `fp-engine::cleanup` decides, without the OS: protection rules from `cleanup.toml` (`protect.rs`), "last used" from the newest source (`fuse.rs`, with "no record" kept apart), junk categories (`junk.rs`), leftover folders (`leftovers.rs`), and the scan's `apps.unused-space` Info finding (`rules/cleanup.rs`, in the Storage stage). `fp-repair` acts: `uninstall.rs` runs the queue (restore point for machine-wide apps, then each app through the helper or `PackageManager::RemovePackageAsync`, then a verified re-read), `cleanup.rs` cleans junk and recycles leftovers, both behind host traits (`CleanupSystem` in `cleanup_host.rs`) so the logic is tested with fakes. `fp-helper` runs the three privileged actions (`win/uninstall.rs`, `win/junk.rs`, `win/leftover.rs`), re-reading the registry and known folders itself. The Tauri commands (`cleanup_cmds.rs`, `files_cmds.rs`) keep the last inventory and every path they offered, and accept only those back.

The UI (`features/cleanup/`) is one page with four tabs; stores in `appsStore.ts` and `filesStore.ts`; pure helpers in `cleanupView.ts` and `queueView.ts`. "Freed" is always the system drive's free space measured before and after.

## Platform adapters (M8, §9)

`fp-platform::native()` picks one adapter at compile time: `windows/`, `linux*.rs`, `macos*.rs`, or `other.rs` (any other OS: live readings only, everything else says it isn't implemented). Each implements the same traits (`Platform`, `ScanProbe`, `DeviceProbe`, `ProcessHooks`, `ForegroundProbe`), so the engine, the rules and the UI don't know which OS they run on.

| | Linux | macOS |
|---|---|---|
| Device facts | sysfs classes (net, bluetooth, sound, video4linux, input) + bound module | one `system_profiler -json` run per probe (Wi-Fi, Bluetooth, audio, camera, SPI/USB input) |
| Services | `systemctl show` per role; the first unit systemd knows wins (`linux_services.rs`) | none to check (macOS runs them itself); says so |
| Radio switches | rfkill: any hard block → "off by a hardware switch", any soft block → "off in software" | `system_profiler` Wi-Fi / Bluetooth state |
| Keyboard backlight | `/sys/class/leds/*kbd_backlight` level | not readable; guided |
| Battery | `/sys/class/power_supply` | `pmset -g batt` (cached 30 s) + `ioreg` capacities |
| Foreground app | X11 `_NET_ACTIVE_WINDOW` → pid; Wayland: unsupported with the reason | `NSWorkspace.frontmostApplication` → executable name |
| End task | your own processes; desktop-session parts protected | refused (read-only in v1) |

New graph inputs: `DeviceProbe::radio()` and `keyboard_backlight()` default to "can't be read" (Windows keeps its old wording), so the Wi-Fi, Bluetooth and keyboard graphs judge the switch node only where an OS reports it. A switched-off radio fails at the Configuration layer with setting advice, never driver advice (`graphs_switch_tests.rs`). The macOS tool parsers (`macos_parse.rs`) are plain functions, so their tests run on every CI runner, and the macOS job runs the real tools.

Every external program runs through `fp-platform/src/exec.rs` (Linux and macOS: a fixed list of absolute paths, argument arrays, a cleared environment, a timeout and an output cap). See [SECURITY.md](SECURITY.md#read-only-tools-on-linux-and-macos-m8).

## Build, test and release (M8)

| Workflow | Runs | Jobs |
|---|---|---|
| `ci.yml` | every push and PR | frontend checks; Playwright (smoke, axe, keyboard); Rust on Windows (+ VM-only tests and the bindings drift check), Linux and macOS; audit (`cargo deny`, npm licences, notices drift); `bundle.yml` |
| `bundle.yml` | called by CI and release | six installers: Windows x64/arm64 (NSIS + helper), Linux x64/arm64 (.deb, .rpm, built on Ubuntu 22.04 for older glibc), macOS arm64/x64 (.dmg); each measured by `scripts/size-report.mjs` against the 15 MB budget |
| `release.yml` | `v*` tag or by hand | `bundle.yml` with signing (when the secrets exist), then SHA256SUMS, a Sigstore provenance attestation per file, and a draft GitHub release |

The Playwright tests run the production UI code in Chromium with `vite --mode e2e`, where `main.tsx` installs `src/e2e/mockBackend.ts` (a `mockIPC` handler that answers every command and streams a short scan over the channel). In every other mode the branch is a constant `false` and the mock isn't in the bundle (checked: the production build contains no trace of it).

## Windows test-binary manifest

`src-tauri/build.rs` embeds `windows-app-manifest.xml` into every target (app, tests) instead of letting tauri-build add it only to the app. Without Common Controls v6, Rust test binaries that link Tauri fail to start on Windows.
