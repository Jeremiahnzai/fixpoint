import { useEffect } from "react";

/** After this long without input, decorative loops pause; any input resumes them. */
export const AMBIENT_IDLE_MS = 45_000;

/**
 * Sets `<html data-ambient="on|off">`. Ambient animations (hero mesh drift, the unscanned ring's
 * breath, the status dot) run only while the window is visible, focused and recently used. Paused
 * CSS animations draw no frames, so an idle FixPoint stays inside the idle CPU budget (§8).
 * Scan feedback (the ring's beam, progress bars) is not ambient and always runs.
 */
export function useAmbientMotion() {
  useEffect(() => {
    const root = document.documentElement;
    let timer = 0;
    const set = (on: boolean) => {
      root.dataset.ambient = on ? "on" : "off";
    };
    const wake = () => {
      window.clearTimeout(timer);
      if (document.hidden || !document.hasFocus()) {
        set(false);
        return;
      }
      set(true);
      timer = window.setTimeout(() => set(false), AMBIENT_IDLE_MS);
    };
    const sleep = () => {
      window.clearTimeout(timer);
      set(false);
    };
    // Chromium fires synthetic pointer moves when content changes under a still cursor (live values do,
    // every second); only a move that actually goes somewhere counts as use.
    let lastX = -1;
    let lastY = -1;
    const moved = (e: PointerEvent) => {
      if (e.clientX === lastX && e.clientY === lastY) return;
      lastX = e.clientX;
      lastY = e.clientY;
      wake();
    };
    const events = ["pointerdown", "keydown", "wheel", "focus"] as const;
    events.forEach((e) => window.addEventListener(e, wake, { passive: true }));
    window.addEventListener("pointermove", moved, { passive: true });
    window.addEventListener("blur", sleep);
    document.addEventListener("visibilitychange", wake);
    wake();
    return () => {
      window.clearTimeout(timer);
      events.forEach((e) => window.removeEventListener(e, wake));
      window.removeEventListener("pointermove", moved);
      window.removeEventListener("blur", sleep);
      document.removeEventListener("visibilitychange", wake);
      delete root.dataset.ambient;
    };
  }, []);
}
