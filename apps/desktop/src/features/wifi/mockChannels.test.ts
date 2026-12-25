import { describe, expect, it } from "vitest";
import type { ChannelSurvey, WifiBand } from "../../lib/bindings";
import { network } from "./fixtures";
import { spanOf, surveyOf } from "./mockChannels";

/** The mock survey mirrors the backend's: these are the worked examples of `channels_tests.rs`. */

const load = (s: ChannelSurvey, band: WifiBand, ch: number) => s.bands.find((b) => b.band === band)?.channels.find((c) => c.channel === ch);
const firsts = (s: ChannelSurvey) => s.own?.quieter.map((q) => q.first);

describe("mock channel survey", () => {
  it("spreads a 2.4 GHz network over the channels up to four away", () => {
    const s = surveyOf([network("A", [{ bssid: "00:01:01:01:01:01", dbm: -50, band: "ghz24", channel: 6, width: 20 }])]);
    expect([6, 5, 2, 10, 1, 11].map((c) => load(s, "ghz24", c)?.score)).toEqual([1, 0.8, 0.2, 0.2, 0, 0]);
    expect(load(s, "ghz24", 6)?.congestion).toBe("busy");
  });

  it("counts a wide 5 GHz network fully on its primary and half on the rest", () => {
    const s = surveyOf([network("A", [{ bssid: "00:01:01:01:01:01", dbm: -50, band: "ghz5", channel: 36, width: 80 }])]);
    expect([36, 40, 48, 52].map((c) => load(s, "ghz5", c)?.score)).toEqual([1, 0.5, 0.5, 0]);
    expect(spanOf("ghz6", 37, 160)).toEqual({ first: 33, last: 61, lowMhz: 6105, highMhz: 6265 });
    expect(spanOf("ghz24", 11, 40)).toEqual({ first: 7, last: 11, lowMhz: 2432, highMhz: 2472 });
  });

  it("gives the spec's example: channel 10 overlaps 5 networks; 1 and 6 are quieter; 5 GHz is there", () => {
    const s = surveyOf([
      network("Home", [
        { bssid: "8c:44:4f:a1:16:35", dbm: -50, band: "ghz24", channel: 10, width: 20, connected: true },
        { bssid: "8c:44:4f:a1:16:36", dbm: -60, band: "ghz5", channel: 36, width: 80 },
      ]),
      network("N1", [{ bssid: "00:01:01:01:01:01", dbm: -50, band: "ghz24", channel: 8, width: 20 }]),
      network("N2", [{ bssid: "00:02:02:02:02:02", dbm: -55, band: "ghz24", channel: 9, width: 20 }]),
      network("N3", [{ bssid: "00:03:03:03:03:03", dbm: -50, band: "ghz24", channel: 11, width: 20 }]),
      network("N4", [{ bssid: "00:04:04:04:04:04", dbm: -60, band: "ghz24", channel: 11, width: 20 }]),
      network("N5", [{ bssid: "00:05:05:05:05:05", dbm: -55, band: "ghz24", channel: 12, width: 20 }]),
    ]);
    expect(s.own).toMatchObject({ channel: 10, overlapping: 5, score: 3.49, congestion: "crowded", otherBand: { band: "ghz5", ssid: "Home" } });
    expect(firsts(s)).toEqual([1, 6]);
  });

  it("leaves this PC's router (and its guest network) out of the scores", () => {
    const s = surveyOf([
      network("Home", [{ bssid: "8c:44:4f:a1:16:35", dbm: -50, band: "ghz24", channel: 6, width: 20, connected: true }]),
      network("Home Guest", [{ bssid: "8e:44:4f:a1:16:36", dbm: -50, band: "ghz24", channel: 6, width: 20 }]),
      network("Next door", [{ bssid: "00:11:22:33:44:55", dbm: -50, band: "ghz24", channel: 6, width: 20 }]),
    ]);
    expect(load(s, "ghz24", 6)).toMatchObject({ score: 1, networks: 1 });
    expect(s.placed.map((p) => p.ownRouter)).toEqual([true, true, false]);
    expect(firsts(s)).toEqual([1, 11]);
  });

  it("leaves this PC's router out on its other band too, but not another router with the same name", () => {
    const s = surveyOf([
      network("Home", [
        { bssid: "8c:44:4f:a1:16:35", dbm: -50, band: "ghz5", channel: 36, width: 80, connected: true },
        { bssid: "8c:44:4f:a1:16:34", dbm: -45, band: "ghz24", channel: 6, width: 20 },
        { bssid: "02:9a:41:7c:2e:01", dbm: -55, band: "ghz24", channel: 1, width: 20 },
      ]),
    ]);
    expect(load(s, "ghz24", 6)?.score).toBe(0);
    expect(load(s, "ghz24", 1)?.score).toBe(1);
    expect(s.placed.map((p) => p.ownRouter)).toEqual([true, true, false]);
  });

  it("keeps a 5 GHz router's width and off radar channels unless it already uses them", () => {
    const crowd = (ch: number, others: number[]) => [
      network("Home", [{ bssid: "8c:44:4f:a1:16:35", dbm: -50, band: "ghz5", channel: ch, width: 80, connected: true }]),
      ...others.map((c, i) => network(`N${i}`, [{ bssid: `00:0${i}:0${i}:0${i}:0${i}:0${i}`, dbm: -50, band: "ghz5", channel: c, width: 80 }])),
    ];
    const a = surveyOf([...crowd(36, [36, 44, 40]), network("Far side", [{ bssid: "00:09:09:09:09:09", dbm: -50, band: "ghz5", channel: 149, width: 80 }])]);
    expect(a.own?.congestion).toBe("crowded");
    expect(a.own?.quieter).toEqual([spanOf("ghz5", 149, 80)]);
    const b = surveyOf(crowd(100, [100, 104, 108]));
    expect(b.own?.quieter).toEqual([spanOf("ghz5", 36, 80), spanOf("ghz5", 52, 80)]);
  });

  it("has no advice when not connected, and every channel of every band", () => {
    const s = surveyOf([]);
    expect(s.own).toBeNull();
    expect(s.bands.map((b) => b.channels.length)).toEqual([13, 25, 59]);
  });
});
