import { describe, expect, it } from "vitest";
import { result } from "../features/repairs/fixtures";
import { pendingRestart, reminderId, reminderVisible, SNOOZE_MS } from "./restartReminder";

describe("restart reminder", () => {
  it("appears for a repair Windows wants a restart for, until snoozed or dismissed", () => {
    expect(pendingRestart([result()])).toBeNull();
    const verifiedButPending = result({ planId: "update-driver:d1", restartPending: true });
    const restart = result({ end: { kind: "completed", outcome: "restartRequired" } });
    expect(pendingRestart([verifiedButPending])).toBe(verifiedButPending);
    expect(pendingRestart([restart])).toBe(restart);

    const fresh = { dismissed: null, snoozedUntilMs: null };
    expect(reminderVisible(restart, fresh, 0)).toBe(true);
    const snoozed = { dismissed: null, snoozedUntilMs: SNOOZE_MS };
    expect(reminderVisible(restart, snoozed, SNOOZE_MS - 1)).toBe(false);
    expect(reminderVisible(restart, snoozed, SNOOZE_MS)).toBe(true);
    expect(reminderVisible(restart, { dismissed: reminderId(restart), snoozedUntilMs: null }, 0)).toBe(false);
    expect(reminderVisible(null, fresh, 0)).toBe(false);
  });
});
