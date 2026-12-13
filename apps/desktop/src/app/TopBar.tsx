import { Moon, Sun } from "lucide-react";
import { cx } from "../lib/cx";
import { isScanning, useScan } from "./stores/scan";
import { useSettings } from "./stores/settings";
import { useResolvedTheme } from "./theme";

export function TopBar({ title }: { title: string }) {
  const theme = useResolvedTheme((s) => s.theme);
  const setTheme = useSettings((s) => s.setTheme);
  const next = theme === "dark" ? "light" : "dark";
  const Icon = theme === "dark" ? Sun : Moon;
  const scanning = useScan((s) => isScanning(s.phase));
  // Steps of 10 %, so the live region announces progress without chattering.
  const percent = useScan((s) => Math.floor(s.percent / 10) * 10);

  return (
    <header className="fp-glass sticky top-0 z-20 flex h-12 shrink-0 items-center justify-between gap-4 border-b border-border px-6">
      <h1 className="truncate font-display text-base font-semibold tracking-tight text-text">{title}</h1>
      <div className="flex items-center gap-2">
        {/* Scan status pill (§7.3). */}
        <span role="status" aria-live="polite">
          <StatusPill scanning={scanning} label={scanning ? `Scanning ${percent}%` : "Idle"} />
        </span>
        <button
          type="button"
          onClick={() => setTheme(next)}
          aria-label={`Switch to ${next} theme`}
          className="fp-btn inline-flex size-8 items-center justify-center rounded-sm text-text-muted hover:text-text"
        >
          <Icon aria-hidden className="size-4" />
        </button>
      </div>
    </header>
  );
}

/** Scan status: a breathing dot while idle (ambient, pauses when unused), a bright pulse while scanning. */
function StatusPill({ scanning, label }: { scanning: boolean; label: string }) {
  return (
    <span
      className={cx(
        "inline-flex h-7 items-center gap-2 rounded-full border px-3 text-xs font-medium whitespace-nowrap",
        scanning
          ? "border-[color-mix(in_oklch,var(--accent)_45%,transparent)] bg-accent-soft text-text shadow-[0_0_14px_-4px_var(--accent)]"
          : "border-border bg-surface-1 text-text-muted shadow-1",
      )}
    >
      <span aria-hidden className="relative flex size-2">
        <span className={cx("absolute inset-0 rounded-full", scanning ? "animate-ping bg-accent opacity-60" : "fp-breathe bg-ok")} />
        <span className={cx("relative size-2 rounded-full", scanning ? "bg-accent" : "bg-ok shadow-[0_0_6px_var(--ok)]")} />
      </span>
      <span className="tabular-nums">{label}</span>
    </span>
  );
}
