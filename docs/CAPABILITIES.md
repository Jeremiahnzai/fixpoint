# Platform capabilities

Target levels from spec §9, and what v1 (M8) actually does on each OS. Windows is the reference platform and has been run on a real PC. The Linux and macOS adapters are compiled and tested on GitHub's Ubuntu and macOS runners, and their installers are built and measured there, but **neither has been run on a real Linux or macOS desktop yet**. Where an adapter can't read something, the app shows "—" and the reason, never a made-up value (H8).

| Capability | Windows (target) | Linux (target) | macOS (target) | v1 (M8) |
|---|---|---|---|---|
| System info / CPU / RAM / disk | Full | Full | Full | **Windows:** Full (live CPU, memory, system drive, network; model, OS, CPU, adapters). **Linux:** Full (sysinfo, DMI, sysfs adapters). **macOS:** Full: `sysctl hw.model`, OS and build, CPU and memory from sysinfo, network services from `system_profiler SPNetworkDataType` (no link speed). |
| SMART / disk health | Partial | Partial (needs `smartctl`) | ReadOnly | **Not implemented on any OS.** Disk activity and free space are read; drive health isn't. Listed as a known gap in STATUS.md. |
| Battery health / cycles | Full | Full | Full | **Windows:** Full (WMI `root\WMI`). **Linux:** Full (`/sys/class/power_supply`). **macOS:** Full: charge, power source and time left from `pmset -g batt` (cached 30 s so the live view doesn't start a process every second), design vs full capacity and cycles from `ioreg -r -c AppleSmartBattery`. |
| Temperatures / fans | Partial | Partial (`hwmon`) | Unsupported in v1 | **Not implemented on any OS.** |
| Device + driver status | Full | Partial (udev + modules) | ReadOnly | **Windows:** Full, read-only (SetupAPI; service state; camera and microphone privacy switches; graphs for 8 features). **Linux:** Partial: sysfs devices and their driver module; systemd service state (NetworkManager / iwd / wpa_supplicant, BlueZ, PipeWire / WirePlumber / PulseAudio); Wi-Fi and Bluetooth switches from rfkill; keyboard backlight level from `/sys/class/leds`; no privacy switches (Linux has none). **macOS:** ReadOnly: Wi-Fi, Bluetooth, audio, cameras, keyboard and trackpad from one `system_profiler -json` run, with the Wi-Fi and Bluetooth switches; services and privacy answers can't be read and say so. |
| Driver updates | Full (Windows Update) | Partial (fwupd) | Unsupported | **Windows:** Full (opt-in Windows Update search, 8-check trust gate, install with a restore point, verified, undo). **Linux:** unavailable, with the reason: fwupd isn't wired in v1, and the app points to the distribution's updates and fwupd. **macOS:** Unsupported (Apple ships drivers with macOS). |
| Restore point / rollback | Full (if enabled) | Partial (Timeshift/snapper) | Unsupported (guided) | **Windows:** Full. **Linux:** not implemented (no repairs run on Linux in v1, so nothing needs a snapshot). **macOS:** Unsupported (guided). |
| Repairs (elevated helper, verified outcome) | Full | Partial | Guided | **Windows:** six repairs, each verified, plus five guides. **Linux and macOS:** the Repair Centre lists the repairs as unavailable with the reason ("Repairs run on Windows only in this version"); the guides still show. |
| Running processes + End task | Full | Full | Full | **Windows:** Full. **Linux:** Full (End task for your own apps; desktop-session parts protected). **macOS:** listed read-only; End task is refused with "FixPoint is read-only on macOS in this version; use Activity Monitor to quit apps". |
| Foreground app time | Full | X11 Full / Wayland Unsupported | Full | Opt-in, off by default; exe name + seconds only. **Windows:** Full. **Linux:** X11 via `_NET_ACTIVE_WINDOW` → `_NET_WM_PID`; on Wayland it says it's unsupported and why. **macOS:** Full via `NSWorkspace.frontmostApplication` → executable file name (no window titles). |
| Scan inputs: free space, startup apps, power mode, pending restart, disk activity | Full | Partial | Partial | **Windows:** Full. **Linux:** Partial (XDG autostart, ACPI `platform_profile`, `/run/reboot-required` on Debian-based systems, `/proc/diskstats`). **macOS:** Partial: free space and uptime; launch agents in `~/Library/LaunchAgents` and `/Library/LaunchAgents` (Login Items not counted, and the report says so); Low Power Mode and power source from `pmset`; disk activity and a restart-needed flag aren't available and say why. |
| Report export (HTML / Markdown / text, redacted) | Full | Full | Full | **All three:** the native Save dialog (Windows common dialog, GTK on Linux, AppKit on macOS) via `rfd`; nothing is written without it. |
| Fn keys / keyboard backlight | Guided only | Partial (`/sys/class/leds`) | Guided only | **Windows and macOS:** guided (the keyboard and its driver are checked, then a 30-second manual check). **Linux:** Partial: the backlight level is read when the laptop exposes a `kbd_backlight` LED ("level 2 of 3"; off is a hint, not a failure). |

## Installers

| OS | Architectures | Packages | Signed |
|---|---|---|---|
| Windows 10/11 | x64, arm64 | NSIS installer (per-user), with the elevated helper | Authenticode when the release workflow has a certificate (`WINDOWS_CERTIFICATE`); otherwise unsigned and SmartScreen warns |
| Linux | x64, arm64 | `.deb`, `.rpm` (system WebKitGTK 4.1). No AppImage: it bundles WebKitGTK and measured 77 MB, five times the 15 MB budget | Not signed; every release file has a SHA-256 checksum and a Sigstore build-provenance attestation |
| macOS 11+ | Apple silicon, Intel | `.dmg` with `FixPoint.app` | Developer ID + notarisation when the Apple secrets are set; otherwise ad-hoc signed and Gatekeeper asks |

See [SIZE_REPORT.md](SIZE_REPORT.md) for the measured sizes and [SECURITY.md](SECURITY.md#releases-and-signing) for how to verify a download.
