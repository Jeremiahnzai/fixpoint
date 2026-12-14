import { useState } from "react";
import { FileSearch, MonitorOff, RefreshCw, X } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { EmptyState, ErrorState } from "../../components/ui/EmptyState";
import { filterLarge, recycleView, size, sumBytes } from "./cleanupView";
import { useFiles } from "./filesStore";
import { ConfirmDialog } from "./ConfirmDialog";
import { FOLDER_LABEL, LargeFileRow } from "./LargeFileRow";
import { LargeFilters } from "./LargeFilters";

/** Files over 100 MB in Downloads, Desktop, Videos and Documents. Only ever sent to the Recycle Bin, and only when asked. */
export function LargeFilesTab({ nowS }: { nowS: number }) {
  const large = useFiles((s) => s.large);
  const picked = useFiles((s) => s.largePicked);
  const toggle = useFiles((s) => s.toggleLarge);
  const filter = useFiles((s) => s.filter);
  const recycled = useFiles((s) => s.recycled);
  const scan = useFiles((s) => s.scanLarge);
  const cancel = useFiles((s) => s.cancelLarge);
  const recycle = useFiles((s) => s.recycleLarge);
  const [confirming, setConfirming] = useState(false);

  if (large.status === "preview") return <EmptyState icon={MonitorOff} message="Browser preview has no system access, so your folders can't be scanned here." />;
  if (large.status === "error") return <ErrorState message={large.message ?? "The scan couldn't start."} onRetry={() => void scan()} />;

  const scanning = large.status === "scanning";
  const files = filterLarge(large.files, filter, nowS);
  const chosen = large.files.filter((f) => picked.includes(f.path));
  const failures = Object.values(recycled).filter((r) => !recycleView(r.outcome).ok);
  const maxBytes = files.reduce((m, f) => Math.max(m, f.bytes ?? 0), 0);

  return (
    <Card
      title="Large files"
      icon={FileSearch}
      description={
        scanning
          ? `Looking… ${large.scanned.toLocaleString()} files checked${large.folder ? ` · in ${FOLDER_LABEL[large.folder]}` : ""}`
          : `Over 100 MB in Downloads, Desktop, Videos and Documents · ${large.scanned.toLocaleString()} files checked${large.cancelled ? " · stopped early" : ""}`
      }
      actions={
        scanning ? (
          <Button size="sm" variant="ghost" icon={X} onClick={() => void cancel()}>
            Stop scan
          </Button>
        ) : (
          <Button size="sm" variant="ghost" icon={RefreshCw} onClick={() => void scan()}>
            Scan again
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-4">
        {scanning && <div role="progressbar" aria-label="Scanning your folders" className="fp-bar h-1"><span className="fp-indeterminate absolute inset-y-0 w-1/3 rounded-full bg-accent" /></div>}
        <LargeFilters />
        {files.length > 0 ? (
          <ul aria-label="Large files" className="flex flex-col gap-1">
            {files.map((f) => (
              <LargeFileRow key={f.path} file={f} nowS={nowS} maxBytes={maxBytes} picked={picked.includes(f.path)} onToggle={toggle} />
            ))}
          </ul>
        ) : (
          !scanning && (
            <EmptyState
              icon={FileSearch}
              art="clear"
              message={large.files.length > 0 ? "No large file matches these filters." : "No files over 100 MB in these folders."}
            />
          )
        )}
        {failures.map((r) => (
          <p key={r.path} className="text-xs text-warn">
            {r.path}: {recycleView(r.outcome).text}
          </p>
        ))}
        {large.skipped.length > 0 && <p className="text-xs text-text-faint">Couldn't look in: {large.skipped.join(", ")}</p>}
        {chosen.length > 0 && (
          <div role="region" aria-label="Selected files" className="fp-action-bar flex items-center gap-3 rounded-lg border border-border-strong bg-surface-2 py-2 pr-2 pl-4 shadow-2">
            <p className="flex-1 text-sm text-text">
              <span className="font-semibold">{chosen.length} selected</span>
              <span className="text-text-muted"> · {size(sumBytes(chosen, (f) => f.bytes))}</span>
            </p>
            <Button variant="primary" onClick={() => setConfirming(true)}>
              Send to Recycle Bin
            </Button>
          </div>
        )}
      </div>
      <ConfirmDialog
        open={confirming}
        onOpenChange={setConfirming}
        title={`Send ${chosen.length} ${chosen.length === 1 ? "file" : "files"} to the Recycle Bin?`}
        confirmLabel="Send to Recycle Bin"
        onConfirm={() => void recycle(chosen.map((f) => f.path))}
      >
        <p>{size(sumBytes(chosen, (f) => f.bytes))} in all. You can restore them from the Recycle Bin until it's emptied.</p>
        {chosen.some((f) => f.inOneDrive) && <p>Some are synced by OneDrive, so they'll be removed from OneDrive too.</p>}
      </ConfirmDialog>
    </Card>
  );
}
