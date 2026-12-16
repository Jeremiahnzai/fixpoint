import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, render, renderHook, screen, within } from "@testing-library/react";
import type { WifiLinkState, WifiView } from "../../lib/bindings";
import { MOCK_NOW, mockLink, mockView, network } from "./fixtures";
import type { SignalSample } from "./signalHistory";

let view: WifiView = mockView();
let link: WifiLinkState = { kind: "connected", link: mockLink() };
/** The connection check, with whatever delay a test gives it. */
let readLink = () => Promise.resolve(link);

vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => true }));
vi.mock("../../lib/bindings", () => ({
  commands: {
    wifiView: () => Promise.resolve(view),
    wifiScan: () => Promise.resolve(view),
    wifiLink: () => readLink(),
    wifiOpenLocationSettings: () => Promise.resolve(true),
    subscribeLive: () => Promise.resolve(1),
    resetStreams: () => Promise.resolve(),
    unsubscribeLive: () => Promise.resolve(),
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));

const { SignalTab } = await import("./SignalTab");
const { default: WifiPage } = await import("./WifiPage");
const { useWifi, useWifiPolling } = await import("./wifiStore");
const { useSettings } = await import("../../app/stores/settings");
const { useToasts } = await import("../../app/stores/toasts");

const initial = useWifi.getState();

/** Connected readings every 2 s ending at MOCK_NOW. */
function readings(count: number, f: (i: number) => number, over: Partial<Extract<SignalSample, { kind: "connected" }>> = {}, endAt = MOCK_NOW): SignalSample[] {
  return Array.from({ length: count }, (_, i) => ({
    t: endAt - (count - 1 - i) * 2_000,
    kind: "connected" as const,
    dbm: f(i),
    estimated: false,
    bssid: "8c:44:4f:a1:16:35",
    ssid: "Harbour Lane",
    band: "ghz5" as const,
    ...over,
  }));
}

beforeEach(() => {
  vi.spyOn(Date, "now").mockReturnValue(MOCK_NOW);
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
  useWifi.setState({ ...initial, mode: "desktop" }, true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  view = mockView();
  link = { kind: "connected", link: mockLink() };
  readLink = () => Promise.resolve(link);
  useToasts.setState({ toasts: [] });
  useSettings.setState({ wifiAlerts: { newNetworks: true, weakening: true } });
});

describe("SignalTab", () => {
  it("says what it's waiting for before the first reading", () => {
    render(<SignalTab />);
    expect(screen.getByText(/Collecting readings: one every 2 seconds/)).toBeTruthy();
    act(() => useWifi.setState({ link: { status: "ready", state: { kind: "disconnected" }, atMs: MOCK_NOW } }));
    expect(screen.getByText(/Not connected to Wi-Fi/)).toBeTruthy();
  });

  it("shows now, average, lowest and highest, a stability chip with its numbers, and a chart with a spoken summary", () => {
    useWifi.setState({ samples: readings(30, (i) => -60 + (i % 2 ? -0.4 : 0.4)) });
    render(<SignalTab />);
    const stats = document.querySelector("dl") as HTMLElement;
    expect(within(stats).getByText("Now")).toBeTruthy();
    expect(within(stats).getAllByText("−60 dBm").length).toBeGreaterThan(0);
    expect(within(stats).getByText("Good")).toBeTruthy();
    const chip = screen.getByRole("button", { name: /^Stability: Stable\. σ \d\.\d dB, slope [+−]?\d\.\d dB\/min$/ });
    expect(chip.textContent).toBe("Stable");
    const chart = screen.getByRole("img", { name: /^Signal over the last 5 minutes\. Now −60 dBm, Good\./ });
    expect(chart.getAttribute("aria-label")).toMatch(/No drop-outs\.$/);
    expect(screen.queryByText(/Moving closer/)).toBeNull();
    expect(screen.getByText(/in memory only/)).toBeTruthy();
  });

  it("marks a switch of access point and a drop-out on the chart", () => {
    const before = readings(20, () => -58, {}, MOCK_NOW - 120_000);
    const drop: SignalSample[] = Array.from({ length: 20 }, (_, i) => ({ t: MOCK_NOW - 118_000 + i * 2_000, kind: "disconnected" as const }));
    const after = readings(20, () => -61, {}, MOCK_NOW - 40_000);
    const roamed = readings(20, () => -55, { bssid: "8c:44:4f:b7:02:11" });
    useWifi.setState({ samples: [...before, ...drop, ...after, ...roamed] });
    render(<SignalTab />);
    expect(screen.getByText("Switched access point")).toBeTruthy();
    expect(screen.getByText("Disconnected")).toBeTruthy();
    expect(screen.getByRole("img").getAttribute("aria-label")).toMatch(/Switched access point once\. Disconnected once\./);
  });

  it("gives a tip only when the readings call for one", () => {
    useWifi.setState({ samples: readings(30, () => -72) });
    render(<SignalTab />);
    expect(screen.getByText(/^Signal is Fair \(−72 dBm\)\. Moving closer to the router/)).toBeTruthy();
  });
});

describe("Signal tab on the page", () => {
  it("sits under the radar beside Traffic, with Channels marked Soon, and shows even when Location hides nearby networks", async () => {
    view = mockView({ networks: [], problem: { kind: "locationRequired", settings: true } });
    render(<WifiPage />);
    const tabs = await screen.findByRole("tablist", { name: "Connection views" });
    expect(within(tabs).getByRole("tab", { name: "Signal", selected: true })).toBeTruthy();
    const traffic = within(tabs).getByRole("tab", { name: "Traffic" });
    expect((traffic as HTMLButtonElement).disabled).toBe(false);
    const channels = within(tabs).getByRole("tab", { name: /Channels/ });
    expect(channels.textContent).toContain("Soon");
    expect((channels as HTMLButtonElement).disabled).toBe(true);
    // The first connection reading arrives and is charted.
    await screen.findByText("Now");
    expect(useWifi.getState().samples).toHaveLength(1);
  });
});

describe("sampling", () => {
  it("reads the connection every 2 s even though each reading lands a moment after its tick", async () => {
    let clock = MOCK_NOW;
    vi.spyOn(Date, "now").mockImplementation(() => clock);
    let calls = 0;
    readLink = () => {
      calls++;
      clock += 30;
      return Promise.resolve(link);
    };
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    try {
      useWifi.setState({ ready: true, askedMs: clock });
      renderHook(() => useWifiPolling(0, true));
      await act(() => new Promise((r) => setTimeout(r, 0)));
      for (let i = 0; i < 10; i++) {
        await act(async () => {
          clock += 1000 - (clock - MOCK_NOW) % 1000;
          vi.advanceTimersByTime(1000);
          await new Promise((r) => setTimeout(r, 0));
        });
      }
      // Ticks at 0, 1, … 10 s: readings at 0, 2, 4, 6, 8 and 10 s.
      expect(calls).toBe(6);
      expect(useWifi.getState().samples).toHaveLength(6);
    } finally {
      vi.useRealTimers();
    }
  });
});

describe("alerts", () => {
  it("says 'Connection is weakening' when the signal keeps falling into Fair, at most every 5 minutes, and not when turned off", async () => {
    useWifi.setState({ samples: readings(29, (i) => -62 - i * 0.3, {}, MOCK_NOW - 2_000) });
    link = { kind: "connected", link: mockLink({ signal: { dbm: -71, percent: 58, reported: false, quality: "fair" } }) };
    await act(() => useWifi.getState().refreshLink());
    expect(useToasts.getState().toasts).toEqual([expect.objectContaining({ title: "Connection is weakening", tone: "warn", body: expect.stringMatching(/^Signal is down to −71 dBm \(Fair\)/) })]);
    await act(() => useWifi.getState().refreshLink());
    expect(useToasts.getState().toasts).toHaveLength(1);

    useToasts.setState({ toasts: [] });
    useSettings.setState({ wifiAlerts: { newNetworks: true, weakening: false } });
    useWifi.setState({ weakAlertMs: 0 });
    await act(() => useWifi.getState().refreshLink());
    expect(useToasts.getState().toasts).toEqual([]);
  });

  it("announces a new network once per scan, never for the first list, and not when turned off", async () => {
    await act(() => useWifi.getState().init());
    expect(useToasts.getState().toasts).toEqual([]);

    view = mockView({ networks: [...mockView().networks, network("Tumakaprinting", [{ bssid: "12:34:56:78:9a:bc", dbm: -66, band: "ghz24", channel: 6, security: "wpa2Personal" }])] });
    await act(() => useWifi.getState().scan());
    expect(useToasts.getState().toasts.map((t) => t.title)).toEqual(["New network nearby: Tumakaprinting"]);

    // The same network again: not news.
    await act(() => useWifi.getState().scan());
    expect(useToasts.getState().toasts).toHaveLength(1);

    useSettings.setState({ wifiAlerts: { newNetworks: false, weakening: true } });
    view = mockView({ networks: [...view.networks, network("Corner Shop", [{ bssid: "12:34:56:78:9a:bd", dbm: -70, band: "ghz24", channel: 1, security: "open" }])] });
    await act(() => useWifi.getState().scan());
    expect(useToasts.getState().toasts).toHaveLength(1);
  });
});
