import { useEffect } from "react";
import { create } from "zustand";
import { commands, type ProcessInfo, type ProcessMessage } from "../../lib/bindings";
import { sharedStream } from "../../lib/sharedStream";

export type ProcessStatus = "idle" | "connecting" | "live" | "preview" | "error";

interface ProcessState {
  status: ProcessStatus;
  /** Last read error. Rows from before it stay visible. */
  error: string | null;
  rows: ReadonlyMap<number, ProcessInfo>;
  /** `performance.now()` when the latest message arrived, to time the table's render. */
  receivedAt: number;
}

const EMPTY: ProcessState = { status: "idle", error: null, rows: new Map(), receivedAt: 0 };

export const useProcesses = create<ProcessState>(() => EMPTY);

/** Fold one stream message into the state: snapshots replace, diffs patch. */
export function applyProcessMessage(state: ProcessState, msg: ProcessMessage, now = 0): ProcessState {
  switch (msg.kind) {
    case "snapshot":
      return {
        status: msg.complete ? "live" : "connecting",
        error: null,
        rows: new Map(msg.processes.map((p) => [p.pid, p])),
        receivedAt: now,
      };
    case "diff": {
      const rows = new Map(state.rows);
      for (const pid of msg.removed) rows.delete(pid);
      for (const p of msg.upserts) rows.set(p.pid, p);
      return { status: "live", error: null, rows, receivedAt: now };
    }
    case "error":
      return { ...state, status: state.rows.size > 0 ? "live" : "error", error: msg.message };
  }
}

const acquire = sharedStream<ProcessMessage>({
  subscribe: (channel) => commands.subscribeProcesses(channel),
  unsubscribe: (id) => commands.unsubscribeProcesses(id),
  onMessage: (msg) => useProcesses.setState((s) => applyProcessMessage(s, msg, performance.now())),
  onStart: () => useProcesses.setState((s) => ({ status: s.rows.size > 0 ? s.status : "connecting" })),
  onPreview: () => useProcesses.setState({ ...EMPTY, status: "preview" }),
  onError: (error) => useProcesses.setState({ status: "error", error }),
  onStop: () => useProcesses.setState((s) => ({ status: s.status === "preview" ? "preview" : "idle" })),
});

/** Keep the process stream running while the calling component is mounted. */
export function useProcessSubscription() {
  useEffect(() => acquire(), []);
}
