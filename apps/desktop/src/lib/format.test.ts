import { describe, expect, it } from "vitest";
import { bitRate, duration, gb, linkSpeed, percent, shortCpuName, uptime } from "./format";

describe("format", () => {
  it("formats binary gigabytes like Windows", () => {
    expect(gb(16 * 1024 ** 3)).toBe("16.0");
    expect(gb(8.25 * 1024 ** 3)).toBe("8.3");
    expect(gb(476 * 1024 ** 3)).toBe("476");
  });

  it("formats bit rates", () => {
    expect(bitRate(0)).toBe("0 bps");
    expect(bitRate(150_000)).toBe("1.2 Mbps");
    expect(bitRate(500)).toBe("4 Kbps");
    expect(bitRate(250_000_000)).toBe("2.0 Gbps");
  });

  it("formats link speeds", () => {
    expect(linkSpeed(866.7)).toBe("867 Mbps");
    expect(linkSpeed(1000)).toBe("1 Gbps");
    expect(linkSpeed(2500)).toBe("2.5 Gbps");
  });

  it("formats durations", () => {
    expect(duration(45 * 60)).toBe("45 min");
    expect(duration(3 * 3600 + 12 * 60)).toBe("3 h 12 min");
    expect(duration(7200)).toBe("2 h");
  });

  it("formats percent", () => {
    expect(percent(63.6)).toBe("64%");
  });

  it("shortens CPU names", () => {
    expect(shortCpuName("Intel(R) Core(TM) i7-8650U CPU @ 1.90GHz")).toBe("Intel Core i7-8650U");
    expect(shortCpuName("AMD Ryzen 7 5800H with Radeon Graphics")).toBe("AMD Ryzen 7 5800H with Radeon Graphics");
    expect(shortCpuName("Apple M2")).toBe("Apple M2");
  });
});

describe("uptime", () => {
  it("uses days once a day has passed", () => {
    expect(uptime(3 * 86_400 + 4 * 3600 + 720)).toBe("3 d 4 h");
    expect(uptime(2 * 86_400 + 60)).toBe("2 d");
    expect(uptime(4 * 3600 + 720)).toBe("4 h 12 min");
    expect(uptime(600)).toBe("10 min");
  });
});
