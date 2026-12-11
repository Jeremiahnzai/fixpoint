# Platform capabilities

Target levels from spec §9, and what this build actually does. "Not started" means no code exists yet, on any platform.

| Capability | Windows (target) | Linux (target) | macOS (target) | This build (M1) |
|---|---|---|---|---|
| System info / CPU / RAM / disk | Full | Full | Full | OS and CPU architecture only. Live readings: not started (M2). |
| SMART / disk health | Partial | Partial (needs `smartctl`) | ReadOnly | Not started |
| Battery health / cycles | Full | Full | Full | Not started (M2) |
| Temperatures / fans | Partial | Partial (`hwmon`) | Unsupported in v1 | Not started |
| Device + driver status | Full | Partial | ReadOnly | Not started (M5) |
| Driver updates | Full (Windows Update) | Partial (fwupd) | Unsupported | Not started (M7) |
| Restore point / rollback | Full (if enabled) | Partial (Timeshift/snapper) | Unsupported (guided) | Not started (M6) |
| Foreground app time | Full | X11 Full / Wayland Unsupported | Full | Not started (M3) |
| Fn keys / keyboard backlight | Guided only | Partial (`/sys/class/leds`) | Guided only | Not started (M5) |

Windows is the reference platform. Linux and macOS haven't been built or run yet, so nothing is claimed for them.
