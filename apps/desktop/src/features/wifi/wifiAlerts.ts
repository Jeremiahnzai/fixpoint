import type { WifiNetwork } from "../../lib/bindings";

/**
 * "New network nearby" (§7): networks heard for the first time this session. The first list only
 * seeds what's known (everything would be "new"), and each network is announced once per session at
 * most, so one at the edge of range can't keep coming back as news. One alert per scan, naming the
 * strongest newcomer. Network names stay in memory only (§8).
 */
export function newNetworkAlert(known: ReadonlySet<string> | null, networks: readonly WifiNetwork[], namesHidden: boolean): { known: Set<string>; title: string | null } {
  const live = networks.filter((n) => n.aps.some((a) => !a.gone));
  const next = new Set(known ?? []);
  const fresh: WifiNetwork[] = [];
  for (const n of live) {
    if (!next.has(n.key)) fresh.push(n);
    next.add(n.key);
  }
  // Without names (macOS without Location Services) there's nothing useful to say.
  if (known === null || fresh.length === 0 || namesHidden) return { known: next, title: null };
  const strongest = (n: WifiNetwork) => Math.max(...n.aps.map((a) => a.ap.signal.dbm ?? (a.ap.signal.percent ?? 0) / 2 - 100));
  fresh.sort((a, b) => strongest(b) - strongest(a));
  const first = fresh[0];
  const name = !first || first.hidden ? "a hidden network" : first.ssid;
  const title = fresh.length === 1 ? `New network nearby: ${name}` : `New networks nearby: ${name} and ${fresh.length - 1} more`;
  return { known: next, title };
}
