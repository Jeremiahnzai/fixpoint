import { useLayoutEffect, useRef } from "react";

const reducedMotion = () => typeof window !== "undefined" && window.matchMedia?.("(prefers-reduced-motion: reduce)").matches === true;

/**
 * FLIP reordering: when the children marked `data-flip="<key>"` change order, each glides from where
 * it was to where it is now (transform only, off the main thread). Positions are read relative to
 * the container, so scrolling between renders doesn't count as movement. Skipped under reduced motion.
 */
export function useFlip<T extends HTMLElement>(order: string) {
  const ref = useRef<T>(null);
  const tops = useRef(new Map<string, number>());
  const lastOrder = useRef(order);

  // Every render: a row that expands moves the ones below it, and the next reorder starts from there.
  useLayoutEffect(() => {
    const el = ref.current;
    if (!el) return;
    const moved = lastOrder.current !== order;
    lastOrder.current = order;
    const animate = moved && !reducedMotion();
    const next = new Map<string, number>();
    for (const item of Array.from(el.children)) {
      if (!(item instanceof HTMLElement) || !item.dataset.flip) continue;
      const top = item.offsetTop;
      next.set(item.dataset.flip, top);
      const before = tops.current.get(item.dataset.flip);
      if (!animate || before === undefined || typeof item.animate !== "function") continue;
      const dy = before - top;
      if (Math.abs(dy) < 1) continue;
      item.animate([{ transform: `translateY(${dy}px)` }, { transform: "translateY(0)" }], {
        duration: 360,
        easing: "cubic-bezier(0.2, 0.8, 0.2, 1)",
      });
    }
    tops.current = next;
  });

  return ref;
}
