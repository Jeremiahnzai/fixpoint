import type { SignalQuality } from "../../../lib/bindings";

/** An sRGB colour, each channel 0–1. */
export type Rgb = [number, number, number];

export interface RadarPalette {
  quality: Record<SignalQuality, Rgb>;
  radar: Rgb;
  text: Rgb;
  muted: Rgb;
  faint: Rgb;
  border: Rgb;
  surface: Rgb;
  dark: boolean;
}

const TOKENS = {
  excellent: "--sig-excellent",
  good: "--sig-good",
  fair: "--sig-fair",
  weak: "--sig-weak",
  radar: "--radar",
  text: "--text",
  muted: "--text-muted",
  faint: "--text-faint",
  border: "--border-strong",
  surface: "--surface-1",
} as const;

/** Close to the dark theme, for when the tokens can't be read. */
const FALLBACK: Record<keyof typeof TOKENS, Rgb> = {
  excellent: [0.29, 0.82, 0.53],
  good: [0.31, 0.66, 0.95],
  fair: [0.95, 0.76, 0.27],
  weak: [0.95, 0.4, 0.37],
  radar: [0.3, 0.82, 0.65],
  text: [0.93, 0.94, 0.95],
  muted: [0.66, 0.68, 0.71],
  faint: [0.5, 0.52, 0.55],
  border: [0.3, 0.32, 0.35],
  surface: [0.1, 0.11, 0.12],
};

/**
 * The theme's colours as sRGB, so the 3D scene matches the page. The tokens are OKLCH, which
 * three.js can't parse: a 1×1 canvas converts them.
 */
export function readPalette(el: Element): RadarPalette {
  const style = getComputedStyle(el);
  const ctx = typeof document !== "undefined" ? document.createElement("canvas").getContext("2d", { willReadFrequently: true }) : null;
  const read = (name: keyof typeof TOKENS): Rgb => {
    const value = style.getPropertyValue(TOKENS[name]).trim();
    if (!ctx || !value) return FALLBACK[name];
    ctx.clearRect(0, 0, 1, 1);
    ctx.fillStyle = "#000";
    ctx.fillStyle = value;
    ctx.fillRect(0, 0, 1, 1);
    const [r = 0, g = 0, b = 0] = ctx.getImageData(0, 0, 1, 1).data;
    return [r / 255, g / 255, b / 255];
  };
  const surface = read("surface");
  return {
    quality: { excellent: read("excellent"), good: read("good"), fair: read("fair"), weak: read("weak") },
    radar: read("radar"),
    text: read("text"),
    muted: read("muted"),
    faint: read("faint"),
    border: read("border"),
    surface,
    dark: 0.2126 * surface[0] + 0.7152 * surface[1] + 0.0722 * surface[2] < 0.5,
  };
}
