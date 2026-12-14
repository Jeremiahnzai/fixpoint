import { AppWindow, Download, Trash2, type LucideIcon } from "lucide-react";
import { useCountUp } from "../../lib/useCountUp";
import { Skeleton } from "../../components/ui/Skeleton";
import { appBytes, junkBytes, size, sumBytes, unusedApps } from "./cleanupView";
import { shownInventory, useApps } from "./appsStore";
import { useFiles } from "./filesStore";
import { useCleanupTab, type CleanupTab } from "./cleanupNav";
import { StorageBar } from "./StorageBar";

interface Part {
  tab: CleanupTab;
  icon: LucideIcon;
  /** null while loading; a string when it can't be known. */
  bytes: number | null | string;
  text: string;
}

function usePartsAndTotal(nowS: number): { parts: Part[]; total: number | null } {
  const inventory = useApps((s) => s.inventory);
  const pickedDays = useApps((s) => s.days);
  const junk = useFiles((s) => s.junk);
  const large = useFiles((s) => s.large);

  const inv = shownInventory(inventory);
  const days = pickedDays ?? inv?.defaultDays ?? 90;
  const unused = inv ? unusedApps(inv, days, nowS) : [];
  const appsBytes: Part["bytes"] = inv ? sumBytes(unused, appBytes) : inventory.status === "loading" ? null : "—";
  const junkTotal: Part["bytes"] = junk.status === "ready" ? sumBytes(junk.data.categories, junkBytes) : junk.status === "loading" ? null : "—";
  const downloads = large.files.filter((f) => f.root === "downloads");
  const largeTotal: Part["bytes"] = large.status === "done" ? sumBytes(downloads, (f) => f.bytes) : large.status === "scanning" ? null : "—";

  const parts: Part[] = [
    { tab: "unused", icon: AppWindow, bytes: appsBytes, text: inv ? `${unused.length} ${unused.length === 1 ? "app" : "apps"} not used in ${days}+ days` : `Apps not used in ${days}+ days` },
    { tab: "junk", icon: Trash2, bytes: junkTotal, text: "Temporary files" },
    { tab: "large", icon: Download, bytes: largeTotal, text: "Large files in Downloads" },
  ];
  const known = parts.map((p) => p.bytes).filter((b): b is number => typeof b === "number");
  return { parts, total: known.length > 0 ? known.reduce((a, b) => a + b, 0) : null };
}

/** "Space you could free": unused apps, temporary files and big downloads, with the drive under it. */
export function CleanupHero({ nowS }: { nowS: number }) {
  const { parts, total } = usePartsAndTotal(nowS);
  const space = useFiles((s) => s.space);
  const spaceNote = useFiles((s) => s.spaceNote);
  const setTab = useCleanupTab((s) => s.setTab);
  const shown = useCountUp(total, true, 900);
  const loading = parts.some((p) => p.bytes === null);

  return (
    <section aria-labelledby="cleanup-hero-title" className="fp-card fp-hero px-6 py-7 md:px-8">
      <div aria-hidden className="fp-hero-mesh" />
      <div aria-hidden className="fp-hero-dots" />
      <div className="relative grid gap-6 lg:grid-cols-[minmax(0,1fr)_minmax(0,1.2fr)] lg:items-end">
        <div className="flex flex-col gap-1.5">
          <h2 id="cleanup-hero-title" className="text-sm font-medium text-text-muted">
            Space you could free
          </h2>
          {shown === null && loading ? (
            <Skeleton className="h-12 w-40" />
          ) : (
            <p className="font-display text-5xl font-semibold tracking-tight text-text tabular-nums">{shown === null ? "—" : `~${size(shown)}`}</p>
          )}
          <p className="text-xs text-text-faint">
            {loading ? "Still adding things up…" : "Nothing is removed until you choose it and confirm."}
          </p>
          <StorageBar space={space} note={spaceNote} className="mt-4 max-w-md" />
        </div>
        <ul aria-label="Where the space is" className="grid gap-2 sm:grid-cols-3 lg:grid-cols-1 xl:grid-cols-3">
          {parts.map((p) => (
            <li key={p.tab}>
              <button
                type="button"
                onClick={() => setTab(p.tab)}
                className="fp-glass-btn fp-btn flex w-full items-center gap-3 rounded-md px-3 py-2.5 text-left"
              >
                <span aria-hidden className="flex size-8 shrink-0 items-center justify-center rounded-full bg-accent-soft text-accent">
                  <p.icon strokeWidth={1.75} className="size-4" />
                </span>
                <span className="flex min-w-0 flex-col">
                  <span className="truncate text-xs text-text-muted">{p.text}</span>
                  <span className="text-sm font-semibold text-text tabular-nums">
                    {p.bytes === null ? <span aria-hidden className="fp-skeleton mt-0.5 block h-4 w-14 rounded-sm" /> : typeof p.bytes === "string" ? p.bytes : size(p.bytes)}
                  </span>
                </span>
              </button>
            </li>
          ))}
        </ul>
      </div>
    </section>
  );
}
