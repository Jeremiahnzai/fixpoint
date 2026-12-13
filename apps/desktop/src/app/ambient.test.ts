import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, renderHook } from "@testing-library/react";
import { AMBIENT_IDLE_MS, useAmbientMotion } from "./ambient";

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

describe("useAmbientMotion", () => {
  it("runs while the window is used and pauses after a quiet spell, resuming on input", () => {
    vi.useFakeTimers();
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    renderHook(() => useAmbientMotion());
    expect(document.documentElement.dataset.ambient).toBe("on");
    vi.advanceTimersByTime(AMBIENT_IDLE_MS + 1);
    expect(document.documentElement.dataset.ambient).toBe("off");
    window.dispatchEvent(new Event("pointermove"));
    expect(document.documentElement.dataset.ambient).toBe("on");
  });

  it("pauses when the window loses focus", () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(true);
    renderHook(() => useAmbientMotion());
    window.dispatchEvent(new Event("blur"));
    expect(document.documentElement.dataset.ambient).toBe("off");
  });
});
