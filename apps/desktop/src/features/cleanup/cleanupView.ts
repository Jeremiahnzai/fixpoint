import type {
  AppInventory,
  InstalledApp,
  JunkCategory,
  LargeFile,
  LastUsedSource,
  RecycleOutcome,
  UninstallOutcome,
} from "../../lib/bindings";

const DAY_S = 86_400;
const KiB = 1024;
const MiB = KiB ** 2;
const GiB = KiB ** 3;

/** "4.1 GB", "340 MB", "12 KB" (binary units, labelled the way Windows labels them). */
export function size(bytes: number): string {
  if (bytes <= 0) return "0 KB";
  if (bytes >= GiB) return `${(bytes / GiB).toFixed(bytes >= 100 * GiB ? 0 : 1)} GB`;
  if (bytes >= MiB) return `${Math.round(bytes / MiB)} MB`;
  return `${Math.max(1, Math.round(bytes / KiB))} KB`;
}

export const appBytes = (a: InstalledApp): number | null => a.size?.bytes ?? null;

export function sumBytes<T>(items: readonly T[], pick: (t: T) => number | null): number {
  return items.reduce((n, t) => n + (pick(t) ?? 0), 0);
}

/** Days since the app was last used, or null when no source knows. */
export function ageDays(a: InstalledApp, nowS: number): number | null {
  const t = a.lastUsed?.unixS;
  return t == null ? null : Math.max(0, (nowS - t) / DAY_S);
}

/** "today", "3 days ago", "about 2 weeks ago", "about 5 months ago", "over a year ago". */
export function relativeAge(days: number): string {
  if (days < 1) return "today";
  if (days < 2) return "yesterday";
  if (days < 14) return `${Math.floor(days)} days ago`;
  if (days < 60) return `about ${Math.round(days / 7)} weeks ago`;
  if (days < 365) return `about ${Math.round(days / 30.4)} months ago`;
  const years = Math.floor(days / 365);
  return years === 1 ? "over a year ago" : `over ${years} years ago`;
}

const SOURCE: Record<LastUsedSource, string> = {
  screenTime: "from FixPoint's screen time",
  launchHistory: "from Windows launch history",
  prefetch: "from Windows Prefetch",
};

export const sourceLabel = (s: LastUsedSource): string => SOURCE[s];

/** "Last opened about 5 months ago · from Windows launch history", or "Last used: unknown". */
export function lastUsedLabel(a: InstalledApp, nowS: number): string {
  const days = ageDays(a, nowS);
  if (days === null || !a.lastUsed) return "Last used: unknown";
  return `Last opened ${relativeAge(days)} · ${sourceLabel(a.lastUsed.source)}`;
}

export type AgeTone = "recent" | "old" | "unknown";

/** The last-used chip's colour: green when recent, amber from `oldDays`, grey when unknown. */
export function ageTone(a: InstalledApp, nowS: number, oldDays: number): AgeTone {
  const days = ageDays(a, nowS);
  if (days === null) return "unknown";
  return days >= oldDays ? "old" : "recent";
}

const bySizeDesc = (x: InstalledApp, y: InstalledApp) => (appBytes(y) ?? -1) - (appBytes(x) ?? -1);

/** Not protected and known to be unopened for `days`: the Unused tab's list, largest first. */
export function unusedApps(inv: AppInventory, days: number, nowS: number): InstalledApp[] {
  return inv.apps.filter((a) => !a.protection && (ageDays(a, nowS) ?? -1) >= days).sort(bySizeDesc);
}

/** `YYYY-MM-DD` → Unix seconds, or null. */
export function dateUnixS(date: string | null | undefined): number | null {
  if (!date || !/^\d{4}-\d{2}-\d{2}$/.test(date)) return null;
  const t = Date.parse(`${date}T00:00:00Z`);
  return Number.isNaN(t) ? null : t / 1000;
}

/**
 * Not protected, no source knows when it was last used, and installed longer ago than
 * `days` (or the install date is unknown). Shown apart: no record is not proof of no use.
 */
export function noRecordApps(inv: AppInventory, days: number, nowS: number): InstalledApp[] {
  return inv.apps
    .filter((a) => {
      if (a.protection || a.lastUsed) return false;
      const installed = dateUnixS(a.installDate);
      return installed === null || nowS - installed >= days * DAY_S;
    })
    .sort(bySizeDesc);
}

/** Case-insensitive match on name or publisher. */
export function matchesQuery(a: InstalledApp, q: string): boolean {
  const needle = q.trim().toLowerCase();
  return !needle || a.name.toLowerCase().includes(needle) || (a.publisher ?? "").toLowerCase().includes(needle);
}

/** Why an app can't be ticked for uninstall, or null when it can. */
export function uninstallBlocked(a: InstalledApp): string | null {
  if (a.protection) return a.protection.reason;
  if (a.uninstall.kind === "unsupported") return a.uninstall.reason;
  return null;
}

export const needsAdmin = (a: InstalledApp): boolean => a.uninstall.kind === "supported" && a.uninstall.admin;

export type Tone = "ok" | "warn" | "crit" | "na";

export function outcomeView(o: UninstallOutcome): { tone: Tone; title: string; detail: string | null } {
  switch (o.kind) {
    case "removed":
      return { tone: "ok", title: "Removed", detail: o.restart ? "Windows asks for a restart to finish tidying up." : null };
    case "restartNeeded":
      return { tone: "warn", title: "Restart needed", detail: "The uninstaller finishes after a restart." };
    case "cancelled":
      return { tone: "na", title: "Uninstaller cancelled by user", detail: null };
    case "stillInstalled":
      return { tone: "na", title: "Still installed", detail: "The uninstaller closed, but the app is still listed. It may have been cancelled in its own window." };
    case "failed":
      return { tone: "crit", title: o.code != null ? `Failed (code ${o.code})` : "Failed", detail: o.reason };
    case "notRun":
      return { tone: "na", title: "Not started", detail: o.reason };
    case "unverified":
      return { tone: "warn", title: "Finished, not verified", detail: o.reason };
  }
}

export function recycleView(o: RecycleOutcome): { ok: boolean; text: string } {
  switch (o.kind) {
    case "recycled":
      return { ok: true, text: "In the Recycle Bin" };
    case "missing":
      return { ok: true, text: "Already gone" };
    case "declined":
      return { ok: false, text: "Left alone: too big for the Recycle Bin, and permanent deletion was declined" };
    case "failed":
      return { ok: false, text: o.reason };
  }
}

/** Measured junk bytes; categories that couldn't be measured add nothing (never guessed). */
export const junkBytes = (c: JunkCategory): number | null => (c.size.kind === "value" ? c.size.data : null);

const HALF_YEAR_S = 182 * DAY_S;

export interface LargeFilter {
  installers: boolean;
  old: boolean;
}

export function filterLarge(files: readonly LargeFile[], f: LargeFilter, nowS: number): LargeFile[] {
  return files.filter(
    (x) =>
      (!f.installers || (x.kind === "installer" && x.root === "downloads")) &&
      (!f.old || (x.modifiedUnixS != null && nowS - x.modifiedUnixS >= HALF_YEAR_S)),
  );
}

export const nowS = (): number => Date.now() / 1000;
