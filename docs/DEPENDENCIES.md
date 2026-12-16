# Dependencies

Every dependency gets one line: what it costs, its licence, and why it's here (spec §0).
Sizes for UI packages are approximate gzip contributions to the shipped JS; the measured totals live in [SIZE_REPORT.md](SIZE_REPORT.md).

## Shipped in the app — JavaScript

| Package | Size (gzip, approx.) | Licence | Why |
|---|---|---|---|
| react, react-dom 19 | ≈ 60 KB | MIT | UI runtime (spec §3). |
| @tauri-apps/api 2 | ≈ 2 KB | MIT / Apache-2.0 | `invoke` and `Channel` for IPC with the Rust core. |
| zustand 5 | ≈ 1 KB | MIT | UI state (spec §3). No react-query, no redux. |
| @radix-ui/react-tooltip | ≈ 12 KB | MIT | Accessible tooltips, including reasons on disabled buttons. Initial chunk. |
| @radix-ui/react-dialog | ≈ 10 KB | MIT | `ConfirmSheet`: focus trap, Esc, aria. Loaded only by pages that use it. |
| @radix-ui/react-tabs | ≈ 3 KB | MIT | Apps page tabs (Running / Screen time). |
| @tanstack/react-virtual 3.14 | ≈ 5 KB | MIT | Virtualised Running-apps table (§8: only visible rows are in the DOM). |
| @radix-ui/react-switch | ≈ 2 KB | MIT | Settings and redaction toggles. |
| @radix-ui/react-progress | ≈ 1 KB | MIT | `ProgressRow` with correct progressbar semantics. |
| lucide-react | ≈ 0.3 KB per icon | ISC | Icons, named imports only so only used icons ship. |
| three 0.187 | ≈ 150 KB | MIT | The Wi-Fi Radar's 3D view (spec §3). Only in the lazy 3D chunk (192 KB gzip with R3F, budget 220 KB), loaded when the 3D radar shows. Named imports; R3F is told about `Group`, `Mesh` and `Sprite` only, so the rest of three.js is tree-shaken. |
| @react-three/fiber 9.8 | ≈ 40 KB | MIT | React renderer for three.js (spec §3). Used through `createRoot` rather than `Canvas`, which would register (and ship) all of three.js. Brings its-fine, suspend-react, react-use-measure, scheduler, use-sync-external-store, buffer, base64-js, @babel/runtime (MIT) and ieee754 (BSD-3-Clause). No drei, no postprocessing. |

## Shipped in the app — Rust

| Crate | Licence | Why |
|---|---|---|
| tauri 2 | MIT / Apache-2.0 | Desktop shell using the system WebView (spec §3). |
| tauri-specta 2.0.0-rc.30 | MIT | Generates TypeScript bindings for commands and types from Rust. Pinned exactly because it is a release candidate. |
| specta 2.0.0-rc.29, specta-typescript 0.0.16 | MIT | Type reflection behind tauri-specta. Pinned exactly (release candidates). |
| serde, serde_json | MIT / Apache-2.0 | Serialisation of the model across IPC, the helper's JSON-lines protocol and `--snapshot`. |
| sysinfo 0.40 (features `system`, `disk`, `network` only) | MIT | Cross-platform CPU, memory, disk and network readings (spec §3). Default features off, so no process, GPU, sensor or rayon code ships. |
| wmi 0.18 (Windows only, `default-features = false`) | MIT / Apache-2.0 | Model, OS edition, battery capacity and physical network adapters (spec §3). No chrono. Reuses the `windows` 0.62 crate Tauri already pulls in. |
| windows 0.62 (Windows only; `Win32_NetworkManagement_IpHelper`, `_Ndis`, `Win32_Foundation`) | MIT / Apache-2.0 | `GetIfEntry2` per hardware adapter for network throughput, and `GetIfTable2` for Wi-Fi link state (M5): correct struct layouts instead of hand-written FFI. Already in the tree via sysinfo and Tauri, same features sysinfo enables, so no new download. |
| png 0.18 (Windows only) | MIT / Apache-2.0 | Encodes 32 px app icons for the Running table (M3). Already compiled into the app through Tauri's menu crate, so no size added. |
| x11rb 0.13 (Linux only, `default-features = false`) | MIT / Apache-2.0 | Pure-Rust X11 client for opt-in screen time: reads only the active window id and its process id (never titles, H9). Wayland is reported as unsupported. |
| libc 0.2 (Linux only) | MIT / Apache-2.0 | `localtime_r` for the local date of daily screen-time summaries. Already in the tree via sysinfo. |
| toml 1 (`default-features = false`; `std`, `parse`, `serde`) | MIT / Apache-2.0 | Reads the scoring weights and thresholds in `fp-engine/engine.toml`, embedded at compile time (§6.2). Parse only, no writer. |
| rfd 0.18 (`default-features = false`; Linux: `gtk3`) | MIT | The native Save dialog for report export: the Windows common dialog, AppKit on macOS, GTK 3 on Linux (the same gtk-sys 0.19 Tauri links, so no portal or D-Bus stack). 0.18 because 0.15 used gtk-sys 0.18, which can't link next to Tauri's. |
| libc 0.2 (macOS) | MIT / Apache-2.0 | `localtime_r` for the local date on macOS too. Already in the tree. |
| objc2-app-kit 0.3, objc2-foundation 0.3 (macOS only; `NSWorkspace`, `NSRunningApplication`, `NSString`, `NSURL`) | MIT | `NSWorkspace.frontmostApplication` → executable name for opt-in screen time on macOS (H9: no titles). Already compiled into the macOS app by Tauri. |
| serde_json (macOS, in fp-platform) | MIT / Apache-2.0 | Parses `system_profiler -json`. Already in the app. |
| serde_json (Linux, in fp-platform) | MIT / Apache-2.0 | Parses `smartctl --json` for drive health (post-v1 §9 work). Already in the app. |

