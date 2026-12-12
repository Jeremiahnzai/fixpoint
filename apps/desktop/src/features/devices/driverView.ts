import type { CandidateState, DriverCandidate, DriverMessage, GateLine, TrustCheck } from "../../lib/bindings";
import type { Tone } from "../../lib/status";

export const CHECK_LABEL: Record<TrustCheck, string> = {
  source: "Official source",
  transport: "Complete, verified download",
  hardwareId: "Made for this device",
  architecture: "Made for this processor",
  osBuild: "Supports this Windows build",
  newer: "Newer than the installed driver",
  packageHash: "Every file matches the signed catalog",
  signature: "Valid signature from Microsoft's driver publisher",
};

export const CHECK_ORDER: TrustCheck[] = ["source", "transport", "hardwareId", "architecture", "osBuild", "newer", "packageHash", "signature"];

export function stateBadge(s: CandidateState): { tone: Tone; label: string } {
  switch (s.kind) {
    case "found":
      return { tone: "accent", label: "Not checked yet" };
    case "rejected":
      return { tone: "crit", label: "Rejected" };
    case "verified":
      return { tone: "ok", label: "Passed every check" };
    case "installed":
      return { tone: "ok", label: "Installed" };
  }
}

/** Lines in the fixed order; a check not reported yet shows as not checked. */
export function gateLines(lines: GateLine[]): GateLine[] {
  return CHECK_ORDER.map((check) => lines.find((l) => l.check === check) ?? { check, passed: null, detail: "Not checked yet" });
}

export function formatBytes(n: number): string {
  if (n < 1024) return `${Math.round(n)} B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(n < 10 * 1024 ? 1 : 0)} KB`;
  if (n < 1024 * 1024 * 1024) return `${(n / 1024 / 1024).toFixed(1)} MB`;
  return `${(n / 1024 / 1024 / 1024).toFixed(2)} GB`;
}

function formatEta(s: number): string {
  if (s < 60) return `about ${Math.max(1, Math.round(s))} s left`;
  return `about ${Math.round(s / 60)} min left`;
}

export interface BytesView {
  done: number;
  total: number | null;
  percent: number | null;
  bytesPerS: number | null;
  etaS: number | null;
}

/**
 * "1.2 MB of 3.9 MB · 450 KB/s · about 6 s left". The total, speed and time left appear
 * only when the backend measured them; nothing is estimated here (§8).
 */
export function bytesText(b: BytesView): string {
  const parts = [b.total !== null ? `${formatBytes(b.done)} of ${formatBytes(b.total)}` : `${formatBytes(b.done)} so far`];
  if (b.bytesPerS !== null) parts.push(`${formatBytes(b.bytesPerS)}/s`);
  if (b.etaS !== null) parts.push(formatEta(b.etaS));
  return parts.join(" · ");
}

export function versionLine(c: DriverCandidate): string {
  const installed = c.installed?.version ?? null;
  const offered = c.package?.version ?? c.listedVersion ?? null;
  if (installed && offered) return `${installed} → ${offered}`;
  if (offered) return `Offers ${offered}`;
  return "Version not listed";
}

export interface CheckView {
  key: string;
  step: string;
  bytes: BytesView | null;
  gate: GateLine[];
  startedMs: number;
  /** Set once the check ended. */
  summary: string | null;
  error: string | null;
}

export function newCheck(key: string, now: number): CheckView {
  return { key, step: "Starting", bytes: null, gate: [], startedMs: now, summary: null, error: null };
}

export function applyDriverMessage(v: CheckView, m: DriverMessage): CheckView {
  switch (m.kind) {
    case "step":
      return { ...v, step: m.text };
    case "bytes":
      return {
        ...v,
        bytes: { done: m.done ?? 0, total: m.total ?? null, percent: m.percent ?? null, bytesPerS: m.bytes_per_s ?? null, etaS: m.eta_s ?? null },
      };
    case "gate":
      return { ...v, step: "Checking the package", gate: [...v.gate.filter((l) => l.check !== m.line.check), m.line] };
    case "finished":
      return { ...v, summary: m.summary, gate: m.candidate.gate };
    case "failed":
      return { ...v, error: m.reason };
  }
}

export const isDone = (v: CheckView): boolean => v.summary !== null || v.error !== null;
