import { SlideTabs, type SlideTab } from "../../components/ui/SlideTabs";
import type { CleanupTab } from "./cleanupNav";

export type TabDef = SlideTab<CleanupTab>;

interface CleanupTabsProps {
  tabs: readonly TabDef[];
  value: CleanupTab;
  onChange: (tab: CleanupTab) => void;
}

/** Cleanup's views as a sliding segmented control. */
export function CleanupTabs(props: CleanupTabsProps) {
  return <SlideTabs label="Cleanup views" {...props} />;
}
