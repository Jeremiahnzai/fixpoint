import { describe, expect, it, vi } from "vitest";

const calls: string[] = [];
vi.mock("@tauri-apps/api/core", () => ({
  Channel: class {
    onmessage: (m: unknown) => void = () => {};
  },
}));
vi.mock("./ipc", () => ({ inDesktopApp: () => true }));
vi.mock("./bindings", () => ({
  commands: {
    resetStreams: () => {
      calls.push("reset");
      return new Promise((r) => setTimeout(r, 5));
    },
  },
}));

const { sharedStream } = await import("./sharedStream");

function stream(name: string) {
  let n = 0;
  return sharedStream<string>({
    subscribe: () => {
      calls.push(`subscribe ${name}`);
      return Promise.resolve(++n);
    },
    unsubscribe: (id) => {
      calls.push(`unsubscribe ${name} ${id}`);
      return Promise.resolve();
    },
    onMessage: () => {},
    onStart: () => {},
    onPreview: () => {},
    onError: () => {},
    onStop: () => {},
  });
}

describe("sharedStream", () => {
  it("drops stale backend subscriptions once, before any stream subscribes", async () => {
    const live = stream("live");
    const procs = stream("procs");
    const releaseLive = live();
    const releaseProcs = procs();
    const releaseLive2 = live(); // a second consumer shares the first subscription
    await vi.waitFor(() => expect(calls).toContain("subscribe procs"));
    expect(calls[0]).toBe("reset");
    expect(calls.filter((c) => c === "reset")).toHaveLength(1);
    expect(calls.filter((c) => c === "subscribe live")).toHaveLength(1);

    releaseLive();
    expect(calls).not.toContain("unsubscribe live 1");
    releaseLive2();
    expect(calls).toContain("unsubscribe live 1");
    releaseProcs();
  });
});
