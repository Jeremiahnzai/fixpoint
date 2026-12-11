import { Moon, Sun } from "lucide-react";
import { StatusBadge } from "../components/ui/StatusBadge";
import { useSettings } from "./stores/settings";
import { useResolvedTheme } from "./theme";

export function TopBar({ title }: { title: string }) {
  const theme = useResolvedTheme((s) => s.theme);
  const setTheme = useSettings((s) => s.setTheme);
  const next = theme === "dark" ? "light" : "dark";
  const Icon = theme === "dark" ? Sun : Moon;

  return (
    <header className="flex h-12 shrink-0 items-center justify-between gap-4 border-b border-border bg-bg px-6">
      <h1 className="truncate text-base font-semibold text-text">{title}</h1>
      <div className="flex items-center gap-2">
        {/* Scan status pill (§7.3). No scanner in this build, so it is always idle. */}
        <span role="status" aria-live="polite">
          <StatusBadge tone="na" label="Idle" />
        </span>
        <button
          type="button"
          onClick={() => setTheme(next)}
          aria-label={`Switch to ${next} theme`}
          className="inline-flex size-8 items-center justify-center rounded-sm text-text-muted hover:bg-surface-2 hover:text-text"
        >
          <Icon aria-hidden className="size-4" />
        </button>
      </div>
    </header>
  );
}
