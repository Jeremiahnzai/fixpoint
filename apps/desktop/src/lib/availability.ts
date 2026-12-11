import type { Availability } from "./bindings";

/** The value, or null. Never coerces "unknown" to 0 (H8). */
export function valueOf<T>(a: Availability<T>): T | null {
  return a.kind === "value" ? a.data : null;
}

/** Human-readable reason a reading is unavailable. */
export function unavailableReason<T>(a: Availability<T>): string | null {
  switch (a.kind) {
    case "value":
      return null;
    case "notSupported":
      return a.data.reason;
    case "permissionRequired":
      return "Requires administrator";
    case "error":
      return `Couldn't read this value: ${a.data}`;
  }
}

export const NOT_AVAILABLE_LABEL = "Not available on this device";

/** Transform the value, keeping the unavailable reason as is. */
export function mapAvailability<T, U>(a: Availability<T>, f: (v: T) => U): Availability<U> {
  return a.kind === "value" ? { kind: "value", data: f(a.data) } : a;
}

export const notSupported = (reason: string): Availability<never> => ({ kind: "notSupported", data: { reason } });

export const INVALID_NUMBER = "The system reported a value that isn't a number";

/**
 * Rust `f64` fields arrive as `number | null`: serde writes NaN and ±∞ as `null`.
 * Picks a numeric field and turns `null` into an error reading, never 0 (H8).
 */
export function numberField<T>(a: Availability<T>, pick: (v: T) => number | null): Availability<number> {
  if (a.kind !== "value") return a;
  const n = pick(a.data);
  return n === null ? { kind: "error", data: INVALID_NUMBER } : { kind: "value", data: n };
}
