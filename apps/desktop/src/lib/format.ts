/**
 * Number formatting for live readings. Windows reports sizes in binary units but labels
 * them "GB"; we do the same so values line up with Task Manager and Explorer.
 */
const GiB = 1024 ** 3;

/** "15.8" (GB, one decimal below 100, none above). */
export function gb(bytes: number): string {
  const v = bytes / GiB;
  return v >= 100 ? v.toFixed(0) : v.toFixed(1);
}

/** Bytes per second → "1.2 Mbps" style bit rate, like Task Manager's network graph. */
export function bitRate(bytesPerSecond: number): string {
  const bits = bytesPerSecond * 8;
  if (bits >= 1e9) return `${(bits / 1e9).toFixed(1)} Gbps`;
  if (bits >= 1e6) return `${(bits / 1e6).toFixed(1)} Mbps`;
  if (bits >= 1e3) return `${(bits / 1e3).toFixed(0)} Kbps`;
  return `${Math.round(bits)} bps`;
}

/** Link speed in Mbps → "866 Mbps" / "1 Gbps". */
export function linkSpeed(mbps: number): string {
  if (mbps >= 1000) {
    const g = mbps / 1000;
    return `${Number.isInteger(g) ? g : g.toFixed(1)} Gbps`;
  }
  return `${Math.round(mbps)} Mbps`;
}

/** Seconds → "3 h 12 min" / "45 min". */
export function duration(seconds: number): string {
  const totalMin = Math.round(seconds / 60);
  const h = Math.floor(totalMin / 60);
  const m = totalMin % 60;
  if (h === 0) return `${m} min`;
  return m === 0 ? `${h} h` : `${h} h ${m} min`;
}

/** Seconds since boot → "3 d 4 h" / "4 h 12 min" / "12 min". */
export function uptime(seconds: number): string {
  const s = Math.max(0, seconds);
  const days = Math.floor(s / 86_400);
  if (days > 0) {
    const h = Math.floor((s % 86_400) / 3600);
    return h === 0 ? `${days} d` : `${days} d ${h} h`;
  }
  return duration(s);
}

export function percent(n: number): string {
  return `${Math.round(n)}%`;
}

/** "Intel(R) Core(TM) i7-8650U CPU @ 1.90GHz" → "Intel Core i7-8650U", for tight spaces. */
export function shortCpuName(name: string): string {
  return name
    .replace(/\((R|TM|tm)\)/g, "")
    .replace(/@.*$/, "")
    .replace(/\b(CPU|Processor)\b/g, "")
    .replace(/\s+/g, " ")
    .trim();
}
