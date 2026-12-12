import { describe, expect, it } from "vitest";
import type { Advice } from "../../lib/bindings";
import {
  adviceText,
  countByState,
  defaultSelection,
  featuresUsing,
  groupDevices,
  isProblem,
  stateLabel,
} from "./deviceView";
import { device, devicesReport, failingWifi } from "./fixtures";

describe("deviceView", () => {
  it("labels states, with the problem code for driver errors", () => {
    expect(stateLabel({ kind: "disabled" })).toBe("Turned off");
    expect(stateLabel({ kind: "driverError", code: 10 })).toBe("Driver error (code 10)");
  });

  it("counts by state, problems first, and leaves out empty states", () => {
    const counts = countByState([
      device(),
      device({ key: "b" }),
      device({ key: "c", state: { kind: "disabled" } }),
    ]);
    expect(counts).toEqual([
      { kind: "disabled", label: "Turned off", count: 1 },
      { kind: "ok", label: "Working", count: 2 },
    ]);
  });

  it("groups devices and can show problems only", () => {
    const devices = [
      device(),
      device({ key: "b", group: "audio", name: "Speakers", state: { kind: "driverMissing" } }),
    ];
    const all = groupDevices(devices);
    expect(all.map((g) => g.label)).toEqual(["Network", "Sound"]);
    expect(all[1]?.problems).toBe(1);
    const problems = groupDevices(devices, true);
    expect(problems.map((g) => g.group)).toEqual(["audio"]);
    expect(devices.map(isProblem)).toEqual([false, true]);
  });

  it("never words configuration advice as a driver problem", () => {
    const settings: Advice[] = [
      { kind: "reEnableDevice" },
      { kind: "changeSetting", setting: "Settings › Privacy & security › Camera" },
      { kind: "startService", service: "WLAN AutoConfig (WlanSvc)", name: "WlanSvc" },
      { kind: "checkHardware" },
      { kind: "followGuidedCheck" },
    ];
    for (const a of settings) expect(adviceText(a).toLowerCase()).not.toContain("driver");
    expect(adviceText({ kind: "installDriver" })).toContain("driver");
  });

  it("finds the features a device was judged in", () => {
    expect(featuresUsing([failingWifi()], "d0000000000000001").map((g) => g.feature)).toEqual(["wifi"]);
    expect(featuresUsing([failingWifi()], "other")).toEqual([]);
  });

  it("selects the first failing feature, else the first problem device", () => {
    expect(defaultSelection(devicesReport())).toEqual({ type: "feature", id: "wifi" });
    const noFailing = devicesReport({ features: [] });
    expect(defaultSelection(noFailing)).toEqual({ type: "device", key: "d0000000000000001" });
  });
});
