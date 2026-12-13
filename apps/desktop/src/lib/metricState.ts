import type { Tone } from "./status";

/**
 * What a live reading means, in a word and a colour. The limits mirror the engine's own
 * (crates/fp-engine/engine.toml), so a card never looks calm while a scan would flag it, and
 * a critical value is never drawn in the calm accent colour.
 */
export interface MetricState {
  tone: Tone;
  label: string;
}

const GiB = 1024 ** 3;

/** True when at least `ratio` of the last `window` samples are at or above `threshold`. */
export function sustained(values: readonly number[], threshold: number, window: number, ratio = 0.6): boolean {
  const recent = values.slice(-window);
  // Too little data can't tell a spike from sustained load (engine: cpu.min_window_s).
  if (recent.length < Math.min(window, 10)) return false;
  return recent.filter((v) => v >= threshold).length / recent.length >= ratio;
}

const mean = (values: readonly number[]) => values.reduce((n, v) => n + v, 0) / Math.max(values.length, 1);

/** CPU from its recent history (percent). Sustained above 80 % is "High" (amber), above 95 % "Very high" (red). */
export function cpuState(history: readonly number[]): MetricState {
  if (sustained(history, 95, 30)) return { tone: "crit", label: "Very high" };
  if (sustained(history, 80, 30)) return { tone: "warn", label: "High" };
  const recent = history.slice(-5);
  if (recent.length > 0 && mean(recent) >= 50) return { tone: "accent", label: "Busy" };
  return { tone: "ok", label: "Normal" };
}

/** Memory from the share in use: engine memory.threshold_percent 90, high_percent 95. */
export function memoryState(usedFractions: readonly number[]): MetricState {
  if (sustained(usedFractions, 0.95, 8)) return { tone: "crit", label: "Very high" };
  if (sustained(usedFractions, 0.9, 8)) return { tone: "warn", label: "High" };
  const last = usedFractions.at(-1);
  if (last !== undefined && last >= 0.75) return { tone: "accent", label: "Busy" };
  return { tone: "ok", label: "Normal" };
}

/**
 * Free space on the system drive, judged like the engine's [space] rule: a drive is low only when
 * both its share and its size of free space are small, so big and small drives are treated fairly.
 */
export function storageState(freeBytes: number, totalBytes: number): MetricState {
  const freePct = totalBytes > 0 ? (freeBytes / totalBytes) * 100 : 100;
  const freeGb = freeBytes / GiB;
  if (freeGb < 1 || (freePct < 5 && freeGb < 10)) return { tone: "crit", label: "Critically low space" };
  if (freePct < 10 && freeGb < 25) return { tone: "warn", label: "Low space" };
  return { tone: "ok", label: "Plenty of space" };
}

/**
 * Battery: the worse of charge and wear. Under 80 % of design capacity a battery is worn (amber),
 * under 50 % badly worn (red). A low charge only matters while it's not charging.
 */
export function batteryState(charge: { percent: number | null; charging: boolean } | null, healthPercent: number | null): MetricState {
  if (charge?.percent != null && !charge.charging) {
    if (charge.percent <= 5) return { tone: "crit", label: "Very low charge" };
    if (charge.percent <= 10) return { tone: "warn", label: "Low charge" };
  }
  if (healthPercent != null) {
    const h = Math.round(healthPercent);
    if (healthPercent < 50) return { tone: "crit", label: `Worn · health ${h}%` };
    if (healthPercent < 80) return { tone: "warn", label: `Worn · health ${h}%` };
    return { tone: "ok", label: `Health ${h}%` };
  }
  if (charge?.charging) return { tone: "ok", label: "Charging" };
  return { tone: "ok", label: "Normal" };
}
