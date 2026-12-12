# Security

## Model

- **Least privilege (H2):** the main app's manifest requests `asInvoker`; it never runs elevated. Privileged work goes through `fp-helper`, a separate short-lived binary that accepts only compiled-in action IDs with typed parameters.
- **No shell strings (H3):** processes are started only from a fixed allowlist with argument arrays. User or remote input is never interpolated into a command.
- **Drivers (H4):** official sources only, behind a trust gate (signature, hardware ID, OS build, architecture, hash, publisher). No aggregators, no guessed URLs.
- **Recovery first (H5)** and **no automatic destruction (H6):** a restore point or rollback before medium-risk repairs; nothing is killed, uninstalled, disabled or deleted without explicit consent.
- **WebView:** a strict CSP (`script-src 'self'`), only `core:default` Tauri permissions, no remote content.

## The elevated helper (M6)

`fp-helper` is a separate binary of a few hundred lines that depends only on `fp-model` and `serde_json`. The app never runs elevated; when a repair needs administrator rights it asks for consent in its own sheet, then starts the helper through the Windows prompt (`ShellExecuteExW` with `runas`).

- **One action per launch.** Arguments: an action ID, the parameters as hex-encoded JSON, and the path of a progress file. Nothing else is accepted, and there is no shell.
- **Compiled-in allowlist.** `restart-service`, `enable-device`, `create-restore-point`, `cleanup`, `network-quick-fix`, `system-files`, `set-startup`. Any other ID is rejected. Parameters are parsed into a typed request with `deny_unknown_fields`, and the action ID must match the request's own tag.
- **Parameter checks, inside the helper as well as in the app:** services must be one of six (`WlanSvc`, `bthserv`, `icssvc`, `Audiosrv`, `AudioEndpointBuilder`, `FrameServer`), and a service whose start type is Disabled is refused, never changed. Device instance IDs and names have a fixed character set and length limit; a device is enabled only if its problem code is 22 (disabled in Windows), never 29 (firmware). Startup switches only touch the `StartupApproved` values under the Run keys and Startup folders,, a Startup-folder value can't contain a path separator or `..`, and Windows Security's own entries (`SecurityHealth`, `WindowsDefender`) can be switched back on but never off (H6). Cleanup only selects Disk Cleanup categories from a fixed list of nine (temporary files, thumbnail, shader and delivery-optimisation caches, setup and error-report logs, old ChkDsk files); the Recycle Bin, Downloads, previous Windows installations and update cleanup are never selected (tested). The selection is written to FixPoint's own preset slot (`StateFlags0042`) and removed afterwards. `cleanmgr /sagerun` applies the preset to every fixed drive, and the confirm sheet says so.
- **Processes** are started from `System32` by full path with argument arrays (`pnputil`, `ipconfig`, `cleanmgr`, `sfc`); services go through the service manager API. DISM is used through `dismapi.dll`, not the command line.
- **Progress file trust.** The app creates an empty file named `fixpoint-helper-<pid>-<n>.jsonl` in the user's temp folder and passes its path. The helper accepts only an absolute path with that name pattern, that exists, is empty, and isn't a symbolic link or reparse point, and opens it with `FILE_FLAG_OPEN_REPARSE_POINT` so a swapped link can't redirect an elevated write. It writes JSON lines (`started`, `step`, `progress`, `line`, `health`, `done`, `rejected`) and exits. It keeps no state.
- **Declined prompt.** Error 1223 from the prompt ends the run as "Requires administrator" with nothing changed; the app stays read-only and marks the other admin repairs the same way until one succeeds.
- **Caveat.** The installer is per-user, so the helper sits in a folder the user can write to. Something already running as that user could replace it, but it would still need the user to accept the Windows prompt, which shows the publisher (unsigned builds say "Unknown publisher"). A per-machine install or a signed helper would close this; both are noted for release work.

## Repair policy

`fp-repair::policy` admits a repair only if its plan ID parses, its target passes the same character checks, and services are on the allowlist. It needs a `Consent` for that exact plan. High-risk plans are guided only (H6). Medium-risk plans (system file repair) create a restore point first; if that fails, the user is asked whether to continue (H5). A result says "Fixed" only with a passing verification (H7, see [ARCHITECTURE.md](ARCHITECTURE.md#repairs-m6-63-64)).

## Reporting a vulnerability

Please open a private security advisory on the GitHub repository rather than a public issue.
