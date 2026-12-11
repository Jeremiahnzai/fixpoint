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

## Scoring (§6.2, implemented in M4; weights will live in `engine.toml`)

```
priority   = severity/5 × (0.35·evidence + 0.25·persistence + 0.40·user_impact)
confidence = 1 − Π(1 − wᵢ) over corroborating signals, × 0.7 if any expected signal was unavailable
category grade: Healthy (no ≥ Medium) | Attention (any Medium or ≥ 2 Low) | Critical (any High/Critical with confidence ≥ 0.6)
overall grade = worst category grade, shown with the reasons that drove it
```

`Severity::score()` maps Info..Critical to 1..5 (0 means "no finding").

## Elevation (§6.3)

The main app runs `asInvoker` (embedded Windows manifest) and never elevates. Privileged work goes to `fp-helper`, launched through the OS prompt with one action ID and typed JSON parameters. The helper checks a compiled-in allowlist, streams JSON lines and exits. In M1 the allowlist is empty and every request is rejected.

## Windows test-binary manifest

`src-tauri/build.rs` embeds `windows-app-manifest.xml` into every target (app, tests) instead of letting tauri-build add it only to the app. Without Common Controls v6, Rust test binaries that link Tauri fail to start on Windows.
