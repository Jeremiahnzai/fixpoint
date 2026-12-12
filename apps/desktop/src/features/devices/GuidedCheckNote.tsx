import type { GuidedCheck } from "../../lib/bindings";
import { CapabilityNote } from "../../components/ui/CapabilityNote";

/** "X can't be checked automatically on this device — here's a 30-second manual check." (§7.5) */
export function GuidedCheckNote({ feature, check }: { feature: string; check: GuidedCheck }) {
  const time = check.seconds >= 60 ? `${Math.round(check.seconds / 60)}-minute` : `${check.seconds}-second`;
  return (
    <CapabilityNote>
      <p className="text-text">
        {feature} can't be fully checked automatically on this device. Here's a {time} manual check.
      </p>
      <ol className="mt-2 list-decimal space-y-1 pl-5">
        {check.steps.map((step) => (
          <li key={step}>{step}</li>
        ))}
      </ol>
    </CapabilityNote>
  );
}
