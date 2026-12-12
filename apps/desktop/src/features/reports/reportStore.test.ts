import { describe, expect, it } from "vitest";
import { DEFAULT_REDACTION, outcomeText, useReportUi } from "./reportStore";

describe("redaction defaults", () => {
  it("hides everything by default", () => {
    expect(Object.values(DEFAULT_REDACTION).every(Boolean)).toBe(true);
    expect(useReportUi.getState().redaction).toEqual(DEFAULT_REDACTION);
  });

  it("changes one switch at a time", () => {
    useReportUi.getState().setRedaction({ paths: false });
    expect(useReportUi.getState().redaction).toEqual({ ...DEFAULT_REDACTION, paths: false });
    useReportUi.setState({ redaction: DEFAULT_REDACTION });
  });
});

describe("outcomeText", () => {
  it("says where the file was saved", () => {
    expect(outcomeText({ kind: "saved", path: "D:\\FixPoint report.html" })).toEqual({
      tone: "ok",
      text: "Saved to D:\\FixPoint report.html",
    });
  });

  it("says nothing when the user cancelled the dialog, or before any export", () => {
    expect(outcomeText({ kind: "cancelled" })).toBeNull();
    expect(outcomeText(null)).toBeNull();
  });

  it("explains failures and a missing report", () => {
    expect(outcomeText({ kind: "failed", reason: "disk full" })?.tone).toBe("crit");
    expect(outcomeText({ kind: "noReport" })?.text).toContain("no finished scan");
  });
});
