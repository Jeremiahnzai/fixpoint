import { useEffect } from "react";
import { create } from "zustand";
import { commands, type LiveMessage, type MetricsSample } from "../../lib/bindings";
import { sharedStream } from "../../lib/sharedStream";

/** Points kept for sparklines: 60 samples at 1 Hz (§7.4). */
export const SPARK_POINTS = 60;

export type LiveStatus = "idle" | "connecting" | "live" | "preview" | "error";

interface LiveState {
  status: LiveStatus;
  error: string | null;
  latest: MetricsSample | null;
  cpu: number[];
  memoryUsed: number[];
}

const EMPTY: LiveState = { status: "idle", error: null, latest: null, cpu: [], memoryUsed: [] };

export const useLive = create<LiveState>(() => EMPTY);

/** Fold samples into the store. Unavailable or non-numeric readings are skipped, never charted as 0 (H8). */
export function applySamples(state: LiveState, samples: readonly MetricsSample[], reset: boolean): LiveState {
  let cpu = reset ? [] : state.cpu;
  let memoryUsed = reset ? [] : state.memoryUsed;
  for (const s of samples) {
    if (s.cpuPercent.kind === "value" && s.cpuPercent.data !== null) cpu = [...cpu, s.cpuPercent.data].slice(-SPARK_POINTS);
    if (s.memory.kind === "value" && s.memory.data.usedBytes !== null) memoryUsed = [...memoryUsed, s.memory.data.usedBytes].slice(-SPARK_POINTS);
  }
  const latest = samples.length > 0 ? (samples[samples.length - 1] ?? null) : reset ? null : state.latest;
  return { ...state, status: "live", error: null, latest, cpu, memoryUsed };
}

const acquire = sharedStream<LiveMessage>({
  subscribe: (channel) => commands.subscribeLive(channel),
  unsubscribe: (id) => commands.unsubscribeLive(id),
  onMessage: (msg) =>
    useLive.setState((s) =>
      msg.kind === "backlog" ? applySamples(s, msg.samples, true) : applySamples(s, [msg.sample], false),
    ),
  onStart: () => useLive.setState((s) => ({ ...s, status: s.latest ? s.status : "connecting" })),
  onPreview: () => useLive.setState({ ...EMPTY, status: "preview" }),
  onError: (error) => useLive.setState({ status: "error", error }),
  onStop: () => useLive.setState((s) => ({ ...s, status: s.status === "preview" ? "preview" : "idle" })),
});

/** Keep live sampling running while the calling component is mounted (§6.1: only while visible). */
export function useLiveSubscription() {
  useEffect(() => acquire(), []);
}
