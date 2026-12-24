import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import type { WifiLinkState, WifiView } from "../../lib/bindings";
import { MOCK_NOW, mockLink, mockView, network } from "./fixtures";
import { adviceText, bandAxis, stripSummary, xAt } from "./channelView";
import { surveyOf } from "./mockChannels";

vi.mock("../../lib/ipc", () => ({ inDesktopApp: () => true }));
vi.mock("@tauri-apps/api/core", () => ({ Channel: class { onmessage: unknown = null; } }));

const { ChannelsTab } = await import("./ChannelsTab");
const { useWifi } = await import("./wifiStore");
const initial = useWifi.getState();

const connected = (ssid = "Harbour Lane"): WifiLinkState => ({ kind: "connected", link: mockLink({ ssid }) });

function show(view: WifiView | null, link: WifiLinkState = connected()) {
  useWifi.setState({ view, link: { status: "ready", state: link, atMs: MOCK_NOW } });
  return render(<ChannelsTab />);
}

/** The spec's example: this PC on 2.4 GHz channel 10, with five networks overlapping it. */
function crowded(): WifiView {
  return mockView({
    networks: [
      network("Home", [
        { bssid: "8c:44:4f:a1:16:35", dbm: -50, band: "ghz24", channel: 10, width: 20, connected: true },
        { bssid: "8c:44:4f:a1:16:36", dbm: -60, band: "ghz5", channel: 36, width: 80 },
      ]),
      network("N1", [{ bssid: "00:01:01:01:01:01", dbm: -50, band: "ghz24", channel: 8, width: 20 }]),
      network("N2", [{ bssid: "00:02:02:02:02:02", dbm: -55, band: "ghz24", channel: 9, width: 20 }]),
      network("N3", [{ bssid: "00:03:03:03:03:03", dbm: -50, band: "ghz24", channel: 11, width: 20 }]),
      network("N4", [{ bssid: "00:04:04:04:04:04", dbm: -60, band: "ghz24", channel: 11, width: 20 }]),
      network("N5", [{ bssid: "00:05:05:05:05:05", dbm: -55, band: "ghz24", channel: 12, width: 20 }]),
    ],
  });
}

beforeEach(() => {
  vi.spyOn(Date, "now").mockReturnValue(MOCK_NOW);
  useWifi.setState({ ...initial, mode: "desktop" }, true);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

describe("ChannelsTab", () => {
  it("waits for the first scan, and needs the list of nearby networks", () => {
    const { unmount } = show(null);
    expect(screen.getByText(/Channels appear after the first scan/)).toBeTruthy();
    unmount();
    show(mockView({ networks: [], problem: { kind: "locationRequired", settings: true } }));
    expect(screen.getByText("Channels need the list of nearby networks. Location access is off.")).toBeTruthy();
  });

  it("draws each band heard, names this PC's network and says when its channel is fine", () => {
    show(mockView());
    for (const band of ["2.4 GHz", "5 GHz", "6 GHz"]) expect(screen.getByRole("region", { name: `${band} channels` })).toBeTruthy();
    const five = screen.getByRole("region", { name: "5 GHz channels" });
    expect(within(five).getByText("You")).toBeTruthy();
    expect(within(five).getByText("Harbour Lane")).toBeTruthy();
    const card = screen.getByRole("region", { name: /^Channel 36 is clear here/ });
    expect(card.textContent).toContain("No change needed.");
    // Gone access points aren't drawn (Lantern was last heard a while ago).
    expect(screen.queryByRole("button", { name: /^Lantern/ })).toBeNull();
    expect(screen.getByText(/Only networks this PC can hear are counted/)).toBeTruthy();
    expect(screen.getByText(/FixPoint never changes router settings/)).toBeTruthy();
  });

  it("suggests quieter channels and the 5 GHz band for a crowded 2.4 GHz channel", () => {
    show(crowded(), connected("Home"));
    const card = screen.getByRole("region", { name: /^Channel 10 is crowded here/ });
    expect(card.textContent).toContain(
      "Your router uses channel 10, which overlaps with 5 nearby networks. Channels 1 and 6 are quieter here. You can change this in your router's settings.",
    );
    expect(card.textContent).toContain("Your router also broadcasts this network on 5 GHz, which has more room.");
    const strip = screen.getByRole("region", { name: "2.4 GHz channels" });
    expect(within(strip).getByText(/^Crowded: channels /)).toBeTruthy();
    expect(within(strip).getByText(/Busiest: channel/)).toBeTruthy();
    expect(screen.getByText("Nothing heard on 6 GHz.")).toBeTruthy();
  });

  it("asks to connect before giving advice", () => {
    const view = mockView();
    for (const n of view.networks) for (const a of n.aps) a.ap.connected = false;
    show({ ...view, channels: surveyOf(view.networks) }, { kind: "disconnected" });
    expect(screen.getByText("Connect to Wi-Fi to get advice about your router's channel.")).toBeTruthy();
    expect(screen.queryByText("You")).toBeNull();
  });

  it("makes the hills one tab stop: arrows move along the band, focus names one, Enter opens its details", () => {
    show(mockView());
    const band = screen.getByRole("group", { name: /^2\.4 GHz spectrum: 4 access points\./ });
    const hills = within(band).getAllByRole("button");
    expect(hills.filter((h) => h.getAttribute("tabindex") === "0")).toHaveLength(1);
    const first = hills.find((h) => h.getAttribute("tabindex") === "0") as HTMLElement;
    expect(first.getAttribute("aria-label")).toMatch(/^Corner Café Guest, −71 dBm, Fair, 2\.4 GHz · ch 1 · 20 MHz/);
    act(() => first.focus());
    const region = screen.getByRole("region", { name: "2.4 GHz channels" });
    expect(within(region).getByText("2.4 GHz · ch 1 · 20 MHz")).toBeTruthy();
    fireEvent.keyDown(first, { key: "ArrowRight" });
    expect((document.activeElement as HTMLElement).getAttribute("aria-label")).toMatch(/^Harbour Lane, −57 dBm, Good, 2\.4 GHz · ch 6/);
    expect((document.activeElement as HTMLElement).getAttribute("aria-label")).toMatch(/your router$/);
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Enter" });
    expect(useWifi.getState().selected).toBe("8c:44:4f:a1:16:34");
    fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });
    expect(useWifi.getState().selected).toBeNull();
  });

  it("lights up the radar and list for the hill pointed at", () => {
    show(mockView());
    const hill = screen.getByRole("button", { name: /^Studio 4B/ });
    fireEvent.pointerEnter(hill);
    expect(useWifi.getState().hovered).toBe("a4:2b:b0:11:9e:70");
  });

  it("shows withheld names as a dash", () => {
    const view = mockView();
    for (const n of view.networks) n.ssid = "";
    show({ ...view, namesHidden: true });
    expect(screen.getAllByRole("button", { name: /^—, / }).length).toBeGreaterThan(0);
  });
});

