import type { ReactNode } from "react";
import * as D from "@radix-ui/react-dialog";
import { X } from "lucide-react";
import type { RepairPlan, RestartNeed, RollbackMethod } from "../../lib/bindings";
import { Button } from "./Button";
import { RiskTag } from "./RiskTag";

const RESTART: Record<RestartNeed, string> = {
  none: "No restart needed.",
  recommended: "A restart is recommended afterwards.",
  required: "A restart is required to finish.",
};

export function describeRollback(r: RollbackMethod): string {
  switch (r.kind) {
    case "none":
      return "Nothing to undo: this change reverts itself or only reads.";
    case "restorePoint":
      return "A system restore point is created first.";
    case "reversible":
      return r.description;
    case "manual":
      return r.instructions;
  }
}

interface ConfirmSheetProps {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  plan: RepairPlan;
  /** Why this is being proposed, in plain words. */
  reason: string;
  /** States the action, e.g. "Create restore point & update driver". */
  primaryLabel: string;
  onConfirm: () => void;
}

export function ConfirmSheet({ open, onOpenChange, plan, reason, primaryLabel, onConfirm }: ConfirmSheetProps) {
  return (
    <D.Root open={open} onOpenChange={onOpenChange}>
      <D.Portal>
        <D.Overlay className="fixed inset-0 z-40 animate-[fp-fade_200ms_var(--ease)_backwards] bg-[var(--scrim)] backdrop-blur-[2px]" />
        <D.Content className="fixed inset-y-0 right-0 z-50 flex w-full max-w-md animate-[fp-sheet_220ms_var(--ease)_backwards] flex-col border-l border-border-strong bg-surface-1 shadow-2 focus:outline-none">
          <div className="flex items-start justify-between gap-3 border-b border-border p-5">
            <div className="flex flex-col gap-2">
              <D.Title className="text-lg font-semibold text-text">{plan.title}</D.Title>
              <RiskTag risk={plan.risk} className="self-start" />
            </div>
            <D.Close asChild>
              <Button variant="ghost" size="sm" aria-label="Close">
                <X aria-hidden className="size-4" />
              </Button>
            </D.Close>
          </div>
          <div className="flex flex-1 flex-col gap-5 overflow-y-auto p-5">
            <D.Description className="text-sm text-text-muted">{reason}</D.Description>
            <Section title="What changes">
              <ol className="list-decimal space-y-1 pl-5">
                {plan.steps.map((s) => (
                  <li key={s.id}>{s.title}</li>
                ))}
              </ol>
            </Section>
            <Section title="Side effects">
              {plan.sideEffects.length === 0 ? (
                <p>None expected.</p>
              ) : (
                <ul className="list-disc space-y-1 pl-5">
                  {plan.sideEffects.map((s) => (
                    <li key={s}>{s}</li>
                  ))}
                </ul>
              )}
            </Section>
            <Section title="Restart">{RESTART[plan.restart]}</Section>
            <Section title="Recovery">{describeRollback(plan.rollback)}</Section>
            <Section title="Administrator permission">
              {plan.needsElevation
                ? "Windows will ask for administrator permission for this repair only."
                : "Not needed."}
            </Section>
          </div>
          <div className="flex justify-end gap-2 border-t border-border p-4">
            <D.Close asChild>
              <Button variant="ghost">Cancel</Button>
            </D.Close>
            <Button variant="primary" onClick={onConfirm}>
              {primaryLabel}
            </Button>
          </div>
        </D.Content>
      </D.Portal>
    </D.Root>
  );
}

function Section({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <h3 className="text-xs font-semibold tracking-wide text-text-faint uppercase">{title}</h3>
      <div className="text-sm text-text">{children}</div>
    </section>
  );
}
