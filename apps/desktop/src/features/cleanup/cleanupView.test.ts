import { describe, expect, it } from "vitest";
import {
  ageTone,
  dateUnixS,
  filterLarge,
  lastUsedLabel,
  matchesQuery,
  noRecordApps,
  outcomeView,
  recycleView,
  relativeAge,
  size,
  uninstallBlocked,
  unusedApps,
} from "./cleanupView";
import { app, inventory, largeFiles, NOW_S } from "./fixtures";

const DAY_S = 86_400;

describe("size", () => {
  it("labels bytes the way Windows does, and never shows 0 as 1 KB", () => {
    expect(size(0)).toBe("0 KB");
    expect(size(300)).toBe("1 KB");
    expect(size(340 * 1024 ** 2)).toBe("340 MB");
    expect(size(4.1 * 1024 ** 3)).toBe("4.1 GB");
    expect(size(250 * 1024 ** 3)).toBe("250 GB");
  });
});

describe("last used", () => {
  it("says where the date came from, or that nobody knows", () => {
    expect(lastUsedLabel(app({ lastUsed: { unixS: NOW_S - 150 * DAY_S, source: "launchHistory", launches: 2 } }), NOW_S)).toBe(
      "Last opened about 5 months ago · from Windows launch history",
    );
    expect(lastUsedLabel(app({ lastUsed: null }), NOW_S)).toBe("Last used: unknown");
    expect(lastUsedLabel(app({ lastUsed: { unixS: null, source: "prefetch", launches: null } }), NOW_S)).toBe("Last used: unknown");
  });

  it("words ages plainly", () => {
    expect(relativeAge(0.2)).toBe("today");
    expect(relativeAge(1.5)).toBe("yesterday");
    expect(relativeAge(9)).toBe("9 days ago");
    expect(relativeAge(30)).toBe("about 4 weeks ago");
    expect(relativeAge(400)).toBe("over a year ago");
    expect(relativeAge(800)).toBe("over 2 years ago");
  });

  it("colours the chip by age: green recent, amber from the threshold, grey unknown", () => {
    expect(ageTone(app({ lastUsed: { unixS: NOW_S - 3 * DAY_S, source: "screenTime", launches: null } }), NOW_S, 90)).toBe("recent");
    expect(ageTone(app(), NOW_S, 90)).toBe("old");
    expect(ageTone(app({ lastUsed: null }), NOW_S, 90)).toBe("unknown");
  });
});

describe("unused apps", () => {
  it("lists unprotected apps opened before the threshold, largest first", () => {
    const names = unusedApps(inventory(), 90, NOW_S).map((a) => a.name);
    expect(names).toEqual(["Racer 2", "Contoso Studio"]);
    expect(unusedApps(inventory(), 180, NOW_S).map((a) => a.name)).toEqual(["Racer 2"]);
  });

  it("never counts an app with no record of use as unused; those are listed apart", () => {
    expect(unusedApps(inventory(), 30, NOW_S).map((a) => a.name)).not.toContain("HP Documentation");
    expect(noRecordApps(inventory(), 90, NOW_S).map((a) => a.name)).toEqual(["HP Documentation"]);
  });

  it("keeps recently installed apps out of the no-record group", () => {
    const fresh = app({ id: "new", name: "Fresh", lastUsed: null, installDate: "2025-12-01" });
    expect(noRecordApps(inventory([fresh]), 90, NOW_S)).toEqual([]);
    expect(dateUnixS("2025-12-01")).toBe(Date.UTC(2025, 11, 1) / 1000);
    expect(dateUnixS("12/01/2025")).toBeNull();
  });
});

describe("uninstall gating", () => {
  it("explains why protected or unsupported apps can't be ticked", () => {
    const vc = inventory().apps.find((a) => a.protection?.kind === "runtime");
    expect(vc && uninstallBlocked(vc)).toMatch(/Other apps need this/);
    expect(uninstallBlocked(app({ uninstall: { kind: "unsupported", reason: "No uninstaller is registered." } }))).toBe("No uninstaller is registered.");
    expect(uninstallBlocked(app())).toBeNull();
  });

  it("searches name and publisher", () => {
    expect(matchesQuery(app(), "contoso ltd")).toBe(true);
    expect(matchesQuery(app(), "  ")).toBe(true);
    expect(matchesQuery(app(), "racer")).toBe(false);
  });
});

describe("outcomes", () => {
  it("only says Removed for a verified removal", () => {
    expect(outcomeView({ kind: "removed", restart: false })).toMatchObject({ tone: "ok", title: "Removed" });
    expect(outcomeView({ kind: "cancelled" }).title).toBe("Uninstaller cancelled by user");
    expect(outcomeView({ kind: "failed", code: 1603, reason: "A fatal error happened during installation." })).toMatchObject({
      tone: "crit",
      title: "Failed (code 1603)",
    });
    expect(outcomeView({ kind: "restartNeeded" }).title).toBe("Restart needed");
    expect(outcomeView({ kind: "stillInstalled" }).tone).toBe("na");
  });

  it("explains recycle results", () => {
    expect(recycleView({ kind: "recycled" }).ok).toBe(true);
    expect(recycleView({ kind: "failed", reason: "In use" })).toEqual({ ok: false, text: "In use" });
  });
});

describe("large-file filters", () => {
  it("narrows to installers in Downloads and to files older than six months", () => {
    const files = largeFiles();
    expect(filterLarge(files, { installers: true, old: false }, NOW_S).map((f) => f.name)).toEqual(["setup-old.exe"]);
    expect(filterLarge(files, { installers: false, old: true }, NOW_S).map((f) => f.name)).toEqual(["setup-old.exe", "test.vhdx"]);
    expect(filterLarge(files, { installers: false, old: false }, NOW_S)).toHaveLength(3);
  });
});
