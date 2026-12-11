# Platform capabilities

Target levels from spec §9, and what this build actually does. "Not started" means no code exists yet, on any platform.

| Capability | Windows (target) | Linux (target) | macOS (target) | This build (M2) |
|---|---|---|---|---|
| System info / CPU / RAM / disk | Full | Full | Full | Windows: Full (live CPU, memory, system drive, network; model, OS, CPU, adapters). Linux: implemented, tested in CI only. macOS: not started. |
| SMART / disk health | Partial | Partial (needs `smartctl`) | ReadOnly | Not started |
| Battery health / cycles | Full | Full | Full | Windows: Full (charge, power source, design vs full capacity, cycle count via WMI `root\WMI`). Linux: implemented (`power_supply`), CI only. macOS: not started. |
| Temperatures / fans | Partial | Partial (`hwmon`) | Unsupported in v1 | Not started |
| Device + driver status | Full | Partial | ReadOnly | Not started (M5) |
| Driver updates | Full (Windows Update) | Partial (fwupd) | Unsupported | Not started (M7) |
| Restore point / rollback | Full (if enabled) | Partial (Timeshift/snapper) | Unsupported (guided) | Not started (M6) |
| Foreground app time | Full | X11 Full / Wayland Unsupported | Full | Not started (M3) |
| Fn keys / keyboard backlight | Guided only | Partial (`/sys/class/leds`) | Guided only | Not started (M5) |

Windows is the reference platform. Linux code is compiled and unit-tested on an Ubuntu CI runner but hasn't been run on a Linux desktop; macOS hasn't been started, so nothing is claimed for it.
