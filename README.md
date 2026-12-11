# FixPoint

An open-source desktop app that shows how healthy your PC is and why it's slow, which devices and drivers are broken, and which fixes are safe. Everything runs locally: no accounts, no cloud, no telemetry. It only repairs what it can undo, only after you agree, and then checks whether the repair worked.

> **Status:** early development (milestone M1: skeleton and design system). See [docs/STATUS.md](docs/STATUS.md).

## Stack

Tauri 2 · Rust · React 19 + TypeScript · Tailwind CSS v4 · Radix UI primitives · Zustand. See [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).

## Develop

Requirements: Node ≥ 22.12 and pnpm. For the Rust side you also need Rust stable and the [Tauri prerequisites](https://tauri.app/start/prerequisites/) (on Windows: the MSVC C++ build tools and WebView2).

```sh
pnpm install
pnpm dev          # UI only, in your browser at http://localhost:1420 (no system access, shown as "Browser preview")
pnpm tauri dev    # the full desktop app (needs Rust)
```

The dev build has a component gallery at `#/dev/ui`. It uses mock data and isn't included in production builds.

**Low-disk setup:** the Rust toolchain and a Tauri build need about 10 GB. If you don't have that, work on the UI with `pnpm dev` and let CI do the Rust checks and build the installer (the `fixpoint-windows-x64` artifact on each CI run).

## Test and check

```sh
pnpm typecheck && pnpm lint && pnpm test     # UI: strict TS, ESLint, Vitest (incl. the WCAG token-contrast test)
pnpm build && pnpm size:bundle               # production build + initial-JS budget (≤ 250 KB gzip)
cargo check --workspace && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace
```

`cargo test` also regenerates `apps/desktop/src/lib/bindings.ts`; commit it if it changes.

## Build and package

```sh
pnpm tauri build     # Windows: NSIS installer in target/release/bundle/nsis/
```

To measure startup, idle CPU and RAM of an installed build on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Exe "$env:LOCALAPPDATA\FixPoint\fixpoint.exe"
```

## Docs

[Architecture](docs/ARCHITECTURE.md) · [Capabilities](docs/CAPABILITIES.md) · [Privacy](docs/PRIVACY.md) · [Security](docs/SECURITY.md) · [Status](docs/STATUS.md) · [Size report](docs/SIZE_REPORT.md) · [Dependencies](docs/DEPENDENCIES.md)

## Licence

MIT (placeholder). See [LICENSE](LICENSE).
