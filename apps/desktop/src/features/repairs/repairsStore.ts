import { Channel } from "@tauri-apps/api/core";
import { create } from "zustand";
import { commands, type RepairGuide, type RepairMessage, type RepairOffer, type RepairResult } from "../../lib/bindings";
import { inDesktopApp } from "../../lib/ipc";
import { applyRepairMessage, newRun, type RunView } from "./repairView";

export type OffersLoad =
  | { status: "idle" }
  | { status: "loading"; previous: RepairOffer[] | null }
  | { status: "ready"; offers: RepairOffer[] }
  | { status: "preview" }
  | { status: "error"; message: string };

interface RepairsStore {
  offers: OffersLoad;
  guides: RepairGuide[];
  history: RepairResult[];
  /** The offer whose ConfirmSheet is open. */
  confirming: RepairOffer | null;
  /** The live (or last) run shown above the columns. */
  run: RunView | null;
  /** A plan or guide to highlight, e.g. after "Review fix" on a finding. */
  focus: string | null;
  startError: string | null;
  refresh: () => Promise<void>;
  ensure: () => void;
  setFocus: (id: string | null) => void;
  confirm: (offer: RepairOffer | null) => void;
  /** Runs the offer the user just confirmed. */
  start: (offer: RepairOffer) => Promise<void>;
  answer: (yes: boolean) => Promise<void>;
  cancel: () => Promise<void>;
  dismissRun: () => void;
  /** Opens the ConfirmSheet for a finished repair's undo plan (History). */
  undo: (result: RepairResult) => Promise<void>;
}

export const useRepairs = create<RepairsStore>((set, get) => ({
  offers: { status: "idle" },
  guides: [],
  history: [],
  confirming: null,
  run: null,
  focus: null,
  startError: null,
  refresh: async () => {
    if (!inDesktopApp()) {
      set({ offers: { status: "preview" } });
      return;
    }
    const current = get().offers;
    if (current.status === "loading") return;
    set({ offers: { status: "loading", previous: current.status === "ready" ? current.offers : null } });
    try {
      const [offers, guides, history] = await Promise.all([commands.repairOffers(), commands.repairGuides(), commands.repairHistory()]);
      set({ offers: { status: "ready", offers }, guides, history });
    } catch (e) {
      set({ offers: { status: "error", message: e instanceof Error ? e.message : String(e) } });
    }
  },
  ensure: () => {
    if (get().offers.status === "idle") void get().refresh();
  },
  setFocus: (focus) => set({ focus }),
  confirm: (confirming) => set({ confirming }),
  start: async (offer) => {
    const live = get().run;
    if (!inDesktopApp() || (live && !live.result)) return;
    set({ confirming: null, run: newRun(offer), startError: null });
    const channel = new Channel<RepairMessage>();
    channel.onmessage = (msg) => {
      set((s) => (s.run ? { run: applyRepairMessage(s.run, msg) } : {}));
      // History and offers change once a run ends (a fixed problem is no longer offered).
      if (msg.kind === "finished") void get().refresh();
    };
    try {
      const started = await commands.startRepair(offer.plan.id, true, channel);
      if (!started) set({ run: null, startError: "Another repair is still running. Wait for it to finish, then try again." });
    } catch (e) {
      set({ run: null, startError: e instanceof Error ? e.message : String(e) });
    }
  },
  answer: async (yes) => {
    set((s) => (s.run ? { run: { ...s.run, decision: null } } : {}));
    await commands.answerRepair(yes).catch(() => false);
  },
  cancel: async () => {
    set((s) => (s.run ? { run: { ...s.run, cancelRequested: true } } : {}));
    await commands.cancelRepair().catch(() => false);
  },
  dismissRun: () => set({ run: null }),
  undo: async (result) => {
    if (!result.undo || !inDesktopApp()) return;
    const offer = await commands.repairOffer(result.undo).catch(() => null);
    if (offer) set({ confirming: offer, startError: null });
    else set({ startError: "That repair can't be undone from here any more." });
  },
}));

/** Offers to show: fresh, or the previous list while a refresh is in flight. */
export function shownOffers(l: OffersLoad): RepairOffer[] | null {
  if (l.status === "ready") return l.offers;
  if (l.status === "loading") return l.previous;
  return null;
}
