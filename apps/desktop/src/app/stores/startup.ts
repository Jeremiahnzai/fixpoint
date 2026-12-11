import { create } from "zustand";

/** Process start → first paint, in ms. `undefined` while unmeasured, `null` when unavailable. */
export const useStartup = create<{ firstPaintMs: number | null | undefined }>(() => ({ firstPaintMs: undefined }));
