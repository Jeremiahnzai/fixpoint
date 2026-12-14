import { ArrowRight, X } from "lucide-react";
import type { InstalledApp } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { appBytes, size, sumBytes } from "./cleanupView";
import { useApps } from "./appsStore";

/** Slides up from the bottom while apps are ticked: "3 apps selected · 4.1 GB · Review uninstall". */
export function SelectionBar({ apps }: { apps: readonly InstalledApp[] }) {
  const review = useApps((s) => s.review);
  const clear = useApps((s) => s.clearSelection);
  const busy = useApps((s) => Boolean(s.queue && !s.queue.finished));
  if (apps.length === 0) return null;
  const bytes = sumBytes(apps, appBytes);
  const unknown = apps.some((a) => appBytes(a) === null);
  return (
    <div role="region" aria-label="Selected apps" className="fp-action-bar mx-auto flex w-full max-w-2xl justify-center">
      <div className="flex w-full items-center gap-3 rounded-lg border border-border-strong bg-surface-2 py-2 pr-2 pl-4 shadow-2 backdrop-blur">
        <p className="min-w-0 flex-1 truncate text-sm text-text" aria-live="polite">
          <span className="font-semibold">
            {apps.length} {apps.length === 1 ? "app" : "apps"} selected
          </span>
          <span className="text-text-muted">
            {" "}
            · {unknown && bytes > 0 ? "at least " : ""}
            {bytes > 0 ? size(bytes) : "size unknown"}
          </span>
        </p>
        <Button variant="ghost" size="sm" icon={X} onClick={clear}>
          Clear
        </Button>
        <Button
          variant="primary"
          onClick={() => review(true)}
          disabledReason={busy ? "Wait for the current uninstall queue to finish." : undefined}
        >
          Review uninstall
          <ArrowRight aria-hidden className="size-4" />
        </Button>
      </div>
    </div>
  );
}
