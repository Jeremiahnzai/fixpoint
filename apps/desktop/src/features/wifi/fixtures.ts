import type { SignalQuality, TrackedAp, WifiBand, WifiLink, WifiNetwork, WifiSecurity, WifiStandard, WifiView } from "../../lib/bindings";
import { surveyOf } from "./mockChannels";

/**
 * Made-up networks for tests and for `?mock=wifi` in dev builds (shown under a MOCK DATA
 * ribbon, never in a release build). Names and addresses are invented.
 */

export const MOCK_NOW = 1_765_000_000_000;

const quality = (dbm: number): SignalQuality => (dbm >= -55 ? "excellent" : dbm >= -67 ? "good" : dbm >= -75 ? "fair" : "weak");

const FREQ: Record<WifiBand, (ch: number) => number> = {
  ghz24: (ch) => 2407 + 5 * ch,
  ghz5: (ch) => 5000 + 5 * ch,
  ghz6: (ch) => 5950 + 5 * ch,
};

interface ApSpec {
  bssid: string;
  dbm: number;
  band: WifiBand;
  channel: number;
  width?: number;
  security?: WifiSecurity;
  standard?: WifiStandard;
  connected?: boolean;
  isNew?: boolean;
  gone?: boolean;
  trend?: TrackedAp["trend"];
}

/** FNV-1a, matching the backend's angle so mock and real radars look alike. */
function angle(key: string): number {
  let h = 0x811c9dc5;
  for (let i = 0; i < key.length; i++) {
    h ^= key.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return (h % 3600) / 10;
}

export function trackedAp(ssid: string, s: ApSpec): TrackedAp {
  const history = Array.from({ length: 12 }, (_, i) => (s.gone && i >= 10 ? null : s.dbm + Math.round(Math.sin(i + s.dbm) * 2)));
  return {
    key: s.bssid,
    ap: {
      bssid: s.bssid,
      ssid,
      hidden: ssid === "",
      signal: { dbm: s.dbm, percent: Math.max(0, Math.min(100, 2 * (s.dbm + 100))), reported: true, quality: quality(s.dbm) },
      frequencyMhz: FREQ[s.band](s.channel),
      band: s.band,
      channel: s.channel,
      widthMhz: s.width ?? (s.band === "ghz24" ? 20 : 80),
      security: s.security ?? "wpa2Personal",
      standard: s.standard ?? (s.band === "ghz24" ? "wifi4" : "wifi6"),
      connected: s.connected ?? false,
    },
    angle: angle(s.bssid),
    firstSeenMs: MOCK_NOW - (s.isNew ? 4_000 : 600_000),
    lastSeenMs: s.gone ? MOCK_NOW - 75_000 : MOCK_NOW - 1_000,
    isNew: s.isNew ?? false,
    gone: s.gone ?? false,
    trend: s.trend ?? "steady",
    history,
  };
}

export function network(ssid: string, aps: ApSpec[]): WifiNetwork {
  const hidden = ssid === "";
  return { key: hidden ? `ap:${aps[0]?.bssid}` : `ssid:${ssid}`, ssid, hidden, aps: aps.map((a) => trackedAp(ssid, a)) };
}

export function mockNetworks(): WifiNetwork[] {
  return [
    network("Harbour Lane", [
      { bssid: "8c:44:4f:a1:16:35", dbm: -48, band: "ghz5", channel: 36, width: 80, security: "wpa2Wpa3Personal", connected: true, trend: "steady" },
      { bssid: "8c:44:4f:a1:16:34", dbm: -57, band: "ghz24", channel: 6, security: "wpa2Wpa3Personal" },
      { bssid: "8c:44:4f:b7:02:11", dbm: -69, band: "ghz5", channel: 149, width: 80, security: "wpa2Wpa3Personal", trend: "weakening" },
    ]),
    network("Studio 4B", [{ bssid: "a4:2b:b0:11:9e:70", dbm: -61, band: "ghz6", channel: 37, width: 160, security: "wpa3Personal", standard: "wifi6e" }]),
    network("", [{ bssid: "b2:6e:91:3c:44:01", dbm: -64, band: "ghz5", channel: 44, security: "wpa2Personal" }]),
    network("Corner Café Guest", [{ bssid: "f0:9f:c2:08:aa:12", dbm: -71, band: "ghz24", channel: 1, security: "open", standard: "wifi4" }]),
    network("PrintHub-7F", [{ bssid: "3c:2a:f4:5d:01:9b", dbm: -74, band: "ghz24", channel: 11, security: "wpa2Personal", isNew: true }]),
    network("Fernhill_Ext", [{ bssid: "60:a4:b7:22:13:c0", dbm: -79, band: "ghz24", channel: 6, security: "wpaPersonal", trend: "improving" }]),
    network("Northgate Office", [{ bssid: "00:3a:9a:41:7c:2e", dbm: -82, band: "ghz5", channel: 100, width: 40, security: "enterprise", standard: "wifi5" }]),
    network("Lantern", [{ bssid: "d8:07:b6:91:3e:55", dbm: -86, band: "ghz24", channel: 9, security: "wpa2Personal", gone: true }]),
  ];
}

/** The channel survey follows the networks given, unless one is given too. */
export function mockView(over: Partial<WifiView> = {}): WifiView {
  const networks = over.networks ?? mockNetworks();
  return {
    adapter: "Wi-Fi 6E AX211 (mock)",
    networks,
    problem: null,
    namesHidden: false,
    note: null,
    scannedMs: MOCK_NOW - 3_000,
    nextScanMs: MOCK_NOW + 12_000,
    scans: 6,
    channels: surveyOf(networks),
    ...over,
  };
}

export function mockLink(over: Partial<WifiLink> = {}): WifiLink {
  return {
    adapter: "Wi-Fi 6E AX211 (mock)",
    ssid: "Harbour Lane",
    hidden: false,
    bssid: "8c:44:4f:a1:16:35",
    signal: { dbm: -48, percent: 100, reported: true, quality: "excellent" },
    frequencyMhz: 5180,
    band: "ghz5",
    channel: 36,
    widthMhz: 80,
    security: "wpa2Wpa3Personal",
    cipher: "CCMP (AES)",
    standard: "wifi6",
    rxMbps: 1201,
    txMbps: 864.6,
    ...over,
  };
}
