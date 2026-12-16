import type {
  SignalQuality,
  TrackedAp,
  WifiBand,
  WifiLink,
  WifiNetwork,
  WifiProblem,
  WifiSecurity,
  WifiSignal,
  WifiStandard,
} from "../../lib/bindings";

/** Text label and colour token for each signal band. Colour never stands alone (§2). */
export const QUALITY: Record<SignalQuality, { label: string; color: string; range: string }> = {
  excellent: { label: "Excellent", color: "var(--sig-excellent)", range: "−55 dBm or stronger" },
  good: { label: "Good", color: "var(--sig-good)", range: "−56 to −67 dBm" },
  fair: { label: "Fair", color: "var(--sig-fair)", range: "−68 to −75 dBm" },
  weak: { label: "Weak", color: "var(--sig-weak)", range: "weaker than −75 dBm" },
};

export const BAND_LABEL: Record<WifiBand, string> = { ghz24: "2.4 GHz", ghz5: "5 GHz", ghz6: "6 GHz" };

export const STANDARD_LABEL: Record<WifiStandard, string> = {
  legacy: "Wi-Fi a/b/g",
  wifi4: "Wi-Fi 4",
  wifi5: "Wi-Fi 5",
  wifi6: "Wi-Fi 6",
  wifi6e: "Wi-Fi 6E",
  wifi7: "Wi-Fi 7",
};

export const SECURITY_LABEL: Record<WifiSecurity, string> = {
  open: "Open",
  owe: "Enhanced Open",
  wep: "WEP",
  wpaPersonal: "WPA-Personal",
  wpa2Personal: "WPA2-Personal",
  wpa3Personal: "WPA3-Personal",
  wpa2Wpa3Personal: "WPA2/WPA3-Personal",
  enterprise: "Enterprise",
  unknown: "Unknown security",
};

/** Open and WEP networks don't protect traffic in a way worth the name. */
export const isSecured = (s: WifiSecurity): boolean => s !== "open" && s !== "wep" && s !== "unknown";

/** 0–4 bars from the percentage, like the OS's own icon. */
export function bars(percent: number): 0 | 1 | 2 | 3 | 4 {
  if (percent >= 80) return 4;
  if (percent >= 55) return 3;
  if (percent >= 30) return 2;
  if (percent > 5) return 1;
  return 0;
}

/** The level a radar or list orders by: dBm if measured, else the percentage's equivalent. */
export const level = (s: WifiSignal): number => s.dbm ?? (s.percent ?? 0) / 2 - 100;

export const dbmText = (dbm: number | null | undefined): string => (dbm == null ? "—" : `${Math.round(dbm)} dBm`.replace("-", "−"));

/** `8c:44:••:••:16:35`: enough to tell routers apart, not enough to look one up. */
export function maskBssid(bssid: string): string {
  const parts = bssid.split(":");
  if (parts.length !== 6) return bssid;
  return [parts[0], parts[1], "••", "••", parts[4], parts[5]].join(":");
}

/** What to show for a network's name. `namesHidden`: the OS withheld names (macOS). */
export function displayName(ssid: string, hidden: boolean, namesHidden: boolean): { text: string; hidden: boolean; withheld: boolean } {
  if (hidden) return { text: "Hidden network", hidden: true, withheld: false };
  if (ssid === "" && namesHidden) return { text: "—", hidden: false, withheld: true };
  return { text: ssid, hidden: false, withheld: false };
}

/** "5 GHz · ch 36 · 80 MHz", leaving out what isn't known. */
export function channelText(ap: { band?: WifiBand | null; channel?: number | null; widthMhz?: number | null }): string {
  const parts: string[] = [];
  if (ap.band) parts.push(BAND_LABEL[ap.band]);
  if (ap.channel != null) parts.push(`ch ${ap.channel}`);
  if (ap.widthMhz != null) parts.push(`${ap.widthMhz} MHz`);
  return parts.length > 0 ? parts.join(" · ") : "Channel —";
}

/** "−52 dBm", or "64%" when the OS gives only a percentage. */
export function signalText(t: TrackedAp): string {
  const s = t.ap.signal;
  return s.dbm != null ? dbmText(s.dbm) : `${Math.round(s.percent ?? 0)}%`;
}

