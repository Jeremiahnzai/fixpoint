import type { FeatureGraph } from "../../lib/bindings";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { adviceText, VERDICT_LABEL, VERDICT_TONE } from "./deviceView";
import { GraphChain } from "./GraphChain";
import { GuidedCheckNote } from "./GuidedCheckNote";

export function FeatureDetail({ graph }: { graph: FeatureGraph }) {
  const showAdvice = graph.verdict === "failing" && graph.advice.kind !== "noAction";
  return (
    <div className="flex flex-col gap-4">
      <header className="flex flex-wrap items-center gap-2">
        <h3 className="font-display text-xl font-semibold tracking-tight text-text">{graph.title}</h3>
        <StatusBadge tone={VERDICT_TONE[graph.verdict]} label={VERDICT_LABEL[graph.verdict]} />
      </header>
      <p className="text-sm text-text-muted">{graph.summary}</p>
      {showAdvice && (
        <p className="rounded-md border border-accent/30 bg-accent-soft px-3.5 py-2.5 text-sm text-text">
          <span className="font-semibold">What to do: </span>
          {adviceText(graph.advice)}
        </p>
      )}
      <GraphChain graph={graph} />
      {graph.guided && <GuidedCheckNote feature={graph.title} check={graph.guided} />}
    </div>
  );
}
