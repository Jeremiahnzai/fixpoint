# FixPoint

An open-source desktop app that shows how healthy your PC is and why it's slow, which devices and drivers are broken, and which fixes are safe. Everything runs locally: no accounts, no cloud, no telemetry. It only repairs what it can undo, only after you agree, and then checks whether the repair worked.

> **Status:** v1 feature-complete (milestones M1–M8). Windows is the reference platform. Linux and macOS builds are produced and tested in CI, but haven't been run on a real Linux or macOS desktop yet. What works where: [docs/CAPABILITIES.md](docs/CAPABILITIES.md) and [docs/STATUS.md](docs/STATUS.md).

## What it does

- **Overview:** live CPU, memory, disk, network and battery, with a health summary.
- **Diagnostics:** Quick (10 s) and Full (30 s) scans that explain each finding with its evidence, confidence and impact. Nothing is labelled malware because it uses resources.
- **Apps & Screen Time:** running apps with End task for your own apps (never system processes); opt-in screen time that records only executable names and durations.
- **Drivers & Devices:** every device and its driver, plus feature checks (Wi-Fi, Bluetooth, sound, camera…) that report the lowest broken link. On Windows, opt-in driver updates from Windows Update behind an eight-check trust gate.
- **Repair Centre (Windows):** six repairs, each with consent, a restore point where needed, and a before/after check. "Fixed" only appears when the check passes.
- **Reports:** HTML, Markdown or text, with personal details redacted by default.

## Install

Download the installer for your system from the [Releases](https://github.com/Jeremiahnzai/fixpoint/releases) page (or from the `fixpoint-<os>-<arch>` artifact of a CI run):

| OS | File | Notes |
|---|---|---|
| Windows 10/11 (x64, arm64) | `FixPoint_<version>_<arch>-setup.exe` | Installs for the current user. Repairs ask for administrator rights only when they need them. |
| Debian, Ubuntu (x64, arm64) | `FixPoint_<version>_<arch>.deb` | `sudo apt install ./FixPoint_*.deb` (pulls in WebKitGTK 4.1). |
| Fedora, openSUSE (x64, arm64) | `FixPoint-<version>-1.<arch>.rpm` | `sudo dnf install ./FixPoint-*.rpm`. |
| macOS 11+ (Apple silicon, Intel) | `FixPoint_<version>_<arch>.dmg` | Read-only on macOS in v1. |

Check a download against `SHA256SUMS`, or verify where it was built: `gh attestation verify <file> --repo Jeremiahnzai/fixpoint`. Builds are only Authenticode- or Apple-signed when signing certificates are configured (see [SECURITY.md](docs/SECURITY.md#releases-and-signing)); until then Windows SmartScreen and macOS Gatekeeper will ask before the first launch.

## Set up a development machine

- **UI only:** Node ≥ 22.12 and pnpm (the version in `package.json`, e.g. via `corepack enable`).
- **Full app:** also Rust stable and the [Tauri prerequisites](https://tauri.app/start/prerequisites/):
  - Windows: Microsoft C++ Build Tools and WebView2 (preinstalled on Windows 11).
  - Linux: `libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libxdo-dev libssl-dev patchelf` (Debian/Ubuntu names).
  - macOS: Xcode Command Line Tools.

```sh
pnpm install
```

## Develop

```sh
pnpm dev          # UI only, in your browser at http://localhost:1420 ("Browser preview": no system access)
pnpm tauri dev    # the full desktop app (needs Rust)
```

The dev build has a component gallery at `#/dev/ui` with mock data; it isn't in production builds.

**Low-disk setup:** the Rust toolchain and a Tauri build need about 10 GB. Without that, work on the UI with `pnpm dev` and let CI do the Rust checks and build the installers (each CI run uploads them as artifacts).

## Test

```sh
# UI
pnpm typecheck && pnpm lint && pnpm test        # strict TypeScript, ESLint, Vitest (components in loading / empty / error / partial / success states; timing tests run last, alone)
pnpm build && pnpm size:bundle                  # production build + initial-JS budget (≤ 250 KB gzip)
pnpm --filter @fixpoint/desktop test:e2e    # smoke test + axe (WCAG 2.2 AA) + keyboard walk-through, mocked backend
# On Windows this uses the installed Microsoft Edge. Elsewhere, run once:
#   pnpm --filter @fixpoint/desktop exec playwright install chromium

# Rust
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace                          # also regenerates apps/desktop/src/lib/bindings.ts; commit it if it changes

# Audits
cargo deny check                                # advisories, licences, bans, sources (deny.toml)
pnpm licenses                                   # npm licence allowlist + regenerates THIRD_PARTY_NOTICES.md
```

**Never run destructive tests on your own PC.** Tests that disable devices, start services or run repairs are behind `--features vm-tests` and refuse to run unless `FIXPOINT_VM=1`; CI runs them on a throwaway Windows runner:

```sh
FIXPOINT_VM=1 cargo test -p fp-repair --features vm-tests --test vm_repairs -- --test-threads=1   # VM only
```

What CI runs on every push (`.github/workflows/ci.yml`): the frontend checks and Playwright; Rust clippy and tests on Windows, Linux and macOS; the VM-only tests on Windows; `cargo deny` and the licence check; and the six installers with their size budgets.

## Build and package

```sh
pnpm tauri build                                                      # installer for this machine
pnpm tauri build --target aarch64-pc-windows-msvc --bundles nsis      # e.g. Windows on Arm, from x64
```

On Windows the installer must carry the elevated helper; build it first and pass the extra config:

```powershell
cargo build --release -p fp-helper
New-Item -ItemType Directory -Force apps/desktop/src-tauri/binaries
Copy-Item target/release/fp-helper.exe apps/desktop/src-tauri/binaries/fp-helper-x86_64-pc-windows-msvc.exe
pnpm tauri build --config src-tauri/tauri.bundle.conf.json
```

Output: `target/<triple>/release/bundle/` (`nsis/`, `deb/`, `rpm/`, `dmg/`). `node scripts/size-report.mjs <label> <bundle-dir> 15` measures it. Releases: push a `v*` tag and publish the draft that `.github/workflows/release.yml` creates.

To measure startup, idle CPU and RAM of an installed build on Windows:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/measure.ps1 -Exe "$env:LOCALAPPDATA\FixPoint\fixpoint.exe"
```

## Docs

[Architecture](docs/ARCHITECTURE.md) · [Capabilities](docs/CAPABILITIES.md) · [Privacy](docs/PRIVACY.md) · [Security](docs/SECURITY.md) · [Status](docs/STATUS.md) · [Size report](docs/SIZE_REPORT.md) · [Dependencies](docs/DEPENDENCIES.md) · [Third-party notices](THIRD_PARTY_NOTICES.md) · [Contributing](CONTRIBUTING.md)

## Licence

MIT (placeholder; the project owner may choose another before the first public release). See [LICENSE](LICENSE). Third-party components keep their own licences: [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).
