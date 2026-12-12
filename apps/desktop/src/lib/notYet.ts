/**
 * Why a control is disabled in this build. Every disabled button shows one of these
 * in a tooltip, so nothing in the UI silently does nothing.
 */
export const NOT_YET = {
  desktopOnly: "Only available in the FixPoint app, not in a browser preview.",
  repair: "Repairs aren't available in this build yet.",
  devices: "Device and driver checks aren't available in this build yet.",
  logs: "Logging isn't available in this build yet.",
  network: "Driver lookups aren't available in this build yet.",
} as const;
