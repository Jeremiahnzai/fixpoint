import { ShieldAlert, Sparkles } from "lucide-react";
import type { RepairOffer } from "../../lib/bindings";
import { Button } from "../../components/ui/Button";
import { RiskTag } from "../../components/ui/RiskTag";
import { StatusBadge } from "../../components/ui/StatusBadge";
import { cx } from "../../lib/cx";
import { offerMatches } from "./repairView";
import { openCleanup } from "../cleanup/cleanupNav";

interface OfferRowProps {
  offer: RepairOffer;
  focused: boolean;
  /** Why no repair can start right now (another one is running), if so. */
  busyReason: string | undefined;
  onReview: (offer: RepairOffer) => void;
}

function OfferRow({ offer, focused, busyReason, onReview }: OfferRowProps) {
  const { plan } = offer;
  return (
    <li
      data-focused={focused || undefined}
      className={cx(
        "fp-lift relative flex flex-col gap-2 rounded-md border border-border bg-surface-2/40 p-3.5",
        focused && "border-accent ring-1 ring-accent",
      )}
    >
      <div className="flex flex-wrap items-start justify-between gap-2">
        <span className="text-sm font-medium text-text">{plan.title}</span>
        <div className="flex flex-wrap gap-1.5">
          <RiskTag risk={plan.risk} />
          {offer.requiresAdmin && <StatusBadge tone="warn" label="Requires administrator" />}
        </div>
      </div>
      <p className="text-xs text-text-muted">{offer.reason}</p>
      {offer.unavailable && (
        <p className="flex items-start gap-1.5 text-xs text-text-faint">
          <ShieldAlert aria-hidden className="mt-px size-3.5 shrink-0" />
          <span>Unavailable: {offer.unavailable}</span>
        </p>
      )}
      <div className="flex flex-wrap justify-end gap-2">
        {offerMatches(offer, "cleanup") && (
          <Button size="sm" variant="ghost" icon={Sparkles} onClick={() => openCleanup("junk")}>
            Clean up temporary files
          </Button>
        )}
        <Button size="sm" variant="primary" onClick={() => onReview(offer)} disabledReason={offer.unavailable ?? busyReason}>
          Review fix
        </Button>
      </div>
    </li>
  );
}

interface OfferListProps {
  title: string;
  offers: readonly RepairOffer[];
  focus: string | null;
  busyReason: string | undefined;
  onReview: (offer: RepairOffer) => void;
}

export function OfferList({ title, offers, focus, busyReason, onReview }: OfferListProps) {
  if (offers.length === 0) return null;
  return (
    <section aria-label={title} className="flex flex-col gap-2">
      <h3 className="fp-eyebrow">{title}</h3>
      <ul className="flex flex-col gap-2">
        {offers.map((o) => (
          <OfferRow
            key={o.plan.id}
            offer={o}
            focused={focus !== null && offerMatches(o, focus)}
            busyReason={busyReason}
            onReview={onReview}
          />
        ))}
      </ul>
    </section>
  );
}
