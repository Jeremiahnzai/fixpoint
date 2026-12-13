import { Moon, Sun } from "lucide-react";
import { StatusBadge } from "../components/ui/StatusBadge";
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
          {scanning ? <StatusBadge tone="accent" label={`Scanning ${percent}%`} /> : <StatusBadge tone="na" label="Idle" />}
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
