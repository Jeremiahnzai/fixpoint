# Privacy

- **No accounts, cloud, database or telemetry.** FixPoint never sends anything of its own anywhere.
- **Driver lookups (M7, opt-in, off by default):** with Settings → Network → "Allow driver lookups" on, Drivers → Driver updates asks Windows Update, through Windows' own update service, which driver updates it has for this PC. Windows Update receives what it receives whenever Windows checks for updates (the device IDs it reports for driver matching); FixPoint adds nothing. The results stay in memory for the session. Downloads go through the same service into a temporary folder that is deleted after the install or within a day.
- **What is stored on disk:** UI preferences only (theme, plain-language mode, sidebar state, and the screen-time, log and driver-lookup switches), as a small JSON value in the WebView's local storage under `fixpoint.settings.v1`. Clearing app data removes it.
- **Screen time (M3, opt-in, off by default):** records the foreground app's executable name and duration only. Never window titles, URLs, document names, keystrokes or screenshots. In memory by default. A bounded daily summary on disk is a separate choice and can be cleared.
- **Repair logs (M6, opt-in, off by default):** bounded in size, deletable with one button, never uploaded.
- **Reports:** generated locally, with redaction of user/computer names, serials, hardware IDs, paths and network names on by default.
- **Linux and macOS (M8):** the same rules. The tools FixPoint reads from (`systemctl`, `system_profiler`, `pmset`, `ioreg`, `sysctl`) run locally and their output stays in memory. On macOS, screen time reads only the front app's executable name from `NSWorkspace`; FixPoint asks for no macOS privacy permissions (no Screen Recording, Accessibility or Full Disk Access).
- **Measurement hook:** if the environment variable `FIXPOINT_STARTUP_LOG` is set, the app writes its startup time (one number) to that path. Nothing is written when it isn't set.
