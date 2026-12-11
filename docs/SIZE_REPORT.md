# Size and performance report

Budgets from spec §8. CI fails if the installer or the initial JS bundle goes over budget.

## Measurements

| Metric | Budget | Measured | Where / how |
|---|---|---|---|
| Initial JS bundle (gzip) | ≤ 250 KB | **92.7 KB** | `pnpm build && pnpm size:bundle`, local, M1 |
| Initial CSS (gzip) | — | 5.7 KB | same |
| Largest lazy route chunk (gzip) | — | 5.8 KB (Apps) | same |
| Windows installer (NSIS, x64) | ≤ 15 MB | _pending first CI build_ | CI `bundle` job, `size-report.json` |
| `fixpoint.exe` | — | _pending first CI build_ | same |
| Cold start → first paint | ≤ 1.5 s | _pending_ | `scripts/measure.ps1` on the dev machine |
| Idle CPU, Overview visible | ≤ 1 % | _pending_ | same, 60 s sample |
| Idle CPU, minimised | 0 work | _pending_ | same |
| Idle RAM (app + WebView2) | ≤ 150 MB | _pending_ | same |

## Optimisations applied

- Rust release profile: `lto = "fat"`, `codegen-units = 1`, `opt-level = "s"`, `strip = true`, `panic = "abort"`.
- NSIS installer with LZMA compression, per-user install; the WebView2 bootstrapper is downloaded only if missing.
- Each route is a `React.lazy` chunk; the dev-only UI gallery is compiled out of production builds (checked by `size:bundle`).
- No bundled fonts (system font stack), no chart or component library, lucide icons by named import.
- Only Radix packages the UI actually uses (Dialog, Tooltip, Tabs, Switch, Progress).
