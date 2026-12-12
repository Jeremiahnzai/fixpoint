import { useEffect, useState } from "react";
import { RotateCcw } from "lucide-react";
import { Button } from "../components/ui/Button";
import { useRepairs } from "../features/repairs/repairsStore";
import { pendingRestart, reminderVisible, useRestartReminder } from "./restartReminder";

/** "Restart to finish" reminder after a repair or driver install (M7). FixPoint never restarts the PC. */
export function RestartBanner() {
  const history = useRepairs((s) => s.history);
  const reminder = useRestartReminder();
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    const t = setInterval(() => setNow(Date.now()), 60_000);
    return () => clearInterval(t);
  }, []);
  const pending = pendingRestart(history);
  if (!pending || !reminderVisible(pending, reminder, now)) return null;
  return (
    <div role="status" className="mb-4 flex flex-wrap items-center gap-3 rounded-md border border-warn/40 bg-surface-2 px-4 py-3">
      <RotateCcw aria-hidden className="size-4 shrink-0 text-warn" />
      <p className="min-w-0 flex-1 text-sm text-text">
        Restart to finish “{pending.title}”.{" "}
        <span className="text-text-muted">FixPoint never restarts your PC; save your work and restart when it suits you.</span>
      </p>
      <div className="flex gap-2">
        <Button size="sm" onClick={() => reminder.snooze(Date.now())}>
          Remind me in 1 hour
        </Button>
        <Button size="sm" variant="ghost" onClick={() => reminder.dismiss(pending)}>
          Dismiss
        </Button>
      </div>
    </div>
  );
}