Windows APIs used directly through small `extern` declarations instead of extra crates: `GetSystemPowerStatus` (kernel32, live battery and Battery saver), the PDH counters `\Processor Information(_Total)\% Processor Utility` (the CPU figure Task Manager shows) and `\PhysicalDisk(*)\% Idle Time` (disk activity during scans), `RegOpenKeyExW` / `RegGetValueW` / `RegEnumValueW` (advapi32, read-only: startup entries and pending-restart flags), `PowerGetActiveScheme` / `PowerGetEffectiveOverlayScheme` (powrprof, the power plan and Power mode; the overlay call is loaded at run time because older builds lack it), `SetupDiGetClassDevsW` / `SetupDiEnumDeviceInfo` / `SetupDiGetDevicePropertyW` (setupapi, the device list, M5), and `OpenSCManagerW` / `OpenServiceW` / `QueryServiceStatus` / `QueryServiceConfigW` (advapi32, service state with connect and query rights only, M5). No new crates in M5.

No new crates in M6. `fp-repair` uses only the workspace crates (`fp-model`, `fp-platform`, `fp-engine`) and `serde_json`. `fp-helper` uses only `fp-model` and `serde_json`, so the elevated binary stays small (322 KB) and has no Tauri, WebView or network code in it. Windows APIs called directly: `ShellExecuteExW` with `runas`, `WaitForSingleObject` and `GetExitCodeProcess` (the app starting the helper); in the helper, `OpenSCManagerW` / `OpenServiceW` / `StartServiceW` / `ControlService` / `QueryServiceStatus` (one allowlisted service), `RegCreateKeyExW` / `RegSetValueExW` / `RegDeleteValueW` (the `StartupApproved` switch and Disk Cleanup's preset slot only), `SRSetRestorePointW` (`srclient.dll`, loaded at run time) with `CoInitializeEx` / `CoInitializeSecurity`, and the DISM API (`dismapi.dll`, loaded from `System32` at run time: `DismInitialize`, `DismOpenSession`, `DismCheckImageHealth`, `DismRestoreImageHealth`). In the app, `GetNetworkConnectivityHint` (`iphlpapi.dll`, loaded at run time) for the network repair's before and after check.

No new crates in M7. `fp-drivers` uses `fp-model` and, on Windows, the `windows` 0.62 crate already in the tree, with more of its API features: `Win32_System_UpdateAgent` (Windows Update Agent: search, download with progress callbacks, `CopyFromCache`), `Win32_System_Com` / `_Ole` / `_Variant`, `Win32_Security_WinTrust` (`WinVerifyTrust`, catalog signer), `Win32_Security_Cryptography` / `_Catalog` / `_Sip` (`CryptCATAdminAcquireContext2`, `CryptCATAdminCalcHashFromFileHandle2`, `CertGetNameStringW`), `Win32_Security_Authorization` (staging-folder DACL from SDDL and back), `Win32_Storage_FileSystem` (`CreateDirectoryW`), `Win32_System_SystemInformation` (`GetNativeSystemInfo`) and `Win32_Devices_DeviceAndDriverInstallation` / `Win32_Devices_Properties` (`CM_Locate_DevNodeW`, `CM_Get_DevNode_PropertyW`). `windows-core` 0.62 is named directly because the `#[implement]` macro for the download callbacks expands to its paths; it's the same crate `windows` already depends on. The helper now links `fp-drivers` for the checks, still with no Tauri, WebView or HTTP code. `pnputil` (System32) adds, installs and removes driver packages.

Cleanup & Unused Apps adds no crates. `fp-platform` turns on two more features of the `windows` 0.62 crate it already uses: `ApplicationModel` and `Management_Deployment` (WinRT `PackageManager`, to list and remove the current user's Store apps). Other Windows APIs are declared directly: `RegEnumKeyExW` / `RegGetValueW` (Uninstall keys, UserAssist), `SHGetKnownFolderPath`, `SHFileOperationW` (Recycle Bin), `SHQueryRecycleBinW` / `SHEmptyRecycleBinW`, `SHOpenFolderAndSelectItems`, `GetDiskFreeSpaceExW`; in the helper, job objects (`CreateJobObjectW`, `AssignProcessToJobObject`, `SetInformationJobObject`, `QueryInformationJobObject`) and `CreateToolhelp32Snapshot` / `ResumeThread` to wait for an uninstaller and its children, and `cleanmgr.exe` (System32) for temporary files.

Wi-Fi Radar step A adds no crates and no npm packages. `fp-platform` turns on two more features of the `windows` 0.62 crate: `Foundation` and `System` (WinRT `Launcher.LaunchUriAsync`, to open the fixed `ms-settings:privacy-location` page). The WLAN API is declared by hand in `windows/wlan.rs` and loaded from `System32` on first use. Linux reads NetworkManager through `nmcli` on the exec allowlist rather than a D-Bus crate (the CI Linux job has no libdbus, and the project policy is no D-Bus linking); macOS reads `system_profiler SPAirPortDataType` rather than CoreWLAN bindings. The 3D radar (step C) will add `three` and `@react-three/fiber` in a lazily loaded chunk; their size goes in SIZE_REPORT.md then.

M8 adds no crates to the Windows or Linux app. On Linux `systemctl`, and on macOS `sysctl`, `pmset`, `ioreg` and `system_profiler`, are run through the fixed allowlist in `fp-platform/src/exec.rs` (see SECURITY.md) rather than linking D-Bus, IOKit or plist crates.

## Build and test only (not shipped)

| Package | Licence | Why |
|---|---|---|
| tauri-build 2 (Rust) | MIT / Apache-2.0 | Build script: Windows resources, capabilities, context. |
| @tauri-apps/cli 2 | MIT / Apache-2.0 | `tauri build`, `tauri icon`. |
| vite 8, @vitejs/plugin-react | MIT | Bundler and dev server. |
| tailwindcss 4, @tailwindcss/vite | MIT | Styling with CSS-variable tokens (spec §3, §7). |
| typescript 6.0 | Apache-2.0 | Strict type checking. 6.0, not 7, because typescript-eslint supports < 6.1. |
| eslint 10, @eslint/js, typescript-eslint, eslint-plugin-react-hooks, globals | MIT | Linting. |
| vitest 5, @testing-library/react, @testing-library/dom, @testing-library/user-event | MIT | Unit and component tests (spec §3). |
| happy-dom 21 | MIT | DOM for Vitest. Chosen over jsdom 31, which needs Node ≥ 22.22. |
| @types/react, @types/react-dom, @types/node, @types/three | MIT | Type definitions. |
| @playwright/test 1.65 | Apache-2.0 | Smoke test and keyboard walk-through in Chromium against the mocked backend (§11). The browser is downloaded in CI only. |
| @axe-core/playwright 4.14 (pulls in axe-core) | MPL-2.0 | WCAG 2.2 AA audit of every page in both themes (M8). |
| cargo-deny (CI action) | MIT / Apache-2.0 | Advisories, licences, bans and sources for every Rust crate (`deny.toml`). |

Not used, on purpose: no component megalibrary, no chart library (charts are hand-made SVG), no bundled fonts, no colour library (the contrast test does its own OKLCH maths in `src/lib/color.ts`).