describe("channel helpers", () => {
  it("squeezes the unused 5 GHz spectrum and keeps 2.4 GHz in one piece", () => {
    const survey = surveyOf([]);
    const [g24, g5] = survey.bands;
    expect(bandAxis(g24?.channels ?? []).segments).toEqual([{ from: 2402, to: 2482 }]);
    const axis = bandAxis(g5?.channels ?? []);
    expect(axis.segments).toEqual([
      { from: 5170, to: 5330 },
      { from: 5490, to: 5835 },
    ]);
    expect(xAt(axis, 5330)).toBeLessThan(xAt(axis, 5490));
    expect(xAt(axis, 5490) - xAt(axis, 5330)).toBeLessThan(0.03);
    expect(xAt(axis, 5170)).toBe(0);
    expect(xAt(axis, 5835)).toBe(1);
  });

  it("names runs of busy channels and the rest", () => {
    const load = (channel: number, congestion: "clear" | "busy" | "crowded") => ({ channel, centerMhz: 2407 + 5 * channel, score: 0, congestion, networks: 0 });
    expect(stripSummary([load(1, "crowded"), load(2, "busy"), load(3, "busy"), load(4, "clear"), load(5, "busy")])).toBe(
      "Crowded: channel 1. Busy: channels 2–3, 5. The rest are clear.",
    );
    expect(stripSummary([load(1, "clear")])).toBe("Every channel is clear.");
  });

  it("words advice for wide channels, radar channels, and a busy channel nothing beats", () => {
    const span = (first: number, last: number) => ({ first, last, lowMhz: 5000 + 5 * first - 10, highMhz: 5000 + 5 * last + 10 });
    const base = { band: "ghz5" as const, channel: 100, widthMhz: 80, span: span(100, 112), score: 3, congestion: "crowded" as const, overlapping: 3, otherBand: null };
    const wide = adviceText({ ...base, quieter: [span(36, 48), span(52, 64)] }, "Home");
    expect(wide.lines[0]).toBe(
      "Your router uses channel 100 (100–112 at 80 MHz), which overlaps with 3 nearby networks. Channels 36–48 and 52–64 are quieter here. You can change this in your router's settings.",
    );
    expect(wide.lines[1]).toMatch(/^Channels 52–144 use radar detection/);
    const stuck = adviceText({ ...base, congestion: "busy", quieter: [] }, "Home");
    expect(stuck).toMatchObject({ title: "Channel 100 is busy here", act: false });
    expect(stuck.lines[0]).toMatch(/no other channel is clearly quieter here/);
    const renamed = adviceText({ ...base, band: "ghz24", quieter: [], otherBand: { band: "ghz5", ssid: "Home-5G", hidden: false } }, "Home");
    expect(renamed.lines[1]).toMatch(/^Your router also broadcasts “Home-5G” on 5 GHz/);
  });
});
