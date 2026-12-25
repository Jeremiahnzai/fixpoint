import { create } from "zustand";

export interface Toast {
  id: number;
  title: string;
  body?: string;
  tone: "info" | "warn";
}

/** How long a toast stays (paused while pointed at or focused). */
export const TOAST_MS = 6_000;
/** At most this many at once: the oldest goes first. */
const MAX = 3;

interface ToastStore {
  toasts: Toast[];
  show: (t: Omit<Toast, "id" | "tone"> & { tone?: Toast["tone"] }) => number;
  dismiss: (id: number) => void;
}

let next = 1;

/** In-app notices: short, never needed to finish a task, read out politely by screen readers. */
export const useToasts = create<ToastStore>((set) => ({
  toasts: [],
  show: ({ tone = "info", ...t }) => {
    const id = next++;
    set((s) => ({ toasts: [...s.toasts, { id, tone, ...t }].slice(-MAX) }));
    return id;
  },
  dismiss: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
}));

export const toast = (t: Parameters<ToastStore["show"]>[0]) => useToasts.getState().show(t);
