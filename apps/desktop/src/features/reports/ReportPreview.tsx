import { useEffect, useMemo, useState } from "react";
import * as Tabs from "@radix-ui/react-tabs";
import { Card } from "../../components/ui/Card";
import { ErrorState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { commands, type Redaction, type ReportFormat, type ScanReport } from "../../lib/bindings";
import { FORMAT_LABEL, generatedAt, useReportUi } from "./reportStore";

const TAB =
  "h-7 rounded-sm px-2.5 text-xs text-text-muted hover:text-text data-[state=active]:bg-surface-2 data-[state=active]:font-medium data-[state=active]:text-text";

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

  return (
    <Card
      title="Preview"
      actions={
        <Tabs.Root value={format} onValueChange={(v) => setFormat(v as ReportFormat)}>
          <Tabs.List aria-label="Preview format" className="flex gap-1 rounded-md border border-border bg-surface-1 p-1">
            {(Object.keys(FORMAT_LABEL) as ReportFormat[]).map((f) => (
              <Tabs.Trigger key={f} value={f} className={TAB}>
                {FORMAT_LABEL[f]}
              </Tabs.Trigger>
            ))}
          </Tabs.List>
        </Tabs.Root>
      }
    >
      {preview.state === "loading" && <Skeleton className="h-[480px] w-full" />}
      {preview.state === "error" && <ErrorState message={`The preview couldn't be built: ${preview.message}`} />}
      {preview.state === "ready" &&
        (format === "html" ? (
          <iframe
            title="Report preview"
            sandbox=""
            srcDoc={preview.text}
            className="h-[480px] w-full rounded-md border border-border bg-white"
          />
        ) : (
          <pre className="h-[480px] overflow-auto rounded-md border border-border bg-bg p-3 font-mono text-xs whitespace-pre-wrap text-text">
            {preview.text}
          </pre>
        ))}
    </Card>
  );
}
