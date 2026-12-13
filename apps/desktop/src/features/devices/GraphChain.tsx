import type { ReactNode } from "react";
import { Check, X } from "lucide-react";
import type { FeatureGraph } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { LAYER_LABEL, NODE_MARK, nodeText, type NodeMark } from "./deviceView";

const MARK: Record<NodeMark, { glyph: ReactNode; label: string; node: string; line: string }> = {
  ok: { glyph: <Check className="size-3.5" strokeWidth={3} />, label: "Passed", node: "bg-ok text-bg shadow-[0_0_10px_color-mix(in_oklch,var(--ok)_40%,transparent)]", line: "bg-ok/50" },
  failed: { glyph: <X className="size-3.5" strokeWidth={3} />, label: "Failed", node: "bg-crit text-bg shadow-[0_0_10px_color-mix(in_oklch,var(--crit)_45%,transparent)]", line: "bg-border" },
  unknown: { glyph: <span className="text-xs leading-none font-bold">?</span>, label: "Can't check", node: "border border-dashed border-na bg-surface-2 text-na", line: "bg-border" },
};

/**
 * A feature's dependency chain as a vertical stepper, hardware first, with ✓ / ✗ / ? per node (§7.5).
 * The lowest failed node is the one the advice is about, so it's marked.
 */
export function GraphChain({ graph }: { graph: FeatureGraph }) {
  return (
    <ol aria-label={`What ${graph.title} depends on`} className="fp-stagger flex flex-col">
      {graph.nodes.map((node, i) => {
        const mark = MARK[NODE_MARK[node.status.kind]];
        const lowest = graph.lowestFailed === i;
        const last = i === graph.nodes.length - 1;
        return (
          <li key={`${node.layer}-${i}`} className="relative flex gap-3 pb-2 last:pb-0">
            {!last && <span aria-hidden className={cx("absolute top-8 bottom-0 left-[11px] w-0.5 rounded-full", mark.line)} />}
            <span aria-hidden className={cx("relative mt-1.5 flex size-6 shrink-0 items-center justify-center rounded-full", mark.node)}>
              {mark.glyph}
            </span>
            <div
              className={cx(
                "min-w-0 flex-1 rounded-md border px-3 py-2",
                lowest ? "border-crit/40 bg-crit/8" : "border-transparent",
              )}
            >
              <p className="flex flex-wrap items-baseline gap-x-2 text-sm text-text">
                <span className="fp-eyebrow">{LAYER_LABEL[node.layer]}</span>
                <span className="font-medium">{node.label}</span>
                <span className="sr-only">: {mark.label}.</span>
                {lowest && (
                  <span className="rounded-full bg-crit/10 px-2 py-px text-xs font-medium text-crit">Lowest failure, start here</span>
                )}
              </p>
              <p className="text-xs break-words text-text-muted">{nodeText(node.status)}</p>
            </div>
          </li>
        );
      })}
    </ol>
  );
}
