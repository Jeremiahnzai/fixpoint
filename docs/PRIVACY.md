# Privacy

- **No accounts, cloud, database or telemetry.** FixPoint never sends anything anywhere. (The only planned network use is optional driver lookups against official sources, off by default.)
- **What is stored on disk:** UI preferences only (theme, plain-language mode, sidebar state), as a small JSON value in the WebView's local storage under `fixpoint.settings.v1`. Clearing app data removes it.
- **Screen time (M3, opt-in, off by default):** records the foreground app's executable name and duration only. Never window titles, URLs, document names, keystrokes or screenshots. In memory by default. A bounded daily summary on disk is a separate choice and can be cleared.
- **Logs (later, opt-in):** bounded in size, deletable with one button, never uploaded.
- **Reports:** generated locally, with redaction of user/computer names, serials, hardware IDs, paths and network names on by default.
- **Measurement hook:** if the environment variable `FIXPOINT_STARTUP_LOG` is set, the app writes its startup time (one number) to that path. Nothing is written when it isn't set.
