import { isTauri } from "@tauri-apps/api/core";
import { commands, type AppInfo } from "./bindings";

/** True inside the desktop app; false in the browser UI preview (`pnpm dev`). */
export const inDesktopApp = (): boolean => isTauri();

/** Static app/OS facts. Returns null in the browser preview, where there is no backend. */
export async function loadAppInfo(): Promise<AppInfo | null> {
  if (!inDesktopApp()) return null;
  return commands.appInfo();
}

/** Process start → now, in ms. Null in the browser preview or if not recorded. */
export async function loadStartupMs(): Promise<number | null> {
  if (!inDesktopApp()) return null;
  return commands.startupElapsedMs();
}
