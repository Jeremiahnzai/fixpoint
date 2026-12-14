import { describe, expect, it } from "vitest";
import { mockLink, mockNetworks, network } from "./fixtures";
import {
  ago,
  applyFilters,
  bars,
  channelText,
  dbmText,
  displayName,
  isSecured,
  level,
  linkChips,
  liveCount,
  maskBssid,
  problemText,
  QUALITY,
} from "./wifiView";

describe("signal", () => {
  it("draws bars from the percentage", () => {
    expect([0, 5, 6, 30, 55, 79, 80, 100].map(bars)).toEqual([0, 0, 1, 2, 3, 3, 4, 4]);
  });

  it("orders by dBm, or by the percentage's equivalent when there's no dBm", () => {
    expect(level({ dbm: -60, percent: 10, reported: true, quality: "good" })).toBe(-60);
    expect(level({ dbm: null, percent: 80, reported: true, quality: "good" })).toBe(-60);
  });

  it("writes dBm with a real minus sign", () => {
    expect(dbmText(-52.4)).toBe("−52 dBm");
    expect(dbmText(null)).toBe("—");
  });

  it("gives every band a word, not only a colour", () => {
    expect(Object.values(QUALITY).map((q) => q.label)).toEqual(["Excellent", "Good", "Fair", "Weak"]);
    for (const q of Object.values(QUALITY)) expect(q.color).toMatch(/^var\(--sig-/);
  });
});

describe("names and addresses", () => {
  it("masks the middle of a BSSID", () => {
    expect(maskBssid("8c:44:4f:a1:16:35")).toBe("8c:44:••:••:16:35");
    expect(maskBssid("garbage")).toBe("garbage");
  });

  it("names hidden networks and withheld names differently, and keeps names as broadcast", () => {
    expect(displayName("", true, false)).toEqual({ text: "Hidden network", hidden: true, withheld: false });
    expect(displayName("", false, true)).toEqual({ text: "—", hidden: false, withheld: true });
    expect(displayName("Fuck Off!", false, false).text).toBe("Fuck Off!");
    expect(displayName("<b>x</b>", false, false).text).toBe("<b>x</b>");
  });

  it("leaves out channel facts it doesn't know", () => {
    expect(channelText({ band: "ghz5", channel: 36, widthMhz: 80 })).toBe("5 GHz · ch 36 · 80 MHz");
    expect(channelText({ band: "ghz24", channel: null, widthMhz: null })).toBe("2.4 GHz");
    expect(channelText({})).toBe("Channel —");
  });

  it("lists the connection's standard, channel and security", () => {
    expect(linkChips(mockLink())).toEqual(["Wi-Fi 6", "5 GHz · ch 36 · 80 MHz", "WPA2/WPA3-Personal"]);
    expect(linkChips(mockLink({ standard: null, band: null, channel: null, widthMhz: null, security: null }))).toEqual([]);
  });
});

describe("filters", () => {
  const nets = mockNetworks();
  const names = (f: Parameters<typeof applyFilters>[1]) => applyFilters(nets, f).map((n) => n.ssid);

  it("keeps everything with no filter", () => {
    expect(names([])).toHaveLength(nets.length);
  });

  it("widens across bands and keeps only matching access points", () => {
    const fives = applyFilters(nets, ["ghz5"]);
    expect(fives.map((n) => n.ssid)).toEqual(["Harbour Lane", "", "Northgate Office"]);
    expect(fives[0]?.aps.map((a) => a.ap.band)).toEqual(["ghz5", "ghz5"]);
    expect(names(["ghz5", "ghz6"])).toContain("Studio 4B");
  });

  it("narrows by security and hidden", () => {
    expect(names(["open"])).toEqual(["Corner Café Guest"]);
    expect(names(["secured"])).not.toContain("Corner Café Guest");
    expect(names(["hidden"])).toEqual([""]);
    expect(names(["open", "hidden"])).toEqual([]);
  });

  it("treats WEP and unknown as not secured", () => {
    expect(isSecured("wep")).toBe(false);
    expect(isSecured("unknown")).toBe(false);
    expect(isSecured("owe")).toBe(true);
  });
});

describe("counts and time", () => {
  it("counts networks still being heard", () => {
    expect(liveCount(mockNetworks())).toBe(mockNetworks().length - 1);
    expect(liveCount([network("Gone", [{ bssid: "aa:aa:aa:aa:aa:aa", dbm: -80, band: "ghz24", channel: 1, gone: true }])])).toBe(0);
  });

  it("says how long ago", () => {
    expect(ago(1000, 1500)).toBe("just now");
    expect(ago(0, 3000)).toBe("3 s ago");
    expect(ago(0, 125_000)).toBe("2 min ago");
  });
});

describe("problems", () => {
  it("says Location is needed without asking for administrator rights", () => {
    const t = problemText({ kind: "locationRequired", settings: true });
    expect(t.message).toBe("Windows requires Location access to list nearby Wi-Fi networks. FixPoint does not use your location.");
    expect(`${t.title} ${t.message}`).not.toMatch(/admin/i);
  });

  it("passes the backend's reason through", () => {
    expect(problemText({ kind: "notSupported", reason: "No NetworkManager" }).message).toBe("No NetworkManager");
    expect(problemText({ kind: "radioOff" }).title).toBe("Wi-Fi is off");
  });
});
