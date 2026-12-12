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

**Categories.** CPU → CPU & GPU; memory → Memory; disk activity and low space → Storage; startup apps, power mode and pending restart → Performance. Device problems and feature failures at a service or setting → Drivers & devices (M5). Security is reported as "not checked" with a reason until a later milestone, so it never counts as Healthy.

## Scans (M4)

`Scanner` runs one scan at a time on its own thread. Stages: system info → storage → startup → power & restart → devices → performance (10 s Quick / 30 s Full at 2 Hz) → scoring. Messages (`Started`, `StageStarted`, `StageDone`, `Progress`, `Finding`, `Finished`, `Cancelled`, `Failed`) stream through a Tauri `Channel`. Cancel is a condvar, so it takes effect within one sample interval; a failed channel send also cancels, so a closed window never leaves a scan running. The last report is kept in memory only (H1) for the Overview and Reports pages. Device facts come from the copy Overview already loaded at startup (or the first scan), not a fresh WMI query: on a busy PC WMI took about 40 s in testing, which pushed the sampling window past the load being diagnosed.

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

## Elevation (§6.3)

The main app runs `asInvoker` (embedded Windows manifest) and never elevates. Privileged work goes to `fp-helper`, launched through the OS prompt with one action ID and typed JSON parameters. The helper checks a compiled-in allowlist, streams JSON lines and exits. In M1 the allowlist is empty and every request is rejected.

## Windows test-binary manifest

`src-tauri/build.rs` embeds `windows-app-manifest.xml` into every target (app, tests) instead of letting tauri-build add it only to the app. Without Common Controls v6, Rust test binaries that link Tauri fail to start on Windows.
