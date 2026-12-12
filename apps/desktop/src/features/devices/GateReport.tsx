import { Check, Circle, X } from "lucide-react";
import type { GateLine } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { CHECK_LABEL, gateLines } from "./driverView";

function Mark({ passed }: { passed: boolean | null | undefined }) {
  if (passed === true) return <Check aria-hidden className="mt-px size-3.5 shrink-0 text-ok" />;
  if (passed === false) return <X aria-hidden className="mt-px size-3.5 shrink-0 text-crit" />;
  return <Circle aria-hidden className="mt-px size-3.5 shrink-0 text-text-faint" />;
}

const SR: Record<string, string> = { true: "Passed", false: "Failed", null: "Not checked" };

/** The eight trust checks (§6.6), in order, each with what was found. */
export function GateReport({ lines }: { lines: GateLine[] }) {
  return (
    <ul aria-label="Trust checks" className="flex flex-col gap-1.5">
      {gateLines(lines).map((l) => (
        <li key={l.check} className="flex items-start gap-2 text-xs">
          <Mark passed={l.passed} />
          <span className="min-w-0">
            <span className="sr-only">{SR[String(l.passed ?? null)]}: </span>
            <span className={cx("font-medium", l.passed === false ? "text-crit" : "text-text")}>{CHECK_LABEL[l.check]}</span>
            <span className="text-text-muted"> · {l.detail}</span>
          </span>
        </li>
      ))}
    </ul>
  );
}