/** An access point and the network it belongs to, by key. */
export function findAp(networks: readonly WifiNetwork[], key: string): { network: WifiNetwork; ap: TrackedAp } | null {
  for (const network of networks) {
    const ap = network.aps.find((a) => a.key === key);
    if (ap) return { network, ap };
  }
  return null;
}

/** What a screen reader hears for one access point: "Harbour Lane, −48 dBm, Excellent, 5 GHz · ch 36, WPA3, connected". */
export function apSummary(t: TrackedAp, name: string): string {
  const parts = [name, signalText(t), QUALITY[t.ap.signal.quality].label];
  const ch = channelText(t.ap);
  if (ch !== "Channel —") parts.push(ch);
  parts.push(SECURITY_LABEL[t.ap.security]);
  if (t.ap.connected) parts.push("connected");
  if (t.isNew && !t.gone) parts.push("new");
  if (t.gone) parts.push("not seen recently");
  return parts.join(", ");
}

export type WifiFilter = "ghz24" | "ghz5" | "ghz6" | "secured" | "open" | "hidden";

export const FILTERS: { value: WifiFilter; label: string }[] = [
  { value: "ghz24", label: "2.4 GHz" },
  { value: "ghz5", label: "5 GHz" },
  { value: "ghz6", label: "6 GHz" },
  { value: "secured", label: "Secured" },
  { value: "open", label: "Open" },
  { value: "hidden", label: "Hidden" },
];

/**
 * Band filters widen each other (2.4 or 5 GHz); the others narrow (secured and hidden).
 * A network stays when any of its access points matches; only matching access points are kept.
 */
export function applyFilters(networks: readonly WifiNetwork[], filters: readonly WifiFilter[]): WifiNetwork[] {
  const bands = filters.filter((f): f is WifiBand => f === "ghz24" || f === "ghz5" || f === "ghz6");
  const match = (a: TrackedAp): boolean => {
    if (bands.length > 0 && (!a.ap.band || !bands.includes(a.ap.band))) return false;
    if (filters.includes("secured") && !isSecured(a.ap.security)) return false;
    if (filters.includes("open") && isSecured(a.ap.security)) return false;
    if (filters.includes("hidden") && !a.ap.hidden) return false;
    return true;
  };
  return networks.flatMap((n) => {
    const aps = n.aps.filter(match);
    return aps.length > 0 ? [{ ...n, aps }] : [];
  });
}

/** Networks with at least one access point still being heard (for the sidebar badge). */
export const liveCount = (networks: readonly WifiNetwork[]): number => networks.filter((n) => n.aps.some((a) => !a.gone)).length;

/** "21:42" in the user's locale. */
export const clock = (ms: number): string => new Date(ms).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

/** "just now" / "3 s ago" / "2 min ago". */
export function ago(ms: number, now: number): string {
  const s = Math.max(0, Math.round((now - ms) / 1000));
  if (s < 2) return "just now";
  if (s < 60) return `${s} s ago`;
  return `${Math.floor(s / 60)} min ago`;
}

/** What the page says about a problem: a title, one sentence and whether Settings can help. */
export function problemText(p: WifiProblem): { title: string; message: string } {
  switch (p.kind) {
    case "locationRequired":
      return {
        title: "Location access is off",
        message: "Windows requires Location access to list nearby Wi-Fi networks. FixPoint does not use your location.",
      };
    case "noAdapter":
      return { title: "No Wi-Fi adapter", message: "This PC has no Wi-Fi adapter that FixPoint can read, or its Wi-Fi service isn't running." };
    case "radioOff":
      return { title: "Wi-Fi is off", message: "Turn Wi-Fi on from the network menu on the taskbar, then scan again." };
    case "notSupported":
      return { title: "Not available on this device", message: p.reason };
    case "failed":
      return { title: "The scan didn't work", message: p.reason };
  }
}

/** The link's main facts for the hero chips, in order: quality, standard, band, security. */
export function linkChips(link: WifiLink): string[] {
  const chips: string[] = [];
  if (link.standard) chips.push(STANDARD_LABEL[link.standard]);
  const ch = channelText(link);
  if (ch !== "Channel —") chips.push(ch);
  if (link.security) chips.push(SECURITY_LABEL[link.security]);
  return chips;
}
