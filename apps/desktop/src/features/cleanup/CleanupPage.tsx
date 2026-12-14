import { useEffect, useState } from "react";
import { junkBytes, nowS as readNow, size, sumBytes, unusedApps } from "./cleanupView";
import { shownInventory, useApps } from "./appsStore";
import { useFiles } from "./filesStore";
import { useCleanupTab } from "./cleanupNav";
import { AllAppsTab } from "./AllAppsTab";
import { CleanupHero } from "./CleanupHero";
import { CleanupTabs, type TabDef } from "./CleanupTabs";
import { JunkTab } from "./JunkTab";
import { LargeFilesTab } from "./LargeFilesTab";
import { ReviewSheet } from "./ReviewSheet";
import { SelectionBar } from "./SelectionBar";
import { UninstallQueue } from "./UninstallQueue";
import { UnusedTab } from "./UnusedTab";

/** Cleanup & Unused Apps: what's taking space, and safe ways to get it back. Nothing goes without consent (H6). */
export default function CleanupPage() {
  const tab = useCleanupTab((s) => s.tab);
  const setTab = useCleanupTab((s) => s.setTab);
  const inventory = useApps((s) => s.inventory);
  const selectedIds = useApps((s) => s.selected);
  const pickedDays = useApps((s) => s.days);
  const queue = useApps((s) => s.queue);
  const ensureApps = useApps((s) => s.ensure);
  const ensureFiles = useFiles((s) => s.ensure);
  const loadSpace = useFiles((s) => s.loadSpace);
  const junk = useFiles((s) => s.junk);
  const large = useFiles((s) => s.large);
  // One clock per visit, so ages and the "unused" cut-off don't shift while the page is open.
  const [now] = useState(readNow);

  useEffect(() => {
    ensureApps();
    ensureFiles();
    void loadSpace();
  }, [ensureApps, ensureFiles, loadSpace]);

  const inv = shownInventory(inventory);
  const selected = inv ? inv.apps.filter((a) => selectedIds.includes(a.id)) : [];
  const unused = inv ? unusedApps(inv, pickedDays ?? inv.defaultDays, now) : null;

  const tabs: TabDef[] = [
    { value: "unused", label: "Unused apps", badge: unused && unused.length > 0 ? String(unused.length) : null, content: <UnusedTab nowS={now} /> },
    { value: "all", label: "All installed apps", badge: inv ? String(inv.apps.length) : null, content: <AllAppsTab nowS={now} /> },
    {
      value: "junk",
      label: "Junk files",
      badge: junk.status === "ready" ? size(sumBytes(junk.data.categories, junkBytes)) : null,
      content: <JunkTab />,
    },
    { value: "large", label: "Large files", badge: large.status === "done" && large.files.length > 0 ? String(large.files.length) : null, content: <LargeFilesTab nowS={now} /> },
  ];

  return (
    <div className="flex flex-col gap-5">
      <CleanupHero nowS={now} />
      {queue && <UninstallQueue queue={queue} />}
      <CleanupTabs tabs={tabs} value={tab} onChange={setTab} />
      {(tab === "unused" || tab === "all") && <SelectionBar apps={selected} />}
      <ReviewSheet apps={selected} />
    </div>
  );
}
