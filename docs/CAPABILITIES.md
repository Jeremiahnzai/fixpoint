# Platform capabilities

Target levels from spec §9, and what this build actually does. "Not started" means no code exists yet, on any platform.

| Capability | Windows (target) | Linux (target) | macOS (target) | This build (M6) |
|---|---|---|---|---|
| System info / CPU / RAM / disk | Full | Full | Full | Windows: Full (live CPU, memory, system drive, network; model, OS, CPU, adapters). Linux: implemented, tested in CI only. macOS: not started. |
| SMART / disk health | Partial | Partial (needs `smartctl`) | ReadOnly | Not started |
| Battery health / cycles | Full | Full | Full | Windows: Full (charge, power source, design vs full capacity, cycle count via WMI `root\WMI`). Linux: implemented (`power_supply`), CI only. macOS: not started. |
| Temperatures / fans | Partial | Partial (`hwmon`) | Unsupported in v1 | Not started |
| Device + driver status | Full | Partial | ReadOnly | Windows: Full, read-only (SetupAPI: every present device incl. disabled, problem code, driver version / date / provider; service state; camera and microphone privacy switches; dependency graphs for 8 features). Linux: partial, CI only (sysfs devices and bound driver module; no service or privacy checks). macOS: not started. |
| Driver updates | Full (Windows Update) | Partial (fwupd) | Unsupported | Not started (M7) |
| Restore point / rollback | Full (if enabled) | Partial (Timeshift/snapper) | Unsupported (guided) | Windows: implemented (`SRSetRestorePointW` before medium-risk repairs; when System Restore is off or missing, the app says so and asks before continuing; switching a startup entry off has a one-click verified undo). Linux and macOS: not started. |
| Repairs (elevated helper, verified outcome) | Full | Partial | Guided | Windows: six repairs (start or restart one of six feature services, turn a disabled device back on, refresh network settings, Disk Cleanup with a fixed preset, switch a startup entry off, DISM + SFC), each with a before and after check; five guides for what FixPoint won't do itself. Linux and macOS: the Repair Centre lists the repairs as unavailable with the reason ("Repairs run on Windows only in this version"); guides still show. |
| Running processes + End task | Full | Full | Full | Windows: Full (type, CPU share, working set, start time, publisher and description from version info, icons; End task only for eligible user apps, via the OS, never elevated). Linux: implemented, CI only (publisher shown as not available). macOS: not started. |
| Foreground app time | Full | X11 Full / Wayland Unsupported | Full | Opt-in, off by default; exe name + seconds only. Windows: Full (`GetForegroundWindow` → process → exe name). Linux: X11 via `_NET_ACTIVE_WINDOW` → `_NET_WM_PID`, CI only; on Wayland the app says it's unsupported and why. macOS: not started. |
| Scan inputs: free space, startup apps, power mode, pending restart, disk activity | Full | Partial | Partial | Windows: Full (fixed volumes; Run keys and Startup folders with their on/off state, Store-app startup tasks not included; power plan and Power mode overlay plus Battery saver; Windows Update and servicing restart flags plus pending file renames; `PhysicalDisk % Idle Time`). Linux: implemented, CI only (XDG autostart for the user, `platform_profile`, `/run/reboot-required` on Debian-based systems, `/proc/diskstats`). macOS: not started. |
| Report export (HTML / Markdown / text, redacted) | Full | Full | Full | Windows: Full (native Save dialog). Linux: the report renders, but export says it isn't available yet (no save dialog wired). macOS: not started. |
| Fn keys / keyboard backlight | Guided only | Partial (`/sys/class/leds`) | Guided only | Guided only on every platform: the keyboard and its driver are checked, then a 30-second manual check. Linux `/sys/class/leds` not read yet. |

Windows is the reference platform. Linux code is compiled and unit-tested on an Ubuntu CI runner but hasn't been run on a Linux desktop; macOS hasn't been started, so nothing is claimed for it.
