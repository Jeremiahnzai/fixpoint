import { describe, expect, it } from "vitest";
import { mockNetworks, network } from "./fixtures";
import { newNetworkAlert } from "./wifiAlerts";

const shop = network("Corner Shop", [{ bssid: "12:34:56:78:9a:01", dbm: -70, band: "ghz24", channel: 1, security: "open" }]);
const bakery = network("Bakery", [{ bssid: "12:34:56:78:9a:02", dbm: -60, band: "ghz24", channel: 6, security: "wpa2Personal" }]);
const hidden = network("", [{ bssid: "12:34:56:78:9a:03", dbm: -65, band: "ghz5", channel: 36, security: "wpa2Personal" }]);

describe("newNetworkAlert", () => {
  it("only learns from the first list", () => {
    const r = newNetworkAlert(null, mockNetworks(), false);
    expect(r.title).toBeNull();
    // Networks no longer heard aren't learnt.
    expect(r.known.size).toBe(mockNetworks().filter((n) => n.aps.some((a) => !a.gone)).length);
  });

  it("names one newcomer, or the strongest and how many more", () => {
    const known = newNetworkAlert(null, mockNetworks(), false).known;
    expect(newNetworkAlert(known, [...mockNetworks(), shop], false).title).toBe("New network nearby: Corner Shop");
    expect(newNetworkAlert(known, [...mockNetworks(), shop, bakery], false).title).toBe("New networks nearby: Bakery and 1 more");
    expect(newNetworkAlert(known, [...mockNetworks(), hidden], false).title).toBe("New network nearby: a hidden network");
  });

  it("announces a network once per session, and nothing when names are withheld", () => {
    const known = newNetworkAlert(null, mockNetworks(), false).known;
    const once = newNetworkAlert(known, [...mockNetworks(), shop], false);
    expect(newNetworkAlert(once.known, mockNetworks(), false).title).toBeNull();
    expect(newNetworkAlert(once.known, [...mockNetworks(), shop], false).title).toBeNull();
    expect(newNetworkAlert(known, [...mockNetworks(), bakery], true).title).toBeNull();
  });
});
