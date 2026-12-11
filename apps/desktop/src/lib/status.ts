import type { Category, Grade, Severity } from "./bindings";

/** Status tones map 1:1 to colour tokens. Colour is never the only signal: always pair with text. */
export type Tone = "ok" | "warn" | "crit" | "na" | "accent";

export const GRADE_LABEL: Record<Grade, string> = {
  healthy: "Healthy",
  attention: "Attention",
  critical: "Critical",
};

export const gradeLabel = (g: Grade | null): string => (g ? GRADE_LABEL[g] : "Not scanned");

export function gradeTone(g: Grade | null): Tone {
  if (g === "healthy") return "ok";
  if (g === "attention") return "warn";
  if (g === "critical") return "crit";
  return "na";
}

export const SEVERITY_LABEL: Record<Severity, string> = {
  info: "Info",
  low: "Low",
  medium: "Medium",
  high: "High",
  critical: "Critical",
};

export const SEVERITY_TONE: Record<Severity, Tone> = {
  info: "accent",
  low: "na",
  medium: "warn",
  high: "crit",
  critical: "crit",
};

/** `null` arrives when the engine's value isn't a finite number (serde writes NaN as null). */
export function confidenceLabel(c: number | null): "High" | "Medium" | "Low" | "Unknown" {
  if (c === null || !Number.isFinite(c)) return "Unknown";
  if (c >= 0.75) return "High";
  if (c >= 0.45) return "Medium";
  return "Low";
}

export const CATEGORY_LABEL: Record<Category, string> = {
  performance: "Performance",
  storage: "Storage",
  memory: "Memory",
  cpuGpu: "CPU & GPU",
  power: "Power",
  driversDevices: "Drivers & devices",
  securityPosture: "Security settings",
};

export const ALL_CATEGORIES = Object.keys(CATEGORY_LABEL) as Category[];

/** Background/text utility classes per tone (kept literal so Tailwind can see them). */
export const TONE_BG: Record<Tone, string> = {
  ok: "bg-ok",
  warn: "bg-warn",
  crit: "bg-crit",
  na: "bg-na",
  accent: "bg-accent",
};

export const TONE_TEXT: Record<Tone, string> = {
  ok: "text-ok",
  warn: "text-warn",
  crit: "text-crit",
  na: "text-na",
  accent: "text-accent",
};

/** Colour for a fill level, like Explorer's drive bar: red when nearly full. `inverse` for battery (low is bad). */
export function levelTone(fraction: number, inverse = false): Tone {
  const bad = inverse ? 1 - fraction : fraction;
  if (bad >= 0.95) return "crit";
  if (bad >= 0.9) return "warn";
  return "accent";
}
