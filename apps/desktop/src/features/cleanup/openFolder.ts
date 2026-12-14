import { commands } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";

/** Opens Explorer with the item selected. Only paths FixPoint itself listed are accepted by the backend. */
export async function openFolder(path: string): Promise<boolean> {
  if (!inDesktopApp()) return false;
  return commands.openInFolder(path).catch(() => false);
}
