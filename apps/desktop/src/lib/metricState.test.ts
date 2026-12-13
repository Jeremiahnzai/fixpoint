import { describe, expect, it } from "vitest";
import { batteryState, cpuState, memoryState, storageState, sustained } from "./metricState";

const GiB = 1024 ** 3;
const fill = (n: number, v: number) => Array.from({ length: n }, () => v);

describe("sustained", () => {
  it("needs enough samples to call anything sustained", () => {
    expect(sustained(fill(5, 99), 80, 30)).toBe(false);
    expect(sustained(fill(30, 99), 80, 30)).toBe(true);
  });
  it("ignores a short spike", () => {
    expect(sustained([...fill(25, 10), ...fill(5, 99)], 80, 30)).toBe(false);
  });
});

describe("cpuState", () => {
  it("turns amber above 80 % sustained and red above 95 %", () => {
    expect(cpuState(fill(30, 12))).toEqual({ tone: "ok", label: "Normal" });
    expect(cpuState(fill(30, 60)).label).toBe("Busy");
    expect(cpuState(fill(30, 85))).toEqual({ tone: "warn", label: "High" });
    expect(cpuState(fill(30, 98)).tone).toBe("crit");
  });
});

describe("memoryState", () => {
  it("follows the engine's 90 / 95 % limits", () => {
    expect(memoryState(fill(10, 0.5)).tone).toBe("ok");
    expect(memoryState(fill(10, 0.8)).label).toBe("Busy");
    expect(memoryState(fill(10, 0.92)).tone).toBe("warn");
    expect(memoryState(fill(10, 0.97)).tone).toBe("crit");
  });
});

describe("storageState", () => {
  it("calls a 99 % full drive critically low, never calm", () => {
    expect(storageState(3.2 * GiB, 476 * GiB)).toEqual({ tone: "crit", label: "Critically low space" });
  });
  it("needs both a small share and a small size before warning", () => {
    expect(storageState(40 * GiB, 476 * GiB).tone).toBe("ok"); // 8 % but 40 GB
    expect(storageState(20 * GiB, 476 * GiB).tone).toBe("warn");
    expect(storageState(0.5 * GiB, 8 * GiB).tone).toBe("crit"); // under 1 GB
    expect(storageState(120 * GiB, 476 * GiB).tone).toBe("ok");
  });
});

describe("batteryState", () => {
  it("shows a 64 % health battery as worn (amber) with the number", () => {
    expect(batteryState({ percent: 80, charging: false }, 64)).toEqual({ tone: "warn", label: "Worn · health 64%" });
  });
  it("puts a low charge first while discharging", () => {
    expect(batteryState({ percent: 4, charging: false }, 95).tone).toBe("crit");
    expect(batteryState({ percent: 4, charging: true }, 95)).toEqual({ tone: "ok", label: "Health 95%" });
  });
});
