import { MonitorOff, RefreshCw, Sparkles } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState, ErrorState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { junkBytes, size, sumBytes } from "./cleanupView";
import { useFiles } from "./filesStore";
import { FreedBanner } from "./FreedBanner";
import { JunkCard } from "./JunkCard";
import { RecycleBinCard } from "./RecycleBinCard";

/** Temporary files, cleared by Windows' own tools where it has them; the Recycle Bin separately. */
export function JunkTab() {
  const junk = useFiles((s) => s.junk);
  const picked = useFiles((s) => s.junkPicked);
  const pick = useFiles((s) => s.pickJunk);
  const clean = useFiles((s) => s.clean);
  const run = useFiles((s) => s.cleanJunk);
  const reload = useFiles((s) => s.loadJunk);

  if (junk.status === "preview") return <EmptyState icon={MonitorOff} message="Browser preview has no system access, so temporary files can't be measured here." />;
  if (junk.status === "error") return <ErrorState message={`Couldn't measure temporary files: ${junk.message}`} onRetry={() => void reload()} />;
  if (junk.status !== "ready") {
    return (
      <div role="status" aria-label="Measuring temporary files" className="grid gap-3 md:grid-cols-2">
        {[0, 1, 2, 3].map((i) => (
          <Skeleton key={i} className="h-32 rounded-lg" />
        ))}
      </div>
    );
  }

  const categories = junk.data.categories;
  const chosen = categories.filter((c) => picked.includes(c.kind));
  const cleaning = clean !== null && clean.result === null;
  const admin = chosen.some((c) => c.needsAdmin);
  const total = sumBytes(chosen, junkBytes);

  return (
    <div className="flex flex-col gap-4">
      <Card
        title="Temporary files"
        icon={Sparkles}
        description="Files Windows and apps make and no longer need. Files in use are skipped; browser data, passwords and your folders are never touched."
        actions={
          <Button size="sm" variant="ghost" icon={RefreshCw} onClick={() => void reload()} disabledReason={cleaning ? "Cleaning now…" : undefined}>
            Measure again
          </Button>
        }
      >
        <div className="flex flex-col gap-4">
          {clean?.result && (
            <FreedBanner
              freed={clean.result.freedBytes ?? null}
              what={`Cleaned ${Object.values(clean.states).filter((s) => s?.state === "done").length} of ${Object.keys(clean.states).length} kinds${
                clean.result.skippedInUse > 0 ? ` · ${clean.result.skippedInUse} files in use were left alone` : ""
              }`}
              unmeasured={clean.result.notes[0] ?? "Free space didn't measurably change."}
            />
          )}
          <div className="grid gap-3 md:grid-cols-2">
            {categories.map((c) => (
              <JunkCard
                key={c.kind}
                category={c}
                picked={picked.includes(c.kind)}
                onPick={() => pick(c.kind)}
                run={clean?.states[c.kind]}
                locked={cleaning}
              />
            ))}
          </div>
          <div className="flex flex-wrap items-center justify-end gap-3 border-t border-border pt-4">
            <p className="mr-auto text-xs text-text-muted">
              {admin ? "Windows will ask for administrator permission once, for the system locations." : "No administrator permission needed."}
            </p>
            <Button
              variant="primary"
              onClick={() => void run()}
              disabledReason={cleaning ? "Cleaning now…" : chosen.length === 0 ? "Tick at least one kind of file first." : undefined}
            >
              {cleaning ? "Cleaning…" : `Clean ${chosen.length} selected${total > 0 ? ` · ~${size(total)}` : ""}`}
            </Button>
          </div>
        </div>
      </Card>
      <RecycleBinCard bin={junk.data.recycleBin} />
    </div>
  );
}
