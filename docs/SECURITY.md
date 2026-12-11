# Security

## Model

- **Least privilege (H2):** the main app's manifest requests `asInvoker`; it never runs elevated. Privileged work goes through `fp-helper`, a separate short-lived binary that accepts only compiled-in action IDs with typed parameters.
- **No shell strings (H3):** processes are started only from a fixed allowlist with argument arrays. User or remote input is never interpolated into a command.
- **Drivers (H4):** official sources only, behind a trust gate (signature, hardware ID, OS build, architecture, hash, publisher). No aggregators, no guessed URLs.
- **Recovery first (H5)** and **no automatic destruction (H6):** a restore point or rollback before medium-risk repairs; nothing is killed, uninstalled, disabled or deleted without explicit consent.
- **WebView:** a strict CSP (`script-src 'self'`), only `core:default` Tauri permissions, no remote content.

## Status in M1

`fp-helper` exists with an empty allowlist and rejects every request. There are no repairs and no network access.

## Reporting a vulnerability

Please open a private security advisory on the GitHub repository rather than a public issue.
