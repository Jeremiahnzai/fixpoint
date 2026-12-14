import { describe, expect, it } from "vitest";
import { applyQueueMessage, currentItem, freedBytes, newQueue, removedCount } from "./queueView";
import { app } from "./fixtures";

const GiB = 1024 ** 3;
const drive = (free: number | null) => ({ mount: "C:", totalBytes: 200 * GiB, freeBytes: free });

describe("uninstall queue", () => {
  const apps = [app({ id: "a", name: "A" }), app({ id: "b", name: "B", size: null })];

  it("follows the backend's messages in order", () => {
    let q = newQueue(apps, drive(10 * GiB));
    q = applyQueueMessage(q, { kind: "restore", state: "creating", detail: null });
    q = applyQueueMessage(q, { kind: "restore", state: "created", detail: null });
    q = applyQueueMessage(q, { kind: "app", id: "a", state: "running" });
    expect(currentItem(q)?.id).toBe("a");
    q = applyQueueMessage(q, { kind: "done", id: "a", outcome: { kind: "removed", restart: false }, leftovers: [] });
    q = applyQueueMessage(q, { kind: "done", id: "b", outcome: { kind: "cancelled" }, leftovers: [] });
    q = applyQueueMessage(q, { kind: "finished", cancelled: false });
    expect(q.restore?.state).toBe("created");
    expect(q.finished).toBe(true);
    expect(removedCount(q)).toBe(1);
    expect(currentItem(q)).toBeUndefined();
    expect(q.items[1]?.bytes).toBeNull();
  });

  it("clears a pending question when the queue ends", () => {
    let q = applyQueueMessage(newQueue(apps, null), { kind: "decision", question: "Continue without a restore point?" });
    expect(q.decision).not.toBeNull();
    q = applyQueueMessage(q, { kind: "finished", cancelled: true });
    expect(q.decision).toBeNull();
    expect(q.cancelled).toBe(true);
  });

  it("reports freed space only from a before/after measurement", () => {
    const q = newQueue(apps, drive(10 * GiB));
    expect(freedBytes(q)).toBeNull();
    expect(freedBytes({ ...q, spaceAfter: drive(12.5 * GiB) })).toBe(2.5 * GiB);
    expect(freedBytes({ ...q, spaceAfter: drive(9 * GiB) })).toBeNull();
    expect(freedBytes({ ...q, spaceAfter: drive(null) })).toBeNull();
    expect(freedBytes({ ...newQueue(apps, null), spaceAfter: drive(20 * GiB) })).toBeNull();
  });
});
