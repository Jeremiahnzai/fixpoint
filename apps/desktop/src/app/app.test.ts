import { describe, expect, it } from "vitest";
import { findRoute, NAV_ROUTES } from "./routes";
import { pathFromHash } from "./router";
import { resolveTheme } from "./theme";
import { unavailableReason, valueOf } from "../lib/availability";

describe("routes", () => {
  it("has exactly the product routes from §7.3 plus Cleanup and Wi-Fi Radar, in order", () => {
    expect(NAV_ROUTES.map((r) => r.title)).toEqual([
      "Overview",
      "Diagnostics",
      "Apps & Screen Time",
      "Cleanup & Unused Apps",
      "Drivers & Devices",
      "Wi-Fi Radar",
      "Repair Centre",
      "Reports",
      "Settings",
    ]);
  });

  it("falls back to Overview for unknown paths", () => {
    expect(findRoute("/nope").title).toBe("Overview");
    expect(findRoute("/settings").title).toBe("Settings");
  });

  it("parses hashes", () => {
    expect(pathFromHash("#/apps")).toBe("/apps");
    expect(pathFromHash("")).toBe("/");
    expect(pathFromHash("#main")).toBe("/");
  });
});

describe("theme", () => {
  it("resolves system preference", () => {
    expect(resolveTheme("system", true)).toBe("dark");
    expect(resolveTheme("system", false)).toBe("light");
    expect(resolveTheme("light", true)).toBe("light");
  });
});

describe("availability", () => {
  it("never turns unknown into 0", () => {
    expect(valueOf({ kind: "notSupported", data: { reason: "x" } })).toBeNull();
    expect(valueOf({ kind: "value", data: 0 })).toBe(0);
    expect(unavailableReason({ kind: "permissionRequired" })).toBe("Requires administrator");
    expect(unavailableReason({ kind: "value", data: 1 })).toBeNull();
  });
});
