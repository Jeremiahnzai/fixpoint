import { describe, expect, it } from "vitest";
import { levelTone } from "./status";

describe("levelTone", () => {
  it("warns as a drive fills up, like Explorer's drive bar", () => {
    expect(levelTone(0.5)).toBe("accent");
    expect(levelTone(0.9)).toBe("warn");
    expect(levelTone(0.98)).toBe("crit");
  });

  it("inverts for battery, where low is bad", () => {
    expect(levelTone(0.63, true)).toBe("accent");
    expect(levelTone(0.08, true)).toBe("warn");
    expect(levelTone(0.04, true)).toBe("crit");
  });
});
