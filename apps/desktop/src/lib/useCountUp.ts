import { useEffect, useRef, useState } from "react";

export const prefersReducedMotion = (): boolean =>
  typeof window !== "undefined" && typeof window.matchMedia === "function"
    ? window.matchMedia("(prefers-reduced-motion: reduce)").matches
    : false;

/**
 * Counts a number up from 0 the first time it becomes known, then shows the live value as is.
 * Live values never tween after that (§7.6). Off when `enabled` is false or reduced motion is on.
 */
export function useCountUp(target: number | null, enabled: boolean, durationMs = 650): number | null {
  const animate = enabled && !prefersReducedMotion();
  // Eased progress 0–1 while counting; null once done (or never started).
  const [progress, setProgress] = useState<number | null>(animate ? 0 : null);
  const started = useRef(false);
  const known = target !== null;

  useEffect(() => {
    if (!animate || !known || started.current) return;
    started.current = true;
    const start = performance.now();
    let raf = 0;
    const tick = (now: number) => {
      const t = Math.min(1, (now - start) / durationMs);
      setProgress(t < 1 ? 1 - (1 - t) ** 3 : null);
      if (t < 1) raf = requestAnimationFrame(tick);
    };
    raf = requestAnimationFrame(tick);
    return () => {
      cancelAnimationFrame(raf);
      started.current = false;
    };
  }, [animate, known, durationMs]);

  return target === null || progress === null ? target : target * progress;
}
