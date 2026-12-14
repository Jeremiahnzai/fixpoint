import type {
  DriveSpace,
  InstalledApp,
  LeftoverFolder,
  QueueState,
  RestoreState,
  UninstallMessage,
  UninstallOutcome,
} from "../../lib/bindings";
import { appBytes } from "./cleanupView";

export interface QueueItem {
  id: string;
  name: string;
  bytes: number | null;
  state: QueueState;
  outcome: UninstallOutcome | null;
  leftovers: LeftoverFolder[];
}

export interface QueueView {
  restore: { state: RestoreState; detail: string | null } | null;
  /** The question the queue waits on (continue without a restore point?). */
  decision: string | null;
  items: QueueItem[];
  finished: boolean;
  cancelled: boolean;
  cancelRequested: boolean;
  /** Drive space measured before the first uninstaller and after the last one. */
  spaceBefore: DriveSpace | null;
  spaceAfter: DriveSpace | null;
}

export function newQueue(apps: readonly InstalledApp[], spaceBefore: DriveSpace | null): QueueView {
  return {
    restore: null,
    decision: null,
    items: apps.map((a) => ({ id: a.id, name: a.name, bytes: appBytes(a), state: "waiting", outcome: null, leftovers: [] })),
    finished: false,
    cancelled: false,
    cancelRequested: false,
    spaceBefore,
    spaceAfter: null,
  };
}

const update = (q: QueueView, id: string, f: (i: QueueItem) => QueueItem): QueueView => ({
  ...q,
  items: q.items.map((i) => (i.id === id ? f(i) : i)),
});

export function applyQueueMessage(q: QueueView, msg: UninstallMessage): QueueView {
  switch (msg.kind) {
    case "restore":
      return { ...q, restore: { state: msg.state, detail: msg.detail ?? null } };
    case "decision":
      return { ...q, decision: msg.question };
    case "app":
      return update(q, msg.id, (i) => ({ ...i, state: msg.state }));
    case "done":
      return update(q, msg.id, (i) => ({ ...i, state: "finished", outcome: msg.outcome, leftovers: msg.leftovers }));
    case "finished":
      return { ...q, finished: true, cancelled: msg.cancelled, decision: null };
  }
}

/** Free space gained, measured before and after; null unless both were read and it grew. */
export function freedBytes(q: QueueView): number | null {
  if (!q.spaceBefore || !q.spaceAfter) return null;
  const freed = (q.spaceAfter.freeBytes ?? 0) - (q.spaceBefore.freeBytes ?? 0);
  return q.spaceAfter.freeBytes != null && q.spaceBefore.freeBytes != null && freed > 0 ? freed : null;
}

export const removedCount = (q: QueueView): number => q.items.filter((i) => i.outcome?.kind === "removed").length;

/** The app the queue is on now, if any. */
export const currentItem = (q: QueueView): QueueItem | undefined =>
  q.items.find((i) => i.state === "running" || i.state === "verifying");
