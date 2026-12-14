import { create } from "zustand";
import { hrefFor } from "../../app/router";

export type CleanupTab = "unused" | "all" | "junk" | "large";

export const CLEANUP_PATH = "/cleanup";

/** The Cleanup page's open tab. Kept apart from the page's data so other pages can link here cheaply. */
export const useCleanupTab = create<{ tab: CleanupTab; setTab: (tab: CleanupTab) => void }>((set) => ({
  tab: "unused",
  setTab: (tab) => set({ tab }),
}));

/** Opens Cleanup & Unused Apps on a tab (Overview's "Free up space", Repair Centre, Diagnostics). */
export function openCleanup(tab: CleanupTab): void {
  useCleanupTab.getState().setTab(tab);
  window.location.hash = hrefFor(CLEANUP_PATH);
}
