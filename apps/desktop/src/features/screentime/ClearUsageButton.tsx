import { useState } from "react";
import { Trash2 } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { clearUsage } from "./usageStore";

/** Two steps, so one stray click can't delete the history. */
export function ClearUsageButton({ disabledReason }: { disabledReason?: string }) {
  const [confirming, setConfirming] = useState(false);
  const [busy, setBusy] = useState(false);
  const [done, setDone] = useState(false);

  if (!confirming)
    return (
      <span className="inline-flex items-center gap-2">
        <Button
          variant="secondary"
          size="sm"
          icon={Trash2}
          disabledReason={disabledReason}
          onClick={() => {
            setDone(false);
            setConfirming(true);
          }}
        >
          Clear data
        </Button>
        {done && (
          <span role="status" className="text-xs text-text-muted">
            Screen-time data deleted.
          </span>
        )}
      </span>
    );

  return (
    <span role="group" aria-label="Confirm clearing screen time" className="inline-flex flex-wrap items-center gap-2">
      <span className="text-sm text-text">Delete all screen time, including saved days?</span>
      <Button
        variant="primary"
        size="sm"
        onClick={() => {
          setBusy(true);
          clearUsage()
            .then(() => setDone(true))
            .finally(() => {
              setBusy(false);
              setConfirming(false);
            });
        }}
      >
        {busy ? "Deleting…" : "Delete"}
      </Button>
      <Button variant="ghost" size="sm" onClick={() => setConfirming(false)}>
        Cancel
      </Button>
    </span>
  );
}
