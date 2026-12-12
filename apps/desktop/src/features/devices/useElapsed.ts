import { useEffect, useState } from "react";

/** Seconds since `startMs`, ticking once a second; 0 when there's no start. */
export function useElapsedS(startMs: number | null): number {
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (startMs === null) return;
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [startMs]);
  return startMs === null ? 0 : Math.max(0, (now - startMs) / 1000);
}
