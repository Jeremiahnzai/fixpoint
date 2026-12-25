import { create } from "zustand";
import type { ExportOutcome, Redaction, ReportFormat } from "../../lib/bindings";

/** Everything hidden by default (§7.5). Kept for this session only, never saved. */
export const DEFAULT_REDACTION: Redaction = { names: true, serials: true, paths: true, network: true, nearbyWifi: true };

interface ReportUi {
  redaction: Redaction;
  format: ReportFormat;
  /** Result of the last export, shown until the next one. */
  outcome: ExportOutcome | null;
  exporting: ReportFormat | null;
  setRedaction: (patch: Partial<Redaction>) => void;
  setFormat: (format: ReportFormat) => void;
}

export const useReportUi = create<ReportUi>((set) => ({
  redaction: DEFAULT_REDACTION,
  format: "html",
  outcome: null,
  exporting: null,
  setRedaction: (patch) => set((s) => ({ redaction: { ...s.redaction, ...patch } })),
  setFormat: (format) => set({ format }),
}));

export const FORMAT_LABEL: Record<ReportFormat, string> = { html: "HTML", markdown: "Markdown", text: "Text" };

const STAMP = new Intl.DateTimeFormat(undefined, { dateStyle: "medium", timeStyle: "short" });

/** The local date and time written into a report. */
export const generatedAt = (now = new Date()): string => STAMP.format(now);

/** One line for the export result banner, or null when there's nothing to say. */
export function outcomeText(o: ExportOutcome | null): { tone: "ok" | "crit" | "na"; text: string } | null {
  if (!o) return null;
  switch (o.kind) {
    case "saved":
      return { tone: "ok", text: `Saved to ${o.path}` };
    case "cancelled":
      return null;
    case "noReport":
      return { tone: "na", text: "There's no finished scan to export yet." };
    case "failed":
      return { tone: "crit", text: `Couldn't save the report: ${o.reason}` };
  }
}
