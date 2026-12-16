import { create } from "zustand";

/**
 * The sidebar's Wi-Fi Radar count: networks still being heard in the last scan. Kept apart from
 * the page's store so the sidebar doesn't load the page. Null until the page has scanned.
 */
export const useWifiBadge = create<{ count: number | null }>(() => ({ count: null }));
