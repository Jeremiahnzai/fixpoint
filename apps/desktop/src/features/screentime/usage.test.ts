import { describe, expect, it } from "vitest";
import { topApps } from "./UsageBars";
import { appLabel, usageDuration } from "./usageStore";

describe("usage helpers", () => {
  it("formats short and long durations honestly", () => {
    expect(usageDuration(5)).toBe("< 1 min");
    expect(usageDuration(60)).toBe("1 min");
    expect(usageDuration(3600)).toBe("1 h");
    expect(usageDuration(5430)).toBe("1 h 31 min");
  });

  it("strips .exe for display", () => {
    expect(appLabel("Code.EXE")).toBe("Code");
    expect(appLabel("firefox")).toBe("firefox");
  });

  it("ranks apps and folds the tail into Other", () => {
    const apps = [
      { exe: "a.exe", seconds: 10 },
      { exe: "b.exe", seconds: 30 },
      { exe: "c.exe", seconds: 20 },
      { exe: "d.exe", seconds: 5 },
    ];
    expect(topApps(apps, 5).map((a) => a.exe)).toEqual(["b.exe", "c.exe", "a.exe", "d.exe"]);
    expect(topApps(apps, 3)).toEqual([
      { exe: "b.exe", seconds: 30 },
      { exe: "c.exe", seconds: 20 },
      { exe: "Other apps", seconds: 15 },
    ]);
  });
});
