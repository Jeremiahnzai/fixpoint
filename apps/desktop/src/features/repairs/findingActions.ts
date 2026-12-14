import type { Finding } from "../../lib/bindings";
import { hrefFor } from "../../app/router";
import { openCleanup } from "../cleanup/cleanupNav";
import { findingAction, offerMatches } from "./repairView";
import { shownOffers, useRepairs } from "./repairsStore";

export interface CardAction {
  onAction?: (f: Finding) => void;
  actionDisabledReason?: string;
}

/**
 * What a finding card's button does. A finding with a repair opens the Repair Centre and,
 * when exactly one repair matches, its ConfirmSheet; one with a guide opens that guide; unused
 * apps open Cleanup & Unused Apps on its Unused tab.
 */
export function findingCardAction(f: Finding): CardAction {
  const a = findingAction(f);
  if (a.kind === "none") return { actionDisabledReason: a.reason };
  if (a.kind === "cleanup") return { onAction: () => openCleanup(a.tab) };
  const id = a.kind === "repair" ? a.planId : a.guideId;
  return {
    onAction: () => {
      const store = useRepairs.getState();
      store.setFocus(id);
      window.location.hash = hrefFor("/repairs");
      void store.refresh().then(() => {
        if (a.kind !== "repair") return;
        const s = useRepairs.getState();
        const matches = (shownOffers(s.offers) ?? []).filter((o) => offerMatches(o, id) && !o.unavailable);
        const only = matches.length === 1 ? matches[0] : undefined;
        if (only && !(s.run && !s.run.result)) s.confirm(only);
      });
    },
  };
}
