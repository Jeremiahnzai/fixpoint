import { Lock } from "lucide-react";
import type { Risk } from "../../lib/bindings";
import { cx } from "../../lib/cx";

const STYLE: Record<Risk, string> = {
  low: "border-border text-text-muted",
  medium: "border-warn text-warn",
  high: "border-crit text-crit",
};

const LABEL: Record<Risk, string> = { low: "Low risk", medium: "Medium risk", high: "High risk" };

export function RiskTag({ risk, className }: { risk: Risk; className?: string }) {
  return (
    <span
      className={cx(
        "inline-flex items-center gap-1 rounded-sm border px-1.5 py-0.5 text-xs font-medium whitespace-nowrap",
        STYLE[risk],
        className,
      )}
    >
      {risk === "high" && <Lock aria-hidden className="size-3" />}
      {LABEL[risk]}
    </span>
  );
}
