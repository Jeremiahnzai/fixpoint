import { memo, useEffect, useState } from "react";
import { AppWindow, Cog, Shield } from "lucide-react";
import { commands, type ProcessKind } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";

/** Icons by executable path; `null` = the file has none. Bounded so it can't grow forever. */
const cache = new Map<string, string | null>();
const pending = new Map<string, Promise<string | null>>();
const CACHE_MAX = 600;

function fetchIcon(path: string): Promise<string | null> {
  const inFlight = pending.get(path);
  if (inFlight) return inFlight;
  const request = commands
    .appIcon(path)
    .catch(() => null)
    .then((url) => {
      if (cache.size >= CACHE_MAX) cache.clear();
      cache.set(path, url);
      pending.delete(path);
      return url;
    });
  pending.set(path, request);
  return request;
}

/** A program's icon as a data URL, asked for once per path (while the component is mounted). */
export function useExeIcon(path: string | null | undefined): string | null {
  const [fetched, setFetched] = useState<{ path: string; url: string | null } | null>(null);

  useEffect(() => {
    if (!path || cache.has(path) || !inDesktopApp()) return;
    let current = true;
    void fetchIcon(path).then((url) => {
      if (current) setFetched({ path, url });
    });
    return () => {
      current = false;
    };
  }, [path]);

  if (!path) return null;
  if (fetched?.path === path) return fetched.url;
  return cache.get(path) ?? null;
}

/** The program's own icon when it has one (asked for only while the row is on screen). */
export const AppIcon = memo(function AppIcon({ path, kind }: { path: string | null | undefined; kind: ProcessKind }) {
  const url = useExeIcon(path);
  if (url) return <img src={url} alt="" width={16} height={16} className="size-4 shrink-0" />;
  const Fallback = kind === "system" ? Shield : kind === "foreground" ? AppWindow : Cog;
  return <Fallback aria-hidden strokeWidth={1.75} className="size-4 shrink-0 text-text-faint" />;
});
