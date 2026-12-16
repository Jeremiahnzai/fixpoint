import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, screen, within } from "@testing-library/react";
import type { DeviceInfo, MetricsSample, NetworkAdapter, PingResult, PingTarget } from "../../lib/bindings";
import { MOCK_NOW, mockLink } from "./fixtures";

/** Every echo request the tab asked for, and what the next one answers. */
let pings: PingTarget[] = [];
let answer: (t: PingTarget) => PingResult = (t) => ({ kind: "reply", address: t.kind === "gateway" ? "192.168.1.1" : t.host, ms: 3 });

vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => true }));
vi.mock("../../lib/bindings", () => ({
  commands: {
    netPing: (target: PingTarget) => {
      pings.push(target);
      return Promise.resolve(answer(target));
    },
    subscribeLive: () => Promise.resolve(1),
    unsubscribeLive: () => Promise.resolve(),
    resetStreams: () => Promise.resolve(),
    deviceInfo: () => new Promise(() => {}),
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));

const { TrafficTab } = await import("./TrafficTab");
const { useTraffic } = await import("./trafficStore");
const { useWifi } = await import("./wifiStore");
const { useLive } = await import("../overview/liveStore");
const { useDevice } = await import("../overview/deviceStore");
const { useSettings } = await import("../../app/stores/settings");

const initialTraffic = useTraffic.getState();
const initialWifi = useWifi.getState();
const initialSettings = useSettings.getState();

const na = { kind: "notSupported", data: { reason: "test" } } as const;
const sample = (tMs: number, rx: number, tx: number): MetricsSample => ({
  tMs,
  cpuPercent: na,
  memory: na,
  storage: na,
  battery: na,
  network: { kind: "value", data: { rxBytesPerS: rx, txBytesPerS: tx } },
});
const adapter = (kind: NetworkAdapter["kind"], connected: boolean): NetworkAdapter => ({ name: kind, description: kind, kind, connected, linkMbps: null });
const withAdapters = (adapters: NetworkAdapter[]) =>
  useDevice.setState({ device: { status: "ready", info: { networkAdapters: { kind: "value", data: adapters } } as unknown as DeviceInfo } });

/** Feed live readings once a second, like the 1 Hz stream; each shows on the tab's next tick. */
function stream(readings: [number, number][]) {
  for (const [rx, tx] of readings) {
    act(() => {
      useLive.setState({ latest: sample(Date.now(), rx, tx) });
      // The tab redraws on its next 1 s tick.
      vi.advanceTimersByTime(1000);
    });
  }
}

beforeEach(() => {
  vi.useFakeTimers({ now: MOCK_NOW });
  useTraffic.setState({ ...initialTraffic }, true);
  // 100 Mbps both ways (the fixture link reports rates).
  useWifi.setState({ ...initialWifi, mode: "desktop", link: { status: "ready", state: { kind: "connected", link: { ...mockLink(), rxMbps: 100, txMbps: 100 } }, atMs: MOCK_NOW } }, true);
  useLive.setState({ latest: null });
  withAdapters([adapter("wifi", true), adapter("ethernet", false)]);
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.restoreAllMocks();
  pings = [];
  answer = (t) => ({ kind: "reply", address: t.kind === "gateway" ? "192.168.1.1" : t.host, ms: 3 });
  useSettings.setState({ internetLatency: initialSettings.internetLatency });
});

describe("Traffic tab", () => {
  it("shows live throughput, totals and the share of the Wi-Fi link", () => {
    render(<TrafficTab />);
    // 10 Mbit/s down, 1 Mbit/s up, for 3 seconds.
    stream([
      [1_250_000, 125_000],
      [1_250_000, 125_000],
      [1_250_000, 125_000],
    ]);
    const stats = screen.getByRole("region", { name: "Throughput" });
    expect(within(stats).getByText("Now").nextElementSibling?.textContent).toMatch(/↓.*10\.0 Mbps.*↑.*1\.0 Mbps/);
    const session = within(stats).getByText("This session").parentElement;
    expect(session?.textContent).toMatch(/↓.*3\.6 MB.*↑.*366 KB/);
    expect(session?.textContent).toMatch(/in 3 s with this tab open/);
    const use = within(stats).getByText("Link use").parentElement;
    expect(use?.textContent).toMatch(/↓.*10%.*↑.*1%/);
    expect(use?.textContent).toMatch(/of the Wi-Fi link/);
    expect(screen.queryByText(/of your internet/i)).toBeNull();
    expect(screen.getByRole("button", { name: "About live throughput" })).toBeTruthy();
  });

  it("doesn't claim a share of the Wi-Fi link while another adapter carries traffic too", () => {
    withAdapters([adapter("wifi", true), adapter("ethernet", true)]);
    render(<TrafficTab />);
    stream([[1_250_000, 125_000]]);
    const use = screen.getByText("Link use").parentElement;
    expect(use?.textContent).toMatch(/Another network adapter is connected/);
    expect(use?.textContent).not.toMatch(/%/);
  });

  it("pings the router every 2 s, and the internet only when that's on", async () => {
    render(<TrafficTab />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(6_000);
    });
    expect(pings.every((p) => p.kind === "gateway")).toBe(true);
    expect(pings).toHaveLength(4);
    const table = screen.getByRole("table");
    expect(within(table).getByRole("rowheader", { name: /Router/ }).textContent).toMatch(/192\.168\.1\.1/);
    expect(within(table).queryByRole("rowheader", { name: /Internet/ })).toBeNull();

    pings = [];
    act(() => useSettings.getState().setInternetLatency({ enabled: true, host: "9.9.9.9" }));
    await act(async () => {
      await vi.advanceTimersByTimeAsync(2_000);
    });
    expect(pings).toContainEqual({ kind: "host", host: "9.9.9.9" });
    expect(within(table).getByRole("rowheader", { name: /Internet/ }).textContent).toMatch(/9\.9\.9\.9/);
  });

  it("stops pinging while the window is hidden", async () => {
    render(<TrafficTab />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(100);
    });
    const before = pings.length;
    vi.spyOn(document, "hidden", "get").mockReturnValue(true);
    act(() => {
      document.dispatchEvent(new Event("visibilitychange"));
    });
    await act(async () => {
      await vi.advanceTimersByTimeAsync(10_000);
    });
    expect(pings).toHaveLength(before);
  });

  it("counts lost requests and says why there's nothing to ping", async () => {
    let n = 0;
    answer = () => (n++ % 2 ? { kind: "lost", address: "192.168.1.1" } : { kind: "reply", address: "192.168.1.1", ms: 4 });
    render(<TrafficTab />);
    // Requests at 0, 2, 4 and 6 s; the 7 s tick shows all four.
    await act(async () => {
      await vi.advanceTimersByTimeAsync(7_000);
    });
    const row = screen.getByRole("rowheader", { name: /Router/ }).closest("tr");
    expect(row?.textContent).toMatch(/50% \(2 of 4\)/);

    cleanup();
    useTraffic.setState({ ...initialTraffic }, true);
    answer = () => ({ kind: "noGateway" });
    render(<TrafficTab />);
    await act(async () => {
      await vi.advanceTimersByTimeAsync(1_000);
    });
    expect(screen.getByText(/this PC has no default gateway/)).toBeTruthy();
  });
});
