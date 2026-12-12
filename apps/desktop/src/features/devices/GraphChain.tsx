import { CircleCheck, CircleHelp, CircleX, type LucideIcon } from "lucide-react";
import type { FeatureGraph } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { LAYER_LABEL, NODE_MARK, nodeText, type NodeMark } from "./deviceView";

const MARK: Record<NodeMark, { icon: LucideIcon; label: string; className: string }> = {
  ok: { icon: CircleCheck, label: "Passed", className: "text-ok" },
  failed: { icon: CircleX, label: "Failed", className: "text-crit" },
  unknown: { icon: CircleHelp, label: "Can't check", className: "text-na" },
};

/**
 * A feature's dependency chain, hardware first, with ✓ / ✗ / ? per node (§7.5). The lowest
 * failed node is the one the advice is about, so it's marked.
 */
export function GraphChain({ graph }: { graph: FeatureGraph }) {
  return (
    <ol aria-label={`What ${graph.title} depends on`} className="flex flex-col">
      {graph.nodes.map((node, i) => {
        const mark = MARK[NODE_MARK[node.status.kind]];
        const Icon = mark.icon;
        const lowest = graph.lowestFailed === i;
        const last = i === graph.nodes.length - 1;
        return (
          <li key={`${node.layer}-${i}`} className="relative flex gap-3 pb-3 last:pb-0">
            {!last && <span aria-hidden className="absolute top-6 bottom-0 left-[9px] w-px bg-border" />}
            <Icon aria-hidden className={cx("relative mt-0.5 size-[19px] shrink-0", mark.className)} />
            <div className={cx("min-w-0 flex-1 rounded-md px-2 py-1", lowest && "bg-crit/10 ring-1 ring-crit/40")}>
              <p className="flex flex-wrap items-baseline gap-x-2 text-sm text-text">
                <span className="text-xs text-text-faint">{LAYER_LABEL[node.layer]}</span>
                <span className="font-medium">{node.label}</span>
                <span className="sr-only">: {mark.label}.</span>
                {lowest && <span className="text-xs font-medium text-crit">Lowest failure, start here</span>}
              </p>
              <p className="text-xs break-words text-text-muted">{nodeText(node.status)}</p>
            </div>
          </li>
        );
      })}
    </ol>
  );
}
