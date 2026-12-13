import { useEffect, useMemo, useState } from "react";
import * as Tabs from "@radix-ui/react-tabs";
import { Card } from "../../components/ui/Card";
import { ErrorState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { commands, type Redaction, type ReportFormat, type ScanReport } from "../../lib/bindings";
import { FORMAT_LABEL, generatedAt, useReportUi } from "./reportStore";

const TAB = "fp-seg-item";

type Preview = { state: "loading" } | { state: "ready"; text: string } | { state: "error"; message: string };

interface Request {
  format: ReportFormat;
  redaction: Redaction;
  report: ScanReport;
}

/** Exactly what Export writes, with the current redaction. HTML shows in a sandbox (no scripts). */
export function ReportPreview({ report }: { report: ScanReport }) {
  const { format, redaction, setFormat } = useReportUi();
  const request = useMemo<Request>(() => ({ format, redaction, report }), [format, redaction, report]);
  // The result is tagged with its request, so a changed request reads as loading without a reset.
  const [result, setResult] = useState<{ request: Request; preview: Preview } | null>(null);
  const preview: Preview = result?.request === request ? result.preview : { state: "loading" };

  useEffect(() => {
    let live = true;
    const done = (p: Preview) => live && setResult({ request, preview: p });
    commands
      .reportPreview(request.format, request.redaction, generatedAt())
      .then((text) =>
        done(text === null ? { state: "error", message: "The scan this report was built from is gone." } : { state: "ready", text }),
      )
      .catch((e: unknown) => done({ state: "error", message: e instanceof Error ? e.message : String(e) }));
    return () => {
      live = false;
    };
  }, [request]);

  const body = (
    <>
      {preview.state === "loading" && <Skeleton className="h-[520px] w-full rounded-md" />}
      {preview.state === "error" && <ErrorState message={`The preview couldn't be built: ${preview.message}`} />}
      {preview.state === "ready" &&
        (format === "html" ? (
          <iframe
            title="Report preview"
            sandbox=""
            srcDoc={preview.text}
            className="h-[520px] w-full rounded-md border border-border bg-white shadow-1"
          />
        ) : (
          <pre className="h-[520px] overflow-auto rounded-md border border-border bg-bg p-4 font-mono text-xs whitespace-pre-wrap text-text shadow-[inset_0_1px_2px_var(--shadow-color)]">
            {preview.text}
          </pre>
        ))}
    </>
  );

  // One Tabs root around the whole card, so each tab controls a real panel (aria-controls must resolve).
  return (
    <Tabs.Root value={format} onValueChange={(v) => setFormat(v as ReportFormat)} className="min-w-0">
      <Card
        title="Preview"
        actions={
          <Tabs.List aria-label="Preview format" className="fp-segmented">
            {(Object.keys(FORMAT_LABEL) as ReportFormat[]).map((f) => (
              <Tabs.Trigger key={f} value={f} className={TAB}>
                {FORMAT_LABEL[f]}
              </Tabs.Trigger>
            ))}
          </Tabs.List>
        }
      >
        {(Object.keys(FORMAT_LABEL) as ReportFormat[]).map((f) => (
          <Tabs.Content key={f} value={f} className="focus:outline-none">
            {f === format && body}
          </Tabs.Content>
        ))}
      </Card>
    </Tabs.Root>
  );
}
