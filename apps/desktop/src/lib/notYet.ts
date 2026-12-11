/**
 * Why a control is disabled in this build. Every disabled button shows one of these
 * in a tooltip, so nothing in the UI silently does nothing.
 */
export const NOT_YET = {
  scan: "Scanning isn't available in this build yet. The diagnostics engine comes in a later update.",
  live: "Live readings aren't available in this build yet.",
  repair: "Repairs aren't available in this build yet.",
  processes: "The running-apps list isn't available in this build yet.",
  tracking: "Screen-time tracking isn't available in this build yet.",
  devices: "Device and driver checks aren't available in this build yet.",
  export: "There's no report to export yet. Reports are built from a scan.",
  logs: "Logging isn't available in this build yet.",
  network: "Driver lookups aren't available in this build yet.",
} as const;
