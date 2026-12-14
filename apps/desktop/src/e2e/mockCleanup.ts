// The Cleanup & Unused Apps commands for the mocked backend (see mockBackend.ts).
import type { CleanMessage, CleanResult, InstalledApp, JunkKind, LargeScanMessage, UninstallMessage } from "../lib/bindings";
import { inventory, junkReport, largeFiles, NOW_S } from "../features/cleanup/fixtures";

interface Sink<T> {
  onmessage: (m: T) => void;
}

const GiB = 1024 ** 3;
const value = <T,>(data: T) => ({ kind: "value", data }) as const;
let freeBytes = 4.3 * GiB;
const space = () => ({ mount: "C:", totalBytes: 237 * GiB, freeBytes });

/** Fixture times are fixed; shift them so ages read the same against the real clock. */
const shift = Date.now() / 1000 - NOW_S;
const live = (a: InstalledApp): InstalledApp => (a.lastUsed?.unixS != null ? { ...a, lastUsed: { ...a.lastUsed, unixS: a.lastUsed.unixS + shift } } : a);
let apps = inventory().apps.map(live);

function cleaned(freed: number): CleanResult {
  const before = space();
  freeBytes += freed;
  return { before: value(before), after: value(space()), freedBytes: freed, skippedInUse: 3, notes: [] };
}

/** Returns the command's answer, or undefined when it isn't a Cleanup command. */
export function cleanupCommand(cmd: string, args: Record<string, unknown>): unknown {
  const ch = args.onMessage as Sink<unknown> | undefined;
  switch (cmd) {
    case "cleanup_apps":
      return value(inventory(apps));
    case "cleanup_space":
      return value(space());
    case "junk_report":
      return junkReport({ space: value(space()) });
    case "scan_large_files": {
      const files = largeFiles().map((f) => (f.modifiedUnixS != null ? { ...f, modifiedUnixS: f.modifiedUnixS + shift } : f));
      window.setTimeout(() => (ch as Sink<LargeScanMessage>).onmessage({ kind: "finished", files, scanned: 18_204, skipped: [], cancelled: false }), 300);
      return true;
    }
    case "clean_junk": {
      const sink = ch as Sink<CleanMessage>;
      for (const k of args.kinds as JunkKind[]) sink.onmessage({ kind: "category", category: k, state: "done", detail: null });
      window.setTimeout(() => sink.onmessage({ kind: "finished", result: cleaned(2.2 * GiB) }), 200);
      return true;
    }
    case "empty_recycle_bin":
      return cleaned(2.1 * GiB);
    case "start_uninstall": {
      const sink = ch as Sink<UninstallMessage>;
      const ids = args.ids as string[];
      window.setTimeout(() => {
        for (const id of ids) {
          sink.onmessage({ kind: "app", id, state: "running" });
          sink.onmessage({ kind: "done", id, outcome: { kind: "removed", restart: false }, leftovers: [] });
        }
        apps = apps.filter((a) => !ids.includes(a.id));
        freeBytes += 2 * GiB;
        sink.onmessage({ kind: "finished", cancelled: false });
      }, 200);
      return true;
    }
    case "answer_uninstall":
    case "cancel_uninstall":
    case "cancel_large_scan":
    case "open_in_folder":
      return true;
    case "recycle_paths":
      return (args.paths as string[]).map((path) => ({ path, outcome: { kind: "recycled" } }));
    default:
      return undefined;
  }
}
