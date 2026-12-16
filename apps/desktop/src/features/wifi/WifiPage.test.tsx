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
const { resetGpuProbe } = await import("./radarMode");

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
  useSettings.setState({ wifiAutoScan: 30, lowResource: false });
  resetGpuProbe();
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

  describe("radar", () => {
    const radar = () => screen.findByRole("group", { name: /^Radar of nearby Wi-Fi/ });

    it("shows every access point heard, with the honest caption and dBm rings, never metres", async () => {
      render(<WifiPage />);
      const r = await radar();
      // 10 access points, one not seen recently.
      expect(r.getAttribute("aria-label")).toContain("9 access points");
      expect(within(r).getAllByRole("button")).toHaveLength(10);
      expect(
        screen.getByText("Closer to the centre = stronger signal. Positions around the circle are for readability. Wi-Fi can't tell where a router physically is."),
      ).toBeTruthy();
      expect(r.getAttribute("aria-describedby")).toBeTruthy();
      expect(document.body.textContent).toContain("−90 dBm");
      expect(document.body.textContent).not.toMatch(/\d\s?(m|metres|meters|ft)\b/);
      expect(screen.getByRole("button", { name: "How to read the radar" })).toBeTruthy();
    });

    it("describes each marker in words", async () => {
      render(<WifiPage />);
      const r = await radar();
      expect(within(r).getByRole("button", { name: "Harbour Lane, −48 dBm, Excellent, 5 GHz · ch 36 · 80 MHz, WPA2/WPA3-Personal, connected" })).toBeTruthy();
      expect(within(r).getByRole("button", { name: /^Hidden network, −64 dBm/ })).toBeTruthy();
      expect(within(r).getByRole("button", { name: /^Lantern, .*not seen recently$/ })).toBeTruthy();
      expect(within(r).getByRole("button", { name: /^PrintHub-7F, .*new$/ })).toBeTruthy();
    });

    it("opens a marker's details with a masked address, reveals it on request and goes back", async () => {
      render(<WifiPage />);
      const r = await radar();
      fireEvent.click(within(r).getByRole("button", { name: /^Harbour Lane, −48 dBm/ }));
      const details = screen.getByRole("region", { name: "Access point details: Harbour Lane" });
      expect(within(details).getByText("8c:44:••:••:16:35")).toBeTruthy();
      expect(within(details).queryByText("8c:44:4f:a1:16:35")).toBeNull();
      expect(within(details).getByText("Also part of Harbour Lane")).toBeTruthy();
      fireEvent.click(within(details).getByRole("button", { name: "Show full addresses" }));
      expect(within(details).getByText("8c:44:4f:a1:16:35")).toBeTruthy();
      expect(within(r).getByRole("button", { name: /^Harbour Lane, −48 dBm/ }).getAttribute("aria-pressed")).toBe("true");
      fireEvent.click(within(details).getByRole("button", { name: "All networks" }));
      expect(await screen.findByRole("list", { name: "Networks" })).toBeTruthy();
    });

    it("opens the same details from the list", async () => {
      render(<WifiPage />);
      const list = await screen.findByRole("list", { name: "Networks" });
      fireEvent.click(within(list).getAllByRole("button")[0] as HTMLElement);
      fireEvent.click(screen.getByRole("button", { name: /^Details for 8c:44:••:••:16:34 on Harbour Lane/ }));
      const details = screen.getByRole("region", { name: "Access point details: Harbour Lane" });
      expect(within(details).getByText("8c:44:••:••:16:34")).toBeTruthy();
      expect(within(await radar()).getByRole("button", { name: /^Harbour Lane, −57 dBm/ }).getAttribute("aria-pressed")).toBe("true");
    });

    it("lights up a network's markers when its row is pointed at, and its row when a marker is", async () => {
      render(<WifiPage />);
      const r = await radar();
      const list = screen.getByRole("list", { name: "Networks" });
      const row = within(list).getByText("Studio 4B").closest("li") as HTMLElement;
      fireEvent.pointerEnter(row);
      expect(within(r).getByRole("button", { name: /^Studio 4B/ }).getAttribute("class")).toContain("fp-radar-hot");
      fireEvent.pointerEnter(within(r).getByRole("button", { name: /^Corner Café Guest/ }));
      const cafe = within(list).getByText("Corner Café Guest").closest("li") as HTMLElement;
      expect(cafe.className).toContain("border-[var(--accent-glow)]");
      expect(row.className).not.toContain("border-[var(--accent-glow)]");
    });

    it("is one tab stop that the arrow keys move round, with Enter to open and Escape to close", async () => {
      render(<WifiPage />);
      const r = await radar();
      const markers = within(r).getAllByRole("button");
      const stops = markers.filter((m) => m.getAttribute("tabindex") === "0");
      expect(stops).toHaveLength(1);
      const first = stops[0] as HTMLElement;
      first.focus();
      fireEvent.keyDown(first, { key: "ArrowRight" });
      const second = document.activeElement as HTMLElement;
      expect(second).not.toBe(first);
      expect(second.getAttribute("role")).toBe("button");
      expect(second.getAttribute("tabindex")).toBe("0");
      fireEvent.keyDown(second, { key: "ArrowLeft" });
      expect(document.activeElement).toBe(first);
      fireEvent.keyDown(first, { key: "Enter" });
      expect(first.getAttribute("aria-pressed")).toBe("true");
      expect(screen.getByRole("button", { name: "All networks" })).toBeTruthy();
      fireEvent.keyDown(first, { key: "Escape" });
      expect(first.getAttribute("aria-pressed")).toBe("false");
    });

    it("follows the filters, and says so when nothing matches", async () => {
      render(<WifiPage />);
      const r = await radar();
      fireEvent.click(screen.getByRole("button", { name: "6 GHz" }));
      expect(within(r).getAllByRole("button")).toHaveLength(1);
      fireEvent.click(screen.getByRole("button", { name: "Open" }));
      expect(within(r).queryAllByRole("button")).toHaveLength(0);
      expect(within(r).getByText("No access points match these filters")).toBeTruthy();
    });
  });

  describe("3D or 2D", () => {
    it("shows the 2D radar with the reason when WebGL 2 isn't there, with no way to force 3D", async () => {
      render(<WifiPage />);
      expect(await screen.findByRole("group", { name: /^Radar of nearby Wi-Fi/ })).toBeTruthy();
      expect(screen.getByText("2D view: 3D graphics (WebGL 2) aren't available here.")).toBeTruthy();
      expect(screen.queryByRole("button", { name: "Use 3D anyway" })).toBeNull();
    });

    it("has a Low-resource switch on the page that is the Settings one, and holds the 2D sweep still", async () => {
      render(<WifiPage />);
      const radar = await screen.findByRole("group", { name: /^Radar of nearby Wi-Fi/ });
      const toggle = screen.getByRole("switch", { name: "Low-resource mode" });
      expect(toggle.getAttribute("aria-checked")).toBe("false");
      fireEvent.click(toggle);
      expect(useSettings.getState().lowResource).toBe(true);
      expect(screen.getByText("2D view: Low-resource mode is on.")).toBeTruthy();
      expect(radar.closest(".fp-radar")?.className).toContain("fp-radar-still");
    });

    it("offers 3D anyway on software graphics, and falls back to 2D for the session when 3D can't start", async () => {
      resetGpuProbe({ webgl2: true, weak: true, renderer: "Google SwiftShader" });
      render(<WifiPage />);
      expect(await screen.findByText("2D view: this PC seems to draw graphics in software, so 3D would be slow.")).toBeTruthy();
      fireEvent.click(screen.getByRole("button", { name: "Use 3D anyway" }));
      // The test DOM has no WebGL: the renderer can't be made, so the 3D view reports it and 2D returns.
      expect(await screen.findByText("2D view: the 3D view stopped working, so FixPoint switched to 2D.", undefined, { timeout: 10_000 })).toBeTruthy();
      expect(screen.getByRole("group", { name: /^Radar of nearby Wi-Fi/ })).toBeTruthy();
      expect(useWifi.getState().radar3dFailed).toBe(true);
    }, 20_000);
  });
});
