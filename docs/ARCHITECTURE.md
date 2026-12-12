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

**Categories.** CPU → CPU & GPU; memory → Memory; disk activity and low space → Storage; startup apps, power mode and pending restart → Performance. Drivers and Security are reported as "not checked" with a reason until later milestones, so they never count as Healthy.

## Scans (M4)

`Scanner` runs one scan at a time on its own thread. Stages: system info → storage → startup → power & restart → performance (10 s Quick / 30 s Full at 2 Hz) → scoring. Messages (`Started`, `StageStarted`, `StageDone`, `Progress`, `Finding`, `Finished`, `Cancelled`, `Failed`) stream through a Tauri `Channel`. Cancel is a condvar, so it takes effect within one sample interval; a failed channel send also cancels, so a closed window never leaves a scan running. The last report is kept in memory only (H1) for the Overview and Reports pages. Device facts come from the copy Overview already loaded at startup (or the first scan), not a fresh WMI query: on a busy PC WMI took about 40 s in testing, which pushed the sampling window past the load being diagnosed.

## Reports (M4)

`fp-report` renders a `ScanReport` to HTML (inline CSS, no scripts), Markdown or plain text. Redaction runs on the rendered text and is on by default: device and user names (whole words), file paths (drive, UNC and home prefixes; drive roots are kept), and network addresses (IPv4, IPv6, MAC). Serial numbers and hardware IDs are never collected, so that switch is fixed on. Export uses the native Save dialog; nothing is uploaded.

## Elevation (§6.3)

The main app runs `asInvoker` (embedded Windows manifest) and never elevates. Privileged work goes to `fp-helper`, launched through the OS prompt with one action ID and typed JSON parameters. The helper checks a compiled-in allowlist, streams JSON lines and exits. In M1 the allowlist is empty and every request is rejected.

## Windows test-binary manifest

`src-tauri/build.rs` embeds `windows-app-manifest.xml` into every target (app, tests) instead of letting tauri-build add it only to the app. Without Common Controls v6, Rust test binaries that link Tauri fail to start on Windows.
