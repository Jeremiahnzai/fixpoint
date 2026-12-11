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
