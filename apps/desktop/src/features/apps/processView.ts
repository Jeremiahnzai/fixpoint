import type { ProcessInfo, ProcessKind } from "../../lib/bindings";
import { valueOf } from "../../lib/availability";

export type SortKey = "name" | "kind" | "cpu" | "memory" | "started" | "publisher";
export type SortDir = "asc" | "desc";
export type KindFilter = "all" | "apps" | "background" | "system";

export const KIND_LABEL: Record<ProcessKind, string> = {
  foreground: "Foreground",
  background: "Background",
  system: "System",
  user: "User",
};

/** Which kinds each filter chip shows. Linux "user" processes count as background. */
const FILTER_KINDS: Record<KindFilter, readonly ProcessKind[]> = {
  all: ["foreground", "background", "system", "user"],
  apps: ["foreground"],
  background: ["background", "user"],
  system: ["system"],
};

const KIND_ORDER: Record<ProcessKind, number> = { foreground: 0, user: 1, background: 2, system: 3 };

/** Friendly name from the file's version info, else the executable name. */
export const displayName = (p: ProcessInfo): string => p.description ?? p.name;

export function matchesFilter(p: ProcessInfo, filter: KindFilter, query: string): boolean {
  return matchesNormalized(p, filter, query.trim().toLowerCase());
}

function matchesNormalized(p: ProcessInfo, filter: KindFilter, q: string): boolean {
  if (!FILTER_KINDS[filter].includes(p.kind)) return false;
  if (!q) return true;
  const publisher = valueOf(p.publisher) ?? "";
  return [p.name, p.description ?? "", publisher, String(p.pid)].some((s) => s.toLowerCase().includes(q));
}

// One collator for every comparison. `localeCompare` with options builds a new one per call,
// and with most processes tied at 0.0 % CPU nearly every comparison falls through to the name.
const COLLATOR = new Intl.Collator(undefined, { sensitivity: "base" });

function compare(a: ProcessInfo, b: ProcessInfo, key: SortKey): number {
  switch (key) {
    case "name":
      return COLLATOR.compare(displayName(a), displayName(b));
    case "kind":
      return KIND_ORDER[a.kind] - KIND_ORDER[b.kind];
    case "cpu":
      return a.cpuTenths - b.cpuTenths;
    case "memory":
      return a.memoryTenthMib - b.memoryTenthMib;
    case "started":
      return (a.startedUnixS ?? 0) - (b.startedUnixS ?? 0);
    case "publisher":
      return COLLATOR.compare(valueOf(a.publisher) ?? "￿", valueOf(b.publisher) ?? "￿");
  }
}

/** Filtered and sorted rows. Ties fall back to name then pid, so rows don't jump. */
export function visibleRows(
  rows: Iterable<ProcessInfo>,
  filter: KindFilter,
  query: string,
  key: SortKey,
  dir: SortDir,
): ProcessInfo[] {
  const sign = dir === "asc" ? 1 : -1;
  const q = query.trim().toLowerCase();
  return [...rows]
    .filter((p) => matchesNormalized(p, filter, q))
    .sort((a, b) => sign * compare(a, b, key) || compare(a, b, "name") || a.pid - b.pid);
}

export function countByFilter(rows: Iterable<ProcessInfo>): Record<KindFilter, number> {
  const counts: Record<KindFilter, number> = { all: 0, apps: 0, background: 0, system: 0 };
  for (const p of rows) {
    counts.all++;
    if (p.kind === "foreground") counts.apps++;
    else if (p.kind === "system") counts.system++;
    else counts.background++;
  }
  return counts;
}

/** Default direction when a column is first clicked: numbers high-to-low, text A–Z. */
export const defaultDir = (key: SortKey): SortDir => (key === "cpu" || key === "memory" || key === "started" ? "desc" : "asc");

export const cpuText = (tenths: number): string => `${(tenths / 10).toFixed(1)}%`;

export function memoryText(tenthMib: number): string {
  const mib = tenthMib / 10;
  return mib >= 1024 ? `${(mib / 1024).toFixed(1)} GB` : `${mib.toFixed(1)} MB`;
}

// Built once: constructing an Intl formatter per call cost ~1 ms each and dominated row renders.
const TIME = new Intl.DateTimeFormat(undefined, { hour: "2-digit", minute: "2-digit" });
const WEEKDAY = new Intl.DateTimeFormat(undefined, { weekday: "short" });
const SHORT_DATE = new Intl.DateTimeFormat(undefined, { day: "numeric", month: "short" });

/** "09:41" today, "Mon 09:41" this week, else a short date. */
export function startedText(unixS: number | null | undefined, now = Date.now()): string | null {
  if (!unixS) return null;
  const d = new Date(unixS * 1000);
  const ageDays = (now - d.getTime()) / 86_400_000;
  const time = TIME.format(d);
  if (new Date(now).toDateString() === d.toDateString()) return time;
  if (ageDays < 7) return `${WEEKDAY.format(d)} ${time}`;
  return SHORT_DATE.format(d);
}
