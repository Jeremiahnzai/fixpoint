import { useEffect } from "react";
import { RefreshCw, ShieldCheck } from "lucide-react";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { ConfirmSheet } from "../../components/ui/ConfirmSheet";
import { EmptyState, ErrorState } from "../../components/ui/EmptyState";
import { Skeleton } from "../../components/ui/Skeleton";
import { NOT_YET } from "../../lib/notYet";
import { GuideList } from "./GuideList";
import { HistoryList } from "./HistoryList";
import { OfferList } from "./OfferList";
import { groupOffers, primaryLabel } from "./repairView";
import { shownOffers, useRepairs } from "./repairsStore";
import { RunPanel } from "./RunPanel";

function Recommended() {
  const { offers: load, focus, run, refresh } = useRepairs();
  const busy = run && !run.result ? "Another repair is running." : undefined;
  const offers = shownOffers(load);
  if (load.status === "preview") {
    return <EmptyState icon={ShieldCheck} message="Repairs run in the FixPoint app, not in a browser preview." />;
  }
  if (load.status === "error") return <ErrorState message={load.message} onRetry={() => void refresh()} />;
  if (!offers) {
    return (
      <div aria-busy="true" aria-label="Loading repairs" className="flex flex-col gap-2">
        <Skeleton className="h-20" />
        <Skeleton className="h-20" />
      </div>
    );
  }
  const { forFindings, others } = groupOffers(offers);
  const review = (o: (typeof offers)[number]) => useRepairs.getState().confirm(o);
  return (
    <div className="flex flex-col gap-4">
      {forFindings.length === 0 && (
        <p className="text-sm text-text-muted">No scan findings need a repair. Run a scan to check again.</p>
      )}
      <OfferList title="For your scan's findings" offers={forFindings} focus={focus} busyReason={busy} onReview={review} />
      <OfferList title="Other repairs" offers={others} focus={focus} busyReason={busy} onReview={review} />
    </div>
  );
}

export default function RepairsPage() {
  const { offers, guides, history, confirming, run, focus, startError } = useRepairs();
  const { ensure, refresh, confirm, start, answer, cancel, dismissRun, undo } = useRepairs.getState();
  const busy = run && !run.result ? "Another repair is running." : undefined;

  useEffect(() => ensure(), [ensure]);
  useEffect(() => {
    if (!focus) return;
    document.querySelector('[data-focused="true"]')?.scrollIntoView?.({ block: "center" });
  }, [focus, offers]);

  const refreshButton = (
    <Button
      size="sm"
      variant="ghost"
      icon={RefreshCw}
      onClick={() => void refresh()}
      disabledReason={offers.status === "preview" ? NOT_YET.desktopOnly : offers.status === "loading" ? "Loading…" : undefined}
    >
      Refresh
    </Button>
  );

  return (
    <div className="flex flex-col gap-4">
      <CapabilityNote>
        FixPoint only repairs something after you agree. It creates a restore point before anything riskier than a
        simple setting change, and afterwards it re-checks whether the problem is really gone.
      </CapabilityNote>
      {startError && (
        <p role="alert" className="text-sm text-crit">
          {startError}
        </p>
      )}
      {run && <RunPanel run={run} onAnswer={(y) => void answer(y)} onCancel={() => void cancel()} onDismiss={dismissRun} />}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <Card title="Recommended" actions={refreshButton}>
          <Recommended />
        </Card>
        <Card title="Guided">
          <GuideList guides={guides} focus={focus} />
        </Card>
        <Card title="History (this session)">
          <HistoryList history={history} busyReason={busy} onUndo={(r) => void undo(r)} />
        </Card>
      </div>
      {confirming && (
        <ConfirmSheet
          open
          onOpenChange={(o) => !o && confirm(null)}
          plan={confirming.plan}
          reason={confirming.reason}
          primaryLabel={primaryLabel(confirming.plan)}
          onConfirm={() => void start(confirming)}
        />
      )}
    </div>
  );
}
