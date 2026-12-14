import { useState } from "react";
import { FolderOpen, Trash2 } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { recycleView, size, sumBytes } from "./cleanupView";
import type { QueueItem } from "./queueView";
import { useApps } from "./appsStore";
import { ConfirmDialog } from "./ConfirmDialog";
import { openFolder } from "./openFolder";

/** Folders the uninstallers left behind. Nothing is ticked or removed until the user chooses. */
export function Leftovers({ items }: { items: readonly QueueItem[] }) {
  const results = useApps((s) => s.leftoverResults);
  const recycle = useApps((s) => s.recycleLeftovers);
  const [picked, setPicked] = useState<string[]>([]);
  const [confirming, setConfirming] = useState(false);
  const folders = items.flatMap((i) => i.leftovers.map((f) => ({ ...f, app: i.name })));
  const chosen = folders.filter((f) => picked.includes(f.path) && !results[f.path]);
  const toggle = (path: string) => setPicked((p) => (p.includes(path) ? p.filter((x) => x !== path) : [...p, path]));
  const admin = chosen.some((f) => f.needsAdmin);

  return (
    <section aria-labelledby="leftovers-title" className="flex flex-col gap-3 border-t border-border pt-4">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div>
          <h3 id="leftovers-title" className="text-sm font-semibold text-text">
            Left behind
          </h3>
          <p className="text-xs text-text-muted">These folders are still there. Tick any you want gone; they go to the Recycle Bin.</p>
        </div>
        <Button
          size="sm"
          icon={Trash2}
          onClick={() => setConfirming(true)}
          disabledReason={chosen.length === 0 ? "Tick at least one folder first." : undefined}
        >
          Send to Recycle Bin
        </Button>
      </div>
      <ul aria-label="Leftover folders" className="flex flex-col gap-1">
        {folders.map((f) => {
          const result = results[f.path];
          const view = result ? recycleView(result.outcome) : null;
          return (
            <li key={f.path} className="flex items-center gap-3 rounded-md px-2 py-2 hover:bg-surface-2">
              <input
                type="checkbox"
                checked={picked.includes(f.path) && !result}
                disabled={Boolean(result)}
                onChange={() => toggle(f.path)}
                aria-label={`Select leftover folder ${f.path}`}
                className="size-4 shrink-0 accent-[var(--accent)]"
              />
              <div className="flex min-w-0 flex-1 flex-col">
                <span className="truncate font-mono text-xs text-text" title={f.path}>
                  {f.path}
                </span>
                <span className="text-xs text-text-faint">
                  From {f.app} · {f.location}
                  {f.needsAdmin ? " · needs administrator" : ""}
                </span>
              </div>
              <span className="text-xs text-text-muted tabular-nums">{f.bytes != null ? size(f.bytes) : "—"}</span>
              {view ? (
                <StatusBadge tone={view.ok ? "ok" : "warn"} label={view.text} />
              ) : (
                <Button variant="ghost" size="sm" icon={FolderOpen} aria-label={`Open ${f.path}`} onClick={() => void openFolder(f.path)} />
              )}
            </li>
          );
        })}
      </ul>
      <ConfirmDialog
        open={confirming}
        onOpenChange={setConfirming}
        title={`Send ${chosen.length} ${chosen.length === 1 ? "folder" : "folders"} to the Recycle Bin?`}
        confirmLabel="Send to Recycle Bin"
        onConfirm={() => {
          void recycle(chosen.map((f) => f.path));
          setPicked([]);
        }}
      >
        <p>
          {sumBytes(chosen, (f) => f.bytes ?? null) > 0 ? `About ${size(sumBytes(chosen, (f) => f.bytes ?? null))}. ` : ""}
          You can restore them from the Recycle Bin until it's emptied.
        </p>
        {admin && <p>Some are in Program Files or ProgramData, so Windows will ask for administrator permission.</p>}
      </ConfirmDialog>
    </section>
  );
}
