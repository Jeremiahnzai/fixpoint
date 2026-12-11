import { useEffect } from "react";
import { create } from "zustand";
import { useSettings, type ThemePref } from "./stores/settings";

export type ResolvedTheme = "dark" | "light";

export const resolveTheme = (pref: ThemePref, systemPrefersDark: boolean): ResolvedTheme =>
  pref === "system" ? (systemPrefersDark ? "dark" : "light") : pref;

export const useResolvedTheme = create<{ theme: ResolvedTheme }>(() => ({ theme: "dark" }));

function apply(theme: ResolvedTheme) {
  document.documentElement.dataset.theme = theme;
  useResolvedTheme.setState({ theme });
}

/** Keeps `<html data-theme>` in sync with the preference (and the OS, when set to System). */
export function useThemeSync() {
  const pref = useSettings((s) => s.theme);
  useEffect(() => {
    const mq = window.matchMedia("(prefers-color-scheme: dark)");
    const update = () => apply(resolveTheme(pref, mq.matches));
    update();
    if (pref !== "system") return;
    mq.addEventListener("change", update);
    return () => mq.removeEventListener("change", update);
  }, [pref]);
}
