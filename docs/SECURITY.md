# Security

## Model

- **Least privilege (H2):** the main app's manifest requests `asInvoker`; it never runs elevated. Privileged work goes through `fp-helper`, a separate short-lived binary that accepts only compiled-in action IDs with typed parameters.
- **No shell strings (H3):** processes are started only from a fixed allowlist with argument arrays. User or remote input is never interpolated into a command. Only three files may start a process at all: `fp-helper/src/win/exec.rs` (the helper's Windows tools), `fp-repair/src/launch.rs` (starts the helper) and `fp-platform/src/exec.rs` (read-only tools on Linux and macOS). `crates/fp-platform/tests/no_shell_strings.rs` scans every source file and fails if any other file starts a process or any file names a shell.
- **Drivers (H4):** official sources only, behind a trust gate (signature, hardware ID, OS build, architecture, hash, publisher). No aggregators, no guessed URLs.
- **Recovery first (H5)** and **no automatic destruction (H6):** a restore point or rollback before medium-risk repairs; nothing is killed, uninstalled, disabled or deleted without explicit consent.
- **WebView:** a strict CSP (`script-src 'self'`), only `core:default` Tauri permissions, no remote content.

## The elevated helper (M6)

`fp-helper` is a separate binary that depends only on `fp-model`, `fp-drivers` (since M7, for the driver checks) and `serde_json`. The app never runs elevated; when a repair needs administrator rights it asks for consent in its own sheet, then starts the helper through the Windows prompt (`ShellExecuteExW` with `runas`).

- **One action per launch.** Arguments: an action ID, the parameters as hex-encoded JSON, and the path of a progress file. Nothing else is accepted, and there is no shell.
- **Compiled-in allowlist.** `restart-service`, `enable-device`, `create-restore-point`, `cleanup`, `network-quick-fix`, `system-files`, `set-startup`, and since M7 `download-driver`, `install-driver`, `remove-driver`, and for Cleanup `uninstall-app`, `clean-junk`, `recycle-leftovers`. Any other ID is rejected. Parameters are parsed into a typed request with `deny_unknown_fields`, and the action ID must match the request's own tag.
- **Parameter checks, inside the helper as well as in the app:** services must be one of six (`WlanSvc`, `bthserv`, `icssvc`, `Audiosrv`, `AudioEndpointBuilder`, `FrameServer`), and a service whose start type is Disabled is refused, never changed. Device instance IDs and names have a fixed character set and length limit; a device is enabled only if its problem code is 22 (disabled in Windows), never 29 (firmware). Startup switches only touch the `StartupApproved` values under the Run keys and Startup folders, a Startup-folder value can't contain a path separator or `..`, and Windows Security's own entries (`SecurityHealth`, `WindowsDefender`) can be switched back on but never off (H6). Cleanup only selects Disk Cleanup categories from a fixed list of nine (temporary files, thumbnail, shader and delivery-optimisation caches, setup and error-report logs, old ChkDsk files); the Recycle Bin, Downloads, previous Windows installations and update cleanup are never selected (tested). The selection is written to FixPoint's own preset slot (`StateFlags0042`) and removed afterwards. `cleanmgr /sagerun` applies the preset to every fixed drive, and the confirm sheet says so.
- **Processes** are started from `System32` by full path with argument arrays (`pnputil`, `ipconfig`, `cleanmgr`, `sfc`); services go through the service manager API. DISM is used through `dismapi.dll`, not the command line.
- **Progress file trust.** The app creates an empty file named `fixpoint-helper-<pid>-<n>.jsonl` in the user's temp folder and passes its path. The helper accepts only an absolute path with that name pattern, that exists, is empty, and isn't a symbolic link or reparse point, and opens it with `FILE_FLAG_OPEN_REPARSE_POINT` so a swapped link can't redirect an elevated write. It writes JSON lines (`started`, `step`, `progress`, `line`, `health`, `done`, `rejected`) and exits. It keeps no state.
- **Declined prompt.** Error 1223 from the prompt ends the run as "Requires administrator" with nothing changed; the app stays read-only and marks the other admin repairs the same way until one succeeds.
- **Caveat.** The installer is per-user, so the helper sits in a folder the user can write to. Something already running as that user could replace it, but it would still need the user to accept the Windows prompt, which shows the publisher (unsigned builds say "Unknown publisher"). A per-machine install or a signed helper would close this; both are noted for release work.

## Cleanup & Unused Apps (post-v1, Windows)

- **Three new helper actions:** `uninstall-app`, `clean-junk` and `recycle-leftovers`. Each takes typed parameters (`deny_unknown_fields`, validated before anything runs) and never a command line: `uninstall-app` gets the registry key's name and view, and the helper reads the entry again itself.
- **Uninstallers (H3):** Windows Installer entries run only `System32\msiexec.exe /x {product code}`, with the code checked against a strict GUID pattern. Other `UninstallString`s are split into a program and an argument array by Windows' own quoting rules, without a shell; strings with shell operators (`&`, `|`, `>`, `^`…), environment variables, relative or network paths, `..`, or a program that isn't an `.exe` are refused. The program is canonicalised and must sit in Program Files or Windows Installer's package cache (`ProgramData\Package Cache`); per-user apps, which run without elevation, may also use their own install folder and AppData. A machine-wide app's uninstaller never runs elevated from a folder a standard user could change, and nothing under the Windows folder runs. The rule is one function (`fp_model::uninstall::uninstaller_allowed`), used by the app to say up front and by the helper to decide.
- **Elevation only when needed (H2):** a per-user app's uninstaller starts without the helper being elevated; machine-wide ones go through the elevated helper, after a restore point (H5; if it fails, the user is asked).
- **The vendor's window stays visible**, and FixPoint waits for it inside a job object (child processes included, which may break away if they ask to), with a 2-hour limit. One app at a time. "Removed" only when the entry is gone from the registry afterwards (H7).
- **Deleting (H6):** temporary files go through Windows Disk Cleanup (a preset in slot 43, separate from the Repair Centre's slot 42) and, for your own temp folder, an in-app delete that skips files in use and follows no links. Leftover folders and large files only ever go to the Recycle Bin, and only paths FixPoint listed itself in this session are accepted. Leftover folders must be inside Program Files, ProgramData or AppData, not a root, not shared (`Common Files`, `Microsoft`, `Windows`…), not a link, and not overlapping an app that's still installed; the helper checks again before recycling. Emptying the Recycle Bin is always a separate, confirmed step.
- **Residual risks:** an uninstaller is the vendor's program and does what it does once started; FixPoint can only choose which program starts and show its window. A user-writable install location is never trusted for an elevated run, so some machine-wide apps (installed outside Program Files) can only be removed through Windows Settings, which the app says.

## Driver updates (M7)

- **Sources (H4):** Windows Update only in v1 (through the Windows Update Agent, which also covers an organisation's own update server). No aggregators, no vendor websites, no URLs: Windows Update doesn't expose download addresses and FixPoint never constructs one. Device makers' catalogues would only come through a signed, publicly reviewed registry, which isn't in v1.
- **Lookups are opt-in.** Settings → Network → "Allow driver lookups" is off by default, and the backend refuses a search while it's off, whatever the UI sends.
- **Three more helper actions**, with the same parameter rules as the others: `download-driver` (a Windows Update ID in GUID form and a device instance ID), `install-driver` (a staging folder name `FixPoint-` + 16 lowercase hex digits, the instance ID, an INF file name of `[A-Za-z0-9_.-]` without `..`, and a 1–4 part numeric version) and `remove-driver` (only `oem` + 1–5 digits + `.inf`, the names Windows gives packages added after installation, so inbox drivers can't be removed). The helper builds every path itself; none comes from the app.
- **Trust gate:** source on the allowlist, a complete download by Windows Update, hardware ID, processor architecture, Windows build and product type, a newer version and date, every file a member of the signed catalog, and a valid catalog signature (whole-chain revocation) from Microsoft's driver publisher. Any failure rejects the package with the reason and deletes it. See [ARCHITECTURE.md](ARCHITECTURE.md#driver-updates-m7-66).
- **Staging folder:** created by the elevated helper under `%SystemRoot%\Temp` with a protected DACL granting only SYSTEM and Administrators, so an unelevated process can't swap a file between the check and the install. Before installing, the helper refuses the folder if it's a link or junction, isn't owned by Administrators or SYSTEM, or its DACL changed, and then repeats every package check on it. Folders older than 24 hours are deleted.
- **Install and rollback** are Medium-risk repairs: consent in the ConfirmSheet, a restore point first (H5), then `pnputil` from `System32` with an argument array (H3). Removing goes through the same path and only ever names the package FixPoint's own install added. FixPoint never restarts the PC.
## Read-only tools on Linux and macOS (M8)

`fp-platform/src/exec.rs` runs only these programs, each from fixed absolute paths, with an argument array, a cleared environment (`LC_ALL=C`, a fixed `PATH`), no stdin, a time limit (5 s; 3 s for `route`; 4 s for `ping`; 10 s for `smartctl`; 20 s for `nmcli … --rescan yes`, which waits for the scan; 30 s for `system_profiler`; 60 s for `fwupdmgr`, which may start its service) and a 4 MB output cap. Every call site passes query arguments only; none of these can change the system.

| Tool | Paths | Used for |
|---|---|---|
| `systemctl show --property=LoadState,ActiveState,UnitFileState <unit>` (with `--user` for audio) | `/usr/bin/systemctl`, `/bin/systemctl` | Linux service state; unit names are compiled in |
| `sysctl -n hw.model` / `kern.osversion` | `/usr/sbin/sysctl` | macOS model and build |
| `pmset -g batt`, `pmset -g` | `/usr/bin/pmset` | macOS battery, power source, Low Power Mode |
| `ioreg -r -c AppleSmartBattery` | `/usr/sbin/ioreg` | macOS battery capacity and cycles |
| `system_profiler -json -detailLevel mini <types>` | `/usr/sbin/system_profiler` | macOS devices, network services and drives' SMART status |
| `system_profiler -json SPAirPortDataType` | `/usr/sbin/system_profiler` | macOS Wi-Fi Radar: the current network and the nearby networks macOS last heard |
| `nmcli -t -f <fields> device`, `… radio`, `… device wifi list ifname <dev> --rescan yes\|no`, `nmcli -g CAPABILITIES.SPEED device show <dev>` | `/usr/bin/nmcli`, `/bin/nmcli` | Linux Wi-Fi Radar, optional (NetworkManager): Wi-Fi devices, whether the radio is on, nearby access points and the link rate. The device name comes from nmcli's own output. Never `connect`, `disconnect`, `radio wifi on\|off`, `connection …` or `--show-secrets` |
| `ping -n -c 1 -W 2 <IPv4>` (Linux), `ping -n -c 1 -t 2 <IPv4>` (macOS) | `/usr/bin/ping`, `/bin/ping`, `/sbin/ping` | Wi-Fi Radar → Traffic: one echo request to the default gateway, or to the internet host the person set (off by default). Always a numeric IPv4 address FixPoint resolved itself from a checked host (an IP address or a DNS name of letters, digits, hyphens and dots); never `-f`, `-s`, `-i` or a count above 1 |
| `route -n get default` | `/sbin/route` | macOS Wi-Fi Radar → Traffic: the default gateway. Never `add`, `delete`, `change` or `flush` |
| `fwupdmgr get-updates --json --no-unreported-check --no-metadata-check` | `/usr/bin/fwupdmgr`, `/bin/fwupdmgr` | Linux firmware updates the fwupd service already knows of, optional, only while driver lookups are allowed. The two flags stop it from asking questions. Never `refresh`, `update`, `install` or `downgrade` |
| `smartctl --json=c --info --health /dev/<disk>` | `/usr/sbin/smartctl`, `/usr/bin/smartctl`, `/sbin/smartctl` | Linux drive health, optional (smartmontools). Disk names come from `/sys/block` and must be letters and digits only. Never `--smart=on`, `--test` or `--set` |

`systemctl --user` keeps only `XDG_RUNTIME_DIR` and `DBUS_SESSION_BUS_ADDRESS` so it can reach the user's own service manager. `nmcli` keeps only `DBUS_SYSTEM_BUS_ADDRESS`, set in unusual setups only.

## Wi-Fi Radar (Windows)

- **Read-only WLAN API.** `fp-platform/src/windows/wlan.rs` loads `wlanapi.dll` from `System32` only (`LoadLibraryExW` with `LOAD_LIBRARY_SEARCH_SYSTEM32`) on first use, so FixPoint still starts where the DLL is missing. It calls `WlanScan`, `WlanGetNetworkBssList`, `WlanGetAvailableNetworkList` and `WlanQueryInterface` (radio state, current connection, RSSI, channel). It never connects, disconnects, reads or writes profiles, or reads keys. The notification callback only records "scan finished" for the adapter being waited on. Every buffer the API returns is freed, and information elements are read only inside the list's reported size.
- **Location access (Windows 11 24H2+).** When Windows answers "access denied", the page explains and offers **Open settings**: `Windows.System.Launcher.LaunchUriAsync` with the fixed URI `ms-settings:privacy-location`. Windows opens its own Settings app; FixPoint starts no process (H3) and never asks for administrator rights to get around the requirement.
- **Latency (Traffic tab).** `fp-platform/src/windows/ping.rs` asks the IP Helper API for the best route to 0.0.0.0 (`GetBestRoute`, read-only) and sends one 32-byte echo request at a time with `IcmpSendEcho` (no raw sockets, no administrator rights). Requests run only while the Traffic tab is open and visible, every 2 s, never two at once per target. The internet host is checked twice (UI and `fp_platform::check_host`) and resolved to IPv4; the backend accepts nothing else.
- **No traffic capture.** No packet capture, sniffing or monitor mode on any OS: the Traffic tab reads byte counters and sends echo requests only. Nothing changes the router or the adapter.

## Dependencies and licences (M8)

- **`cargo deny`** (`deny.toml`) runs in CI on every push for all six release targets: RustSec advisories (and yanked crates) fail the build; crates FixPoint depends on directly must be maintained; licences must be on a permissive allowlist (MIT, Apache-2.0, BSD, ISC, Zlib, Unicode, MPL-2.0 and similar); only crates.io is allowed as a source, and no wildcard versions.
- **npm:** `pnpm licenses` (via `pnpm licenses` → `scripts/third-party.mjs --check`) fails on a shipped package outside the same allowlist. `pnpm install --frozen-lockfile` everywhere.
- **Third-party notices:** [THIRD_PARTY_NOTICES.md](../THIRD_PARTY_NOTICES.md) lists every crate and npm package that ships, per OS, with their licence texts. CI regenerates it and fails if the committed copy is out of date.
- New dependencies are added only with one line of justification in [DEPENDENCIES.md](DEPENDENCIES.md).

## Releases and signing

`.github/workflows/release.yml` runs on a `v*` tag (or by hand). It builds the six installers with `bundle.yml`, then:

- **Windows:** Authenticode-signs `fixpoint.exe`, the helper and the installer (SHA-256, timestamped) when the `WINDOWS_CERTIFICATE` / `WINDOWS_CERTIFICATE_PASSWORD` secrets exist, and checks each signature is Valid. Without them the build is unsigned and SmartScreen warns. Signing also closes the helper caveat above: the Windows prompt then shows the publisher.
- **macOS:** Developer ID signing with the hardened runtime and notarisation when the `APPLE_*` secrets exist, checked with `codesign --verify` and `spctl`. Without them the app is ad-hoc signed and Gatekeeper asks before the first launch.
- **Every file:** `SHA256SUMS` and a Sigstore build-provenance attestation (`actions/attest-build-provenance`), so anyone can check that a download was built by this repository's workflow from a given commit: `gh attestation verify <file> --repo Jeremiahnzai/fixpoint`.
- The release is created as a **draft**; a maintainer publishes it by hand.

No signing certificate is configured for this repository yet, so v1 builds are unsigned (but checksummed and attested).

## Repair policy

`fp-repair::policy` admits a repair only if its plan ID parses, its target passes the same character checks, and services are on the allowlist. It needs a `Consent` for that exact plan. High-risk plans are guided only (H6). Medium-risk plans (system file repair) create a restore point first; if that fails, the user is asked whether to continue (H5). A result says "Fixed" only with a passing verification (H7, see [ARCHITECTURE.md](ARCHITECTURE.md#repairs-m6-63-64)).

## Reporting a vulnerability

Please open a private security advisory on the GitHub repository rather than a public issue.
