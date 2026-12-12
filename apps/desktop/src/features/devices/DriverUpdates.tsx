import { Search, Settings } from "lucide-react";
import { hrefFor } from "../../app/router";
import { Button } from "../../components/ui/Button";
import { Card } from "../../components/ui/Card";
import { CapabilityNote } from "../../components/ui/CapabilityNote";
import { ProgressRow } from "../../components/ui/ProgressRow";
import { inDesktopApp } from "../../lib/ipc";
import { NOT_YET } from "../../lib/notYet";
import { CandidateRow } from "./CandidateRow";
import { isDone } from "./driverView";
import { useDrivers } from "./driversStore";
import { useElapsedS } from "./useElapsed";

const plural = (n: number, word: string) => `${n} ${word}${n === 1 ? "" : "s"}`;

function SearchSummary() {
  const last = useDrivers((s) => s.status?.last ?? null);
  if (!last) return null;
  const when = last.searchedUnixMs ? new Date(last.searchedUnixMs).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" }) : "—";
  const others = last.unmatched > 0 ? ` · ${plural(last.unmatched, "listing")} for devices that aren't connected` : "";
  return (
    <p className="text-xs text-text-muted">
      {plural(last.candidates.length, "update")} for this PC's devices · searched at {when}, took {Math.round((last.durationMs ?? 0) / 1000)} s
      {others}
    </p>
  );
}

/** Driver updates from Windows Update, each shown with its trust checks (§6.6, M7). */
export function DriverUpdates() {
  const { status, searching, searchStartedMs, searchError, check, search, startCheck } = useDrivers();
  const elapsed = useElapsedS(searchStartedMs);
  const desktop = inDesktopApp();
  const allowed = status?.lookupsAllowed ?? false;
  const unavailable = status?.unavailable ?? null;
  const searchReason = !desktop
    ? NOT_YET.desktopOnly
    : unavailable
      ? unavailable
      : !allowed
        ? "Driver lookups are off. Turn them on in Settings, under Network."
        : searching
          ? "Already searching"
          : undefined;
  const busyReason = check && !isDone(check) ? "Another download & check is running" : undefined;
  const candidates = status?.last?.candidates ?? [];

  const action = (
    <Button size="sm" icon={Search} onClick={() => void search()} disabledReason={searchReason}>
      Search Windows Update
    </Button>
  );
  return (
    <Card title="Driver updates" actions={action}>
      <div className="flex flex-col gap-3">
        {desktop && unavailable && <CapabilityNote>{unavailable}</CapabilityNote>}
        {desktop && !unavailable && !allowed && (
          <CapabilityNote
            action={
              <Button size="sm" variant="ghost" icon={Settings} onClick={() => (window.location.hash = hrefFor("/settings"))}>
                Open Settings
              </Button>
            }
          >
            Driver lookups are off. When you turn them on, FixPoint asks Windows Update (and nothing else) which driver
            updates it has for this PC.
          </CapabilityNote>
        )}
        {!searching && allowed && !unavailable && !status?.last && !searchError && (
          <p className="text-sm text-text-muted">Not searched yet this session. A search reads the list only; nothing is downloaded.</p>
        )}
        {searching && <ProgressRow stage="Asking Windows Update" percent={null} elapsedS={elapsed} />}
        {searchError && <p className="text-sm text-crit">{searchError}</p>}
        <SearchSummary />
        {status?.last && candidates.length === 0 && (
          <p className="text-sm text-text-muted">Windows Update has no driver updates for this PC's devices.</p>
        )}
        {candidates.length > 0 && (
          <>
            <p className="text-xs text-text-faint">
              Download & check asks for administrator permission, has Windows Update download the package into a folder
              only administrators can change, and runs every trust check. Nothing is installed until you confirm it in
              the Repair Centre, after a restore point.
            </p>
            <ul className="flex flex-col gap-2">
              {candidates.map((c) => (
                <CandidateRow
                  key={c.key}
                  candidate={c}
                  check={check?.key === c.key ? check : null}
                  busyReason={busyReason}
                  onCheck={(k) => void startCheck(k)}
                />
              ))}
            </ul>
          </>
        )}
      </div>
    </Card>
  );
}
