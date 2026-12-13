import type { FeatureGraph } from "../../lib/bindings";
import { cx } from "../../lib/cx";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { VERDICT_LABEL, VERDICT_TONE } from "./deviceView";
import { useDevices } from "./devicesStore";

/** One row per feature graph (§6.5), with its verdict. */
export function FeatureList({ features }: { features: readonly FeatureGraph[] }) {
  const selection = useDevices((s) => s.selection);
  const select = useDevices((s) => s.select);
  return (
    <ul aria-label="Features" className="flex flex-col gap-0.5">
      {features.map((g) => {
        const active = selection?.type === "feature" && selection.id === g.feature;
        return (
          <li key={g.feature}>
            <button
              type="button"
              aria-current={active ? "true" : undefined}
              onClick={() => select({ type: "feature", id: g.feature })}
              className={cx(
                "fp-btn flex w-full items-center justify-between gap-2 rounded-sm px-2.5 py-2 text-left text-sm text-text",
                active && "bg-accent-soft font-medium",
              )}
            >
              <span className="min-w-0 truncate">{g.title}</span>
              <StatusBadge tone={VERDICT_TONE[g.verdict]} label={VERDICT_LABEL[g.verdict]} />
            </button>
          </li>
        );
      })}
    </ul>
  );
}
