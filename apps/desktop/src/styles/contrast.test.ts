// @vitest-environment node
import { describe, expect, it } from "vitest";
import { readFileSync } from "node:fs";
import { contrastRatio, oklchToSrgb, over, parseOklch, type Rgb } from "../lib/color";

type Theme = Record<string, string>;

const tokensCss = readFileSync(new URL("./tokens.css", import.meta.url), "utf8");

/** Pull `--name: value` pairs out of the dark and light blocks of tokens.css. */
function parseThemes(css: string): { dark: Theme; light: Theme } {
  const themes = { dark: {} as Theme, light: {} as Theme };
  for (const [, selector, body] of css.matchAll(/(:root[^{]*)\{([^}]*)\}/g)) {
    if (!selector || !body) continue;
    const target = selector.includes("light") ? themes.light : selector.includes("dark") ? themes.dark : null;
    if (!target) continue;
    for (const [, name, value] of body.matchAll(/--([\w-]+):\s*([^;]+);/g)) {
      if (name && value) target[name] = value.trim();
    }
  }
  return themes;
}

function solid(theme: Theme, name: string): Rgb {
  const c = parseOklch(theme[name] ?? "");
  if (!c) throw new Error(`token --${name} is missing or not OKLCH`);
  if (c.alpha !== 1) throw new Error(`token --${name} must be opaque to be used as a base`);
  return oklchToSrgb(c);
}

function translucentOver(theme: Theme, name: string, base: string): Rgb {
  const c = parseOklch(theme[name] ?? "");
  if (!c) throw new Error(`token --${name} is missing`);
  return over(oklchToSrgb({ ...c, alpha: 1 }), c.alpha, solid(theme, base));
}

const TEXT_TOKENS = ["text", "text-muted", "text-faint", "accent", "ok", "warn", "crit", "na"];
const BACKGROUNDS = ["bg", "sidebar", "surface-1", "surface-2"];
const AA = 4.5;

const themes = parseThemes(tokensCss);

describe.each(Object.entries(themes))("%s theme tokens", (_name, theme) => {
  it("defines every token the UI uses", () => {
    for (const t of [...TEXT_TOKENS, ...BACKGROUNDS, "accent-soft", "accent-fg", "border"]) {
      expect(theme[t], `--${t}`).toBeDefined();
    }
  });

  const pairs: [string, string][] = TEXT_TOKENS.flatMap((fg) => BACKGROUNDS.map((bg): [string, string] => [fg, bg]));
  it.each(pairs)("--%s on --%s meets WCAG AA", (fg, bg) => {
    expect(contrastRatio(solid(theme, fg), solid(theme, bg))).toBeGreaterThanOrEqual(AA);
  });

  // The active sidebar item puts text on --accent-soft over the sidebar surface.
  it.each(["text", "text-muted", "accent"])("--%s on --accent-soft (active nav) meets AA", (fg) => {
    for (const base of ["sidebar", "surface-1"]) {
      expect(contrastRatio(solid(theme, fg), translucentOver(theme, "accent-soft", base))).toBeGreaterThanOrEqual(AA);
    }
  });

  it("--accent-fg on --accent (primary buttons) meets AA", () => {
    expect(contrastRatio(solid(theme, "accent-fg"), solid(theme, "accent"))).toBeGreaterThanOrEqual(AA);
  });

  // Wi-Fi Radar swaps --accent for --radar, so it must pass everything --accent passes.
  it.each(BACKGROUNDS)("--radar on --%s meets AA", (bg) => {
    expect(contrastRatio(solid(theme, "radar"), solid(theme, bg))).toBeGreaterThanOrEqual(AA);
  });
  it("--accent-fg on --radar (primary buttons on Wi-Fi Radar) meets AA", () => {
    expect(contrastRatio(solid(theme, "accent-fg"), solid(theme, "radar"))).toBeGreaterThanOrEqual(AA);
  });
  it.each(["text", "text-muted", "radar"])("--%s on --radar-soft meets AA", (fg) => {
    for (const base of ["sidebar", "surface-1"]) {
      expect(contrastRatio(solid(theme, fg), translucentOver(theme, "radar-soft", base))).toBeGreaterThanOrEqual(AA);
    }
  });

  // Signal colours are graphics (bars, dots), always next to a text label: WCAG 1.4.11 asks 3:1.
  const SIGNALS = ["sig-excellent", "sig-good", "sig-fair", "sig-weak"];
  it.each(SIGNALS.flatMap((sig) => ["surface-1", "surface-2"].map((bg): [string, string] => [sig, bg])))(
    "--%s on --%s meets 3:1 for graphics",
    (sig, bg) => {
      expect(contrastRatio(solid(theme, sig), solid(theme, bg))).toBeGreaterThanOrEqual(3);
    },
  );
});

describe("contrast maths", () => {
  it("matches the WCAG reference values for black and white", () => {
    expect(contrastRatio([0, 0, 0], [1, 1, 1])).toBeCloseTo(21, 5);
    expect(contrastRatio([1, 1, 1], [1, 1, 1])).toBeCloseTo(1, 5);
  });

  it("parses both themes", () => {
    expect(Object.keys(themes.dark).length).toBeGreaterThan(10);
    expect(Object.keys(themes.light).length).toBeGreaterThan(10);
  });
});
