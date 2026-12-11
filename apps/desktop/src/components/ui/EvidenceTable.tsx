import type { Evidence } from "../../lib/bindings";

const dash = (v: string | number | null | undefined) => (v === null || v === undefined || v === "" ? "—" : String(v));

export function EvidenceTable({ id, evidence, hidden }: { id: string; evidence: readonly Evidence[]; hidden?: boolean }) {
  return (
    <div id={id} hidden={hidden} className="overflow-x-auto rounded-md border border-border">
      <table className="w-full text-left text-xs">
        <caption className="sr-only">Evidence</caption>
        <thead className="bg-surface-2 text-text-muted">
          <tr>
            {["Signal", "Observed", "Threshold", "Duration", "Source"].map((h) => (
              <th key={h} scope="col" className="px-3 py-1.5 font-medium">
                {h}
              </th>
            ))}
          </tr>
        </thead>
        <tbody className="text-text">
          {evidence.map((e) => (
            <tr key={`${e.signal}-${e.source}`} className="border-t border-border">
              <td className="px-3 py-1.5">{e.signal}</td>
              <td className="px-3 py-1.5">{e.observed}</td>
              <td className="px-3 py-1.5 text-text-muted">{dash(e.threshold)}</td>
              <td className="px-3 py-1.5 text-text-muted">{e.durationS === null || e.durationS === undefined ? "—" : `${e.durationS} s`}</td>
              <td className="px-3 py-1.5 text-text-muted">{e.source}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}
