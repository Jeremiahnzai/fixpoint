import { LoaderCircle } from "lucide-react";
import { StatusBadge } from "../../components/ui/StatusBadge";
import type { QueueItem } from "./queueView";
import { outcomeView, size } from "./cleanupView";

const STATE_TEXT = {
  waiting: "Waiting",
  running: "Uninstaller open: finish it in its own window",
  verifying: "Checking it's gone…",
} as const;

/** One app in the uninstall queue: waiting, running, verifying, or its verified outcome. */
export function QueueItemRow({ item }: { item: QueueItem }) {
  const view = item.outcome ? outcomeView(item.outcome) : null;
  const active = item.state === "running" || item.state === "verifying";
  return (
    <li className="flex items-start gap-3 px-3 py-3" aria-current={active ? "step" : undefined}>
      <div className="flex min-w-0 flex-1 flex-col gap-0.5">
        <span className="truncate text-sm font-medium text-text">{item.name}</span>
        {view?.detail && <span className="text-xs text-text-muted">{view.detail}</span>}
        {!view && item.state !== "waiting" && item.state !== "finished" && (
          <span className="flex items-center gap-1.5 text-xs text-text-muted">
            <LoaderCircle aria-hidden className="size-3.5 animate-spin" />
            {STATE_TEXT[item.state]}
          </span>
        )}
      </div>
      {item.bytes !== null && <span className="pt-0.5 text-xs text-text-faint tabular-nums">{size(item.bytes)}</span>}
      {view ? (
        <StatusBadge tone={view.tone} label={view.title} />
      ) : (
        item.state === "waiting" && <StatusBadge tone="na" label={STATE_TEXT.waiting} />
      )}
    </li>
  );
}
