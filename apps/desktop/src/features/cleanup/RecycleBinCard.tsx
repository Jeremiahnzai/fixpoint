import { useState } from "react";
import { Trash } from "lucide-react";
import type { Availability, RecycleBinInfo } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { size } from "./cleanupView";
import { useFiles } from "./filesStore";
import { ConfirmDialog } from "./ConfirmDialog";
import { FreedBanner } from "./FreedBanner";

/** The Recycle Bin, kept apart from temporary files: emptying it is permanent, so it's always asked. */
export function RecycleBinCard({ bin }: { bin: Availability<RecycleBinInfo> }) {
  const emptyBin = useFiles((s) => s.emptyBin);
  const result = useFiles((s) => s.binResult);
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const info = bin.kind === "value" ? bin.data : null;
  const empty = info?.items === 0 || info?.bytes === 0;
  const reason =
    bin.kind !== "value"
      ? "The Recycle Bin couldn't be read."
      : empty
        ? "The Recycle Bin is already empty."
        : busy
          ? "Emptying…"
          : undefined;

  return (
    <Card
      title="Recycle Bin"
      icon={Trash}
      description={
        info
          ? `${info.bytes != null ? size(info.bytes) : "Size unknown"} · ${info.items != null ? `${info.items} ${info.items === 1 ? "item" : "items"}` : "item count unknown"}`
          : "Not available on this device"
      }
      actions={
        <Button size="sm" onClick={() => setConfirming(true)} disabledReason={reason}>
          Empty Recycle Bin
        </Button>
      }
    >
      <div className="flex flex-col gap-3">
        <p className="text-xs text-text-muted">
          Things you deleted wait here so you can get them back. Emptying it removes them for good, so check it first.
        </p>
        {result && (
          <FreedBanner
            freed={result.freedBytes ?? null}
            what="Emptied the Recycle Bin"
            unmeasured={result.notes[0] ?? "Free space couldn't be measured before and after."}
          />
        )}
      </div>
      <ConfirmDialog
        open={confirming}
        onOpenChange={setConfirming}
        title="Empty the Recycle Bin?"
        confirmLabel="Empty permanently"
        onConfirm={() => {
          setBusy(true);
          void emptyBin().finally(() => setBusy(false));
        }}
      >
        <p>
          {info?.items != null ? `${info.items} ${info.items === 1 ? "item" : "items"}` : "Everything in it"}
          {info?.bytes != null ? ` (${size(info.bytes)})` : ""} will be deleted permanently. This can't be undone.
        </p>
      </ConfirmDialog>
    </Card>
  );
}
