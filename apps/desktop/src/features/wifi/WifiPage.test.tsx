import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { WifiLinkState, WifiView } from "../../lib/bindings";
import { MOCK_NOW, mockLink, mockView } from "./fixtures";

let desktop = true;
let view: WifiView = mockView();
let link: WifiLinkState = { kind: "connected", link: mockLink() };
const wifiScan = vi.fn(() => Promise.resolve(view));
const openSettings = vi.fn(() => Promise.resolve(true));

vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => desktop }));
vi.mock("../../lib/bindings", () => ({
  commands: {
    wifiView: () => Promise.resolve(view),
    wifiScan: () => wifiScan(),
    wifiLink: () => Promise.resolve(link),
    wifiOpenLocationSettings: () => openSettings(),
    subscribeLive: () => Promise.resolve(1),
    resetStreams: () => Promise.resolve(),
    unsubscribeLive: () => Promise.resolve(),
  },
}));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));

const { default: WifiPage } = await import("./WifiPage");
const { useWifi } = await import("./wifiStore");
const { useWifiBadge } = await import("./wifiBadge");
const { useSettings } = await import("../../app/stores/settings");

const initial = useWifi.getState();

beforeEach(() => {
  vi.spyOn(Date, "now").mockReturnValue(MOCK_NOW);
  vi.spyOn(document, "hasFocus").mockReturnValue(true);
  useWifi.setState({ ...initial, mode: "desktop" }, true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  wifiScan.mockClear();
  openSettings.mockClear();
  desktop = true;
  view = mockView();
  link = { kind: "connected", link: mockLink() };
  useWifiBadge.setState({ count: null });
  useSettings.setState({ wifiAutoScan: 30 });
});

describe("WifiPage", () => {
  it("shows the connection with its facts and no password or disconnect controls", async () => {
    render(<WifiPage />);
    expect(await screen.findByRole("heading", { name: "Harbour Lane" })).toBeTruthy();
    const facts = screen.getByRole("list", { name: "Connection facts" });
    expect(within(facts).getByText("Excellent")).toBeTruthy();
    expect(within(facts).getByText("Wi-Fi 6")).toBeTruthy();
    expect(within(facts).getByText("WPA2/WPA3-Personal")).toBeTruthy();
    expect(screen.getByText("Radio link speed, not internet speed")).toBeTruthy();
    expect(screen.queryByText(/password/i)).toBeNull();
    expect(screen.queryByRole("button", { name: /disconnect/i })).toBeNull();
  });

  it("lists networks strongest first, with hidden ones named as such, and sets the sidebar count", async () => {
    render(<WifiPage />);
    const list = await screen.findByRole("list", { name: "Networks" });
    const rows = within(list).getAllByRole("button", { expanded: false });
    expect(rows[0]?.textContent).toContain("Harbour Lane");
    expect(within(list).getByText("Hidden network")).toBeTruthy();
    expect(within(list).getByText(/Not seen since/)).toBeTruthy();
    expect(useWifiBadge.getState().count).toBe(7);
  });

  it("expands a network into its access points with masked addresses, and reveals them on request", async () => {
    render(<WifiPage />);
    const list = await screen.findByRole("list", { name: "Networks" });
    fireEvent.click(within(list).getAllByRole("button")[0] as HTMLElement);
    const aps = screen.getByRole("list", { name: "Access points for Harbour Lane" });
    expect(within(aps).getByText("8c:44:••:••:16:35")).toBeTruthy();
    expect(within(aps).queryByText("8c:44:4f:a1:16:35")).toBeNull();
    fireEvent.click(screen.getByRole("button", { name: "Show full addresses" }));
    expect(within(aps).getByText("8c:44:4f:a1:16:35")).toBeTruthy();
  });

  it("filters by band and security", async () => {
    render(<WifiPage />);
    const list = await screen.findByRole("list", { name: "Networks" });
    fireEvent.click(screen.getByRole("button", { name: "Open" }));
    expect(within(list).getAllByRole("listitem")).toHaveLength(1);
    expect(within(list).getByText("Corner Café Guest")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Hidden" }));
    expect(screen.getByText("No networks match these filters.")).toBeTruthy();
  });

  it("explains Location access and opens the setting, never asking for administrator rights", async () => {
    view = mockView({ networks: [], problem: { kind: "locationRequired", settings: true } });
    link = { kind: "problem", problem: { kind: "locationRequired", settings: true } };
    render(<WifiPage />);
    expect(await screen.findByText("Windows requires Location access to list nearby Wi-Fi networks. FixPoint does not use your location.")).toBeTruthy();
    fireEvent.click(screen.getByRole("button", { name: "Open settings" }));
    expect(openSettings).toHaveBeenCalledOnce();
    expect(screen.getByRole("button", { name: "Retry" })).toBeTruthy();
    expect(screen.queryByText(/administrator/i)).toBeNull();
    expect(useWifiBadge.getState().count).toBeNull();
  });

  it("shows designed states for Wi-Fi off and no adapter", async () => {
    view = mockView({ networks: [], problem: { kind: "radioOff" } });
    render(<WifiPage />);
    expect(await screen.findByText("Wi-Fi is off")).toBeTruthy();
    cleanup();
    useWifi.setState({ ...initial, mode: "desktop" }, true);
    view = mockView({ networks: [], problem: { kind: "noAdapter" } });
    render(<WifiPage />);
    expect(await screen.findByText("No Wi-Fi adapter")).toBeTruthy();
  });

  it("scans by itself only while the window is in front, and never faster than every 15 s", async () => {
    vi.useFakeTimers({ toFake: ["setInterval", "clearInterval"] });
    view = mockView({ scannedMs: MOCK_NOW - 60_000 });
    try {
      render(<WifiPage />);
      await act(async () => {
        await Promise.resolve();
        vi.advanceTimersByTime(1000);
      });
      expect(wifiScan).toHaveBeenCalledTimes(1);
      // Already asked just now: the next tick doesn't scan again.
      await act(async () => {
        vi.advanceTimersByTime(5000);
      });
      expect(wifiScan).toHaveBeenCalledTimes(1);
    } finally {
      vi.useRealTimers();
    }
  });

  it("doesn't scan while the window is in the background", async () => {
    vi.spyOn(document, "hasFocus").mockReturnValue(false);
    render(<WifiPage />);
    await screen.findByRole("list", { name: "Networks" });
    expect(wifiScan).not.toHaveBeenCalled();
  });

  it("says the browser preview can't scan", () => {
    useWifi.setState({ ...initial, mode: "preview" }, true);
    render(<WifiPage />);
    expect(screen.getByText(/appear in the desktop app/)).toBeTruthy();
    expect(screen.queryByText("MOCK DATA")).toBeNull();
  });

  it("marks mock data with a ribbon", async () => {
    useWifi.setState({ ...initial, mode: "mock" }, true);
    render(<WifiPage />);
    expect(screen.getByRole("note", { name: "Mock data: these networks are made up" }).textContent).toBe("MOCK DATA");
    expect(await screen.findByRole("list", { name: "Networks" })).toBeTruthy();
  });
});
