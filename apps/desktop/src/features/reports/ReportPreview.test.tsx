import { afterEach, describe, expect, it, vi } from "vitest";
import { cleanup, render, screen, waitFor } from "@testing-library/react";
import { report } from "../diagnostics/fixtures";

const reportPreview = vi.fn<(...args: unknown[]) => Promise<string | null>>();
vi.mock("../../lib/bindings", () => ({ commands: { reportPreview: (...a: unknown[]) => reportPreview(...a) } }));

const { ReportPreview } = await import("./ReportPreview");
const { DEFAULT_REDACTION, useReportUi } = await import("./reportStore");

afterEach(() => {
  cleanup();
  reportPreview.mockReset();
  useReportUi.setState({ format: "html", redaction: DEFAULT_REDACTION });
});

describe("ReportPreview", () => {
  it("shows a skeleton while loading, then the HTML in a sandboxed frame", async () => {
    let resolve: (s: string) => void = () => {};
    reportPreview.mockReturnValue(new Promise((r) => (resolve = r)));
    render(<ReportPreview report={report()} />);
    expect(screen.queryByTitle("Report preview")).toBeNull();

    resolve("<h1>FixPoint report</h1>");
    const frame = await screen.findByTitle("Report preview");
    expect(frame.getAttribute("sandbox")).toBe("");
    expect(reportPreview).toHaveBeenCalledWith("html", DEFAULT_REDACTION, expect.any(String));
  });

  it("shows text formats as plain text", async () => {
    useReportUi.setState({ format: "text" });
    reportPreview.mockResolvedValue("FixPoint report\n===");
    render(<ReportPreview report={report()} />);
    expect(await screen.findByText(/FixPoint report/)).toBeTruthy();
  });

  it("explains when the preview can't be built", async () => {
    reportPreview.mockRejectedValue(new Error("render failed"));
    render(<ReportPreview report={report()} />);
    await waitFor(() => expect(screen.getByText(/The preview couldn't be built: render failed/)).toBeTruthy());
  });

  it("explains when the scan is gone", async () => {
    reportPreview.mockResolvedValue(null);
    render(<ReportPreview report={report()} />);
    expect(await screen.findByText(/The scan this report was built from is gone/)).toBeTruthy();
  });
});
