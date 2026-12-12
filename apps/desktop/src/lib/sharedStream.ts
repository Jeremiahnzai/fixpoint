import { Channel } from "@tauri-apps/api/core";
import { commands } from "./bindings";
import { inDesktopApp } from "./ipc";

/**
 * Once per page load, before the first subscription: drop subscriptions left by a previous
 * page (F5 or a renderer restart). Their channels can't receive, but sends to them still
 * succeed, so the backend would keep those streams running.
 */
let reset: Promise<unknown> | null = null;
export const streamsReady = () => (reset ??= commands.resetStreams().catch(() => undefined));

interface StreamHandlers<M> {
  subscribe: (channel: Channel<M>) => Promise<number>;
  unsubscribe: (id: number) => Promise<unknown>;
  onMessage: (msg: M) => void;
  /** Subscribing (not in the browser preview). */
  onStart: () => void;
  /** Browser preview: there is no backend. */
  onPreview: () => void;
  onError: (message: string) => void;
  /** The last consumer left. */
  onStop: () => void;
}

/**
 * One backend stream shared by every mounted consumer. The backend only does work while
 * someone is subscribed (§6.1), so the last consumer leaving stops it. `generation`
 * discards late replies from a subscription released in the meantime (e.g. StrictMode).
 */
export function sharedStream<M>(h: StreamHandlers<M>) {
  let consumers = 0;
  let generation = 0;
  let subscriptionId: number | null = null;

  function start() {
    if (!inDesktopApp()) {
      h.onPreview();
      return;
    }
    const gen = ++generation;
    h.onStart();
    const channel = new Channel<M>();
    channel.onmessage = (msg) => {
      if (gen === generation) h.onMessage(msg);
    };
    streamsReady()
      .then(() => h.subscribe(channel))
      .then((id) => {
        if (gen !== generation || consumers === 0) {
          void h.unsubscribe(id);
          return;
        }
        subscriptionId = id;
      })
      .catch((e: unknown) => {
        if (gen === generation) h.onError(e instanceof Error ? e.message : String(e));
      });
  }

  function stop() {
    generation++;
    if (subscriptionId !== null) void h.unsubscribe(subscriptionId);
    subscriptionId = null;
    h.onStop();
  }

  /** Call from an effect; returns the cleanup. */
  return function acquire(): () => void {
    if (consumers++ === 0) start();
    return () => {
      if (--consumers === 0) stop();
    };
  };
}
