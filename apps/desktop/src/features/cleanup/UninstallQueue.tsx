import { ListChecks, LoaderCircle, ShieldAlert, ShieldCheck } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { freedBytes, removedCount, type QueueView } from "./queueView";
import { useApps } from "./appsStore";
import { FreedBanner } from "./FreedBanner";
import { Leftovers } from "./Leftovers";
import { QueueItemRow } from "./QueueItemRow";

function RestoreLine({ restore }: { restore: QueueView["restore"] }) {
  if (!restore || restore.state === "notNeeded") return null;
  const failed = restore.state === "failed";
  const Icon = restore.state === "creating" ? LoaderCircle : failed ? ShieldAlert : ShieldCheck;
  const text = {
    creating: "Creating a restore point first…",
    created: "Restore point created.",
    failed: "The restore point couldn't be created.",
  }[restore.state];
  return (
    <p className={`flex items-start gap-2 text-sm ${failed ? "text-warn" : "text-text-muted"}`}>
      <Icon aria-hidden className={`mt-0.5 size-4 shrink-0 ${restore.state === "creating" ? "animate-spin" : ""}`} />
      <span>
        {text}
        {restore.detail && <span className="block text-xs text-text-faint">{restore.detail}</span>}
      </span>
    </p>
  );
}

/** Live progress of the uninstall queue, the restore-point question if one comes up, and the verified results. */
export function UninstallQueue({ queue }: { queue: QueueView }) {
  const answer = useApps((s) => s.answer);
  const cancel = useApps((s) => s.cancel);
  const dismiss = useApps((s) => s.dismissQueue);
  const removed = removedCount(queue);
  const withLeftovers = queue.items.filter((i) => i.leftovers.length > 0);
  const done = queue.items.filter((i) => i.outcome).length;

  return (
    <Card
      title={queue.finished ? "Uninstall finished" : "Uninstalling"}
      icon={ListChecks}
      description={queue.finished ? `${done} of ${queue.items.length} handled` : `${done} of ${queue.items.length} done · one at a time`}
      actions={
        queue.finished ? (
          <Button size="sm" onClick={dismiss}>
            Done
          </Button>
        ) : (
          <Button
            size="sm"
            variant="ghost"
            onClick={() => void cancel()}
            disabledReason={queue.cancelRequested ? "Stopping after the uninstaller that's open now." : undefined}
          >
            Stop after this app
          </Button>
        )
      }
    >
      <div className="flex flex-col gap-4">
        <RestoreLine restore={queue.restore} />
        {queue.decision && (
          <div role="alertdialog" aria-label="Continue without a restore point?" className="flex flex-col gap-3 rounded-md border border-border-strong bg-surface-2 p-4">
            <p className="text-sm text-text">{queue.decision}</p>
            <div className="flex flex-wrap gap-2">
              <Button variant="primary" size="sm" onClick={() => void answer(false)}>
                Don't uninstall
              </Button>
              <Button size="sm" onClick={() => void answer(true)}>
                Continue without a restore point
              </Button>
            </div>
          </div>
        )}
        {queue.finished && (
          <FreedBanner
            freed={freedBytes(queue)}
            what={removed > 0 ? `Removed ${removed} ${removed === 1 ? "app" : "apps"}` : queue.cancelled ? "Stopped before anything was removed" : "Nothing was removed"}
            unmeasured={
              removed === 0
                ? undefined
                : queue.spaceBefore && !queue.spaceAfter
                  ? "Measuring free space again…"
                  : "Free space couldn't be measured before and after, so no number is shown."
            }
          />
        )}
        <ol aria-label="Uninstall queue" className="flex flex-col divide-y divide-border rounded-md border border-border">
          {queue.items.map((i) => (
            <QueueItemRow key={i.id} item={i} />
          ))}
        </ol>
        {withLeftovers.length > 0 && <Leftovers items={withLeftovers} />}
      </div>
    </Card>
  );
}
